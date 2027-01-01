//! A finite index over the reader's visible events. Grouping changes navigation
//! only. Never pool evidence, rewrite claims or change reading identities here.
use crate::{
    editor, live,
    types::{Event, Reporting, Source},
};
use chrono::{DateTime, NaiveDate, Timelike, Utc};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

mod labels;
mod writing;
pub(crate) use writing::Reading;
mod replay;
pub(crate) use replay::replay;
#[cfg(test)]
mod tests;

const LIMIT: usize = 5;

#[derive(Default, Debug, Serialize)]
pub(crate) struct Edition {
    day: Option<NaiveDate>,
    candidates: usize,
    items: Vec<Item>,
    connections: Vec<Connection>,
}

#[derive(Debug, Serialize)]
struct Item {
    lead: String,
    members: Vec<String>,
    origins: usize,
    impact: &'static str,
    topics: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    related: Option<Connection>,
}

#[derive(Debug, Serialize)]
struct Connection {
    from: String,
    to: String,
    topic: String,
}

fn usable(s: &Source) -> bool {
    !s.social && !s.context_only && !s.retrospective && !s.title.trim().is_empty()
}

fn published(e: &Event) -> i64 {
    // A syndicated copy must not reset the clock.
    e.sources
        .iter()
        .filter(|s| usable(s))
        .filter_map(|s| DateTime::parse_from_rfc3339(&s.published_at).ok())
        .map(|t| t.timestamp())
        .min()
        .unwrap_or_default()
}

// Narrow concepts for topic lines. Broad desks like News, World or Politics
// cannot connect two stories. A shared concept never suffices for grouping.
const THEMES: &[(&str, &str)] = &[
    ("Elections", "election referendum ballot elections"),
    ("Public finances", "budget tax pensions deficit"),
    ("Housing", "rent housing eviction rentcap"),
    ("Healthcare", "hospital health vaccine outbreak"),
    ("Labour", "walkout unemployment employment labor"),
    ("Education", "school university teachers education"),
    ("Energy", "energy grid renewables electricity petrol"),
    (
        "Trade",
        "tariffs tariff imports exports trade import export duties",
    ),
    ("Monetary policy", "inflation bank:ecb bank:fed leitzinsen"),
    (
        "Extreme weather",
        "storm hurricane wildfire floods heatwave tornado typhoon",
    ),
    ("Rail travel", "rail railway trains railpass"),
    ("Aviation", "aviation airport airline"),
    ("Migration", "migration asylum migrants refugees"),
    ("Ceasefires", "ceasefire truce"),
    ("Diplomacy", "negotiations mediation"),
    (
        "Military action",
        "airstrike missile invasion bombardment drones",
    ),
    ("Cybersecurity", "ransomware cybersecurity cyberattack"),
    ("Environment", "climate emissions pollution"),
    (
        "Natural hazards",
        "avalanche earthquake landslide tsunami eruption",
    ),
    ("Road safety", "busungluck pileup"),
    ("Humanitarian aid", "humanitarian famine starvation relief"),
    ("Sanctions", "sanctions embargo"),
    ("Prisoner exchanges", "gefangenenaustausch"),
    ("Financial transfers", "remittances gelduberweisungen"),
];

