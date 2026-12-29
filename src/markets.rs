//! Financial desks use stable English keys and the existing translated tags.
//! Article prompts and feed classification share the same subject detection.
use crate::live::normalized_title;

type Labels = [&'static str; 5];
pub const MARKETS: Labels = ["Mercati", "Mercados", "Markets", "Marchés", "Märkte"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sector {
    Securities,
    Companies,
    Macro,
    Commodities,
    Currency,
    Household,
}

impl Sector {
    pub fn labels(self) -> Labels {
        match self {
            Self::Securities => [
                "Borse e obbligazioni",
                "Bolsa y bonos",
                "Stocks and bonds",
                "Bourse et obligations",
                "Aktien und Anleihen",
            ],
            Self::Companies => [
                "Aziende",
                "Empresas",
                "Companies",
                "Entreprises",
                "Unternehmen",
            ],
            Self::Macro => [
                "Macroeconomia",
                "Macroeconomía",
                "Macroeconomics",
                "Macroéconomie",
                "Makroökonomie",
            ],
            Self::Commodities => [
                "Materie prime",
                "Materias primas",
                "Commodities",
                "Matières premières",
                "Rohstoffe",
            ],
            Self::Currency => [
                "Valute e cripto",
                "Divisas y cripto",
                "Currencies and crypto",
                "Devises et crypto",
                "Devisen und Krypto",
            ],
            Self::Household => [
                "Finanza personale",
                "Finanzas personales",
                "Personal finance",
                "Finances personnelles",
                "Private Finanzen",
            ],
        }
    }

    fn questions(self) -> &'static str {
        match self {
            Self::Securities => {
                "Which index, bond or stock moved, on which exchange and over which trading session? For daily changes name the previous close when given. Match maturity, venue and comparison baseline. Distinguish an intraday quote from a close, prices from yields and an index from its constituents."
            }
            Self::Companies => {
                "Which reporting period, revenue, profit or earnings per share mattered? Keep nominal and inflation-adjusted values separate. Separate results from analyst expectations and guidance. For deals or listings distinguish proposals, terms, approvals and completion."
            }
            Self::Macro => {
                "Who issued the release or took the decision? Compare the relevant prior reading or policy setting. Flag a changed index base year before comparing levels. Preserve seasonal adjustment and geographic scope. Distinguish monthly from annual, headline from core, provisional from revised data and rate changes from levels."
            }
            Self::Commodities => {
                "Which benchmark, unit, market and contract month? Separate spot and futures prices. Explain the documented supply, inventories or demand behind the change."
            }
            Self::Currency => {
                "Which asset or currency pair and quote direction? Identify the comparison period and distinguish an observed move from a forecast. Treat crypto trading as distinct from exchange opening hours."
            }
            Self::Household => {
                "Which jurisdiction, affected households, qualifying conditions, thresholds, fees and effective dates? Distinguish proposals from enacted rules. State missing payment assumptions including term, principal and interest rate. Do not infer individual eligibility."
            }
        }
    }
}

// Input is one lower-case, accent-folded original headline.
pub fn classify(title: &str, url: &str) -> Option<Sector> {
    use Sector::*;
    let words: std::collections::BTreeSet<_> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let has = |keys: &str| keys.split_whitespace().any(|w| words.contains(w));
    let phrase = |s: &str| {
        title.match_indices(s).any(|(i, _)| {
            !title[..i].ends_with(char::is_alphanumeric)
                && !title[i + s.len()..].starts_with(char::is_alphanumeric)
        })
    };
    let any = |keys: &[&str]| keys.iter().any(|k| phrase(k));
    let price = has(
        "sale salgono scende scendono balza crolla quota guadagna perde rialzo ribasso record rally calo guadagni perdite prezzo prezzi price prices rises falls gains drops scivola arretra rafforza indebolisce baisse hausse cours prix sube cae precio precios steigt fallt kurse preis",
    );
    if has(
        "mutuo mutui mortgage mortgages hipoteca hipotecas hypothek bauzinsen irpef tassazione isee f24 bonifico bonifici previdenza pensioni pensione pensiones pensions rentenversicherung",
    ) || any(&[
        "personal finance",
        "finanza personale",
        "fondo pensione",
        "fondi pensione",
        "conto corrente",
        "conto deposito",
        "conti deposito",
        "depositi vincolati",
        "savings account",
        "credit immobilier",
        "plan de pensiones",
        "tassi sui depositi",
        "interessi sui prestiti",
        "dichiarazione dei redditi",
        "detrazioni fiscali",
        "accertamento fiscale",
        "decreto bollette",
        "income tax",
        "credito al consumo",
        "carte di credito",
        "fringe benefit",
        "cassa integrazione",
        "conguagli contributivi",
        "acconto iva",
        "retirement savings",
        "carte di debito",
    ]) {
        return Some(Household);
    }
    if has(
        "ipo dividendo dividendi dividende dividends dividend earnings trimestrale acquisizione acquisizioni acquisition acquisitions takeover fusioni merger mergers buyback ricavi benefices adquisicion ubernahme quartalszahlen",
    ) || (has("opa") && has("offerta azioni lancia titolo adesioni acquisizione"))
        || any(&[
            "offerta pubblica di acquisto",
            "offerta pubblica iniziale",
            "stock listing",
            "utile netto",
            "net profit",
            "utili trimestrali",
            "risultati trimestrali",
            "financiamiento empresarial",
            "utile operativo",
            "utile per azione",
            "fatturato trimestrale",
            "fusione tra",
            "lucro neto",
            "beneficio neto",
            "capital increase",
            "aumento di capitale",
            "private placement",
            "m&a",
        ])
        || (has("eps fatturato utili revenue fusion fusione")
            && has(
                "attese azioni bilancio aspettative trimestri dividendo trimestrali trimestre azione aziendale quarterly reported company shares",
            ))
    {
        return Some(Companies);
    }
    // Gas and metals also name accidents and medals. A word for movement is not
    // enough for them, the headline must mention a price.
    let priced = has(
        "prezzo prezzi price prices precio precios prix preis quota quotazione rialzo ribasso rally futures oncia ounce barile",
    ) || title.contains(['%', '€', '$', '£'])
        || (has("euro euros dollari dollars dolares") && title.contains(|c: char| c.is_numeric()));
    if has("wti greggio commodities rohstoffe opec")
        || (has("brent") && (price || has("barile barili crude futures")))
        || (has("euronext") && has("grano mais"))
        || any(&[
            "materie prime",
            "materias primas",
            "matieres premieres",
            "natural gas",
            "gas naturale",
            "gas europeo",
            "crude oil",
            "petrole brut",
            "oil futures",
            "prezzi dei carburanti",
        ])
        || (price
            && (has("petrolio petroleo petrol petrole oil grano wheat gasolina")
                || (priced
                    && has("oro gold argento rame copper silver gas")
                    && !has(
                        "esplosione explosion fuga palazzina nuoto atletica medagliere furto album",
                    ))))
            && !has(
                "medaglia medaglie medal medalla gare olympic olimpico olimpiadi atleta podio sport coppa",
            )
    {
        return Some(Commodities);
    }
    if has(
        "bitcoin bitcoins ethereum criptovalute criptovaluta criptomonedas kryptowahrungen cryptocurrency cryptocurrencies crypto cripto forex devisen divisas wechselkurs valute stablecoin stablecoins",
    ) || any(&[
        "eur/usd",
        "usd/jpy",
        "euro dollaro",
        "cambio euro",
        "mercato valutario",
        "foreign exchange",
        "exchange rate",
        "tasso di cambio",
        "taux de change",
    ]) || (price && has("dollaro sterlina dollar pound yen renminbi yuan"))
    {
        return Some(Currency);
    }
    if has(
        "nasdaq dax nikkei ftse mib ibex dowjones btp bunds obbligazioni obbligazionario azionario azionari azionarie aktien aktie bourse borsen equities stocks etf etfs bonos anleihen",
    ) || any(&[
        "s&p 500",
        "s&p500",
        "dow jones",
        "cac 40",
        "hang seng",
        "piazza affari",
        "wall street",
        "stock market",
        "stock exchange",
        "treasury yields",
        "bond yields",
        "titoli di stato",
        "titolo di stato",
        "spread btp",
        "rendimenti usa",
        "bolsa de madrid",
        "bolsa de tokio",
        "borsa di londra",
        "borse usa",
        "bolsa de valores",
        "borse europee",
        "borse asiatiche",
        "borse cinesi",
        "borsa di tokyo",
        "borsa di milano",
        "financial markets",
        "mercati finanziari",
    ]) || (has("borsa borse bolsa bolsas mercati shares bonds rendimenti")
        && (has(
            "rialzo ribasso calo rally crolla listino seduta contrastate quotazione indici trading yields",
        ) || (price && has("milano tokyo parigi londra new york francoforte azioni"))))
        || (has("azioni titolo titoli azione")
            && has(
                "rialzo ribasso rally quotazione quotate investors trading azionario azionari listino",
            ))
    {
        return Some(Securities);
    }
    if has(
        "inflazione inflation inflacion inflationsrate deflazione deflation fomc ecb bce ezb pil pib gdp bip disoccupazione desempleo unemployment inflationary inflationsdaten",
    ) || any(&[
        "federal reserve",
        "tassi di interesse",
        "interest rates",
        "central bank",
        "banca centrale",
        "banco central",
        "monetary policy",
        "politica monetaria",
        "politique monetaire",
        "taux directeurs",
        "geldpolitik",
        "consumer prices",
        "prezzi al consumo",
        "prezzi alla produzione",
        "prezzi delle abitazioni",
        "commercio estero",
        "commercio con l'estero",
        "commercio con l’estero",
        "balance of payments",
        "interest rate statistics",
        "monetary developments",
        "commercio extra-ue",
        "pce core",
        "produzione industriale",
        "produzione nelle costruzioni",
        "fatturato dell’industria",
        "mercato del lavoro",
        "gross domestic product",
        "market payrolls",
        "leitzins",
        "tipos de interes",
    ]) || (has("tassi") && has("interesse mutui banca banche taglio rialzo tasso depositi"))
        || (has("fed")
            && (price
                || has(
                    "riunioni previsioni tassi riunione taglio rialzi rates meeting cuts chair",
                )))
    {
        return Some(Macro);
    }
    if url.starts_with("https://www.finanzaonline.com/notizie/")
        && has("compra acquisisce rating finanziamento")
    {
        return Some(Companies);
    }
    // Only vetted section paths supply a fallback. A general newspaper
    // or an unrelated story about a company does not establish a sector.
    if let Some(path) = url.strip_prefix("https://it.investing.com/news/") {
        return match path.split('/').next()? {
            "forex-news" | "cryptocurrency-news" => Some(Currency),
            "commodities-news" => Some(Commodities),
            "economic-indicators" => Some(Macro),
            "earnings" | "company-news" => Some(Companies),
            _ => None,
        };
    }
    None
}

pub fn reading_guide(title: &str, url: &str) -> Option<&'static str> {
    classify(&normalized_title(title), url).map(Sector::questions)
}

