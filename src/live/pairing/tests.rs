// Synthetic edge-level cases. No dependency on a live publisher or model.
use crate::live::{Event, Source, events, events_with_vectors};

fn row(id: &str, title: &str, lang: &str, day: u8) -> Source {
    Source {
        id: id.into(),
        title: title.into(),
        lang: lang.into(),
        date: format!("2026-03-{day:02}"),
        outlet: "Desk".into(),
        origin: "Desk".into(),
        ..Default::default()
    }
}
fn card<'a>(cards: &'a [Event], id: &str) -> &'a Event {
    cards
        .iter()
        .find(|e| e.sources.iter().any(|s| s.id == id))
        .unwrap()
}

#[test]
fn same_incident_keeps_all_links_and_written_lead_regardless_of_order() {
    let mut articles = [
        row("a", "Texas: crollo di un magazzino, tre feriti", "it", 1),
        row("b", "Crolla il capannone in Texas, quattro feriti", "it", 1),
        row("c", "Texas warehouse collapses during storm", "en", 1),
        row("d", "Texas space launch cancelled during storm", "en", 1),
        row("e", "California warehouse collapse", "en", 1),
    ];
    articles[0].format = "video".into();
    articles[1].format = "article".into();
    for _ in 0..articles.len() {
        let cards = events("it", &articles);
        assert_eq!(cards.len(), 3);
        let incident = card(&cards, "a");
        assert_eq!(incident.sources[0].id, "b");
        assert_eq!(incident.sources.len(), 3);
        assert!(incident.sources.iter().all(|s| s.origin == "Desk"));
        assert!(incident.timeline.is_empty());
        articles.rotate_left(1);
    }
}

#[test]
fn casualty_count_requires_compatible_unit_and_place() {
    let base = row("a", "Incidente in Chiapas: pullman, 11 morti", "it", 1);
    for (title, count) in [
        ("Messico: autobus precipita, 11 morti e 9 feriti", 1),
        ("México: accidente de autobús con 11 heridos", 2),
        ("México: accidente del autobús 11", 2),
        ("Oaxaca: accidente de autobús en México, 11 muertos", 2),
    ] {
        let cards = events("it", &[base.clone(), row("b", title, "es", 1)]);
        assert_eq!(cards.len(), count, "{title}");
    }
}

#[test]
fn latest_update_leads_when_both_stories_are_text() {
    let mut first = row(
        "a",
        "Parigi: gemelline di 3 mesi lanciate dalla finestra",
        "it",
        1,
    );
    first.published_at = "2026-03-01T04:30:00Z".into();
    let mut later = row(
        "b",
        "Parigi, morta una delle gemelline di 3 mesi lanciate",
        "it",
        1,
    );
    later.published_at = "2026-03-01T10:00:00Z".into();
    let cards = events("it", &[first, later]);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].sources[0].id, "b");
}

#[test]
fn translation_window_uses_permitted_body_and_preserves_dates() {
    let mut first = row("a", "Perú, reescribiendo la historia", "es", 1);
    first.text = "El gobierno propone reformas en el sistema educativo".into();
    let mut second = row("b", "Peru: rewriting history", "en", 3);
    second.text = "The government proposes reforms in the education system".into();
    let other = row(
        "c",
        "Perù: governance regionale e la storia del paese",
        "it",
        3,
    );
    let cards = events("en", &[first.clone(), second.clone(), other]);
    assert_eq!(cards.len(), 2);
    let group = card(&cards, "a");
    assert_eq!(group.date, first.date);
    assert_eq!(group.sources[0].date, second.date);
    assert_eq!(group.sources[0].id, "b");
    let mut later = second.clone();
    later.date = "2026-03-04".into();
    assert_eq!(events("en", &[first.clone(), later]).len(), 2);
    second.origin = "Another".into();
    assert_eq!(events("en", &[first, second]).len(), 2);
}

#[test]
fn multilingual_acronyms_and_generic_essays() {
    let mut reports = [
        row(
            "a",
            "CESE: la Commissione UE adotti un quadro per il settore energetico",
            "it",
            1,
        ),
        row(
            "b",
            "EESC calls on EU Commission to adopt energy sector framework",
            "en",
            2,
        ),
        row("c", "Mondo verso la pace, stabilità o guerra?", "it", 2),
        row(
            "d",
            "World heading towards peace, stability or war?",
            "en",
            2,
        ),
        row(
            "e",
            "La pace o la guerra nel programma di coalizione",
            "it",
            1,
        ),
        row("f", "Renewables and EU energy consumption", "en", 1),
    ];
    reports[2].text = "Le tensioni internazionali in momenti delicati della storia".into();
    reports[3].text = "International tensions in difficult moments of history".into();
    let vectors = reports.iter().map(|s| (s.id.clone(), vec![1.0])).collect();
    for cards in [
        events("en", &reports),
        events_with_vectors("it", &reports, &vectors),
    ] {
        assert_eq!(cards.len(), 4);
        assert_eq!(card(&cards, "a").sources.len(), 2);
        assert_eq!(card(&cards, "c").sources.len(), 2);
        assert!(cards.iter().all(|e| e.timeline.is_empty()));
    }
}

