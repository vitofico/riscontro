//! Group an edition *after* reader source selection. A group is navigation,
//! never a new evidence identity, an alias, or proof of independent agreement.
use crate::types::{Event, Source};
mod returns;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct Episode {
    pub key: String,
    pub step: String,
    // 0 is additional coverage, 1 a development, 2 the defining event.
    pub rank: u8,
}

impl Episode {
    pub(crate) fn same_report(&self) -> bool {
        self.key.starts_with("semantic-")
    }
}

// Recompute keys from visible reports only. A single surviving report
// never exposes a hidden connection to another publisher.
pub(crate) fn mark_repeats(events: &mut [Event], members: &[usize]) {
    if members.len() < 2 {
        return;
    }
    let anchor = members.iter().map(|&i| &events[i].id).min().unwrap();
    let key = format!("semantic-{}", crate::live::digest(anchor));
    for &i in members {
        events[i].episode = Some(Episode {
            key: key.clone(),
            step: "report".into(),
            rank: 2,
        });
    }
}

fn fold(s: &str) -> String {
    crate::live::normalized_title(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn has(text: &str, choices: &str) -> bool {
    scan(text, choices, b'|', true)
}
fn stem(text: &str, stems: &str) -> bool {
    scan(text, stems, b' ', false)
}
// Most patterns share no first byte with any word of a headline. Skip those
// before searching, since every edition checks hundreds of them per story.
fn scan(text: &str, choices: &str, by: u8, whole: bool) -> bool {
    let t = text.as_bytes();
    let mut initials = [false; 256];
    let mut start = true;
    for &b in t {
        initials[b as usize] |= start;
        start = b == b' ';
    }
    choices.as_bytes().split(|b| *b == by).any(|p| {
        p.first().is_some_and(|&first| initials[first as usize])
            && (0..t.len()).any(|i| {
                t[i] == p[0]
                    && (i == 0 || t[i - 1] == b' ')
                    && t[i..].starts_with(p)
                    && (!whole || t.get(i + p.len()).is_none_or(|b| *b == b' '))
            })
    })
}
const US: &str = "usa|us|eeuu|ee uu|trump|washington|estados unidos|etats unis|stati uniti|united states|american|americani|estadounidense";
const FORCE: &str = "attack attacc atac ataqu attaqu angriff luftangriff einschlag militarschlag schlag strike struck bomb raid invasion invad warship militar militair krieg guerra raket missile misil dron drohn eskalation escalation offensiv angegriffen greif";
const RESPONSE: &str = "condemn condann condena condamn verurteilt denounc";
const ARREST: &str =
    "arrest detain fermato fermata festgenomm festnahme detenido detenida interpell";
// Countries in order of preference, with the forms that the shared table does
// not use to locate an incident.
const PLACE: &[(&str, &str)] = &[
    (
        "cuba",
        "kubas|habana|havana|havanna|havane|avana|cubano|cubani|cubana|cuban|cubans|cubanos|kubanischen",
    ),
    (
        "serbia",
        "serbiens|serba|serbian|serbo|serbischer|serbischen",
    ),
    ("cameroon", "yaounde"),
    ("nigeria", "nigerien|nigerian|nigeriana"),
    ("lebanon", "beirut|beyrouth"),
    ("france", "francais|french"),
    ("germany", ""),
    ("italy", ""),
    ("spain", ""),
    ("portugal", ""),
    ("mexico", ""),
    ("ecuador", ""),
    ("nepal", ""),
    ("brazil", ""),
    ("poland", ""),
    ("colombia", ""),
    ("bangladesh", "bangladeshi"),
    ("india", ""),
    ("pakistan", ""),
    ("tunisia", ""),
    ("venezuela", ""),
    ("panama", ""),
    ("haiti", ""),
    ("greece", ""),
    ("chile", "chili"),
    ("argentina", ""),
    ("romania", ""),
    ("hungary", ""),
    ("peru", ""),
    ("usa", ""),
];
// Every country named in the text, in the order above.
fn places(text: &str) -> impl Iterator<Item = &'static str> {
    static NAMES: std::sync::LazyLock<Vec<&str>> = std::sync::LazyLock::new(|| {
        PLACE
            .iter()
            .map(|(country, _)| crate::live::places::names(country))
            .collect()
    });
    PLACE
        .iter()
        .zip(NAMES.iter())
        .filter(move |((_, extra), names)| has(text, names) || has(text, extra))
        .map(|((country, _), _)| *country)
}
fn place(h: &str, b: &str) -> Option<&'static str> {
    [h, b].into_iter().find_map(|text| places(text).next())
}
// Never turn a country, politician or an entire war into a single event.
// A strike needs a burst of independent headlines with the same counterpart.
fn strike_target(h: &str, b: &str) -> Option<(&'static str, &'static str)> {
    [h, b].into_iter().find_map(|t| {
        places(t).find_map(|country| {
            let actor = match country {
                "lebanon" => "israel|israele|israeli|israelische|israels|israeliens|israelies|idf",
                "cuba" | "venezuela" | "panama" | "haiti" | "mexico" => US,
                _ => return None,
            };
            Some((country, actor))
        })
    })
}

