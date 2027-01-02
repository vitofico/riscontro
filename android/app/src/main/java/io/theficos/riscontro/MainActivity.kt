package io.theficos.riscontro

import android.Manifest
import android.app.NotificationManager
import android.provider.Settings as AndroidSettings
import androidx.compose.runtime.saveable.rememberSaveable
import android.content.Context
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
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import java.time.LocalDate
import java.time.ZoneId
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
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
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext

// Keep the Activity as LocalContext so permission launchers and browser
// intents remain available. Dialogs also inherit this reader-specific locale.
internal val LocalReaderResources = staticCompositionLocalOf<Resources> { error("Missing ReaderLanguage") }

@Composable
internal fun ReaderLanguage(language: String, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val configuration = LocalConfiguration.current
    val resources = remember(context, configuration, language) {
        val device = List(configuration.locales.size()) { configuration.locales[it] }
        val chosen = language.takeIf { it in languages } ?: systemLanguage(device.map { it.language })
        context.createConfigurationContext(
            Configuration(configuration).apply { setLocale(regionalLocale(chosen, device)) }
        ).resources
    }
    CompositionLocalProvider(LocalReaderResources provides resources, content = content)
}

// Keep the phone's region for the chosen language, so dates and clock times stay familiar.
internal fun regionalLocale(language: String, device: List<Locale>): Locale =
    device.firstOrNull { it.language == language } ?: Locale.forLanguageTag(language)

@Composable
internal fun tr(@StringRes id: Int, vararg args: Any): String {
    val resources = LocalReaderResources.current
    return if (args.isEmpty()) resources.getString(id) else resources.getString(id, *args)
}

class MainActivity : ComponentActivity() {
    private var inbox by mutableIntStateOf(0)
    private val reader get() = (application as Riscontro).reader
    override fun onCreate(savedInstanceState: Bundle?) {
        val started = android.os.SystemClock.elapsedRealtime()
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // Android delivers the launch intent again when it restores the activity.
        if (savedInstanceState == null) handle(intent)
        setContent {
            val screen by reader.state.collectAsStateWithLifecycle()
            LaunchedEffect(Unit) {
                val tag = "RiscontroPerf"
                if (android.util.Log.isLoggable(tag, android.util.Log.DEBUG)) {
                    snapshotFlow { screen.ready }.first { it }
                    withFrameNanos { }
                    android.util.Log.d(tag, "ready_frame_ms=" + (android.os.SystemClock.elapsedRealtime() - started))
                }
            }
            ReaderLanguage(if (screen.snapshot.followSystem == true) "" else screen.snapshot.profile.language) {
                ReaderTheme {
                    Surface(Modifier.fillMaxSize()) {
                        ReaderPage(reader, screen, inbox) { inbox = 0 }
                    }
                }
            }
        }
    }
    override fun onUserInteraction() {
        super.onUserInteraction()
        reader.interacted()
    }
    override fun onStop() {
        if (!isChangingConfigurations) reader.leave()
        super.onStop()
    }
    override fun onDestroy() {
        if (isFinishing && !isChangingConfigurations) {
            reader.quietSession.value = null
            if (reader.state.value.foreground) reader.stopDownload()
        }
        super.onDestroy()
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
            reader.callback(uri.getQueryParameters("code").singleOrNull(), uri.getQueryParameters("error").isNotEmpty())
            intent.data = null
        }
    }
}

@Composable
internal fun ReaderPage(reader: Reader, screen: Screen, inbox: Int, delivered: () -> Unit) {
    Column(Modifier.safeDrawingPadding().imePadding()) {
        screen.problem?.let { ProblemBanner(it, reader::dismissProblem.takeIf { screen.canDismissProblem() }) }
        if (screen.retryEdits.isNotEmpty() && screen.snapshot.session != null) {
            Button({ reader.edit() }, enabled = !screen.busy, modifier = Modifier.padding(horizontal = 16.dp)) {
                Text(tr(R.string.retry_preferences))
            }
        }
        Box(Modifier.weight(1f)) {
            if (screen.ready) key(screen.snapshot.session?.id) {
                Column(Modifier.fillMaxSize()) {
                    if (screen.locked) LockedStorage(reader, screen.busy)
                    else if (screen.snapshot.session == null) SignIn(reader, screen)
                    else Newspaper(reader, screen, inbox, delivered)
                }
            }
            // Progress floats over the page. An inserted row would move the text under the reader's finger.
            val percent = screen.progress
            if (percent != null && screen.foreground) {
                if (percent < 0) LinearProgressIndicator(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite })
                else LinearProgressIndicator(progress = { percent / 100f }, modifier = Modifier.fillMaxWidth().clearAndSetSemantics {
                    liveRegion = LiveRegionMode.Polite
                    progressBarRangeInfo = ProgressBarRangeInfo((percent.coerceIn(0,100) / 25) * .25f, 0f..1f, 3)
                })
                FilledTonalButton({ reader.stopDownload() }, Modifier.align(Alignment.BottomCenter).padding(bottom = 16.dp)) {
                    Text(tr(R.string.cancel_transfer) + if (percent < 0) "" else " · $percent%")
                }
            } else if (screen.busy || !screen.ready) LinearProgressIndicator(Modifier.fillMaxWidth())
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
internal fun ProblemBanner(problem: Int, dismiss: (() -> Unit)?) {
    Row(Modifier.fillMaxWidth().padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(tr(problem), Modifier.weight(1f).padding(vertical = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
            color = MaterialTheme.colorScheme.error)
        if (dismiss != null) ClearButton(R.string.dismiss_problem, clear = dismiss)
        else Spacer(Modifier.width(16.dp))
    }
}

@Composable
internal fun LockedStorage(reader: Reader, busy: Boolean) {
    var reset by remember { mutableStateOf(false) }
    if (reset) ConfirmAction(R.string.erase_warning, R.string.reset_device, { reset = false }) {
        reset = false
        reader.eraseUnavailable()
    }
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 440.dp).padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(tr(R.string.storage_locked), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineMedium)
            Text(tr(R.string.unlock_help))
            // The default round shape cuts letters when a label wraps at large type.
            Button({ reader.retryUnlock() }, enabled = !busy, shape = MaterialTheme.shapes.medium) { Text(tr(R.string.unlock_retry)) }
            Text(tr(R.string.reset_help))
            TextButton({ reset = true }, enabled = !busy, shape = MaterialTheme.shapes.medium) { Text(tr(R.string.reset_device)) }
        }
    }
}

