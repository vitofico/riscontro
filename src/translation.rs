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

fn distinct_inputs<T: Ord>(items: impl Iterator<Item = T>, limit: usize) -> BTreeSet<T> {
    let mut entries = BTreeSet::new();
    for item in items {
        if entries.len() == limit {
            break;
        }
        entries.insert(item);
    }
    entries
}

#[test]
fn repeated_titles_dont_exhaust_translation_budget() {
    let items = std::iter::repeat_n("wire", 5000).chain(["new", "extra"]);
    assert_eq!(distinct_inputs(items, 2), BTreeSet::from(["wire", "new"]));
}

// Limit preview input to a complete sentence prefix. Retain the full
// original as the display lookup key, and never truncate headlines.
fn preview(text: &str) -> &str {
    let Some((limit, _)) = text.char_indices().nth(1024) else {
        return text;
    };
    let prefix = &text[..limit];
    for (offset, c) in prefix.char_indices().rev() {
        if !matches!(c, '.' | '?' | '!' | '…') {
            continue;
        }
        let end = offset + c.len_utf8();
        let rest = &text[end..];
        if rest.starts_with(char::is_whitespace)
            && rest.trim_start().starts_with(char::is_uppercase)
            && !prefix[..offset]
                .split_whitespace()
                .next_back()
                .is_some_and(|s| {
                    s.chars().count() <= 2 || matches!(s, "Prof" | "Dott" | "Mrs" | "Dra")
                })
        {
            return &text[..end];
        }
    }
    ""
}

#[test]
fn translation_preview_keeps_complete_sentences() {
    let s = format!("Price 1.25 today. Next {}", "word ".repeat(260));
    assert_eq!(preview(&s), "Price 1.25 today.");
    assert_eq!(preview(&"x".repeat(1025)), "");
}
type Input<'a> = (&'a str, &'a str, &'a str);

