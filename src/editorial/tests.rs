use super::*;
use crate::episodes::Episode;

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2025, 5, 6).unwrap()
}
fn midnight() -> DateTime<Utc> {
    day().and_hms_opt(0, 0, 0).unwrap().and_utc()
}
fn article(id: &str, title: &str) -> Event {
    let date = day().to_string();
    Event {
        id: id.into(),
        date: date.clone(),
        title: title.into(),
        display_lang: "en".into(),
        sources: vec![Source {
            id: id.into(),
            outlet: id.into(),
            origin: id.into(),
            title: title.into(),
            date,
            published_at: "2025-05-06T15:00:00Z".into(),
            lang: "en".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}
#[test]
fn inspectable_context_is_never_an_extra_vote() {
    let mut lead = article(
        "lead",
        "Norway and Sweden discuss borders and exchange 120 prisoners",
    );
    let mut other = article("more", "120 prisoners released in Norway and Sweden");
    for e in [&mut lead, &mut other] {
        let s = &mut e.sources[0];
        s.url = format!("https://example.org/{}", e.id);
        s.outlet = "Daily".into();
        s.origin = "Daily".into();
    }
    lead.sources[0].text = "The two leaders held talks today.".into();
    other.sources[0].text = "Norway and Sweden released 120 prisoners yesterday.".into();
    editor::assess(
        std::slice::from_mut(&mut lead),
        "en",
        &Default::default(),
        None,
        &Default::default(),
    );
    let preview = |e: &Event| crate::verification::preview(&lead, std::slice::from_ref(e), "en");
    assert_eq!(preview(&other).unwrap().source, "more");
    for i in 0..13 {
        let mut e = other.clone();
        let s = &mut e.sources[0];
        match i {
            0 => s.social = true,
            1 => s.local_only = true,
            2 => s.private_preview = "hidden".into(),
            3 => s.context_only = true,
            4 => s.retrospective = true,
            5 => s.lang = "fr".into(),
            6 => s.origin = "unknown".into(),
            7 => s.date.clear(),
            8 => s.text = s.text.replace("120", "at least 120"),
            9 => s.title = s.title.replace("prisoners", "cars"),
            10 => s.text = s.text.replace("released", "did not release"),
            11 => s.text = s.text.replace("prisoners", "cars"),
            _ => s.url = "http://example.org/news".into(),
        }
        assert_eq!(preview(&e).unwrap().source, "lead", "{i}");
    }
    let mut rows = vec![lead, other];
    let index = select(&rows, "en", midnight());
    let prepared = prepare(&mut rows, "en", midnight());
    assert_eq!(
        serde_json::to_value(index).unwrap(),
        serde_json::to_value(prepared).unwrap()
    );
    let check = &rows[0].insight.as_ref().unwrap().check;
    assert!(check.level.is_none() && check.proofs.is_empty());
    assert_eq!(check.status, "unknown");
}

#[test]
fn finite_stable_and_unchanged() {
    let mut rows: Vec<_> = [
        "Maple forests",
        "New hospital",
        "Olympic hosts",
        "Piano competition",
        "A budget vote",
        "Museum opens",
        "Harvest begins",
    ]
    .iter()
    .enumerate()
    .map(|(i, t)| article(&i.to_string(), t))
    .collect();
    let original = serde_json::to_string(&rows).unwrap();
    let a = select(&rows, "en", midnight());
    assert_eq!(a.items.len(), 5);
    assert_eq!(original, serde_json::to_string(&rows).unwrap());
    rows.reverse();
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&select(&rows, "en", midnight())).unwrap()
    );
}

#[test]
fn completion_requires_both_named_countries_and_a_current_explicit_statement() {
    let title = "Frankreich und Deutschland beenden Gefangenenaustausch";
    let mut lead = article("first", title);
    lead.sources[0].lang = "de".into();
    lead.sources[0].url = "https://example.org/news".into();
    lead.sources[0].text = "Gespräche gehen weiter.".into();
    let mut other = article("second", "120 prisoners freed in Germany-France exchange");
    other.sources[0].url = "https://example.net/report".into();
    other.sources[0].text =
        "France and Germany have completed a prisoner exchange, with 120 prisoners released."
            .into();
    let verify = |claim: &str, report: &Event| {
        let mut e = lead.clone();
        e.title = claim.into();
        e.sources[0].title = claim.into();
        editor::assess(
            std::slice::from_mut(&mut e),
            "de",
            &Default::default(),
            None,
            &Default::default(),
        );
        writing::compose(&e, std::slice::from_ref(report), "de")
            .unwrap()
            .1
    };
    let checked = verify(title, &other);
    assert_eq!(checked.level, Some(1));
    assert_eq!(checked.fact, title);
    assert_eq!(checked.proofs.len(), 1);
    assert_eq!(checked.excerpt.unwrap().passage, other.sources[0].text);
    for bad in [
        "Frankreich und Spanien beenden Gefangenenaustausch",
        "Frankreich und Deutschland beenden zweiten Gefangenenaustausch",
        "Frankreich und Deutschland beenden Gefangenenaustausch mit 120 Personen",
        "Frankreich und Deutschland beenden Gefangenenaustausch?",
    ] {
        assert_eq!(verify(bad, &other).level, None);
    }
    for n in 0..15 {
        let mut changed = other.clone();
        let s = &mut changed.sources[0];
        match n {
            0 => s.title = s.title.replace("120", "121"),
            1 => s.text = s.text.replace("France", "Spain"),
            2 => s.title = s.title.replace("France", "Spain"),
            3 => s.text = s.text.replace("have completed", "could complete"),
            4 => s.text = s.text.replace("have completed", "have not completed"),
            5 => s.text = s.text.replace("released", "released by each side"),
            6 => s.text = s.title.clone(),
            7 => s.published_at = "2025-05-06T00:01:00Z".into(),
            8 => s.local_only = true,
            9 => s.context_only = true,
            10 => s.private_preview = "private".into(),
            11 => s.title.push_str(" of 2024"),
            12 => s.social = true,
            13 => s.text.push_str(" Correction."),
            _ => s.update_only = true,
        }
        assert_eq!(verify(title, &changed).level, None, "case {n}");
    }
}

#[test]
fn separate_dispatch_must_establish_the_entire_displayed_claim() {
    let title = "Norway, Sweden accuse each other of border violations, swap 120 prisoners";
    let mut lead = article("one", title);
    lead.sources[0].url = "https://example.org/latest".into();
    lead.sources[0].text = "Border talks remain stalled.".into();
    let mut other = article("two", "120 prisoners freed in Norway-Sweden exchange");
    let s = &mut other.sources[0];
    s.outlet = "one".into();
    s.origin = "one".into();
    s.url = "https://example.org/dispatch".into();
    s.published_at = "2025-05-06T14:00:00Z".into();
    s.text = "Norway and Sweden completed a prisoner exchange, with 120 prisoners released.".into();
    editor::assess(
        std::slice::from_mut(&mut lead),
        "en",
        &Default::default(),
        None,
        &Default::default(),
    );
    let compose = |e: &Event| writing::compose(&lead, std::slice::from_ref(e), "en").unwrap();
    let (reading, check) = compose(&other);
    assert_eq!(reading.headline, "Norway and Sweden exchange 120 prisoners");
    assert_eq!(reading.previous, "two");
    assert_eq!(check.fact, reading.headline);
    assert_eq!(check.level, Some(1));
    assert_eq!(check.proofs.len(), 1);
    assert!(reading.detail.contains("accuse each other"));
    assert_eq!(lead.title, title);
    for i in 0..10 {
        let mut bad = other.clone();
        let row = &mut bad.sources[0];
        match i {
            0 => row.text = row.text.replace("completed", "may have completed"),
            1 => row.text = row.text.replace("120", "at least 120"),
            2 => row.text = row.text.replace("Sweden", "France"),
            3 => row.text = row.text.replace("released", "released by each side"),
            4 => row.text = row.text.replace("released", "killed"),
            5 => row.text = row.text.replace("completed", "did not complete"),
            6 => row.text = row.title.clone(),
            7 => row.local_only = true,
            8 => row.date.clear(),
            _ => row.text = format!("Correction: {}", row.text),
        }
        let (r, c) = compose(&bad);
        assert!(r.headline.is_empty() && c.level.is_none(), "{i}");
    }
}

#[test]
fn copy_preserves_bounds_attribution_and_uncertainty() {
    for (lang, title, expected) in [
        (
            "en",
            "Updates: Earthquake in Lima kills at least 18 people",
            "Earthquake kills at least 18 people in Lima",
        ),
        (
            "en",
            "Storm Helga set to disrupt flights",
            "Storm Helga is expected to disrupt flights",
        ),
        ("en", "Storm Helga set to disrupt flights?", ""),
        ("en", "Officials say storm may disrupt flights", ""),
        (
            "it",
            "Disagi sui treni regionali: ritardi fino a 25 minuti",
            "Ritardi fino a 25 minuti sui treni regionali",
        ),
        (
            "de",
            "Liveblog: Neue Streiks in Berlin",
            "Neue Streiks in Berlin",
        ),
        (
            "es",
            "En directo | El gobierno aprueba el presupuesto",
            "El gobierno aprueba el presupuesto",
        ),
        (
            "fr",
            "Avalanche dans les Alpes : au moins 12 personnes sont mortes, selon les secours",
            "Dans les Alpes, au moins 12 personnes sont mortes dans une avalanche, selon les secours",
        ),
    ] {
        assert_eq!(writing::write(title, lang).headline, expected);
    }
}

#[test]
fn a_concrete_outcome_outweighs_a_feature_without_becoming_a_warning() {
    for title in [
        "Court overturns conviction in appeal",
        "La corte assolve due imputati",
        "El Supremo absuelve a los acusados",
        "Se aplica la reforma de la edad de jubilación",
        "La cour rejette la demande",
        "Gericht stoppt Rodung",
        "Gericht blockiert Verkauf",
        "Zwei Tote bei Luftangriff",
        "Explosion leaves five injured",
        "Electricity prices rise in January",
        "Bolletta luce, prezzo in calo da gennaio",
        "Spritpreise steigen zum Jahresstart",
        "Cyberattaques contre les services publics",
    ] {
        let row = article("report", title);
        let lead = Headline::new(&row);
        assert!(has_consequence(&lead), "{title}");
        assert_eq!(relevance(&lead).0, "other", "{title}");
        let mut newer = article("new", "A guide to the season");
        newer.sources[0].published_at = "2025-05-06T22:00:00Z".into();
        assert_eq!(
            select(&[newer, row], "en", midnight()).items[0].lead,
            "report"
        );
    }
    for title in [
        "An interview with the judge",
        "How to compare electricity prices",
        "An increase in ticket prices",
        "Court rules for beginners in tennis",
        "An actor announces retirement",
    ] {
        assert!(
            !has_consequence(&Headline::new(&article("feature", title))),
            "{title}"
        );
    }
}

#[test]
fn routine_change_guides_leave_room_for_new_reporting() {
    let score = |title: &str| relevance(&Headline::new(&article("item", title))).1;
    let report = score("People injured after a fire at a town festival");
    for title in [
        "What changes on Monday for households",
        "Cosa cambia dal primo maggio per le famiglie",
        "Qué cambia a partir de mayo para las familias",
        "France : ce qui change au 1er mai pour les ménages",
        "Was sich ab Mai für Familien ändert",
    ] {
        assert!(score(title) < report, "{title}");
    }
    for title in [
        "New law takes effect today: what changes on Monday",
        "What changes on the route as floods leave 12 trapped",
    ] {
        assert!(score(title) >= report, "{title}");
    }
}

#[test]
fn questions_in_an_excerpt_do_not_hide_reports_or_alerts() {
    let score = |title: &str, question: bool, second: bool| {
        let mut row = article("report", title);
        row.sources[0].text = if question {
            "Looking for ideas? Try these."
        } else {
            "The reason is clear. What next?"
        }
        .into();
        if second {
            row.sources.push(article("second", title).sources.remove(0));
        }
        relevance(&Headline::new(&row)).1
    };
    let feature = "New books for winter";
    assert!(score("The best time to plant bulbs", false, false) < score(feature, false, false));
    assert!(score(feature, true, false) < score(feature, false, false));
    assert_eq!(score(feature, true, true), score(feature, false, true));
    let alert = "Storm warning triggers evacuation";
    assert_eq!(score(alert, true, false), score(alert, false, false));
}

#[test]
fn effective_measures_need_a_subject_and_an_implementation_signal() {
    for title in [
        "New law comes into effect on Monday",
        "Legge per le imprese in vigore da domani",
        "Entra en vigor la reforma electoral",
        "Interdiction des emballages en vigueur dès lundi",
        "Freihandelsabkommen in Kraft getreten",
    ] {
        let row = article("report", title);
        let lead = Headline::new(&row);
        assert!(
            takes_effect(&live::normalized_title(title), &lead.words),
            "{title}"
        );
        let feature = article("guide", "A guide to the season");
        assert!(
            relevance(&lead).1 > relevance(&Headline::new(&feature)).1,
            "{title}"
        );
    }
    for title in [
        "An interview about the law",
        "Le temperature in vigoroso aumento",
        "The medicine takes effect",
        "Reform debated en vigoroso discurso",
    ] {
        let row = article("feature", title);
        assert!(
            !takes_effect(&live::normalized_title(title), &Headline::new(&row).words),
            "{title}"
        );
    }
}

#[test]
fn family_coverage_does_not_displace_public_changes_or_lose_attribution() {
    let title = "Lutto per il sindaco, è morto il padre a 83 anni";
    let mut notice = article("family", title);
    notice.sources[0].text = "La famiglia ha annunciato la notizia.".into();
    for outlet in ["local", "daily", "wire"] {
        notice
            .sources
            .push(article(outlet, title).sources.remove(0));
    }
    let law = article("law", "Legge sulle imprese in vigore da lunedì");
    let swap = article("exchange", "Scambio di prigionieri tra i due paesi");
    let ed = select(&[notice, law, swap], "en", midnight());
    assert_eq!(ed.items.len(), 3);
    assert_eq!(ed.items[2].lead, "family");
    assert_eq!(ed.items[2].origins, 4);
    assert!(family_notice(&Headline::new(&article(
        "notice",
        "È morto il papà del sindaco, aveva 82 anni"
    ))));
    for title in [
        "Mother and 3 children dead, 2 injured in explosion",
        "Mother killed aged 31 in stabbing",
        "President dies aged 80",
        "Family mourns after earthquake",
        "È morto il papa a 82 anni",
    ] {
        assert!(
            !family_notice(&Headline::new(&article("incident", title))),
            "{title}"
        );
    }
}

#[test]
fn a_newer_weather_feature_does_not_displace_a_reported_human_impact() {
    let mut scene = article("scene", "Floods wash away a parked van");
    scene.sources[0].published_at = "2025-05-06T16:30:00Z".into();
    let mut report = article("report", "At least 3 killed in flash flooding");
    report.sources[0].published_at = "2025-05-06T15:30:00Z".into();
    let edition = select(&[scene, report], "en", midnight());
    assert_eq!(edition.items[0].lead, "report");
    assert_eq!(edition.items.len(), 2);

    let score = |title: &str| relevance(&Headline::new(&article("test", title))).1;
    assert_eq!(score("Floods leave 3 dead"), score("Floods leave 90 dead"));
    assert_eq!(
        score("Floods cause bus crash with 3 dead"),
        score("Floods cause bus crash with passengers dead")
    );
    assert!(score("Floods leave 3 injured") > score("Floods sweep away 3 cars"));
    assert!(score("Floods leave 3 injured") < score("Floods leave 3 trapped"));
    for title in [
        "Floods leave 0 dead",
        "Floods wash away 3 cars",
        "Floods leave 3 dead?",
        "Floods could leave 3 dead",
        "Anniversary of floods that left 3 dead",
        "Officials deny floods left 3 dead",
    ] {
        assert!(score(title) < score("Floods leave 3 dead"), "{title}");
    }
}

#[test]
fn accident_is_not_itself_a_public_warning() {
    let incident = article("1", "Musician dies after accident");
    let alert = article("2", "Storm warning triggers evacuation");
    assert_eq!(relevance(&Headline::new(&incident)).0, "other");
    assert_eq!(relevance(&Headline::new(&alert)).0, "safety");
}

#[test]
fn one_slot_per_episode_no_wire_bonus() {
    let mut rows = vec![
        article("one", "New vote"),
        article("two", "Results announced"),
    ];
    for (i, e) in rows.iter_mut().enumerate() {
        e.sources[0].origin = "same wire".into();
        e.episode = Some(Episode {
            key: "one".into(),
            step: e.id.clone(),
            rank: i as u8 + 1,
        });
    }
    let ed = select(&rows, "en", midnight());
    assert_eq!(ed.items.len(), 1);
    assert_eq!(ed.items[0].lead, "two");
    assert_eq!(ed.items[0].members, ["one", "two"]);
    assert_eq!(ed.items[0].origins, 1);
}

#[test]
fn repeated_headlines_collapse_but_quantities_do_not() {
    let rows = [
        article("a", "Airport workers announce 12 closures"),
        article("b", "Airport workers announce 12 closures today"),
        article("c", "Airport workers announce 18 closures"),
    ];
    let ed = select(&rows, "en", midnight());
    assert_eq!(ed.items.len(), 2);
    assert_eq!(ed.items[0].members, ["a", "b"]);
    assert!(
        ed.items
            .iter()
            .all(|i| i.topics.contains(&"Aviation".into()))
    );
    assert!(ed.connections.is_empty());
}

#[test]
fn no_invented_links_or_past_filler() {
    let mut rows = vec![
        article("a", "Library reopens"),
        article("b", "Archaeologists discover new site"),
        article("c", "Proposed budget"),
        article("d", "Future bulletin"),
        article("e", "Social post"),
    ];
    for e in &mut rows {
        e.topic_key = "News".into();
    }
    rows[2].date = "2025-05-05".into();
    rows[3].date = "2025-05-07".into();
    rows[4].sources[0].social = true;
    let ed = select(&rows, "en", midnight());
    assert_eq!(ed.items.len(), 2);
    assert!(ed.connections.is_empty());
    assert!(
        select(&rows, "en", midnight() + chrono::Duration::days(4))
            .items
            .is_empty()
    );
    assert!(select(&[], "en", midnight()).items.is_empty());
}

#[test]
fn a_public_finance_label_alone_cannot_connect_budget_and_tax_reports() {
    let rows = [
        article("a", "Portugal changes its tax system"),
        article("b", "Germany approves a new budget"),
    ];
    let ed = select(&rows, "en", midnight());
    assert_eq!(ed.items.len(), 2);
    assert!(
        ed.items
            .iter()
            .all(|i| i.topics.contains(&"Public finances".into()))
    );
    assert!(ed.connections.is_empty());
    assert!(select(&rows, "it", midnight()).connections.is_empty());
}

#[test]
fn theme_names_do_not_connect_unrelated_phrases() {
    let rows = [
        article("a", "Parties agree on a ceasefire"),
        article("b", "Local leaders urge civil peace"),
    ];
    assert!(select(&rows, "en", midnight()).connections.is_empty());
}

#[test]
fn match_measures_and_objects_without_using_a_shared_actor() {
    let rows = [
        article("a", "Council bans bank transfers abroad"),
        article("b", "Parliament prohibits timber exports"),
        article("c", "Council bans smoking in parks"),
        article("d", "Council reviews new payments system"),
    ];
    let ed = select(&rows, "en", midnight());
    assert_eq!(ed.connections.len(), 1);
    assert_eq!(ed.connections[0].topic, "Economic restrictions");
    assert!(ed.items.iter().all(|i| i.related.is_none()));
    assert_eq!(
        select(&rows, "it", midnight()).connections[0].topic,
        "Restrizioni economiche"
    );
}

#[test]
fn prefer_precise_links_and_distinguish_talks_from_truces() {
    let rows = [
        article("a", "Parliament bans gold exports"),
        article("b", "Senate bans oil imports"),
        article("c", "New truce takes effect"),
        article("d", "La tregua entra in vigore"),
        article("e", "Negotiations on pensions begin"),
    ];
    let ed = select(&rows, "en", midnight());
    let topics: Terms = ed.connections.into_iter().map(|e| e.topic).collect();
    assert_eq!(
        topics,
        Terms::from(["Trade".into()]),
        "{:?}, {:?}",
        concepts(&rows[0]),
        concepts(&rows[1])
    );
}

#[test]
fn figurative_hazards_need_physical_context() {
    let rows = [
        article("a", "Avalancha de nieve en la montaña"),
        article("b", "Los bancos afrontan una «avalancha» de solicitudes"),
        article("c", "Election sparks political earthquake"),
        article("d", "Earthquake damages village in the mountains"),
    ];
    let plan = select(&rows, "en", midnight());
    let marked: Terms = plan
        .items
        .iter()
        .filter(|i| i.topics.contains(&"Natural hazards".into()))
        .map(|i| i.lead.clone())
        .collect();
    assert_eq!(marked, Terms::from(["a".into(), "d".into()]));
    assert!(plan.connections.is_empty());
}

#[test]
fn toll_comparison_requires_matching_names_and_a_bound_count() {
    let first = article(
        "a",
        "Avalanche in British Columbia kills at least 11 people",
    );
    let next = article(
        "b",
        "Avalanche in British Columbia kills 7, nearly 30 missing",
    );
    let get = |e: &Event| toll_report(e, &concepts(e));
    let (a, names) = get(&first).unwrap();
    assert_eq!(a, 11);
    assert_eq!(get(&next), Some((7, names.clone())));
    assert!(
        get(&article(
            "c",
            "Avalanche in British Columbia leaves 70 missing"
        ))
        .is_none()
    );
    assert!(get(&article("d", "Avalanche in Canada kills 13 people")).is_none());
    assert!(
        get(&article(
            "age",
            "Avalanche in British Columbia kills 16-year-old skier"
        ))
        .is_none()
    );
    let elsewhere = article("e", "Avalanche in North Dakota kills 19 people");
    assert_ne!(get(&elsewhere).map(|p| p.1), Some(names));
    let mut rows = vec![first, next];
    for (id, title) in [
        ("p", "Budget law approved"),
        ("q", "Hospital evacuation"),
        ("r", "Storm warning triggers evacuation"),
        ("s", "Parliament approves law"),
    ] {
        rows.push(article(id, title));
    }
    let plan = select(&rows, "en", midnight());
    assert!(
        plan.items
            .iter()
            .any(|i| i.comparison.as_deref() == Some("a")),
        "{plan:?}"
    );
    assert!(
        plan.items
            .iter()
            .all(|i| i.members.len() == 1 && i.related.is_none())
    );
    assert!(!serde_json::to_string(&plan).unwrap().contains("comparison"));
    rows[1].sources[0].published_at = "2025-05-06T01:00:00Z".into();
    assert!(
        select(&rows, "en", midnight())
            .items
            .iter()
            .all(|i| { i.comparison.is_none() })
    );
}

#[test]
fn domestic_age_limits_on_sales_do_not_become_trade_measures() {
    for title in [
        "Loi interdisant la vente de cigarettes aux personnes nées après 2009",
        "Parliament bans alcohol sales to minors",
        "Legge che vieta la vendita di tabacco ai minori",
        "Ley que prohíbe la venta de alcohol a menores",
    ] {
        let e = article("age-limit", title);
        let labels = topics(&e, &concepts(&e));
        assert!(!labels.contains("Trade"), "{title}");
        assert!(!labels.contains("Economic restrictions"), "{title}");
    }
}

#[test]
fn cross_border_measures_use_the_same_topics_across_languages() {
    for title in [
        "Ley que prohíbe la venta de vehículos",
        "Loi interdisant les ventes de véhicules",
        "Legge che vieta la vendita di auto",
    ] {
        let e = article("one", title);
        assert!(topics(&e, &concepts(&e)).contains("Trade"), "{title}");
    }
}

#[test]
fn weather_bulletins_share_a_slot_without_combining_claims() {
    let rows = [
        article("a", "Storm Juniper closes roads in Portugal"),
        article("b", "La borrasca Juniper afecta a 4 provincias"),
        article("c", "Storm Hazel closes roads in Portugal"),
    ];
    let ed = select(&rows, "en", midnight());
    assert_eq!(ed.items.len(), 2);
    assert_eq!(ed.items[0].members, ["a", "b"]);
    assert_eq!(ed.items[0].lead, "a");
    assert_eq!(ed.connections.len(), 1);
}

#[test]
fn a_new_step_beats_older_more_widely_reported_steps() {
    let mut rows = [
        article("a", "Council discusses plan"),
        article("b", "Hearing to begin"),
        article("c", "Plan adopted"),
    ];
    for (i, e) in rows.iter_mut().enumerate() {
        e.episode = Some(Episode {
            key: "one".into(),
            step: if i < 2 { "earlier" } else { "decision" }.into(),
            rank: 2,
        });
    }
    rows[2].sources[0].published_at = "2025-05-06T16:00:00Z".into();
    rows[1].sources[0].published_at = "2025-05-06T20:00:00Z".into();
    let ed = select(&rows, "en", midnight());
    assert_eq!(ed.items[0].lead, "c");
    assert_eq!(ed.items[0].origins, 1);
}

#[test]
fn language_preference_and_side_paths_do_not_replace_the_five() {
    let mut rows: Vec<_> = [
        "Parliament bans gold exports",
        "Storm warning triggers evacuation",
        "Parliament approves law",
        "Government approves energy budget",
        "Wildfire leaves villagers trapped",
        "Senate bans steel imports",
        "Editorial: Will the budget change?",
        "Il parlamento approva la legge",
    ]
    .iter()
    .enumerate()
    .map(|(i, title)| article(&i.to_string(), title))
    .collect();
    // Give the four unrelated lead candidates independent reporting so
    // the second trade decision is available outside the daily five.
    for row in &mut rows[1..5] {
        let mut extra = row.sources[0].clone();
        extra.id.push_str("-extra");
        extra.outlet = extra.id.clone();
        extra.origin = extra.id.clone();
        row.sources.push(extra);
    }
    rows[7].display_lang.clear();
    rows[7].sources[0].lang = "it".into();
    for row in &mut rows {
        row.sources[0].text = "An extended account from the news desk.".into();
    }
    let ed = select(&rows, "en", midnight());
    assert_eq!(ed.items.len(), 5);
    assert!(ed.items.iter().all(|i| i.lead != "7" && i.lead != "6"));
    let links: Vec<_> = ed.items.iter().filter_map(|x| x.related.as_ref()).collect();
    assert_eq!(links.len(), 1, "{ed:?}");
    assert_eq!(links[0].topic, "Trade");
    assert!(links[0].explanation.contains("imports"));
    assert!(!ed.items.iter().any(|i| i.lead == links[0].to));
}

#[test]
fn import_rules_are_bound_to_the_actual_goods_and_action() {
    let edge = |title| {
        let mut duty = article("a", "Government sets 12 percent tariff on wood imports");
        duty.sources[0].id = "original".into();
        let other = article("b", title);
        connections::between(
            &duty,
            &concepts(&duty),
            &other,
            &concepts(&other),
            "Trade",
            "en",
        )
    };
    let link = edge("Ban on Canadian steel imports takes effect").unwrap();
    assert_eq!(link.from_source, "original");
    assert_eq!(link.to_source, "b");
    assert!(link.explanation.contains("tariff on wood imports"));
    assert!(link.explanation.contains("ban on Canadian steel imports"));
    for title in [
        "Government considers ban on steel imports",
        "Cabinet lifts ban on steel imports",
        "Ban on wood imports takes effect",
        "Ban on steel exports, copper imports surge",
        "Ban on steel and copper imports",
        "Ban on steel imports?",
        "Steel imports grow as the government debates a ban",
    ] {
        assert!(edge(title).is_none(), "{title}");
    }
}

#[test]
fn optional_story_can_lead_to_another_supported_pair_without_changing_today() {
    let mut rows = vec![
        article("a", "France raises tariffs on cars"),
        article("b", "Storm warning triggers evacuation"),
        article("c", "Parliament adopts new housing law"),
        article("d", "Earthquake damages schools"),
        article("e", "Government approves energy budget"),
        article("f", "President announces tariff on steel imports"),
        article("g", "Ban on oil imports takes effect"),
    ];
    for row in &mut rows[..5] {
        for suffix in ["daily", "wire", "weekly"] {
            let other = article(&format!("{}-{suffix}", row.id), &row.title);
            row.sources.extend(other.sources);
        }
    }
    let before = select(&rows[..6], "en", midnight());
    let after = select(&rows, "en", midnight());
    let ids = |ed: &Edition| ed.items.iter().map(|i| i.lead.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&before), ids(&after));
    let item = after.items.iter().find(|i| i.lead == "a").unwrap();
    let first = item.related.as_ref().unwrap();
    let next = item.continuation.as_ref().unwrap();
    assert_eq!((&first.from[..], &first.to[..]), ("a", "f"));
    assert_eq!((&next.from[..], &next.to[..]), ("f", "g"));
    assert!(after.connections.is_empty());
    assert_eq!(first.topic, next.topic);
    rows[6].timeline.push("f".into());
    assert!(
        select(&rows, "en", midnight())
            .items
            .iter()
            .all(|i| i.continuation.is_none())
    );
}

