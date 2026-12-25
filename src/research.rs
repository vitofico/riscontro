//! Optional background reading. No free text, URLs, session identifiers or
//! model credentials from the request are forwarded to search providers.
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

fn keywords(title: &str) -> Vec<String> {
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
    serde_json::from_slice(&body).ok()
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
