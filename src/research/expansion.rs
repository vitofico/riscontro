use super::*;

// Only the already eligible public headline and its local translation
// reach this function. One extra request shares the original deadline.
pub(super) fn queries(
    source: &Source,
    words: &[String],
    translated: &[String],
) -> (Vec<String>, Vec<String>) {
    if source.lang == "it" {
        // Keep the index or contract intact when the next proper name is
        // a country or politician. Do not query for any private input.
        let focus = match crate::markets::instrument(&source.title) {
            Some("Natural gas") if source.title.to_lowercase().contains("gas europeo") => {
                Some((["gas", "europeo"], ["natural", "gas"]))
            }
            Some("Natural gas") => Some((["gas", "naturale"], ["natural", "gas"])),
            Some("FTSE MIB") => Some((["ftse", "mib"], ["ftse", "mib"])),
            Some("Nikkei 225") => Some((["nikkei", "tokyo"], ["nikkei", "tokyo"])),
            Some("Pension fund") => Some((["fondo", "pensione"], ["pension", "fund"])),
            _ => None,
        };
        if let Some((native, alternate)) = focus {
            return (
                native.map(String::from).to_vec(),
                alternate.map(String::from).to_vec(),
            );
        }
    }
    if source.lang == "en" {
        return (words.to_vec(), Vec::new());
    }
    // A named subject plus the most specific event term is usually more
    // useful across editions than the first two capitalised words.
    let mut tokens: Vec<_> = source
        .title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && word.chars().count() <= 32)
        .map(|w| (w, coverage_terms(w)))
        .collect();
    tokens.sort_by_key(|(w, _)| {
        words
            .iter()
            .position(|word| *word == w.to_lowercase())
            .unwrap_or(words.len())
    });
    let generic = coverage_terms("attack missile christmas election explosion");
    for topic in [
        "ceasefire",
        "earthquake",
        "election",
        "missile",
        "floods",
        "sanctions",
        "tariffs",
    ] {
        let Some((noun, _)) = tokens.iter().find(|(_, terms)| terms.contains(topic)) else {
            continue;
        };
        let Some((name, keys)) = tokens.iter().find(|(w, keys)| {
            w.starts_with(char::is_uppercase)
                && words.contains(&w.to_lowercase())
                && !keys.is_empty()
                && !keys.contains(topic)
                && keys.is_disjoint(&generic)
        }) else {
            continue;
        };
        let anchor = match keys.first().unwrap().as_str() {
            "kiev" => "kyiv",
            "bruxelles" => "brussels",
            "russia" | "china" | "finland" => keys.first().unwrap(),
            _ => name,
        };
        let topic = if topic == "ceasefire" { "truce" } else { topic };
        return (
            vec![name.to_lowercase(), noun.to_lowercase()],
            vec![anchor.to_lowercase(), topic.into()],
        );
    }
    let alternate = if translated.len() == 2 && translated != words {
        translated.to_vec()
    } else {
        Vec::new()
    };
    (words.to_vec(), alternate)
}

// Keep user-typed searches literal. Automatic queries may accept the
// equivalent spelling or inflection used in another edition.
pub(super) fn matches_query(words: &[String], lower: &str, automatic: bool) -> bool {
    if words
        .iter()
        .all(|w| lower.split(|c: char| !c.is_alphanumeric()).any(|x| x == w))
    {
        return true;
    }
    if !automatic {
        return false;
    }
    let query = coverage_terms(&words.join(" "));
    query.len() == words.len() && query.is_subset(&coverage_terms(lower))
}

fn phase(title: &str) -> Option<i8> {
    let lower = title.to_lowercase();
    let words: TitleTerms = lower
        .split(|c: char| !c.is_alphabetic())
        .map(String::from)
        .collect();
    let has = |list: &str| list.split_whitespace().any(|w| words.contains(w));
    if has("before ahead prima antes avant vor") {
        Some(-1)
    } else if has("during durante pendant während") {
        Some(0)
    } else if has(
        "after ends expires expired ended dopo finita fine scaduta conclusa terminata tras termina après fin nach ende",
    ) {
        Some(1)
    } else {
        None
    }
}

