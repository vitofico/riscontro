//! Evidence checks and wire representation for one-request readings.
use super::*;
use crate::{live::terms, types::Reporting};

// A cited station name can contain a frequency. Mask only complete,
// punctuation-delimited names, never the number elsewhere in the prose.
pub(super) fn article_numbers<'a>(
    text: &str,
    lang: &str,
    outlets: impl Iterator<Item = &'a str>,
) -> HashSet<String> {
    let mut prose = text.to_owned();
    for name in outlets {
        if !name.chars().any(char::is_numeric)
            || name.chars().filter(|c| c.is_alphabetic()).count() < 3
        {
            continue;
        }
        let mut spans = Vec::new();
        for (start, _) in prose.match_indices(name) {
            let end = start + name.len();
            let rest = &prose[end..];
            if (start == 0 || prose[..start].ends_with(char::is_whitespace))
                && (rest.is_empty()
                    || rest == "."
                    || rest.starts_with(", ")
                    || rest.starts_with(". ")
                    || rest.starts_with(": "))
            {
                spans.push(start..end);
            }
        }
        for span in spans.into_iter().rev() {
            prose.replace_range(span, "outlet");
        }
    }
    numbers(&prose, lang)
}

pub(crate) fn insufficient(event: &Event, related: &[Event]) -> bool {
    let Ok(items) = checked_passages(event, related) else {
        return true;
    };
    // A timeline cannot turn a solitary headline about today's event into
    // sufficient current reporting. Count only direct/public search results.
    let mut titles: Vec<(_, &str, &str, &str)> = Vec::new();
    let mut brief = false;
    for p in items
        .iter()
        .filter(|p| !p.context_only && (p.event == event.id || p.event == "web-background"))
    {
        let title = terms(p.title);
        let body = terms(&p.text);
        if p.text.chars().count() >= 160 && body.difference(&title).count() >= 10 {
            if matches!(p.outlet, "GOV.UK" | "Europe PMC") && p.event != event.id {
                continue;
            }
            return false;
        }
        if p.text.chars().count() >= 65 && body.difference(&title).count() >= 5 {
            if brief {
                return false;
            }
            brief = true;
        }
        if !quotable(p.title) || title.len() < 3 {
            continue;
        }
        for (old, lang, origin, outlet) in &titles {
            if p.origin.eq_ignore_ascii_case(origin) || p.outlet.eq_ignore_ascii_case(outlet) {
                continue;
            }
            // Translations of the same headline alone add no information.
            if *lang != p.language && !brief {
                continue;
            }
            if title.symmetric_difference(old).count() >= 4
                && title.intersection(old).count() * 4 < 3 * title.len().max(old.len())
            {
                return false;
            }
        }
        titles.push((title, p.language, p.origin, p.outlet));
    }
    true
}

#[derive(Serialize)]
pub(crate) struct Section {
    pub kind: String,
    pub title: String,
    pub claims: Vec<Claim>,
}

pub(crate) fn assemble(
    claims: &mut Vec<Claim>,
    event: &Event,
    related: &[Event],
) -> (Vec<Section>, &'static str) {
    let mut sections: Vec<Section> = vec![];
    let mut origins = Reporting::default();
    let mut body = false;
    let reports: HashMap<_, _> = std::iter::once(event)
        .chain(related.iter().filter(|e| e.id == "web-background"))
        .flat_map(|e| &e.sources)
        .filter(|s| !s.social && !s.local_only())
        .map(|s| (&s.id, s))
        .collect();
    for mut c in std::mem::take(claims) {
        if let Some((kind, title)) = c.section.take() {
            if let Some(section) = sections
                .iter_mut()
                .find(|s| s.kind == kind && s.title == title)
            {
                section.claims.push(c);
            } else {
                sections.push(Section {
                    kind,
                    title,
                    claims: vec![c],
                });
            }
        } else {
            for span in &c.passages {
                if let Some(s) = reports.get(&span.source) {
                    body |= span.text != s.title.trim();
                    // Background excerpts mean this is more than headlines,
                    // but cannot add independent corroboration of today's event.
                    if !s.context_only
                        && !s.primary
                        && !matches!(s.outlet.as_str(), "Wikipedia" | "Europe PMC")
                    {
                        origins.add(&s.outlet, &s.origin);
                    }
                }
            }
            claims.push(c);
        }
    }
    let coverage = if claims.is_empty() {
        "limited"
    } else if !body {
        "headlines"
    } else if origins.count() > 1 {
        "multiple"
    } else {
        "single"
    };
    (sections, coverage)
}

