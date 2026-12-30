//! Assess the lead against inspectable evidence, independently of citation count.
//! A score describes the available support, never a probability or a publisher.
mod acts;
pub(crate) mod questions;
use crate::types::{Claim, Event, Source};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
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
    let mut result = Check {
        status: "unknown".into(),
        level: None,
        fact: fact.into(),
        proofs: vec![],
        detail,
        revision: 1,
        checked_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    };
    let keys = anchors(fact);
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
            let agrees = aligned(&keys, passage);
            let contradicts = opposite(&keys, passage);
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
            let required = numbers(fact);
            let found = numbers(passage);
            if !required.is_empty()
                && (required != found || fact.contains('%') != passage.contains('%'))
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
                translated: source.text != text,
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
        fact: claim.text.clone(),
        revision: 2,
        level: Some(2),
        status: "scored".into(),
        checked_at: event.date.clone(),
        proofs,
        detail: String::new(),
    })
}

/// The feed uses an explicit second revision. Keep cached article checks on
/// their original four-point scale. Only score attributable supporting prose.
pub(crate) fn feed_check(fact: &str, sources: &[&Source]) -> Check {
    let rows: Vec<_> = sources
        .iter()
        .filter(|s| {
            !s.origin.trim().is_empty()
                && !s.origin.eq_ignore_ascii_case("unknown")
                && s.joint_agencies.is_empty()
        })
        .map(|&s| (s, s.text.as_str()))
        .collect();
    let mut check = classify(fact, &rows, String::new());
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
    fn news_alone_cannot_document_an_act() {
        let fact = "La BCE ha tagliato i tassi di interesse.";
        assert_eq!(judge(fact, &[report("desk", fact)]).status, "unknown");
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
