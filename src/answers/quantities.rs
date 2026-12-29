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
    let squared = |length: &[&str]| match unit(length) {
        "km" => "km2",
        "mi" => "mi2",
        _ => "",
    };
    match words {
        ["square", length @ ..] => squared(length),
        [
            _,
            "quadrati" | "quadrato" | "quadrate" | "cuadrados" | "cuadrado" | "cuadradas"
            | "carrés" | "carré",
            ..,
        ] => squared(&words[..1]),
        ["quadratkilometer" | "quadratkilometern", ..] => "km2",
        ["quadratmeile" | "quadratmeilen", ..] => "mi2",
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
            "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" | "kilomètre"
            | "kilomètres" | "kilómetro" | "kilómetros" | "chilometro" | "chilometri",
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
            | "morts" | "décès" | "tote" | "todesfälle" | "uccisi" | "uccise" | "tués" | "tuées"
            | "asesinados" | "asesinadas" | "getötet" | "getötete",
            ..,
        ] => "deaths",
        [
            "injured" | "injuries" | "hurt" | "wounded" | "heridos" | "heridas" | "lesionados"
            | "lesionadas" | "feriti" | "ferite" | "blessés" | "blessées" | "verletzte"
            | "verletzt",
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

// A headline can name the toll before the count, as in "Strike kills 40".
fn toll(verb: &str, next: Option<&&str>, lang: &str) -> &'static str {
    // "Killed 12 hours later" counts time, and "uccide 19enne" gives an age.
    let time = next.is_some_and(|word| {
        matches!(
            word.trim_end_matches('s'),
            "second" | "minute" | "hour" | "day" | "week" | "month" | "year" | "decade"
        ) || match lang {
            "it" => {
                word.starts_with("enn")
                    || matches!(
                        *word,
                        "anni" | "mesi" | "settimane" | "giorni" | "ore" | "minuti"
                    )
            }
            "es" => matches!(
                *word,
                "años" | "meses" | "semanas" | "días" | "horas" | "minutos"
            ),
            "fr" => matches!(
                *word,
                "ans" | "mois" | "semaines" | "jours" | "heures" | "minutes"
            ),
            _ => false,
        }
    });
    match verb {
        _ if time => "",
        "kills" | "killed" | "killing" | "uccide" => "deaths",
        // Both words mean something else in other languages.
        "mata" if lang == "es" => "deaths",
        "tue" if lang == "fr" => "deaths",
        "injures" | "wounds" => "injuries",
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
        // Elsewhere "mio" is a pronoun.
        ["mio", tail @ ..] if lang == "de" => ("1e6", tail),
        // A single letter is a scale only for money. "5 m" can be metres.
        ["k", tail @ ..] if money.is_some() => ("1e3", tail),
        ["m", tail @ ..] if money.is_some() => ("1e6", tail),
        ["b", tail @ ..] if money.is_some() => ("1e9", tail),
        ["billion" | "billions", tail @ ..] if matches!(lang, "fr" | "de") => ("1e12", tail),
        [
            "billion" | "billions" | "miliardo" | "miliardi" | "mld" | "milliard" | "milliards"
            | "milliarde" | "milliarden" | "bn" | "mrd" | "md",
            tail @ ..,
        ] => ("1e9", tail),
        [
            "trillion" | "trillions" | "trilione" | "trilioni" | "billón" | "billones"
            | "billionen" | "tn" | "trn",
            tail @ ..,
        ] => ("1e12", tail),
        ["mil" | "mila" | "thousand" | "tausend" | "mille", tail @ ..] => ("1e3", tail),
        other => ("", other),
    };
    // The dot of "5 Mrd. Euro" belongs to the abbreviation.
    let short = matches!(
        words[0],
        "mln" | "mio" | "bn" | "mld" | "mrd" | "md" | "tn" | "trn"
    );
    let tail = match tail {
        ["", rest @ ..] if short && right[words[0].len()..].starts_with('.') => rest,
        x => x,
    };
    let amount = if scale.is_empty() {
        right
    } else {
        right
            .trim_start_matches(char::is_alphabetic)
            .trim_start_matches('.')
            .trim_start()
    };
    let suffix = match tail {
        ["di" | "de" | "d" | "of", word, ..] if !scale.is_empty() => currency(word),
        [word, ..] => currency(word),
        _ => None,
    }
    .or_else(|| amount.chars().next().and_then(|c| currency(&c.to_string())));
    let tail = match tail {
        [
            "people" | "person" | "persons" | "personas" | "persone" | "personnes" | "menschen",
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
        match unit(tail) {
            "" => toll(prefix, tail.first(), lang),
            role => role,
        }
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
    // The exponent of a unit and the index of a formula are not figures of
    // their own. CO₂ and CO2 must read alike.
    let mut text = text.to_lowercase().replace("km²", "quadratkilometer");
    // "km2" is an area, "km21" a place on a road.
    let areas: Vec<_> = text
        .match_indices("km2")
        .map(|(at, unit)| (at, at + unit.len()))
        .filter(|&(_, end)| !text[end..].starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    for (at, end) in areas.into_iter().rev() {
        text.replace_range(at..end, "quadratkilometer");
    }
    let text: String = text
        .chars()
        .map(|c| match c {
            '₀'..='₉' => char::from(b'0' + (c as u32 - '₀' as u32) as u8),
            c => c,
        })
        .collect();
    let mut result = HashSet::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !c.is_numeric()
            || matches!(c, '⁰' | '¹' | '²' | '³' | '⁴'..='⁹')
                && text[..start].ends_with(char::is_alphabetic)
        {
            continue;
        }
        let mut number = c.to_string();
        let mut grouped = false;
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
            } else if (matches!(next, '\u{202f}' | '\u{a0}')
                // Stored text has lost the nonbreaking space of "10 000".
                || next == ' '
                    && matches!(lang, "fr" | "es" | "de")
                    && (grouped || number.len() <= 3)
                    && number.bytes().all(|b| b.is_ascii_digit())
                    && !number.starts_with('0'))
                && chars
                    .clone()
                    .skip(1)
                    .take_while(|(_, c)| c.is_ascii_digit())
                    .take(4)
                    .count()
                    == 3
            {
                // A space separates groups of thousands.
                grouped = true;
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

#[test]
fn abbreviated_amounts_keep_scale_and_currency() {
    let billions = numbers("5 miliardi di euro", "it");
    for (text, lang) in [
        ("€5bn", "en"),
        ("€5b", "en"),
        ("5 Mrd. Euro", "de"),
        ("5 Mrd. €", "de"),
        ("5 mld di euro", "it"),
        ("5 Md€", "fr"),
        ("5 milliards d'euros", "fr"),
    ] {
        assert_eq!(numbers(text, lang), billions, "{text}");
    }
    assert_eq!(numbers("5 Mio. Euro", "de"), numbers("€5m", "en"));
    assert_eq!(numbers("5 Billionen Dollar", "de"), numbers("$5tn", "en"));
    assert_eq!(
        numbers("5 trilioni di dollari", "it"),
        numbers("$5tn", "en")
    );
    assert_eq!(
        numbers("$5bn", "en"),
        numbers("5 miliardi di dollari", "it")
    );
    assert_ne!(numbers("$5bn", "en"), numbers("$5m", "en"));
    assert_ne!(numbers("$5k", "en"), numbers("$5", "en"));
    assert_eq!(numbers("un salto di 5 m", "it"), numbers("5", "it"));
    assert_eq!(numbers("nel 2005 mio padre", "it"), numbers("2005", "it"));
}

#[test]
fn elided_french_currency_is_read() {
    let expected = numbers("25 milioni di euro", "it");
    for text in ["25 millions d'euros", "25 millions d’euros"] {
        assert_eq!(numbers(text, "fr"), expected);
    }
    assert_ne!(numbers("25 millions de dollars", "fr"), expected);
}

#[test]
fn formula_and_unit_digits_are_not_figures() {
    assert_eq!(
        numbers("CO₂ emissions fell 5%", "en"),
        numbers("CO2 emissions fell 5%", "en")
    );
    assert_eq!(numbers("300 m³", "it"), numbers("300", "it"));
    assert_ne!(numbers("10²", "it"), numbers("10", "it"));
}

#[test]
fn plain_spaces_group_thousands_where_the_language_does() {
    assert_eq!(
        numbers("Plus de 10 000 manifestants", "fr"),
        numbers("Oltre 10.000 manifestanti", "it")
    );
    assert_eq!(numbers("1 200 morts", "fr"), numbers("1.200 morti", "it"));
    assert_eq!(
        numbers("le 12 300 personnes", "fr"),
        numbers("12.300 persone", "it")
    );
    assert_eq!(numbers("1 234 567,5", "de"), numbers("1.234.567,5", "it"));
    // A year, a longer number and an ordinal are not the first group.
    for (text, count) in [
        ("En 2024 300 personnes", 2),
        ("12 3456", 2),
        ("Am 5. 300 Menschen", 2),
        ("le 24/12 300 personnes", 2),
    ] {
        assert_eq!(numbers(text, "fr").len(), count, "{text}");
    }
    assert_eq!(numbers("In group 10 000 people", "en").len(), 2);
}

#[test]
fn areas_differ_from_distances() {
    let area = numbers("100 square kilometres", "en");
    for (text, lang) in [
        ("100 chilometri quadrati", "it"),
        ("100 km quadrati", "it"),
        ("100 kilómetros cuadrados", "es"),
        ("100 kilomètres carrés", "fr"),
        ("100 Quadratkilometer", "de"),
        ("100 km²", "it"),
        ("100 km2", "en"),
    ] {
        assert_eq!(numbers(text, lang), area, "{text}");
    }
    assert_ne!(numbers("100 km", "it"), area);
    assert_eq!(numbers("al km21 della A1", "it").len(), 2);
    assert_eq!(
        numbers("al km21", "it"),
        numbers("al km 21", "it"),
        "a road marker is not an area"
    );
    let miles = numbers("100 square miles", "en");
    assert_ne!(miles, area);
    assert_eq!(numbers("100 miglia quadrate", "it"), miles);
}

#[test]
fn tolls_match_across_languages_and_stay_apart() {
    let deaths = numbers("40 morti", "it");
    for (text, lang) in [
        ("40 uccisi", "it"),
        ("40 persone uccise", "it"),
        ("40 tués", "fr"),
        ("40 personnes tuées", "fr"),
        ("40 asesinados", "es"),
        ("40 asesinadas", "es"),
        ("40 Menschen getötet", "de"),
        ("40 getötete", "de"),
        ("Strike kills 40", "en"),
        ("Strike killed 40 people", "en"),
        ("Raid uccide 40 persone", "it"),
        ("Un ataque mata 40", "es"),
        ("Une frappe tue 40 personnes", "fr"),
    ] {
        assert_eq!(numbers(text, lang), deaths, "{text}");
    }
    let injuries = numbers("40 injured", "en");
    for (text, lang) in [
        ("40 blessées", "fr"),
        ("40 Menschen verletzt", "de"),
        ("40 lesionadas", "es"),
        ("Blast injures 40", "en"),
    ] {
        assert_eq!(numbers(text, lang), injuries, "{text}");
    }
    assert_ne!(injuries, deaths);
    assert_ne!(numbers("40 displaced", "en"), deaths);
    // Neither elapsed time nor a displaced person is a death.
    assert_eq!(numbers("killed 12 hours later", "en"), numbers("12", "en"));
    // The age of a victim must never read as a toll.
    for (text, lang) in [
        ("Ubriaco uccide 19enne", "it"),
        ("Uccide 19 anni dopo", "it"),
        ("Un rayo mata 19 días después", "es"),
        ("Police killed 19-year-old", "en"),
    ] {
        assert_eq!(numbers(text, lang), numbers("19", lang), "{text}");
    }
    assert_ne!(numbers("Strike kills 40", "en"), injuries);
}
