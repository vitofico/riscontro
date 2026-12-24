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

pub mod review;
mod validators;

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    #[serde(default)]
    kind: String,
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

// Publishers often prefix wire credits with punctuation, e.g. "(EFE)".
fn agency(title: &str, text: &str) -> Option<&'static str> {
    let lower = format!("{title} {text}").to_lowercase();
    let words = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    if words.windows(2).any(|p| p == ["associated", "press"]) {
        return Some("Associated Press");
    }
    ["Reuters", "AFP", "EFE", "ANSA"]
        .into_iter()
        .find(|name| words.contains(&name.to_lowercase().as_str()))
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
                let origin =
                    agency(&title, &text).map_or_else(|| feed.outlet.clone(), str::to_owned);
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
                    primary: feed.kind == "primary",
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
                    primary: false,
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
async fn download(feed: &Feed, db: Option<&tokio_postgres::Client>) -> Option<Vec<Source>> {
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
    let prior = validators::read(db, feed).await;
    let mut request = client.get(u);
    if let Some(snapshot) = &prior {
        request = snapshot.conditional(request);
    }
    let mut r = request.send().await.ok()?;
    if r.status() == reqwest::StatusCode::NOT_MODIFIED {
        let rows = prior?.revalidated(r.headers());
        if rows.is_none() || !validators::storable(r.headers()) {
            validators::save(db, feed, r.headers(), &[]).await;
        }
        return rows;
    }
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
        let rows = reports(feed, &bytes);
        validators::save(db, feed, r.headers(), rows.as_deref().unwrap_or_default()).await;
        rows
    }
}

