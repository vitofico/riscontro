//! Translate presentation text locally after source filtering and evidence
//! validation. No reader identifiers, access tokens, questions or links cross
//! this boundary. A cold or unavailable worker leaves the original intact.
use crate::types::Event;
use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

type Key = (String, String);
type Texts = HashMap<Key, String>;

fn supported(lang: &str) -> bool {
    crate::LANGUAGES.contains(&lang)
}

async fn translations(events: &[Event], lang: &str) -> Option<Texts> {
    if std::env::var("RISCONTRO_LOCAL_TRANSLATION").as_deref() != Ok("true") || !supported(lang) {
        return None;
    }
    let entries: BTreeSet<_> = events
        .iter()
        .flat_map(|e| &e.sources)
        .filter(|s| !s.social && !s.original_only() && supported(&s.lang) && s.lang != lang)
        .flat_map(|s| {
            let context = if s.local_only && s.text.is_empty() {
                &s.private_preview
            } else {
                &s.text
            };
            [&s.title, context]
                .into_iter()
                .map(move |t| (s.lang.as_str(), lang, t.as_str()))
        })
        .filter(|(_, _, text)| !text.trim().is_empty() && text.chars().count() <= 1024)
        .take(5000)
        .collect();
    lookup(entries).await
}

// Match on the public headline only. Keep successful translations through a
// transient worker outage, but never carry one across an edit or expiry.
#[derive(Default)]
pub(crate) struct HeadlineCache(Texts);
impl HeadlineCache {
    pub async fn update(&mut self, sources: &[crate::types::Source]) -> crate::live::Pivot {
        if std::env::var("RISCONTRO_LOCAL_TRANSLATION").as_deref() != Ok("true") {
            return Default::default();
        }
        let current: BTreeSet<_> = sources
            .iter()
            .filter(|s| {
                !s.social
                    && !s.original_only()
                    && supported(&s.lang)
                    && s.lang != "en"
                    && !s.title.is_empty()
                    && s.title.chars().count() <= 1024
            })
            .map(|s| (s.lang.as_str(), "en", s.title.as_str()))
            .collect();
        self.0
            .retain(|(from, text), _| current.contains(&(from.as_str(), "en", text.as_str())));
        let missing = current
            .into_iter()
            .filter(|(from, _, text)| !self.0.contains_key(&(from.to_string(), text.to_string())))
            .collect();
        if let Some(resolved) = lookup(missing).await {
            self.0.extend(resolved);
        }
        sources
            .iter()
            .filter_map(|s| {
                if s.original_only() {
                    return None;
                }
                let value = self.0.get(&(s.lang.clone(), s.title.clone()))?;
                Some((s.id.clone(), value.clone()))
            })
            .collect()
    }
}

// Restricted research stays on the loopback worker. Only request permitted
// titles, never previews, links, or the user's search terms.
pub(crate) async fn matching_titles(event: &Event, lang: &str) -> Vec<String> {
    if std::env::var("RISCONTRO_LOCAL_TRANSLATION").as_deref() != Ok("true") || !supported(lang) {
        return vec![];
    }
    let entries = event
        .sources
        .iter()
        .filter(|s| {
            s.local_only()
                && !s.social
                && !s.original_only()
                && supported(&s.lang)
                && s.lang != lang
                && !s.title.is_empty()
                && s.title.chars().count() <= 1024
        })
        .take(6)
        .map(|s| (s.lang.as_str(), lang, s.title.as_str()))
        .collect();
    lookup(entries)
        .await
        .unwrap_or_default()
        .into_values()
        .collect()
}