#[test]
fn an_announcement_keeps_the_original_reports_on_one_rate_decision() {
    let mut group = article(
        "a",
        "Minister announces 17% tariffs on imported cars, auto parts; industry warns of response",
    );
    for (id, title) in [
        (
            "b",
            "Brazil raises tariffs on imported autos from 12 to 17 percent",
        ),
        (
            "c",
            "Brazil says tariffs on imported vehicles and auto parts to rise to 17%",
        ),
    ] {
        group.sources.extend(article(id, title).sources);
    }
    let wire = article(
        "d",
        "Brazil raises tariff on imported autos to 17% from 12%, affecting trade",
    );
    let pair = |event: Event| select(&[event, wire.clone()], "en", midnight());
    let plan = pair(group.clone());
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.items[0].members.len(), 2);
    assert_eq!(plan.items[0].origins, 4);

    for headline in [
        "Minister announces 18% tariffs on imported cars",
        "Minister announces 17% tariffs on imported steel",
        "Minister announces 17% tariffs on domestic cars",
        "Minister considers 17% tariffs on imported cars",
        "Minister announces 17% tariffs on imported cars; decision reversed",
        "France announces 17% tariffs on imported cars",
        "US announces 17% tariffs on imported cars",
        "Minister announces 17% tariffs on imported cars; union warns of cancellation",
    ] {
        let mut other = group.clone();
        other.sources[0].title = headline.into();
        assert_eq!(pair(other).items.len(), 2, "{headline}");
    }
    for i in 0..10 {
        let mut other = group.clone();
        let s = &mut other.sources[2];
        match i {
            0 => s.local_only = true,
            1 => s.context_only = true,
            2 => s.origin = "b".into(),
            3 => s.title = "France raises tariffs on imported vehicles to 17%".into(),
            4 => {
                s.title = "Brazil raises tariffs on imported vehicles from 11 to 17 percent".into()
            }
            5 => s.date = "2025-05-05".into(),
            6 => s.retrospective = true,
            7 => s.clipped_title = true,
            8 => s.social = true,
            _ => s.title = "Brazil cuts tariffs on imported vehicles to 17%".into(),
        }
        assert_eq!(pair(other).items.len(), 2, "{i}");
    }
}

