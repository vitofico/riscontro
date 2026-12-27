//! Keep the coarse desk for older clients. Geography, subject and format are
//! independent. Never infer jurisdiction from the language of a publication.
use super::{Event, label, terms};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

type Labels = [&'static str; 5];
const NEWS: Labels = [
    "Attualità",
    "Actualidad",
    "News",
    "Actualités",
    "Nachrichten",
];
const POLITICS: Labels = ["Politica", "Política", "Politics", "Politique", "Politik"];
const ECONOMY: Labels = ["Economia", "Economía", "Economy", "Économie", "Wirtschaft"];
const TECHNOLOGY: Labels = [
    "Tecnologia",
    "Tecnología",
    "Technology",
    "Technologies",
    "Technologie",
];
const CULTURE: Labels = ["Cultura", "Cultura", "Culture", "Culture", "Kultur"];
const ENVIRONMENT: Labels = [
    "Ambiente",
    "Medio ambiente",
    "Environment",
    "Environnement",
    "Umwelt",
];
const SCIENCE: Labels = ["Scienza", "Ciencia", "Science", "Sciences", "Wissenschaft"];
const SUBJECTS: &[(&str, Labels)] = &[
    (
        "cybersecurity cybersicurezza ciberseguridad cyberattack ciberataque databreach",
        [
            "Cybersicurezza",
            "Ciberseguridad",
            "Cybersecurity",
            "Cybersécurité",
            "Cybersicherheit",
        ],
    ),
    (
        "landslide frana derrumbe deslizamiento earthquake floods",
        [
            "Calamità",
            "Desastres",
            "Disasters",
            "Catastrophes",
            "Katastrophen",
        ],
    ),
    (
        "weather meteo nieblas lluvia lluvias viento maltempo neve snow",
        ["Meteo", "Tiempo", "Weather", "Météo", "Wetter"],
    ),
    (
        "climate clima climat klima environment ambiente medioambiente environnement umwelt renewables biodiversity biodiversita biodiversidad biodiversite biodiversitat nature natura naturaleza natur wildlife fauna habitat species specie especies especes artenschutz conservation deforestation foreste bosques forets walder ocean oceano oceans oceani oceanos meere butterflies farfalle mariposas papillons schmetterlinge whales balene ballenas baleines wale dolphins delfini delfines dauphins delfine glaciers ghiacciai glaciares gletscher",
        ENVIRONMENT,
    ),
    (
        "hospital health salute salud sanita sanidad medici healthcare",
        ["Salute", "Salud", "Health", "Santé", "Gesundheit"],
    ),
    (
        "justice investigation indagato investiga giudice jueza judge court tribunale",
        ["Giustizia", "Justicia", "Justice", "Justice", "Justiz"],
    ),
    (
        "migrantes immigration migration migrants asylum refugees",
        [
            "Migrazioni",
            "Migraciones",
            "Migration",
            "Migrations",
            "Migration",
        ],
    ),
    (
        "autobus pullman camion bus treno tren railway road transport",
        [
            "Trasporti",
            "Transporte",
            "Transport",
            "Transports",
            "Verkehr",
        ],
    ),
    (
        "operai obreros workers",
        [
            "Sicurezza sul lavoro",
            "Seguridad laboral",
            "Workplace safety",
            "Sécurité au travail",
            "Arbeitsschutz",
        ],
    ),
    (
        "war peace ceasefire attack gaza ukraine israel sanctions military defence",
        ["Esteri", "Internacional", "World", "International", "Welt"],
    ),
    (
        "tariffs trade chip chips comercio commercio",
        ["Commercio", "Comercio", "Trade", "Commerce", "Handel"],
    ),
    (
        "budget tariffs energy economy pensions inflation tax employment prices trade milioni millones million cuentas spending euro euros",
        ECONOMY,
    ),
    (
        "congress president government election parliament senate vote court law meloni sanchez trump referendum coalition motion resignation resigns deputati diputados deputies primarie governance governabilita gobernabilidad milleproroghe",
        POLITICS,
    ),
    (
        "school educatori educativo education curriculum teachers profesorado",
        [
            "Istruzione",
            "Educación",
            "Education",
            "Éducation",
            "Bildung",
        ],
    ),
    (
        "deepfakes starlink satellite satelliti satellitare technology tecnologia technologies tecnologie technologie technik software hardware smartphone smartphones robotics robotica robotique robotik robot robots semiconductor semiconductors semiconduttori semiconductores halbleiter microchips android openai chatgpt",
        TECHNOLOGY,
    ),
    (
        "arte cultura musica music documentary documentario art cinema film cultural song",
        CULTURE,
    ),
    (
        "police polizia policia morta lanciate gemelline twins",
        [
            "Cronaca",
            "Sucesos",
            "Public safety",
            "Faits divers",
            "Öffentliche Sicherheit",
        ],
    ),
];
const PLACES: &[(&str, &str)] = &[
    ("FR", "france paris parigi"),
    ("BA", "bosnia sarajevo"),
    ("PE", "peru lima"),
    ("EC", "ecuador"),
    ("MX", "mexico messico chiapas mexican"),
    ("US", "america texas california washington"),
    ("UA", "ukraine kiev"),
    ("RU", "russia moscow"),
    ("TR", "turkiye turchia turquia turkey"),
    ("KG", "kirguistan kyrgyzstan"),
    ("CU", "cuba havana habana"),
    ("PH", "philippines filipino filippine"),
    ("CN", "china cina chino chinese"),
    ("PS", "palestina palestine gaza"),
    ("IL", "israel"),
    ("DE", "germany berlin berlino"),
    ("GB", "london londra londres britain"),
    ("IR", "iran"),
    (
        "IT",
        "italy roma quirinale milano torino campania sicilia venezia lombardia sardegna sardinia bologna genova",
    ),
    (
        "ES",
        "spain madrid barcelona badalona badajoz catalunya sevilla valencia extremadura aragon andalucia galicia canarias castilla murcia euskadi",
    ),
    ("EU", "europe bruxelles"),
];

pub(crate) fn normalize(s: &str) -> String {
    s.to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

pub fn reclassify(card: &mut Event, lang: &str) {
    let series = card
        .sources
        .iter()
        .filter(|s| s.primary && s.outlet.eq_ignore_ascii_case("istat"))
        .filter_map(|s| crate::markets::series(&s.title))
        .collect::<std::collections::BTreeSet<_>>();
    card.series_id = if series.len() == 1 {
        series.first().unwrap().to_string()
    } else {
        String::new()
    };
    let mut tokens = std::collections::BTreeSet::new();
    let mut headlines = Vec::new();
    for s in &card.sources {
        tokens.extend(terms(&s.title));
        let raw = normalize(&s.title);
        tokens.extend(
            raw.split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(str::to_string),
        );
        headlines.push(raw);
    }
    let phrase = |p: &str| headlines.iter().any(|t| t.contains(p));
    if [
        "data centers",
        "data centres",
        "artificial intelligence",
        "intelligenza artificiale",
        "inteligencia artificial",
        "intelligence artificielle",
        "kunstliche intelligenz",
    ]
    .into_iter()
    .any(phrase)
    {
        tokens.insert("technology".into());
    }
    let has = |words: &str| words.split_whitespace().any(|w| tokens.contains(w));
    let hint = card
        .sources
        .iter()
        .filter_map(|s| match s.country_hint.as_str() {
            "IT" => Some("IT"),
            "ES" => Some("ES"),
            "EU" => Some("EU"),
            _ => None,
        })
        .min();
    let mut places: Vec<&str> = PLACES
        .iter()
        .filter_map(|&(code, keys)| has(keys).then_some(code))
        .collect();
    let explicit = !places.is_empty();
    // Use secondary geography only with reinforcing contextual clues from a
    // permitted excerpt. A single mention is insufficient.
    let excerpt = |a: &str, b: &str| {
        card.sources.iter().any(|s| {
            let text = normalize(&s.text);
            text.contains(a) && text.contains(b)
        })
    };
    if has("cuba") && excerpt("bologna", "emilia") && !places.contains(&"IT") {
        places.push("IT");
    }
    if excerpt("filipino", "ncca") && !places.contains(&"PH") {
        places.push("PH");
    }
    if has("africa") && places.is_empty() {
        places.push("002");
    } // UN M49 continent
    if excerpt("senate", "national defense authorization") && !places.contains(&"US") {
        places.push("US");
    }
    let from_excerpt = !explicit && !places.is_empty() && !places.contains(&"002");
    let mut institution = None;
    if has("ayuso moncloa psoe feijoo podemos junts")
        || phrase("bono cultural joven")
        || phrase("tribunal de cuentas")
        || (has("diputados") && has("congreso") && has("legislatura paritario"))
    {
        institution = Some("ES");
    } else if has(
        "meloni mattarella salvini schlein tajani manovra milleproroghe cgil confindustria",
    ) || phrase("palazzo chigi")
        || phrase("campo largo")
    {
        institution = Some("IT");
    }
    if has("trump") && !places.contains(&"US") {
        places.push("US");
    }
    if phrase("u.s.") && !places.contains(&"US") {
        places.push("US");
    }
    for code in [institution, hint].into_iter().flatten() {
        if !places.contains(&code) {
            places.push(code);
        }
    }
    let desk = places
        .iter()
        .find(|code| matches!(**code, "IT" | "ES" | "EU"))
        .copied();
    card.country = desk.unwrap_or("WORLD").into();
    let (confidence, basis) = if explicit {
        ("high", "place")
    } else if from_excerpt {
        ("medium", "excerpt")
    } else if places.contains(&"002") {
        ("medium", "region")
    } else if institution.is_some() {
        ("medium", "institution")
    } else if hint.is_some() {
        ("medium", "section")
    } else if !places.is_empty() {
        ("medium", "actor")
    } else {
        ("low", "unresolved")
    };
    card.confidence = confidence.into();
    card.classification_basis = basis.into();
    card.places = places.into_iter().map(String::from).collect();
    // ISO subdivision codes keep regional search stable across display languages.
    card.regions = [
        ("ES-CT", "badalona barcelona catalunya"),
        ("ES-MD", "madrid"),
        ("ES-EX", "badajoz extremadura"),
        ("IT-88", "sardegna sardinia"),
        ("IT-45", "bologna"),
        ("MX-CHP", "chiapas"),
        ("US-TX", "texas"),
        ("US-CA", "california"),
    ]
    .into_iter()
    .filter(|(_, keys)| has(keys))
    .map(|(code, _)| code.into())
    .collect();
    // Send only a curated lookup key. Directories do not count as evidence
    // and reader queries are never forwarded to an external search service.
    card.directory = if has("camera") && has("budget vote approves") && card.country == "IT" {
        "camera"
    } else if card.country == "ES" && has("congress") && has("deputies diputados") {
        "congreso"
    } else if phrase("tribunal de cuentas") && card.country == "ES" {
        "tcu"
    } else if has("madrid ayuso") && has("millones contratos licitacion") {
        "madrid"
    } else if has("meteo nieblas lluvia lluvias viento")
        && (card.country == "ES"
            || card
                .sources
                .iter()
                .any(|s| s.outlet == "elDiario.es" && s.url.contains("/el-tiempo/")))
    {
        "aemet"
    } else {
        ""
    }
    .into();
    let mut tags: Vec<Labels> = Vec::new();
    if has("budget") && has("camera parliament congress senate") {
        tags.push(POLITICS);
    } else if card.directory == "tcu" {
        tags.push(ECONOMY);
    }
    if has("donazioni donaciones donations") {
        tags.push([
            "Aiuti umanitari",
            "Ayuda humanitaria",
            "Humanitarian aid",
            "Aide humanitaire",
            "Humanitäre Hilfe",
        ]);
    }
    if has("associazione asociacion association") {
        tags.push([
            "Società civile",
            "Sociedad civil",
            "Civil society",
            "Société civile",
            "Zivilgesellschaft",
        ]);
    }
    if has(
        "luna moon mond lune eclipse eclissi science scienza ciencia sciences wissenschaft astronomy astronomia astronomie telescope telescopio teleskop galaxy galaxies galassia galaxia galaxie planets pianeti planetas planetes planeten astronauts astronauti astronautas spacewalk spaziale superluna starship nasa physics fisica physique physik",
    ) {
        tags.push(SCIENCE);
    }
    if has("development desarrollo sviluppo") {
        tags.push([
            "Sviluppo",
            "Desarrollo",
            "Development",
            "Développement",
            "Entwicklung",
        ]);
    }
    for &(keys, labels) in SUBJECTS {
        if has(keys) && !tags.contains(&labels) {
            tags.push(labels);
        }
    }
    if (phrase("campo largo") || phrase("bono cultural joven") || has("manovra"))
        && !tags.contains(&POLITICS)
    {
        tags.push(POLITICS);
    }
    if has("chip chips") && !tags.contains(&ECONOMY) {
        tags.push(ECONOMY);
    }
    if has("millones milioni million") && has("government gobierno governo ayuso") {
        tags.push([
            "Spesa pubblica",
            "Gasto público",
            "Public spending",
            "Dépenses publiques",
            "Staatsausgaben",
        ]);
    }
    // Use dedicated desks only when the headline gives no stronger signal.
    if tags.is_empty() {
        let desk = card.sources.iter().find_map(|source| {
            let path = source.url.strip_prefix("https://www.eldiario.es/")?;
            match path.split_once('/')?.0 {
                "tecnologia" => Some(TECHNOLOGY),
                "cultura" => Some(CULTURE),
                "ballenablanca" => Some(ENVIRONMENT),
                "ciencia" => Some(SCIENCE),
                _ => None,
            }
        });
        tags.extend(desk);
    }
    // Evaluate each headline on its own. Never join a market name in one
    // article with a price movement in an unrelated secondary headline.
    let mut sectors = Vec::new();
    for (s, title) in card.sources.iter().zip(&headlines) {
        if let Some(sector) = crate::markets::classify(title, &s.url) {
            if !sectors.contains(&sector.labels()) {
                sectors.push(sector.labels());
            }
            for detail in crate::markets::subsectors(title) {
                if !sectors.contains(&detail) {
                    sectors.push(detail);
                }
            }
        }
    }
    if !sectors.is_empty() {
        sectors.insert(0, crate::markets::MARKETS);
        if !tags.contains(&ECONOMY) {
            sectors.push(ECONOMY);
        }
        tags.splice(..0, sectors);
    }
    let primary = tags.first().copied().unwrap_or(NEWS);
    card.topic = label(lang, primary).into();
    card.topic_key = primary[2].into();
    card.tag_keys = tags.iter().map(|t| t[2].to_owned()).collect();
    card.tags = tags.into_iter().map(|t| label(lang, t).into()).collect();
    let format = card.sources.first().map_or("", |s| s.format.as_str());
    let genre = if has("interview intervista entrevista")
        || format == "interview"
        || excerpt("exclusive", "conversation")
    {
        [
            "Intervista",
            "Entrevista",
            "Interview",
            "Entretien",
            "Interview",
        ]
    } else if has("donazioni donaciones donations") {
        ["Appello", "Llamamiento", "Appeal", "Appel", "Aufruf"]
    } else if card.sources.iter().all(|s| s.primary) {
        [
            "Fonte primaria",
            "Fuente primaria",
            "Primary source",
            "Source primaire",
            "Primärquelle",
        ]
    } else if has("editorial editoriale opinion opinione")
        || card
            .sources
            .iter()
            .any(|s| s.url.contains("/blog/") || s.url.contains("/opinion/"))
    {
        ["Opinione", "Opinión", "Opinion", "Opinion", "Meinung"]
    } else {
        match format {
            "video" => ["Video", "Vídeo", "Video", "Vidéo", "Video"],
            "live" => ["Diretta", "Directo", "Live", "En direct", "Live"],
            "article" => ["Articolo", "Artículo", "Article", "Article", "Artikel"],
            _ => ["", "", "", "", ""],
        }
    };
    card.genre = label(lang, genre).into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Source;
    fn classify(title: &str, hint: &str, lang: &str) -> Event {
        let mut card = Event {
            sources: vec![Source {
                title: title.into(),
                country_hint: hint.into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        reclassify(&mut card, lang);
        card
    }
    #[test]
    fn desk_is_only_a_fallback() {
        let mut card = classify("A new release", "", "en");
        card.sources[0].url = "https://www.eldiario.es/tecnologia/story".into();
        reclassify(&mut card, "it");
        assert_eq!(card.topic_key, "Technology");
        card.sources[0].title = "Voto in parliament".into();
        reclassify(&mut card, "es");
        assert_eq!(card.topic_key, "Politics");
    }

    #[test]
    fn discovery_topics_survive_translation() {
        for (headline, key) in [
            ("Biodiversità nelle foreste alpine", "Environment"),
            ("La migrazione delle farfalle monarca", "Environment"),
            ("Robótica para todos", "Technology"),
            ("Wildlife returns to the river", "Environment"),
            ("Des galaxies lointaines", "Science"),
            ("Künstliche Intelligenz im Alltag", "Technology"),
            ("Intelligence agency briefs parliament", "Politics"),
        ] {
            for lang in crate::LANGUAGES {
                assert_eq!(classify(headline, "", lang).topic_key, key, "{headline}");
            }
        }
    }

    #[test]
    fn location_is_not_language_or_a_generic_building() {
        let card = classify("Parigi, evacuato un palazzo nel centro", "", "it");
        assert_eq!(card.country, "WORLD");
        assert_eq!(card.places, ["FR"]);
        assert_eq!(
            classify("Un palazzo nel centro", "", "it").confidence,
            "low"
        );
        assert_eq!(
            classify(
                "El Tribunal de Cuentas revisa el Bono Cultural Joven",
                "",
                "es"
            )
            .country,
            "ES"
        );
        assert_eq!(
            classify("Endesa comunica un ciberataque", "", "es")
                .places
                .len(),
            0
        );
        let visit = classify("Meloni in Bosnia", "IT", "it");
        assert_eq!(visit.places, ["BA", "IT"]);
        assert_eq!(visit.country, "IT");
    }
    #[test]
    fn directories_are_lookups_and_never_reporting_origins() {
        for (headline, hint, key) in [
            ("La Camera approva la manovra", "IT", "camera"),
            ("El Congreso recibe nuevos diputados", "ES", "congreso"),
            ("Informe del Tribunal de Cuentas", "ES", "tcu"),
            ("Madrid aprueba contratos de salud", "ES", "madrid"),
            ("Nieblas y viento", "ES", "aemet"),
            ("Nieblas y viento", "", ""),
        ] {
            let story = classify(headline, hint, "en");
            assert_eq!(story.directory, key);
            assert!(!story.comparable());
            assert_eq!(story.tag_keys, classify(headline, hint, "it").tag_keys);
        }
    }

    #[test]
    fn subject_outranks_section_and_supports_multiple_labels() {
        assert_eq!(
            classify("Cybersicurezza, come proteggersi", "IT", "it").topic,
            "Cybersicurezza"
        );
        let story = classify("El gobierno de Ayuso destina millones a salud", "ES", "es");
        for label in ["Economía", "Salud", "Política", "Gasto público"] {
            assert!(story.tags.iter().any(|t| t == label), "{label}");
        }
        let trade = classify("Trump, Cina e Ue discutono i dazi", "", "en");
        assert!(trade.tags.contains(&"Trade".to_string()));
        assert!(
            trade
                .places
                .iter()
                .all(|p| ["US", "CN", "EU"].contains(&p.as_str()))
        );
        assert_eq!(trade.places.len(), 3);
    }
}
