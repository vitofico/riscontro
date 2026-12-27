use super::*;

fn supported(
    original: &str,
    quote: &str,
    text: &str,
    kind: &str,
    input: &str,
    output: &str,
) -> bool {
    let report = Passage {
        encyclopedia: false,
        role: "",
        context_only: false,
        event: "event",
        id: "a",
        outlet: "Times",
        origin: "Times",
        primary: false,
        language: input,
        date: "2025-03-21",
        title: "",
        text: original.to_string(),
        truncated: false,
    };
    let answer =
        json!({"claims":[{"kind":kind,"text":text,"evidence":[{"source":"a","quote":quote}]}]});
    parse(
        &answer.to_string(),
        &[report],
        false,
        output,
        &HashMap::from([("a", "a")]),
    )
    .is_ok()
}

#[test]
fn rejects_changes_to_quantities_or_context() {
    for (s, t) in [
        ("It cost €20.", "It cost $20."),
        ("It cost 20 million.", "It cost 20 billion."),
        (
            "The rate fell by 5 percentage points.",
            "The rate fell by 5 percent.",
        ),
        ("There were 1,200 homes.", "There were 1.200 homes."),
        (
            "Only 4 people died and 20 were hurt.",
            "20 people died and 4 were hurt.",
        ),
        ("The distance was 8 km.", "The distance was 8 miles."),
        ("The rate was − 3% yesterday.", "The rate was 3%."),
        ("The price rose 10 percent.", "The price rose 10."),
        ("Article 17 was updated.", "17 deaths were reported."),
        (
            "Ballots are being counted.",
            "The vote occurred on 2025-03-21.",
        ),
        (
            "The proposal was not approved.",
            "The proposal was approved.",
        ),
        (
            "Ballots are being counted.",
            "All outlets agree on the result.",
        ),
        ("The cost was €20.", "The cost was \u{202e}€20."),
        ("--------", "There is a decision."),
    ] {
        assert!(!supported(s, s, t, "emphasis", "en", "en"), "{s} -> {t}");
    }
}

#[test]
fn supports_multilingual_equivalents() {
    for (s, t, input, output) in [
        ("It cost €20.", "Costó 20 euros.", "en", "es"),
        (
            "It cost 20 million euros.",
            "Costó 20 millones de euros.",
            "en",
            "es",
        ),
        (
            "Costó 20 mil millones.",
            "È costato 20 miliardi.",
            "es",
            "it",
        ),
        (
            "The rate fell by 5 percentage points.",
            "La tasa cayó 5 puntos porcentuales.",
            "en",
            "es",
        ),
        (
            "There were 1,200 homes.",
            "Había 1200 viviendas.",
            "en",
            "es",
        ),
        (
            "Only 4 people died and 20 were hurt.",
            "20 feriti e 4 morti.",
            "en",
            "it",
        ),
        (
            "El precio subió 10 por ciento.",
            "The price rose 10%.",
            "es",
            "en",
        ),
        (
            "Cresce del 10 per cento.",
            "El precio subió 10 por ciento.",
            "it",
            "es",
        ),
        (
            "The proposal was not approved.",
            "La propuesta fue rechazada.",
            "en",
            "es",
        ),
        (
            "The distance was 8 km.",
            "La distanza era di 8 chilometri.",
            "en",
            "it",
        ),
        (
            "12\u{202f}345 participantes.",
            "12345 people attended.",
            "es",
            "en",
        ),
        (
            "Ballots are being counted.",
            "Counting was reported on 2025-03-21.",
            "en",
            "en",
        ),
        ("- 3% of the budget.", "The share is 3%.", "en", "en"),
    ] {
        assert!(supported(s, s, t, "emphasis", input, output), "{s} -> {t}");
    }
}

#[test]
fn rejects_partial_words_clipped_numbers_and_negation() {
    assert!(!anchored(
        "The rate was 5.2 in May and 5 in August.",
        "The rate was 5"
    ));
    assert!(!anchored("The rate was 5.2 in May.", "2 in May."));
    assert!(!anchored("Ha votato l’assemblea.", "assemblea."));
    assert!(!anchored("Not approved today.", "approved today."));
    assert!(!anchored("No aprobado hoy.", "aprobado hoy."));
    assert!(!anchored("Non approvato oggi.", "approvato oggi."));
    assert!(!anchored("Votó Jose\u{301}.", "Votó Jose"));
    assert!(anchored("Votó José.", "Votó Jose\u{301}"));
}