#[test]
fn second_comparison_cannot_repeat_the_same_tariff_pair_in_reverse() {
    let mut rows = vec![
        article("a", "Minister announces 17% tariffs on imported cars"),
        article("b", "Storm warning triggers evacuation"),
        article("c", "Parliament adopts new housing law"),
        article("d", "Earthquake damages schools"),
        article("e", "Government approves energy budget"),
        article("f", "President announces tariff on steel imports"),
        article("g", "New duties as parliament raises tariffs on vehicles"),
    ];
    for row in &mut rows[..5] {
        for suffix in ["daily", "wire", "weekly"] {
            row.sources
                .extend(article(&format!("{}-{suffix}", row.id), &row.title).sources);
        }
    }
    let edition = select(&rows, "en", midnight());
    let first = edition.items.iter().find(|i| i.lead == "a").unwrap();
    assert_eq!(first.related.as_ref().unwrap().to, "f");
    assert!(first.continuation.is_none());
}

#[test]
fn one_rate_decision_can_have_different_headline_formats() {
    let a = article(
        "a",
        "Brazil raises tariff on imported autos to 17% from 12%, affecting trade",
    );
    let b = article(
        "b",
        "Brazil says tariffs on imported vehicles and auto parts to rise to 17%",
    );
    let c = article(
        "c",
        "Brazil raises tariffs on imported autos from 12 to 17 percent",
    );
    let plan = select(&[a.clone(), b.clone(), c], "en", midnight());
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.items[0].members.len(), 3);
    for title in [
        "France says tariffs on imported vehicles to rise to 17%",
        "Brazil says tariffs on imported vehicles to fall to 17%",
        "Brazil raises tariff on imported autos to 17% from 10%",
        "Brazil raises tariff on imported autos from 10 to 17 percent",
        "Brazil raises tariffs on imported autos from 12% to 19%",
        "Brazil raises tariffs on imported autos from 12 to 17 percentage points",
        "Brazil says tariffs on imported vehicles to rise to 32%",
        "Brazil says tariffs on imported steel to rise to 17%",
        "Brazil proposes tariffs on imported vehicles at 17%",
    ] {
        let other = article("other", title);
        assert_eq!(
            select(&[a.clone(), other], "en", midnight()).items.len(),
            2,
            "{title}"
        );
    }
}

