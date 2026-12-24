//! Retrieval uses the current reader's filtered edition only. Rank locally,
//! then spend at most one chat request on grounded answers.
use crate::{App, Error, Event, Reader, Request, Result, answers, live, store};
use axum::{Extension, Json, extract::State};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashSet};

fn terms(input: &str) -> BTreeSet<String> {
    let mut terms = live::terms(input);
    terms.retain(|t| {
        !matches!(
            t.as_str(),
            "which"
                | "when"
                | "where"
                | "does"
                | "could"
                | "would"
                | "been"
                | "happened"
                | "changed"
                | "news"
                | "reports"
                | "compare"
                | "between"
                | "cosa"
                | "quale"
                | "quali"
                | "quanto"
                | "quando"
                | "perche"
                | "successo"
                | "notizie"
                | "cambiato"
                | "confronta"
                | "cual"
                | "cuales"
                | "cuando"
                | "donde"
                | "porque"
                | "noticias"
                | "pasado"
                | "cambiado"
                | "compara"
        )
    });
    terms
}

fn retrieve(mut events: Vec<Event>, question: &str, ids: Option<&[String]>) -> Result<Vec<Event>> {
    if let Some(ids) = ids {
        if ids.is_empty() || ids.len() > 8 || ids.iter().collect::<HashSet<_>>().len() != ids.len()
        {
            return Err(Error("invalid"));
        }
        let mut selected = Vec::new();
        for id in ids {
            let pos = events
                .iter()
                .position(|event| event.id == *id)
                .ok_or(Error("stale"))?;
            selected.push(events.swap_remove(pos));
        }
        return Ok(selected);
    }
    let query = terms(question);
    if query.is_empty() {
        return Ok(vec![]);
    }
    let mut matches = Vec::new();
    let regional_only = query
        .iter()
        .all(|t| matches!(t.as_str(), "spain" | "italy" | "europe" | "world"));
    for event in events {
        let mut headline = terms(&event.title);
        let mut body = terms(&event.summary);
        for source in &event.sources {
            if source.social {
                continue;
            }
            headline.extend(terms(&source.title));
            body.extend(terms(&source.text));
        }
        body.extend(terms(&event.topic));
        for tag in event.tags.iter().chain(&event.tag_keys) {
            body.extend(terms(tag));
        }
        let region = match event.country.as_str() {
            "ES" => "spain",
            "IT" => "italy",
            "EU" => "europe",
            _ => "world",
        };
        let country_match = query.contains(region);
        let hits = query
            .iter()
            .filter(|t| headline.contains(*t) || body.contains(*t))
            .count();
        let subject_match = query.iter().any(|t| {
            !matches!(t.as_str(), "spain" | "italy" | "europe" | "world")
                && (headline.contains(t) || body.contains(t))
        });
        if !subject_match && !(regional_only && (country_match || hits > 0)) {
            continue;
        }
        let score =
            hits * 4 + headline.intersection(&query).count() * 2 + usize::from(country_match);
        matches.push((score, event));
    }
    matches.sort_by(|(a, left), (b, right)| {
        b.cmp(a)
            .then_with(|| right.date.cmp(&left.date))
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut selected = Vec::new();
    // Reserve room for both countries when the question explicitly compares them.
    for (name, code) in [("italy", "IT"), ("spain", "ES"), ("europe", "EU")] {
        if query.contains(name)
            && let Some(i) = matches.iter().position(|(_, event)| event.country == code)
        {
            selected.push(matches.remove(i).1);
        }
    }
    selected.extend(matches.into_iter().map(|(_, e)| e).take(8 - selected.len()));
    Ok(selected)
}

pub(crate) async fn ask(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Json(req): Json<Request>,
) -> Result<Json<Value>> {
    let question = req
        .question
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty() && q.chars().count() <= 1000)
        .ok_or(Error("invalid"))?;
    let events = app.db.for_reader(&owner, &req.lang).await?;
    let mut selected = retrieve(events, question, req.ids.as_deref())?;
    for event in &mut selected {
        event.claims.clear();
        event.timeline.clear();
        event.sources.retain(|s| !s.social);
    }
    selected.retain(|e| !e.sources.is_empty());
    let Some((lead, others)) = selected.split_first() else {
        return Ok(Json(
            json!({"claims":[],"events":[],"budget":app.db.budget(&owner,None).await?}),
        ));
    };
    let token = app
        .managed
        .as_ref()
        .map(|s| s.as_str())
        .or(req.token.as_deref())
        .filter(|t| !t.trim().is_empty());
    let route = app.connection.as_ref().ok_or(Error("token"))?;
    let key = serde_json::to_string(&("survey-v1", &req.lang, question, &selected))
        .map_err(|_| Error("invalid"))?;
    let claims = match app
        .db
        .reserve(&owner, lead, &key, false, token.is_some())
        .await?
    {
        store::Reservation::Cached(claims) => claims,
        store::Reservation::New(attempt) => {
            let result = answers::generate(
                lead,
                others,
                &req.lang,
                Some(question),
                true,
                (&route.0, &route.1, token.ok_or(Error("token"))?),
            )
            .await;
            app.db.finish(attempt, result.as_ref().ok()).await?;
            result.map_err(|e| {
                if e == "model_unauthorized" {
                    Error("token")
                } else {
                    Error("model")
                }
            })?
        }
    };
    Ok(Json(
        json!({"claims":claims,"events":selected,"budget":app.db.budget(&owner,None).await?}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multilingual_retrieval_and_explicit_scope() {
        let events = crate::ingest::events("en");
        for question in ["alquileres", "affitti", "rent"] {
            let result = retrieve(events.clone(), question, None).unwrap();
            assert!(result.iter().any(|e| e.id == "rent-vote"));
        }
        assert!(retrieve(events.clone(), "zzyyxx", None).unwrap().is_empty());
        assert!(retrieve(events.clone(), "?", Some(&["missing".into()])).is_err());
        let id = events[0].id.clone();
        assert!(retrieve(events.clone(), "?", Some(&[id.clone(), id.clone()])).is_err());
        assert_eq!(retrieve(events, "?", Some(&[id])).unwrap().len(), 1);
    }
}
