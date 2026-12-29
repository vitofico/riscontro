package io.theficos.riscontro

import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import org.junit.Assert.*
import org.junit.Test

class OfflineEditionTest {
    private val source = Source("current", "Diario", "es", "Titular", "2026-03-02",
        url = "https://example.org/a?x=1&y=2", text = "Texto <script>")
    private val earlier = source.copy(id = "prior", outlet = "Journal", lang = "fr", date = "2026-03-01")
    private val prior = Story("past", 1, "Earlier", earlier.date, "History", "EU",
        listOf(earlier, earlier.copy(id = "extra", lang = "it", outlet = "Notizie")))
    private val story = Story("now", 2, "Vote <script>", source.date, "Housing", "ES",
        listOf(source, source.copy(id = "post", outlet = "Social", social = true, lang = "de")),
        timeline = listOf("past"), claims = listOf(
            Claim("correction", "Revised", listOf("current", "prior", "prior")),
            Claim("disputed", "Disputed", listOf("current")),
            Claim("uncertain", "Pending", listOf("current")),
            Claim("answer", "Private answer", listOf("current")),
            Claim("correction", "Hidden", listOf("post")),
            Claim("uncertain", "Unresolved", listOf("extra", "missing"))
        ))

    @Test fun onlyIndexesResolvedEvidenceAndUniqueReports() {
        val html = offlineEdition(listOf(story), listOf(story, prior), "en", true)
        val nav = html.substringBefore("</nav>")
        assertTrue("Publications 2 · Source languages 2 · Distinct reports 2" in html)
        assertTrue("""<dt>ES</dt><dd><a href="#s0-1">""" in nav)
        assertTrue("""<dt>FR</dt><dd><a href="#s0-2">""" in nav)
        assertTrue("Vote &lt;script&gt;" in nav)
        assertTrue("https://example.org/a?x=1&amp;y=2" in html)
        assertTrue("default-src 'none'" in html)
        for (excluded in listOf("Hidden", "Unresolved", "Private answer", "Notizie", "Social", "<script>"))
            assertFalse(excluded, excluded in html)
        listOf("Correction", "Disputed points", "Open questions").forEachIndexed { i, label ->
            assertTrue("""<dt>$label</dt><dd><a href="#c0-${i + 1}">""" in nav)
        }
        assertTrue("""<a href="#c0-1">Correction 1</a>""" in html.substringAfter("</nav>"))
    }

    @Test fun datesAndAnchorsWorkInEveryLanguage() {
        for (lang in languages) {
            val html = offlineEdition(listOf(story, prior, story), listOf(prior), lang, false)
            assertTrue("""<html lang="$lang">""" in html)
            val date = DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(Locale.forLanguageTag(lang))
            val first = html.indexOf("<dt>${LocalDate.parse(prior.date).format(date)}</dt>")
            assertTrue(first >= 0)
            assertTrue(html.indexOf("<dt>${LocalDate.parse(story.date).format(date)}</dt>") > first)
            assertFalse("""href="#s1-1"""" in html.substringBefore("</nav>"))
            assertTrue("href=\"#story-1\"" in html)
            val ids = Regex(" id=\"([^\"]+)\"").findAll(html).map { it.groupValues[1] }.toList()
            assertEquals(ids.distinct(), ids)
            Regex("href=\"#([^\"]+)\"").findAll(html).forEach { assertTrue(it.value, it.groupValues[1] in ids) }
        }
    }

    @Test fun redactsPrivateMaterialIncludingTranslatedAndHistoricalHeadlines() {
        val secret = prior.copy(title = "Translated private", summary = "Original private",
            sources = listOf(earlier.copy(local_only = true, title = "Private title", text = "Private excerpt")))
        val related = story.copy(summary_kind = "related", summary = "Derived private headline")
        for (selected in listOf(listOf(related), listOf(related, secret))) {
            val html = offlineEdition(selected, listOf(secret), "en", true)
            assertFalse("private" in html.lowercase())
            assertFalse("Revised" in html)
            if (secret in selected) {
                assertTrue("Journal" in html)
                assertTrue("https://example.org" in html.substringAfter("""<article id="story-1">"""))
            }
        }
        assertFalse("Derived" in offlineEdition(listOf(related), emptyList(), "en", true))
    }

    @Test fun rejectsUnsafeLinksAndEscapesMetadata() {
        val malicious = story.copy(id = "<svg>", topic = "<svg>", date = "<svg>", country = "<svg>",
            display_lang = "\"><svg>", sources = listOf(
                source.copy(lang = "\"><svg>", url = "javascript:alert(1)"),
                earlier.copy(url = "https://user:password@example.org")
            ))
        val html = offlineEdition(listOf(malicious), emptyList(), "en\"><svg>", false)
        for (bad in listOf("<svg>", "javascript:", "password", "example.org"))
            assertFalse(bad, bad in html.lowercase())
        assertTrue("&lt;svg&gt;" in html)
    }

    @Test fun exportDateReadsNaturallyAndKeepsTheExactTime() {
        val now = java.time.ZonedDateTime.parse("2026-12-29T08:15:03.123456+01:00[Europe/Rome]")
        val html = offlineEdition(listOf(story), listOf(story), "it", true, now)
        val visible = html.replace(Regex("<[^>]*>"), "")
        assertTrue("(1) · 29 dicembre 2026</title>" in html)
        assertTrue(Regex("""<time datetime="2026-12-29T08:15:03\+01:00">29 dicembre 2026[^<]*08:15</time>""") in html)
        assertFalse("2026-12-29" in visible)
    }
}
