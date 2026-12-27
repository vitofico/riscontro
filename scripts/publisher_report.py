"""Offline publisher review. Supply a JSON object with observations and optional review records."""
from collections import Counter, defaultdict
from datetime import date, timedelta
import json
import sys


def weekly(rows, start):
    rows = [r for r in rows if start <= date.fromisoformat(r["day"]) < start + timedelta(days=7)]
    by_url, desks, channels = defaultdict(set), defaultdict(set), defaultdict(set)
    origins, authors, languages, access = defaultdict(set), defaultdict(set), defaultdict(set), Counter()
    coverage, sessions, summaries = defaultdict(set), defaultdict(set), defaultdict(Counter)
    locality = defaultdict(set)
    for r in rows:
        day, endpoint, url, outlet = r["day"], r["endpoint"], r["canonical"], r["outlet"]
        if not url or not endpoint:
            raise ValueError("A canonical article and feed endpoint are required")
        by_url[url].add(endpoint)
        desks[outlet].add(url)
        channels[endpoint].add(url)
        coverage[r["topic"]].add(endpoint)
        sessions[endpoint].add(day)
        if r.get("origin") not in (None, "", "unknown"):
            origins[r["origin"]].add(outlet)
        region = r.get("reportingRegion") or "unknown"
        authors[region].add(url)
        target = r.get("subjectRegion")
        locality[url].add("unknown" if not target or target=="unknown" or region=="unknown"
                          else "local" if region==target else "foreign")
        languages[(r.get("originalLanguage") or "unknown", r["language"])].add(url)
        status = r.get("access", "unknown")
        if status not in {"free", "registration", "blocked", "unknown"}:
            raise ValueError("Unrecognized manual access classification")
        access[endpoint, status] += 1
        if "hasSummary" in r:
            summaries[endpoint, day]["present" if r["hasSummary"] else "empty"] += 1
    largest = min(desks, key=lambda d: (-len(desks[d]), d), default=None)
    kept = [r for r in rows if r["outlet"] != largest]
    def impact(endpoint):
        unique = sum(len(by_url[url]) == 1 for url in channels[endpoint])
        lost = sorted(topic for topic, feeds in coverage.items() if feeds == {endpoint})
        weekdays = [start + timedelta(days=i) for i in range(7)]
        daily = sorted((d, v) for (e,d),v in summaries.items() if e == endpoint)
        missing = [d for (previous,baseline),(d,v) in zip(daily,daily[1:])
                   if sum(v.values()) >= 3 and v["empty"] * 2 > sum(v.values())
                   and baseline["present"] * 2 >= sum(baseline.values())]
        return dict(endpoint=endpoint, unique=unique, articles=len(channels[endpoint]),
                    summaryDrop=missing,
                    retainedTopicFraction=(len(coverage)-len(lost))/len(coverage),
                    lostTopics=lost, quietWeekdays=[str(d) for d in weekdays
                    if d.weekday() < 5 and str(d) not in sessions[endpoint]],
                    observedDays=len(sessions[endpoint]), lostVolume=unique,
                    retainedVolume=len(by_url)-unique,
                    sampledAccess={s:access[endpoint,s] for s in ("free","registration","blocked","unknown")},
                    summaries={d:v for (e,d),v in summaries.items() if e == endpoint})
    locations=Counter(next(iter(values)) if len(values)==1 else "unknown" for values in locality.values())
    days={r["day"] for r in rows}
    return dict(observedDays=len(days), withheld=largest,
                missingDays=[str(start+timedelta(days=i)) for i in range(7) if str(start+timedelta(days=i)) not in days],
                reportingLocality={k:locations[k] for k in ("local","foreign","unknown")},
                lostTopics=sorted(set(coverage) - {r["topic"] for r in kept}),
                lostVolume=len(set(by_url) - {r["canonical"] for r in kept}),
                channels=sorted(map(impact, channels), key=lambda r: (-r["unique"],r["endpoint"])),
                sharedOrigins={k:sorted(v) for k,v in origins.items() if len(v)>1},
                reportingRegions={k:len(v) for k,v in authors.items()},
                languageFlows=[dict(original=a, distributed=b, count=len(v))
                               for (a,b),v in sorted(languages.items())])


def changes(before, after):
    prior, current = ({r["endpoint"]:r for r in rows} for rows in [before, after])
    changed = {r["publisher"] for url,r in current.items()
               if url in prior and prior[url].get("owner") != r.get("owner")}
    return dict(added=sorted(current.keys()-prior.keys()), removed=sorted(prior.keys()-current.keys()),
                review=sorted(url for url,r in current.items() if r["publisher"] in changed or
                              (url in prior and prior[url] != r)))


def rank(candidates, decisions, covered, today):
    result = []
    for item in candidates:
        decision = decisions.get(item["endpoint"], {})
        if decision.get("declined"):
            if not decision.get("reason"):
                raise ValueError("Declines require a reason")
            due = date.fromisoformat(decision["reconsider"])
        else:
            due = today
        missing = sorted(set(item["topics"]) - covered)
        result.append(dict(endpoint=item["endpoint"], missing=missing, decision=decision,
                           deferred=due>today, primary=item.get("kind")=="primary"))
    return sorted(result, key=lambda r:(r["deferred"],-len(r["missing"]),not r["primary"],r["endpoint"]))


if __name__ == "__main__":
    with open(sys.argv[1]) as source:
        payload = json.load(source)
    result = weekly(payload["observations"], date.fromisoformat(payload["start"]))
    if "before" in payload:
        result["inventory"] = changes(payload["before"],payload["after"])
    if "candidates" in payload:
        result["queue"] = rank(payload["candidates"], payload.get("decisions",{}),
                               set(payload["covered"]), date.fromisoformat(payload["asOf"]))
    print(json.dumps(result, indent=2, sort_keys=True))
