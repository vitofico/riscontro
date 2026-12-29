//! Narrow lexical safeguards for unsupported claims. These rules check a
//! few explicit contradictions and do not establish truth or entailment.
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || is_combining_mark(c)
}
fn separator(c: char) -> bool {
    matches!(c, '.' | ',' | '/' | '-' | ':' | '–' | '\u{202f}' | '\u{a0}')
}
fn clipped(left: &str, right: &str) -> bool {
    let mut l = left.chars().rev();
    let mut r = right.chars();
    let (Some(a), Some(b)) = (l.next(), r.next()) else {
        return false;
    };
    if word_char(a) && word_char(b) {
        return true;
    }
    if a.is_numeric() && separator(b) && r.next().is_some_and(char::is_numeric)
        || b.is_numeric() && separator(a) && l.next().is_some_and(char::is_numeric)
    {
        return true;
    }
    if a.is_numeric() && right.trim_start().starts_with(['%', '€', '£', '$', '¥'])
        || b.is_numeric() && left.trim_end().ends_with(['−', '+', '€', '£', '$', '¥'])
    {
        return true;
    }
    matches!(a, '\'' | '’')
        && b.is_alphabetic()
        && left[..left.len() - a.len_utf8()].ends_with(char::is_alphabetic)
        || matches!(b, '\'' | '’')
            && a.is_alphabetic()
            && right[b.len_utf8()..].starts_with(char::is_alphabetic)
}

pub(crate) fn anchored(passage: &str, quote: &str) -> bool {
    let passage: String = passage.nfc().collect();
    let quote: String = quote.nfc().collect();
    // A repeated fragment cannot identify its speaker or subject.
    if quote.is_empty()
        || passage
            .match_indices(&quote)
            .filter(|(start, _)| {
                !clipped(&passage[..*start], &quote)
                    && !clipped(&quote, &passage[*start + quote.len()..])
            })
            .take(2)
            .count()
            != 1
    {
        return false;
    }
    passage.match_indices(&quote).any(|(start, _)| {
        let before = &passage[..start];
        let after = &passage[start + quote.len()..];
        if clipped(before, &quote) || clipped(&quote, after) {
            return false;
        }
        // The text inside quotation marks alone can omit who actually spoke.
        // Require attributed speech to retain the introducing clause.
        let prefix = before
            .trim_end()
            .trim_end_matches(['“', '«', '"', '„'])
            .trim_end_matches([' ', ':', ',']);
        if before.trim_end().ends_with(['“', '«', '"', '„'])
            && !prefix.is_empty()
            && prefix.rsplit(['.', '!', '?']).next().is_some_and(|s| {
                crate::live::normalized_title(s)
                    .split(|c: char| !c.is_alphabetic())
                    .any(|w| {
                        matches!(
                            w,
                            "said"
                                | "says"
                                | "dijo"
                                | "afirmo"
                                | "declaro"
                                | "disse"
                                | "detto"
                                | "dichiara"
                                | "dichiarato"
                                | "afferma"
                                | "dit"
                                | "declare"
                                | "affirme"
                                | "erklart"
                                | "erklarte"
                                | "sagt"
                                | "sagte"
                        )
                    })
            })
        {
            return false;
        }
        let previous = before
            .split_whitespace()
            .next_back()
            .unwrap_or("")
            .to_lowercase();
        !matches!(
            previous.as_str(),
            "not"
                | "no"
                | "non"
                | "never"
                | "mai"
                | "nunca"
                | "nicht"
                | "kein"
                | "keine"
                | "pas"
                | "jamais"
        )
    })
}

pub(super) fn explicit_correction(quote: &str) -> bool {
    let lower = quote.to_lowercase();
    if [
        "demanded",
        "demand for",
        "demands",
        "requested",
        "requests",
        "called for",
        "asks for",
        "seeks",
        "no correction",
        "no retraction",
        "pide una",
        "pidió una",
        "chiede una",
        "chiesto una",
        "demande une",
        "fordert eine",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        return false;
    }
    lower.split(|c: char| !c.is_alphabetic()).any(|w| {
        matches!(
            w,
            "correction"
                | "corrected"
                | "erratum"
                | "errata"
                | "retraction"
                | "retracted"
                | "correzione"
                | "corretto"
                | "corretta"
                | "rettifica"
                | "rettificato"
                | "rettificata"
                | "corrige"
                | "corrección"
                | "rectificación"
                | "rectifica"
                | "rectificó"
                | "corrigió"
                | "corregido"
                | "corregida"
                | "corrigé"
                | "corrigée"
                | "rectificatif"
                | "korrektur"
                | "berichtigt"
                | "korrigiert"
        )
    })
}

