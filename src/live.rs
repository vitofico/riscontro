//! Input destinations come from the operator catalogue. Article links
//! are for navigation only. Never fetch them or render provider markup.
use crate::types::{Event, Source};
use chrono::{DateTime, NaiveDate, Utc};
use futures::{StreamExt, stream};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashSet},
    net::IpAddr,
    time::Duration,
};

mod listings;
pub mod review;
mod validators;
pub(crate) use listings::programme_listing;

#[derive(Clone, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    #[serde(default)]
    kind: String,
    outlet: String,
    lang: String,
    url: String,
    #[serde(default)]
    excerpt: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    summary: bool,
    #[serde(default)]
    country: String,
    #[serde(default)]
    social: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    did: String,
}
pub(crate) fn digest(data: impl AsRef<[u8]>) -> String {
    Sha256::digest(data)[..12]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(crate) fn visible(text: &str, max: usize) -> String {
    use scraper::Node;
    // Only these leave the words on both sides of a tag joined.
    const INLINE: &[&str] = &[
        "a", "abbr", "b", "bdi", "bdo", "cite", "code", "del", "dfn", "em", "font", "i", "ins",
        "kbd", "mark", "q", "s", "small", "span", "strike", "strong", "sub", "sup", "time", "tt",
        "u", "var", "wbr",
    ];
    let html = scraper::Html::parse_fragment(text);
    let block = |node: &Node| matches!(node, Node::Element(tag) if !INLINE.contains(&tag.name()));
    let mut joined = String::new();
    let mut last = None;
    for node in html.root_element().descendants() {
        if block(node.value()) {
            joined.push(' ');
        }
        let Node::Text(text) = node.value() else {
            continue;
        };
        let parent = node.ancestors().find(|n| block(n.value()));
        if parent.is_some_and(
            |n| matches!(n.value(), Node::Element(tag) if matches!(tag.name(), "script" | "style")),
        ) {
            continue;
        }
        // The previous words ended in another paragraph.
        let paragraph = parent.map(|n| n.id());
        if last != paragraph {
            joined.push(' ');
            last = paragraph;
        }
        joined.push_str(text);
    }
    plain(&joined, max)
}

// Tidy text that carries no markup. A post may contain a less than sign.
fn plain(text: &str, max: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut result: String = text
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(max + 1)
        .collect();
    if result.chars().count() > max {
        result.pop();
        if let Some(i) = result.rfind(' ') {
            result.truncate(i);
        }
        result.push('…');
    }
    result
}

fn article(href: &str, feed: &Feed) -> Option<String> {
    let url = Url::parse(&feed.url).ok()?;
    let host = url.host_str()?;
    // A publisher may serve RSS on a dedicated distribution host.
    // These are exact article destinations, never extra fetch targets.
    let destination = match host {
        "rss.sueddeutsche.de" => "www.sueddeutsche.de",
        "feeds.elpais.com" => "elpais.com",
        "e00-elmundo.uecdn.es" => "www.elmundo.es",
        _ => host,
    };
    canonical_article(href, destination)
}

// Retired ingestion flags may remain in the seven-day article cache.
// Re-enable only known feed destinations. Never promote old private text.
pub(crate) fn upgrade_article(mut source: Source) -> Source {
    if source.local_only && !source.social {
        static FEEDS: std::sync::OnceLock<Vec<Feed>> = std::sync::OnceLock::new();
        let feeds = FEEDS.get_or_init(|| {
            serde_json::from_str(include_str!("../sources.json")).expect("built-in feeds")
        });
        if feeds.iter().any(|f| {
            f.summary
                && f.outlet == source.outlet
                && f.lang == source.lang
                && article(&source.url, f).is_some()
        }) {
            source.private_preview.clear();
            source.text.clear();
            source.local_only = false;
        }
    }
    source
}

fn canonical_article(href: &str, host: &str) -> Option<String> {
    let mut u = Url::parse(href).ok()?;
    if u.scheme() != "https"
        || u.host_str() != Some(host)
        || u.port().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.as_str().len() > 2048
        || u.path() == "/"
    {
        return None;
    }
    u.set_fragment(None);
    let keep: Vec<_> = u
        .query_pairs()
        .filter(|(k, _)| !k.starts_with("utm_") && k != "fbclid")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    u.set_query(None);
    if !keep.is_empty() {
        u.query_pairs_mut().extend_pairs(keep);
    }
    Some(u.into())
}

// Every wire that can be the origin of a report. Copies share its credit.
const WIRES: &[&str] = &[
    "Europa Press",
    "Associated Press",
    "Reuters",
    "AFP",
    "EFE",
    "ANSA",
    "dpa",
    "Adnkronos",
    "LaPresse",
    "Askanews",
    "PTI",
    "ANI",
    "APA",
    "AGI",
];

// Publishers often prefix wire credits with punctuation, e.g. "(EFE)".
pub(crate) fn agency(title: &str, text: &str) -> Option<&'static str> {
    agency_credits(&format!("{title} {text}"), false)
        .into_iter()
        .next()
}

fn agency_credits(text: &str, author: bool) -> Vec<&'static str> {
    let split = |s: &str| {
        s.split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let words = split(&text.to_lowercase());
    let named = |name: &str| {
        let name = split(&name.to_lowercase());
        words.windows(name.len()).any(|w| w == name)
    };
    // Short names are also words and initials. Read them in capitals, alone
    // in brackets or in an author field without another word in capitals.
    let short = |w: &str| matches!(w, "AP" | "PTI" | "ANI" | "APA" | "AGI");
    let credit = |s: &str| {
        let words = split(s);
        let plain = |w: &String| {
            short(w)
                || WIRES.iter().any(|name| name.eq_ignore_ascii_case(w))
                || (author && (w.chars().count() == 1 || !w.chars().all(char::is_uppercase)))
        };
        if words.iter().all(plain) {
            words.into_iter().filter(|w| short(w)).collect()
        } else {
            Vec::new()
        }
    };
    // "Pakistan Tehreek-e-Insaf (PTI)" explains its own initials, unless the
    // name is the agency's. A dateline in capitals explains nothing.
    let glossed = |before: &str| -> String {
        if ["Press Trust", "Presse Agentur", "News International"]
            .iter()
            .any(|name| named(name))
        {
            return String::new();
        }
        let name = before
            .rsplit([',', ':', ';', '.'])
            .next()
            .unwrap_or_default();
        let mut initials: Vec<char> = split(name)
            .iter()
            .rev()
            .filter(|w| w.as_str() != "e")
            .map_while(|w| {
                let first = w.chars().next()?;
                (first.is_uppercase() && w.chars().any(char::is_lowercase)).then_some(first)
            })
            .collect();
        initials.reverse();
        initials.into_iter().collect()
    };
    let initials = if author {
        credit(text)
    } else {
        text.match_indices(['(', '['])
            .filter_map(|(at, open)| {
                let inside = text[at + open.len()..].split([')', ']']).next()?;
                let explained = glossed(&text[..at]);
                Some(
                    credit(inside)
                        .into_iter()
                        .filter(move |w| !explained.ends_with(w.as_str())),
                )
            })
            .flatten()
            // In a headline this usually means artificial general intelligence.
            .filter(|w| w != "AGI")
            .collect()
    };
    WIRES
        .iter()
        .copied()
        .filter(|&name| {
            let initial = if name == "Associated Press" {
                "AP"
            } else {
                name
            };
            initials.iter().any(|w| w == initial) || (!short(name) && named(name))
        })
        .collect()
}

#[derive(Default)]
struct Intake {
    status: &'static str,
    received: usize,
    missing_title: usize,
    invalid_destination: usize,
    bytes: usize,
    phase: &'static str,
    cache: &'static str,
    cache_write: &'static str,
    rejected: usize,
    duplicate: usize,
    expired: usize,
    overflow: usize,
    linked: std::collections::HashMap<String, String>,
}

fn format_hint(url: &str, title: &str) -> &'static str {
    let Ok(url) = Url::parse(url) else {
        return "unknown";
    };
    let path = url.path();
    if path.contains("/video/") || path.contains("/videos/") {
        "video"
    } else if path.contains("/maratona/")
        || path.contains("/live/")
        || path.contains("/en-directo/")
    {
        "live"
    } else if title
        .to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|t| matches!(t, "interview" | "intervista" | "entrevista"))
    {
        "interview"
    } else if path.contains("/articoli/") || path.contains("/articles/") {
        "article"
    } else {
        "unknown"
    }
}

// Use only material provided in a permitted feed. Never combine fragments
// into a fabricated quotation or fetch the linked article.
pub(crate) fn card_excerpt(text: &str) -> String {
    let mut result: String = text.chars().take(239).collect();
    if let Some(i) = result.rfind(". ") {
        result.truncate(i + 1)
    } else {
        if let Some(i) = result.rfind(' ') {
            result.truncate(i)
        }
        result.push('…');
    }
    result
}
fn excerpt(title: &str, summary: Option<&str>, body: Option<&str>) -> String {
    bounded_excerpt(title, summary, body, 240)
}

// Only the bundled, excerpt-enabled feeds can supply a longer passage.
// Keep short previews for cards and never retain the entire article body.
fn public_excerpt(title: &str, summary: Option<&str>, body: Option<&str>) -> String {
    let brief = excerpt(title, summary, body);
    let Some(body) = body else { return brief };
    let size = visible(body, 2000).chars().count();
    let limit = (size / 2).min(960);
    if limit <= 240 {
        return brief;
    }
    let extended = bounded_excerpt(title, None, Some(body), limit);
    if extended.chars().count() > brief.chars().count() {
        extended
    } else {
        brief
    }
}

fn bounded_excerpt(title: &str, summary: Option<&str>, body: Option<&str>, limit: usize) -> String {
    let candidate = |raw: &str| {
        let cleaned = visible(raw, limit + 260);
        let text = cleaned
            .strip_prefix(title)
            .filter(|tail| !tail.starts_with(char::is_alphanumeric))
            .map(|tail| tail.trim_start_matches([' ', '.', ':', '–', '—', '-']))
            .unwrap_or(&cleaned);
        if text.trim_end_matches(['.', '…', ' ']).to_lowercase()
            == title.trim_end_matches(['.', '…', ' ']).to_lowercase()
        {
            return String::new();
        }
        let mut result: String = text.chars().take(limit).collect();
        if result.len() < text.len() {
            result.pop();
            if let Some(i) = result.rfind(' ') {
                result.truncate(i);
            }
            result.push('…');
        }
        if result.ends_with('…') {
            if let Some((i, mark)) = result.match_indices(['.', '!', '?']).rev().find(|(i, _)| {
                result[*i + 1..].starts_with(' ') && result[..*i].chars().count() >= 100
            }) {
                result.truncate(i + mark.len());
            } else {
                result = format!("{}…", result.trim_end_matches(['…', '.', ' ']));
            }
        }
        result
    };
    let summary = summary.map(candidate).unwrap_or_default();
    if summary.chars().count() >= 100 {
        return summary;
    }
    let body = body.map(candidate).unwrap_or_default();
    if body.chars().count() > summary.chars().count() {
        body
    } else {
        summary
    }
}

#[test]
fn public_context_extends_only_a_permitted_partial_body() {
    let body = "La documentazione ricostruisce le tappe della decisione e i criteri del bando. "
        .repeat(35);
    let text = public_excerpt("Una notizia", Some("Breve."), Some(&body));
    assert!((650..=960).contains(&text.chars().count()));
    assert!(text.ends_with('.'));
    assert!(excerpt("Una notizia", Some(&body), None).chars().count() <= 240);
    assert_eq!(public_excerpt("Titolo", Some("Somma."), None), "Somma.");
}

#[test]
fn permitted_context_skips_headline_repetition_and_stays_bounded() {
    assert_eq!(excerpt("Berlin", Some("Berlin."), None), "");
    assert_eq!(
        excerpt(
            "Berlin",
            Some("Berlin"),
            Some("<p>Berlin – Le texte intégral.</p>")
        ),
        "Le texte intégral."
    );
    assert!(
        excerpt("Vote", None, Some(&"Été ".repeat(120)))
            .chars()
            .count()
            <= 240
    );
}
// These RSS dates have no offset. Use the calendar date for freshness
// without publishing an invented instant or changing other publishers.
fn market_day(feed: &Feed) -> bool {
    feed.url.starts_with("https://it.investing.com/rss/news_")
}

// Normalize the parser's zoned timestamps before comparing dates or building IDs.
pub(crate) fn feed_time(value: &jiff::ZonedDateTime) -> Option<DateTime<Utc>> {
    std::time::SystemTime::try_from(value)
        .ok()
        .map(DateTime::from)
}