@Composable
internal fun SignIn(reader: Reader, screen: Screen) {
    var savedOrigin by rememberSaveable { mutableStateOf(screen.snapshot.pending?.origin.orEmpty()) }
    var server by remember { mutableStateOf(savedOrigin) }
    var name by rememberSaveable { mutableStateOf("") }
    var localLogin by rememberSaveable { mutableStateOf(false) }
    var password by remember { mutableStateOf("") }
    val destination = remember(server) { serverAddress(server) }
    var finishedEditing by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf(false) }
    val invalid = finishedEditing && server.isNotBlank() && destination == null
    val valid = destination != null
    LifecycleResumeEffect(Unit) { onPauseOrDispose { password = "" } }
    val canLogin = valid && !screen.busy && name.isNotBlank() && password.isNotEmpty()
    val focus = LocalFocusManager.current
    fun changeServer(value: String) {
        if (server == value) return
        name = ""
        password = ""
        finishedEditing = false
        savedOrigin = serverAddress(value).orEmpty()
        server = value
    }
    fun login() {
        if (canLogin) {
            focus.clearFocus()
            reader.login(requireNotNull(destination), name, password)
            password = ""
        }
    }
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 440.dp).padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Masthead()
            HorizontalDivider(thickness = 2.dp, color = MaterialTheme.colorScheme.primary)
            Text(tr(R.string.tagline), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineLarge)
            Text(tr(R.string.welcome_reader), style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.height(4.dp))
            OutlinedTextField(server, ::changeServer, Modifier.fillMaxWidth().onFocusChanged {
                if (editing && !it.isFocused) finishedEditing = true
                editing = it.isFocused
            }, singleLine = true,
                enabled = !screen.busy, isError = invalid,
                trailingIcon = {
                    if (server.isNotEmpty()) ClearButton(R.string.clear_field, enabled = !screen.busy) { changeServer("") }
                },
                supportingText = {
                    when {
                        invalid -> Text(tr(R.string.server_invalid))
                        destination != null -> Text(tr(R.string.signing_into, destination))
                        else -> Text(tr(R.string.server_help))
                    }
                },
                label = { Text(tr(R.string.server)) }, placeholder = { Text("news.example.org") },
                keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }),
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri,
                    imeAction = if (localLogin) ImeAction.Next else ImeAction.Done))
            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                for (passwordMode in listOf(false, true)) {
                    SegmentedButton(selected = localLogin == passwordMode, enabled = !screen.busy,
                        shape = SegmentedButtonDefaults.itemShape(if (passwordMode) 1 else 0, 2),
                        onClick = {
                            if (localLogin != passwordMode) {
                                focus.clearFocus()
                                password = ""
                                localLogin = passwordMode
                            }
                        }) {
                        Text(if (passwordMode) tr(R.string.password) else "Authentik")
                    }
                }
            }
            if (localLogin) {
                OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth().semantics { contentType = ContentType.Username }, singleLine = true, enabled = !screen.busy,
                    label = { Text(tr(R.string.username)) },
                    keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Next))
                Secret(password, { password = it }, R.string.password, ::login, enabled = !screen.busy)
                Button(::login, Modifier.fillMaxWidth().heightIn(min = 48.dp), enabled = canLogin) {
                    Text(tr(R.string.login))
                }
            } else {
                Button({ reader.browser(requireNotNull(destination)) }, Modifier.fillMaxWidth().heightIn(min = 48.dp),
                    enabled = valid && !screen.busy) { Text(tr(R.string.oidc)) }
                if (valid) Text(tr(R.string.link_hint), style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            HorizontalDivider()
            Box(Modifier.align(Alignment.CenterHorizontally)) { AppearanceButton() }
        }
    }
}

@Composable internal fun Secret(value: String, edit: (String) -> Unit, label: Int, submit: (() -> Unit)? = null, enabled: Boolean = true) {
    var reveal by remember { mutableStateOf(false) }
    LifecycleResumeEffect(Unit) { onPauseOrDispose { reveal = false } }
    LaunchedEffect(value.isEmpty()) { if (value.isEmpty()) reveal = false }
    // The router token uses this field too. Keep password managers away from it.
    val login = label == R.string.password
    OutlinedTextField(value, edit, Modifier.fillMaxWidth().semantics { if (login) contentType = ContentType.Password },
        singleLine = true, enabled = enabled, label = { Text(tr(label)) },
        visualTransformation = if (reveal) VisualTransformation.None else PasswordVisualTransformation(),
        trailingIcon = {
            if (login && value.isNotEmpty()) TextButton({ reveal = !reveal }, enabled = enabled) {
                Text(tr(if (reveal) R.string.hide_password else R.string.show_password))
            }
        },
        keyboardActions = KeyboardActions(onDone = { submit?.invoke() }),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = if (submit != null) ImeAction.Done else ImeAction.Default))
}

private enum class EditionEnding { AUTO, REVIEW, FINISH }

// Keep the order stable. Saved tab positions and list scroll states use it.
internal enum class Section(val label: Int) {
    TODAY(R.string.edition), BRIEFING(R.string.briefing),
    UPDATES(R.string.updates), SAVED(R.string.saved), WEEK(R.string.week),
    WATCH(R.string.watch), ASK(R.string.ask_all), SEARCH(R.string.local_search), RECENT(R.string.read_history),
    EXPLORE(R.string.topic_explore);

    companion object {
        val primary = listOf(TODAY, EXPLORE, BRIEFING, SAVED)
        // These lists include saved stories that have left the edition.
        val archived = listOf(SAVED, SEARCH, RECENT)
        // These lists follow what was read and how far.
        val personal = listOf(UPDATES, SAVED, WATCH, RECENT)
        val more = listOf(UPDATES, WATCH, WEEK, RECENT, SEARCH, ASK)
    }
}

