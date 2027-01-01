//! A finite index over the reader's visible events. Grouping changes navigation
//! only. Never pool evidence, rewrite claims or change reading identities here.
use crate::{
    editor, live,
    types::{Event, Reporting, Source},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

mod connections;
mod labels;
mod rates;
use rates::{PumpRise, RateChange, rate_change};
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
    // At most one more independently supported pair past the optional story.
    #[serde(skip_serializing_if = "Option::is_none")]
    continuation: Option<Connection>,
    // A competing count belongs to the claim, never to the event graph.
    #[serde(skip)]
    comparison: Option<String>,
}

#[derive(Debug, Serialize)]
struct Connection {
    from_source: String,
    to_source: String,
    from: String,
    to: String,
    topic: String,
    explanation: String,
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
    let mut terms = live::headline_terms(title);
    // Keep multi-word customs duties distinct from rights, customs
    // offices and units of length. Use only the original source headline.
    let folded = live::normalized_title(title);
    if folded
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(3)
        .any(|w| matches!(w, ["droits" | "droit", "de", "douane"]))
        || folded
            .split_whitespace()
            .any(|w| w.ends_with("-prozent-zoll"))
    {
        terms.insert("tariffs".into());
    }
    terms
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
    // A sales prohibition alone can be a domestic age limit. Use the same
    // concrete goods as the map before assigning a trade label to a sale.
    let restricted_sale = both("prohibition restrictions", "sale sales")
        && e.sources
            .iter()
            .find(|s| usable(s))
            .is_some_and(connections::names_goods);
    if restricted_sale || both("prohibition restrictions", "import imports export exports") {
        keys.insert("Trade".into());
    }
    // Both the measure and its economic object must be in the headline.
    // A politician's name, party or general business tag is insufficient.
    if words.contains("prohibition")
        && (has(
            words,
            "imports import exports export trade remittances gelduberweisungen",
        ) || both("transfers", "bank cash money")
            || (restricted_sale && has(words, "bill law order decree government parliament")))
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

fn excerpt(s: &Source) -> bool {
    let prose = crate::verification::feed_prose(s).trim();
    usable(s) && !s.local_only() && !prose.is_empty() && prose != s.title.trim()
}

fn has_excerpt(e: &Event) -> bool {
    e.sources.iter().any(excerpt)
}

// Prefer a concrete change over a newer feature or another publisher.
// These pairs only affect placement. They cannot establish a claim, turn
// a past incident into an active warning, or join two reports.
fn has_consequence(lead: &Headline) -> bool {
    let words = &lead.words;
    let both = |subject, action| has(words, subject) && has(words, action);
    // A concrete household cost change needs both a utility and a
    // direction. A guide to comparing prices alone is not a development.
    let utility = has(
        words,
        "electricity gas petrol fuel strom luz electricidad electricite carburant energie bolletta energia",
    ) && has(
        words,
        "prices price rates costs bills prezzo costo precio factura tarif tarifs prix",
    ) || has(words, "spritpreise strompreise gaspreise");
    let changed = has(
        words,
        "fell rises rise rose drops drop increase increases steigen sinken hausse baisse rincaro aumento sube baja",
    );
    (utility && changed)
        || both(
            "court judge giudice cassazione supremo juge bundesgerichtshof",
            "blocks overturns acquits convicts upholds sentences repeals assolve condanna rejects absuelve condena confirms acquitte condamne verurteilt stoppt bestatigt blockiert kippt",
        )
        || both(
            "reform",
            "pensions retirement pensione jubilacion retraite rente",
        )
        || both(
            "blast explosion attack airstrike missile crash shooting esplosione esplode explodes explota explose explodiert sparatoria tiroteo fusillade anschlag angriff angriffen luftangriff",
            "injured dead victims",
        )
        || both(
            "cyberattack cyberattacks ciberataque ciberataques cyberattaque cyberattaques cyberangriff cyberangriffe ransomware",
            "government services disruption shuts outage hospital traffic transport servizi ospedale traffico servicios trafico hospitales publics trafic hopital krankenhaus verkehr behorden",
        )
}

// These are placement signals only. A measure taking effect matters even
// when the headline quotes someone or the report has no preview.
fn takes_effect(title: &str, words: &Terms) -> bool {
    let measure = has(
        words,
        "law reform regulation rules decree decreto deal agreement freihandelsabkommen abkommen prohibition tariffs sanctions truce ceasefire",
    ) || title
        .split(|c: char| !c.is_alphabetic())
        .any(|w| w == "ban");
    measure
        && title
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()))
            .collect::<Vec<_>>()
            .windows(2)
            .any(|pair| {
                matches!(
                    pair,
                    ["takes" | "into", "effect"]
                        | ["enters" | "into", "force"]
                        | ["in", "vigore" | "kraft"]
                        | ["en", "vigor" | "vigueur"]
                )
            })
}

