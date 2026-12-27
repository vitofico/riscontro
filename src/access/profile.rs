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
            "SELECT revision,CASE WHEN revision=$2 THEN NULL ELSE profile END FROM accounts WHERE reader=$1 AND NOT disabled",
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
    let db = a.0.db.connect().await?;
    let row=db.query_opt("UPDATE accounts SET profile=$3, revision=revision+1 WHERE reader=$1 AND revision=$2 AND NOT disabled
        AND EXISTS(SELECT 1 FROM sessions WHERE id=$4 AND reader=$1 AND expires>now()) RETURNING revision",
        &[&user.id,&update.revision,&update.profile,&user.session]).await?.ok_or(Error("conflict"))?;
    Ok(Json(
        json!({"revision":row.get::<_,i64>(0),"profile":update.profile}),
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