async fn lookup(entries: BTreeSet<(&str, &str, &str)>) -> Option<Texts> {
    if entries.is_empty() {
        return None;
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build()
        .ok()?;
    let mut res = client
        .post("http://127.0.0.1:53941/")
        .json(&entries)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 6_000_000 {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let results: Vec<Option<String>> = serde_json::from_slice(&bytes).ok()?;
    if results.len() != entries.len() {
        return None;
    }
    Some(
        entries
            .into_iter()
            .zip(results)
            .filter_map(|((from, _, original), value)| {
                let output = value?;
                if !usable(original, &output) {
                    return None;
                }
                Some(((from.into(), original.into()), output))
            })
            .collect(),
    )
}

fn usable(original: &str, output: &str) -> bool {
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    !output.trim().is_empty()
        && output.len() <= original.len() * 5 + 60
        && !output.chars().any(char::is_control)
        && !output.contains("<unk>")
        && digits(original) == digits(output)
}

fn apply(events: &mut [Event], lang: &str, texts: &Texts) {
    // Restore feed text only on the filtered presentation copy. Evidence,
    // indexing and hosted model requests never include private previews.
    for source in events.iter_mut().flat_map(|event| &mut event.sources) {
        let preview = std::mem::take(&mut source.private_preview);
        if source.local_only && !source.social && source.text.is_empty() {
            source.text = preview;
        }
    }
    let translated = |from: &str, text: &str| {
        if from == lang {
            Some(text.to_owned())
        } else {
            texts.get(&(from.to_owned(), text.to_owned())).cloned()
        }
    };
    let labels = match lang {
        "fr" => ["Autre source", "Sur le même sujet", "Titre seul"],
        "de" => ["Weitere Quelle", "Zum Thema", "Nur Schlagzeile"],
        "es" => ["Otra fuente", "Noticia relacionada", "Solo titular"],
        "it" => ["Altra fonte", "Notizia collegata", "Solo titolo"],
        _ => ["Another source", "Related coverage", "Headline only"],
    };
    let machine = match lang {
        "fr" => "Traduction automatique",
        "de" => "Maschinelle Übersetzung",
        "es" => "Traducción automática",
        "it" => "Traduzione automatica",
        _ => "Machine translation",
    };
    let attribution = |foreign: bool, label: &str| {
        if foreign {
            format!("{label} · {machine}")
        } else {
            label.to_owned()
        }
    };
    let titles: HashMap<_, _> = events
        .iter()
        .filter_map(|e| {
            let first = e.sources.first()?;
            if first.original_only() && first.lang != lang {
                return None;
            }
            Some((
                e.id.clone(),
                (
                    e.date.clone(),
                    translated(&first.lang, &e.title)?,
                    first.lang != lang,
                ),
            ))
        })
        .collect();
    for e in events {
        let Some((_, title, _)) = titles.get(&e.id) else {
            continue;
        };
        let Some(lead) = e.sources.first() else {
            continue;
        };
        e.title.clone_from(title);
        e.display_lang = lang.into();
        let excerpt = e.sources.iter().enumerate().find_map(|(i, s)| {
            if s.social
                || (s.original_only() && s.lang != lang)
                || s.text.trim().is_empty()
                || s.text.trim() == s.title.trim()
            {
                return None;
            }
            let text = translated(&s.lang, &s.text)?;
            Some(if i == 0 {
                text
            } else {
                format!(
                    "{} · {} — {text}",
                    attribution(s.lang != lang, labels[0]),
                    s.outlet
                )
            })
        });
        let other = || {
            e.sources
                .iter()
                .skip(1)
                .filter(|s| !s.social && !s.original_only())
                .find_map(|s| {
                    let headline = translated(&s.lang, &s.title)?;
                    (headline != e.title).then(|| {
                        format!(
                            "{} · {} — {headline}",
                            attribution(s.lang != lang, labels[0]),
                            s.outlet
                        )
                    })
                })
        };
        let related = || {
            e.timeline
                .iter()
                .filter_map(|id| titles.get(id))
                .find(|(_, headline, _)| headline != title)
                .map(|(date, headline, foreign)| {
                    format!("{} · {date} — {headline}", attribution(*foreign, labels[1]))
                })
        };
        let (kind, summary) = if let Some(text) = excerpt {
            ("excerpt", text)
        } else if let Some(text) = other() {
            ("headline", text)
        } else if let Some(text) = related() {
            ("related", text)
        } else {
            let mut context = vec![
                labels[2],
                lead.outlet.as_str(),
                e.date.as_str(),
                e.topic.as_str(),
            ];
            context.extend(e.places.iter().take(2).map(String::as_str));
            context.retain(|v| !v.is_empty());
            ("metadata", context.join(" · "))
        };
        e.summary_kind = kind.into();
        e.summary = summary;
    }
}
// Keep original excerpts available while a language pack warms up or when
// the publisher only allows the original. Never overwrite a translated excerpt.
fn show_previews(events: &mut [Event]) {
    for event in events {
        if event.summary_kind == "excerpt"
            || (event.summary_kind.is_empty() && !event.summary.is_empty())
        {
            continue;
        }
        if let Some((index, source)) = event
            .sources
            .iter()
            .enumerate()
            .find(|(_, s)| !s.social && !s.text.is_empty())
        {
            let translated_title =
                !event.display_lang.is_empty() && event.display_lang != source.lang;
            event.summary = if index == 0 && !translated_title {
                source.text.clone()
            } else {
                format!(
                    "{} · {} — {}",
                    source.outlet,
                    source.lang.to_uppercase(),
                    source.text
                )
            };
            event.summary_kind = "excerpt".into();
        }
    }
}

pub async fn present(events: &mut [Event], lang: &str) {
    let texts = translations(events, lang).await.unwrap_or_default();
    apply(events, lang, &texts);
    show_previews(events);
}

// Prepare all five presentations from the shared public feed. Per-reader
// rendering still reconstructs context solely from the visible source set.
pub async fn warm(db: crate::store::Database) {
    loop {
        if let Ok(events) = db.events("en").await
            && !events.is_empty()
        {
            for target in crate::LANGUAGES {
                let _ = translations(&events, target).await;
            }
        }
        tokio::time::sleep(Duration::from_secs(90)).await;
    }
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires local translation worker and installed packs"]
async fn local_worker() {
    let mut batch = Vec::new();
    for (from, text) in [
        ("en", "Parliament approved the reform"),
        ("es", "El gobierno anunció el presupuesto"),
        ("it", "Il sindaco presenta il progetto"),
        ("de", "Die Schule bleibt geschlossen"),
        ("fr", "Le conseil municipal vote le projet de loi"),
    ] {
        batch.push(Event {
            id: from.into(),
            title: text.into(),
            sources: vec![crate::types::Source {
                title: text.into(),
                lang: from.into(),
                local_only: true,
                private_preview: format!("{text} 2026."),

                ..Default::default()
            }],
            ..Default::default()
        });
    }
    for lang in ["fr", "en", "es", "it", "de"] {
        let mut localized = batch.clone();
        for _ in 0..15 {
            localized.clone_from(&batch);
            present(&mut localized, lang).await;
            if localized.iter().all(|e| {
                e.display_lang == lang && e.summary_kind == "excerpt" && !e.summary.contains(" — ")
            }) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        assert_eq!(
            localized
                .iter()
                .map(|e| e.title.as_str())
                .collect::<BTreeSet<_>>()
                .len(),
            batch.len()
        );
        for (original, display) in batch.iter().zip(&localized) {
            assert_eq!(original.sources[0].title, display.sources[0].title);
            assert_eq!(original.sources[0].private_preview, display.sources[0].text);
            assert_eq!(display.summary_kind, "excerpt");
            assert!(
                display.summary.contains("2026") && !display.summary.contains(" — "),
                "{lang}: {}",
                display.summary
            );
            assert_eq!(
                display.summary == display.sources[0].text,
                original.id == lang
            );
            assert_eq!(
                original.title == display.title,
                original.id == lang,
                "{lang}: {display:?}"
            );
        }
        assert!(
            localized
                .iter()
                .all(|e| e.display_lang == lang && !e.title.contains('▁') && !e.summary.is_empty()),
            "{lang}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Source;
    #[test]
    fn private_summary_is_translated_only_for_eligible_sources() {
        let preview = "Le pont ouvre demain.";
        let texts = Texts::from([(
            ("fr".into(), preview.into()),
            "Il ponte apre domani.".into(),
        )]);
        for (outlet, expected) in [("Le Monde", "Il ponte apre domani."), ("EL PAÍS", preview)] {
            let mut events = [Event {
                title: "Ponte".into(),
                sources: vec![
                    Source {
                        lang: "it".into(),
                        title: "Ponte".into(),
                        ..Default::default()
                    },
                    Source {
                        outlet: outlet.into(),
                        lang: "fr".into(),
                        local_only: true,
                        private_preview: preview.into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }];
            apply(&mut events, "it", &texts);
            show_previews(&mut events);
            assert_eq!(events[0].sources[1].text, preview);
            assert!(events[0].summary.contains(expected));
            assert!(events[0].summary.contains(outlet));
            assert_eq!(
                events[0].summary.contains("Traduzione automatica"),
                outlet == "Le Monde"
            );
        }
    }

    #[test]
    fn original_only_ignores_even_an_identical_cached_headline() {
        let mut events = [Event {
            title: "Noticias".into(),
            sources: vec![Source {
                outlet: "EL PAÍS".into(),
                lang: "es".into(),
                title: "Noticias".into(),
                ..Default::default()
            }],
            ..Default::default()
        }];
        apply(
            &mut events,
            "en",
            &Texts::from([(("es".into(), "Noticias".into()), "News".into())]),
        );
        assert_eq!(events[0].title, "Noticias");
        assert!(events[0].display_lang.is_empty());
    }
    #[test]
    fn presentation_preserves_sources_versions_and_labels_related_headlines() {
        let mut events = vec![
            Event {
                id: "x".into(),
                title: "One".into(),
                version: 8,
                timeline: vec!["y".into()],
                sources: vec![Source {
                    lang: "en".into(),
                    title: "One".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            Event {
                id: "y".into(),
                title: "Zwei".into(),
                sources: vec![Source {
                    lang: "de".into(),
                    title: "Zwei".into(),
                    text: "Details".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        ];
        let mut cold = events.clone();
        apply(&mut cold, "de", &Texts::new());
        assert_eq!(cold[0].title, "One");
        assert!(cold[0].display_lang.is_empty());
        apply(
            &mut events,
            "de",
            &Texts::from([(("en".into(), "One".into()), "Eins".into())]),
        );
        assert_eq!(events[0].title, "Eins");
        assert_eq!(events[0].version, 8);
        assert_eq!(events[0].sources[0].title, "One");
        assert!(events[0].summary.contains("Zum Thema"));
        assert_eq!(events[0].summary_kind, "related");
        assert_eq!(events[1].summary, "Details");
        assert!(!usable("10 votes", "100 Stimmen"));
        assert!(usable("10 votes", "10 Stimmen"));
    }
}

#[test]
fn original_preview_replaces_metadata_without_translating_the_publisher() {
    let source = crate::types::Source {
        outlet: "Le Monde".into(),
        lang: "fr".into(),
        local_only: true,
        private_preview: "Un aperçu.".into(),
        ..Default::default()
    };
    let mut events = [Event {
        sources: vec![source],
        summary_kind: "metadata".into(),
        display_lang: "it".into(),
        ..Default::default()
    }];
    apply(&mut events, "it", &Texts::new());
    show_previews(&mut events);
    let e = &events[0];
    assert_eq!(e.summary, "Le Monde · FR — Un aperçu.");
    assert_eq!(e.sources[0].text, "Un aperçu.");
    assert_eq!(e.summary_kind, "excerpt");
    assert!(
        !serde_json::to_string(e)
            .unwrap()
            .contains("private_preview")
    );
}
