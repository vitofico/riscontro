use super::*;
use serde_json::json;
#[test]
fn extracts_keep_attributed_context_without_unfinished_claims() {
    let title = "È morto Riccardo Pizzuti, il cattivo di Bud Spencer e Terence Hill";
    let words = keywords(title);
    assert_eq!(words, ["riccardo", "pizzuti"]);
    let provider = Provider::Wiki("it");
    let url = provider.request(&words).unwrap();
    let params: std::collections::HashMap<_, _> = url.query_pairs().collect();
    assert_eq!(params["gsrsearch"], "riccardo pizzuti");
    assert_eq!(params["gsrlimit"], "1");
    assert!(!params.contains_key("exintro"));
    let mut row = json!({
        "pageid": 42, "title":"Riccardo Pizzuti",
        "extract":"Riccardo Pizzuti, attore italiano.\n== Biografia ==\nHa recitato con Bud Spencer e Terence Hill.\nIl suo primo ruolo fu nel 19..."
    });
    let result = provider.result(&row, &words).unwrap();
    assert_eq!(result.url, "https://it.wikipedia.org/?curid=42");
    row["lastrevid"] = json!(518);
    assert!(
        provider
            .result(&row, &words)
            .unwrap()
            .url
            .ends_with("&oldid=518")
    );
    row["lastrevid"] = Value::Null;
    assert_eq!(
        result.text,
        "Riccardo Pizzuti, attore italiano. Ha recitato con Bud Spencer e Terence Hill."
    );
    let seeds = [("it".into(), coverage_terms(title))];
    assert!(relevance(&seeds, &result).is_some());
    row["extract"] = json!("Riccardo Pizzuti, politico italiano.");
    let other = provider.result(&row, &words).unwrap();
    assert_ne!(other.id, result.id);
    assert!(relevance(&seeds, &other).is_none());
    row["extract"] = json!(
        "Riccardo Pizzuti, ex ministro italiano, ha recitato con Bud Spencer e Terence Hill."
    );
    assert!(relevance(&seeds, &provider.result(&row, &words).unwrap()).is_none());
    row["pageprops"] = json!({"disambiguation":""});
    assert!(provider.result(&row, &words).is_none());
    row["pageprops"] = json!({});
    row["title"] = json!("Elenco degli interpreti");
    assert!(provider.result(&row, &words).is_none());
    row["title"] = json!("Riccardo");
    row["extract"] = json!(format!("{} Pizzuti.", "La stagione è finita. ".repeat(55)));
    assert!(provider.result(&row, &words).is_none());
    row["title"] = json!("Riccardo Pizzuti");
    let bounded = provider.result(&row, &words).unwrap();
    assert!(bounded.text.chars().count() <= 1200);
    assert!(bounded.text.ends_with("finita."));
}

#[test]
fn near_copies_do_not_displace_changed_figures_or_distinct_facts() {
    let event = Event {
        date: "2026-12-22".into(),
        ..Default::default()
    };
    let report = |id: &str, title: &str| Source {
        id: id.into(),
        title: title.into(),
        outlet: id.into(),
        date: event.date.clone(),
        url: format!("https://news.google.com/rss/articles/{id}"),
        ..Default::default()
    };
    assert!(!repeated_headline(
        &title_terms("Budget 2026 governo"),
        &title_terms("Budget 2026 regioni")
    ));
    let reports = distinct(
        &event,
        vec![
            report(
                "a",
                "Morto Riccardo Pizzuti, il cattivo dei film di Bud Spencer aveva 91 anni",
            ),
            report(
                "b",
                "Morto a 91 anni Riccardo Pizzuti, il rivale di Bud Spencer",
            ),
            report("c", "Morto Riccardo Pizzuti a 92 anni"),
            report("d", "Riccardo Pizzuti non aveva 91 anni"),
            report("e", "Riccardo Pizzuti, i ricordi dei colleghi sul set"),
        ],
    );
    assert_eq!(
        reports.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["a", "c", "d", "e"]
    );
}

#[tokio::test]
#[ignore = "public Wikipedia extract check, no inference"]
async fn live_wiki_context() {
    let title = "È morto Riccardo Pizzuti, lo storico cattivo di Bud Spencer e Terence Hill";
    let report = Provider::Wiki("it").lookup(&keywords(title)).await.unwrap();
    assert_eq!(report.title, "Riccardo Pizzuti");
    let n = report.text.chars().count();
    assert!((400..=1200).contains(&n));
    assert!(relevance(&[("it".into(), coverage_terms(title))], &report).is_some());
    println!("WIKI_SOURCE {}", serde_json::to_string(&report).unwrap());
}