#[test]
fn semantic_retrieval_needs_body_evidence_below_lexical_gate() {
    let mut pair = [
        row("a", "Una nueva esperanza", "es", 1),
        row("b", "Another dawn", "en", 2),
    ];
    let vectors = pair.iter().map(|s| (s.id.clone(), vec![1.0])).collect();
    assert_eq!(events_with_vectors("en", &pair, &vectors).len(), 2);
    pair[0].text = "Colombia: reformas del sistema educativo nacional".into();
    pair[1].text = "Colombia: reforms to the national education system".into();
    assert_eq!(events("en", &pair).len(), 2);
    assert_eq!(events_with_vectors("en", &pair, &vectors).len(), 1);
}

#[test]
fn mismatched_topics_do_not_become_translations() {
    let reports = [
        row("a", "España aprueba ley de alquileres en Madrid", "es", 1),
        row("b", "Spain approves pension law in Madrid", "en", 2),
    ];
    let vectors = reports.iter().map(|s| (s.id.clone(), vec![1.0])).collect();
    assert_eq!(events_with_vectors("it", &reports, &vectors).len(), 2);
}

#[test]
fn compound_vote_reaches_both_decree_and_explainer() {
    let reports = [
        row("a", "Manovra 2027, voto alla Camera", "it", 1),
        row("b", "Via libera dalla Camera alla manovra 2027", "it", 1),
        row("c", "Il Cdm approva il Milleproroghe", "it", 1),
        row("d", "Manovra 2027, IRPEF e pensioni", "it", 2),
        row(
            "e",
            "La Camera approva la manovra 2027. Milleproroghe per i medici",
            "it",
            3,
        ),
        row("f", "Manovra 2028, IRPEF e pensioni", "it", 3),
    ];
    let cards = events("it", &reports);
    let linked = |a: &str, b: &str| {
        card(&cards, a)
            .links
            .iter()
            .find(|l| l.id == card(&cards, b).id)
            .unwrap()
    };
    assert_eq!(linked("a", "b").kind, "follow-up");
    assert_eq!(linked("b", "a").kind, "background");
    assert_eq!(linked("e", "c").reason, "decree");
    assert_eq!(linked("e", "d").reason, "budget");
    assert!(card(&cards, "f").timeline.is_empty());
}

#[test]
fn contextual_edges_do_not_claim_independent_corroboration() {
    let reports = [
        row("a", "Congreso: lista de 350 diputados", "es", 1),
        row("b", "Perfil de los 350 diputados del Congreso", "es", 2),
        row("c", "Ucraina: inizia la tregua di Natale", "it", 2),
        row("d", "Ucraina: telefonata sulla tregua di Natale", "it", 2),
        row("e", "La huelga del profesorado de Madrid", "es", 1),
        row("f", "Ayuso recibe al profesorado en huelga", "es", 2),
    ];
    let cards = events("it", &reports);
    assert_eq!(cards.len(), 6);
    assert_eq!(card(&cards, "b").links[0].reason, "membership");
    assert_eq!(card(&cards, "c").links[0].kind, "reaction");
    assert_eq!(card(&cards, "e").links[0].reason, "walkout");
    for e in &cards {
        assert_eq!(e.timeline.len(), 1);
        assert_eq!(e.links[0].id, e.timeline[0]);
    }
}

#[test]
fn bounded_thread_keeps_initial_context_and_recent_update() {
    let reports: Vec<_> = (1..=12)
        .map(|d| row(&d.to_string(), "Ukraine Christmas ceasefire", "en", d))
        .collect();
    let cards = events("en", &reports);
    assert!(cards.iter().all(|e| e.timeline.len() <= 6));
    let last = card(&cards, "12");
    for linked in ["1", "11"] {
        assert!(last.timeline.contains(&card(&cards, linked).id));
    }
}

#[test]
#[ignore = "requires a local source snapshot, writes only to a new file"]
fn replay_catalogue() {
    use std::{
        env,
        fs::File,
        io::{BufReader, BufWriter, Write},
    };
    let input = |path| BufReader::new(File::open(path).unwrap());
    let sources: Vec<Source> =
        serde_json::from_reader(input(env::var_os("RISCONTRO_REPLAY_SOURCES").unwrap())).unwrap();
    let vectors = env::var_os("RISCONTRO_REPLAY_VECTORS")
        .map(|path| serde_json::from_reader(input(path)).unwrap())
        .unwrap_or_default();
    let labels = env::var_os("RISCONTRO_REPLAY_LABELS")
        .map(|path| serde_json::from_reader(input(path)).unwrap())
        .unwrap_or_default();
    let pivot = env::var_os("RISCONTRO_REPLAY_PIVOT")
        .map(|path| serde_json::from_reader(input(path)).unwrap())
        .unwrap_or_default();
    let result = crate::live::replay::run(
        || {
            let catalogue =
                crate::live::DayCache::default().build_with_pivot(&sources, &vectors, &[], &pivot);
            let membership = |events: Vec<Event>| {
                events
                    .into_iter()
                    .map(|event| {
                        (
                            event.id,
                            (
                                event.aliases,
                                event
                                    .sources
                                    .into_iter()
                                    .map(|s| s.id)
                                    .collect::<std::collections::BTreeSet<_>>(),
                            ),
                        )
                    })
                    .collect::<std::collections::BTreeMap<_, _>>()
            };
            let canonical = membership(catalogue.edition("it"));
            for lang in crate::LANGUAGES {
                assert_eq!(
                    membership(catalogue.edition(lang)),
                    canonical,
                    "Edition mismatch for {lang}"
                );
            }
            catalogue.edition("it")
        },
        labels,
    );
    let mut output =
        BufWriter::new(File::create_new(env::var_os("RISCONTRO_REPLAY_OUTPUT").unwrap()).unwrap());
    serde_json::to_writer(&mut output, &result).unwrap();
    output.flush().unwrap();
}

