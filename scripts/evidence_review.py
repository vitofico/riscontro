"""Offline review of permitted local replays and labelled retrieval exports.

Repeated lines may be publisher material. Keep outputs in a private folder.
Each labelled case has id, relevant (IDs), local and translated (ranked IDs),
and optionally query plus candidates [{id,title,text}] in provider order.
"""
import argparse
from collections import Counter, defaultdict
import json
import re


def terms(text):
    return set(re.findall(r"\w+", text.casefold()))


def recurring(replay, minimum=3):
    examples = defaultdict(set)
    for card in replay["cards"]:
        for source in card["sources"]:
            if source.get("social") or source.get("local_only") or not source.get("text"):
                continue
            for line in re.split(r"(?<=[.!?])\s+|\n+", source["text"]):
                words = re.findall(r"\w+",line.casefold())
                if 5 <= len(words) <= 35:
                    examples[source["outlet"], " ".join(words)].add(source["id"])
    return sorted((dict(outlet=k[0], candidate=k[1], count=len(ids), examples=sorted(ids)[:3])
                  for k,ids in examples.items() if len(ids)>=minimum),
                  key=lambda r:(-r["count"],r["outlet"],r["candidate"]))


def evaluate(cases):
    counts=Counter()
    seen=set()
    for case in cases:
        if case["id"] in seen or not case["relevant"]:
            raise ValueError("A unique case ID and positive judgments are required")
        seen.add(case["id"])
        relevant=set(case["relevant"])
        for method in ["local","translated"]:
            top=list(dict.fromkeys(case[method]))[:3]
            counts[method+"_relevant_at_3"]+=len(relevant.intersection(top))
            counts[method+"_hit_at_3"]+=bool(relevant.intersection(top))
        rows=case.get("candidates",[])[:3]
        if rows:
            query=terms(case["query"])
            if not query:
                raise ValueError("Empty rerank query")
            counts["rerank_cases"]+=1
            counts["first_correct"]+=rows[0]["id"] in relevant
            for summaries in [True,False]:
                def score(row):
                    headline=terms(row["title"])
                    body=terms(row.get("text","")) if summaries else set()
                    return (headline==query,len(query&headline),len((query-headline)&body))
                best=max(rows,key=score)
                counts["reranked_correct" if summaries else "headlines_correct"]+=best["id"] in relevant
        if "lead_original" in case:
            for field in ("lead_original","lead_translated"):
                ids=set(case[field])
                counts[field+"_wrong"]+=len(ids-relevant)
                counts[field+"_missed"]+=len(relevant-ids)
    return dict(cases=len(seen),**counts)


def compare_passages(cases):
    # This alternative token count is an experiment only. Human annotations
    # supply title-stripped words, complete statements and fact identifiers.
    result=[]
    for case in cases:
        def dense(side,split):
            words=set(side["words"])
            if split:
                words={part for w in words for part in side["compounds"].get(w,[w])}
            return side["characters"]>=180 and len(words)>=14 and (side["statements"]>=2 or len(words)>=22)
        other=case["en"]
        de=case["de"]
        a,b=set(other["facts"]),set(de["facts"])
        result.append(dict(id=case["id"],english=dense(other,False),german=dense(de,False),
                           split_german=dense(de,True),complementary=bool(a-b and b-a),
                           redundant=bool(a and a==b)))
    return result


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task",choices=["repeated","retrieval","passages"])
    parser.add_argument("input",type=argparse.FileType("r"))
    args=parser.parse_args()
    function={"repeated":recurring,"retrieval":evaluate,"passages":compare_passages}[args.task]
    print(json.dumps(function(json.load(args.input)),ensure_ascii=False,indent=2))