#[test]
fn trade_decisions_survive_compound_headlines() {
    for title in [
        "Le gouvernement augmente les droits de douane sur les voitures",
        "Regierung kündigt 15-Prozent-Zoll auf Kupfer an",
    ] {
        let item = article("new", title);
        let row = Headline::new(&item);
        assert!(row.topics.contains("Trade"));
        assert_eq!(relevance(&row).0, "policy");
    }
    for title in [
        "La douane lutte pour les droits des salariés",
        "Tablet mit 12 Zoll",
    ] {
        assert!(!concepts(&article("other", title)).contains("tariffs"));
    }
}

#[test]
fn local_holiday_roundups_compete_for_space_but_are_not_grouped() {
    let a = article("a", "Feuerwerk an Silvester in Deutschland");
    let b = article("b", "Deutschland feiert Silvester mit Musik und Tanz");
    let c = article("c", "Silvester in Spanien");
    assert!(same_occasion(&concepts(&a), &concepts(&b)));
    assert!(!same_occasion(&concepts(&a), &concepts(&c)));
    let issue = select(&[a, b, c], "en", midnight());
    assert_eq!(issue.items.len(), 3);
    assert_eq!(issue.items[1].lead, "c");
    assert!(issue.connections.is_empty());
}

#[test]
fn keep_one_readable_issue_when_the_date_rolls_over() {
    let foreign = article("new", "Overnight dispatch");
    let mut previous = article("old", "Bilancio approvato");
    previous.date = "2025-05-05".into();
    previous.display_lang = "it".into();
    previous.sources[0].lang = "it".into();
    let mut rows = vec![foreign, previous];
    let earlier = select(&rows, "it", midnight());
    assert_eq!(earlier.day, day().pred_opt());
    assert_eq!(earlier.items[0].lead, "old");
    let mut local = article("local", "Riapre la ferrovia");
    local.display_lang = "it".into();
    rows.push(local);
    let morning = select(&rows, "it", midnight());
    assert_eq!(morning.day, Some(day()));
    assert_eq!(morning.items.len(), 1);
    assert_eq!(morning.items[0].lead, "local");
    rows[0].display_lang = "it".into();
    assert_eq!(select(&rows, "it", midnight()).items.len(), 2);
    assert_eq!(select(&rows, "fr", midnight()).items.len(), 2);
}