type Terms = BTreeSet<String>;
fn concepts(e: &Event) -> Terms {
    // Match original headlines. A translation/cache hit cannot invent a link.
    let title = e
        .sources
        .iter()
        .find(|s| usable(s))
        .map_or(&e.title, |s| &s.title);
    live::headline_terms(title)
        .into_iter()
        .filter_map(|t| {
            let word = match t.as_str() {
                "tempete" | "tempesta" | "borrasca" | "sturm" | "huracan" | "hurricane" => "storm",
                "accidente" | "unfall" | "incidente" | "accident" | "crashes" => "crash",
                "aereo" | "avion" | "flugzeug" | "aircraft" => "plane",
                "cars" | "auto" | "autos" | "voitures" | "coches" | "vehicles" => "vehicle",
                "ban" | "bans" | "banning" | "vietato" | "vieta" | "interdiction" | "verbot" => {
                    "prohibition"
                }
                "morre" | "morto" | "muere" | "sterben" | "dies" | "death" => "dead",
                "importazioni" | "importacion" | "importation" | "importe" => "imports",
                "commercio" | "comercio" | "handel" | "commerce" => "trade",
                "zolle" | "droitsdedouane" | "tariff" => "tariffs",
                "negoziati" | "negociaciones" | "verhandlungen" => "negotiations",
                "attentato" | "attentat" | "atentado" => "attack",
                "valanga" | "alud" | "avalancha" | "lawine" => "avalanche",
                "frana" | "deslizamiento" | "erdrutsch" => "landslide",
                "slain" | "killing" | "deceduti" | "todesopfer" | "fallecidos" => "dead",
                "prigionieri" | "prisioneros" | "gefangene" | "prisonniers" | "prisoner" => {
                    "prisoners"
                }
                "scambio" | "canje" | "echange" | "austausch" | "swap" => "exchange",
                "trasferimenti" | "transferencias" | "transferts" => "transfers",
                "denaro" | "dinero" | "argent" => "money",
                "banque" | "banco" => "bank",
                "restrictions" | "banned" | "interdit" | "prohibits" | "prohibe" | "divieto"
                | "prohibicion" | "verbietet" => "prohibition",
                "tregua" | "waffenruhe" | "waffenstillstand" | "treve" => "truce",
                "interdisant" | "interdire" | "prohibir" | "vietare" | "verboten" => "prohibition",
                "venta" | "ventas" | "vendita" | "vendite" | "vente" | "ventes" | "verkauf" => {
                    "sales"
                }
                "exportation" | "exportaciones" | "esportazioni" | "ausfuhren" => "exports",
                "coche" | "car" | "automobili" | "automobile" => "vehicle",
                "aide" | "ayuda" | "aiuto" => "aid",
                "allerta" | "alerta" | "alerte" | "warnung" | "alert" => "warning",
                "the" | "and" | "with" | "for" | "from" | "that" | "after" | "this" | "their"
                | "over" | "what" | "news" | "live" | "updates" | "latest" | "today" | "year"
                | "new" | "video" | "says" | "will" | "dei" | "della" | "delle" | "che" | "con"
                | "del" | "los" | "las" | "una" | "para" | "por" | "que" | "les" | "des"
                | "une" | "dans" | "pour" | "und" | "der" | "die" | "das" | "den" | "mit"
                | "von" => return None,
                _ => &t,
            };
            (word.len() >= 3 || word.parse::<u32>().is_ok()).then(|| word.to_owned())
        })
        .collect()
}

fn topics(e: &Event, words: &Terms) -> Terms {
    let mut keys: Terms = THEMES
        .iter()
        .filter(|(_, terms)| terms.split_whitespace().any(|w| words.contains(w)))
        .map(|(key, _)| key.to_string())
        .collect();
    for label in std::iter::once(&e.topic_key).chain(&e.tag_keys) {
        if THEMES.iter().any(|(key, _)| key == label) {
            keys.insert(label.clone());
        }
    }
    let both = |a: &str, b: &str| has(words, a) && has(words, b);
    // An avalanche of orders or a political earthquake should not open a
    // disaster story. Require a second indication of a physical incident.
    if keys.contains("Natural hazards") && !has(words,
        "dead injured missing trapped buried rescue rescued warning evacuate evacuation evacuated damage village mountain snow ski slope glacier magnitude epicenter seismic tremor lava crater ash
         neve montagna soccorso soccorsi dispersi danni scossa magnitudo villaggio cenere
         nieve montana rescate desaparecidos danos magnitud sismo ceniza
         neige montagne secours disparus degats seisme cendres
         schnee berg rettung vermisst vermisste verschuttet schaden dorf starke asche") {
        keys.remove("Natural hazards");
    }
    if both("prisoners hostages", "exchange swaps") {
        keys.insert("Prisoner exchanges".into());
    }
    if both("transfers", "bank cash money") {
        keys.insert("Financial transfers".into());
    }
    if both("vehicle bus motorway highway", "crash collision crashes") {
        keys.insert("Road safety".into());
    }
    if both(
        "prohibition restrictions",
        "sale sales import imports export exports",
    ) {
        keys.insert("Trade".into());
    }
    // Both the measure and its economic object must be in the headline.
    // A politician's name, party or general business tag is insufficient.
    if words.contains("prohibition")
        && (has(
            words,
            "imports import exports export trade remittances gelduberweisungen",
        ) || both("transfers", "bank cash money")
            || both("sales sale", "bill law order decree government parliament"))
    {
        keys.insert("Economic restrictions".into());
    }
    if both("drone military air army", "strikes strike attack attacks") {
        keys.insert("Military action".into());
    }
    keys
}

