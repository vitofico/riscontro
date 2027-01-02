//! Assess the lead against inspectable evidence, independently of citation count.
//! A score describes the available support, never a probability or a publisher.
mod acts;
mod completion;
mod context;
mod roles;
pub(crate) use context::enrich;
pub(crate) mod questions;
use crate::types::{Claim, Event, Source};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gap: String,
    /// A visible second headline for comparison only. Never used as proof.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comparison: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub difference: String,
    /// Optional public prose for the visible comparison, never a proof.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comparison_passage: String,
    /// Locate public wording. Only a full match in proofs carries a grade.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<Excerpt>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    pub fact: String,
    pub proofs: Vec<Proof>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    pub checked_at: String,
    pub revision: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Excerpt {
    pub source: String,
    pub passage: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Proof {
    source: String,
    basis: String,
    passage: String,
    translated: bool,
}

fn has(text: &str, options: &str) -> bool {
    let words = format!(
        " {} ",
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    );
    options
        .split('|')
        .any(|p| words.contains(&format!(" {p} ")))
}

fn tentative(s: &str) -> bool {
    has(
        s,
        "prevista|possibili|proposto|proporre|potrebbe|potrebbero|avrebbe|sarebbe|presunto|ipotesi|accusa|accusato|previsto|proposta|forse|possibile|secondo indiscrezioni|might be|may have|may be|may decide|could|might|allegedly|alleged|proposal|proposed|expected|reportedly|claims|accused|podría|habría|supuesto|propuesta|pourrait|aurait|présumé|proposition|könnte|angeblich|vorschlag|soll",
    )
}
fn negative(s: &str) -> bool {
    has(
        s,
        "senza|nessuno|non|nessun|nessuna|smentisce|nega|not|no|never|denies|false|sin|niega|pas|jamais|dément|nicht|kein|keine|bestreitet",
    )
}
fn correction(s: &str) -> bool {
    has(
        s,
        "rettifica|errata corrige|correction|retraction|rectificación|corrección|rectificatif|korrektur|richtigstellung",
    )
}
fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut start = 0;
    text.char_indices().filter_map(move |(i, c)| {
        let end = i + c.len_utf8();
        let boundary = matches!(c, '!' | '?' | '\n')
            || c == '.' && text[end..].starts_with(char::is_whitespace);
        if !boundary && end != text.len() {
            return None;
        }
        let part = text[start..end].trim();
        start = end;
        (!part.is_empty()).then_some(part)
    })
}
fn numbers(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|n| !n.is_empty())
        .collect()
}
// Compare the qualifiers attached to each figure in order. A minimum, a
// maximum and an unqualified count can contain exactly the same digits.
fn quantities(text: &str) -> Vec<(&str, &'static str)> {
    const QUALIFIERS: &[(&str, &str)] = &[
        ("minimum", "at least|almeno|al menos|au moins|mindestens|≥"),
        (
            "maximum",
            "at most|up to|fino a|hasta|jusqu’à|jusqu'à|bis zu|≤",
        ),
        (
            "above",
            "more than|over|oltre|più di|más de|plus de|mehr als|>",
        ),
        (
            "below",
            "less than|fewer than|under|meno di|menos de|moins de|weniger als|<",
        ),
        (
            "estimate",
            "around|about|roughly|approximately|circa|unos|environ|etwa|rund|~",
        ),
    ];
    let mut rest = text;
    let mut result = Vec::new();
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        let prefix = rest[..start].trim_end().to_lowercase();
        let digits = &rest[start..];
        let end = digits
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(digits.len());
        let kind = QUALIFIERS
            .iter()
            .find(|(_, phrases)| {
                phrases.split('|').any(|phrase| {
                    prefix
                        .strip_suffix(phrase)
                        .is_some_and(|s| !s.ends_with(char::is_alphanumeric))
                })
            })
            .map_or("", |(kind, _)| *kind);
        result.push((&digits[..end], kind));
        rest = &digits[end..];
    }
    result
}
fn method(s: &str) -> &'static str {
    if has(
        s,
        "il nostro inviato|la nostra inviata|i nostri giornalisti|our reporter|our correspondent|nuestro corresponsal|notre correspondant|unser korrespondent",
    ) {
        "witness"
    } else if has(
        s,
        "filmato verificato|video verificato|verified footage|verified video|vídeo verificado|vidéo vérifiée|verifiziertes video",
    ) {
        "video"
    } else if has(
        s,
        "immagini satellitari|satellite imagery|imágenes satelitales|images satellites|satellitenbilder",
    ) {
        "imagery"
    } else if has(
        s,
        "documenti consultati|documents reviewed|documentos consultados|documents consultés|eingesehene dokumente",
    ) {
        "records"
    } else {
        "report"
    }
}

fn host(url: &Url) -> &str {
    url.host_str().unwrap_or("").trim_start_matches("www.")
}
const ECB: &str = "bce|ecb|ezb|banca centrale europea|european central bank|banco central europeo|banque centrale européenne|europäische zentralbank|europäischen zentralbank";
const ECB_COUNCIL: &str =
    "consiglio direttivo|governing council|consejo de gobierno|conseil des gouverneurs";
const RATES: &str = "tassi|interest rates|tipo de interés|tipos de interés|taux|leitzins|leitzinsen|leitzinssätze|zinssätze";
const RAISED: &str = "aumentato|aumentare|alzare|alzato|raise|raised|increased|subido|subir|relevé|relever|erhöht|erhöhen|anheben|anzuheben|angehoben";
const LOWERED: &str = "ridotto|ridurre|tagliare|tagliato|lower|lowered|cut|reduced|reducido|reducir|bajado|bajar|abaissé|abaisser|gesenkt|senken";
const UNCHANGED: &str = "invariati|unchanged|sin cambios|inchangés|unverändert";
fn is_act(fact: &str) -> bool {
    ((has(fact, ECB) || has(fact, "fed|fomc|federal reserve"))
        && (has(fact, RATES) || has(fact, "rates|tipos")))
        // Regional governments also have a "Consejo de Gobierno".
        || (has(fact, ECB_COUNCIL) && has(fact, RATES))
        || (has(
            fact,
            "decreto|regolamento|direttiva|regulation|directive|reglamento|verordnung|legge",
        ) && has(
            fact,
            "pubblicato|pubblicata|published|publicado|publié|veröffentlicht",
        ))
}
fn official(url: &Url, fact: &str, passage: &str) -> bool {
    // Allow only the issuing institution and its original act, never commentary
    // on that site, a forecast, allegation or inferred effect.
    let Some((u, _)) = acts::record(url) else {
        return false;
    };
    let path = u.path();
    let actor = match host(url) {
        "ecb.europa.eu" if path.starts_with("/press/pr/date/") && path.contains("/ecb.mp") => {
            &format!("{ECB}|{ECB_COUNCIL}")
        }
        "federalreserve.gov" if path.starts_with("/newsevents/pressreleases/monetary") => {
            "fed|federal reserve|fomc|federal open market committee"
        }
        "eur-lex.europa.eu" if path.starts_with("/eli/") && path.contains("/oj") => {
            "regolamento|regulation|direttiva|directive|reglamento|verordnung"
        }
        "gazzettaufficiale.it" if path.starts_with("/eli/id/") => "decreto|legge|regolamento",
        _ => return false,
    };
    let actions = [
        "deciso|decided|decidió|decidido|décidé|beschlossen",
        LOWERED,
        RAISED,
        UNCHANGED,
        "pubblicato|published|publicado|publié|veröffentlicht",
    ];
    [fact, passage]
        .iter()
        .all(|s| has(s, actor) && !tentative(s) && !negative(s))
        && actions.iter().any(|a| has(fact, a) && has(passage, a))
        && !has(
            fact,
            "effetti|conseguenze|causa|perché|impatto|mercati|caused|impact|because|markets|porque|efectos|effets|weil|auswirkungen",
        )
}
// A rate decision may name the governing body before the bank, and
// place the issuer between the action and the instrument.
fn rate_decision(fact: &str, passage: &str) -> bool {
    has(fact, RATES)
        && has(passage, RATES)
        && [RAISED, LOWERED, UNCHANGED]
            .iter()
            .any(|d| has(fact, d) && has(passage, d))
        && !has(fact, "e|and|y|et|und|per|for|dopo|after|a causa")
        && fact.split_whitespace().count() <= 14
        && [
            "basis points|punti base|puntos básicos|points de base|basispunkte",
            "percent|per cento|por ciento|pour cent|prozent",
        ]
        .iter()
        .all(|unit| has(fact, unit) == has(passage, unit) || numbers(fact).is_empty())
}
fn eligible(s: &Source) -> bool {
    !s.social && s.private_preview.is_empty() && !s.local_only() && !s.context_only
}
fn readable(s: &Source) -> bool {
    eligible(s)
        && !s.text.trim().is_empty()
        && s.text.trim() != s.title.trim()
        && s.text.chars().count() <= 1024
}
fn checked_url(s: &Source) -> Option<Url> {
    let u = Url::parse(&s.url).ok()?;
    (u.scheme() == "https"
        && u.username().is_empty()
        && u.password().is_none()
        && u.port().is_none()
        && u.domain().is_some()
        && u.path() != "/"
        && !matches!(
            host(&u),
            "bsky.app" | "news.google.com" | "x.com" | "facebook.com"
        )
        && !host(&u).ends_with(".wikipedia.org"))
    .then_some(u)
}

