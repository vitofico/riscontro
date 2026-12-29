//! Revalidate RSS with publisher-supplied validators. Never send validators to
//! a different feed, reuse expired data, or substitute old rows on errors.
use super::{Feed, Source, article, digest};
use reqwest::{RequestBuilder, header::*};
use serde::{Deserialize, Serialize};
use tokio_postgres::Client;

#[derive(Serialize, Deserialize)]
pub(super) struct Snapshot {
    channel: String,
    etag: Option<String>,
    modified: Option<String>,
    rows: Vec<Source>,
}

pub(super) fn key(feed: &Feed) -> String {
    // Change the revision on parser changes to force a fresh representation.
    digest(
        serde_json::to_vec(&(
            "source-credit-v5",
            if super::market_day(feed) {
                "rss-market-day-v2"
            } else if feed.excerpt {
                "rss-excerpt-v4"
            } else {
                "rss-v3"
            },
            feed,
        ))
        .expect("serializable feed"),
    )
}

fn etag(value: &str) -> bool {
    let tag = value.strip_prefix("W/").unwrap_or(value);
    (2..=512).contains(&tag.len())
        && tag.starts_with('"')
        && tag.ends_with('"')
        && tag.as_bytes()[1..tag.len() - 1]
            .iter()
            .all(|&b| matches!(b, b'!' | b'#'..=b'~'))
}

fn modified(value: &str) -> bool {
    value.len() == 29
        && value.ends_with(" GMT")
        && chrono::DateTime::parse_from_rfc2822(value).is_ok()
}

pub(super) fn storable(headers: &HeaderMap) -> bool {
    // Request headers are stable. Do not retain personalized representations.
    for value in headers.get_all(CACHE_CONTROL) {
        let Ok(raw) = value.to_str() else {
            return false;
        };
        if raw.split(',').any(|p| {
            let rule = p.split('=').next().unwrap_or_default().trim();
            rule.eq_ignore_ascii_case("no-store") || rule.eq_ignore_ascii_case("private")
        }) {
            return false;
        }
    }
    headers.get_all(VARY).iter().all(|v| {
        v.to_str().is_ok_and(|s| {
            s.split(',').all(|field| {
                ["Accept-Encoding", "Accept", "User-Agent"]
                    .iter()
                    .any(|name| field.trim().eq_ignore_ascii_case(name))
            })
        })
    })
}

impl Snapshot {
    fn new(feed: &Feed, headers: &HeaderMap, rows: &[Source]) -> Option<Self> {
        if rows.is_empty() || rows.len() > 28 || !storable(headers) {
            return None;
        }
        let etag = headers
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .filter(|v| etag(v))
            .map(str::to_owned);
        let modified = headers
            .get(LAST_MODIFIED)
            .and_then(|v| v.to_str().ok())
            .filter(|v| modified(v))
            .map(str::to_owned);
        if etag.is_none() && modified.is_none() {
            return None;
        }
        Some(Self {
            channel: key(feed),
            etag,
            modified,
            rows: rows.to_vec(),
        })
    }

    fn valid(&self, feed: &Feed) -> bool {
        !feed.social
            && self.channel == key(feed)
            && (self.etag.is_some() || self.modified.is_some())
            && self.etag.as_deref().is_none_or(etag)
            && self.modified.as_deref().is_none_or(modified)
            && (1..=28).contains(&self.rows.len())
            && self.rows.iter().all(|row| {
                !row.social
                    && !super::programme_listing(row)
                    && row.primary == (feed.kind == "primary")
                    && row.outlet == feed.outlet
                    && (row.lang == feed.lang || crate::LANGUAGES.contains(&row.lang.as_str()))
                    && row.id == digest(&row.url)
                    && article(&row.url, feed).as_deref() == Some(row.url.as_str())
            })
    }

    pub(super) fn conditional(&self, mut req: RequestBuilder) -> RequestBuilder {
        if let Some(value) = &self.etag {
            req = req.header(IF_NONE_MATCH, value);
        }
        if let Some(value) = &self.modified {
            req = req.header(IF_MODIFIED_SINCE, value);
        }
        req
    }