pub(super) fn restricted_outlet(outlet: &str) -> bool {
    if crate::catalogue::personal_outlet(outlet) {
        return true;
    }
    let lower = outlet.to_lowercase().replace('í', "i").replace('ü', "u");
    let normalized: String = lower.chars().filter(|c| c.is_alphanumeric()).collect();
    [
        "lemonde",
        "taz",
        "derspiegel",
        "spiegelde",
        "theindianexpress",
        "indianexpress",
        "derstandard",
        "diewelt",
        "weltde",
        "suddeutschezeitung",
        "suddeutschede",
        "thestraitstimes",
        "straitstimes",
        "elpais",
        "elmundo",
        "ilfattoquotidiano",
        "openonline",
    ]
    .iter()
    .any(|name| normalized.starts_with(name))
        || normalized == "open"
}

pub(super) fn attack(terms: &TitleTerms) -> bool {
    [
        "attack",
        "missile",
        "explosion",
        "drones",
        "drone",
        "raid",
        "strike",
        "bombing",
        "bombs",
        "bombardamenti",
    ]
    .iter()
    .any(|w| terms.contains(*w))
}

fn lead(event: &Event) -> Option<&Source> {
    eligible(event).or_else(|| event.sources.iter().find(|s| !s.social && !s.context_only))
}

fn episode(event: &Event) -> Option<&Source> {
    let source = lead(event)?;
    let keys = coverage_terms(&source.title);
    (keys.contains("ceasefire") && attack(&keys)).then_some(source)
}

fn shared_subject(seed: &Source, terms: &TitleTerms) -> bool {
    let generic = coverage_terms("attack missile christmas ceasefire explosion drones");
    let names: TitleTerms = seed
        .title
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .skip(1)
        .filter(|w| w.starts_with(char::is_uppercase))
        .flat_map(coverage_terms)
        .filter(|w| !generic.contains(w))
        .collect();
    names.is_empty() || !names.is_disjoint(terms)
}

fn days_ago(event: &Event, report: &Source) -> Option<i64> {
    let day = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    Some((day(&event.date)? - day(&report.date)?).num_days())
}

pub(super) fn same_episode(event: &Event, report: &Source) -> bool {
    let Some(seed) = episode(event) else {
        let Some(source) = lead(event) else {
            return false;
        };
        if !crate::markets::compatible_subject(&source.title, &report.title) {
            return false;
        }
        if !report.date.is_empty()
            && report.date != event.date
            && crate::markets::session_sensitive(&source.title)
            && !days_ago(event, report).is_some_and(|days| days.abs() <= 1)
        {
            return false;
        }
        let keys = coverage_terms(&source.title);
        // Repeated local disasters frequently share a country and weather
        // pattern, yet refer to different incidents several days apart.
        return ["landslide", "earthquake", "floods"]
            .iter()
            .find(|hazard| keys.contains(**hazard))
            .is_none_or(|hazard| {
                let terms = coverage_terms(&report.title);
                terms.contains(*hazard)
                    && (keys.len() <= 4 || keys.intersection(&terms).count() >= 4)
                    && days_ago(event, report).is_some_and(|days| days.abs() <= 1)
            });
    };
    // An attack before a truce is not the attack after it. Allow one
    // neighbouring UTC date (midnight, delayed reporting).
    let terms = coverage_terms(&report.title);
    days_ago(event, report).is_some_and(|days| days.abs() <= 1)
        && shared_subject(seed, &terms)
        && attack(&terms)
        && phase(&seed.title).is_none_or(|expected| phase(&report.title) == Some(expected))
}

// Prefer complementary angles over repeated accounts of the same detail.
const REFERENCE: u8 = 64;
const STATEMENT: u8 = 32;
const MEDIATION: u8 = 16;
const DURATION: u8 = 8;
const AGREEMENT: u8 = 4;
const EXTENSION: u8 = 2;
const START: u8 = 1;
// Non-truce stories use separate, mutually exclusive stages.
const DECISION: u8 = 4;
const RESEARCH: u8 = 2;
const PROPOSAL: u8 = 1;