fn contemporaries(a: &Source, b: &Source) -> bool {
    let stamp = |s: &Source| {
        let dt = chrono::DateTime::parse_from_rfc3339(&s.published_at).ok()?;
        (dt.to_utc().date_naive().to_string() == s.date).then_some(dt.timestamp())
    };
    a.date == b.date && matches!((stamp(a),stamp(b)),(Some(x),Some(y)) if x.abs_diff(y)<=8*3600)
}
fn key(s: &str) -> BTreeSet<String> {
    let mut keys = crate::live::terms(s);
    keys.retain(|w| !w.chars().all(|c| c.is_numeric()));
    keys
}
// Preserve actor/action order. A set of shared terms alone also matches
// reversed allegations, swapped combatants and incompatible decisions.
fn anchors(s: &str) -> Vec<String> {
    let normalized = s
        .to_lowercase()
        .replace("banca centrale europea", "ecb")
        .replace("european central bank", "ecb")
        .replace("banque centrale européenne", "ecb")
        .replace("banco central europeo", "ecb")
        .replace("stati uniti", "america")
        .replace("united states", "america")
        .replace("cessate il fuoco", "ceasefire")
        .replace("via libera", "approves");
    normalized
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| {
            // Keep the action and all participants, including short names normally
            // discarded by headline retrieval. Do not equate plans with enactments.
            let token = match word {
                "bce" | "ezb" | "ecb" => "ecb",
                "approvato" | "approva" | "approvata" | "approves" | "approved" | "aprueba"
                | "aprobado" | "approuve" | "approuvé" | "genehmigt" => "approved",
                "respinto" | "respinta" | "respinge" | "bocciato" | "rejected" | "rejects"
                | "rechaza" | "rechazado" | "rejeté" | "rejette" | "abgelehnt" => "rejected",
                "aumenta" | "aumentato" | "aumentata" | "aumento" | "rialzo" | "sale"
                | "cresce" | "salito" | "salita" | "raised" | "raises" | "increases"
                | "increased" | "sube" | "subido" | "augmente" | "augmenté" | "steigt"
                | "gestiegen" => "increase",
                "calo" | "scende" | "sceso" | "scesa" | "ridotto" | "ridotta" | "riduce"
                | "taglia" | "tagliato" | "diminuisce" | "riduzione" | "falls" | "fell"
                | "cuts" | "cut" | "reduced" | "lowered" | "baja" | "bajado" | "baisse"
                | "baissé" | "sinkt" | "gesunken" => "decrease",
                "annuncia" | "annunciato" | "annunciata" | "announces" | "announced"
                | "anuncia" | "anunciado" | "annonce" | "annoncé" | "angekündigt" => "announced",
                "firmato" | "firmata" | "firma" | "signed" | "signs" | "firmado" | "signé"
                | "unterzeichnet" => "signed",
                "kiev" | "kyiv" => "kyiv",
                "usa" => "america",
                "fed" | "ue" | "onu" | "afd" | "g7" | "g20" | "ai" | "ia" | "pil" | "gdp"
                | "pib" | "bip" | "gas" | "oro" | "oil" | "rio" | "po" | "uefa" => word,
                "stata" | "sono" | "oggi" | "today" | "heute" | "dopo" | "quale" | "durante"
                | "hanno" | "della" | "alla" | "dalla" | "sulla" | "nello" | "nella" | "degli"
                | "dello" | "delle" | "dalle" | "dell" | "sull" | "nelle" | "dall" | "come"
                | "has" | "been" | "have" | "with" | "pour" | "dans" | "eine" | "einer"
                | "einen" | "nach" | "para" | "este" | "esta" => return None,
                _ => return key(word).into_iter().next(),
            };
            Some(token.to_owned())
        })
        .collect()
}
fn aligned(fact: &[String], passage: &str) -> bool {
    let words = anchors(passage);
    let mut it = words.iter();
    if fact.iter().all(|wanted| it.any(|w| w == wanted)) {
        return true;
    }
    // Place and date clauses may move. Require the same participants on the
    // same side of one explicit action, with every substantive term present.
    let action = |w: &String| {
        matches!(
            w.as_str(),
            "signed" | "announced" | "decrease" | "increase" | "approved" | "rejected"
        )
    };
    if fact.iter().filter(|w| action(w)).count() != 1
        || words.iter().filter(|w| action(w)).count() != 1
    {
        return false;
    }
    let Some(i) = fact.iter().position(action) else {
        return false;
    };
    let Some(j) = words.iter().position(|w| w == &fact[i]) else {
        return false;
    };
    i > 0
        && j > 0
        && fact[..i].iter().all(|w| words[..j].contains(w))
        && fact[i + 1..].iter().all(|w| words[j + 1..].contains(w))
}

fn opposite(fact: &[String], passage: &str) -> bool {
    let mut reversed = fact.to_vec();
    let mut changed = 0;
    for word in &mut reversed {
        let other = match word.as_str() {
            "approved" => "rejected",
            "rejected" => "approved",
            "increase" => "decrease",
            "decrease" => "increase",
            _ => continue,
        };
        *word = other.to_owned();
        changed += 1;
    }
    changed == 1 && aligned(&reversed, passage)
}

fn copied(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    !a.is_empty() && !b.is_empty() && a.intersection(b).count() * 5 >= 4 * a.len().min(b.len())
}
fn classify(fact: &str, rows: &[(&Source, &str)], detail: String) -> Check {
    classify_with(fact, rows, detail, |_| None)
}

fn classify_with(
    fact: &str,
    rows: &[(&Source, &str)],
    detail: String,
    relation: impl Fn(&str) -> Option<roles::Relation>,
) -> Check {
    let mut result = Check {
        reason: String::new(),
        gap: String::new(),
        comparison: String::new(),
        difference: String::new(),
        comparison_passage: String::new(),
        excerpt: None,
        status: "unknown".into(),
        level: None,
        fact: fact.into(),
        proofs: vec![],
        detail,
        revision: 1,
        checked_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    };
    let keys = anchors(fact);
    let required = quantities(fact);
    if keys.len() < 3
        || fact.ends_with('…')
        || tentative(fact)
        || fact.ends_with('?')
        || fact.chars().count() > 360
    {
        return result;
    }
    struct Origin {
        outlet: String,
        domain: String,
        origin: String,
        title: BTreeSet<String>,
        full: BTreeSet<String>,
    }
    let mut seen: Vec<Origin> = vec![];
    let mut disputed = false;
    let mut corrected = false;
    for &(source, text) in rows {
        if !readable(source) {
            continue;
        }
        let Some(url) = checked_url(source) else {
            continue;
        };
        let domain = psl::domain_str(host(&url))
            .unwrap_or(host(&url))
            .to_string();
        let wire = crate::live::agency(&source.title, &source.text);
        let origin = wire.unwrap_or(&source.origin).trim().to_lowercase();
        // Keep different editions and translated versions of one outlet together.
        let outlet = source.outlet.trim().to_lowercase();
        let title = key(&source.title);
        let full = key(text);
        for passage in sentences(text) {
            if tentative(passage)
                || (negative(&source.text) != negative(text))
                || passage.ends_with('?')
                || passage.ends_with('…') && !passage.contains(fact)
            {
                continue;
            }
            let (agrees, contradicts) = match relation(passage) {
                Some(roles::Relation::Support) => (true, opposite(&keys, passage)),
                Some(roles::Relation::Oppose) => (false, true),
                Some(roles::Relation::Mismatch) => continue,
                None => (aligned(&keys, passage), opposite(&keys, passage)),
            };
            if agrees && contradicts {
                continue;
            }
            if !agrees
                && !contradicts
                && !(source.format == "official-record"
                    && rate_decision(fact, passage)
                    && official(&url, fact, passage))
            {
                continue;
            }
            if !required.is_empty()
                && (required != quantities(passage) || fact.contains('%') != passage.contains('%'))
            {
                continue;
            }
            if contradicts && negative(passage) {
                continue;
            }
            let basis = if correction(passage) || correction(&source.title) {
                corrected = true;
                "correction"
            } else if (negative(fact) != negative(passage)) != contradicts {
                disputed = true;
                "opposed"
            } else if source.format == "official-record" && official(&url, fact, passage) {
                "document"
            } else if wire.is_some() || source.primary || origin.is_empty() || origin == "unknown" {
                "report"
            } else {
                method(passage)
            };
            if !matches!(basis, "opposed" | "correction" | "document") {
                if seen.iter().any(|prev| {
                    prev.domain == domain
                        || prev.outlet == outlet
                        || prev.origin == origin
                        || copied(&prev.title, &title)
                        || copied(&prev.full, &full)
                }) {
                    break;
                }
                seen.push(Origin {
                    outlet,
                    domain,
                    origin,
                    title,
                    full,
                });
            }
            result.proofs.push(Proof {
                source: source.id.clone(),
                basis: basis.into(),
                passage: passage.into(),
                translated: source.text != text && !source.text.starts_with(text),
            });
            break;
        }
    }
    let bases: BTreeSet<_> = result.proofs.iter().map(|p| p.basis.as_str()).collect();
    let direct = bases
        .iter()
        .filter(|b| matches!(**b, "witness" | "records" | "video" | "imagery"))
        .count();
    const RECORDS: &str =
        "registro|verbale|atti|registry|register|minutes|registro oficial|registre|protokoll";
    let record_checked = result
        .proofs
        .iter()
        .any(|p| p.basis == "records" && has(&p.passage, RECORDS));
    let supported = result.proofs.iter().any(|p| p.basis != "opposed");
    result.status = if corrected {
        "correction"
    } else if disputed && supported {
        "conflict"
    } else if disputed {
        "unknown"
    } else if bases.contains("document") {
        "documented"
    } else if seen.is_empty() || is_act(fact) {
        "unknown"
    } else {
        result.level = Some(if record_checked && bases.contains("witness") {
            4
        } else if direct >= 2 {
            3
        } else if direct == 1 {
            2
        } else {
            1
        });
        "scored"
    }
    .into();
    result.proofs.sort_by_key(|p| p.basis != "document");
    result
}

pub(crate) fn is_correction(s: &Source) -> bool {
    correction(&s.title) || correction(&s.text)
}

/// Only the bundled fictional edition has human-reviewed agreement claims.
/// Its reports have no external URLs. Never use this shortcut for live content.
pub(crate) fn reviewed(event: &Event) -> Option<Check> {
    let claim = event.claims.first().filter(|c| c.kind == "agreement")?;
    let mut chains = crate::types::Reporting::default();
    let mut proofs = Vec::new();
    for s in &event.sources {
        if !claim.sources.contains(&s.id) || !readable(s) || s.primary {
            continue;
        }
        let before = chains.count();
        chains.add(&s.outlet, &s.origin);
        if chains.count() > before {
            proofs.push(Proof {
                source: s.id.clone(),
                basis: "report".into(),
                passage: s.text.clone(),
                translated: false,
            });
        }
    }
    (chains.count() >= 2).then(|| Check {
        reason: String::new(),
        gap: String::new(),
        comparison: String::new(),
        difference: String::new(),
        comparison_passage: String::new(),
        excerpt: None,
        fact: claim.text.clone(),
        revision: 2,
        level: Some(2),
        status: "scored".into(),
        checked_at: event.date.clone(),
        proofs,
        detail: String::new(),
    })
}