#[test]
fn thin_overnight_coverage_does_not_replace_a_complete_issue_but_alerts_do() {
    let mut rows: Vec<_> = ["Concert", "Budget", "Transport", "Factory", "Election"]
        .into_iter()
        .map(|title| {
            let mut item = article(title, title);
            item.date = "2025-05-05".into();
            item.sources[0].date.clone_from(&item.date);
            item.sources[0].published_at = "2025-05-05T13:00:00Z".into();
            item.sources[0].text = format!("An account of {title} from the previous day.");
            item
        })
        .collect();
    rows.push(article("midnight", "Fireworks illuminate the harbour"));
    assert_eq!(select(&rows, "en", midnight()).day, day().pred_opt());
    rows.push(article("festival", "Local theatre marks its centenary"));
    rows.push(article("exhibition", "Artists gather at the gallery"));
    for row in &mut rows[LIMIT..] {
        row.summary_kind = "metadata".into();
    }
    assert_eq!(select(&rows, "en", midnight()).day, day().pred_opt());
    // A second headline may be an alternative title rather than an excerpt.
    rows.push(article("another", "Other headlines from the coast"));
    rows.push(article("market", "A market opens on Saturday"));
    rows[LIMIT].summary_kind = "headline".into();
    rows[LIMIT]
        .sources
        .push(article("more", "Fireworks downtown").sources.remove(0));
    assert_eq!(select(&rows, "en", midnight()).day, day().pred_opt());
    rows[LIMIT].sources[0].text = "The event lasted two hours.".into();
    assert_eq!(select(&rows, "en", midnight()).day, Some(day()));
    rows[LIMIT].sources.pop();
    assert_eq!(select(&rows, "en", midnight()).day, day().pred_opt());
    let morning = midnight() + chrono::Duration::hours(4);
    // The first ranking interval ending is not itself news.
    assert_eq!(select(&rows, "en", morning).day, day().pred_opt());
    let afternoon = midnight() + chrono::Duration::hours(14);
    assert_eq!(select(&rows, "en", afternoon).day, Some(day()));

    let mut mixed = rows.clone();
    for row in &mut mixed[..LIMIT] {
        let mut wire = row.sources[0].clone();
        wire.text.clear();
        wire.published_at = "2025-05-05T00:20:00Z".into();
        row.sources.insert(0, wire);
    }
    assert_eq!(select(&mixed, "en", morning).day, day().pred_opt());
    for row in &mut mixed[..LIMIT] {
        row.sources[0].published_at = "2025-05-05T23:59:00Z".into();
    }
    assert_eq!(select(&mixed, "en", afternoon).day, Some(day()));

    let mut fuller = rows.clone();
    for row in &mut fuller[LIMIT + 1..LIMIT + 3] {
        row.sources[0].text = "A local report with details of the event.".into();
    }
    assert_eq!(select(&fuller, "en", morning).day, Some(day()));
    let mut columns = fuller.clone();
    for row in &mut columns[LIMIT..] {
        row.sources[0].outlet = "Morning".into();
    }
    assert_eq!(select(&columns, "en", morning).day, day().pred_opt());
    columns.push(article("calendar", "Pensions payment dates for May"));
    assert_eq!(select(&columns, "en", morning).day, day().pred_opt());
    columns.push(article(
        "decision",
        "Parliament approves law changing pension payment dates",
    ));
    assert_eq!(select(&columns, "en", morning).day, Some(day()));
    // A single episode with many reports still occupies only one slot.
    for row in &mut fuller[LIMIT..] {
        row.episode = Some(Episode {
            key: "festival".into(),
            step: "opening".into(),
            rank: 2,
        });
    }
    assert_eq!(select(&fuller, "en", morning).day, day().pred_opt());
    let mut no_time = rows.clone();
    for row in &mut no_time[..LIMIT] {
        row.sources[0].published_at.clear();
    }
    assert_eq!(select(&no_time, "en", morning).day, Some(day()));
    rows.push(article("urgent", "Storm warning triggers evacuation"));
    let issue = select(&rows, "en", midnight());
    assert_eq!(issue.day, Some(day()));
    assert_eq!(issue.items[0].lead, "urgent");
}

