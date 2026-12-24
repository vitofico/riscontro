package io.theficos.riscontro

import android.Manifest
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
        if (language !in languages) context.resources else context.createConfigurationContext(
            Configuration(configuration).apply { setLocale(Locale.forLanguageTag(language)) }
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
            ReaderLanguage(screen.snapshot.profile.language) {
                ReaderTheme {
                    Surface(Modifier.fillMaxSize()) {
                        Column(Modifier.safeDrawingPadding().imePadding()) {
                            if (screen.busy || !screen.ready) LinearProgressIndicator(Modifier.fillMaxWidth())
                            screen.problem?.let {
                                Text(tr(it), Modifier.padding(horizontal = 16.dp, vertical = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
                                    color = MaterialTheme.colorScheme.error)
                            }
                            if (screen.ready) key(screen.snapshot.session?.id) {
                                if (screen.snapshot.session == null) SignIn(reader, screen)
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
    var server by remember { mutableStateOf(screen.snapshot.pending?.origin.orEmpty()) }
    var name by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    val valid = remember(server) { runCatching { origin(server) }.isSuccess }
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 440.dp).padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Masthead()
            Text(tr(R.string.tagline), style = MaterialTheme.typography.headlineLarge)
            OutlinedTextField(server, { server = it }, Modifier.fillMaxWidth(), singleLine = true,
                label = { Text(tr(R.string.server)) }, placeholder = { Text("https://news.example.org") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri))
            Button({ reader.browser(server) }, Modifier.fillMaxWidth(), enabled = valid && !screen.busy) {
                Text(tr(R.string.oidc))
            }
            Text(tr(R.string.link_hint), style = MaterialTheme.typography.bodySmall)
            HorizontalDivider()
            OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), singleLine = true,
                label = { Text(tr(R.string.username)) })
            Secret(password, { password = it }, R.string.password)
            OutlinedButton({
                reader.login(server, name, password)
                password = ""
            }, Modifier.fillMaxWidth(), enabled = valid && !screen.busy && name.isNotBlank() && password.isNotEmpty()) {
                Text(tr(R.string.login))
            }
            AppearanceButton()
        }
    }
}

@Composable internal fun Secret(value: String, edit: (String) -> Unit, label: Int) {
    OutlinedTextField(value, edit, Modifier.fillMaxWidth(), singleLine = true,
        label = { Text(tr(label)) }, visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password))
}

