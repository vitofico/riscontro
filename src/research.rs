//! Background reading and explicit keyword searches. No provider receives session or model credentials.
use crate::{
    live,
    types::{Event, Source},
};
use reqwest::{Client, Url};
use serde_json::Value;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

fn eligible(event: &Event) -> Option<&Source> {
    event.sources.iter().find(|s| searchable(s))
}

pub(crate) fn searchable(s: &Source) -> bool {
    !s.social
        && !s.context_only
        && !s.local_only()
        && s.private_preview.is_empty()
        && crate::LANGUAGES.contains(&s.lang.as_str())
        && !s.title.trim().is_empty()
}

#[test]
fn distinctive_search_terms() {
    assert!(
        keywords("Breaking News Live Updates flood in Tewkesbury").contains(&"tewkesbury".into())
    );
    assert_eq!(
        keywords("Decision of European Central Bank"),
        ["european", "central", "bank"]
    );
    assert_ne!(
        keywords("Bill 124 on housing"),
        keywords("Bill 125 on housing")
    );
    assert_eq!(
        keywords("La Banque centrale européenne relève ses taux"),
        ["banque", "centrale", "européenne"]
    );
    assert_eq!(
        keywords("Actualités : inondation à Valence"),
        ["valence", "inondation"]
    );
}
pub(super) fn keywords(title: &str) -> Vec<String> {
    let lower = title.to_lowercase();
    let tokens: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let folded: Vec<_> = tokens.iter().map(|w| live::normalized_title(w)).collect();
    for phrase in [
        "european central bank",
        "banca centrale europea",
        "banco central europeo",
        "banque centrale europeenne",
        "united nations",
    ] {
        let words: Vec<_> = phrase.split_whitespace().collect();
        if let Some(at) = folded.windows(words.len()).position(|w| w == words) {
            // Search with the spelling of the headline.
            return tokens[at..at + words.len()]
                .iter()
                .map(|s| s.to_string())
                .collect();
        }
    }
    for pair in tokens.windows(2) {
        if matches!(
            pair[0],
            "bill" | "ddl" | "legge" | "ley" | "decreto" | "loi"
        ) && pair[1].len() <= 8
            && pair[1].chars().all(|c| c.is_ascii_digit())
        {
            return pair.iter().map(|s| s.to_string()).collect();
        }
    }
    let mut ranked = Vec::new();
    for (i, w) in title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .enumerate()
    {
        let n = w.chars().count();
        let lower = w.to_lowercase();
        if !(3..=32).contains(&n) || w.chars().all(char::is_numeric) ||
            " con per una dal del della delle degli alla sulle come che nel sono oggi dopo nuova nuovo dei tra gli sul dalla più the new from says for with and after why how can could does would over this that las los del por para que una con les des sur dans pour une est aux der den das die und mit von für ".split_whitespace().any(|s|s==lower) { continue }
        let proper =
            w.starts_with(char::is_uppercase) && (i > 0 || w.chars().all(char::is_uppercase));
        let desk = matches!(
            live::normalized_title(w).as_str(),
            "news"
                | "latest"
                | "breaking"
                | "live"
                | "updates"
                | "update"
                | "report"
                | "ultime"
                | "noticias"
                | "diretta"
                | "actualites"
                | "nachrichten"
        );
        ranked.push(((desk, !proper), i, lower));
    }
    ranked.sort();
    let mut out = Vec::new();
    for (_, _, word) in ranked {
        if !out.contains(&word) {
            out.push(word)
        }
        if out.len() == 2 {
            break;
        }
    }
    out
}

