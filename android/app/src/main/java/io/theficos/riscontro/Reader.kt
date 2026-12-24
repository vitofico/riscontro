package io.theficos.riscontro

import android.Manifest
import android.annotation.SuppressLint
import android.app.*
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.work.*
import java.io.IOException
import java.util.Locale
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

class Riscontro : Application() {
    internal val reader by lazy { Reader(this) }
}

internal data class Screen(
    val snapshot: Snapshot = Snapshot(), val ready: Boolean = false, val busy: Boolean = false,
    val problem: Int? = null, val across: Across? = null, val answer: Pair<String, List<Claim>>? = null
)

internal class Reader(private val app: Application) {
    private val vault by lazy { Vault(app) }
    private val work by lazy { WorkManager.getInstance(app) }
    private val manager = app.getSystemService(NotificationManager::class.java)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val lock = Mutex()
    private val ui = MutableStateFlow(Screen())
    val state = ui.asStateFlow()
    private val data get() = ui.value.snapshot
    private val defaultLanguage = Locale.getDefault().language.takeIf { it in languages } ?: "en"

    private val ready = scope.async {
        val snapshot = try {
            vault.read()
        } catch (_: Exception) {
            ui.update { it.copy(problem = R.string.unlock_failed) }
            Snapshot()
        }
        if ((snapshot.session?.expires ?: Long.MAX_VALUE) <= System.currentTimeMillis()) clear()
        else ui.update { it.copy(snapshot = snapshot, ready = true) }
    }

    private fun expired() = (data.session?.expires ?: Long.MAX_VALUE) <= System.currentTimeMillis()
    private fun clear() {
        ui.value = Screen(ready = true)
        manager.cancel(1)
        work.cancelUniqueWork("follow-ups")
        vault.erase()
    }
    private fun persist(value: Snapshot) {
        vault.write(value)
        if (value.notifications && value.announced.isNotEmpty() &&
            value.profile != data.profile && value.updates().isEmpty()) manager.cancel(1)
        ui.update { it.copy(snapshot = value) }
    }

    private suspend fun guarded(block: () -> Unit): Boolean {
        ready.await()
        return lock.withLock {
            ui.update { it.copy(busy = true, problem = null) }
            try {
                if (expired()) clear()
                block()
                true
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                val error = when {
                    e is Failure && data.session != null && (e.code == "session" || e.code == "identity_changed") -> {
                        clear()
                        R.string.expired
                    }
                    e is Failure && e.status == 429 -> R.string.limited
                    e is Failure -> R.string.rejected
                    e is IOException -> R.string.offline
                    else -> R.string.invalid
                }
                ui.update { it.copy(problem = error) }
                false
            } finally { ui.update { it.copy(busy = false) } }
        }
    }

    // Discard delayed taps and lifecycle callbacks if the account changed while queued.
    private fun action(block: () -> Unit): Job {
        val session = data.session?.id
        return scope.launch {
            guarded { if (data.session?.id == session) block() }
        }
    }
    fun login(host: String, username: String, password: String) = action {
        check(data.session == null)
        signedIn(Api(origin(host)).login(username, password))
    }
    fun browser(host: String) = action {
        check(data.session == null)
        val pending = Pending(origin(host), verifier(), System.currentTimeMillis())
        persist(Snapshot(pending = pending))
        app.startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse(pending.url()))
            .addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
    fun callback(code: String?) = action {
        val pending = data.pending ?: return@action
        persist(Snapshot())
        require(code != null && Regex("[0-9a-f]{64}").matches(code) &&
            System.currentTimeMillis() - pending.issued in 0L..300000L)
        signedIn(Api(pending.origin).exchange(code, pending.verifier))
    }
    private fun signedIn(session: Session) {
        persist(Snapshot(session = session))
        synchronize()
    }