// The same subject must be present in both reports and in the reference.
// For example, a minister mentioned in a gas headline is not an asset.
pub fn instrument(title: &str) -> Option<&'static str> {
    matched_concept(title).map(|(name, _)| name)
}

pub fn matched_concept(title: &str) -> Option<(&'static str, &'static str)> {
    let folded = normalized_title(title);
    let words = format!(
        " {} ",
        folded
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    );
    [
        ("FTSE MIB","ftse mib"),
        ("S&P 500","s p 500|s p500"),
        ("Nikkei 225","nikkei 225|nikkei"),
        ("Dow Jones Industrial Average","dow jones industrial average"),
        ("Initial public offering","ipo|initial public offering|offerta pubblica iniziale"),
        ("Earnings per share","earnings per share|utile per azione|utili per azione"),
        ("Exchange-traded fund","etf|etfs|exchange traded fund"),
        ("Brent Crude","petrolio brent|brent crude|greggio brent"),
        ("Natural gas","gas europeo|gas naturale|natural gas|gas natural|gaz naturel|erdgas"),
        ("Petroleum","petrolio|petroleo|petrole|petroleum|greggio|crude oil"),
        ("Bitcoin","bitcoin"),
        ("Ethereum","ethereum"),
        ("Mortgage","mutuo|mutui|mortgage|mortgages|hipoteca|hipotecas"),
        ("Pension fund","fondo pensione|fondi pensione|pension fund|fondo de pensiones"),
        ("Consumer price index","consumer price index|indice dei prezzi al consumo|indice de precios al consumidor"),
        ("Gross domestic product","prodotto interno lordo|gross domestic product|producto interior bruto|bruttoinlandsprodukt"),
        ("Monetary policy","politica monetaria|monetary policy|politique monetaire|geldpolitik"),
    ].into_iter().find(|(_,aliases)|aliases.split('|').any(|a|words.contains(&format!(" {a} "))))
}

