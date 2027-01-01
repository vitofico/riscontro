package io.theficos.riscontro

import android.Manifest
import android.annotation.SuppressLint
import android.app.*
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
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

internal class Answer(val id: String, val version: Int, val language: String, val question: String, val claims: List<Claim>,
    val previous: List<Turn> = emptyList(), val background: List<Source>? = null, val fallback: Boolean = false,
    val reading: List<ReadingItem> = emptyList(), val article: Boolean = false,
    val sections: List<ReadingSection> = emptyList(), val coverage: String = "", val insufficient: Boolean = false, val receipt: String? = null) {
    val readingId = receipt ?: java.util.UUID.randomUUID().toString()
    fun turns() = previous + Turn(question, claims, background, fallback, reading, article, sections, coverage, insufficient)
    fun matches(story: Story, currentLanguage: String) =
        id == story.id && version == story.version && language == currentLanguage
    override fun toString() = "Answer(redacted)"
}

internal data class Screen(
    val snapshot: Snapshot = Snapshot(), val ready: Boolean = false, val foreground: Boolean = false,
    val problem: Int? = null, val across: Across? = null, val answer: Answer? = null,
    val retryEdits: List<Edit> = emptyList(),
    val progress: Int? = null,
    val archiveDeferred: Boolean = false,
    val previewId: java.util.UUID? = null,
    val preview: Answer? = null,
    val held: Edition? = null,
    val generating: Boolean = false
) {
    val busy get() = foreground || generating
    val visibleAnswer get() = preview ?: answer

    fun showPreview(id: java.util.UUID, draft: Answer): Screen =
        if (previewId == id) copy(preview = draft) else this

    fun finishReading(result: Answer): Screen = copy(answer = result, previewId = null,
        preview = preview?.takeIf { result.coverage != "single" && result.article && result.claims.isNotEmpty() &&
            it.id == result.id && it.version == result.version && it.language == result.language })
}

// A tap can arrive while a quiet profile sync holds the reader mutex.
// Reserve immediately, before the coroutine waits, so two taps cannot queue.
internal fun MutableStateFlow<Screen>.startGeneration(start: () -> Job): Job {
    val previous = getAndUpdate { if (it.busy) it else it.copy(generating = true) }
    if (previous.busy) return Job().apply { complete() }
    return start().also { job ->
        job.invokeOnCompletion { update { it.copy(generating = false) } }
    }
}

internal fun Array<out Edit>.needsForeground() = any { it.field != "read" }

internal val Screen.locked get() = problem == R.string.unlock_failed || problem == R.string.vault_key_missing ||
    problem == R.string.incompatible_snapshot || problem == R.string.storage_unavailable

// These states offer their own recovery actions, so their message has to stay.
internal fun Screen.canDismissProblem() = problem != null && !locked && problem != R.string.cleanup_failed