pub async fn fetch(db: Option<&tokio_postgres::Client>) -> Result<Vec<Source>, String> {
    let raw = crate::catalogue::feeds().map_err(|_| "invalid catalogue")?;
    let feeds: Vec<Feed> = serde_json::from_value(raw).map_err(|_| "invalid catalogue")?;
    if let Some(db) = db {
        validators::prune(db, &feeds).await;
    }
    let batches = stream::iter(feeds)
        .map(|feed| async move {
            let rows = tokio::time::timeout(Duration::from_secs(10), download(&feed, db))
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
        "rome" => "roma",
        "bruselas" | "brussels" => "bruxelles",
        "milan" => "milano",
        "cataluna" | "catalonia" => "catalunya",
        "andalusia" => "andalucia",
        "italia" | "italiano" | "italiana" | "italian" => "italy",
        "espana" | "espanol" | "espanola" | "spagna" | "spagnolo" | "spanish" => "spain",
        "francia" | "francese" | "french" => "france",
        "germania" | "alemania" | "german" => "germany",
        "ucrania" | "ucraina" | "ucraniano" | "ucraino" | "ucraniana" | "ukrainian" => "ukraine",
        "rusia" | "ruso" | "rusa" | "russo" | "russa" | "russian" => "russia",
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
        "imposte" | "tasse" | "impuestos" | "taxes" | "tax" => "tax",
        "pensiones" | "pensioni" | "pension" => "pensions",
        "inflazione" | "inflacion" => "inflation",
        "occupazione" | "empleo" | "jobs" => "employment",
        "lavoro" | "trabajo" | "labour" => "labor",
        "riforma" | "reforma" => "reform",
        "ospedali" | "hospitales" | "ospedale" | "hospitals" => "hospital",
        "scuola" | "scuole" | "escuelas" | "escuela" | "schools" => "school",
        "huelga" | "sciopero" => "walkout",
        "ambiente" | "medioambiente" => "environment",
        "aiuti" | "ayudas" | "aid" => "aid",
        "sanzioni" | "sanciones" => "sanctions",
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
        other if other.len() < 4 && !other.chars().all(|c| c.is_ascii_digit()) => "",
        other => other,
    }
}
type Terms = BTreeSet<String>;
pub(crate) fn terms(s: &str) -> Terms {
    s.to_lowercase()
        .replace(['à', 'á'], "a")
        .replace(['è', 'é'], "e")
        .replace(['ì', 'í'], "i")
        .replace(['ò', 'ó'], "o")
        .replace(['ù', 'ú'], "u")
        .replace('ñ', "n")
        .replace("cessate il fuoco", "ceasefire")
        .replace("alto el fuego", "ceasefire")
        .replace("cease-fire", "ceasefire")
        .replace("no confidence", "noconfidence")
        .replace("no-confidence", "noconfidence")
        .replace("stati uniti", "america")
        .replace("estados unidos", "america")
        .replace("united states", "america")
        .replace("ee. uu.", "america")
        .split(|c: char| !c.is_alphanumeric())
        .map(alias)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}
mod continuity;
mod matching;
pub use continuity::retain_ids;
type Vectors = std::collections::HashMap<String, Vec<f32>>;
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
fn label<'a>(lang: &str, options: [&'a str; 3]) -> &'a str {
    options[match lang {
        "it" => 0,
        "es" => 1,
        _ => 2,
    }]
}
type Topics = [&'static str; 3];
fn classify(t: &Terms) -> (String, Topics) {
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
    let topic = if has("climate floods earthquake environment green") {
        ["Ambiente", "Medio ambiente", "Environment"]
    } else if has("budget tariffs energy economy pensions inflation tax employment prices trade") {
        ["Economia", "Economía", "Economy"]
    } else if has("war peace ceasefire attack gaza ukraine israel sanctions") {
        ["Esteri", "Internacional", "World"]
    } else if has(
        "congress president government election parliament senate vote court law meloni sanchez trump referendum coalition motion resignation resigns",
    ) {
        ["Politica", "Política", "Politics"]
    } else {
        ["Attualità", "Actualidad", "News"]
    };
    (country.into(), topic)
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
#[cfg(test)]
fn events_with_vectors(lang: &str, sources: &[Source], vectors: &Vectors) -> Vec<Event> {
    cluster(sources, vectors, &[]).edition(lang)
}

/// Match all evidence and build the timeline just once per edition. Localizing
/// a view only changes the lead, topic label and order of equally fresh cards.
pub struct Catalogue {
    cards: Vec<Event>,
    topics: Vec<Topics>,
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
        let mut days = std::collections::BTreeMap::<&str, Vec<&Source>>::new();
        let mut seen = HashSet::new();
        for row in sources {
            if !row.social && seen.insert(&row.id) {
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
        connect(groups, vectors, previous)
    }
}

#[cfg(test)]
fn cluster(sources: &[Source], vectors: &Vectors, previous: &[Event]) -> Catalogue {
    DayCache::default().build(sources, vectors, previous)
}

fn partition(articles: Vec<&Source>, vectors: &Vectors) -> Partition {
    let mut groups: Vec<(Vec<Terms>, Vec<Source>)> = vec![];
    let mut index = Index::default();
    for s in articles {
        let tokens = terms(&s.title);
        let target = index
            .candidates(&tokens, if vectors.contains_key(&s.id) { 2 } else { 3 })
            .into_iter()
            .filter_map(|i| {
                let (headlines, group) = &groups[i];
                if group[0].date != s.date || group.len() >= 8 {
                    return None;
                }
                // Compare against every member. A broad headline must not bridge
                // two incompatible locations or institutions.
                let mut least = usize::MAX;
                for (other, item) in headlines.iter().zip(group) {
                    let score = matching::rank(
                        other,
                        &tokens,
                        similarity(vectors, &s.id, &item.id),
                        matching::Mode::Cluster,
                    )?;
                    least = least.min(score);
                }
                Some((least, std::cmp::Reverse(i)))
            })
            .max()
            .map(|(_, std::cmp::Reverse(i))| i);
        if let Some(i) = target {
            let (headlines, group) = &mut groups[i];
            headlines.push(tokens);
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
            groups.push((vec![tokens], vec![s.clone()]));
        }
    }
    groups
        .into_iter()
        .map(|(headlines, group)| (headlines.into_iter().flatten().collect(), group))
        .collect()
}

fn connect(
    groups: impl Iterator<Item = (Terms, Vec<Source>)>,
    vectors: &Vectors,
    previous: &[Event],
) -> Catalogue {
    let mut cards = Vec::<Event>::new();
    let mut topics = Vec::new();
    let mut timeline_index = Index::default();
    let mut known: Vec<(Terms, String)> = Vec::new();
    for (tokens, group) in groups {
        let id = format!("live-{}", group[0].id);
        let (mut country, mut topic) = classify(&tokens);
        if let Some(hint) = group.iter().find(|s| !s.country_hint.is_empty()) {
            country.clone_from(&hint.country_hint);
            if matches!(hint.outlet.as_str(), "RaiNews" | "DIRE") || hint.url.contains("/politica/")
            {
                topic = ["Politica", "Política", "Politics"];
            }
        }
        let raw = serde_json::to_vec(&group).expect("source data is serializable");
        let version = i32::from_be_bytes(Sha256::digest(raw)[..4].try_into().unwrap()) & i32::MAX;
        // Match before choosing a localized headline. Switching language
        // must never change which earlier stories appear in the timeline.
        let mut candidates = Vec::new();
        for i in timeline_index.candidates(&tokens, 2) {
            let prior = &cards[i];
            if prior.date >= group[0].date || prior.timeline.len() >= 6 {
                continue;
            }
            let (prior_terms, primary) = &known[i];
            if let Some(rank) = matching::rank(
                &tokens,
                prior_terms,
                similarity(vectors, &group[0].id, primary),
                matching::Mode::Timeline,
            ) {
                candidates.push((rank, i));
            }
        }
        candidates.sort_unstable_by(|a, b| b.cmp(a));
        candidates.truncate(3);
        candidates.sort_unstable_by_key(|&(_, i)| i);
        let mut timeline = vec![];
        for (_, i) in candidates {
            timeline.push(cards[i].id.clone());
            cards[i].timeline.push(id.clone());
        }
        timeline_index.insert(&tokens, cards.len());
        known.push((tokens, group[0].id.clone()));
        topics.push(topic);
        cards.push(Event {
            id,
            version,
            date: group[0].date.clone(),
            country,
            topic: String::new(),
            title: String::new(),
            summary: String::new(),
            sources: group,
            timeline,
            claims: vec![],
        });
    }
    retain_ids(&mut cards, previous);
    Catalogue { cards, topics }
}

impl Catalogue {
    pub fn edition(&self, lang: &str) -> Vec<Event> {
        let mut cards = self.cards.clone();
        for (card, topics) in cards.iter_mut().zip(&self.topics) {
            card.sources.sort_by_key(|s| s.lang != lang);
            card.topic = label(lang, *topics).into();
            card.title.clone_from(&card.sources[0].title);
            card.summary.clone_from(&card.sources[0].text);
        }
        cards.sort_by_cached_key(|e| {
            std::cmp::Reverse((
                e.date.clone(),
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
        }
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
        for lang in ["it", "es", "en"] {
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
        for (lang, topic) in [("it", "Politica"), ("es", "Política"), ("en", "Politics")] {
            let view = graph.edition(lang);
            let vote = view.iter().find(|e| e.id == "live-b").unwrap();
            assert_eq!(vote.timeline, ["live-a"]);
            assert_eq!(vote.sources[0].lang, lang);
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
        for language in ["it", "es", "en"] {
            let cards = events(language, &sources);
            assert_eq!(cards.len(), 2);
            assert!(
                cards
                    .iter()
                    .all(|card| card.sources.len() == 3 && card.sources[0].lang == language)
            );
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
        for lang in ["en", "it", "es"] {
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
        for lang in ["it", "es", "en"] {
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
        for lang in ["it", "es", "en"] {
            previous.reverse();
            let mut next = events(lang, &articles);
            retain_ids(&mut next, &previous);
            assert_eq!(next.len(), 1);
            assert_eq!(next[0].id, "live-c");
        }
    }

    #[test]
    fn wire_credits_are_word_bounded() {
        assert_eq!(agency("(EFE) Madrid", ""), Some("EFE"));
        assert_eq!(
            agency("Report", "Associated Press:"),
            Some("Associated Press")
        );
        assert_eq!(agency("Referendum", "Preferences"), None);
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
        let rows = fetch(None).await.unwrap();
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