#[test]
fn payment_calendars_and_opinions_do_not_outrank_reported_incidents() {
    let mut column = article("column", "Scenes from the city");
    column.genre = "Opinione".into();
    column.sources[0].text = "A personal reflection.".into();
    let calendar = article("dates", "Pagamenti di maggio: le date delle pensioni");
    let incident = article("fire", "Esplode una cisterna, tre feriti");
    let issue = select(&[calendar, column, incident], "en", midnight());
    assert_eq!(issue.items[0].lead, "fire");
    assert!(issue.items.iter().all(|i| i.impact == "other"));
}

#[test]
fn tariff_in_an_opening_sentence_must_match_the_announced_market_and_rate() {
    let report = |id: &str, title: &str| {
        let mut row = article(id, title);
        row.display_lang = "de".into();
        row.sources[0].lang = "de".into();
        row
    };
    let mut lead = report("a", "USA erhöhen Zölle auf japanische Autos");
    lead.sources[0].text =
        "Von 5 auf 15 Prozent: Die USA erhöhen die Zölle auf Autos und Autoteile aus Japan.".into();
    for title in [
        "USA erhöhen Zölle auf kanadische Autos",
        "USA erhöhen Zölle auf japanische Lastautos",
        "Falschmeldung – USA erhöhen Zölle auf japanische Autos",
    ] {
        let mut mismatch = report("mismatch", title);
        mismatch.sources[0].text.clone_from(&lead.sources[0].text);
        assert!(super::rate_change(&mismatch).is_none());
    }
    let mut busy = vec![
        lead.clone(),
        report(
            "announcement",
            "USA kündigen 15-Prozent-Zoll auf Autos aus Japan an",
        ),
    ];
    busy.extend(
        ["Mietwagen", "Reparatur", "Verkauf", "Messe"]
            .into_iter()
            .map(|word| report(word, &format!("{word} von Autos in Berlin"))),
    );
    let edition = select(&busy, "de", midnight());
    assert!(
        edition
            .items
            .iter()
            .any(|item| item.members.contains(&"a".into())
                && item.members.contains(&"announcement".into()))
    );
    for (title, slots) in [
        ("USA kündigen 15-Prozent-Zoll auf Autos aus Japan an", 1),
        ("USA kündigen 16-Prozent-Zoll auf Autos aus Japan an", 2),
        ("USA kündigen 15-Prozent-Zoll auf Autos aus Kanada an", 2),
        ("USA kündigen 15-Prozent-Zoll auf Stahl aus Japan an", 2),
        (
            "USA kündigen keinen 15-Prozent-Zoll auf Autos aus Japan an",
            2,
        ),
    ] {
        let issue = select(&[lead.clone(), report("b", title)], "de", midnight());
        assert_eq!(issue.items.len(), slots, "{title}");
    }
}