#[test]
fn benchmark_distinguishes_candidate_recall_from_vetoes() {
    let mut reports = [
        row("a", "España aprueba ley de alquileres en Madrid", "es", 1),
        row("b", "Spain approves rent law in Madrid", "en", 1),
        row("c", "Spain rejects rent law in Madrid", "en", 1),
        row("d", "Australia at the Olympics", "en", 2),
        row("e", "España propone ley de alquileres en Madrid", "es", 2),
    ];
    reports[1].outlet = "Regional".into();
    reports[1].origin = "Regional".into();
    reports[3].outlet = "Sport".into();
    let labels = serde_json::from_value(serde_json::json!([
        {"left":"a","right":"b","expected":"distinct-origins"},
        {"left":"a","right":"c","expected":"none"},
        {"left":"a","right":"d","expected":"none"},
        {"left":"b","right":"e","expected":"thread"}
    ]))
    .unwrap();
    let result = crate::live::replay::run(|| events("it", &reports), labels);
    let pairs = result["labels"].as_array().unwrap();
    for pair in pairs {
        assert_eq!(pair["actual"], pair["expected"]);
    }
    assert_eq!(pairs[0]["stages"]["cluster"], "selected");
    assert_eq!(pairs[1]["stages"]["cluster"], "vetoed");
    assert_eq!(pairs[2]["stages"]["cluster"], "not-retrieved");
}

#[test]
fn same_title_urls_remain_one_origin() {
    let first = row("a", "New warehouse emissions rule", "en", 3);
    let mut second = first.clone();
    second.id = "b".into();
    second.origin = "wire".into();
    let cards = events("en", &[first, second]);
    assert_eq!(cards.len(), 1);
    let s = &cards[0].sources;
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].origin, s[1].origin);
}

#[test]
fn preview_and_visit_link_despite_other_places_but_not_across_hosts() {
    let reports = [
        row(
            "a",
            "Tomorrow Sánchez will visit military in Germany after France",
            "en",
            1,
        ),
        row("b", "Sánchez military visit to Germany", "en", 2),
        row("c", "Sánchez military visit to Spain", "en", 2),
    ];
    let cards = events("en", &reports);
    let preview = card(&cards, "a");
    assert_eq!(preview.links.len(), 1);
    assert_eq!(preview.links[0].id, card(&cards, "b").id);
    assert_eq!(preview.links[0].kind, "follow-up");
    assert_eq!(preview.links[0].reason, "visit");
    assert!(card(&cards, "c").links.is_empty());
}

#[test]
fn same_day_direction_and_amounts_survive_retrieval_and_translation() {
    for (a, b) in [
        ("France sanctions Russia", "Russia sanctions France"),
        ("Francia sanciona a Rusia", "Russia sanctions France"),
        ("Spain approves rent law", "Spain approves rent law?"),
        ("Madrid attack kills 5", "Madrid attack injures 5"),
        ("Spain budget rises in June", "Spain budget falls in June"),
        (
            "Spain and France approve migration deal",
            "Spain and Germany approve migration deal",
        ),
        (
            "España adopta ley alquileres",
            "España anula ley alquileres",
        ),
        (
            "Spain tax reform rises to 5.2%",
            "Spain tax reform rises to 2.5%",
        ),
        (
            "Spain tax reform rises to 5,2 %",
            "España reforma impuestos 2,5%",
        ),
        (
            "Spain approves budget in Bilbao",
            "Spain approves budget in Toledo",
        ),
        (
            "Spain denies attack on France",
            "Spain confirms attack on France",
        ),
        ("Spain votes for budget", "Spain votes against budget"),
        (
            "Spain first reading budget law",
            "Spain second reading budget law",
        ),
        ("Spain budget January", "Spagna bilancio febbraio"),
        ("Spain budget approved", "Spain budget proposed"),
        (
            "Spain votes to approve rent reform",
            "Spain votes against rent reform",
        ),
        ("Rome rail pass launch", "Rome rail strike"),
        (
            "Italy launches regional rail pass",
            "Italy launches regional rail strike",
        ),
        (
            "Spain will vote to approve rent reform",
            "Spain approves rent reform",
        ),
        (
            "Madrid approves rent cap",
            "Madrid approves rent eviction rules",
        ),
        ("Senate reviews rent cap", "Senate votes on rent cap"),
        ("Rome peace talks on truce", "Geneva peace talks on treaty"),
        ("Nairobi opens seed bank", "Nairobi opens financial bank"),
        ("Atlantic seabed map", "New map of the Pacific seabed"),
        ("Madrid approves rent cap", "Madrid approves eviction rules"),
        ("Spain budget rises 5%", "Spain budget rises -5%"),
        (
            "Spain wildfires engulf Galicia",
            "Spain wildfire engulfs Andalucia",
        ),
    ] {
        let sources = [row("a", a, "en", 1), row("b", b, "es", 1)];
        let vectors = sources.iter().map(|s| (s.id.clone(), vec![1.0])).collect();
        for v in [&crate::live::Vectors::new(), &vectors] {
            assert_eq!(events_with_vectors("it", &sources, v).len(), 2, "{a} / {b}");
        }
    }
}

