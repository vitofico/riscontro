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

pub(super) fn anchored(passage: &str, quote: &str) -> bool {
    let passage: String = passage.nfc().collect();
    let quote: String = quote.nfc().collect();
    passage.match_indices(&quote).any(|(start, _)| {
        let before = &passage[..start];
        let after = &passage[start + quote.len()..];
        if clipped(before, &quote) || clipped(&quote, after) {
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
    quote
        .to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|w| {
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
