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
                counts[field+"_correct"]+=len(ids&relevant)
                counts[field+"_wrong"]+=len(ids-relevant)
                counts[field+"_missed"]+=len(relevant-ids)
    def fraction(key,total):
        return counts[key]/total if total else None
    for field in ("lead_original","lead_translated"):
        hits=counts[field+"_correct"]
        for metric,error in (("precision","wrong"),("recall","missed")):
            counts[field+"_"+metric]=fraction(field+"_correct",hits+counts[field+"_"+error])
    return dict(cases=len(seen),**counts,
                local_success_at_3=fraction("local_hit_at_3",len(seen)),
                translated_success_at_3=fraction("translated_hit_at_3",len(seen)),
                first_accuracy=fraction("first_correct",counts["rerank_cases"]),
                reranked_accuracy=fraction("reranked_correct",counts["rerank_cases"]),
                headline_accuracy=fraction("headlines_correct",counts["rerank_cases"]))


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
                           only_en=sorted(a-b),only_de=sorted(b-a),
                           redundant=bool(a and a==b)))
    return result


def admission(cases):
    """Compare only complete matched sets with equal independently judged density."""
    groups=defaultdict(Counter)
    seen=set()
    for case in cases:
        key=case["id"]
        if key in seen or len(case["languages"])<2 or not case["reviewer"].strip():
            raise ValueError("Provide unique, bilingual, reviewed cases")
        seen.add(key)
        facts=[set(row["facts"]) for row in case["languages"].values()]
        if not facts[0] or any(s!=facts[0] for s in facts):
            raise ValueError("Match facts before comparing refusals")
        for lang,row in case["languages"].items():
            if type(row["admitted"]) is not bool or type(row["sufficient"]) is not bool:
                raise ValueError("Unjudged case")
            group=groups[lang,len(facts[0])]
            group["sample"]+=1
            group["sufficient"]+=row["sufficient"]
            group["false_refusals"]+=row["sufficient"] and not row["admitted"]
    return [dict(language=lang,facts=density,**group,
                 false_refusal_rate=group["false_refusals"]/group["sufficient"] if group["sufficient"] else None)
            for (lang,density),group in sorted(groups.items())]


def lookups(rows):
    counts=defaultdict(Counter)
    seen=set()
    for row in rows:
        key=row["integration"],row["id"]
        if key in seen or row["elapsed_ms"]<0 or type(row["complete"]) is not bool:
            raise ValueError("Invalid or repeated lookup")
        seen.add(key)
        group=counts[row["integration"]]
        group["requests"]+=1
        group["elapsed_ms"]+=row["elapsed_ms"]
        if row["complete"]:
            group["completed"]+=1
            group["cited"]+=len(set(row["usable_passage_ids"]))
            group["incremental"]+=len(set(row["origins"])-set(row["prior_origins"])-{"","unknown"})
    return {name:dict(**group,origins_per_100=100*group["incremental"]/group["requests"],
                      mean_ms=group["elapsed_ms"]/group["requests"],
                      cited_per_completed=group["cited"]/group["completed"] if group["completed"] else None)
            for name,group in counts.items()}


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task",choices=["repeated","retrieval","passages","admission","lookups"])
    parser.add_argument("input",type=argparse.FileType("r"))
    args=parser.parse_args()
    function={"admission":admission,"lookups":lookups,"repeated":recurring,"retrieval":evaluate,"passages":compare_passages}[args.task]
    print(json.dumps(function(json.load(args.input)),ensure_ascii=False,indent=2))