#[test]
fn complementary_rates_can_describe_the_same_election() {
    for (a, b) in [
        (
            "Madrid regional election: turnout 65%",
            "Madrid regional election: party wins 45%",
        ),
        (
            "Madrid regional election: turnout 5.2%",
            "Madrid regional election: party wins 2.5%",
        ),
        (
            "Madrid regional election: 30% and 45%",
            "Madrid regional election: 65%",
        ),
    ] {
        let first = row("a", a, "en", 1);
        let mut second = row("b", b, "en", 1);
        second.origin = "Other".into();
        second.outlet = "Other".into();
        assert_eq!(events("en", &[first, second]).len(), 1, "{a} / {b}");
    }
}

#[test]
fn normalization_preserves_supported_translations_and_updated_counts() {
    for (a, b) in [
        ("France sanctions Russia", "Francia sanciona a Rusia"),
        (
            "Spain tax reform rises to 5.2%",
            "Spain tax reform rises to 5,20 %",
        ),
        ("Spain budget approved", "Spanish budget proposal approved"),
        (
            "Spain votes to approve rent reform",
            "Spain approves rent reform",
        ),
        (
            "Spain wildfires engulf Galicia",
            "Spain wildfire engulfs Galicia",
        ),
        ("Madrid attack kills 5", "Madrid attack kills 6"),
        (
            "Italy launches regional rail pass",
            "Italia lanza un abono para trenes regionales",
        ),
        (
            "Nairobi opens drought seed bank",
            "A Nairobi apre la banca dei semi",
        ),
        (
            "New map of the Pacific seabed",
            "Un nuevo mapa de los fondos del Pacífico",
        ),
        (
            "Spanish Senate reviews rent cap",
            "El Senado estudia el límite a los alquileres",
        ),
    ] {
        let mut b_row = row("b", b, "es", 1);
        b_row.origin = "Second".into();
        b_row.outlet = "Second".into();
        let articles = [row("a", a, "en", 1), b_row];
        assert_eq!(events("it", &articles).len(), 1, "{a} / {b}");
    }
}

#[test]
fn aliases_match_composed_input_and_whole_phrases() {
    use super::headline;
    assert_eq!(headline("Sánchez"), headline("Sa\u{301}nchez"));
    for title in ["cease‑fire", "alto  el fuego", "cessate il fuoco"] {
        assert_eq!(headline(title), headline("cease-fire"));
    }
    for title in ["US", "U.S.", "EE. UU.", "United States", "Stati Uniti"] {
        assert_eq!(headline(title), headline("USA"));
    }
    assert!(headline("ask us about disunited states").is_disjoint(&headline("USA")));
    assert!(!headline("20.26%").contains("26"));
    assert_eq!(headline("Gennaio"), headline("Enero"));
    assert_eq!(headline("January"), headline("Enero"));
    for phrase in ["tetto agli affitti", "rent cap", "tope a los alquileres"] {
        assert!(headline(phrase).contains("rentcap"));
    }
}

#[test]
fn live_partition_against_curated_fictional_reports() {
    use std::collections::BTreeSet;
    fn pairs(cards: &[Event]) -> BTreeSet<(&str, &str)> {
        cards
            .iter()
            .flat_map(|e| {
                e.sources.iter().flat_map(|a| {
                    e.sources
                        .iter()
                        .filter(move |b| b.id > a.id)
                        .map(move |b| (a.id.as_str(), b.id.as_str()))
                })
            })
            .collect()
    }
    let reports: Vec<Source> =
        serde_json::from_str(include_str!("../../../fixtures/reports.json")).unwrap();
    let expected = crate::ingest::events("it");
    let expected = pairs(&expected);
    assert_eq!(expected.len(), 24);
    let actual = events("it", &reports);
    let found = pairs(&actual);
    let recovered = found.intersection(&expected).count();
    eprintln!(
        "{} groups, {recovered}/24 within-event pairs, {} false positives",
        actual.len(),
        found.difference(&expected).count()
    );
    for n in [2, 4, 5, 7] {
        let group = card(&actual, &format!("it{n}"));
        for lang in ["en", "es"] {
            assert!(group.sources.iter().any(|s| s.id == format!("{lang}{n}")));
        }
    }
    assert!(found.is_subset(&expected));
    assert!(recovered >= 17);
}

