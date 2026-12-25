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
    assert!(
        !hits
            .iter()
            .any(|r| matches!(r.outlet.as_str(), "Open" | "Archive"))
    );
    let wiki = Source {
        text: "Attore e stuntman nei western italiani.".into(),
        ..Default::default()
    };
    let selected = select_news(&seed, &[wiki], hits);
    assert_eq!(selected.len(), 6);
    assert!(!selected.iter().any(|r| r.outlet == "Rumours"));
    assert_eq!(selected[0].outlet, "Outlet 0");
    assert_eq!(selected[1].outlet, "Cinema");
    assert!(selected[1].url.ends_with("/a8"));
}