#[test]
fn an_excerpt_beats_a_closer_heading_from_the_same_outlet() {
    let report = |title: &str, body: &str| Source {
        id: title.into(),
        url: format!("https://example.test/{}", body.len()),
        lang: "it".into(),
        title: title.into(),
        text: body.into(),
        outlet: "Example".into(),
        ..Default::default()
    };
    let story = Event {
        id: "seed".into(),
        sources: vec![report(
            "In ricordo di Riccardo Pizzuti con Bud Spencer e Terence Hill",
            "A",
        )],
        ..Default::default()
    };
    let edition = [Event {
        id: "other".into(),
        sources: vec![
            report(
                "Riccardo Pizzuti con Bud Spencer e Terence Hill, un ricordo",
                "",
            ),
            report(
                "Riccardo Pizzuti tra film western e Terence Hill",
                "Una carriera nel cinema italiano.",
            ),
        ],
        ..Default::default()
    }];
    let found = public_matches(&story, &edition, &headlines_for_matching(&story));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].text, "Una carriera nel cinema italiano.");
}

#[test]
fn later_context_beats_repeated_headlines_without_changing_manual_search() {
    let seed = Source {
        title: "Addio Riccardo Pizzuti, il cattivo di Bud Spencer e Terence Hill".into(),
        lang: "it".into(),
        ..Default::default()
    };
    let words = vec!["riccardo".into(), "pizzuti".into()];
    let mut xml = String::from("<rss version=\"2.0\"><channel><title>Results</title>");
    for n in 0..10 {
        let (detail, publisher) = match n {
            6 => (
                "con Bud Spencer nello scandalo segreto",
                "Rumours".to_string(),
            ),
            7 => (
                "attore e stuntman nei film di Bud Spencer",
                "Open".to_string(),
            ),
            8 => (
                "attore e stuntman nei film di Bud Spencer",
                "Cinema".to_string(),
            ),
            9 => ("con Bud Spencer nel western", "Archive".to_string()),
            _ => ("aveva 91 anni", format!("Outlet {n}")),
        };
        let year = if n == 9 { 2020 } else { 2026 };
        xml.push_str(&format!("<item><title>Riccardo Pizzuti {detail} {n} - {publisher}</title><link>https://news.google.com/rss/articles/a{n}</link><pubDate>25 Dec {year} 09:00:00 GMT</pubDate></item>"));
    }
    xml.push_str("</channel></rss>");
    let manual = news(xml.as_bytes(), "it", &words, None).unwrap();
    assert_eq!(manual.len(), 6);
    assert_eq!(manual[5].outlet, "Outlet 5");
    let hits = news(xml.as_bytes(), "it", &words, Some("2026-12-25")).unwrap();
    assert!(hits.iter().any(|r| r.outlet == "Open"));
    assert!(!hits.iter().any(|r| r.outlet == "Archive"));
    let wiki = Source {
        text: "Attore e stuntman nei western italiani.".into(),
        ..Default::default()
    };
    let selected = select_news(&seed, &[wiki], hits);
    assert_eq!(selected.len(), 6);
    assert!(!selected.iter().any(|r| r.outlet == "Rumours"));
    assert_eq!(selected[0].outlet, "Outlet 0");
    assert_eq!(selected[1].outlet, "Open");
    assert!(selected[1].url.ends_with("/a7"));
}

fn fixture(outlet: &str, title: &str, date: &str) -> Source {
    Source {
        id: outlet.into(),
        url: format!("https://news.google.com/rss/articles/{outlet}"),
        lang: "en".into(),
        outlet: outlet.into(),
        title: title.into(),
        date: date.into(),
        ..Default::default()
    }
}