// Only an independently intelligible first clause can be checked separately.
// Never use the passage being tested as the claim, or drop a qualification,
// amount, competing account or correction to obtain a score.
fn first_claim(title: &str) -> Option<&str> {
    if negative(title)
        || tentative(title)
        || correction(title)
        || is_act(title)
        || title.contains(['?', '…', '“', '”', '«', '»', '"'])
        || has(
            title,
            "if|unless|but|however|alleges|denied|despite|according to|ma|pero|mais|aber|se|si|wenn|secondo|laut|según|selon|would|should|may|will",
        )
    {
        return None;
    }
    let (claim, tail) = [". ", " — ", " – ", "; "]
        .iter()
        .filter_map(|separator| title.split_once(separator))
        .min_by_key(|(start, _)| start.len())?;
    let claim = claim.trim();
    if tail.trim().is_empty()
        || !numbers(tail).is_empty()
        || claim.chars().count() < 18
        || claim.ends_with(|c: char| !c.is_alphanumeric())
        || tail.starts_with(char::is_lowercase)
        || !claim
            .split_whitespace()
            .last()
            .is_some_and(|s| s.chars().count() > 1)
    {
        return None;
    }
    let words = anchors(claim);
    let action = words.iter().position(|w| {
        matches!(
            w.as_str(),
            "signed" | "approved" | "rejected" | "announced" | "increase" | "decrease"
        )
    })?;
    (action > 0 && action + 1 < words.len() && words.len() >= 4).then_some(claim)
}

// RSS templates often append "The post [same headline] appeared first on …".
// Keep the publisher's original text intact but never treat its footer as prose.
pub(crate) fn feed_prose(s: &Source) -> &str {
    let prose = without_rss_title(s);
    let prose = match s.editorial_end {
        Some(end) if end < prose.len() => prose.get(..end).unwrap_or_default().trim_end(),
        _ => prose,
    };
    // Syndication feeds can repeat the title with only spacing, case or
    // punctuation changed, including just before a removed footer.
    let words = |t: &str| t.trim_end_matches(['.', '!', '?', '…']).to_lowercase();
    if !s.title.is_empty()
        && words(prose.trim())
            .split_whitespace()
            .eq(words(s.title.trim()).split_whitespace())
    {
        return "";
    }
    prose
}

fn without_rss_title(s: &Source) -> &str {
    let title = s.title.trim();
    if title.len() < 10 {
        return &s.text;
    }
    let prefixes = [
        "L'articolo",
        "L’articolo",
        "The post",
        "El artículo",
        "La entrada",
        "L’article",
        "L'article",
        "Der Beitrag",
    ];
    let suffixes = [
        "proviene da",
        "appeared first",
        "was first published",
        "se publicó",
        "apareció",
        "est apparu",
        "erschien",
    ];
    for tag in prefixes {
        let Some((before, tail)) = s.text.rsplit_once(tag) else {
            continue;
        };
        if before.ends_with(char::is_alphanumeric) || !tail.starts_with(char::is_whitespace) {
            continue;
        }
        let tail = tail.trim_start();
        if let Some(after) = tail.strip_prefix(title) {
            let after = after.trim_start();
            if suffixes.iter().any(|tag| after.starts_with(tag)) || after.ends_with('…') {
                return before.trim_end();
            }
        }
        // The feed may stop at a sentence boundary inside a repeated
        // headline. Only strip a substantial verbatim fragment at the end.
        let fragment = tail.trim_end().trim_end_matches('…');
        if tail.trim_end().ends_with(['.', '?', '!', '…'])
            && fragment.split_whitespace().count() >= 4
            && title.strip_prefix(fragment).is_some_and(|rest| {
                rest.starts_with(char::is_whitespace) || (tail.ends_with('…') && !rest.is_empty())
            })
        {
            return before.trim_end();
        }
    }
    &s.text
}

// Ongoing stories can share a backdrop across different developments.
// Use overlapping headline details for comparisons, never for scoring.
fn comparison_terms(title: &str) -> BTreeSet<String> {
    let mut terms = crate::live::headline_terms(title);
    terms.retain(|w| {
        !matches!(w.as_str(), "negation" | "question" | "updates" | "live")
            && !w.chars().all(char::is_numeric)
    });
    for noun in ["closure", "closures"] {
        if terms.remove(noun) {
            terms.insert("closes".into());
        }
    }
    terms
}

fn comparable(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    let shared = a.intersection(b).count();
    let shorter = a.len().min(b.len());
    // Two terms can identify a short report only with an explicit action.
    if shared == 2 && shorter <= 4 && a.len().max(b.len()) <= 5 {
        return a.intersection(b).any(|w| {
            matches!(
                w.as_str(),
                "closes" | "opens" | "reopens" | "cancelled" | "approves" | "rejects" | "repeals"
            )
        });
    }
    // A long quote can dilute an otherwise strong match. Count the details
    // in the shorter headline, but don't let a pair of countries supply them.
    let details = a
        .intersection(b)
        .filter(|w| crate::live::places::names(w).is_empty())
        .count();
    (shared >= 4 && shared * 3 >= shorter && details >= 3)
        || (shared == 3 && 2 * shared >= shorter && details >= 2)
}

// Compare the wording of one other publisher in this event, never a different
// step from the same episode. Use IDs so clients cannot show stale source text.
fn comparison<'a>(
    event: &Event,
    sources: &[&'a Source],
    lang: &str,
    prefer: impl Fn(&Source) -> bool,
) -> Option<&'a Source> {
    let first = event.sources.iter().find(|s| s.title == event.title)?;
    let chain = |s: &Source| {
        crate::live::agency(&s.title, &s.text)
            .unwrap_or(&s.origin)
            .trim()
            .to_lowercase()
    };
    let origin = chain(first);
    if origin.is_empty()
        || origin == "unknown"
        || !first.joint_agencies.is_empty()
        || !crate::research::searchable(first)
        || first.retrospective
        || !sources.iter().any(|s| s.id == first.id)
    {
        return None;
    }
    let domain = |s: &Source| {
        checked_url(s).map(|u| psl::domain_str(host(&u)).unwrap_or(host(&u)).to_owned())
    };
    let lead_domain = domain(first)?;
    let lead_terms = comparison_terms(&first.title);
    let ongoing = event.episode.as_ref().is_some_and(|e| !e.same_report());
    sources
        .iter()
        .copied()
        .filter(|s| {
            if s.id == first.id
                || s.outlet.eq_ignore_ascii_case(&first.outlet)
                || s.title.trim().eq_ignore_ascii_case(first.title.trim())
                || !s.joint_agencies.is_empty()
                || !crate::research::searchable(s)
                || s.retrospective
                || !event.sources.iter().any(|row| row.id == s.id)
            {
                return false;
            }
            let other = chain(s);
            !other.is_empty()
                && other != "unknown"
                && other != origin
                && domain(s).is_some_and(|d| d != lead_domain)
        })
        .filter_map(|s| {
            let terms = comparison_terms(&s.title);
            let close = comparable(&lead_terms, &terms);
            // Ordinary direct reports can describe one event in different
            // languages with few shared words. Keep that pairing unless an
            // episode could have brought separate developments together.
            if !close
                && (lead_terms.is_disjoint(&terms)
                    || ongoing
                    || crate::episodes::episode_candidate(first)
                    || crate::episodes::episode_candidate(s))
            {
                return None;
            }
            Some((!close, !prefer(s), s.lang != lang, &s.id, s))
        })
        .min_by_key(|&(weak, secondary, foreign, id, _)| (weak, secondary, foreign, id))
        .map(|(_, _, _, _, s)| s)
}

// Point to the original public card text, never an inferred paraphrase.
// The client resolves this ID against its current visible sources.
pub(crate) fn preview(event: &Event, events: &[Event], lang: &str) -> Option<Excerpt> {
    let check = &event.insight.as_ref()?.check;
    if check.status != "unknown"
        || check.revision != 2
        || !check.proofs.is_empty()
        || event.sources.iter().any(is_correction)
    {
        return None;
    }
    let lead = event.sources.iter().find(|s| {
        s.title == check.fact
            && s.lang == lang
            && crate::research::searchable(s)
            && !s.retrospective
            && checked_url(s).is_some()
    })?;
    let public = |s: &Source| {
        s.lang == lang
            && !s.id.is_empty()
            && s.date == event.date
            && readable(s)
            && !s.retrospective
            && !s.origin.trim().is_empty()
            && !s.origin.trim().eq_ignore_ascii_case("unknown")
            && s.joint_agencies.is_empty()
            && s.text.chars().nth(240).is_none()
            && !feed_prose(s).trim().is_empty()
            && feed_prose(s).trim() != s.title.trim()
            && checked_url(s).is_some()
            && !is_correction(s)
    };
    // A publisher's own description is useful precisely when it omits a
    // figure or uses different language. Never treat it as confirmation.
    let original = public(lead).then_some(lead);
    let figures = numbers(&check.fact);
    let matching = event
        .sources
        .iter()
        .filter(|s| public(s))
        .filter(|s| {
            if figures.is_empty() {
                return s.id == lead.id;
            }
            let present = numbers(feed_prose(s));
            figures.iter().all(|n| present.contains(n))
                && (s.id == lead.id
                    || key(&check.fact).intersection(&key(feed_prose(s))).count() >= 2)
        })
        .min_by_key(|s| (s.id != lead.id, &s.id));
    if matching.is_none()
        && let [n] = figures.as_slice()
        && !event
            .sources
            .iter()
            .any(|s| public(s) && numbers(feed_prose(s)).contains(n))
        && let Some(other) = related_count(event, events, lead, n, public, lang)
    {
        return Some(other);
    }
    if matching.is_none() && original.is_none() {
        return context::related(event, events, lead, public);
    }
    matching.or(original).map(|s| Excerpt {
        source: s.id.clone(),
        passage: feed_prose(s).into(),
        reason: String::new(),
    })
}