// Keep the broad parent tag for older editions and narrower filters for
// explicit instruments. Never infer secondary impact from another source.
pub const SUBSECTORS: [Labels; 4] = [
    [
        "Reddito fisso",
        "Renta fija",
        "Fixed income",
        "Obligations",
        "Anleihen",
    ],
    ["Azioni", "Acciones", "Equities", "Actions", "Aktien"],
    [
        "Attività digitali",
        "Activos digitales",
        "Digital assets",
        "Actifs numériques",
        "Digitale Vermögenswerte",
    ],
    [
        "Cambi",
        "Divisas",
        "Foreign exchange",
        "Marché des changes",
        "Devisen",
    ],
];

pub fn subsectors(title: &str) -> Vec<Labels> {
    let words: std::collections::BTreeSet<_> =
        title.split(|c: char| !c.is_alphanumeric()).collect();
    let mut result = vec![];
    for (i, names) in [
        "bond bonds obbligazioni btp bund bonos obligations anleihen treasuries gilt gilts",
        "stocks shares azioni acciones aktien equities",
        "bitcoin bitcoins ethereum criptovalute criptovaluta criptomonedas kryptowahrungen cryptocurrency cryptocurrencies crypto cripto stablecoin stablecoins",
        "forex devisen divisas wechselkurs valute"
    ].iter().enumerate(){
        if names.split_whitespace().any(|name|words.contains(name)) || (i==3 && title.split_whitespace().any(|pair|pair.split_once('/').is_some_and(|(a,b)|{
            let codes=["usd","eur","gbp","cad","jpy","chf","aud","nzd","cny"];
            codes.contains(&a)&&codes.contains(&b)
        }))){
            result.push(SUBSECTORS[i]);
        }
    }
    result
}