pub(super) fn background(event: &Event, report: &Source) -> Option<u8> {
    let seed = lead(event)?;
    if report.social || report.local_only() {
        return None;
    }
    if report.context_only && report.primary && report.outlet == "GOV.UK" && !report.text.is_empty()
    {
        return history::same_release(seed, report).then_some(STATEMENT);
    }
    if report.context_only && report.outlet == "Wikipedia" {
        return reference::matches(seed, report).then_some(REFERENCE);
    }
    if report.outlet == "NASA" && report.primary {
        return (report.context_only && space::matches(seed, report)).then_some(STATEMENT);
    }
    if !matches!(days_ago(event, report), Some(1..=7)) {
        return None;
    }
    let terms = coverage_terms(&report.title);
    if !coverage_terms(&seed.title).contains("ceasefire") {
        if !history::earlier_step(seed, report) {
            return None;
        }
        // Preserve distinct stages, e.g. an earlier proposal and its approval.
        let decision = coverage_terms(
            "approves signed agreed agreement firmato accordo intesa sentenza ruling regulation ban divieto approvato autorizza",
        );
        let science = coverage_terms(
            "study researchers trial results investigation studio ricerca scoperta estudio etude studie",
        );
        let stage = if !terms.is_disjoint(&decision) {
            DECISION
        } else if !terms.is_disjoint(&science) {
            RESEARCH
        } else {
            PROPOSAL
        };
        return Some(stage);
    }
    let casualties = coverage_terms(
        "killed kills deadly dead injured pounds pummels strikes onslaught morti uccisi sangue bombe bombardano vittime",
    );
    if !history::same_pause(seed, report)
        || attack(&terms)
        || report.title.contains('?')
        || !terms.is_disjoint(&casualties)
    {
        return None;
    }
    let flags = pause_details(&report.title);
    (flags > 0).then_some(flags)
}

fn pause_details(title: &str) -> u8 {
    let lower = title.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let mut flags = 0;
    if words.windows(2).any(|p| {
        (p[0].parse::<u16>().is_ok() || matches!(p[0], "two" | "due" | "dos" | "deux" | "zwei"))
            && matches!(
                p[1],
                "hour"
                    | "hours"
                    | "ore"
                    | "giorni"
                    | "day"
                    | "days"
                    | "horas"
                    | "heures"
                    | "stunden"
                    | "días"
                    | "tage"
            )
    }) {
        flags |= DURATION;
    }
    for (flag, labels) in [
        (
            MEDIATION,
            "brokered mediated mediata mediazione mediato mediación vermittlung",
        ),
        (
            AGREEMENT,
            "signed agreed agreement announces announced accordo intesa firmata annunciata firmato acuerdo pactan",
        ),
        (
            EXTENSION,
            "extending extension extend proroga estensione talks negotiations prorogare",
        ),
        (
            START,
            "begin begins holds holding iniziata scatta vigore regge starts started entra",
        ),
    ] {
        if labels.split_whitespace().any(|w| words.contains(&w)) {
            flags |= flag;
        }
    }
    flags
}

// Questions point the writer to candidate passages without asserting
// that a proposal took effect, or that a reported duration was observed.
pub(crate) fn reading_questions(title: &str) -> Vec<&'static str> {
    if !coverage_terms(title).contains("ceasefire") {
        return vec!["What earlier step helps explain the change?"];
    }
    let flags = pause_details(title);
    let mut hints = vec![];
    if flags & MEDIATION != 0 {
        hints.push("Who mediated the pause?");
    }
    if flags & DURATION != 0 {
        hints.push("What exact duration is reported, in hours or days?");
    }
    if flags & (AGREEMENT | START) != 0 {
        hints.push("What was announced or took effect?");
    }
    if flags & EXTENSION != 0 {
        hints.push("Was an extension requested or agreed?");
    }
    if hints.is_empty() {
        hints.push("Which terms and dates were announced, and what was only proposed?");
    }
    hints
}

pub(super) fn related(event: &Event, seeds: &[Headline], report: &Source) -> bool {
    if report.outlet == "NASA" && report.primary {
        return lead(event).is_some_and(|s| space::matches(s, report));
    }
    if report.context_only {
        background(event, report).is_some()
    } else {
        relevance(seeds, report).is_some() && same_episode(event, report)
    }
}