async fn get(url: Url) -> Option<Value> {
    serde_json::from_slice(&download(url).await?).ok()
}
pub(crate) async fn download(url: Url) -> Option<Vec<u8>> {
    let host = url.domain()?;
    let addresses: Vec<_> = tokio::net::lookup_host((host, 443))
        .await
        .ok()?
        .filter(|a| live::internet(a.ip()))
        .collect();
    if addresses.is_empty() {
        return None;
    }
    let mut r = Client::builder()
        .no_proxy()
        .resolve_to_addrs(host, &addresses)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .user_agent("Riscontro/1.0 (https://github.com/vitofico/riscontro)")
        .build()
        .ok()?
        .get(url)
        .send()
        .await
        .ok()?;
    if !r.status().is_success() {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = r.chunk().await.ok()? {
        if body.len() + chunk.len() > 256_000 {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    Some(body)
}

#[derive(Clone, Copy)]
enum Provider<'a> {
    Wiki(&'a str),
    Government,
    Science,
}

// TextExtracts only permits a single result beyond the lead section.
// Use the existing request and passage limits, and omit clipped final facts.
fn wiki_excerpt(raw: &str) -> String {
    let prose = raw
        .lines()
        .filter(|line| !line.trim_start().starts_with("=="))
        .collect::<Vec<_>>()
        .join(" ");
    let mut text = live::visible(&prose, 1200);
    if text.ends_with("...") || text.ends_with('…') {
        let end = text
            .char_indices()
            .rev()
            .find(|&(i, c)| {
                matches!(c, '.' | '!' | '?') && text[i + 1..].starts_with(char::is_whitespace)
            })
            .map_or(0, |(i, _)| i + 1);
        text.truncate(end);
    }
    text
}

impl Provider<'_> {
    fn request(self, words: &[String]) -> Option<Url> {
        let query = words.join(" ");
        let mut url = match self {
            Self::Wiki(lang) if crate::LANGUAGES.contains(&lang) => Url::parse(&format!(
                "https://{lang}.wikipedia.org/w/api.php?action=query&generator=search&gsrlimit=1\
                &prop=extracts%7Cpageprops%7Cinfo&ppprop=disambiguation&explaintext=1&exchars=1200\
                &format=json&formatversion=2"
            )).ok()?,
            Self::Wiki(_) => return None,
            Self::Government => Url::parse(
                "https://www.gov.uk/api/search.json?fields=title,link,description,public_timestamp&count=4",
            ).ok()?,
            Self::Science => Url::parse(
                "https://www.ebi.ac.uk/europepmc/webservices/rest/search?format=json&pageSize=4",
            ).ok()?,
        };
        match self {
            Self::Wiki(_) => url.query_pairs_mut().append_pair("gsrsearch", &query),
            Self::Government => url.query_pairs_mut().append_pair("q", &query),
            Self::Science => url.query_pairs_mut().append_pair(
                "query",
                &format!("SRC:MED AND TITLE:({})", words.join(" AND ")),
            ),
        };
        Some(url)
    }

    fn result(self, row: &Value, words: &[String]) -> Option<Source> {
        let title = live::visible(row["title"].as_str()?, 250);
        let (outlet, lang, url, text, date) = match self {
            Self::Wiki(lang) => (
                "Wikipedia",
                lang,
                format!(
                    "https://{lang}.wikipedia.org/?curid={}{}",
                    row["pageid"].as_u64()?,
                    row["lastrevid"]
                        .as_u64()
                        .map(|rev| format!("&oldid={rev}"))
                        .unwrap_or_default()
                ),
                row["extract"].as_str()?,
                "",
            ),
            Self::Government => {
                let path = row["link"].as_str()?;
                if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
                    return None;
                }
                (
                    "GOV.UK",
                    "en",
                    format!("https://www.gov.uk{path}"),
                    row["description"].as_str()?,
                    row["public_timestamp"].as_str().unwrap_or_default(),
                )
            }
            Self::Science => {
                if row["source"] != "MED" {
                    return None;
                }
                let id = row["id"].as_str()?.parse::<u64>().ok()?;
                (
                    "Europe PMC",
                    "en",
                    format!("https://europepmc.org/article/MED/{id}"),
                    "",
                    row["firstPublicationDate"].as_str().unwrap_or_default(),
                )
            }
        };
        let text = if matches!(self, Self::Wiki(_)) {
            if row["pageprops"].get("disambiguation").is_some()
                || row["pageid"] == 0
                || !title
                    .to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|term| words.iter().any(|w| w == term))
            {
                return None;
            }
            wiki_excerpt(text)
        } else {
            live::visible(text, 680)
        };
        // Require the original keyword match near the beginning. A passing
        // mention in a later section must never make a page relevant.
        let hay = format!("{title} {}", text.chars().take(680).collect::<String>()).to_lowercase();
        if title.chars().count() < 3
            || !words
                .iter()
                .all(|w| hay.split(|c: char| !c.is_alphanumeric()).any(|x| x == w))
        {
            return None;
        }
        let date = date
            .get(..10)
            .filter(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok())
            .unwrap_or_default();
        Some(Source {
            id: format!("web-{}", live::digest(format!("{url} {title} {text}"))),
            title,
            text,
            url,
            lang: lang.into(),
            outlet: outlet.into(),
            origin: outlet.into(),
            context_only: true,
            reference_kind: match self {
                Self::Wiki(_) => "encyclopedia",
                Self::Science => "literature",
                Self::Government => "government",
            }
            .into(),
            lookup_terms: words.to_vec(),
            primary: matches!(self, Self::Government),
            date: date.into(),
            ..Default::default()
        })
    }

    async fn lookup(self, words: &[String]) -> Option<Source> {
        if words.len() < 2 {
            return None;
        }
        let url = self.request(words)?;
        let data = tokio::time::timeout(Duration::from_secs(4), get(url))
            .await
            .ok()??;
        let rows = match self {
            Self::Wiki(_) => &data["query"]["pages"],
            Self::Government => &data["results"],
            Self::Science => &data["resultList"]["result"],
        };
        rows.as_array()?.iter().find_map(|r| self.result(r, words))
    }
}

static CACHE: Mutex<Vec<(String, Instant, Vec<Source>)>> = Mutex::new(Vec::new());
static LIMIT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);

// Let a short burst queue instead of losing the background of a paid article.
async fn search_slot(
    limit: &tokio::sync::Semaphore,
    wait: Duration,
) -> Option<tokio::sync::SemaphorePermit<'_>> {
    let permit = tokio::time::timeout(wait, limit.acquire()).await.ok();
    if permit.is_none() {
        eprintln!(
            "Public search skipped, no free slot after {}ms",
            wait.as_millis()
        );
    }
    permit?.ok()
}
const SEARCH_WAIT: Duration = Duration::from_secs(3);

#[tokio::test]
async fn searches_wait_briefly_for_a_slot() {
    let limit = tokio::sync::Semaphore::new(1);
    let held = limit.acquire().await.unwrap();
    assert!(
        search_slot(&limit, Duration::from_millis(20))
            .await
            .is_none()
    );
    let (slot, ()) = tokio::join!(search_slot(&limit, Duration::from_secs(5)), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        drop(held);
    });
    assert!(slot.is_some());
}

mod expansion;
pub(crate) use expansion::reading_questions;
mod history;
mod incident;
pub(crate) use incident::opening_year;
mod reference;
mod space;

type TitleTerms = std::collections::BTreeSet<String>;

// Comparisons use the original edition graph. Search candidates are only background.
// These aliases are for finding related coverage only. They must not
// change clustering or turn two stories on the same topic into one event.
pub(crate) fn coverage_terms(title: &str) -> TitleTerms {
    let mut matched: TitleTerms = live::terms(title)
        .into_iter()
        .filter_map(|word| match word.as_str() {
            "chinas" => Some("china".into()),
            "chips" | "microchips" | "microchip" => Some("chip".into()),
            "russi" | "russes" | "russischen" | "russische" => Some("russia".into()),
            "missili" | "misil" | "misiles" | "missiles" | "marschflugkorper" => {
                Some("missile".into())
            }
            "truce" | "ceasefires" | "treguas" | "treve" | "waffenruhe" | "waffenstillstand" => {
                Some("ceasefire".into())
            }
            "acqua" | "agua" | "wasser" => Some("water".into()),
            "attacchi" | "offensiva" | "attaque" | "attaques" | "angriff" | "angriffe"
            | "bombardata" | "bombardamento" | "frappes" | "strikes" => Some("attack".into()),
            "blast" | "blasts" | "esplosione" | "esplosioni" | "explosions" => {
                Some("explosion".into())
            }
            "missilistico" | "missilistici" | "raketen" => Some("missile".into()),
            "noel" | "weihnachten" => Some("christmas".into()),
            "frana" | "frane" | "deslizamiento" | "eboulement" | "erdrutsch" | "landslides" => {
                Some("landslide".into())
            }
            "zolle" => Some("tariffs".into()),
            "anni" | "anos" | "years" | "jahre" => None,
            "contra" | "dans" | "pour" | "avec" | "eine" | "einen" | "auch" | "nicht" | "noch"
            | "aber" | "neue" | "dopo" | "oggi" | "news" | "live" => None,
            _ if word.chars().any(char::is_alphabetic) => Some(word),
            _ => None,
        })
        .collect();
    if matched.contains("missile") && (matched.contains("target") || matched.contains("targets")) {
        matched.insert("attack".into());
    }
    matched
}

