//! Retrieve context for an uncovered lead. These excerpts are deliberately
//! separate from proofs. A different estimate is never a revision or a vote.
use super::*;

// Do not match deaths to injuries, a total to a per-side figure, or
// a calendar year to a count. Only bind a role next to the number.
pub(super) fn count_role(text: &str, number: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let mut hits = words.iter().enumerate().filter(|(_, w)| **w == number);
    let (i, _) = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    let tail = &words[i + 1..];
    match tail {
        [
            "prisoners" | "prisonniers" | "prigionieri" | "prisioneros" | "gefangene",
            ..,
        ] => {
            let group = tail[..tail.len().min(7)].join(" ");
            Some(
                if has(
                    &group,
                    "each side|per side|de cada bando|de cada lado|von jeder seite|pro seite|de chaque côté|per parte",
                ) {
                    "per side"
                } else {
                    "prisoners"
                },
            )
        }
        [
            "injured" | "wounded" | "feriti" | "ferite" | "blessés" | "heridos" | "verletzte",
            ..,
        ]
        | ["people", "injured" | "wounded", ..] => Some("injured"),
        [
            "dead" | "killed" | "bodies" | "morti" | "morts" | "muertos" | "tote",
            ..,
        ]
        | ["people", "killed" | "dead" | "died", ..]
        | ["personnes", "sont", "mortes", ..]
        | ["menschen", "sterben", ..] => Some("dead"),
        _ if words[..i].ends_with(&["kills"])
            || words[..i].ends_with(&["kills", "at", "least"]) =>
        {
            Some("dead")
        }
        _ => None,
    }
}

// Two names or a shared figure can make an already grouped report worth
// inspecting. These signals do not establish that the reports agree.
fn useful(lead: &Source, other: &Source) -> bool {
    let prose = feed_prose(other);
    let counts = quantities(&lead.title);
    if !counts.is_empty() {
        return quantities(prose).iter().any(|q| {
            counts.contains(q)
                && q.0.len() >= 2
                && !(q.0.starts_with("20") && q.0.len() == 4)
                && count_role(&lead.title, q.0)
                    .is_some_and(|role| count_role(prose, q.0) == Some(role))
        });
    }
    let tokens = |text: &str| {
        names(text)
            .into_iter()
            .flat_map(key)
            .collect::<BTreeSet<_>>()
    };
    let a = tokens(&lead.title);
    let b = tokens(&other.title);
    let p = tokens(prose);
    a.intersection(&b).filter(|n| p.contains(*n)).count() >= 2
}

pub(crate) fn enrich(event: &Event, events: &[Event], lang: &str, check: &mut Check) {
    if check.status != "unknown"
        || check.revision != 2
        || !check.proofs.is_empty()
        || check.gap == "review"
        || event.sources.iter().any(is_correction)
    {
        return;
    }
    let Some(lead) = event
        .sources
        .iter()
        .find(|s| s.title == event.title && s.lang == lang && crate::research::searchable(s))
    else {
        return;
    };
    let eligible = |s: &Source| {
        !s.id.is_empty()
            && s.date == event.date
            && !s.update_only
            && !s.clipped_title
            && !s.retrospective
            && readable(s)
            && crate::research::searchable(s)
            && checked_url(s).is_some()
            && !is_correction(s)
            && s.joint_agencies.is_empty()
            && !s.origin.trim().is_empty()
            && !s.origin.trim().eq_ignore_ascii_case("unknown")
            && s.text.chars().nth(240).is_none()
            && feed_prose(s) == s.text
            && !s.text.ends_with('…')
            && !s
                .text
                .trim_end_matches('.')
                .eq_ignore_ascii_case(s.title.trim_end_matches('.'))
            && check.excerpt.as_ref().is_none_or(|x| {
                x.source != s.id && x.passage != s.text && !copied(&key(&x.passage), &key(&s.text))
            })
    };
    if !check.difference.is_empty() {
        if let Some(s) = events
            .iter()
            .flat_map(|e| &e.sources)
            .find(|s| s.id == check.difference && eligible(s) && useful(s, s))
        {
            check.comparison_passage.clone_from(&s.text);
        }
    } else if !check.comparison.is_empty() {
        let rows: Vec<_> = event.sources.iter().collect();
        let matches = |s: &Source| eligible(s) && useful(lead, s);
        if let Some(s) = comparison(event, &rows, lang, matches).filter(|s| matches(s)) {
            check.comparison.clone_from(&s.id);
            check.comparison_passage.clone_from(&s.text);
        }
    }
}