fn report(feed: &Feed, e: feed_rs::model::Entry, published: DateTime<Utc>) -> Option<Source> {
    let title_fingerprint = digest(&e.title.as_ref()?.content);
    let language = e
        .language
        .as_deref()
        .and_then(|s| s.split('-').next())
        .map(str::to_ascii_lowercase)
        .filter(|s| crate::LANGUAGES.contains(&s.as_str()))
        .unwrap_or_else(|| feed.lang.clone());
    let alternate = |link: &feed_rs::model::Link| {
        link.rel
            .as_deref()
            .is_none_or(|rel| rel.eq_ignore_ascii_case("alternate"))
            && link.media_type.as_deref().is_none_or(|value| {
                matches!(
                    value.split(';').next().unwrap_or("").trim(),
                    "text/html" | "application/xhtml+xml"
                )
            })
    };
    let url = e
        .links
        .iter()
        .filter(|l| alternate(l))
        .filter(|l| {
            l.href_lang.as_deref().is_none_or(|lang| {
                lang.split('-')
                    .next()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&language))
            })
        })
        .filter_map(|l| {
            Some((
                (l.rel.is_none(), l.media_type.is_none()),
                article(&l.href, feed)?,
            ))
        })
        .min_by_key(|(rank, _)| *rank)?
        .1;
    // Keep only identifiers. A declaration can join two already collected
    // articles at this publisher, never introduce another fetch destination.
    let translations = e
        .links
        .iter()
        .filter(|l| alternate(l) && l.href_lang.is_some())
        .filter_map(|l| article(&l.href, feed))
        .filter(|other| other != &url)
        .map(digest)
        .take(16)
        .collect();
    let raw_title = e.title?.content;
    let title = visible(&raw_title, 220);
    let clipped_title = title.ends_with('…') && visible(&raw_title, 221) != title;
    if title.is_empty()
        || (market_day(feed) && title.to_ascii_lowercase().contains("investingpro"))
        || (feed.url.starts_with("https://www.istat.it/tema/")
            && !url.starts_with("https://www.istat.it/comunicato-stampa/"))
    {
        return None;
    }
    // RSS description / Atom summary only. Never fall back to content:encoded.
    let mut text = if feed.summary {
        let preview = excerpt(&title, e.summary.as_ref().map(|s| s.content.as_str()), None);
        let clean = without_teaser(&feed.outlet, &preview);
        if clean == title || matches!(clean, "Leer" | "mehr..." | "mehr…" | "Read more") {
            String::new()
        } else {
            clean.to_owned()
        }
    } else {
        String::new()
    };
    let mut byline = String::new();
    if feed.excerpt {
        text = public_excerpt(
            &title,
            e.summary.as_ref().map(|s| s.content.as_str()),
            e.content.as_ref().and_then(|c| c.body.as_deref()),
        );
        let mut credited = HashSet::new();
        let authors = e
            .authors
            .iter()
            .filter_map(|author| author.name.as_deref())
            .map(|name| visible(name, 80))
            .filter(|name| !name.is_empty() && !name.contains('@'))
            .filter(|name| credited.insert(name.to_lowercase()))
            .take(4)
            .collect::<Vec<_>>();
        byline = authors[..authors.len().min(3)].join(", ");
        if authors.len() > 3 {
            byline.push_str(" …");
        }
    }
    let timestamp = |dt: DateTime<Utc>| dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    // Even headline-only feeds may identify a wire in the author field.
    // Inspect the attribution without storing a byline or article body.
    let agencies = e
        .authors
        .iter()
        .filter_map(|author| author.name.as_deref())
        .flat_map(|name| agency_credits(name, true))
        .collect::<BTreeSet<_>>();
    let joint_agencies = if agencies.len() > 1 {
        agencies.iter().map(|name| name.to_string()).collect()
    } else {
        Vec::new()
    };
    // A joint dispatch cannot add independent corroboration to either wire.
    let wire = if agencies.len() > 1 {
        Some("unknown")
    } else {
        agencies.first().copied()
    };
    let origin = wire
        .or_else(|| agency(&title, &text))
        .or_else(|| agency(&byline, ""))
        .map_or_else(|| feed.outlet.clone(), str::to_owned);
    let publisher_id = Url::parse(&url)
        .ok()?
        .host_str()?
        .trim_start_matches("www.")
        .to_owned();
    let origin_basis = if wire.is_some() || agency(&byline, "").is_some() {
        "author"
    } else if agency(&title, "").is_some() {
        "title"
    } else if origin != feed.outlet {
        "excerpt"
    } else {
        "publisher"
    };
    let credits = byline.to_lowercase();
    let credit_kind = if [
        "in partnership with",
        "in collaborazione con",
        "en colaboración con",
        "en partenariat avec",
        "in zusammenarbeit mit",
        "joint investigation",
    ]
    .iter()
    .any(|term| credits.contains(term))
    {
        "partner"
    } else if wire.is_some()
        && [
            "additional reporting",
            "adapted by",
            "con aportaciones",
            "adattamento",
            "avec la rédaction",
            "bearbeitet von",
        ]
        .iter()
        .any(|term| credits.contains(term))
    {
        "adaptation"
    } else {
        ""
    };
    Some(Source {
        publisher_id,
        title_fingerprint,
        change_window: vec![],
        reference_kind: String::new(),
        lookup_terms: Vec::new(),
        origin_basis: origin_basis.into(),
        source_time: String::new(),
        credit_kind: credit_kind.into(),
        translations,
        joint_agencies,
        clipped_title,
        editorial_end: None,
        occurrence_date: occurrence_date(&title),
        retrospective: retrospective(&title),
        update_only: e.published.is_none(),
        context_only: false,
        country_hint: if feed.outlet == "elDiario.es"
            && [
                "/politica/",
                "/madrid/",
                "/catalunya/",
                "/canariasahora/",
                "/andalucia/",
                "/euskadi/",
                "/comunitat-valenciana/",
                "/galicia/",
                "/extremadura/",
                "/castilla-la-mancha/",
                "/aragon/",
            ]
            .iter()
            .any(|part| url.contains(part))
        {
            "ES".into()
        } else {
            feed.country.clone()
        },
        guid: if e.id.trim().is_empty() {
            String::new()
        } else {
            digest(serde_json::to_vec(&(&feed.url, &feed.lang, &e.id)).ok()?)
        },
        published_at: timestamp(published),
        updated_at: e
            .updated
            .as_ref()
            .and_then(feed_time)
            .filter(|d| *d > published)
            .map(timestamp)
            .unwrap_or_default(),
        byline,
        format: format_hint(&url, &title).into(),
        id: digest(&url),
        url,
        title,
        text,
        origin,
        date: published.date_naive().to_string(),
        outlet: feed.outlet.clone(),
        lang: language,
        social: false,
        private_preview: String::new(),
        local_only: false,
        primary: feed.kind == "primary",
    })
}

// feed-rs normalizes dates to UTC. Preserve explicit offsets for display
// only if both the entry position and parsed instant agree.
fn source_times(bytes: &[u8]) -> Vec<Vec<DateTime<chrono::FixedOffset>>> {
    use quick_xml::events::Event;
    let mut xml = quick_xml::Reader::from_reader(bytes);
    let mut dates = Vec::new();
    let mut inside = false;
    let mut current = Vec::new();
    loop {
        match xml.read_event() {
            Ok(Event::Start(e)) if matches!(e.local_name().as_ref(), b"entry" | b"item") => {
                if inside {
                    return Vec::new();
                }
                inside = true;
            }
            Ok(Event::End(e)) if matches!(e.local_name().as_ref(), b"entry" | b"item") => {
                dates.push(std::mem::take(&mut current));
                inside = false;
            }
            Ok(Event::Start(e))
                if inside
                    && matches!(
                        e.local_name().as_ref(),
                        b"published" | b"pubDate" | b"updated" | b"date"
                    ) =>
            {
                if let Ok(value) = xml.read_text(e.name())
                    && value.len() < 80
                    && let Ok(value) = std::str::from_utf8(value.as_ref())
                    && let Ok(time) = DateTime::parse_from_rfc3339(value.trim())
                        .or_else(|_| DateTime::parse_from_rfc2822(value.trim()))
                {
                    current.push(time);
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return Vec::new(),
            _ => {}
        }
    }
    dates
}

fn parse_reports(
    feed: &Feed,
    bytes: &[u8],
    intake: &mut Intake,
    today: Option<NaiveDate>,
) -> Option<Vec<Source>> {
    // IDs synthesized by the library are not publisher-supplied GUIDs.
    let mut parser = feed_rs::parser::Builder::new()
        .base_uri(Some(&feed.url))
        .id_generator(|_, _, _| String::new());
    if market_day(feed) {
        parser = parser.timestamp_parser(|value| {
            let time =
                chrono::NaiveDateTime::parse_from_str(value.trim(), "%Y-%m-%d %H:%M:%S").ok()?;
            Some(
                jiff::Timestamp::from_second(time.and_utc().timestamp())
                    .ok()?
                    .to_zoned_datetime(jiff::tz::TimeZone::UTC),
            )
        });
    }
    let parsed = parser.build().parse(bytes).ok()?;
    intake.received = parsed.entries.len();
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    let times = if market_day(feed) {
        vec![]
    } else {
        source_times(bytes)
    };
    for (index, entry) in parsed.entries.into_iter().enumerate() {
        let Some(published) = entry
            .published
            .as_ref()
            .or(entry.updated.as_ref())
            .and_then(feed_time)
        else {
            intake.rejected += 1;
            continue;
        };
        if today.is_some_and(|day| !(0..=14).contains(&(day - published.date_naive()).num_days())) {
            intake.expired += 1;
            continue;
        }
        if entry
            .title
            .as_ref()
            .is_none_or(|t| visible(&t.content, 220).is_empty())
        {
            intake.missing_title += 1;
            intake.rejected += 1;
            continue;
        }
        if !entry.links.iter().any(|l| article(&l.href, feed).is_some()) {
            intake.invalid_destination += 1;
            intake.rejected += 1;
            continue;
        }
        let Some(mut row) = report(feed, entry, published).filter(|r| !programme_listing(r)) else {
            intake.rejected += 1;
            continue;
        };
        if times.len() == intake.received
            && let Some(local) = times
                .get(index)
                .and_then(|dates| dates.iter().find(|time| **time == published))
        {
            row.source_time = local.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        }
        if seen.insert(row.id.clone()) {
            rows.push(row);
        } else {
            intake.duplicate += 1;
        }
    }
    rows.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    if market_day(feed) {
        for row in &mut rows {
            row.published_at.clear();
            row.updated_at.clear();
        }
    }
    intake.overflow = rows.len().saturating_sub(28);
    rows.truncate(28);
    mark_repeated_endings(&mut rows);
    Some(rows)
}

#[cfg(test)]
fn reports(feed: &Feed, bytes: &[u8]) -> Option<Vec<Source>> {
    parse_reports(feed, bytes, &mut Intake::default(), None)
}

fn linked_article(post: &Value, handle: &str) -> Option<String> {
    // Only compare direct links on the publisher’s own domain. Never resolve
    // shorteners, fetch destinations or substitute them for the post URL.
    let card = post["embed"]["external"]["uri"].as_str().into_iter();
    let facets = post["record"]["facets"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|f| f["features"].as_array().into_iter().flatten())
        .filter_map(|f| f["uri"].as_str());
    card.chain(facets).find_map(|link| {
        // Articles may live on www or another host of that domain. Keep the
        // host, since it is part of the article ID.
        let url = Url::parse(link).ok()?;
        let host = url.host_str()?;
        let own = host
            .strip_suffix(handle)
            .is_some_and(|sub| sub.is_empty() || sub.ends_with('.'));
        canonical_article(link, own.then_some(host)?).map(digest)
    })
}

fn leads(feed: &Feed, bytes: &[u8], intake: &mut Intake) -> Option<Vec<Source>> {
    let body: Value = serde_json::from_slice(bytes).ok()?;
    let handle = feed.outlet.strip_prefix('@')?;
    let posts = body["feed"].as_array()?;
    intake.received = posts.len();
    let mut rows: Vec<_> = posts
        .iter()
        .filter_map(|entry| {
            let p = &entry["post"];
            if feed.did.is_empty()
                || p["author"]["did"] != feed.did
                || p["author"]["handle"] != handle
                || !p["author"]["labels"].as_array().is_none_or(Vec::is_empty)
                || p["record"].get("reply").is_some()
                || entry.get("reply").is_some()
                || entry.get("reason").is_some()
                || !p["labels"].as_array().is_none_or(Vec::is_empty)
            {
                return None;
            }
            let key = p["uri"]
                .as_str()?
                .strip_prefix(&format!("at://{}/app.bsky.feed.post/", feed.did))?;
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
                return None;
            }
            let url = format!("https://bsky.app/profile/{handle}/post/{key}");
            let published = DateTime::parse_from_rfc3339(p["record"]["createdAt"].as_str()?)
                .ok()?
                .with_timezone(&Utc);
            let raw = p["record"]["text"]
                .as_str()?
                .split_whitespace()
                .filter(|w| !w.starts_with("https://") && !w.starts_with("http://"))
                .collect::<Vec<_>>()
                .join(" ");
            let title = plain(&raw, 160);
            if title.is_empty() {
                return None;
            }
            let id = digest(&url);
            if let Some(target) = linked_article(p, handle) {
                intake.linked.insert(id.clone(), target);
            }
            Some(Source {
                id,
                url,
                title,
                text: String::new(),
                date: published.date_naive().to_string(),
                published_at: published.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                format: "post".into(),
                origin: feed.outlet.clone(),
                outlet: feed.outlet.clone(),
                lang: feed.lang.clone(),
                social: true,
                primary: false,
                ..Source::default()
            })
        })
        .collect();
    intake.rejected = intake.received - rows.len();
    // A pinned post comes first whatever its age.
    rows.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    intake.overflow = rows.len().saturating_sub(5);
    rows.truncate(5);
    Some(rows)
}

pub(crate) fn internet(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => {
            !a.is_private()
                && !a.is_loopback()
                && !a.is_link_local()
                && !a.is_documentation()
                && !matches!(
                    a.octets(),
                    [0 | 224..=255, ..] | [100, 64..=127, ..] | [192, 0, 0, _] | [198, 18..=19, ..]
                )
        }
        IpAddr::V6(a) => {
            (a.segments()[0] & 0xe000) == 0x2000
                && !matches!(a.segments(), [0x2001, 0xdb8, ..] | [0x2002, ..])
        }
    }
}
// Back off the affected host only. The table contains configured feed
// hosts, never article URLs. Refreshes run in one worker per process.
static THROTTLED: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>,
> = std::sync::LazyLock::new(Default::default);