fn shared_topic<'a>(topics: &'a [String], other: &Terms) -> Option<&'a String> {
    topics
        .iter()
        .filter(|t| other.contains(*t))
        .min_by_key(|t| match t.as_str() {
            "Economic restrictions" => 2,
            "Trade" | "Diplomacy" => 1,
            _ => 0,
        })
}

fn has(words: &Terms, options: &str) -> bool {
    options.split_whitespace().any(|w| words.contains(w))
}

fn readable(e: &Event, lang: &str) -> bool {
    e.display_lang == lang
        || (e.display_lang.is_empty() && e.sources.first().is_some_and(|s| s.lang == lang))
}

// Keep explainers and political reactions available for context, but give
// precedence to actual changes. Do not rank by the headline's reliability.
fn relevance(lead: &Headline) -> (&'static str, i32) {
    let e = lead.event;
    let words = &lead.words;
    let title = live::normalized_title(&e.title);
    let recap = title.contains('?')
        || [
            "year in review",
            "most-read",
            "most read stories",
            "in pictures",
            "in photos",
            "what to know",
            "what we know",
            "opinion:",
            "commentary:",
            "editorial:",
            "un anno da",
            "ein jahr nach",
            "un ano despues",
            "un an apres",
            "one year after",
        ]
        .iter()
        .any(|s| title.contains(s));
    let event = has(
        words,
        "signed signs firmato signe unterzeichnet approves adopts rejects closes opens reopens approved resigns denies bans prohibition tariffs sanctioned freed exchange released killed dead earthquake floods evacuation evacuated",
    );
    let reaction = !event
        && (e.title.contains(['“', '«', '„', '"'])
            || has(
                words,
                "says urges vows warns hopes promises pledges calls comment commenta reactions insiste fordert reclama",
            ));
    let urgent = has(
        words,
        "evacuation evacuations evacuated evacuati evacuazione evacues",
    ) || (has(
        words,
        "avalanche floods earthquake wildfire landslide tsunami storm typhoon",
    ) && has(
        words,
        "dead injured trapped missing warning emergency disrupt disruption buried",
    ));
    let decision = has(
        words,
        "approves adopts rejects signed signs firmato unterzeichnet signe bans tariffs",
    ) && has(
        words,
        "law order decree budget government parliament trade imports prohibition tariffs",
    );
    let humanitarian = lead.topics.contains("Prisoner exchanges")
        && has(words, "freed releases exchange released");
    let impact = if urgent {
        "safety"
    } else if decision || humanitarian {
        "policy"
    } else {
        editor::impact(e)
    };
    let excerpt = e.sources.iter().any(|s| {
        usable(s) && !s.local_only() && !s.text.trim().is_empty() && s.text.trim() != s.title.trim()
    });
    let adjustment = if recap {
        -18
    } else if reaction {
        -9
    } else if event {
        3
    } else {
        0
    };
    // A report of an individual death is not necessarily a continuing threat.
    // Preserve a smaller boost for transport incidents with casualties.
    let reach = if urgent
        && has(
            words,
            "warning disrupt disruption evacuations trapped missing",
        ) {
        3
    } else if humanitarian {
        4
    } else if decision {
        2
    } else if lead.topics.contains("Road safety") && has(words, "dead injured") {
        4
    } else {
        0
    };
    (impact, adjustment + reach + if excerpt { 2 } else { -2 })
}

struct Headline<'a> {
    event: &'a Event,
    words: Terms,
    time: i64,
    topics: Terms,
    storm: Option<String>,
    rate: Option<RateChange>,
}

// Named weather systems can have different consequences and numbers in
// different places. Require the explicit name in a source headline. These
// reports share a reading slot, never a claim, check or attribution.
fn named_storm(e: &Event) -> Option<String> {
    let mut names = Terms::new();
    for source in e.sources.iter().filter(|s| usable(s)) {
        let mut words = source
            .title
            .split(|c: char| !c.is_alphabetic())
            .filter(|s| !s.is_empty())
            .peekable();
        while let Some(word) = words.next() {
            if matches!(
                word.to_lowercase().as_str(),
                "storm"
                    | "hurricane"
                    | "typhoon"
                    | "cyclone"
                    | "tempête"
                    | "ouragan"
                    | "tempesta"
                    | "uragano"
                    | "borrasca"
                    | "huracán"
                    | "tormenta"
                    | "sturm"
                    | "orkan"
            ) && let Some(next) = words.peek()
                && next.chars().count() >= 3
                && next.starts_with(char::is_uppercase)
                && next.chars().skip(1).all(char::is_lowercase)
            {
                let name = live::normalized_title(next);
                if live::places::word(&name).is_none()
                    && !matches!(
                        name.as_str(),
                        "warning"
                            | "alerts"
                            | "watch"
                            | "damage"
                            | "hits"
                            | "brings"
                            | "update"
                            | "triggers"
                            | "causes"
                            | "surge"
                            | "the"
                            | "season"
                    )
                {
                    names.insert(name);
                }
            }
        }
    }
    (names.len() == 1).then(|| names.pop_first().unwrap())
}