#[test]
fn public_topics_expand_and_user_terms_remain_literal() {
    let mut source = fixture(
        "Public",
        "Offensiva russa dopo la tregua, colpita Kiev da un missile",
        "2026-12-26",
    );
    source.lang = "it".into();
    let (native, english) = expansion::queries(&source, &keywords(&source.title), &[]);
    assert_eq!(native, ["kiev", "tregua"]);
    assert_eq!(english, ["kyiv", "truce"]);
    assert!(expansion::matches_query(&english, "kyiv ceasefire", true));
    assert!(!expansion::matches_query(&english, "kyiv ceasefire", false));
    source.title = "Terremoto a Santiago, decine di feriti".into();
    assert_eq!(
        expansion::queries(&source, &keywords(&source.title), &[]).1,
        ["santiago", "earthquake"]
    );
}

#[test]
fn attacks_stay_separate_from_previous_events_and_truce_context() {
    let seed = fixture(
        "Seed",
        "Russian missiles strike Kyiv after Christmas truce",
        "2026-12-26",
    );
    let event = Event {
        date: seed.date.clone(),
        sources: vec![seed.clone()],
        ..Default::default()
    };
    let hits = vec![
        fixture(
            "Prior",
            "Russian missiles strike Kyiv before Christmas truce",
            "2026-12-25",
        ),
        fixture(
            "Other",
            "Russian missiles strike Odesa after Christmas truce",
            "2026-12-26",
        ),
        fixture(
            "Old",
            "Russian missiles strike Kyiv after Christmas truce",
            "2026-12-23",
        ),
        fixture(
            "During",
            "Russian missiles strike Kyiv during Christmas truce",
            "2026-12-25",
        ),
        fixture(
            "Fresh",
            "Kyiv mayor reports missile attack as Christmas truce ends",
            "2026-12-25",
        ),
        fixture(
            "Talks",
            "Kyiv allies urge extension of Christmas truce",
            "2026-12-24",
        ),
        fixture(
            "Duration",
            "Kyiv and Moscow begin a 48-hour Christmas truce",
            "2026-12-24",
        ),
        fixture(
            "OldAttack",
            "Russian missile attack in Kyiv before 48-hour Christmas truce",
            "2026-12-24",
        ),
    ];
    let selected = expansion::balanced_news(&event, &seed, &[], hits, vec![]);
    assert_eq!(
        selected
            .iter()
            .map(|r| (r.outlet.as_str(), r.context_only))
            .collect::<Vec<_>>(),
        [("Fresh", false), ("Duration", true), ("Talks", true)]
    );
    let background = Event {
        sources: selected[1..].to_vec(),
        ..Default::default()
    };
    assert!(eligible(&background).is_none());
    assert!(headlines_for_matching(&background).is_empty());
}

#[test]
fn polysemy_and_publisher_suffixes_do_not_create_corroboration() {
    let title = "El burro de Gaza: una historia de Navidad";
    let seed = fixture("Pressenza", title, "2026-12-24");
    let event = Event {
        date: seed.date.clone(),
        sources: vec![seed],
        ..Default::default()
    };
    for other in [
        "Navidad en Gaza con tres curas argentinos",
        "Fin de Navidad en Can Gazà",
    ] {
        assert!(
            relevance(
                &headlines_for_matching(&event),
                &fixture("Report", other, &event.date)
            )
            .is_none()
        );
    }
    let syndicated = fixture(
        "International Press Agency",
        &format!("{title} - Pressenza"),
        &event.date,
    );
    assert!(distinct(&event, vec![syndicated]).is_empty());
    let seed = "Guasto al sistema di raffreddamento nella stazione spaziale internazionale";
    assert!(
        relevance(
            &[("it".into(), coverage_terms(seed))],
            &fixture(
                "Report",
                "Collegamento dalla Stazione Spaziale Internazionale con astronauti italiani",
                ""
            )
        )
        .is_none()
    );
}

#[test]
fn only_public_excerpts_supply_missing_disambiguation() {
    let seeds = [(
        "en".into(),
        coverage_terms("Seattle museum displays lunar mission artifacts"),
    )];
    let mut report = fixture("Public", "Seattle museum reopens today", "2026-12-25");
    report.private_preview = "Lunar mission artifacts".into();
    assert!(relevance(&seeds, &report).is_none());
    report.text = "The exhibit includes artifacts from a lunar mission.".into();
    assert!(relevance(&seeds, &report).is_some());
    report.local_only = true;
    assert!(relevance(&seeds, &report).is_none());
}