#[test]
fn requires_explicit_correction_in_quote() {
    for (s, yes) in [
        ("Ballots are being counted.", false),
        ("Erratum. The count was corrected.", true),
        ("Corrección del recuento.", true),
        ("Rettifica del conteggio.", true),
    ] {
        assert_eq!(
            supported(
                s,
                s,
                "The outlet issued a correction.",
                "correction",
                "en",
                "en"
            ),
            yes
        );
    }
}

#[test]
fn duplicate_claims_combine_independently_validated_citations() {
    let event = crate::ingest::events("it").remove(0);
    let reports = passages(&event, &[]).unwrap();
    let answer = json!({"claims":[
        {"kind":"emphasis","text":"The vote had 178 supporters.","evidence":[{"source":"es1","quote":"Con 178 votos a favor"}]},
        {"kind":"emphasis","text":"The vote had  178 supporters.","evidence":[{"source":"en1","quote":"by 178 votes"}]}
    ]});
    let claims = parse(
        &answer.to_string(),
        &reports,
        false,
        "en",
        &reports.iter().map(|p| (p.id, p.id)).collect(),
    )
    .unwrap();
    assert_eq!(claims.len(), 1);
    assert_eq!(claims[0].sources, ["es1", "en1"]);
}

#[test]
fn prompt_does_not_clip_numeric_values_or_repeat_titles() {
    let mut event = crate::ingest::events("it").remove(0);
    let s = &mut event.sources[0];
    s.text = format!("The session opened. {}178 votes.", "x".repeat(1178));
    let p = passages(&event, &[]).unwrap();
    assert!(p[0].truncated);
    assert_eq!(p[0].text, "The session opened.");
    event.sources[0].text = event.sources[0].title.clone();
    let p = passages(&event, &[]).unwrap();
    assert!(p[0].text.is_empty());
    assert!(!p[0].title.is_empty());
    event.sources[0].id = " ".into();
    assert!(passages(&event, &[]).is_err());
    event.sources[0].id = format!(" {} ", event.sources[1].id);
    assert!(passages(&event, &[]).is_err());
}

#[test]
fn rejects_mutated_numeric_facts_across_translations() {
    for n in [2, 3, 7, 10, 19, 100, 250, 1234] {
        let original = format!("The total cost is €{n} million.");
        let translated = format!("El coste es de {n} millones de euros.");
        assert!(supported(
            &original,
            &original,
            &translated,
            "emphasis",
            "en",
            "es"
        ));
        for changed in [
            translated.replace("euros", "dólares"),
            translated.replace("millones", "mil millones"),
            translated.replace(&n.to_string(), &(n + 1).to_string()),
        ] {
            assert!(
                !supported(&original, &original, &changed, "emphasis", "en", "es"),
                "{changed}"
            );
        }
        let rate = format!("The increase was +{n} percent.");
        for changed in [
            format!("El aumento fue de −{n}%."),
            format!("El aumento fue de +{n} puntos porcentuales."),
        ] {
            assert!(!supported(&rate, &rate, &changed, "emphasis", "en", "es"));
        }
    }
}

#[tokio::test]
async fn skips_unquotable_prompts_and_limits_ids_to_eligible_evidence() {
    let mut event = crate::ingest::events("it").remove(0);
    event.sources.truncate(2);
    event.sources[1].social = true;
    let reports = passages(&event, &[]).unwrap();
    assert_eq!(
        schema(&reports_for_model(&event.id, &reports))["properties"]["claims"]["items"]["properties"]
            ["evidence"]["items"]["properties"]["source"]["enum"],
        json!(["R1"])
    );
    let s = &mut event.sources[0];
    s.title = "Too".into();
    s.text = "short".into();
    assert_eq!(
        compare(&event, "it", ("", "", "")).await.unwrap_err(),
        "invalid_evidence"
    );
    event.sources.push(event.sources[0].clone());
    assert_eq!(passages(&event, &[]).unwrap().len(), 1);
    event.sources[2].text.push_str(" and different");
    assert!(passages(&event, &[]).is_err());
}