// Several outlets can cover a family bereavement. That is different
// from reporting an ongoing threat or casualties in a public incident.
fn family_notice(lead: &Headline) -> bool {
    let words = &lead.words;
    // Use the original language here. Matching folds Italian papà (dad)
    // into papa (pope) and treats "killed" and "died" as equivalent.
    let Some(source) = lead.event.sources.iter().find(|s| usable(s)) else {
        return false;
    };
    let title = source.title.to_lowercase();
    let mut tokens = title.split(|c: char| !c.is_alphabetic());
    tokens.clone().any(|w| {
        matches!(
            w,
            "father"
                | "mother"
                | "padre"
                | "madre"
                | "papà"
                | "maman"
                | "père"
                | "mère"
                | "mutter"
                | "vater"
        )
    }) && tokens.any(|w| {
        matches!(
            w,
            "dies"
                | "died"
                | "morto"
                | "morta"
                | "muere"
                | "fallece"
                | "falleció"
                | "décédé"
                | "décédée"
                | "gestorben"
                | "stirbt"
        )
    }) && (has(words, "aged lutto mourning deuil trauer")
        || (has(words, "years anni anos ans jahren")
            && words.iter().any(|w| w.parse::<u8>().is_ok())))
        && !has(
            words,
            "attack shooting strike bombing crash explosion injured victims war murder",
        )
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
    // Give implementation the same weight as other concrete outcomes.
    // Counting it again as a policy would crowd out other developments.
    let consequence = has_consequence(lead) || takes_effect(&title, words);
    let event = consequence
        || has(
            words,
            "signed signs firmato signe unterzeichnet approves adopts rejects closes opens reopens ouvre apre abre eroffnet approved resigns denies bans prohibition tariffs sanctioned freed exchange released killed dead earthquake floods evacuation evacuated",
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
    // A routine payment timetable can mention pensions without announcing
    // a change in policy. Keep actual reforms, decisions and alerts urgent.
    let schedule = !event
        && !has(
            words,
            "reform law decree budget delays postponed suspended cancelled",
        )
        && has(
            words,
            "payment payments pagamenti pagos versements zahlungen",
        )
        && has(
            words,
            "dates date schedule calendar calendario fechas calendrier termine",
        );
    let impact = if urgent {
        "safety"
    } else if decision || humanitarian {
        "policy"
    } else {
        match editor::impact(e) {
            "policy" if schedule => "other",
            other => other,
        }
    };
    let copy = e.sources.iter().find(|s| excerpt(s));
    // A question opening the blurb often introduces a recommendation
    // or guide. Prefer reporting when neither an action nor an independent
    // account is available, without demoting decisions or safety alerts.
    let guide = [
        "right time to ",
        "best time to ",
        "right year to ",
        "momento giusto per ",
        "anno giusto per ",
        "mejor momento para ",
        "meilleur moment pour ",
        "beste zeit fur ",
        "what changes on ",
        "what changes from ",
        "cosa cambia dal",
        "que cambia a partir de ",
        "ce qui change au ",
        "ce qui change le ",
    ]
    .iter()
    .any(|phrase| title.contains(phrase))
        || (title.contains("was sich ab ") && title.contains("andert"));
    let teaser = !event
        && impact == "other"
        && e.reporting_origins() < 2
        && (guide
            || copy.is_some_and(|s| {
                s.text.chars().find(|c| matches!(c, '.' | '!' | '?')) == Some('?')
            }));
    let opinion = matches!(
        e.genre.as_str(),
        "Opinione" | "Opinión" | "Opinion" | "Meinung"
    );
    let adjustment = if recap || teaser || (impact == "other" && (schedule || opinion)) {
        -18
    } else if reaction {
        -9
    } else if event {
        3
    } else {
        0
    };
    // Give a reported consequence of an existing hazard modest priority
    // over a newer scene from the same news cycle. The size of a toll
    // never increases its weight. Active warnings get a larger boost.
    let reported_harm = urgent
        && !recap
        && !has(
            words,
            "negation deny denies correction forecast could would might anniversary",
        )
        && !title.contains("one year since")
        && words.iter().any(|term| {
            term.strip_prefix("dead:")
                .or_else(|| term.strip_prefix("injured:"))
                .is_some_and(|count| count.parse::<u32>().is_ok_and(|n| n > 0))
        });
    let reach = if urgent
        && has(
            words,
            "warning disrupt disruption evacuations trapped missing",
        ) {
        3
    } else if humanitarian {
        4
    } else if decision || consequence {
        2
    } else if lead.topics.contains("Road safety") && has(words, "dead injured") {
        4
    } else if reported_harm {
        2
    } else {
        0
    };
    (
        impact,
        adjustment + reach + if copy.is_some() { 2 } else { -2 },
    )
}

struct Headline<'a> {
    event: &'a Event,
    words: Terms,
    time: i64,
    topics: Terms,
    storm: Option<String>,
    rate: Option<RateChange>,
    pump_rise: Option<PumpRise>,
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
            pump_rise: PumpRise::reported(event),
            topics: topics(event, &words),
            words,
            time: published(event),
            event,
        }
    }
}