    pub(super) fn revalidated(mut self, headers: &HeaderMap) -> Option<Self> {
        if let (Some(sent), Some(received)) = (self.etag.as_deref(), headers.get(ETAG)) {
            let received = received.to_str().ok()?;
            if !etag(received) || sent.trim_start_matches("W/") != received.trim_start_matches("W/")
            {
                return None;
            }
        }
        if let Some(value) = headers.get(ETAG) {
            let raw = value.to_str().ok()?;
            if !etag(raw) {
                return None;
            }
            self.etag = Some(raw.to_owned());
        }
        if let Some(value) = headers.get(LAST_MODIFIED) {
            let raw = value.to_str().ok()?;
            if !modified(raw) {
                return None;
            }
            self.modified = Some(raw.to_owned());
        }
        Some(self)
    }

    pub(super) async fn reuse(
        self,
        db: Option<&Client>,
        feed: &Feed,
        headers: &HeaderMap,
    ) -> Vec<Source> {
        if !storable(headers) {
            save(db,feed,headers,&[]).await;
        } else if let Some(db) = db
            && (headers.contains_key(ETAG) || headers.contains_key(LAST_MODIFIED))
            && let Ok(payload) = serde_json::to_value(&self)
            && db.execute("UPDATE rss_cache SET payload=$2 WHERE feed_key=$1 AND payload->'rows'=$2::jsonb->'rows' AND payload IS DISTINCT FROM $2", &[&key(feed), &payload]).await.is_err()
        {
            eprintln!("Unable to update revalidated RSS metadata");
        }
        // Keep the original fetch time so the 24-hour expiry never slides.
        self.rows
    }
}

pub(super) async fn prune(db: &Client, feeds: &[Feed]) {
    let active: Vec<_> = feeds.iter().filter(|f| !f.social).map(key).collect();
    if db.execute("DELETE FROM rss_cache WHERE NOT (feed_key=ANY($1)) OR fetched<=now()-interval '24 hours'", &[&active]).await.is_err() {
        eprintln!("Unable to prune RSS validators");
    }
}

#[cfg(test)]
pub(super) async fn read(db: Option<&Client>, feed: &Feed) -> Option<Snapshot> {
    lookup(db, feed, &mut "").await
}
fn expiry_advance(channel: &str) -> i32 {
    i32::from_str_radix(&channel[..4], 16).unwrap_or_default() % 3600
}

#[test]
fn same_age_feeds_expire_in_different_minutes() {
    let feeds: Vec<Feed> = serde_json::from_str(include_str!("../../sources.json")).unwrap();
    let minutes: std::collections::BTreeSet<_> = feeds
        .iter()
        .filter(|f| !f.social)
        .map(|feed| expiry_advance(&key(feed)) / 60)
        .collect();
    assert!(minutes.len() > 20);
    assert!(minutes.iter().all(|minute| (0..60).contains(minute)));
}

pub(super) async fn lookup(
    db: Option<&Client>,
    feed: &Feed,
    status: &mut &'static str,
) -> Option<Snapshot> {
    *status = "disabled";
    if feed.social {
        return None;
    }
    let db = db?;
    *status = "unavailable";
    let channel = key(feed);
    // Stable per-feed early expiry spreads reloads without extending retention.
    let advance = expiry_advance(&channel);
    let row = db
        .query_opt(
            "SELECT payload FROM rss_cache WHERE feed_key=$1 AND fetched>now()-interval '24 hours'+make_interval(secs=>$2::int)",
            &[&channel,&advance],
        )
        .await
        .ok()?;
    *status = "miss";
    let row = row?;
    *status = "incompatible";
    let snapshot: Snapshot = serde_json::from_value(row.get(0)).ok()?;
    if !snapshot.valid(feed) {
        return None;
    }
    *status = "hit";
    Some(snapshot)
}

