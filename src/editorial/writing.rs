//! Presentation for the daily selection. Keep the report and its identity
//! intact. Unknown constructions retain the publisher's wording.
use crate::{
    types::Event,
    verification::{self, Check},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub(crate) struct Reading {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub headline: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub previous: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub section: String,
}

fn name(text: &str) -> bool {
    !text.is_empty()
        && text.split_whitespace().count() <= 3
        && text.split_whitespace().all(|w| {
            w.starts_with(char::is_uppercase) && w.chars().all(|c| c.is_alphabetic() || c == '-')
        })
}

pub(super) fn write(title: &str, lang: &str) -> Reading {
    let mut result = Reading::default();
    if title.contains(['?', '…', '“', '”', '«', '»', '"']) || title.ends_with("...") {
        return result;
    }
    let prefixes: &[&str] = match lang {
        "it" => &["In diretta: ", "Ultim’ora: ", "Aggiornamenti: "],
        "fr" => &["EN DIRECT | ", "En direct : "],
        "de" => &["Liveblog: ", "Eilmeldung: "],
        "es" => &["En directo | ", "Última hora: "],
        "en" => &["Updates: ", "Breaking news: ", "Live updates: ", "LIVE: "],
        _ => &[],
    };
    let clean = prefixes
        .iter()
        .find_map(|p| title.strip_prefix(p))
        .filter(|s| s.split_whitespace().count() >= 4)
        .unwrap_or(title);
    let mut line = clean.to_owned();
    if lang == "en" {
        if let Some((actor, rest)) = clean.split_once(" signs ")
            && name(actor)
        {
            for (noun, article) in [
                ("order ", "an"),
                ("agreement ", "an"),
                ("bill ", "a"),
                ("law ", "a"),
                ("deal ", "a"),
            ] {
                if rest.starts_with(noun) {
                    line = format!("{actor} signs {article} {rest}");
                    for preposition in ["in", "from", "through", "to"] {
                        let ending = format!(" {preposition} US");
                        if let Some(prefix) = line.strip_suffix(&ending) {
                            line = format!("{prefix} {preposition} the US");
                        }
                        for next in ["for", "until", "after", "before"] {
                            line = line.replace(
                                &format!("{ending} {next} "),
                                &format!(" {preposition} the US {next} "),
                            );
                        }
                    }
                }
            }
        } else if let Some((subject, verb)) = clean.split_once(" set to ")
            && name(subject)
            && subject.split_whitespace().count() == 2
            && ["Storm ", "Hurricane ", "Cyclone ", "Typhoon "]
                .iter()
                .any(|p| subject.starts_with(p))
        {
            line = format!("{subject} is expected to {verb}");
        } else if let Some((what, toll)) = clean.split_once(" kills ")
            && let Some((hazard, place)) = what.split_once(" in ")
            && matches!(hazard, "Avalanche" | "Earthquake" | "Landslide" | "Flood")
            && name(place)
            && let Some(count) = toll.strip_suffix(" people")
            && count
                .strip_prefix("at least ")
                .unwrap_or(count)
                .parse::<u32>()
                .is_ok()
        {
            line = format!("{hazard} kills {count} people in {place}");
        } else if let Some((first, rest)) = clean.split_once(", ")
            && let Some((second, actions)) = rest.split_once(' ')
            && name(first)
            && name(second)
            && first != second
            && let Some((allegation, action)) = actions.split_once(", ")
            && allegation.starts_with("accuse each other of ")
            && !allegation.contains([',', ';', ':'])
            && !allegation.contains(char::is_numeric)
            && (action.starts_with("swap ") || action.starts_with("exchange "))
            && let Some((_, objects)) = action.split_once(' ')
            && objects
                .strip_suffix(" prisoners")
                .is_some_and(|s| s.parse::<u32>().is_ok())
        {
            line = format!("{first} and {second} exchange {objects}");
            result.detail = format!("{first} and {second} {allegation}.");
        }
    } else if lang == "es"
        && let Some((actor, action)) = clean.split_once(" efectúan un canje de ")
        && actor.contains(" y ")
        && action.starts_with(char::is_numeric)
    {
        line = format!("{actor} intercambian {action}");
    } else if lang == "es"
        && let Some((actor, action)) = clean.split_once(" firma la ley que prohíbe ")
        && name(actor)
        && action.starts_with("la venta de ")
    {
        line = format!(
            "{actor} firma una ley que prohíbe vender {}",
            &action["la venta de ".len()..]
        );
    } else if lang == "fr"
        && let Some((subject, action)) = clean.split_once(" : ")
        && let Some((hazard, place)) = subject.split_once(" dans ")
        && matches!(hazard, "Avalanche" | "Inondation" | "Séisme")
        && let Some((number, attribution)) = action.split_once(" personnes sont mortes")
        && number
            .strip_prefix("au moins ")
            .is_some_and(|s| s.parse::<u32>().is_ok())
        && (attribution.is_empty() || attribution.starts_with(", selon "))
    {
        let noun = if hazard == "Séisme" {
            "un séisme"
        } else if hazard == "Inondation" {
            "une inondation"
        } else {
            "une avalanche"
        };

        let place = format!("Dans {place}");
        line = format!("{place}, {number} personnes sont mortes dans {noun}{attribution}");
    } else if lang == "it"
        && let Some((subject, delay)) = clean.split_once(": ritardi ")
        && let Some(route) = subject.strip_prefix("Disagi sui treni ")
        && delay.ends_with(" minuti")
    {
        line = format!("Ritardi {delay} sui treni {route}");
    } else if lang == "de"
        && let Some((intro, body)) = clean.split_once(": ")
        && let Some(place) = intro.strip_prefix("Krieg in der ")
        && name(place)
        && body.split_whitespace().any(|w| w == place)
    {
        line = body.into();
    }
    if line != title {
        result.headline = line;
    }
    result
}

pub(super) fn compose(event: &Event, events: &[Event], lang: &str) -> Option<(Reading, Check)> {
    let mut check = event.insight.as_ref()?.check.clone();
    let mut reading = Reading::default();
    if event.sources.iter().any(|s| {
        s.title == event.title
            && s.lang == lang
            && super::usable(s)
            && !s.clipped_title
            && crate::research::searchable(s)
    }) && !event.sources.iter().any(verification::is_correction)
        && !matches!(check.status.as_str(), "correction" | "conflict")
    {
        reading = write(&event.title, lang);
    }
    check.excerpt = verification::preview(event, events, lang);
    let fact = if reading.detail.is_empty() {
        &event.title
    } else {
        &reading.headline
    };
    if let Some(verified) = verification::additional(event, events, fact, lang, &check) {
        check = verified;
    } else if !reading.detail.is_empty() {
        reading = Reading::default();
    }
    // Send only a pointer. Clients compare their own completed revision
    // against the still-visible earlier report. A map edge alone is never
    // a predecessor, even when two publishers give different figures.
    let time = super::published(event);
    let prior = events
        .iter()
        .filter(|e| e.id != event.id && e.title != event.title)
        .filter(|e| {
            let earlier_step = matches!((&e.episode,&event.episode),(Some(a),Some(b))
                if a.key==b.key && a.step!=b.step && a.rank>0 && b.rank>0);
            let linked = event.timeline.contains(&e.id)
                && event
                    .links
                    .iter()
                    .any(|l| l.id == e.id && l.kind == "background");
            let report = !reading.detail.is_empty()
                && check
                    .excerpt
                    .as_ref()
                    .is_some_and(|x| e.sources.iter().any(|s| s.id == x.source));
            earlier_step || linked || report
        })
        .filter(|e| {
            super::readable(e, lang)
                && e.sources
                    .iter()
                    .any(|s| super::usable(s) && crate::research::searchable(s))
        })
        .map(|e| (super::published(e), &e.id))
        .filter(|(at, _)| *at > 0 && *at < time)
        .max();
    if let Some((_, id)) = prior {
        reading.previous = id.clone();
    }
    Some((reading, check))
}
