use super::*;

// Only the already eligible public headline and its local translation
// reach this function. One extra request shares the original deadline.
pub(super) fn queries(
    source: &Source,
    words: &[String],
    translated: &[String],
) -> (Vec<String>, Vec<String>) {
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

fn attack(terms: &TitleTerms) -> bool {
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

// Earlier reporting on the pause can explain its duration or negotiations.
// Never count those headlines as descriptions of the attack itself.
fn background(event: &Event, report: &Source) -> Option<usize> {
    let seed = episode(event)?;
    if !matches!(days_ago(event, report), Some(1..=4)) {
        return None;
    }
    let terms = coverage_terms(&report.title);
    let violence = coverage_terms(
        "killed kills deadly dead injured pounds pummels strikes onslaught morti uccisi sangue bombe bombardano vittime",
    );
    if !terms.contains("ceasefire")
        || attack(&terms)
        || !shared_subject(seed, &terms)
        || !terms.is_disjoint(&violence)
    {
        return None;
    }
    let duration = report
        .title
        .split(|c: char| !c.is_alphanumeric())
        .any(|term| term.parse::<u16>().is_ok())
        && report
            .title
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| {
                matches!(
                    w,
                    "hour" | "hours" | "ore" | "giorni" | "days" | "horas" | "heures" | "stunden"
                )
            });

    let talks = !terms.is_disjoint(&coverage_terms(
        "extending extension extend proroga estensione talks negotiations",
    ));
    let begins = !terms.is_disjoint(&coverage_terms(
        "begin begins holds holding iniziata scatta vigore regge",
    ));
    (duration || talks || begins)
        .then_some(usize::from(duration) * 3 + usize::from(talks) * 2 + usize::from(begins))
}

pub(super) fn related(event: &Event, seeds: &[Headline], report: &Source) -> bool {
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
    let mut selected = select_news(source, references, hits);
    context.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    if !selected.is_empty() && !context.is_empty() {
        let mut durations = false;
        let mut outlets: std::collections::HashSet<_> =
            selected.iter().map(|r| r.outlet.to_lowercase()).collect();
        selected.extend(
            context
                .into_iter()
                .filter(|(score, r)| {
                    if (*score >= 4 && durations) || !outlets.insert(r.outlet.to_lowercase()) {
                        return false;
                    }
                    durations |= *score >= 4;
                    true
                })
                .map(|(_, r)| r)
                .take(2),
        );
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