impl<'a> Headline<'a> {
    fn new(event: &'a Event) -> Self {
        let words = concepts(event);
        Self {
            storm: named_storm(event),
            rate: rate_change(event),
            topics: topics(event, &words),
            words,
            time: published(event),
            event,
        }
    }
}

// A rate decision can be reported in active or future form. Only group
// explicit changes to the same rate by the same actor for the same market.
// This is a navigation hint, never a new evidence or citation relationship.
struct RateChange {
    actor: String,
    market: Vec<String>,
    increase: bool,
    target: u32,
    previous: Option<u32>,
}

fn rate_change(event: &Event) -> Option<RateChange> {
    let source = event.sources.iter().find(|s| usable(s))?;
    let title = &source.title;
    if source.lang != "en" || title.contains('?') {
        return None;
    }
    let lower = title.to_lowercase();
    if !lower.contains('%') && !lower.contains(" percent") {
        return None;
    }
    let (main, tail) = lower.split_once(',').unwrap_or((&lower, ""));
    // Only trim an explanatory clause, never a second figure or a reversal.
    if !tail.is_empty()
        && (!tail.split_whitespace().next()?.ends_with("ing")
            || tail.chars().any(|c| c.is_ascii_digit())
            || tail.split_whitespace().any(|w| {
                matches!(
                    w,
                    "not" | "denying" | "but" | "instead" | "canceling" | "reversing"
                )
            }))
    {
        return None;
    }
    // Percentages may share a unit in “from A to B percent”. Never
    // assume a unit when the target is missing one or accept a delta.
    let percent = |s: &str| {
        s.strip_suffix('%')
            .or_else(|| s.strip_suffix(" percent"))
            .and_then(|n| n.parse::<u32>().ok())
    };
    let (left, right) = main.rsplit_once(" to ")?;
    let (body, target, previous) = if let Some((target, before)) = right.split_once(" from ") {
        (left, percent(target)?, Some(percent(before)?))
    } else if let Some((body, before)) = left.rsplit_once(" from ") {
        let before = percent(before).or_else(|| before.parse::<u32>().ok())?;
        (body, percent(right)?, Some(before))
    } else {
        (left, percent(right)?, None)
    };
    let (actor, rest) = body.split_once(' ')?;
    let (market, increase) = if let Some(subject) = rest.strip_prefix("says ") {
        let (subject, verb) = subject.rsplit_once(" to ")?;
        (
            subject,
            match verb {
                "rise" | "increase" => true,
                "fall" | "decrease" => false,
                _ => return None,
            },
        )
    } else {
        let (verb, subject) = rest.split_once(' ')?;
        (
            subject,
            match verb {
                "raises" | "increases" | "hikes" => true,
                "cuts" | "reduces" | "lowers" => false,
                _ => return None,
            },
        )
    };
    if previous.is_some_and(|from| from == target || (from < target) != increase) {
        return None;
    }
    let mut market = market
        .split_whitespace()
        .map(|w| match w {
            "tariff" => "tariffs",
            "auto" | "autos" | "vehicles" | "cars" => "vehicle",
            _ => w,
        })
        .collect::<Vec<_>>();
    if market.ends_with(&["vehicle", "and", "vehicle", "parts"]) {
        market.truncate(market.len() - 3);
    }
    if market.len() < 4 || !matches!(market[0], "tariffs" | "tax" | "duties") || market[1] != "on" {
        return None;
    }
    Some(RateChange {
        actor: actor.to_owned(),
        market: market.into_iter().map(str::to_owned).collect(),
        increase,
        target,
        previous,
    })
}