fn names(title: &str) -> BTreeSet<&str> {
    title
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| {
            w.chars().count() >= 4
                && w.starts_with(char::is_uppercase)
                && w.chars().skip(1).all(char::is_lowercase)
        })
        .filter(|w| {
            !has(
                w,
                "dead|people|village|breaking|updates|live|news|almeno|mindestens|tote|mortos",
            )
        })
        .collect()
}

// Outside the event require the incident type and one specific name in
// both headlines and both location names in the other report's prose.
fn nearby(lead: &Source, s: &Source) -> bool {
    const HAZARDS: &str = "avalanche|valanga|avalancha|lawine|earthquake|terremoto|séisme|erdbeben|landslide|frana|tsunami";
    if !contemporaries(lead, s)
        || !HAZARDS
            .split('|')
            .any(|h| has(&lead.title, h) && has(&s.title, h) && has(feed_prose(s), h))
    {
        return false;
    }
    let title = names(&s.title);
    let prose = names(feed_prose(s));
    let mut places = names(&lead.title);
    places.retain(|p| !has(p, HAZARDS));
    places.len() >= 2 && places.is_subset(&prose) && !places.is_disjoint(&title)
}

pub(super) fn related(
    event: &Event,
    events: &[Event],
    lead: &Source,
    public: impl Fn(&Source) -> bool,
) -> Option<Excerpt> {
    let keys = key(&lead.title);
    let overlap = |t: &str| keys.intersection(&key(t)).count();
    if lead.update_only
        || lead.clipped_title
        || lead.date != event.date
        || lead.id.is_empty()
        || event.date.is_empty()
    {
        return None;
    }
    let candidate = |s: &Source| {
        s.id != lead.id
            && s.url != lead.url
            && s.lang == lead.lang
            && s.date == lead.date
            && !s.update_only
            && !s.clipped_title
            && public(s)
            && !s.title.contains('?')
            && feed_prose(s) == s.text
            && !s
                .text
                .trim_end_matches('.')
                .eq_ignore_ascii_case(s.title.trim_end_matches('.'))
            && !negative(feed_prose(s))
    };
    let same = event
        .sources
        .iter()
        .filter(|s| candidate(s) && overlap(&s.title) >= 2 && overlap(feed_prose(s)) >= 2)
        .min_by_key(|s| {
            (
                feed_prose(s).ends_with('…'),
                std::cmp::Reverse(overlap(feed_prose(s))),
                &s.id,
            )
        });
    let source = same.or_else(|| {
        let counts=numbers(&lead.title);
        if !matches!(counts.as_slice(),[n] if count_role(&lead.title,n)==Some("dead")) {
            return None;
        }
        let mut reports = events
            .iter()
            .filter(|e| {
                e.id != event.id
                    && e.date == event.date
                    && e.episode.is_none()
                    && event.episode.is_none()
            })
            .flat_map(|e| &e.sources)
            .filter(|s| candidate(s) && !feed_prose(s).ends_with('…') && nearby(lead, s)
                 && matches!(numbers(&s.text).as_slice(),[n] if count_role(&s.text,n)==Some("dead")));
        let first = reports.next()?;
        reports.next().is_none().then_some(first)
    })?;
    let different = same.is_none()
        && matches!((numbers(&lead.title).as_slice(), numbers(feed_prose(source)).as_slice()), ([a],[b]) if a!=b);
    let reason = if different {
        match lead.lang.as_str() {
            "it" => {
                "Un altro articolo riporta una cifra diversa. L’estratto non conferma il bilancio del titolo."
            }
            "fr" => {
                "Un autre article cite un chiffre différent. Cet extrait ne confirme pas le bilan du titre."
            }
            "de" => {
                "Ein anderer Bericht nennt eine abweichende Zahl. Der Auszug bestätigt die Zahl der Todesopfer in der Überschrift nicht."
            }
            "es" => {
                "Otro artículo cita una cifra distinta. El extracto no confirma el balance del titular."
            }
            _ => {
                "Another report gives a different figure. This passage does not confirm the toll in the headline."
            }
        }
    } else {
        match lead.lang.as_str() {
            "it" => "Un altro articolo offre contesto. L’estratto non conferma il titolo.",
            "fr" => "Un autre article apporte du contexte. Cet extrait ne confirme pas le titre.",
            "de" => {
                "Ein weiterer Bericht liefert Kontext. Der Auszug bestätigt die Überschrift nicht."
            }
            "es" => "Otro artículo aporta contexto. El extracto no confirma el titular.",
            _ => "Another report adds context. This passage does not establish the headline.",
        }
    };
    Some(Excerpt {
        source: source.id.clone(),
        passage: feed_prose(source).into(),
        reason: reason.into(),
    })
}

