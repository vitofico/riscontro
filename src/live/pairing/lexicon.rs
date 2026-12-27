//! Headline-only normalization. Do not expand search or the evidence text
//! shown to readers. Multiword aliases match whole tokens only.
use super::{Terms, matching};
use crate::live::alias;
use unicode_normalization::UnicodeNormalization;

fn word(raw: &str) -> &str {
    match raw {
        "lagerhalle" | "lagerhaus" | "entrepôt" => "warehouse",
        "effondrement" | "effondre" | "effondree" | "eingestürzt" | "einsturz" => "collapse",
        "kenia" | "kenyan" | "kenyans" | "keniano" | "keniana" | "keniota" | "kenianisch" => {
            "kenya"
        }
        "ghanaian" | "ghanaians" | "ghanese" | "ghanesen" | "ghanesi" | "ghaneen" | "ghanes"
        | "ghanesa" => "ghana",
        "etiopia" | "ethiopie" => "ethiopia",
        "marocco" | "marruecos" | "maroc" => "morocco",
        "algerie" | "argelia" => "algeria",
        "egitto" | "egipto" | "egypte" => "egypt",
        "annuale" | "anual" | "interanual" | "annuel" | "jahrlich" | "yearly" => "annual",
        "mensile" | "mensual" | "mensuel" | "monatlich" => "monthly",
        "trimestrale" | "trimestral" | "trimestriel" => "quarterly",
        "previsioni" | "previsione" | "prevision" | "previsiones" | "forecast" | "forecasts"
        | "prognose" => "forecast",
        "disoccupazione" | "desempleo" | "paro" | "chomage" | "arbeitslosigkeit" => "unemployment",
        "mexique" | "mexiko" => "mexico",
        "kalifornien" | "californie" => "california",
        "morts" | "tote" | "toten" => "dead",
        "blesses" | "verletzte" | "verletzten" => "injured",
        "waffenstillstand" => "ceasefire",
        "kein" | "keine" | "keinen" => "negation",
        "sanziona" | "sanciona" => "sanctions",
        "adopta" | "adotta" | "adopts" => "adopts",
        "anula" | "annulla" | "repeals" | "annuls" | "deroga" | "abroga" => "repeals",
        "denies" | "smentisce" | "niega" => "denies",
        "confirms" | "conferma" | "confirma" => "confirms",
        "sube" | "suben" | "salgono" | "rises" | "rose" => "rises",
        "baja" | "scende" | "scendono" => "fell",
        "enero" | "gennaio" => "january",
        "febrero" | "febbraio" => "february",
        "marzo" => "march",
        "abril" | "aprile" => "april",
        "mayo" | "maggio" => "may",
        "londra" | "londres" => "london",
        "berlino" => "berlin",
        "evictions" | "desahucio" | "desahucios" | "sfratti" => "eviction",
        "ginevra" | "ginebra" => "geneva",
        "junio" | "giugno" => "june",
        "julio" | "luglio" => "july",
        "agosto" => "august",
        "septiembre" | "setiembre" | "settembre" => "september",
        "octubre" | "ottobre" => "october",
        "wildfires" => "wildfire",
        "engulfs" => "engulf",
        "ferite" | "heridas" | "injuries" | "injures" | "wounds" => "injured",
        "muertas" | "deaths" | "kills" => "dead",
        "trenes" | "treni" | "train" | "trains" => "rail",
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
        ["etats", "unis", ..] | ["vereinigte" | "vereinigten", "staaten", ..] => {
            Some(("america", 2))
        }
        ["san", "antonio", ..] => Some(("sanantonio", 2)),
        ["via", "libera", ..] => Some(("approves", 2)),
        ["votes", "to", "approve", ..] => Some(("approves", 3)),
        ["consiglio", "dei", "ministri", ..] => Some(("cabinet", 3)),
        ["cessate", "il", "fuoco", ..] | ["alto", "el", "fuego", ..] => Some(("ceasefire", 3)),
        ["cease", "fire", ..] => Some(("ceasefire", 2)),
        ["no", "confidence", ..] => Some(("noconfidence", 2)),
        ["stati", "uniti", ..]
        | ["estados", "unidos", ..]
        | ["united", "states", ..]
        | ["ee", "uu", ..] => Some(("america", 2)),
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
        ["red", "electrica", ..] | ["rete", "elettrica", ..] | ["power", "grid", ..] => {
            Some(("grid", 2))
        }
        ["fondos", "del", "pacifico" | "atlantico", ..] => Some(("seabed", 2)),
        _ => None,
    }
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

pub(super) fn tokens(title: &str) -> Terms {
    let mut keys = Terms::new();
    let folded: String = title
        .nfd()
        .filter(|c| !matches!(c, '\u{300}' | '\u{301}' | '\u{303}'))
        .collect();
    // Recompose remaining marks so umlauts and circumflexes stay within a word.
    let text = percentages(&folded.nfc().collect::<String>(), &mut keys);
    let text = text
        .split_whitespace()
        .map(|w| {
            match w.trim_matches(|c: char| !c.is_alphabetic()) {
                "US" | "U.S" => "america",
                // Lowercase may is usually an English modal.
                "May" | "MAY" => "maggio",
                _ => w,
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let text = text
        .replace("quarter-point", "25 bp")
        .replace("quarter point", "25 bp");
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
            "busunglück" | "busunfall" => Some(["bus", "crash"]),
            "waffenstillstandsabkommen" => Some(["ceasefire", "deal"]),
            _ => None,
        } {
            keys.extend(pair.map(String::from));
            rest = tail;
            continue;
        }
        let concept = word(raw);
        if !concept.is_empty() {
            keys.insert(concept.to_owned());
        }
        rest = tail;
    }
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
                "tope" | "tetto" | "cap" | "limite" | "controls" | "limitar"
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
    keys
}
