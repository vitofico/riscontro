//! Paid articles need facts beyond the headline, even when many outlets
//! carry the same story. A free preview remains available below this bar.
use super::{Passage, Reporting, quotable, terms};
use crate::research::coverage_terms;
use std::collections::BTreeSet;

type Words = BTreeSet<String>;

#[derive(Default)]
struct Detail {
    words: Words,
    body: Words,
    characters: usize,
    statements: usize,
}

// Keep decimal points and digit grouping inside a statement.
fn statements(text: &str) -> impl Iterator<Item = &str> {
    let bytes = text.as_bytes();
    let mut start = 0;
    (0..=bytes.len()).filter_map(move |i| {
        if i < start {
            return None;
        }
        let mut end = match bytes.get(i) {
            Some(b'.')
                if text[start..i]
                    .split_whitespace()
                    .next_back()
                    .is_some_and(|s| {
                        matches!(
                            s,
                            "Dr" | "Dott"
                                | "Prof"
                                | "Mr"
                                | "Mrs"
                                | "Ms"
                                | "Sr"
                                | "Sra"
                                | "Mme"
                                | "Sig"
                                | "Dra"
                        )
                    }) =>
            {
                return None;
            }
            None => i,
            Some(b'.')
                if i > 0
                    && bytes[i - 1].is_ascii_digit()
                    && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) =>
            {
                return None;
            }
            Some(b'.' | b'!' | b'?' | b'\n') => i + 1,
            _ => return None,
        };
        for c in text[end..]
            .chars()
            .take_while(|c| matches!(c, '”' | '’' | '»' | '"' | ')'))
        {
            end += c.len_utf8();
        }
        let sentence = &text[start..end];
        start = end;
        (!sentence.is_empty()).then_some(sentence)
    })
}

#[test]
fn decimal_statements() {
    for number in ["3.5", "3,5", "1.234,56"] {
        let s = format!("È aumentato del {number} per cento. Fine!");
        assert_eq!(
            statements(&s).collect::<Vec<_>>(),
            [&s[..s.len() - 6], " Fine!"]
        );
    }
}

impl Detail {
    fn from(p: &Passage<'_>) -> Self {
        let title = terms(p.title);
        let mut detail = Self::default();
        // RSS descriptions often end mid-sentence or with a subscription
        // prompt. Never count that tail, even when repeated on other sites.
        let clean = p.text.replace("[…]", " ").replace("[...]", " ");
        let text = clean.split("...").next().unwrap_or_default();
        let text = text.split('…').next().unwrap_or_default();
        let clipped = text.len() != clean.len();
        for sentence in statements(text) {
            let sentence = facts_before_cta(sentence.trim());
            if clipped
                && !sentence
                    .trim_end_matches(['”', '’', '»', '"', ')'])
                    .ends_with(['.', '!', '?'])
            {
                continue;
            }
            if !quotable(sentence) || teaser(sentence) {
                continue;
            }
            let mut fresh = terms(sentence);
            detail.body.extend(fresh.iter().cloned());
            fresh.retain(|w| !title.contains(w) && !detail.words.contains(w));
            if fresh.len() >= 3 {
                detail.words.extend(fresh);
                detail.characters += sentence.chars().count();
                detail.statements += 1;
            }
        }
        detail
    }

    fn substantial(&self) -> bool {
        // A developed report or a single dense, complete paragraph.
        self.characters >= 180
            && self.words.len() >= 14
            && (self.statements >= 2 || self.words.len() >= 22)
    }

    fn complements(&self, other: &Self) -> bool {
        let a = &self.words;
        let b = &other.words;
        self.characters.min(other.characters) >= 90
            && self.characters + other.characters >= 210
            && a.len().min(b.len()) >= 6
            && self.body.intersection(&other.body).count() * 4
                < self.body.len().min(other.body.len()) * 3
            && a.union(b).count() >= 15
            && a.difference(b).count() >= 3
            && b.difference(a).count() >= 3
    }
}

