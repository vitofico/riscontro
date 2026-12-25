package io.theficos.riscontro

import android.Manifest
import android.app.NotificationManager
import android.provider.Settings as AndroidSettings
import androidx.compose.runtime.saveable.rememberSaveable
import android.content.Intent
import android.content.res.Configuration
import android.content.res.Resources
import androidx.annotation.StringRes
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.*
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.*
import java.util.Locale

// Keep the Activity as LocalContext so permission launchers and browser
// intents remain available. Dialogs also inherit this reader-specific locale.
internal val ReaderResources = staticCompositionLocalOf<Resources> { error("Missing ReaderLanguage") }

@Composable
internal fun ReaderLanguage(language: String, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val configuration = LocalConfiguration.current
    val resources = remember(context, configuration, language) {
        val chosen = language.takeIf { it in languages } ?: systemLanguage(
            List(configuration.locales.size()) { configuration.locales[it].language })
        context.createConfigurationContext(
            Configuration(configuration).apply { setLocale(Locale.forLanguageTag(chosen)) }
        ).resources
    }
    CompositionLocalProvider(ReaderResources provides resources, content = content)
}

@Composable
internal fun tr(@StringRes id: Int, vararg args: Any): String {
    val resources = ReaderResources.current
    return if (args.isEmpty()) resources.getString(id) else resources.getString(id, *args)
}

class MainActivity : ComponentActivity() {
    private var inbox by mutableIntStateOf(0)
    private val reader get() = (application as Riscontro).reader
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        handle(intent)
        setContent {
            val screen by reader.state.collectAsStateWithLifecycle()
            ReaderLanguage(if (screen.snapshot.followSystem == true) "" else screen.snapshot.profile.language) {
                ReaderTheme {
                    Surface(Modifier.fillMaxSize()) {
                        Column(Modifier.safeDrawingPadding().imePadding()) {
                            if (screen.busy || !screen.ready) LinearProgressIndicator(Modifier.fillMaxWidth())
                            screen.problem?.let {
                                Text(tr(it), Modifier.padding(horizontal = 16.dp, vertical = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
                                    color = MaterialTheme.colorScheme.error)
                            }
                            if (screen.ready) key(screen.snapshot.session?.id) {
                                if (screen.locked) {
                                    var reset by remember { mutableStateOf(false) }
                                    if (reset) ConfirmAction(R.string.erase_warning, R.string.reset_device, { reset = false }) {
                                        reset = false
                                        reader.eraseUnavailable()
                                    }
                                    TextButton({ reset = true }, enabled = !screen.busy) { Text(tr(R.string.reset_device)) }
                                    Button({ reader.retryUnlock() }, enabled = !screen.busy) { Text(tr(R.string.unlock_retry)) }
                                } else if (screen.snapshot.session == null) SignIn(reader, screen)
                                else Newspaper(reader, screen, inbox) { inbox = 0 }
                            }
                        }
                    }
                }
            }
        }
    }
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }
    override fun onResume() {
        super.onResume()
        reader.resume()
    }
    private fun handle(intent: Intent) {
        if (intent.action == "io.theficos.riscontro.UPDATES") {
            inbox++
            intent.action = null
        }
        val uri = intent.data ?: return
        if (intent.action == Intent.ACTION_VIEW && uri.scheme == "riscontro" &&
            uri.encodedAuthority == "auth" && uri.path == "/callback") {
            reader.callback(uri.getQueryParameters("code").singleOrNull())
            intent.data = null
        }
    }
}

@Composable
private fun Masthead() {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Image(painterResource(R.drawable.mark), null, Modifier.size(32.dp))
        Spacer(Modifier.width(8.dp))
        Text("Riscontro", style = MaterialTheme.typography.headlineMedium)
    }
}

