//! Headline-only normalization. Do not expand search or the evidence text
//! shown to readers. Multiword aliases match whole tokens only.
use super::{Terms, matching};
use crate::live::{alias, french_prices, places};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

fn word(raw: &str) -> &str {
    match raw {
        "lagerhalle" | "lagerhaus" | "entrepot" => "warehouse",
        "effondrement" | "effondre" | "effondree" | "eingesturzt" | "einsturz" => "collapse",
        "annuale" | "anual" | "interanual" | "annuel" | "jahrlich" | "yearly" => "annual",
        "mensile" | "mensual" | "mensuel" | "monatlich" => "monthly",
        "trimestrale" | "trimestral" | "trimestriel" => "quarterly",
        "previsioni" | "previsione" | "prevision" | "previsiones" | "forecast" | "forecasts"
        | "prognose" => "forecast",
        "disoccupazione" | "desempleo" | "paro" | "chomage" | "arbeitslosigkeit" => "unemployment",
        "kalifornien" | "californie" => "california",
        "morts" | "tote" | "toten" => "dead",
        "blesses" | "verletzte" | "verletzten" => "injured",
        "waffenstillstand" => "ceasefire",
        "kein" | "keine" | "keinen" => "negation",
        "sanziona" | "sanciona" => "sanctions",
        "anula" | "annulla" | "repeals" | "annuls" | "deroga" | "abroga" => "repeals",
        "denies" | "smentisce" | "niega" => "denies",
        "confirms" | "conferma" | "confirma" => "confirms",
        "sube" | "suben" | "salgono" | "rises" | "rose" => "rises",
        "baja" | "scende" | "scendono" => "fell",
        "enero" | "gennaio" | "janvier" | "januar" | "janner" => "january",
        "febrero" | "febbraio" | "fevrier" | "februar" => "february",
        "marzo" | "marz" => "march",
        "abril" | "aprile" | "avril" => "april",
        "mayo" | "maggio" => "may",
        "evictions" | "desahucio" | "desahucios" | "sfratti" => "eviction",
        "junio" | "giugno" | "juin" | "juni" => "june",
        "julio" | "luglio" | "juillet" | "juli" => "july",
        "agosto" | "aout" => "august",
        "septiembre" | "setiembre" | "settembre" | "septembre" => "september",
        "octubre" | "ottobre" | "octobre" | "oktober" => "october",
        "decembre" | "dezember" => "december",
        "wildfires" => "wildfire",
        "engulfs" => "engulf",
        "ferite" | "heridas" | "injuries" | "injures" | "wounds" => "injured",
        "muertas" | "deaths" | "kills" => "dead",
        "trenes" | "treni" | "train" | "trains" | "ferroviario" | "ferroviaria" | "cheminots"
        | "bahnstreik" => "rail",
        "volo" | "voli" | "vuelos" | "flight" | "flights" | "fluge" | "vols" => "aviation",
        "revocato" | "revocata" | "revoca" | "revocada" | "cancelado" | "cancelada" | "annulee"
        | "abgesagt" | "cancelled" | "canceled" => "cancelled",
        "riaperto" | "riapre" | "riapertura" | "reabre" | "rouvre" | "reopened" | "reopening" => {
            "reopens"
        }
        "aeroporto" | "aeropuerto" | "aeroport" | "flughafen" => "airport",
        "incendio" | "incendie" | "brand" | "fuego" | "fiamme" => "fire",
        "cierra" | "cerrado" | "chiuso" | "chiude" | "gesperrt" | "fermeture" | "ferme"
        | "closed" => "closes",
        "tramlinie" | "strassenbahnlinie" | "tranvia" | "tramway" => "tram",
        "inaugure" | "inaugura" | "eroffnet" | "inaugurates" => "opens",
        "berlino" | "berliner" => "berlin",
        "resultats" | "resultados" | "risultati" | "ergebnisse" => "results",
        "finales" | "definitivi" | "definitivos" | "endgultig" => "final",
        "kenia" => "kenya",
        "provisionales" | "provvisori" | "provisoires" | "preliminary" | "vorlaufige" => {
            "provisional"
        }
        "recounts" | "reconteo" | "riconteggio" | "recomptage" | "neuauszahlung" => "recount",
        "eolico" | "eolien" | "eolica" => "wind",
        "permis" | "permiso" | "permesso" | "permission" => "permit",
        "parque" | "parc" | "parco" => "park",
        "appel" | "appello" | "ricorso" | "appeals" => "appeal",
        "ponte" | "pont" | "puente" | "brucke" => "bridge",
        "crue" | "alluvioni" => "floods",
        "approuvent" | "beschliesst" => "approves",
        "vendredi" | "venerdi" | "viernes" | "freitag" => "friday",
        "protocole" | "protokoll" | "verbale" | "minutes" => "minutes",
        "lanza" | "vara" => "launches",
        "abre" | "apre" => "opens",
        "estudia" | "esamina" => "reviews",
        "isole" | "islas" | "islands" => "island",
        "mapa" | "mappa" | "map" => "map",
        "fondali" => "seabed",
        "pacifico" => "pacific",
        "atlantico" => "atlantic",
        _ => alias(raw),
    }
}