fn retry_delay(value: &str, now: DateTime<Utc>) -> Option<Duration> {
    let seconds = value.trim().parse::<u64>().ok().or_else(|| {
        let until = DateTime::parse_from_rfc2822(value).ok()?;
        Some((until.timestamp() - now.timestamp()).max(0) as u64)
    })?;
    Some(Duration::from_secs(seconds.min(86400)))
}

// How long to leave a host alone after this answer. A 503 without a time is
// an ordinary failure of one feed.
fn host_pause(
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
    now: DateTime<Utc>,
) -> Option<Duration> {
    let asked = headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| retry_delay(v.to_str().ok()?, now));
    match status.as_u16() {
        429 => Some(asked.unwrap_or(Duration::from_secs(15 * 60))),
        503 => asked,
        _ => None,
    }
}

fn pause_host(host: &str, delay: Duration) {
    let until = std::time::Instant::now() + delay;
    if let Ok(mut hosts) = THROTTLED.lock() {
        hosts
            .entry(host.to_owned())
            .and_modify(|v| *v = (*v).max(until))
            .or_insert(until);
    }
}

#[test]
fn retry_window_is_bounded() {
    let now = "2026-03-01T10:00:00Z".parse().unwrap();
    assert_eq!(retry_delay("999999", now), Some(Duration::from_secs(86400)));
    assert_eq!(
        retry_delay("Sun, 01 Mar 2026 10:01:00 GMT", now),
        Some(Duration::from_secs(60))
    );
    assert_eq!(retry_delay("later", now), None);
}

#[tokio::test]
async fn a_refusal_pauses_every_feed_on_the_host() {
    use reqwest::{StatusCode, header};
    let now = "2026-03-01T10:00:00Z".parse().unwrap();
    let none = header::HeaderMap::new();
    let asked = header::HeaderMap::from_iter([(header::RETRY_AFTER, "60".parse().unwrap())]);
    let minutes = |n: u64| Some(Duration::from_secs(n * 60));
    for (status, headers, pause) in [
        (StatusCode::TOO_MANY_REQUESTS, &none, minutes(15)),
        (StatusCode::TOO_MANY_REQUESTS, &asked, minutes(1)),
        (StatusCode::SERVICE_UNAVAILABLE, &asked, minutes(1)),
        (StatusCode::SERVICE_UNAVAILABLE, &none, None),
        (StatusCode::OK, &asked, None),
    ] {
        assert_eq!(host_pause(status, headers, now), pause, "{status}");
    }
    // The second feed stops before it looks up the host.
    pause_host("paused.invalid", minutes(15).unwrap());
    let feed: Feed = serde_json::from_value(serde_json::json!({
        "outlet":"Second","lang":"en","url":"https://paused.invalid/feed"
    }))
    .unwrap();
    let mut intake = Intake::default();
    let rows = poll(&Host::default(), &feed, None, &mut intake, now.date_naive()).await;
    assert!(rows.is_none());
    assert_eq!((intake.status, intake.phase), ("throttled", "queue"));
}