#[test]
fn rejects_both_directions_of_direct_approval_reversal() {
    for (original, translation, lang) in [
        (
            "No se ha aprobado la propuesta.",
            "The proposal was approved.",
            "es",
        ),
        (
            "La proposta non è stata approvata.",
            "The proposal was approved.",
            "it",
        ),
        ("It wasn’t approved.", "The proposal was approved.", "en"),
        (
            "La propuesta fue aprobada.",
            "The proposal was not approved.",
            "es",
        ),
    ] {
        assert!(!supported(
            original,
            original,
            translation,
            "emphasis",
            lang,
            "en"
        ));
    }
}

#[test]
fn question_cache_ignores_presentation_but_tracks_order_and_evidence() {
    let mut context = crate::ingest::events("it");
    context.truncate(2);
    let key = |events: &[Event]| question_key("ask", "it", "What happened?", events).unwrap();
    let original = key(&context);
    context[0].display_lang = "de".into();
    context[0].timeline.push("unrelated".into());
    context[0].claims.clear();
    assert_eq!(key(&context), original);
    context.reverse();
    assert_ne!(key(&context), original);
    context.reverse();
    context[0].version += 1;
    assert_ne!(key(&context), original);
    context[0].version -= 1;
    context[0].sources[0].text.push_str(" Correction.");
    assert_ne!(key(&context), original);
}

#[test]
fn compact_labels_are_local_and_preserve_original_citations() {
    let mut event = crate::ingest::events("it").remove(0);
    event.id = "1234567890abcdef12345678".into();
    event.sources.truncate(1);
    event.sources[0].id = "abcdef1234567890abcdef12".into();
    let evidence = checked_passages(&event, &[]).unwrap();
    let reports = reports_for_model(&event.id, &evidence);
    let wire = json!(reports);
    assert_eq!(wire[0]["event"], "E1");
    assert_eq!(wire[0]["id"], "R1");
    assert_eq!(wire[0]["text"], event.sources[0].text);
    let aliases = reports
        .iter()
        .map(|r| (r.id.as_str(), r.passage.id))
        .collect();
    let answer = |id: &str| {
        parse(&json!({"claims":[{"kind":"emphasis","text":"The vote had 178 supporters.","evidence":[{"source":id,"quote":"Con 178 votos a favor"}]}]}).to_string(), &evidence,false,"en",&aliases)
    };
    assert_eq!(
        answer("R1").unwrap()[0].sources,
        [event.sources[0].id.clone()]
    );
    assert!(answer("R2").is_err());
    assert!(answer(&event.sources[0].id).is_err());
}

#[test]
fn overview_repetition_is_removed_only_after_evidence_validation() {
    let event = crate::ingest::events("it").remove(0);
    let reports = passages(&event, &[]).unwrap();
    let aliases = reports.iter().map(|p| (p.id, p.id)).collect();
    let citations = json!([{"source":"es1","quote":"Con 178 votos a favor"},{"source":"en1","quote":"by 178 votes"}]);
    let mut reply = json!({"claims":[
        {"kind":"overview","text":"The vote had 178 supporters.","evidence":citations},
        {"kind":"agreement","text":"The vote had  178 supporters.","evidence":citations},
        {"kind":"emphasis","text":"The vote had 178 supporters.","evidence":[{"source":"es1","quote":"Con 178 votos a favor"}]}
    ]});
    let run = |value: &Value| parse(&value.to_string(), &reports, true, "en", &aliases);
    assert_eq!(run(&reply).unwrap().len(), 1);
    reply["claims"][1]["evidence"][0]["quote"] = json!("This was never said");
    assert!(run(&reply).is_err());
}

#[test]
fn article_schema_uses_attribution_and_keeps_comparison_kinds_for_comparisons() {
    for article in [false, true] {
        let format = claim_schema(json!({}), article);
        let kinds = format["properties"]["claims"]["items"]["properties"]["kind"]["enum"]
            .as_array()
            .unwrap();
        assert!(kinds.contains(&json!("emphasis")));
        for kind in ["agreement", "disputed"] {
            assert_eq!(kinds.contains(&json!(kind)), !article);
        }
    }
}