fn phrase(words: &[&str]) -> Option<(&'static str, usize)> {
    match words {
        ["cessez", "le", "feu", ..] => Some(("ceasefire", 3)),
        ["pas", "de", "cessez", "le", "feu", ..] => Some(("negation", 2)),
        ["san", "antonio", ..] => Some(("sanantonio", 2)),
        ["via", "libera", ..] => Some(("approves", 2)),
        ["votes", "to", "approve", ..] => Some(("approves", 3)),
        ["consiglio", "dei", "ministri", ..] => Some(("cabinet", 3)),
        ["cessate", "il", "fuoco", ..] | ["alto", "el", "fuego", ..] => Some(("ceasefire", 3)),
        ["cease", "fire", ..] => Some(("ceasefire", 2)),
        ["no", "confidence", ..] => Some(("noconfidence", 2)),
        ["votes", "against", ..] | ["vota", "contra", ..] | ["vota", "contro", ..] => {
            Some(("rejects", 2))
        }
        ["votes", "for", ..] => Some(("votesfor", 2)),
        ["vota", "a", "favor", ..] => Some(("votesfor", 3)),
        ["first", "reading", ..] | ["primera", "lectura", ..] | ["prima", "lettura", ..] => {
            Some(("firstreading", 2))
        }
        ["second", "reading", ..] | ["segunda", "lectura", ..] | ["seconda", "lettura", ..] => {
            Some(("secondreading", 2))
        }
        ["banco", "de", "semillas", ..] | ["banca", "dei", "semi", ..] => Some(("seedbank", 3)),
        ["seed", "bank", ..] => Some(("seedbank", 2)),
        ["federal", "reserve", ..] | ["reserve", "federale", ..] => Some(("bank:fed", 2)),
        ["european", "central", "bank", ..]
        | ["banque", "centrale", "europeenne", ..]
        | ["banca", "centrale", "europea", ..]
        | ["banco", "central", "europeo", ..] => Some(("bank:ecb", 3)),
        ["europaische" | "europaischen", "zentralbank", ..] => Some(("bank:ecb", 2)),
        ["bank", "of", "england", ..] => Some(("bank:boe", 3)),
        ["red", "electrica", ..] | ["rete", "elettrica", ..] | ["power", "grid", ..] => {
            Some(("grid", 2))
        }
        ["fondos", "del", "pacifico" | "atlantico", ..] => Some(("seabed", 2)),
        _ => places::phrase(words),
    }
}

// March and May are also a planet and, in Italian, "never".
fn month(words: &[&str], i: usize) -> Option<&'static str> {
    let name = match words[i] {
        "mars" => "march",
        "mai" => "may",
        _ => return None,
    };
    let number = |w: &&str| w.starts_with(|c: char| c.is_ascii_digit());
    let before = i.checked_sub(1).map(|i| words[i]);
    (before.is_some_and(|w| number(&w) || matches!(w, "en" | "im" | "au"))
        || words.get(i + 1).is_some_and(number))
    .then_some(name)
}

// Mark "n'... pas", "ne ... pas" and "won't" before splitting loses them. Keep
// the number of words, since incident names are looked up by position. The
// hyphenated Pas-de-Calais is one word here.
fn negations(text: &str) -> String {
    let mut words: Vec<_> = text.split_whitespace().map(str::to_owned).collect();
    for i in 0..words.len() {
        let bare = words[i]
            .replace('’', "'")
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_owned();
        if bare.ends_with("n't") {
            words[i] = "negation't".into();
        } else if (bare == "ne" || bare.starts_with("n'"))
            && let Some(pas) = words
                .iter_mut()
                .skip(i + 1)
                .take(4)
                .find(|w| w.trim_matches(|c: char| !c.is_alphanumeric()) == "pas")
        {
            *pas = "negation".into();
        }
    }
    words.join(" ")
}

