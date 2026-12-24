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
    let result = crate::live::replay::run(|| events_with_vectors("it", &sources, &vectors), labels);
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