#[test]
fn same_tariff_under_a_section_heading_does_not_create_a_trade_link() {
    let report = |id: &str, title: &str| {
        let mut row = article(id, title);
        row.display_lang = "de".into();
        row.sources[0].lang = "de".into();
        row
    };
    let mut rise = report(
        "a",
        "Handelsstreit spitzt sich zu – USA erhöhen Zölle auf kanadische Autos",
    );
    rise.sources[0].text =
        "Von 25 auf 35 Prozent: Die USA erhöhen die Zölle auf Autos und Autoteile aus Kanada."
            .into();
    let announce = report(
        "b",
        "Trumps Zollkrieg: USA kündigen 35-Prozent-Zoll auf Autos aus Kanada an",
    );
    let issue = select(&[rise.clone(), announce], "de", midnight());
    assert_eq!(issue.items.len(), 1);
    assert_eq!(issue.items[0].members, ["a", "b"]);
    assert!(issue.connections.is_empty());
    assert!(issue.items[0].related.is_none());
    for label in [
        "Dementi",
        "Gerücht",
        "Kein Zollkrieg",
        "15 Prozent",
        "Falschmeldung",
    ] {
        let claim = report(
            "c",
            &format!("{label}: USA kündigen 35-Prozent-Zoll auf Autos aus Kanada an"),
        );
        assert!(rate_change(&claim).is_none());
    }
    let cars = article(
        "cars",
        "US raises tariffs on Canadian autos from 25 to 35 percent",
    );
    let copper = article(
        "copper",
        "Trump announces 15 percent tariff on copper imports to US",
    );
    let issue = select(&[cars, copper], "en", midnight());
    assert_eq!(issue.items.len(), 2);
    assert_eq!(issue.connections.len(), 1);
    assert_eq!(issue.connections[0].topic, "Trade");
}

