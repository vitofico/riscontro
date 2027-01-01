//! Topics narrow the search. Only an explicit comparison supported by both
//! visible headlines can form a link. Direction follows reading order.
use super::{Connection, Event, Source, Terms, has, live, named_storm, nearby_reports, usable};

fn headline(e: &Event) -> Option<&Source> {
    let source = e.sources.iter().find(|s| usable(s))?;
    (!source.local_only()
        && !source.clipped_title
        && !source.update_only
        && !source.title.contains('?')
        && !crate::verification::is_correction(source)
        && !e.claims.iter().any(|c| c.kind == "correction"))
    .then_some(source)
}

type Product = [&'static str; 5];

fn product(s: &Source) -> Option<Product> {
    goods_name(&s.title)
}

// The comparison describes the two goods, so reversing those goods
// gives readers the same comparison even if the headlines differ.
pub(super) fn same_goods(a: &Event, b: &Event) -> bool {
    headline(a)
        .and_then(product)
        .is_some_and(|p| headline(b).and_then(product) == Some(p))
}

pub(super) fn names_goods(source: &Source) -> bool {
    product(source).is_some()
}

fn goods_name(text: &str) -> Option<Product> {
    // Preserve short goods such as oil, which the topic index can omit.
    let words: Terms = live::normalized_title(text)
        .split(|c: char| !c.is_alphabetic())
        .map(str::to_owned)
        .collect();
    let mut matches = [
        (["vehicles", "veicoli", "vehículos", "véhicules", "Fahrzeuge"], "car cars vehicle vehicles vehiculos vehicules fahrzeuge wagen auto autos automobili coches voitures"),
        (["copper", "rame", "cobre", "cuivre", "Kupfer"], "copper cobre rame cuivre kupfer"),
        (["oil", "petrolio", "petróleo", "pétrole", "Öl"], "oil petrolio petroleo petrole erdol"),
        (["steel", "acciaio", "acero", "acier", "Stahl"], "steel acciaio acero acier stahl"),
        (["aluminium", "alluminio", "aluminio", "aluminium", "Aluminium"], "aluminum aluminium alluminio aluminio"),
        (["gold", "oro", "oro", "or", "Gold"], "gold oro"),
        (["wood", "legname", "madera", "bois", "Holz"], "timber wood legname madera bois holz"),
    ]
    .into_iter()
    .filter(|(_, names)| has(&words, names));
    let (product, _) = matches.next()?;
    matches.next().is_none().then_some(product)
}

// An import tariff and an import ban are different instruments. Bind
// each one to its own goods in the original headline before comparing.
fn import_measure(s: &Source) -> Option<(bool, String)> {
    if s.lang != "en" {
        return None;
    }
    let raw: Vec<_> = s.title.split_whitespace().collect();
    let title = live::normalized_title(&s.title);
    let words: Vec<_> = title
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()))
        .collect();
    let excluded = "not no may might could would plans proposes lifts ends delays suspends scraps considers lifted ended delayed suspended repealed exempt exemption";
    if excluded.split_whitespace().any(|w| words.contains(&w)) {
        return None;
    }
    let mut measures = words
        .iter()
        .enumerate()
        .filter(|(_, w)| matches!(**w, "tariff" | "tariffs" | "ban"));
    let (i, instrument) = measures.next()?;
    if measures.next().is_some() || words.get(i + 1) != Some(&"on") {
        return None;
    }
    let rest = &words[i + 2..];
    let end = rest.iter().position(|w| *w == "imports")?;
    let noun = match &rest[..end] {
        [one] => one,
        [origin, one]
            if raw[i + 2].starts_with(char::is_uppercase)
                && origin.chars().all(char::is_alphabetic) =>
        {
            one
        }
        _ => return None,
    };
    if *noun != "gas" && goods_name(noun).is_none() {
        return None;
    }
    let object = raw.get(i + 2..i + 2 + end)?.join(" ");
    object
        .chars()
        .all(|c| c.is_alphabetic() || c == ' ')
        .then_some((*instrument != "ban", object))
}

