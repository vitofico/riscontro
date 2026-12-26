//! A follow-up often names the original event only in passing. Search for
//! the event itself and reject a mere place, a namesake or another year.
use super::{reference::folded, *};

// Canonical query terms follow LANGUAGES order. Aliases are matched as words.
const TYPES: &[([&str; 5], &str)] = &[
    (
        ["incendio", "incendio", "fire", "incendie", "Brand"],
        "rogo incendio fire blaze incendie brand grossbrand",
    ),
    (
        ["terremoto", "terremoto", "earthquake", "séisme", "Erdbeben"],
        "sisma terremoto earthquake quake seisme erdbeben",
    ),
    (
        [
            "naufragio",
            "naufragio",
            "shipwreck",
            "naufrage",
            "Schiffbruch",
        ],
        "naufragio shipwreck sinking naufrage schiffbruch",
    ),
    (
        ["crollo", "derrumbe", "collapse", "effondrement", "Einsturz"],
        "crollo derrumbe colapso collapse effondrement einsturz",
    ),
    (
        [
            "alluvione",
            "inundación",
            "flood",
            "inondation",
            "Hochwasser",
        ],
        "alluvione inondazione inundacion flood floods inondation hochwasser",
    ),
    (
        [
            "esplosione",
            "explosión",
            "explosion",
            "explosion",
            "Explosion",
        ],
        "esplosione explosion esplosion blast",
    ),
    (
        ["attentato", "atentado", "bombing", "attentat", "Anschlag"],
        "attentato attentati atentado atentados bombing bombings attentat attentats anschlag",
    ),
    (
        [
            "disastro",
            "desastre",
            "disaster",
            "catastrophe",
            "Katastrophe",
        ],
        "disastro desastre disaster catastrophe katastrophe",
    ),
];

fn has(text: &str, variants: &str) -> bool {
    text.split_whitespace()
        .any(|w| variants.split_whitespace().any(|v| v == w))
}

fn years(text: &str) -> Vec<u16> {
    text.split_whitespace()
        .filter_map(|w| w.parse().ok())
        .filter(|n| (1800..=2100).contains(n))
        .collect()
}

struct Incident {
    kind: &'static str,
    aliases: &'static str,
    anchor: String,
    year: Option<u16>,
    others: Vec<String>,
}