fn related_count(
    event: &Event,
    events: &[Event],
    lead: &Source,
    n: &str,
    public: impl Fn(&Source) -> bool,
    lang: &str,
) -> Option<Excerpt> {
    // A missing number can sometimes be inspected in a separate dispatch
    // from the same publisher. Require the same qualified count and subject
    // in the title and prose. Never add that report to the scoring bundle.
    if n.len() < 2
        || n.len() == 4 && n.starts_with("20")
        || negative(&lead.title)
        || tentative(&lead.title)
        || lead.title.contains('%')
        || lead.origin.trim().is_empty()
        || lead.origin.trim().eq_ignore_ascii_case("unknown")
        || !lead.joint_agencies.is_empty()
    {
        return None;
    }
    let counts = quantities(&lead.title);
    let words = key(&lead.title);
    let overlaps = |text: &str| words.intersection(&key(text)).count();
    // Two place names and a quantity alone could confuse aid shipments with people.
    let subject = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .skip_while(|word| *word != n)
            .nth(1)
            .map(str::to_lowercase)
    };
    let noun = subject(&lead.title)?;
    if noun.chars().count() < 4 {
        return None;
    }
    let same_subject = |p: &str| {
        p.split(|c: char| !c.is_alphanumeric())
            .any(|w| w.to_lowercase().trim_end_matches('s') == noun.trim_end_matches('s'))
    };
    let other = events
        .iter()
        .filter(|e| e.id != event.id && e.date == event.date)
        .filter(|e| {
            !matches!((&e.episode, &event.episode),
            (Some(a), Some(b)) if a.key == b.key && a.step != b.step)
        })
        .flat_map(|e| &e.sources)
        .filter(|s| s.outlet == lead.outlet && s.origin == lead.origin && s.url != lead.url)
        .filter(|s| s.text.contains(n) && public(s) && !feed_prose(s).ends_with('…'))
        .filter(|s| !event.sources.iter().any(|row| row.id == s.id))
        .filter(|s| {
            [&s.title, &s.text].into_iter().all(|text| {
                !negative(text) && !tentative(text) && !text.contains('%') && !text.ends_with('?')
            })
        })
        .filter(|s| {
            subject(&s.title).as_ref() == Some(&noun)
                && quantities(&s.title).contains(&counts[0])
                && overlaps(&s.title) >= 3
        })
        .filter(|s| {
            sentences(feed_prose(s))
                .any(|p| quantities(p) == counts && same_subject(p) && overlaps(p) >= 2)
        })
        .min_by_key(|s| &s.id)?;
    let reason = match lang {
        "it" => {
            "La stessa testata riporta la cifra in un altro articolo. Il resto del titolo rimane da verificare."
        }
        "de" => {
            "Ein weiterer Bericht desselben Mediums nennt die Zahl. Der Rest der Schlagzeile bleibt ungeprüft."
        }
        "es" => {
            "Otra noticia del mismo medio menciona la cifra. El resto del titular sigue sin verificarse."
        }
        "fr" => {
            "Un autre article du même média mentionne ce chiffre. Le reste du titre reste à vérifier."
        }
        _ => {
            "Another report from the same outlet mentions the figure. The rest of the headline remains unverified."
        }
    };
    Some(Excerpt {
        source: other.id.clone(),
        passage: feed_prose(other).into(),
        reason: reason.into(),
    })
}

// A literal gap is useful for comparing coverage. Never infer a contradiction
// from it: other languages and paraphrases can describe the same thing.
fn missing_term<'a>(event: &'a Event, sources: &[&Source], lang: &str) -> Option<&'a str> {
    if sources.len() < 2
        || !sources
            .iter()
            .any(|s| s.lang == lang && s.title == event.title && readable(s))
    {
        return None;
    }
    event
        .title
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .skip(1)
        .filter(|w| w.starts_with(char::is_uppercase) && (5..=36).contains(&w.chars().count()))
        .filter(|w| {
            let term = w.to_lowercase();
            !sources
                .iter()
                .any(|s| readable(s) && has(feed_prose(s), &term))
        })
        .last()
}

pub(crate) fn headline_check(event: &Event, sources: &[&Source], lang: &str) -> Check {
    let mut check = feed_check(&event.title, sources);
    if check.status != "unknown" {
        return check;
    }
    let corrected = sources.iter().any(|s| is_correction(s));
    if !corrected
        && check.proofs.is_empty()
        && let Some(claim) = first_claim(&event.title)
    {
        let part = feed_check(claim, sources);
        if part.status != "unknown" {
            return part;
        }
    }
    let eligible: Vec<_> = sources
        .iter()
        .copied()
        .filter(|s| {
            readable(s)
                && !feed_prose(s).is_empty()
                && checked_url(s).is_some()
                && !s.origin.trim().is_empty()
                && !s.origin.trim().eq_ignore_ascii_case("unknown")
                && s.joint_agencies.is_empty()
        })
        .collect();
    let index = match lang {
        "it" => 1,
        "es" => 2,
        "fr" => 3,
        "de" => 4,
        _ => 0,
    };
    if !corrected
        && check.proofs.is_empty()
        && let Some(other) = comparison(event, sources, lang, |_| false)
    {
        check.comparison.clone_from(&other.id);
    }
    let figures = numbers(&event.title);
    let absent = figures.len() == 1
        && eligible
            .iter()
            .all(|s| !numbers(feed_prose(s)).contains(&figures[0]));
    let bound_differs = || {
        if figures.len() != 1 {
            return false;
        }
        let expected = quantities(&event.title)[0];
        let mut found = false;
        for s in &eligible {
            for q in quantities(feed_prose(s)) {
                if q == expected {
                    return false;
                }
                found |= q.0 == expected.0;
            }
        }
        found
    };
    check.gap = "partial".into();
    let mut missing = None;
    let reason = if corrected || check.proofs.iter().any(|p| p.basis == "opposed") {
        check.gap = "review".into();
        [
            "A correction or a conflicting account needs review.",
            "Occorre verificare una rettifica o una versione discordante.",
            "Hay una rectificación o una versión distinta que revisar.",
            "Une correction ou une version divergente reste à examiner.",
            "Eine Korrektur oder ein Widerspruch muss geprüft werden.",
        ]
    } else if tentative(&event.title) || event.title.ends_with('?') {
        [
            "The headline poses a question or describes an uncertain outcome.",
            "Il titolo pone una domanda o descrive un esito incerto.",
            "El titular contiene una pregunta o un resultado incierto.",
            "Le titre pose une question ou évoque une issue incertaine.",
            "Die Überschrift stellt eine Frage oder nennt einen ungewissen Ausgang.",
        ]
    } else if is_act(&event.title) {
        [
            "This decision needs a matching official record.",
            "Serve un atto ufficiale che confermi la decisione.",
            "La decisión requiere un documento oficial que la confirme.",
            "Il faut un document officiel confirmant la décision.",
            "Für diesen Beschluss ist ein amtlicher Beleg erforderlich.",
        ]
    } else if eligible.is_empty() {
        check.gap = "missing".into();
        [
            "No attributable excerpt is available to check this headline.",
            "Nessun estratto attribuibile disponibile per verificare il titolo.",
            "No hay un extracto con atribución para comprobar el titular.",
            "Aucun extrait attribuable pour vérifier ce titre.",
            "Kein zuordenbarer Textauszug zur Prüfung der Überschrift verfügbar.",
        ]
    } else if !event.display_lang.is_empty()
        && eligible.iter().all(|s| s.lang != event.display_lang)
    {
        [
            "The available excerpts are in other languages. The translation alone cannot support a score.",
            "Gli estratti sono in altre lingue. La sola traduzione non basta per un punteggio.",
            "Los extractos están en otros idiomas. La traducción sola no permite puntuar.",
            "Les extraits sont dans d’autres langues. La traduction seule ne suffit pas pour donner une note.",
            "Die Auszüge sind in anderen Sprachen. Die Übersetzung allein reicht für eine Bewertung nicht aus.",
        ]
    } else if absent {
        check.gap = "figure".into();
        [
            "The available excerpts do not mention the figure {n} in the headline.",
            "Gli estratti disponibili non riportano la cifra {n} del titolo.",
            "Los extractos disponibles no mencionan la cifra {n} del titular.",
            "Les extraits disponibles ne mentionnent pas le chiffre {n} du titre.",
            "Die verfügbaren Auszüge nennen die Zahl {n} aus der Überschrift nicht.",
        ]
    } else if bound_differs() {
        check.gap = "qualification".into();
        [
            "The headline and the excerpts differ on whether {n} is an exact figure, a limit or an estimate.",
            "Gli estratti qualificano {n} in modo diverso dal titolo. La quantità o la durata può variare.",
            "Los extractos matizan la cifra {n} de forma distinta al titular. La cantidad o duración puede variar.",
            "Les extraits nuancent le chiffre {n} différemment du titre. La quantité ou la durée peut varier.",
            "Die Auszüge schränken die Zahl {n} anders ein als die Überschrift. Menge oder Dauer können abweichen.",
        ]
    } else if figures.len() == 1
        && eligible
            .iter()
            .any(|s| sentences(feed_prose(s)).any(|p| roles::changed_count(&event.title, p)))
        && !eligible.iter().any(|s| {
            sentences(feed_prose(s))
                .any(|p| numbers(p) == figures && !roles::changed_count(&event.title, p))
        })
    {
        check.gap = "qualification".into();
        [
            "The figure {n} refers to a different count in the available text.",
            "La cifra {n} si riferisce a un conteggio diverso negli estratti disponibili.",
            "La cifra {n} se refiere a otro recuento en los extractos disponibles.",
            "Le chiffre {n} correspond à un autre décompte dans les extraits disponibles.",
            "Die Zahl {n} bezieht sich in den Auszügen auf eine andere Zählung.",
        ]
    } else if eligible
        .iter()
        .all(|s| feed_prose(s).trim_end().ends_with('…'))
    {
        check.gap = "clipped".into();
        [
            "The available excerpts are cut short. The complete claim could not be matched.",
            "Gli estratti sono troncati e non permettono di riscontrare tutta l’affermazione.",
            "Los extractos están truncados y no se pudo comprobar toda la afirmación.",
            "Les extraits sont tronqués. Impossible de vérifier toute l’affirmation.",
            "Die Auszüge sind gekürzt. Die vollständige Aussage konnte nicht geprüft werden.",
        ]
    } else if !figures.is_empty()
        && eligible
            .iter()
            .all(|s| !sentences(feed_prose(s)).any(|p| numbers(p) == figures))
    {
        [
            "No single available passage repeats the figures in this headline in the same order.",
            "Nessun passaggio riporta le cifre del titolo nello stesso ordine.",
            "Ningún pasaje contiene las cifras del titular en el mismo orden.",
            "Aucun passage ne reprend les chiffres du titre dans le même ordre.",
            "Keine Passage enthält die Zahlen der Überschrift in derselben Reihenfolge.",
        ]
    } else if let Some(term) = missing_term(event, sources, lang) {
        missing = Some(term);
        [
            "The excerpts do not establish the full claim. “{term}” does not appear verbatim. Other wording or languages may be used.",
            "Gli estratti non confermano l’intero titolo. Manca il termine «{term}», che le fonti potrebbero esprimere con altre parole o in un’altra lingua.",
            "Los extractos no confirman todo el titular. No aparece «{term}». Las fuentes pueden usar otras palabras o idiomas.",
            "Les extraits ne confirment pas tout le titre. Le terme « {term} » est absent. Les sources peuvent employer d’autres mots ou langues.",
            "Die Auszüge belegen nicht die gesamte Überschrift. „{term}“ fehlt im Wortlaut. Andere Formulierungen oder Sprachen sind möglich.",
        ]
    } else {
        [
            "No eligible passage matched the full claim. Other coverage may describe only part of it.",
            "Nessun passaggio idoneo riscontra l’intera affermazione. Altre fonti possono trattarne solo una parte.",
            "Ningún pasaje válido respalda toda la afirmación. Otras fuentes pueden cubrir solo una parte.",
            "Aucun passage admissible ne correspond à toute l’affirmation. Certains articles peuvent n’en couvrir qu’une partie.",
            "Keine geeignete Passage deckt die ganze Aussage ab. Andere Berichte können nur einen Teil behandeln.",
        ]
    };
    check.reason = reason[index]
        .replace("{n}", figures.first().copied().unwrap_or_default())
        .replace("{term}", missing.unwrap_or_default());
    if check.gap != "review"
        && !tentative(&event.title)
        && !negative(&event.title)
        && !event.title.ends_with('?')
        && !is_act(&event.title)
        && let Some(detail) = context::overlap(event, &eligible, &check.comparison, index)
    {
        check.reason = format!("{detail} {}", check.reason);
    }
    check
}