pub(super) fn same_walkout(a: &Event, b: &Event) -> bool {
    fn action(s: &Source) -> Option<&'static str> {
        if s.lang != "es" || s.title.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }
        let title = live::normalized_title(&s.title);
        let words = title
            .split(|c: char| !c.is_alphabetic())
            .map(str::to_owned)
            .collect::<Terms>();
        if !(title.contains("vuelven a la huelga") || title.contains("van a la huelga otra vez"))
            || has(&words, "no niegan cancelan desconvocan aplazan sin")
            || !(words.contains("repartidores")
                || (words.contains("riders")
                    && live::normalized_title(&s.text)
                        .split(|c: char| !c.is_alphabetic())
                        .any(|w| w == "repartidores")))
        {
            return None;
        }
        let day = ["en ano nuevo", "en navidad", "en nochevieja"]
            .into_iter()
            .find(|occasion| title.contains(occasion))?;
        // A second location or organisation qualifier can indicate a local action,
        // even if neither source supplied structured places.
        let rest = title.replacen(day, "", 1);
        (!rest
            .split_whitespace()
            .any(|w| matches!(w, "en" | "desde" | "de" | "del")))
        .then_some(day)
    }
    let (Some(left), Some(right)) = (headline(a), headline(b)) else {
        return false;
    };
    a.places == b.places
        && a.country == b.country
        && left.country_hint == right.country_hint
        && nearby_reports(a, b)
        && action(left).is_some_and(|day| action(right) == Some(day))
}