fn dimensions(title: &str) -> [Vec<String>; 9] {
    let title = normalized_title(title);
    let mut keys: [Vec<String>; 9] = Default::default();
    let tokens: Vec<_> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let words = format!(" {} ", tokens.join(" "));
    for (i,groups) in [
        &["flash|preliminary|provvisori|provvisorio|preliminar|preliminaire|vorlaufig", "final|finale|definitivo|definitivi|endgultig"][..],
        &["unadjusted|non destagionalizzati|not seasonally adjusted|sin ajuste estacional|unbereinigt","seasonally adjusted|destagionalizzati|saisonbereinigt|desestacionalizado"],
        &["eu|ue|european union|unione europea|union europea", "euro area|eurozone|eurozona|zona euro|zone euro|euroraum|area euro"],
        &["nyse","nasdaq","lse","xetra","euronext","tsx","bme","asx"],
        &["nominal|nominali|nominale|current prices|prezzi correnti", "real terms|inflation adjusted|constant prices|prezzi costanti|termini reali"]
    ].iter().enumerate(){
        for group in *groups {
            if group.split('|').any(|alias|words.contains(&format!(" {alias} "))) {
                keys[i].push(group.to_string());
                if i==1 && group.starts_with("unadjusted"){break}
            }
        }
    }
    for pair in tokens.windows(2) {
        if matches!(
            pair[1],
            "year" | "years" | "yr" | "anni" | "anos" | "ans" | "jahre"
        ) {
            let n = match pair[0] {
                "two" | "due" | "dos" | "deux" | "zwei" => "2",
                "ten" | "dieci" | "diez" | "dix" | "zehn" => "10",
                n => n,
            };
            if n.parse::<u8>().is_ok() {
                keys[5].push(n.to_string())
            }
        }
    }
    for pair in title
        .replace(" /", "/")
        .replace("/ ", "/")
        .split(|c: char| !c.is_ascii_alphabetic() && c != '/')
    {
        if let Some((a, b)) = pair.split_once('/')
            && a.len() == 3
            && b.len() == 3
        {
            keys[6].push(pair.into())
        }
    }
    if tokens.iter().any(|w| {
        matches!(
            *w,
            "futures" | "future" | "delivery" | "consegna" | "entrega" | "livraison" | "lieferung"
        )
    }) {
        let months = [
            "january gennaio enero janvier januar",
            "february febbraio febrero fevrier februar",
            "march marzo mars marz",
            "april aprile abril avril",
            "may maggio mayo mai",
            "june giugno junio juin juni",
            "july luglio julio juillet juli",
            "august agosto aout",
            "september settembre septiembre septembre",
            "october ottobre octubre octobre oktober",
            "november novembre noviembre",
            "december dicembre diciembre decembre dezember",
        ];
        // Preserve the order of a spread and the rollover direction.
        for (i, word) in tokens.iter().enumerate() {
            if let Some(month) = months
                .iter()
                .position(|m| m.split_whitespace().any(|w| w == *word))
            {
                if *word == "may"
                    && !tokens
                        .get(i + 1)
                        .is_some_and(|s| s.len() == 4 && s.parse::<u16>().is_ok())
                    && !i
                        .checked_sub(1)
                        .is_some_and(|n| matches!(tokens[n], "for" | "delivery" | "to" | "from"))
                    && tokens.get(i + 1) != Some(&"futures")
                {
                    continue;
                }
                keys[7].push(format!("month-{month}"));
            }
        }
        if tokens.iter().any(|w| {
            matches!(
                *w,
                "rollover" | "rolls" | "rolling" | "rolled" | "roll" | "rinnovo" | "renovacion"
            )
        }) {
            keys[7].push("rollover".into());
        }
        for word in &tokens {
            if word.len() == 4
                && word
                    .parse::<u16>()
                    .is_ok_and(|n| (2000..=2100).contains(&n))
            {
                keys[7].push((*word).into());
            }
        }
    }
    for units in [
        "barrel barrels barile barili barril barriles baril bbl",
        "ounce ounces oncia once onza unze",
        "tonne tonnes tonnellata tonelada tonne",
        "mwh",
        "mmbtu",
    ] {
        if units.split_whitespace().any(|w| tokens.contains(&w)) {
            keys[8].push(units.to_owned());
        }
    }
    keys
}
pub fn comparable(a: &str, b: &str) -> bool {
    dimensions(a)
        .iter()
        .zip(dimensions(b))
        .all(|(a, b)| a.is_empty() || b.is_empty() || *a == b)
}