#[test]
fn same_day_french_and_german_incidents_keep_incompatible_reports_apart() {
    for (english, french, german, distinct) in [
        (
            "Texas warehouse collapse",
            "Effondrement d’un entrepôt au Texas",
            "Lagerhalle in Texas eingestürzt",
            "Lagerhalle in Kalifornien eingestürzt",
        ),
        (
            "Mexico bus crash in Chiapas: 11 dead",
            "Mexique : accident de bus au Chiapas, 11 morts",
            "Busunglück in Chiapas, Mexiko: 11 Tote",
            "Busunglück in Chiapas, Mexiko: 11 Verletzte",
        ),
        (
            "Ukraine Russia ceasefire deal",
            "Accord de cessez-le-feu entre l’Ukraine et la Russie",
            "Ukraine und Russland: Waffenstillstandsabkommen",
            "Ukraine und Russland: kein Waffenstillstandsabkommen",
        ),
    ] {
        let mut sources = [
            row("a", english, "en", 1),
            row("b", french, "fr", 1),
            row("c", german, "de", 1),
        ];
        for s in &mut sources {
            s.outlet.clone_from(&s.id);
            s.origin.clone_from(&s.id);
        }
        let cards = events("de", &sources);
        assert_eq!(cards.len(), 1, "{english}");
        assert_eq!(cards[0].reporting_origins(), 3);
        assert_eq!(cards[0].sources[0].lang, "de");
        let mut other = row("d", distinct, "de", 1);
        other.outlet = "Other".into();
        let vectors = [("a".to_string(), vec![1.]), ("d".to_string(), vec![1.])]
            .into_iter()
            .collect();
        assert_eq!(
            events_with_vectors("en", &[sources[0].clone(), other], &vectors).len(),
            2,
            "{distinct}"
        );
    }
}

#[test]
fn duplicate_headline_cannot_split_a_wire_origin() {
    let mut articles = [
        row("a", "Texas warehouse collapse", "en", 1),
        row("b", "Texas warehouse collapse", "en", 1),
        row("c", "Warehouse collapse in Texas", "en", 1),
    ];
    for item in &mut articles {
        item.outlet.clone_from(&item.id);
        item.origin = "Reuters".into();
    }
    for i in 0..2 {
        articles[0].origin = if i == 0 { "a" } else { "Reuters" }.into();
        articles[1].origin = if i == 0 { "Reuters" } else { "b" }.into();
        let cards = events("en", &articles);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].sources.len(), 3);
        assert_eq!(cards[0].reporting_origins(), 1);
        assert!(cards[0].sources.iter().all(|s| s.origin == "Reuters"));
    }
}

#[test]
fn different_newsrooms_require_a_shared_event_and_verified_midnight_window() {
    let mut first = row("a", "Muere la actriz Elena Rossi a los 76 años", "es", 1);
    first.published_at = "2026-03-01T23:15:00Z".into();
    let mut other = row(
        "b",
        "Addio a Elena Rossi, la cantante aveva 76 anni",
        "it",
        2,
    );
    other.outlet = "Independent".into();
    other.origin = "Independent".into();
    let check = |second: &Source| events("en", &[first.clone(), second.clone()]);
    assert_eq!(check(&other).len(), 2);
    other.published_at = "2026-03-02T13:00:00Z".into();
    assert_eq!(check(&other).len(), 2);
    other.published_at = "2026-03-02T01:00:00Z".into();
    let cards = check(&other);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].reporting_origins(), 2);
    assert!(
        cards[0]
            .sources
            .iter()
            .any(|s| s.id == "b" && s.date == "2026-03-02")
    );
    for title in [
        "Addio a Elena Rossi, aveva 67 anni",
        "Addio a Elena Martelli, aveva 76 anni",
        "Elena Rossi, cinque successi al cinema",
    ] {
        other.title = title.into();
        assert_eq!(check(&other).len(), 2, "{title}");
    }
}

#[test]
fn matching_names_and_pivot_cannot_override_distinct_people_or_actions() {
    let pairs = [
        (
            "Hollywood actor David Evans dies at 75",
            "Hollywood actor David Jones dies at 75",
        ),
        (
            "Police arrested Alex Reed in Boston over stolen diamonds",
            "Police released Alex Reed in Boston over stolen diamonds",
        ),
        (
            "Paris mayor Sofia Rossi opens the central research library",
            "Madrid mayor Sofia Rossi opens the central research library",
        ),
    ];
    for (a, b) in pairs {
        let first = row("a", a, "en", 1);
        let mut second = row("b", b, "de", 1);
        second.outlet = "Second".into();
        second.origin = "Second".into();
        let pivot = crate::live::Pivot::from([("b".into(), a.into())]);
        let cards = crate::live::DayCache::default()
            .build_with_pivot(&[first, second], &Default::default(), &[], &pivot)
            .edition("en");
        assert_eq!(cards.len(), 2, "{a} / {b}");
    }
}

