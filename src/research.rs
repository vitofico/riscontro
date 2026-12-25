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
    event.sources.iter().find(|s| {
        !s.social
            && !s.local_only()
            && crate::LANGUAGES.contains(&s.lang.as_str())
            && !s.title.trim().is_empty()
    })
}

pub(super) fn keywords(title: &str) -> Vec<String> {
    let mut ranked = Vec::new();
    for (i, w) in title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .enumerate()
    {
        let n = w.chars().count();
        let lower = w.to_lowercase();
        if !(3..=32).contains(&n) || w.chars().all(char::is_numeric) ||
            " con per una dal del della delle degli alla sulle come che nel sono oggi dopo nuova nuovo dei tra gli sul dalla più the new from says for with and after why how over this that las los del por para que una con les des sur dans pour une est aux der den das die und mit von für ".split_whitespace().any(|s|s==lower) { continue }
        let proper =
            w.starts_with(char::is_uppercase) && (i > 0 || w.chars().all(char::is_uppercase));
        ranked.push((!proper, i, lower));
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
async fn download(url: Url) -> Option<Vec<u8>> {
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

impl Provider<'_> {
    fn request(self, words: &[String]) -> Option<Url> {
        let query = words.join(" ");
        let mut url=match self {
            Self::Wiki(lang) if crate::LANGUAGES.contains(&lang) => Url::parse(&format!("https://{lang}.wikipedia.org/w/api.php?action=query&generator=search&gsrlimit=4&prop=extracts&exintro=1&explaintext=1&exchars=650&format=json&formatversion=2")).ok()?,
            Self::Wiki(_)=>return None,
            Self::Government=>Url::parse("https://www.gov.uk/api/search.json?fields=title,link,description,public_timestamp&count=4").ok()?,
            Self::Science=>Url::parse("https://www.ebi.ac.uk/europepmc/webservices/rest/search?format=json&pageSize=4").ok()?,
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
                    "https://{lang}.wikipedia.org/?curid={}",
                    row["pageid"].as_u64()?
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
        let text = live::visible(text, 680);
        let hay = format!("{title} {text}").to_lowercase();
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

pub async fn search(event: &Event) -> Vec<Source> {
    let Some(source) = eligible(event) else {
        return vec![];
    };
    let key = live::digest(format!("{}:{}", source.lang, source.title));
    if let Some((_, _, results)) = CACHE
        .lock()
        .unwrap()
        .iter()
        .find(|(k, at, _)| k == &key && at.elapsed() < Duration::from_secs(1800))
    {
        return results.clone();
    }
    let Ok(_permit) = LIMIT.try_acquire() else {
        return vec![];
    };
    let words = keywords(&source.title);
    let pivot = crate::translation::HeadlineCache::default()
        .update(std::slice::from_ref(source))
        .await;
    let english = if source.lang == "en" {
        words.clone()
    } else {
        pivot
            .get(&source.id)
            .map(|s| keywords(s))
            .unwrap_or_default()
    };
    let (a, b, c) = tokio::join!(
        Provider::Wiki(&source.lang).lookup(&words),
        Provider::Government.lookup(&english),
        Provider::Science.lookup(&english)
    );
    let found: Vec<_> = [a, b, c].into_iter().flatten().collect();
    let mut cache = CACHE.lock().unwrap();
    cache.retain(|(k, t, _)| k != &key && t.elapsed() < Duration::from_secs(1800));
    if cache.len() >= 128 {
        cache.remove(0);
    }
    cache.push((key, Instant::now(), found.clone()));
    found
}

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
                outlet: name.into(),
                ..Default::default()
            });
        }
        assert!(eligible(&event).is_none());
        event.sources.push(Source {
            title: "Le missioni di NASA e SpaceX".into(),
            lang: "it".into(),
            ..Default::default()
        });
        assert_eq!(
            keywords(&eligible(&event).unwrap().title),
            ["nasa", "spacex"]
        );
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
    terms: String,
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

fn news(bytes: &[u8], lang: &str, words: &[String]) -> Option<Vec<Source>> {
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
                let lower = title.to_lowercase();
                if slug.is_empty()
                    || !slug
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
                    || url.as_str().len() > 2048
                    || title.chars().count() < 8
                    || outlet.is_empty()
                    || crate::catalogue::personal_outlet(&outlet)
                    || [
                        "el país",
                        "el pais",
                        "el mundo",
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
                    || !words
                        .iter()
                        .all(|w| lower.split(|c: char| !c.is_alphanumeric()).any(|x| x == w))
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
                    date: entry
                        .published
                        .map(|d| d.date_naive().to_string())
                        .unwrap_or_default(),
                    ..Default::default()
                })
            })
            .take(6)
            .collect(),
    )
}

pub(super) async fn lookup(
    axum::extract::State(app): axum::extract::State<crate::App>,
    axum::Extension(crate::Reader(owner)): axum::Extension<crate::Reader>,
    axum::Json(q): axum::Json<Query>,
) -> crate::Result<axum::Json<Option<Event>>> {
    use crate::Error;
    if !app.db.live || !crate::LANGUAGES.contains(&q.lang.as_str()) || q.terms.chars().count() > 100
    {
        return Err(Error("invalid"));
    }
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
    let _permit = LIMIT.try_acquire().map_err(|_| Error("busy"))?;
    let url = news_url(lang, &words).ok_or(Error("invalid"))?;
    let (rss, wiki) = tokio::join!(
        tokio::time::timeout(Duration::from_secs(6), download(url)),
        Provider::Wiki(lang).lookup(&words)
    );
    let articles = rss.ok().flatten().and_then(|b| news(&b, lang, &words));
    if articles.is_none() && wiki.is_none() {
        return Err(Error("unavailable"));
    }
    let mut sources = articles.unwrap_or_default();
    sources.extend(wiki);
    let Some(first) = sources.first() else {
        return Ok(axum::Json(None));
    };
    let reader = reader_key(&owner, &q.lang);
    let event = Event {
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
    let mut results = RESULTS.lock().unwrap();
    results.retain(|r| r.event.id != event.id && r.created.elapsed() < Duration::from_secs(1800));
    if results.len() >= 128 {
        results.remove(0);
    }
    results.push(ResultSet {
        reader,
        created: Instant::now(),
        event: event.clone(),
    });
    Ok(axum::Json(Some(event)))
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
            let sources = news(&bytes, lang, &words).unwrap();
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
            (link, "Solar energy - EL PAÍS", 0),
        ] {
            assert_eq!(
                news(rss(url, title).as_bytes(), "en", &words)
                    .unwrap()
                    .len(),
                count
            );
        }
        assert!(news_url("evil", &words).is_none());
    }
}
