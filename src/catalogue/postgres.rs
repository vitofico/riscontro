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
    db.load(true).await.unwrap();
    db.migrate(true).await.unwrap();
    db.migrate(false).await.unwrap();
    let app = App {
        db: db.clone(),
        connection: None,
        managed: None,
    };
    let reader = Uuid::new_v4().to_string();
    let other = Uuid::new_v4().to_string();
    let mut event = crate::ingest::events("it").remove(0);
    event.sources.truncate(2);
    // This test seeds the Italian edition without a translation worker.
    for (i, source) in event.sources.iter_mut().enumerate() {
        source.lang = "it".into();
        source.title = format!("Il Parlamento vota la legge sugli affitti, resoconto {i}");
        source.text = "La proposta passa al Senato.".into();
    }
    event.title.clone_from(&event.sources[0].title);
    event.summary.clone_from(&event.sources[0].text);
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
    assert!(db.events("it").await.unwrap().is_empty());
    client
        .execute(
            "INSERT INTO publication(basis) VALUES ($1)",
            &[&[0u8; 32].as_slice()],
        )
        .await
        .unwrap();
    for key in [&reader, &other] {
        let edition = json!(app.edition(key, "it").await.unwrap());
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
    collection(&db, &reader, &other).await;
    let filtered = json!(app.edition(&reader, "it").await.unwrap());
    assert_eq!(filtered["sources"]["muted"], json!(["DIRE"]));
    assert_eq!(filtered["events"][0]["title"], event.sources[1].title);
    assert_eq!(
        filtered["events"][0]["sources"].as_array().unwrap().len(),
        1
    );
    let named = db.stories(&reader, "it", &[&event.id]).await.unwrap();
    assert_eq!(named.len(), 1);
    assert_eq!(json!(named[0].version), filtered["events"][0]["version"]);
    assert_eq!(named[0].sources.len(), 1);
    assert!(db.stories(&reader, "it", &["-"]).await.unwrap().is_empty());
    let unchanged = json!(app.edition(&other, "it").await.unwrap());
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
    publications(&db, &client, &reader, &event.id).await;
}

async fn publications(db: &Database, client: &Client, reader: &str, id: &str) {
    let title = async || {
        let events = db.for_reader(reader, "it").await.unwrap();
        events.first().map(|e| e.title.clone())
    };
    let publish = async |age: &str| {
        let sql = format!("UPDATE publication SET verified_at=clock_timestamp()-interval '{age}'");
        client.batch_execute(&sql).await.unwrap();
    };
    let first = title().await;
    assert!(first.is_some());
    client
        .execute(
            "UPDATE reports SET evidence=jsonb_set(evidence,'{title}','\"Nuova\"') WHERE id=$1",
            &[&id],
        )
        .await
        .unwrap();
    // Stories are read again only with the next publication.
    assert_eq!(title().await, first);
    publish("0 hours").await;
    assert_eq!(title().await.as_deref(), Some("Nuova"));
    publish("25 hours").await;
    assert_eq!(title().await, None);
    publish("1 hour").await;
    assert_eq!(title().await.as_deref(), Some("Nuova"));
    client
        .batch_execute("UPDATE articles SET seen_at=now()-interval '25 hours'")
        .await
        .unwrap();
    assert_eq!(title().await, None);
}

