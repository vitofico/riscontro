//! Server-owned snapshots live beside, never inside, the client-editable profile.
//! Keep writes serialized with profile updates and never accept client-supplied prose.
use super::*;
use chrono::Utc;
use types::Source;

const DAY: i64 = 86_400_000;
pub fn retention(profile: &Value) -> i64 {
    profile["retention"].as_i64().unwrap_or(7)
}
fn active(profile: &Value) -> bool {
    profile["paused"] != true && retention(profile) > 0
}
fn recent(row: &Value, days: i64, now: i64) -> bool {
    days > 0
        && row["at"]
            .as_i64()
            .is_some_and(|at| (now - days * DAY..=now + 300_000).contains(&at))
}
fn eligible(s: &Source) -> bool {
    !s.social
        && !s.local_only()
        && !s.context_only
        && !s.title.trim().is_empty()
        && !matches!(
            s.evidence_role(),
            "encyclopedia" | "literature" | "government" | "same_pause" | "earlier_step"
        )
}
fn snapshot(event: &Event, cursor: &Value, now: i64) -> Option<Value> {
    let ids = cursor["ids"].as_array()?;
    if cursor["version"] != event.read_version.unwrap_or(event.version) {
        return None;
    }
    let sources: Vec<_> = event
        .sources
        .iter()
        .filter(|s| eligible(s) && ids.iter().any(|id| id == &s.id))
        .take(3)
        .map(|s| Source {
            id: s.id.clone(),
            title: s.title.clone(),
            date: s.date.clone(),
            url: s.url.clone(),
            outlet: s.outlet.clone(),
            origin: s.origin.clone(),
            lang: s.lang.clone(),
            primary: s.primary,
            text: s
                .text
                .get(..s.editorial_end.unwrap_or(s.text.len()))
                .filter(|text| text.chars().count() <= 500)
                .unwrap_or_default()
                .into(),
            ..Default::default()
        })
        .collect();
    let lead = sources.first()?;
    let item = Event {
        id: event.id.clone(),
        version: event.version,
        read_version: event.read_version,
        date: event.date.clone(),
        country: event.country.clone(),
        topic: event.topic.clone(),
        title: lead.title.clone(),
        sources,
        ..Default::default()
    };
    Some(json!({"at":cursor["at"].as_i64()?.min(now),"story":item}))
}
fn compact(rows: &mut Vec<Value>, days: i64, now: i64, count: usize, bytes: usize) {
    rows.retain(|v| recent(v, days, now));
    rows.sort_by_key(|row| std::cmp::Reverse(row["at"].as_i64()));
    let mut remaining = bytes;
    rows.retain(|v| {
        let n = v.to_string().len();
        if n > remaining {
            return false;
        }
        remaining -= n;
        true
    });
    rows.truncate(count);
}
fn rows(value: &Value, key: &str) -> Vec<Value> {
    value["_library"][key]
        .as_array()
        .cloned()
        .unwrap_or_default()
}
pub async fn with_snapshots(
    db: &Database,
    owner: &str,
    old: &Value,
    next: &Value,
) -> Result<Value> {
    let mut stored = next.clone();
    let days = retention(next);
    let now = Utc::now().timestamp_millis();
    if let Some(places) = stored.get_mut("places").and_then(Value::as_object_mut) {
        places.retain(|_, place| recent(place, days, now));
    }
    if days == 0
        || (old["read"].as_object().is_some_and(|m| !m.is_empty())
            && next["read"].as_object().is_none_or(|m| m.is_empty()))
        || next["clearAt"] != old["clearAt"]
    {
        return Ok(stored);
    }
    let mut articles = rows(old, "articles");
    let mut history = rows(old, "history");
    if active(next)
        && let Some(map) = next["read"].as_object()
    {
        let changed: Vec<_> = map
            .iter()
            .filter(|(id, v)| old["read"][id.as_str()] != **v && recent(v, days, now))
            .collect();
        if !changed.is_empty() {
            let ids: Vec<_> = changed.iter().map(|(id, _)| id.as_str()).collect();
            let events = db
                .stories(owner, next["language"].as_str().unwrap_or("it"), &ids)
                .await?;
            for (id, cursor) in changed {
                if let Some(event) = events.iter().find(|e| e.id == *id)
                    && let Some(item) = snapshot(event, cursor, now)
                {
                    history.retain(|v| {
                        v["story"]["id"] != *id || v["story"]["version"] != event.version
                    });
                    history.push(item);
                }
            }
        }
    }
    compact(&mut history, days, now, 120, 240 * 1024);
    compact(&mut articles, days, now, 12, 384 * 1024);
    if !articles.is_empty() || !history.is_empty() {
        stored["_library"] = json!({"history":history,"articles":articles});
    }
    Ok(stored)
}
async fn load(db: &Database, owner: &str) -> Result<Value> {
    let row = db
        .connect()
        .await?
        .query_opt(
            "SELECT profile FROM accounts WHERE reader=$1 AND NOT disabled",
            &[&owner],
        )
        .await?;
    Ok(row
        .and_then(|r| r.get::<_, Option<Value>>(0))
        .unwrap_or_default())
}
pub async fn remember(
    db: &Database,
    owner: &str,
    lang: &str,
    story: &Event,
    response: &mut InferenceResponse,
) -> Result<()> {
    if owner.starts_with("guest-")
        || story.id.starts_with("research-")
        || response.claims.is_empty()
        || response.insufficient
        || response.reading_fallback
        || story.sources.iter().any(|s| s.local_only())
    {
        return Ok(());
    }
    let mut client = db.connect().await?;
    let tx = client.transaction().await?;
    let Some(row) = tx
        .query_opt(
            "SELECT profile FROM accounts WHERE reader=$1 AND NOT disabled FOR UPDATE",
            &[&owner],
        )
        .await?
    else {
        return Ok(());
    };
    let mut profile = row.get::<_, Option<Value>>(0).unwrap_or_else(|| json!({}));
    if !active(&profile) {
        return Ok(());
    }
    let mut articles = rows(&profile, "articles");
    let now = Utc::now().timestamp_millis();
    let mut body = json!(response);
    body.as_object_mut().unwrap().remove("budget");
    if let Some(previous) = articles.iter().find(|row| {
        row["id"] == story.id
            && row["lang"] == lang
            && row["body"] == body
            && recent(row, retention(&profile), now)
    }) {
        response.receipt = previous["token"].as_str().map(str::to_owned);
        return Ok(());
    }
    let token = uuid::Uuid::new_v4().to_string();
    let entry = json!({"id":story.id,"lang":lang,"at":now,"body":body,"token":token});
    if entry.to_string().len() > 128 * 1024 {
        return Ok(());
    }
    articles.retain(|a| a["id"] != story.id || a["lang"] != lang);
    articles.insert(0, entry);
    compact(&mut articles, retention(&profile), now, 12, 384 * 1024);
    profile["_library"]["articles"] = Value::Array(articles);
    tx.execute(
        "UPDATE accounts SET profile=$2 WHERE reader=$1",
        &[&owner, &profile],
    )
    .await?;
    tx.commit().await?;
    response.receipt = Some(token);
    Ok(())
}
#[derive(Deserialize)]
pub struct Saved {
    lang: String,
    version: i32,
}
pub async fn saved(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Path(id): Path<String>,
    Query(q): Query<Saved>,
) -> Result<Json<Value>> {
    if !LANGUAGES.contains(&q.lang.as_str()) {
        return Err(Error("invalid"));
    }
    let profile = load(&app.db, &owner).await?;
    if !active(&profile) {
        return Ok(Json(Value::Null));
    }
    let now = Utc::now().timestamp_millis();
    let found = rows(&profile, "articles").into_iter().find(|r| {
        r["id"] == id
            && r["lang"] == q.lang
            && r["body"]["version"] == q.version
            && recent(r, retention(&profile), now)
    });
    let Some(entry) = found else {
        return Ok(Json(Value::Null));
    };
    let events = app.db.stories(&owner, &q.lang, &[&id]).await?;
    let Some(story) = events.iter().find(|e| e.id == id && e.version == q.version) else {
        return Ok(Json(Value::Null));
    };
    let mut body = entry["body"].clone();
    let refs = std::iter::once(&body)
        .chain(body["sections"].as_array().into_iter().flatten())
        .flat_map(|section| section["claims"].as_array().into_iter().flatten())
        .flat_map(|c| c["sources"].as_array().into_iter().flatten());
    if !refs.into_iter().all(|key| {
        story
            .sources
            .iter()
            .any(|s| key == &s.id && !s.local_only())
            || body["background"]
                .as_array()
                .is_some_and(|list| list.iter().any(|s| s["id"] == *key))
    }) {
        return Ok(Json(Value::Null));
    }
    body["receipt"] = entry["token"].clone();
    body["budget"] = json!(app.db.budget(&owner, None).await?);
    Ok(Json(body))
}
pub async fn archive(db: &Database, owner: &str, lang: &str, days: i64) -> Result<Vec<Event>> {
    if ![1, 7, 30].contains(&days) {
        return Err(Error("invalid"));
    }
    let profile = load(db, owner).await?;
    if !active(&profile) {
        return Ok(vec![]);
    }
    let (events, selection) = db.selected(owner, lang).await?;
    let now = Utc::now().timestamp_millis();
    let mut results = vec![];
    let mut known = std::collections::HashSet::new();
    for row in rows(&profile, "history") {
        if !recent(&row, days.min(retention(&profile)), now) {
            continue;
        }
        let Ok(mut e) = serde_json::from_value::<Event>(row["story"].clone()) else {
            continue;
        };
        if !known.insert(e.id.clone()) {
            continue;
        }
        e.sources
            .retain(|s| eligible(s) && selection.as_ref().is_none_or(|m| m.allows(&s.outlet)));
        if let Some(lead) = e.sources.first() {
            e.title.clone_from(&lead.title);
            results.push(e)
        }
    }
    // Existing accounts also have pre-upgrade read cursors without snapshots.
    for mut e in events {
        if known.contains(&e.id) {
            continue;
        }
        let cursor = &profile["read"][&e.id];
        if recent(cursor, days.min(retention(&profile)), now)
            && cursor["version"] == e.read_version.unwrap_or(e.version)
            && let Some(ids) = cursor["ids"].as_array()
        {
            e.sources
                .retain(|s| eligible(s) && ids.iter().any(|id| id == &s.id));
            if let Some(lead) = e.sources.first() {
                e.title.clone_from(&lead.title);
                e.summary.clear();
                e.links.clear();
                e.timeline.clear();
                results.push(e)
            }
        }
    }
    Ok(results)
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn pair(event: &Event, ids: &[String]) -> Option<(Event, Event)> {
    let (old, new): (Vec<_>, Vec<_>) = event
        .sources
        .iter()
        .filter(|s| eligible(s))
        .cloned()
        .partition(|s| ids.contains(&s.id));
    if old.is_empty() {
        return None;
    }
    let mut seen: std::collections::HashSet<_> = old.iter().map(|s| normalize(&s.title)).collect();
    let fresh: Vec<_> = new
        .into_iter()
        .filter(|s| seen.insert(normalize(&s.title)))
        .collect();
    if fresh.is_empty() {
        return None;
    }
    let make = |id: String, sources: Vec<Source>| Event {
        id,
        version: event.version,
        sources,
        ..Default::default()
    };
    Some((
        make(event.id.clone(), fresh),
        make("prior-coverage".into(), old),
    ))
}
#[derive(Deserialize)]
pub struct Changes {
    lang: String,
    version: i32,
    ids: Vec<String>,
    token: Option<String>,
}
pub async fn changes(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Path(id): Path<String>,
    Json(q): Json<Changes>,
) -> Result<Json<Value>> {
    crate::detached(compare_changes(app, owner, id, q)).await
}

async fn compare_changes(app: App, owner: String, id: String, q: Changes) -> Result<Json<Value>> {
    if !LANGUAGES.contains(&q.lang.as_str()) {
        return Err(Error("invalid"));
    }
    // Clients keep at most 32 reports per read story. A full list can be cut,
    // so the missing ones cannot be told apart from new reports.
    if q.ids.len() >= 32 {
        return Err(Error("invalid_evidence"));
    }
    let events = app.db.for_reader(&owner, &q.lang).await?;
    let event = events
        .iter()
        .find(|e| e.id == id && e.version == q.version)
        .ok_or(Error("stale"))?;
    let mut claims = vec![];
    if let Some((new, old)) = pair(event, &q.ids) {
        let context = [old];
        answers::preflight(&new, &context)?;
        let prompt = "Compare two sets of reporting on the same event. E1 is newly available coverage. E2 is earlier reporting. Give up to three concrete developments or sourced corrections supported by E1 and absent from E2. Cite E1 on every point. Cite both for changed figures. Attribute disagreements. Ignore repetition, tone and mere differences in outlets. If no material change is established return empty claims.";
        let key = answers::question_key(
            "changes-v1",
            &q.lang,
            prompt,
            &[new.clone(), context[0].clone()],
        )?;
        let route = app.connection.as_ref().ok_or(Error("token"))?;
        let token = app.payer(q.token.as_deref())?.token();
        claims = app
            .infer(
                &owner,
                &new,
                &key,
                Mode::Manual,
                token.is_some(),
                answers::ask(
                    &new,
                    &context,
                    &q.lang,
                    prompt,
                    &answers::Reading::default(),
                    (&route.0, &route.1, token.unwrap_or_default()),
                ),
            )
            .await?;
        claims.retain(|c| {
            c.sources
                .iter()
                .any(|id| new.sources.iter().any(|s| s.id == *id))
        });
        claims.truncate(3);
        app.check_revision(&owner, &q.lang, event, None).await?;
    }
    Ok(Json(
        json!({"claims":claims,"version":event.version,"budget":app.db.budget(&owner,None).await?}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn full_read_marker_is_not_reported_as_unchanged() {
        // Neither the database nor the model is reachable, so only a refusal
        // before any other work returns this reason.
        let app = App {
            db: Database::new("postgres://127.0.0.1:1/none".into(), String::new()),
            managed: None,
            connection: None,
        };
        let ask = |count| {
            changes(
                State(app.clone()),
                Extension(Reader("reader".into())),
                Path("story".into()),
                Json(Changes {
                    lang: "it".into(),
                    version: 1,
                    ids: (0..count).map(|i: i32| i.to_string()).collect(),
                    token: None,
                }),
            )
        };
        assert!(matches!(ask(32).await, Err(Error("invalid_evidence"))));
        assert!(matches!(ask(31).await, Err(Error("database"))));
    }

    #[test]
    fn restrict_comparisons_and_saved_evidence() {
        let old = Source {
            id: "a".into(),
            title: "Prior public statement".into(),
            ..Default::default()
        };
        let mut story = Event {
            id: "a".into(),
            version: 2,
            sources: vec![
                old.clone(),
                Source {
                    id: "b".into(),
                    title: "Prior public statement!".into(),
                    ..old.clone()
                },
                Source {
                    id: "c".into(),
                    title: "Unrelated".into(),
                    social: true,
                    ..old.clone()
                },
                Source {
                    id: "d".into(),
                    context_only: true,
                    ..old.clone()
                },
                Source {
                    id: "e".into(),
                    local_only: true,
                    ..old.clone()
                },
            ],
            ..Default::default()
        };
        let prior = ["a".to_string()];
        assert!(pair(&story, &prior).is_none());
        story.sources.push(Source {
            id: "f".into(),
            title: "Another statement".into(),
            ..old
        });
        let (new, previous) = pair(&story, &prior).unwrap();
        assert_eq!(new.sources.len(), 1);
        assert_eq!(new.sources[0].id, "f");
        assert_eq!(previous.sources.len(), 1);
        assert!(snapshot(&story, &json!({"at":0,"version":1,"ids":["a"]}), 0).is_none());
        let item = snapshot(
            &story,
            &json!({"at":1,"version":2,"ids":["a","c","d","e"]}),
            1,
        )
        .unwrap();
        let event = serde_json::from_value::<Event>(item["story"].clone()).unwrap();
        assert_eq!(event.sources.len(), 1);
        assert!(!recent(&item, 1, DAY + 2));
        let mut items = vec![item, json!({"at":DAY+2})];
        compact(&mut items, 1, DAY + 2, 120, 240 * 1024);
        assert_eq!(items.len(), 1);
        assert!(!active(&json!({"paused":true})));
        assert!(!active(&json!({"retention":0})));
    }
}