// Only collapse near-duplicates across ungrouped records. Existing episode
// boundaries, quantities, place and contradictory stages take precedence.
fn duplicate(a: &Headline, b: &Headline, rare: &Terms) -> bool {
    if a.event.episode.is_some() || b.event.episode.is_some() {
        return false;
    }
    let (x, y) = (&a.words, &b.words);
    let common = x.intersection(y).count();
    if x.contains("walkout") && y.contains("walkout") && connections::same_walkout(a.event, b.event)
    {
        return true;
    }
    match (&a.rate, &b.rate) {
        (Some(left), Some(right)) => return left.matches(right),
        (Some(_), None) | (None, Some(_)) => return false,
        (None, None) => {}
    }
    match (&a.pump_rise, &b.pump_rise) {
        (Some(left), Some(right)) => {
            return nearby_reports(a.event, b.event) && left.compatible(right);
        }
        (Some(_), None) | (None, Some(_)) => return false,
        (None, None) => {}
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
    let coverage = if impact == "other" && family_notice(lead) {
        origins.min(1)
    } else {
        origins.min(4)
    };
    let score = match impact {
        "safety" => 12,
        "policy" => 7,
        _ => 0,
    } + [0, 3, 10, 13, 14][coverage]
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
    let mut rates = BTreeMap::new();
    let mut pump_rises = BTreeSet::new();
    let mut index: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for row in rows {
        let id = if let Some(p) = &row.event.episode {
            *episodes.entry(&p.key).or_insert(grouped.len())
        } else if let Some(name) = &row.storm {
            *storms.entry(name).or_insert(grouped.len())
        } else {
            let mut possible: BTreeSet<_> = row
                .words
                .intersection(&rare)
                .filter_map(|w| index.get(w.as_str()))
                .flatten()
                .copied()
                .collect();
            // A product may be common or named only in the opening.
            // Index its change separately and still check every member.
            let matches = row
                .rate
                .as_ref()
                .map(|rate| rates.entry(rate.key()).or_insert_with(BTreeSet::new))
                .or_else(|| row.pump_rise.as_ref().map(|_| &mut pump_rises));
            if let Some(ids) = &matches {
                possible.extend(ids.iter().copied());
            }
            let id = possible
                .into_iter()
                .find(|&i| grouped[i].iter().all(|other| duplicate(row, other, &rare)))
                .unwrap_or(grouped.len());
            if let Some(ids) = matches {
                ids.insert(id);
            }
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
    // A feed episode can cover some publishers before the others join it.
    // Attach outside coverage only when both sides report an overlapping
    // price change. Keep the episode's lead, stages and claim checks intact.
    if pump_rises.len() == 1 {
        let outside = *pump_rises.first().unwrap();
        let coverage = &grouped[outside];
        let mut matches = episodes.values().copied().filter(|&id| {
            let episode = &grouped[id];
            if !episode.iter().all(|row| {
                row.event
                    .episode
                    .as_ref()
                    .is_some_and(|p| p.step == "report" && p.rank > 0)
            }) {
                return false;
            }
            let mut overlap = false;
            for row in episode {
                let Some(rise) = &row.pump_rise else { continue };
                for external in coverage {
                    let Some(other) = &external.pump_rise else {
                        return false;
                    };
                    if !nearby_reports(row.event, external.event) || !rise.compatible(other) {
                        return false;
                    }
                    overlap |= rise.overlaps(other);
                }
            }
            overlap
        });
        if let Some(id) = matches.next()
            && matches.next().is_none()
        {
            let extra = std::mem::take(&mut grouped[outside]);
            grouped[id].extend(extra);
            grouped[id].sort_by_key(|row| &row.event.id);
            grouped.remove(outside);
        }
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
            && let Some(id) = &item.comparison
            && let Some(other) = events.iter().find(|e| &e.id == id)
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
    let Some(day) = eligible
        .iter()
        .filter(|(event, _)| readable(event, lang))
        .map(|(_, date)| *date)
        .max()
        .or_else(|| eligible.iter().map(|(_, date)| *date).max())
    else {
        return Edition::default();
    };
    let current = select_day(&eligible, lang, day);
    if day != as_of {
        return current;
    }
    // Judge what readers would actually see, after grouping, rather than
    // counting incoming wires. A decision, alert or corroborated report
    // can start even a one-story edition immediately.
    let lead = |item: &Item| {
        eligible
            .iter()
            .find(|(e, _)| e.id == item.lead)
            .map(|(e, _)| *e)
    };
    let complete = |issue: &Edition, qualifies: &dyn Fn(&Event) -> bool| {
        issue.items.len() == LIMIT
            && issue
                .items
                .iter()
                .filter_map(lead)
                .filter(|e| qualifies(e))
                .count()
                > LIMIT / 2
    };
    // A burst of columns from one publisher is not enough on its own
    // to start a new day. Keep the existing expiry for the earlier issue.
    let varied = || {
        current
            .items
            .iter()
            .filter_map(lead)
            .flat_map(|e| &e.sources)
            .filter(|s| excerpt(s) && !s.outlet.trim().is_empty())
            .map(|s| s.outlet.trim())
            .collect::<BTreeSet<_>>()
            .len()
            >= 2
    };
    if current.items.iter().any(|item| {
        item.impact != "other"
            || lead(item).is_some_and(|e| has_excerpt(e) && e.reporting_origins() >= 2)
    }) || (complete(&current, &has_excerpt) && varied())
    {
        return current;
    }

    // Keep the previous dated issue only while a majority of its five
    // leads still have readable reporting published in the last 24 hours.
    // A thin wire service cannot hold yesterday's edition indefinitely.
    let Some(previous) = day.pred_opt() else {
        return current;
    };
    // A title-only dispatch can predate the first readable report.
    // Check the age of the excerpt itself without changing event ranking.
    let window = now.timestamp() - 86_400..=now.timestamp();
    let recent = |e: &Event| {
        e.sources.iter().any(|s| {
            excerpt(s)
                && DateTime::parse_from_rfc3339(&s.published_at)
                    .is_ok_and(|at| window.contains(&at.timestamp()))
        })
    };
    if !eligible
        .iter()
        .any(|(e, d)| *d == previous && readable(e, lang) && recent(e))
    {
        return current;
    }
    let prior = select_day(&eligible, lang, previous);
    if complete(&prior, &recent) {
        prior
    } else {
        current
    }
}

fn select_day(eligible: &[(&Event, NaiveDate)], lang: &str, day: NaiveDate) -> Edition {
    let mut rows: Vec<_> = eligible
        .iter()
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
            let overlap = selected.iter().any(|(_, prev)| {
                too_similar(prev, c.words)
                    || (c.impact == "other" && c.origins <= 1 && same_occasion(prev, c.words))
            });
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
        for (prior, &(other, words)) in result.items.iter().zip(&selected) {
            if let Some(topic) = shared_topic(&prior.topics, &c.topics)
                && let Some(edge) = connections::between(other, words, c.lead, c.words, topic, lang)
            {
                result.connections.push(edge);
            }
        }
        result.items.push(Item {
            related: None,
            continuation: None,
            comparison: None,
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
        let eligible =
            |c: &&Candidate| readable(c.lead, lang) && c.score >= 8 && !used.contains(&c.lead.id);
        let rank = |c: &&Candidate| (c.score, c.time, std::cmp::Reverse(c.lead.id.clone()));
        if let Some((count, names)) = toll {
            item.comparison = pool
                .iter()
                .filter(eligible)
                .filter(|c| {
                    HAZARDS
                        .iter()
                        .any(|h| words.contains(*h) && c.words.contains(*h))
                        && nearby_reports(lead, c.lead)
                        && toll_report(c.lead, c.words)
                            .is_some_and(|(other, places)| count != other && names == places)
                })
                .max_by_key(rank)
                .map(|c| c.lead.id.clone());
        }
        let next = pool
            .iter()
            .filter(eligible)
            .filter_map(|c| {
                let topic = shared_topic(&item.topics, &c.topics)?;
                let link = connections::between(lead, words, c.lead, c.words, topic, lang)?;
                Some((c, link))
            })
            .max_by_key(|(c, _)| rank(c));
        if let Some((c, link)) = next {
            used.insert(c.lead.id.clone());
            item.related = Some(link);
        }
    }
    // Give each lead its first choice before extending any path. A second
    // pair needs its own evidence. Never link back to a reprint of the lead.
    for item in &mut result.items {
        let Some(first) = &item.related else { continue };
        let Some(middle) = pool.iter().find(|c| c.lead.id == first.to) else {
            continue;
        };
        let topics: Vec<_> = middle.topics.iter().cloned().collect();
        let next = pool
            .iter()
            .filter(|c| readable(c.lead, lang) && c.score >= 8 && !used.contains(&c.lead.id))
            .filter_map(|c| {
                let topic = shared_topic(&topics, &c.topics)?;
                if topic != &first.topic {
                    return None;
                }
                let edge =
                    connections::between(middle.lead, middle.words, c.lead, c.words, topic, lang)?;
                let original = rows.iter().find(|row| row.event.id == item.lead)?;
                let repeats_tariff = topic == "Trade"
                    && original.words.contains("tariffs")
                    && middle.words.contains("tariffs")
                    && c.words.contains("tariffs")
                    && connections::same_goods(original.event, c.lead);
                (edge.explanation != first.explanation
                    && !repeats_tariff
                    && !too_similar(&original.words, c.words)
                    && !original.event.timeline.contains(&c.lead.id)
                    && !c.lead.timeline.contains(&item.lead))
                .then_some((c, edge))
            })
            .max_by_key(|(c, _)| (c.score, c.time, std::cmp::Reverse(&c.lead.id)));
        if let Some((c, edge)) = next {
            used.insert(c.lead.id.clone());
            item.continuation = Some(edge);
        }
    }
    for link in result.connections.iter_mut().chain(
        result
            .items
            .iter_mut()
            .flat_map(|i| i.related.iter_mut().chain(&mut i.continuation)),
    ) {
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

// Two local roundups of the same holiday need not tell the same story.
// Prefer a different subject on the cover, without merging their reports.
fn same_occasion(a: &Terms, b: &Terms) -> bool {
    a.intersection(b).any(|w| {
        matches!(
            w.as_str(),
            "silvester"
                | "capodanno"
                | "nochevieja"
                | "reveillon"
                | "christmas"
                | "weihnachten"
                | "natale"
                | "navidad"
                | "noel"
                | "easter"
                | "pasqua"
                | "pascua"
                | "ostern"
                | "paques"
        )
    }) && a.intersection(b).any(|w| live::places::word(w).is_some())
}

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
