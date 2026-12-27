#!/usr/bin/env bash
# Run from the repository root. No registry writes and no global cache pruning.
set -euo pipefail
out=${1:?Choose an empty output directory}
mkdir "$out"
revision=${RISCONTRO_REVISION:-$(git rev-parse HEAD)}
epoch=$(git log -1 --format=%ct)
builder=
cleanup(){
  if [[ -n $builder ]]; then docker buildx rm "$builder" >/dev/null; fi
}
trap cleanup EXIT
mkdir "$out/context"
cp -R Dockerfile src fixtures Cargo.lock Cargo.toml sources.json "$out/context/"
mkdir "$out/context/web"
(cd web && tar --exclude=node_modules --exclude=dist --exclude=.env\* --exclude=test-results -cf - .) | (cd "$out/context/web" && tar xf -)

for pass in 1 2; do
  builder=$(docker buildx create --driver docker-container)
  build(){
    docker buildx build --builder "$builder" --progress=plain --target server \
      --build-arg SOURCE_DATE_EPOCH="$epoch" --build-arg RISCONTRO_REVISION="$revision" \
      --provenance=false --output "type=oci,dest=$out/$1.tar,rewrite-timestamp=true" -f "$out/context/Dockerfile" "$2"
  }
  build "$pass" "$out/context" >"$out/$pass.log" 2>&1
  if [[ $pass = 1 ]]; then
    # Change only JSON whitespace in an isolated input tree.
    cp "$out/context/sources.json" "$out/original.json"
    echo >>"$out/context/sources.json"
    start=$SECONDS
    build catalogue "$out/context" >"$out/catalogue.log" 2>&1
    cp "$out/original.json" "$out/context/sources.json"
    echo "Catalogue rebuild seconds $((SECONDS-start))"
    awk '/\[deps 4\/4\]/{id=$1} $1==id && /CACHED/{ok=1} END{exit !ok}' "$out/catalogue.log"
  fi
  cleanup
  builder=
done
python3 - "$out" <<'PYEND'
import json,tarfile,sys
def layers(i):
    with tarfile.open(f"{sys.argv[1]}/{i}.tar") as tar:
        def read(name):return json.load(tar.extractfile(name))
        digest=read("index.json")["manifests"][0]["digest"]
        manifest=read("blobs/"+digest.replace(":","/"))
        print(i,digest)
        return [r["digest"] for r in manifest["layers"]]
a,b=layers(1),layers(2)
print("Differing layers",[(i,x,y) for i,(x,y) in enumerate(zip(a,b)) if x!=y])
if len(a)!=len(b):raise SystemExit("Layer counts differ")
PYEND