// Read percentages before splitting punctuation. In particular 5.2% and
// 2.5% must not both create the unordered numeric anchors {2,5}.
fn percentages(input: &str, keys: &mut Terms) -> String {
    let mut out = String::new();
    let multiple = input.matches('%').count() > 1;
    let mut start = 0;
    for (end, _) in input.match_indices('%') {
        let prefix = input[start..end].trim_end();
        let before = prefix.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
        let value = &prefix[before.len()..];
        if value.is_empty()
            || !value.starts_with(|c: char| c.is_ascii_digit())
            || !value.ends_with(|c: char| c.is_ascii_digit())
            || value.matches(['.', ',']).count() > 1
        {
            continue;
        }
        let value = value.replace(',', ".");
        let value = if value.contains('.') {
            value.trim_end_matches('0').trim_end_matches('.')
        } else {
            &value
        };
        let sign = if before.ends_with(['-', '−']) {
            "-"
        } else {
            ""
        };
        keys.insert(format!("percent:{sign}{value}"));
        let previous = before
            .split_whitespace()
            .next_back()
            .unwrap_or("")
            .to_lowercase();
        if matches!(
            previous.as_str(),
            "about" | "approximately" | "circa" | "environ" | "rund" | "aproximadamente"
        ) {
            keys.insert("approximate_rate".into());
            out.push_str(
                &before[..before.trim_end().len()
                    - before.split_whitespace().next_back().unwrap().len()],
            );
            out.push(' ');
            start = end + 1;
            continue;
        }
        if multiple {
            let context = before.to_lowercase();
            if let Some(metric) = context
                .rsplit(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .take(4)
                .map(word)
                .find(|w| matches!(*w, "inflation" | "unemployment"))
            {
                keys.insert(format!("metric:{metric}:{sign}{value}"));
            }
        }
        out.push_str(before);
        out.push(' ');
        start = end + 1;
    }
    out.push_str(&input[start..]);
    out
}

// Normalize the decision together with its subject. The same institution
// can announce a decision and publish minutes about it on separate occasions.
fn decision_terms(words: &[&str], keys: &mut Terms) {
    let has = |choices: &str| choices.split_whitespace().any(|w| words.contains(&w));
    if keys.contains("election") && keys.contains("results") {
        // "Vote" is a noun in this phrase, not another legislative action.
        if words.windows(2).any(|p| p == ["vote", "results"]) {
            keys.remove("vote");
        }
        if keys.contains("final") {
            keys.insert("final-results".into());
        }
    }
    if keys.contains("permit") && keys.contains("wind") {
        if keys.remove("justice") {
            keys.insert("court".into());
        }
        if has("annule annulla anula revokes") || has("loses") && keys.contains("court") {
            keys.insert("repeals".into());
        }
    }
    if !has("rates rate taux tassi tasso tipos zinsen zinssatz einlagensatz leitzins leitzinsen")
        && !keys.iter().any(|k| k.starts_with("movement:"))
    {
        return;
    }
    for (aliases, key) in [
        ("ecb bce ezb", "bank:ecb"),
        ("fed", "bank:fed"),
        ("boe", "bank:boe"),
    ] {
        if has(aliases) {
            keys.insert(key.into());
        }
    }
    if !keys.iter().any(|k| k.starts_with("bank:")) {
        return;
    }
    keys.insert("rates".into());
    for (aliases, key) in [
        (
            "cuts cut lowers lowered reduces baisse reduit baja recorta taglia riduce senkt",
            "rate-cut",
        ),
        (
            "raises raised hikes hiked augmente releve sube eleva aumenta alza erhoht",
            "rate-hike",
        ),
        (
            "holds keeps unchanged mantiene invariati inalterados inchange lasst",
            "rate-hold",
        ),
        (
            "could would may might expected expects considers plans prevede podria pourrait konnte",
            "rate-outlook",
        ),
    ] {
        if has(aliases) {
            keys.insert(key.into());
        }
    }
}

pub(super) fn tokens(title: &str) -> Terms {
    let mut keys = Terms::new();
    let folded: String = title.nfd().filter(|c| !is_combining_mark(*c)).collect();
    let text = percentages(&folded, &mut keys);
    let text = text
        .split_whitespace()
        .map(|w| {
            match w.trim_matches(|c: char| !c.is_alphabetic()) {
                "US" | "U.S" => "america",
                "UK" | "U.K" => "britain",
                // Lowercase may is usually an English modal.
                "May" | "MAY" => "maggio",
                _ => w,
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let text = french_prices(negations(&text))
        .replace("quarter-point", "25 bp")
        .replace("quarter point", "25 bp")
        .replace("viertelpunkt", "25 bp")
        .replace("points de base", "bp");
    let parts: Vec<_> = text.split_whitespace().collect();
    let mut cleaned = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let raw = parts[i].replace(',', ".");
        let next = parts
            .get(i + 1)
            .map(|p| p.trim_end_matches(['.', ',']))
            .unwrap_or("");
        let unit = match (
            next,
            parts.get(i + 2).map(|p| p.trim_end_matches(['.', ','])),
        ) {
            ("bp" | "bps", _) => Some((1., 2)),
            ("basis", Some("points" | "point"))
            | ("punti", Some("base"))
            | ("puntos", Some("basicos")) => Some((1., 3)),
            ("percentage", Some("points" | "point"))
            | ("punti", Some("percentuali"))
            | ("puntos", Some("porcentuales")) => Some((100., 3)),
            ("basispunkte" | "basispunkten", _) => Some((1., 2)),
            _ => None,
        };
        if let Some((factor, n)) = unit
            && raw
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
            && let Ok(value) = raw.parse::<f64>()
            && value.abs() <= 10000.
        {
            let amount = value * factor;
            if (amount - amount.round()).abs() < 1e-8 {
                keys.insert(format!("movement:{}", amount.round() as i64));
                i += n;
                continue;
            }
        }
        cleaned.push(parts[i]);
        i += 1;
    }
    let text = cleaned.join(" ");
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let mut rest = words.as_slice();
    while let Some((&raw, tail)) = rest.split_first() {
        if let Some((concept, n)) = phrase(rest) {
            keys.insert(concept.into());
            rest = &rest[n..];
            continue;
        }
        // Preserve both components of compound nouns as independent anchors.
        if let Some(pair) = match raw {
            "busungluck" | "busunfall" => Some(["bus", "crash"]),
            "waffenstillstandsabkommen" => Some(["ceasefire", "deal"]),
            _ => None,
        } {
            keys.extend(pair.map(String::from));
            rest = tail;
            continue;
        }
        let concept = month(&words, words.len() - rest.len()).unwrap_or_else(|| word(raw));
        if !concept.is_empty() {
            keys.insert(concept.to_owned());
        }
        rest = tail;
    }

    decision_terms(&words, &mut keys);

    if keys.contains("sumar")
        && !title
            .split(|c: char| !c.is_alphabetic())
            .any(|s| matches!(s, "Sumar" | "SUMAR"))
    {
        keys.remove("sumar");
    }
    if keys.contains("georgia") {
        if words
            .iter()
            .any(|w| matches!(*w, "atlanta" | "savannah" | "american" | "usa" | "state"))
        {
            keys.insert("georgia_us".into());
        }
        if words
            .iter()
            .any(|w| matches!(*w, "tbilisi" | "caucasus" | "caucaso" | "batumi"))
        {
            keys.insert("georgia_country".into());
        }
    }
    if words
        .iter()
        .any(|w| matches!(*w, "station" | "estacion" | "stazione" | "bahnhof" | "gare"))
    {
        for name in ["atocha", "chamartin", "sol"] {
            if words.contains(&name) {
                keys.insert(format!("station:{name}"));
            }
        }
    }
    if keys.contains("ceasefire") && words.iter().any(|w| matches!(*w, "accord" | "abkommen")) {
        keys.insert("deal".into());
    }
    if words
        .windows(2)
        .any(|p| matches!(p, ["will", "vote" | "approve" | "strike" | "launch"]))
    {
        keys.insert("scheduled".into());
    }
    if title.contains('?') {
        keys.insert("question".into());
    }
    if keys.contains("approves")
        && words
            .iter()
            .any(|w| matches!(*w, "proposal" | "propuesta" | "proposta"))
        && !words
            .iter()
            .any(|w| matches!(*w, "proposes" | "propone" | "proposed"))
    {
        keys.remove("proposes");
    }
    if keys.contains("rail") && (words.contains(&"abono") || keys.contains("pass")) {
        keys.insert("railpass".into());
    }
    if keys.contains("rent")
        && words.iter().any(|w| {
            matches!(
                *w,
                "tope"
                    | "tetto"
                    | "cap"
                    | "limite"
                    | "controls"
                    | "limitar"
                    | "plafonnement"
                    | "stretta"
            )
        })
    {
        keys.insert("rentcap".into());
    }
    for (i, &w) in words.iter().enumerate() {
        if word(w) == "sanctions" && i > 0 {
            let from = word(words[i - 1]);
            let mut to = &words[i + 1..];
            if let ["a" | "on" | "against" | "contra" | "contro", tail @ ..] = to {
                to = tail;
            }
            if let Some(target) = to.first().map(|w| word(w))
                && matching::is_country(from)
                && matching::is_country(target)
                && from != target
            {
                keys.insert(format!("sanctions:{from}:{target}"));
            }
        }
        if w.parse::<u32>().is_err() {
            continue;
        }
        let unit = match words.get(i + 1).map(|w| word(w)) {
            Some("dead" | "injured") => word(words[i + 1]),
            Some("months" | "mesi" | "meses") => "months",
            _ if i > 0 && matches!(words[i - 1], "kills" | "injures" | "wounds") => {
                word(words[i - 1])
            }
            _ => continue,
        };
        keys.insert(format!("{unit}:{w}"));
    }
    incident_key(&folded, &words, &mut keys);
    keys
}

// A toll changes as reporting progresses. Bind the incident to its setting,
// jurisdiction and full set of names instead. Never infer names from the
// excerpt, which may describe another incident or a previous tour date.
fn incident_key(title: &str, words: &[&str], keys: &mut Terms) {
    // For ordinary updates preserve word order and every number except
    // an explicit casualty count. A changed route, date or flight number
    // must not be interpreted as a revised toll.
    if keys
        .iter()
        .any(|k| k.starts_with("dead:") || k.starts_with("injured:"))
        && keys
            .iter()
            .any(|k| matching::is_country(k) || matching::is_city(k))
        && keys.iter().filter(|k| matching::specific(k)).count() >= 4
    {
        let template = words
            .iter()
            .enumerate()
            .map(|(i, &w)| {
                if w.parse::<u32>().is_ok()
                    && words
                        .get(i + 1)
                        .is_some_and(|next| matches!(word(next), "dead" | "injured"))
                {
                    "#"
                } else {
                    w
                }
            })
            .collect::<Vec<_>>();
        if template.contains(&"#") {
            keys.insert(format!("toll:{}", template.join(":")));
        }
    }
    let has = |choices: &[&str]| words.iter().any(|w| choices.contains(w));
    if !keys.contains("dead")
        && !has(&[
            "mort",
            "mortes",
            "decedent",
            "meurtriere",
            "fatal",
            "deadly",
        ])
    {
        return;
    }
    const CROWD: &[&str] = &[
        "calca",
        "stampede",
        "bousculade",
        "massenpanik",
        "gedrange",
        "estampida",
    ];
    const CONCERT: &[&str] = &[
        "concerto",
        "concert",
        "concertgoers",
        "show",
        "konzert",
        "concierto",
    ];
    const HOTEL: &[&str] = &["hotel", "albergo"];
    const FIRE: &[&str] = &["incendio", "fire", "brand", "incendie"];
    let kind = if (has(CROWD) || words.windows(2).any(|p| p == ["crowd", "crush"])) && has(CONCERT)
    {
        "concert-crush"
    } else if has(FIRE) && has(HOTEL) {
        "hotel-fire"
    } else {
        return;
    };
    if has(&[
        "indagine",
        "inchiesta",
        "arresto",
        "arrestato",
        "investigation",
        "inquiry",
        "arrest",
        "trial",
        "proces",
        "enquete",
        "prozess",
        "ermittlungen",
        "investigacion",
        "anniversario",
        "anniversary",
    ]) {
        keys.insert("incident-followup".into());
        return;
    }
    let mut names = Terms::new();
    let mut named_subject = false;
    for (i, raw) in title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .enumerate()
    {
        if raw.len() < 4 || !raw.starts_with(char::is_uppercase) {
            continue;
        }
        let lower = raw.to_lowercase();
        let name = word(&lower);
        if name.is_empty()
            || name == "dead"
            || [CROWD, CONCERT, HOTEL, FIRE]
                .iter()
                .any(|set| set.contains(&lower.as_str()))
            || matches!(
                lower.as_str(),
                "rapper" | "rappeur" | "crowd" | "crush" | "almeno" | "mindestens"
            )
        {
            continue;
        }
        let place = matching::is_country(name) || matching::is_city(name);
        if !place && i == 0 {
            continue;
        }
        // A capitalized generic noun (especially in German) cannot identify
        // the event by itself. Require a name near an artist or venue cue.
        if !place
            && words.get(i.saturating_sub(3)..i).is_some_and(|before| {
                before.iter().any(|w| {
                    CONCERT.contains(w)
                        || HOTEL.contains(w)
                        || matches!(*w, "rapper" | "rappeur" | "rapero")
                })
            })
        {
            named_subject = true;
        }
        names.insert(name.to_owned());
    }
    if named_subject
        && names
            .iter()
            .any(|w| matching::is_country(w) || matching::is_city(w))
    {
        keys.insert(format!(
            "incident:{kind}:{}",
            names.into_iter().collect::<Vec<_>>().join(":")
        ));
    }
}