pub(super) async fn save(
    db: Option<&Client>,
    feed: &Feed,
    headers: &HeaderMap,
    rows: &[Source],
) -> &'static str {
    let Some(db) = db else {
        return "disabled";
    };
    if feed.social {
        return "disabled";
    }
    let mut status = "no-validator";
    let payload = Snapshot::new(feed, headers, rows)
        .and_then(|entry| serde_json::to_string(&entry).ok())
        .filter(|value| {
            let fits = value.len() < 160 * 1024;
            status = if fits { "stored" } else { "oversize" };
            if !fits {
                eprintln!("RSS snapshot exceeds cache size limit for {}", feed.outlet);
            }
            fits
        });
    let result = if let Some(value) = payload {
        db.execute(
            "INSERT INTO rss_cache(feed_key,payload) VALUES ($1,$2::text::jsonb)
                    ON CONFLICT(feed_key) DO UPDATE SET fetched=now(),payload=excluded.payload",
            &[&key(feed), &value],
        )
        .await
    } else {
        db.execute("DELETE FROM rss_cache WHERE feed_key=$1", &[&key(feed)])
            .await
    };
    if result.is_err() {
        eprintln!("Unable to update RSS validators");
        return "unavailable";
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unsuitable_headers() {
        assert!(etag("W/\"revision\""));
        for invalid in ["*", "raw", "\"one\",\"two\"", "\"header\r\n\""] {
            assert!(!etag(invalid));
        }
        assert!(modified("Wed, 21 Oct 2015 07:28:00 GMT"));
        assert!(!modified("Wed, 21 Oct 2015 07:28:00 GMT\r\n"));
        let mut h = HeaderMap::new();
        assert!(storable(&h));
        h.insert(
            VARY,
            HeaderValue::from_static("Accept-Encoding, User-Agent"),
        );
        assert!(storable(&h));
        h.append(VARY, HeaderValue::from_static("Cookie"));
        assert!(!storable(&h));
        h.clear();
        h.insert(
            CACHE_CONTROL,
            HeaderValue::from_static("max-age=20, No-Store"),
        );
        assert!(!storable(&h));
    }

    #[test]
    fn previous_results_are_bound_to_feed_and_revision() {
        let mut feed: Feed = serde_json::from_value(
            serde_json::json!({"outlet":"Test","url":"https://news.example.org/feed","lang":"en"}),
        )
        .unwrap();
        let mut source = crate::ingest::events("it")[0].sources[0].clone();
        source.url = "https://news.example.org/1".into();
        source.id = digest(&source.url);
        source.lang = feed.lang.clone();
        source.outlet = feed.outlet.clone();
        let mut headers = HeaderMap::new();
        headers.insert(ETAG, HeaderValue::from_static("\"one\""));
        let snapshot = Snapshot::new(&feed, &headers, &[source]).unwrap();
        let mut metadata = HeaderMap::new();
        metadata.insert(
            LAST_MODIFIED,
            HeaderValue::from_static("Wed, 21 Oct 2015 07:28:00 GMT"),
        );
        let snapshot = snapshot.revalidated(&metadata).unwrap();
        assert_eq!(
            snapshot.modified.as_deref(),
            Some("Wed, 21 Oct 2015 07:28:00 GMT")
        );
        assert_eq!(snapshot.etag.as_deref(), Some("\"one\""));
        assert!(snapshot.valid(&feed));
        let original = key(&feed);
        feed.lang = "es".into();
        assert_ne!(original, key(&feed));
        assert!(!snapshot.valid(&feed));
        headers.insert(ETAG, HeaderValue::from_static("\"two\""));
        assert!(snapshot.revalidated(&headers).is_none());
    }

    #[tokio::test]
    #[ignore = "requires initialized disposable catalogue database"]
    async fn refresh_cache_feed_restores_only_valid_representations() {
        let db = crate::store::cache_test_db().await;
        let feed: Feed = serde_json::from_value(
            serde_json::json!({"outlet":"Test","url":"https://news.example.org/feed","lang":"en"}),
        )
        .unwrap();
        let mut source = crate::ingest::events("it")[0].sources[0].clone();
        source.url = "https://news.example.org/1".into();
        source.id = digest(&source.url);
        source.lang = feed.lang.clone();
        source.outlet = feed.outlet.clone();
        let mut headers = HeaderMap::new();
        headers.insert(ETAG, HeaderValue::from_static(r#""one""#));
        headers.insert(
            LAST_MODIFIED,
            HeaderValue::from_static("Wed, 21 Oct 2015 07:28:00 GMT"),
        );
        save(Some(&db), &feed, &headers, std::slice::from_ref(&source)).await;
        let mut status = "";
        db.execute(
            "UPDATE rss_cache SET payload='{}'::jsonb WHERE feed_key=$1",
            &[&key(&feed)],
        )
        .await
        .unwrap();
        assert!(lookup(Some(&db), &feed, &mut status).await.is_none());
        assert_eq!(status, "incompatible");
        assert_eq!(
            save(Some(&db), &feed, &headers, std::slice::from_ref(&source)).await,
            "stored"
        );
        let snapshot = lookup(Some(&db), &feed, &mut status).await.unwrap();
        assert_eq!(status, "hit");
        let req = snapshot
            .conditional(reqwest::Client::new().get(&feed.url))
            .build()
            .unwrap();
        assert_eq!(req.headers()[IF_NONE_MATCH], headers[ETAG]);
        assert_eq!(req.headers()[IF_MODIFIED_SINCE], headers[LAST_MODIFIED]);
        let fetched = || db.query_one("SELECT fetched::text FROM rss_cache", &[]);
        let before: String = fetched().await.unwrap().get(0);
        headers.insert(
            LAST_MODIFIED,
            HeaderValue::from_static("Thu, 22 Oct 2015 07:28:00 GMT"),
        );
        let rows = snapshot
            .revalidated(&headers)
            .unwrap()
            .reuse(Some(&db), &feed, &headers)
            .await;
        assert_eq!(rows[0].id, source.id);
        assert_eq!(
            read(Some(&db), &feed).await.unwrap().modified.unwrap(),
            headers[LAST_MODIFIED].to_str().unwrap()
        );
        assert_eq!(before, fetched().await.unwrap().get::<_, String>(0));
        db.execute(
            "UPDATE rss_cache SET fetched=now()-interval '25 hours'",
            &[],
        )
        .await
        .unwrap();
        assert!(read(Some(&db), &feed).await.is_none());
        save(Some(&db), &feed, &headers, std::slice::from_ref(&source)).await;
        let url = std::env::var("RISCONTRO_CATALOGUE_TEST_URL").unwrap();
        let database = crate::store::Database::new(url, "test".into());
        let writer = database.connect().await.unwrap();
        let cleaner = database.connect().await.unwrap();
        let schema = format!("race_{}", uuid::Uuid::new_v4().simple());
        writer.batch_execute(&format!("CREATE SCHEMA {schema}; SET search_path TO {schema}; CREATE TABLE rss_cache (LIKE riscontro_live.rss_cache INCLUDING ALL);")).await.unwrap();
        cleaner
            .batch_execute(&format!("SET search_path TO {schema}; BEGIN"))
            .await
            .unwrap();
        save(
            Some(&writer),
            &feed,
            &headers,
            std::slice::from_ref(&source),
        )
        .await;
        writer
            .batch_execute("UPDATE rss_cache SET fetched=now()-interval '25 hours'")
            .await
            .unwrap();
        writer.batch_execute("BEGIN").await.unwrap();
        save(
            Some(&writer),
            &feed,
            &headers,
            std::slice::from_ref(&source),
        )
        .await;
        let release = async {
            for _ in 0..100 {
                if writer.query_one("SELECT EXISTS(SELECT FROM pg_locks WHERE NOT granted AND locktype='transactionid' AND transactionid=pg_current_xact_id()::text::xid)",&[]).await.unwrap().get::<_,bool>(0){
                    writer.batch_execute("COMMIT").await.unwrap();
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            panic!("prune never waited on the replacement");
        };
        tokio::join!(prune(&cleaner, std::slice::from_ref(&feed)), release);
        cleaner.batch_execute("COMMIT").await.unwrap();
        assert!(read(Some(&cleaner), &feed).await.is_some());
        writer
            .batch_execute(&format!(
                "DROP TABLE {schema}.rss_cache; DROP SCHEMA {schema}"
            ))
            .await
            .unwrap();
        assert!(lookup(Some(&writer), &feed, &mut status).await.is_none());
        assert_eq!(status, "unavailable");
        let mut oversized = source.clone();
        oversized.text = "x".repeat(165000);
        assert_eq!(
            save(Some(&db), &feed, &headers, &[oversized]).await,
            "oversize"
        );
        assert!(lookup(Some(&db), &feed, &mut status).await.is_none());
        assert_eq!(status, "miss");
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        save(Some(&db), &feed, &headers, &[source]).await;
        assert!(read(Some(&db), &feed).await.is_none());
    }
}

#[cfg(test)]
mod intake_tests {
    use super::super::{Feed, Intake, linked_article, parse_reports};
    use chrono::NaiveDate;
    use serde_json::json;
    fn feed() -> Feed {
        serde_json::from_value(
            json!({"outlet":"Test","url":"https://news.example.org/feed","lang":"en"}),
        )
        .unwrap()
    }
    #[test]
    fn explicit_supported_item_language_selects_the_right_alternate() {
        let xml=br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>x</title>
          <entry><title>Una noticia local</title><id>urn:item:10</id>
          <updated>2026-03-01T10:00:00Z</updated><content xml:lang="es-MX">Una noticia local</content>
          <link rel="alternate" hreflang="es" href="https://news.example.org/es"/>
          <link rel="alternate" hreflang="en" href="https://news.example.org/en"/></entry></feed>"#;
        let rows = parse_reports(&feed(), xml, &mut Intake::default(), None).unwrap();
        assert_eq!(rows[0].lang, "es");
        assert_eq!(rows[0].url, "https://news.example.org/es");
    }
    #[test]
    fn atom_language_links_and_summary_only() {
        let xml=br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>x</title>
        <entry><title>A report</title><id>urn:item:42</id>
        <link rel="enclosure" href="https://news.example.org/file.mp3"/>
        <link rel="alternate" hreflang="it" href="https://news.example.org/it"/>
        <link rel="alternate" hreflang="en" type="text/html" href="https://news.example.org/en"/>
        <link rel="alternate" hreflang="fr" href="https://other.example.org/fr"/>
        <updated>2026-03-01T10:00:00Z</updated><author><name>EFE / Reuters</name></author>
        <summary>New facts about the local project.</summary><content>BODY_SENTINEL</content></entry>
        </feed>"#;
        let mut f = feed();
        f.summary = true;
        let rows = parse_reports(&f, xml, &mut Intake::default(), None).unwrap();
        let s = &rows[0];
        assert_eq!(s.url, "https://news.example.org/en");
        assert_eq!(
            s.translations,
            [super::digest("https://news.example.org/it")]
        );
        assert!(s.update_only);
        assert!(!s.retrospective);
        assert!(s.text.contains("local project"));
        assert!(!serde_json::to_string(s).unwrap().contains("BODY_SENTINEL"));
        assert_eq!(s.origin_basis, "author");
        assert_eq!(s.joint_agencies, ["EFE", "Reuters"]);
        assert_eq!(s.origin, "unknown");
    }
    #[test]
    fn permitted_excerpt_byline_format_and_timezone() {
        let xml=br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>x</title><entry><title>A report</title>
            <id>urn:item:42</id><link href="https://news.example.org/video/one"/>
            <published>2026-12-24T00:15:00+01:00</published>
            <updated>2026-12-24T01:15:00+01:00</updated>
            <author><name>Example Writer</name></author>
            <summary>A sentence.</summary></entry></feed>"#;
        let mut feed = feed();
        let parse = |f: &Feed| {
            parse_reports(f, xml, &mut Intake::default(), None)
                .unwrap()
                .remove(0)
        };
        let restricted = parse(&feed);
        assert!(restricted.text.is_empty() && restricted.byline.is_empty());
        assert_eq!(restricted.published_at, "2026-12-23T23:15:00Z");
        assert_eq!(restricted.updated_at, "2026-12-24T00:15:00Z");
        assert_eq!(restricted.source_time, "2026-12-24T00:15:00+01:00");
        assert_eq!(restricted.format, "video");
        assert_eq!(restricted.origin_basis, "publisher");
        let mut renamed = feed.clone();
        renamed.outlet = "ISTAT".into();
        assert_eq!(parse(&renamed).publisher_id, restricted.publisher_id);
        feed.excerpt = true;
        let report = parse(&feed);
        assert_eq!(report.byline, "Example Writer");
        assert_eq!(report.text, "A sentence.");
        assert!(!report.guid.is_empty());
        assert_eq!(report.guid, restricted.guid);
        feed.lang = "es".into();
        assert_ne!(parse(&feed).guid, report.guid);
    }
    #[test]
    fn programme_listings_do_not_take_slots_or_return_via_a_304() {
        let mut feed = feed();
        feed.lang = "it".into();
        let item = |n, title| {
            format!(
                "<item><title>{title}</title><link>https://news.example.org/{n}</link><pubDate>Mon, 21 Dec 2026 12:00:00 GMT</pubDate></item>"
            )
        };
        let listing = "Speciale TG1 del 21/12/2026";
        let mut xml = format!(
            "<rss version=\"2.0\"><channel><title>a</title>{}",
            item(0, listing)
        );
        for n in 0..28 {
            xml.push_str(&item(n, "Speciale TG1: riaperta la strada"));
        }
        xml.push_str("</channel></rss>");
        let mut counts = Intake::default();
        let mut rows = parse_reports(&feed, xml.as_bytes(), &mut counts, None).unwrap();
        assert_eq!(
            (counts.rejected, counts.duplicate, counts.overflow),
            (1, 0, 0)
        );
        assert_eq!(rows.len(), 28);
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::ETAG,
            reqwest::header::HeaderValue::from_static(r#""one""#),
        );
        assert!(
            super::Snapshot::new(&feed, &headers, &rows)
                .unwrap()
                .valid(&feed)
        );
        rows[0].title = listing.into();
        assert!(
            !super::Snapshot::new(&feed, &headers, &rows)
                .unwrap()
                .valid(&feed)
        );
    }

    #[test]
    fn cap_applies_after_freshness_and_deduplication() {
        let item = |n, day| {
            format!(
                "<item><title>News {n}</title><link>https://news.example.org/{n}</link><pubDate>Mon, {day} Dec 2026 12:00:00 GMT</pubDate></item>"
            )
        };
        let mut xml = format!(
            "<rss version=\"2.0\"><channel><title>a</title>{}{}",
            item(42, 1),
            item(1, 21)
        );
        for n in 1..=30 {
            xml.push_str(&item(n, 21));
        }
        xml.push_str(&item(31, 22));
        xml.push_str("</channel></rss>");
        let mut counts = Intake::default();
        let rows = parse_reports(
            &feed(),
            xml.as_bytes(),
            &mut counts,
            NaiveDate::from_ymd_opt(2026, 12, 22),
        )
        .unwrap();
        assert_eq!(rows.len(), 28);
        assert_eq!(rows[0].title, "News 31");
        assert_eq!(
            (
                counts.received,
                counts.expired,
                counts.duplicate,
                counts.overflow
            ),
            (33, 1, 1, 3)
        );
    }
    #[test]
    fn direct_social_links_only() {
        let post = |href: &str| json!({"embed":{"external":{"uri":href}}});
        assert_eq!(
            linked_article(
                &post("https://news.example.org/story?utm_source=social"),
                "news.example.org"
            ),
            Some(super::digest("https://news.example.org/story"))
        );
        for host in ["www.eldiario.es", "eldiario.es", "blog.eldiario.es"] {
            let link = format!("https://{host}/x");
            assert_eq!(
                linked_article(&post(&link), "eldiario.es"),
                Some(super::digest(&link))
            );
        }
        for link in [
            "https://other.example.org/story",
            "https://fakenews.example.org/story",
            "https://news.example.org.other.org/story",
        ] {
            assert!(linked_article(&post(link), "news.example.org").is_none());
        }
    }
}

#[test]
fn relative_links_and_rejection_reasons() {
    let feed:super::Feed=serde_json::from_value(serde_json::json!({"outlet":"Test","url":"https://news.example.org/rss/index.xml","lang":"en","excerpt":true})).unwrap();
    let xml=br#"<feed xmlns="http://www.w3.org/2005/Atom" xml:base="https://news.example.org/A/">
 <entry><title>Heading</title><link href="B/news"/><updated>2026-03-01T10:00:00Z</updated>
 <author><name>Alpha</name></author><author><name>Alpha</name></author><author><name>Bravo</name></author>
 <author><name>Charlie</name></author><author><name>Delta</name></author></entry>
 <entry><link href="B/other"/><updated>2026-03-01T10:00:00Z</updated></entry>
 <entry><title>Other</title><link href="https://other.example.org/b"/><updated>2026-03-01T10:00:00Z</updated></entry>
 </feed>"#;
    let mut intake = super::Intake::default();
    let rows = super::parse_reports(&feed, xml, &mut intake, None).unwrap();
    assert_eq!((intake.missing_title, intake.invalid_destination), (1, 1));
    assert_eq!(rows[0].url, "https://news.example.org/A/B/news");
    assert_eq!(rows[0].byline, "Alpha, Bravo, Charlie …");
}

#[test]
fn snapshot_storage_buffers() {
    let mut snapshot = Snapshot {
        channel: "bench".into(),
        etag: Some("one".into()),
        modified: None,
        rows: vec![Source::default(); 25],
    };
    for row in &mut snapshot.rows {
        row.title = "x".repeat(5700);
    }
    let old = serde_json::to_value(&snapshot).unwrap();
    let buffer = serde_json::to_string(&snapshot).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&buffer).unwrap(),
        old
    );
    assert!((140 * 1024..160 * 1024).contains(&buffer.len()));
    let old_strings: usize = old["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["title"].as_str().unwrap().len())
        .sum();
    println!(
        "{} bytes, previous intermediate title allocations alone {} bytes, direct path 0 intermediate titles",
        buffer.len(),
        old_strings
    );
}
