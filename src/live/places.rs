//! One table of place names in the five languages, without accents. Matching,
//! classification and episodes read it, so a new spelling is added once.
use std::collections::HashMap;
use std::sync::LazyLock;

struct Country {
    key: &'static str,
    code: &'static str,
    names: &'static str,
    // Adjectives name an actor. Never use them to locate an incident.
    adjectives: &'static str,
}

const fn country(
    key: &'static str,
    code: &'static str,
    names: &'static str,
    adjectives: &'static str,
) -> Country {
    Country {
        key,
        code,
        names,
        adjectives,
    }
}

// Leave out spellings that mean something else in another language: Island,
// Mali, Hollande and Jordan. A longer name wins over a shorter one, so South
// Sudan is not Sudan and a chile pepper is not a country.
const COUNTRIES: &[Country] = &[
    country(
        "italy",
        "IT",
        "italia|italy|italien|italie",
        "italiano|italiana|italian|italienne|italienisch",
    ),
    country(
        "spain",
        "ES",
        "spain|espana|spagna|espagne|spanien",
        "espanol|espanola|spagnolo|spanish|espagnol|espagnole|spanisch",
    ),
    country(
        "france",
        "FR",
        "francia|france|frankreich",
        "francese|french",
    ),
    country(
        "germany",
        "DE",
        "germania|germany|deutschland|allemagne|alemania",
        "german",
    ),
    country(
        "britain",
        "GB",
        "united kingdom|regno unito|reino unido|royaume uni|vereinigtes konigreich|vereinigten konigreich|great britain|britain|gran bretagna|gran bretana|grande bretagne|großbritannien|grossbritannien",
        "british|britannico|britannica|britannici|britanniche|britanico|britanica|britanicos|britannique|britanniques|britisch|britische|britischen|britischer",
    ),
    country(
        "northernireland",
        "GB",
        "northern ireland|irlanda del nord|irlanda del norte|irlande du nord|nordirland",
        "",
    ),
    country(
        "america",
        "US",
        "united states|stati uniti|estados unidos|etats unis|vereinigte staaten|vereinigten staaten|usa|eeuu|ee uu",
        "american|americans|americani|statunitense|statunitensi|estadounidense|estadounidenses|americain|americaine|americains|amerikanisch|amerikanische|amerikanischen|amerikanischer",
    ),
    country(
        "canada",
        "CA",
        "canada|kanada|british columbia|colombie britannique|columbia britannica|colombia britanica",
        "",
    ),
    country("mexico", "MX", "mexico|messico|mexique|mexiko", ""),
    country(
        "ukraine",
        "UA",
        "ukraine|ucraina|ucrania",
        "ucraniano|ucraino|ucraniana|ukrainian",
    ),
    country(
        "russia",
        "RU",
        "russia|rusia|russie|russland",
        "ruso|rusa|russo|russa|russian",
    ),
    country(
        "belarus",
        "BY",
        "belarus|bielorussia|bielorrusia|bielorussie|weißrussland",
        "",
    ),
    country("moldova", "MD", "moldova|moldavia|moldavie|moldawien", ""),
    country("poland", "PL", "poland|polonia|pologne|polen", ""),
    country(
        "hungary",
        "HU",
        "hungary|ungheria|hungria|hongrie|ungarn",
        "",
    ),
    country("romania", "RO", "romania|rumania|roumanie|rumanien", ""),
    country("bulgaria", "BG", "bulgaria|bulgarie|bulgarien", ""),
    country("greece", "GR", "grecia|greece|grece|griechenland", ""),
    country("cyprus", "CY", "cyprus|cipro|chipre|chypre|zypern", ""),
    country(
        "turkey",
        "TR",
        "turkey|turkiye|turchia|turquia|turquie|turkei",
        "",
    ),
    country("austria", "AT", "austria|autriche|osterreich", ""),
    country(
        "switzerland",
        "CH",
        "switzerland|svizzera|suiza|suisse|schweiz",
        "",
    ),
    country(
        "belgium",
        "BE",
        "belgium|belgio|belgica|belgique|belgien",
        "",
    ),
    country(
        "netherlands",
        "NL",
        "netherlands|paesi bassi|paises bajos|pays bas|niederlande|niederlanden|olanda|holanda",
        "",
    ),
    country("portugal", "PT", "portugal|portogallo", ""),
    country("ireland", "IE", "ireland|irlanda|irlande|irland", ""),
    country("denmark", "DK", "denmark|danimarca|dinamarca|danemark", ""),
    country(
        "greenland",
        "GL",
        "greenland|groenlandia|groenland|gronland",
        "",
    ),
    country("iceland", "IS", "iceland|islanda|islandia|islande", ""),
    country(
        "norway",
        "NO",
        "norway|norvegia|noruega|norvege|norwegen",
        "",
    ),
    country("sweden", "SE", "sweden|svezia|suecia|suede|schweden", ""),
    country("finland", "FI", "finland|finlandia|finlande|finnland", ""),
    country("estonia", "EE", "estonia|estonie|estland", ""),
    country(
        "latvia",
        "LV",
        "latvia|lettonia|letonia|lettonie|lettland",
        "",
    ),
    country("lithuania", "LT", "lithuania|lituania|lituanie|litauen", ""),
    country(
        "czechia",
        "CZ",
        "czechia|czech republic|cechia|repubblica ceca|chequia|republica checa|tchequie|republique tcheque|tschechien",
        "",
    ),
    country(
        "slovakia",
        "SK",
        "slovakia|slovacchia|eslovaquia|slovaquie|slowakei",
        "",
    ),
    country(
        "slovenia",
        "SI",
        "slovenia|eslovenia|slovenie|slowenien",
        "",
    ),
    country(
        "croatia",
        "HR",
        "croatia|croazia|croacia|croatie|kroatien",
        "",
    ),
    country("serbia", "RS", "serbia|serbien|serbie", ""),
    country("bosnia", "BA", "bosnia|bosnie|bosnien", ""),
    country("albania", "AL", "albania|albanie|albanien", ""),
    country("israel", "IL", "israel|israele", "israeli"),
    country("palestine", "PS", "palestine|palestina|palastina", ""),
    country("lebanon", "LB", "lebanon|libano|liban|libanon", ""),
    country("syria", "SY", "syria|siria|syrie|syrien", ""),
    country("iraq", "IQ", "iraq|irak", ""),
    country("iran", "IR", "iran", "iraniano|irani"),
    country("yemen", "YE", "yemen|jemen", ""),
    country("qatar", "QA", "qatar|katar", ""),
    country(
        "saudiarabia",
        "SA",
        "saudi arabia|arabia saudita|arabia saudi|arabie saoudite|saudi arabien",
        "",
    ),
    country(
        "emirates",
        "AE",
        "united arab emirates|uae|emirati arabi uniti|emiratos arabes unidos|emirats arabes unis|vereinigte arabische emirate|vereinigten arabischen emirate",
        "",
    ),
    country("armenia", "AM", "armenia|armenie|armenien", ""),
    country(
        "azerbaijan",
        "AZ",
        "azerbaijan|azerbaigian|azerbaiyan|azerbaidjan|aserbaidschan",
        "",
    ),
    country(
        "kazakhstan",
        "KZ",
        "kazakhstan|kazakistan|kazajistan|kasachstan",
        "",
    ),
    country("afghanistan", "AF", "afghanistan|afganistan", ""),
    country("pakistan", "PK", "pakistan", ""),
    country("india", "IN", "india|inde|indien", ""),
    country("nepal", "NP", "nepal", ""),
    country("bangladesh", "BD", "bangladesh|bangladesch|banglades", ""),
    country("srilanka", "LK", "sri lanka", ""),
    country("myanmar", "MM", "myanmar|birmania|birmanie|burma", ""),
    country(
        "thailand",
        "TH",
        "thailand|thailandia|tailandia|thailande",
        "",
    ),
    country("vietnam", "VN", "vietnam", ""),
    country(
        "philippines",
        "PH",
        "philippines|filippine|filipinas|philippinen",
        "",
    ),
    country("indonesia", "ID", "indonesia|indonesie|indonesien", ""),
    country("malaysia", "MY", "malaysia|malesia|malasia|malaisie", ""),
    country("singapore", "SG", "singapore|singapur|singapour", ""),
    country(
        "china",
        "CN",
        "china|cina|chine",
        "cinese|cinesi|chino|chinese",
    ),
    country("taiwan", "TW", "taiwan", ""),
    country("japan", "JP", "japan|giappone|japon", ""),
    country(
        "southkorea",
        "KR",
        "south korea|corea del sud|corea del sur|coree du sud|sudkorea",
        "",
    ),
    country(
        "northkorea",
        "KP",
        "north korea|corea del nord|corea del norte|coree du nord|nordkorea",
        "",
    ),
    country("australia", "AU", "australia|australie|australien", ""),
    country(
        "newzealand",
        "NZ",
        "new zealand|nuova zelanda|nueva zelanda|nouvelle zelande|neuseeland",
        "",
    ),
    country("egypt", "EG", "egypt|egitto|egipto|egypte|agypten", ""),
    country("libya", "LY", "libya|libia|libye|libyen", ""),
    country("tunisia", "TN", "tunisia|tunez|tunisie|tunesien", ""),
    country("algeria", "DZ", "algeria|argelia|algerie|algerien", ""),
    country(
        "morocco",
        "MA",
        "morocco|marocco|marruecos|maroc|marokko",
        "",
    ),
    country("sudan", "SD", "sudan|soudan", ""),
    country(
        "southsudan",
        "SS",
        "south sudan|sud sudan|sudan del sur|soudan du sud|sudsudan",
        "",
    ),
    country("ethiopia", "ET", "ethiopia|etiopia|ethiopie|athiopien", ""),
    country("somalia", "SO", "somalia|somalie", ""),
    country(
        "kenya",
        "KE",
        "kenya|kenia",
        "kenyan|kenyans|keniano|keniana|keniota|kenianisch",
    ),
    country("uganda", "UG", "uganda|ouganda", ""),
    country("rwanda", "RW", "rwanda|ruanda", ""),
    country("tanzania", "TZ", "tanzania|tanzanie|tansania", ""),
    country("congo", "CD", "congo|kongo", ""),
    country("nigeria", "NG", "nigeria", ""),
    country("cameroon", "CM", "cameroon|cameroun|kamerun|camerun", ""),
    country(
        "ghana",
        "GH",
        "ghana",
        "ghanaian|ghanaians|ghanese|ghanesen|ghanesi|ghaneen|ghanes|ghanesa",
    ),
    country("mozambique", "MZ", "mozambique|mozambico|mosambik", ""),
    country("zimbabwe", "ZW", "zimbabwe|simbabwe", ""),
    country(
        "southafrica",
        "ZA",
        "south africa|sudafrica|afrique du sud|sudafrika",
        "",
    ),
    country("cuba", "CU", "cuba|kuba", ""),
    country("haiti", "HT", "haiti", ""),
    country("panama", "PA", "panama", ""),
    country("guatemala", "GT", "guatemala", ""),
    country("honduras", "HN", "honduras", ""),
    country("nicaragua", "NI", "nicaragua", ""),
    country("venezuela", "VE", "venezuela", ""),
    country("colombia", "CO", "colombia|colombie|kolumbien", ""),
    country("ecuador", "EC", "ecuador|equateur", ""),
    country("peru", "PE", "peru|perou", ""),
    country("bolivia", "BO", "bolivia|bolivie|bolivien", ""),
    country("brazil", "BR", "brazil|brasil|brasile|bresil|brasilien", ""),
    country("chile", "CL", "chile|cile|au chili|le chili", ""),
    country("argentina", "AR", "argentina|argentine|argentinien", ""),
    country("uruguay", "UY", "uruguay", ""),
    country("paraguay", "PY", "paraguay", ""),
];