    fun logout() = action {
        val old = data.session
        clear()
        if (old != null) {
            try { Api(old.origin, old).logout() }
            catch (_: IOException) { ui.update { it.copy(problem = R.string.local_only) } }
        }
    }
    fun resume() = scope.launch {
        guarded {
            if (data.session != null && (data.edits.isNotEmpty() || System.currentTimeMillis() - data.lastRefresh > 300000))
                synchronize()
        }
    }
    fun refresh() = action { synchronize() }
    fun edit(vararg edits: Edit) = action {
        if (data.session == null) return@action
        val next = edits.fold(data) { snapshot, edit -> snapshot.edit(edit) }
        persist(next.copy(archived = next.archived.filter { it.id in next.profile.saved }))
        enqueueSync()
    }
    fun skipped(session: String?, ids: Set<String>) = action {
        if (session == null || data.session?.id != session) return@action
        val learned = data.learnFromSkips(ids, System.currentTimeMillis())
        if (learned !== data) persist(learned)
    }

    fun dwell(session: String?, topic: String, seconds: Long) = action {
        if (session == null || data.session?.id != session) return@action
        if (data.session == null || data.profile.paused || seconds < 3) return@action
        val now = System.currentTimeMillis()
        val score = (data.interest[topic]?.value(now) ?: 0.0) + seconds.coerceAtMost(90) / 30.0
        val next = data.interest + (topic to Interest(score.coerceAtMost(6.0), now))
        persist(data.copy(interest = next.entries.sortedByDescending { it.value.time }
            .take(100).associate { it.key to it.value }))
    }
    private var debounce: Job? = null
    private fun enqueueSync() {
        debounce?.cancel()
        debounce = scope.launch {
            delay(700)
            action { if (data.edits.isNotEmpty()) synchronize() }
        }
    }

    private fun synchronize() {
        val session = data.session ?: return
        val api = Api(session.origin, session)
        for (attempt in 1..3) {
            val remote = api.profile()
            val profile = merge(remote, data.edits, defaultLanguage)
            val (edition, tag) = api.edition(profile.language, data)
            val initialized = if (profile.initialized) profile else profile.copy(
                initialized = true, pins = profile.pins.ifEmpty { edition.defaultCountries })
            val proposed = payload(remote, initialized)
            val result = try {
                if (data.edits.isEmpty() && remote.profile != null && profile.initialized) remote
                else api.save(proposed)
            } catch (e: Failure) {
                if (e.code == "conflict" && attempt < 3) continue
                throw e
            }
            val merged = merge(result, emptyList(), defaultLanguage)
            if (edition === data.edition && tag == data.editionTag && merged == data.profile &&
                data.edits.isEmpty() && data.editionLanguage == profile.language) {
                // A 304 and identical profile need no write of the encrypted edition.
                ui.update { it.copy(snapshot = it.snapshot.copy(lastRefresh = System.currentTimeMillis())) }
                return
            }
            if (edition != data.edition || data.editionLanguage != profile.language) {
                ui.update { it.copy(answer = null, across = null) }
            }
            persist(data.copy(profile = merged, edits = emptyList(), archived = data.archivedFor(edition, merged),
                edition = edition, editionLanguage = profile.language, editionTag = tag, lastRefresh = System.currentTimeMillis()))
            return
        }
    }
    fun budget(limit: Int, automatic: Int) = action {
        val session = data.session ?: return@action
        val edition = data.edition ?: return@action
        val result = Api(session.origin, session).budget(limit, automatic)
        persist(data.copy(editionTag = null, edition = edition.copy(budget = result)))
    }
    fun sources(muted: List<String>) = action {
        val session = data.session ?: return@action
        Api(session.origin, session).sources(muted)
        ui.update { it.copy(answer = null, across = null) }
        // Once the server accepts a filter, a failed refresh must not
        // continue to show evidence excluded by that filter.
        data.edition?.let { edition ->
            val selection = edition.sources?.copy(muted = muted)
            val remaining = edition.events.filter { item -> item.sources.none { it.outlet in muted } }
            persist(data.copy(editionTag = null, edition = edition.copy(sources = selection, events = remaining),
                archived = data.archived.filter { item -> item.sources.none { it.outlet in muted } },
                lastRefresh = 0))
        }
        synchronize()
    }
    fun askAcross(question: String, token: String) = action {
        val session = data.session ?: return@action
        val edition = data.edition ?: return@action
        ui.update { it.copy(across = null) }
        val result = Api(session.origin, session).askAcross(data.editionLanguage, question.trim(), token)
        // Keep answers in memory only. Do not retain free-text queries or router credentials.
        persist(data.copy(editionTag = null, edition = edition.copy(budget = result.budget)))
        ui.update { it.copy(across = result) }
    }
    fun generate(story: Story, question: String, token: String) = action {
        val session = data.session ?: return@action
        val edition = data.edition ?: return@action
        val result = Api(session.origin, session).generate(story, data.editionLanguage, question, token)
        val events = edition.events.map {
            if (it.id == story.id && question.isBlank()) it.copy(claims = result.claims) else it
        }
        persist(data.copy(editionTag = null, edition = edition.copy(budget = result.budget, events = events)))
        ui.update { it.copy(answer = if (question.isBlank()) null else story.id to result.claims) }
    }