pub fn guidance(s: &str) -> bool {
    let words = format!(
        " {} ",
        normalized_title(s).replace(|c: char| !c.is_alphanumeric(), " ")
    );
    [
        "guidance",
        "projected",
        "forecast",
        "forecasts",
        "expects",
        "expected",
        "prevede",
        "attesi",
        "previsti",
        "previsioni",
        "preve",
        "previstos",
        "prevoit",
        "attendus",
        "prognose",
        "erwartet",
    ]
    .iter()
    .any(|w| words.contains(&format!(" {w} ")))
}

pub fn compatible_subject(seed: &str, candidate: &str) -> bool {
    if !comparable(seed, candidate) {
        return false;
    }
    // A weekly series can be republished days later. The article date
    // alone does not distinguish two different observation weeks.
    fn week_end(title: &str) -> Option<(u8, usize, Option<u16>)> {
        let title = normalized_title(title);
        if !title.contains("settiman") {
            return None;
        }
        let tokens: Vec<_> = title
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        tokens.windows(2).find_map(|pair| {
            let day = pair[0].parse::<u8>().ok()?;
            let month = MONTHS.iter().position(|m| *m == pair[1])?;
            if !(1..=31).contains(&day) {
                return None;
            }
            // Weekly reporting period only, never relabel a trade timestamp.
            let year = tokens
                .iter()
                .filter_map(|s| s.parse::<u16>().ok())
                .find(|y| (2000..=2100).contains(y));
            let closed = matches!(
                (year, day, month),
                (Some(2026), 2, 3)
                    | (Some(2026), 18, 5)
                    | (Some(2026), 2, 6)
                    | (Some(2026), 24, 11)
                    | (Some(2027), 25, 2)
                    | (Some(2027), 17, 5)
                    | (Some(2027), 23, 11)
                    | (Some(2028), 13, 3)
                    | (Some(2029), 29, 2)
            );
            let reviewed = tokens.contains(&"nyse")
                || (tokens.contains(&"nasdaq") && matches!(year, Some(2026 | 2027)));
            let friday = if reviewed && closed { day + 1 } else { day };
            Some((friday, month, year))
        })
    }
    if let Some(a) = week_end(seed)
        && week_end(candidate).is_some_and(|b| {
            a.0 != b.0 || a.1 != b.1 || matches!((a.2,b.2),(Some(x),Some(y)) if x!=y)
        })
    {
        return false;
    }
    let Some(subject) = instrument(seed) else {
        return true;
    };
    // An issuer may announce both a dividend and an IPO. Reserve the exact
    // asset constraint for price-sensitive subjects.
    if matches!(
        subject,
        "Natural gas"
            | "Petroleum"
            | "Brent Crude"
            | "Bitcoin"
            | "Ethereum"
            | "Nikkei 225"
            | "FTSE MIB"
            | "S&P 500"
    ) {
        return instrument(candidate) == Some(subject);
    }
    true
}