#[test]
fn english_pivot_requires_original_evidence_and_preserves_wire_credit() {
    let first = row(
        "a",
        "Tokyo museum returns rare bronze sculpture to Milan",
        "en",
        1,
    );
    let mut second = row("b", "Tokyo: bronzo antico restituito a Milano", "it", 1);
    second.outlet = "Second".into();
    second.origin = "Second".into();
    let pair = [first.clone(), second];
    let pivot = crate::live::Pivot::from([(
        "b".into(),
        "Tokyo museum returns rare bronze sculpture to Milan".into(),
    )]);
    assert_eq!(events("it", &pair).len(), 2);
    let view = crate::live::DayCache::default()
        .build_with_pivot(&pair, &Default::default(), &[], &pivot)
        .edition("it");
    assert_eq!(view.len(), 1);
    assert_eq!(view[0].sources[0].title, pair[1].title);
    assert_eq!(view[0].reporting_origins(), 1);
    assert!(
        view[0]
            .sources
            .iter()
            .any(|s| s.origin_basis == "translated-copy")
    );
    let mut original = first.clone();
    original.published_at = "2026-03-01T23:30:00Z".into();
    let mut wire = row("b", &first.title, "en", 2);
    wire.published_at = "2026-03-02T01:00:00Z".into();
    wire.outlet = "Second".into();
    wire.origin = "dpa".into();
    let cards = events("en", &[original, wire]);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].reporting_origins(), 1);
    assert!(cards[0].sources.iter().all(|s| s.origin == "dpa"));
}

#[test]
fn matching_a_rare_phrase_requires_consistent_action_and_provenance() {
    let mut a = row(
        "a",
        "Two Danish sailors missing after tanker struck off Madagascar",
        "en",
        1,
    );
    a.published_at = "2026-03-01T14:00:00Z".into();
    let mut b = row(
        "b",
        "Two Danish seafarers missing after projectile hits oil tanker off Madagascar",
        "en",
        1,
    );
    b.published_at = "2026-03-01T16:00:00Z".into();
    b.outlet = "Gazette".into();
    b.origin = "Gazette".into();
    let paired = events("en", &[a.clone(), b.clone()]);
    assert_eq!(paired.len(), 1);
    assert_eq!(paired[0].reporting_origins(), 2);
    b.title = b.title.replace("missing", "rescued");
    assert_eq!(events("en", &[a.clone(), b.clone()]).len(), 2);
    b.title = format!("{}!", a.title.to_uppercase());
    let mut group = vec![a];
    super::add_source(&mut group, b);
    assert_eq!(group[0].origin, group[1].origin);
}

#[test]
fn declared_translations_share_one_reporting_family() {
    let mut a = row("one", "New test for bicycles", "en", 1);
    let mut b = row("two", "Una prova per le biciclette", "it", 2);
    a.url = "https://example.org/en".into();
    b.url = "https://example.org/it".into();
    a.translations.push(crate::live::digest(&b.url));
    let cards = events("it", &[a.clone(), b.clone()]);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].sources.len(), 2);
    assert_eq!(cards[0].reporting_origins(), 1);
    b.clipped_title = true;
    b.title.clone_from(&a.title);
    assert_eq!(events("it", &[a, b]).len(), 2);
}

#[test]
fn explicit_units_approximations_and_branch_ids() {
    use super::{headline, matching};
    for text in [
        "move of 25 bp",
        "move of 0.25 percentage points",
        "quarter-point move",
        "25 basis points",
    ] {
        assert!(headline(text).contains("movement:25"), "{text}");
    }
    let conflict = |a: &str, b: &str| matching::conflict(&headline(a), &headline(b));
    assert!(conflict("rate move 25 bp", "rate move 50 bp"));
    assert!(!conflict("inflation about 3%", "inflation 2.98%"));
    assert!(conflict("inflation 3%", "inflation 2.98%"));
    assert!(conflict("inflation about 3%", "inflation 2.4%"));
    assert!(conflict(
        "budget 2027 introduced in 2026",
        "budget 2026 introduced in 2026"
    ));
    assert!(!matching::different_place(
        &headline("Italian official on Madrid incident"),
        &headline("Madrid incident Spain")
    ));
    assert!(!matching::different_place(
        &headline("Palau Olímpic Badalona"),
        &headline("Palau Olímpic Barcelona")
    ));
}

#[test]
fn same_day_elections_do_not_cross_borders() {
    // Synthetic negative labels, with identical subject, stage and vector.
    for (a, b) in [
        ("Ghana", "Kenya"),
        ("Ghanaian", "Kenyan"),
        ("Ghanese", "Kenia"),
        ("Ghanesi", "Keniota"),
        ("Senegal", "Nigeria"),
        ("Uganda", "Tanzania"),
        ("Accra", "Nairobi"),
    ] {
        let title =
            |place| format!("{place} national election commission announces final vote results");
        let first = row("a", &title(a), "en", 1);
        let mut second = row("b", &title(b), "en", 1);
        second.outlet = "Other".into();
        second.origin = "Other".into();
        let data = [first, second];
        let vectors = std::collections::HashMap::from([
            ("a".into(), vec![1., 0.]),
            ("b".into(), vec![1., 0.]),
        ]);
        let cards = events_with_vectors("en", &data, &vectors);
        assert_eq!(cards.len(), 2, "{a} and {b}");
    }
}