#[test]
fn headline_only_article_schema_limits_quotes_to_public_titles() {
    let mut event = crate::ingest::events("it").remove(0);
    event.sources.truncate(2);
    event.sources[1].social = true;
    event.sources[0].text.clear();
    let evidence = checked_passages(&event, &[]).unwrap();
    let reports = reports_for_model(&event.id, &evidence);
    let catalog = article::Catalog::new(&reports);
    assert_eq!(catalog.quotes.len(), 1);
    assert_eq!(catalog.quotes[0].1, event.sources[0].title);
}

#[test]
fn quantity_roles_survive_claim_validation() {
    for (source, claim) in [
        ("Brent costs USD 82 per barrel.", "Brent costs USD 82."),
        (
            "Brent costs USD 82 per barrel.",
            "Brent costs EUR 82 per barrel.",
        ),
        ("Brent costs USD 82/bbl.", "Brent costs USD 82 per tonne."),
        ("Brent costs USD 82.", "Brent costs USD 82 per barrel."),
        ("It cost CAD 15.", "It cost USD 15."),
        ("It cost ¥250.", "It cost CNY 250."),
        ("Fees of €20 and £10.", "Fees of £20 and €10."),
        ("At least 40 attended.", "Exactly 40 attended."),
        ("We recorded 10–15 cases.", "We recorded 25 cases."),
        ("There were 3 per thousand.", "There were 3 per million."),
        ("An increase of 2 degrees.", "The reading was 2 degrees."),
        (
            "4 displaced and 20 evacuated.",
            "20 displaced and 4 evacuated.",
        ),
    ] {
        assert!(
            !supported(source, source, claim, "emphasis", "en", "en"),
            "{source}"
        );
    }
    for (source, claim, from, to) in [
        ("Al menos 40 llegaron.", "At least 40 arrived.", "es", "en"),
        ("Se gastó 1 billón.", "They spent 1 trillion.", "es", "en"),
        (
            "Brent a 82 USD al barile.",
            "Brent at USD 82 per barrel.",
            "it",
            "en",
        ),
        (
            "Brent a 82 USD por barril.",
            "Brent à 82 USD le baril.",
            "es",
            "fr",
        ),
        (
            "Brent at USD 82/bbl.",
            "Brent bei 82 USD je Fass.",
            "en",
            "de",
        ),
        ("An EUR250 grant.", "A 250 EUR grant.", "en", "en"),
        ("A 5‑million grant.", "A 5 million grant.", "en", "en"),
    ] {
        assert!(
            supported(source, source, claim, "emphasis", from, to),
            "{source}"
        );
    }
    assert!(!supported(
        "Se gastó 1 billón.",
        "Se gastó 1 billón.",
        "They spent 1 billion.",
        "emphasis",
        "es",
        "en"
    ));
}

#[test]
fn procedural_context_cannot_document_a_new_vote() {
    let passage = Passage {
        encyclopedia: false,
        role: "government",
        context_only: true,
        event: "event",
        id: "a",
        outlet: "Government",
        origin: "Government",
        primary: true,
        language: "en",
        date: "",
        title: "",
        text: "The assembly votes on legislation.".into(),
        truncated: false,
    };
    for text in [
        "The assembly voted today.",
        "Oggi si è votato.",
        "Hoy se votó.",
        "Le vote a eu lieu aujourd’hui.",
        "Heute wurde abgestimmt.",
    ] {
        let answer = json!({"claims":[{"kind":"emphasis","text":text,"evidence":[{"source":"a","quote":"The assembly votes on legislation."}]}]});
        assert!(
            parse(
                &answer.to_string(),
                std::slice::from_ref(&passage),
                false,
                "en",
                &HashMap::from([("a", "a")])
            )
            .is_err()
        );
    }
}