fn translation_page(entries: &[Input<'_>], round: usize) -> std::ops::Range<usize> {
    // Match both limits enforced by the local worker, including JSON escaping.
    let mut pages = Vec::new();
    let mut start = 0;
    let mut bytes = 2;
    for (index, entry) in entries.iter().enumerate() {
        let size = serde_json::to_vec(entry).expect("translation tuple").len();
        if index - start >= 5000 || bytes + size + usize::from(index > start) > 3_000_000 {
            pages.push(start..index);
            start = index;
            bytes = 2;
        }
        bytes += size + usize::from(index > start);
    }
    pages.push(start..entries.len());
    pages[round % pages.len()].clone()
}

#[test]
fn warm_cycle_advances_by_distinct_inputs_and_json_bytes() {
    let mut entries = vec![("it", "en", "headline"); 5001];
    entries[5000].2 = "late";
    assert_eq!(translation_page(&entries, 0), 0..5000);
    assert_eq!(translation_page(&entries, 1), 5000..5001);
    let heavy = "界".repeat(1024);
    let entries = vec![("it", "en", heavy.as_str()); 1200];
    let first = translation_page(&entries, 0);
    assert!(first.end < 1200);
    assert_eq!(translation_page(&entries, 1), first.end..1200);
    assert!(serde_json::to_vec(&entries[first]).unwrap().len() <= 3_000_000);
}

async fn translations(events: &[Event], lang: &str, warm: Option<usize>) -> Option<Texts> {
    if std::env::var("RISCONTRO_LOCAL_TRANSLATION").as_deref() != Ok("true") || !supported(lang) {
        return None;
    }
    let eligible = events
        .iter()
        .flat_map(|e| &e.sources)
        .filter(|s| !s.social && supported(&s.lang) && s.lang != lang);
    let titles = eligible
        .clone()
        .map(|s| (s.lang.as_str(), lang, s.title.as_str()));
    let details = eligible.map(|s| {
        let context = if s.local_only && s.text.is_empty() {
            &s.private_preview
        } else {
            &s.text
        };
        (s.lang.as_str(), lang, preview(context))
    });
    let mut seen = BTreeSet::new();
    let entries = titles
        .chain(details)
        .filter(|(_, _, text)| !text.trim().is_empty() && text.chars().count() <= 1024)
        .filter(|item| seen.insert(*item))
        .collect::<Vec<_>>();
    let total = entries.len();
    let page = translation_page(&entries, warm.unwrap_or(0));
    // Keep interactive priority on the first page. Fetch already warm overflow
    // without queueing extra translation work or extending the request deadline.
    let cached = async {
        let mut texts = Texts::new();
        if warm.is_none() {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
            let mut start = page.end;
            while start < entries.len() {
                let end = start + translation_page(&entries[start..], 0).end;
                let Ok(Some(found)) = tokio::time::timeout_at(
                    deadline,
                    checked_lookup(entries[start..end].to_vec(), &mut BTreeSet::new(), true),
                )
                .await
                else {
                    break;
                };
                texts.extend(found);
                start = end;
            }
        }
        texts
    };
    let (mut result, overflow) =
        tokio::join!(ordered_lookup(entries[page.clone()].to_vec()), cached);
    if !overflow.is_empty() {
        result.get_or_insert_with(Texts::new).extend(overflow);
    }
    let translated = result.as_ref().map_or(0, Texts::len);
    eprintln!(
        "Edition translation target={lang} translated={translated} pending={} unsupported={}",
        total - translated,
        events
            .iter()
            .flat_map(|e| &e.sources)
            .filter(|s| !s.social && !supported(&s.lang))
            .count()
    );
    result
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

pub(crate) async fn present_leads(posts: &mut Vec<serde_json::Value>, lang: &str) {
    if lang != "it" {
        return;
    }
    let texts = if std::env::var("RISCONTRO_LOCAL_TRANSLATION").as_deref() == Ok("true") {
        let entries = posts
            .iter()
            .filter_map(|p| Some((p["lang"].as_str()?, lang, p["title"].as_str()?)))
            .filter(|(from, _, title)| {
                supported(from)
                    && *from != lang
                    && !title.is_empty()
                    && title.chars().count() <= 1024
            })
            .collect();
        lookup(entries).await.unwrap_or_default()
    } else {
        Texts::new()
    };
    italian_leads(posts, &texts);
}

fn italian_leads(posts: &mut Vec<serde_json::Value>, texts: &Texts) {
    posts.retain_mut(|p| {
        if p["lang"] == "it" {
            return true;
        }
        let (Some(from), Some(title)) = (p["lang"].as_str(), p["title"].as_str()) else {
            return false;
        };
        let Some(value) = texts.get(&(from.into(), title.into())) else {
            return false;
        };
        if value.trim().is_empty() || value.trim() == title.trim() {
            return false;
        }
        p["original_lang"] = from.into();
        p["lang"] = "it".into();
        p["title"] = value.clone().into();
        true
    });
}
#[test]
fn translated_posts_preserve_links_and_drop_missing_translations() {
    use serde_json::json;
    let mut posts = vec![
        json!({"lang":"it","title":"Notizia"}),
        json!({"lang":"en","title":"New study","url":"post"}),
        json!({"lang":"es","title":"Sin cambios"}),
        json!({"lang":"fr","title":"Absent"}),
    ];
    italian_leads(
        &mut posts,
        &Texts::from([
            (("en".into(), "New study".into()), "Nuovo studio".into()),
            (("es".into(), "Sin cambios".into()), "Sin cambios".into()),
        ]),
    );
    assert_eq!(posts.len(), 2);
    assert_eq!(
        posts[1],
        json!({"lang":"it","original_lang":"en","title":"Nuovo studio","url":"post"})
    );
}

async fn lookup(entries: BTreeSet<(&str, &str, &str)>) -> Option<Texts> {
    ordered_lookup(entries.into_iter().collect()).await
}
async fn ordered_lookup(entries: Vec<(&str, &str, &str)>) -> Option<Texts> {
    checked_lookup(entries, &mut BTreeSet::new(), false).await
}

async fn checked_lookup(
    entries: Vec<(&str, &str, &str)>,
    rejected: &mut BTreeSet<(String, String)>,
    cache_only: bool,
) -> Option<Texts> {
    if entries.is_empty() {
        return None;
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build()
        .ok()?;
    async fn request(
        client: &reqwest::Client,
        entries: &[(&str, &str, &str)],
        poll: bool,
    ) -> Option<(Vec<Option<String>>, bool)> {
        let mut res = client
            .post("http://127.0.0.1:53941/")
            .header("X-Cache-Only", if poll { "1" } else { "0" })
            .json(entries)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let pending = res.headers().get("X-Pending").is_some_and(|h| h == "1");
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

        Some((results, pending))
    }
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    let (mut results, pending) =
        tokio::time::timeout_at(deadline, request(&client, &entries, cache_only))
            .await
            .ok()??;
    // The worker continues translating after returning a partial response.
    // Retry only missing positions. Cache-only reads cannot enqueue duplicates.
    if pending && !cache_only {
        let missing: Vec<_> = results
            .iter()
            .enumerate()
            .filter_map(|(i, row)| row.is_none().then_some(i))
            .collect();
        for indices in missing.chunks(32).take(2) {
            let rows: Vec<_> = indices.iter().map(|&i| entries[i]).collect();
            let Ok(Some((partial, _))) =
                tokio::time::timeout_at(deadline, request(&client, &rows, true)).await
            else {
                break;
            };
            for (&index, value) in indices.iter().zip(partial) {
                results[index] = value
            }
        }
    }
    Some(
        entries
            .into_iter()
            .zip(results)
            .filter_map(|((from, _, original), value)| {
                let output = value?;
                if !usable(original, &output) {
                    rejected.insert((from.to_string(), original.to_string()));
                    return None;
                }
                Some(((from.into(), original.into()), output))
            })
            .collect(),
    )
}

fn usable(original: &str, output: &str) -> bool {
    let digits = |s: &str| {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    !output.trim().is_empty()
        && output.len() <= original.len() * 5 + 60
        && !output.chars().any(char::is_control)
        && !output.contains("<unk>")
        && digits(original) == digits(output)
}

// A display-only digest. Keep originals and model evidence untouched.
#[derive(serde::Serialize)]
pub(crate) struct ReadingItem {
    id: String,
    text: String,
    headline: bool,
    translated: bool,
    translation_withheld: bool,
}

pub(crate) async fn source_reading<'a>(
    sources: impl Iterator<Item = &'a crate::types::Source>,
    lang: &str,
) -> Vec<ReadingItem> {
    let mut choices: Vec<_> = sources
        .filter(|s| !s.social && !s.local_only())
        .filter_map(|s| {
            let headline = s.text.trim().is_empty()
                || s.text.split_whitespace().eq(s.title.split_whitespace());
            let text = if headline { &s.title } else { &s.text };
            let text = text.trim();
            (!text.is_empty()).then_some((s, text, headline))
        })
        .collect();
    let lead = choices.first().map(|(s, _, _)| s.id.as_str());
    // Reserve room for the original event, even when today's headlines
    // and snippets would otherwise exhaust all four preview slots.
    choices.sort_by_key(|(s, _, headline)| (*headline, !s.context_only));
    let mut outlets = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let choices: Vec<_> = choices
        .into_iter()
        .filter(|(s, text, _)| {
            let outlet = s.outlet.trim().to_lowercase();
            let key = text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            !outlets.contains(&outlet) && seen.insert(key) && outlets.insert(outlet)
        })
        .take(12)
        .collect();
    let mut rejected = BTreeSet::new();
    let translations = if supported(lang)
        && std::env::var("RISCONTRO_LOCAL_TRANSLATION").as_deref() == Ok("true")
    {
        checked_lookup(
            choices
                .iter()
                .filter(|(s, t, _)| {
                    s.lang != lang && supported(&s.lang) && t.chars().count() <= 1024
                })
                .map(|(s, t, _)| (s.lang.as_str(), lang, *t))
                .collect(),
            &mut rejected,
            false,
        )
        .await
        .unwrap_or_default()
    } else {
        Texts::new()
    };
    let mut has_context = false;
    let mut included_headline = false;
    choices
        .into_iter()
        .filter_map(|(s, text, headline)| {
            let translated = translations.get(&(s.lang.clone(), text.to_owned()));
            let translation_withheld = rejected.contains(&(s.lang.clone(), text.to_owned()));
            if !translation_withheld
                && lang == "it"
                && s.lang != lang
                && translated.is_none_or(|t| t.trim() == text)
            {
                return None;
            }
            has_context |= s.context_only && !headline;
            // Keep at most one current headline beside an explanatory
            // excerpt. All reports remain available in the source list.
            if headline && has_context {
                if s.context_only || lead == Some(s.id.as_str()) || included_headline {
                    return None;
                }
                included_headline = true;
            }
            Some(ReadingItem {
                id: s.id.clone(),
                text: translated.cloned().unwrap_or_else(|| text.to_owned()),
                headline,
                translation_withheld,
                translated: translated.is_some(),
            })
        })
        .take(4)
        .collect()
}

#[tokio::test]
async fn source_reading_prefers_distinct_public_excerpts_and_keeps_originals() {
    let sources: Vec<_> = (0..9)
        .map(|i| crate::types::Source {
            id: i.to_string(),
            lang: "it".into(),
            outlet: format!("Daily {}", i / 2),
            title: format!("Titolo {i}"),
            text: match i {
                0 | 2 | 6 => "Testo ripreso".into(),
                3 => "Particolare diverso".into(),
                4 => "Segreto".into(),
                _ => String::new(),
            },
            social: i == 0,
            local_only: i == 4,
            ..Default::default()
        })
        .collect();
    let items = source_reading(sources.iter(), "it").await;
    assert_eq!(
        items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        ["2", "1", "5", "7"]
    );
    assert!(!items[0].headline && items[1].headline);
    assert_eq!(items[0].text, "Testo ripreso");
    assert!(!items.iter().any(|i| i.translated || i.text == "Segreto"));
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
            texts
                .get(&(from.to_owned(), text.to_owned()))
                .filter(|t| lang != "it" || t.trim() != text.trim())
                .cloned()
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
            if s.social || s.text.trim().is_empty() || s.text.trim() == s.title.trim() {
                return None;
            }
            let text = translated(
                &s.lang,
                if s.lang == lang {
                    &s.text
                } else {
                    preview(&s.text)
                },
            )?;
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
                .filter(|s| !s.social)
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

// Translate only the already verified public evidence. Keep originals for
// inspection, and retry local translation on cache hits without regenerating.
pub(crate) async fn citations(
    claims: &mut [crate::types::Claim],
    event: &Event,
    context: &[Event],
    lang: &str,
) {
    if !supported(lang) || std::env::var("RISCONTRO_LOCAL_TRANSLATION").as_deref() != Ok("true") {
        return;
    }
    let langs: HashMap<_, _> = std::iter::once(event)
        .chain(context)
        .flat_map(|e| &e.sources)
        .filter(|s| !s.social && !s.local_only() && s.lang != lang && supported(&s.lang))
        .map(|s| (&s.id, s.lang.as_str()))
        .collect();
    let entries = distinct_inputs(
        claims
            .iter()
            .flat_map(|c| &c.passages)
            .filter(|p| p.text.chars().count() <= 1024)
            .filter_map(|p| Some((*langs.get(&p.source)?, lang, p.text.as_str()))),
        48,
    );
    let mut rejected = BTreeSet::new();
    let Some(translations) =
        checked_lookup(entries.into_iter().collect(), &mut rejected, false).await
    else {
        return;
    };
    for passage in claims.iter_mut().flat_map(|c| &mut c.passages) {
        if let Some(from) = langs.get(&passage.source) {
            passage.translation_withheld =
                rejected.contains(&(from.to_string(), passage.text.clone()));
            passage.translation = translations
                .get(&(from.to_string(), passage.text.clone()))
                .filter(|t| t.trim() != passage.text.trim())
                .cloned();
        }
    }
}

fn compact_previews(events: &mut [Event]) {
    for source in events.iter_mut().flat_map(|e| &mut e.sources) {
        if matches!(source.outlet.as_str(), "Pressenza" | "Global Voices")
            && source.text.chars().nth(240).is_some()
        {
            source.text = crate::live::card_excerpt(&source.text);
        }
    }
}

pub async fn present(events: &mut [Event], lang: &str) {
    compact_previews(events);
    let texts = translations(events, lang, None).await.unwrap_or_default();
    apply(events, lang, &texts);
    // The Italian edition must not fill a missing translated excerpt with
    // a foreign preview. Source details still contain the original wording.
    if lang != "it" {
        show_previews(events);
    }
}

pub(crate) fn retain_readable(events: &mut Vec<Event>, lang: &str) {
    if lang != "it" {
        return;
    }
    events.retain(|e| e.display_lang == lang && !e.title.trim().is_empty());
    let visible: BTreeSet<_> = events.iter().map(|e| e.id.clone()).collect();
    for e in events {
        e.links.retain(|l| visible.contains(&l.id));
        e.history_gap |= e.timeline.iter().any(|id| !visible.contains(id));
        e.more_history.retain(|id| visible.contains(id));
        e.timeline.retain(|id| visible.contains(id));
    }
}

#[cfg(test)]
mod italian_edition {
    use super::*;
    use crate::types::Source;
    fn story(id: &str, lang: &str, outlet: &str) -> Event {
        Event {
            id: id.into(),
            title: id.into(),
            sources: vec![Source {
                id: id.into(),
                outlet: outlet.into(),
                title: id.into(),
                lang: lang.into(),
                text: "El presidente dice".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn only_italian_or_translated_cards_keep_links_and_original_evidence() {
        let mut cards = vec![
            story("Notizia", "it", "RaiNews"),
            story("Finlandia convoca", "es", "El Mundo"),
            story("Flights resume", "en", "Daily"),
            story("Untranslated", "en", "Other"),
            story("Sin cambios", "es", "News"),
        ];
        cards[0].sources[0].text.clear();
        cards[0].timeline = vec!["Finlandia convoca".into(), "Flights resume".into()];
        let texts = Texts::from([
            (
                ("en".into(), "Flights resume".into()),
                "Riprendono i voli".into(),
            ),
            (
                ("es".into(), "Finlandia convoca".into()),
                "Finlandia".into(),
            ),
            (("es".into(), "Sin cambios".into()), "Sin cambios".into()),
        ]);
        apply(&mut cards, "it", &texts);
        retain_readable(&mut cards, "it");
        assert_eq!(cards.len(), 3);
        assert_eq!(cards[0].timeline, ["Finlandia convoca", "Flights resume"]);
        assert_eq!(cards[1].title, "Finlandia");
        assert_eq!(cards[1].sources[0].title, "Finlandia convoca");
        assert_eq!(cards[2].title, "Riprendono i voli");
        assert!(!cards[2].summary.contains("presidente"));
        assert_eq!(cards[2].sources[0].title, "Flights resume");
    }

    #[tokio::test]
    async fn italian_previews_never_restore_untranslated_secondary_text() {
        let mut cards = vec![story("Notizia", "it", "RaiNews")];
        cards[0].sources[0].text.clear();
        cards[0]
            .sources
            .push(story("Noticias", "es", "EL PAÍS").sources.remove(0));
        present(&mut cards, "it").await;
        assert!(!cards[0].summary.contains("presidente"));
        assert_eq!(cards[0].sources[1].text, "El presidente dice");
    }
}

// Prepare all five presentations from the shared public feed. Per-reader
// rendering still reconstructs context solely from the visible source set.
pub async fn warm(db: crate::store::Database) {
    let mut round: usize = 0;
    loop {
        if let Ok(mut events) = db.events("en").await
            && !events.is_empty()
        {
            compact_previews(&mut events);
            for target in crate::LANGUAGES {
                let _ = translations(&events, target, Some(round)).await;
            }
            round = round.wrapping_add(1);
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
        for (outlet, expected) in [
            ("Le Monde", "Il ponte apre domani."),
            ("EL PAÍS", "Il ponte apre domani."),
        ] {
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
            assert!(events[0].summary.contains("Traduzione automatica"));
        }
    }

    #[test]
    fn newspaper_uses_the_same_translation_cache() {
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
        assert_eq!(events[0].title, "News");
        assert_eq!(events[0].display_lang, "en");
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
        assert!(!usable("10.5 votes", "1.05 Stimmen"));
        assert!(usable("10.5 votes", "10,5 Stimmen"));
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

pub(crate) async fn proof_texts(
    sources: &[&crate::types::Source],
    lang: &str,
) -> Vec<Option<String>> {
    let entries = sources
        .iter()
        .filter(|s| supported(&s.lang) && s.lang != lang)
        .map(|s| (s.lang.as_str(), lang, s.text.as_str()))
        .collect();
    let translations = if std::env::var("RISCONTRO_LOCAL_TRANSLATION").as_deref() == Ok("true") {
        lookup(entries).await.unwrap_or_default()
    } else {
        Texts::new()
    };
    sources
        .iter()
        .map(|s| {
            if s.lang == lang || s.lang == "und" {
                Some(s.text.clone())
            } else {
                translations.get(&(s.lang.clone(), s.text.clone())).cloned()
            }
        })
        .collect()
}