struct Match {
    family: String,
    step: String,
    rank: u8,
    strong: bool,
}
fn number(h: &str) -> Option<String> {
    let words = h.split_whitespace().collect::<Vec<_>>();
    (0..words.len()).find_map(|i| value(&words[i..]))
}
// Read the first word. The next one tells the Spanish and French numbers
// from the English "once" and the month in "Sept 11".
fn value(words: &[&str]) -> Option<String> {
    let next = words.get(1).copied().unwrap_or_default();
    let n = match *words.first()? {
        "two" | "zwei" | "deux" | "due" | "dos" => 2,
        "three" | "drei" | "trois" | "tre" | "tres" => 3,
        "four" | "vier" | "quatre" | "quattro" | "cuatro" => 4,
        "five" | "funf" | "cinq" | "cinque" | "cinco" => 5,
        "six" | "sechs" | "sei" | "seis" => 6,
        "sept" if next.starts_with(|c: char| c.is_ascii_digit()) => return None,
        "seven" | "sieben" | "sept" | "sette" | "siete" => 7,
        "eight" | "acht" | "huit" | "otto" | "ocho" => 8,
        "nine" | "neuf" | "neun" | "nove" | "nueve" => 9,
        "ten" | "zehn" | "dix" | "dieci" | "diez" => 10,
        "once" if !stem(next, "muert fallecid herid person victimas") => return None,
        "eleven" | "elf" | "onze" | "undici" | "once" => 11,
        "twelve" | "zwolf" | "douze" | "dodici" | "doce" => 12,
        word => word.parse::<u16>().ok().filter(|n| *n < 1900)?,
    };
    Some(n.to_string())
}

// Use the number next to the outcome, or one word away as in "12 people
// killed". A time, year or aircraft model elsewhere in the headline does
// not identify a new casualty count.
fn casualty_count(h: &str) -> Option<String> {
    let words = h.split_whitespace().collect::<Vec<_>>();
    let outcome = |w: &str| {
        stem(
            w,
            "dead death killed getotet mort muert tot deces vittim injur wound ferit herid bless verletzt",
        )
    };
    let victim = |w: &str| {
        stem(
            w,
            "people person menschen soldier soldat soldad child kinder bambin nino enfant worker lavorator operai trabajador obrer travailleur ouvrier arbeiter",
        )
    };
    (0..words.len()).find_map(|i| match &words[i..] {
        [_, next, ..] if outcome(next) => value(&words[i..]),
        [first, rest @ ..] if outcome(first) || *first == "kills" => value(rest),
        [_, noun, next, ..] if victim(noun) && outcome(next) => value(&words[i..]),
        _ => None,
    })
}
pub(crate) fn mentions_toll(title: &str) -> bool {
    casualty_count(&fold(title)).is_some()
}

// A "political earthquake" is not an incident.
fn quake(h: &str) -> bool {
    const WORDS: &str = "earthquake terremoto erdbeben seisme";
    const FIGURE: &str = "political politico politique politisch";
    let words = h.split(' ').collect::<Vec<_>>();
    stem(h, WORDS)
        && !words.windows(2).any(|w| {
            stem(w[0], WORDS) && stem(w[1], FIGURE) || stem(w[0], FIGURE) && stem(w[1], WORDS)
        })
}