#[test]
fn pump_price_rises_need_the_same_expiry_and_compatible_deltas() {
    let report = |id, title, text: &str| {
        let mut row = article(id, title);
        row.display_lang = "de".into();
        row.sources[0].lang = "de".into();
        row.sources[0].text = text.into();
        row
    };
    let jump = report(
        "a",
        "Bundespolitik: Tankrabatt vorbei – Preissprung an den Zapfsäulen",
        "Direkt nach Mitternacht haben die Preise an vielen Tankstellen in Deutschland einen Sprung nach oben gemacht.",
    );
    let range = report(
        "b",
        "Ende des Tankrabatts: Spritpreise explodieren wie Silvesterfeuerwerk",
        "Tankrabatt und 12-Uhr-Regel sind mit dem Jahreswechsel Geschichte. Preise steigen um 12 bis 15 Cent je Liter.",
    );
    let expiry = "Seit Mitternacht ist der Tankrabatt Geschichte.";
    let rise = report(
        "c",
        "Spritpreise steigen zum Jahresstart um rund 15 Cent",
        expiry,
    );
    let issue = select(
        &[jump.clone(), range.clone(), rise.clone()],
        "de",
        midnight(),
    );
    assert_eq!(issue.items.len(), 1);
    assert_eq!(issue.items[0].members, ["a", "b", "c"]);
    assert_eq!(issue.items[0].origins, 3);
    assert!(issue.connections.is_empty());

    for (title, text) in [
        ("Spritpreise steigen um 25 Cent", expiry),
        ("Spritpreise steigen um 1,5 Cent", expiry),
        ("Spritpreise steigen erst nächste Woche", expiry),
        ("Spritpreise steigen ab Montag um 15 Cent", expiry),
        ("Spritpreise steigen voraussichtlich um 15 Cent", expiry),
        ("Korrektur: Spritpreise steigen um 15 Cent", expiry),
        (
            "Spritpreise steigen um 15 Cent",
            "Richtigstellung: Seit Mitternacht ist der Tankrabatt Geschichte.",
        ),
        ("Spritpreise steigen nicht", expiry),
        ("Spritpreise steigen in Österreich", expiry),
        (
            "Spritpreise steigen wegen höherer Ölpreise",
            "Seit Mitternacht gilt ein höherer Preis.",
        ),
        (
            "Spritpreise steigen",
            "Der Tankrabatt wird um Mitternacht verlängert.",
        ),
        ("Tankrabatt vorbei – Andrang an den Tankstellen", expiry),
        ("Ende des Tankrabatts: Spritpreise sinken", expiry),
    ] {
        let second = report("d", title, text);
        assert_eq!(
            select(&[range.clone(), second], "de", midnight())
                .items
                .len(),
            2,
            "{title}"
        );
    }
    // A partially clustered feed must not take two front-page slots.
    let mut clustered = range.clone();
    clustered.episode = Some(Episode {
        key: "first".into(),
        step: "report".into(),
        rank: 2,
    });
    let outside = [rise.clone(), jump.clone(), clustered.clone()];
    let plan = select(&outside, "de", midnight());
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.items[0].members, ["a", "b", "c"]);
    assert_eq!(plan.items[0].lead, "b");
    assert_eq!(
        select(&[jump.clone(), clustered.clone()], "de", midnight())
            .items
            .len(),
        2
    );
    let incompatible = report("d", "Spritpreise steigen um 22 Cent", expiry);
    assert_eq!(
        select(&[incompatible, clustered.clone()], "de", midnight())
            .items
            .len(),
        2
    );
    let mut another = clustered.clone();
    another.id = "different".into();
    another.episode.as_mut().unwrap().key = "second".into();
    assert_eq!(
        select(
            &[rise.clone(), clustered.clone(), another],
            "de",
            midnight()
        )
        .items
        .len(),
        3
    );
    clustered.episode.as_mut().unwrap().step = "proposal".into();
    assert_eq!(
        select(&[rise.clone(), clustered], "de", midnight())
            .items
            .len(),
        2
    );
    let mut late = rise.clone();
    late.sources[0].published_at = "2025-05-06T01:00:00Z".into();
    assert_eq!(
        select(&[range.clone(), late], "de", midnight()).items.len(),
        2
    );
    let other = report("d", "Spritpreise steigen um 22 Cent", expiry);
    // A report without figures must not bridge incompatible increases.
    assert_eq!(
        select(&[jump, range, rise, other], "de", midnight())
            .items
            .len(),
        2
    );
}

#[test]
fn headlines_must_support_both_ends_of_a_link() {
    let a = article(
        "a",
        "US raises tariffs on Canadian autos from 25 to 35 percent",
    );
    let mut b = article(
        "b",
        "Trump announces 15 percent tariff on copper imports to US",
    );
    for lang in ["en", "it", "de", "fr", "es"] {
        let plan = select(&[a.clone(), b.clone()], lang, midnight());
        assert_eq!(plan.connections.len(), 1);
        assert!(!plan.connections[0].explanation.is_empty());
    }
    let plan = select(&[a.clone(), b.clone()], "it", midnight());
    assert!(plan.connections[0].explanation.contains("veicoli e rame"));
    for title in [
        "US tariffs on copper and steel imports",
        "Officials discuss duties of copper miners",
        "Canada proposes auto tariffs",
    ] {
        let other = article("c", title);
        assert!(
            select(&[a.clone(), other], "en", midnight())
                .connections
                .is_empty()
        );
    }
    b.timeline.push(a.id.clone());
    assert!(
        select(&[a.clone(), b.clone()], "en", midnight())
            .connections
            .is_empty()
    );
    b.timeline.clear();
    b.sources[0].local_only = true;
    assert!(
        select(&[a.clone(), b], "en", midnight())
            .connections
            .is_empty()
    );
    let mut tag_only = article("c", "Copper wiring recovered during search");
    tag_only.topic_key = "Trade".into();
    assert!(
        select(&[a, tag_only], "en", midnight())
            .connections
            .is_empty()
    );
}

#[test]
fn reports_of_the_same_walkout_do_not_become_a_connection() {
    let report = |id: &str, title: &str| {
        let mut row = article(id, title);
        row.sources[0].lang = "es".into();
        row.sources[0].text = "El coste de los repartidores, según la plataforma".into();
        row
    };
    let a = report(
        "a",
        "Los repartidores vuelven a la huelga en Año Nuevo por mejores condiciones",
    );
    let b = report(
        "b",
        "Los 'riders' van a la huelga otra vez en Año Nuevo para reclamar un convenio",
    );
    let e = select(&[a.clone(), b.clone()], "en", midnight());
    assert_eq!(e.items.len(), 1, "{e:?}");
    assert_eq!(e.items[0].members.len(), 2);
    for other in [
        "Los repartidores vuelven a la huelga en Navidad",
        "Los ferroviarios vuelven a la huelga en Año Nuevo",
        "Los repartidores vuelven a la huelga en Año Nuevo en Madrid",
        "Los repartidores de Sevilla vuelven a la huelga en Año Nuevo",
        "Los repartidores no vuelven a la huelga en Año Nuevo",
    ] {
        assert!(!connections::same_walkout(&a, &report("other", other)));
    }
    let mut elsewhere = b;
    elsewhere.places.push("PT".into());
    assert!(!connections::same_walkout(&a, &elsewhere));
}