// Only collapse near-duplicates across ungrouped records. Existing episode
// boundaries, quantities, place and contradictory stages take precedence.
fn duplicate(a: &Headline, b: &Headline, rare: &Terms) -> bool {
    if a.event.episode.is_some() || b.event.episode.is_some() {
        return false;
    }
    let (x, y) = (&a.words, &b.words);
    let common = x.intersection(y).count();
    if let (Some(left), Some(right)) = (&a.rate, &b.rate) {
        return left.actor == right.actor
            && left.market == right.market
            && left.increase == right.increase
            && left.target == right.target
            && !matches!((left.previous,right.previous), (Some(x), Some(y)) if x != y);
    }
    if common < 3 || common * 3 < 2 * x.len().max(y.len()) {
        return false;
    }
    if !x.intersection(y).any(|w| rare.contains(w)) {
        return false;
    }
    !x.symmetric_difference(y).any(|w| {
        w.chars().any(|c| c.is_ascii_digit())
            || live::places::word(w).is_some()
            || matches!(
                w.as_str(),
                "negation"
                    | "denies"
                    | "confirms"
                    | "proposes"
                    | "rejects"
                    | "approves"
                    | "repeals"
                    | "forecast"
                    | "adopts"
                    | "fell"
                    | "rises"
                    | "opens"
                    | "closes"
                    | "correction"
            )
    })
}

struct Candidate<'a> {
    lead: &'a Event,
    members: Vec<String>,
    origins: usize,
    topics: Terms,
    impact: &'static str,
    time: i64,
    score: i32,
    words: &'a Terms,
}

fn candidate<'a>(rows: &[&'a Headline<'a>], lang: &str, day: NaiveDate) -> Candidate<'a> {
    let mut steps = BTreeMap::new();
    for row in rows {
        if let Some(p) = &row.event.episode
            && p.rank > 0
        {
            let first = steps.entry(&p.step).or_insert((row.time, p.rank));
            first.0 = first.0.min(row.time);
            first.1 = first.1.max(p.rank);
        }
    }
    let latest_step = steps
        .iter()
        .max_by_key(|(_, stamp)| **stamp)
        .map(|(&step, _)| step);
    let current = |row: &&Headline| {
        latest_step.is_none_or(|step| row.event.episode.as_ref().is_some_and(|p| &p.step == step))
    };
    let mut origins = Reporting::default();
    let mut languages = BTreeSet::new();
    for row in rows.iter().copied().filter(current) {
        for s in row
            .event
            .sources
            .iter()
            .filter(|s| usable(s) && !s.primary && s.joint_agencies.is_empty())
        {
            origins.add(&s.outlet, &s.origin);
            languages.insert(&s.lang);
        }
    }
    let origins = origins.count();
    let lead = rows
        .iter()
        .copied()
        .filter(current)
        .max_by_key(|row| {
            let e = row.event;
            (
                e.episode.as_ref().is_none_or(|p| p.rank > 0),
                readable(e, lang),
                e.episode.as_ref().map(|p| p.rank),
                e.reporting_origins().min(3),
                row.time,
                std::cmp::Reverse(&e.id),
            )
        })
        .unwrap();
    let e = lead.event;
    let (impact, adjustment) = relevance(lead);
    let time = latest_step.map_or_else(
        || rows.iter().map(|r| r.time).min().unwrap_or(lead.time),
        |step| steps[step].0,
    );
    // Bounded signals keep a single high-volume subject from dominating.
    // The reliability index is claim-specific and never used as a popularity weight.
    let hour =
        (time - day.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp()).clamp(0, 86399) / 3600;
    let score = match impact {
        "safety" => 12,
        "policy" => 7,
        _ => 0,
    } + [0, 3, 10, 13, 14][origins.min(4)]
        + adjustment
        + i32::from(languages.len() > 1 && origins > 1) * 2
        + i32::from(readable(e, lang)) * 4
        + (hour / 4) as i32;
    Candidate {
        words: &lead.words,
        lead: e,
        members: rows.iter().map(|r| r.event.id.clone()).collect(),
        origins,
        topics: lead.topics.clone(),
        impact,
        time,
        score,
    }
}