// Cities, regions and names shared by two countries. They link headlines but
// do not place a story. French Damas and Italian Seul are ordinary words.
const OTHERS: &[(&str, &str)] = &[
    ("korea", "corea|coree"),
    ("chilepepper", "chile pepper|chile peppers|chile sauce"),
    // Spanish "polen" is also pollen.
    ("pollen", "el polen|al polen|del polen|de polen|polen en"),
    ("crete", "creta|kreta"),
    ("roma", "rome|rom"),
    ("milano", "milan"),
    ("paris", "parigi"),
    ("london", "londra|londres"),
    ("berlin", "berlino"),
    ("bruxelles", "bruselas|brussels|brussel"),
    ("geneva", "ginevra|ginebra|geneve|genf"),
    ("moscow", "mosca|moscu|moscou|moskau"),
    ("kiev", "kyiv"),
    ("athens", "atene|atenas|athenes|athen"),
    ("vienna", "viena|vienne|wien"),
    ("warsaw", "varsavia|varsovia|varsovie|warschau"),
    ("lisbon", "lisbona|lisboa|lisbonne|lissabon"),
    ("prague", "praga|prag"),
    ("copenhagen", "copenaghen|copenhague|kopenhagen"),
    ("stockholm", "stoccolma|estocolmo"),
    ("dublin", "dublino"),
    ("belgrade", "belgrado|belgrad"),
    ("bucharest", "bucarest|bukarest"),
    ("damascus", "damasco|damaskus"),
    ("beirut", "beyrouth"),
    ("baghdad", "bagdad"),
    ("tehran", "teheran"),
    ("jerusalem", "gerusalemme|jerusalen"),
    ("cairo", "kairo|le caire"),
    ("algiers", "algeri|argel|alger|algier"),
    ("tunis", "tunisi"),
    ("khartoum", "jartum|khartum"),
    ("kabul", "kaboul"),
    ("newdelhi", "new delhi|nuova delhi|nueva delhi|neu delhi"),
    ("beijing", "pechino|pekin|peking"),
    ("tokyo", "tokio"),
    ("havana", "habana|havane|havanna|avana"),
];

