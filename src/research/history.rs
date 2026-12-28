//! Look for the preceding decision separately from the latest development.
//! Search terms and cutoffs come from the public seed, even for a private story.
use super::*;
use chrono::NaiveDate;

pub(super) fn topic(title: &str) -> TitleTerms {
    let mut keys = coverage_terms(title);
    if keys.contains("kiev") {
        keys.insert("ukraine".into());
    }
    keys
}

fn has(keys: &TitleTerms, words: &str) -> bool {
    words.split_whitespace().any(|w| keys.contains(w))
}

fn subject(keys: &TitleTerms) -> Option<&'static str> {
    let mut places = [
        "ukraine", "gaza", "lebanon", "sudan", "yemen", "iran", "syria", "myanmar", "israel",
    ]
    .into_iter()
    .filter(|k| keys.contains(*k));
    let first = places.next()?;
    // Israel may be named as the other party. Reject a multi-conflict roundup.
    if places.any(|other| {
        other != "israel" || !matches!(first, "gaza" | "lebanon" | "iran" | "syria" | "yemen")
    }) {
        return None;
    }
    Some(first)
}

// For biographies and appointments keep a name intact. The first
// capitalized word often names the organization, e.g. “Onu, Catherine Pollard”.
pub(super) fn subject_words(title: &str) -> Vec<String> {
    let words = keywords(title);
    for clause in title.split(|c: char| !c.is_alphabetic() && !c.is_whitespace()) {
        let tokens: Vec<_> = clause.split_whitespace().collect();
        for pair in tokens.windows(2) {
            if pair.iter().all(|w| {
                w.starts_with(char::is_uppercase)
                    && w.chars().skip(1).all(char::is_lowercase)
                    && (3..=32).contains(&w.chars().count())
            }) && words.contains(&pair[0].to_lowercase())
            {
                return pair.iter().map(|w| w.to_lowercase()).collect();
            }
        }
    }
    words
}

fn query(source: &Source) -> Option<(String, Vec<String>)> {
    if source.social || source.local_only() || source.context_only {
        return None;
    }
    let keys = topic(&source.title);
    if keys.contains("ceasefire") && !keys.contains("trade") {
        return Some((
            "en".into(),
            vec![subject(&keys)?.into(), "ceasefire".into()],
        ));
    }
    let words = subject_words(&source.title);
    (words.len() == 2 && keys.len() >= 4).then(|| (source.lang.clone(), words))
}

pub(super) fn same_pause(seed: &Source, report: &Source) -> bool {
    let a = topic(&seed.title);
    let b = topic(&report.title);
    if !a.contains("ceasefire")
        || !b.contains("ceasefire")
        || has(&b, "energy trade tariff tariffs commercial commerciale")
            != has(&a, "energy trade tariff tariffs commercial commerciale")
    {
        return false;
    }
    if subject(&a).is_none() || subject(&a) != subject(&b) {
        return false;
    }
    // A separate arrangement in the same conflict is not this agreement.
    !["easter", "ramadan", "christmas"].iter().any(|w| {
        a.contains(*w)
            && ["easter", "ramadan", "christmas"]
                .iter()
                .any(|v| v != w && b.contains(*v))
    })
}

pub(super) fn earlier_step(seed: &Source, report: &Source) -> bool {
    let a = topic(&seed.title);
    let b = topic(&report.title);
    if a.contains("ceasefire")
        || report.title.contains('?')
        || expansion::attack(&b)
        || has(&b, "earthquake landslide floods dead injured")
    {
        return false;
    }
    let shared: TitleTerms = a.intersection(&b).cloned().collect();
    if shared.len() < 3 {
        return false;
    }
    let proper: TitleTerms = seed
        .title
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.starts_with(char::is_uppercase))
        .flat_map(coverage_terms)
        .collect();
    !proper.is_disjoint(&shared)
        && !expansion::subject_only(&a, &b, &report.title, shared.len())
        // A more detailed account of the same step across midnight
        // still belongs in current coverage.
        && has(
            &b.difference(&a).cloned().collect(),
            "proposes approves rejects announces announced unveils unveiled introduces introduced launch launched signed agreed began starts investigation ruling study researchers discovered mechanism trial results ban regulation agreement annuncia annunciato accordo intesa firma firmato studio ricerca scoperta sentenza divieto regole lancia presenta propone autorizza entra vigore anuncia acuerdo firma estudio descubre investigación lance annonce accord etude arret studie beschluss",
        )
        && b.difference(&a).count() >= 2
}

fn history_url(source: &Source, lang: &str, words: &[String]) -> Option<Url> {
    let date = NaiveDate::parse_from_str(&source.date, "%Y-%m-%d").ok()?;
    let earliest = date.checked_sub_days(chrono::Days::new(8))?;
    let mut terms = words.to_vec();
    terms.push(format!("after:{earliest} before:{date}"));
    news_url(lang, &terms)
}