type Headline = (String, TitleTerms);

fn headlines_for_matching(event: &Event) -> Vec<Headline> {
    let restricted = eligible(event).is_none();
    event
        .sources
        .iter()
        .filter(|s| !s.social && !s.context_only && (restricted || !s.local_only()))
        .map(|s| (s.lang.clone(), coverage_terms(&s.title)))
        .filter(|(_, keys)| keys.len() >= 2)
        .collect()
}

// Require one headline to match on its own. Never pool unrelated partial
// matches. A pair of names alone is too weak to bridge languages or long titles.
fn relevance(seeds: &[Headline], report: &Source) -> Option<usize> {
    let terms = coverage_terms(&report.title);
    // A reference page is often titled with just the subject's name. Require
    // that whole subject AND two other clues in the same seed headline;
    // a namesake or an incidental mention in the extract is not enough.
    if report.evidence_role() == "encyclopedia" && report.id.starts_with("web-") {
        if reference::former_officeholder(&report.text) {
            return None;
        }
        let context = coverage_terms(&report.text);
        return seeds
            .iter()
            .filter_map(|(_, keys)| {
                if terms.is_empty() || !terms.is_subset(keys) {
                    return None;
                }
                let clues = keys
                    .difference(&terms)
                    .filter(|word| context.contains(*word))
                    .count();
                (clues >= 2 && terms.len() + clues >= 4)
                    .then_some((terms.len() + clues) * 50 / keys.len())
            })
            .max();
    }
    // Only consult excerpts already cleared for public use. Two words
    // must independently match the title, even when the body is long.
    let mut excerpt = None;
    seeds
        .iter()
        .filter_map(|(lang, keys)| {
            let hits = keys.intersection(&terms).count();
            let total = keys.len() + terms.len();
            // Two coincident names (or a place and a holiday) are not
            // enough to identify a longer story. Short queries may still
            // match a short title containing their complete subject.
            let short = *lang == report.lang && keys.len() == 2 && terms.len() <= 5;
            if hits >= 2
                && (hits >= 3 || short)
                && hits * 6 >= total
                && !expansion::subject_only(keys, &terms, &report.title, hits)
            {
                return Some(hits * 100 / total);
            }
            if hits != 2 || report.text.is_empty() || report.social || report.local_only() {
                return None;
            }
            let clues = excerpt.get_or_insert_with(|| {
                coverage_terms(&report.text.chars().take(500).collect::<String>())
            });
            let extra = keys
                .difference(&terms)
                .filter(|word| clues.contains(*word))
                .count();
            (extra >= 2 && (hits + extra) * 2 >= keys.len()).then_some(hits * 100 / total)
        })
        .max()
}

fn public_matches(event: &Event, edition: &[Event], seeds: &[Headline]) -> Vec<Source> {
    if seeds.is_empty() || edition.is_empty() {
        return vec![];
    }
    let restricted = eligible(event).is_none();
    let mut ranked = Vec::new();
    let mut earlier = Vec::new();
    for other in edition
        .iter()
        .filter(|e| e.id != event.id && (restricted || !event.timeline.contains(&e.id)))
    {
        for report in &other.sources {
            if report.social
                || report.local_only()
                || report.url.is_empty()
                || !crate::LANGUAGES.contains(&report.lang.as_str())
                || (!event.date.is_empty() && !near_event(&event.date, &report.date))
                || event
                    .sources
                    .iter()
                    .any(|original| original.url == report.url || original.title == report.title)
            {
                continue;
            }
            // Recover earlier reporting from the public edition as well as
            // the search providers. Keep it out of the current-event seeds.
            if let Some(angle) = expansion::background(event, report) {
                earlier.push((angle, report));
                continue;
            }
            if !report.context_only
                && report.primary
                && report.outlet == "Istat"
                && report
                    .url
                    .starts_with("https://www.istat.it/comunicato-stampa/")
                && !report.text.is_empty()
            {
                // Do not fall through to generic overlap for a different
                // statistical series or a release from another month.
                if !event.date.is_empty()
                    && report.date <= event.date
                    && eligible(event)
                        .is_some_and(|s| crate::markets::same_statistic(&s.title, &report.title))
                {
                    ranked.push((100, true, report));
                }
                continue;
            }
            if !report.context_only
                && let Some(score) = relevance(seeds, report)
                && expansion::same_episode(event, report)
            {
                ranked.push((
                    score,
                    !report.text.trim().is_empty() && report.text.trim() != report.title.trim(),
                    report,
                ));
            }
        }
    }
    // Require at least half the strongest overlap before preferring usable text.
    let best = ranked
        .iter()
        .map(|(score, _, _)| *score)
        .max()
        .unwrap_or_default();
    ranked.sort_by_key(|(score, excerpt, _)| {
        std::cmp::Reverse((*excerpt && *score * 2 >= best, *score))
    });
    if let Some(index) = ranked
        .iter()
        .position(|(score, _, s)| s.primary && *score * 2 >= best)
        && index >= 3
    {
        let official = ranked.remove(index);
        ranked.insert(2, official);
    }
    let mut excerpts = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut current: Vec<_> = ranked
        .into_iter()
        .filter(|(_, _, s)| {
            if seen.contains(&s.outlet.to_lowercase()) {
                return false;
            }
            let words = coverage_terms(&s.text);
            if words.len() >= 10
                && !s.primary
                && excerpts.iter().any(|prior: &TitleTerms| {
                    prior.intersection(&words).count() * 10 >= 9 * prior.len().max(words.len())
                })
            {
                return false;
            }
            excerpts.push(words);
            seen.insert(s.outlet.to_lowercase())
        })
        .take(3)
        .map(|(_, _, s)| s.clone())
        .collect();
    if restricted && current.is_empty() {
        return current;
    }
    earlier.sort_by_key(|(angle, s)| std::cmp::Reverse((!s.text.is_empty(), *angle)));
    let mut covered = 0;
    for (angle, report) in earlier {
        if angle & !covered != 0 && seen.insert(report.outlet.to_lowercase()) {
            current.push(Source {
                context_only: true,
                ..report.clone()
            });
            covered |= angle;
            if covered.count_ones() >= 2 {
                break;
            }
        }
    }
    current
}