#[test]
fn projected_earnings_must_keep_forecast_status() {
    let quote = "The company expects quarterly earnings of 420 million dollars.";
    assert!(!supported(
        quote,
        quote,
        "The company earned 420 million dollars.",
        "emphasis",
        "en",
        "en"
    ));
    assert!(supported(quote, quote, quote, "emphasis", "en", "en"));
}

#[test]
fn quoted_opponent_and_revised_totals_survive_paraphrase() {
    let quote = "The minister quoted her opponent, who said: “We should resign.”";
    assert!(!supported(
        quote,
        quote,
        "The minister called for resignations.",
        "emphasis",
        "en",
        "en"
    ));
    assert!(supported(
        quote,
        quote,
        "The minister’s opponent called for resignations.",
        "emphasis",
        "en",
        "en"
    ));
    let revised = "Correction: the count was 42 on March 2, corrected to 48 on March 3.";
    assert!(!supported(
        revised,
        revised,
        "Correction: the count is 48.",
        "correction",
        "en",
        "en"
    ));
    assert!(supported(
        revised,
        revised,
        revised,
        "correction",
        "en",
        "en"
    ));
}

#[test]
fn agreement_requires_two_effects_witnesses() {
    fn passage(id: &str, title: &str) -> Passage<'static> {
        let name = if id == "a" { "First" } else { "Second" };
        Passage {
            encyclopedia: false,
            role: "",
            context_only: false,
            event: "event",
            id: name,
            outlet: name,
            origin: name,
            primary: false,
            language: "en",
            date: "",
            title: "",
            text: title.to_owned(),
            truncated: false,
        }
    }
    let dates = "The vote is on Thursday.";
    let effect = "The effects of the vote include higher fees.";
    for (second, expected) in [(dates, false), (effect, true)] {
        let claims = json!({"claims":[{"kind":"agreement","text":effect,"evidence":[{"source":"First","quote":effect},{"source":"Second","quote":second}]}]});
        assert_eq!(
            parse(
                &claims.to_string(),
                &[passage("a", effect), passage("b", second)],
                false,
                "en",
                &HashMap::from([("First", "First"), ("Second", "Second")])
            )
            .is_ok(),
            expected
        );
    }
}

#[test]
fn dated_order_not_generic_guidance() {
    let order = "The court issued an order on 2026-03-19.";
    let guide = "A court may have issued an order on 2026-03-19.";
    for (quote, yes) in [
        (order, true),
        (guide, false),
        ("The ministry issued an order on 2026-03-19.", false),
    ] {
        let p = Passage {
            encyclopedia: false,
            role: "government",
            context_only: true,
            event: "event",
            id: "a",
            outlet: "Court",
            origin: "Court",
            primary: true,
            language: "en",
            date: "2026-03-19",
            title: "",
            text: quote.into(),
            truncated: false,
        };
        let answer = json!({"claims":[{"kind":"emphasis","text":order,"evidence":[{"source":"a","quote":quote}]}]});
        assert_eq!(
            parse(
                &answer.to_string(),
                &[p],
                false,
                "en",
                &HashMap::from([("a", "a")])
            )
            .is_ok(),
            yes
        );
    }
}
#[test]
fn indirect_named_critic_and_figure_order() {
    let nested = "The minister said: “Opponent Lopez said: «The plan was flawed.»”";
    assert!(!guards::retains_opponent(
        nested,
        "The minister criticized the plan."
    ));
    assert!(!guards::retains_opponent(
        nested,
        "Opponent Cruz criticized the plan."
    ));
    assert!(guards::retains_opponent(
        nested,
        "Opponent Lopez criticized the plan."
    ));
    let quote = "The minister quoted opponent Lopez who said the plan was flawed.";
    for (claim, yes) in [
        ("Opponent Lopez criticized the plan.", true),
        ("Opponent Cruz criticized the plan.", false),
        ("The minister criticized the plan.", false),
    ] {
        assert_eq!(supported(quote, quote, claim, "emphasis", "en", "en"), yes);
    }
    let q = "Correction: the count was 42 on March 2, corrected to 48 on March 3.";
    assert!(!supported(
        q,
        q,
        "Correction: the count was 48 on March 2, corrected to 42 on March 3.",
        "correction",
        "en",
        "en"
    ));
}