fn classify(s: &Source) -> Option<Match> {
    if !crate::research::searchable(s) || s.retrospective || s.clipped_title {
        return None;
    }
    let h = fold(&s.title);
    let b = fold(&s.text.chars().take(360).collect::<String>());
    let both = format!("{h} {b}");
    let hit = |words| has(&h, words);
    let about = |words| has(&both, words);
    let any = |words| stem(&h, words);
    let make = |family: String, step: &str, rank: u8, strong: bool| {
        Some(Match {
            family,
            step: step.to_owned(),
            rank,
            strong,
        })
    };
    let injury = stem(&both, "injur wound ferit herid bless verletzt");
    let arrest = stem(&both, ARREST) || hit("un fermo");
    let death = any("morto morti morts dead death killed kills muert deces tote tot found trovata");
    let count = || {
        casualty_count(&h)
            .or_else(|| number(&h))
            .or_else(|| casualty_count(&b))
            .unwrap_or_default()
    };
    if any("stampede bousculade calca estampida massenpanik gedrange aglomeracion")
        || hit("crowd crush")
    {
        let country = place(&h, &b)?;
        if !stem(&both, "concert concierto konzert rapper")
            || (place(&h, "").is_some()
                && place(&b, "").is_some_and(|p| p != country)
                && !stem(&h, "concert concierto konzert rapper"))
        {
            return None;
        }
        let step = if arrest {
            "arrest".into()
        } else {
            format!("toll-{}", count())
        };
        return make(
            format!("crowd-{country}"),
            &step,
            if arrest { 1 } else { 2 },
            true,
        );
    }
    let handover = hit("passaggio dei poteri|handover of power");
    if (handover
        || (stem(&both, "presiden prasiden")
            && (any(
                "wahl prasidentenwahl vote presidencial presidential presidenzial presidentiell elected elects eletto trionf elezion election eleccion sieg vince gana gratul vot gewinn favor wahlsieg",
            ) || hit("elu president|elue presidente|nouveau president|neuer prasident")
                || stem(&b, "election elezioni wahl urne voto scrutin"))))
        && !any("parliamentary parlamentari legislative")
        && !any(FORCE)
        && let Some(country) = place(&h, &b)
    {
        let (step, rank) = if arrest {
            ("arrest", 1)
        } else if any("gratul congrat felicit") {
            ("reaction", 1)
        } else if hit(
            "declares victory|claims victory|rivendica la vittoria|reivindica la victoria",
        ) {
            ("claim", 1)
        } else if about(
            "early results|preliminary|primi risultati|ersten ergebnissen|premiers resultats|primeros resultados|proiezioni|prognose|projection",
        ) {
            ("projection", 1)
        } else if any(
            "gewinn wins elected elects eletto elu trionf gana sieg vince arrasa wahlsieg landslide",
        ) {
            ("result", 2)
        } else if hit("seggi aperti|polls open|ha iniziato|hat begonnen|vota") {
            ("voting", 1)
        } else if hit("runoff|ballottaggio|stichwahl|second tour") {
            ("runoff", 1)
        } else if any("favor set") {
            ("forecast", 1)
        } else {
            ("coverage", 0)
        };
        return make(format!("vote-{country}"), step, rank, rank > 0);
    }
    if let Some((country, actor)) = strike_target(&h, &b)
        && (hit(actor) || !quake(&h))
    {
        let core = any(FORCE);
        let strong = core && hit(actor);
        let hazard = any(
            "anniversar jahrestag healthcare medicin farmac covid history detiene weihnachten",
        ) || hit(
            "mental health|gasversorgung|chi comanda|decadas|anni di tensioni|revolution|years ago|anni fa",
        ) || about(
            "chemical reaction|chemical fire|gas leak|shoe factory|industrial accident|fuga di gas",
        ) || (hit("beirut|beyrouth")
            && (any("blast explosion dementier denies") || !core))
            || hit(
                "cuba attacks|cuba strikes|cuba bombs|cuba ataca estados unidos|cuba attacca gli stati uniti",
            );
        if hazard || hit("drug|salute mentale") {
            return None;
        }
        let travel = any("flight vuelos voli sorvoli lufthansa airspace fluge flugverbot")
            || hit("allerta viaggi");
        let celebration = (any("celebra festegg exilio esuli diaspora") || hit("festa"))
            && (any("diaspora esuli exilio exile") || hit("miami|little havana|little avana"));
        let warning = any(
            "lawmakers politicians congress congresso politiker republicans democrats parlamentari elus legisladores",
        ) && any("warn avvert oppon oppos rechazan");
        let protection = about(
            "shelter in place|evacuate|evacuation order|ordine di evacuazione|ripararsi|restare in casa|mise a l abri|refugiarse|schutz suchen",
        );
        let reopening = travel
            && any("reopen resume riprend riapr reanuda reabre reprend rouvr wiederaufnahme");
        let truce = any("ceasefire tregua waffenruhe")
            || hit("cessate il fuoco|cessez le feu|alto el fuego");
        let diplomatic_break = hit(actor)
            && !hit("not|no|non|ne|nicht|if|se|si|wenn|could|may|podria|potrebbe")
            && hit(
                "rompe relaciones|rompe sus relaciones|rompe le relazioni|rompiamo le relazioni|rompiamo relazioni|rompe i rapporti|rompe relazioni|cuts ties|severs ties|cuts diplomatic ties|severs diplomatic ties|rompt ses relations|bricht diplomatische beziehungen",
            );
        // A live headline may quote another speaker in a separate sentence.
        // Keep negation attached to the order it actually modifies.
        let expulsion = hit(actor) && any("diplomat") && s.title.split(['.', ';', '!', '?']).any(|sentence| {
            let clause = fold(sentence);
            has(&clause, "orders us diplomats out|orders american diplomats out|orders israeli diplomats out|caccia i diplomatici|espelle i diplomatici|expels diplomats|expels us diplomats|expulsa a los diplomaticos|expulse les diplomates")
                && !has(&clause, "not|non|ne|nicht|if|se|si|wenn|could|may|podria|potrebbe|no expulsa|denies|niega|smentisce")
        });
        let ancillary = diplomatic_break
            || expulsion
            || protection
            || truce
            || any(
                "solidar tension crisi amenaza minacc droht eskalation contrattacco ultimatum aggressore guerra",
            )
            || about("diaz canel|contrattacco")
            || hit(
                "diaspora|impatto|esuli|fate scorta|derecho internacional|batalla|diaz canel|us armee|us drohgebarden|allerta|emergenza",
            )
            || (hit(actor)
                && place(&h, "") == Some(country)
                && (any(
                    "pression crisi pressure intervention operaz operacion regime tension liber provok colpisce contro agresion",
                ) || about("nave da guerra|warship|strike|attacco|tensione|invasione")));
        if !(core || travel || celebration || warning || ancillary || stem(&b, FORCE)) {
            return None;
        }
        let (step, rank) = if diplomatic_break {
            ("diplomatic-break", 1)
        } else if expulsion {
            ("diplomat-expulsion", 1)
        } else if protection {
            ("shelter", 1)
        } else if truce {
            if any("violat broken rompe bricht rotto") {
                ("truce-broken", 1)
            } else if any("propos fordert chiede calls") {
                ("truce-proposal", 1)
            } else {
                ("truce", 1)
            }
        } else if reopening {
            ("reopening", 1)
        } else if celebration {
            ("diaspora", 1)
        } else if travel && any("stop raccomanda divieto ban sperr") {
            ("airspace", 1)
        } else if travel {
            ("flights", 1)
        } else if warning {
            ("opposition", 1)
        } else if any("factcheck bufala fake") || hit("non mostra|not from|no corresponde") {
            ("verification", 1)
        } else if (hit("if|wenn|se|si responde|si hay") && !hit("as if|come se|als wenn"))
            || about("si hay respuesta|se reagiranno|if they retaliate")
        {
            ("conditional", 1)
        } else if any("reacts reazioni reacciones") {
            ("reactions", 1)
        } else if any(RESPONSE) && hit("kremlin|russia|mosca|russland|cremlino|rusia") {
            ("russia", 1)
        } else if any(RESPONSE)
            || hit(
                "violation of international law|violazione del diritto internazionale|violacion del derecho internacional",
            )
        {
            ("reaction", 0)
        } else if any("smentisc dementier denies desmiente niega dement") {
            ("denial", 1)
        } else if any("dead deaths kills killed muertos morti vittime tote morts") {
            ("deaths", 1)
        } else if injury && any("ferit herid bless verletzt injur wound") && !hit("no injuries") {
            ("injuries", 1)
        } else if hit("diaz canel|diaz-canel")
            || any("resistance resistenza rendicion kapitulation")
        {
            ("response", 1)
        } else if any(
            "why perche comment analyse analysis analisis opinion illegal ilegal illegale kommentar legittimo",
        ) || hit("cosa sappiamo|what we know|was wir wissen")
        {
            ("analysis", 0)
        } else if hit("precision|attacco di precisione|ataque de precision|prazisionsangriff")
            && core
            && strong
        {
            ("strike", 2)
        } else if any("warn minacc droht amenaza threat possible weighs") {
            ("warning", 1)
        } else if any("distrutt eliminati zerstort destroyed destruido") {
            ("damage", 1)
        } else if any("images immagini foto photo bilder testimoni racconti") {
            ("witness", 0)
        } else if core
            && hit(actor)
            && !any(
                "protest voices critic festegg testimon accuse accusa condanna giustifi justif rechtfertig opina strategy",
            )
        {
            ("strike", 2)
        } else {
            ("coverage", 0)
        };
        return make(format!("strike-{country}"), step, rank, strong);
    }
    other(s, &h, &both, arrest, death, injury).or_else(|| returns::candidate(&h, &both))
}