#[test]
fn precise_timing_and_effects_beat_repeated_or_mixed_attack_reports() {
    let seed = fixture(
        "Seed",
        "Russian missiles strike Kyiv after Christmas truce",
        "2026-12-26",
    );
    let event = Event {
        date: seed.date.clone(),
        sources: vec![seed.clone()],
        ..Default::default()
    };
    let hits = [
        (
            "Mixed",
            "Russian missiles strike Kyiv after truce while Finland reports airspace violation",
        ),
        (
            "Early",
            "Russian missiles strike Kyiv amid truce violations",
        ),
        ("Ordinary", "Russian missiles strike Kyiv after the truce"),
        (
            "Timing",
            "Ukraine says Russian ballistic missiles hit Kyiv one hour after Christmas truce",
        ),
        (
            "Warning",
            "Kyiv mayor warns of ballistic missile attack as Christmas truce ends",
        ),
        (
            "Effects",
            "Missiles strike Kyiv after Christmas truce, 11 injured and water supply disrupted",
        ),
    ]
    .into_iter()
    .map(|(outlet, title)| fixture(outlet, title, &seed.date))
    .collect();
    let selected = expansion::balanced_news(&event, &seed, &[], hits, vec![]);
    let first: TitleTerms = selected.iter().take(3).map(|r| r.outlet.clone()).collect();
    assert_eq!(
        first,
        ["Timing", "Warning", "Effects"]
            .into_iter()
            .map(String::from)
            .collect()
    );
    assert!(!selected.iter().any(|r| r.outlet == "Early"));
}

#[test]
fn institutional_keywords_and_recurring_natural_disasters_need_local_evidence() {
    let title = "How Can Africa Design A New Paradigm for Development";
    assert_eq!(keywords(title), ["africa", "design"]);
    let mut event = Event {
        date: "2026-12-25".into(),
        sources: vec![fixture("Public", title, "2026-12-25")],
        ..Default::default()
    };
    for (outlet, other) in [
        (
            "GOV.UK",
            "Milk exports can include non bovine meat to South Africa",
        ),
        (
            "Europe PMC",
            "What hypertension care in Africa can learn from tuberculosis and HIV",
        ),
    ] {
        assert!(!expansion::related(
            &event,
            &headlines_for_matching(&event),
            &fixture(outlet, other, "2018-11-29")
        ));
    }
    event.sources[0].title =
        "Perù: 73 le vittime della frana causata da El Nino, dispersi decine di residenti".into();
    let relevant = |title: &str, date: &str| {
        expansion::related(
            &event,
            &headlines_for_matching(&event),
            &fixture("Public", title, date),
        )
    };
    assert!(!relevant(
        "Perù: frana causata da El Niño, 23 morti",
        "2026-12-22"
    ));
    assert!(!relevant(
        "Frane in Perù: San Gabán, il bilancio e El Niño",
        "2026-12-24"
    ));
    assert!(relevant(
        "Frana causata da El Niño in Perù: 73 vittime e decine di dispersi",
        "2026-12-25"
    ));
}

#[test]
fn current_reporting_and_agreement_terms_have_different_roles() {
    let seed = fixture(
        "Seed",
        "Russian missiles strike Kyiv after Christmas truce",
        "2026-12-26",
    );
    let e = Event {
        date: seed.date.clone(),
        sources: vec![seed.clone()],
        ..Default::default()
    };
    let hits = [
        ("Other", "Gaza announces a 48-hour Christmas truce"),
        (
            "Mixed",
            "Gaza announces a 48-hour ceasefire as Ukraine talks stall",
        ),
        ("Stale", "Ukraine announces Easter ceasefire"),
        (
            "Proposal",
            "Ukraine and allies call for extending two-day truce",
        ),
        (
            "Broker",
            "Russia and Ukraine dispute US-brokered Christmas ceasefire",
        ),
        (
            "Terms",
            "Ucraina, in vigore tregua di 48 ore tra Kiev e Mosca",
        ),
        ("Old", "Russian missiles strike Kyiv after Christmas truce"),
    ]
    .into_iter()
    .map(|(outlet, title)| Source {
        context_only: true,
        ..fixture(outlet, title, "2026-12-24")
    })
    .collect();
    let reports = expansion::balanced_news(&e, &seed, &[], hits, vec![]);
    assert_eq!(
        reports
            .iter()
            .map(|r| r.outlet.as_str())
            .collect::<Vec<_>>(),
        ["Broker", "Terms", "Proposal"]
    );
    assert!(
        reports
            .iter()
            .all(|r| r.context_only && expansion::related(&e, &[], r))
    );
}