// The key and, for a country, its code.
type Entry = (&'static str, &'static str);
#[derive(Default)]
struct Names {
    words: HashMap<&'static str, Entry>,
    // Longer names by first word, longest first.
    phrases: HashMap<&'static str, Vec<(Vec<&'static str>, Entry)>>,
}

static NAMES: LazyLock<Names> = LazyLock::new(|| {
    let mut names = Names::default();
    let countries = COUNTRIES
        .iter()
        .flat_map(|c| [(c.names, (c.key, c.code)), (c.adjectives, (c.key, c.code))]);
    let others = OTHERS.iter().map(|&(key, list)| (list, (key, "")));
    for (list, entry) in countries.chain(others) {
        for name in list.split('|').filter(|name| !name.is_empty()) {
            let parts: Vec<_> = name.split(' ').collect();
            if parts.len() == 1 {
                names.words.insert(name, entry);
            } else {
                names
                    .phrases
                    .entry(parts[0])
                    .or_default()
                    .push((parts, entry));
            }
        }
    }
    for list in names.phrases.values_mut() {
        list.sort_by_key(|(parts, _)| std::cmp::Reverse(parts.len()));
    }
    names
});

fn longer(words: &[&str]) -> Option<(Entry, usize)> {
    NAMES
        .phrases
        .get(words.first()?)?
        .iter()
        .find(|(parts, _)| words.starts_with(parts))
        .map(|(parts, entry)| (*entry, parts.len()))
}