@Composable
internal fun Newspaper(reader: Reader, latest: Screen, inbox: Int, delivered: () -> Unit) {
    val screen = remember(latest) { latest.displayed() }
    var account by rememberSaveable { mutableStateOf(false) }
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    var tabIndex by rememberSaveable { mutableIntStateOf(Section.TODAY.ordinal) }
    val tab = Section.entries[tabIndex]
    var refinements by rememberSaveable(stateSaver = Refinements.saver) { mutableStateOf(Refinements()) }
    var allStories by rememberSaveable { mutableStateOf(false) }
    val dailySelection = tab == Section.TODAY && latest.snapshot.edition?.live == true && !allStories && refinements.count == 0
    val multipleOnly = refinements.multiple
    var leads by rememberSaveable { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    var interruptedTab by rememberSaveable { mutableIntStateOf(-1) }
    var interruptedStory by rememberSaveable { mutableStateOf<String?>(null) }
    var interruptedTrail by rememberSaveable { mutableStateOf(emptyList<String>()) }
    var trail by rememberSaveable { mutableStateOf(emptyList<String>()) }
    LaunchedEffect(inbox) {
        if (inbox > 0) {
            reader.quietSession.value = null
            if (tab != Section.UPDATES || (selected != null && interruptedTab < 0)) {
                interruptedTab = tabIndex
                interruptedStory = selected
                interruptedTrail = trail
            }
            account = false
            leads = false
            trail = emptyList()
            selected = null
            tabIndex = Section.UPDATES.ordinal
            delivered()
        }
    }
    // Clear a message when the reader moves on from what it was about.
    var place by rememberSaveable { mutableStateOf("$tabIndex/$selected") }
    LaunchedEffect(tabIndex, selected) {
        val current = "$tabIndex/$selected"
        if (place != current) reader.dismissProblem()
        place = current
    }
    val context = LocalContext.current
    val choices = remember(context) { context.getSharedPreferences("reading", Context.MODE_PRIVATE) }
    var minutes by rememberSaveable { mutableIntStateOf(choices.getInt("briefing", 5).takeIf { it in briefingLengths } ?: 5) }
    val snapshot = screen.snapshot
    val activeQuiet = reader.quietSession.value
    val quiet = activeQuiet?.takeIf { it.matches(snapshot) }
    if (activeQuiet != null && quiet == null) SideEffect { reader.quietSession.value = null }
    fun beginQuiet(plan: QuietPlan) {
        reader.interacted()
        reader.quietSession.value = QuietSession(plan, snapshot)
    }
    val detour = quiet?.returnTo
    fun closeDetail() {
        selected = detour?.first
        trail = detour?.second.orEmpty()
        quiet?.returnTo = null
    }
    val today = LocalDate.now()
    val zone = ZoneId.systemDefault()
    val since = remember(today, snapshot.edition != null, snapshot.profile.paused) {
        snapshot.profile.briefingStart(today, zone)
    }
    // Freeze the selection while reading to avoid refilling the
    // time budget every time a card becomes read. Refresh evidence
    // in place and drop any items removed by source controls.
    val revisions = remember(snapshot.edition) {
        snapshot.edition?.events?.map { it.id to it.version }
    }
    val digestIds = remember(tab, minutes, since, today, revisions, snapshot.profile.pins,
        snapshot.profile.paused, snapshot.profile.chronological, snapshot.profile.watch, snapshot.profile.watchRules,
        snapshot.profile.following, snapshot.profile.rules) {
        if (tab == Section.BRIEFING) snapshot.digest(minutes, System.currentTimeMillis(), since).map { it.id } else emptyList()
    }
    val compact = LocalAppearance.current.compact
    val byId = remember(snapshot.edition) { snapshot.edition?.events.orEmpty().associateBy { it.id } }
    val current = selected?.let { id -> snapshot.resolveStory(byId, id) }
    val lists = mutableListOf<LazyListState>()
    repeat(Section.entries.size) { lists.add(rememberLazyListState()) }
    val list = lists[tabIndex]
    val scope = rememberCoroutineScope()
    val awayFromTop by remember(list) { derivedStateOf { list.canScrollBackward || list.isScrollInProgress } }
    SideEffect {
        reader.reading = selected != null || quiet != null
        if (selected != null || account || leads || tab != Section.TODAY || awayFromTop || refinements.count > 0)
            reader.interacted()
    }
    DisposableEffect(reader) { onDispose { reader.reading = false } }
    // The edition format chooses the shell. A filter, a tab or the size of
    // the reading selection must never replace it while browsing.
    val folioReader = snapshot.edition?.editorial != null
    val folioNav = folioReader && current == null
    val cover = folioNav && dailySelection
    var menuOpen by rememberSaveable(folioNav) { mutableStateOf(false) }
    var editionTools by rememberSaveable(folioNav) { mutableStateOf(false) }
    var ending by rememberSaveable(snapshot.session?.id, snapshot.edition?.editorial?.day, snapshot.profile.paused) {
        mutableStateOf(EditionEnding.AUTO)
    }
    fun navigate(section: Section) {
        menuOpen = false
        editionTools = false
        ending = EditionEnding.AUTO
        reader.interacted()
        if (latest.held != null && section != tab) reader.showUpdates()
        if (section == Section.TODAY && tab == section) {
            allStories = false
            if (folioReader) refinements = Refinements()
        }
        if (tab == section) {
            scope.launch { list.scrollToItem(0) }
        }
        if (section != Section.SEARCH) query = ""
        tabIndex = section.ordinal
        selected = null
        interruptedTab = -1
        interruptedStory = null
        interruptedTrail = emptyList()
        trail = emptyList()
    }
    val exposures = remember(revisions, refinements) { Exposure() }
    var previousCoverage by remember { mutableStateOf(multipleOnly to snapshot.multipleFirst) }
    LaunchedEffect(multipleOnly, snapshot.multipleFirst) {
        val coverage = multipleOnly to snapshot.multipleFirst
        if (previousCoverage != coverage) {
            exposures.reset()
            lists[Section.TODAY.ordinal].scrollToItem(0)
            previousCoverage = coverage
        }
    }
    val tracking = exposures.takeIf { screen.problem == null && screen.progress == null && screen.retryEdits.isEmpty() && tab == Section.TODAY && current == null && !account && !leads &&
        !snapshot.profile.paused && !snapshot.profile.chronological && !screen.busy }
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
    LaunchedEffect(tab, account, selected, screen.archiveDeferred) {
        if (screen.archiveDeferred && (tab in Section.archived || account || selected != null)) reader.loadArchive()
    }
    LaunchedEffect(current, selected, screen.archiveDeferred) {
        if (current == null && !screen.archiveDeferred && selected != null) closeDetail()
    }
    BackHandler(account || selected != null || interruptedTab >= 0 || tab != Section.TODAY || allStories || folioReader && refinements.count > 0) {
        when {
            account -> account = false
            selected != null && trail.isEmpty() -> closeDetail()
            selected != null -> {
                selected = trail.lastOrNull()
                trail = trail.dropLast(1)
            }
            interruptedTab < 0 -> navigate(Section.TODAY)
            else -> {
                tabIndex = interruptedTab
                selected = interruptedStory
                trail = interruptedTrail
                interruptedTrail = emptyList()
                interruptedTab = -1
                interruptedStory = null
            }
        }
    }
    var removing by remember(current?.id, current?.version) { mutableStateOf(false) }
    var navigation by remember(current?.id, current?.version) { mutableStateOf(true) }
    // Hide a revision for this session. The story returns when its evidence changes.
    var dismissed by rememberSaveable { mutableStateOf(emptySet<String>()) }
    androidx.compose.animation.AnimatedVisibility(visible = navigation && (!folioNav || latest.held != null && tab == Section.TODAY && current == null)) {
        Row(Modifier.fillMaxWidth().padding(start = if (current == null) 20.dp else 8.dp, end = 8.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) {
                if (current == null && latest.held != null && tab == Section.TODAY) {
                    UpdateMasthead(latest, refinements, dismissed) {
                        reader.showUpdates()
                        scope.launch { list.scrollToItem(0) }
                    }
                } else if (current == null) Masthead() else TextButton({
                    if (trail.isNotEmpty()) {
                        selected = trail.last()
                        trail = trail.dropLast(1)
                    } else closeDetail()
                }) {
                    Text("← " + if (detour != null) EditionLabels(snapshot.editionLanguage)("quietBack") else if (trail.isNotEmpty()) tr(R.string.read_return) else tr(tab.label))
                }
            }
            if (current == null) IconButton({ account = true }) {
                Icon(painterResource(R.drawable.tune), tr(R.string.settings))
            }
            else StoryMenu(reader, snapshot, current, removing, { removing = it },
                daily = folioReader) { account = true }
        }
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
        var failed by remember { mutableStateOf(false) }
        if (blocked) TextButton({
            val intent = Intent(AndroidSettings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(AndroidSettings.EXTRA_APP_PACKAGE, context.packageName)
            if (manager.areNotificationsEnabled()) {
                intent.action = AndroidSettings.ACTION_CHANNEL_NOTIFICATION_SETTINGS
                intent.putExtra(AndroidSettings.EXTRA_CHANNEL_ID, "news")
            }
            failed = runCatching { context.startActivity(intent) }.isFailure
        }) { Text(tr(R.string.channel_blocked)) }
        if (blocked && failed) Text(tr(R.string.settings_failed),
            Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = MaterialTheme.colorScheme.error)
        if (snapshot.notifications) {
            SettingSwitch(tr(R.string.only_corrections), snapshot.correctionsOnly, !screen.busy, { reader.correctionsOnly(it) })
            QuietControls(reader, snapshot.quiet)
        }
    }
    if (snapshot.edition == null) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (screen.busy) {
                Text(tr(R.string.edition_download), Modifier.semantics { heading(); liveRegion = LiveRegionMode.Polite },
                    style = MaterialTheme.typography.headlineSmall)
                Text(tr(R.string.edition_download_help))
            } else Button({ reader.refresh() }) { Text(tr(R.string.retry_download)) }
        }
        return
    }
    val social = snapshot.edition.social
    if (leads) {
        SocialDesk(social, byId, { Discovery(reader, screen, it) }, { leads = false }) { story ->
            trail = emptyList()
            selected = story.id
        }
    }
    // Rank once per edition. Finishing an article or learning its topic should
    // change the badge in place, not move the card just as the reader goes back.
    val ranking = remember(snapshot.profile) {
        snapshot.profile.copy(read = emptyMap(), places = emptyMap(), saved = emptyList())
    }
    val todayOrder = remember(revisions, ranking, snapshot.multipleFirst, today) {
        snapshot.todayStories(System.currentTimeMillis()).map { it.id }
    }
    // Keep the previous results until the new ones are ready.
    val found by produceState<List<Story>?>(null, snapshot.edition, snapshot.archived, tab, query) {
        if (tab != Section.SEARCH || query.isBlank()) value = null
        else {
            delay(120)
            value = withContext(Dispatchers.Default) { snapshot.searchLocal(query) }
        }
    }
    // On a phone an open article covers the list. Its place changes every few
    // seconds, so build the list only when it is on screen.
    var mapSelection by rememberSaveable(stateSaver = MapSelection.saver) { mutableStateOf(MapSelection(EVENT_TOPIC)) }
    val graphIndex = remember(tab, snapshot.edition) {
        if (tab == Section.EXPLORE) TopicIndex(snapshot.edition.events, "", snapshot.edition.editorial) else null
    }
    val graph = remember(graphIndex, mapSelection) { graphIndex?.select(mapSelection) }
    val listed = remember(snapshot.edition, snapshot.archived, tab, digestIds, today, found, todayOrder, graph,
        if (tab in Section.personal) Triple(snapshot.profile, snapshot.checkpoints, snapshot.interest) else null) { lazy {
        val now = System.currentTimeMillis()
        when (tab) {
            Section.BRIEFING -> {
                digestIds.mapNotNull { byId[it] }
            }
            Section.UPDATES -> snapshot.ranked(now).filter { it.update(snapshot.profile) }
            Section.SAVED -> (snapshot.ranked(now) + snapshot.archived).filter { it.saved(snapshot.profile) }.distinctBy { it.id }
            Section.WEEK -> snapshot.week(today)
            Section.RECENT -> snapshot.recentlyRead()
            Section.WATCH -> snapshot.ranked(now).filter { it.match(snapshot.profile) != null || it.threadFollowed(snapshot.profile) }
            Section.ASK -> emptyList()
            Section.SEARCH -> found.orEmpty()
            Section.EXPLORE -> graph?.rows.orEmpty()
            Section.TODAY -> todayOrder.mapNotNull { byId[it] }
        }
    } }
    val front = remember(listed, snapshot.profile, snapshot.checkpoints, refinements, dismissed, allStories) { lazy {
        if (tab == Section.TODAY) snapshot.frontPage(listed.value, refinements, dismissed, allStories) else null
    } }
    fun grouped(base: List<Story>): List<Story> = when (tab) {
        Section.UPDATES, Section.SEARCH, Section.WATCH ->
            groupStories(base, coverageIndex(base, snapshot.profile), preferLatest = snapshot.edition.live) {
                snapshot.unfinished(it) != null
            }
        else -> base
    }
    val visibleStories = remember(front) { lazy { front.value?.visible ?: grouped(listed.value) } }
    val caughtUp = folioReader && dailySelection && front.value?.caughtUp == true
    LaunchedEffect(caughtUp) {
        if (!caughtUp && ending == EditionEnding.REVIEW) ending = EditionEnding.AUTO
    }
    val showEnding = cover && !editionTools && (ending == EditionEnding.FINISH || (caughtUp && ending == EditionEnding.AUTO))
    BackHandler(folioNav && !account && !leads && (editionTools || showEnding)) {
        if (editionTools) editionTools = false else ending = EditionEnding.REVIEW
    }
    if (quiet != null && detour == null) {
        QuietReader(quiet, latest.snapshot, reader, open = { id ->
            if (id in byId) {
                quiet.returnTo = selected to trail
                trail = emptyList()
                selected = id
            }
        }) { reader.quietSession.value = null }
    }
    // Reading can remove a story from Unread or Updates. Keep the current
    // order while in the article, but skip items removed by a source change.
    var order by remember(tab, query, refinements, snapshot.multipleFirst, allStories) {
        mutableStateOf<List<String>>(when {
            current == null -> emptyList()
            // Restored with an open article, before the search has run.
            tab == Section.SEARCH -> grouped(snapshot.searchLocal(query))
            else -> visibleStories.value
        }.map { it.id })
    }
    // On a mapped path the reader follows named neighbors. A generic Next
    // would hide one of those links and bypass the reader's Back stack.
    val next = if (current == null || graph?.path != null || trail.isNotEmpty() || detour != null) null else
        snapshot.nextStory(byId, order, current)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= 820.dp && detour == null && !folioReader
        Row {
            if (wide || current == null) {
                val base = listed.value
                val page = front.value
                val stories = visibleStories.value
                fun rowKey(story: Story) = if (page != null) story.episode?.key ?: story.id else story.id
                Column(Modifier.weight(1f).wrapContentWidth().widthIn(max = 760.dp)) {
                    if (!folioNav) {
                        SectionBar(tab, ::navigate, screen.busy,
                            leads = { leads = true }.takeIf { social.isNotEmpty() }) { reader.refresh() }
                        HorizontalDivider()
                    }
                    if (folioNav && editionTools) {
                        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(tr(R.string.studio_tools), Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                            TextButton({ editionTools = false }) { Text(tr(R.string.close)) }
                        }
                    }
                    if (folioNav && menuOpen) FolioMenu(
                        dismiss = { menuOpen = false }, navigate = ::navigate,
                        settings = { menuOpen = false; account = true },
                        refresh = { menuOpen = false; reader.refresh() }, busy = screen.busy,
                        leads = if (social.isEmpty()) null else ({ menuOpen = false; leads = true }),
                        tools = if (tab != Section.TODAY && tab != Section.WATCH) null else ({
                            menuOpen = false
                            editionTools = true
                            scope.launch { list.scrollToItem(0) }
                        }),
                        quiet = if (page == null || stories.isEmpty()) null else ({
                            menuOpen = false
                            beginQuiet(quietPlan(stories, page.coverage, snapshot.profile))
                        }), language = snapshot.editionLanguage)
                    val acrossSources = remember(screen.across) {
                        screen.across?.events.orEmpty().flatMap { it.sources }.distinctBy { it.id }.associateBy { it.id }
                    }
                    if ((tab == Section.BRIEFING || tab == Section.WEEK) && current == null && !account && !leads)
                        key(tab) { Listen(stories, snapshot.editionLanguage, snapshot.edition.live) }
                    if (tab == Section.SAVED && stories.isNotEmpty())
                        SavedExport(stories, snapshot, reader, screen.busy) { trail = emptyList(); selected = it }
                    val sectionTitle = tr(tab.label)
                    val mapGroups = remember(graph,stories) {
                        if (graph == null || graph.topic == EVENT_TOPIC) emptyMap() else stories.groupBy {
                            if (graph.topic == EDITION_TOPIC) it.date else it.archiveDay()
                        }
                    }
                    @Composable fun AllStories(total: Int, visible: Int) {
                        if (total > visible) OutlinedButton({
                            ending = EditionEnding.AUTO
                            allStories = true
                            scope.launch { list.scrollToItem(0) }
                        }, Modifier.padding(top = 8.dp).heightIn(min = 48.dp)) {
                            Text(tr(R.string.all_stories) + " · " + total)
                        }
                    }
                    val byDay = folioNav && page != null && !page.limited
                    val storyGroups = remember(stories, byDay) {
                        if (byDay) stories.groupBy { it.archiveDay() } else mapOf("" to stories)
                    }
                    LaunchedEffect(showEnding) {
                        if (showEnding) list.scrollToItem(0)
                    }
                    EditionList(list, sectionTitle, screen.busy, reader::refresh, tracking, modifier = Modifier.weight(1f),
                        stories = remember(stories) { stories.associate { rowKey(it) to it.id } }) {
                        if (folioNav && page != null && !editionTools) item(key = "folio-heading") {
                            FolioHeading(page, snapshot.editionLanguage, snapshot.profile.paused || !cover)
                        }
                        if (showEnding && page != null) {
                            item {
                                val labels = EditionLabels(snapshot.editionLanguage)
                                Column(Modifier.fillMaxWidth().padding(20.dp)) {
                                    Text(if (caughtUp) "✓ " + labels("caught") else labels("editionEnd"),
                                        Modifier.semantics { heading(); liveRegion = LiveRegionMode.Polite },
                                        style = MaterialTheme.typography.headlineLarge)
                                    Button({ ending = EditionEnding.REVIEW }, Modifier.fillMaxWidth()) { Text(labels("backEdition")) }
                                    AllStories(page.total, stories.size)
                                }
                            }
                            return@EditionList
                        }
                        if (graphIndex != null && graph != null && (stories.isNotEmpty() || graph.topic == EDITION_TOPIC)) {
                            item(key = "map-heading") {
                                Explore(graphIndex, graph, reader, screen) { nextMap ->
                                    mapSelection = nextMap
                                    selected = null
                                    trail = emptyList()
                                    scope.launch { list.scrollToItem(0) }
                                }
                            }
                            val connection = graph.path?.let { graphIndex.connection(it, it.a.id) }
                            val root = when {
                                graph.topic == EVENT_TOPIC -> graphIndex.roots.getOrNull(graph.page)
                                connection != null -> graphIndex.roots.find { it.key == connection.edge }
                                else -> null
                            }
                            if (root != null) {
                                // Keep the connection pager while inspecting its sources.
                                val state = if (connection == null) mapSelection else mapSelection.copy(
                                    edge = root.key, inspect = mapSelection.inspect.ifEmpty { connection.inspect })
                                val openNode: (String) -> Unit = { id ->
                                    if (connection == null) mapSelection = state
                                    order = root.members.map { it.id }
                                    trail = emptyList()
                                    selected = id
                                }
                                item(key = "event-network:" + root.key) {
                                    NetworkView(root, graphIndex, state, snapshot.editionLanguage,
                                        update = { mapSelection = if (connection == null) it else it.copy(edge = graph.path.key) },
                                        move = { nextMap ->
                                            mapSelection = nextMap
                                            selected = null
                                            trail = emptyList()
                                            scope.launch { list.scrollToItem(0) }
                                        }, open = openNode)
                                }
                                if (mapSelection.archive) {
                                    val nodes = reportBranches(root.lead, root.members)
                                    item(key = "event-root:" + root.key) {
                                        EventHeading(root, nodes, snapshot.editionLanguage)
                                    }
                                    itemsIndexed(nodes, key = { _, node -> rowKey(node.lead) }) { index, node ->
                                        ReportBranch(node, index == nodes.lastIndex, node.lead.title) { openNode(node.lead.id) }
                                    }
                                }
                                return@EditionList
                            }
                            for ((day, group) in mapGroups) {
                                if (day.isNotBlank()) stickyHeader(key = "map-day-$day") { MapDay(day) }
                                itemsIndexed(group, key = { _, story -> rowKey(story) }) { index, story ->
                                    val position = if (graph.topic == EDITION_TOPIC) {
                                        val labels = EditionLabels(snapshot.editionLanguage)
                                        graphIndex.positions[story.id]?.let { labels("mapLead") + " " + it }
                                            ?: labels("mapExtra")
                                    } else null
                                    val openEvent = {
                                        graph.path?.let { mapSelection = it.selection() }
                                        order = stories.map { it.id }
                                        trail = emptyList()
                                        selected = story.id
                                    }
                                    val pair = if (position != null) graphIndex.comparisons[story.id] else null
                                    if (folioNav && position == null) {
                                        FolioRow(story, null, snapshot, snapshot.readingState(story), false,
                                            open = openEvent, explore = {}) {
                                            val root = graphIndex.roots.find { story in it.members }
                                            if (root != null && graphIndex.network.getValue(root.key).isNotEmpty()) TextButton({
                                                mapSelection = MapSelection(EVENT_TOPIC, edge = root.key)
                                                scope.launch { list.scrollToItem(0) }
                                            }) { Text(EditionLabels(snapshot.editionLanguage)("eventMap")) }
                                        }
                                    } else if (pair != null) MapCoverage(pair, openEvent)
                                    else MapStory(story, position, connected = graph.path != null,
                                        first = index == 0, last = index == group.lastIndex, open = openEvent)
                                    if (index == 0) graph.path?.let { MapExplanation(it) }
                                    if (index == 1) graph.path?.continuation?.let { MapExplanation(it) }
                                }
                            }
                            return@EditionList
                        }
                        if (tab == Section.UPDATES && stories.isNotEmpty()) item {
                            val time = stories.sumOf { it.cardSeconds() }
                            Text(tr(R.string.read_estimate, (time + 59) / 60), Modifier.padding(16.dp))
                        }
                        if (tab == Section.SEARCH) item {
                            Column(Modifier.padding(16.dp)) {
                                SearchField(query, R.string.local_search) { query = it }
                                Text(when {
                                    found == null -> tr(R.string.search_hint)
                                    stories.isEmpty() -> tr(R.string.search_none)
                                    else -> tr(R.string.refine_results) + " · " + stories.size
                                }, Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
                                    style = MaterialTheme.typography.bodyMedium)
                            }
                        }
                        if (folioNav && tab != Section.TODAY && tab != Section.EXPLORE) item {
                            Text(if (tab == Section.WATCH) EditionLabels(snapshot.editionLanguage)("followingTab") else sectionTitle,
                                Modifier.padding(horizontal = 19.dp,vertical = 14.dp).semantics { heading() },
                                style = MaterialTheme.typography.headlineMedium)
                        }
                        if (tab == Section.WATCH && (!folioNav || editionTools || stories.isEmpty())) item { WatchControls(reader, screen) }
                        if (tab == Section.ASK) {
                            item { AcrossSearch(reader, screen, reader.drafts["across"].orEmpty()) {
                                if (screen.across != null) reader.clearAcross()
                                reader.drafts["across"] = it
                            } }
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
                                        TextButton({ trail = emptyList(); selected = event.id }) { Text(event.title + " · " + event.reportDate()) }
                                    else Text(event.title + " · " + event.reportDate() + " · " + tr(R.string.unavailable_match), Modifier.padding(16.dp))
                                }
                            }
                        }
                        if (tab == Section.BRIEFING) item {
                            EditionHeading(today, since, minutes) {
                                minutes = it
                                choices.edit().putInt("briefing", it).apply()
                            }
                            if (since != null && base.isNotEmpty()) {
                                val counts = base.groupingBy { snapshot.priority(it) }.eachCount()
                                val labels = mapOf(4 to tr(R.string.correction), 2 to tr(R.string.refine_updated),
                                    1 to tr(R.string.resume_story), 0 to tr(R.string.new_stories))
                                Text(labels.mapNotNull { (k, name) -> counts[k]?.let { "$name · $it" } }.joinToString(" / "),
                                    Modifier.padding(horizontal = 16.dp), style = MaterialTheme.typography.labelMedium)
                            }
                        }
                        if (tab == Section.TODAY && (!folioNav || editionTools)) item {
                            Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceVariant).padding(horizontal = 16.dp)) {
                                if (base.any { it.revision in dismissed }) TextButton({ dismissed = emptySet() }) { Text(tr(R.string.show_dismissed)) }
                                EditionFilters(base, requireNotNull(page), refinements, status = { expanded ->
                                    if (expanded || !snapshot.edition.live)
                                        EditionStatus(snapshot.lastRefresh, snapshot.edition.live, snapshot.lastDownload)
                                    else if (latest.held == null && (screen.problem != null ||
                                            !snapshot.canReuseEdition(snapshot.profile, System.currentTimeMillis())))
                                        EditionStatus(snapshot.lastRefresh, snapshot.edition.live)
                                }) {
                                    if (it.multiple != multipleOnly) selected = null
                                    if (it != refinements) allStories = refinements.unread && it.count == 0
                                    refinements = it
                                }
                            }
                        }
                        if (tab == Section.TODAY && page != null && (!folioNav || editionTools)) item(key = "quiet-entry") {
                            Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                                if (!folioNav) {
                                    val plan = remember(stories, page.coverage, snapshot.profile) {
                                        quietPlan(stories, page.coverage, snapshot.profile)
                                    }
                                    QuietEntry(plan, snapshot.editionLanguage, page.limited && page.editorial != null) { beginQuiet(plan) }
                                }
                                Questions(reader, snapshot) { id ->
                                    order = stories.map { it.id }
                                    trail = emptyList()
                                    selected = id
                                }
                            }
                        }
                        if (tab == Section.TODAY && page?.resume != null && (!folioNav || editionTools)) item {
                            ContinueStory(page.resume) {
                                order = stories.map { it.id }
                                trail = emptyList()
                                selected = page.resume.id
                            }
                        }
                        if (tab != Section.ASK && tab != Section.SEARCH && base.isEmpty() && !screen.busy) item {
                            Column(Modifier.padding(20.dp)) {
                                val message = when (tab) {
                                    Section.BRIEFING -> R.string.digest_empty
                                    Section.UPDATES -> R.string.updates_empty
                                    Section.SAVED -> R.string.saved_empty
                                    else -> R.string.empty
                                }
                                Text(tr(message), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                                if (tab != Section.TODAY) {
                                    val target = if (tab == Section.UPDATES) Section.WATCH else Section.TODAY
                                    TextButton({ navigate(target) }) { Text(tr(target.label)) }
                                }
                            }
                        }
                        editionStories(storyGroups, ::rowKey) { index, story ->
                            val group = page?.coverage?.get(story.episode?.key)
                            if (!folioNav && page != null && !page.limited && page.featured > 0 && (index == 0 || index == page.featured)) {
                                Text(tr(if (index == 0) R.string.desk_top else R.string.desk_latest),
                                    modifier = Modifier.padding(start = 20.dp, top = 12.dp, end = 20.dp).semantics { heading() },
                                    style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.primary)
                            }
                            val state = when {
                                group == null || snapshot.unfinished(story) != null -> snapshot.readingState(story)
                                group.caughtUp -> ReadingState.READ
                                group.updates.isNotEmpty() -> ReadingState.UPDATED
                                else -> ReadingState.NEW
                            }
                            if (folioNav) {
                                FolioRow(story,page,snapshot,state,cover && index == 0,open = {
                                    val skipped = exposures.opened(story.id)
                                    if (skipped.isNotEmpty()) reader.skipped(snapshot.session?.id, skipped)
                                    order = page?.readingOrder(story.id) ?: stories.map { it.id }
                                    trail = emptyList()
                                    selected = story.id
                                }, explore = { pair ->
                                    val index = TopicIndex(snapshot.edition.events, "", snapshot.edition.editorial)
                                    mapSelection = index.connection(pair, story.id) ?: pair.selection()
                                    navigate(Section.EXPLORE)
                                    scope.launch { lists[Section.EXPLORE.ordinal].scrollToItem(0) }
                                }) {
                                    if (editionTools || !cover && tab != Section.WATCH) {
                                        val hide = {
                                            exposures.reset()
                                            dismissed = dismissed + story.revision
                                        }
                                        FeedMenu(reader, story, snapshot, screen.foreground, hide.takeIf { tab == Section.TODAY })
                                    }
                                }
                                return@editionStories
                            }
                            val finished = state == ReadingState.READ
                            val compactRead = page?.limited == true && !snapshot.profile.paused && finished
                            val lead = !finished && index == 0 && (tab == Section.TODAY || tab == Section.BRIEFING || tab == Section.WEEK) && !compact
                            val active = current?.id == story.id
                            val colors = MaterialTheme.colorScheme
                            Column(Modifier.fillMaxWidth()
                                .background(if (active) colors.primaryContainer else colors.surface)
                                .semantics { this.selected = active }.clickable(role = Role.Button) {
                                val skipped = exposures.opened(story.id)
                                if (skipped.isNotEmpty()) reader.skipped(snapshot.session?.id, skipped)
                                order = page?.readingOrder(story.id) ?: stories.map { it.id }
                                trail = emptyList()
                                selected = story.id
                            }.padding(horizontal = 20.dp).padding(top = if (story.id in byId) 2.dp else 14.dp,
                                bottom = if (compact || finished) 10.dp else 16.dp),
                                verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                if (story.id !in byId) Text(tr(R.string.archive), style = MaterialTheme.typography.labelLarge)
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    if (compactRead) {
                                        val read = tr(R.string.refine_read)
                                        Text("✓", Modifier.padding(end = 10.dp).semantics { contentDescription = read },
                                            color = colors.primary)
                                        Text(story.editionHeadline, Modifier.weight(1f).semantics { heading() },
                                            style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant)
                                    } else Box(Modifier.weight(1f)) { StoryKicker(story, state, page?.limited == true) }
                                    val hide = {
                                        exposures.reset()
                                        dismissed = dismissed + story.revision
                                    }
                                    FeedMenu(reader, story, snapshot, screen.foreground, hide.takeIf { tab == Section.TODAY })
                                }
                                if (tab == Section.WATCH || tab == Section.UPDATES) story.match(snapshot.profile)?.let {
                                    Text(tr(R.string.matches_watch, it), style = MaterialTheme.typography.labelMedium)
                                }
                                val display = story.readingLanguage(snapshot.editionLanguage, snapshot.edition.live)
                                val headline = if (snapshot.edition.live || (page != null && page.featured > 0)) story else group?.lead ?: story
                                val change = if (page?.limited == true && !finished && state != ReadingState.IN_PROGRESS)
                                    headline.catchUp(snapshot.edition.events, snapshot.profile) else null
                                if (!compactRead) Text(passage(headline.editionHeadline, headline.readingLanguage(snapshot.editionLanguage, snapshot.edition.live)), Modifier.semantics { heading() },
                                    color = if (finished) colors.onSurfaceVariant else colors.onSurface,
                                    style = when {
                                        lead -> MaterialTheme.typography.headlineMedium
                                        compact || finished -> MaterialTheme.typography.titleLarge
                                        else -> MaterialTheme.typography.headlineSmall
                                    })
                                val extra = if (headline.id != story.id) story else group?.highlight?.takeUnless { it.id == headline.id }
                                val today = page != null && snapshot.edition.live
                                if (change != null) Text((change.first?.let { tr(it) + " · " } ?: "") + change.second,
                                    style = MaterialTheme.typography.bodyMedium, color = colors.primary)
                                val showSummary = change == null && (!today || index == 0 && !finished || state == ReadingState.UPDATED)
                                val showExtra = extra != null && page?.limited != true && headline.insight?.brief == null
                                val showExtract = !showExtra && showSummary && !finished && headline.insight?.brief == null
                                var expanded by remember(headline.insight?.check) { mutableStateOf(false) }
                                if (extra != null && showExtra) {
                                    if (extra.episode?.rank == 1) Text(
                                        if (group?.developments?.firstOrNull()?.id == extra.id) tr(R.string.desk_newest)
                                        else EditionLabels(snapshot.editionLanguage)("developments"),
                                        style = MaterialTheme.typography.labelMedium, color = colors.primary)
                                    Text(passage(extra.title, extra.readingLanguage(snapshot.editionLanguage, snapshot.edition.live)), style = MaterialTheme.typography.bodyLarge,
                                        color = colors.onSurface, maxLines = 3, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                                } else if (showExtract) {
                                    StoryExtract(story, display, if (expanded) Int.MAX_VALUE else if (lead) 3 else 2)
                                }
                                val facts: @Composable () -> Unit = {
                                    if (group != null) CoverageLabel(group, snapshot.editionLanguage)
                                    else CardStatus(story, snapshot.profile, finished, concise = today)
                                }
                                val inlineEvidence = today && headline.insight?.check?.revision == 2
                                if (!compactRead) InsightLine(headline, snapshot.profile, group?.members.orEmpty(), detail = false, events = snapshot.edition.events,
                                    shownText = if (showExtract) story.visibleSummary(display) else null,
                                    onExpanded = { expanded = it }, showSummary = showSummary, facts = if (inlineEvidence) facts else null)
                                if (!inlineEvidence && !compactRead) facts()
                            }
                            HorizontalDivider(Modifier.padding(horizontal = 20.dp),
                                thickness = if (lead) 2.dp else 1.dp,
                                color = if (lead) colors.primary else colors.outlineVariant)
                        }
                        if (page?.limited == true) item(key = "show-all") {
                            Column(Modifier.fillMaxWidth().padding(16.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                                Text(EditionLabels(snapshot.editionLanguage)("editionEnd"),
                                    style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                AllStories(page.total, stories.size)
                            }
                        }
                    }
                    if (folioNav) FolioNav(snapshot.editionLanguage,tab, { section ->
                        if (section == Section.EXPLORE) mapSelection = MapSelection(EVENT_TOPIC)
                        navigate(section)
                    }, menuOpen) { menuOpen = true }
                }
            }
            if (current != null) Box(Modifier.weight(if (wide) 1.35f else 1f), contentAlignment = Alignment.TopCenter) {
                key(current.id, current.version) {
                    Detail(reader, screen, current, account || leads || removing || (quiet != null && detour == null), next,
                        showNavigation = { navigation = wide || it },
                        advance = { id -> selected = id }, daily = folioReader, caughtUp = caughtUp, quiet = if (detour == null) ::beginQuiet else null,
                        finish = if (detour == null && dailySelection && trail.isEmpty() && order.lastOrNull() == current.id)
                            ({
                                selected = null
                                ending = if (snapshot.profile.paused) EditionEnding.FINISH else EditionEnding.AUTO
                                editionTools = false
                                scope.launch { list.scrollToItem(0) }
                            }) else null,
                        open = { id ->
                            trail = (trail + current.id).takeLast(10)
                            selected = id
                        })
                }
            }
        }
    }
}

