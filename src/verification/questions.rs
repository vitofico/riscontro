//! Candidate answers are publisher quotes. The server never learns which
//! questions a reader has selected. Nothing here changes the evidence score.
use super::{Source, has, is_correction, negative, sentences, tentative};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Answer {
    kind: String,
    source: String,
    quote: String,
}

fn classify(line: &str) -> Option<&'static str> {
    if !(10..=320).contains(&line.chars().count())
        || line.contains(['?', '…'])
        || line.ends_with("...")
    {
        return None;
    }
    let numeric = line.bytes().any(|c| c.is_ascii_digit());
    let currency =
        line.contains(['€', '£', '$']) || has(line, "euros|euro|dollars|pounds|dollari|dólares");
    let kind = if numeric
        && currency
        && has(
            line,
            "costs|will cost|price is|price of|priced at|fare is|costa|costerà|prezzo è|prezzo di|cuesta|costará|precio es|coûte|coûtera|prix de|kostet|preis beträgt",
        ) {
        "price"
    } else if numeric
        && has(
            line,
            "starts|sales start|sales begin|begins|goes on sale|on sale from|available from|takes effect|opens on|reopens on|in vigore dal|a partire dal|in vendita dal|inizia|partirà|empieza|comienza|a partir del|entra en vigor|en vente le|à partir du|débute|commence|ab dem|startet|beginnt|tritt am",
        )
        && has(
            line,
            "january|february|march|april|may|june|july|august|september|october|november|december|gennaio|febbraio|marzo|aprile|maggio|giugno|luglio|agosto|settembre|ottobre|novembre|dicembre|enero|febrero|abril|mayo|junio|julio|septiembre|octubre|noviembre|diciembre|janvier|février|mars|avril|mai|juin|juillet|août|septembre|octobre|décembre|januar|februar|märz|juni|juli|oktober|dezember",
        )
    {
        "start"
    } else if has(
        line,
        "covers|includes|applies to|valid in|spans|copre|comprende|include|si applica|valido in|cubre|incluye|se aplica|comprend|couvre|concerne|s applique|umfasst|gilt für|gilt in",
    ) && has(
        line,
        "regions|networks|routes|cities|trains|stations|residents|tenants|renewals|households|workers|students|regioni|reti|tratte|città|treni|stazioni|residenti|famiglie|inquilini|lavoratori|studenti|regiones|redes|rutas|ciudades|trenes|estaciones|residentes|hogares|estudiantes|régions|réseaux|villes|gares|habitants|locataires|ménages|regionen|netze|strecken|städte|züge|bahnhöfe|haushalte|mieter",
    ) {
        "scope"
    } else if has(
        line,
        "approved|rejected|adopted|voted against|passed the bill|reopened|reopens|cancelled|canceled|approvato|approva|respinto|respinge|riaperto|riapre|annullato|aprobó|aprobado|rechazó|reabrió|cancelado|approuvé|adopté|rejeté|rouvert|annulé|verabschiedet|beschlossen|abgelehnt|wiedereröffnet|abgesagt",
    ) {
        "outcome"
    } else {
        return None;
    };
    (!tentative(line) && !negative(line) && !has(line,
        "if|unless|would|unlikely|rumour|rumor|unconfirmed|isn t|didn t|won t|hasn t|pushed back|delayed|postponed|pending|ruled out|yet to|previously|used to|draft|estimated|subject to|may cost|may start|potrà|se il|se la|rinviata|forse|bozza|ipotizzato|si fuera|aplazado|quizás|borrador|reporté|devrait|projet de|wenn|voraussichtlich|verschoben|entwurf"))
        .then_some(kind)
}

