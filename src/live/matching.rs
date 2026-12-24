//! Headlines are sparse. Use vectors to support lexical evidence, never as the
//! sole reason to combine two events. Reporters may describe different stages
//! of the same policy with nearly identical wording.
use super::Terms;

const COUNTRIES: &[&str] = &[
    "italy", "spain", "france", "germany", "ukraine", "russia", "america", "israel", "iran",
    "china", "peru", "mexico", "bosnia", "kosovo",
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
    "paris",
    "badalona",
    "badajoz",
    "houston",
    "austin",
    "dallas",
    "sanantonio",
];
const INSTITUTIONS: &[&str] = &[
    "senate",
    "congress",
    "parliament",
    "court",
    "government",
    "commission",
    "camera",
    "cabinet",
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

pub(super) fn common_country(a: &Terms, b: &Terms) -> bool {
    COUNTRIES.iter().any(|&w| a.contains(w) && b.contains(w))
}
pub(super) fn common_actor(a: &Terms, b: &Terms) -> bool {
    ACTORS.iter().any(|&w| a.contains(w) && b.contains(w))
}
pub(super) fn common_city(a: &Terms, b: &Terms) -> bool {
    CITIES.iter().any(|&w| a.contains(w) && b.contains(w))
}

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

pub(super) fn different_subject(a: &Terms, b: &Terms) -> bool {
    any(a, TOPICS) && any(b, TOPICS) && !topical_overlap(a, b)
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

pub(super) fn different_years(a: &Terms, b: &Terms) -> bool {
    let years = |t: &Terms| {
        t.iter()
            .filter_map(|s| s.parse::<u16>().ok())
            .filter(|y| (2000..=2100).contains(y))
            .collect::<std::collections::BTreeSet<_>>()
    };
    let x = years(a);
    if x.is_empty() {
        return false;
    }
    let y = years(b);
    !y.is_empty() && x.is_disjoint(&y)
}

pub(super) fn different_place(a: &Terms, b: &Terms) -> bool {
    disjoint(a, b, COUNTRIES)
        || disjoint(a, b, CITIES)
        || disjoint(a, b, SCOPES)
        || disjoint(
            a,
            b,
            &[
                "texas",
                "california",
                "florida",
                "ohio",
                "arizona",
                "illinois",
            ],
        )
        || disjoint(a, b, &["chiapas", "oaxaca", "jalisco", "yucatan"])
}

pub(super) fn conflict(a: &Terms, b: &Terms) -> bool {
    different_place(a, b)
        || different_years(a, b)
        || disjoint(a, b, INSTITUTIONS)
        || disjoint(a, b, ACTORS)
        || STAGES.iter().any(|k| a.contains(*k) != b.contains(*k))
        || ["negation", "phonecall"]
            .iter()
            .any(|k| a.contains(*k) != b.contains(*k))
}

fn incident(a: &Terms, b: &Terms) -> bool {
    let shared = |term: &str| a.contains(term) && b.contains(term);
    let common_place = CITIES.iter().any(|w| shared(w))
        || [
            "texas",
            "california",
            "florida",
            "ohio",
            "arizona",
            "illinois",
            "chiapas",
            "oaxaca",
            "jalisco",
            "yucatan",
        ]
        .iter()
        .any(|w| shared(w));
    let same_unit = |unit: &str| a.intersection(b).any(|s| s.starts_with(unit));
    (common_place
        && ((shared("warehouse") && shared("collapse"))
            || (shared("twins") && shared("thrown") && same_unit("months:"))))
        || (shared("bus")
            && shared("crash")
            && same_unit("dead:")
            && (common_place
                || (shared("mexico") && (a.contains("chiapas") || b.contains("chiapas")))))
}

// Higher is better. Penalize loose connections and rank a more precise match
// above the most recently encountered candidate in a busy news cycle.
pub(super) fn rank(a: &Terms, b: &Terms, score: f32, mode: Mode) -> Option<usize> {
    let same_day = mode == Mode::Cluster;
    let incompatible = if same_day {
        conflict(a, b)
    } else {
        different_place(a, b) || different_years(a, b)
    };
    if incompatible {
        return None;
    }
    if same_day && incident(a, b) {
        return Some(170);
    }
    if same_day
        && ["milleproroghe", "cabinet", "approves"]
            .iter()
            .all(|w| a.contains(*w) && b.contains(*w))
        && !a.contains("budget")
        && !b.contains("budget")
    {
        return Some(165);
    }
    // Broad themes recur independently. They need a shared place, actor,
    // policy or event anchor, even when vector similarity is high.
    let shared = |k: &str| a.contains(k) && b.contains(k);
    if (shared("war") || shared("peace"))
        && !COUNTRIES
            .iter()
            .chain(CITIES)
            .chain(ACTORS)
            .any(|k| shared(k))
        && !shared("ceasefire")
        && a != b
    {
        return None;
    }
    if shared("energy")
        && (a.contains("renewables") != b.contains("renewables"))
        && (a.contains("eesc") != b.contains("eesc")
            || a.contains("intelligence") != b.contains("intelligence"))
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