    fun quiet(hours: QuietHours) = action {
        if (data.session != null && hours.start in 0..23 && hours.end in 0..23 && hours.start != hours.end)
            persist(data.copy(quiet = hours))
    }

    fun notify(enabled: Boolean) = action {
        if (data.session == null) return@action
        persist(data.copy(notifications = enabled, announced = data.updates()))
        if (enabled) {
            val periodic = PeriodicWorkRequestBuilder<RefreshWorker>(3, TimeUnit.HOURS)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .build()
            work.enqueueUniquePeriodicWork("follow-ups", ExistingPeriodicWorkPolicy.UPDATE, periodic)
        } else {
            work.cancelUniqueWork("follow-ups")
            manager.cancel(1)
        }
    }
    @SuppressLint("MissingPermission")
    suspend fun background() = guarded {
        if (!data.notifications || data.session == null) return@guarded
        // Avoid waking the radio solely for a digest that would be suppressed.
        if (data.quiet.contains(java.time.LocalTime.now().hour)) return@guarded
        synchronize()
        // A refresh may have crossed the start of quiet hours.
        if (data.quiet.contains(java.time.LocalTime.now().hour)) return@guarded
        val updates = data.updates()
        if ((updates - data.announced).isNotEmpty() && manager.areNotificationsEnabled() &&
            (Build.VERSION.SDK_INT < 33 || app.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) ==
                PackageManager.PERMISSION_GRANTED)) {
            manager.createNotificationChannel(NotificationChannel("news", app.getString(R.string.updates),
                NotificationManager.IMPORTANCE_DEFAULT))
            val open = PendingIntent.getActivity(app, 0, Intent(app, MainActivity::class.java)
                .setAction("io.theficos.riscontro.UPDATES"),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            val config = android.content.res.Configuration(app.resources.configuration).apply {
                setLocale(Locale.forLanguageTag(data.profile.language))
            }
            val local = app.createConfigurationContext(config)
            manager.notify(1, Notification.Builder(app, "news").setSmallIcon(R.drawable.news)
                .setContentTitle(app.getString(R.string.app_name)).setContentText(local.getString(R.string.pending_count, updates.size))
                .setNumber(updates.size)
                .setVisibility(Notification.VISIBILITY_PRIVATE).setContentIntent(open).setAutoCancel(true).build())
        }
        if (updates.isEmpty()) manager.cancel(1)
        if (data.announced != updates) persist(data.copy(announced = updates))
    }
}

class RefreshWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork() = withContext(Dispatchers.IO) {
        if ((applicationContext as Riscontro).reader.background() || runAttemptCount >= 2)
            Result.success() else Result.retry()
    }
}
