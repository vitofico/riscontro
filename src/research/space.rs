//! Public background from the NASA station blog. The URL is constant and
//! no article, enclosure or other URL from the feed is ever requested.
use super::{Source, Url, download, live};
use chrono::NaiveDate;
use std::time::Duration;

const FEED: &str = "https://www.nasa.gov/blogs/spacestation/feed/";
const BASE: &str = "https://www.nasa.gov/blogs/spacestation/";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Topic {
    Cooling,
    SolarArrays,
    Vehicle(&'static str, Movement),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Movement {
    Dock,
    Depart,
    Relocate,
    Launch,
}

fn words(text: &str) -> String {
    text.to_lowercase()
        .replace(['é', 'è'], "e")
        .replace(['ó', 'ò'], "o")
        .replace(['á', 'à'], "a")
        .replace('í', "i")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn station(title: &str) -> bool {
    if title.split_whitespace().any(|w| {
        matches!(
            w,
            "tiangong"
                | "chinese"
                | "cinese"
                | "china"
                | "chino"
                | "chinoise"
                | "chinesische"
                | "mir"
        )
    }) {
        return false;
    }
    [
        "space station",
        "stazione spaziale",
        "estacion espacial",
        "station spatiale",
        "raumstation",
    ]
    .iter()
    .any(|term| title.contains(term))
        || title.split_whitespace().any(|w| matches!(w, "iss" | "eei"))
}

fn topic(title: &str, nasa_excerpt: &str) -> Option<Topic> {
    let has = |roots: &str| {
        title
            .split_whitespace()
            .any(|w| roots.split_whitespace().any(|r| w.starts_with(r)))
    };
    // "Thermal" alone could describe heating. A NASA repair report may
    // use that shorthand only if its own excerpt identifies the cooling loop.
    let cooling = has("cooling coolant raffredd refriger enfriam refroidiss kühl")
        || (has("thermal") || title.contains("pump module"))
            && words(nasa_excerpt)
                .split_whitespace()
                .any(|w| matches!(w, "cool" | "cooling" | "coolant"));
    if cooling
        && !has("heater heating riscald calent calefacc chauffage heizung")
        && has(
            "issue fault fail troubleshoot shutdown fix replac repair problem broken damage malfunction leak guasto avaria ripar sostitu malfunzion bloccat averia repar arregl sustituir fallo panne remplacer defaill defect defekt austausch ausfall ausgetauscht ausgefallen reparatur",
        )
    {
        return Some(Topic::Cooling);
    }
    if has("irosa") || has("solar solair sonnen") && has("array panel pannell panneau modul segel")
    {
        return Some(Topic::SolarArrays);
    }
    let craft = [
        "dragon",
        "soyuz",
        "sojuz",
        "cygnus",
        "progress",
        "starliner",
    ]
    .into_iter()
    .find(|name| title.split_whitespace().any(|w| w == *name))?;
    let motion = if has(
        "relocat redock switch riposizion sposta traslada reubic reposition verleg umdock",
    ) {
        Movement::Relocate
    } else if has("undock depart sganci distacc desacopl desamarr desarrim abkoppel") {
        Movement::Depart
    } else if has("dock arriv attracc agganc acopl llegada amarr andock") {
        Movement::Dock
    } else if has("launch lancio lanzam lancement start") {
        Movement::Launch
    } else {
        return None;
    };
    Some(Topic::Vehicle(
        if craft == "sojuz" { "soyuz" } else { craft },
        motion,
    ))
}

fn contemporary(title: &str, date: NaiveDate) -> bool {
    use chrono::Datelike;
    title
        .split_whitespace()
        .filter_map(|s| s.parse::<i32>().ok())
        .filter(|n| (1957..=2099).contains(n))
        .all(|year| year == date.year())
}

fn story(source: &Source) -> Option<(NaiveDate, Topic)> {
    let date = NaiveDate::parse_from_str(&source.date, "%Y-%m-%d").ok()?;
    let title = words(&source.title);
    if source.social || source.context_only || !station(&title) || !contemporary(&title, date) {
        return None;
    }
    Some((date, topic(&title, "")?))
}

fn valid_link(link: &str, published: NaiveDate) -> bool {
    let Some(relative) = link.strip_prefix(BASE).and_then(|s| s.strip_suffix('/')) else {
        return false;
    };
    let Some((date, slug)) = relative.rsplit_once('/') else {
        return false;
    };
    // WordPress paths can be one calendar day behind the UTC timestamp.
    date.len() == 10
        && NaiveDate::parse_from_str(date, "%Y/%m/%d")
            .is_ok_and(|d| (published - d).num_days().abs() <= 1)
        && (3..=180).contains(&slug.len())
        && slug.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

pub(super) fn matches(source: &Source, report: &Source) -> bool {
    let Some((date, topic_needed)) = story(source) else {
        return false;
    };
    let Ok(published) = NaiveDate::parse_from_str(&report.date, "%Y-%m-%d") else {
        return false;
    };
    let title = words(&report.title);
    report.primary
        && report.context_only == (topic_needed == Topic::SolarArrays)
        && report.evidence_role() == "station"
        && report.origin == "NASA"
        && report.lang == "en"
        && !report.local_only()
        && !report.social
        && !report.text.is_empty()
        && valid_link(&report.url, published)
        && (0..=7).contains(&(date - published).num_days())
        && contemporary(&title, published)
        && topic(&title, &report.text) == Some(topic_needed)
}

// Select only complete paragraphs or complete leading sentences. Keep
// bounded passages of the feed's own prose, never media or whole articles.
fn passage(summary: Option<&str>, body: Option<&str>) -> String {
    let brief = summary.map(|s| live::visible(s, 360)).unwrap_or_default();
    let Some(html) = body else {
        return brief;
    };
    let document = scraper::Html::parse_fragment(html);
    let p = scraper::Selector::parse("p").unwrap();
    let paragraphs: Vec<_> = document
        .select(&p)
        .map(|p| live::visible(&p.inner_html(), 2048))
        .collect();
    let limit = (paragraphs.iter().map(|p| p.chars().count()).sum::<usize>() / 2).min(960);
    let mut output = String::new();
    for paragraph in &paragraphs {
        if paragraph.contains("http")
            || paragraph.contains('@')
            || !paragraph.ends_with(['.', '!', '?'])
        {
            continue;
        }
        let remaining =
            limit.saturating_sub(output.chars().count() + usize::from(!output.is_empty()));
        let cut = paragraph.chars().count() > remaining;
        let part = if cut {
            let prefix: String = paragraph.chars().take(remaining).collect();
            let Some(end) = prefix.rfind(". ") else {
                break;
            };
            &paragraph[..=end]
        } else {
            paragraph.as_str()
        };
        if !output.is_empty() {
            output.push(' ');
        }
        output.push_str(part);
        if cut {
            break;
        }
    }
    if output.chars().count() >= brief.chars().count() {
        output
    } else {
        brief
    }
}

fn select(source: &Source, bytes: &[u8]) -> Vec<Source> {
    let Ok(feed) = feed_rs::parser::parse(bytes) else {
        return vec![];
    };
    let Some((_, kind)) = story(source) else {
        return vec![];
    };
    let mut reports = Vec::new();
    for entry in feed.entries.into_iter().take(24) {
        let (Some(timestamp), Some(title), Some(link)) = (
            entry.published.as_ref().and_then(live::feed_time),
            entry.title,
            entry.links.first(),
        ) else {
            continue;
        };
        let published = timestamp.date_naive();
        if !valid_link(&link.href, published) {
            continue;
        }
        let mut report = Source {
            lang: "en".into(),
            reference_kind: "station".into(),
            outlet: "NASA".into(),
            origin: "NASA".into(),
            primary: true,
            context_only: kind == Topic::SolarArrays,
            title: live::visible(&title.content, 250),
            url: link.href.clone(),
            date: published.to_string(),
            published_at: timestamp.to_rfc3339(),
            byline: entry
                .authors
                .first()
                .and_then(|a| a.name.as_deref())
                .map(|name| live::visible(name, 100))
                .unwrap_or_default(),
            text: passage(
                entry.summary.as_ref().map(|s| s.content.as_str()),
                entry.content.as_ref().and_then(|c| c.body.as_deref()),
            ),
            ..Default::default()
        };
        if !matches(source, &report) {
            continue;
        }
        report.id = format!(
            "web-{}",
            live::digest(format!("{} {} {}", report.url, report.title, report.text))
        );
        reports.push(report);
    }
    // A diagnosis and the result of a repair complement one another.
    // Prefer those to live broadcast notices and duplicate schedules.
    reports.sort_by_cached_key(|s| {
        let title = words(&s.title);
        let stage = if title.contains("troubleshoot") || title.contains("failure") {
            0
        } else if title.contains("complete")
            || title.contains("restore")
            || title.contains("finish")
        {
            1
        } else if title.contains("coverage") || title.contains("prepare") {
            3
        } else {
            2
        };
        (stage, std::cmp::Reverse(s.published_at.clone()))
    });
    let mut urls = std::collections::HashSet::new();
    let mut titles = std::collections::HashSet::new();
    reports.retain(|r| urls.insert(r.url.clone()) && titles.insert(words(&r.title)));
    reports.truncate(2);
    reports
}

pub(super) async fn search(source: &Source) -> Vec<Source> {
    if source.local_only()
        || !source.private_preview.is_empty()
        || !crate::LANGUAGES.contains(&source.lang.as_str())
        || story(source).is_none()
    {
        return vec![];
    }
    let Ok(Some(bytes)) =
        tokio::time::timeout(Duration::from_secs(5), download(Url::parse(FEED).unwrap())).await
    else {
        return vec![];
    };
    select(source, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seed() -> Source {
        Source{lang:"it".into(),title:"Stazione spaziale internazionale: attività esterna per riparare guasto al sistema di raffreddamento".into(),date:"2026-12-25".into(),..Default::default()}
    }

    fn item(title: &str, slug: &str, year: u16) -> String {
        format!(
            r#"<item><title>{title}</title><link>{BASE}{year}/12/24/{slug}/</link><pubDate>24 Dec {year} 11:00:00 GMT</pubDate><description>NASA teams describe the station cooling system.</description></item>"#
        )
    }
    fn rss(items: &str) -> String {
        format!(
            r#"<rss version="2.0"><channel><title>Space Station</title>{items}</channel></rss>"#
        )
    }

    #[test]
    fn cooling_repairs_select_progress_and_original_problem() {
        let mut feed = item(
            "NASA updates schedule to replace station pump",
            "schedule",
            2026,
        );
        for (title, slug, year) in [
            (
                "NASA Troubleshooting Space Station Thermal System Issue",
                "diagnosis",
                2026,
            ),
            (
                "Astronauts complete first spacewalk for thermal repairs",
                "progress",
                2026,
            ),
            ("ISS solar panel repairs", "solar", 2026),
            ("Crew completes 2013 cooling loop repairs", "archive", 2026),
            ("Astronauts repair cooling loop", "old", 2013),
            ("ISS thermal science advances", "generic", 2026),
            ("Astronauts fix cooling pump", "bad?url", 2026),
        ] {
            feed.push_str(&item(title, slug, year));
        }
        let selected = select(&seed(), rss(&feed).as_bytes());
        assert_eq!(selected.len(), 2);
        assert!(selected[0].url.ends_with("/diagnosis/"));
        for text in [
            "A heater failed on the station.",
            "The crew will replace the faulty pump.",
        ] {
            assert!(!matches(
                &seed(),
                &Source {
                    text: text.into(),
                    ..selected[0].clone()
                }
            ));
        }
        assert!(selected[1].url.ends_with("/progress/"));
        assert!(
            selected
                .iter()
                .all(|r| r.primary && !r.context_only && r.origin == "NASA")
        );
        for title in [
            "ISS cooling system failure",
            "Avería en la refrigeración de la Estación Espacial Internacional",
            "Panne du refroidissement de la station spatiale internationale",
            "ISS: Ausfall des Kühlsystems",
        ] {
            let report = Source {
                title: title.into(),
                ..seed()
            };
            assert!(matches(&report, &selected[0]), "{title}");
        }
        for title in [
            "ISS crew returns",
            "2013 ISS cooling failure",
            "Satellite thermal repairs",
            "ISS ammonia experiment",
            "ISS drinking water pump repair",
            "ISS spacewalk to replace pump module",
            "ISS thermal issue caused by heating failure",
            "Chinese space station cooling failure",
        ] {
            assert!(
                story(&Source {
                    title: title.into(),
                    ..seed()
                })
                .is_none()
            );
        }
    }

    #[test]
    fn exact_destinations_vehicles_and_html_limits() {
        let mut source = seed();
        source.title = "Dragon docks with ISS".into();
        let data = rss(&(item("SpaceX Dragon docks at station", "arrival", 2026)
            + &item("Soyuz docks at station", "soyuz", 2026)
            + &item("Dragon undocks from station", "departure", 2026)));
        let reports = select(&source, data.as_bytes());
        assert_eq!(reports.len(), 1);
        for url in [
            "https://www.nasa.gov.evil.test/blogs/spacestation/2026/12/24/story/",
            "https://www.nasa.gov/blogs/spacestation/2013/12/24/story/",
            "https://www.nasa.gov/blogs/spacestation/2026/12/24/../story/",
            "https://www.nasa.gov/blogs/spacestation/2026/12/24/url/#external",
        ] {
            assert!(!matches(
                &source,
                &Source {
                    url: url.into(),
                    ..reports[0].clone()
                }
            ));
        }
        let html = format!(
            "<p>All crew members are safe.</p><p>{}.</p>",
            "words ".repeat(600)
        );
        assert_eq!(passage(None, Some(&html)), "All crew members are safe.");
    }

    #[tokio::test]
    async fn private_or_social_sources_never_trigger_an_external_lookup() {
        for source in [
            Source {
                local_only: true,
                ..seed()
            },
            Source {
                social: true,
                ..seed()
            },
            Source {
                context_only: true,
                ..seed()
            },
        ] {
            assert!(search(&source).await.is_empty());
        }
    }

    #[tokio::test]
    #[ignore = "explicit live NASA feed test, requires the December 2026 station reports to remain in the feed"]
    async fn live_iss_repair() {
        let found = search(&seed()).await;
        println!("NASA_SOURCE {}", serde_json::to_string(&found).unwrap());
        assert_eq!(found.len(), 2);
        assert!(
            found
                .iter()
                .all(|s| matches(&seed(), s) && (350..=960).contains(&s.text.chars().count()))
        );
        assert!(found.iter().any(|s| s.text.contains("Loop B")));
        assert!(found.iter().any(|s| s.text.contains("quick disconnect")));
    }
}
