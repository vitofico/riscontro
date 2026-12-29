package io.theficos.riscontro

import java.time.LocalDate
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.time.temporal.ChronoUnit
import java.util.Locale
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

internal fun offlineEdition(stories: List<Story>, events: List<Story>, lang: String, live: Boolean,
    now: ZonedDateTime = ZonedDateTime.now()): String =
    OfflineDocument(stories.distinctBy { it.id }, events, lang.takeIf { it in languages } ?: "en", live).render(now)

private fun String.html() = replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    .replace("\"", "&quot;").replace("'", "&#39;")

private class Directory {
    private val entries = sortedMapOf<String, MutableList<String>>()
    val size get() = entries.size
    fun add(key: String, link: String) {
        entries.getOrPut(key) { mutableListOf() }.add(link)
    }
    fun render(label: String, format: (String) -> String = { it }) = buildString {
        if (entries.isEmpty()) return@buildString
        append("<details><summary>$label</summary><dl>")
        for ((key, links) in entries) {
            append("<dt>${format(key).html()}</dt>")
            for (link in links) append("<dd>$link</dd>")
        }
        append("</dl></details>")
    }
}

private data class Reference(val parent: Story, val source: Source)
private val issues = setOf("correction", "uncertain", "disputed")
private val publicKinds = issues + setOf("overview", "agreement", "emphasis")