// Share the resolved client only for the lifetime of a single refresh.
struct Host {
    client: tokio::sync::OnceCell<Client>,
    permit: tokio::sync::Semaphore,
}
impl Default for Host {
    fn default() -> Self {
        Self {
            client: Default::default(),
            permit: tokio::sync::Semaphore::new(2),
        }
    }
}
async fn poll(
    pool: &Host,
    feed: &Feed,
    db: Option<&tokio_postgres::Client>,
    intake: &mut Intake,
    today: NaiveDate,
) -> Option<Vec<Source>> {
    intake.status = "rejected";
    let u = Url::parse(&feed.url).ok()?;
    let host = u.domain()?;
    if u.scheme() != "https"
        || u.port().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.fragment().is_some()
    {
        return None;
    }
    intake.phase = "queue";
    let _slot = pool.permit.acquire().await.ok()?;
    if THROTTLED
        .lock()
        .ok()?
        .get(host)
        .is_some_and(|until| *until > std::time::Instant::now())
    {
        intake.status = "throttled";
        return None;
    }
    intake.status = "transport";
    intake.phase = "lookup";
    let client = pool
        .client
        .get_or_try_init(|| async {
            let addresses: Vec<_> = tokio::net::lookup_host((host, 443))
                .await
                .map_err(|_| ())?
                .filter(|addr| internet(addr.ip()))
                .collect();
            if addresses.is_empty() {
                return Err(());
            }
            Client::builder()
                .no_proxy()
                .resolve_to_addrs(host, &addresses)
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .user_agent("Riscontro/0.1 (personal RSS reader)")
                .build()
                .map_err(|_| ())
        })
        .await
        .ok()?;
    intake.phase = "cache";
    let prior = validators::lookup(db, feed, &mut intake.cache).await;
    intake.phase = "headers";
    let mut request = client.get(u.clone());
    if let Some(snapshot) = &prior {
        request = snapshot.conditional(request);
    }
    let mut r = request.send().await.ok()?;
    if r.status() == reqwest::StatusCode::NOT_MODIFIED {
        intake.status = "validator";
        if let Some(snapshot) = prior?.revalidated(r.headers()) {
            let rows = snapshot.reuse(db, feed, r.headers()).await;
            intake.status = "unchanged";
            intake.received = rows.len();
            return Some(rows);
        }
        validators::save(db, feed, r.headers(), &[]).await;
        // One unconditional recovery inside the existing timeout.
        r = client.get(u.clone()).send().await.ok()?;
    }
    if let Some(delay) = host_pause(r.status(), r.headers(), Utc::now()) {
        intake.status = "throttled";
        pause_host(host, delay);
        return None;
    }
    const MAX: usize = 2_500_000;
    if r.status() != 200 {
        intake.status = match r.status().as_u16() {
            410 => "gone",
            301 | 302 | 303 | 307 | 308 => "redirect",
            _ => "http",
        };
        return None;
    }
    intake.phase = "body";
    if r.content_length().is_some_and(|n| n > MAX as u64) {
        intake.status = "oversize";
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await.ok()? {
        intake.bytes += chunk.len();
        if bytes.len() + chunk.len() > MAX {
            intake.status = "oversize";
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    intake.phase = "parse";
    intake.status = "parse";
    let rows = if feed.social {
        leads(feed, &bytes, intake)?
    } else {
        let rows = parse_reports(feed, &bytes, intake, Some(today))?;
        intake.cache_write = validators::save(db, feed, r.headers(), &rows).await;
        rows
    };
    intake.status = "ok";
    Some(rows)
}

fn plausible_publication(timestamp: &str, now: DateTime<Utc>) -> bool {
    timestamp.is_empty()
        || DateTime::parse_from_rfc3339(timestamp)
            .is_ok_and(|at| at <= now + chrono::Duration::minutes(5))
}

#[test]
fn quarantine_future_publications_until_near_release() {
    let now = "2026-04-04T06:00:00Z".parse::<DateTime<Utc>>().unwrap();
    assert!(!plausible_publication("2026-04-04T23:00:00Z", now));
    assert!(plausible_publication("2026-04-04T08:05:00+02:00", now));
    assert!(plausible_publication("", now));
}

/// Read every feed. The second list names the social accounts that answered.
pub async fn fetch(
    db: Option<&tokio_postgres::Client>,
) -> Result<(Vec<Source>, Vec<String>), String> {
    let raw = crate::catalogue::feeds().map_err(|_| "invalid catalogue")?;
    let mut feeds: Vec<Feed> = serde_json::from_value(raw).map_err(|_| "invalid catalogue")?;
    feeds.sort_by_key(|feed| feed.social);
    if let Some(db) = db {
        validators::prune(db, &feeds).await;
    }
    let now = Utc::now();
    let today = now.date_naive();
    let social_deadline = std::sync::OnceLock::new();
    let deadline = &social_deadline;
    let mut pools = std::collections::HashMap::<String, (std::sync::Arc<Host>, usize)>::new();
    let mut queue = Vec::new();
    for (index, feed) in feeds.into_iter().enumerate() {
        let host = Url::parse(&feed.url)
            .ok()
            .and_then(|u| u.domain().map(str::to_owned))
            .unwrap_or_default();
        let (pool, round) = pools.entry(host).or_default();
        queue.push((feed.social, *round, index, feed, pool.clone()));
        *round += 1;
    }
    queue.sort_by_key(|row| (row.0, row.1, row.2));
    let mut batches = stream::iter(queue)
        .map(|(_, _, index, feed, pool)| async move {
            let mut intake = Intake {
                phase: "queue",
                ..Default::default()
            };
            let limit = tokio::time::Instant::now() + Duration::from_secs(10);
            let until = if feed.social {
                *deadline.get_or_init(|| limit)
            } else {
                limit
            };
            let rows = match tokio::time::timeout_at(until, async {
                if tokio::time::Instant::now() >= until {
                    intake.status = "timeout";
                    return None;
                }
                poll(&pool, &feed, db, &mut intake, today).await
            })
            .await
            {
                Err(_) => {
                    intake.status = "timeout";
                    Vec::new()
                }
                Ok(rows) => rows.unwrap_or_default(),
            };
            (index, feed, intake, rows)
        })
        .buffer_unordered(4)
        .collect::<Vec<_>>()
        .await;
    // Completion order must never decide which duplicate wins.
    batches.sort_unstable_by_key(|batch| batch.0);
    let mut seen = HashSet::new();
    let mut sources = Vec::new();
    let mut polled = Vec::new();
    let mut health = Vec::new();
    let today_label = today.to_string();
    for (_, feed, mut intake, mut rows) in batches {
        rows.retain(|s| {
            let fresh = plausible_publication(&s.published_at, now)
                && s.date
                    .parse::<NaiveDate>()
                    .is_ok_and(|d| (0..=14).contains(&(today - d).num_days()));
            if !fresh {
                intake.expired += 1;
            }
            fresh
        });
        let success = matches!(intake.status, "ok" | "unchanged");
        if success && feed.social {
            polled.push(feed.outlet.clone());
        }
        if rows.is_empty() {
            if success {
                intake.status = if intake.expired > 0 { "stale" } else { "empty" };
            }
            eprintln!(
                "No usable entries: {} ({}) {}",
                feed.outlet, feed.lang, intake.status
            );
        }
        let oldest = rows.iter().map(|row| row.published_at.as_str()).min();
        let oldest = oldest.map(str::to_owned);
        let ids = rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>();
        rows.retain(|row| {
            if let Some(target) = intake.linked.get(&row.id)
                && !seen.insert(target.clone())
            {
                return false;
            }
            seen.insert(row.id.clone())
        });
        let accepted = rows.len();
        intake.duplicate += ids.len() - accepted;
        let current = rows.iter().filter(|row| row.date == today_label).count();
        health.push(serde_json::json!({
            "key":validators::key(&feed), "ids":ids, "success":success && !ids.is_empty(),
            "stats":{
                "outlet":feed.outlet,"lang":feed.lang,"country":feed.country,"status":intake.status,
                "fingerprint":digest(serde_json::to_vec(&rows).expect("serializable news")),
                "missingTitle":intake.missing_title,"invalidDestination":intake.invalid_destination,
                "receivedBytes":intake.bytes,"nearLimit":intake.bytes>=2_000_000,
                "phase":intake.phase,"cache":intake.cache,"cacheWrite":intake.cache_write,
                "received":intake.received,"accepted":accepted,"today":current,
                "expired":intake.expired,"duplicate":intake.duplicate,"rejected":intake.rejected,
                "capped":intake.overflow>0,"overflow":intake.overflow,"oldest":oldest,
                "primary":feed.kind=="primary","social":feed.social
            }
        }));
        sources.extend(rows);
    }
    if let Some(db) = db
        && let Err(err) = crate::catalogue::record_polls(db, &health).await
    {
        eprintln!("Unable to update feed status: {err}");
    }
    if !sources.iter().any(|s| !s.social) {
        return Err("no available feeds".to_owned());
    }
    Ok((sources, polled))
}

// Conservative lexical matching for short, multilingual headlines. Distinct
// procedural stages cannot merge, even with the same actors on the same day.
// Look up words without accents. Place names are in the places table.
fn alias(word: &str) -> &str {
    match word {
        "monde" | "welt" => "world",
        "parlement" | "parlament" => "parliament",
        "senat" => "senate",
        "gouvernement" | "regierung" => "government",
        "wahlen" | "wahl" => "election",
        "loi" | "gesetz" => "law",
        "loyers" | "loyer" | "miete" | "mieten" => "rent",
        "retraites" | "renten" => "pensions",
        "reforme" | "reformen" => "reform",
        "approuve" | "approuvee" | "genehmigt" | "verabschiedet" => "approves",
        "rejette" | "abgelehnt" => "rejects",
        "haushalt" => "budget",
        "economie" | "wirtschaft" => "economy",
        "sante" | "gesundheit" => "health",
        "guerre" | "krieg" => "war",
        "nicht" | "niemals" | "jamais" => "negation",
        "adopt" | "adopted" | "adotta" | "adotti" | "adottato" | "adottata" | "adopta"
        | "adoptado" | "adoptada" | "adopte" | "adoptee" => "adopts",
        "quadro" | "marco" => "framework",
        "energetico" | "energetica" => "energy",
        "legittimita" | "legitimidad" => "legitimacy",
        "capacita" | "capacidad" => "capacity",
        "esperienze" | "experiencias" => "experiences",
        "internazionali" | "internacionales" => "international",
        "tensioni" | "tensiones" => "tensions",
        "momenti" | "momentos" => "moments",
        "capannone" | "magazzino" | "almacen" => "warehouse",
        "crollo" | "crolla" | "collassa" | "collapses" | "collapsed" | "derrumbe" | "derrumba" => {
            "collapse"
        }
        "pullman" | "autobus" | "bus" => "bus",
        "gemelline" | "gemelli" | "gemelos" | "gemelas" => "twins",
        "getta" | "lanciate" | "lanciati" | "throws" | "arrojados" => "thrown",
        "incidenti" | "incidente" | "precipita" | "accidente" | "accident" | "crashes" => "crash",
        "deputati" | "diputados" => "deputies",
        "cese" => "eesc",
        "intelligenza" | "inteligencia" => "intelligence",
        "artificiale" => "artificial",
        "gobernabilidad" => "governance",
        "regionale" => "regional",
        "livello" | "nivel" => "level",
        "mondo" | "mundo" => "world",
        "stabilita" | "estabilidad" => "stability",
        "storia" | "historia" => "history",
        "reescribiendo" | "riscrivendo" => "rewriting",
        "educativo" | "istruzione" | "educacion" => "education",
        "sistema" => "system",
        "riforme" | "reformas" | "reforms" => "reform",
        "natale" | "natalizie" | "navidad" => "christmas",
        "telefonata" | "llamada" | "call" => "phonecall",
        "cdm" => "cabinet",
        "visita" => "visit",
        "profesorado" | "docenti" | "insegnanti" => "teachers",
        "cataluna" | "catalonia" => "catalunya",
        "andalusia" => "andalucia",
        "ue" | "europa" | "europea" | "europeo" | "european" | "eu" => "europe",
        "corte" | "tribunale" | "tribunal" | "tribunales" | "tribunali" | "tribunaux"
        | "courts" | "cour" | "gericht" | "gerichte" => "court",
        "presidente" | "prasident" => "president",
        "senato" | "senado" => "senate",
        "parlamento" => "parliament",
        "congreso" | "congresso" => "congress",
        "gobierno" | "governo" => "government",
        "aprueba" | "aprueban" | "approva" | "approvata" | "approvato" | "aprobado"
        | "aprobada" | "approved" | "passes" => "approves",
        "propone" | "proposto" | "proposta" | "propuesta" | "proposed" | "proposal" => "proposes",
        "boccia" | "respinge" | "bocciata" | "rechaza" | "rechazado" | "rechazada" | "rejected" => {
            "rejects"
        }
        "elezioni" | "elecciones" | "elections" => "election",
        "voto" | "vota" | "votes" => "vote",
        "alquiler" | "alquileres" | "affitti" | "affitto" | "rents" => "rent",
        "budget" | "manovra" | "bilancio" | "presupuesto" | "presupuestos" => "budget",
        "tregua" | "cessateilfuoco" | "altoelfuego" => "ceasefire",
        "no" | "non" | "not" | "never" | "nunca" => "negation",
        "guerra" | "war" => "war",
        "inmigracion" | "immigrazione" | "immigration" => "migration",
        "asilo" => "asylum",
        "referendum" | "referendo" => "referendum",
        "dimissioni" | "dimette" | "dimision" | "dimite" | "resigned" | "resignation" => "resigns",
        "inchiesta" | "investigacion" | "indagine" | "probe" => "investigation",
        "imposte" | "tasse" | "impuestos" | "taxes" | "tax" | "impot" | "impots" | "steuer"
        | "steuern" => "tax",
        "pensiones" | "pensioni" | "pension" => "pensions",
        "inflazione" | "inflacion" => "inflation",
        "occupazione" | "empleo" | "jobs" => "employment",
        "lavoro" | "trabajo" | "labour" => "labor",
        "riforma" | "reforma" => "reform",
        "ospedali" | "hospitales" | "ospedale" | "hospitals" | "hopital" | "hopitaux"
        | "krankenhaus" | "krankenhauser" => "hospital",
        "scuola" | "scuole" | "escuelas" | "escuela" | "schools" | "ecole" | "ecoles"
        | "schule" | "schulen" => "school",
        "huelga" | "huelgas" | "sciopero" | "scioperi" | "walkouts" | "greve" | "greves"
        | "streik" | "streiks" => "walkout",
        "ambiente" | "medioambiente" => "environment",
        "aiuti" | "ayudas" | "aid" => "aid",
        "sanzioni" | "sanciones" | "sanktion" | "sanktionen" => "sanctions",
        "economia" => "economy",
        "mozione" | "mocion" => "motion",
        "sfiducia" | "censura" => "noconfidence",
        "coalizione" | "coalicion" => "coalition",
        "regionali" | "regionales" => "regional",
        "comunali" | "municipales" => "municipal",
        "nazionali" | "nacionales" => "national",
        "fiducia" | "confianza" => "confidence",
        "bill" | "ddl" => "law",
        "pace" | "paz" => "peace",
        "muertos" | "morti" | "killed" => "dead",
        "attacco" | "ataque" | "ataques" | "attacks" => "attack",
        "terremoto" | "terremoti" | "terremotos" | "sismo" | "earthquakes" | "erdbeben"
        | "seisme" | "seismes" => "earthquake",
        "inundacion" | "inundaciones" | "alluvione" | "alluvioni" | "flood" | "flooding"
        | "inondation" | "inondations" | "uberschwemmung" | "uberschwemmungen" | "hochwasser" => {
            "floods"
        }
        "clima" => "climate",
        "energia" => "energy",
        "legge" | "ley" | "law" => "law",
        "accordo" | "acuerdo" => "deal",
        "dazi" | "aranceles" => "tariffs",
        "crisi" => "crisis",
        "benzina" | "gasolina" => "petrol",
        "precios" | "prezzi" | "preise" | "preisen" => "prices",
        "calo" | "bajan" | "down" | "falls" => "fell",
        "novembre" | "noviembre" => "november",
        "dicembre" | "diciembre" => "december",
        "anno" | "ano" => "year",
        "latticini" | "lacteos" => "dairy",
        "commissione" | "comision" => "commission",
        "agricolo" | "agricola" => "agricultural",
        "settore" => "sector",
        "avverte" | "advierte" => "warns",
        "approccio" | "enfoque" => "approach",
        "appropriato" | "adecuado" => "appropriate",
        "rinnovabili" | "renovables" => "renewables",
        "consumo" => "consumption",
        "migranti" | "migrantes" => "migrants",
        "migracion" | "migrazione" => "migration",
        "cento" => "cent",
        "militari" | "militares" => "military",
        "missione" | "mision" => "mission",
        "forze" | "fuerzas" => "forces",
        "armate" | "armadas" => "armed",
        "agricoltura" | "agricultura" => "agriculture",
        "difesa" | "defensa" => "defence",
        "attentato" | "atentado" => "attack",
        "vittime" | "victimas" => "victims",
        "feriti" | "heridos" => "injured",
        "riunione" | "reunion" => "meeting",
        "ministro" | "ministra" | "ministri" | "ministros" | "ministers" | "ministre"
        | "ministres" | "ministerin" => "minister",
        "mandato" | "mandate" => "mandate",
        "commercio" | "comercio" => "trade",
        "viviendas" | "vivienda" => "housing",
        "profughi" | "rifugiati" | "refugiados" => "refugees",
        "giustizia" | "justicia" => "justice",
        "salute" | "sanita" | "sanidad" | "salud" => "health",
        "fdi" => "fdi",
        "rai" => "rai",
        "vox" => "vox",
        "politica" | "politics" => "politics",
        "piano" | "plan" => "plan",
        "della" | "delle" | "dalla" | "dopo" | "nella" | "sulla" | "agli" | "degli" | "dello"
        | "alla" | "come" | "sono" | "anche" | "pero" | "para" | "desde" | "sobre" | "esta"
        | "entre" | "como" | "este" | "with" | "from" | "that" | "they" | "after" | "this"
        | "will" | "what" | "says" | "more" | "over" | "have" | "into" | "their" | "nuevo"
        | "nuovo" | "nuova" | "nueva" | "nelle" | "negli" | "sugli" | "dell" | "dall" | "dalle"
        | "sulle" | "dentro" | "hasta" | "tras" | "contra" | "against" | "about" | "first" => "",
        other => match places::word(other) {
            Some(place) => place,
            None if other.len() < 4 && !other.chars().all(|c| c.is_ascii_digit()) => "",
            None => other,
        },
    }
}
type Terms = BTreeSet<String>;
pub(crate) fn terms(s: &str) -> Terms {
    let text = french_prices(
        normalized_title(s)
            .replace("via libera", "approves")
            .replace("consiglio dei ministri", "cabinet")
            .replace("cessate il fuoco", "ceasefire")
            .replace("alto el fuego", "ceasefire")
            .replace("cease-fire", "ceasefire")
            .replace("no confidence", "noconfidence")
            .replace("no-confidence", "noconfidence"),
    );
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let mut keys = Terms::new();
    let mut rest = words.as_slice();
    while let Some(first) = rest.first() {
        let (key, n) = places::phrase(rest).unwrap_or_else(|| (alias(first), 1));
        if !key.is_empty() {
            keys.insert(key.to_owned());
        }
        rest = &rest[n..];
    }
    keys
}
// The French "prix" is also a prize. Only a movement makes it a price.
fn french_prices(text: String) -> String {
    if !text.contains(" des prix") {
        return text;
    }
    ["hausse", "baisse", "flambee", "envolee", "augmentation"]
        .iter()
        .fold(text, |text, movement| {
            text.replace(
                &format!("{movement} des prix"),
                &format!("{movement} prices"),
            )
        })
}
mod continuity;
mod matching;
mod pairing;
pub(crate) mod places;
pub(crate) use pairing::coverage::semantic::suggest as suggest_episodes;
#[cfg(test)]
mod replay;
mod threads;
pub use continuity::retain_ids;
pub use pairing::order_sources;
pub(crate) type Pivot = std::collections::HashMap<String, String>;
type Vectors = std::collections::HashMap<String, Vec<f32>>;
pub fn publication_fingerprint(sources: &[Source], vectors: &Vectors, pivot: &Pivot) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(fingerprint(sources, vectors));
    // The local worker can finish after the feed itself stops changing.
    for source in sources {
        digest.update(serde_json::to_vec(&pivot.get(&source.id)).expect("serializable title"));
    }
    digest.finalize().into()
}

pub fn fingerprint<'a>(
    sources: impl IntoIterator<Item = &'a Source>,
    vectors: &Vectors,
) -> [u8; 32] {
    // The store loads articles in a stable order. Include all evidence fields,
    // vector availability and vector values. Ignore poll times and social leads.
    let mut digest = Sha256::new();
    for source in sources {
        digest.update(serde_json::to_vec(source).expect("serializable evidence"));
        let v = vectors
            .get(&source.id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        digest.update((v.len() as u64).to_le_bytes());
        for chunk in v.chunks(256) {
            let mut bytes = [0u8; 1024];
            for (dst, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(chunk) {
                dst.copy_from_slice(&value.to_le_bytes());
            }
            digest.update(&bytes[..chunk.len() * 4]);
        }
    }
    digest.finalize().into()
}

fn similarity(vectors: &Vectors, a: &str, b: &str) -> f32 {
    let (Some(x), Some(y)) = (vectors.get(a), vectors.get(b)) else {
        return 0.;
    };
    if x.len() != y.len() {
        return 0.;
    }
    let score: f32 = x.iter().zip(y).map(|(i, j)| i * j).sum();
    if (0.0..=1.001).contains(&score) {
        score
    } else {
        0.
    }
}
fn label<'a>(lang: &str, options: [&'a str; 5]) -> &'a str {
    options[match lang {
        "it" => 0,
        "es" => 1,
        "fr" => 3,
        "de" => 4,
        _ => 2,
    }]
}
mod classification;
pub(crate) use classification::normalize as normalized_title;
pub use classification::reclassify;

