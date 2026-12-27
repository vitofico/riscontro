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

#[path = "quality.rs"]
mod quality;

pub(crate) fn insufficient(event: &Event, related: &[Event]) -> bool {
    // Score only evidence that survives privacy, ID, excerpt and input limits.
    let Ok(items) = checked_passages(event, related) else {
        return true;
    };
    !quality::enough(&items, &event.id)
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
        assert!(thin(more.clone()));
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

    fn rich_report(id: &str) -> Source {
        let mut s = source(id, "Riapre il ponte di Ravenna");
        s.text = "Durante i sei mesi di lavori i tecnici hanno sostituito tre pilastri lesionati dalla piena del fiume. Da lunedì i camion potranno attraversare il ponte soltanto nelle ore notturne, mentre per le biciclette rimarrà aperta una corsia separata.".into();
        s
    }

    #[test]
    fn translated_market_reference_needs_details_beyond_the_asset() {
        let mut reference = rich_report("Wikipedia");
        reference.title = "Pension fund".into();
        reference.text = "A pension fund pools assets to finance retirement benefits for participants. In defined benefit plans the employer generally bears the investment risk. In defined contribution plans the amounts available depend on the performance of investments.".into();
        reference.context_only = true;
        let free = |headline| {
            insufficient(
                &event(vec![
                    source(
                        "one",
                        "Fondo pensione, scadenza dicembre per comunicare contributi non dedotti",
                    ),
                    source("two", headline),
                    reference.clone(),
                ]),
                &[],
            )
        };
        assert!(free("Fondo pensione aumenta gli investimenti in Italia"));
        assert!(!free(
            "Fondo pensione, ecco quali contributi dichiarare entro dicembre"
        ));
    }

    #[test]
    fn credits_and_unrelated_appearances_do_not_unlock_a_reading() {
        let mut item = source("one", "Food groups challenge policy");
        item.text = "Originally published on the website with an image courtesy of the photographer. This article was published in October in several languages. It was written through a joint investigation by numerous independent reporters and international media organisations. Food groups challenged the policy in court.".into();
        assert!(insufficient(&event(vec![item]), &[]));
        let mut wiki = rich_report("Wikipedia");
        wiki.title = "Jean Dupont".into();
        wiki.reference_kind = "encyclopedia".into();
        wiki.outlet = "Renamed encyclopedia".into();
        wiki.context_only = true;
        let mut search = event(vec![
            source("one", "Jean Dupont announces tax policy"),
            source("two", "Jean Dupont attends family wedding"),
            wiki,
        ]);
        search.id = "research-sample".into();
        assert!(insufficient(&search, &[]));
    }

    #[test]
    fn only_developed_excerpts_unlock_a_single_report() {
        let mut s = rich_report("locale");
        assert!(!insufficient(&event(vec![s.clone()]), &[]));
        for text in [
            "Riapre il ponte di Ravenna. A Ravenna riapre il ponte.",
            "A Ravenna il ponte sarà riaperto al traffico. "
                .repeat(9)
                .as_str(),
            "Abbonati per avere accesso agli approfondimenti e alle inchieste della nostra redazione. Iscriviti alla newsletter per ricevere ogni giorno tutti gli aggiornamenti sulle notizie della tua città.",
            "Read more about the background to this important decision in our full article. Sign up now for daily updates and exclusive interviews from our journalists and correspondents covering this developing story.",
            "Il ponte riapre. La ricostruzione delle arcate danneggiate durante il maltempo dello scorso gennaio ha richiesto la collaborazione tra i tecnici comunali e numerosi professionisti del settore, che hanno deciso di…",
        ] {
            s.text = text.into();
            assert!(insufficient(&event(vec![s.clone()]), &[]), "{text}");
        }
    }

    #[test]
    fn complementary_reports_count_once_per_origin_and_text() {
        let mut a = source("a", "Ravenna, riapre il ponte stradale dopo i lavori");
        a.text = "I tecnici hanno sostituito quattro travi in acciaio e rinforzato gli argini del canale lungo il lato orientale.".into();
        let mut b = source(
            "b",
            "Ravenna, il ponte è di nuovo percorribile in bicicletta",
        );
        b.text = "Il comune ha riservato ai ciclisti la corsia verso il porto per evitare altri incidenti durante le ore di punta.".into();
        let thin = |b| insufficient(&event(vec![a.clone(), b]), &[]);
        assert!(!thin(b.clone()));
        b.origin = "A".into();
        assert!(thin(b.clone()));
        b.origin = "b".into();
        b.text = format!("{} Le ultime notizie dalla redazione locale.", a.text);
        assert!(thin(b));
        // The same server fixture is used in scripts/ask-smoke.mjs.
        let mut rent = crate::ingest::events("en")
            .into_iter()
            .find(|e| e.id == "rent-proposal")
            .unwrap();
        assert!(!insufficient(&rent, &[]));
        rent.sources.retain(|s| s.id == "es6");
        assert!(insufficient(&rent, &[]));
    }

    #[test]
    fn direct_and_research_paths_require_substantial_matched_context() {
        let a = source("a", "Ravenna, riapre il ponte stradale");
        let b = source("b", "Ravenna, traffico limitato sul ponte per i camion");
        let mut background = rich_report("storia");
        background.context_only = true;
        let thin = |b: Source, c: Source| {
            let main = event(vec![a.clone()]);
            let web = Event {
                id: "web-background".into(),
                sources: vec![b.clone(), c.clone()],
                ..Default::default()
            };
            let mut research = event(vec![a.clone(), b, c]);
            research.id = "research-sample".into();
            let free = insufficient(&main, &[web]);
            assert_eq!(free, insufficient(&research, &[]));
            free
        };
        assert!(!thin(b.clone(), background.clone()));
        assert!(thin(source("copy", &a.title), background.clone()));
        assert!(thin(
            source("unrelated", "Nuove regole per i voli internazionali"),
            background.clone()
        ));
        assert!(thin(
            Source {
                origin: "a".into(),
                ..b.clone()
            },
            background.clone()
        ));
        assert!(thin(
            b.clone(),
            Source {
                social: true,
                ..background.clone()
            }
        ));
        assert!(thin(
            b.clone(),
            Source {
                local_only: true,
                ..background.clone()
            }
        ));
        assert!(thin(
            b.clone(),
            Source {
                text: String::new(),
                ..background.clone()
            }
        ));
        assert!(thin(
            b,
            Source {
                title: "Lancio della sonda".into(),
                text: background.text.replace("ponte", "razzo"),
                ..background
            }
        ));
    }

    #[test]
    fn reference_material_alone_cannot_substitute_for_current_reporting() {
        let lead = event(vec![source("news", "Ravenna, riapre il ponte")]);
        let free = |s| {
            insufficient(
                &lead,
                &[Event {
                    id: "web-background".into(),
                    sources: vec![s],
                    ..Default::default()
                }],
            )
        };
        for outlet in ["Wikipedia", "Europe PMC", "GOV.UK"] {
            let mut item = rich_report(outlet);
            item.primary = true;
            assert!(free(item));
        }
        let mut agency = rich_report("Comune");
        agency.primary = true;
        assert!(!free(agency));
    }

    #[test]
    fn multilingual_coverage_needs_the_actual_background_text() {
        let lead = event(vec![source(
            "news",
            "Offensiva russa dopo la tregua, colpita Kiev da un missile",
        )]);
        let mut other = source(
            "second",
            "Ukraine says Russian ballistic missiles hit Kyiv hour after Christmas truce",
        );
        other.lang = "en".into();
        let mut statement = source(
            "GOV.UK",
            "Joint statement on the holiday ceasefires in Ukraine",
        );
        statement.context_only = true;
        statement.primary = true;
        statement.lang = "en".into();
        let mut background = Event {
            id: "web-background".into(),
            sources: vec![other, statement],
            ..Default::default()
        };
        assert!(insufficient(&lead, std::slice::from_ref(&background)));
        background.sources[1].text = "The parties announced an initial ceasefire between Ukraine and Russia from December 24th through December 26th. The statement proposed extending that pause continuously through January 8th across land, sea and air.".into();
        assert!(!insufficient(&lead, &[background]));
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
                    translation_withheld: false,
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
                translation_withheld: false,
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
