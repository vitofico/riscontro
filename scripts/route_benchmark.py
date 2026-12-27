"""Replay the same labelled snapshot through two vector sets. No network calls."""
import argparse
from itertools import combinations
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from compare_replays import compare, membership, CLUSTER
from replay_metrics import audit


def fixture():
    # Deliberately difficult near-duplicates and conflicting places. These
    # hand-authored vectors are controls, never estimates of model accuracy.
    samples = [
        ("es","España aprueba ley de alquileres en Madrid",1,0),
        ("en","Spain approves rent law in Madrid",1,0),
        ("en","Spain rejects rent law in Madrid",1,1),
        ("es","España propone ley de alquileres en Madrid",2,2),
        ("en","Ghana national election commission announces final vote results",1,3),
        ("en","Kenya national election commission announces final vote results",1,4),
        ("en","Spain  approves rent law in Madrid",1,0),
        ("es","Ley de alquileres en Madrid",1,0),
        ("en","Rent law in Madrid",1,0),
    ]
    rows=[dict(id=str(i),lang=lang,title=name,text="",date=f"2026-03-{day:02}",
               outlet=f"Desk{i}",origin=f"Desk{i if i not in (6,8) else i-1}",
               country_hint="GH" if i==4 else "KE" if i==5 else "ES")
          for i,(lang,name,day,_) in enumerate(samples)]
    rows[6]["origin"]=rows[1]["origin"]
    labels=[]
    for i,j in combinations(range(len(samples)),2):
        a,b = samples[i][3],samples[j][3]
        same = rows[i]["origin"]==rows[j]["origin"]
        expected = ("translation" if same and rows[i]["lang"]!=rows[j]["lang"] else
                    "same-origin" if same else "distinct-origins") if a==b else (
                    "thread" if {a,b}=={0,2} else "none")
        labels.append(dict(left=str(i),right=str(j),expected=expected))
    return dict(sources=rows,labels=labels,models=["synthetic-collisions","synthetic-separated"],
                vectors=[{r["id"]:[1.,0.,0.,0.,0.] for r in rows},
                         {str(i):[float(x==entry[3]) for x in range(5)] for i,entry in enumerate(samples)}])


def pair_scores(replay, sources):
    language={s["id"]:s["lang"] for s in sources}
    pairs=[p for p in replay["labels"] if language[p["left"]]!=language[p["right"]]]
    actual=sum(p["actual"] in CLUSTER for p in pairs)
    expected=sum(p["expected"] in CLUSTER for p in pairs)
    correct=sum(p["actual"] in CLUSTER and p["expected"] in CLUSTER for p in pairs)
    return dict(pairs=len(pairs),predicted=actual,positive=expected,correct=correct,
                precision=correct/actual if actual else None,recall=correct/expected if expected else None)


def run(data):
    with TemporaryDirectory() as folder:
        root=Path(folder)
        env={k:v for k,v in os.environ.items() if not k.startswith("RISCONTRO_REPLAY_")}
        def replay(index,model,vectors):
            for key,rows in [("sources",data["sources"]),("labels",data["labels"]),("vectors",vectors)]:
                (root/key).write_text(json.dumps(rows))
                env["RISCONTRO_REPLAY_"+key.upper()]=str(root/key)
            result=root/str(index)
            env.update(RISCONTRO_REPLAY_OUTPUT=str(result),RISCONTRO_REPLAY_MODEL=model)
            subprocess.run(["cargo","test","--locked","live::pairing::tests::replay_catalogue","--",
                            "--ignored","--exact"],env=env,check=True,stdout=subprocess.DEVNULL)
            return json.loads(result.read_text())
        old,new=[replay(i,k,v) for i,(k,v) in enumerate(zip(data["models"],data["vectors"],strict=True))]
        clean={}
        adjusted={}
        for s in data["sources"]:
            if s["id"] in data["vectors"][0]:
                key=" ".join(s["title"].split())
                adjusted[s["id"]]=clean.setdefault(key,data["vectors"][0][s["id"]])
        collapsed=replay(2,"whitespace-reuse",adjusted)
        report=compare(old,new)
        report["bilingual"]=[pair_scores(r,data["sources"]) for r in (old,new)]
        report["whitespace"]=membership(old,collapsed)
        report["audit"]=[audit(r) for r in (old,new)]
        return report


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--snapshot",type=Path,help="Local JSON containing sources, labels, models and two vector maps")
    args=parser.parse_args()
    print(json.dumps(run(json.loads(args.snapshot.read_text()) if args.snapshot else fixture()),indent=2))