const KINDS: [&str; 9] = [
    "context",
    "impact",
    "timeline",
    "comparison",
    "uncertainty",
    "figures",
    "glossary",
    "people",
    "question",
];
fn label(lang: &str, index: usize) -> &'static str {
    let titles = match lang {
        "it" => [
            "Il contesto",
            "Cosa cambia",
            "Cronologia",
            "Le versioni a confronto",
            "Cosa resta da chiarire",
            "I numeri",
            "Parole chiave",
            "I protagonisti",
        ],
        "es" => [
            "Contexto",
            "Qué cambia",
            "Cronología",
            "Qué dicen las fuentes",
            "Qué falta por aclarar",
            "Las cifras",
            "Términos clave",
            "Protagonistas",
        ],
        "fr" => [
            "Le contexte",
            "Ce qui change",
            "Chronologie",
            "Les points de vue",
            "Les questions en suspens",
            "Les chiffres",
            "Termes clés",
            "Les protagonistes",
        ],
        "de" => [
            "Hintergrund",
            "Was sich ändert",
            "Chronologie",
            "Quellenvergleich",
            "Offene Fragen",
            "Zahlen",
            "Begriffe",
            "Beteiligte",
        ],
        _ => [
            "Background",
            "What changes",
            "Timeline",
            "Comparing accounts",
            "Open questions",
            "Key figures",
            "Key terms",
            "People involved",
        ],
    };
    titles[index]
}