@Composable
private fun SignIn(reader: Reader, screen: Screen) {
    var savedOrigin by rememberSaveable { mutableStateOf(screen.snapshot.pending?.origin.orEmpty()) }
    var server by remember { mutableStateOf(savedOrigin) }
    var name by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    val destination = remember(server) { runCatching { origin(server) }.getOrNull() }
    val valid = destination != null
    LifecycleResumeEffect(Unit) { onPauseOrDispose { password = "" } }
    val canLogin = valid && !screen.busy && name.isNotBlank() && password.isNotEmpty()
    fun login() {
        if (canLogin) {
            reader.login(server, name, password)
            password = ""
        }
    }
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 440.dp).padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Masthead()
            Text(tr(R.string.tagline), style = MaterialTheme.typography.headlineLarge)
            Text(tr(R.string.server_help))
            OutlinedTextField(server, {
                if (server != it) {
                    name = ""
                    password = ""
                    savedOrigin = runCatching { origin(it) }.getOrDefault("")
                    server = it
                }
            }, Modifier.fillMaxWidth(), singleLine = true, isError = server.isNotEmpty() && !valid,
                supportingText = {
                    if (server.isNotEmpty() && !valid) Text(tr(R.string.server_invalid))
                    destination?.let { Text(tr(R.string.signing_into, it)) }
                },
                label = { Text(tr(R.string.server)) }, placeholder = { Text("https://news.example.org") },
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri, imeAction = ImeAction.Next))
            Button({ reader.browser(server) }, Modifier.fillMaxWidth(), enabled = valid && !screen.busy) {
                Text(tr(R.string.oidc))
            }
            Text(tr(R.string.link_hint), style = MaterialTheme.typography.bodySmall)
            HorizontalDivider()
            OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), singleLine = true,
                label = { Text(tr(R.string.username)) },
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Next))
            Secret(password, { password = it }, R.string.password, ::login)
            OutlinedButton(::login, Modifier.fillMaxWidth(), enabled = canLogin) {
                Text(tr(R.string.login))
            }
            AppearanceButton()
        }
    }
}

@Composable internal fun Secret(value: String, edit: (String) -> Unit, label: Int, submit: (() -> Unit)? = null) {
    var reveal by remember { mutableStateOf(false) }
    LifecycleResumeEffect(Unit) { onPauseOrDispose { reveal = false } }
    LaunchedEffect(value.isEmpty()) { if (value.isEmpty()) reveal = false }
    OutlinedTextField(value, edit, Modifier.fillMaxWidth(), singleLine = true,
        label = { Text(tr(label)) }, visualTransformation = if (reveal) VisualTransformation.None else PasswordVisualTransformation(),
        trailingIcon = {
            if (label == R.string.password && value.isNotEmpty()) TextButton({ reveal = !reveal }) {
                Text(tr(if (reveal) R.string.hide_password else R.string.show_password))
            }
        },
        keyboardActions = KeyboardActions(onDone = { submit?.invoke() }),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = if (submit != null) ImeAction.Done else ImeAction.Default))
}