// A short literal overlap can explain a partial match. Never splice fragments
// or use text that the longer server-side original alone contains.
fn phrases<'a>(title: &str, text: &'a str) -> Vec<&'a str> {
    let mut found = Vec::new();
    for sentence in sentences(text) {
        if negative(sentence)
            || tentative(sentence)
            || sentence.ends_with('?')
            || sentence.contains(['«', '»', '“', '”', '"'])
        {
            continue;
        }
        let words: Vec<_> = sentence.split_whitespace().collect();
        for size in 2..=5 {
            for slice in words.windows(size) {
                let joined = slice.join(" ");
                let phrase = joined.trim_matches(['.', ',', ':', ';', '!', '(', ')', '…']);
                if phrase.len() > 64 || !phrase.chars().all(|c| c.is_alphabetic() || c == ' ') {
                    continue;
                }
                let lower = phrase.to_lowercase();
                let mut parts = lower.split_whitespace();
                let Some((first, last)) = parts.next().zip(parts.next_back()) else {
                    continue;
                };
                if !significant(first) || !significant(last) {
                    continue;
                }
                if title.match_indices(&lower).any(|(i, _)| {
                    !title[..i].ends_with(char::is_alphanumeric)
                        && !title[i + lower.len()..].starts_with(char::is_alphanumeric)
                }) && let Some(i) = sentence.find(phrase)
                {
                    found.push(&sentence[i..i + phrase.len()]);
                }
            }
        }
    }
    found
}

fn significant(word: &str) -> bool {
    word.chars().count() >= 4
        && !matches!(
            word,
            "dell"
                | "delle"
                | "della"
                | "degli"
                | "dello"
                | "dalla"
                | "dalle"
                | "nella"
                | "nelle"
                | "sulla"
                | "sulle"
                | "sono"
                | "alla"
                | "hanno"
                | "dopo"
                | "come"
                | "with"
                | "from"
                | "that"
                | "this"
                | "have"
                | "been"
                | "para"
                | "pour"
                | "dans"
                | "eine"
                | "einer"
        )
}