// Bounded posting lists keep very common terms from dominating matching.
#[derive(Default)]
struct Index(std::collections::HashMap<String, Vec<usize>>);
impl Index {
    fn insert(&mut self, terms: &Terms, id: usize) {
        for term in terms {
            self.0.entry(term.clone()).or_default().push(id);
        }
    }
    fn candidates(&self, terms: &Terms, minimum: usize) -> Vec<usize> {
        let mut counts = std::collections::BTreeMap::new();
        for term in terms {
            if let Some(ids) = self.0.get(term) {
                for id in ids.iter().rev().take(32) {
                    *counts.entry(*id).or_insert(0usize) += 1;
                }
            }
        }
        counts
            .into_iter()
            .rev()
            .filter_map(|(id, n)| (n >= minimum).then_some(id))
            .collect()
    }
}
#[cfg(test)]
pub fn events(lang: &str, sources: &[Source]) -> Vec<Event> {
    events_with_vectors(lang, sources, &Vectors::new())
}
#[cfg(test)]
fn events_with_vectors(lang: &str, sources: &[Source], vectors: &Vectors) -> Vec<Event> {
    cluster(sources, vectors, &[]).edition(lang)
}

/// Match all evidence and build the timeline just once per edition. Localizing
/// a view only changes the lead, topic label and order of equally fresh cards.
pub struct Catalogue {
    cards: Vec<Event>,
}
// A same-day match can only depend on other sources on that date. Keep the
// last partition of each active day. Cross-day links are always evaluated
// together because introducing a new earlier report may affect any timeline.
type Partition = Vec<(Terms, Vec<Source>)>;

#[derive(Default)]
pub struct DayCache(std::collections::BTreeMap<String, ([u8; 32], Partition)>);

impl DayCache {
    pub fn build(
        &mut self,
        sources: &[Source],
        vectors: &Vectors,
        previous: &[Event],
    ) -> Catalogue {
        self.build_with_pivot(sources, vectors, previous, &Pivot::new())
    }

    pub fn build_with_pivot(
        &mut self,
        sources: &[Source],
        vectors: &Vectors,
        previous: &[Event],
        pivot: &Pivot,
    ) -> Catalogue {
        let mut days = std::collections::BTreeMap::<&str, Vec<&Source>>::new();
        let mut seen = HashSet::new();
        for row in sources {
            if !row.social && !programme_listing(row) && seen.insert(&row.id) {
                days.entry(&row.date).or_default().push(row);
            }
        }
        let mut current = std::collections::BTreeMap::new();
        for (date, mut day) in days {
            day.sort_by_key(|s| &s.id);
            let revision = fingerprint(day.iter().copied(), vectors);
            let groups = match self.0.remove(date) {
                Some((old, groups)) if revision == old => groups,
                _ => partition(day, vectors),
            };
            current.insert(date.to_owned(), (revision, groups));
        }
        self.0 = current;
        let groups = self.0.values().flat_map(|(_, day)| day.iter().cloned());
        connect(groups, vectors, previous, pivot)
    }
}

#[cfg(test)]
fn cluster(sources: &[Source], vectors: &Vectors, previous: &[Event]) -> Catalogue {
    DayCache::default().build(sources, vectors, previous)
}

// Only complete days in documented tenures. Never guess a successor or
// resolve an ambiguous handover day. See docs/dated-matching.md.
fn dated_terms(s: &Source) -> Terms {
    let mut keys = pairing::headline(&s.title);
    let title = s.title.to_lowercase();
    if let Some(person) = if title.contains("jeremy hunt") {
        Some("hunt")
    } else if title.contains("nadhim zahawi") && title.contains("chancellor") {
        Some("zahawi")
    } else if title.contains("rishi sunak") && title.contains("chancellor") {
        Some("sunak")
    } else if title.contains("kwasi kwarteng") {
        Some("kwarteng")
    } else {
        None
    } {
        keys.insert(format!("chancellor:{person}"));
    } else if (title.contains("chancellor of the exchequer") || title.contains("uk chancellor"))
        && !retrospective(&title)
        && !["former", "previous", "next", "incoming", "ex-", "outgoing"]
            .iter()
            .any(|w| title.contains(w))
        && let Ok(day) = chrono::NaiveDate::parse_from_str(&s.date, "%Y-%m-%d")
    {
        for (start, end, name) in [
            ("2020-02-13", "2022-07-05", "sunak"),
            ("2022-07-05", "2022-09-06", "zahawi"),
            ("2022-09-06", "2022-10-14", "kwarteng"),
            ("2022-10-14", "2024-07-05", "hunt"),
        ] {
            if day > start.parse().unwrap() && day < end.parse().unwrap() {
                keys.insert(format!("chancellor:{name}"));
            }
        }
    }
    keys
}
#[test]
fn transition_does_not_transfer_an_office_alias() {
    let keys = |date: &str| {
        dated_terms(&Source {
            title: "UK Chancellor proposes tax reform".into(),
            date: date.into(),
            ..Default::default()
        })
    };
    assert!(matching::conflict(&keys("2022-07-04"), &keys("2022-07-06")));
    assert!(
        !keys("2022-07-05")
            .iter()
            .any(|k| k.starts_with("chancellor:"))
    );
    assert!(keys("2022-10-13").contains("chancellor:kwarteng"));
    assert!(keys("2022-10-15").contains("chancellor:hunt"));
    assert!(matching::conflict(&keys("2022-10-13"), &keys("2022-10-15")));
    assert!(
        !keys("2022-10-14")
            .iter()
            .any(|k| k.starts_with("chancellor:"))
    );
}

fn partition(articles: Vec<&Source>, vectors: &Vectors) -> Partition {
    let mut groups: Vec<(Vec<Terms>, Vec<Source>)> = vec![];
    let mut index = Index::default();
    let mut prepared: Vec<_> = articles.into_iter().map(|s| (s, dated_terms(s))).collect();
    // Form named incident groups before a vague report can attach to one
    // newsroom and prevent the other reports passing the all-member check.
    let named_incident = |terms: &Terms| terms.iter().any(|t| t.starts_with("incident:"));
    prepared.sort_by_key(|(_, terms)| !named_incident(terms));
    let common_people: Vec<_> = matching::PEOPLE
        .iter()
        .copied()
        .filter(|name| {
            prepared.iter().filter(|(_, t)| t.contains(*name)).count()
                >= 8.max(prepared.len().div_ceil(10))
        })
        .collect();
    for (s, tokens) in prepared {
        let named = named_incident(&tokens);
        let candidates = index.candidates(&tokens, 2);
        // Only the nearest unambiguous multilingual candidate can use the
        // additional semantic path. Every member must still pass the vetoes.
        let mut nearest = None;
        let (mut best, mut second) = (0.0_f32, 0.0_f32);
        if vectors.contains_key(&s.id) {
            for &i in &candidates {
                let (terms, group) = &groups[i];
                let lead = &group[0];
                if lead.lang == s.lang
                    || lead.date != s.date
                    || matching::conflict(&tokens, &terms[0])
                {
                    continue;
                }
                let score = similarity(vectors, &s.id, &lead.id);
                if score > best {
                    second = best;
                    best = score;
                    nearest = Some(i);
                } else {
                    second = second.max(score);
                }
            }
        }
        let target = candidates
            .into_iter()
            .filter_map(|i| {
                let (headlines, group) = &groups[i];
                #[cfg(test)]
                replay::record("cluster", group, std::slice::from_ref(s), "vetoed");
                if s.clipped_title
                    || group[0].clipped_title
                    || group[0].date != s.date
                    || group.len() >= 16
                {
                    return None;
                }
                // Compare against every member. A broad headline must not bridge
                // two incompatible locations or institutions.
                let mut least = usize::MAX;
                for (other, item) in headlines.iter().zip(group) {
                    // Only let a large group grow on an exact incident match
                    // against every member, never on a vector or shared toll.
                    if named
                        && other
                            .intersection(&tokens)
                            .any(|t| t.starts_with("incident:"))
                        && !matching::conflict(other, &tokens)
                    {
                        least = least.min(190);
                        continue;
                    }
                    if group.len() >= 8 {
                        return None;
                    }
                    // Same newsroom may publish one headline under several
                    // slugs. Keep each URL but do not inflate coverage.
                    if item.outlet == s.outlet
                        && item.title.eq_ignore_ascii_case(&s.title)
                        && tokens.len() >= 3
                        && !item.primary
                        && !s.primary
                    {
                        least = least.min(200);
                        continue;
                    }
                    let similarity = similarity(vectors, &s.id, &item.id);
                    let score = matching::rank(other, &tokens, similarity, matching::Mode::Cluster)
                        .or_else(|| {
                            (nearest == Some(i)
                                && best - second >= 0.02
                                && s.lang != item.lang
                                && similarity >= 0.84
                                && matching::same_action(other, &tokens))
                            .then_some(85)
                        })?;
                    let frequent = common_people
                        .iter()
                        .any(|name| tokens.contains(*name) && other.contains(*name));
                    if frequent
                        && tokens != *other
                        && !tokens.intersection(other).any(|k| matching::specific(k))
                    {
                        return None;
                    }
                    least = least.min(score.saturating_sub(if frequent { 10 } else { 0 }));
                }
                #[cfg(test)]
                replay::record("cluster", group, std::slice::from_ref(s), "outranked");
                Some((least, std::cmp::Reverse(i)))
            })
            .max()
            .map(|(_, std::cmp::Reverse(i))| i);
        if let Some(i) = target {
            let (headlines, group) = &mut groups[i];
            #[cfg(test)]
            replay::record("cluster", group, std::slice::from_ref(s), "selected");
            headlines.push(tokens);
            pairing::add_source(group, s.clone());
        } else {
            index.insert(&tokens, groups.len());
            groups.push((vec![tokens], vec![s.clone()]));
        }
    }
    groups
        .into_iter()
        .map(|(headlines, group)| (headlines.into_iter().flatten().collect(), group))
        .collect()
}

// Exact long pivot matches inside a confirmed event are a reason to
// withhold independent credit. Never assign a wire solely from a translation.
fn discount_translated_copies(group: &mut [Source], pivot: &Pivot) {
    if group.len() < 2 || pivot.is_empty() {
        return;
    }
    let mut titles = std::collections::BTreeMap::<String, Vec<usize>>::new();
    for (i, s) in group.iter().enumerate() {
        if s.primary || s.social || s.clipped_title || s.local_only() {
            continue;
        }
        let text = if s.lang == "en" {
            &s.title
        } else if let Some(t) = pivot.get(&s.id) {
            t
        } else {
            continue;
        };
        let key = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if key.split_whitespace().count() >= 7 {
            titles.entry(key).or_default().push(i);
        }
    }
    for ids in titles.values() {
        if ids.iter().all(|i| group[*i].lang == group[ids[0]].lang) {
            continue;
        }
        let keep = ids.iter().copied().min_by_key(|i| {
            let row = &group[*i];
            (
                row.origin.is_empty() || row.origin == "unknown",
                row.origin == row.outlet,
                &row.id,
            )
        });
        for i in ids {
            let row = &mut group[*i];
            if Some(*i) != keep && row.origin == row.outlet {
                row.origin = "unknown".into();
                row.origin_basis = "translated-copy".into();
            }
        }
    }
}

fn connect(
    groups: impl Iterator<Item = (Terms, Vec<Source>)>,
    vectors: &Vectors,
    previous: &[Event],
    pivot: &Pivot,
) -> Catalogue {
    let mut cards = Vec::<Event>::new();
    let mut known = Vec::new();
    for (tokens, mut group) in pairing::translations(groups, vectors, pivot) {
        discount_translated_copies(&mut group, pivot);
        let id = format!("live-{}", group[0].id);
        let version = crate::types::evidence_version(&group);
        known.push(tokens);
        cards.push(Event {
            id,
            version,
            date: group[0].date.clone(),
            country: String::new(),
            topic: String::new(),
            title: String::new(),
            summary: String::new(),
            sources: group,
            timeline: vec![],
            claims: vec![],
            ..Default::default()
        });
    }
    retain_ids(&mut cards, previous);
    let prior: std::collections::HashMap<_, _> = previous.iter().map(|e| (&e.id, e)).collect();
    for card in &mut cards {
        card.read_version = prior
            .get(&card.id)
            .and_then(|old| crate::types::reading_revision(old, card));
    }
    threads::connect(&mut cards, &known, vectors);
    suggest_episodes(&mut cards, vectors);
    Catalogue { cards }
}

