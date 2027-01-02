//! Only swap the two sides of an action when the grammar explicitly names
//! the agent. Match the entire noun phrases, including short names and counts.
use super::*;

struct Action<'a> {
    agent: &'a str,
    verb: &'static str,
    object: &'a str,
    passive: bool,
}

fn noun(phrase: &str) -> &str {
    match phrase.split_once(' ') {
        Some((
            "the" | "il" | "la" | "lo" | "i" | "gli" | "le" | "el" | "los" | "las" | "les" | "der"
            | "die" | "das" | "den" | "dem",
            rest,
        )) => rest,
        _ => phrase,
    }
}

// These are whole constructions. A bare participle could also be an adjective.
fn action(sentence: &str) -> Option<Action<'_>> {
    let text = sentence.strip_suffix('.').unwrap_or(sentence);
    if text.len() > 360
        || !text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '’' | '\''))
    {
        return None;
    }
    let mut matched = None;
    for (verb, active, passive) in [
        (
            "approved",
            "approves|approved|has approved",
            "was approved by|has been approved by",
        ),
        (
            "rejected",
            "rejects|rejected|has rejected",
            "was rejected by|has been rejected by",
        ),
        (
            "signed",
            "signs|signed|has signed",
            "was signed by|has been signed by",
        ),
        (
            "approved",
            "approva|ha approvato",
            "è stato approvato|è stata approvata",
        ),
        (
            "rejected",
            "respinge|ha respinto",
            "è stato respinto|è stata respinta",
        ),
        (
            "signed",
            "firma|ha firmato",
            "è stato firmato|è stata firmata",
        ),
        (
            "approved",
            "aprueba|aprobó",
            "fue aprobado por|fue aprobada por",
        ),
        (
            "rejected",
            "rechaza|rechazó",
            "fue rechazado por|fue rechazada por",
        ),
        ("signed", "firma|firmó", "fue firmado por|fue firmada por"),
        (
            "approved",
            "approuve|a approuvé",
            "a été approuvé par|a été approuvée par",
        ),
        (
            "rejected",
            "rejette|a rejeté",
            "a été rejeté par|a été rejetée par",
        ),
        (
            "signed",
            "signe|a signé",
            "a été signé par|a été signée par",
        ),
        ("approved", "genehmigt|genehmigte", "wurde"),
        ("rejected", "lehnt|lehnte", "wurde"),
        ("signed", "unterzeichnet|unterzeichnete", "wurde"),
    ] {
        for pattern in passive.split('|') {
            let Some((object, rest)) = text.split_once(&format!(" {pattern} ")) else {
                continue;
            };
            let agent = if pattern.starts_with("è ") {
                let (by, agent) = rest.split_once(' ')?;
                if !matches!(
                    by,
                    "da" | "dal" | "dalla" | "dallo" | "dai" | "dagli" | "dalle"
                ) {
                    return None;
                }
                agent
            } else if pattern == "wurde" {
                let suffix = match verb {
                    "approved" => " genehmigt",
                    "rejected" => " abgelehnt",
                    _ => " unterzeichnet",
                };
                let Some(tail) = rest.strip_suffix(suffix) else {
                    continue;
                };
                tail.strip_prefix("vom ")
                    .or_else(|| tail.strip_prefix("von "))?
            } else {
                rest
            };
            return Some(Action {
                agent: noun(agent),
                verb,
                object: noun(object),
                passive: true,
            });
        }
        for pattern in active.split('|') {
            if let Some((agent, object)) = text.split_once(&format!(" {pattern} ")) {
                let object = if matches!(pattern, "lehnt" | "lehnte") {
                    object.strip_suffix(" ab")?
                } else {
                    object
                };
                matched = Some(Action {
                    agent: noun(agent),
                    verb,
                    object: noun(object),
                    passive: false,
                });
            }
        }
    }
    matched
}

pub(super) enum Relation {
    Support,
    Oppose,
    Mismatch,
}

// Do not infer an agent from a bag of shared words. The old ordered matcher
// could otherwise accept "A was rejected by B" for "A rejected B".
pub(super) fn relation(fact: &str, passage: &str) -> Option<Relation> {
    let p = passage.to_lowercase();
    let f = fact.to_lowercase();
    if ![&p, &f].iter().any(|t| {
        [" by ", " è stat", " por ", " par ", " wurde "]
            .iter()
            .any(|w| t.contains(w))
    }) {
        return None;
    }
    let a = action(&f)?;
    let b = action(&p)?;
    if a.passive == b.passive {
        return None;
    }
    if a.agent.is_empty()
        || a.object.is_empty()
        || a.agent != b.agent
        || a.object != b.object
        || has(
            &f,
            "if|unless|would|may|should|will|se|si|wenn|secondo|according to|según|selon|laut",
        )
        || negative(&f)
        || negative(&p)
    {
        return Some(Relation::Mismatch);
    }
    Some(match (a.verb, b.verb) {
        ("approved", "rejected") | ("rejected", "approved") => Relation::Oppose,
        (x, y) if x == y => Relation::Support,
        _ => Relation::Mismatch,
    })
}

// Equal digits can move to another category even in a sentence containing
// all the right keywords. This is a veto, never positive evidence.
pub(super) fn changed_count(fact: &str, passage: &str) -> bool {
    if !fact.bytes().any(|c| c.is_ascii_digit()) {
        return false;
    }
    numbers(fact).iter().any(|n| {
        context::count_role(fact, n)
            .zip(context::count_role(passage, n))
            .is_some_and(|(a, b)| a != b)
    })
}