// Never follow a search result link. Only request the matching public
// press release from the same fixed GOV.UK Content API.
fn statement_url(path: &str) -> Option<Url> {
    let slug = path.strip_prefix("/government/news/")?;
    if slug.is_empty()
        || slug.len() > 190
        || !slug.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return None;
    }
    Url::parse(&format!("https://www.gov.uk/api/content{path}")).ok()
}

// Shared policy words alone are weak evidence. Require a common named
// anchor and reject competing named places or organisations on either side.
fn shared_anchor(a: &str, b: &str) -> bool {
    let names = |s: &str| -> TitleTerms {
        s.split(|c: char| !c.is_alphabetic())
            .filter(|w| w.starts_with(char::is_uppercase) && w.chars().count() > 1)
            .map(str::to_lowercase)
            .filter(|w| {
                !matches!(
                    w.as_str(),
                    "new" | "the" | "how" | "why" | "government" | "minister"
                )
            })
            .collect()
    };
    let (a, b) = (names(a), names(b));
    !a.is_disjoint(&b) && (a.is_subset(&b) || b.is_subset(&a))
}

// An announcement can supply the preceding decision in any field. For
// fast-moving crises, retain the tighter checks for place and episode.
pub(super) fn same_release(seed: &Source, report: &Source) -> bool {
    if !near_event(&seed.date, &report.date) || report.date >= seed.date {
        return false;
    }
    if topic(&seed.title).contains("ceasefire") {
        return same_pause(seed, report);
    }
    let a = topic(&seed.title);
    let b = topic(&report.title);
    let overlap = a.intersection(&b).count();
    overlap >= 3
        && shared_anchor(&seed.title, &report.title)
        && overlap * 2 >= a.len().min(b.len())
        && !expansion::subject_only(&a, &b, &report.title, overlap)
        && !expansion::attack(&a)
        && !expansion::attack(&b)
        && !has(&a, "dead injured landslide floods earthquake")
        && a.contains("negation") == b.contains("negation")
}

pub(super) async fn government(source: &Source, words: &[String]) -> Option<Source> {
    if words.len() < 2
        || source.local_only()
        || !source.private_preview.is_empty()
        || source.social
        || source.context_only
    {
        return None;
    }
    let search = async {
        let data = get(Provider::Government.request(words)?).await?;
        for row in data["results"].as_array()? {
            let Some(report) = Provider::Government.result(row, words) else {
                continue;
            };
            if !near_event(&source.date, &report.date) || report.date > source.date {
                continue;
            }
            if same_release(source, &report)
                && let Some(path) = row["link"].as_str()
                && let Some(url) = statement_url(path)
            {
                return get(url)
                    .await
                    .and_then(|data| statement(path, &data, source))
                    .or(Some(report));
            }
        }
        None
    };
    tokio::time::timeout(Duration::from_secs(5), search)
        .await
        .ok()?
}

fn statement(path: &str, data: &Value, source: &Source) -> Option<Source> {
    statement_url(path)?;
    if data["base_path"] != path || data["document_type"] != "press_release" {
        return None;
    }
    let title = live::visible(data["title"].as_str()?, 250);
    let date = data["first_published_at"].as_str()?.get(..10)?;
    let updated = data["public_updated_at"].as_str()?.get(..10)?;
    if data["locale"] != "en" || updated < date || updated > source.date.as_str() {
        return None;
    }
    let mut report = Source {
        reference_kind: "government".into(),
        outlet: "GOV.UK".into(),
        origin: "GOV.UK".into(),
        lang: "en".into(),
        primary: true,
        context_only: true,
        date: date.into(),
        title,
        url: format!("https://www.gov.uk{path}"),
        ..Default::default()
    };
    if !same_release(source, &report) {
        return None;
    }
    let html = scraper::Html::parse_fragment(data["details"]["body"].as_str()?);
    let paragraphs = scraper::Selector::parse("p").ok()?;
    let mut parts = vec![];
    let summary = live::visible(data["description"].as_str().unwrap_or_default(), 360);
    if !summary.is_empty() && !summary.ends_with('…') {
        parts.push(summary);
    }
    for p in html.select(&paragraphs) {
        let text = live::visible(&p.inner_html(), 680);
        if text.is_empty() || !text.ends_with(['.', '!', '?']) {
            continue;
        }
        if parts.join(" ").chars().count() + text.chars().count() + 1 > 1200 {
            break;
        }
        parts.push(text);
    }
    if parts.len() < 2 {
        return None;
    }
    report.text = parts.join(" ");
    report.id = format!(
        "web-{}",
        live::digest(format!("{} {} {}", report.url, report.title, report.text))
    );
    Some(report)
}

async fn primary(source: &Source, words: &[String]) -> Option<Source> {
    if !topic(&source.title).contains("ceasefire") || words.get(1)?.as_str() != "ceasefire" {
        return None;
    }
    let data = get(Provider::Government.request(words)?).await?;
    let path = data["results"].as_array()?.iter().find_map(|row| {
        let report = Source {
            title: row["title"].as_str()?.into(),
            ..Default::default()
        };
        let date = row["public_timestamp"].as_str()?.get(..10)?;
        let path = row["link"].as_str()?;
        statement_url(path)?;
        (same_pause(source, &report)
            && near_event(&source.date, date)
            && date < source.date.as_str())
        .then_some(path)
    })?;
    statement(path, &get(statement_url(path)?).await?, source)
}

