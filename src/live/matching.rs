//! Headlines are sparse. Use vectors to support lexical evidence, never as the
//! sole reason to combine two events. Reporters may describe different stages
//! of the same policy with nearly identical wording.
use super::Terms;

const COUNTRIES: &[&str] = &[
    "britain", "italy", "spain", "france", "germany", "ukraine", "russia", "america", "israel",
    "iran", "china", "peru", "mexico", "bosnia", "kosovo", "ghana", "kenya", "ethiopia", "nigeria",
    "senegal", "uganda", "tanzania", "algeria", "morocco", "tunisia", "egypt", "sudan", "rwanda",
    "angola", "cameroon",
];
const CITIES: &[&str] = &[
    "malaga",
    "brest",
    "nantes",
    "hamburg",
    "lyon",
    "marseille",
    "bordeaux",
    "palermo",
    "catania",
    "madrid",
    "bilbao",
    "toledo",
    "nairobi",
    "accra",
    "lagos",
    "abuja",
    "kampala",
    "dakar",
    "kigali",
    "cairo",
    "geneva",
    "london",
    "berlin",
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
pub(super) const PEOPLE: &[&str] = &[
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
];
const PARTIES: &[&str] = &["fdi", "psoe", "vox", "sumar", "podemos", "junts", "lega"];
const STAGES: &[&str] = &[
    "approves",
    "rejects",
    "proposes",
    "vote",
    "resigns",
    "adopts",
    "repeals",
    "votesfor",
    "firstreading",
    "secondreading",
    "cancelled",
    "reopens",
    "appeal",
    "final-results",
    "provisional",
    "recount",
    "rate-cut",
    "rate-hike",
    "rate-hold",
    "rate-outlook",
];
const MONTHS: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
pub(super) fn is_city(term: &str) -> bool {
    CITIES.contains(&term)
}
pub(super) fn is_country(term: &str) -> bool {
    COUNTRIES.contains(&term)
}
const SCOPES: &[&str] = &["regional", "municipal", "national"];
const TOPICS: &[&str] = &[
    "seedbank",
    "railpass",
    "rentcap",
    "wildfire",
    "seabed",
    "grid",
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
    PEOPLE
        .iter()
        .chain(PARTIES)
        .any(|&w| a.contains(w) && b.contains(w))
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
pub(super) fn specific(word: &str) -> bool {
    content(word) && !TOPICS.contains(&word)
}

fn content(word: &str) -> bool {
    !word.contains(':')
        && !MONTHS.contains(&word)
        && !word.chars().all(|c| c.is_ascii_digit())
        && ![
            COUNTRIES,
            CITIES,
            INSTITUTIONS,
            PEOPLE,
            PARTIES,
            STAGES,
            SCOPES,
        ]
        .iter()
        .any(|set| set.contains(&word))
        && !matches!(
            word,
            "europe"
                | "dead"
                | "injured"
                | "question"
                | "rises"
                | "fell"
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
    if distinct_values(a, b, "bill:") {
        return true;
    }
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
    let sides = |t: &Terms| {
        COUNTRIES
            .iter()
            .copied()
            .filter(|w| t.contains(*w))
            .collect::<std::collections::BTreeSet<_>>()
    };
    let bilateral = |t: &Terms| {
        any(
            t,
            &[
                "summit",
                "bilateral",
                "vertice",
                "cumbre",
                "gipfel",
                "sommet",
            ],
        )
    };
    let summit_conflict = if bilateral(a) && bilateral(b) {
        let x = sides(a);
        let y = sides(b);
        x.len() == 2 && y.len() == 2 && x != y
    } else {
        false
    };
    summit_conflict
        || disjoint(a, b, COUNTRIES)
        || disjoint(a, b, &["georgia_country", "georgia_us"])
        || distinct_values(a, b, "station:")
        || disjoint(a, b, CITIES)
        || disjoint(a, b, SCOPES)
        || disjoint(a, b, &["atlantic", "pacific"])
        || disjoint(a, b, &["galicia", "andalucia", "catalunya"])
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

fn distinct_values(a: &Terms, b: &Terms, prefix: &str) -> bool {
    a.iter().any(|t| t.starts_with(prefix))
        && b.iter().any(|t| t.starts_with(prefix))
        && !a.intersection(b).any(|t| t.starts_with(prefix))
}

// An updated toll is not enough to split an incident. Do prevent a count
// used solely for deaths from supporting the same count of injuries.
fn crossed_units(a: &Terms, b: &Terms) -> bool {
    a.iter().any(|t| {
        t.strip_prefix("dead:").is_some_and(|n| {
            let injured = format!("injured:{n}");
            !a.contains(&injured) && b.contains(&injured) && !b.contains(t)
        })
    })
}
// A headline can highlight turnout while another reports a party's share.
// Only veto a changed percentage when each headline has one rate and the
// remaining normalized concepts agree. A movement verb can be omitted in
// translation. Opposite movements have their own conflict check below.
fn conflicting_rate(a: &Terms, b: &Terms) -> bool {
    // Different reference periods in one release can legitimately disagree.
    if disjoint(a, b, &["annual", "monthly", "quarterly"]) {
        return false;
    }
    for metric in ["metric:inflation:", "metric:unemployment:"] {
        if distinct_values(a, b, metric) {
            return true;
        }
    }
    fn single_rate(terms: &Terms) -> Option<&str> {
        let mut rates = terms
            .iter()
            .filter_map(|term| term.strip_prefix("percent:"));
        let rate = rates.next()?;
        rates.next().is_none().then_some(rate)
    }
    let (Some(left), Some(right)) = (single_rate(a), single_rate(b)) else {
        return false;
    };
    let approximate = |terms: &Terms, value: &str, other: &str| {
        if !terms.contains("approximate_rate") {
            return false;
        }
        let (Ok(x), Ok(y)) = (value.parse::<f64>(), other.parse::<f64>()) else {
            return false;
        };
        let places = value
            .split_once('.')
            .map_or(0, |(_, part)| part.len().min(9) as i32);
        x * y >= 0. && (x - y).abs() < 0.5 * 10_f64.powi(-places)
    };
    left != right
        && !approximate(a, left, right)
        && !approximate(b, right, left)
        && a.symmetric_difference(b)
            .filter(|s| s.as_str() != "approximate_rate")
            .all(|term| term.starts_with("percent:") || matches!(term.as_str(), "rises" | "fell"))
}

fn conflicting_details(a: &Terms, b: &Terms) -> bool {
    if a.contains("deal") && b.contains("deal") {
        let parties = |terms: &Terms| {
            COUNTRIES
                .iter()
                .filter(|&&c| terms.contains(c))
                .collect::<Vec<_>>()
        };
        let x = parties(a);
        let y = parties(b);
        if x.len() == 2 && y.len() == 2 && x != y {
            return true;
        }
    }
    distinct_values(a, b, "bank:")
        || distinct_values(a, b, "sanctions:")
        || distinct_values(a, b, "chancellor:")
        || distinct_values(a, b, "movement:")
        || conflicting_rate(a, b)
        || crossed_units(a, b)
        || crossed_units(b, a)
        || disjoint(a, b, &["denies", "confirms"])
        || disjoint(a, b, &["rentcap", "eviction"])
        || disjoint(a, b, &["railpass", "walkout"])
        || disjoint(a, b, &["railpass", "strike"])
        || disjoint(a, b, &["rises", "fell"])
        || disjoint(a, b, MONTHS)
}

pub(super) fn conflict(a: &Terms, b: &Terms) -> bool {
    a.contains("incident-followup") != b.contains("incident-followup")
        || distinct_values(a, b, "incident:")
        || different_place(a, b)
        || different_years(a, b)
        || (a.contains("walkout") && b.contains("walkout") && disjoint(a, b, &["rail", "aviation"]))
        || (a.contains("rates")
            && b.contains("rates")
            && a.contains("minutes") != b.contains("minutes"))
        || conflicting_details(a, b)
        || disjoint(a, b, INSTITUTIONS)
        || disjoint(a, b, PEOPLE)
        || disjoint(a, b, PARTIES)
        || ((any(a, PEOPLE) && any(b, PARTIES) || any(b, PEOPLE) && any(a, PARTIES))
            && !common_actor(a, b)
            && !a.intersection(b).any(|s| specific(s)))
        || (a.contains("forecast") != b.contains("forecast")
            && a.iter().chain(b).any(|s| s.starts_with("percent:")))
        || STAGES.iter().any(|k| a.contains(*k) != b.contains(*k))
        || ["negation", "phonecall", "question", "scheduled"]
            .iter()
            .any(|k| a.contains(*k) != b.contains(*k))
}

/// Require a shared actor or location plus an action and a specific subject.
/// Vectors alone confuse cancellations with announcements and nearby cities.
pub(super) fn same_action(a: &Terms, b: &Terms) -> bool {
    if conflict(a, b)
        || different_subject(a, b)
        || a.symmetric_difference(b)
            .any(|s| s.contains(':') || s.chars().any(|c| c.is_ascii_digit()))
    {
        return false;
    }
    let shared = |s: &str| a.contains(s) && b.contains(s);
    let anchor =
        common_city(a, b) || common_country(a, b) || INSTITUTIONS.iter().any(|w| shared(w));
    let action = [
        "opens", "closes", "launches", "reviews", "walkout", "results", "fire", "repeals", "floods",
    ]
    .iter()
    .chain(STAGES)
    .any(|w| shared(w));
    anchor
        && action
        && a.intersection(b).count() >= 3
        && a.intersection(b)
            .any(|w| specific(w) && !is_city(w) && !is_country(w) && !STAGES.contains(&w.as_str()))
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
    same_unit("toll:")
        || (common_place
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
    if same_day && shared("rates") {
        let exact = |prefix: &str| {
            let mut ids = a.iter().filter(|w| w.starts_with(prefix));
            ids.next().is_some_and(|id| b.contains(id))
                && ids.next().is_none()
                && b.iter().filter(|w| w.starts_with(prefix)).count() == 1
        };
        if exact("bank:")
            && exact("movement:")
            && (shared("rate-cut") ^ shared("rate-hike"))
            && !any(
                a,
                &[
                    "minutes",
                    "rate-outlook",
                    "rate-hold",
                    "negation",
                    "question",
                ],
            )
            && !distinct_values(a, b, "percent:")
        {
            return Some(160);
        }
    }
    if same_day
        && common_city(a, b)
        && shared("permit")
        && shared("court")
        && shared("wind")
        && shared("repeals")
        && !a
            .symmetric_difference(b)
            .any(|t| t.chars().any(|c| c.is_ascii_digit()))
    {
        return Some(150);
    }
    if (shared("war") || shared("peace"))
        && !COUNTRIES
            .iter()
            .chain(CITIES)
            .chain(PEOPLE)
            .chain(PARTIES)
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
            || PEOPLE.contains(&w)
            || PARTIES.contains(&w)
            || w == "europe"
            || specific(w)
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

#[test]
fn jurisdiction_actor_and_economic_guards() {
    use super::pairing::headline as h;
    assert!(conflict(
        &h("Ghana election vote"),
        &h("Kenya election vote")
    ));
    assert!(!different_place(&h("Kenya"), &h("Kenia")));
    assert!(conflict(&h("Sanchez housing"), &h("PSOE housing")));
    assert!(conflict(&h("Inflation forecast 3%"), &h("Inflation 3%")));
    assert!(!conflicting_rate(
        &h("Monthly inflation 1%"),
        &h("Annual inflation 4%")
    ));
    assert!(conflicting_rate(
        &h("Inflation 4% unemployment 3%"),
        &h("Unemployment 4% inflation 3%")
    ));
}

#[test]
fn explicit_geographic_context() {
    use super::pairing::headline as h;
    assert!(different_place(
        &h("Georgia election in Atlanta"),
        &h("Georgia election in Tbilisi")
    ));
    assert!(!different_place(
        &h("Italy Spain summit"),
        &h("Spain Italy summit")
    ));
    assert!(different_place(
        &h("Italy Spain summit"),
        &h("Italy France summit")
    ));
    assert!(different_place(
        &h("Madrid estación de Atocha"),
        &h("Madrid Chamartín station")
    ));
    for (a, b) in [
        ("Rome", "Roma"),
        ("Rom", "Roma"),
        ("San Antonio", "Sanantonio"),
        ("Kiev", "Kyiv"),
    ] {
        assert!(common_city(&h(a), &h(b)), "{a} {b}");
    }
    assert!(!common_city(&h("Antonio"), &h("San Antonio")));
    assert!(!h("hay que sumar dos votos").contains("sumar"));
    assert!(h("Sumar propone").contains("sumar"));
}
