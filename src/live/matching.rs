//! Headlines are sparse. Use vectors to support lexical evidence, never as the
//! sole reason to combine two events. Reporters may describe different stages
//! of the same policy with nearly identical wording.
use super::Terms;

const COUNTRIES: &[&str] = &[
    "italy", "spain", "france", "germany", "ukraine", "russia", "america", "israel", "iran",
    "china",
];
const CITIES: &[&str] = &[
    "madrid",
    "barcelona",
    "valencia",
    "sevilla",
    "roma",
    "milano",
    "torino",
    "moscow",
    "kiev",
    "bruxelles",
];
const INSTITUTIONS: &[&str] = &[
    "senate",
    "congress",
    "parliament",
    "court",
    "government",
    "commission",
];
const ACTORS: &[&str] = &[
    "sanchez",
    "meloni",
    "feijoo",
    "mattarella",
    "schlein",
    "salvini",
    "tajani",
    "ayuso",
    "trump",
    "putin",
    "fdi",
    "psoe",
    "vox",
    "sumar",
    "podemos",
    "junts",
    "lega",
];
const STAGES: &[&str] = &["approves", "rejects", "proposes", "vote", "resigns"];
const SCOPES: &[&str] = &["regional", "municipal", "national"];
const TOPICS: &[&str] = &[
    "budget",
    "rent",
    "housing",
    "tax",
    "pensions",
    "migration",
    "migrants",
    "asylum",
    "election",
    "referendum",
    "school",
    "hospital",
    "health",
    "walkout",
    "labor",
    "employment",
    "inflation",
    "prices",
    "petrol",
    "energy",
    "renewables",
    "tariffs",
    "trade",
    "agriculture",
    "climate",
    "environment",
    "earthquake",
    "floods",
    "attack",
    "ceasefire",
    "sanctions",
    "defence",
    "military",
    "justice",
    "investigation",
    "noconfidence",
    "confidence",
    "coalition",
    "refugees",
    "peace",
    "war",
    "aid",
];

fn any(t: &Terms, keys: &[&str]) -> bool {
    keys.iter().any(|key| t.contains(*key))
}

// Requiring a shared member when both headlines give a location, institution,
// or scope keeps simultaneous votes in different countries apart.
fn disjoint(a: &Terms, b: &Terms, keys: &[&str]) -> bool {
    any(a, keys) && any(b, keys) && !keys.iter().any(|k| a.contains(*k) && b.contains(*k))
}

fn family(topic: &str) -> &str {
    match topic {
        "housing" => "rent",
        "asylum" | "refugees" | "migrants" => "migration",
        "peace" => "ceasefire",
        "renewables" => "energy",
        "military" => "defence",
        "hospital" => "health",
        other => other,
    }
}

fn topical_overlap(a: &Terms, b: &Terms) -> bool {
    TOPICS.iter().any(|x| {
        a.contains(*x)
            && TOPICS
                .iter()
                .any(|y| b.contains(*y) && family(x) == family(y))
    })
}

// Keep ordinary names and generic headline grammar out of the evidence for
// a shared subject. For a topic outside our dictionary, require at least two
// shared content words and an exact normalized headline. In particular,
// two names beside different verbs do not suffice, even with high cosine similarity.
fn content(word: &str) -> bool {
    !word.chars().all(|c| c.is_ascii_digit())
        && ![COUNTRIES, CITIES, INSTITUTIONS, ACTORS, STAGES, SCOPES]
            .iter()
            .any(|set| set.contains(&word))
        && !matches!(
            word,
            "europe"
                | "dead"
                | "year"
                | "cent"
                | "november"
                | "december"
                | "politics"
                | "plan"
                | "law"
                | "minister"
                | "president"
                | "meeting"
                | "forces"
                | "armed"
                | "reform"
                | "deal"
                | "motion"
                | "warns"
                | "announces"
                | "giorgia"
                | "pedro"
                | "donald"
                | "talks"
                | "leader"
                | "prime"
                | "premier"
                | "reviews"
                | "mayor"
        )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Cluster,
    Timeline,
}

// Higher is better. Penalize loose connections and rank a more precise match
// above the most recently encountered candidate in a busy news cycle.
pub(super) fn rank(a: &Terms, b: &Terms, score: f32, mode: Mode) -> Option<usize> {
    let same_day = mode == Mode::Cluster;
    if disjoint(a, b, COUNTRIES) || disjoint(a, b, CITIES) || disjoint(a, b, SCOPES) {
        return None;
    }
    if same_day
        && (disjoint(a, b, INSTITUTIONS)
            || disjoint(a, b, ACTORS)
            || STAGES.iter().any(|k| a.contains(*k) != b.contains(*k))
            || a.contains("negation") != b.contains("negation"))
    {
        return None;
    }
    let overlap = a.intersection(b).count();
    let shortest = a.len().min(b.len());
    let longest = a.len().max(b.len());
    if overlap < 2 {
        return None;
    }
    let shared_topic = topical_overlap(a, b);
    let common = a.intersection(b).filter(|k| content(k)).count();
    if !shared_topic && (any(a, TOPICS) || any(b, TOPICS) || common < 2 || a != b) {
        return None;
    }
    // A broad topic and action ("government approves budget") could easily
    // be unrelated. Keep a second specific anchor, such as a country or name.
    let anchor = a.intersection(b).any(|k| {
        let w = k.as_str();
        COUNTRIES.contains(&w)
            || CITIES.contains(&w)
            || ACTORS.contains(&w)
            || w == "europe"
            || (content(w) && !TOPICS.contains(&w))
    });
    if !anchor && common < 2 {
        return None;
    }
    let enough_words = overlap >= 3 && overlap * (if same_day { 2 } else { 3 }) >= shortest;
    let strong_vector = score >= if same_day { 0.87 } else { 0.82 };
    let short_followup = !same_day
        && shared_topic
        && common > 0
        && any(a, STAGES)
        && any(b, STAGES)
        && overlap * 2 >= longest;
    if !enough_words && !strong_vector && !short_followup {
        return None;
    }
    Some(overlap * 100 / longest + common * 5 + (score * 15.) as usize)
}