// Only symmetric actions can move the two parties together like this.
// The count must describe the people released, never a duration, a proposed
// exchange, or a subtotal attributed to one party.
fn exchange(fact: &str, passage: &str) -> bool {
    let Some((parties, object)) = fact.split_once(" exchange ") else {
        return false;
    };
    let Some(count) = object.strip_suffix(" prisoners") else {
        return false;
    };
    if !parties.contains(" and ") || count.parse::<u32>().is_err() {
        return false;
    }
    let Some(action) = passage.strip_prefix(parties).and_then(|s| {
        s.strip_prefix(" have completed ")
            .or_else(|| s.strip_prefix(" completed "))
    }) else {
        return false;
    };
    let Some((kind, release)) = action.split_once(", with ") else {
        return false;
    };
    if !matches!(
        kind,
        "a prisoner exchange"
            | "a prisoner-of-war exchange"
            | "a major prisoner exchange"
            | "a major prisoner-of-war exchange"
    ) {
        return false;
    }
    let Some(rest) = release.strip_prefix(count) else {
        return false;
    };
    let Some(when) = [
        " servicemen released",
        " prisoners released",
        " people released",
        " soldiers released",
    ]
    .iter()
    .find_map(|noun| rest.strip_prefix(noun)) else {
        return false;
    };
    let when = when.trim_end_matches('.');
    when.is_empty()
        || matches!(
            when.split_whitespace().collect::<Vec<_>>().as_slice(),
            [
                "over" | "in",
                "two" | "three" | "four" | "five" | "six" | "seven",
                "days"
            ]
        )
}

// A second dispatch may introduce its attribution before the claim. Match
// the entire sentence, allowing only a short named attribution. Never turn
// a conditional, an allegation or a quotation into a verified assertion.
fn attributed_claim(fact: &str, passage: &str) -> bool {
    let claim = fact.trim_end_matches('.');
    let sentence = passage.trim_end_matches('.');
    if claim.is_empty() || sentence.contains(['?', ';', '…', '“', '”', '«', '»', '"']) {
        return false;
    }
    let lower = sentence.to_lowercase();
    let expected = claim.to_lowercase();
    ["according to ", "selon ", "secondo ", "según ", "laut "].iter().any(|prefix| {
        let name = lower.strip_prefix(&expected)
            .and_then(|tail| tail.strip_prefix(", "))
            .and_then(|tail| tail.strip_prefix(prefix))
            .or_else(|| lower.strip_prefix(prefix)?.strip_suffix(&expected)?.strip_suffix(", "));
        name.is_some_and(|s| {
            (1..=8).contains(&s.split_whitespace().count())
                && s.chars().any(char::is_alphabetic)
                && s.chars().all(|c| c.is_alphabetic() || matches!(c,' ' | '-' | '’' | '\''))
                && !has(s, concat!(
                    "if|unless|but|however|would|may|should|se|ma|però|ipotesi|si|pero|mais|wenn|aber|",
                    "rumors|rumours|indiscrezioni|simulation|simulazione|simulación|scenario|scénario|",
                    "szenario|escenario|forecast|previsioni|previsión|prévisions|prognose|prediction"
                ))
        })
    })
}

// Search other visible dispatches only after the regular check abstains.
// A headline match is a retrieval hint. Require an affirmative sentence
// from a separate report, and run all normal attribution and scoring rules.
pub(crate) fn additional(
    event: &Event,
    events: &[Event],
    fact: &str,
    lang: &str,
    old: &Check,
) -> Option<Check> {
    if old.status != "unknown"
        || !old.proofs.is_empty()
        || old.gap == "review"
        || event.sources.iter().any(is_correction)
        || negative(fact)
        || tentative(fact)
        || correction(fact)
        || fact.contains(['?', '…', '“', '”', '"'])
        || is_act(fact)
    {
        return None;
    }
    let lead = event.sources.iter().find(|s| {
        s.title == event.title
            && s.lang == lang
            && crate::research::searchable(s)
            && !s.retrospective
            && checked_url(s).is_some()
    })?;
    let narrowed = fact != event.title;
    let completion =
        (!narrowed && !lead.update_only && !lead.clipped_title && lead.date == event.date)
            .then(|| completion::Exchange::parse(fact, lang))
            .flatten();
    let words = key(fact);
    if words.len() < 3 {
        return None;
    }
    let expected = fact.trim_end_matches('.').to_lowercase();
    let mut candidates = events.iter()
        .filter(|e| e.id != event.id && e.date == event.date)
        .filter(|e| {
            !matches!((&e.episode,&event.episode),(Some(a),Some(b)) if a.key==b.key && a.step!=b.step)
        })
        .flat_map(|e| &e.sources)
        .filter(|s| s.date==event.date && !s.id.is_empty() && s.url!=lead.url)
        .filter(|s| {
            if completion.as_ref().is_some_and(|action| action.candidate(lead,s)) {
                true
            } else if s.lang!=lang {
                false
            } else if narrowed {
                old.excerpt.as_ref().is_some_and(|x| x.source==s.id && !x.reason.is_empty())
            } else {
                s.text.to_lowercase().contains(&expected) && words.intersection(&key(&s.title)).count()>=3
            }
        })
        .filter(|s| !s.retrospective && !s.update_only && !s.clipped_title && s.joint_agencies.is_empty())
        .filter(|s| !event.sources.iter().any(|r| r.id==s.id || r.url==s.url))
        .filter(|s| readable(s) && checked_url(s).is_some() && !s.origin.trim().is_empty()
            && !s.origin.trim().eq_ignore_ascii_case("unknown"))
        .collect::<Vec<_>>();
    candidates.sort_by_key(|s| &s.id);
    for s in &candidates {
        if is_correction(s) || negative(&s.text) || negative(&s.title) {
            return None;
        }
    }
    for source in candidates {
        let text = feed_prose(source);
        if tentative(&source.title)
            || tentative(text)
            || text != source.text
            || text.chars().count() > 240
            || text.ends_with('…')
            || text.trim() == source.title.trim()
            || text.trim_end_matches('.') == fact
        {
            continue;
        }
        let completed = completion
            .as_ref()
            .is_some_and(|action| action.candidate(lead, source) && action.confirmed(source));
        let equivalent =
            |p: &str| (lang == "en" && narrowed && exchange(fact, p)) || completed && p == text;
        if !sentences(text).any(|p| {
            if narrowed || completed {
                equivalent(p)
            } else if source.lang == lang {
                attributed_claim(fact, p)
            } else {
                false
            }
        }) {
            continue;
        }
        let mut check = feed_check_with(fact, &[source], equivalent);
        if check.status != "scored" || check.proofs.len() != 1 {
            continue;
        }
        check.excerpt = Some(Excerpt {
            source: source.id.clone(),
            passage: text.into(),
            reason: String::new(),
        });
        return Some(check);
    }
    None
}

/// The feed uses an explicit second revision. Keep cached article checks on
/// their original four-point scale. Only score attributable supporting prose.
pub(crate) fn feed_check(fact: &str, sources: &[&Source]) -> Check {
    feed_check_with(fact, sources, |_| false)
}

fn feed_check_with(fact: &str, sources: &[&Source], equivalent: impl Fn(&str) -> bool) -> Check {
    let rows: Vec<_> = sources
        .iter()
        .filter(|s| {
            !s.origin.trim().is_empty()
                && !s.origin.trim().eq_ignore_ascii_case("unknown")
                && s.joint_agencies.is_empty()
        })
        .map(|&s| (s, feed_prose(s)))
        .collect();
    let mut check = classify_with(fact, &rows, String::new(), |passage| {
        if roles::changed_count(fact, passage) {
            Some(roles::Relation::Mismatch)
        } else if equivalent(passage) {
            Some(roles::Relation::Support)
        } else {
            roles::relation(fact, passage)
        }
    });
    check.revision = 2;
    // The evidence date stays stable across requests for an unchanged edition.
    check.checked_at = sources
        .iter()
        .map(|s| s.date.as_str())
        .max()
        .unwrap_or_default()
        .into();
    check.level = match check.level {
        Some(1) => Some(if check.proofs.len() > 1 { 2 } else { 1 }),
        Some(n) => Some(n + 1),
        None if check.status == "documented" => Some(3),
        _ => None,
    };
    check
}