pub(super) fn balanced_news(
    event: &Event,
    source: &Source,
    references: &[Source],
    native: Vec<Source>,
    english: Vec<Source>,
) -> Vec<Source> {
    let seeds = [(source.lang.clone(), coverage_terms(&source.title))];
    let mut hits = Vec::new();
    let mut context = Vec::new();
    let mut native = native.into_iter();
    let mut english = english.into_iter();
    let mut seen = Vec::new();
    while native.len() + english.len() > 0 {
        for mut report in [english.next(), native.next()].into_iter().flatten() {
            if report.outlet.eq_ignore_ascii_case(&source.outlet) {
                continue;
            }
            if let Some(score) = background(event, &report) {
                report.context_only = true;
                context.push((score, report));
                continue;
            }
            if !related(event, &seeds, &report) {
                continue;
            }
            let mut terms = title_terms(&report.title);
            terms.retain(|w| !matches!(w.as_str(), "city" | "shortly" | "reportedly"));
            if seen.iter().any(|old| repeated_headline(old, &terms)) {
                continue;
            }
            seen.push(terms);
            hits.push(report);
        }
    }
    if episode(event).is_some() {
        // Prefer reporting of precise timing, attributed warnings and
        // concrete effects. A second unrelated incident adds no value.
        hits.sort_by_cached_key(|r| {
            let lower = r.title.to_lowercase();
            let multiple = lower.contains('?')
                || [
                    " while ",
                    " meanwhile ",
                    " | ",
                    ". ",
                    " intanto ",
                    " mentre ",
                ]
                .iter()
                .any(|marker| lower.contains(marker));
            let terms = coverage_terms(&lower);
            let detail = [
                "hour",
                "minutes",
                "minuti",
                "warns",
                "warning",
                "allarme",
                "ballistic",
                "injured",
                "water",
                "supply",
                "electricity",
            ]
            .iter()
            .filter(|word| terms.contains(**word))
            .count();
            (multiple, std::cmp::Reverse(detail))
        });
    }
    let selected = select_news(source, references, hits);
    with_background(selected, context)
}

pub(super) fn with_background(
    mut selected: Vec<Source>,
    mut context: Vec<(u8, Source)>,
) -> Vec<Source> {
    let mut outlets: std::collections::HashSet<_> =
        selected.iter().map(|r| r.outlet.to_lowercase()).collect();
    let mut covered = 0u8;
    for _ in 0..4 {
        let Some((index, _)) = context
            .iter()
            .enumerate()
            .filter(|(_, (_, r))| !outlets.contains(&r.outlet.to_lowercase()))
            .max_by_key(|(_, (flags, r))| {
                (
                    flags & !covered & (STATEMENT | MEDIATION | DURATION),
                    flags & !covered & DURATION != 0
                        && r.title
                            .split(|c: char| !c.is_alphanumeric())
                            .any(|w| w.parse::<u16>().is_ok()),
                    flags & !covered,
                    !r.text.is_empty(),
                    std::cmp::Reverse(r.title.len()),
                )
            })
        else {
            break;
        };
        let (flags, report) = context.remove(index);
        if flags & !covered == 0 {
            break;
        }
        covered |= flags;
        outlets.insert(report.outlet.to_lowercase());
        selected.push(report);
    }
    selected
}

// A shared multiword name is a single subject, not three independent
// corroborating details. Likewise two unrelated spending announcements
// can share the administration, currency and scale of the budget.
pub(super) fn subject_only(
    keys: &TitleTerms,
    terms: &TitleTerms,
    title: &str,
    hits: usize,
) -> bool {
    if keys.len() < 5 || hits < 3 {
        return false;
    }
    let units = [
        "million",
        "millions",
        "millones",
        "milioni",
        "milliards",
        "billion",
        "billions",
        "euros",
        "euro",
    ];
    if units
        .iter()
        .any(|w| keys.contains(*w) && terms.contains(*w))
        && keys
            .intersection(terms)
            .filter(|word| {
                !units.contains(&word.as_str())
                    && !matches!(word.as_str(), "government" | "approves")
            })
            .count()
            < 2
    {
        return true;
    }
    if hits != 3 {
        return false;
    }
    let tokens: Vec<_> = title
        .split_whitespace()
        .filter(|w| !matches!(*w, "de" | "di" | "von" | "del" | "van"))
        .collect();
    if keys.len() >= 9 {
        let named: TitleTerms = tokens
            .iter()
            .filter(|w| w.starts_with(char::is_uppercase))
            .flat_map(|w| coverage_terms(w))
            .collect();
        if named.intersection(keys).count() == hits {
            return true;
        }
    }
    tokens.windows(3).any(|group| {
        group.iter().all(|w| w.starts_with(char::is_uppercase))
            && coverage_terms(&group.join(" ")).intersection(keys).count() == hits
    })
}