// Short-lived market moves must not pick up a similar session last week.
pub fn session_sensitive(title: &str) -> bool {
    matches!(
        classify(&normalized_title(title), ""),
        Some(Sector::Securities | Sector::Currency | Sector::Commodities)
    )
}

const MONTHS: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];

// Italian statistical releases often use the formal series name, while
// newspapers use a shorthand. Require an explicit institution, series and
// reporting period before matching without ordinary headline overlap.
pub fn series(title: &str) -> Option<&'static str> {
    let t = normalized_title(title);
    let series = [
        ("istat-consumer-prices", "prezzi al consumo"),
        ("istat-non-eu-trade", "commercio estero extra ue"),
        ("istat-house-prices", "prezzi delle abitazioni"),
        ("istat-producer-prices", "prezzi alla produzione"),
        ("istat-industrial-production", "produzione industriale"),
    ];
    let mut matched = series.iter().filter(|(_, p)| t.contains(p));
    let name = matched.next()?.0;
    matched.next().is_none().then_some(name)
}
#[test]
fn separate_monthly_series() {
    assert_eq!(
        series("Prezzi al consumo agosto"),
        series("Prezzi al consumo settembre")
    );
    assert_ne!(
        series("Prezzi al consumo agosto"),
        series("Prezzi alla produzione agosto")
    );
    assert!(series("Prezzi al consumo e prezzi alla produzione").is_none());
}