private class OfflineDocument(
    val stories: List<Story>, events: List<Story>, val lang: String, val live: Boolean
) {
    private val t = EditionLabels(lang)
    private val copy = t(if (live) "downloaded" else "demo")
    private val dateFormat = DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(Locale.forLanguageTag(lang))
    private fun date(raw: String) = runCatching { LocalDate.parse(raw).format(dateFormat) }.getOrDefault(raw)
    private val byId = (events + stories).associateBy { it.id }
    private val selected = stories.indices.associateBy { stories[it].id }
    private val topics = Directory()
    private val outlets = Directory()
    private val dates = Directory()
    private val languages = Directory()
    private val questions = Directory()
    private val reports = mutableSetOf<String>()
    private val contents = StringBuilder()

    private fun Story.titleHtml(): String {
        val lead = sources.firstOrNull()
        val text = if (lead?.local_only == true) lead.outlet else title
        val code = display_lang?.ifBlank { null } ?: lead?.lang ?: lang
        return """<span lang="${code.html()}">${text.html()}</span>"""
    }

    private fun storyLink(i: Int) = """<a href="#story-$i">${stories[i].titleHtml()}</a>"""

    // Older cached editions may lack summary_kind. Their summaries can also
    // contain a translated headline taken from an earlier personal feed.
    private fun Story.canShowSummary() = summary.isNotBlank() && summary.trim() != title.trim() &&
        sources.none { it.local_only } && (summary_kind !in setOf("", "related") ||
            timeline.all { byId[it]?.sources?.firstOrNull()?.local_only == false })

    private fun article(i: Int, story: Story): String = buildString {
        val day = story.localDay()
        val link = storyLink(i)
        dates.add(day, link)
        topics.add(story.topic, link)
        val country = if (story.country in setOf("IT", "ES", "EU", "WORLD")) t(story.country) else story.country.html()
        val heading = "${date(day).html()} · $country · ${story.topic.html()}"
        append("""<article id="story-$i"><small>$copy · $heading</small><h2>${story.titleHtml()}</h2>""")
        append("<small>${story.id.html()} · ${t("storyVersion")} ${story.version}</small>")
        if (story.canShowSummary()) append("<p>${story.summary.html()}</p>")

        val available = linkedMapOf<String, Reference>()
        fun include(parent: Story) {
            for (source in parent.sources) if (!source.social && source.id.isNotBlank())
                available.putIfAbsent(source.id, Reference(parent, source))
        }
        include(story)
        val register = linkedMapOf<String, Int>()
        available.keys.forEach { register[it] = register.size + 1 }
        val citedBy = mutableMapOf<String, MutableList<String>>()
        var expanded = false
        var omitted = 0
        var count = 0
        for (claim in story.claims) {
            if (claim.kind !in publicKinds || claim.text.isBlank()) continue
            val ids = claim.sources.distinct()
            if (!expanded && ids.any { it !in available }) {
                story.timeline.mapNotNull(byId::get).forEach(::include)
                expanded = true
            }
            // Only register historical sources when every citation resolves.
            if (ids.isEmpty() || ids.any { available[it]?.source?.local_only != false }) {
                omitted++
                continue
            }
            if (live && count == 0) append("<small>${t("aiNote")}</small>")
            count++
            val anchor = "c$i-$count"
            val label = "${t(claim.kind)} $count"
            if (claim.kind in issues)
                questions.add(t(claim.kind), """<a href="#$anchor">${story.titleHtml()} · $label</a>""")
            append("""<section id="$anchor"><h3>$label</h3><p>${claim.text.html()}""")
            for (id in ids) {
                val n = register.getOrPut(id) { register.size + 1 }
                citedBy.getOrPut(id) { mutableListOf() }.add("""<a href="#$anchor">$label</a>""")
                val outlet = available.getValue(id).source.outlet.html()
                append(""" <a href="#s$i-$n" aria-label="[$n] $outlet">[$n]</a>""")
            }
            append("</p></section>")
        }
        if (omitted > 0) append("<small>${t("omitted")} · $omitted</small>")
        contents.append("<li>$link<small>$heading · ${t("sources")} ${register.size} · ${t("compare")} $count</small></li>")
        for ((parentId, ids) in register.keys.groupBy { available.getValue(it).parent.id }) {
            val parent = available.getValue(ids.first()).parent
            val label = if (parentId == story.id) t("sources")
                else "${t("history")} · ${date(parent.localDay()).html()} · ${parent.titleHtml()}"
            append("<h3>$label</h3><ol class=reports>")
            for (id in ids) append(report(i, register.getValue(id), available.getValue(id), citedBy[id].orEmpty()))
            append("</ol>")
        }
        val related = story.timeline.mapNotNull(selected::get).distinct().filter { it != i }
        if (related.isNotEmpty()) append("<p>${t("history")} · ${related.joinToString(" · ", transform = ::storyLink)}</p>")
        append("<small>${t("snapshot")}</small><footer>")
        if (i > 0) append("""<a rel="prev" href="#story-${i - 1}">← ${t("previousStory")}</a>""")
        append("""<a href="#top">↑ ${t("saved")}</a>""")
        if (i < stories.lastIndex) append("""<a rel="next" href="#story-${i + 1}">${t("nextStory")} →</a>""")
        append("</footer></article>")
    }

    private fun report(i: Int, n: Int, ref: Reference, backlinks: List<String>) = buildString {
        val s = ref.source
        val anchor = "s$i-$n"
        if (reports.add(s.id)) {
            val link = """<a href="#$anchor">${stories[i].titleHtml()} [$n]</a>"""
            outlets.add(s.outlet, link)
            if (s.lang.isNotBlank()) languages.add(s.lang.trim().uppercase(), link)
        }
        val title = if (s.local_only) t("online") else s.title.html()
        val sourceType = t(if (s.primary) "institution" else "origin")
        append("""<li id="$anchor" value="$n"><h4>[$n] ${s.outlet.html()} · <span lang="${s.lang.html()}">$title</span></h4>""")
        if (s.update_only) append(t("updatedSource").html() + " · ")
        append("<small>${date(s.date).html()} · $sourceType ${s.credit.html()} · ${s.id.html()} · ${t("storyVersion")} ${ref.parent.version}</small>")
        if (!s.local_only && s.text.isNotBlank()) {
            append("""<small>${t("excerpt")}</small><p lang="${s.lang.html()}">${s.text.html()}</p>""")
        } else if (!s.local_only) append("<small>${t("titleOnly")}</small>")
        val url = s.url.toHttpUrlOrNull()
        if (url != null && url.username.isEmpty() && url.password.isEmpty())
            append("""<a href="${url.toString().html()}" rel="noreferrer noopener">${t("original")} · ${t("online")} · ${url.host.html()}</a>""")
        if (backlinks.isNotEmpty()) append("<small>${t("cited")} · ${backlinks.joinToString(" · ")}</small>")
        append("</li>")
    }

    fun render(now: ZonedDateTime): String {
        val articles = buildString { stories.forEachIndexed { i, story -> append(article(i, story)) } }
        val locale = Locale.forLanguageTag(lang)
        val label = "Riscontro · ${t("saved")} (${stories.size}) · " +
            now.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG).withLocale(locale)).html()
        val created = now.format(DateTimeFormatter.ofLocalizedDateTime(FormatStyle.LONG, FormatStyle.SHORT).withLocale(locale)).html()
        return """<!doctype html><html lang="$lang"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>$label</title>
<style>
body{margin:2rem auto;max-width:42rem;padding:0 1rem;font:1.15rem/1.5 Georgia,serif;color:#172e2a;background:#fcfbf7;overflow-wrap:anywhere}
a,h3{color:#14695d}article{border-top:1px solid;padding:2rem 0}li{margin-bottom:1rem}
small,h3,summary,footer{font:600 .94rem/1.5 system-ui,sans-serif}small{display:block}footer{display:flex;flex-wrap:wrap;justify-content:space-between;margin-top:1rem}
.reports{list-style:none;padding:0}summary{cursor:pointer;padding:.5rem}p{white-space:pre-line}
:target{background:#e7f1e9;outline:2px solid currentColor;outline-offset:3px}
@media screen and (prefers-color-scheme:dark){body{background:#162322;color:#f2efe9}a,h3{color:#89e1ce}:target{background:#24473e}}
@media print{body{margin:0;max-width:none;background:white;color:black}h1,h2,h3,h4,small{break-after:avoid}p{orphans:3;widows:3}footer,details{display:none}:target{outline:none;background:none}article{break-before:page}}
</style></head>
<body id="top"><h1 id="index">$label</h1>
<small>$copy · <time datetime="${now.toOffsetDateTime().truncatedTo(ChronoUnit.SECONDS)}">$created</time></small>
<small>${t("publications")} ${outlets.size} · ${t("sourceLanguages")} ${languages.size} · ${t("reports")} ${reports.size}</small>
<nav aria-labelledby="index">
${topics.render(t("topics"))}${outlets.render(t("sources"))}
${languages.render(t("sourceLanguages"))}${dates.render(t("byDate"), ::date)}
${questions.render(t("issues"))}<ol>$contents</ol>
</nav><main aria-label="${t("saved")}">$articles</main></body></html>"""
    }
}