@Composable
private fun Newspaper(reader: Reader, screen: Screen, inbox: Int, delivered: () -> Unit) {
    var account by remember { mutableStateOf(false) }
    var selected by remember { mutableStateOf<String?>(null) }
    var tab by remember { mutableIntStateOf(0) }
    LaunchedEffect(inbox) {
        if (inbox > 0) {
            account = false
            selected = null
            tab = 3
            delivered()
        }
    }
    var minutes by remember { mutableIntStateOf(5) }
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
    val digestIds = remember(tab, minutes, since, today, revisions, snapshot.profile.pins) {
        if (tab in 1..2) snapshot.digest(minutes, System.currentTimeMillis(),
            since.takeIf { tab == 2 }).map { it.id } else emptyList()
    }
    val compact = LocalAppearance.current.compact
    val current = snapshot.edition?.events?.find { it.id == selected }
        ?: snapshot.archived.find { it.id == selected }
    val list = rememberLazyListState()
    val exposures = remember(snapshot.lastRefresh) { Exposure() }
    LaunchedEffect(tab, minutes) { list.scrollToItem(0) }
    if (tab == 0 && current == null && !account && !snapshot.profile.paused &&
        !snapshot.profile.chronological && !screen.busy) {
        ObserveEdition(list, exposures)
    }
    val notice = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        reader.notify(allowed)
    }
    LaunchedEffect(current, selected) { if (current == null) selected = null }
    BackHandler(account || selected != null) {
        if (account) account = false else selected = null
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) {
            if (current == null) Masthead() else TextButton({ selected = null }) { Text("← " + tr(R.string.edition)) }
        }
        TextButton({ account = true }) { Text(tr(R.string.account)) }
    }
    if (account) {
        AlertDialog(onDismissRequest = { account = false },
            title = { Text(snapshot.session!!.name) },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    Text(snapshot.session!!.origin)
                    Row {
                        languages.forEach { lang ->
                            TextButton({ reader.edit(Edit("language", lang)) },
                                enabled = lang != snapshot.profile.language) { Text(lang.uppercase()) }
                        }
                    }
                    AppearanceButton()
                    Settings(reader, screen)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(tr(R.string.notifications), Modifier.weight(1f))
                        Switch(snapshot.notifications, { enable ->
                            if (enable && Build.VERSION.SDK_INT >= 33)
                                notice.launch(Manifest.permission.POST_NOTIFICATIONS)
                            else reader.notify(enable)
                        })
                    }
                    if (snapshot.notifications) QuietControls(reader, snapshot.quiet)
                    Text(tr(if (snapshot.edits.isEmpty()) R.string.cache_hint else R.string.pending))
                }
            },
            confirmButton = { TextButton({ account = false }) { Text(tr(R.string.close)) } },
            dismissButton = { TextButton({ reader.logout() }) { Text(tr(R.string.logout)) } })
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= 820.dp
        Row {
            if (wide || current == null) {
                Column(Modifier.weight(1f)) {
                    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Spacer(Modifier.width(8.dp))
                        listOf(R.string.edition, R.string.briefing, R.string.catchup, R.string.updates, R.string.saved, R.string.week, R.string.watch, R.string.ask_all).forEachIndexed { index, label ->
                            FilterChip(tab == index, { tab = index }, { Text(tr(label)) })
                        }
                        TextButton({ reader.refresh() }, enabled = !screen.busy) { Text(tr(R.string.refresh)) }
                    }
                    val stories = remember(snapshot, tab, digestIds, today, screen.across) {
                        val now = System.currentTimeMillis()
                        when (tab) {
                            1, 2 -> {
                                val byId = snapshot.edition?.events.orEmpty().associateBy { it.id }
                                digestIds.mapNotNull { byId[it] }
                            }
                            3 -> snapshot.ranked(now).filter { it.update(snapshot.profile) }
                            4 -> (snapshot.ranked(now) + snapshot.archived).filter { it.saved(snapshot.profile) }.distinctBy { it.id }
                            5 -> snapshot.week(today)
                            6 -> snapshot.ranked(now).filter { it.match(snapshot.profile) != null }
                            7 -> emptyList()
                            else -> snapshot.ranked(now)
                        }
                    }
                    if ((tab in 1..2 || tab == 5) && current == null && !account)
                        Listen(stories, snapshot.editionLanguage)
                    LazyColumn(state = list, modifier = Modifier.fillMaxSize()) {
                        if (tab == 6) item { WatchControls(reader, screen) }
                        if (tab == 7) {
                            item { AcrossSearch(reader, screen) }
                            val response = screen.across
                            if (response != null) {
                                val sources = response.events.flatMap { it.sources }.distinctBy { it.id }
                                if (response.claims.isEmpty()) item { Text(tr(R.string.insufficient), Modifier.padding(16.dp)) }
                                items(response.claims) { claim ->
                                    Box(Modifier.padding(12.dp)) { ClaimCard(claim, sources) }
                                }
                                items(response.events) { event ->
                                    if (snapshot.edition?.events?.any { it.id == event.id } == true)
                                        TextButton({ selected = event.id }) { Text(event.title) }
                                }
                            }
                        }
                        if (tab <= 2) item {
                            EditionHeading(if (tab == 1) today else day, since.takeIf { tab == 2 }, minutes.takeIf { tab > 0 }) { minutes = it }
                        }
                        if (tab != 7 && stories.isEmpty() && !screen.busy) item { Text(tr(R.string.empty), Modifier.padding(20.dp)) }
                        itemsIndexed(stories, key = { _, story -> story.id }) { index, story ->
                            val lead = index == 0 && (tab <= 2 || tab == 5) && !compact
                            Column(Modifier.fillMaxWidth().clickable(role = Role.Button) {
                                val skipped = exposures.opened(story.id)
                                if (skipped.isNotEmpty()) reader.skipped(snapshot.session?.id, skipped)
                                selected = story.id
                            }.padding(horizontal = 16.dp, vertical = if (compact) 8.dp else 16.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                Text("${story.country} · ${story.topic} · ${story.localDay()}",
                                    color = MaterialTheme.colorScheme.primary,
                                    style = MaterialTheme.typography.labelLarge)
                                if (tab == 6 || tab == 3) story.match(snapshot.profile)?.let {
                                    Text(tr(R.string.matches_watch, it), style = MaterialTheme.typography.labelMedium)
                                }
                                Text(story.title, Modifier.semantics { heading() },
                                    style = when {
                                        lead -> MaterialTheme.typography.headlineLarge
                                        compact -> MaterialTheme.typography.titleLarge
                                        else -> MaterialTheme.typography.headlineSmall
                                    })
                                if (story.summary.isNotBlank() && !compact) Text(story.summary, maxLines = if (lead) 4 else 2)
                                if (tab == 1 || tab == 2) Text(tr(R.string.read_estimate, (story.seconds() + 59) / 60),
                                    style = MaterialTheme.typography.labelMedium)
                                if (snapshot.edition?.live == true) EvidenceLabel(story)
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
                key(current.id, current.version) { Detail(reader, screen, current) { selected = it } }
            }
        }
    }
}

@Composable
private fun Settings(reader: Reader, screen: Screen) {
    val profile = screen.snapshot.profile
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("IT", "ES").forEach { country ->
            val pinned = country in profile.pins
            FilterChip(pinned, {
                val pins = if (pinned) profile.pins - country else profile.pins + country
                reader.edit(Edit("pins", values = pins))
            }, { Text(country) })
        }
    }
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(profile.paused, role = Role.Switch) {
        reader.edit(Edit("paused", enabled = it))
    }, verticalAlignment = Alignment.CenterVertically) {
        Text(tr(R.string.pause_learning), Modifier.weight(1f))
        Switch(profile.paused, null)
    }
    val edition = screen.snapshot.edition ?: return
    val budget = edition.budget
    Text(tr(R.string.budget, budget.spent, budget.limit))
    edition.usage?.let { Text(tr(R.string.cache_hits, it.cacheHits)) }
    var limits by remember { mutableStateOf(false) }
    TextButton({ limits = !limits }) { Text(tr(R.string.adjust)) }
    if (limits) {
        var limit by remember(budget.limit) { mutableStateOf(budget.limit.toString()) }
        var automatic by remember(budget.automatic) { mutableStateOf(budget.automatic.toString()) }
        val validLimit = limit.length <= 4 && (limit.toIntOrNull() ?: -1) in 0..1000
        val validAutomatic = automatic.length <= 3 && (automatic.toIntOrNull() ?: -1) in 0..100
        OutlinedTextField(limit, { limit = it }, singleLine = true, isError = !validLimit,
            supportingText = { Text("0–1000") },
            label = { Text(tr(R.string.limit)) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
        OutlinedTextField(automatic, { automatic = it }, singleLine = true, isError = !validAutomatic,
            supportingText = { Text("0–100%") },
            label = { Text(tr(R.string.automatic)) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
        Button({ reader.budget(limit.toInt(), automatic.toInt()) },
            enabled = !screen.busy && validLimit && validAutomatic &&
                (limit.toIntOrNull() != budget.limit || automatic.toIntOrNull() != budget.automatic)) { Text(tr(R.string.save)) }
    }
    edition.sources?.let { selection ->
        var show by remember { mutableStateOf(false) }
        TextButton({ show = !show }) { Text(tr(R.string.publishers)) }
        if (show) {
            var muted by remember(selection) { mutableStateOf(selection.muted) }
            selection.outlets.forEach { outlet ->
                Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(
                    outlet !in muted, enabled = !screen.busy, role = Role.Checkbox
                ) { enable -> muted = if (enable) muted - outlet else muted + outlet },
                    verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(outlet !in muted, null, enabled = !screen.busy)
                    Text(outlet, style = MaterialTheme.typography.bodyMedium)
                }
            }
            Button({ reader.sources(muted) }, enabled = !screen.busy && muted.toSet() != selection.muted.toSet() &&
                selection.outlets.any { !it.startsWith("@") && it !in muted }) { Text(tr(R.string.save)) }
        }
    }
}
