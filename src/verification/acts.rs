//! Only fixed public record routes. No arbitrary article URL, redirect,
//! cookie, user-supplied query or private feed is used for this lookup.
use super::{Source, Url, checked_url};
use scraper::{Html, Selector};

fn digits(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn record(url: &Url) -> Option<(Url, &'static str)> {
    if url.query().is_some() || url.fragment().is_some() {
        return None;
    }
    let path = url.path().trim_start_matches('/');
    if !path
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/-._~".contains(&b))
    {
        return None;
    }
    let pieces = path.split('/').collect::<Vec<_>>();
    let (base, lang) = match (url.host_str()?, pieces.as_slice()) {
        ("www.ecb.europa.eu", ["press", "pr", "date", year, "html", file]) if digits(year, 4) => {
            let (stamp, rest) = file.strip_prefix("ecb.mp")?.split_once('~')?;
            let (hash, translation) = rest.split_once('.')?;
            let language = translation.strip_suffix(".html")?;
            if !digits(stamp, 6)
                || !year.ends_with(&stamp[..2])
                || hash.len() != 10
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            (
                "https://www.ecb.europa.eu",
                *crate::LANGUAGES.iter().find(|&&l| l == language)?,
            )
        }
        ("www.federalreserve.gov", ["newsevents", "pressreleases", file]) => {
            let date = file.strip_prefix("monetary")?.strip_suffix(".htm")?;
            if date.len() != 9 || !digits(&date[..8], 8) || !date.as_bytes()[8].is_ascii_lowercase()
            {
                return None;
            }
            ("https://www.federalreserve.gov", "en")
        }
        ("www.gazzettaufficiale.it", ["eli", "id", y, m, d, code, "sg" | "SG"])
            if digits(y, 4) && digits(m, 2) && digits(d, 2) && code.len() == 8 =>
        {
            ("https://www.gazzettaufficiale.it", "it")
        }
        ("eur-lex.europa.eu", ["eli", "reg" | "dir" | "dec", y, n, "oj", locale])
            if digits(y, 4) && !n.is_empty() && n.len() < 8 && digits(n, n.len()) =>
        {
            (
                "https://eur-lex.europa.eu",
                *crate::LANGUAGES
                    .iter()
                    .find(|&&l| l.eq_ignore_ascii_case(locale))?,
            )
        }
        _ => return None,
    };
    Some((Url::parse(&format!("{base}/{path}")).ok()?, lang))
}
fn extract(bytes: &[u8]) -> Option<String> {
    let doc = Html::parse_document(std::str::from_utf8(bytes).ok()?);
    let select = Selector::parse(
        "main p, article p, .section p, #article p, .col-xs-12 p, .oj-normal, .testoAtto",
    )
    .ok()?;
    let text = doc
        .select(&select)
        .map(|p| p.text().collect::<Vec<_>>().join(" "))
        .filter(|s| s.chars().count() > 40)
        .take(4)
        .collect::<Vec<_>>()
        .join("\n");
    (!text.is_empty()).then(|| {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(1000)
            .collect()
    })
}

pub(super) async fn load(s: &Source) -> Option<Source> {
    let (url, lang) = record(&checked_url(s)?)?;
    let bytes = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        crate::research::download(url),
    )
    .await
    .ok()??;
    Some(Source {
        format: "official-record".into(),
        primary: true,
        lang: lang.into(),
        text: extract(&bytes)?,
        ..s.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_record_routes_only() {
        let url =
            "https://www.ecb.europa.eu//press/pr/date/2026/html/ecb.mp261217~97b834c192.en.html";
        let (u, lang) = record(&Url::parse(url).unwrap()).unwrap();
        assert_eq!(lang, "en");
        assert_eq!(
            u.path(),
            "/press/pr/date/2026/html/ecb.mp261217~97b834c192.en.html"
        );
        for bad in [
            format!("{url}?topic=test"),
            url.replace(".eu/", ".eu.invalid/"),
            url.replace("ecb.mp", "ecb.sp"),
            url.replace(".en.html", ".pdf"),
        ] {
            assert!(record(&Url::parse(&bad).unwrap()).is_none());
        }
        assert_eq!(extract(b"<nav>Decision</nav><main><p>Central bank published a decision on its benchmark rate.</p></main>").unwrap(),"Central bank published a decision on its benchmark rate.");
    }
    #[tokio::test]
    #[ignore = "contacts the ECB public register"]
    async fn official_record_probe() {
        let s = Source {
            url:
                "https://www.ecb.europa.eu//press/pr/date/2026/html/ecb.mp261217~97b834c192.en.html"
                    .into(),
            ..Default::default()
        };
        let r = load(&s).await.unwrap();
        let fact = "The ECB raised interest rates by 25 basis points.";
        assert_eq!(
            super::super::classify(fact, &[(&r, &r.text)], String::new()).status,
            "documented"
        );
    }
}