#[test]
fn earlier_research_and_decisions_explain_but_never_confirm_the_update() {
    for (topic, earlier) in [
        (
            "Europa telescope maps lunar ice deposits",
            "Europa telescope study reveals buried lunar ice layers",
        ),
        (
            "Oslo council introduces electric delivery rules",
            "Oslo council approves electric delivery ban after consultations",
        ),
    ] {
        let main = fixture("Main", topic, "2026-10-10");
        let event = Event {
            id: "current".into(),
            date: main.date.clone(),
            sources: vec![main.clone()],
            ..Default::default()
        };
        let mut prior = fixture("Prior", earlier, "2026-10-07");
        let old = |source: Source| Event {
            id: "prior".into(),
            sources: vec![source],
            ..Default::default()
        };
        let matches =
            |source| public_matches(&event, &[old(source)], &headlines_for_matching(&event));
        let found = matches(prior.clone());
        assert_eq!(found.len(), 1, "{topic}");
        assert!(found[0].context_only);
        assert!(matches(fixture("Other", "Oslo agrees to new tax ban", "2026-10-08")).is_empty());
        prior.local_only = true;
        assert!(matches(prior).is_empty());
    }
}

#[test]
fn same_step_across_midnight_can_still_bridge_a_personal_headline() {
    let source = Source {
        local_only: true,
        ..fixture(
            "Private",
            "Oslo council introduces electric delivery rules",
            "2026-10-10",
        )
    };
    let event = Event {
        id: "current".into(),
        date: source.date.clone(),
        sources: vec![source],
        ..Default::default()
    };
    let prior = fixture(
        "Public",
        "Oslo council introduces electric delivery rules following public consultations",
        "2026-10-09",
    );
    let other = Event {
        id: "prior".into(),
        sources: vec![prior],
        ..Default::default()
    };
    let found = public_matches(&event, &[other], &headlines_for_matching(&event));
    assert_eq!(found.len(), 1);
    assert!(!found[0].context_only);
}

#[test]
fn earlier_release_must_explain_the_specific_subject() {
    let news = fixture(
        "News",
        "Scotland launches offshore wind training programme",
        "2026-01-21",
    );
    let mut matched = fixture(
        "GOV.UK",
        "Scotland announces offshore wind training programme",
        "2026-01-19",
    );
    assert!(history::same_release(&news, &matched));
    matched.title = "England announces offshore wind training programme".into();
    assert!(!history::same_release(&news, &matched));
    assert!(!history::same_release(
        &fixture(
            "News",
            "Electric vehicle subsidies cut in California",
            "2026-01-21"
        ),
        &fixture(
            "GOV.UK",
            "Electric vehicle subsidies expanded in England",
            "2026-01-19"
        ),
    ));
    matched.title = "Scotland announces offshore fishing rules".into();
    assert!(!history::same_release(&news, &matched));
    matched.title = news.title.clone();
    matched.date = "2025-01-19".into();
    assert!(!history::same_release(&news, &matched));
}

#[test]
fn financial_research_does_not_mix_sessions_or_statistical_periods() {
    let mut event = Event {
        id: "seed".into(),
        date: "2026-12-24".into(),
        sources: vec![fixture(
            "News",
            "Wall Street chiude in calo dopo i dati sui prezzi",
            "2026-12-24",
        )],
        ..Event::default()
    };
    let mut other = fixture(
        "Other",
        "Wall Street chiude in calo dopo i dati sui prezzi al consumo",
        "2026-12-18",
    );
    assert!(!expansion::same_episode(&event, &other));
    other.date = "2026-12-24".into();
    assert!(expansion::same_episode(&event, &other));
    event.sources[0].title = "Istat, inflazione di novembre in Italia".into();
    let mut release = fixture("Istat", "Prezzi al consumo – Novembre 2026", "2026-12-22");
    release.primary = true;
    release.url = "https://www.istat.it/comunicato-stampa/prezzi/".into();
    release.text="La variazione dei prezzi rispetto a ottobre è attribuita soprattutto ai costi degli alimentari. L'aumento su base annua riflette anche le differenze nei costi dei trasporti e dei servizi per le famiglie.".into();
    let matches = |s: Source| {
        public_matches(
            &event,
            &[Event {
                id: "stat".into(),
                sources: vec![s],
                ..Event::default()
            }],
            &headlines_for_matching(&event),
        )
    };
    let found = matches(release.clone());
    assert_eq!(found.len(), 1);
    assert!(found[0].primary);
    assert!(!crate::answers::insufficient(
        &event,
        &[Event {
            id: "web-background".into(),
            sources: found,
            ..Event::default()
        }]
    ));
    release.title = "Prezzi al consumo – Ottobre 2026".into();
    assert!(matches(release).is_empty());
}