@Composable
private fun Newspaper(reader: Reader, screen: Screen, inbox: Int, delivered: () -> Unit) {
    val sections = listOf(R.string.edition, R.string.briefing, R.string.catchup, R.string.updates, R.string.saved,
        R.string.week, R.string.watch, R.string.ask_all, R.string.local_search)
    var account by rememberSaveable { mutableStateOf(false) }
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    var tab by rememberSaveable { mutableIntStateOf(0) }
    var acrossDraft by remember { mutableStateOf("") }
    var refinements by rememberSaveable(stateSaver = Refinements.saver) { mutableStateOf(Refinements()) }
    var multipleOnly by rememberSaveable { mutableStateOf(false) }
    var query by remember { mutableStateOf("") }
    var interruptedTab by rememberSaveable { mutableIntStateOf(-1) }
    var interruptedStory by rememberSaveable { mutableStateOf<String?>(null) }
    var trail by remember { mutableStateOf(emptyList<String>()) }
    LaunchedEffect(inbox) {
        if (inbox > 0) {
            if (tab != 3 || selected != null) {
                interruptedTab = tab
                interruptedStory = selected
            }
            account = false
            trail = emptyList()
            selected = null
            tab = 3
            delivered()
        }
    }
    var minutes by rememberSaveable { mutableIntStateOf(5) }
    val snapshot = screen.snapshot
    val today = LocalDate.now()
    val zone = ZoneId.systemDefault()
    val day = if (snapshot.lastRefresh > 0) Instant.ofEpochMilli(snapshot.lastRefresh).atZone(zone).toLocalDate() else today
    val since = remember(today, snapshot.edition != null) {
        snapshot.profile.lastReading(today, zone)
    }
    // Freeze the selection while reading to avoid refilling the
    // time budget every time a card becomes read. Refresh evidence
    // in place and drop any items removed by source controls.
    val revisions = remember(snapshot.edition) {
        snapshot.edition?.events?.map { it.id to it.version }
    }
    val digestIds = remember(tab, minutes, since, today, revisions, snapshot.profile.pins,
        snapshot.profile.paused, snapshot.profile.chronological, snapshot.profile.watch,
        snapshot.profile.following, snapshot.profile.rules) {
        if (tab in 1..2) snapshot.digest(minutes, System.currentTimeMillis(),
            since.takeIf { tab == 2 }).map { it.id } else emptyList()
    }
    val compact = LocalAppearance.current.compact
    val byId = remember(snapshot.edition) { snapshot.edition?.events.orEmpty().associateBy { it.id } }
    val current = selected?.let { id -> byId[id] ?: snapshot.archived.find { it.id == id } }
    val lists = mutableListOf<LazyListState>()
    repeat(sections.size) { lists.add(rememberLazyListState()) }
    val list = lists[tab]
    val exposures = remember(revisions, refinements) { Exposure() }
    var previousCoverage by remember { mutableStateOf(multipleOnly to snapshot.multipleFirst) }
    LaunchedEffect(multipleOnly, snapshot.multipleFirst) {
        val coverage = multipleOnly to snapshot.multipleFirst
        if (previousCoverage != coverage) {
            exposures.reset()
            lists[0].scrollToItem(0)
            previousCoverage = coverage
        }
    }
    LaunchedEffect(tab) { if (tab != 8) query = "" }
    if (tab == 0 && current == null && !account && !snapshot.profile.paused &&
        !snapshot.profile.chronological && !screen.busy) {
        ObserveEdition(list, exposures)
    }
    val context = LocalContext.current
    val manager = remember(context) { context.getSystemService(NotificationManager::class.java) }
    var blocked by remember { mutableStateOf(false) }
    fun checkDelivery() {
        blocked = !manager.areNotificationsEnabled() ||
            manager.getNotificationChannel("news")?.importance == NotificationManager.IMPORTANCE_NONE
    }
    LifecycleResumeEffect(account, snapshot.notifications) {
        checkDelivery()
        onPauseOrDispose {}
    }
    val notice = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        checkDelivery()
        reader.notify(allowed)
    }
    LaunchedEffect(current, selected) { if (current == null) selected = null }
    BackHandler(account || selected != null || interruptedTab >= 0) {
        when {
            account -> account = false
            selected != null -> {
                selected = trail.lastOrNull()
                trail = trail.dropLast(1)
            }
            else -> {
                tab = interruptedTab
                selected = interruptedStory
                interruptedTab = -1
                interruptedStory = null
            }
        }
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) {
            if (current == null) Masthead() else TextButton({ selected = null; trail = emptyList() }) { Text("← " + tr(sections[tab])) }
        }
        TextButton({ account = true }) { Text(tr(R.string.settings)) }
    }
    ReaderSettings(reader, screen, account, close = { account = false }) {
        Text(tr(R.string.notification_cadence), style = MaterialTheme.typography.bodySmall)
        if (snapshot.profile.following.isEmpty() && snapshot.profile.watch.isEmpty())
            Text(tr(R.string.notification_empty), style = MaterialTheme.typography.bodySmall)
        SettingSwitch(tr(R.string.notifications), snapshot.notifications, !screen.busy) { enable ->
            if (enable && Build.VERSION.SDK_INT >= 33)
                notice.launch(Manifest.permission.POST_NOTIFICATIONS)
            else reader.notify(enable)
        }
        if (blocked) TextButton({
            val intent = Intent(AndroidSettings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(AndroidSettings.EXTRA_APP_PACKAGE, context.packageName)
            if (manager.areNotificationsEnabled()) {
                intent.action = AndroidSettings.ACTION_CHANNEL_NOTIFICATION_SETTINGS
                intent.putExtra(AndroidSettings.EXTRA_CHANNEL_ID, "news")
            }
            runCatching { context.startActivity(intent) }
        }) { Text(tr(R.string.channel_blocked)) }
        if (snapshot.notifications) QuietControls(reader, snapshot.quiet)
    }
    if (snapshot.edition == null) {
        if (!screen.busy) Button({ reader.refresh() }, Modifier.padding(16.dp)) { Text(tr(R.string.retry_download)) }
        return
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= 820.dp
        Row {
            if (wide || current == null) {
                Column(Modifier.weight(1f)) {
                    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Spacer(Modifier.width(8.dp))
                        sections.forEachIndexed { index, label ->
                            FilterChip(tab == index, {
                                tab = index
                                selected = null
                                interruptedTab = -1
                                interruptedStory = null
                                trail = emptyList()
                            }, { Text(tr(label)) })
                        }
                    }
                    val acrossSources = remember(screen.across) {
                        screen.across?.events.orEmpty().flatMap { it.sources }.distinctBy { it.id }.associateBy { it.id }
                    }
                    val base = remember(snapshot.edition, snapshot.profile, snapshot.interest, snapshot.archived, tab, digestIds, today, query, snapshot.multipleFirst, multipleOnly) {
                        val now = System.currentTimeMillis()
                        when (tab) {
                            1, 2 -> {
                                digestIds.mapNotNull { byId[it] }
                            }
                            3 -> snapshot.ranked(now).filter { it.update(snapshot.profile) }
                            4 -> (snapshot.ranked(now) + snapshot.archived).filter { it.saved(snapshot.profile) }.distinctBy { it.id }
                            5 -> snapshot.week(today)
                            6 -> snapshot.ranked(now).filter { it.match(snapshot.profile) != null || it.threadFollowed(snapshot.profile) }
                            7 -> emptyList()
                            8 -> snapshot.searchLocal(query)
                            else -> snapshot.todayStories(now, multipleOnly)
                        }
                    }
                    val stories = remember(base, tab, snapshot.profile, refinements) {
                        if (tab == 0) refineEdition(base, snapshot.profile, refinements) else base
                    }
                    if ((tab in 1..2 || tab == 5) && current == null && !account)
                        key(tab) { Listen(stories, snapshot.editionLanguage, snapshot.edition.live) }
                    if (tab == 4 && stories.isNotEmpty())
                        SavedExport(stories, snapshot, reader, screen.busy)
                    val sectionTitle = tr(sections[tab])
                    EditionList(list, sectionTitle, screen.busy, reader::refresh) {
                        if (tab == 3 && stories.isNotEmpty()) item {
                            val time = stories.sumOf { it.cardSeconds() }
                            Text(tr(R.string.read_estimate, (time + 59) / 60), Modifier.padding(16.dp))
                        }
                        if (tab == 8) item {
                            val focus = remember { FocusRequester() }
                            OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth().padding(16.dp).focusRequester(focus),
                                singleLine = true, label = { Text(tr(R.string.search_hint)) },
                                trailingIcon = {
                                    if (query.isNotEmpty()) TextButton({ query = ""; focus.requestFocus() }) {
                                        Text(tr(R.string.clear_search))
                                    }
                                })
                        }
                        if (tab == 6) item { WatchControls(reader, screen) }
                        if (tab == 7) {
                            item { AcrossSearch(reader, screen, acrossDraft) { acrossDraft = it } }
                            val response = screen.across
                            if (response != null) {
                                item {
                                    Text(tr(R.string.answer) + " · " + when {
                                        response.events.isEmpty() -> tr(R.string.no_matches)
                                        response.claims.isEmpty() -> tr(R.string.insufficient)
                                        else -> tr(R.string.evidence_count, acrossSources.size)
                                    },
                                        Modifier.padding(16.dp).semantics { heading(); liveRegion = LiveRegionMode.Polite })
                                }
                                items(response.claims) { claim ->
                                    Box(Modifier.padding(12.dp)) { ClaimCard(claim, acrossSources) }
                                }
                                if (response.events.isNotEmpty()) item {
                                    Text(tr(R.string.matched_stories), Modifier.padding(16.dp).semantics { heading() })
                                }
                                items(response.events) { event ->
                                    if (byId[event.id]?.version == event.version)
                                        TextButton({ selected = event.id }) { Text(event.title) }
                                    else Text(event.title + " · " + tr(R.string.unavailable_match), Modifier.padding(16.dp))
                                }
                            }
                        }
                        if (tab <= 2) item {
                            EditionHeading(if (tab == 1) today else day, since.takeIf { tab == 2 }, minutes.takeIf { tab > 0 }) { minutes = it }
                        }
                        if (tab == 0 && !multipleOnly && snapshot.edition.social.isNotEmpty()) item {
                            SocialDesk(snapshot.edition.social, byId, { Discovery(reader, screen, it) }) { story ->
                                trail = emptyList()
                                selected = story.id
                            }
                        }
                        if (tab == 0) item {
                            Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                                FilterChip(multipleOnly, {
                                    multipleOnly = !multipleOnly
                                    selected = null
                                }, { Text(tr(R.string.multi_only)) })
                                EditionFilters(base, stories.size, refinements) { refinements = it }
                                if (multipleOnly && base.isEmpty() && !screen.busy) {
                                    Text(tr(R.string.multi_none), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                                    TextButton({ multipleOnly = false }) { Text(tr(R.string.all_stories)) }
                                }
                            }
                        }
                        if (tab != 7 && !(tab == 0 && multipleOnly) && (tab != 8 || query.isNotBlank()) &&
                            base.isEmpty() && !screen.busy) item { Text(tr(R.string.empty), Modifier.padding(20.dp)) }
                        itemsIndexed(stories, key = { _, story -> story.id }) { index, story ->
                            val lead = index == 0 && (tab <= 2 || tab == 5) && !compact
                            Column(Modifier.fillMaxWidth().semantics { this.selected = current?.id == story.id }.clickable(role = Role.Button) {
                                val skipped = exposures.opened(story.id)
                                if (skipped.isNotEmpty()) reader.skipped(snapshot.session?.id, skipped)
                                trail = emptyList()
                                selected = story.id
                            }.padding(horizontal = 16.dp, vertical = if (compact) 8.dp else 16.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                Text("${localCountry(story.country)} · ${story.topic} · ${displayDay(story.localDay())}",
                                    color = MaterialTheme.colorScheme.primary,
                                    style = MaterialTheme.typography.labelLarge)
                                if (tab == 6 || tab == 3) story.match(snapshot.profile)?.let {
                                    Text(tr(R.string.matches_watch, it), style = MaterialTheme.typography.labelMedium)
                                }
                                val display = story.readingLanguage(snapshot.editionLanguage, snapshot.edition.live)
                                Text(passage(story.title, display), Modifier.semantics { heading() },
                                    style = when {
                                        lead -> MaterialTheme.typography.headlineLarge
                                        compact -> MaterialTheme.typography.titleLarge
                                        else -> MaterialTheme.typography.headlineSmall
                                    })
                                StoryExtract(story, display, if (lead) 4 else if (compact) 2 else 3)
                                CardStatus(story, snapshot.profile)
                                EvidenceLabel(story)
                                Text(story.sources.map { it.outlet }.distinct().joinToString(" · "),
                                    color = MaterialTheme.colorScheme.secondary,
                                    style = MaterialTheme.typography.labelMedium)
                            }
                            HorizontalDivider()
                        }
                    }
                }
            }
            if (current != null) Box(Modifier.weight(if (wide) 1.35f else 1f), contentAlignment = Alignment.TopCenter) {
                key(current.id, current.version) { Detail(reader, screen, current, account) {
                    trail = (trail + current.id).takeLast(10)
                    selected = it
                } }
            }
        }
    }
}

@Composable
internal fun SettingSwitch(label: String, checked: Boolean, enabled: Boolean = true, change: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(checked, enabled = enabled, role = Role.Switch, onValueChange = change),
        verticalAlignment = Alignment.CenterVertically) {
        Text(label, Modifier.weight(1f))
        Switch(checked, null, enabled = enabled)
    }
}

@Composable
internal fun ConfirmAction(message: Int, confirm: Int, cancel: () -> Unit, accept: () -> Unit) {
    AlertDialog(onDismissRequest = cancel, text = { Text(tr(message)) },
        confirmButton = { TextButton(accept) { Text(tr(confirm)) } },
        dismissButton = { TextButton(cancel) { Text(tr(R.string.close)) } })
}

@Composable
internal fun expandedState(expanded: Boolean): Modifier {
    val label = tr(if (expanded) R.string.settings_expanded else R.string.settings_collapsed)
    return Modifier.semantics { stateDescription = label }
}