// For smaller incidents require a specific named anchor, plus an action.
// Use the original capitalization before normalization.
fn other(
    s: &Source,
    h: &str,
    both: &str,
    arrest: bool,
    death: bool,
    injury: bool,
) -> Option<Match> {
    let kind = if stem(
        h,
        "collapse croll einsturz eingesturzt hauseinsturz effondrement derrumbe",
    ) && (has(h, "house collapse")
        || stem(
            both,
            "edificio condominio building immeuble wohnhaus hauseinsturz mehrfamilienhaus eingesturzt",
        )) {
        "collapse"
    } else if stem(h, "shooting sparatoria tiroteo fusillade schiesserei") {
        "shooting"
    } else if stem(h, "helicopter elicott hubschrauber helicopte")
        && stem(both, "crash precipit accidente absturz")
    {
        "helicopter"
    } else if stem(h, "acquisisc rileva acquires acquiert compra ubernimmt") {
        "acquisition"
    } else if stem(h, "cabinovia gondola telecabine") && stem(h, "blocca stuck panne") {
        "lift"
    } else if quake(h) {
        "quake"
    } else if stem(h, "charges accusa inculp imputa klagt")
        && stem(both, "chip puces export commerc trasfer")
    {
        "prosecution"
    } else if stem(h, "boot boat nave barco") && stem(h, "capsiz accident naufrag") {
        "vessel"
    } else {
        return None;
    };
    let mut names = BTreeSet::new();
    for token in s.title.split(|c: char| !c.is_alphabetic()) {
        if token.chars().count() < 4 || !token.starts_with(char::is_uppercase) {
            continue;
        }
        let name = fold(token);
        if stem(
            &name,
            "collapse search crash shooting helicopter toter anwohner einsturz suche mehrfamilienhaus nach angriff morte morto tempo nuova accidente germania allemagne building person injured wounded killed police manhunt death fire mehrere house haus menschen three four five seven boat arrested unfall corte",
        ) {
            continue;
        }
        names.insert(name);
    }
    let anchor = match kind {
        // Crete is more precise than the country around it.
        "quake" if has(h, "creta|kreta|crete") => Some("crete".to_string()),
        // Any country of the shared table can have an earthquake.
        "quake" => [h, both]
            .into_iter()
            .find_map(|text| {
                places(text).next().or_else(|| {
                    crate::live::places::countries()
                        .find(|(_, names)| has(text, names))
                        .map(|(country, _)| country)
                })
            })
            .map(str::to_owned),
        "helicopter" | "vessel" => place(h, both).map(str::to_owned),
        "shooting" if has(h, "sikh|gurdwara") && has(h, "california|kalifornien|californie") => {
            Some("california-sikh".to_string())
        }
        "shooting" => None,
        "acquisition" => {
            (names.len() >= 2).then(|| names.into_iter().collect::<Vec<_>>().join("-"))
        }
        "prosecution" => names.into_iter().find(|n| {
            !has(
                n,
                "singapore|singapur|singapour|nvidia|chips|puces|chine|china",
            )
        }),
        _ => names.into_iter().find(|n| {
            !stem(
                n,
                "germania italia francia spagna german espana france germany deutschland",
            )
        }),
    }?;
    // A quake headline often starts with the magnitude, which is not a toll.
    let count = if kind == "quake" {
        casualty_count(h)
    } else {
        number(h)
    }
    .unwrap_or_default();
    let step = if arrest {
        "arrest".into()
    } else if kind == "collapse"
        && stem(h, "anwohner testimoni witness temoins")
        && !death
        && !injury
    {
        "witness".into()
    } else if death || injury {
        format!("{}-{count}", if death { "death" } else { "injury" })
    } else if stem(h, "suche search ricerca busqueda recherches") {
        "search".into()
    } else {
        "report".into()
    };
    Some(Match {
        family: format!("{kind}-{anchor}"),
        rank: match step.as_str() {
            "witness" => 0,
            "arrest" | "search" => 1,
            _ => 2,
        },
        step,
        strong: true,
    })
}