#[test]
fn toll_updates_keep_one_card_across_languages_and_editions() {
    let mut articles = [
        row(
            "a",
            "Camerun, almeno nove morti nella calca prima del concerto del rapper Tiakola",
            "it",
            1,
        ),
        row(
            "b",
            "Nine women killed in crowd crush before French rapper’s show in Cameroon",
            "en",
            1,
        ),
        row(
            "c",
            "Camerun, almeno 9 morti nella calca prima del concerto di Tiakola",
            "it",
            1,
        ),
        row(
            "d",
            "At least 21 dead in crowd crush before rapper Tiakola’s concert in Cameroon",
            "en",
            1,
        ),
        row(
            "e",
            "Kamerun: Tote bei Massenpanik vor Konzert von Rapper Tiakola",
            "de",
            1,
        ),
        row(
            "f",
            "Au Cameroun, une bousculade avant un concert de Tiakola provoque la mort d’au moins 21 personnes",
            "fr",
            1,
        ),
        row(
            "g",
            "Camerun, almeno 21 morti nella calca all’ingresso dello stadio della capitale per il concerto del rapper Tiakola",
            "it",
            1,
        ),
        row(
            "h",
            "Camerún, 21 muertos en una estampida antes del concierto de Tiakola",
            "es",
            1,
        ),
    ];
    for s in &mut articles {
        s.outlet = s.id.clone();
        s.origin = s.id.clone();
        s.url = format!("https://example.org/{}", s.id);
    }
    articles[6].published_at = "2026-03-01T13:43:21Z".into();
    let vectors = articles.iter().map(|s| (s.id.clone(), vec![1.0])).collect();
    for cards in [
        events("it", &articles),
        events_with_vectors("it", &articles, &vectors),
    ] {
        let group = &card(&cards, "a").sources;
        assert_eq!(group[0].id, "g");
        for s in &articles {
            if s.id != "b" {
                assert!(group.iter().any(|r| r.url == s.url), "missing {}", s.id);
            }
        }
        assert_eq!(
            cards.iter().map(|e| e.sources.len()).sum::<usize>(),
            articles.len()
        );
    }
}

#[test]
fn similar_incidents_cannot_bridge_different_names_places_or_days() {
    let reports = [
        row(
            "a",
            "Kenya, 9 morti nella calca al concerto di Solana",
            "it",
            1,
        ),
        row(
            "b",
            "Kenya, 21 morti nella calca al concerto di Solana",
            "it",
            1,
        ),
        row(
            "c",
            "Kenya, 21 morti nella calca al concerto di Selene",
            "it",
            1,
        ),
        row(
            "d",
            "Ghana, 21 morti nella calca al concerto di Solana",
            "it",
            1,
        ),
        row(
            "e",
            "Kenya, 21 morti nella calca al concerto di Solana",
            "it",
            2,
        ),
        row(
            "f",
            "Kenya, 21 feriti nella calca al concerto di Solana",
            "it",
            1,
        ),
        row(
            "g",
            "Kenya, 21 morti nella calca al concerto di Solana a Nairobi",
            "it",
            1,
        ),
    ];
    let vectors = reports.iter().map(|s| (s.id.clone(), vec![1.0])).collect();
    let cards = events_with_vectors("it", &reports, &vectors);
    assert_eq!(card(&cards, "a").sources.len(), 2);
    assert_eq!(card(&cards, "a").id, card(&cards, "b").id);
}

#[test]
fn named_incident_capacity_requires_matching_evidence_for_every_link() {
    let mut sources: Vec<_> = (1..=12)
        .map(|i| {
            row(
                &format!("r{i}"),
                &format!("Paris, {i} dead in hotel Aurora fire"),
                "en",
                1,
            )
        })
        .collect();
    sources.extend([
        row("other", "Paris, 12 dead in hotel Borealis fire", "en", 1),
        row(
            "follow",
            "Paris, investigation after 12 dead in hotel Aurora fire",
            "en",
            1,
        ),
        row("short", "Paris, 12 dead in hotel fire", "en", 1),
    ]);
    let mut clipped = row("clipped", "Paris, 12 dead in hotel Aurora fire", "en", 1);
    clipped.clipped_title = true;
    sources.push(clipped);
    for _ in 0..2 {
        let cards = events("en", &sources);
        assert_eq!(card(&cards, "r1").sources.len(), 12);
        assert!(
            card(&cards, "r1")
                .sources
                .iter()
                .all(|s| s.id.starts_with('r'))
        );
        sources.reverse();
    }
}