async fn headlines(lang: &str, words: &[String], date: Option<&str>) -> Option<Vec<Source>> {
    if words.is_empty() {
        return Some(vec![]);
    }
    let url = news_url(lang, words)?;
    let bytes = tokio::time::timeout(Duration::from_secs(5), download(url))
        .await
        .ok()??;
    news(&bytes, lang, words, date)
}

fn near_event(event: &str, published: &str) -> bool {
    let date = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d");
    match (date(event), date(published)) {
        (Ok(a), Ok(b)) => (a - b).num_days().abs() <= 7,
        _ => false,
    }
}

fn title_terms(title: &str) -> TitleTerms {
    let mut terms = live::terms(title);
    // Keep short negations lost by the clustering normalizer.
    if title
        .to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|token| {
            matches!(
                token,
                "no" | "non" | "not" | "ne" | "pas" | "kein" | "nicht"
            )
        })
    {
        terms.insert("negation".into());
    }
    terms
}

// Compare one lead at a time: unrelated headlines must not jointly
// suppress a new report. Preserve conflicting numbers or a denial.
fn repeated_headline(old: &TitleTerms, new: &TitleTerms) -> bool {
    let number = |word: &&String| word.chars().any(char::is_numeric);
    if old.contains("negation") != new.contains("negation")
        || !old.iter().filter(number).eq(new.iter().filter(number))
    {
        return false;
    }
    new.is_subset(old)
        || (new.intersection(old).take(4).count() == 4
            && new.iter().any(|term| number(&term))
            && new.difference(old).count() == 1)
}

fn distinct(event: &Event, candidates: Vec<Source>) -> Vec<Source> {
    let mut titles = std::collections::HashSet::new();
    let mut ids = std::collections::HashSet::new();
    let mut urls = std::collections::HashSet::new();
    let mut outlets = std::collections::HashSet::new();
    let mut found = vec![];
    let mut news_titles = Vec::new();
    for (original, r) in event
        .sources
        .iter()
        .map(|s| (true, s))
        .chain(candidates.iter().map(|s| (false, s)))
    {
        // Recurring events often have identical names every year. Reference
        // works may be older, but a news hit needs a nearby publication date.
        if !original
            && r.url.starts_with("https://news.google.com/")
            && !near_event(&event.date, &r.date)
        {
            continue;
        }
        let terms = title_terms(&r.title);
        let outlet = r.outlet.to_lowercase();
        if !original {
            if r.social
                || r.local_only()
                || ids.contains(&r.id)
                || urls.contains(&r.url)
                || titles.contains(&terms)
                || (outlets.contains(&outlet) && !(r.primary && r.evidence_role() == "station"))
            {
                continue;
            }
            if r.url.starts_with("https://news.google.com/") {
                // Some RSS search results retain a publisher suffix in the
                // title ("Headline - Publication - Publisher group").
                if r.title
                    .rsplit_once(" - ")
                    .is_some_and(|(headline, _)| titles.contains(&title_terms(headline)))
                {
                    continue;
                }
                if news_titles.iter().any(|old| repeated_headline(old, &terms)) {
                    continue;
                }
                news_titles.push(terms.clone());
            }
            outlets.insert(outlet);
            found.push(r.clone());
        }
        ids.insert(r.id.clone());
        titles.insert(terms);
        urls.insert(r.url.clone());
    }
    let (mut current, background): (Vec<_>, Vec<_>) =
        found.into_iter().partition(|s| !s.context_only);
    // Reconcile local and remote reports under the same topic and diversity
    // rules. Reserve room without losing the public lead.
    let ranked = background
        .into_iter()
        .filter_map(|s| Some((expansion::background(event, &s)?, s)))
        .collect();
    let earlier = expansion::with_background(vec![], ranked);
    current.truncate(8 - earlier.len());
    current.extend(earlier);
    current
}

pub async fn search(event: &Event, edition: &[Event]) -> Vec<Source> {
    checked_search(event, edition).await.unwrap_or_default()
}
async fn checked_search(event: &Event, edition: &[Event]) -> Option<Vec<Source>> {
    let seeds = headlines_for_matching(event);
    let mut reports = public_matches(event, edition, &seeds);
    let result = external(event).await;
    if reports.is_empty() && result.is_none() {
        return None;
    }
    let mut extra = result.unwrap_or_default();
    // Institutional results already match the original or locally
    // translated headline. For research events, require original terms too.
    extra.retain(|report| {
        let require_match = event.id.starts_with("research-")
            || report.url.starts_with("https://news.google.com/")
            || matches!(report.outlet.as_str(), "Wikipedia" | "NASA");
        !require_match || expansion::related(event, &seeds, report)
    });
    reports.extend(extra);
    Some(distinct(event, reports))
}

async fn related_public(event: &Event, events: &[Event], seeds: &[Headline]) -> Vec<Source> {
    let mut candidates = public_matches(event, events, seeds);
    if !candidates.is_empty() {
        let public = Event {
            date: event.date.clone(),
            sources: candidates.clone(),
            ..Default::default()
        };
        let mut results = external(&public).await.unwrap_or_default();
        results.retain(|report| expansion::related(event, seeds, report));
        candidates.extend(distinct(&public, results));
    }
    distinct(event, candidates)
}

type SharedLookup = tokio::sync::OnceCell<Option<Vec<Source>>>;
type Flights = std::collections::HashMap<String, std::sync::Weak<SharedLookup>>;
fn flight(key: &str) -> std::sync::Arc<SharedLookup> {
    static REQUESTS: std::sync::LazyLock<Mutex<Flights>> =
        std::sync::LazyLock::new(Default::default);
    let mut requests = REQUESTS.lock().unwrap();
    requests.retain(|_, v| v.strong_count() > 0);
    if let Some(active) = requests.get(key).and_then(|v| v.upgrade()) {
        return active;
    }
    let active = std::sync::Arc::new(SharedLookup::new());
    requests.insert(key.into(), std::sync::Arc::downgrade(&active));
    active
}
fn cache_lifetime(empty: bool) -> Duration {
    Duration::from_secs(if empty { 60 } else { 1800 })
}
fn external_key(event: &Event, source: &Source) -> String {
    live::digest(
        serde_json::to_string(&(
            &event.id,
            event.version,
            &event.date,
            &source.id,
            &source.lang,
            &source.date,
            &source.outlet,
            &source.title,
        ))
        .expect("serializable key"),
    )
}