async fn optional_pair<A, B>(
    limit: Duration,
    first: impl Future<Output = Option<A>>,
    second: impl Future<Output = Option<B>>,
) -> (Option<A>, Option<B>) {
    let (a, b) = tokio::join!(
        tokio::time::timeout(limit, first),
        tokio::time::timeout(limit, second)
    );
    (a.ok().flatten(), b.ok().flatten())
}

#[tokio::test]
async fn optional_stall_preserves_the_other_result() {
    let missing = std::future::pending::<Option<u8>>();
    let result = optional_pair(Duration::from_millis(12), async { Some(17) }, missing).await;
    assert_eq!(result, (Some(17), None));
}

pub(super) async fn search(source: &Source) -> Vec<Source> {
    let Some((lang, words)) = query(source) else {
        return vec![];
    };
    let Some(url) = history_url(source, &lang, &words) else {
        return vec![];
    };
    let limit = Duration::from_secs(5);
    let (feed, statement) = optional_pair(limit, download(url), primary(source, &words)).await;
    let mut items = feed
        .and_then(|b| news(&b, &lang, &words, Some(&source.date)))
        .unwrap_or_default();
    items.retain(|r| r.date < source.date);
    for report in &mut items {
        report.context_only = true;
    }
    items.extend(statement);
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn story() -> Source {
        Source {
            title: "Offensiva russa dopo la tregua, colpita Kiev".into(),
            lang: "it".into(),
            date: "2026-12-26".into(),
            ..Default::default()
        }
    }

    #[test]
    fn history_uses_public_terms_and_dates_only() {
        assert_eq!(
            subject_words("Alla guida dell’Onu, Catherine Pollard segretaria generale"),
            ["catherine", "pollard"]
        );
        assert_eq!(
            subject_words("È morto Riccardo Pizzuti, il cattivo di Bud Spencer"),
            ["riccardo", "pizzuti"]
        );
        assert_eq!(
            subject_words("Muere Clint Eastwood, leyenda del cine"),
            ["clint", "eastwood"]
        );
        let mut s = story();
        let (lang, words) = query(&s).unwrap();
        assert_eq!(lang, "en");
        assert_eq!(words, ["ukraine", "ceasefire"]);
        let url = history_url(&s, &lang, &words).unwrap();
        assert!(url.query_pairs().any(|(key, value)| key == "q"
            && value == "ukraine ceasefire after:2026-12-18 before:2026-12-26"));
        s.date.clear();
        assert!(history_url(&s, &lang, &words).is_none());
        assert!(
            query(&Source {
                social: true,
                ..story()
            })
            .is_none()
        );
        assert!(
            query(&Source {
                context_only: true,
                ..story()
            })
            .is_none()
        );
        assert!(
            query(&Source {
                local_only: true,
                ..story()
            })
            .is_none()
        );
        assert!(
            query(&Source {
                outlet: "EL PAÍS".into(),
                ..story()
            })
            .is_some()
        );
    }

    #[test]
    fn statements_are_bounded_and_tied_to_the_same_release() {
        let path = "/government/news/joint-statement";
        for bad in [
            "https://example.com/",
            "/government/news/../other",
            "/government/news/x?q",
            "/government/news/%2e",
            "/government/news/",
        ] {
            assert!(statement_url(bad).is_none());
        }
        let mut data = json!({
            "base_path":path, "document_type":"press_release",
            "title":"Joint statement on Ukraine ceasefires",
            "locale":"en", "first_published_at":"2026-12-24T09:00:00Z","public_updated_at":"2026-12-24T09:00:00Z",
            "details":{"body":"<p>The original announcement.</p><p>Leaders urged an extension.</p><p>Broken sentence</p>"}
        });
        let s = story();
        let result = statement(path, &data, &s).unwrap();
        assert_eq!(
            result.text,
            "The original announcement. Leaders urged an extension."
        );
        assert!(result.primary && result.context_only);
        assert!(statement("/government/news/other", &data, &s).is_none());
        for (field, value) in [
            ("document_type", "guide"),
            ("public_updated_at", "2026-12-15"),
            ("first_published_at", "2026-12-12"),
            ("locale", "es"),
            ("public_updated_at", "2026-12-27"),
            ("title", "Joint statement on Gaza ceasefires"),
            ("title", "Ukraine trade truce"),
        ] {
            let mut unrelated = data.clone();
            unrelated[field] = json!(value);
            assert!(statement(path, &unrelated, &s).is_none(), "{value}");
        }
        data["details"]["body"] = json!(format!("<p>{}.</p>", "text ".repeat(450)));
        assert!(statement(path, &data, &s).is_none());
    }
}
