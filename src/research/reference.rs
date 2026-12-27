//! A second, tightly scoped path for explanatory material. A matching name
//! alone cannot disambiguate a person. Match the field or role as well.
use super::*;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub(super) fn folded(text: &str) -> String {
    text.to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

// Only map an explicit phrase, never infer a topic from the category.
// Short technical names are often lost by the clustering normalizer.
fn concept(title: &str) -> Option<&'static str> {
    if let Some(subject) = crate::markets::instrument(title) {
        return Some(subject);
    }
    let title = format!(" {} ", folded(title));
    // Both names are also common Spanish noun phrases about children.
    let climate = title.split_whitespace().any(|w| {
        [
            "clima",
            "climat",
            "weather",
            "piogg",
            "lluv",
            "pluie",
            "sequ",
            "drought",
            "regen",
            "frana",
            "frane",
            "flood",
            "inunda",
            "landslid",
            "pacific",
            "temperatur",
            "hurricane",
            "huracan",
            "meteor",
        ]
        .iter()
        .any(|root| w.starts_with(root))
    });
    if climate {
        if title.contains(" el nino ") {
            return Some("El Niño");
        }
        if title.contains(" la nina ") {
            return Some("La Niña");
        }
    }
    [
        ("Deepfake","deepfake|deepfakes"),
        ("Ultra-processed food","ultra processed food|ultra processed foods|alimenti ultraprocessati|alimentos ultraprocesados"),
        ("Solar energy","energia solar|energia solare|solar energy|energie solaire|solarenergie"),
        ("Data center","data centers|data center|centri dati|centros de datos|rechenzentrum|centres de donnees"),
        ("Carbon tax","carbon tax|taxe carbone|impuesto al carbono"),
        ("Electric vehicle","electric vehicles|electric vehicle|auto elettriche|vehiculos electricos|voitures electriques"),
        ("Semiconductor","semiconductors|semiconductor|semiconduttori|semiconductores|halbleiter"),
        ("Heat pump","heat pumps|pompe di calore|bombas de calor|pompes a chaleur|warmepumpen"),
        ("Inflation","inflation|inflazione|inflacion"),
        ("Minimum wage","minimum wage|salario minimo|salaire minimum|mindestlohn"),
        ("Quantum computing","quantum computing|computazione quantistica|computacion cuantica|informatique quantique"),
        ("Nuclear fusion","nuclear fusion|fusione nucleare|fusion nuclear|fusion nucleaire|kernfusion"),
        ("Microplastics","microplastics|microplastiche|microplasticos|microplastiques|mikroplastik"),
        ("Solar eclipse","solar eclipse|eclissi solare|eclipse solar|eclipse solaire|sonnenfinsternis"),
        ("Ransomware","ransomware"),
        ("Wind power","wind power|energia eolica|energie eolienne|windenergie"),
        ("Coral bleaching","coral bleaching|sbiancamento dei coralli|blanqueamiento de corales"),
        ("CRISPR","crispr"),
        ("Lithium-ion battery","lithium ion batteries|batterie agli ioni di litio|baterias de iones de litio"),
    ].into_iter().find(|(_,aliases)|aliases.split('|').any(|a|title.contains(&format!(" {a} ")))).map(|(name,_)|name)
}

fn roles(s: &str) -> TitleTerms {
    let mut keys = coverage_terms(s);
    let s = format!(" {} ", folded(s));
    for (role, labels) in [
        (
            "cinema",
            "film|films|pelicula|peliculas|cinema|cine|regista|attore|actor|filmmaker",
        ),
        (
            "music",
            "music|musica|musician|composer|compositore|compositor|musicale|musique",
        ),
        (
            "secretary",
            "secretary|segretario|segretaria|secretaria|secretario|secretaire",
        ),
        (
            "unitednations",
            "united nations|onu|nazioni unite|naciones unidas|nations unies",
        ),
        ("author", "writer|escritor|autore|author|scrittore|ecrivain"),
        (
            "sport",
            "football|footballer|calcio|calciatore|futbol|futbolista",
        ),
    ] {
        if labels
            .split('|')
            .any(|label| s.contains(&format!(" {label} ")))
        {
            for label in labels.split('|') {
                keys.remove(label);
            }
            keys.insert(role.into());
        }
    }
    keys
}

