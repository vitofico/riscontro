//! Conservative numeric witnesses. These keys permit common translations of
//! quantities, but never perform currency conversion or estimate entailment.
use std::collections::HashSet;

fn currency(token: &str) -> Option<&'static str> {
    match token {
        "€" | "eur" | "euro" | "euros" => Some("EUR"),
        "usd" => Some("USD"),
        "cad" => Some("CAD"),
        "aud" => Some("AUD"),
        "nzd" => Some("NZD"),
        "hkd" => Some("HKD"),
        "sgd" => Some("SGD"),
        "jpy" | "yen" => Some("JPY"),
        "cny" | "rmb" | "yuan" => Some("CNY"),
        "$" | "dollar" | "dollars" | "dólar" | "dólares" | "dollaro" | "dollari" => {
            Some("dollar")
        }
        "£" | "gbp" | "sterlina" | "sterline" | "libra" | "libras" | "pound" | "pounds" => {
            Some("GBP")
        }
        "chf" => Some("CHF"),
        "¥" => Some("¥"),
        _ => None,
    }
}

fn unit(words: &[&str]) -> &'static str {
    match words {
        ["basis", "point" | "points", ..]
        | ["punti" | "punto" | "puntos", "base", ..]
        | ["point" | "points", "de", "base", ..]
        | [
            "basispunkt" | "basispunkte" | "basispunkten" | "bps" | "bp",
            ..,
        ] => "bp",
        ["percentage", "point" | "points", ..]
        | ["point" | "points", "de", "pourcentage", ..]
        | ["prozentpunkt" | "prozentpunkte" | "prozentpunkten", ..]
        | ["punto" | "puntos", "porcentual" | "porcentuales", ..]
        | ["punto" | "punti", "percentuale" | "percentuali", ..] => "pp",
        ["%" | "percent" | "prozent", ..]
        | ["pour", "cent", ..]
        | ["per", "cent" | "cento", ..]
        | ["por", "ciento", ..] => "%",
        [
            "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" | "kilómetro"
            | "kilómetros" | "chilometro" | "chilometri",
            ..,
        ] => "km",
        [
            "mile" | "miles" | "milla" | "millas" | "miglio" | "miglia",
            ..,
        ] => "mi",
        [
            "kg" | "kilogram" | "kilograms" | "chilogrammi" | "kilogramos",
            ..,
        ] => "kg",
        [
            "dead" | "killed" | "died" | "deaths" | "fatalities" | "muertos" | "muertas"
            | "fallecidos" | "muertes" | "murieron" | "morti" | "morte" | "deceduti" | "vittime"
            | "morts" | "décès" | "tote" | "todesfälle",
            ..,
        ] => "deaths",
        [
            "injured" | "injuries" | "hurt" | "wounded" | "heridos" | "heridas" | "lesionados"
            | "feriti" | "ferite" | "blessés" | "verletzte",
            ..,
        ] => "injuries",
        [
            "evacuated" | "evacuados" | "evacuadas" | "evacuati" | "evacuate" | "évacués"
            | "evakuiert",
            ..,
        ] => "evacuated",
        [
            "displaced" | "desplazados" | "desplazadas" | "sfollati" | "sfollate" | "déplacés"
            | "vertriebene",
            ..,
        ] => "displaced",
        _ => "",
    }
}