@Composable
private fun ClearButton(label: Int, enabled: Boolean = true, clear: () -> Unit) {
    val name = tr(label)
    IconButton(clear, Modifier.semantics { contentDescription = name }, enabled = enabled) {
        Text("×", Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleLarge)
    }
}

@Composable
internal fun SearchField(value: String, label: Int, update: (String) -> Unit) {
    val focus = remember { FocusRequester() }
    val manager = LocalFocusManager.current
    OutlinedTextField(value, update, Modifier.fillMaxWidth().focusRequester(focus),
        singleLine = true, label = { Text(tr(label)) },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { manager.clearFocus() }),
        trailingIcon = {
            if (value.isNotEmpty()) ClearButton(R.string.clear_search) { update(""); focus.requestFocus() }
        })
}

@Composable
internal fun SectionBar(section: Section, navigate: (Section) -> Unit, busy: Boolean, leads: (() -> Unit)? = null, refresh: () -> Unit) {
    val sections = if (section in Section.primary) Section.primary else listOf(section) + Section.primary
    val tab = sections.indexOf(section)
    var menu by remember { mutableStateOf(false) }
    val tabs = rememberLazyListState(initialFirstVisibleItemIndex = tab)
    LaunchedEffect(section) {
        val layout = tabs.layoutInfo
        if (layout.visibleItemsInfo.none { it.index == tab && it.offset >= 0 && it.offset + it.size <= layout.viewportEndOffset })
            tabs.scrollToItem(tab)
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        LazyRow(Modifier.weight(1f).selectableGroup(), state = tabs,
            contentPadding = PaddingValues(start = 8.dp)) {
            itemsIndexed(sections) { index, destination ->
                val active = tab == index
                val colors = MaterialTheme.colorScheme
                Box(Modifier.selectable(active, role = Role.Tab) { navigate(destination) }
                    .heightIn(min = 48.dp), contentAlignment = Alignment.Center) {
                    Text(tr(destination.label), Modifier.padding(horizontal = 8.dp, vertical = 10.dp),
                        style = MaterialTheme.typography.titleSmall,
                        color = if (active) colors.primary else colors.onSurfaceVariant)
                    if (active) Box(Modifier.matchParentSize().padding(horizontal = 8.dp)) {
                        HorizontalDivider(Modifier.align(Alignment.BottomCenter), 3.dp, colors.primary)
                    }
                }
            }
        }
        Box {
            TextButton({ menu = true }, Modifier.expandedState(menu)) {
                Text(tr(R.string.more_sections))
                DisclosureMark(menu)
            }
            DropdownMenu(menu, { menu = false }) {
                Section.more.forEach { destination ->
                    if (destination == Section.SEARCH) HorizontalDivider()
                    DropdownMenuItem({ Text(tr(destination.label)) }, { menu = false; navigate(destination) },
                        modifier = Modifier.semantics { selected = section == destination },
                        trailingIcon = { if (section == destination) Text("✓", Modifier.clearAndSetSemantics {}) })
                }
                if (leads != null) DropdownMenuItem({ Text(tr(R.string.signal_leads)) }, { menu = false; leads() })
                DropdownMenuItem({ Text(tr(R.string.refresh)) }, { menu = false; refresh() }, enabled = !busy)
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
internal fun Modifier.expandedState(expanded: Boolean): Modifier {
    val label = tr(if (expanded) R.string.settings_expanded else R.string.settings_collapsed)
    return semantics { stateDescription = label }
}