async fn collection(db: &Database, reader: &str, other: &str) {
    let mut client = db.connect().await.unwrap();
    let poll = json!({"key":"test","ids":["a"],"success":true,"stats":{"outlet":"DIRE","status":"ok","receivedBytes":1234,"fingerprint":"abc"}});
    record_polls(&client, std::slice::from_ref(&poll))
        .await
        .unwrap();
    let stats = db.usage_stats(&client, other).await.unwrap();
    let mut unchanged = poll.clone();
    unchanged["stats"]["status"] = json!("unchanged");
    unchanged["stats"]["receivedBytes"] = json!(0);
    unchanged["stats"]["cache"] = json!("hit");
    for _ in 0..2 {
        record_polls(&client, std::slice::from_ref(&unchanged))
            .await
            .unwrap();
    }
    assert_eq!(db.usage_stats(&client, other).await.unwrap(), stats);
    assert_eq!(
        client
            .query_one(
                "SELECT stats->>'overlap' FROM feed_status WHERE feed_key='test'",
                &[]
            )
            .await
            .unwrap()
            .get::<_, String>(0),
        "1"
    );
    assert!(stats["feeds"][0]["snapshotAt"].is_string());
    assert_eq!(
        db.usage_stats(&client, reader).await.unwrap()["feeds"],
        json!([])
    );
    assert_eq!(
        client
            .query_one(
                "SELECT stats->>'estimatedSaved' FROM feed_status WHERE feed_key='test'",
                &[]
            )
            .await
            .unwrap()
            .get::<_, String>(0),
        "1234"
    );
    let values: serde_json::Value = client
        .query_one("SELECT stats FROM feed_status WHERE feed_key='test'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(values["bodyBytesTotal"], 1234);
    assert_eq!(values["avoidedEstimateTotal"], 2468);
    assert_eq!(values["unchangedTotal"], 2);
    let mut repeated = poll.clone();
    repeated["stats"]["cache"] = json!("hit");
    record_polls(&client, &[repeated]).await.unwrap();
    let values: serde_json::Value = client
        .query_one("SELECT stats FROM feed_status WHERE feed_key='test'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(values["conditionalTotal"], 3);
    assert_eq!(values["redundantTotal"], 1);
    for phase in ["lookup", "body", "lookup"] {
        record_polls(&client,&[json!({"key":"test","ids":[],"success":false,"stats":{"outlet":"DIRE","status":"timeout","phase":phase}})]).await.unwrap();
    }
    let timeouts: serde_json::Value = client
        .query_one(
            "SELECT stats->'timeouts' FROM feed_status WHERE feed_key='test'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(timeouts, json!({"lookup":2,"body":1}));
    let gone =
        json!({"key":"test","ids":[],"success":false,"stats":{"outlet":"DIRE","status":"gone"}});
    for expected in [false, true] {
        record_polls(&client, std::slice::from_ref(&gone))
            .await
            .unwrap();
        assert_eq!(client.query_one("SELECT (stats->>'retirementReview')::boolean FROM feed_status WHERE feed_key='test'",&[]).await.unwrap().get::<_,bool>(0),expected);
    }
    let failure = json!({"key":"test","ids":[],"success":false,"stats":{"outlet":"DIRE","status":"transport"}});
    record_polls(&client, &[failure]).await.unwrap();
    let failed = db.usage_stats(&client, other).await.unwrap();
    assert!(failed["feeds"][0]["lastSuccess"].is_string());
    let empty =
        json!({"key":"test","ids":[],"success":false,"stats":{"outlet":"DIRE","status":"empty"}});
    record_polls(&client, &[empty]).await.unwrap();
    let status = db.usage_stats(&client, other).await.unwrap();
    assert!(status["feeds"][0]["lastPollOk"].is_string());
    assert!(status["feeds"][0]["outage"].is_string());
    record_polls(&client, &[poll]).await.unwrap();
    assert!(
        db.usage_stats(&client, other).await.unwrap()["feeds"][0]["recoverySeconds"].is_number()
    );
    assert!(client.query_one("SELECT (stats->'daily'->(stats->>'day')->>'polls')::int>=6 FROM feed_status WHERE feed_key='test'",&[]).await.unwrap().get::<_,bool>(0));
    assert_eq!(
        db.usage_stats(&client, other).await.unwrap()["feeds"][0]["status"],
        "ok"
    );
    let mut a = crate::types::Source {
        id: "original".into(),
        url: "https://example.org/a".into(),
        guid: "stable".into(),
        title: "One".into(),
        date: chrono::Utc::now().date_naive().to_string(),
        ..Default::default()
    };
    let tx = client.transaction().await.unwrap();
    save_articles(&tx, std::slice::from_mut(&mut a))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let tx = client.transaction().await.unwrap();
    a.url = "https://example.org/b".into();
    a.id = "new".into();
    a.title = "Two".into();
    save_articles(&tx, std::slice::from_mut(&mut a))
        .await
        .unwrap();
    assert_eq!(a.id, "original");
    assert_eq!(
        tx.query_one(
            "SELECT title FROM headline_history WHERE article_id='original'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, String>(0),
        "One"
    );
    a.title = "Three".into();
    save_articles(&tx, std::slice::from_mut(&mut a))
        .await
        .unwrap();
    let titles:Vec<String>=tx.query_one("SELECT array_agg(title ORDER BY replaced_at) FROM headline_history WHERE article_id='original'",&[]).await.unwrap().get(0);
    assert_eq!(titles, ["One", "Two"]);
    a.title_fingerprint = "same".into();
    save_articles(&tx, std::slice::from_mut(&mut a))
        .await
        .unwrap();
    a.title = "Three!".into();
    save_articles(&tx, std::slice::from_mut(&mut a))
        .await
        .unwrap();
    assert_eq!(
        tx.query_one(
            "SELECT count(*) FROM headline_history WHERE article_id='original'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        2
    );
    a.title = "Four".into();
    a.title_fingerprint = "edited".into();
    save_articles(&tx, std::slice::from_mut(&mut a))
        .await
        .unwrap();
    assert_eq!(
        tx.query_one(
            "SELECT jsonb_array_length(data->'change_window') FROM articles WHERE id='original'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, i32>(0),
        2
    );
    tx.execute(
        "INSERT INTO headline_history(article_id,title,replaced_at)
        SELECT 'original','version '||i,now()-i*interval '1 minute' FROM generate_series(1,100)i",
        &[],
    )
    .await
    .unwrap();
    save_articles(&tx, std::slice::from_mut(&mut a))
        .await
        .unwrap();
    assert_eq!(
        tx.query_one(
            "SELECT count(*) FROM headline_history WHERE article_id='original'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        64
    );
    tx.execute("INSERT INTO articles(id,data) SELECT 'bulk-'||n,jsonb_build_object('id','bulk-'||n,'date',$1::text,'social',false,'outlet','bulk','lang','es') FROM generate_series(1,1820) n",&[&a.date]).await.unwrap();
    tx.execute("INSERT INTO articles(id,data) VALUES ('old','{\"id\":\"old\",\"date\":\"2000-01-01\",\"social\":false}')",&[]).await.unwrap();
    let recent = recent_articles(&tx).await.unwrap();
    assert_eq!(recent.len(), 1800);
    assert!(recent.iter().any(|a| a["id"] == "original"));
    assert!(!recent.iter().any(|a| a["id"] == "old"));
    tx.rollback().await.unwrap();
    client
        .batch_execute("DELETE FROM articles WHERE id='original'; DELETE FROM feed_status")
        .await
        .unwrap();
}