pub(super) fn consensus(text: &str) -> bool {
    let text = text
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    [
        "toutes les sources concordent",
        "toutes les sources sont d’accord",
        "alle quellen stimmen überein",
        "all outlets agree",
        "all sources agree",
        "all reports agree",
        "both outlets agree",
        "todas las fuentes coinciden",
        "todos los medios coinciden",
        "todos coinciden",
        "tutte le fonti concordano",
        "tutte le testate concordano",
        "tutti concordano",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
}

// Return a polarity only for unambiguous mentions of an approval. A translated
// rejection need not include a literal negation token.
pub(super) fn approval(text: &str) -> Option<bool> {
    let text = text.to_lowercase().replace(['’', '\''], "");
    let mut negated = false;
    let mut polarity = None;
    for word in text
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
    {
        match word {
            "not" | "never" | "no" | "non" | "nunca" | "mai" | "wasnt" | "werent" | "isnt"
            | "didnt" | "pas" | "jamais" | "nicht" | "niemals" => negated = true,
            "è" | "ha" | "stata" | "stato" | "fue" | "sido" | "se" | "been" | "yet" | "ancora"
            | "todavía" | "aún" | "été" | "encore" | "noch" => {}
            "approve" | "approved" | "aprobó" | "aprobado" | "aprobada" | "approvato"
            | "approvata" | "approuvé" | "approuvée" | "genehmigt" | "verabschiedet" => {
                let positive = !negated;
                if polarity.is_some_and(|p| p != positive) {
                    return None;
                }
                polarity = Some(positive);
                negated = false;
            }
            _ => negated = false,
        }
    }
    polarity
}

pub(super) fn publication_date(text: &str, date: &str) -> bool {
    // Metadata can date the report itself, not the action it describes.
    let text = text.to_lowercase();
    let mut found = false;
    for (before, _) in text.match_indices(date) {
        let prefix = text[..before].trim_end();
        if ![
            "publié le",
            "publiée le",
            "article du",
            "veröffentlicht am",
            "bericht vom",
            "reported on",
            "published on",
            "dated",
            "published",
            "report of",
            "report from",
            "publicado el",
            "publicada el",
            "informó el",
            "informe del",
            "borrador anterior del",
            "pubblicato il",
            "pubblicata il",
            "articolo del",
            "riferito il",
            "datato",
            "datata",
        ]
        .iter()
        .any(|marker| {
            prefix
                .strip_suffix(marker)
                .is_some_and(|s| !s.ends_with(char::is_alphanumeric))
        }) {
            return false;
        }
        found = true;
    }
    found
}

#[test]
fn require_unambiguous_context() {
    assert!(!anchored(
        "He did not approve the motion.",
        "approve the motion"
    ));
    assert!(!anchored(
        "A said all agreed. B said all agreed.",
        "said all agreed"
    ));
    assert!(anchored(
        "A said all agreed. B said all agreed.",
        "A said all agreed"
    ));
    assert!(!explicit_correction("The mayor demanded a correction."));
    assert!(!explicit_correction("The editor called for a retraction."));
    assert!(explicit_correction("Correction: the result was amended."));
}

pub(super) fn effects(text: &str) -> bool {
    let normalized = crate::live::normalized_title(text);
    normalized.split(|c: char| !c.is_alphabetic()).any(|w| {
        matches!(
            w,
            "impact"
                | "effects"
                | "consequences"
                | "consequence"
                | "impacto"
                | "efectos"
                | "consecuencias"
                | "impatto"
                | "effetti"
                | "conseguenze"
                | "effets"
                | "auswirkungen"
                | "folgen"
        )
    })
}
#[test]
fn agreement_on_dates_cannot_support_effects() {
    assert!(effects("All reports agree on the effects of the vote"));
    assert!(!effects("The vote is on Thursday"));
    assert!(effects("Le conseguenze del voto"));
}

#[test]
fn keep_introduced_speech_attributed() {
    let statement = "The minister quoted her opponent, who said: “We should resign.”";
    assert!(!anchored(statement, "We should resign."));
    assert!(anchored(statement, statement));
    for (statement, bare) in [
        (
            "Der Minister erklärte: „Wir treten zurück.“",
            "Wir treten zurück.",
        ),
        (
            "Le ministre a déclaré : « Nous démissionnons. »",
            "Nous démissionnons.",
        ),
    ] {
        assert!(!anchored(statement, bare), "{statement}");
        assert!(anchored(statement, statement));
    }
}

/// Reference material may describe procedures, but it cannot document a fresh vote.
pub(super) fn present_action(text: &str) -> bool {
    let lower = text.to_lowercase().replace(['’', '\''], " ");
    let words: Vec<_> = lower.split(|c: char| !c.is_alphabetic()).collect();
    words.iter().any(|w| {
        matches!(
            *w,
            "today" | "oggi" | "hoy" | "heute" | "hui" | "tonight" | "stamattina"
        )
    }) && words.iter().any(|w| {
        matches!(
            *w,
            "vote"
                | "voted"
                | "voting"
                | "votes"
                | "voto"
                | "votazione"
                | "votato"
                | "votó"
                | "votación"
                | "voté"
                | "scrutin"
                | "abstimmung"
                | "abgestimmt"
                | "issued"
                | "emanato"
                | "emitió"
                | "erlassen"
                | "publié"
        )
    })
}

// A quoted critic and the official repeating the quote are different speakers.
// Keep the role in the paraphrase even if the personal name is unavailable.
pub(super) fn retains_opponent(quote: &str, claim: &str) -> bool {
    let intro = quote
        .split_once(['“', '«', '"', '„'])
        .map(|p| p.0)
        .unwrap_or(quote);
    if intro == quote
        && !quote.to_lowercase().split_whitespace().any(|w| {
            matches!(
                w,
                "said"
                    | "quoted"
                    | "stated"
                    | "disse"
                    | "citato"
                    | "dijo"
                    | "citado"
                    | "déclaré"
                    | "sagte"
                    | "zitiert"
            )
        })
    {
        return true;
    }
    let mentions = |s: &str| {
        s.split(|c: char| !c.is_alphabetic()).any(|word| {
            matches!(
                word.to_lowercase().as_str(),
                "opponent"
                    | "rival"
                    | "adversary"
                    | "avversario"
                    | "avversaria"
                    | "rivale"
                    | "adversario"
                    | "adversaria"
                    | "adversaire"
                    | "gegner"
                    | "gegnerin"
                    | "kontrahent"
            )
        })
    };
    let attribution = if mentions(intro) {
        intro
    } else if quote.contains(['“', '«', '"', '„'])
        && mentions(quote)
        && quote.split(['“', '«', '"', '„']).skip(1).any(|s| {
            mentions(s)
                && s.split_whitespace().any(|word| {
                    matches!(
                        word.trim_end_matches([',', ':']),
                        "said" | "stated" | "disse" | "dijo" | "sagte" | "déclaré"
                    )
                })
        })
    {
        quote
    } else {
        return true;
    };
    if !mentions(claim) {
        return false;
    }
    // Keep an explicitly named critic, including when a minister quotes them indirectly.
    let mut words = attribution.split_whitespace();
    while let Some(w) = words.next() {
        if mentions(w)
            && let Some(name) = words.next()
        {
            let name = name.trim_matches(|c: char| !c.is_alphabetic());
            if name.chars().next().is_some_and(char::is_uppercase)
                && name.chars().count() > 1
                && !claim
                    .split(|c: char| !c.is_alphabetic())
                    .any(|part| part == name)
            {
                return false;
            }
        }
    }
    true
}

// Government reference material remains background unless the quoted passage
// itself records an issuance on the document date.
pub(super) fn issued_order(quote: &str, day: &str) -> bool {
    if day.len() != 10
        || chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").is_err()
        || !quote.contains(day)
    {
        return false;
    }
    let q = quote.to_lowercase();
    ![
        "not ",
        "never ",
        " no ",
        "non ",
        "pas ",
        "nicht ",
        "could ",
        "would ",
        "proposed ",
        "example",
        "if ",
        "may ",
        "?",
    ]
    .iter()
    .any(|x| q.contains(x))
        && [
            "issued the order",
            "issued an order",
            "order was issued",
            "emanato il decreto",
            "emitió la orden",
            "publié le décret",
            "verordnung erlassen",
        ]
        .iter()
        .any(|x| q.contains(x))
}

pub(super) fn current_assertion(text: &str) -> bool {
    let s = crate::live::normalized_title(text);
    s.split(|c: char| !c.is_alphabetic()).any(|w| {
        matches!(
            w,
            "today"
                | "oggi"
                | "hoy"
                | "heute"
                | "tonight"
                | "stamattina"
                | "announced"
                | "annunciato"
                | "anuncio"
                | "annonce"
                | "angekundigt"
                | "issued"
                | "emanato"
                | "emitio"
                | "erlassen"
                | "voted"
                | "resigned"
                | "dimesso"
                | "dimitio"
                | "demissionne"
                | "zuruckgetreten"
        )
    })
}

// Preserve ordered numeric witnesses in each independently dated correction.
// This also prevents a paraphrase from swapping old and new amounts.
pub(super) fn ordered_figures(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .collect()
}