fn groups<'a>(rows: &'a [Headline<'a>]) -> Vec<Vec<&'a Headline<'a>>> {
    let mut counts = BTreeMap::new();
    for row in rows {
        for word in &row.words {
            *counts.entry(word).or_insert(0usize) += 1;
        }
    }
    let rare: Terms = counts
        .into_iter()
        .filter(|(w, n)| w.len() >= 4 && *n >= 2 && *n <= (rows.len() / 40).clamp(3, 24))
        .map(|(w, _)| w.clone())
        .collect();
    let mut grouped: Vec<Vec<&Headline>> = vec![];
    let mut episodes = BTreeMap::new();
    let mut storms = BTreeMap::new();
    let mut index: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for row in rows {
        let id = if let Some(p) = &row.event.episode {
            *episodes.entry(&p.key).or_insert(grouped.len())
        } else if let Some(name) = &row.storm {
            *storms.entry(name).or_insert(grouped.len())
        } else {
            let possible: BTreeSet<_> = row
                .words
                .intersection(&rare)
                .filter_map(|w| index.get(w.as_str()))
                .flatten()
                .copied()
                .collect();
            let id = possible
                .into_iter()
                .find(|&i| grouped[i].iter().all(|other| duplicate(row, other, &rare)))
                .unwrap_or(grouped.len());
            for w in row.words.intersection(&rare) {
                index.entry(w).or_default().insert(id);
            }
            id
        };
        if id == grouped.len() {
            grouped.push(vec![]);
        }
        grouped[id].push(row);
    }
    grouped
}

// Add reading aids only after ranking. The publisher's title, reading
// identity, membership, source counts and topic links stay intact.
pub(crate) fn prepare(events: &mut [Event], lang: &str, now: DateTime<Utc>) -> Edition {
    let edition = select(events, lang, now);
    for item in &edition.items {
        let Some(i) = events.iter().position(|e| e.id == item.lead) else {
            continue;
        };
        let Some((mut reading, mut check)) = writing::compose(&events[i], events, lang) else {
            continue;
        };
        // A toll comparison is never a revision. The outlet with the later
        // timestamp may be reporting a lower count.
        if check.status == "unknown"
            && check.gap == "partial"
            && let Some(path) = &item.related
            && path.topic == labels::localized("Reported death tolls", lang)
            && let Some(other) = events.iter().find(|e| e.id == path.to)
            && let Some(s) = other.sources.iter().find(|s| {
                s.title == other.title
                    && s.lang == lang
                    && usable(s)
                    && crate::research::searchable(s)
                    && !crate::verification::is_correction(s)
            })
        {
            check.difference = s.id.clone();
        }
        crate::verification::enrich(&events[i], events, lang, &mut check);
        if let Some(topic) = item
            .topics
            .iter()
            .find(|t| {
                if reading.detail.is_empty() {
                    t.as_str() != "Economic restrictions"
                } else {
                    t.as_str() == "Prisoner exchanges"
                }
            })
            .or(item.topics.first())
        {
            reading.section = labels::localized(topic, lang).to_owned();
        }
        if let Some(insight) = &mut events[i].insight {
            insight.edition = Some(reading);
            insight.check = check;
        }
    }
    edition
}

