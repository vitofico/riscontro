#!/usr/bin/env bash
# Run from the repository root with an already installed set of model bundles.
set -euo pipefail
image=${1:?Provide a runtime image}
root=${MODEL_DIR:?Provide a local model directory}
flags=(--network none --read-only --tmpfs /models:uid=65532,gid=65532,size=2g
       --cap-drop ALL --security-opt no-new-privileges:true --cpus 1 --entrypoint python)
while read -r hash file; do
  pair=$(echo "$file"|cut -d- -f2)
  folder=$pair-$hash
  if [[ ! -d "$root/$folder" ]]; then
    test -f "$root/$pair/v2-$hash"
    folder=$pair
  fi
  flags+=(-v "$root/$folder:/models/$folder:ro")
done <translation/models.sha256

service=$(docker run -d "${flags[@]}" -e TRANSLATION_PREWARM=en_es "$image" -B /app/translation/worker.py)
trap 'docker rm -f "$service" >/dev/null' EXIT
docker exec -i "$service" python -B - <<'PYTHON'
import json,time,urllib.request
start=time.monotonic()
for n in range(60):
    try:
        req=urllib.request.Request("http://127.0.0.1:53941/",data=b'[["en","es","Winter storms close two ports"]]')
        with urllib.request.urlopen(req,timeout=4) as reply:
            assert len(reply.headers["X-Model-Bundle"])==64
            if json.load(reply)[0]:
                print("first translation after probe start (ms)",round(1000*(time.monotonic()-start)))
                break
    except OSError:
        pass
    time.sleep(.5)
else:
    raise RuntimeError("Translation did not complete")
PYTHON

docker run --rm -i "${flags[@]}" "$image" -B - <<'PYTHON'
import json,resource,sys,time
sys.path.insert(0,"/app/translation")
start=time.monotonic()
import worker,ctranslate2,sentencepiece
print("imports_ms",round(1000*(time.monotonic()-start)))
worker.install()
for pair in ["en_it","en_es","en_it","en_de","en_es","en_it"]:
    start=time.monotonic()
    prior=worker.engine.cache_info()
    worker.engine(pair)
    after=worker.engine.cache_info()
    print(json.dumps(dict(pair=pair,engine_ms=round(1000*(time.monotonic()-start)),
        cache_hit=after.hits>prior.hits,engines=after.currsize,
        peak_kib=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)))
assert after.hits==1 and after.misses==5 and after.currsize==2
PYTHON
