"""Compare two offline replay results without copying publisher text."""
import json
import sys

CLUSTER = {"translation", "distinct-origins", "same-origin"}
VALID = CLUSTER | {"none", "thread"}


def index(replay):
    pairs = {}
    for row in replay["labels"]:
        key = tuple(sorted([row["left"], row["right"]]))
        if key in pairs or key[0] == key[1]:
            raise ValueError("Duplicate or self pair")
        if row["actual"] not in VALID or row["expected"] not in VALID:
            raise ValueError("Unknown class")
        pairs[key] = row["expected"], row["actual"]
    if not pairs:
        raise ValueError("Labelled pairs required")
    return pairs


def errors(pairs):
    return {
        "false_merges": sum(e not in CLUSTER and a in CLUSTER for e, a in pairs.values()),
        "missed_merges": sum(e in CLUSTER and a not in CLUSTER for e, a in pairs.values()),
        "missed_threads": sum(e == "thread" and a != e for e, a in pairs.values()),
        "false_threads": sum(e != "thread" and a == "thread" for e, a in pairs.values()),
        "wrong_provenance": sum(e in CLUSTER and a in CLUSTER and e != a for e, a in pairs.values()),
    }


def membership(old, new):
    """Distinguish changes in identical headline groups from changed inputs."""
    def partition(replay):
        members={}
        for card in replay["cards"]:
            ids=frozenset(s["id"] for s in card["sources"])
            for source in card["sources"]:
                if source["id"] in members:
                    raise ValueError("Source occurs in multiple events")
                members[source["id"]]=(source["title"],ids)
        return members
    a,b=partition(old),partition(new)
    if a.keys()!=b.keys() or any(a[k][0]!=b[k][0] for k in a):
        raise ValueError("Compare the same headline snapshot")
    return dict(models=[old.get("model"),new.get("model")],sources=len(a),
                changed=[dict(id=k,before=sorted(a[k][1]),after=sorted(b[k][1]))
                         for k in sorted(a) if a[k][1]!=b[k][1]])


def compare(old, new):
    first, second = index(old), index(new)
    if first.keys() != second.keys() or any(first[k][0] != second[k][0] for k in first):
        raise ValueError("Use the same labelled snapshot for both routes")
    baseline, candidate = errors(first), errors(second)
    changed=[dict(left=a,right=b,before=first[a,b][1],after=second[a,b][1]) for a,b in sorted(first)
             if (first[a,b][1] in CLUSTER)!=(second[a,b][1] in CLUSTER)]
    return dict(pairs=len(first), baseline=baseline, candidate=candidate,
                models=[old.get("model"),new.get("model")],regrouped=changed,
                delta={key: candidate[key] - value for key, value in baseline.items()})


if __name__ == "__main__":
    method=membership if sys.argv[1]=="--membership" else compare
    with open(sys.argv[-2]) as old, open(sys.argv[-1]) as new:
        print(json.dumps(method(json.load(old), json.load(new)), indent=2))
