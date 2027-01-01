//! Replay a read-only publication dump. No database, translation or model calls.
use crate::{catalogue::Selection, editor, episodes, translation, types::Event};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{BufRead, BufReader},
};

pub(crate) fn replay(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let [lang, path] = args else {
        return Err("Usage: riscontro editorial-replay LANG SNAPSHOT.jsonl".into());
    };
    if !crate::LANGUAGES.contains(&lang.as_str()) {
        return Err("Unsupported language".into());
    }
    let mut lines = BufReader::new(File::open(path)?).lines();
    let meta: Value = serde_json::from_str(&lines.next().ok_or("Missing publication metadata")??)?;
    let captured = chrono::DateTime::parse_from_rfc3339(
        meta["captured"].as_str().ok_or("Missing capture date")?,
    )?
    .to_utc();
    let refresh = chrono::DateTime::parse_from_rfc3339(
        meta["refresh"].as_str().ok_or("Missing publication date")?,
    )?
    .to_utc();
    if refresh > captured || captured - refresh >= chrono::Duration::days(1) {
        return Err("Publication outside live window".into());
    }
    let mut events = vec![];
    let mut seen = BTreeSet::new();
    for line in lines {
        let mut e: Event = serde_json::from_str(&line?)?;
        if e.id.is_empty() || !seen.insert(e.id.clone()) {
            return Err("Missing or duplicate event ID".into());
        }
        e.insight = None;
        events.push(e);
    }
    Selection::new(Default::default())
        .map_err(|_| "Invalid source catalogue")?
        .filter(&mut events, lang);
    episodes::annotate(&mut events);
    let originals = editor::Originals::capture(&events);
    translation::originals(&mut events, lang);
    translation::retain_readable(&mut events, lang);
    editor::assess(&mut events, lang, &Default::default(), None, &originals);
    let edition = super::prepare(&mut events, lang, captured);
    let included: BTreeSet<_> = edition
        .items
        .iter()
        .flat_map(|i| {
            i.members
                .iter()
                .chain(i.related.iter().chain(&i.continuation).map(|r| &r.to))
        })
        .collect();
    let records=events.iter().filter(|e|included.contains(&e.id)).map(|e|{
        let sources=e.sources.iter().filter(|s| super::usable(s)).map(|s|{
            json!({"id":s.id,"title":s.title,"outlet":s.outlet,"url":s.url,"language":s.lang,"published":s.published_at})
        }).collect::<Vec<_>>();
        let check=&e.insight.as_ref().unwrap().check;
        json!({"id":e.id,"title":e.title,"language":if e.display_lang.is_empty(){e.sources.first().map(|s|s.lang.as_str())}else{Some(e.display_lang.as_str())},
            "status":check.status,"level":check.level,"sources":sources,"check":check,
            "reading":e.insight.as_ref().and_then(|i|i.edition.as_ref()),
            "readVersion":e.read_version.unwrap_or(e.version),
            "step":e.episode.as_ref().map(|p|&p.step)})
    }).collect::<Vec<_>>();
    let mut statuses = std::collections::BTreeMap::new();
    for event in events
        .iter()
        .filter(|e| e.date.parse::<chrono::NaiveDate>().ok() == edition.day)
    {
        let check = &event.insight.as_ref().unwrap().check;
        *statuses.entry(&check.status).or_insert(0usize) += 1;
    }
    let mut previews = std::collections::BTreeMap::new();
    let mut extended = BTreeSet::new();
    let wanted = events
        .iter()
        .filter_map(|e| e.insight.as_ref().map(|i| &i.check))
        .flat_map(|c| {
            let comparison = if c.difference.is_empty() {
                &c.comparison
            } else {
                &c.difference
            };
            c.excerpt
                .as_ref()
                .map(|x| &x.source)
                .into_iter()
                .chain((!c.comparison_passage.is_empty()).then_some(comparison))
        })
        .collect::<BTreeSet<_>>();
    for s in events
        .iter()
        .flat_map(|e| &e.sources)
        .filter(|s| crate::research::searchable(s))
    {
        if originals.resolve(s).text != s.text {
            extended.insert(&s.id);
        }
        if wanted.contains(&s.id) && super::usable(s) {
            previews.insert(&s.id, json!({"outlet":s.outlet,"url":s.url,"language":s.lang,"title":s.title,"text":crate::verification::feed_prose(s)}));
        }
    }
    let output = json!({"captured":captured,"refresh":refresh,"language":lang,"records":seen.len(),"dailyRecordChecks":statuses,"previews":previews,
        "extendedReports":extended.len(),"visible":events.len(),"editorial":edition,"events":records});
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}