pub(super) fn between(
    a: &Event,
    x: &Terms,
    b: &Event,
    y: &Terms,
    topic: &str,
    lang: &str,
) -> Option<Connection> {
    let (left, right) = (headline(a)?, headline(b)?);
    if left.id == right.id
        || a.id == b.id
        || a.timeline.contains(&b.id)
        || b.timeline.contains(&a.id)
        || matches!((&a.episode,&b.episode),(Some(p),Some(q)) if p.key == q.key)
        || [x, y]
            .into_iter()
            .any(|w| has(w, "negation question denies rejects proposal proposed"))
    {
        return None;
    }
    let both = |terms| has(x, terms) && has(y, terms);
    let either_order =
        |f: fn(&Terms) -> bool, g: fn(&Terms) -> bool| (f(x) && g(y)) || (f(y) && g(x));
    let index = match lang {
        "it" => 1,
        "es" => 2,
        "fr" => 3,
        "de" => 4,
        _ => 0,
    };
    let goods = || product(left).zip(product(right)).filter(|(a, b)| a != b);
    let link = |explanation| Connection {
        from_source: left.id.clone(),
        to_source: right.id.clone(),
        from: a.id.clone(),
        to: b.id.clone(),
        topic: topic.into(),
        explanation,
    };
    let money = |w: &Terms| {
        has(w, "remittances gelduberweisungen")
            || (w.contains("transfers") && has(w, "money cash bank"))
    };
    let sale = |w: &Terms| has(w, "sales sale") && w.contains("vehicle");
    let lines = match topic {
        // The topic index can omit short words like "ban". Read the
        // actual instrument and goods from each headline below.
        "Trade" if both("imports") && x.contains("tariffs") != y.contains("tariffs") => {
            let (ta, a) = import_measure(left)?;
            let (tb, b) = import_measure(right)?;
            if ta == tb || a.eq_ignore_ascii_case(&b) {
                return None;
            }
            let (duty, ban) = if ta { (a, b) } else { (b, a) };
            return Some(link(match lang {
                "it" => "Due regole per le importazioni. Un dazio aggiunge un costo, un divieto impedisce l’ingresso della merce.".into(),
                "es" => "Dos reglas de importación. El arancel añade un coste y la prohibición impide la entrada del producto.".into(),
                "fr" => "Deux règles pour les importations. Un droit de douane ajoute un coût, une interdiction empêche l’entrée du produit.".into(),
                "de" => "Zwei Einfuhrregeln. Ein Zoll erhöht die Kosten, ein Verbot schließt die Einfuhr aus.".into(),
                _ => format!("One report covers a tariff on {duty} imports, the other a ban on {ban} imports."),
            }));
        }
        "Trade" if both("tariffs") => {
            let (left, right) = goods()?;
            let (a, b) = (left[index], right[index]);
            return Some(link(match lang {
                "it" => format!("Due prodotti interessati dai dazi, {a} e {b}."),
                "es" => format!("Los aranceles afectan a dos productos, {a} y {b}."),
                "fr" => format!("Les droits de douane concernent deux produits, {a} et {b}."),
                "de" => {
                    format!("Beide Berichte behandeln Zölle, einmal auf {a} und einmal auf {b}.")
                }
                _ => format!("Both reports cover tariffs, one on {a} and the other on {b}."),
            }));
        }
        "Trade"
            if both("prohibition")
                && goods().is_some()
                && either_order(|w| has(w, "import imports"), |w| has(w, "export exports")) =>
        {
            [
                "One measure restricts imports, the other exports.",
                "Una misura limita le importazioni, l’altra le esportazioni.",
                "Una medida limita las importaciones y la otra las exportaciones.",
                "Une mesure limite les importations, l’autre les exportations.",
                "Eine Maßnahme beschränkt Einfuhren, die andere Ausfuhren.",
            ]
        }
        "Trade"
            if goods().is_some()
                && either_order(
                    |w| w.contains("tariffs"),
                    |w| w.contains("prohibition") && has(w, "sales sale"),
                ) =>
        {
            [
                "One measure sets a tariff, the other restricts sales.",
                "Una misura introduce un dazio, l’altra limita le vendite.",
                "Una medida impone un arancel y la otra limita las ventas.",
                "Une mesure impose un droit de douane, l’autre limite les ventes.",
                "Eine Maßnahme betrifft Zölle, die andere Verkaufsbeschränkungen.",
            ]
        }
        "Economic restrictions" if both("prohibition") && either_order(money, sale) => [
            "One restriction applies to money transfers, the other to sales of goods.",
            "Un divieto riguarda i trasferimenti di denaro, l’altro la vendita di beni.",
            "Una restricción afecta a las transferencias de dinero y la otra a la venta de bienes.",
            "Une interdiction vise les transferts d’argent, l’autre la vente de biens.",
            "Ein Verbot betrifft Geldtransfers, das andere den Verkauf von Waren.",
        ],
        "Economic restrictions"
            if both("prohibition") && either_order(money, |w| has(w, "exports export")) =>
        {
            [
                "The measures restrict money transfers and exports of goods.",
                "Le misure limitano i trasferimenti di denaro e le esportazioni di beni.",
                "Las medidas limitan las transferencias de dinero y la exportación de bienes.",
                "Les mesures limitent les transferts d’argent et les exportations de biens.",
                "Die Maßnahmen beschränken Geldtransfers und Warenexporte.",
            ]
        }
        "Extreme weather"
            if both("roads road")
                && both("closes closed closures")
                && named_storm(a)
                    .zip(named_storm(b))
                    .is_some_and(|(a, b)| a != b)
                && x.intersection(y).any(|w| live::places::word(w).is_some()) =>
        {
            [
                "Both reports describe road closures during different storms.",
                "Entrambe le notizie descrivono strade chiuse durante tempeste diverse.",
                "Ambas noticias describen cortes de carreteras durante tormentas distintas.",
                "Les deux articles décrivent des fermetures de routes lors de tempêtes différentes.",
                "Beide Berichte beschreiben Straßensperrungen bei verschiedenen Stürmen.",
            ]
        }
        _ => return None,
    };
    Some(link(lines[index].to_owned()))
}