pub(super) fn former_officeholder(text: &str) -> bool {
    let opening = folded(&text.chars().take(240).collect::<String>());
    [
        "former president",
        "former minister",
        "former prime minister",
        "former secretary",
        "ex presidente",
        "ex presidenta",
        "expresidente",
        "expresidenta",
        "ex ministro",
        "ex ministra",
        "exministro",
        "exministra",
        "ex premier",
        "ancien ministre",
        "ancienne ministre",
        "ancien president",
        "ancienne presidente",
        "ancien premier ministre",
        "ehemaliger prasident",
        "ehemalige prasidentin",
        "ehemaliger minister",
        "ehemalige ministerin",
        "ehemaliger bundeskanzler",
    ]
    .iter()
    .any(|phrase| opening.contains(phrase))
}

pub(super) fn matches(seed: &Source, reference: &Source) -> bool {
    if reference.evidence_role() != "encyclopedia"
        || former_officeholder(&reference.text)
        || reference.social
        || reference.local_only()
        || !reference.id.starts_with("web-")
        || reference.text.chars().count() < 160
        || !crate::LANGUAGES.contains(&reference.lang.as_str())
        || !reference
            .url
            .starts_with(&format!("https://{}.wikipedia.org/?curid=", reference.lang))
    {
        return false;
    }
    if let Some(matches) = incident::matches(seed, reference) {
        return matches;
    }
    let name = folded(&reference.title);
    if concept(&seed.title).is_some_and(|c| folded(c) == name) {
        return true;
    }
    let headline = format!(" {} ", folded(&seed.title));
    if reference.title.contains('(')
        || !headline.contains(&format!(" {name} "))
        || coverage_terms(&reference.title).len() < 2
    {
        return false;
    }
    let clues: TitleTerms = roles(&seed.title)
        .difference(&roles(&reference.title))
        .cloned()
        .collect();
    let excerpt = roles(&reference.text);
    let shared: TitleTerms = clues.intersection(&excerpt).cloned().collect();
    shared.len() >= 2
        || ["cinema", "music", "unitednations", "author", "sport"]
            .into_iter()
            .any(|r| shared.contains(r))
}

// Ask for an exact title and a bounded lead. No linked page is fetched.
pub(super) async fn exact(lang: &str, title: &str) -> Option<Source> {
    if !crate::LANGUAGES.contains(&lang) || title.chars().count() > 80 {
        return None;
    }
    let mut url=Url::parse(&format!("https://{lang}.wikipedia.org/w/api.php?action=query&prop=extracts%7Cpageprops&ppprop=disambiguation&explaintext=1&exintro=1&exchars=1200&format=json&formatversion=2")).ok()?;
    url.query_pairs_mut().append_pair("titles", title);
    let data = get(url).await?;
    let row = data["query"]["pages"].as_array()?.first()?;
    if folded(row["title"].as_str()?) != folded(title) {
        return None;
    }
    let first = title
        .split(|c: char| !c.is_alphabetic())
        .find(|t| !t.is_empty())?
        .to_lowercase();
    let mut result = Provider::Wiki(lang).result(row, &[first])?;
    result.lookup_terms = vec![title.to_owned()];
    Some(result)
}

fn phrase(seed: &Source) -> Option<String> {
    // Keep multiword names together even when another proper name comes
    // earlier in the title. Avoid article-initial verbs and all-caps labels.
    let mut candidates = vec![];
    for clause in seed
        .title
        .split(|c: char| !c.is_alphabetic() && !c.is_whitespace())
    {
        let tokens: Vec<_> = clause.split_whitespace().collect();
        for pair in tokens.windows(2) {
            if pair.iter().all(|w| {
                w.starts_with(char::is_uppercase)
                    && w.chars().any(char::is_lowercase)
                    && (4..=32).contains(&w.chars().count())
            }) {
                candidates.push(pair.join(" "));
            }
        }
    }
    let preferred = history::subject_words(&seed.title).join(" ");
    candidates
        .iter()
        .find(|x| x.to_lowercase() == preferred)
        .cloned()
        .or_else(|| candidates.pop())
}