internal class Reader(
    private val app: Application,
    vaultFactory: () -> Vault = { Vault(app) },
    private val http: okhttp3.Call.Factory = defaultHttp
) {
    // Owned by the application reader so an activity recreation cannot
    // detach a picker result from its request. Never serialize the session.
    val quietSession = androidx.compose.runtime.mutableStateOf<QuietSession?>(null)
    val pendingExport = androidx.compose.runtime.mutableStateOf<ExportRequest?>(null)
    // Unsent questions and search terms survive an activity recreation in
    // memory only. Never write them to the vault or to saved instance state.
    val drafts = androidx.compose.runtime.mutableStateMapOf<String, String>()
    private val vault by lazy(vaultFactory)
    private val work by lazy { WorkManager.getInstance(app) }
    private val manager = app.getSystemService(NotificationManager::class.java)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val lock = Mutex()
    private val ui = MutableStateFlow(Screen())
    val state = ui.asStateFlow()
    private val data get() = ui.value.snapshot
    private fun api(session: Session) = Api(session.origin, session, http)
    private val defaultLanguage: String get() {
        val locales = app.resources.configuration.locales
        return systemLanguage(List(locales.size()) { locales[it].language })
    }

    private val cleanup by lazy { app.getSharedPreferences("reader_cleanup", Context.MODE_PRIVATE) }
    private var cleanupPending = false
    private var debounce: Job? = null
    private var debounceDue = 0L
    // The snapshot holds places or interests that the vault does not have yet.
    private var unsaved = false

    private val ready = scope.async { restore() }

    private fun restore() {
        try {
            if (cleanup.getBoolean("pending", false)) {
                clear()
                return
            }
            val projection = if (cleanup.getBoolean("sources_pending", false)) null else vault.currentEdition()
            val restored = (projection ?: vault.read()).withItalianCards()
            // A source update may have reached the server before our last
            // encrypted commit. Discard only the uncertain evidence on restart.
            val snapshot = if (cleanup.getBoolean("sources_pending", false)) {
                restored.withoutEvidence().also {
                    vault.write(it)
                    check(cleanup.edit().remove("sources_pending").commit())
                }
            } else restored.edition?.takeIf { restored.archived.isNotEmpty() }?.let {
                // Older caches may include a saved copy now represented by a live alias.
                restored.copy(archived = restored.archivedFor(it, restored.profile))
            } ?: restored
            val now = System.currentTimeMillis()
            when {
                (snapshot.session?.expires ?: Long.MAX_VALUE) <= now -> clear(R.string.expired)
                snapshot.pending?.validAt(now) == false -> clear(R.string.login_expired)
                else -> {
                    ui.update { it.copy(snapshot = snapshot.warmTopics(), archiveDeferred = projection != null, ready = true, problem = null) }
                    if (snapshot.session != null) scheduleEdition()
                    if (snapshot.notifications && snapshot.session != null) scheduleDigest()
                    if (snapshot.edits.isNotEmpty() && snapshot.session != null) scheduleEdits(ExistingWorkPolicy.KEEP)
                }
            }
        } catch (e: Exception) {
            Log.w("Riscontro", e.diagnostic())
            if (!ui.value.ready || data.session == null) {
                val reason = unlockProblem(e)
                ui.update { it.copy(ready = true, problem = reason) }
            }
        }
    }

    fun retryUnlock() = scope.launch {
        ready.await()
        lock.withLock {
            if (ui.value.locked) {
                ui.update { it.copy(foreground = true) }
                try { restore() } finally { ui.update { it.copy(foreground = false) } }
            }
        }
    }

    fun eraseUnavailable() = scope.launch {
        ready.await()
        lock.withLock {
            if (data.session == null && ui.value.locked) clear()
        }
    }

    private fun expired() = (data.session?.expires ?: Long.MAX_VALUE) <= System.currentTimeMillis()

    private fun clear(reason: Int? = null) {
        quietSession.value = null
        pendingExport.value = null
        drafts.clear()
        ui.value = Screen(ready = true, problem = reason)
        debounce?.cancel()
        debounce = null
        unsaved = false
        // Persist only a cleanup marker. Do not recover a signed-out account
        // after a process restart if the vault could not be erased.
        cleanupPending = true
        val cleared = attemptAll(
            { check(cleanup.edit().putBoolean("pending", true).commit()) },
            { manager.cancel(1) },
            { work.cancelUniqueWork("follow-ups") },
            { work.cancelUniqueWork("morning-digest") },
            { work.cancelUniqueWork("profile-edits") },
            { work.cancelUniqueWork("edition-refresh") },
            { check(app.listeningPreferences().edit().clear().commit()) },
            { vault.erase() }
        )
        if (cleared && attemptAll({ check(cleanup.edit().remove("pending").remove("sources_pending").commit()) })) {
            cleanupPending = false
        } else {
            ui.update { it.copy(problem = R.string.cleanup_failed) }
        }
    }

    private fun persist(value: Snapshot, refreshed: Boolean = false, quiet: Boolean = false) {
        check(!ui.value.archiveDeferred)
        val old = data
        val cleared = old.profile.clearAt != value.profile.clearAt
        val current = if (cleared) value.copy(checkpoints = value.checkpoints.filterValues { it.at > (value.profile.clearAt ?: 0L) },
            interest = emptyMap()) else value
        vault.write(current)
        if (unsaved) {
            unsaved = false
            if (current.edits.isNotEmpty()) scheduleEdits()
        }
        current.warmTopics()
        if (cleared || old.profile.retention != current.profile.retention || old.profile.paused != current.profile.paused)
            ui.update { it.copy(answer = null, preview = null, previewId = null, across = null) }
        ui.update { screen ->
            val browsing = visible && (screen.held != null || android.os.SystemClock.elapsedRealtime() > openingUntil)
            screen.commitEdition(current, refreshed, quiet && (browsing || reading))
        }
        if (value.notifications && old.announced.isNotEmpty() &&
            (value.profile != old.profile || value.edition !== old.edition)) {
            val updates = value.updates()
            if (updates.isEmpty()) manager.cancel(1)
            else if (updates.size < old.updates().size && old.announced.containsAll(updates) &&
                manager.activeNotifications.any { it.id == 1 }) {
                postDigest(updates, silent = true)
            }
        }
    }

    // Reading changes the place and the interests every few seconds, and a write
    // encrypts the whole edition. Show them at once and write them with the next
    // save, before a request, on leaving the app or after 15 seconds.
    private fun hold(value: Snapshot) {
        check(!ui.value.archiveDeferred)
        ui.update { it.copy(snapshot = value) }
        unsaved = true
        if (visible) enqueueSync(15_000L)
        else {
            store()
            enqueueSync()
        }
    }

    private fun store() { if (unsaved) persist(data) }

    fun loadArchive() = action(foreground = false) {}

    private fun hydrate() {
        if (!ui.value.archiveDeferred) return
        val full = vault.read().withItalianCards()
        check(full.session == data.session)
        val restored = full.edition?.let { full.copy(archived = full.archivedFor(it, full.profile)) } ?: full
        ui.update { it.copy(snapshot = restored.warmTopics(), archiveDeferred = false) }
    }

    private suspend fun guarded(foreground: Boolean = true, hydrateFirst: Boolean = true,
        quietOffline: Boolean = false, block: suspend () -> Unit): Boolean {
        ready.await()
        return lock.withLock {
            if (ui.value.locked) return@withLock false
            if (cleanupPending) {
                clear()
                if (cleanupPending) return@withLock false
            }
            if (expired()) {
                clear(R.string.expired)
                return@withLock false
            }
            if (foreground) ui.update { it.copy(foreground = true) }
            try {
                if (hydrateFirst) hydrate()
                block()
                true
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w("Riscontro", e.diagnostic())
                val error = when {
                    e is Failure && data.session != null && e.invalidatesSession() -> {
                        clear(R.string.expired)
                        ui.value.problem ?: R.string.expired
                    }
                    else -> e.messageId()
                }
                if (!(quietOffline && error in quietProblems && data.edition != null))
                    ui.update { it.copy(problem = error) }
                false
            } finally { if (foreground) ui.update { it.copy(foreground = false) } }
        }
    }

    // Discard delayed taps and lifecycle callbacks if the account changed while queued.
    private fun action(foreground: Boolean = true, block: suspend () -> Unit): Job {
        val session = data.session?.id
        return scope.launch {
            guarded(foreground) {
                if (data.session?.id == session) {
                    if (foreground) ui.update { it.copy(problem = null) }
                    block()
                }
            }
        }
    }
    fun login(host: String, username: String, password: String) = action {
        check(data.session == null)
        signedIn(Api(origin(host), http = http).login(username, password))
    }
    fun browser(host: String) = action {
        check(data.session == null)
        val pending = Pending(origin(host), verifier(), System.currentTimeMillis())
        persist(Snapshot(pending = pending))
        try {
            app.startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse(pending.url()))
                .addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (e: RuntimeException) {
            clear()
            throw e
        }
    }
    fun dismissProblem() = ui.update { if (it.canDismissProblem()) it.copy(problem = null) else it }

    // Requests sent outside the reader lock report a revoked session here.
    suspend fun research(session: Session, language: String, query: String, sourceLanguage: String, id: String?) =
        withContext(Dispatchers.IO) { api(session).research(language, query, sourceLanguage, id) }

    fun rejected(session: Session, failure: Failure) = action(foreground = false) {
        if (data.session == session && failure.invalidatesSession()) throw failure
    }

    fun callback(code: String?, refused: Boolean) = action {
        val pending = data.pending ?: run {
            if (data.session == null) ui.update { it.copy(problem = R.string.login_here) }
            return@action
        }
        when (val problem = pending.callbackProblem(code, refused, System.currentTimeMillis())) {
            null -> {
                persist(Snapshot())
                signedIn(Api(pending.origin, http = http).exchange(requireNotNull(code), pending.verifier))
            }
            R.string.login_expired -> clear(problem)
            else -> ui.update { it.copy(problem = problem) }
        }
    }
    private fun signedIn(session: Session) {
        persistSession(session, { persist(it) }) { api(it).logout() }
        scheduleEdition()
        synchronize()
    }

    // Clearing the device loses the edits that wait for a sync, such as the last
    // place. Send them once. Signing out must not wait longer for a bad network.
    private suspend fun sendLast(session: Session, snapshot: Snapshot) {
        val sending = scope.launch {
            runCatching { runInterruptible { api(session).syncProfile(snapshot, defaultLanguage) } }
        }
        withTimeoutOrNull(3000L) { sending.join() }
        sending.cancel()
    }

    fun logout() = action {
        val old = data.session
        if (old != null && data.edits.isNotEmpty()) sendLast(old, data)
        clear()
        if (old != null) {
            try { api(old).logout() }
            catch (e: IOException) {
                // A session the server no longer knows needs no further revocation.
                if (!(e is Failure && e.invalidatesSession())) ui.update { it.copy(problem = R.string.local_only) }
            }
        }
    }
    @Volatile private var visible = false
    @Volatile var reading = false
    @Volatile private var openingUntil = 0L

    // A quick result can replace the cached front page only before the reader
    // starts interacting. Scrolling, opening a story or using a filter ends that window.
    fun interacted() { openingUntil = 0L }

    fun showUpdates() = ui.update { it.revealEdition() }

    fun leave() {
        visible = false
        if (!reading) showUpdates()
        scope.launch {
            guarded(foreground = false, hydrateFirst = false) {
                store()
                if (debounce?.isActive == true) enqueueSync(0L)
            }
        }
    }

    fun resume(): Job {
        if (!visible && !reading) openingUntil = android.os.SystemClock.elapsedRealtime() + 1500L
        visible = true
        return scope.launch { refreshIfDue(opening = true) }
    }

    // Only the passive, read-only path runs outside the reader lock. Account
    // mutations and conflict resolution stay serialized. An obsolete reply
    // cannot reinstate old settings, sources, credentials or reading progress.
    private val passive = Mutex()
    private suspend fun refreshIfDue(opening: Boolean): Boolean = passive.withLock {
        ready.await()
        val cached = data.edition != null
        var candidate: Snapshot? = null
        val prepared = guarded(foreground = opening && !cached, hydrateFirst = false, quietOffline = cached) {
            val now = System.currentTimeMillis()
            if (data.pending?.validAt(now) == false) clear(R.string.login_expired)
            else if (opening && data.session != null && data.followSystem == true && data.profile.language != defaultLanguage) {
                hydrate()
                persist(data.withSystemLanguage(defaultLanguage))
                ui.update { it.copy(answer = null, preview = null, previewId = null, across = null) }
                synchronize(quiet = cached)
            } else if (data.needsRefresh(now) || data.missingEdition()) {
                hydrate()
                if (data.edits.isEmpty() && !data.missingEdition()) candidate = data
                else synchronize(editsOnly = true, quiet = !opening || cached)
            }
        }
        val base = candidate ?: return@withLock prepared
        val session = requireNotNull(base.session)
        val reply = runCatching {
            val api = api(session)
            val preferences = api.profile().existingPreferences(base, defaultLanguage)
            currentCoroutineContext().ensureActive()
            preferences?.takeIf { data.session == session }?.let { it to api.edition(it.profile.language, base) }
        }
        currentCoroutineContext().ensureActive()
        guarded(foreground = false, hydrateFirst = false, quietOffline = true) {
            if (data.session != session) return@guarded
            val failure = reply.exceptionOrNull()
            if (failure is Failure && failure.invalidatesSession()) throw failure
            if (!data.acceptsRefresh(base)) return@guarded
            val result = reply.getOrThrow()
            if (result == null) {
                // A reset or uninitialized remote profile requires the normal write path.
                synchronize(quiet = true)
            } else {
                val (preferences, transfer) = result
                val (edition, tag) = transfer
                acceptEdition(preferences.profile, preferences.followSystem, edition, tag, quiet = true)
            }
        }
    }

    fun preferMultiple(enabled: Boolean) = action {
        if (data.session != null && enabled != data.multipleFirst) persist(data.copy(multipleFirst = enabled))
    }

    fun useSystemLanguage() = action {
        if (data.session == null) return@action
        persist(data.withSystemLanguage(defaultLanguage))
        ui.update { it.copy(answer = null, preview = null, previewId = null, across = null) }
        synchronize()
    }

    // The picker creates the file before anything is written and can also
    // return an earlier export. Remove only a file that was still empty.
    private fun emptyDocument(uri: android.net.Uri) = runCatching {
        app.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.SIZE), null, null, null)?.use {
            it.moveToFirst() && !it.isNull(0) && it.getLong(0) == 0L
        }
    }.getOrNull() == true

    private fun deleteDocument(uri: android.net.Uri) {
        runCatching { android.provider.DocumentsContract.deleteDocument(app.contentResolver, uri) }
    }

    fun discardExport(uri: android.net.Uri) = scope.launch { if (emptyDocument(uri)) deleteDocument(uri) }

    fun exportSaved(request: ExportRequest, uri: android.net.Uri, done: (Boolean) -> Unit) = scope.launch {
        val empty = emptyDocument(uri)
        var written = false
        guarded {
            val current = data
            val edition = current.edition ?: return@guarded
            val stories = current.resolveExport(request) ?: return@guarded
            try {
                val html = offlineEdition(stories, edition.events + current.archived, request.language, edition.live)
                val output = app.contentResolver.openOutputStream(uri, "wt") ?: return@guarded
                writeExport(output, html)
            } catch (_: IOException) {
                return@guarded
            } catch (_: SecurityException) {
                return@guarded
            }
            written = true
            persist(current.copy(exportedVersions = current.recordExport(stories)))
        }
        if (!written && empty) deleteDocument(uri)
        withContext(Dispatchers.Main) { done(written) }
    }

    @Volatile private var download: okhttp3.Call? = null
    fun stopDownload() { download?.cancel() }
    fun refresh() = action {
        showUpdates()
        synchronize()
    }
    private val positions = mutableMapOf<Pair<String,String>,Edit>()
    private val positionJobs = mutableMapOf<String,Job>()
    fun edit(vararg edits: Edit): Job {
        if (edits.isEmpty() || edits.needsForeground()) return saveChanges(*edits)
        val session = data.session?.id ?: return Job().apply { complete() }
        synchronized(positions) {
            for (edit in edits) positions[session to edit.key] = edit
            positionJobs[session]?.let { return it }
            val job = scope.launch(start=CoroutineStart.LAZY) {
                delay(120)
                val batch = synchronized(positions) {
                    val pending=positions.filterKeys { it.first == session }.values.toTypedArray()
                    positions.keys.removeAll { it.first == session }
                    positionJobs.remove(session)
                    pending
                }
                if (batch.isNotEmpty()) saveChanges(*batch, expected=session).join()
            }
            positionJobs[session]=job
            job.start()
            return job
        }
    }
    private fun saveChanges(vararg edits:Edit, expected:String?=null) = action(foreground = edits.isEmpty() || edits.needsForeground()) {
        if (expected!=null && (expected!=data.session?.id || data.profile.paused)) return@action
        if (data.session == null) return@action
        val pending = ui.value.retryEdits + edits
        val next = pending.fold(data) { snapshot, edit -> snapshot.edit(edit) }
        try {
            persist(if (next.profile.saved == data.profile.saved) next
                else next.copy(archived = next.archived.filter { it.saved(next.profile) }))
        } catch (failure: UnsavedSnapshot) {
            ui.update { it.copy(retryEdits = pending) }
            throw failure
        }
        ui.update { it.copy(retryEdits = emptyList()) }
        scheduleEdits()
        // The reader waits for the edition in the language just chosen.
        if (pending.any { it.field == "language" } && data.missingEdition()) synchronize()
        else enqueueSync()
    }
    fun unsave(story: Story) = edit(*(story.aliases + story.id).map { Edit("saved", it, false) }.toTypedArray())

    fun saveCheckpoint(session: String, story: Story, point: Checkpoint) = action(foreground = false) {
        if (data.session?.id != session) return@action
        val updated = data.checkpoint(story, point)
        if (updated === data) return@action
        if (updated.profile.retention == 0 || point.article != null && point.receipt == null) {
            hold(updated)
            return@action
        }
        val place = Place(point.at, point.version, point.paragraph, point.receipt)
        hold(updated.edit(Edit("place", story.id, place = place)))
    }

    fun question(session:String?, q:FollowedQuestion, enabled:Boolean) = action(foreground = false) {
        if (session == null || data.session?.id != session) return@action
        val next = data.withQuestion(q, enabled)
        if (next != data) persist(next)
    }

    fun skipped(session: String?, ids: Set<String>) = action(foreground = false) {
        if (session == null || data.session?.id != session) return@action
        val learned = data.learnFromSkips(ids, System.currentTimeMillis())
        if (learned !== data) hold(learned)
    }

    fun dwell(session: String?, topic: String, seconds: Long) = action(foreground = false) {
        if (session == null || data.session?.id != session) return@action
        if (data.session == null || data.profile.paused || seconds < 3) return@action
        val now = System.currentTimeMillis()
        val score = (data.interest[topic]?.value(now) ?: 0.0) + seconds.coerceAtMost(90) / 30.0
        val next = data.interest + (topic to Interest(score.coerceAtMost(6.0), now))
        hold(data.copy(interest = next.entries.sortedByDescending { it.value.time }
            .take(100).associate { it.key to it.value }))
    }
    // A connected worker survives process death, independently of digest consent.
    private fun scheduleEdits(policy: ExistingWorkPolicy = ExistingWorkPolicy.REPLACE) {
        work.enqueueUniqueWork("profile-edits", policy,
            OneTimeWorkRequestBuilder<ProfileWorker>()
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .setInitialDelay(15, TimeUnit.SECONDS).build())
    }

    suspend fun flushEdits() = guarded(foreground = false, quietOffline = true) {
        if (data.session != null && data.edits.isNotEmpty()) synchronize(editsOnly = true)
    }

    private fun enqueueSync(wait: Long = 700L) {
        val due = android.os.SystemClock.elapsedRealtime() + wait
        if (debounce?.isActive == true && debounceDue <= due) return
        val expectedSession = data.session?.id ?: return
        debounce?.cancel()
        debounceDue = due
        debounce = scope.launch {
            delay(wait)
            guarded(foreground = false, quietOffline = true) {
                if (data.session?.id == expectedSession) {
                    debounce = null
                    store()
                    if (data.edits.isNotEmpty()) synchronize(editsOnly = true)
                }
            }
        }
    }

    private fun synchronize(editsOnly: Boolean = false, quiet: Boolean = editsOnly) {
        val session = data.session ?: return
        store()
        val api = if (quiet) api(session) else Api(session.origin, session, http,
            progress = { value -> ui.update { it.copy(progress = value) } },
            active = { call ->
                download = call
                ui.update { it.copy(progress = if (call == null) null else -1) }
            })
        val (merged, initial, conflicted, system) = api.syncProfile(data, defaultLanguage)
        if (editsOnly && !conflicted && initial == null && data.canReuseEdition(merged, System.currentTimeMillis())) {
            persist(data.copy(profile = merged, followSystem = system, edits = emptyList(), archived = data.archived.filter { it.saved(merged) }))
            ui.update { it.copy(problem = null) }
            return
        }
        val (edition, tag) = try {
            initial ?: api.edition(merged.language, data)
        } catch (e: Exception) {
            // The profile ack is final even when the subsequent edition GET
            // fails. Replaying a confirmed edit later could undo a web change.
            if (data.edits.isNotEmpty() && !(e is Failure && e.invalidatesSession())) {
                persist(data.copy(profile = merged, followSystem = system, edits = emptyList(), lastRefresh = 0,
                    archived = data.archived.filter { it.saved(merged) }))
            }
            throw e
        }
        acceptEdition(merged, system, edition, tag, quiet)
    }

    private fun acceptEdition(merged: Profile, system: Boolean, edition: Edition, tag: String?, quiet: Boolean) {
        if (edition === data.edition && tag == data.editionTag && merged == data.profile && system == data.followSystem &&
            data.edits.isEmpty() && data.editionLanguage == merged.language) {
            persist(data.copy(lastRefresh = System.currentTimeMillis()), refreshed = true, quiet = quiet)
            ui.update { it.copy(problem = null) }
            return
        }
        persist(data.copy(profile = merged, followSystem = system, edits = emptyList(), archived = data.archivedFor(edition, merged),
            edition = edition, editionLanguage = merged.language, editionTag = tag, lastRefresh = System.currentTimeMillis(),
            lastDownload = if (edition === data.edition) data.lastDownload else System.currentTimeMillis()),
            refreshed = true, quiet = quiet)
        if (cleanup.getBoolean("sources_pending", false)) {
            check(cleanup.edit().remove("sources_pending").commit())
        }
        ui.update { it.copy(problem = null) }
    }
    fun budget(limit: Int, automatic: Int) = action {
        val session = data.session ?: return@action
        val edition = data.edition ?: return@action
        store()
        val result = api(session).budget(limit, automatic)
        persist(data.withLocalEdition(edition.copy(budget = result)))
    }
    fun sources(muted: List<String>) = action {
        val session = data.session ?: return@action
        store()
        check(cleanup.edit().putBoolean("sources_pending", true).commit())
        val before = data
        val filtered = before.excluding(muted)
        ui.update { it.copy(answer = null, preview = null, previewId = null, across = null) }
        try {
            api(session).sources(muted)
            persist(filtered)
            check(cleanup.edit().remove("sources_pending").commit())
        } catch (e: Exception) {
            // The server may have committed the update even if a response
            // was lost. Keep the safe subset until an unconditional refresh.
            ui.update { it.copy(snapshot = before.excluding(muted, confirmed = false), held = null) }
            manager.cancel(1)
            throw e
        }
        synchronize()
    }
    suspend fun saved(story: Story, snapshot: Snapshot): Answer? {
        val session = snapshot.session ?: return null
        val language = snapshot.editionLanguage
        val result = withContext(Dispatchers.IO) {
            runCatching { api(session).saved(story, language) }.getOrNull()
        } ?: return null
        if (result.version != story.version || result.receipt == null || !data.canDispatch(snapshot) ||
            data.profile.paused || data.profile.retention == 0 || snapshot.profile.clearAt != data.profile.clearAt) return null
        return Answer(story.id, story.version, language, "", result.claims, background = result.background,
            article = true, sections = result.sections, coverage = result.coverage, receipt = result.receipt)
    }
    fun reopen(answer: Answer) = ui.update {
        if (it.busy || it.snapshot.profile.paused || it.snapshot.profile.retention == 0) it else it.finishReading(answer)
    }

    // A model can take more than a minute. Hold the reader lock only to check
    // the request and to commit its reply, so saves and follows never wait for it.
    private fun <T> infer(requested: Snapshot, call: (Api) -> T, budget: (T) -> Budget, prepare: () -> Unit = {},
        update: Snapshot.(T) -> Snapshot = { this }, show: (T) -> Unit): Job = ui.startGeneration {
        scope.launch {
            val session = requested.session ?: return@launch
            var accepted = false
            guarded(foreground = false) {
                if (data.session != session) return@guarded
                ui.update { it.copy(problem = null) }
                require(data.canDispatch(requested))
                prepare()
                accepted = true
            }
            if (!accepted) return@launch
            val reply = runCatching { call(api(session)) }
            guarded(foreground = false) {
                if (data.session != session) return@guarded
                if (reply.exceptionOrNull() is java.io.InterruptedIOException) throw InferenceTimeout()
                val result = reply.getOrThrow()
                // Saves and refreshes may have replaced the edition meanwhile.
                val spent = data.edition?.let { data.withLocalEdition(it.copy(budget = budget(result))) } ?: data
                val current = data.canDispatch(requested)
                persist(if (current) spent.update(result) else spent)
                if (current) show(result)
            }
        }
    }

    fun changes(story: Story, earlier: Cursor, token: String, show: (List<Claim>) -> Unit): Job {
        val requested = data
        return infer(requested, { it.changes(story, requested.editionLanguage, earlier, token) }, { it.budget }) { result ->
            scope.launch(Dispatchers.Main) { show(result.claims) }
        }
    }
    fun askAcross(question: String, token: String, days: Int = 0): Job {
        require(validQuestion(question))
        val requested = data
        return infer(requested, { it.askAcross(requested.editionLanguage, question.trim(), token, days) }, { it.budget },
            prepare = { ui.update { it.copy(across = null) } }) { result ->
            // Keep answers in memory only. Do not retain free-text queries or router credentials.
            ui.update { it.copy(across = result) }
        }
    }
    fun compare(story: Story, token: String) = generate(story, null, token)

    fun forgetStyle(story: Story) = action {
        persist(data.copy(readingChoices = data.readingChoices - story.readingTopic()))
    }

    fun clearConversation() = ui.update { it.copy(answer = null, preview = null, previewId = null) }
    fun openUpdate() = ui.update { if (it.previewId == null) it.copy(preview = null) else it }

    private fun watchReading(api: Api, id: java.util.UUID, story: Story, language: String, question: String) = scope.launch {
        while (isActive && ui.value.previewId == id) {
            delay(1500)
            if (ui.value.previewId != id) return@launch
            val status = try { api.preview(id) } catch (_: IOException) { return@launch }
                catch (_: IllegalArgumentException) { return@launch }
            if (!status.retrying) continue
            val first = status.article ?: return@launch
            if (first.version != story.version || first.coverage != "single" || first.claims.isEmpty()) return@launch
            val draft = Answer(story.id, story.version, language, question, first.claims,
                background = first.background, article = true, coverage = first.coverage)
            ui.update { it.showPreview(id, draft) }
            return@launch
        }
    }
    fun clearAcross() = ui.update { it.copy(across = null) }

    fun ask(story: Story, question: String, token: String, article: ArticleRequest? = null, web: Boolean = false): Job {
        require(validQuestion(question))
        return generate(story, question, token, article, web)
    }

    private fun generate(story: Story, question: String?, token: String, article: ArticleRequest? = null, web: Boolean = false): Job {
        val requested = data
        val language = requested.editionLanguage
        val temporary = question != null && story.id.startsWith("research-") && story.hasAiSource
        val previous = ui.value.answer?.takeIf {
            article == null && question != null && it.matches(story, language)
        }?.turns().orEmpty().takeLast(9)
        val id = if (requested.edition?.live == true && requested.edition.managed && web && question != null &&
            article != null && article.sources == null && !article.quick) java.util.UUID.randomUUID() else null
        var poll: Job? = null
        return infer(requested, { it.generate(story, language, question, token, readingOptions(article, previous, web), id) }, { it.budget },
            prepare = {
                val edition = requireNotNull(data.edition)
                require(!story.insufficient && (temporary || edition.events.any {
                    it.id == story.id && it.version == story.version && (!edition.live || it.hasAiSource)
                }))
                if (id != null) {
                    ui.update { it.copy(previewId = id, preview = null) }
                    poll = watchReading(api(requireNotNull(requested.session)), id, story, language, requireNotNull(question))
                }
            },
            update = { result ->
                val next = if (question != null || edition == null) this else copy(edition = edition.copy(events = edition.events.map {
                    if (it.id == story.id && it.version == story.version) it.copy(claims = result.claims) else it
                }))
                if (!temporary && !result.insufficient && article != null && result.claims.isNotEmpty()) next.learnStyle(story, article) else next
            }) { result ->
            // The page may still show the version that was asked about while a newer edition waits.
            if (!temporary && ui.value.displayed().snapshot.edition?.events.orEmpty().none { it.id == story.id && it.version == story.version })
                throw Failure(409, "stale")
            if (question != null) ui.update {
                it.finishReading(Answer(story.id, story.version, language, question, result.claims, previous,
                    result.background.takeIf { web && !(temporary && article != null && it.isEmpty()) },
                    result.reading_fallback, result.source_reading, article = article != null,
                    sections = result.sections, coverage = result.coverage, insufficient = result.insufficient, receipt = result.receipt))
            }
        }.also { job ->
            job.invokeOnCompletion {
                poll?.cancel()
                if (id != null) ui.update { if (it.previewId == id) it.copy(previewId = null, preview = null) else it }
            }
        }
    }

    fun correctionsOnly(enabled: Boolean) = action {
        if (data.session != null) {
            persist(data.copy(correctionsOnly = enabled))
            manager.cancel(1)
        }
    }

    fun quiet(hours: QuietHours) = action {
        if (data.session != null && hours.start in 0..23 && hours.end in 0..23 && hours.start != hours.end) {
            persist(data.copy(quiet = hours))
            // A digest already waiting follows the new hours, or leaves now if they are over.
            if (digestStates().any { !it.isFinished })
                enqueueDigest(hours.delayUntilEnd(java.time.ZonedDateTime.now()) ?: 0L, ExistingWorkPolicy.REPLACE)
        }
    }

    fun notify(enabled: Boolean) = action {
        if (data.session == null) return@action
        val updated = data.notificationsEnabled(enabled)
        if (updated !== data) persist(updated)
        if (enabled) {
            scheduleDigest()
        } else {
            work.cancelUniqueWork("morning-digest")
            work.cancelUniqueWork("follow-ups")
            manager.cancel(1)
        }
    }

    private fun scheduleEdition() {
        val periodic = PeriodicWorkRequestBuilder<EditionWorker>(30, TimeUnit.MINUTES)
            .setInitialDelay(30, TimeUnit.MINUTES)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED)
                .setRequiresBatteryNotLow(true).build())
            .build()
        work.enqueueUniquePeriodicWork("edition-refresh", ExistingPeriodicWorkPolicy.KEEP, periodic)
    }

    suspend fun warm() = refreshIfDue(opening = false)

    private fun scheduleDigest() {
        digestContext()
        val periodic = PeriodicWorkRequestBuilder<RefreshWorker>(3, TimeUnit.HOURS)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        work.enqueueUniquePeriodicWork("follow-ups", ExistingPeriodicWorkPolicy.KEEP, periodic)
    }

    private fun digestContext(): Context {
        val config = android.content.res.Configuration(app.resources.configuration).apply {
            if (data.profile.language in languages) setLocale(Locale.forLanguageTag(data.profile.language))
        }
        val local = app.createConfigurationContext(config)
        manager.createNotificationChannel(NotificationChannel("news", local.getString(R.string.updates),
            NotificationManager.IMPORTANCE_DEFAULT).apply {
            description = local.getString(R.string.digest_description)
        })
        return local
    }

    @SuppressLint("MissingPermission")
    private fun postDigest(updates: Set<String>, silent: Boolean): Boolean {
        val count = updates.size
        val key = receiptKey(data.session?.id ?: return false, updates)
        // The system can outlive our process between notify and the vault commit.
        if (manager.alreadyDelivered(1, key)) return true
        if (!manager.areNotificationsEnabled() ||
            (Build.VERSION.SDK_INT >= 33 && app.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
                PackageManager.PERMISSION_GRANTED)) return false
        val local = digestContext()
        val channel = manager.getNotificationChannel("news") ?: return false
        if (channel.importance == NotificationManager.IMPORTANCE_NONE) return false
        val open = PendingIntent.getActivity(app, 0, Intent(app, MainActivity::class.java)
            .setAction("io.theficos.riscontro.UPDATES"),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        manager.notify(1, Notification.Builder(app, "news").setSmallIcon(R.drawable.news)
            .setContentTitle(local.getString(R.string.app_name)).setContentText(local.getString(R.string.pending_count, count))
            .addExtras(android.os.Bundle().apply { putString("receipt", key) })
            .setNumber(count).setOnlyAlertOnce(silent)
            .setVisibility(Notification.VISIBILITY_PRIVATE).setContentIntent(open).setAutoCancel(true).build())
        return true
    }

    private fun deferDigest(): Boolean {
        val delay = data.quiet.delayUntilEnd(java.time.ZonedDateTime.now()) ?: return false
        // The digest itself can be what is running now. KEEP would then ignore the new time.
        val rerun = digestStates().filterNot { it.isFinished }.let { it.isNotEmpty() && it.all { state -> state == WorkInfo.State.RUNNING } }
        enqueueDigest(delay, if (rerun) ExistingWorkPolicy.APPEND_OR_REPLACE else ExistingWorkPolicy.KEEP)
        return true
    }

    private fun digestStates() = work.getWorkInfosForUniqueWork("morning-digest").get().map { it.state }

    private fun enqueueDigest(delay: Long, policy: ExistingWorkPolicy) {
        val request = OneTimeWorkRequestBuilder<RefreshWorker>()
            .setInitialDelay(delay, TimeUnit.MILLISECONDS)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        work.enqueueUniqueWork("morning-digest", policy, request)
    }

    suspend fun background() = guarded(foreground = false, quietOffline = true) {
        if (!data.notifications || data.session == null) return@guarded
        if (deferDigest()) return@guarded
        if (data.needsRefresh(System.currentTimeMillis()) || data.missingEdition())
            synchronize(editsOnly = true)
        // A refresh may have crossed the start of quiet hours.
        if (deferDigest()) return@guarded
        val updates = data.updates()
        val announced = deliveredIds(data.currentReceipts(), updates) { postDigest(updates, silent = false) }
        if (updates.isEmpty()) manager.cancel(1)
        if (data.announced != announced) persist(data.copy(announced = announced))
    }
}

class EditionWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork() = withContext(Dispatchers.IO) {
        // A missed refresh can wait until the next open or scheduled run.
        (applicationContext as Riscontro).reader.warm()
        Result.success()
    }
}

class RefreshWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork() = withContext(Dispatchers.IO) {
        if ((applicationContext as Riscontro).reader.background() || runAttemptCount >= 2)
            Result.success() else Result.retry()
    }
}


internal fun Snapshot.canReuseEdition(merged: Profile, now: Long) =
    edition != null && merged.language == editionLanguage && lastRefresh > 0 && now - lastRefresh in 0L..REFRESH_INTERVAL_MS

class ProfileWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork() = withContext(Dispatchers.IO) {
        if ((applicationContext as Riscontro).reader.flushEdits()) Result.success()
        else if (runAttemptCount >= 5) Result.failure() else Result.retry()
    }
}

internal fun Snapshot.canDispatch(requested: Snapshot) =
    session != null && session == requested.session && editionLanguage == profile.language &&
        requested.editionLanguage == requested.profile.language && requested.editionLanguage == editionLanguage