pub fn annotate(events: &mut [Event]) {
    // Restore only intact, visible hints after reader filtering. Explicit
    // incident and correction rules below take precedence.
    let mut hints = BTreeMap::<String, Vec<usize>>::new();
    for (i, event) in events.iter_mut().enumerate() {
        if let Some(hint) = event.episode.take()
            && hint.same_report()
            && matches!(event.sources.as_slice(), [s] if crate::research::searchable(s))
        {
            hints.entry(hint.key).or_default().push(i);
        }
    }
    let mut groups = BTreeMap::<String, Vec<_>>::new();
    for (i, e) in events.iter_mut().enumerate() {
        let Some(day) = chrono::NaiveDate::parse_from_str(&e.date, "%Y-%m-%d").ok() else {
            continue;
        };
        let Some(s) = e.sources.first() else { continue };
        let Some(mut item) = classify(s) else {
            continue;
        };
        // Keep revised tolls, denials, corrections and arrests independently reachable.
        let h = fold(&s.title);
        if stem(
            &h,
            "correction rettifica correctiv correccion korrektur dementi smentit retract",
        ) || e.claims.iter().any(|c| c.kind == "correction")
        {
            item.step = format!("correction-{}-{}", e.id, e.version);
            item.rank = 2;
        } else if matches!(item.step.as_str(), "deaths" | "injuries")
            && let Some(n) = casualty_count(&h)
        {
            item.step.push_str(&format!("-{n}"));
        }
        groups
            .entry(item.family.clone())
            .or_default()
            .push((day, i, item));
    }
    let returns = groups
        .extract_if(.., |family, _| family.starts_with("return-"))
        .collect::<Vec<_>>();
    for (_, members) in returns {
        for member in returns::resolve(members, events) {
            groups
                .entry(member.2.family.clone())
                .or_default()
                .push(member);
        }
    }
    for (family, mut members) in groups {
        members.sort_by_key(|t| t.0);
        let mut group = &members[..];
        while let Some((day, _, _)) = group.first() {
            let n = group.partition_point(|(date, _, _)| (*date - *day).num_days() <= 2);
            let batch = &group[..n];
            group = &group[n..];
            let strong = batch
                .iter()
                .filter(|(_, _, m)| m.strong)
                .map(|(_, i, _)| events[*i].sources[0].outlet.to_lowercase())
                .collect::<BTreeSet<_>>();
            let required = if family.starts_with("strike-") { 3 } else { 2 };
            if strong.len() < required || family.starts_with("strike-") && n < 6 {
                continue;
            }
            let key = format!("{family}-{day}");
            for (_, i, m) in batch {
                events[*i].episode = Some(Episode {
                    key: key.clone(),
                    step: m.step.clone(),
                    rank: m.rank,
                })
            }
        }
    }
    for mut members in hints.into_values() {
        members.retain(|&i| events[i].episode.is_none());
        mark_repeats(events, &members);
    }
}

