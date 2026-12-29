use super::{NaiveDate, Source, normalized_title};

// A date or channel name alone is weak evidence. Consume the entire headline
// as programme metadata, preserving any named subject or public excerpt.
pub(crate) fn programme_listing(row: &Source) -> bool {
    if row.lang != "it" || row.primary || !row.text.trim().is_empty() || row.clipped_title {
        return false;
    }
    let title = normalized_title(&row.title);
    let words: Vec<_> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let words = words.as_slice();
    match words {
        ["le", "previsioni", "del", "tempo", "per", date @ ..]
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
    match (day.parse(), month, year.parse()) {
        (Ok(d), Some(m), Ok(y)) => NaiveDate::from_ymd_opt(y, m, d).is_some(),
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