/// The shared word for a place written as one word without accents.
pub(crate) fn word(name: &str) -> Option<&'static str> {
    NAMES.words.get(name).map(|(key, _)| *key)
}

/// The shared word for a longer name at the start, and how many words it takes.
pub(super) fn phrase(words: &[&str]) -> Option<(&'static str, usize)> {
    longer(words).map(|((key, _), n)| (key, n))
}

/// Codes of the countries named in a folded headline, in order of mention.
pub(super) fn codes(folded: &str) -> Vec<&'static str> {
    let words: Vec<_> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let mut found = Vec::new();
    let mut rest = words.as_slice();
    while let Some(first) = rest.first() {
        let single = || NAMES.words.get(first).map(|entry| (*entry, 1));
        let Some(((_, code), n)) = longer(rest).or_else(single) else {
            rest = &rest[1..];
            continue;
        };
        if !code.is_empty() && !found.contains(&code) {
            found.push(code);
        }
        rest = &rest[n..];
    }
    found
}

/// Every country with its names, for a scan of running text.
pub(crate) fn countries() -> impl Iterator<Item = (&'static str, &'static str)> {
    COUNTRIES.iter().map(|c| (c.key, c.names))
}

/// Every name of one country, for a scan of running text.
pub(crate) fn names(country: &str) -> &'static str {
    let key = word(country).unwrap_or(country);
    COUNTRIES
        .iter()
        .find(|c| c.key == key)
        .map_or("", |c| c.names)
}

#[test]
fn every_spelling_of_a_place_gives_one_word() {
    let word = |name: &str| {
        let mut found = super::terms(name);
        assert_eq!(found, super::pairing::headline(name), "{name}");
        assert_eq!(found.len(), 1, "{name}");
        found.pop_first().unwrap()
    };
    for (key, names) in [
        ("greece", "Greece Grecia Grèce Griechenland"),
        ("china", "China Cina Chine"),
        ("japan", "Japan Giappone Japón Japon"),
        ("turkey", "Turkey Turchia Turquía Turquie Türkei"),
        ("syria", "Syria Siria Syrie Syrien"),
        ("lebanon", "Lebanon Libano Líbano Liban Libanon"),
        ("switzerland", "Switzerland Svizzera Suiza Suisse Schweiz"),
        ("poland", "Poland Polonia Pologne Polen"),
        ("hungary", "Hungary Ungheria Hungría Hongrie Ungarn"),
        ("brazil", "Brazil Brasile Brasil Brésil Brasilien"),
        ("sweden", "Sweden Svezia Suecia Suède Schweden"),
        ("korea", "Korea Corea Corée"),
        ("crete", "Crete Creta Crète Kreta"),
        ("moscow", "Moscow Mosca Moscú Moscou Moskau"),
    ] {
        for name in names.split(' ') {
            assert_eq!(word(name), key, "{name}");
        }
    }
    for name in ["Südkorea", "South Korea", "Corea del Sud", "Corée du Sud"] {
        assert_eq!(word(name), "southkorea");
    }
    for name in ["Regno Unito", "Royaume-Uni", "Großbritannien", "Britain"] {
        assert_eq!(word(name), "britain");
    }
    // One spelling cannot belong to two places.
    let mut seen = HashMap::new();
    for (list, key) in COUNTRIES
        .iter()
        .flat_map(|c| [(c.names, c.key), (c.adjectives, c.key)])
        .chain(OTHERS.iter().map(|&(key, list)| (list, key)))
    {
        for name in list.split('|').filter(|n| !n.is_empty()) {
            assert_eq!(super::normalized_title(name), name);
            assert_eq!(seen.insert(name, key), None, "{name}");
        }
    }
}