impl Incident {
    fn from(seed: &Source) -> Option<Self> {
        let lang = crate::LANGUAGES.iter().position(|&l| l == seed.lang)?;
        let headline = folded(&seed.title);
        let mut kinds = TYPES.iter().filter(|(_, words)| has(&headline, words));
        let (labels, aliases) = kinds.next()?;
        if kinds.next().is_some() {
            return None;
        }
        let dates = years(&headline);
        // Current incidents in the same city must not inherit historical facts.
        let followup = has(
            &headline,
            concat!(
                "processo inchiesta indagini indagine sentenza imputati udienza perizia condanna anniversario ricorda commemorazione familiari ",
                "juicio investigacion sentencia aniversario homenaje trial inquiry inquest anniversary investigation verdict survivors ",
                "proces enquete anniversaire hommage prozess jahrestag urteil ermittlungen"
            ),
        );
        let retrospective = [
            "anni prima",
            "anni dopo",
            "anos antes",
            "anos despues",
            "years before",
            "years after",
            "ans avant",
            "ans apres",
            "jahre vor",
            "jahre nach",
        ]
        .iter()
        .any(|phrase| headline.contains(phrase));
        if dates.len() > 1 || !(followup || retrospective) {
            return None;
        }
        let mut names = vec![];
        for clause in seed.title.split(|c: char| {
            !c.is_alphabetic() && !c.is_whitespace() && !matches!(c, '-' | '’' | '\'')
        }) {
            let mut run: Vec<&str> = vec![];
            for word in clause
                .split(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .chain([""])
            {
                let lower = folded(word);
                if word.starts_with(char::is_uppercase)
                    && (2..=32).contains(&word.chars().count())
                    && !has(&lower, aliases)
                    && !has(
                        &lower,
                        "il lo la le un una da di del della dopo per prima processo inchiesta anni strage the on at in after before trial el los las juicio de des les du au der die das",
                    )
                {
                    run.push(word);
                } else if !run.is_empty() {
                    if run.len() <= 4 && run.iter().any(|w| w.chars().count() >= 4) {
                        names.push(run.join(" "));
                    }
                    run.clear();
                }
            }
        }
        let first = names
            .iter()
            .position(|name| headline.starts_with(&format!("{} ", folded(name))))
            .or_else(|| names.iter().position(|name| name.contains(' ')))
            .unwrap_or(0);
        if names.is_empty() {
            return None;
        }
        let anchor = names.remove(first);
        if anchor.chars().count() > 64 {
            return None;
        }
        Some(Self {
            kind: labels[lang],
            aliases,
            anchor,
            year: dates.first().copied(),
            others: names,
        })
    }

    fn accepts(&self, seed: &Source, title: &str, text: &str) -> bool {
        let title = folded(title);
        let anchor = folded(&self.anchor);
        let contains = |s: &str, name: &str| format!(" {s} ").contains(&format!(" {name} "));
        if !has(&title, self.aliases) || !contains(&title, &anchor) {
            return false;
        }
        let intro = folded(&text.chars().take(500).collect::<String>());
        let title_years = years(&title);
        let Some(year) = years(&intro).first().copied() else {
            return false;
        };
        if !contains(&intro, &anchor) || title_years.iter().any(|&y| y != year) {
            return false;
        }
        if seed
            .date
            .get(..4)
            .and_then(|s| s.parse::<u16>().ok())
            .is_some_and(|published| year > published)
        {
            return false;
        }
        if let Some(expected) = self.year {
            return expected == year;
        }
        // A bare city is too weak. An undated compound event name can
        // stand on its own, but recurring, year-qualified entries require
        // another exact identifier if the headline omitted the year.
        let body = folded(text);
        (self.anchor.contains(' ') && title_years.is_empty())
            || self
                .others
                .iter()
                .any(|name| name.contains(' ') && contains(&body, &folded(name)))
    }

    fn prepare(&self, seed: &Source, mut report: Source) -> Option<Source> {
        if !self.accepts(seed, &report.title, &report.text) {
            return None;
        }
        report.context_only = true;
        // A venue can identify the event without identifying the people.
        // If a second name is absent, limit the evidence to the opening
        // account and stop before any paragraph naming other individuals.
        let body = folded(&report.text);
        for name in &self.others {
            let name = folded(name);
            if name.contains(' ') && !body.contains(&name) {
                let mut end = 0;
                for (i, _) in report.text.match_indices(". ").take(2) {
                    let sentence = folded(&report.text[end..=i]);
                    if name
                        .split_whitespace()
                        .any(|w| w.len() >= 4 && has(&sentence, w))
                    {
                        break;
                    }
                    end = i + 1;
                }
                if end > 0
                    || name
                        .split_whitespace()
                        .any(|w| w.len() >= 4 && has(&body, w))
                {
                    report.text.truncate(end);
                }
                report.id = format!(
                    "web-{}",
                    live::digest(format!("{} {} {}", report.url, report.title, report.text))
                );
                break;
            }
        }
        (report.text.chars().count() >= 160 && self.accepts(seed, &report.title, &report.text))
            .then_some(report)
    }

    fn select(&self, seed: &Source, data: &Value) -> Option<Source> {
        let words: Vec<_> = self
            .anchor
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let mut matches = data["query"]["pages"].as_array()?.iter().filter_map(|row| {
            let report = Provider::Wiki(&seed.lang).result(row, &words)?;
            self.prepare(seed, report)
        });
        let result = matches.next()?;
        matches.next().is_none().then_some(result)
    }

    async fn lookup(&self, seed: &Source) -> Option<Source> {
        let mut url = Url::parse(&format!(
            "https://{}.wikipedia.org/w/api.php?action=query&generator=search&gsrlimit=4\
            &prop=extracts%7Cpageprops&ppprop=disambiguation&explaintext=1&exintro=1\
            &exlimit=4&exchars=1000&format=json&formatversion=2",
            seed.lang
        ))
        .ok()?;
        url.query_pairs_mut()
            .append_pair("gsrsearch", &format!("{} {}", self.anchor, self.kind));
        let data = get(url).await?;
        if data["error"]["code"] == "cirrussearch-too-busy-error" && seed.lang == "it" {
            // Direct title lookup is independent of the full text search service.
            let mut words = self.kind.chars();
            let name = format!(
                "{}{} di {}",
                words.next()?.to_uppercase(),
                words.as_str(),
                self.anchor.replace(' ', "-")
            );
            return self.prepare(seed, reference::exact(&seed.lang, &name).await?);
        }
        self.select(seed, &data)
    }
}

pub(super) fn matches(seed: &Source, report: &Source) -> Option<bool> {
    let incident = Incident::from(seed)?;
    Some(report.lang == seed.lang && incident.accepts(seed, &report.title, &report.text))
}

pub(super) fn lookup(seed: &Source) -> Option<impl Future<Output = Option<Source>> + '_> {
    if seed.local_only()
        || seed.original_only()
        || seed.social
        || seed.context_only
        || !seed.private_preview.is_empty()
    {
        return None;
    }
    let incident = Incident::from(seed)?;
    Some(async move { incident.lookup(seed).await })
}

#[cfg(test)]
pub(super) fn test_select(seed: &Source, data: &Value) -> Option<Source> {
    Incident::from(seed)?.select(seed, data)
}

// Only for a previously matched incident reference. The opening sentence
// must identify the event itself and date it without using publication time.
pub(crate) fn opening_year(title: &str, opening: &str) -> Option<String> {
    let title = folded(title);
    let text = folded(opening);
    let dates = years(&text);
    if dates.len() != 1
        || !TYPES
            .iter()
            .any(|(_, aliases)| has(&title, aliases) && has(&text, aliases))
    {
        return None;
    }
    let subject = coverage_terms(&title);
    (subject.intersection(&coverage_terms(&text)).count() >= 2).then(|| dates[0].to_string())
}
