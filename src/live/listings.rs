use super::{NaiveDate, Source, normalized_title};

// A date or channel name alone is weak evidence. Consume the entire headline
// as programme metadata, preserving any named subject or substantive excerpt.
pub(crate) fn programme_listing(row: &Source) -> bool {
    if row.primary
        || row.clipped_title
        || !matches!(row.lang.as_str(), "it" | "en" | "de")
        || (!row.text.trim().is_empty() && row.lang != "de")
    {
        return false;
    }
    let title = normalized_title(&row.title);
    let words: Vec<_> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let words = words.as_slice();
    if row.lang == "de" {
        // A digest may repeat the masthead as its entire summary.
        let ["sz", "am", slot @ ("morgen" | "abend"), rest @ ..] = words else {
            return false;
        };
        let text = normalized_title(row.text.trim().trim_end_matches('.'));
        if !text.is_empty() && text != format!("sz am {slot}") {
            return false;
        }
        return match rest {
            [
                "nachrichten",
                "des",
                "tages",
                "die",
                "ubersicht",
                "fur",
                "eilige",
            ] => true,
            ["news" | "nachrichten", "vom", day, month, year] => {
                let months = [
                    "januar",
                    "februar",
                    "marz",
                    "april",
                    "mai",
                    "juni",
                    "juli",
                    "august",
                    "september",
                    "oktober",
                    "november",
                    "dezember",
                ];
                months
                    .iter()
                    .position(|m| m == month)
                    .is_some_and(|i| valid_date(day, i as u32 + 1, year))
            }
            _ => false,
        };
    }
    if row.lang == "en" {
        let words = words
            .strip_prefix(&["while", "you", "were", "sleeping"])
            .unwrap_or(words);
        let [
            n,
            "stories",
            "you",
            "might",
            "have",
            "missed",
            month,
            day,
            year,
        ] = words
        else {
            return false;
        };
        let date = format!("{month} {day} {year}");
        return n.parse::<u8>().is_ok_and(|v| v > 0)
            && year.len() == 4
            && ["%b %d %Y", "%B %d %Y"]
                .iter()
                .any(|fmt| NaiveDate::parse_from_str(&date, fmt).is_ok());
    }
    match words {
        ["market", "mover", "l", "agenda", "macro", "di", date @ ..]
        | ["le", "previsioni", "del", "tempo", "per", date @ ..]
        | ["rassegna", "stampa", "del", date @ ..]
        | [
            "fotorassegna",
            "stampa",
            "le",
            "prime",
            "pagine",
            "dei",
            "quotidiani",
            "di",
            date @ ..,
        ] => calendar_date(date),
        _ => bulletin(words.strip_prefix(&["speciale"]).unwrap_or(words)),
    }
}

fn bulletin(words: &[&str]) -> bool {
    let tail = match words {
        [
            "tg1" | "tg2" | "tg3" | "tg4" | "tg5" | "tgla7" | "tgr" | "telegiornale",
            tail @ ..,
        ]
        | ["tg", "1" | "2" | "3" | "4" | "5" | "la7", tail @ ..] => tail,
        _ => return false,
    };
    let tail = match tail {
        [
            "post" | "dossier" | "libri" | "motori" | "fuorilinea" | "cinematinee" | "mizar",
            rest @ ..,
        ]
        | ["medicina", "33", rest @ ..]
        | ["medicina", rest @ ..]
        | ["costume", "societa", rest @ ..]
        | ["achab", "libri", rest @ ..] => rest,
        _ => tail,
    };
    let tail = match tail {
        ["edizione" | "puntata", rest @ ..] => rest,
        _ => tail,
    };
    let tail = match tail {
        ["delle" | "ore", hour, minute, rest @ ..] if clock(hour, minute) => rest,
        ["delle" | "ore", hour, rest @ ..] if clock(hour, "00") => rest,
        _ => tail,
    };
    match tail {
        [] => true,
        ["del", date @ ..] => calendar_date(date),
        _ => calendar_date(tail),
    }
}

fn clock(hour: &str, minute: &str) -> bool {
    minute.len() == 2
        && hour.parse::<u8>().is_ok_and(|h| h < 24)
        && minute.parse::<u8>().is_ok_and(|m| m < 60)
}

