use super::tests::{diverse_haiku, luna};
use crate::{
    App, Database, Error, Limits, Reader, ask, prepare_article,
    types::{Event, Source},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    routing::post,
};
use serde_json::json;
use std::{sync::Arc, time::Duration};
use tokio::sync::Notify;

#[tokio::test]
#[ignore = "requires an empty, disposable RISCONTRO_READING_TEST_URL PostgreSQL database"]
async fn progressive_reading_and_preparation() {
    let mut db = Database::new(
        std::env::var("RISCONTRO_READING_TEST_URL").unwrap(),
        "fixture".into(),
    );
    db.live = true;
    let pg = db.connect().await.unwrap();
    assert!(
        pg.query_opt(
            "SELECT 1 FROM pg_namespace WHERE nspname='riscontro_live'",
            &[]
        )
        .await
        .unwrap()
        .is_none()
    );
    db.migrate(true).await.unwrap();
    pg.batch_execute(
        "INSERT INTO readers(id) VALUES ('one');
        INSERT INTO articles(id,data) VALUES ('stub','{}');
        INSERT INTO publication(basis) VALUES (decode(repeat('00',32),'hex'))",
    )
    .await
    .unwrap();
    for id in ["first", "second"] {
        let mut event = Event {
            id: id.into(),
            version: 1,
            date: "2026-12-27".into(),
            sources: vec![Source {
                id: "s".into(),
                outlet: "DIRE".into(),
                origin: "DIRE".into(),
                lang: "it".into(),
                date: "2026-12-27".into(),
                title: "Il consiglio comunale approva il piano per il nuovo ponte".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        if id == "second" {
            event.sources.push(Source {
                id: "b".into(),
                outlet: "Eunews".into(),
                origin: "Eunews".into(),
                title: "Approvata la costruzione del ponte in città".into(),
                ..event.sources[0].clone()
            });
        }
        pg.execute(
            "INSERT INTO reports VALUES('it',$1,1,$2)",
            &[&id, &json!(event)],
        )
        .await
        .unwrap();
    }
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let signals = (started.clone(), release.clone());
    let router = Router::new()
        .route("/v1/responses", post(|| async { Json(luna()) }))
        .route(
            "/anthropic/v1/messages",
            post(move || async move {
                signals.0.notify_one();
                signals.1.notified().await;
                Json(diverse_haiku())
            }),
        );
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", socket.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
    let app = App {
        db: db.clone(),
        managed: Some(Arc::new("fixture".into())),
        connection: Some(Arc::new((base, "fixture".into()))),
    };
    let reader = || Extension(Reader("one".into()));
    let first = || Path("first".to_owned());
    let id = uuid::Uuid::new_v4();
    let input = |progress| {
        Json(serde_json::from_value(json!({"lang":"it","version":1,"progress":progress,
        "question":"Approfondisci · 2 min","reading":{"web":true,"article":{"style":"news","depth":"short"}}})).unwrap())
    };
    let pending = tokio::spawn(ask(State(app.clone()), reader(), first(), input(Some(id))));
    tokio::time::timeout(Duration::from_secs(5), started.notified())
        .await
        .unwrap();
    let preview =
        |who: &str| super::preview(State(app.clone()), Extension(Reader(who.into())), Path(id));
    let status = |reply: Json<super::progress::Status>| json!(reply.0);
    assert_eq!(
        status(preview("other").await.unwrap()),
        json!({"retrying":false})
    );
    let early = status(preview("one").await.unwrap());
    assert_eq!(early["article"]["coverage"], "single");
    assert_eq!(early["article"]["budget"]["spent"], 1);
    assert!(early["article"]["claims"][0]["verification"].is_object());
    assert_eq!(early["article"]["background"].as_array().unwrap().len(), 1);
    pg.batch_execute("UPDATE readers SET muted=ARRAY['DIRE'] WHERE id='one'")
        .await
        .unwrap();
    assert!(matches!(preview("one").await, Err(Error("stale"))));
    pg.batch_execute("UPDATE readers SET muted='{}' WHERE id='one'")
        .await
        .unwrap();
    release.notify_one();
    let result = pending.await.unwrap().unwrap().0;
    assert_eq!(result.budget.spent, 1);
    assert_eq!(result.background.len(), 2);
    assert_eq!(
        status(preview("one").await.unwrap()),
        json!({"retrying":false})
    );

    assert!(matches!(
        prepare_article(State(app.clone()), reader(), first(), input(None)).await,
        Err(Error("invalid_evidence"))
    ));
    let prepare = || {
        prepare_article(
            State(app.clone()),
            reader(),
            Path("second".into()),
            input(None),
        )
    };
    let limit = |automatic| {
        db.budget(
            "one",
            Some(Limits {
                limit: 2,
                automatic,
            }),
        )
    };
    limit(0).await.unwrap();
    assert!(matches!(prepare().await, Err(Error("exhausted"))));
    limit(50).await.unwrap();
    release.notify_one();
    let prepared = prepare().await.unwrap().0;
    assert_eq!((prepared.budget.spent, prepared.budget.prepared), (2, 1));
    server.abort();
    for story in ["first", "second"] {
        let cached = ask(
            State(app.clone()),
            reader(),
            Path(story.into()),
            input(None),
        )
        .await
        .unwrap()
        .0;
        assert_eq!((cached.budget.spent, cached.budget.prepared), (2, 1));
        assert_eq!(cached.background.len(), 2);
    }
}