pub(super) fn schema(ids: Vec<String>) -> Value {
    let reference = json!({"type":"string","enum":ids});
    let mut schema = claim_schema(reference.clone(), true);
    schema["required"] = json!(["claims", "extras"]);
    schema["properties"]["extras"] = json!({"type":"array","items":{
        "type":"object","additionalProperties":false,
        "required":["kind","question","text","evidence"],
        "properties":{"kind":{"type":"string","enum":KINDS},"question":{"type":"string"},
        "text":{"type":"string"},"evidence":{"type":"array","items":reference}}
    }});
    schema
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Extra {
    kind: String,
    question: String,
    text: String,
    evidence: Vec<String>,
}

pub(super) fn append_extras(
    output: &mut Vec<Claim>,
    raw: Value,
    catalog: &article::Catalog<'_>,
    passages: &[Passage<'_>],
    lang: &str,
) {
    if output.is_empty() {
        return;
    }
    let Some(rows) = raw.as_array() else { return };
    let mut seen: HashSet<_> = output.iter().map(|c| terms(&c.text)).collect();
    let mut counts = [0usize; 9];
    let mut questions = HashSet::new();
    let aliases = passages.iter().map(|p| (p.id, p.id)).collect();
    for row in rows.iter().take(14) {
        let Ok(Extra {
            kind,
            question,
            text,
            evidence,
        }) = serde_json::from_value(row.clone())
        else {
            continue;
        };
        let Some(i) = KINDS.iter().position(|k| *k == kind) else {
            continue;
        };
        if counts[i]
            >= match kind.as_str() {
                "question" => 3,
                "timeline" => 6,
                _ => 2,
            }
            || text.chars().count() > 500
        {
            continue;
        }
        let title = if kind == "question" {
            if !question.ends_with('?')
                || question.chars().count() > 120
                || question.len() < 6
                || questions.contains(&question.to_lowercase())
            {
                continue;
            }
            question
        } else {
            label(lang, i).into()
        };
        let Ok(evidence) = catalog.references(evidence) else {
            continue;
        };
        // Check the question as well: its premise may contain a number or link.
        let combined = if kind == "question" {
            format!("{title} {text}")
        } else {
            text.clone()
        };
        let row = Statement {
            kind: "overview".into(),
            text: combined,
            evidence,
        };
        let Ok(mut checked) = validate(
            Answer { claims: vec![row] },
            passages,
            false,
            lang,
            &aliases,
            true,
        ) else {
            continue;
        };
        let Some(mut item) = checked.pop() else {
            continue;
        };
        if kind == "comparison" && item.sources.len() < 2 {
            continue;
        }
        if kind == "figures" && numbers(&text, lang).is_empty() {
            continue;
        }
        let keys = terms(&text);
        if keys.is_empty()
            || seen
                .iter()
                .any(|old| keys.intersection(old).count() * 10 >= 9 * keys.len().max(old.len()))
        {
            continue;
        }
        seen.insert(keys);
        if kind == "question" {
            questions.insert(title.to_lowercase());
        }
        item.text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        item.kind = if kind == "uncertainty" {
            "uncertain"
        } else {
            "emphasis"
        }
        .into();
        item.section = Some((kind, title));
        counts[i] += 1;
        output.push(item);
    }
}

// Optional operator benchmark. Never dispatch inference or pass private feeds.
#[tokio::test]
#[ignore = "requires an explicit set of public feeds and network access"]
async fn public_retrieval_benchmark() {
    let root = std::path::PathBuf::from(std::env::var("RISCONTRO_BENCHMARK").unwrap());
    let rows: Vec<(String, String, Vec<Source>)> =
        serde_json::from_slice(&std::fs::read(root.join("public.json")).unwrap()).unwrap();
    let ids: Vec<usize> =
        serde_json::from_slice(&std::fs::read(root.join("ids.json")).unwrap()).unwrap();
    let edition: Vec<_> = rows
        .into_iter()
        .enumerate()
        .map(|(i, (date, _, sources))| {
            assert!(
                sources
                    .iter()
                    .all(|s| !s.local_only() && !s.social && s.private_preview.is_empty())
            );
            Event {
                id: i.to_string(),
                date,
                sources,
                ..Default::default()
            }
        })
        .collect();
    for i in ids.into_iter().take(30) {
        let e = &edition[i];
        let public = crate::research::search(e, &edition).await;
        let related = [Event {
            id: "web-background".into(),
            sources: public,
            ..Default::default()
        }];
        let b = insufficient(e, &related);
        let fixture = serde_json::to_vec(&(&e.sources, &related[0].sources)).unwrap();
        std::fs::write(root.join(format!("case-{i}.json")), fixture).unwrap();
        println!(
            "CASE {i} {} {} {b}",
            e.sources.len(),
            related[0].sources.len()
        );
        tokio::time::sleep(std::time::Duration::from_millis(450)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source(id: &str, title: &str) -> Source {
        Source {
            id: id.into(),
            outlet: id.into(),
            origin: id.into(),
            title: title.into(),
            lang: "it".into(),
            ..Default::default()
        }
    }
    fn event(sources: Vec<Source>) -> Event {
        Event {
            id: "current".into(),
            sources,
            ..Default::default()
        }
    }
    #[test]
    fn station_names_do_not_license_figures() {
        let check = |text| article_numbers(text, "it", ["Radio RTL 102.5"].into_iter());
        assert!(check("Secondo Radio RTL 102.5, la tregua è finita.").is_empty());
        for text in [
            "Radio RTL 102.5, ben 102.5 feriti",
            "Radio RTL 102.55",
            "Radio RTL 102.5%",
            "Altra radio 102.5",
            "Radio RTL 102.5,9",
        ] {
            assert!(!check(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn thin_evidence_stays_free() {
        let lead = source(
            "news",
            "Offensiva russa dopo la tregua, colpita Kiev da un missile",
        );
        let story = event(vec![lead.clone()]);
        assert!(insufficient(&story, &[]));
        let mut more = source(
            "other",
            "Kiev sotto attacco, undici feriti e case senz’acqua",
        );
        let thin = |s: Source| insufficient(&event(vec![lead.clone(), s]), &[]);
        assert!(!thin(more.clone()));
        more.context_only = true;
        assert!(thin(more.clone()));
        more.context_only = false;
        more.local_only = true;
        assert!(thin(more.clone()));
        more.local_only = false;
        more.social = true;
        assert!(thin(more));
        let mut copy = source("another", &lead.title);
        assert!(thin(copy.clone()));
        copy.lang = "en".into();
        copy.title = "Russian attack after truce, missile hits Kyiv".into();
        assert!(thin(copy));
        let mut background = source("history", "Cronaca dei mesi precedenti");
        background.text="Sono terminati i colloqui diplomatici nelle sedi delle diverse capitali europee e sono stati annunciati nuovi incontri tra delegazioni alla fine del prossimo mese nella sede del consiglio.".into();
        assert!(insufficient(
            &story,
            &[Event {
                id: "yesterday".into(),
                sources: vec![background],
                ..Default::default()
            }]
        ));
    }

    #[test]
    fn quoted_background_is_more_than_titles_but_not_current_corroboration() {
        let mut previous = source("before", "Previous agreement");
        previous.context_only = true;
        previous.text = "The parties agreed to a pause.".into();
        let e = event(vec![source("now", "Talks resume today"), previous]);
        assert!(insufficient(&e, &[]));
        let mut rows = vec![Claim {
            passages: e
                .sources
                .iter()
                .map(|s| crate::types::CitedPassage {
                    source: s.id.clone(),
                    text: if s.context_only {
                        s.text.clone()
                    } else {
                        s.title.clone()
                    },
                    translation: None,
                })
                .collect(),
            ..Default::default()
        }];
        assert_eq!(assemble(&mut rows, &e, &[]).1, "single");
    }

    #[test]
    fn supplements_and_cached_citations_stay_bound_to_their_passages() {
        let mut main = source("main", "Riapre il museo");
        main.text = "Il museo è accessibile da sabato. Restano chiuse 3 sale.".into();
        let mut prior = source("old", "La storia del museo");
        prior.context_only = true;
        let e = event(vec![main, prior]);
        let evidence = checked_passages(&e, &[]).unwrap();
        let catalog = article::Catalog::new(&reports_for_model(&e.id, &evidence));
        let valid = json!({"kind":"question","question":"Quali limiti restano?","text":"Restano chiuse 3 sale.","evidence":["P3"]});
        let mut invalid = valid.clone();
        invalid["question"] = json!("Perché restano chiuse 12 sale?");
        let mut rows = vec![Claim {
            kind: "overview".into(),
            text: "Da sabato si può tornare al museo.".into(),
            sources: vec!["main".into()],
            passages: vec![crate::types::CitedPassage {
                source: "main".into(),
                text: e.sources[0].title.clone(),
                translation: None,
            }],
            ..Default::default()
        }];
        append_extras(
            &mut rows,
            json!([invalid,valid,valid,
            {"kind":"context","question":"","text":"Dati inventati.","evidence":["P999"]},
            {"kind":"comparison","question":"","text":"Finto confronto.","evidence":["P1"]},
            {"kind":"context","question":"","text":"<html>","evidence":["P4"]},
            {"kind":"glossary","question":"","text":"Da sabato si può tornare al museo.","evidence":["P2"]},
            {"kind":"context","question":"","text":"Il museo riapre per la stagione.","evidence":["P4"]}]),
            &catalog,
            &evidence,
            "it",
        );
        let mut cached = serde_json::from_value(serde_json::to_value(rows).unwrap()).unwrap();
        let (sections, coverage) = assemble(&mut cached, &e, &[]);
        assert_eq!(coverage, "headlines");
        assert_eq!(cached.len(), 1);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "Quali limiti restano?");
        assert_eq!(sections[0].claims.len(), 1);
        assert_eq!(
            sections[0].claims[0].passages[0].text,
            "Restano chiuse 3 sale."
        );
        assert_eq!(sections[1].title, "Il contesto");
    }
}