pub(super) async fn search(seed: &Source) -> Option<Source> {
    if seed.social
        || seed.context_only
        || seed.local_only()
        || !seed.private_preview.is_empty()
        || !crate::LANGUAGES.contains(&seed.lang.as_str())
    {
        return None;
    }
    if let Some(search) = incident::lookup(seed) {
        return tokio::time::timeout(Duration::from_secs(4), search)
            .await
            .ok()?
            .filter(|s| matches(seed, s));
    }
    let extra = concept(&seed.title)
        .map(String::from)
        .or_else(|| phrase(seed));
    let words = history::subject_words(&seed.title);
    let native = Provider::Wiki(&seed.lang);
    let english = async {
        let title = extra?;
        tokio::time::timeout(Duration::from_secs(4), exact("en", &title))
            .await
            .ok()?
    };
    let (a, b) = tokio::join!(native.lookup(&words), english);
    [a, b]
        .into_iter()
        .flatten()
        .find(|s| matches(seed, s))
        .map(|mut s| {
            s.context_only = true;
            s
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wiki(title: &str, text: &str) -> Source {
        Source {
            id: "web-test".into(),
            outlet: "Wikipedia".into(),
            lang: "en".into(),
            url: "https://en.wikipedia.org/?curid=123".into(),
            title: title.into(),
            text: text.repeat(5),
            context_only: true,
            ..Default::default()
        }
    }
    fn seed(title: &str) -> Source {
        Source {
            title: title.into(),
            lang: "it".into(),
            ..Default::default()
        }
    }
    #[test]
    fn exact_names_need_context_and_a_matching_field() {
        assert!(!matches(
            &seed("Agency director James Cameron appointed"),
            &wiki(
                "James Cameron",
                "A film director and writer who works in cinema. "
            )
        ));
        assert!(!matches(
            &seed("James Cameron appointed secretary"),
            &wiki("James Cameron", "A secretary at the local football club. ")
        ));
        let news = seed("Onu, Catherine Pollard segretaria generale ad interim");
        assert_eq!(phrase(&news).as_deref(), Some("Catherine Pollard"));
        let diplomat = wiki(
            "Catherine Pollard",
            "She served as an official of the United Nations. ",
        );
        assert!(matches(&news, &diplomat));
        let renamed = Source {
            reference_kind: "encyclopedia".into(),
            outlet: "New name".into(),
            ..diplomat.clone()
        };
        assert!(matches(&news, &renamed));
        for phrase in [
            "a former minister",
            "ex ministra",
            "expresidenta",
            "ancienne présidente",
            "ehemalige Ministerin",
        ] {
            let old = Source {
                text: format!("She is {phrase}. {}", renamed.text),
                ..renamed.clone()
            };
            assert!(!matches(&news, &old));
        }
        assert!(!matches(
            &news,
            &wiki(
                "Catherine Pollard",
                "A volunteer scout leader for many years. "
            )
        ));
        assert!(!matches(
            &news,
            &wiki(
                "Catherine Pollard (Scouting)",
                "A secretary and noted scouting leader. "
            )
        ));
        assert!(!matches(
            &seed("Altra Catherine Pollardson alle Nazioni Unite"),
            &diplomat
        ));
        assert!(!matches(
            &news,
            &Source {
                local_only: true,
                ..diplomat
            }
        ));
    }
    #[test]
    fn technical_background_needs_an_explicit_topic() {
        assert_eq!(concept("Rincari e salario minimo"), Some("Minimum wage"));
        assert_eq!(
            concept("Des fermes touchées par les microplastiques"),
            Some("Microplastics")
        );
        assert_eq!(concept("El Niño porta pioggia in Perù"), Some("El Niño"));
        assert_eq!(concept("El niño llega a casa"), None);
        assert_eq!(concept("La niña toca el piano"), None);
        let reference = wiki("Deepfake", "A technique for generating synthetic media. ");
        assert!(matches(
            &seed("El uso de deepfakes en la publicidad"),
            &reference
        ));
        assert!(!matches(
            &seed("Deepfakery in arts and fiction"),
            &reference
        ));
    }
    #[tokio::test]
    async fn private_titles_never_initiate_reference_lookup() {
        for s in [
            Source {
                social: true,
                ..seed("New solar energy project")
            },
            Source {
                private_preview: "personal".into(),
                ..seed("New solar energy project")
            },
            Source {
                context_only: true,
                ..seed("New solar energy project")
            },
            Source {
                local_only: true,
                ..seed("New solar energy project")
            },
        ] {
            assert!(search(&s).await.is_none());
        }
    }
}
