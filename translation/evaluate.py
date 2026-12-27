"""Offline blind comparison. Run with an installed English to Italian bundle."""
from pathlib import Path
from random import SystemRandom
import csv
import json
import sys
import time

def main(folder):
    folder.mkdir(exist_ok=False,mode=0o700)
    start=time.monotonic()
    import worker
    import sentencepiece
    import ctranslate2
    imported=time.monotonic()
    pair="en_it"
    for line in Path(worker.__file__).with_name("models.sha256").read_text().splitlines():
        digest,name=line.split()
        if name.split("-")[1]==pair:
            path=worker.ROOT/(pair+"-"+digest)
            if not path.is_dir():
                path=worker.ROOT/pair
                if not (path/("v2-"+digest)).is_file():
                    raise RuntimeError("The installed en_it bundle is required")
            worker.BUNDLES[pair]=path
    worker.engine(pair)
    ready=time.monotonic()
    titles=[
        "Council may reopen the bridge on Friday",
        "Central bank denies a rate cut",
        "Rail strike proposed for May",
        "Housing bill wins 23 votes in Madrid",
        "Winter storms close two ports",
        "Energy prices fell 2.5% in March",
        "Higher turnout likely in the second round",
        "Rome confirms 4 new electric bus routes"
    ]
    outputs={}
    timings={"python_import_ms":round(1000*(imported-start)), "engine_ms":round(1000*(ready-imported))}
    for beam in [1,4]:
        before=time.process_time()
        outputs[beam]=worker.translate(pair,titles,beam)
        timings[f"beam_{beam}_cpu_ms"]=round(1000*(time.process_time()-before))
        timings[f"beam_{beam}_withheld"]=outputs[beam].count("")
    rng=SystemRandom()
    with (folder/"review.csv").open("x") as f, (folder/"key.csv").open("x") as k:
        answers=csv.writer(f)
        answers.writerow(["id","original","A","B","meaning_A_0_to_5","meaning_B_0_to_5","notes"])
        for i,title in enumerate(titles):
            a,b=rng.sample([1,4],2)
            answers.writerow([i,title,outputs[a][i],outputs[b][i],"","",""])
            csv.writer(k).writerow([i,a,b])
    (folder/"timings.json").write_text(json.dumps(timings))
    print(json.dumps(timings))

def score(folder):
    with (folder/"key.csv").open() as f:
        keys={i:(a,b) for i,a,b in csv.reader(f)}
    times=json.loads((folder/"timings.json").read_text())
    marks={"1":[],"4":[]}
    with (folder/"review.csv").open() as f:
        for row in csv.DictReader(f):
            for side,beam in zip(("A","B"),keys.pop(row["id"]),strict=True):
                value=int(row[f"meaning_{side}_0_to_5"])
                if not 0<=value<=5 or (not row[side] and value):
                    raise ValueError("Use 0 for withheld outputs and 0 to 5 otherwise")
                marks[beam].append(value)
    if keys or not marks["1"] or len(marks["1"])!=len(marks["4"]):
        raise ValueError("Incomplete review")
    return {b:dict(samples=len(v),mean=sum(v)/len(v),cpu_ms_per_title=times[f"beam_{b}_cpu_ms"]/len(v),
                   withheld=times[f"beam_{b}_withheld"]) for b,v in marks.items()}

if __name__=="__main__":
    if sys.argv[1]=="--score":
        print(json.dumps(score(Path(sys.argv[2]))))
    else:
        main(Path(sys.argv[1]))
