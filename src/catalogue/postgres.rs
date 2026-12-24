use super::*;
use uuid::Uuid;

// This never starts the feed poller, reads real articles or calls a model.
#[tokio::test]
#[ignore = "requires a new disposable database in RISCONTRO_CATALOGUE_TEST_URL"]
async fn source_isolation() {
    let url = std::env::var("RISCONTRO_CATALOGUE_TEST_URL").unwrap();
    let mut db = Database::new(url, "test".into());
    db.live = true;
    let client = db.connect().await.unwrap();
    let exists: bool = client
        .query_one("SELECT to_regnamespace('riscontro_live') IS NOT NULL", &[])
        .await
        .unwrap()
        .get(0);
    assert!(!exists, "Use a clean database");
    db.load().await.unwrap();
    let app = App {
        db: db.clone(),
        connection: None,
        managed: None,
    };
    let reader = Uuid::new_v4().to_string();
    let other = Uuid::new_v4().to_string();
    let mut event = crate::ingest::events("it").remove(0);
    event.sources.truncate(2);
    event.sources[0].outlet = "DIRE".to_owned();
    event.sources[1].outlet = "RaiNews".to_owned();
    event.claims.clear();
    client
        .execute(
            "INSERT INTO articles(id,data) VALUES ('seed',$1)",
            &[&json!(event.sources[0])],
        )
        .await
        .unwrap();
    client
        .execute(
            "INSERT INTO reports(lang,id,position,evidence) VALUES ('it',$1,1,$2)",
            &[&event.id, &json!(event)],
        )
        .await
        .unwrap();
    for key in [&reader, &other] {
        let edition = app.edition(key, "it").await.unwrap();
        assert_eq!(edition["events"][0]["sources"].as_array().unwrap().len(), 2);
    }
    let change = |outlets: Vec<String>| {
        update(
            State(app.clone()),
            Extension(Reader(reader.clone())),
            Json(Change {
                muted: outlets.into_iter().collect(),
            }),
        )
    };
    assert!(change(vec!["unknown".into()]).await.is_err());
    assert!(
        change(
            Selection::new(BTreeSet::new())
                .unwrap()
                .outlets
                .into_iter()
                .collect()
        )
        .await
        .is_err()
    );
    assert!(change(vec!["DIRE".into()]).await.is_ok());
    let filtered = app.edition(&reader, "it").await.unwrap();
    assert_eq!(filtered["sources"]["muted"], json!(["DIRE"]));
    assert_eq!(filtered["events"][0]["title"], event.sources[1].title);
    assert_eq!(
        filtered["events"][0]["sources"].as_array().unwrap().len(),
        1
    );
    let unchanged = app.edition(&other, "it").await.unwrap();
    assert_eq!(unchanged["sources"]["muted"], json!([]));
    assert_eq!(
        unchanged["events"][0]["sources"].as_array().unwrap().len(),
        2
    );
    assert!(change(vec!["DIRE".into(), "RaiNews".into()]).await.is_ok());
    assert!(db.for_reader(&reader, "it").await.unwrap().is_empty());
    assert!(change(vec![]).await.is_ok());
    assert_eq!(
        db.for_reader(&reader, "it").await.unwrap()[0].version,
        event.version
    );
}