fn select(events: &[Event], lang: &str, now: DateTime<Utc>) -> Edition {
    let as_of = now.date_naive();
    let eligible = events
        .iter()
        .filter(|e| !e.title.trim().is_empty() && e.sources.iter().any(usable))
        .filter_map(|e| Some((e, e.date.parse::<NaiveDate>().ok()?)))
        .filter(|(_, d)| *d <= as_of && (as_of - *d).num_days() <= 1)
        .collect::<Vec<_>>();
    // Midnight can bring a handful of untranslated wires before any local
    // reporting. Keep a single dated edition rather than mixing two days.
    let Some(mut day) = eligible
        .iter()
        .filter(|(event, _)| readable(event, lang))
        .map(|(_, date)| *date)
        .max()
        .or_else(|| eligible.iter().map(|(_, date)| *date).max())
    else {
        return Edition::default();
    };
    // Give overnight reporting one ranking interval to develop before
    // replacing a complete edition with a few headlines. Alerts, policy
    // changes and corroborated reports can start an issue immediately.
    if day == as_of && now.hour() < 4 {
        let fresh: Vec<_> = eligible
            .iter()
            .filter(|(e, d)| *d == day && readable(e, lang))
            .collect();
        if !fresh.is_empty()
            && (fresh.len() < 3 || fresh.iter().all(|(e, _)| e.summary_kind == "metadata"))
            && fresh.iter().all(|(event, _)| {
                let row = Headline::new(event);
                relevance(&row).0 == "other" && event.reporting_origins() < 2
            })
            && let Some(previous) = day.pred_opt()
        {
            let recent = eligible
                .iter()
                .filter(|(event, d)| *d == previous && readable(event, lang))
                .map(|(event, _)| Headline::new(event))
                .collect::<Vec<_>>();
            if groups(&recent).len() >= LIMIT {
                day = previous;
            }
        }
    }
    let mut rows: Vec<_> = eligible
        .into_iter()
        .filter(|(_, d)| *d == day)
        .map(|(e, _)| Headline::new(e))
        .collect();
    rows.sort_by_key(|r| &r.event.id);
    let mut pool = groups(&rows)
        .iter()
        .map(|g| candidate(g, lang, day))
        .collect::<Vec<_>>();
    let mut result = Edition {
        day: Some(day),
        candidates: pool.len(),
        ..Default::default()
    };
    let mut desks = BTreeMap::new();
    let mut publishers = BTreeSet::new();
    let mut selected: Vec<(&Event, &Terms)> = vec![];
    // A short edition in the chosen language is preferable to padding it
    // with untranslated articles. The full feed retains every original.
    if pool.iter().any(|c| readable(c.lead, lang)) {
        pool.retain(|c| readable(c.lead, lang));
    }
    while result.items.len() < LIMIT {
        let alerts = result
            .items
            .iter()
            .filter(|i| i.impact == "safety" || i.topics.iter().any(|t| t == "Road safety"))
            .count();
        let adjusted = |c: &Candidate| {
            let desk = &c.lead.topic_key;
            let repeats = if desk.is_empty() || desk == "News" {
                0
            } else {
                *desks.get(desk).unwrap_or(&0)
            };
            let repeated = c
                .lead
                .sources
                .first()
                .is_some_and(|s| publishers.contains(&s.outlet));
            let overlap = selected.iter().any(|(_, prev)| too_similar(prev, c.words));
            let crowded =
                if (c.impact == "safety" || c.topics.contains("Road safety")) && alerts >= 2 {
                    10
                } else {
                    0
                };
            c.score - 4 * repeats - 3 * i32::from(repeated) - 24 * i32::from(overlap) - crowded
        };
        let Some((i, _)) = pool.iter().enumerate().max_by(|(_, a), (_, b)| {
            (adjusted(a), a.time)
                .cmp(&(adjusted(b), b.time))
                .then_with(|| b.lead.id.cmp(&a.lead.id))
        }) else {
            break;
        };
        let c = pool.swap_remove(i);
        selected.push((c.lead, c.words));
        *desks.entry(c.lead.topic_key.clone()).or_insert(0) += 1;
        if let Some(s) = c.lead.sources.first() {
            publishers.insert(s.outlet.clone());
        }
        for prior in &result.items {
            if let Some(topic) = shared_topic(&prior.topics, &c.topics) {
                result.connections.push(Connection {
                    from: prior.lead.clone(),
                    to: c.lead.id.clone(),
                    topic: topic.clone(),
                });
            }
        }
        result.items.push(Item {
            related: None,
            lead: c.lead.id.clone(),
            members: c.members,
            origins: c.origins,
            impact: c.impact,
            topics: c.topics.into_iter().collect(),
        });
    }
    // Optional reading branches come from the remaining pool only after the
    // five leads are fixed. They never influence selection or reading progress.
    let mut used = BTreeSet::new();
    for (item, (lead, words)) in result.items.iter_mut().zip(selected) {
        if result
            .connections
            .iter()
            .any(|c| c.from == item.lead || c.to == item.lead)
        {
            continue;
        }
        let toll = toll_report(lead, words);
        let next = pool
            .iter()
            .filter(|c| readable(c.lead, lang) && c.score >= 8 && !used.contains(&c.lead.id))
            .filter_map(|c| {
                if let Some((count, names)) = &toll
                    && HAZARDS
                        .iter()
                        .any(|h| words.contains(*h) && c.words.contains(*h))
                    && nearby_reports(lead, c.lead)
                    && let Some((other, places)) = toll_report(c.lead, c.words)
                    && count != &other
                    && names == &places
                {
                    return Some((c, "Reported death tolls", true));
                }
                if too_similar(words, c.words) {
                    return None;
                }
                Some((c, shared_topic(&item.topics, &c.topics)?.as_str(), false))
            })
            .max_by_key(|(c, _, compare)| {
                (*compare, c.score, c.time, std::cmp::Reverse(&c.lead.id))
            });
        if let Some((c, topic, _)) = next {
            used.insert(c.lead.id.clone());
            item.related = Some(Connection {
                from: item.lead.clone(),
                to: c.lead.id.clone(),
                topic: topic.to_owned(),
            });
        }
    }
    for link in result
        .connections
        .iter_mut()
        .chain(result.items.iter_mut().filter_map(|i| i.related.as_mut()))
    {
        link.topic = labels::localized(&link.topic, lang).to_owned();
    }
    result
}