fn calendar_date(parts: &[&str]) -> bool {
    let parts = match parts {
        [
            "lunedi" | "martedi" | "mercoledi" | "giovedi" | "venerdi" | "sabato" | "domenica",
            rest @ ..,
        ] => rest,
        _ => parts,
    };
    let (day, month, year) = match parts {
        [day, month, year] if year.len() == 4 => (*day, *month, *year),
        [day, month] if !month.starts_with(char::is_numeric) => (*day, *month, "2000"),
        _ => return false,
    };
    let month = super::ITALIAN_MONTHS
        .iter()
        .position(|&m| m == month)
        .map(|i| i as u32 + 1)
        .or_else(|| month.parse().ok());
    month.is_some_and(|m| valid_date(day, m, year))
}

fn valid_date(day: &str, month: u32, year: &str) -> bool {
    match (day.parse(), year.parse()) {
        (Ok(d), Ok(y)) if year.len() == 4 => NaiveDate::from_ymd_opt(y, month, d).is_some(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(title: &str) -> Source {
        Source {
            title: title.into(),
            lang: "it".into(),
            ..Default::default()
        }
    }

    #[test]
    fn daily_digests_must_be_only_metadata() {
        let digest = |language: &str, title: &str, text: &str| {
            programme_listing(&Source {
                lang: language.into(),
                text: text.into(),
                ..item(title)
            })
        };
        let morning = "SZ am Morgen: Nachrichten des Tages – die Übersicht für Eilige";
        assert!(digest("de", morning, "SZ am Morgen."));
        assert!(!digest("de", morning, "Ein neuer Hafen ist eröffnet."));
        assert!(digest("de", "SZ am Abend: News vom 2. März 2026", ""));
        assert!(!digest("de", "SZ am Abend: News vom 31. Februar 2026", ""));
        assert!(digest(
            "en",
            "While You Were Sleeping: 3 stories you might have missed, Mar 2, 2026",
            ""
        ));
        assert!(!digest(
            "en",
            "3 stories you might have missed, Mar 2, 2026: New bridge opens",
            ""
        ));
        assert!(!digest(
            "en",
            "3 stories you might have missed, Mar 2, 2026",
            "Council reopens bridge."
        ));
        assert!(digest(
            "it",
            "Market mover: l’agenda macro di lunedì 2 marzo 2026",
            ""
        ));
        assert!(!digest(
            "it",
            "Market mover: l’agenda macro di lunedì 2 marzo 2026, Bce taglia i tassi",
            ""
        ));
    }

    #[test]
    fn only_a_programme_and_its_schedule() {
        for title in [
            "Speciale TG1 del 09/03/2026",
            "Tg 2 Post - Puntata del 9.3.2026",
            "TG2 Costume & Società del 09-03-2026",
            "Tg2 Medicina 33 del 9 marzo 2026",
            "TG1 Libri",
            "TG3 edizione delle 19:30 del 09/03/2026",
            "Tg La7 delle 20",
            "Le previsioni del tempo per lunedì 9 marzo",
            "Fotorassegna stampa, le prime pagine dei quotidiani di lunedì 9 marzo",
        ] {
            assert!(programme_listing(&item(title)), "{title}");
        }
    }

    #[test]
    fn preserve_reports_subjects_and_uncertain_cases() {
        for title in [
            "TG1 del 09/03/2026 cancellato per sciopero",
            "Speciale Tg1 - La piena del Po - Puntata del 09/03/2026",
            "Tg2 Dossier: il ponte chiude",
            "Alluvione, lo speciale del Tg2 in diretta",
            "TG1 delle 20: riaperto il porto",
            "TG1 del 31/02/2026",
            "Tg2 delle 25:00",
            "Tg3 Regione Liguria del 09/03/2026",
            "Le previsioni del tempo per lunedì 9 marzo: allerta rossa",
            "Rassegna stampa del 9 marzo, sciopero dei trasporti",
            "Forte scossa a Livorno",
        ] {
            assert!(!programme_listing(&item(title)), "{title}");
        }
        let listing = item("Speciale TG1 del 09/03/2026");
        for row in [
            Source {
                text: "Il porto riapre dopo la piena.".into(),
                ..listing.clone()
            },
            Source {
                primary: true,
                ..listing.clone()
            },
            Source {
                clipped_title: true,
                ..listing.clone()
            },
            Source {
                lang: "es".into(),
                ..listing
            },
        ] {
            assert!(!programme_listing(&row));
        }
    }
}
