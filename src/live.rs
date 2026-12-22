//! The only input destinations are the compile-time catalogue. Article links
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    outlet: String,
    lang: String,
    url: String,
    #[serde(default)]
    excerpt: bool,
    #[serde(default)]
    country: String,
    #[serde(default)]
    social: bool,
}
fn digest(data: impl AsRef<[u8]>) -> String {
    Sha256::digest(data)[..12]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn visible(text: &str, max: usize) -> String {
    let html = scraper::Html::parse_fragment(text);
    let joined = html.root_element().text().collect::<Vec<_>>().join(" ");
    let text = joined.split_whitespace().collect::<Vec<_>>().join(" ");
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
    let mut u = Url::parse(href).ok()?;
    if u.scheme() != "https"
        || u.host_str() != Url::parse(&feed.url).ok()?.host_str()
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

fn reports(feed: &Feed, bytes: &[u8]) -> Option<Vec<Source>> {
    let parsed = feed_rs::parser::parse(bytes).ok()?;
    Some(
        parsed
            .entries
            .into_iter()
            .filter_map(|e| {
                let url = e.links.iter().find_map(|l| article(&l.href, feed))?;
                let title = visible(&e.title?.content, 220);
                if title.is_empty() {
                    return None;
                }
                let text = if feed.excerpt {
                    e.summary
                        .map(|s| visible(&s.content, 240))
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                let date = e.published.or(e.updated)?.date_naive().to_string();
                let lower = format!(" {title} {text} ").to_lowercase();
                let origin = ["Reuters", "Associated Press", "AFP", "EFE", "ANSA"]
                    .into_iter()
                    .find(|name| lower.contains(&format!(" {} ", name.to_lowercase())))
                    .unwrap_or(&feed.outlet)
                    .to_string();
                Some(Source {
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
                    id: digest(&url),
                    url,
                    title,
                    text,
                    date,
                    origin,
                    outlet: feed.outlet.clone(),
                    lang: feed.lang.clone(),
                    social: false,
                })
            })
            .take(28)
            .collect(),
    )
}

fn leads(feed: &Feed, bytes: &[u8]) -> Option<Vec<Source>> {
    let body: Value = serde_json::from_slice(bytes).ok()?;
    let handle = feed.outlet.strip_prefix('@')?;
    Some(
        body["feed"]
            .as_array()?
            .iter()
            .filter_map(|entry| {
                let p = &entry["post"];
                if p["author"]["handle"] != handle
                    || entry.get("reason").is_some()
                    || !p["labels"].as_array().is_none_or(Vec::is_empty)
                {
                    return None;
                }
                let key = p["uri"].as_str()?.rsplit_once("/app.bsky.feed.post/")?.1;
                if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return None;
                }
                let url = format!("https://bsky.app/profile/{handle}/post/{key}");
                let date = DateTime::parse_from_rfc3339(p["record"]["createdAt"].as_str()?)
                    .ok()?
                    .with_timezone(&Utc)
                    .date_naive()
                    .to_string();
                let title = visible(p["record"]["text"].as_str()?, 120);
                if title.is_empty() {
                    return None;
                }
                Some(Source {
                    id: digest(&url),
                    url,
                    title,
                    text: String::new(),
                    date,
                    origin: feed.outlet.clone(),
                    outlet: feed.outlet.clone(),
                    lang: feed.lang.clone(),
                    social: true,
                    country_hint: String::new(),
                })
            })
            .take(5)
            .collect(),
    )
}

fn internet(ip: IpAddr) -> bool {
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
async fn download(feed: &Feed) -> Option<Vec<Source>> {
    let u = Url::parse(&feed.url).ok()?;
    let host = u.domain()?;
    if u.scheme() != "https" || u.port().is_some() {
        return None;
    }
    let addresses: Vec<_> = tokio::net::lookup_host((host, 443))
        .await
        .ok()?
        .filter(|addr| internet(addr.ip()))
        .collect();
    if addresses.is_empty() {
        return None;
    }
    let client = Client::builder()
        .no_proxy()
        .resolve_to_addrs(host, &addresses)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .user_agent("Riscontro/0.1 (personal RSS reader)")
        .build()
        .ok()?;
    let mut r = client.get(u).send().await.ok()?;
    const MAX: usize = 2_500_000;
    if r.status() != 200 || r.content_length().is_some_and(|n| n > MAX as u64) {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    if feed.social {
        leads(feed, &bytes)
    } else {
        reports(feed, &bytes)
    }
}

pub async fn fetch() -> Result<Vec<Source>, String> {
    let feeds: Vec<Feed> =
        serde_json::from_str(include_str!("../sources.json")).map_err(|_| "invalid catalogue")?;
    let batches = stream::iter(feeds)
        .map(|feed| async move {
            let rows = tokio::time::timeout(Duration::from_secs(10), download(&feed))
                .await
                .ok()
                .flatten()
                .unwrap_or_default();
            if rows.is_empty() {
                eprintln!("No usable entries: {} ({})", feed.outlet, feed.lang);
            }
            rows
        })
        .buffered(4)
        .collect::<Vec<_>>()
        .await;
    let today = Utc::now().date_naive();
    let mut seen = HashSet::new();
    let sources: Vec<_> = batches
        .into_iter()
        .flatten()
        .filter(|s| {
            s.date
                .parse::<NaiveDate>()
                .is_ok_and(|d| (0..=14).contains(&(today - d).num_days()))
                && seen.insert(s.id.clone())
        })
        .collect();
    if !sources.iter().any(|s| !s.social) {
        return Err("no available feeds".to_owned());
    }
    Ok(sources)
}

// Conservative lexical matching for short, multilingual headlines. Distinct
// procedural stages cannot merge, even with the same actors on the same day.
fn alias(word: &str) -> &str {
    match word {
        "italia" | "italiano" | "italiana" | "italian" => "italy",
        "espana" | "espanol" | "espanola" | "spagna" | "spagnolo" | "spanish" => "spain",
        "francia" | "francese" | "french" => "france",
        "germania" | "alemania" | "german" => "germany",
        "ucrania" | "ucraina" | "ucraniano" | "ukrainian" => "ukraine",
        "rusia" | "russo" | "russa" | "russian" => "russia",
        "israele" | "israeli" => "israel",
        "iraniano" | "irani" => "iran",
        "usa" | "eeuu" | "statunitense" | "american" => "america",
        "mosca" | "moscu" => "moscow",
        "kyiv" => "kiev",
        "ue" | "europa" | "europea" | "europeo" | "european" | "eu" => "europe",
        "corte" | "tribunale" | "tribunal" => "court",
        "presidente" => "president",
        "senato" | "senado" => "senate",
        "parlamento" => "parliament",
        "congreso" | "congresso" => "congress",
        "gobierno" | "governo" => "government",
        "aprueba" | "approva" | "approvato" | "aprobado" | "approved" | "passes" => "approves",
        "propone" | "proposta" | "propuesta" | "proposal" => "proposes",
        "boccia" | "rechaza" | "rejected" => "rejects",
        "elezioni" | "elecciones" | "elections" => "election",
        "voto" | "vota" | "votes" => "vote",
        "alquiler" | "alquileres" | "affitti" | "affitto" | "rents" => "rent",
        "budget" | "manovra" | "bilancio" | "presupuestos" => "budget",
        "guerra" => "war",
        "pace" | "paz" => "peace",
        "muertos" | "morti" | "killed" => "dead",
        "attacco" | "ataque" | "ataques" | "attacks" | "strike" => "attack",
        "terremoto" | "sismo" => "earthquake",
        "inundaciones" | "alluvione" => "floods",
        "clima" => "climate",
        "energia" => "energy",
        "legge" | "ley" | "law" => "law",
        "accordo" | "acuerdo" => "deal",
        "dazi" | "aranceles" => "tariffs",
        "crisi" => "crisis",
        "benzina" | "gasolina" => "petrol",
        "precios" | "prezzi" => "prices",
        "calo" | "bajan" | "down" | "falls" => "fell",
        "novembre" | "noviembre" => "november",
        "dicembre" | "diciembre" => "december",
        "anno" | "ano" => "year",
        "cinese" | "cinesi" | "chino" | "chinese" => "china",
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
        "ministro" | "ministra" => "minister",
        "mandato" | "mandate" => "mandate",
        "commercio" | "comercio" => "trade",
        "case" | "vivienda" => "housing",
        "profughi" | "rifugiati" | "refugiados" => "refugees",
        "giustizia" | "justicia" => "justice",
        "salute" | "salud" => "health",
        "politica" | "politics" => "politics",
        "piano" | "plan" => "plan",
        "della" | "delle" | "dalla" | "dopo" | "nella" | "sulla" | "agli" | "degli" | "dello"
        | "alla" | "come" | "sono" | "anche" | "pero" | "para" | "desde" | "sobre" | "esta"
        | "entre" | "como" | "este" | "with" | "from" | "that" | "they" | "after" | "this"
        | "will" | "what" | "says" | "more" | "over" | "have" | "into" | "their" | "nuevo"
        | "nuovo" => "",
        other if other.len() < 4 && !other.chars().all(|c| c.is_ascii_digit()) => "",
        other => other,
    }
}
type Terms = BTreeSet<String>;
fn terms(s: &str) -> Terms {
    s.to_lowercase()
        .replace(['à', 'á'], "a")
        .replace(['è', 'é'], "e")
        .replace(['ì', 'í'], "i")
        .replace(['ò', 'ó'], "o")
        .replace(['ù', 'ú'], "u")
        .replace('ñ', "n")
        .split(|c: char| !c.is_alphanumeric())
        .map(alias)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}
fn stage(t: &Terms) -> Option<&str> {
    ["approves", "rejects", "proposes", "vote"]
        .into_iter()
        .find(|s| t.contains(*s))
}
fn anchor(a: &Terms, b: &Terms) -> bool {
    a.intersection(b).any(|s| {
        !matches!(
            s.as_str(),
            "dead"
                | "year"
                | "cent"
                | "november"
                | "december"
                | "politics"
                | "plan"
                | "law"
                | "minister"
                | "attack"
                | "president"
                | "government"
                | "war"
                | "vote"
                | "peace"
                | "court"
                | "parliament"
                | "approves"
                | "rejects"
                | "proposes"
        ) && !s.chars().all(|c| c.is_ascii_digit())
    })
}
type Vectors = std::collections::HashMap<String, Vec<f32>>;
fn similarity(vectors: &Vectors, a: &Source, b: &Source) -> f32 {
    let (Some(x), Some(y)) = (vectors.get(&a.id), vectors.get(&b.id)) else {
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
fn matches(a: &Terms, b: &Terms, score: f32) -> bool {
    let overlap = a.intersection(b).count();
    stage(a) == stage(b)
        && anchor(a, b)
        && ((overlap >= 3 && overlap * 2 >= a.len().min(b.len()))
            || (overlap >= 2 && score >= 0.87)
            || score >= 0.94)
}
fn related(a: &Terms, b: &Terms, score: f32) -> bool {
    let overlap = a.intersection(b).count();
    anchor(a, b)
        && overlap >= 2
        && ((overlap >= 3 && overlap * 3 >= a.len().min(b.len())) || score >= 0.82)
}
fn label<'a>(lang: &str, options: [&'a str; 3]) -> &'a str {
    options[match lang {
        "it" => 0,
        "es" => 1,
        _ => 2,
    }]
}
fn classify(t: &Terms, lang: &str) -> (String, String) {
    let has = |words: &str| words.split_whitespace().any(|w| t.contains(w));
    let country = if has(
        "italy meloni roma mattarella salvini manovra schlein tajani quirinale palazzo governo camera rai fdi lega fratelli fiom cgil confindustria milano torino campania sicilia venezia lombardia",
    ) {
        "IT"
    } else if has(
        "spain madrid sanchez barcelona feijoo cataluna psoe podemos ayuso moncloa vox junts sumar sevilla valencia extremadura aragon andalucia galicia canarias catalunya kataluna castilla murcia euskadi",
    ) {
        "ES"
    } else if has("europe bruxelles brussels") {
        "EU"
    } else {
        "WORLD"
    };
    let topic = if has("climate floods earthquake ambiente green") {
        ["Ambiente", "Medio ambiente", "Environment"]
    } else if has("budget tariffs energy economia economy") {
        ["Economia", "Economía", "Economy"]
    } else if has("war peace attack gaza ukraine israel") {
        ["Esteri", "Internacional", "World"]
    } else if has(
        "congress president government election parliament senate vote court law meloni sanchez trump",
    ) {
        ["Politica", "Política", "Politics"]
    } else {
        ["Attualità", "Actualidad", "News"]
    };
    (country.into(), label(lang, topic).into())
}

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
pub fn events_with_vectors(lang: &str, sources: &[Source], vectors: &Vectors) -> Vec<Event> {
    let mut articles: Vec<_> = sources.iter().filter(|s| !s.social).collect();
    articles.sort_by_key(|s| (&s.date, &s.id));
    let mut seen = HashSet::new();
    let mut groups: Vec<(Terms, Vec<Source>)> = vec![];
    let mut index = Index::default();
    for s in articles {
        if !seen.insert(&s.id) {
            continue;
        }
        let tokens = terms(&s.title);
        let target = index
            .candidates(&tokens, if vectors.contains_key(&s.id) { 1 } else { 3 })
            .into_iter()
            .find(|&i| {
                let (t, group) = &groups[i];
                group[0].date == s.date
                    && group.len() < 8
                    && matches(t, &tokens, similarity(vectors, s, &group[0]))
            });
        if let Some(i) = target {
            let group = &mut groups[i].1;
            let mut item = s.clone();
            if let Some(original) = group.iter().find(|old| {
                old.title.eq_ignore_ascii_case(&s.title)
                    || (!old.text.is_empty() && old.text == s.text)
            }) {
                item.origin.clone_from(&original.origin);
            }
            group.push(item);
        } else {
            index.insert(&tokens, groups.len());
            groups.push((tokens, vec![s.clone()]));
        }
    }
    let mut cards = Vec::<Event>::new();
    let mut timeline_index = Index::default();
    let mut known = Vec::new();
    for (tokens, mut group) in groups {
        let id = format!("live-{}", group[0].id);
        let (mut country, mut topic) = classify(&tokens, lang);
        if let Some(hint) = group.iter().find(|s| !s.country_hint.is_empty()) {
            country.clone_from(&hint.country_hint);
            if matches!(hint.outlet.as_str(), "RaiNews" | "DIRE") || hint.url.contains("/politica/")
            {
                topic = label(lang, ["Politica", "Política", "Politics"]).into();
            }
        }
        let raw = serde_json::to_vec(&group).expect("source data is serializable");
        let version = i32::from_be_bytes(Sha256::digest(raw)[..4].try_into().unwrap()) & i32::MAX;
        group.sort_by_key(|s| s.lang != lang);
        let lead = &group[0];
        let mut timeline = vec![];
        for i in timeline_index.candidates(&tokens, 2) {
            let prior = &mut cards[i];
            if prior.date < lead.date
                && prior.timeline.len() < 6
                && related(
                    &tokens,
                    &known[i],
                    similarity(vectors, lead, &prior.sources[0]),
                )
            {
                timeline.push(prior.id.clone());
                prior.timeline.push(id.clone());
                if timeline.len() == 3 {
                    break;
                }
            }
        }
        timeline_index.insert(&tokens, cards.len());
        known.push(tokens);
        timeline.reverse();
        cards.push(Event {
            id,
            version,
            date: lead.date.clone(),
            country,
            topic,
            title: lead.title.clone(),
            summary: lead.text.clone(),
            sources: group,
            timeline,
            claims: vec![],
        });
    }
    cards.sort_by_cached_key(|e| {
        std::cmp::Reverse((
            e.date.clone(),
            e.sources
                .iter()
                .map(|s| &s.origin)
                .collect::<HashSet<_>>()
                .len(),
            e.sources.iter().any(|s| s.lang == lang),
        ))
    });
    cards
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
            country_hint: String::new(),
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
    #[tokio::test]
    #[ignore = "contacts the public feed catalogue"]
    async fn live_probe() {
        let rows = fetch().await.unwrap();
        for lang in ["it", "es", "en"] {
            let count = rows.iter().filter(|s| s.lang == lang && !s.social).count();
            eprintln!("{lang}: {count}");
            assert!(count > 0);
        }
        let cards = events("it", &rows);
        for country in ["IT", "ES", "EU", "WORLD"] {
            eprintln!(
                "{country}: {}",
                cards.iter().filter(|e| e.country == country).count()
            );
        }
        eprintln!(
            "{} multilingual, {} multi-origin",
            cards
                .iter()
                .filter(|e| e.sources.iter().any(|s| s.lang != e.sources[0].lang))
                .count(),
            cards
                .iter()
                .filter(|e| e.sources.iter().any(|s| s.origin != e.sources[0].origin))
                .count()
        );
        eprintln!(
            "{} cards, {} comparisons, {} leads",
            cards.len(),
            cards.iter().filter(|e| e.sources.len() > 1).count(),
            rows.iter().filter(|r| r.social).count()
        );
    }
}