fn measure(number: &str, before: &str, after: &str, lang: &str) -> String {
    let (group, decimal) = if lang == "en" { (',', '.') } else { ('.', ',') };
    let integral = number.split(decimal).next().unwrap();
    // Only strip a locale grouping mark when every subsequent group has
    // exactly three digits. Leave compound dates, times and ratios intact.
    let grouped = integral.contains(group)
        && integral
            .split(group)
            .next()
            .is_some_and(|s| (1..=3).contains(&s.len()))
        && integral
            .split(group)
            .skip(1)
            .all(|s| s.len() == 3 && s.chars().all(|c| c.is_ascii_digit()));
    let value = if grouped {
        number.replace(group, "")
    } else {
        number.into()
    }
    .replace(',', ".");
    let left = before.trim_end();
    let prefix = left
        .rsplit(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or_default();
    let money = left
        .chars()
        .next_back()
        .and_then(|c| currency(&c.to_string()))
        .or_else(|| currency(prefix));
    let right = after.trim_start().trim_start_matches(['‑', '‐']);
    let right = right
        .strip_prefix('-')
        .filter(|s| s.starts_with(char::is_alphabetic))
        .unwrap_or(right);
    let words: Vec<_> = right.split(|c: char| !c.is_alphabetic()).take(6).collect();
    let (scale, tail) = match words.as_slice() {
        ["mil", "millones", tail @ ..] => ("1e9", tail),
        [
            "million" | "millions" | "millón" | "millones" | "milione" | "milioni" | "millionen"
            | "mln",
            tail @ ..,
        ] => ("1e6", tail),
        ["billion" | "billions", tail @ ..] if matches!(lang, "fr" | "de") => ("1e12", tail),
        [
            "billion" | "billions" | "miliardo" | "miliardi" | "mld" | "milliard" | "milliards"
            | "milliarde" | "milliarden",
            tail @ ..,
        ] => ("1e9", tail),
        ["trillion" | "trillions" | "billón" | "billones", tail @ ..] => ("1e12", tail),
        ["mil" | "mila" | "thousand" | "tausend" | "mille", tail @ ..] => ("1e3", tail),
        other => ("", other),
    };
    let suffix = match tail {
        ["di" | "de" | "of", word, ..] if !scale.is_empty() => currency(word),
        [word, ..] => currency(word),
        _ => None,
    }
    .or_else(|| right.chars().next().and_then(|c| currency(&c.to_string())));
    let tail = match tail {
        [
            "people" | "person" | "persons" | "personas" | "persone",
            rest @ ..,
        ] => rest,
        x => x,
    };
    let tail = match tail {
        [
            "were" | "was" | "are" | "sono" | "son" | "fueron",
            rest @ ..,
        ] => rest,
        x => x,
    };
    let temperature = right.starts_with('°')
        || matches!(
            tail,
            [
                "degrees" | "degree" | "gradi" | "grados" | "degrés" | "grad",
                ..
            ]
        );
    let role = if temperature {
        let recent = left.split_whitespace().rev().take(5);
        if recent.into_iter().any(|w| {
            matches!(
                w,
                "increase"
                    | "decrease"
                    | "up"
                    | "down"
                    | "rise"
                    | "rose"
                    | "fell"
                    | "by"
                    | "aumento"
                    | "aumentó"
                    | "subió"
                    | "calo"
                    | "hausse"
                    | "baisse"
                    | "gestiegen"
                    | "gesunken"
            )
        }) {
            "temperature-change"
        } else {
            "temperature"
        }
    } else if right.starts_with('%') {
        "%"
    } else {
        unit(tail)
    };
    // A currency prefix can sit between the sign and the digits.
    let left = if money.is_some() {
        if prefix.is_empty() {
            left.trim_end_matches(['€', '$', '£', '¥']).trim_end()
        } else {
            left.strip_suffix(prefix).unwrap_or(left).trim_end()
        }
    } else {
        left
    };
    let sign = if left.ends_with('−')
        || (left.ends_with('-') && !before.trim_start().starts_with("- "))
    {
        "-"
    } else if left.ends_with('+') {
        "+"
    } else {
        ""
    };
    let bound = if [
        "at least",
        "almeno",
        "al menos",
        "au moins",
        "mindestens",
        "≥",
    ]
    .iter()
    .any(|p| left.ends_with(p))
    {
        "≥"
    } else if [
        "at most",
        "al massimo",
        "como máximo",
        "au plus",
        "höchstens",
        "≤",
    ]
    .iter()
    .any(|p| left.ends_with(p))
    {
        "≤"
    } else if ["more than", "oltre", "más de", "plus de", "mehr als", ">"]
        .iter()
        .any(|p| left.ends_with(p))
    {
        ">"
    } else if [
        "less than",
        "meno di",
        "menos de",
        "moins de",
        "weniger als",
        "<",
    ]
    .iter()
    .any(|p| left.ends_with(p))
    {
        "<"
    } else {
        ""
    };
    // Keep a quoted denominator on the same numeric witness as the price.
    // Accept a separator only next to the amount or its currency.
    let denominator = if suffix.is_some() {
        right
            .trim_start_matches(char::is_alphabetic)
            .trim_start_matches(['€', '$', '£', '¥'])
            .trim_start()
    } else {
        right
    };
    let barrel = |s: &str| matches!(s, "barrel" | "bbl" | "barile" | "barril" | "baril" | "fass");
    let mut parts = denominator.split(|c: char| !c.is_alphabetic());
    let first = parts.next().unwrap_or_default();
    let per_barrel = if let Some(unit) = denominator.strip_prefix('/') {
        barrel(
            unit.trim_start()
                .split(|c: char| !c.is_alphabetic())
                .next()
                .unwrap_or_default(),
        )
    } else {
        matches!(
            first,
            "a" | "per" | "al" | "il" | "por" | "el" | "par" | "le" | "pro" | "je"
        ) && parts.next().is_some_and(barrel)
    };
    let per = match words.as_slice() {
        _ if per_barrel => "/bbl",
        [
            "per" | "por" | "par" | "pro",
            "thousand" | "mille" | "mil" | "tausend",
            ..,
        ] => "/1000",
        [
            "per" | "por" | "par" | "pro",
            "million" | "milione" | "millón",
            ..,
        ] => "/1000000",
        _ => "",
    };
    format!(
        "{bound}{sign}{value}{scale}{}{role}{per}",
        money.or(suffix).unwrap_or_default()
    )
}

#[test]
fn financial_units_survive_translation_without_conversions() {
    let bp = numbers("25 basis points", "en");
    for (text, lang) in [
        ("25 punti base", "it"),
        ("25 puntos base", "es"),
        ("25 points de base", "fr"),
        ("25 Basispunkte", "de"),
        ("25 bps", "en"),
    ] {
        assert_eq!(numbers(text, lang), bp);
    }
    for text in [
        "25%",
        "25 punti percentuali",
        "25",
        "0,25 punti percentuali",
    ] {
        assert_ne!(numbers(text, "it"), bp);
    }
    assert_eq!(
        numbers("3 mld di euro", "it"),
        numbers("3 billion euros", "en")
    );
    assert_ne!(
        numbers("3 mld di euro", "it"),
        numbers("3 mln di euro", "it")
    );
}

pub(crate) fn numbers(text: &str, lang: &str) -> HashSet<String> {
    let text = text.to_lowercase();
    let mut result = HashSet::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !c.is_numeric() {
            continue;
        }
        let mut number = c.to_string();
        while let Some(&(_, next)) = chars.peek() {
            if next.is_numeric() {
                number.push(next);
            } else if matches!(next, '.' | ',' | '/' | '-' | ':' | '–' | '—')
                && chars.clone().nth(1).is_some_and(|(_, v)| v.is_numeric())
            {
                number.push(if matches!(next, '–' | '—') {
                    '-'
                } else {
                    next
                });
            } else if matches!(next, '\u{202f}' | '\u{a0}')
                && chars
                    .clone()
                    .skip(1)
                    .take_while(|(_, c)| c.is_ascii_digit())
                    .take(4)
                    .count()
                    == 3
            {
                // A narrow or nonbreaking space separates groups of thousands.
            } else {
                break;
            }
            chars.next();
        }
        let end = chars.peek().map_or(text.len(), |(i, _)| *i);
        result.insert(measure(&number, &text[..start], &text[end..], lang));
    }
    result
}

#[test]
fn signed_currency_is_not_interchangeable() {
    for currency in ["€", "$", "£", "EUR "] {
        let positive = numbers(&format!("Balance: {currency}20"), "en");
        let loss = numbers(&format!("Balance: −{currency}20"), "en");
        assert_ne!(positive, loss);
        assert_eq!(loss, numbers(&format!("Balance: -{currency}20"), "en"));
    }
}