fn facts_before_cta(s: &str) -> &str {
    [
        " Subscribe now",
        " Read more",
        " Leggi tutto",
        " Suscríbete",
        " Abonnez-vous",
        " Jetzt abonnieren",
    ]
    .iter()
    .filter_map(|button| s.find(button))
    .min()
    .map(|end| s[..end].trim_end_matches([' ', '·', '|', '—']))
    .unwrap_or(s)
}
fn teaser(sentence: &str) -> bool {
    let lower = sentence.to_lowercase().replace('’', "'");
    if [
        "foto:",
        "bild:",
        "bildquelle:",
        "fotonachweis:",
        "aufnahme:",
        "symbolfoto:",
    ]
    .iter()
    .any(|label| lower.starts_with(label))
        || lower.starts_with("subscribe ")
        || lower.contains("subscribe now")
        || lower.contains("subscribe to our")
        || lower.contains("our newsletter")
        || lower.starts_with("newsletter:")
    {
        return true;
    }
    [
        "read more",
        "find out more",
        "everything you need to know",
        "full article",
        "click here",
        "sign up",
        "watch the video",
        "leggi anche",
        "leggi tutto",
        "leggi l'articolo",
        "tutti i dettagli",
        "continua a leggere",
        "scopri di più",
        "abbonati",
        "iscriviti",
        "guarda il video",
        "leer más",
        "sigue leyendo",
        "suscríbete",
        "descubre más",
        "lire la suite",
        "abonnez",
        "en savoir plus",
        "weiterlesen",
        "mehr erfahren",
        "abonnieren",
        "all rights reserved",
        "terms and conditions",
        "tutti i diritti riservati",
        "todos los derechos reservados",
        "tous droits réservés",
        "alle rechte vorbehalten",
        "bildnachweis",
        "foto mit freundlicher genehmigung",
        "originally published",
        "image courtesy",
        "used with permission",
        "this article was published",
        "joint investigation by",
        "content partnership",
        "originalmente publicado",
        "imagen cortesía",
        "usada con autorización",
        "este artículo se publicó",
        "investigación conjunta de",
        "acuerdo para compartir contenido",
        "pubblicato originariamente",
        "immagine per gentile concessione",
        "inchiesta congiunta di",
        "publié initialement",
        "image reproduite avec",
        "enquête conjointe de",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}

fn reference(p: &Passage<'_>) -> bool {
    p.context_only
}

fn independent(a: &Passage<'_>, b: &Passage<'_>) -> bool {
    let mut origins = Reporting::default();
    for p in [a, b] {
        if !p.primary {
            origins.add(p.outlet, p.origin);
        }
    }
    origins.count() == 2
}

pub(super) fn enough(items: &[Passage<'_>], current: &str) -> bool {
    // Ignore timeline neighbours. Only the current story and matched
    // public search results are eligible for article admission.
    let mut direct = Vec::new();
    let mut context = Vec::new();
    for p in items
        .iter()
        .filter(|p| p.event == current || p.event == "web-background")
    {
        let detail = Detail::from(p);
        if reference(p) {
            if detail.substantial() {
                let subject = (p.outlet == "Wikipedia").then(|| coverage_terms(p.title));
                context.push((
                    coverage_terms(&format!("{} {}", p.title, p.text)),
                    subject,
                    p.title,
                ));
            }
        } else if p.usable() {
            direct.push((p, coverage_terms(p.title), detail));
        }
    }
    for (a, title, detail) in &direct {
        if a.event != current {
            continue;
        }
        if detail.substantial() {
            return true;
        }
        for (b, other, more) in &direct {
            // The station feed is already matched to a specific incident by
            // research::space across languages, including translated titles.
            let station =
                b.event != current && b.primary && b.outlet == "NASA" && b.origin == "NASA";
            let statistic = b.event != current
                && b.primary
                && b.outlet == "Istat"
                && crate::markets::same_statistic(a.title, b.title);
            if !station && !statistic && title.intersection(other).count() < 2 {
                continue;
            }
            if more.substantial() {
                return true;
            }
            if !independent(a, b) {
                continue;
            }
            if detail.complements(more) {
                return true;
            }
            // Reference material can explain an event, never establish it.
            // Two independent reports must add distinct direct information.
            if title.symmetric_difference(other).count() < 3 {
                continue;
            }
            if context.iter().any(|(topic, subject, name)| {
                // A reference in another language may have no literal overlap
                // with either headline. Require the exact concept and at least
                // two shared terms beyond its name, in addition to independence.
                if subject.is_some()
                    && let Some((concept, aliases)) = crate::markets::matched_concept(a.title)
                    && concept == *name
                {
                    let labels = coverage_terms(aliases);
                    return crate::markets::instrument(b.title) == Some(concept)
                        && title
                            .intersection(other)
                            .filter(|term| !labels.contains(*term))
                            .count()
                            >= 2;
                }
                // A shared name alone can link unrelated headlines to the same biography.
                subject
                    .as_ref()
                    .is_none_or(|name| title.intersection(other).any(|w| !name.contains(w)))
                    && (title.intersection(topic).count() >= 2
                        || other.intersection(topic).count() >= 2)
            }) {
                return true;
            }
        }
    }
    false
}

#[test]
fn distinguish_subscription_coverage_from_promotions() {
    assert!(!teaser(
        "The newsletter regulation passed after a public hearing."
    ));
    assert!(!teaser("Twelve thousand readers subscribed last year."));
    assert!(teaser("Subscribe now for details."));
    assert!(teaser("Bildnachweis: Redaktion."));
}

#[test]
fn attribution_and_enumerations_keep_sentence_boundaries() {
    let sentence = "Dr. Rossi said “One, two; three.”";
    assert_eq!(statements(sentence).collect::<Vec<_>>(), [sentence]);
    assert!(teaser("Bildquelle: Deutsche Presse Agentur"));
    assert_eq!(
        facts_before_cta("The town voted today | Subscribe now"),
        "The town voted today"
    );
}