impl Catalogue {
    pub fn edition(&self, lang: &str) -> Vec<Event> {
        let mut cards = self.cards.clone();
        for card in &mut cards {
            order_sources(&mut card.sources, lang);
            reclassify(card, lang);
            card.title.clone_from(&card.sources[0].title);
            card.summary.clone_from(&card.sources[0].text);
        }
        cards.sort_by_cached_key(|e| {
            std::cmp::Reverse((
                e.date.clone(),
                e.sources
                    .iter()
                    .filter(|s| s.date == e.date)
                    .map(|s| &s.published_at)
                    .max()
                    .cloned(),
                e.sources
                    .iter()
                    .filter(|s| !s.primary)
                    .map(|s| &s.origin)
                    .collect::<HashSet<_>>()
                    .len(),
                e.sources.iter().any(|s| s.lang == lang),
            ))
        });
        cards
    }
}

// Limit this to the bounded edition slice of one publisher. Keep the original
// excerpt for inspection. Repeated tails are excluded only from generated prose.
fn mark_repeated_endings(rows: &mut [Source]) {
    let mut endings = std::collections::HashMap::<String, Vec<usize>>::new();
    for (i, s) in rows.iter().enumerate() {
        let text = s.text.trim_end();
        let body = text.trim_end_matches(['.', '!', '?']);
        let Some(at) = [". ", "! ", "? "]
            .iter()
            .filter_map(|sep| body.rfind(sep))
            .max()
        else {
            continue;
        };
        let tail = text[at + 2..].trim();
        if tail.split_whitespace().count() >= 8 {
            endings.entry(tail.to_string()).or_default().push(i);
        }
    }
    for (tail, indices) in endings {
        if indices.len() < 3 {
            continue;
        }
        let titles: Vec<_> = indices.iter().map(|&i| terms(&rows[i].title)).collect();
        if !titles.iter().enumerate().any(|(i, a)| {
            !a.is_empty()
                && titles[..i]
                    .iter()
                    .any(|b| !b.is_empty() && a.is_disjoint(b))
        }) {
            continue;
        }
        for i in indices {
            rows[i].editorial_end = Some(rows[i].text.trim_end().len() - tail.len());
        }
    }
}