// Multiple language editions and wire copies also occur in headline-only feeds.
fn one_origin(event: &Event, index: usize) -> Option<String> {
    let first = event.sources.first()?;
    if event.sources.len() < 2
        || first.origin.trim().eq_ignore_ascii_case("unknown")
        || first.origin.trim().is_empty()
        || !event.sources.iter().all(|s| {
            s.date == event.date
                && !s.retrospective
                && !s.update_only
                && !s.id.is_empty()
                && crate::research::searchable(s)
                && checked_url(s).is_some()
                && s.joint_agencies.is_empty()
                && s.origin.trim().eq_ignore_ascii_case(first.origin.trim())
        })
    {
        return None;
    }
    let languages = event.sources.iter().any(|s| s.lang != first.lang);
    let label = if languages {
        [
            "The articles are in different languages but share one reporting origin.",
            "Gli articoli sono in lingue diverse ma hanno una sola origine.",
            "Los artículos están en distintos idiomas pero tienen un único origen.",
            "Les articles sont en plusieurs langues mais ont une seule origine.",
            "Die Artikel haben trotz verschiedener Sprachen dieselbe Quelle.",
        ]
    } else {
        [
            "These articles share one reporting origin.",
            "Questi articoli hanno una sola origine.",
            "Estos artículos tienen un único origen.",
            "Ces articles ont une seule origine.",
            "Diese Artikel haben dieselbe Quelle.",
        ]
    };
    Some(label[index].into())
}