pub fn context(event: &Event, events: &[Event]) -> Vec<Event> {
    let Some(episode) = &event.episode else {
        return events
            .iter()
            .filter(|e| event.timeline.contains(&e.id))
            .take(8)
            .cloned()
            .collect();
    };
    let mut candidates = events
        .iter()
        .filter(|e| {
            e.id != event.id
                && e.episode.as_ref().is_some_and(|x| x.key == episode.key)
                && e.sources.iter().all(crate::research::searchable)
                && !e.sources.is_empty()
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|e| {
        let s = &e.sources[0];
        (
            !e.episode.as_ref().unwrap().step.starts_with("correction"),
            s.text.is_empty(),
            std::cmp::Reverse(&e.date),
            std::cmp::Reverse(&s.published_at),
            &e.id,
        )
    });
    // A repeat supplies one alternative account for verification.
    if episode.same_report() {
        return candidates.into_iter().take(1).cloned().collect();
    }
    let mut seen = BTreeSet::from([episode.step.as_str()]);
    let origin = |s: &Source| {
        if s.origin.is_empty() || s.origin == "unknown" {
            s.outlet.to_lowercase()
        } else {
            s.origin.to_lowercase()
        }
    };
    let mut origins = event.sources.iter().map(&origin).collect::<BTreeSet<_>>();
    let mut outlets = event
        .sources
        .iter()
        .map(|s| s.outlet.to_lowercase())
        .collect::<BTreeSet<_>>();
    let mut selected = Vec::new();
    // Diversify within each priority. An unused outlet's commentary must
    // never displace a correction or a concrete update from a familiar desk.
    for rank in [2, 1, 0] {
        for diverse in [true, false] {
            for e in &candidates {
                let item = e.episode.as_ref().unwrap();
                if item.rank != rank || seen.contains(item.step.as_str()) {
                    continue;
                }
                let outlet = e.sources[0].outlet.to_lowercase();
                let source = origin(&e.sources[0]);
                if diverse
                    && (outlets.contains(&outlet) || origins.contains(&source))
                    && !item.step.starts_with("correction")
                {
                    continue;
                }
                seen.insert(&item.step);
                outlets.insert(outlet);
                origins.insert(source);
                selected.push((*e).clone());
                if selected.len() == 8 {
                    return selected;
                }
            }
        }
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patterns_match_whole_words_or_prefixes() {
        assert!(has("us strikes iran", "eeuu|us"));
        assert!(has("strikes on ee uu", "ee uu|us"));
        assert!(!has("russia strikes", "us|strike"));
        assert!(stem("russia strikes", "attack strike"));
        assert!(!stem("counterstrike", "strike"));
        assert!(!has("", "us") && !stem("", "us"));
    }
    fn event(id: &str, title: &str) -> Event {
        Event {
            id: id.into(),
            date: "2026-03-01".into(),
            sources: vec![Source {
                id: id.into(),
                title: title.into(),
                lang: "en".into(),
                outlet: id.into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    #[test]
    fn denied_entry_requires_name_place_and_two_visible_outlets() {
        let mut rows = [
            event("a", "Former minister Lena Rivera denied entry to Italy"),
            event("b", "Italia, ex premier Lena Rivera respinta al rientro"),
            event("c", "Protests over Rivera's return to Italy"),
            event("d", "Italy: former minister Nina Rivera denied entry"),
            event("e", "Leader Lena Rivera denied entry to France"),
            event("f", "Italy: Lena Rivera discusses the budget"),
            event("g", "Lena Rivera plans a return to Italy"),
            event(
                "h",
                "Former minister Lena Rivera may be denied entry to Italy",
            ),
            event("i", "Italy: 12 killed in protests over Rivera's return"),
        ];
        rows[6].date = "2026-02-25".into();
        annotate(&mut rows);
        for (i, step) in [
            (0, "entry-denied"),
            (1, "entry-denied"),
            (2, "unrest"),
            (7, "background"),
            (8, "unrest-12"),
        ] {
            assert_eq!(rows[i].episode.as_ref().unwrap().step, step);
        }
        assert!(rows[3..7].iter().all(|e| e.episode.is_none()));
        assert_eq!(
            rows[0].episode.as_ref().unwrap().key,
            rows[2].episode.as_ref().unwrap().key
        );
        rows[1].sources[0].outlet = "A".into();
        annotate(&mut rows);
        assert!(rows.iter().all(|e| e.episode.is_none()));
        rows[1].sources[0].outlet = "B".into();
        rows[1].sources[0].local_only = true;
        annotate(&mut rows);
        assert!(rows.iter().all(|e| e.episode.is_none()));
    }

    #[test]
    fn search_is_a_development_of_the_collapse() {
        let mut rows = [
            event("a", "House collapse in Riverton kills two"),
            event("b", "Riverton: Search after building collapse"),
        ];
        annotate(&mut rows);
        assert_eq!(rows[0].episode.as_ref().unwrap().rank, 2);
        assert_eq!(rows[1].episode.as_ref().unwrap().rank, 1);
    }

    #[test]
    fn diplomatic_orders_and_legal_opinions_are_not_the_strike() {
        let step = |h| classify(&event("a", h).sources[0]).unwrap().step;
        assert_eq!(
            step("Cuba orders US diplomats out following the attack"),
            "diplomat-expulsion"
        );
        assert_eq!(
            step("Cuba, dopo il raid l'Avana caccia i diplomatici Usa"),
            "diplomat-expulsion"
        );
        assert_eq!(
            step("Cuba: le trattative non riprendono. Il governo caccia i diplomatici Usa"),
            "diplomat-expulsion"
        );
        assert_ne!(
            step("Cuba non caccia i diplomatici Usa dopo il raid"),
            "diplomat-expulsion"
        );
        assert_ne!(
            step("If Cuba orders US diplomats out after the attack"),
            "diplomat-expulsion"
        );
        assert_eq!(
            step("Experts call US strike on Cuba a violation of international law"),
            "reaction"
        );
    }
    #[test]
    fn election_results_in_inflected_languages() {
        let mut rows = [
            event("a", "Klarer Sieg bei serbischer Präsidentenwahl"),
            event("b", "Serbia elects a new president"),
            event("c", "En Serbie, le candidat élu président"),
            event("d", "Serbia, trionfa il candidato, nuovo presidente"),
            event("e", "Serbia elects a parliamentary majority"),
        ];
        annotate(&mut rows);
        assert!(
            rows[..4]
                .iter()
                .all(|e| e.episode.as_ref().is_some_and(|x| x.step == "result"))
        );
        assert!(rows[4].episode.is_none());
    }
    #[test]
    fn changing_outcome_and_repetition() {
        let mut e = vec![
            event("a", "Crowd crush kills nine before concert in Cameroon"),
            event("b", "21 dead in crowd crush at concert in Cameroon"),
            event(
                "c",
                "Organisers arrested after 21 die in crowd crush at concert in Cameroon",
            ),
            event("d", "21 morts dans une bousculade au concert au Cameroun"),
            event("e", "21 killed in crowd crush at concert in Nigeria"),
        ];
        annotate(&mut e);
        assert!(e[4].episode.is_none());
        let keys = e[..4]
            .iter()
            .map(|a| &a.episode.as_ref().unwrap().step)
            .collect::<BTreeSet<_>>();
        assert_eq!(keys.len(), 3);
        assert_eq!(context(&e[0], &e).len(), 2);
    }
    #[test]
    fn same_country_is_insufficient() {
        let mut e = [
            "US strikes Cuba",
            "US lawmakers warn against military action on Cuba",
            "Cuba approves new drug",
            "US bombs Cuba",
            "Cuba military targets struck by US",
            "Miami celebrates US strikes on Cuba",
            "A Miami gli esuli festeggiano l’attacco Usa a Cuba",
            "Cuba attacks US",
            "US strikes Cuba",
            "US strikes Cuba",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, h)| event(&i.to_string(), h))
        .collect::<Vec<_>>();
        e[8].date = "2026-03-05".into();
        e[9].sources[0].social = true;
        annotate(&mut e);
        for i in [2, 7, 8, 9] {
            assert!(e[i].episode.is_none())
        }
        assert_eq!(
            e[5].episode.as_ref().unwrap().step,
            e[6].episode.as_ref().unwrap().step
        );
        assert_ne!(
            e[0].episode.as_ref().unwrap().step,
            e[1].episode.as_ref().unwrap().step
        )
    }
    #[test]
    fn public_context_is_bounded_and_changes_the_reading_key() {
        let mut rows: Vec<_> = (0..16)
            .map(|i| {
                let mut item = event(&i.to_string(), &format!("Public report about event {i}"));
                item.episode = Some(Episode {
                    key: "one".into(),
                    step: i.to_string(),
                    rank: 1,
                });
                item.sources[0].text = "Excluded preview body".into();
                item
            })
            .collect();
        rows[1].sources[0].local_only = true;
        rows[2].sources[0].social = true;
        rows[3].episode.as_mut().unwrap().key = "different".into();
        rows[4].episode.as_mut().unwrap().step = "0".into();
        rows[5].sources[0].private_preview = "private".into();
        let related = context(&rows[0], &rows);
        assert_eq!(related.len(), 8);
        assert!(related.iter().all(|e| e.id.parse::<usize>().unwrap() >= 6));
        let leads =
            crate::native::with_developments(crate::native::topic(&rows[0]).unwrap(), &related);
        assert_eq!(leads.as_array().unwrap().len(), 9);
        assert!(!leads.to_string().contains("Excluded preview"));
        let key = |items: &[Event]| {
            crate::answers::question_key("native-event-v2", "it", "", items).unwrap()
        };
        let original = key(&related);
        let mut changed = related;
        changed[0].version += 1;
        assert_ne!(original, key(&changed));
    }
    #[test]
    fn developments_take_priority_over_additional_commentary() {
        let mut rows: Vec<_> = (0..11)
            .map(|i| {
                let mut row = event(&i.to_string(), "Public report on the incident");
                row.episode = Some(Episode {
                    key: "one".into(),
                    step: i.to_string(),
                    rank: 0,
                });
                row
            })
            .collect();
        for i in [9, 10] {
            rows[i].episode.as_mut().unwrap().rank = 1;
            rows[i].sources[0].outlet = rows[0].sources[0].outlet.clone();
        }
        let selected = context(&rows[0], &rows);
        assert_eq!(selected.len(), 8);
        assert!(
            selected[..2]
                .iter()
                .all(|e| e.episode.as_ref().unwrap().rank == 1)
        );
    }

    #[test]
    fn distinguish_diplomatic_breaks_and_hypotheticals() {
        let step = |title| {
            classify(&event("a", title).sources[0])
                .map(|m| m.step)
                .unwrap_or_default()
        };
        for h in [
            "Cuba cuts diplomatic ties with US",
            "Cuba rompe relaciones con Estados Unidos",
            "Kuba bricht diplomatische Beziehungen zu USA ab",
            "Cuba rompe le relazioni con gli Stati Uniti",
            "Cuba rompt ses relations avec Washington",
        ] {
            assert_eq!(step(h), "diplomatic-break", "{h}");
        }
        for h in [
            "Cuba cuts ties with private sponsor",
            "Cuba non rompe le relazioni con gli Stati Uniti",
            "If Cuba cuts ties with US, trade could suffer",
        ] {
            assert_ne!(step(h), "diplomatic-break", "{h}");
        }
        assert_ne!(
            step("Cuba crisis as if the US attack happened yesterday"),
            "conditional"
        );
        assert_eq!(
            step("US warns of another attack if Cuba retaliates"),
            "conditional"
        );
    }

    #[test]
    fn public_advice_and_changed_conditions_count_once_each() {
        let step = |title| classify(&event("a", title).sources[0]).unwrap().step;
        assert_eq!(
            step("US urges its citizens in Cuba to shelter in place"),
            "shelter"
        );
        assert_eq!(
            step("Cuba resumes flights after US air strikes"),
            "reopening"
        );
        assert_eq!(step("Air Europa cancels flights to Cuba"), "flights");
        assert_eq!(step("US announces ceasefire in Cuba"), "truce");
        assert_eq!(casualty_count("at 2 am 32 injured"), Some("32".into()));
        assert_eq!(casualty_count("f 35 strikes military targets"), None);
    }
    #[test]
    fn tolls_are_read_as_words_and_with_a_noun() {
        for (n, words) in [
            (2, "two due dos deux zwei"),
            (3, "three tre tres trois drei"),
            (4, "four quattro cuatro quatre vier"),
            (5, "five cinque cinco cinq fünf"),
            (6, "six sei seis six sechs"),
            (7, "seven sette siete sept sieben"),
            (8, "eight otto ocho huit acht"),
            (9, "nine nove nueve neuf neun"),
            (10, "ten dieci diez dix zehn"),
            (11, "eleven undici once onze elf"),
            (12, "twelve dodici doce douze zwölf"),
        ] {
            for (word, outcome) in words
                .split(' ')
                .zip(["killed", "morti", "muertos", "morts", "Tote"])
            {
                let title = fold(&format!("{word} {outcome}"));
                assert_eq!(casualty_count(&title), Some(n.to_string()), "{title}");
            }
        }
        let step = |h| classify(&event("a", h).sources[0]).unwrap().step;
        assert_eq!(step("Building collapse kills five in Naples"), "death-5");
        assert_eq!(step("Building collapse kills seven in Naples"), "death-7");
        for title in [
            "12 people killed in blast",
            "5 persone morte nel crollo",
            "20 personas muertas",
            "3 Menschen getötet",
        ] {
            assert!(mentions_toll(title), "{title}");
        }
        assert!(!mentions_toll("12 people attend funeral of dead singer"));
        assert!(!mentions_toll("Actor once injured on stage returns"));
        assert_eq!(number("sept 11 remembered"), Some("11".into()));
    }

    #[test]
    fn earthquakes_group_by_country() {
        let mut rows = [
            event("a", "Terremoto in Cile, 5 morti"),
            event("b", "Earthquake hits Chile, ten dead"),
            event("c", "Earthquake hits Greece, ten dead"),
            event("d", "Terremoto en México deja 5 muertos"),
            event("e", "Earthquake strikes Mexico, hundreds injured"),
            event("f", "Terremoto politico in Cile"),
            event("g", "Political earthquake in Mexico"),
        ];
        annotate(&mut rows);
        let key = |i: usize| rows[i].episode.as_ref().map(|e| e.key.as_str());
        assert_eq!(key(0), Some("quake-chile-2026-03-01"));
        assert_eq!(key(1), key(0));
        assert_eq!(key(3), Some("quake-mexico-2026-03-01"));
        assert_eq!(key(4), key(3));
        assert!([2, 5, 6].iter().all(|&i| key(i).is_none()));
        // The magnitude is not a toll, and every country of the shared table counts.
        let turkey = event("i", "Magnitude 7.1 earthquake hits Turkey, 20 dead");
        let turkey = classify(&turkey.sources[0]).unwrap();
        assert_eq!(
            (turkey.family.as_str(), turkey.step.as_str()),
            ("quake-turkey", "death-20")
        );
        let crete = event("h", "Earthquake in Crete, Greece kills 5");
        assert_eq!(classify(&crete.sources[0]).unwrap().family, "quake-crete");
    }

    #[test]
    #[ignore = "private, offline catalogue replay"]
    fn replay() {
        let input = std::env::var("RISCONTRO_EVENT_INPUT").unwrap();
        let mut rows: Vec<Event> = serde_json::from_slice(&std::fs::read(input).unwrap()).unwrap();
        if let Ok(path) = std::env::var("RISCONTRO_EVENT_VECTORS") {
            let vectors = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            crate::live::suggest_episodes(&mut rows, &vectors);
        }
        annotate(&mut rows);
        let out = rows
            .iter()
            .filter_map(|e| Some((&e.id, e.episode.as_ref()?)))
            .collect::<BTreeMap<_, _>>();
        let f =
            std::fs::File::create_new(std::env::var("RISCONTRO_EVENT_OUTPUT").unwrap()).unwrap();
        serde_json::to_writer(f, &out).unwrap()
    }
}