#[tokio::test]
async fn simultaneous_public_lookups_share_only_the_same_revision() {
    let source = Source::default();
    let mut event = Event::default();
    let first = flight(&external_key(&event, &source));
    let second = flight(&external_key(&event, &source));
    let calls = std::sync::atomic::AtomicUsize::new(0);
    let load = || async {
        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        tokio::task::yield_now().await;
        Some(vec![])
    };
    tokio::join!(first.get_or_init(load), second.get_or_init(load));
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    event.version += 1;
    assert!(!std::sync::Arc::ptr_eq(
        &first,
        &flight(&external_key(&event, &source))
    ));
    assert!(cache_lifetime(true) < cache_lifetime(false));
}

fn vague(s: &Source) -> bool {
    let words = keywords(&s.title);
    words.len() < 2
        || words.iter().all(|w| {
            matches!(
                w.as_str(),
                "breaking"
                    | "updates"
                    | "latest"
                    | "news"
                    | "live"
                    | "ultima"
                    | "notizie"
                    | "directo"
                    | "minuto"
                    | "actualidad"
                    | "aggiornamenti"
            )
        })
}

fn identifying_lead(event: &Event) -> Option<&Source> {
    let first = eligible(event)?;
    if !vague(first) {
        return Some(first);
    }
    event
        .sources
        .iter()
        .find(|s| searchable(s) && !vague(s))
        .or(Some(first))
}

#[test]
fn followup_uses_public_identifying_headline() {
    let row = |title: &str, private| Source {
        title: title.into(),
        lang: "en".into(),
        local_only: private,
        ..Default::default()
    };
    let event = Event {
        sources: vec![
            row("Updates", false),
            row("Private housing policy", true),
            row("Valencia port flood", false),
        ],
        ..Default::default()
    };
    assert_eq!(
        identifying_lead(&event).unwrap().title,
        "Valencia port flood"
    );
}

async fn external(event: &Event) -> Option<Vec<Source>> {
    let Some(source) = identifying_lead(event) else {
        return Some(vec![]);
    };
    let key = external_key(event, source);
    let shared = flight(&key);
    shared
        .get_or_init(|| fetch_external(event, source, key))
        .await
        .clone()
}
fn secondary_variant<'a>(
    event: &'a Event,
    source: &Source,
    alternate: Vec<String>,
) -> (&'a str, Vec<String>) {
    if source.lang == "en" && alternate.is_empty() {
        for row in &event.sources {
            if row.lang != "en" && searchable(row) && !vague(row) {
                let words = keywords(&row.title);
                if words.len() >= 2 {
                    return (&row.lang, words);
                }
            }
        }
    }
    ("en", alternate)
}

async fn fetch_external(event: &Event, source: &Source, key: String) -> Option<Vec<Source>> {
    if let Some((_, _, results)) = CACHE
        .lock()
        .unwrap()
        .iter()
        .find(|(k, at, rows)| k == &key && at.elapsed() < cache_lifetime(rows.is_empty()))
    {
        return Some(results.clone());
    }
    let _permit = search_slot(&LIMIT, SEARCH_WAIT).await?;
    let words = keywords(&source.title);
    if words.len() < 2 {
        return Some(vec![]);
    }
    let pivot = crate::translation::HeadlineCache::default()
        .update(std::slice::from_ref(source), Duration::ZERO)
        .await;
    let english = if source.lang == "en" {
        words.clone()
    } else {
        pivot
            .get(&source.id)
            .map(|s| keywords(s))
            .unwrap_or_default()
    };
    let (native, alternate) = expansion::queries(source, &words, &english);
    let (second_lang, alternate) = secondary_variant(event, source, alternate);
    let (a, b, c, news, additional, mut earlier, primary) = tokio::join!(
        reference::search(source),
        history::government(source, &english),
        Provider::Science.lookup(&english),
        headlines(&source.lang, &native, Some(&event.date)),
        headlines(second_lang, &alternate, Some(&event.date)),
        history::search(source),
        space::search(source)
    );
    for report in &mut earlier {
        let seed = history::topic(&source.title);
        let shared = history::topic(&report.title);
        let mut common: Vec<_> = seed
            .intersection(&shared)
            .filter(|w| w.len() >= 4)
            .cloned()
            .collect();
        common.sort_by_key(|s| std::cmp::Reverse(s.len()));
        if common.len() >= 2 {
            report.lookup_terms = common.into_iter().take(4).collect();
        }
        if report.reference_kind.is_empty() && report.context_only {
            report.reference_kind = if history::same_pause(source, report) {
                "same_pause"
            } else if history::earlier_step(source, report) {
                "earlier_step"
            } else {
                continue;
            }
            .into();
        }
    }
    // Only cache an empty response when a news integration actually replied.
    let replied = news.is_some() || additional.is_some();
    eprintln!(
        "Public lookup reference={} government={} science={} local_news={:?} alternate_news={:?} earlier={} space={}",
        a.is_some(),
        b.is_some(),
        c.is_some(),
        news.as_ref().map(Vec::len),
        additional.as_ref().map(Vec::len),
        earlier.len(),
        primary.len()
    );
    let mut found: Vec<_> = primary
        .into_iter()
        .chain([a, b, c].into_iter().flatten())
        .collect();
    // Two provider keywords are insufficient. Compare the whole headline
    // before using any reference extract to promote other headlines.
    let mut seeds = vec![(source.lang.clone(), coverage_terms(&source.title))];
    if let Some(title) = pivot.get(&source.id) {
        seeds.push(("en".into(), coverage_terms(title)));
    }
    found.retain(|report| expansion::related(event, &seeds, report));
    let reports = expansion::balanced_news(
        event,
        source,
        &found,
        news.unwrap_or_default(),
        additional
            .unwrap_or_default()
            .into_iter()
            .chain(earlier)
            .collect(),
    );
    found.extend(reports);
    eprintln!(
        "Public lookup retained={} news_replied={replied}",
        found.len()
    );
    if found.is_empty() && !replied {
        return None;
    }
    let mut cache = CACHE.lock().unwrap();
    cache.retain(|(k, t, rows)| k != &key && t.elapsed() < cache_lifetime(rows.is_empty()));
    if cache.len() >= 128 {
        cache.remove(0);
    }
    cache.push((key, Instant::now(), found.clone()));
    Some(found)
}