pub async fn attach(claims: &mut [Claim], event: &Event, links: &[Source], lang: &str, web: bool) {
    let Some(lead) = claims.first() else { return };
    let Some(fact) = sentences(&lead.text).next() else {
        return;
    };
    const UNCERTAINTY: &str = "resta incerto|restano incerti|da confermare|non è chiaro|non è stato confermato|non è ancora chiaro|rimane incerto|remains unclear|remains disputed|unconfirmed|sin confirmar|no está claro|reste incertain|pas confirmé|noch unklar|unbestätigt";
    let detail = claims
        .iter()
        .flat_map(|c| sentences(&c.text))
        .skip(1)
        .find(|s| s.chars().count() <= 240 && has(s, UNCERTAINTY))
        .unwrap_or_default();
    let mut sources: Vec<_> = event
        .sources
        .iter()
        .chain(links.iter().filter(|s| lead.sources.contains(&s.id)))
        .filter(|s| {
            eligible(s) && (s.date == event.date || s.date.is_empty() && s.id.starts_with("web-"))
        })
        .collect();

    // At most two document reads, concurrent and bounded independently of model quota.
    let records = futures::future::join_all(
        sources
            .iter()
            .filter(|s| checked_url(s).and_then(|u| acts::record(&u)).is_some())
            .take(if web { 2 } else { 0 })
            .map(|s| acts::load(s)),
    )
    .await;
    sources.retain(|s| checked_url(s).and_then(|u| acts::record(&u)).is_none());
    sources.extend(records.iter().flatten());
    sources.retain(|s| readable(s));
    let texts = crate::translation::proof_texts(&sources, lang).await;
    let rows = sources
        .iter()
        .zip(&texts)
        .filter_map(|(s, t)| Some((*s, t.as_deref()?)))
        .collect::<Vec<_>>();
    claims[0].verification = Some(classify(fact, &rows, detail.into()));
}

#[cfg(test)]
mod tests {
    use super::*;
    const FACT: &str = "La piena travolge il ponte ferroviario di Parma.";
    fn report(name: &str, text: &str) -> Source {
        Source {
            id: name.into(),
            outlet: name.into(),
            origin: name.into(),
            url: format!("https://{name}.org/story"),
            lang: "it".into(),
            title: format!("Cronaca {name}"),
            date: "2026-12-27".into(),
            text: text.into(),
            ..Default::default()
        }
    }
    fn judge(fact: &str, sources: &[Source]) -> Check {
        classify(
            fact,
            &sources
                .iter()
                .map(|s| (s, s.text.as_str()))
                .collect::<Vec<_>>(),
            String::new(),
        )
    }
    #[test]
    fn named_agents_support_the_same_decision_in_either_voice() {
        for (fact, text) in [
            (
                "Council approves the river restoration plan",
                "The river restoration plan was approved by the council.",
            ),
            (
                "Il Comune approva il piano dei trasporti",
                "Il piano dei trasporti è stato approvato dal Comune.",
            ),
            (
                "La reforma fiscal fue rechazada por el Congreso",
                "El Congreso rechazó la reforma fiscal.",
            ),
            (
                "Le Parlement approuve la réforme fiscale",
                "La réforme fiscale a été approuvée par le Parlement.",
            ),
            (
                "Der Stadtrat genehmigt den Haushalt der Stadt",
                "Der Haushalt der Stadt wurde vom Stadtrat genehmigt.",
            ),
            (
                "The mayor signs the river agreement",
                "The river agreement has been signed by the mayor.",
            ),
        ] {
            let source = report("test", text);
            let check = feed_check(fact, &[&source]);
            assert_eq!(check.level, Some(1), "{fact} {text}");
            assert_eq!(check.proofs[0].passage, text);
            assert_eq!(check.proofs[0].source, source.id);
        }
    }

    #[test]
    fn passive_prose_preserves_roles_and_does_not_count_syndication_twice() {
        let fact = "The council approved the rail project";
        let a = report(
            "city",
            "The rail project was approved by the council. A station opens in March.",
        );
        let mut b = report(
            "regional",
            "The council approved the rail project yesterday after months of local debate.",
        );
        b.title = "Regional routes change".into();
        assert_eq!(feed_check(fact, &[&a, &b]).level, Some(2));
        b.origin.clone_from(&a.origin);
        assert_eq!(feed_check(fact, &[&a, &b]).level, Some(1));
        let c = report("town", "The rail project was rejected by the council.");
        assert_eq!(feed_check(fact, &[&a, &c]).status, "conflict");
        for text in [
            "The council was approved by the rail project.",
            "The rail project was approved by the county council.",
            "The rail project was approved by the council if the budget passes.",
            "The rail project was approved by the council?",
            "The rail project was not approved by the council.",
            "The rail project may be approved by the council.",
            "The rail project was approved.",
            "The rail project was approved by the council…",
        ] {
            assert_eq!(
                feed_check(fact, &[&report("other", text)]).level,
                None,
                "{text}"
            );
        }
    }

    #[test]
    fn a_matching_number_in_another_category_is_not_confirmation() {
        let fact = "Factory fire leaves 12 dead and several injured";
        let s = report(
            "desk",
            "Factory fire leaves 12 injured and one dead and several others injured.",
        );
        let e = Event {
            title: fact.into(),
            ..Default::default()
        };
        let result = headline_check(&e, &[&s], "en");
        assert_eq!(result.gap, "qualification");
        assert!(result.reason.contains("different count"));
        assert!(result.proofs.is_empty());
        assert_eq!(
            feed_check(
                fact,
                &[&report(
                    "desk",
                    "Factory fire leaves 12 dead and several injured today."
                )]
            )
            .level,
            Some(1)
        );
        let p = "Authorities release 50 prisoners per side";
        let q = report(
            "court",
            "Authorities release 50 prisoners in total after talks over the number per side.",
        );
        assert!(feed_check(p, &[&q]).proofs.is_empty());
    }

    #[test]
    fn details_use_visible_original_words_and_keep_the_missing_term() {
        let title = "Riapre la stazione centrale di Valleverde";
        let first = Source {
            title: title.into(),
            ..report("City", "I treni ripartono.")
        };
        let second = report(
            "Daily",
            "I binari della Stazione Centrale sono ancora chiusi.",
        );
        let inspect = |s: &Source| {
            let e = Event {
                date: first.date.clone(),
                title: title.into(),
                sources: vec![first.clone(), s.clone()],
                ..Default::default()
            };
            headline_check(&e, &[&first, s], "it")
        };
        let check = inspect(&second);
        assert_eq!(check.gap, "partial");
        assert!(
            check.reason.contains("Daily")
                && check.reason.contains("«Stazione Centrale»")
                && check.reason.contains("«Valleverde»"),
            "{}",
            check.reason
        );
        assert_eq!(check.level, None);
        assert!(check.proofs.is_empty());
        for hidden in [
            Source {
                social: true,
                ..second.clone()
            },
            Source {
                retrospective: true,
                ..second.clone()
            },
            Source {
                origin: "unknown".into(),
                ..second.clone()
            },
            Source {
                editorial_end: Some(8),
                ..second.clone()
            },
            Source {
                text: "Non riapre la stazione centrale.".into(),
                ..second.clone()
            },
            Source {
                text: "La stazione centraleggia in quel quartiere.".into(),
                ..second.clone()
            },
            Source {
                text: "La stazione chiude. Centrale il progetto sui treni.".into(),
                ..second.clone()
            },
        ] {
            assert!(!inspect(&hidden).reason.contains("Daily"), "{hidden:?}");
        }
    }

    #[test]
    fn five_reports_can_share_details_and_still_lack_a_key_name() {
        let title = "Raid contro obiettivi militari a Valleverde";
        let mut sources = vec![
            Source {
                title: title.into(),
                ..report("Daily", "Il comunicato cita obiettivi militari.")
            },
            Source {
                origin: "Daily".into(),
                ..report("Post", "Gli obiettivi militari sono nel nord.")
            },
            report("Metro", "Le autorità valutano i danni."),
            report("Times", ""),
            report("Gazette", ""),
        ];
        let inspect = |sources: &[Source]| {
            let event = Event {
                title: title.into(),
                date: sources[0].date.clone(),
                sources: sources.to_vec(),
                ..Default::default()
            };
            headline_check(&event, &sources.iter().collect::<Vec<_>>(), "it")
        };
        let check = inspect(&sources);
        assert!(
            check.reason.contains("Daily e Post")
                && check.reason.contains("una sola origine")
                && check.reason.contains("«Valleverde»"),
            "{}",
            check.reason
        );
        assert!(check.level.is_none() && check.proofs.is_empty());
        sources[1].origin = "Post".into();
        assert!(!inspect(&sources).reason.contains("una sola origine"));
        sources[0].text.clear();
        sources[1].text.clear();
        sources[1].title = "Valleverde, raid contro obiettivi militari".into();
        let check = inspect(&sources[..2]);
        assert_eq!(check.gap, "missing");
        assert!(check.reason.contains("titolo di Post"), "{}", check.reason);
        assert!(check.level.is_none() && check.proofs.is_empty());
    }

    #[test]
    fn translations_of_one_report_do_not_supply_a_second_origin() {
        let first = Source {
            title: "Controlli alla frontiera".into(),
            ..report("Daily", "")
        };
        let second = Source {
            title: "Border checks".into(),
            lang: "en".into(),
            origin: "Daily".into(),
            ..report("Post", "")
        };
        let e = Event {
            title: first.title.clone(),
            date: first.date.clone(),
            sources: vec![first, second],
            ..Default::default()
        };
        let check = headline_check(&e, &e.sources.iter().collect::<Vec<_>>(), "it");
        assert_eq!(check.gap, "missing");
        assert!(
            check
                .reason
                .contains("lingue diverse ma hanno una sola origine")
        );
        assert!(check.level.is_none() && check.proofs.is_empty());
    }

    #[test]
    fn describe_a_literal_gap_without_scoring_headlines_or_hidden_text() {
        let title = "Il ponte riapre per la festa di Valleverde";
        let a = Source {
            title: title.into(),
            ..report("first", "La festa ha inizio sabato.")
        };
        let b = report("second", "Il ponte resta chiuso.");
        let event = Event {
            title: title.into(),
            ..Default::default()
        };
        let check = headline_check(&event, &[&a, &b], "it");
        assert_eq!(check.gap, "partial");
        assert!(check.reason.contains("«Valleverde»"));
        assert!(check.level.is_none());
        let mut c = report("third", "Domani si festeggia a VALLEVERDE.");
        assert!(
            !headline_check(&event, &[&a, &b, &c], "it")
                .reason
                .contains("«Valleverde»")
        );
        c.local_only = true;
        assert!(
            headline_check(&event, &[&a, &b, &c], "it")
                .reason
                .contains("«Valleverde»")
        );
    }