const HAZARDS: &[&str] = &[
    "avalanche",
    "earthquake",
    "landslide",
    "tsunami",
    "eruption",
];

fn too_similar(a: &Terms, b: &Terms) -> bool {
    let shared = a.intersection(b).count();
    let same_issue = HAZARDS.iter().any(|w| a.contains(*w) && b.contains(*w))
        || (has(a, "prisoners") && has(b, "prisoners") && has(a, "exchange") && has(b, "exchange"))
        || (has(a, "bus") && has(b, "bus") && has(a, "crash") && has(b, "crash"));
    (shared >= 3 && shared * 2 >= a.len().min(b.len()))
        || (same_issue
            && a.intersection(b).any(|w| {
                live::places::word(w).is_some()
                    || (w.len() >= 5
                        && !HAZARDS.contains(&w.as_str())
                        && !matches!(
                            w.as_str(),
                            "injured"
                                | "killed"
                                | "missing"
                                | "people"
                                | "prisoners"
                                | "exchange"
                                | "after"
                                | "crash"
                                | "updates"
                        ))
            }))
}

fn nearby_reports(a: &Event, b: &Event) -> bool {
    let (Some(a), Some(b)) = (
        a.sources.iter().find(|s| usable(s)),
        b.sources.iter().find(|s| usable(s)),
    ) else {
        return false;
    };
    let stamp = |s: &Source| DateTime::parse_from_rfc3339(&s.published_at).map(|d| d.timestamp());
    !a.outlet.eq_ignore_ascii_case(&b.outlet)
        && matches!((stamp(a),stamp(b)), (Ok(x),Ok(y)) if x.abs_diff(y)<=8*3600)
}

// Permit comparison of evolving counts, without inferring which is correct
// or treating them as one event. Require the same specific hazard, two shared
// names beyond the hazard, and no competing names. Never compare ages or
// the number of people missing to a reported death toll.
fn toll_report(e: &Event, words: &Terms) -> Option<(u32, Terms)> {
    let s = e.sources.iter().find(|s| usable(s))?;
    if s.title != e.title
        || !crate::research::searchable(s)
        || s.update_only
        || s.clipped_title
        || !words.contains("dead")
        || s.title.contains('?')
        || !HAZARDS.iter().any(|h| words.contains(*h))
    {
        return None;
    }
    let mut tolls: BTreeSet<u32> = words
        .iter()
        .filter_map(|w| w.strip_prefix("dead:")?.parse().ok())
        .collect();
    // The existing incident matcher binds "kills 12" and "12 dead".
    // A lower bound can separate the verb and number.
    let title = live::normalized_title(&s.title);
    if title.contains("year-old")
        || title.contains("years old")
        || title.contains("year old")
        || title.contains("month-old")
        || title.contains("yesterday")
        || title.contains("anniversary")
    {
        return None;
    }
    for pair in title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .windows(4)
    {
        if pair[..3] == ["kills", "at", "least"]
            && let Ok(n) = pair[3].parse()
        {
            tolls.insert(n);
        }
    }
    let names: Terms = s
        .title
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| {
            w.chars().count() >= 4
                && w.starts_with(char::is_uppercase)
                && w.chars().skip(1).all(char::is_lowercase)
        })
        .map(live::normalized_title)
        .filter(|w| {
            !HAZARDS.contains(&w.as_str())
                && !matches!(
                    w.as_str(),
                    "least"
                        | "dead"
                        | "missing"
                        | "people"
                        | "village"
                        | "hits"
                        | "death"
                        | "toll"
                        | "updates"
                        | "live"
                        | "update"
                        | "breaking"
                        | "news"
                        | "kills"
                        | "killed"
                        | "valanga"
                        | "lawine"
                        | "alud"
                        | "avalancha"
                )
        })
        .collect();
    if names.len() < 2 || tolls.len() != 1 {
        return None;
    }
    Some((tolls.pop_first()?, names))
}