const FOLLOW_UP: &str =
    "Crans Montana, Jessica Moretti era consapevole dei rischi 7 anni prima del rogo";
fn follow_up(title: &str) -> Source {
    Source {
        lang: "it".into(),
        origin: "RaiNews".into(),
        ..fixture("RaiNews", title, "2026-12-26")
    }
}

#[tokio::test]
async fn incident_preview_explains_the_event_without_spending_or_repeating_a_wall_of_titles() {
    let seed = follow_up(FOLLOW_UP);
    let extract = "La notte di Capodanno del 2026 un incendio ha colpito il bar Le Constellation di Crans-Montana. Il locale si trova in una stazione sciistica del Canton Vallese, in Svizzera, dove numerose persone si erano riunite per festeggiare il nuovo anno. Il testo successivo menziona una Jessica con un altro cognome.";
    let data = json!({"query":{"pages":[
        {"title":"Crans-Montana","pageid":1,"extract":format!("Comune svizzero. {extract}")},
        {"title":"Incendio di un altro locale","pageid":2,"extract":extract},
        {"title":"Incendio di Crans-Montana","pageid":3,"extract":extract}
    ]}});
    let report = incident::test_select(&seed, &data).unwrap();
    assert!(
        report.context_only && report.url.ends_with("curid=3") && !report.text.contains("Jessica")
    );
    let event = Event {
        id: "current".into(),
        sources: vec![seed.clone()],
        ..Default::default()
    };
    let hits = distinct(&event, vec![report.clone()]);
    assert_eq!(hits.len(), 1);
    let context = Event {
        id: "web-background".into(),
        sources: hits,
        ..Default::default()
    };
    assert!(crate::answers::insufficient(
        &event,
        std::slice::from_ref(&context)
    ));
    let headlines: Vec<_> = (0..8)
        .map(|i| {
            fixture(
                &format!("Outlet{i}"),
                &format!("Secondo aggiornamento {i}"),
                "2026-12-26",
            )
        })
        .map(|s| Source {
            lang: "it".into(),
            ..s
        })
        .collect();
    let preview = serde_json::to_value(
        crate::translation::source_reading(
            event
                .sources
                .iter()
                .chain(&headlines)
                .chain(&context.sources),
            "it",
        )
        .await,
    )
    .unwrap();
    assert_eq!(preview.as_array().unwrap().len(), 2);
    assert_eq!(preview[0]["id"], report.id);
    assert_eq!(preview[0]["text"], report.text);
    assert_eq!(preview[0]["headline"], false);
    assert_eq!(preview[1]["headline"], true);
    assert_ne!(preview[1]["id"], seed.id);
    let second = Source {
        lang: "it".into(),
        origin: "Adnkronos".into(),
        ..fixture(
            "Adnkronos",
            "Crans Montana, il messaggio di Jessica Moretti ai dipendenti sui rischi delle stelline nel locale",
            "2026-12-26",
        )
    };
    let mut articles = event;
    articles.sources.push(second);
    assert!(!crate::answers::insufficient(&articles, &[context]));
}

#[tokio::test]
#[ignore = "live public background and quality gate, no model"]
async fn live_incident_context() {
    for (title, expected, needle) in [
        (FOLLOW_UP, "Incendio di Crans-Montana", "Le Constellation"),
        (
            "Cutro, il processo per il naufragio del 2023",
            "Naufragio di Cutro",
            "febbraio 2023",
        ),
    ] {
        let seed = follow_up(title);
        let event = Event {
            id: "current".into(),
            date: seed.date.clone(),
            sources: vec![seed],
            ..Default::default()
        };
        let hits = search(&event, &[]).await;
        let reference = hits
            .iter()
            .find(|r| r.outlet == "Wikipedia" && r.context_only)
            .unwrap_or_else(|| panic!("Missing background for {expected}"));
        assert_eq!(reference.title, expected);
        assert!(reference.text.contains(needle));
        if title == FOLLOW_UP {
            let opening = reference.text.split(". ").next().unwrap();
            assert!(
                opening.contains("Vallese")
                    && opening.contains("Svizzera")
                    && opening.contains(needle)
            );
            assert_eq!(
                opening_year(&reference.title, opening).as_deref(),
                Some("2026")
            );
        }
        let preview = serde_json::to_value(
            crate::translation::source_reading(event.sources.iter().chain(&hits), "it").await,
        )
        .unwrap();
        assert_eq!(preview[0]["id"], reference.id);
        let context = Event {
            id: "web-background".into(),
            sources: hits.clone(),
            ..Default::default()
        };
        println!(
            "{} matched, {} supporting results, {} excerpt chars, eligible {}",
            expected,
            hits.len(),
            reference.text.chars().count(),
            !crate::answers::insufficient(&event, &[context])
        );
    }
}

