"""Offline only. Aggregate replay measurements, never send titles to a provider."""
from collections import Counter, defaultdict
from itertools import combinations
from math import dist, hypot, isfinite
import argparse
import json
import re


def audit(replay, prior=None, accepted=()):
    cards = replay["cards"]
    rows = {r["id"]:r for c in cards for r in c["sources"] if not r.get("social") and not r.get("local_only")}
    titles = Counter(r["title"] for r in rows.values() if 0 < len(r["title"].encode()) <= 8192 and r["title"].strip())
    normalized = {" ".join(t.split()) for t in titles}
    names = Counter()
    for c in cards:
        if len(c["sources"]) == 1 and not c["timeline"] and c["sources"][0]["id"] in rows:
            names.update(set(re.findall(r"\b[A-ZÀ-Þ][a-zà-ÿ]{2,}(?: [A-ZÀ-Þ][a-zà-ÿ]{2,})+\b", c["title"])))
    known={n.casefold() for n in accepted}
    previous_names=Counter()
    for c in (prior or {}).get("cards",[]):
        if len(c["sources"])==1 and not c["timeline"] and not any(c["sources"][0].get(k) for k in ("social","local_only")):
            previous_names.update(set(re.findall(r"\b[A-ZÀ-Þ][a-zà-ÿ]{2,}(?: [A-ZÀ-Þ][a-zà-ÿ]{2,})+\b",c["title"])))
    queue=sorted((dict(name=n,count=v,previous=previous_names[n],increase=v-previous_names[n])
                  for n,v in names.items() if v>=3 and n.casefold() not in known),
                 key=lambda row:(-row["increase"],-row["count"],row["name"]))[:30]
    ids = {c["id"] for c in cards}
    old = {c["id"] for c in (prior or {}).get("cards", [])}
    aliases = {a for c in cards for a in c.get("aliases", [])}
    omitted = [e for e in replay["edges"] if e["status"]=="endpoint-cap"]
    dropped = {e[k] for e in omitted for k in ("left","right")}
    geo = defaultdict(Counter)
    owner = {s["id"]: c["id"] for c in cards for s in c["sources"]}
    labels = {}
    separate = {"thread","none"}
    for row in replay.get("labels",[]):
        a,b = row["left"],row["right"]
        labels[frozenset((owner[a],owner[b]))] = row["expected"]=="thread"
        if row["expected"] not in separate:
            continue
        for country in {rows.get(i,{}).get("country_hint") or "unlisted" for i in [a,b]}:
            geo[country]["negative_pairs"]+=1
            geo[country]["false_merges"]+=int(row["actual"] not in separate)
    edges = [e for e in replay["edges"] if e["status"] in ("endpoint-cap","selected")]
    def choose(coverage):
        degree = Counter()
        kept = set()
        for phase in ([True,False] if coverage else [False]):
            for edge in edges:
                a,b = edge["left"],edge["right"]
                key = frozenset([a,b])
                if key in kept or max(degree[a],degree[b])>=6 or (phase and degree[a] and degree[b]):
                    continue
                degree.update([a,b])
                kept.add(key)
        judged=kept.intersection(labels)
        return dict(connected=len(degree),edges=len(kept),labelled=len(judged),
                    precision=sum(labels[k] for k in judged)/len(judged) if judged else None)
    decisions=Counter(l["diversity"] for l in replay.get("labels",[]) if "diversity" in l)
    short=[l for l in replay.get("labels",[]) if l.get("common_terms",6)<6 and l["expected"] in ("translation","same-origin")]
    return dict(diversity=decisions,short_duplicate_pairs=len(short),
                short_false_diversity=sum(l["diversity"]=="distinct" for l in short) if short else None,
                cards=len(cards), eligible=sum(titles.values()), cold_titles=len(titles),
                exact_savings=sum(titles.values())-len(titles), whitespace_savings=len(titles)-len(normalized),
                isolated_by_cap=sum(c["id"] in dropped and not c["timeline"] for c in cards),
                greedy=choose(False),coverage_first=choose(True),geography=dict(geo),
                exclusions=Counter(e["status"] for e in replay["edges"]),
                eligible_for_reservation={t:sum(e["rank"]>=t for e in replay["edges"]) for t in (125,130,135)},
                new_ids=len(ids-old) if prior else None, lost_ids=len(old-ids-aliases) if prior else None,
                recovered_ids=len((old-ids)&aliases) if prior else None,
                vocabulary=queue,review_names=[(r["name"],r["count"]) for r in queue])


def shifts(baseline, candidate, threshold=.15):
    if not 2 <= len(baseline) <= 256 or baseline.keys()!=candidate.keys():
        raise ValueError("Provide the same 2 to 256 sample IDs")
    def unit(v):
        length=hypot(*v)
        if not isfinite(length) or not length:
            raise ValueError("Invalid vector")
        return [x/length for x in v]
    if len({len(v) for rows in (baseline,candidate) for v in rows.values()})!=1:
        raise ValueError("Changed dimensions")
    def scores(rows):
        vectors=[unit(rows[key]) for key in sorted(rows)]
        return [1-dist(a,b)**2/2 for a,b in combinations(vectors,2)]
    deltas=[abs(a-b) for a,b in zip(scores(baseline),scores(candidate))]
    return dict(pairs=len(deltas),mean_delta=sum(deltas)/len(deltas),maximum=max(deltas),
                flagged=sum(d>=threshold for d in deltas))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replays",nargs="+",type=argparse.FileType("r"))
    parser.add_argument("--vectors",action="store_true")
    parser.add_argument("--accepted",type=argparse.FileType("r"),help="One approved name per line")
    args=parser.parse_args()
    accepted=[line.strip() for line in args.accepted] if args.accepted else []
    prior=None
    for f in args.replays:
        current=json.load(f)
        if args.vectors and prior:
            print(json.dumps(shifts(prior,current)))
        elif not args.vectors:
            print(json.dumps(audit(current,prior,accepted),ensure_ascii=False))
        prior=current