#[test]
fn recurring_footer_is_visible_but_does_not_count_as_evidence() {
    let tail = "Independent reporting is made possible by the generosity of our valued community.";
    let mut rows = ["Coastal floods", "Markets rise", "Parliament votes"].map(|title| Source {
        title: title.into(),
        text: format!("Short report. {tail}"),
        ..Default::default()
    });
    mark_repeated_endings(&mut rows);
    for row in rows {
        assert!(row.text.ends_with(tail));
        assert_eq!(
            row.text[..row.editorial_end.unwrap()].trim(),
            "Short report."
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn news(id: &str, title: &str, lang: &str, day: u8) -> Source {
        Source {
            id: id.into(),
            date: format!("2026-12-{day:02}"),
            title: title.into(),
            lang: lang.into(),
            url: format!("https://example.net/{id}"),
            outlet: id.into(),
            origin: id.into(),
            text: String::new(),
            social: false,
            primary: false,
            country_hint: String::new(),
            ..Default::default()
        }
    }
    #[test]
    fn cached_listing_does_not_consume_a_later_report_with_the_same_url() {
        let listing = news("a", "Speciale Tg1 del 09/03/2026", "it", 9);
        let story = news("a", "Speciale Tg1: evacuata la valle", "it", 9);
        let mut cache = DayCache::default();
        let vectors = Vectors::new();
        assert!(
            cache
                .build(std::slice::from_ref(&listing), &vectors, &[])
                .edition("it")
                .is_empty()
        );
        let cards = cache.build(&[listing, story], &vectors, &[]).edition("it");
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title, "Speciale Tg1: evacuata la valle");
    }

    #[test]
    fn incremental_partitions_agree_with_full_rebuild_after_removal_and_correction() {
        let mut sources = vec![
            news("a", "España propone ley de alquileres", "es", 2),
            news("b", "Spain approves rent law", "en", 4),
            news("c", "La Spagna approva la legge sugli affitti", "it", 4),
            news("d", "España aprueba ley de alquileres", "es", 4),
            news("e", "España rechaza ley de alquileres", "es", 5),
        ];
        let vectors = Vectors::new();
        let mut cache = DayCache::default();
        let old = cache.build(&sources, &vectors, &[]).edition("it");
        sources.remove(4);
        sources[2].title = "La Spagna respinge la legge sugli affitti".into();
        let incremental = cache.build(&sources, &vectors, &old);
        assert_eq!(cache.0.len(), 2);
        let full = cluster(&sources, &vectors, &old);
        for lang in crate::LANGUAGES {
            assert_eq!(
                serde_json::json!(incremental.edition(lang)),
                serde_json::json!(full.edition(lang))
            );
        }
    }

    #[test]
    fn one_graph_has_localized_leads_and_topics() {
        let sources = [
            news("a", "España propone ley de alquileres", "es", 2),
            news("b", "Spain approves rent law", "en", 4),
            news("c", "La Spagna approva la legge sugli affitti", "it", 4),
            news("d", "España aprueba ley de alquileres", "es", 4),
        ];
        let graph = cluster(&sources, &Vectors::new(), &[]);
        for (lang, topic) in [
            ("it", "Politica"),
            ("es", "Política"),
            ("en", "Politics"),
            ("fr", "Politique"),
            ("de", "Politik"),
        ] {
            let view = graph.edition(lang);
            let vote = view.iter().find(|e| e.id == "live-b").unwrap();
            assert_eq!(vote.timeline, ["live-a"]);
            assert_eq!(
                vote.sources[0].lang,
                if matches!(lang, "de" | "fr") {
                    "en"
                } else {
                    lang
                }
            );
            assert_eq!(vote.title, vote.sources[0].title);
            assert_eq!(vote.topic, topic);
        }
    }

    #[test]
    fn multilingual_copies_and_followups() {
        let mut sources = vec![
            news("a", "España propone ley de alquileres", "es", 2),
            news("b", "Spain approves rent law", "en", 4),
            news("c", "La Spagna approva la legge sugli affitti", "it", 4),
            news("d", "España aprueba ley de alquileres", "es", 4),
            news("e", "España rechaza ley de alquileres", "es", 4),
        ];
        sources.push(sources[0].clone());
        let mut lead = sources[2].clone();
        lead.id = "social".into();
        lead.social = true;
        sources.push(lead);
        let cards = events("it", &sources);
        assert_eq!(cards.len(), 3);
        let vote = cards.iter().find(|c| c.id == "live-b").unwrap();
        assert_eq!(vote.sources.len(), 3);
        assert_eq!(vote.title, sources[2].title);
        assert_eq!(vote.timeline, ["live-a"]);
        sources[2].text = "correction".into();
        let revised = events("en", &sources);
        assert_ne!(
            vote.version,
            revised.iter().find(|c| c.id == "live-b").unwrap().version
        );
    }

    #[test]
    fn international_and_domestic_topics_cross_language_boundaries() {
        let sources = [
            news(
                "a",
                "Ucraina e Russia: accordo per il cessate il fuoco",
                "it",
                2,
            ),
            news("b", "Ukraine and Russia cease-fire deal", "en", 2),
            news(
                "c",
                "Acuerdo de alto el fuego entre Rusia y Ucrania",
                "es",
                2,
            ),
            news("d", "Italia propone riforma delle pensioni", "it", 3),
            news("e", "Italy proposes pension reform", "en", 3),
            news("f", "Italia propone reforma de las pensiones", "es", 3),
        ];
        for language in crate::LANGUAGES {
            let cards = events(language, &sources);
            assert_eq!(cards.len(), 2);
            assert!(cards.iter().all(|card| card.sources.len() == 3
                && card.sources[0].lang
                    == if matches!(language, "de" | "fr") {
                        "it"
                    } else {
                        language
                    }));
            assert_eq!(cards[0].country, "IT");
            assert_eq!(cards[1].country, "WORLD");
        }
    }

    #[test]
    fn names_stages_and_locations_are_not_sufficient_even_with_vectors() {
        for title in [
            "Pedro Sánchez aprueba reforma de las pensiones en Madrid",
            "Pedro Sánchez no aprueba reforma de alquileres en Madrid",
            "Pedro Sánchez aprueba reforma de alquileres en Barcelona",
            "Pedro Sánchez propone reforma de alquileres en Madrid",
        ] {
            let pair = [
                news(
                    "a",
                    "Pedro Sánchez aprueba reforma de alquileres en Madrid",
                    "es",
                    3,
                ),
                news("b", title, "es", 3),
            ];
            let vectors = pair.iter().map(|s| (s.id.clone(), vec![1.0])).collect();
            assert_eq!(events_with_vectors("it", &pair, &vectors).len(), 2);
        }
        let pair = [
            news(
                "a",
                "President Pedro Sánchez meets Giorgia Meloni in Madrid",
                "en",
                3,
            ),
            news(
                "b",
                "President Pedro Sánchez warns Giorgia Meloni in Madrid",
                "en",
                3,
            ),
        ];
        assert_eq!(events("en", &pair).len(), 2);
    }

    #[test]
    fn clusters_do_not_bridge_incompatible_votes() {
        let articles = [
            news("a", "Spain approves budget reform", "en", 3),
            news("b", "Spanish senate approves budget reform", "en", 3),
            news("c", "Spanish congress approves budget reform", "en", 3),
        ];
        let cards = events("es", &articles);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].sources.len(), 2);
        assert_eq!(cards[1].sources[0].id, "c");
    }

    #[test]
    fn short_followups_are_symmetric_and_keep_the_same_thread_across_languages() {
        let articles = [
            news("a", "Italia propone manovra", "it", 1),
            news("b", "Italia vota el presupuesto", "es", 2),
            news("c", "Italy approves budget", "en", 3),
            news("d", "Italy approves tax", "en", 4),
            news("e", "Spain rejects budget", "en", 4),
        ];
        for lang in crate::LANGUAGES {
            let cards = events(lang, &articles);
            let thread = |id: &str| cards.iter().find(|c| c.id == id).unwrap().timeline.clone();
            assert_eq!(thread("live-c"), ["live-a", "live-b"]);
            assert_eq!(thread("live-b"), ["live-a", "live-c"]);
            assert_eq!(thread("live-a"), ["live-b", "live-c"]);
            assert!(thread("live-d").is_empty());
            assert!(thread("live-e").is_empty());
        }
    }

    #[test]
    fn late_reports_and_seed_expiry_preserve_follows_and_thread_ids() {
        let mut articles = vec![
            news("p", "Italia propone riforma delle pensioni", "it", 2),
            news("b", "Italy approves pension reform", "en", 3),
            news("c", "Italia aprueba reforma de las pensiones", "es", 3),
        ];
        let previous = events("en", &articles);
        articles.push(news("a", "Italia approva riforma delle pensioni", "it", 3));
        articles.retain(|report| report.id != "b");
        for lang in crate::LANGUAGES {
            let mut next = events(lang, &articles);
            assert_eq!(next[0].id, "live-a");
            retain_ids(&mut next, &previous);
            assert_eq!(next[0].id, "live-b");
            assert_eq!(next[1].timeline, ["live-b"]);
            assert_eq!(next[0].timeline, ["live-p"]);
            assert_ne!(next[0].version, previous[0].version);
        }
    }

    #[test]
    fn split_never_gives_multiple_cards_the_same_id() {
        let mut articles = [
            news("a", "Spain approves budget reform", "en", 2),
            news("b", "España aprueba reforma del presupuesto", "es", 2),
            news("c", "Spagna approva riforma della manovra", "it", 2),
        ];
        let previous = events("it", &articles);
        articles[2].title = "Spain approves pension reform".to_owned();
        let mut next = events("en", &articles[1..]);
        retain_ids(&mut next, &previous);
        assert_eq!(next.len(), 2);
        assert_ne!(next[0].id, next[1].id);
        assert!(next.iter().any(|e| e.id == "live-a"));
    }

    #[test]
    fn merging_cards_keeps_the_strongest_prior_identity_in_every_language() {
        let mut articles = [
            news("b", "Spain approves pension reform", "en", 3),
            news("c", "España aprueba reforma del presupuesto", "es", 3),
            news("d", "Spagna approva riforma della manovra", "it", 3),
        ]
        .to_vec();
        let mut previous = events("it", &articles);
        assert_eq!(previous.len(), 2);
        articles[0].title = "Spain approves budget reform".to_owned();
        articles.push(news("a", "Spain approves budget reform", "en", 3));
        for lang in crate::LANGUAGES {
            previous.reverse();
            let mut next = events(lang, &articles);
            retain_ids(&mut next, &previous);
            assert_eq!(next.len(), 1);
            assert_eq!(next[0].id, "live-c");
        }
    }

    #[test]
    fn dedicated_rss_domains_only_link_to_the_reviewed_publisher() {
        let feeds: Vec<Feed> = serde_json::from_str(include_str!("../sources.json")).unwrap();
        for (rss, host) in [
            ("feeds.elpais.com", "elpais.com"),
            ("rss.sueddeutsche.de", "www.sueddeutsche.de"),
            ("e00-elmundo.uecdn.es", "www.elmundo.es"),
        ] {
            let Some(feed) = feeds
                .iter()
                .find(|f| f.url.starts_with(&format!("https://{rss}/")))
            else {
                continue;
            };
            let old = Source {
                id: "legacy".into(),
                outlet: feed.outlet.clone(),
                lang: feed.lang.clone(),
                url: format!("https://{host}/news"),
                local_only: true,
                private_preview: "old".into(),
                text: "private".into(),
                ..Default::default()
            };
            let migrated = upgrade_article(old.clone());
            assert_eq!(migrated.id, "legacy");
            assert!(
                !migrated.local_only
                    && migrated.private_preview.is_empty()
                    && migrated.text.is_empty()
            );
            assert!(
                upgrade_article(Source {
                    url: "https://other.invalid/news".into(),
                    ..old
                })
                .local_only
            );
            assert!(article(&format!("https://{host}/news"), feed).is_some());
            for target in [
                format!("{host}.invalid"),
                format!("{host}@example.org"),
                format!("{host}:4040"),
                "example.org".to_string(),
            ] {
                assert!(article(&format!("https://{target}/news"), feed).is_none());
            }
        }
        let feed = feeds.iter().find(|f| f.outlet == "Le Monde").unwrap();
        let test=br#"<rss version="2.0" xmlns:dc="http://purl.org/dc/elements/1.1/"><channel><title>Test</title><link>https://www.lemonde.fr</link><description>Test</description><item><title>New report</title><dc:creator>AFP</dc:creator><description>Private body</description><link>https://www.lemonde.fr/article/x</link><pubDate>Mon, 21 Dec 2026 12:00:00 GMT</pubDate></item></channel></rss>"#;
        let item = reports(feed, test).unwrap().remove(0);
        assert_eq!(item.origin, "AFP");
        assert!(item.private_preview.is_empty() && !item.local_only());
        assert_eq!(item.text, "Private body");
        let body_only = String::from_utf8_lossy(test)
            .replace("<description>Private body</description>", r#"<content:encoded xmlns:content="http://purl.org/rss/1.0/modules/content/">Full article</content:encoded>"#);
        assert!(
            reports(feed, body_only.as_bytes()).unwrap()[0]
                .text
                .is_empty()
        );
        let titles = Pivot::from([(item.id.clone(), "Localized title".into())]);
        let rows = [item];
        assert_ne!(
            publication_fingerprint(&rows, &Vectors::new(), &Pivot::new()),
            publication_fingerprint(&rows, &Vectors::new(), &titles)
        );
    }
    #[test]
    fn wire_credits_are_word_bounded() {
        assert_eq!(agency("(EFE) Madrid", ""), Some("EFE"));
        assert_eq!(
            agency("Report", "Associated Press:"),
            Some("Associated Press")
        );
        assert_eq!(agency("Referendum", "Preferences"), None);
        for (text, name) in [
            ("(AP) Washington", Some("Associated Press")),
            ("(AP/Reuters) Washington", Some("Associated Press")),
            ("New Delhi, Dec 20 (ANI)", Some("ANI")),
            ("New Delhi, Dec 20 (PTI)", Some("PTI")),
            ("Wien (APA)", Some("APA")),
            ("Roma, (Askanews) - Il voto", Some("Askanews")),
            ("Foto LaPresse", Some("LaPresse")),
            ("un ap per tutti", None),
            ("The (ap) store", None),
            ("Protection for animals", None),
            ("What general intelligence (AGI) means", None),
            ("Pakistan Tehreek-e-Insaf (PTI) wins seats", None),
            ("La Autoridad Palestina (AP) protesta", None),
            ("Press Trust of India (PTI)", Some("PTI")),
            ("Austria Presse Agentur (APA)", Some("APA")),
            ("Abbas meets Putin (AP)", Some("Associated Press")),
            ("PORT-AU-PRINCE (AP)", Some("Associated Press")),
        ] {
            assert_eq!(agency(text, ""), name, "{text}");
        }
        for (author, names) in [
            ("AGI", vec!["AGI"]),
            ("Redazione AGI", vec!["AGI"]),
            ("John A. Smith, AP", vec!["Associated Press"]),
            ("PTI", vec!["PTI"]),
            ("Ani Rossi", vec![]),
            ("ANI ROSSI", vec![]),
        ] {
            assert_eq!(agency_credits(author, true), names, "{author}");
        }
        assert_eq!(
            agency_credits("Associated Press and Reuters with AFP", false),
            ["Associated Press", "Reuters", "AFP"]
        );
    }

    #[test]
    fn markup_does_not_split_words_or_leak_scripts() {
        for (html, text) in [
            ("l'<em>Unità</em> chiude", "l'Unità chiude"),
            ("<b>Roma</b>, incendio", "Roma, incendio"),
            ("<p>Testo</p><script>var a=1;</script>", "Testo"),
            ("<style>p{}</style><p>Testo</p>", "Testo"),
            ("A<br>B", "A B"),
            ("<p>A</p>B<ul><li>C</li><li>D</li></ul>", "A B C D"),
            ("A<div></div>B", "A B"),
        ] {
            assert_eq!(visible(html, 100), text);
        }
    }

    #[test]
    fn concepts_share_a_word_in_five_languages() {
        for (key, words) in [
            ("court", "court tribunale tribunal cour Gericht"),
            (
                "hospital",
                "hospitals ospedale hospitales hôpital Krankenhäuser",
            ),
            ("school", "schools scuola escuela école Schule"),
            ("tax", "taxes tasse impuestos impôts Steuern"),
            ("walkout", "walkout sciopero huelga grève Streik"),
            ("earthquake", "earthquake terremoto sismo séisme Erdbeben"),
            (
                "floods",
                "floods alluvione inundaciones inondations Überschwemmung",
            ),
            ("minister", "minister ministro ministra ministre Ministerin"),
            ("sanctions", "sanctions sanzioni sanciones Sanktionen"),
            ("prices", "prices prezzi precios Preise"),
            ("president", "president presidente Präsident"),
            ("adopts", "adopts adopted adotta adoptada adopte adoptée"),
        ] {
            for word in words.split(' ') {
                assert_eq!(terms(word), Terms::from([key.into()]), "{word}");
                assert_eq!(pairing::headline(word), terms(word), "{word}");
            }
        }
        for keys in [terms, pairing::headline] {
            assert!(keys("Hausse des prix en France").contains("prices"));
            assert!(!keys("Le prix Goncourt pour un roman").contains("prices"));
        }
    }

    #[test]
    fn places_link_foreign_headlines() {
        let pair = [
            news("a", "Terremoto di magnitudo 6 a Creta", "it", 3),
            news("b", "Earthquake of magnitude 6 in Crete", "en", 3),
        ];
        assert_eq!(events("it", &pair).len(), 1);
    }

    #[test]
    fn a_denial_never_confirms_the_report() {
        let pair = [
            news("a", "Le Sénat approuve le budget de la défense", "fr", 3),
            news(
                "b",
                "Le Sénat n’approuve pas le budget de la défense",
                "fr",
                3,
            ),
        ];
        assert_eq!(events("fr", &pair).len(), 2);
    }

    #[test]
    fn years_since_an_event_are_retrospective() {
        for title in [
            "Hace 10 años moría Bowie",
            "Il y a 10 ans, les attentats",
            "Il y a dix ans, les attentats",
            "Vor 10 Jahren: Anschlag in Berlin",
            "Ten years after the attack",
            "Vent'anni fa il disastro",
            "L'Aquila, 15 anni dopo il sisma",
            "A 10 anni dalla strage",
            "A diez años del atentado",
            "Hace años que lucha",
        ] {
            assert!(retrospective(title), "{title}");
        }
        for title in [
            "Condannato a 10 anni",
            "Condannato a 10 anni di carcere",
            "Condenado a 10 años de cárcel",
            "Il y a dix candidats",
            "Vor Gericht nach 10 Jahren Haft",
            "Man freed after 20 years on death row",
        ] {
            assert!(!retrospective(title), "{title}");
        }
    }

    #[test]
    fn zoned_atom_dates_keep_the_instant_and_skip_unnamed_authors() {
        let feeds: Vec<Feed> = serde_json::from_str(include_str!("../sources.json")).unwrap();
        let mut feed = feeds.into_iter().find(|f| f.outlet == "RaiNews").unwrap();
        feed.excerpt = true;
        let atom = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>News</title>
          <entry><title>A report</title><id>urn:abc</id>
            <link href="https://www.rainews.it/story"/>
            <published>2026-12-22T00:30:00+02:00</published>
            <updated>2026-12-21T23:00:00Z</updated>
            <author><email>desk@example.org</email></author>
            <author><name>Example Writer</name></author>
          </entry></feed>"#;
        let report = reports(&feed, atom).unwrap().remove(0);
        assert_eq!(report.date, "2026-12-21");
        assert_eq!(report.published_at, "2026-12-21T22:30:00Z");
        assert_eq!(report.updated_at, "2026-12-21T23:00:00Z");
        assert_eq!(report.source_time, "2026-12-22T00:30:00+02:00");
        assert_eq!(report.byline, "Example Writer");
    }

    #[test]
    fn rss_and_atom_no_untrusted_destinations() {
        let feeds: Vec<Feed> = serde_json::from_str(include_str!("../sources.json")).unwrap();
        let f = feeds.iter().find(|f| f.outlet == "RaiNews").unwrap();
        let rss=br#"<rss version="2.0"><channel><title>a</title><item><title>A report</title><link>https://www.rainews.it/story?utm_source=x</link><pubDate>Mon, 21 Dec 2026 12:00:00 GMT</pubDate></item></channel></rss>"#;
        let atom=br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>x</title><entry><title>A report</title><id>urn:abc</id><link href="https://www.rainews.it/story"/><updated>2026-12-21T12:00:00Z</updated></entry></feed>"#;
        assert_eq!(
            reports(f, rss).unwrap()[0].id,
            reports(f, atom).unwrap()[0].id
        );
        assert!(article("https://www.rainews.it@evil.example/a", f).is_none());
        assert!(!internet("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!internet("169.254.169.254".parse().unwrap()));
    }

    #[test]
    fn embeddings_need_anchor_and_stage() {
        let a = news("a", "Madrid approves major housing reform", "en", 3);
        let b = news("b", "Madrid aprueba ayudas al alquiler", "es", 3);
        let c = news("c", "Madrid propone ayudas al alquiler", "es", 3);
        let d = news("d", "Roma approva i nuovi sussidi comunali", "it", 3);
        let articles = [a, b, c, d];
        let vectors = articles
            .iter()
            .map(|s| (s.id.clone(), vec![1.0, 0.0]))
            .collect();
        assert_eq!(events("en", &articles).len(), 4);
        assert_eq!(events_with_vectors("en", &articles, &vectors).len(), 3);
    }
    #[test]
    fn rolling_window() {
        let rows: Vec<_> = (0..1800)
            .map(|i| {
                news(
                    &i.to_string(),
                    &format!("European parliament reviews proposal at meeting{i}"),
                    "en",
                    (i % 7 + 1) as u8,
                )
            })
            .collect();
        let events = events("en", &rows);
        assert_eq!(events.iter().map(|e| e.sources.len()).sum::<usize>(), 1800);
        assert!(events.iter().all(|e| e.timeline.len() <= 6));
    }
    fn evidence_mix(cards: &[Event]) -> [usize; 4] {
        let mut totals = [0; 4];
        for card in cards {
            let reporting = card
                .sources
                .iter()
                .filter(|s| !s.social && !s.primary)
                .count();
            let bucket = if card.comparable() {
                0
            } else if card.sources.iter().any(|s| s.primary) {
                1
            } else if reporting >= 2 {
                2
            } else {
                3
            };
            totals[bucket] += 1;
        }
        totals
    }

    #[test]
    fn probe_counts_editorially_independent_comparisons() {
        let mut cards = crate::ingest::events("it");
        cards.truncate(4);
        for card in &mut cards {
            card.sources = vec![Source {
                outlet: "Desk A".into(),
                origin: "A".into(),
                ..Source::default()
            }];
        }
        let other = Source {
            outlet: "Desk B".into(),
            origin: "B".into(),
            ..Source::default()
        };
        cards[0].sources.push(other.clone());
        cards[1].sources.push(Source {
            primary: true,
            ..other.clone()
        });
        cards[2].sources.push(Source {
            origin: "A".into(),
            ..other.clone()
        });
        cards[3].sources.push(Source {
            social: true,
            ..other
        });
        assert_eq!(evidence_mix(&cards), [1, 1, 1, 1]);
    }
    #[tokio::test]
    #[ignore = "contacts the public feed catalogue"]
    async fn live_probe() {
        let (rows, _) = fetch(None).await.unwrap();
        if let Some(path) = std::env::var_os("RISCONTRO_PROBE_OUTPUT") {
            let articles: Vec<_> = rows.iter().filter(|s| !s.social).collect();
            serde_json::to_writer(std::fs::File::create_new(path).unwrap(), &articles).unwrap();
        }
        for lang in crate::LANGUAGES {
            let count = rows.iter().filter(|s| s.lang == lang && !s.social).count();
            eprintln!("{lang}: {count}");
            assert!(count > 0);
        }
        let mut cards = events("it", &rows);
        let before = cards
            .iter()
            .filter(|e| e.sources.iter().any(|s| !s.text.is_empty()))
            .count();
        crate::translation::present(&mut cards, "it").await;
        let after = cards
            .iter()
            .filter(|e| e.sources.iter().any(|s| !s.text.is_empty()))
            .count();
        let displayed = cards
            .iter()
            .filter(|e| !e.summary.is_empty() && e.sources.iter().any(|s| !s.text.is_empty()))
            .count();
        eprintln!(
            "Cards with source text: {before} before private previews, {after} after, {displayed} with a summary"
        );
        assert!(
            cards
                .iter()
                .flat_map(|e| &e.sources)
                .all(|s| s.private_preview.is_empty())
        );
        for country in ["IT", "ES", "EU", "WORLD"] {
            eprintln!(
                "{country}: {}",
                cards.iter().filter(|e| e.country == country).count()
            );
        }
        let [independent, primary, shared, single] = evidence_mix(&cards);
        eprintln!(
            "{} cards, {independent} independent comparisons, {primary} primary-backed without comparison, {shared} multiple reports without confirmed independence, {single} other, {} social leads",
            cards.len(),
            rows.iter().filter(|r| r.social).count()
        );
        let multilingual = |e: &&Event| {
            e.sources
                .iter()
                .filter(|s| !s.social && !s.primary)
                .map(|s| &s.lang)
                .collect::<BTreeSet<_>>()
                .len()
                > 1
        };
        eprintln!(
            "{} multilingual, {} multilingual with independent reporting",
            cards.iter().filter(multilingual).count(),
            cards
                .iter()
                .filter(multilingual)
                .filter(|e| e.comparable())
                .count()
        );
    }
}

#[test]
fn bluesky_accounts_are_pinned_and_exclude_replies_reposts_and_labels() {
    use serde_json::json;
    let feeds: Vec<Feed> = serde_json::from_str(include_str!("../sources.json")).unwrap();
    let social: Vec<_> = feeds.iter().filter(|f| f.social).collect();
    assert_eq!(social.len(), 20);
    assert_eq!(
        social
            .iter()
            .map(|f| &f.did)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        social.len()
    );
    for f in social {
        let handle = f.outlet.strip_prefix('@').unwrap();
        assert!(f.did.starts_with("did:plc:"));
        let valid = json!({"post":{"author":{"did":f.did,"handle":handle},"uri":format!("at://{}/app.bsky.feed.post/key",f.did),"record":{"createdAt":"2026-12-24T12:00:00Z","text":"Solar eclipse visible across Spain"}}});
        let mut feed = vec![valid; 5];
        feed[1]["post"]["author"]["did"] = json!("other");
        feed[2]["reason"] = json!({});
        feed[3]["post"]["labels"] = json!([{}]);
        feed[4]["post"]["record"]["reply"] = json!({});
        let rows = leads(
            f,
            &serde_json::to_vec(&json!({"feed":feed})).unwrap(),
            &mut Intake::default(),
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].social);
    }
}

#[test]
fn posts_keep_their_text_and_count_the_overflow() {
    use serde_json::json;
    let feed: Feed = serde_json::from_value(json!({
        "outlet":"@news.example.org","lang":"it","url":"https://social.example.org/feed",
        "social":true,"did":"did:plc:test"
    }))
    .unwrap();
    let post = |n: usize, day: usize| {
        json!({"post":{
            "author":{"did":"did:plc:test","handle":"news.example.org"},
            "uri":format!("at://did:plc:test/app.bsky.feed.post/key{n}"),
            "record":{"createdAt":format!("2026-12-{day:02}T12:00:00Z"),"text":"Prezzo <b e altro &lt;"}
        }})
    };
    // The pinned post at the top is the oldest one.
    let mut posts: Vec<_> = (0..8)
        .map(|n| post(n, if n == 0 { 1 } else { 20 - n }))
        .collect();
    let mut reply = post(8, 21);
    reply["post"]["record"]["reply"] = json!({});
    posts.push(reply);
    let mut intake = Intake::default();
    let rows = leads(
        &feed,
        json!({"feed":posts}).to_string().as_bytes(),
        &mut intake,
    )
    .unwrap();
    assert_eq!((rows.len(), intake.overflow, intake.rejected), (5, 3, 1));
    assert_eq!(rows[0].date, "2026-12-19");
    assert!(rows.iter().all(|r| r.date != "2026-12-01"));
    assert_eq!(rows[0].title, "Prezzo <b e altro &lt;");
}

#[cfg(test)]
mod finance_intake {
    use super::*;
    #[test]
    fn only_the_designated_desk_gets_unzoned_dates() {
        let feeds: Vec<Feed> = serde_json::from_str(include_str!("../sources.json")).unwrap();
        let mut f = feeds.into_iter().find(market_day).unwrap();
        let rss=br#"<rss version="2.0"><channel>
          <item><title>FTSE MIB in rialzo</title><link>https://it.investing.com/news/test</link><pubDate>2026-03-20 23:59:00</pubDate></item>
          <item><title>Saldi di InvestingPro</title><link>https://it.investing.com/news/promo</link><pubDate>2026-03-20 12:00:00</pubDate></item>
          <item><title>News</title><link>https://it.investing.com.evil.example/news/test</link><pubDate>2026-03-20 12:00:00</pubDate></item>
        </channel></rss>"#;
        let items = reports(&f, rss).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].date, "2026-03-20");
        assert!(items[0].published_at.is_empty());
        assert_eq!(items[0].origin, "Investing.com");
        f.url = "https://it.investing.com/unrelated".into();
        assert!(reports(&f, rss).unwrap().is_empty());
    }

    #[test]
    #[ignore = "requires local public feed samples indexed by catalogue URL"]
    fn market_samples() {
        let root = std::path::PathBuf::from(std::env::var("RISCONTRO_MARKET_SAMPLES").unwrap());
        let index: std::collections::BTreeMap<String, String> =
            serde_json::from_slice(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        let feeds: Vec<Feed> = serde_json::from_str(include_str!("../sources.json")).unwrap();
        let mut seen = BTreeSet::new();
        let mut sectors = BTreeSet::new();
        let mut samples = vec![];
        for f in feeds {
            let Some(name) = index.get(&f.url) else {
                continue;
            };
            let today = NaiveDate::parse_from_str(
                std::fs::read_to_string(root.join("date.txt"))
                    .unwrap()
                    .trim(),
                "%Y-%m-%d",
            )
            .unwrap();
            let rows = parse_reports(
                &f,
                &std::fs::read(root.join(name)).unwrap(),
                &mut Intake::default(),
                Some(today),
            )
            .unwrap();
            assert!(!rows.is_empty(), "{}", f.url);
            for s in rows {
                if !seen.insert(s.id.clone()) {
                    continue;
                }
                assert!(!s.social && !s.local_only() && s.private_preview.is_empty());
                let mut e = Event {
                    id: s.id.clone(),
                    sources: vec![s],
                    ..Default::default()
                };
                reclassify(&mut e, "it");
                let s = &e.sources[0];
                if e.topic_key == "Markets" {
                    sectors.insert(e.tag_keys[1].clone());
                } else {
                    println!("UNCLASSIFIED\t{}\t{}\t{}", f.outlet, s.id, s.title);
                }
                println!(
                    "SAMPLE\t{}\t{}\t{}\t{}\t{}",
                    f.outlet,
                    e.topic,
                    e.tags.get(1).map_or("", String::as_str),
                    s.text.chars().count(),
                    s.title
                );
                samples.push((s.date.clone(), e.title, e.sources));
            }
        }
        assert_eq!(sectors.len(), 6);
        std::fs::write(
            root.join("public.json"),
            serde_json::to_vec(&samples).unwrap(),
        )
        .unwrap();
    }
}