    #[test]
    fn separate_dispatch_checks_attribution_on_either_side_of_a_complete_claim() {
        let fact = "La piena travolge il ponte ferroviario di Parma";
        let lead = Source {
            title: fact.into(),
            ..report("first", "La circolazione resta sospesa.")
        };
        let event = Event {
            id: "first".into(),
            title: fact.into(),
            date: lead.date.clone(),
            sources: vec![lead.clone()],
            ..Default::default()
        };
        let old = headline_check(&event, &[&lead], "it");
        let inspect = |text: &str| {
            let other = Source {
                title: "Piena a Parma, interrotto il ponte ferroviario".into(),
                ..report("other", text)
            };
            let row = Event {
                id: "other".into(),
                date: other.date.clone(),
                sources: vec![other],
                ..Default::default()
            };
            additional(&event, &[row], fact, "it", &old)
        };
        for text in [
            "Secondo la Protezione civile, la piena travolge il ponte ferroviario di Parma.",
            "La piena travolge il ponte ferroviario di Parma, secondo le autorità.",
        ] {
            let check = inspect(text).unwrap();
            assert_eq!(check.level, Some(1));
            assert_eq!(check.proofs[0].passage, text);
            assert_eq!(check.excerpt.unwrap().source, "other");
        }
        for text in [
            "Secondo la stampa, la piena travolge il ponte ferroviario di Parma se piove.",
            "Secondo indiscrezioni, la piena travolge il ponte ferroviario di Parma.",
            "Secondo una simulazione, la piena travolge il ponte ferroviario di Parma.",
            "Secondo la stampa, la piena travolge il ponte di Parma.",
            "Secondo la stampa, la piena travolge il ponte ferroviario di Parma?",
            "La piena travolge il ponte ferroviario di Parma, secondo il bollettino, in una simulazione.",
        ] {
            assert!(inspect(text).is_none(), "{text}");
        }
    }

    #[test]
    fn news_alone_cannot_document_an_act() {
        let fact = "La BCE ha tagliato i tassi di interesse.";
        assert_eq!(judge(fact, &[report("desk", fact)]).status, "unknown");
    }

    #[test]
    fn recurring_footer_cannot_upgrade_a_card() {
        let fact = "Council approves restoration plan";
        let mut s = report(
            "local",
            "First sentence. The council approved the restoration plan.",
        );
        s.editorial_end = Some("First sentence. ".len());
        assert_eq!(feed_prose(&s), "First sentence.");
        assert_eq!(feed_check(fact, &[&s]).level, None);
    }

    #[test]
    fn clipped_footer_must_match_the_original_headline() {
        let mut s = report(
            "feed",
            "Un passaggio. L'articolo Il consiglio approva il piano.",
        );
        s.title = "Il consiglio approva il piano. Domani il voto finale".into();
        assert_eq!(feed_prose(&s), "Un passaggio.");
        s.text = "Un passaggio. L’articolo Il consiglio approva il…".into();
        assert_eq!(feed_prose(&s), "Un passaggio.");
        for text in [
            "Un passaggio. L’articolo Il consiglio approva il bilancio.",
            "Un passaggio. L’articolo Il consiglio…",
            "Un passaggio. Il consiglio approva il piano.",
            "Un passaggio. L’articolo Il consiglio approva il piano. Ma restano dubbi.",
        ] {
            s.text = text.into();
            assert_eq!(feed_prose(&s), text);
        }
    }

    #[test]
    fn repunctuating_a_second_publishers_headline_does_not_make_it_prose() {
        let title = "The rail project was approved by the council";
        let fact = "The council approves the rail project";
        let mut source = Source {
            title: title.into(),
            ..report("journal", "THE RAIL  PROJECT WAS APPROVED BY THE COUNCIL.")
        };
        assert!(feed_prose(&source).is_empty());
        assert_eq!(feed_check(fact, &[&source]).level, None);
        source.text = format!("{title}. The post {title} appeared first on Journal.");
        assert_eq!(feed_check(fact, &[&source]).level, None);
    }

    #[test]
    fn a_repeated_rss_title_cannot_verify_itself() {
        let title = "Council approves restoration plan";
        for (prefix, suffix) in [
            ("The post", "appeared first on Journal."),
            ("L’articolo", "proviene da Diario."),
        ] {
            let mut s = report(
                "feed",
                &format!("Only background. {prefix} {title} {suffix}"),
            );
            s.title = title.into();
            assert_eq!(feed_prose(&s), "Only background.");
            assert_eq!(feed_check(title, &[&s]).level, None);
            s.text =
                format!("The council approved the restoration plan. {prefix} {title} {suffix}");
            let check = feed_check(title, &[&s]);
            assert_eq!(check.level, Some(1));
            assert!(!check.proofs[0].translated);
        }
    }

    #[test]
    fn limits_estimates_and_exact_counts_are_not_interchangeable() {
        assert_eq!(
            quantities("at least 12 and up to 20"),
            quantities("almeno 12 e fino a 20")
        );
        assert_ne!(
            quantities("at least 12 and up to 20"),
            quantities("up to 12 and at least 20")
        );
        assert_eq!(quantities("recover 14"), quantities("14"));
        let e = Event {
            title: "Council approves rail project for 12 years".into(),
            ..Default::default()
        };
        for bound in ["at least", "up to", "more than", "around"] {
            let s = report(
                "rail",
                &format!("Council approves rail project for {bound} 12 years."),
            );
            let check = headline_check(&e, &[&s], "en");
            assert!(check.level.is_none());
            assert!(check.reason.contains("whether 12"));
        }
        assert_eq!(
            headline_check(
                &e,
                &[&report(
                    "rail",
                    "The council approved the rail project for 12 years."
                )],
                "en"
            )
            .level,
            Some(1)
        );
    }

    #[test]
    fn another_headline_is_for_comparison_only() {
        let mut a = report("first", "Inspections continue on the northern line.");
        a.title = "Rail authority closes 14 mountain stations".into();
        let mut b = report("other", "Inspectors review safety of the line.");
        b.title = "Closures hit rail network in the north".into();
        let mut event = Event {
            title: a.title.clone(),
            sources: vec![a.clone(), b.clone()],
            ..Default::default()
        };
        let check = headline_check(&event, &[&a, &b], "en");
        assert_eq!(check.comparison, b.id);
        assert!(check.reason.contains("14"));
        assert_eq!(check.level, None);
        assert!(check.proofs.is_empty());
        assert!(headline_check(&event, &[&a], "en").comparison.is_empty());
        for hidden in [
            Source {
                local_only: true,
                ..b.clone()
            },
            Source {
                url: a.url.clone(),
                ..b.clone()
            },
            Source {
                origin: a.origin.clone(),
                ..b.clone()
            },
            Source {
                social: true,
                ..b.clone()
            },
            Source {
                title: a.title.clone(),
                ..b.clone()
            },
        ] {
            assert!(
                headline_check(&event, &[&a, &hidden], "en")
                    .comparison
                    .is_empty()
            );
        }
        event.sources.pop();
        assert!(
            headline_check(&event, &[&a, &b], "en")
                .comparison
                .is_empty()
        );
    }

    #[test]
    fn a_shared_backdrop_is_not_a_headline_comparison() {
        let mut a = report("first", "");
        a.title = "Attacco di Trump a Cuba. Per la Cia i droni dell'Avana non potevano raggiungere gli Stati Uniti".into();
        let mut b = report(
            "other",
            "Trump and Cuba feature in a historical comparison.",
        );
        b.title = "Ideas: Trump’s Attack on Cuba Proves That He’s No Jack Kennedy".into();
        b.lang = "de".into();
        for (lead, other) in [(&a, &b), (&b, &a)] {
            let event = Event {
                title: lead.title.clone(),
                sources: vec![lead.clone(), other.clone()],
                ..Default::default()
            };
            let check = headline_check(&event, &[lead, other], &lead.lang);
            assert!(check.comparison.is_empty());
            assert_eq!(check.status, "unknown");
            assert_eq!(check.level, None);
            assert!(check.proofs.is_empty());
        }
    }

    #[test]
    fn direct_multilingual_reports_can_share_few_words() {
        let mut a = report("first", "");
        a.lang = "fr".into();
        a.title = "Avalanche dans les Alpes : au moins 28 personnes sont mortes".into();
        let mut b = report("other", "");
        b.lang = "en".into();
        b.title = "Avalanche in the Alps kills at least 28 people".into();
        let mut event = Event {
            title: a.title.clone(),
            sources: vec![a.clone(), b.clone()],
            ..Default::default()
        };
        let check = headline_check(&event, &[&a, &b], &a.lang);
        assert_eq!(check.comparison, b.id);
        assert_eq!(check.level, None);
        assert!(check.proofs.is_empty());
        event.episode = Some(crate::episodes::Episode {
            key: "storm".into(),
            step: "coverage".into(),
            rank: 0,
        });
        assert!(
            headline_check(&event, &[&a, &b], &a.lang)
                .comparison
                .is_empty()
        );
    }

    #[test]
    fn a_relevant_headline_survives_an_unrelated_preferred_excerpt() {
        let mut a = report("first", "");
        a.title = "France and Spain hold military talks on a new joint treaty".into();
        let mut b = report(
            "other",
            "France and Spain were both mentioned in the speech.",
        );
        b.title =
            "Military talks between Spain and France overshadowed by election protests".into();
        let mut c = report("third", "");
        c.title = "France and Spain begin talks on joint military treaty".into();
        let event = Event {
            title: a.title.clone(),
            sources: vec![a.clone(), b.clone(), c.clone()],
            ..Default::default()
        };
        let rows = [&a, &b, &c];
        let found = comparison(&event, &rows, "it", |s| s.id == b.id).unwrap();
        assert_eq!(found.id, c.id);
        let check = headline_check(&event, &rows, "it");
        assert_eq!(check.comparison, c.id);
        assert!(check.proofs.is_empty());
        assert_eq!(check.level, None);
    }