#[cfg(test)]
mod context_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_public_headlines_can_supply_terms() {
        let mut event = Event::default();
        for name in ["EL PAÍS", "El Mundo"] {
            event.sources.push(Source {
                lang: "es".into(),
                title: "Private title".into(),
                local_only: true,
                outlet: name.into(),
                ..Default::default()
            });
        }
        assert!(eligible(&event).is_none());
        let lead = Source {
            lang: "en".into(),
            ..Default::default()
        };
        assert!(secondary_variant(&event, &lead, vec![]).1.is_empty());
        event.sources.push(Source {
            title: "Le missioni di NASA e SpaceX".into(),
            lang: "it".into(),
            ..Default::default()
        });
        assert_eq!(
            keywords(&eligible(&event).unwrap().title),
            ["nasa", "spacex"]
        );
        assert_eq!(secondary_variant(&event, &lead, vec![]).0, "it");
        assert!(Provider::Wiki("example.com").request(&[]).is_none());
    }
    #[test]
    fn references_require_matching_terms_and_fixed_destinations() {
        let words = keywords("Solar energy");
        let p = Provider::Government;
        let mut row =
            json!({"title":"Solar energy","link":"//elsewhere.example","description":"Example"});
        assert!(p.result(&row, &words).is_none());
        row["link"] = json!("/energy");
        assert_eq!(
            p.result(&row, &words).unwrap().url,
            "https://www.gov.uk/energy"
        );
        row["title"] = json!("Solar eclipse");
        assert!(p.result(&row, &words).is_none());
        let wiki = Provider::Wiki("en")
            .result(
                &json!({"pageid":42,"title":"Solar energy","extract":"<b>Solar</b> energy"}),
                &words,
            )
            .unwrap();
        assert_eq!(wiki.text, "Solar energy");
        assert!(!wiki.primary);
        assert!(
            Provider::Science
                .result(
                    &json!({"source":"MED","title":"Solar energy","id":"123"}),
                    &words
                )
                .is_some()
        );
    }
    #[tokio::test]
    #[ignore = "explicit network check with synthetic public keywords"]
    async fn public_search_providers() {
        let words = keywords("Solar energy");
        for provider in [
            Provider::Wiki("en"),
            Provider::Government,
            Provider::Science,
        ] {
            let item = provider.lookup(&words).await.expect("public search match");
            println!("{} {}", item.outlet, item.url);
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Query {
    lang: String,
    #[serde(default)]
    terms: String,
    event: Option<String>,
    #[serde(default)]
    language: String,
}

struct ResultSet {
    reader: String,
    created: Instant,
    event: Event,
}
static RESULTS: Mutex<Vec<ResultSet>> = Mutex::new(Vec::new());
fn reader_key(owner: &str, lang: &str) -> String {
    live::digest(format!("{owner}:{lang}"))
}

pub(super) fn resolve(owner: &str, lang: &str, id: &str) -> Option<Event> {
    let key = reader_key(owner, lang);
    RESULTS
        .lock()
        .unwrap()
        .iter()
        .find(|r| {
            r.reader == key && r.event.id == id && r.created.elapsed() < Duration::from_secs(1800)
        })
        .map(|r| r.event.clone())
}

fn news_url(lang: &str, words: &[String]) -> Option<Url> {
    let region = match lang {
        "en" => "US",
        "es" => "ES",
        "it" => "IT",
        "de" => "DE",
        "fr" => "FR",
        _ => return None,
    };
    let mut url = Url::parse("https://news.google.com/rss/search").ok()?;
    url.query_pairs_mut()
        .append_pair("q", &words.join(" "))
        .append_pair("hl", if lang == "en" { "en-US" } else { lang })
        .append_pair("gl", region)
        .append_pair("ceid", &format!("{region}:{lang}"));
    Some(url)
}

// Keep the first news lead. Promote later angles only when a public
// reference extract also contains those terms. A sensational new word
// in a title alone earns no boost. Manual searches retain provider order.
fn select_news(seed: &Source, references: &[Source], mut hits: Vec<Source>) -> Vec<Source> {
    let seeds = [(seed.lang.clone(), coverage_terms(&seed.title))];
    let mut context: TitleTerms = references
        .iter()
        .flat_map(|r| coverage_terms(&r.text))
        .collect();
    context.retain(|term| !seeds[0].1.contains(term));
    let mut selected = Vec::new();
    while selected.len() < 6 && !hits.is_empty() {
        let mut best = 0;
        let mut score = 0;
        if !selected.is_empty() && !context.is_empty() {
            for (i, hit) in hits.iter().enumerate() {
                let terms = coverage_terms(&hit.title);
                let fresh = terms.intersection(&context).count();
                if fresh < 2 {
                    continue;
                }
                // Prefer a focused match over a long headline with one
                // grounded phrase and many uncorroborated additions.
                let added = terms.difference(&seeds[0].1).count();
                if fresh * 2 >= added && fresh > score && relevance(&seeds, hit).is_some() {
                    best = i;
                    score = fresh;
                }
            }
        }
        let hit = hits.remove(best);
        let terms = coverage_terms(&hit.title);
        context.retain(|t| !terms.contains(t));
        hits.retain(|other| !other.outlet.eq_ignore_ascii_case(&hit.outlet));
        selected.push(hit);
    }
    selected
}

fn news(bytes: &[u8], lang: &str, words: &[String], date: Option<&str>) -> Option<Vec<Source>> {
    let feed = feed_rs::parser::parse(bytes).ok()?;
    let mut seen = std::collections::HashSet::new();
    Some(
        feed.entries
            .into_iter()
            .filter_map(|entry| {
                let raw = entry.title?.content;
                let (title, outlet) = raw.rsplit_once(" - ")?;
                let title = live::visible(title, 300);
                let outlet = live::visible(outlet, 80);
                let url = Url::parse(&entry.links.first()?.href).ok()?;
                let slug = url
                    .as_str()
                    .strip_prefix("https://news.google.com/rss/articles/")?
                    .split('?')
                    .next()?;
                let published = entry
                    .published
                    .as_ref()
                    .and_then(live::feed_time)
                    .map(|d| d.date_naive().to_string())
                    .unwrap_or_default();
                let lower = title.to_lowercase();
                if slug.is_empty()
                    || !slug
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
                    || url.as_str().len() > 2048
                    || title.chars().count() < 8
                    || outlet.is_empty()
                    || [
                        "bluesky",
                        "facebook",
                        "instagram",
                        "x.com",
                        "twitter",
                        "reddit",
                        "youtube",
                        "tiktok",
                    ]
                    .contains(&outlet.to_lowercase().as_str())
                    || !expansion::matches_query(words, &lower, date.is_some())
                    || date.is_some_and(|day| !near_event(day, &published))
                    || !seen.insert(lower)
                {
                    return None;
                }
                Some(Source {
                    id: format!("web-{}", live::digest(format!("{url} {title}"))),
                    lang: lang.into(),
                    title,
                    origin: outlet.clone(),
                    outlet,
                    url: url.into(),
                    date: published,
                    ..Default::default()
                })
            })
            .take(if date.is_some() { 48 } else { 6 })
            .collect(),
    )
}

#[derive(serde::Serialize)]
pub(super) struct Lookup {
    #[serde(flatten)]
    event: Event,
    source_reading: Vec<crate::translation::ReadingItem>,
    pub insufficient: bool,
}

pub(super) async fn lookup(
    axum::extract::State(app): axum::extract::State<crate::App>,
    axum::Extension(crate::Reader(owner)): axum::Extension<crate::Reader>,
    axum::Json(q): axum::Json<Query>,
) -> crate::Result<axum::Json<Option<Lookup>>> {
    use crate::Error;
    if !app.db.live || !crate::LANGUAGES.contains(&q.lang.as_str()) || q.terms.chars().count() > 100
    {
        return Err(Error("invalid"));
    }
    let sources = if let Some(id) = q.event.as_deref() {
        if !q.terms.is_empty() {
            return Err(Error("invalid"));
        }
        let events = app.db.for_reader(&owner, &q.lang).await?;
        let Some(event) = events.iter().find(|e| e.id == id) else {
            return Ok(axum::Json(None));
        };
        if eligible(event).is_some() {
            checked_search(event, &events)
                .await
                .ok_or(Error("unavailable"))?
        } else {
            // A restricted title may only participate in local matching.
            let mut seeds = headlines_for_matching(event);
            let translated = crate::translation::matching_titles(event, &q.lang).await;
            seeds.extend(
                translated
                    .iter()
                    .map(|title| (q.lang.clone(), coverage_terms(title))),
            );
            related_public(event, &events, &seeds).await
        }
    } else {
        let lang = if crate::LANGUAGES.contains(&q.language.as_str()) {
            &q.language
        } else {
            &q.lang
        };
        let words: Vec<_> = q
            .terms
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .take(6)
            .collect();
        if words.is_empty() {
            return Err(Error("invalid"));
        }
        let _permit = search_slot(&LIMIT, SEARCH_WAIT)
            .await
            .ok_or(Error("busy"))?;
        let (articles, wiki) = tokio::join!(
            headlines(lang, &words, None),
            Provider::Wiki(lang).lookup(&words)
        );

        if articles.is_none() && wiki.is_none() {
            return Err(Error("unavailable"));
        }
        let mut sources = articles.unwrap_or_default();
        sources.extend(wiki);
        sources
    };
    let Some(first) = sources.first() else {
        return Ok(axum::Json(None));
    };
    let reader = reader_key(&owner, &q.lang);
    let mut event = Event {
        id: format!(
            "research-{}",
            live::digest(serde_json::to_vec(&(&reader, &sources)).unwrap())
        ),
        version: crate::types::evidence_version(&sources),
        date: first.date.clone(),
        country: "WORLD".into(),
        topic: "Web".into(),
        title: first.title.clone(),
        sources,
        ..Default::default()
    };
    // Return a readable extract in the edition language. Keep the original
    // reports in the evidence store for later, explicitly requested answers.
    let evidence = event.clone();
    let can_search = app.db.live
        && app.managed.is_some()
        && crate::native::topic(&evidence).is_some()
        && crate::answers::preflight(&evidence, &[]).is_ok();
    let insufficient = !can_search && crate::answers::insufficient(&evidence, &[]);
    let (source_reading, ()) = tokio::join!(
        crate::translation::source_reading(evidence.sources.iter(), &q.lang),
        async {
            if q.event.is_some() {
                crate::translation::present(std::slice::from_mut(&mut event), &q.lang).await;
            }
        }
    );
    let mut results = RESULTS.lock().unwrap();
    results.retain(|r| r.event.id != event.id && r.created.elapsed() < Duration::from_secs(1800));
    if results.len() >= 128 {
        results.remove(0);
    }
    results.push(ResultSet {
        reader,
        created: Instant::now(),
        event: evidence,
    });
    Ok(axum::Json(Some(Lookup {
        insufficient,
        event,
        source_reading,
    })))
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires public news search"]
    async fn live_discovery() {
        for (lang, one, two) in [
            ("en", "solar", "energy"),
            ("it", "energia", "solare"),
            ("es", "energía", "solar"),
            ("fr", "énergie", "solaire"),
            ("de", "erneuerbare", "energien"),
        ] {
            let words = [one.into(), two.into()];
            let bytes = tokio::time::timeout(
                Duration::from_secs(8),
                download(news_url(lang, &words).unwrap()),
            )
            .await
            .unwrap()
            .unwrap();
            let sources = news(&bytes, lang, &words, None).unwrap();
            assert!(!sources.is_empty(), "{lang}");
            crate::answers::preflight(
                &Event {
                    sources,
                    ..Default::default()
                },
                &[],
            )
            .unwrap();
        }
    }
    #[test]
    fn search_uses_canonical_locales_without_redirects() {
        for lang in crate::LANGUAGES {
            let url = news_url(lang, &["solar".into()]).unwrap();
            let hl = url.query_pairs().find(|(k, _)| k == "hl").unwrap().1;
            assert_eq!(hl, if lang == "en" { "en-US" } else { lang });
        }
    }

    #[test]
    fn temporary_sources_are_reader_and_language_scoped() {
        let id = "research-scope";
        RESULTS.lock().unwrap().push(ResultSet {
            reader: reader_key("owner", "it"),
            created: Instant::now(),
            event: Event {
                id: id.into(),
                ..Default::default()
            },
        });
        assert!(resolve("owner", "it", id).is_some());
        assert!(resolve("other", "it", id).is_none());
        assert!(resolve("owner", "es", id).is_none());
        RESULTS.lock().unwrap().retain(|r| r.event.id != id);
    }

    #[test]
    fn recurring_headlines_require_a_nearby_date() {
        assert!(!near_event("2026-12-25", "2025-12-25"));
        assert!(!near_event("2026-12-25", ""));
        assert!(near_event("2026-12-25", "2026-12-24"));
    }

    #[tokio::test]
    #[ignore = "requires live public search providers"]
    async fn live_italian_story() {
        let event = Event {
            date: chrono::Utc::now().date_naive().to_string(),
            sources: vec![Source {
                lang: "it".into(),
                title: "La benedizione Urbi et Orbi del Papa".into(),
                outlet: "RaiNews".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let found = search(&event, &[]).await;
        for r in &found {
            println!("{} {} excerpt={}", r.outlet, r.date, r.text.len())
        }
        assert!(
            found
                .iter()
                .any(|r| r.url.starts_with("https://news.google.com/"))
        );
        assert!(found.iter().any(|r| !r.text.is_empty()));
    }

    #[test]
    fn restricted_seed_can_only_select_public_candidates() {
        let seed = Source {
            id: "s".into(),
            title: "EarthCARE satellite observes aerosol clouds".into(),
            lang: "en".into(),
            local_only: true,
            ..Default::default()
        };
        let event = Event {
            id: "local".into(),
            sources: vec![seed.clone()],
            ..Default::default()
        };
        let public = Source {
            id: "p".into(),
            title: "EarthCARE satellite measures aerosol clouds".into(),
            url: "https://example.org/report".into(),
            outlet: "ESA".into(),
            local_only: false,
            ..seed
        };
        let other = Event {
            id: "public".into(),
            sources: vec![
                Source {
                    social: true,
                    ..public.clone()
                },
                Source {
                    local_only: true,
                    ..public.clone()
                },
                public.clone(),
            ],
            ..Default::default()
        };
        let matches = public_matches(&event, &[other], &headlines_for_matching(&event));
        assert_eq!(matches.len(), 1);
        assert!(eligible(&event).is_none());
        let lead = Source {
            lang: "en".into(),
            ..Default::default()
        };
        assert!(secondary_variant(&event, &lead, vec![]).1.is_empty());
        assert!(!matches[0].local_only() && !matches[0].social);
        assert_eq!(distinct(&event, vec![public.clone(), public]).len(), 1);
    }

    #[test]
    fn restricted_research_uses_each_headline_across_languages_without_leaking_previews() {
        let report = |lang: &str, title: &str| Source {
            title: title.into(),
            lang: lang.into(),
            date: "2026-12-24".into(),
            url: format!("https://example.org/{lang}"),
            outlet: lang.into(),
            id: lang.into(),
            ..Default::default()
        };
        let seed = Event {
            id: "seed".into(),
            date: "2026-12-24".into(),
            sources: vec![
                Source {
                    local_only: true,
                    private_preview: "Lunar satellite launch".into(),
                    ..report("fr", "Une loi sur les exportations")
                },
                Source {
                    local_only: true,
                    ..report(
                        "de",
                        "Trump will Gesetz zu KI-Chips unterzeichnen – China droht mit Gegenmaßnahmen",
                    )
                },
            ],
            ..Default::default()
        };
        let related = report(
            "it",
            "Chip e prodotti alimentari, le mosse di Trump preoccupano Cina e Ue",
        );
        let edition = [Event {
            id: "other".into(),
            sources: vec![
                report("en", "Trump and China hold a meeting"),
                report("en", "Lunar satellite launch"),
                Source {
                    date: "2025-12-24".into(),
                    ..report("en", "Trump China chips")
                },
                Source {
                    social: true,
                    ..report("en", "China chips Trump")
                },
                Source {
                    local_only: true,
                    ..report("es", "Trump China chips")
                },
                related.clone(),
            ],
            ..Default::default()
        }];
        let found = public_matches(&seed, &edition, &headlines_for_matching(&seed));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, related.title);
        assert!(eligible(&seed).is_none());
        assert_eq!(keywords(&found[0].title), vec!["trump", "cina"]);
    }

    #[test]
    fn coverage_requires_the_topic_beyond_a_pair_of_names() {
        let relevant = |title: &str, candidate: &str| {
            let seeds = vec![("de".into(), coverage_terms(title))];
            relevance(
                &seeds,
                &Source {
                    lang: "it".into(),
                    title: candidate.into(),
                    ..Default::default()
                },
            )
            .is_some()
        };
        let chips = "Trump will Gesetz zu KI-Chips unterzeichnen – China droht mit Gegenmaßnahmen";
        assert!(relevant(
            chips,
            "Trump firmerà la legge che limita l’export di chip alla Cina"
        ));
        assert!(!relevant(chips, "Trump, China and the pandemic"));
        assert!(!relevant(
            chips,
            "Alta tensione su Cuba, Cina e Russia ammoniscono Trump"
        ));
        let finland = "Finnland hat mit sehr hoher Wahrscheinlichkeit russischen Marschflugkörper abgeschossen";
        assert!(relevant(
            finland,
            "Missile abbattuto in Finlandia, Helsinki convoca l'ambasciatore russo"
        ));
        assert!(!relevant(
            finland,
            "La Finlandia e la Russia discutono il confine"
        ));
    }

    #[test]
    fn news_requires_topic_and_safe_links() {
        let words = ["solar".into(), "energy".into()];
        let rss = |link: &str, title: &str| {
            format!(
                r#"<rss version="2.0"><channel><title>Results</title><item><title>{title}</title><link>{link}</link></item></channel></rss>"#
            )
        };
        let link = "https://news.google.com/rss/articles/ABC_123?oc=5";
        for (url, title, count) in [
            (link, "Solar energy - Example", 1),
            ("https://example.org", "Solar energy - Example", 0),
            (link, "Solar eclipse - Example", 0),
            (link, "Solar energy - EL PAÍS", 1),
        ] {
            assert_eq!(
                news(rss(url, title).as_bytes(), "en", &words, None)
                    .unwrap()
                    .len(),
                count
            );
        }
        assert!(news_url("evil", &words).is_none());
    }
}