pub(crate) const ITALIAN_MONTHS: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];

// Only carry an explicit incident date. Never subtract years from publication.
fn occurrence_date(title: &str) -> String {
    if !retrospective(title) {
        return String::new();
    }
    let lower = title.to_lowercase();
    let mut dates = lower
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_digit()))
        .filter(|s| s.len() == 10 && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok());
    let Some(day) = dates.next() else {
        return String::new();
    };
    if dates.next().is_none()
        && [
            "occurred on ",
            "happened on ",
            "avvenuto il ",
            "avvenuta il ",
            "ocurrido el ",
            "ocurrida el ",
            "survenu le ",
            "survenue le ",
            "ereignete sich am ",
        ]
        .iter()
        .any(|cue| lower.contains(&format!("{cue}{day}")))
    {
        day.into()
    } else {
        String::new()
    }
}

#[test]
fn retrospective_dates_require_explicit_incident() {
    assert_eq!(
        occurrence_date("Anniversary of a flood that occurred on 2019-03-01"),
        "2019-03-01"
    );
    assert_eq!(occurrence_date("Anniversary announced on 2026-03-01"), "");
    assert_eq!(occurrence_date("Anniversary occurred on 2023-02-29"), "");
    assert_eq!(
        occurrence_date("Anniversary occurred on 2019-03-01 and 2019-03-02"),
        ""
    );
}

pub(crate) fn retrospective(title: &str) -> bool {
    let s = normalized_title(title);
    [
        "anniversary",
        "years ago",
        "on this day",
        "anniversario",
        "anni fa",
        "aniversario",
        "hace anos",
        "anniversaire",
        "jahrestag",
        "jahre zuvor",
    ]
    .iter()
    .any(|w| s.contains(w))
        || years_since(&s)
}

// A number of years that counts from an event. A bare "a 10 anni" is an age
// or a sentence, so a contracted article must follow it.
fn years_since(folded: &str) -> bool {
    const NUMBERS: &str = "one two three four five six seven eight nine ten fifteen twenty thirty forty fifty hundred \
        due tre quattro cinque sei sette otto nove dieci quindici venti trenta quaranta cinquanta cento \
        dos tres cuatro cinco seis siete ocho nueve diez quince veinte treinta cuarenta cincuenta cien \
        deux trois quatre cinq sept huit neuf dix quinze vingt trente quarante cinquante cent \
        zwei drei vier funf sechs sieben acht neun zehn funfzehn zwanzig dreißig dreissig vierzig funfzig hundert";
    let words: Vec<_> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let number = |w: &str| {
        NUMBERS.split_whitespace().any(|n| n == w)
            || (w.len() <= 3 && w.chars().all(|c| c.is_ascii_digit()))
    };
    (0..words.len()).any(|i| match &words[i..] {
        ["hace", n, "anos", ..]
        | ["il", "y", "a", n, "ans", ..]
        | ["vor", n, "jahren", ..]
        | [n, "years", "after", ..]
        | [n, "anni", "dopo", ..]
        | [n, "anos", "despues", ..]
        | [n, "ans", "apres", ..]
        | [n, "jahre", "nach" | "danach", ..]
        | [
            "a",
            n,
            "anni",
            "dal" | "dalla" | "dallo" | "dall" | "dai" | "dagli" | "dalle",
            ..,
        ]
        | ["a", n, "anos", "del", ..]
        | ["a", n, "anos", "de", "la" | "las" | "los" | "su", ..] => number(n),
        _ => false,
    })
}

const TEASERS: &[(&str, &str, &str, &str)] = include!("../fixtures/publisher-teasers-v1.rs");
fn without_teaser<'a>(outlet: &str, text: &'a str) -> &'a str {
    TEASERS
        .iter()
        .filter(|(name, ..)| *name == outlet)
        .find_map(|(_, suffix, ..)| text.strip_suffix(suffix))
        .unwrap_or(text)
        .trim()
}
#[test]
fn teaser_rules_are_terminal_and_publisher_scoped() {
    for (name, suffix, example, preserve) in TEASERS {
        assert_eq!(
            without_teaser(name, example),
            example.strip_suffix(suffix).unwrap()
        );
        assert_eq!(without_teaser(name, preserve), *preserve);
        assert_eq!(without_teaser(name, &format!("News{suffix}")), "News");
        let phrase = format!("News{suffix} tomorrow");
        assert_eq!(without_teaser(name, &phrase), phrase);
        let title = format!("News{suffix}");
        assert_eq!(without_teaser("unrelated", &title), title);
    }
    assert_eq!(
        excerpt(
            "Vote today",
            Some("Vote today. The debate continues."),
            None
        ),
        "The debate continues."
    );
}