    #[test]
    fn headline_scope_preserves_uncertainty_and_evidence() {
        let mut e = Event {
            title: "Council approves river restoration plan. Work starts soon".into(),
            ..Default::default()
        };
        let mut source = report(
            "nearby",
            "The council approved the river restoration plan at a public meeting.",
        );
        source.lang = "en".into();
        let check = headline_check(&e, &[&source], "en");
        assert_eq!(check.fact, "Council approves river restoration plan");
        assert_eq!(check.level, Some(1));
        assert_eq!(check.proofs[0].source, source.id);
        for tail in [
            "But officials deny it",
            "Correction issued",
            "Work starts in 2029",
            "Could there be a delay?",
        ] {
            e.title = format!("Council approves river restoration plan. {tail}");
            let check = headline_check(&e, &[&source], "en");
            assert!(check.level.is_none(), "{tail}");
            assert!(!check.reason.is_empty());
        }
        source.local_only = true;
        assert!(headline_check(&e, &[&source], "en").proofs.is_empty());
    }
    #[test]
    fn recognizes_rephrasing_and_keeps_actions_distinct() {
        for (fact, text) in [
            (
                "Il parlamento approva la riforma elettorale.",
                "Il parlamento ha approvato oggi la riforma elettorale.",
            ),
            (
                "The Senate approves the climate bill.",
                "The Senate approved the climate bill today.",
            ),
            (
                "El parlamento aprueba la reforma electoral.",
                "El parlamento ha aprobado la reforma electoral.",
            ),
            (
                "Le parlement approuve la réforme fiscale.",
                "Le parlement a approuvé la réforme fiscale.",
            ),
            (
                "Das Parlament hat die Steuerreform genehmigt.",
                "Das Parlament hat heute die Steuerreform genehmigt.",
            ),
        ] {
            assert_eq!(
                judge(fact, &[report("news", text)]).level,
                Some(1),
                "{fact}"
            );
        }
        let fact = "Il parlamento approva la riforma elettorale.";
        assert_eq!(
            judge(
                fact,
                &[
                    report("first", fact),
                    report("second", "Il parlamento ha respinto la riforma elettorale.")
                ]
            )
            .status,
            "conflict"
        );
        assert_eq!(
            judge(
                fact,
                &[report(
                    "daily",
                    "Il parlamento ha respinto la riforma elettorale."
                )]
            )
            .level,
            None
        );
    }
    #[test]
    fn levels_use_independent_methods_and_not_domain_counts() {
        let dispatch = report(
            "daily",
            "La piena travolge il ponte ferroviario di Parma durante la notte.",
        );
        let witness = report(
            "local",
            "Il nostro inviato osserva dal lungofiume una scena terribile mentre la piena travolge il ponte ferroviario di Parma.",
        );
        let video = report(
            "desk",
            "Un video verificato mostra da vicino come la piena travolge il ponte ferroviario di Parma.",
        );
        let records = report(
            "journal",
            "I documenti consultati nel registro comunale indicano che la piena travolge il ponte ferroviario di Parma.",
        );
        let other = report(
            "metro",
            "A causa del maltempo la piena travolge il ponte ferroviario di Parma, interrotto il servizio.",
        );
        let copy = Source {
            id: "wire".into(),
            ..dispatch.clone()
        };
        for (reports, level) in [
            (vec![], None),
            (vec![&dispatch, &copy], Some(1)),
            (vec![&dispatch, &other], Some(2)),
            (vec![&witness], Some(3)),
            (vec![&witness, &video], Some(4)),
            (vec![&witness, &records], Some(5)),
        ] {
            let check = feed_check(FACT, &reports);
            assert_eq!(check.level, level, "{check:?}");
            assert_eq!(check.revision, 2);
        }
        assert_eq!(judge(FACT, &[dispatch]).level, Some(1));
        assert_eq!(judge(FACT, std::slice::from_ref(&witness)).level, Some(2));
        assert_eq!(judge(FACT, &[witness.clone(), video]).level, Some(3));
        assert_eq!(judge(FACT, &[witness, records]).level, Some(4));
    }
    #[test]
    fn exclude_headlines_local_social_and_background() {
        let s = report("daily", FACT);
        let rows = [
            Source {
                title: FACT.into(),
                ..s.clone()
            },
            Source {
                local_only: true,
                ..s.clone()
            },
            Source {
                social: true,
                ..s.clone()
            },
            Source {
                context_only: true,
                ..s.clone()
            },
            Source {
                url: "https://it.wikipedia.org/wiki/Parma".into(),
                ..s
            },
        ];
        assert_eq!(judge(FACT, &rows).status, "unknown");
    }
    #[test]
    fn copies_and_agency_reprints_count_once() {
        let a = report("daily", &format!("Reuters. {FACT}"));
        let b = report("second", &format!("{FACT} Reuters."));
        let c = report("third", &a.text);
        let r = judge(FACT, &[a, b, c]);
        assert_eq!((r.proofs.len(), r.level), (1, Some(1)));
    }
    #[test]
    fn reversed_actors_speculation_and_numbers_are_not_support() {
        let story = "La Francia supera la Germania nella finale europea.";
        for text in [
            "La Germania supera la Francia nella finale europea.",
            "Forse la Francia supera la Germania nella finale europea.",
        ] {
            assert_eq!(judge(story, &[report("sport", text)]).level, None);
        }
        assert_eq!(
            judge(
                "La banca riduce i tassi al 2.5 per cento.",
                &[report("bank", "La banca riduce i tassi al 2.8 per cento.")]
            )
            .level,
            None
        );
        assert_eq!(
            sentences("Valore 2.5 oggi. Poi altro.").next(),
            Some("Valore 2.5 oggi.")
        );
    }
    #[test]
    fn original_act_only_on_official_path_without_grade() {
        let fact = "La BCE ha tagliato i tassi di interesse.";
        let mut act = report("ecb", fact);
        act.format = "official-record".into();
        act.url =
            "https://www.ecb.europa.eu/press/pr/date/2026/html/ecb.mp261210~abcdef1234.it.html"
                .into();
        let check = judge(fact, &[act.clone()]);
        assert_eq!(check.status, "documented");
        assert_eq!(check.proofs[0].source, "ecb");
        assert!(serde_json::to_value(check).unwrap().get("level").is_none());
        for url in [
            "https://www.ecb.europa.eu.example.org/press/pr/date/2026/html/ecb.mp261210",
            "https://www.ecb.europa.eu/blog/ecb.mp261210",
        ] {
            act.url = url.into();
            assert_ne!(judge(fact, &[act.clone()]).status, "documented");
        }
    }
    #[test]
    fn rate_decisions_match_the_official_wording_in_every_language() {
        // Each fact and published sentence, then its words for a rise and a cut.
        for (lang, fact, passage, facts, published) in [
            (
                "es",
                "El Banco Central Europeo ha {} los tipos de interés en 25 puntos básicos.",
                "El Consejo de Gobierno ha decidido hoy {} los tres tipos de interés oficiales en 25 puntos básicos.",
                ["subido", "reducido"],
                ["subir", "reducir"],
            ),
            (
                "fr",
                "La Banque centrale européenne a {} ses taux de 25 points de base.",
                "Le Conseil des gouverneurs a décidé ce jour de {} les trois taux d’intérêt directeurs de 25 points de base.",
                ["relevé", "abaissé"],
                ["relever", "abaisser"],
            ),
            (
                "de",
                "Die EZB hat die Leitzinsen um 25 Basispunkte {}.",
                "Der EZB-Rat hat heute beschlossen, die drei Leitzinssätze der EZB um 25 Basispunkte {}.",
                ["angehoben", "gesenkt"],
                ["anzuheben", "zu senken"],
            ),
        ] {
            for (said, decided) in [(0, 0), (1, 1), (0, 1), (1, 0)] {
                let fact = fact.replace("{}", facts[said]);
                let act = Source {
                    format: "official-record".into(),
                    url: format!(
                        "https://www.ecb.europa.eu/press/pr/date/2026/html/ecb.mp261210~abcdef1234.{lang}.html"
                    ),
                    ..report("ecb", &passage.replace("{}", published[decided]))
                };
                let check = judge(&fact, &[act]);
                assert_eq!(check.status == "documented", said == decided, "{fact}");
                // Ordinary reporting never documents a decision.
                assert_eq!(judge(&fact, &[report("desk", &fact)]).status, "unknown");
            }
        }
    }
    #[test]
    fn opposition_and_corrections_override_any_score() {
        let yes = report("local", FACT);
        for (text, state) in [
            (
                "La piena non travolge il ponte ferroviario di Parma.",
                "conflict",
            ),
            (
                "Rettifica, la piena travolge il ponte ferroviario di Parma.",
                "correction",
            ),
        ] {
            let check = judge(FACT, &[yes.clone(), report("desk", text)]);
            assert_eq!(check.status, state);
            assert!(check.level.is_none());
        }
    }
    #[tokio::test]
    async fn stale_and_uncited_web_records_cannot_pad_the_lead() {
        let event = Event {
            date: "2026-12-27".into(),
            ..Default::default()
        };
        let mut claims = [Claim {
            text: format!("{FACT} Non è chiaro il bilancio."),
            sources: vec!["local".into()],
            ..Default::default()
        }];
        let mut s = report("local", FACT);
        s.date = "2026-10-10".into();
        attach(
            &mut claims,
            &event,
            &[s, report("other", FACT)],
            "it",
            false,
        )
        .await;
        let check = claims[0].verification.as_ref().unwrap();
        assert_eq!(check.detail, "Non è chiaro il bilancio.");
        assert_eq!(check.status, "unknown");
    }
}

#[test]
#[ignore = "operator supplied public RSS probe, no model requests"]
fn replay_source_checks() {
    let path = std::env::var("RISCONTRO_PROBE_OUTPUT").unwrap();
    let articles: Vec<Source> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    for lang in crate::LANGUAGES {
        let mut exact = 0;
        let mut title = 0;
        let mut total = 0;
        for s in articles
            .iter()
            .filter(|s| s.lang == lang && readable(s))
            .filter(|s| {
                sentences(&s.text)
                    .next()
                    .is_some_and(|p| p.len() > 40 && !p.ends_with('…'))
            })
            .take(20)
        {
            let text = sentences(&s.text).next().unwrap();
            let rows = [(s, s.text.as_str())];
            exact += usize::from(classify(text, &rows, String::new()).level.is_some());
            title += usize::from(classify(&s.title, &rows, String::new()).level.is_some());
            let empty = Source {
                text: String::new(),
                ..s.clone()
            };
            assert_eq!(classify(text, &[(&empty, "")], String::new()).level, None);
            let duplicate = Source {
                id: "copy".into(),
                outlet: "Mirror".into(),
                origin: "Mirror".into(),
                url: "https://mirror.org/story".into(),
                ..s.clone()
            };
            assert!(
                classify(
                    text,
                    &[rows[0], (&duplicate, &duplicate.text)],
                    String::new()
                )
                .proofs
                .len()
                    <= 1
            );
            total += 1;
        }
        eprintln!("{lang} inputs={total} exact={exact} headline={title}");
        assert_eq!(total, 20);
    }
}