#[test]
fn incident_disambiguation_needs_the_event_not_just_the_place() {
    let candidate = |title: &str, year: u16| {
        json!({
            "pageid":33,"title":title,
            "extract":format!("L'incendio di Crans-Montana del {year} si è verificato in un locale della stazione sciistica svizzera. I soccorritori hanno raggiunto il luogo durante la notte e hanno assistito le persone presenti.")
        })
    };
    let valid = candidate("Incendio di Crans-Montana", 2026);
    let select = |title: &str, pages: Vec<Value>| {
        incident::test_select(&follow_up(title), &json!({"query":{"pages":pages}}))
    };
    for headline in [
        "Crans-Montana, un nuovo incendio oggi, ferito un bambino di 7 anni",
        "Crans Montana, il processo per il rogo del 2024",
        "Crans-Montana, il processo per il naufragio",
        "Crans Montana, gli impianti riaprono dopo anni",
        "Crans Montana, indagini sull’incendio e sul crollo",
        "Processo per il rogo di un altro paese nel 2026",
    ] {
        assert!(
            select(headline, vec![valid.clone()]).is_none(),
            "{headline}"
        );
    }
    for candidate in [
        candidate("Incendio di Crans-Montana", 2027),
        candidate("Crans-Montana", 2026),
        candidate("Incendio di Crans-Montana del 2005", 2005),
        candidate("Naufragio di Crans-Montana", 2026),
    ] {
        assert!(select(FOLLOW_UP, vec![candidate]).is_none());
    }
    assert!(
        select(
            FOLLOW_UP,
            vec![valid.clone(), candidate("Incendio di Crans Montana", 1990)]
        )
        .is_none()
    );
    let mut disambiguation = valid.clone();
    disambiguation["pageprops"] = json!({"disambiguation":""});
    assert!(select(FOLLOW_UP, vec![disambiguation]).is_none());
    assert!(select("Crans-Montana, nuove indagini sul rogo", vec![valid]).is_some());
    let private = Source {
        local_only: true,
        ..follow_up(FOLLOW_UP)
    };
    assert!(incident::lookup(&private).is_none());
}

#[test]
fn incident_queries_keep_proper_names_in_all_editions() {
    for (lang, headline, title, text) in [
        (
            "it",
            "Cutro, processo per il naufragio del 2023",
            "Naufragio di Cutro",
            "A Cutro nel 2023 si è verificato il naufragio.",
        ),
        (
            "es",
            "Valencia, investigación sobre la inundación de 2024",
            "Inundación de Valencia de 2024",
            "En Valencia se produjo una inundación en 2024.",
        ),
        (
            "en",
            "Pine Ridge, inquiry into the 2022 fire",
            "2022 Pine Ridge fire",
            "The fire in Pine Ridge occurred in 2022.",
        ),
        (
            "fr",
            "Bois Vert, enquête sur l’incendie de 2025",
            "Incendie de Bois Vert",
            "En 2025 un incendie a touché Bois Vert.",
        ),
        (
            "de",
            "Bergstadt, Prozess zum Brand von 2024",
            "Brand in Bergstadt 2024",
            "Der Brand in Bergstadt ereignete sich 2024.",
        ),
    ] {
        let seed = Source {
            lang: lang.into(),
            ..follow_up(headline)
        };
        let rows =
            json!({"query":{"pages":[{"title":title,"extract":text.repeat(6),"pageid":99}]}});
        assert!(incident::test_select(&seed, &rows).is_some(), "{headline}");
    }
}