pub(crate) fn extract(rows: &[&Source], lang: &str) -> Vec<Answer> {
    let mut found = BTreeMap::new();
    let mut prices = BTreeSet::new();
    let mut outcomes = BTreeSet::new();
    for &s in rows {
        if !crate::research::searchable(s) || s.retrospective || s.outlet.trim().is_empty() {
            continue;
        }
        if is_correction(s) {
            return Vec::new();
        }
        let priority = (s.lang == lang, s.primary, &s.date);
        for line in sentences(&s.text).take(16) {
            let Some(kind) = classify(line) else { continue };
            if kind == "price" {
                let currency = if line.contains('€') || has(line, "euro|euros") {
                    "EUR"
                } else if line.contains('£') || has(line, "pounds") {
                    "GBP"
                } else {
                    "$"
                };
                prices.insert((currency, super::numbers(line)));
            }
            if kind == "outcome" {
                outcomes.insert(has(line,
                    "rejected|voted against|cancelled|canceled|respinto|respinge|annullato|rechazó|cancelado|rejeté|annulé|abgelehnt|abgesagt"));
            }
            let entry = found.entry(kind).or_insert((priority, s, line));
            if priority > entry.0 {
                *entry = (priority, s, line);
            }
        }
    }
    found
        .into_iter()
        .filter(|(k, _)| match *k {
            "price" => prices.len() == 1,
            "outcome" => outcomes.len() == 1,
            _ => true,
        })
        .map(|(kind, (_, s, quote))| Answer {
            kind: kind.into(),
            source: s.id.clone(),
            quote: quote.into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn report(text: &str) -> Source {
        Source {
            id: "pass".into(),
            outlet: "Daily".into(),
            title: "Regional pass".into(),
            lang: "en".into(),
            text: text.into(),
            ..Default::default()
        }
    }
    #[test]
    fn exact_quotes_only() {
        let s = report(
            "A price has yet to be announced. The monthly pass spans several regional networks.",
        );
        let answers = extract(&[&s], "en");
        assert_eq!(answers.len(), 1);
        assert_eq!(answers[0].kind, "scope");
        assert_eq!(
            answers[0].quote,
            "The monthly pass spans several regional networks."
        );
        assert_eq!(answers[0].source, s.id);
        for line in [
            "The pass costs €29.",
            "Il prezzo è di 29 euro.",
            "El abono cuesta 29 euros.",
            "Le billet coûte 29 euros.",
            "Die Karte kostet 29 Euro.",
        ] {
            assert_eq!(classify(line), Some("price"));
        }
        for line in [
            "Sales begin next month.",
            "Il prezzo non è di 29 euro.",
            "Would the pass cost €29?",
            "It starts in 2026.",
            "The bill was not approved.",
            "The proposed pass costs $53.",
            "May the pass be approved?",
            "The price is €25…",
        ] {
            assert_eq!(classify(line), None);
        }
        assert_eq!(classify("La vendita inizia il 3 giugno."), Some("start"));
        assert_eq!(classify("Parliament rejected the bill."), Some("outcome"));
    }
    #[test]
    fn conflicting_prices_or_ineligible_sources_stay_pending() {
        let mut a = report("The pass costs €29.");
        let b = report("The pass costs €56.");
        assert!(extract(&[&a, &b], "en").is_empty());
        assert!(extract(&[&a, &report("The pass costs $29.")], "en").is_empty());
        assert!(
            extract(
                &[
                    &report("The law was approved."),
                    &report("The law was rejected.")
                ],
                "en"
            )
            .is_empty()
        );
        assert_eq!(
            classify("El descuento se aplica a los residentes."),
            Some("scope")
        );
        assert_eq!(
            classify("Sales start at ticket offices on 4 January."),
            Some("start")
        );
        assert_eq!(classify("A price of €29 was ruled out."), None);
        a.social = true;
        assert!(extract(&[&a], "en").is_empty());
        a.social = false;
        a.context_only = true;
        assert!(extract(&[&a], "en").is_empty());
        a.context_only = false;
        a.local_only = true;
        assert!(extract(&[&a], "en").is_empty());
        assert!(extract(&[&b, &report("Correction: we misstated the price.")], "en").is_empty());
    }
}
