use super::*;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Update {
    revision: i64,
    profile: Value,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Preferences {
    retention: Option<i64>,
    #[serde(rename = "clearAt")]
    clear_at: Option<i64>,
    places: BTreeMap<String, Place>,
    language: Option<String>,
    pins: Vec<String>,
    saved: Vec<String>,
    following: Vec<String>,
    watch: Vec<String>,
    #[serde(rename = "watchRules")]
    watch_rules: BTreeMap<String, crate::watch::Rule>,
    rules: BTreeMap<String, FollowRule>,
    read: BTreeMap<String, Cursor>,
    #[serde(rename = "initialized")]
    _initialized: bool,
    #[serde(rename = "paused")]
    _paused: bool,
    #[serde(rename = "chronological")]
    _chronological: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FollowRule {
    until: Option<String>,
    #[serde(rename = "confirm")]
    _confirm: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    at: i64,
    version: i32,
    paragraph: usize,
    receipt: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    at: i64,
    version: i32,
    date: String,
    ids: Vec<String>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !matches!(id, "__proto__" | "constructor" | "prototype")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn validate(value: &Value) -> Result<()> {
    if !value.is_object() || value.to_string().len() > 96 * 1024 {
        return Err(Error("invalid"));
    }
    let p: Preferences = serde_json::from_value(value.clone()).map_err(|_| Error("invalid"))?;
    if p.language
        .is_some_and(|s| !crate::LANGUAGES.contains(&s.as_str()))
        || p.pins.len() > 4
        || p.pins
            .iter()
            .any(|s| !matches!(s.as_str(), "IT" | "ES" | "EU" | "WORLD"))
        || p.saved.iter().chain(&p.following).any(|s| !valid_id(s))
        || p.rules.len() > 500
        || p.rules.iter().any(|(id, rule)| {
            !valid_id(id)
                || !p.following.contains(id)
                || rule.until.as_ref().is_some_and(|date| {
                    date.len() != 10 || chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err()
                })
        })
        || p.watch_rules
            .iter()
            .any(|(phrase, rule)| !p.watch.contains(phrase) || !rule.valid())
        || p.watch.len() > 30
        || p.watch.iter().any(|phrase| {
            !(2..=64).contains(&phrase.chars().count())
                || phrase.trim() != phrase
                || !phrase.chars().any(char::is_alphanumeric)
                || phrase.chars().any(char::is_control)
        })
        || p.retention.is_some_and(|d| ![0, 1, 7, 30].contains(&d))
        || p.clear_at.is_some_and(|at| at < 0)
        || p.places.len() > 100
        || p.places.iter().any(|(id, v)| {
            !valid_id(id)
                || v.at < 0
                || v.version < 0
                || v.paragraph > 512
                || v.receipt
                    .as_ref()
                    .is_some_and(|r| uuid::Uuid::parse_str(r).is_err())
        })
        || p.read.len() > 500
        || p.read.iter().any(|(id, c)| {
            !valid_id(id)
                || c.version < 0
                || c.at < 0
                || c.ids.len() > 32
                || c.ids.iter().any(|s| !valid_id(s))
                || chrono::NaiveDate::parse_from_str(&c.date, "%Y-%m-%d").is_err()
        })
    {
        return Err(Error("invalid"));
    }
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct Since {
    since: Option<i64>,
}
pub(super) async fn read(
    axum::extract::Query(query): axum::extract::Query<Since>,
    State(a): State<Access>,
    Extension(user): Extension<User>,
) -> Result<Json<Value>> {
    let db = a.0.db.connect().await?;
    let row = db
        .query_opt(
            "SELECT revision,CASE WHEN revision=$2 THEN NULL ELSE profile - '_library' END FROM accounts WHERE reader=$1 AND NOT disabled",
            &[&user.id,&query.since],
        )
        .await?
        .ok_or(Error("session"))?;
    if query.since == Some(row.get::<_, i64>(0)) {
        return Ok(Json(json!({"revision":query.since,"unchanged":true})));
    }
    Ok(Json(
        json!({"revision":row.get::<_,i64>(0),"profile":row.get::<_,Option<Value>>(1)}),
    ))
}
pub(super) async fn save(
    State(a): State<Access>,
    Extension(user): Extension<User>,
    Json(update): Json<Update>,
) -> Result<Json<Value>> {
    validate(&update.profile)?;
    let mut client = a.0.db.connect().await?;
    let db = client.transaction().await?;
    let old=db.query_opt(
        "SELECT profile FROM accounts WHERE reader=$1 AND revision=$2 AND NOT disabled FOR UPDATE",
        &[&user.id,&update.revision],
    ).await?.ok_or(Error("conflict"))?.get::<_,Option<Value>>(0).unwrap_or_default();
    // An older client cannot silently turn retention back on.
    let mut next = update.profile;
    for key in ["retention", "clearAt"] {
        if next[key].is_null() && !old[key].is_null() {
            next[key] = old[key].clone();
        }
    }
    let mut stored = crate::library::with_snapshots(&a.0.db, &user.id, &old, &next).await?;
    let row=db.query_opt("UPDATE accounts SET profile=$3, revision=revision+1 WHERE reader=$1 AND revision=$2 AND NOT disabled
        AND EXISTS(SELECT 1 FROM sessions WHERE id=$4 AND reader=$1 AND expires>now()) RETURNING revision",
        &[&user.id,&update.revision,&stored,&user.session]).await?.ok_or(Error("conflict"))?;
    db.commit().await?;
    if let Some(fields) = stored.as_object_mut() {
        fields.remove("_library");
    }
    Ok(Json(
        json!({"revision":row.get::<_,i64>(0),"profile":stored}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_sync_preferences() {
        assert!(
            validate(
                &json!({"following":["a"], "rules":{"a":{"until":"2027-01-01","confirm":true}}})
            )
            .is_ok()
        );
        assert!(
            validate(&json!({"following":["a"], "rules":{"a":{"until":"2026-02-31"}}})).is_err()
        );
        assert!(validate(&json!({"following":["b"], "rules":{"a":{"confirm":true}}})).is_err());
        assert!(validate(&json!({"following":["a"], "rules":{"a":{"signal":3}}})).is_err());
        assert!(
            validate(&json!({"pins":["IT","ES"],"saved":["rent-vote"],"language":"es","watch":["Pedro Sánchez","Sénat"]})).is_ok()
        );
        for v in [
            json!({"_library":{"history":[]}}),
            json!({"places":{"a":{"version":1,"at":5,"paragraph":999}}}),
            json!({"retention":2}),
            json!({"watch":[" "]}),
            json!({"watch":["x".repeat(65)]}),
            json!({"watch":vec!["word";31]}),
            json!({"signals":{}}),
            json!({"token":"never"}),
            json!({"pins":["ZZ"]}),
            json!({"read":{"__proto__":{}}}),
        ] {
            assert!(validate(&v).is_err());
        }
    }
}