pub(super) fn overlap(
    event: &Event,
    eligible: &[&Source],
    comparison: &str,
    index: usize,
) -> Option<String> {
    let title = event.title.to_lowercase();
    let mut matches = std::collections::BTreeMap::<_, Vec<_>>::new();
    for s in &event.sources {
        if s.id.is_empty()
            || s.outlet.trim().is_empty()
            || s.retrospective
            || s.update_only
            || !readable(s)
            || s.date != event.date
            || !eligible.iter().any(|e| e.id == s.id && e.url == s.url)
        {
            continue;
        }
        let text = feed_prose(s);
        if text
            .trim_end_matches('.')
            .eq_ignore_ascii_case(s.title.trim_end_matches('.'))
        {
            continue;
        }
        for phrase in phrases(&title, text) {
            matches
                .entry(phrase.to_lowercase())
                .or_default()
                .push((s, phrase));
        }
    }
    // Prefer a phrase visible at two outlets. This describes wording only.
    // Reprints do not imply two independent sources of evidence.
    if matches.is_empty() && !comparison.is_empty() {
        let other = event.sources.iter().find(|s| {
            s.id == comparison
                && s.date == event.date
                && !s.update_only
                && !s.clipped_title
                && crate::research::searchable(s)
        })?;
        let phrase = phrases(&title, &other.title)
            .into_iter()
            .max_by_key(|p| p.len())?;
        return Some([
            "The headline from {outlet} also includes “{phrase}”. Headlines alone cannot establish the claim.",
            "Anche il titolo di {outlet} contiene «{phrase}». I titoli da soli non confermano la notizia.",
            "El titular de {outlet} también incluye «{phrase}». Los titulares por sí solos no confirman la noticia.",
            "Le titre de {outlet} contient aussi « {phrase} ». Les titres seuls ne confirment pas cette information.",
            "Die Überschrift von {outlet} enthält ebenfalls „{phrase}“. Überschriften allein belegen die Aussage nicht.",
        ][index].replace("{phrase}",phrase).replace("{outlet}",&other.outlet));
    }
    if matches.is_empty() {
        return one_origin(event, index);
    }
    let (a, phrase, b) = matches
        .into_values()
        .map(|mut hits| {
            hits.sort_by_key(|(s, _)| &s.id);
            let (a, phrase) = hits[0];
            let b = hits
                .iter()
                .map(|(s, _)| *s)
                .find(|b| b.url != a.url && !a.outlet.trim().eq_ignore_ascii_case(b.outlet.trim()));
            (a, phrase, b)
        })
        .max_by_key(|(_, phrase, b)| {
            (b.is_some(), phrase.split_whitespace().count(), phrase.len())
        })?;
    let Some(b) = b else {
        if let Some(detail) = one_origin(event, index) {
            return Some(detail);
        }
        return Some(
            [
                "The excerpt from {outlet} also includes “{phrase}”.",
                "Anche l’estratto di {outlet} contiene «{phrase}».",
                "El extracto de {outlet} también incluye «{phrase}».",
                "L’extrait de {outlet} contient aussi « {phrase} ».",
                "Im Auszug von {outlet} steht ebenfalls „{phrase}“.",
            ][index]
                .replace("{phrase}", phrase)
                .replace("{outlet}", &a.outlet),
        );
    };
    let chain = |s: &Source| {
        crate::live::agency(&s.title, &s.text)
            .unwrap_or(&s.origin)
            .trim()
            .to_lowercase()
    };
    let same = chain(a) == chain(b);
    let mut line = [
        "The excerpts from {a} and {b} both mention “{phrase}”.",
        "Gli estratti di {a} e {b} citano entrambi «{phrase}».",
        "Los extractos de {a} y {b} mencionan «{phrase}».",
        "Les extraits de {a} et {b} mentionnent « {phrase} ».",
        "Die Auszüge von {a} und {b} enthalten beide „{phrase}“.",
    ][index]
        .replace("{phrase}", phrase)
        .replace("{a}", &a.outlet)
        .replace("{b}", &b.outlet);
    if same {
        line.push_str(
            [
                " Both count as one reporting origin.",
                " Le due testate contano come una sola origine.",
                " Ambas cuentan como un solo origen.",
                " Les deux articles comptent pour une seule origine.",
                " Beide zählen als eine Berichtsquelle.",
            ][index],
        );
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source(id: &str, title: &str, text: &str) -> Source {
        Source {
            id: id.into(),
            title: title.into(),
            text: text.into(),
            url: format!("https://{id}.org/news"),
            outlet: id.into(),
            origin: id.into(),
            lang: "it".into(),
            date: "2026-04-04".into(),
            published_at: "2026-04-04T12:00:00Z".into(),
            ..Default::default()
        }
    }
    #[test]
    fn different_toll_is_context_only_and_requires_unambiguous_visible_reporting() {
        let lead = source("a", "Italia: almeno 34 morti in valanga in Trentino", "");
        let other = source(
            "b",
            "Valanga in Trentino",
            "Si temono 25 morti per la valanga in Trentino, nel nord Italia.",
        );
        let mut event = Event {
            date: lead.date.clone(),
            title: lead.title.clone(),
            sources: vec![lead],
            ..Default::default()
        };
        crate::editor::assess(
            std::slice::from_mut(&mut event),
            "it",
            &Default::default(),
            None,
            &Default::default(),
        );
        let check = |sources: Vec<Source>| {
            let related = Event {
                id: "b".into(),
                sources,
                date: event.date.clone(),
                ..Default::default()
            };
            preview(&event, &[related], "it")
        };
        let found = check(vec![other.clone()]).unwrap();
        assert_eq!(found.source, other.id);
        assert!(found.reason.contains("diversa"));
        assert!(event.insight.as_ref().unwrap().check.proofs.is_empty());
        assert!(check(vec![other.clone(), other.clone()]).is_none());
        for n in 0..10 {
            let mut s = other.clone();
            match n {
                0 => s.text = s.text.replace("morti", "feriti"),
                1 => s.title = s.title.replace("Trentino", "Veneto"),
                2 => s.text = s.text.replace("Italia", "Austria"),
                3 => s.text = s.text.replace("valanga", "frana"),
                4 => s.published_at.clear(),
                5 => s.retrospective = true,
                6 => s.local_only = true,
                7 => s.title.insert_str(0, "Rettifica "),
                8 => s.lang = "de".into(),
                _ => s.url = "http://example.org/report".into(),
            }
            assert!(check(vec![s]).is_none(), "case {n}");
        }
    }
    #[test]
    fn quantities_are_bound_to_their_roles() {
        let a = source("a", "Intercambio de 120 prisioneros de cada bando", "");
        let mut b = source(
            "b",
            "Austausch",
            "Insgesamt wurden 120 Gefangene von jeder Seite übergeben.",
        );
        assert!(useful(&a, &b));
        for text in [
            "120 Gefangene wurden übergeben.",
            "120 Tote wurden gemeldet.",
            "Mindestens 120 Gefangene von jeder Seite",
            "120 Verletzte und 120 Gefangene von jeder Seite",
        ] {
            b.text = text.into();
            assert!(!useful(&a, &b));
        }
    }
}