pub fn same_statistic(headline: &str, release: &str) -> bool {
    fn words(s: &str) -> Vec<String> {
        normalized_title(s)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    }
    if !comparable(headline, release) {
        return false;
    }
    let a = words(headline);
    let b = words(release);
    if !a.iter().any(|w| w == "istat") {
        return false;
    }
    let periods = |v: &[String]| {
        v.iter()
            .filter(|w| MONTHS.contains(&w.as_str()))
            .cloned()
            .collect::<Vec<_>>()
    };
    let months = periods(&a);
    if months.len() != 1
        || months != periods(&b)
        || a.iter().any(|w| {
            w.len() == 4 && w.starts_with("20") && w.parse::<u16>().is_ok() && !b.contains(w)
        })
    {
        return false;
    }
    let (a, b) = (a.join(" "), b.join(" "));
    [
        (
            "prezzi al consumo",
            &["inflazione", "prezzi al consumo"][..],
        ),
        (
            "commercio estero extra ue",
            &["commercio extra ue", "commercio estero extra ue"],
        ),
        (
            "prezzi delle abitazioni",
            &["prezzi delle abitazioni", "prezzi delle case"],
        ),
        ("prezzi alla produzione", &["prezzi alla produzione"]),
        ("produzione industriale", &["produzione industriale"]),
    ]
    .iter()
    .any(|(series, aliases)| b.starts_with(series) && aliases.iter().any(|k| a.contains(k)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        live,
        types::{Event, Source},
    };

    #[test]
    fn headlines_route_across_all_reading_languages() {
        for (name, sector) in [
            (
                "Wall Street chiude in rialzo, Nasdaq sui massimi",
                Sector::Securities,
            ),
            ("Nikkei 225 opens higher", Sector::Securities),
            ("Le CAC 40 termine en baisse", Sector::Securities),
            ("DAX verliert deutlich", Sector::Securities),
            ("El IBEX 35 cierra al alza", Sector::Securities),
            ("Acquisizione conclusa dopo l'IPO", Sector::Companies),
            ("Istat, prezzi al consumo a dicembre", Sector::Macro),
            ("Le prix du pétrole monte", Sector::Commodities),
            ("Bitcoin e USD/JPY in calo", Sector::Currency),
            ("Hipotecas a tipo fijo", Sector::Household),
        ] {
            assert_eq!(
                classify(&normalized_title(name), ""),
                Some(sector),
                "{name}"
            );
            let mut card = Event {
                sources: vec![Source {
                    title: name.into(),
                    ..Default::default()
                }],
                ..Default::default()
            };
            for (i, lang) in crate::LANGUAGES.iter().enumerate() {
                live::reclassify(&mut card, lang);
                assert_eq!(card.topic_key, "Markets");
                assert_eq!(card.topic, MARKETS[i]);
                assert_eq!(card.tags[1], sector.labels()[i]);
                assert_eq!(card.tag_keys[1], sector.labels()[2]);
                assert_eq!(card.tag_keys.iter().filter(|k| *k == "Economy").count(), 1);
            }
        }
    }

    #[test]
    fn accidents_and_medals_are_not_commodities() {
        for title in [
            "Esplosione di gas, crolla palazzina a Napoli",
            "Nuoto, oro e record italiano per Ceccon",
            "Gold record for Taylor Swift",
            "Fuga di gas, scende in strada tutto il palazzo",
            "Furto di rame, scende a 20.000 euro il danno",
        ] {
            assert_eq!(classify(&normalized_title(title), ""), None, "{title}");
        }
        for title in [
            "Oro, nuovo record a 4.200 dollari l'oncia",
            "Prezzo del gas in calo",
            "Gold rises 2% to a record",
            "Petrolio, il prezzo sale dopo l'esplosione",
        ] {
            assert_eq!(
                classify(&normalized_title(title), ""),
                Some(Sector::Commodities),
                "{title}"
            );
        }
    }

    #[test]
    fn instrument_matters_more_than_commentators() {
        let gas = "Il gas europeo in calo dopo le dichiarazioni dei ministri";
        assert!(compatible_subject(gas, "Prezzi del gas naturale in calo"));
        assert!(!compatible_subject(
            gas,
            "Dichiarazioni dei ministri sul petrolio in calo"
        ));
        assert_eq!(
            instrument("Nikkei in calo dopo il dato sull’inflazione"),
            Some("Nikkei 225")
        );
        assert_eq!(instrument("FTSE MIB e titoli bancari"), Some("FTSE MIB"));
        assert_eq!(instrument("Crolla il prezzo del gasolio"), None);
    }

    #[test]
    fn market_dates_and_official_releases_are_not_interchangeable() {
        assert!(!compatible_subject(
            "Mutui USA, settimana al 18 dicembre",
            "Domande mutui USA nella settimana dell’11 dicembre"
        ));
        assert!(compatible_subject(
            "Mutui USA, settimana al 18 dicembre",
            "Richieste di mutui USA in calo"
        ));
        assert!(session_sensitive("Il Nikkei chiude in calo"));
        assert!(!session_sensitive("Previsioni sul PIL in Italia"));
        let release = "Commercio estero extra UE – Novembre 2026";
        let title = "Italia, avanzo commercio extra-Ue novembre cala secondo Istat";
        assert!(same_statistic(title, release));
        assert!(!same_statistic(
            title,
            "Commercio estero extra UE – Ottobre 2026"
        ));
        assert!(!same_statistic(title, "Prezzi al consumo – Novembre 2026"));
        assert!(!same_statistic(
            "Francia, commercio extra-UE a novembre",
            release
        ));
        assert!(!same_statistic(
            "Istat inflazione novembre 2025",
            "Prezzi al consumo – Novembre 2026"
        ));
    }

    #[test]
    fn shortened_trading_weeks_need_an_explicit_exchange_and_year() {
        assert!(compatible_subject(
            "Nasdaq settimana al 2 luglio 2026",
            "Nasdaq settimana al 3 luglio 2026"
        ));
        assert!(!compatible_subject(
            "Nasdaq settimana al 26 novembre 2026",
            "Nasdaq settimana al 27 novembre 2026"
        ));
        assert!(!compatible_subject(
            "Nasdaq settimana al 13 aprile 2028",
            "Nasdaq settimana al 14 aprile 2028"
        ));
        assert!(compatible_subject(
            "NYSE settimana al 2 aprile 2026",
            "NYSE settimana al 3 aprile 2026"
        ));
        assert!(!compatible_subject(
            "NYSE settimana al 2 aprile 2026",
            "NYSE settimana al 10 aprile 2026"
        ));
        assert!(!compatible_subject(
            "NYSE settimana al 2 aprile 2025",
            "NYSE settimana al 3 aprile 2025"
        ));
        assert!(!compatible_subject(
            "Mutui settimana al 2 aprile 2026",
            "Mutui settimana al 3 aprile 2026"
        ));
    }
    #[test]
    fn explicit_market_dimensions_must_agree() {
        for (a, b) in [
            ("US two-year yield", "US 10 year yield"),
            ("NYSE:ABC", "Nasdaq:ABC"),
            ("EUR/USD", "USD/EUR"),
            ("flash CPI", "final CPI"),
            ("seasonally adjusted", "not seasonally adjusted"),
            ("Euro area GDP", "EU GDP"),
            ("nominal sales", "inflation-adjusted sales"),
        ] {
            assert!(!compatible_subject(a, b), "{a} {b}");
        }
        assert!(comparable("two year yield", "2-year yield"));
        assert!(!same_statistic(
            "Istat inflazione finale ottobre",
            "Prezzi al consumo provvisori ottobre"
        ));
        assert!(guidance("Company forecasts earnings of 7"));
        assert!(!guidance("Company reported earnings of 7"));
    }

    #[test]
    fn ambiguous_words_are_not_finance() {
        for name in [
            "Borsa di studio per 730 studenti",
            "Oro olimpico con record del mondo",
            "Azioni militari in aumento",
            "La borsa di pelle costa 35 euro",
            "I tassi tornano nel bosco",
            "Opa spielt im Garten",
            "Families fed during storm",
            "Azione sul palco, sale il sipario",
            "Franco sale in cattedra",
            "Il mercato delle pulci apre lunedì",
            "Titolo mondiale per l’Italia",
        ] {
            assert_eq!(reading_guide(name, ""), None, "{name}");
        }
    }
}

#[test]
fn secondary_assets_contracts_and_units() {
    assert_eq!(
        subsectors("bitcoin e usd/jpy in calo"),
        vec![SUBSECTORS[2], SUBSECTORS[3]]
    );
    assert_eq!(
        subsectors("btp bonds and shares"),
        vec![SUBSECTORS[0], SUBSECTORS[1]]
    );
    assert!(!comparable(
        "Brent futures March 2027",
        "Brent futures April 2027"
    ));
    assert!(comparable(
        "Brent futures March 2027",
        "Brent futures marzo 2027"
    ));
    assert!(!comparable("Gold per ounce", "Gold per tonne"));
    assert!(!comparable(
        "Brent futures roll from March to April 2027",
        "Brent futures roll from April to March 2027"
    ));
    assert!(!comparable(
        "Brent futures rollover April 2027",
        "Brent futures April 2027"
    ));
    assert!(comparable(
        "Brent futures may rise in April 2027",
        "Brent futures April 2027"
    ));
    assert!(compatible_subject(
        "NYSE settimana al 25 marzo 2027",
        "NYSE settimana al 26 marzo 2027"
    ));
    assert!(!compatible_subject(
        "NYSE settimana al 25 marzo 2027",
        "NYSE settimana al 26 marzo 2028"
    ));
}
