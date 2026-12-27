//! Request-scoped only. An unfinished reading must never enter the result cache.
use crate::{App, Claim, Event, InferenceResponse, Reader, Result, verification};
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use tokio::sync::OnceCell;
use uuid::Uuid;

type Key = (String, Uuid);
static ACTIVE: Mutex<BTreeMap<Key, Entry>> = Mutex::new(BTreeMap::new());

#[derive(Default)]
struct Entry {
    count: usize,
    preview: Option<Arc<Preview>>,
}
struct Preview {
    lang: String,
    event: Event,
    related: Vec<Event>,
    claims: Vec<Claim>,
    checked: OnceCell<Vec<Claim>>,
}
pub(crate) struct Progress(Key);
impl Progress {
    pub(crate) fn start(
        owner: &str,
        id: Uuid,
        lang: &str,
        event: &Event,
        related: &[Event],
        claims: Option<&[Claim]>,
    ) -> Self {
        let key = (owner.into(), id);
        let preview = claims.map(|claims| {
            Arc::new(Preview {
                lang: lang.into(),
                event: event.clone(),
                related: related.to_vec(),
                claims: claims.to_vec(),
                checked: OnceCell::new(),
            })
        });
        let mut active = ACTIVE.lock().unwrap();
        let entry = active.entry(key.clone()).or_default();
        entry.count += 1;
        // Ambiguous progress IDs may report activity but never return text.
        entry.preview = if entry.count == 1 { preview } else { None };
        Self(key)
    }
}
impl Drop for Progress {
    fn drop(&mut self) {
        let mut active = ACTIVE.lock().unwrap();
        if let Some(entry) = active.get_mut(&self.0) {
            entry.count -= 1;
            if entry.count == 0 {
                active.remove(&self.0);
            }
        }
    }
}

pub(crate) async fn progress(
    Extension(Reader(owner)): Extension<Reader>,
    Path(id): Path<Uuid>,
) -> Json<bool> {
    Json(ACTIVE.lock().unwrap().contains_key(&(owner, id)))
}

#[derive(serde::Serialize, Default)]
pub(crate) struct Status {
    retrying: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    article: Option<InferenceResponse>,
}

pub(crate) async fn preview(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Path(id): Path<Uuid>,
) -> Result<Json<Status>> {
    let key = (owner, id);
    let snap = {
        let active = ACTIVE.lock().unwrap();
        let Some(entry) = active.get(&key) else {
            return Ok(Json(Status::default()));
        };
        let Some(snap) = entry.preview.clone() else {
            return Ok(Json(Status {
                retrying: true,
                article: None,
            }));
        };
        snap
    };
    let mut claims = snap
        .checked
        .get_or_init(|| async {
            let mut claims = snap.claims.clone();
            verification::attach(
                &mut claims,
                &snap.event,
                &snap.claims[0].web_sources,
                &snap.lang,
                true,
            )
            .await;
            claims
        })
        .await
        .clone();
    let links = std::mem::take(&mut claims[0].web_sources);
    // Recheck reader preferences, story and timeline at every delivery.
    let Json(mut response) = app
        .deliver(&key.0, &snap.lang, &snap.event, Some(&snap.related), claims)
        .await?;
    if !ACTIVE
        .lock()
        .unwrap()
        .get(&key)
        .and_then(|e| e.preview.as_ref())
        .is_some_and(|p| Arc::ptr_eq(p, &snap))
    {
        return Ok(Json(Status::default()));
    }
    response.background = links;
    response.coverage = Some("single");
    Ok(Json(Status {
        retrying: true,
        article: Some(response),
    }))
}

#[test]
fn preview_is_scoped_and_collisions_fail_closed() {
    let id = Uuid::new_v4();
    let key = ("one".to_owned(), id);
    let start = || {
        Progress::start(
            "one",
            id,
            "it",
            &Event::default(),
            &[],
            Some(&[Claim::default()]),
        )
    };
    let guard = start();
    assert!(ACTIVE.lock().unwrap()[&key].preview.is_some());
    assert!(!ACTIVE.lock().unwrap().contains_key(&("two".into(), id)));
    let duplicate = start();
    drop(duplicate);
    assert!(ACTIVE.lock().unwrap()[&key].preview.is_none());
    drop(guard);
    assert!(!ACTIVE.lock().unwrap().contains_key(&key));
    let _invalid = Progress::start("one", id, "it", &Event::default(), &[], None);
    assert!(ACTIVE.lock().unwrap()[&key].preview.is_none());
}