#[test]
fn casualty_templates_preserve_other_numbers_and_units() {
    let title = |line: u8, toll: u8, unit: &str| {
        format!(
            "Madrid, deragliamento sulla linea {line} della metropolitana vicino alla fermata centrale, {toll} {unit}"
        )
    };
    let keys = |line, toll, unit| super::headline(&title(line, toll, unit));
    let original = keys(8, 3, "feriti");
    let matches = |other| {
        original
            .intersection(&other)
            .any(|k| k.starts_with("toll:"))
    };
    assert!(matches(keys(8, 11, "feriti")));
    assert!(!matches(keys(7, 11, "feriti")));
    assert!(!matches(keys(8, 11, "morti")));
    let cards = events(
        "it",
        &[
            row("a", &title(8, 3, "feriti"), "it", 1),
            row("b", &title(8, 11, "feriti"), "it", 1),
            row("c", &title(7, 11, "feriti"), "it", 1),
            row("d", &title(8, 11, "morti"), "it", 1),
        ],
    );
    assert_eq!(card(&cards, "a").id, card(&cards, "b").id);
    assert_eq!(cards.len(), 3);
}

#[test]
fn stages_negations_and_months_agree_across_languages() {
    use super::headline as h;
    let conflict = |a: &str, b: &str| super::matching::conflict(&h(a), &h(b));
    for (a, b) in [
        ("Le parlement adopte la loi", "Parliament adopts the law"),
        (
            "Parliament adopted the law",
            "Il parlamento adotta la legge",
        ),
        ("Vote du budget en juin", "Voto bilancio giugno"),
        ("Vote du budget en mars", "Voto bilancio marzo"),
    ] {
        assert!(!conflict(a, b), "{a} / {b}");
    }
    for (a, b) in [
        ("Parliament adopts the law", "Parliament rejects the law"),
        ("Vote du budget en juin", "Vote du budget en juillet"),
        ("Haushalt im Juni", "Haushalt im Juli"),
        ("Vote le 8 mars", "Vote le 8 mai"),
    ] {
        assert!(conflict(a, b), "{a} / {b}");
    }
    for title in ["Mission sur Mars", "Il governo non cade mai"] {
        assert!(h(title).is_disjoint(&["march".into(), "may".into()].into()));
    }
    for (title, negative) in [
        ("Le Sénat n'approuve pas le budget", true),
        ("Le Sénat ne veut pas du budget", true),
        ("The Senate won't approve the budget", true),
        ("The Senate won’t approve the budget", true),
        ("Incendie dans le Pas-de-Calais", false),
        ("Un pas vers la paix", false),
    ] {
        assert_eq!(h(title).contains("negation"), negative, "{title}");
    }
}

#[test]
fn separate_reversals_routes_and_neighboring_cities() {
    for (a, b) in [
        (
            "Sospeso lo sciopero ferroviario nazionale in Italia",
            "Revocato lo sciopero ferroviario nazionale in Italia",
        ),
        (
            "Sciopero nazionale dei voli venerdì a Roma",
            "Sciopero nazionale dei treni venerdì a Roma",
        ),
        (
            "Un incendie ferme le port de Marseille",
            "Un incendie ferme le port de Bordeaux",
        ),
        (
            "Incendio, chiuso aeroporto di Palermo",
            "Incendio, riapre aeroporto di Palermo",
        ),
    ] {
        let first = row("first", a, "it", 8);
        let mut next = row("second", b, "it", 8);
        next.outlet = "News".into();
        next.origin = "News".into();
        let cards = events("it", &[first, next]);
        assert_eq!(cards.len(), 2, "{a} and {b}");
    }
}

#[test]
fn central_banks_need_the_same_actor_direction_units_and_stage() {
    let a = row(
        "a",
        "European Central Bank cuts deposit rate by 25 basis points",
        "en",
        3,
    );
    for (text, lang, count) in [
        ("EZB senkt Einlagensatz um einen Viertelpunkt", "de", 1),
        ("La BCE riduce i tassi di 0,25 punti percentuali", "it", 1),
        ("La BCE baisse ses taux de 25 points de base", "fr", 1),
        ("La Fed riduce i tassi di 25 punti base", "it", 2),
        ("ECB raises deposit rate by 25 bp", "en", 2),
        ("ECB cuts deposit rate by 50 bp", "en", 2),
        ("ECB minutes explain why it cut rates by 25 bp", "en", 2),
        ("ECB could cut deposit rate by 25 basis points", "en", 2),
        ("ECB holds rates after 25 bp cut", "en", 2),
    ] {
        let mut b = row("b", text, lang, 3);
        b.outlet = "Other".into();
        b.origin = "Other".into();
        for pair in [[a.clone(), b.clone()], [b.clone(), a.clone()]] {
            let cards = events_with_vectors(
                "en",
                &pair,
                &[("a".into(), vec![1., 0.]), ("b".into(), vec![1., 0.])].into(),
            );
            assert_eq!(cards.len(), count, "{text}");
        }
    }
}

#[test]
fn final_counts_stay_separate_from_recounts_and_early_results() {
    let a = row(
        "a",
        "Kenya election commission publishes final vote results",
        "en",
        1,
    );
    for (text, count) in [
        ("Kenia publica los resultados finales de las elecciones", 1),
        (
            "Kenya election commission publishes provisional vote results",
            2,
        ),
        (
            "Kenya election commission orders recount after final vote results",
            2,
        ),
        ("Uganda election commission publishes final vote results", 2),
    ] {
        let mut b = row("b", text, "es", 1);
        b.outlet = "Other".into();
        assert_eq!(events("en", &[a.clone(), b]).len(), count, "{text}");
    }
}
