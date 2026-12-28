"""Loopback-only translator. No credentials, full articles or reader identifiers."""
from collections import defaultdict, OrderedDict
from functools import lru_cache
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from queue import Queue, Full
from threading import Thread, Lock
from urllib.request import urlopen
from zipfile import ZipFile
import json
import re
import os
import shutil
import sys
import time
import unicodedata
from tempfile import TemporaryDirectory

ROOT = Path(os.environ.get("MODEL_DIR", "/models"))
LANGUAGES = {"en", "es", "de", "fr", "it"}
ENGINE_LIMIT = int(os.environ.get("TRANSLATION_ENGINES", "2"))
if not 1 <= ENGINE_LIMIT <= 8:
    raise ValueError("TRANSLATION_ENGINES must be between 1 and 8")
BUNDLE = sha256(Path(__file__).with_name("models.sha256").read_bytes()).hexdigest()
CACHE = OrderedDict()
LAST_CLEAR = time.monotonic()
LOCK = Lock()
QUEUE = Queue(maxsize=8)
PENDING = set()


def unpack(archive, dest):
    # Paths are immutable per bundle. Never overwrite the live model.
    with TemporaryDirectory(dir=dest.parent) as tmp:
        stage = Path(tmp)
        (stage / "model").mkdir()
        with ZipFile(archive) as model:
            for file in model.namelist():
                relative = file.partition("/")[2]
                if relative in ("sentencepiece.model", "model/model.bin", "model/config.json",
                                "model/shared_vocabulary.txt", "model/shared_vocabulary.json"):
                    with model.open(file) as src, (stage / relative).open("wb") as out:
                        shutil.copyfileobj(src, out)
        for required in ("sentencepiece.model", "model/model.bin", "model/config.json"):
            if not (stage / required).stat().st_size:
                raise ValueError("Incomplete translation model")
        stage.rename(dest)


BUNDLES = {}


def install():
    ROOT.mkdir(exist_ok=True, parents=True)
    for line in Path(__file__).with_name("models.sha256").read_text().splitlines():
        expected, filename = line.split()
        pair = filename.split("-")[1]
        dest = ROOT / (pair + "-" + expected)
        if dest.is_dir():
            BUNDLES[pair] = dest
            continue
        legacy = ROOT / pair
        if (legacy / ("v2-" + expected)).is_file():
            BUNDLES[pair] = legacy
            continue
        archive = ROOT / filename
        if not archive.is_file():
            with urlopen("https://argos-net.com/v1/" + filename, timeout=90) as response:
                with archive.with_suffix(".part").open("wb") as out:
                    shutil.copyfileobj(response, out)
            archive.with_suffix(".part").replace(archive)
        with archive.open("rb") as stream:
            digest = sha256()
            for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                digest.update(chunk)
        if digest.hexdigest() != expected:
            archive.unlink()
            raise ValueError("Unexpected translation package " + pair)
        unpack(archive, dest)
        BUNDLES[pair] = dest


@lru_cache(maxsize=ENGINE_LIMIT)
def engine(pair):
    import ctranslate2
    import sentencepiece
    path = BUNDLES[pair]
    processor = sentencepiece.SentencePieceProcessor(model_file=str(path / "sentencepiece.model"))
    translator = ctranslate2.Translator(str(path / "model"), device="cpu", compute_type="int8",
                                       inter_threads=1, intra_threads=2)
    return processor, translator


def faithful(source, target):
    # Each supported language uses Latin script. Preserve other alphabets in
    # source names and quotes, but reject letters introduced by either model.
    if "<unk>" in target or any(
        c not in source and (c in "⁇�" or (c.isalpha() and not unicodedata.name(c, "").startswith("LATIN ")))
        for c in set(target) if not c.isascii()
    ):
        return False
    if re.search(r"\bhousing bill\b",source,re.I) and re.search(r"\b(fatturato|conto|fattura)\b",target,re.I):
        return False
    if re.search(r"\bbus routes\b",source,re.I) and re.search(r"\bautobus\b",target,re.I) and not re.search(r"\b(linee|percorsi|tratte|rutas|trayectos|lignes|itinéraires)\b",target,re.I):
        return False
    # Reject uncertain pivots before their errors propagate to the next leg.
    # Limit multiword preservation to recognizable brand suffixes. A pivot
    # can title-case ordinary words, such as Municipal Council Votes Bill.
    proper = re.findall(r"\b(?:[A-ZÀ-ÖØ-Þ][a-zà-öø-ÿ]{2,}\s+){1,3}(?:Robotics|Technologies|Systems|Motors|Airlines|Pharmaceuticals|Holdings|Software|Industries|Laboratories|Logistics|Networks|Biotech|Aerospace|Energy|Telecom|Semiconductors)\b",source)
    for name in proper:
        name = re.sub(r"^(The|Les|Die|Der|Das|Una|Los|Las)\s+", "", name)
        if " " in name and not re.search(r"\b"+re.escape(name)+r"\b", target):
            return False
    names = re.findall(r"\b(?:[A-Z]{3,}|[A-Z][a-z]+[A-Z]\w+)\b", source)
    if any(name not in target.split() and not re.search(r"\b" + name + r"\b", target) for name in names):
        return False
    markers = (
        "not never denies denied rejected refuses refused denying denial retracts withdrew nicht nie abgelehnt bestreitet dementiert non mai negato nega smentisce respinto no nunca nego niega desmiente rechazado pas jamais refuse dement nie dementi dementent dementieren bestritten dementita smentito negato deniega desmintio",
        "could would conditional potrebbe sarebbe podria podrian pourraient pourrait serait",
        "proposed proposes proposal proposing plans planned planning propone proposto proposta propuesto propuesta proponen previsto planea planteado vorgeschlagen vorschlag geplant plant propose proposition envisage prevu prevoit",
        "likely probable wahrscheinlich probabile probabilmente probablemente probablement",
        "confirmed confermato confermata confirmado confirmada confirme confirmee bestatigt",
    )
    def flags(text):
        words = set(re.findall(r"\w+", "".join(c for c in unicodedata.normalize("NFD", text.lower())
                                                if not unicodedata.combining(c))))
        modal=bool(words.intersection({"might","podria","pourrait"})) or bool(re.search(r"\b(?:may|würde|würden|könnte|könnten)\b",text))
        result=[bool(words.intersection(group.split())) for group in markers]
        result[1]=result[1] or modal
        return result
    return flags(source) == flags(target) and re.findall(r"\d+", source) == re.findall(r"\d+", target)


def prepare(pair, text):
    if pair != "en_it":
        return text
    text = re.sub(r"\bstudent-backed (professor|candidate)\b", r"\1 supported by students", text, flags=re.I)
    text = re.sub(r"""(\b['"‘“]?precision['"’”]?) strike against\b""", r"\1 attack against", text, flags=re.I)
    return re.sub(r"\blandslide win\b", "decisive victory", text, flags=re.I)


def uncertain(pair, source, target):
    if pair == "es_en":
        return bool(re.search(r"\bque no (?:irán|asistirán|acudirán|participarán)\b", source, re.I)
                    and re.search(r"\bnot to\b", target, re.I))
    if pair == "en_it":
        if re.search(r"\bstudent-backed\b", source, re.I) and not re.search(
                r"\b(?:sostenut|appoggiat)\w* (?:dagli|da|dai) studenti\b", target, re.I):
            return True
        if re.search(r"\bstrikes?\b", source, re.I) and re.search(
                r"\b(?:missiles?|bombs?|explosions?|military|warships?|drones?|precision|airspace|unprovoked|attacks?|strikes? (?:on|against)|defend itself)\b", source, re.I):
            if re.search(r"\bprecision\b.{0,2} strike against\b", source, re.I) and not re.search(
                    r"\b(?:attacc|colp|raid|bombard)\w*", target, re.I):
                return True
            return bool(re.search(r"\bscioper\w*", target, re.I))
    return False


def translate(pair, texts, beam=1):
    # Some models turn a spaced headline divider into unrelated words.
    # Translate its parts in the same batch, keeping the resulting headline
    # together for the next language. Bound expansion for punctuation-heavy text.
    if not any("|" in text for text in texts):
        return translate_parts(pair, texts, beam)
    groups = [re.split(r"(?<=\S)\s+\|\s+(?=\S)", text) if text.count("|") <= 3 else [text]
              for text in texts]
    output = iter(translate_parts(pair, [part for group in groups for part in group], beam))
    result = []
    for group in groups:
        parts = [next(output) for _ in group]
        result.append(" — ".join(parts) if all(parts) else "")
    return result


def translate_parts(pair, texts, beam):
    processor, translator = engine(pair)
    # Keep a standalone leading pictogram out of SentencePiece's unknown token.
    prefixes = [m[0] if (m := re.match(r"[\U0001F300-\U0001FAFF]\ufe0f?\s+(?=\S)", text)) else ""
                for text in texts]
    tokens = [processor.encode(prepare(pair, text[len(prefix):]), out_type=str)
              for text, prefix in zip(texts, prefixes, strict=True)]
    order = sorted(range(len(tokens)), key=lambda i: len(tokens[i]))
    predictions = translator.translate_batch([tokens[i] for i in order], beam_size=beam, max_batch_size=16,
                                             max_decoding_length=200, repetition_penalty=1.1)
    decoded = [processor.decode(pred.hypotheses[0]).replace("▁", " ").strip()
            if len(pred.hypotheses[0]) < 200 else "" for pred in predictions]
    restored = [""] * len(texts)
    retry = []
    for index, value in zip(order, decoded, strict=True):
        if uncertain(pair, texts[index], value):
            # One bounded second pass for ambiguous negation. A failed
            # retry leaves the original visible, including on the next leg.
            if pair == "es_en" and beam == 1 and len(retry) < 2:
                retry.append(index)
        elif faithful(texts[index], value):
            restored[index] = prefixes[index] + value if value else ""
    if retry:
        alternatives = translate_parts(pair, [texts[i] for i in retry], beam=5)
        for index, value in zip(retry, alternatives, strict=True):
            restored[index] = value
    return restored


def cache_key(entry):
    return (BUNDLE, *entry)


def via_english(source, target, batch):
    pivot = translate(source + "_en", batch) if source != "en" else batch
    if target == "en" or not any(pivot):
        return pivot
    translated = iter(translate("en_" + target, [v for v in pivot if v]))
    return [next(translated) if v else "" for v in pivot]


def work():
    while True:
        queued, task = QUEUE.get()
        started = time.monotonic()
        try:
            groups = defaultdict(list)
            for source, target, text in task:
                groups[source, target].append(text)
            for (source, target), texts in groups.items():
                with LOCK:
                    missing = [t for t in texts if cache_key((source, target, t)) not in CACHE]
                for start in range(0, len(missing), 32):
                    batch = missing[start:start + 32]
                    output = via_english(source, target, batch)
                    with LOCK:
                        for text, value in zip(batch, output):
                            CACHE[cache_key((source, target, text))] = value
                            if len(CACHE) > 16000:
                                CACHE.popitem(last=False)
        except Exception as exc:
            print("Translation failed", type(exc).__name__, flush=True)
        finally:
            with LOCK:
                PENDING.discard(task)
            if os.environ.get("TRANSLATION_TIMINGS") == "1":
                print(json.dumps(dict(queue_ms=round(1000*(started-queued)),
                                      execution_ms=round(1000*(time.monotonic()-started)),
                                      engines=engine.cache_info()._asdict())), flush=True)
            QUEUE.task_done()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        global LAST_CLEAR
        try:
            self.connection.settimeout(3)
            size = int(self.headers["Content-Length"])
            if self.path != "/" or not 1 <= size <= 3_000_000:
                raise ValueError()
            rows = json.loads(self.rfile.read(size))
            if not isinstance(rows, list) or len(rows) > 5000:
                raise ValueError()
            task = tuple((s, t, text) for s, t, text in rows
                         if s in LANGUAGES and t in LANGUAGES and s != t
                         and isinstance(text, str) and 0 < len(text) <= 1024)
            if len(task) != len(rows):
                raise ValueError()
        except (ValueError, KeyError, TypeError):
            self.send_error(400)
            return
        with LOCK:
            if time.monotonic() - LAST_CLEAR > 86400:
                CACHE.clear()
                LAST_CLEAR = time.monotonic()
            poll=self.headers.get("X-Cache-Only")=="1"
            if not poll and task not in PENDING and any(cache_key(key) not in CACHE for key in task):
                try:
                    QUEUE.put_nowait((time.monotonic(), task))
                    PENDING.add(task)
                except Full:
                    pass
        deadline = time.monotonic() + (.45 if poll else 1.5)
        while time.monotonic() < deadline:
            with LOCK:
                if (all(cache_key(key) in CACHE for key in task) if poll else task not in PENDING):
                    break
            time.sleep(.05)
        with LOCK:
            pending=task in PENDING
            body = json.dumps([CACHE.get(cache_key(key)) for key in task], ensure_ascii=False).encode()
        self.send_response(200)
        self.send_header("X-Model-Bundle", BUNDLE)
        if pending:
            self.send_header("X-Pending","1")
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    install()
    for pair, path in BUNDLES.items():
        if not (path / "sentencepiece.model").is_file() or not (path / "model/model.bin").is_file():
            raise RuntimeError("Unavailable translation route " + pair)
    prewarm = os.environ.get("TRANSLATION_PREWARM")
    if prewarm:
        if prewarm not in BUNDLES:
            raise ValueError("Unavailable TRANSLATION_PREWARM route")
        engine(prewarm)
    if "--test" in sys.argv:
        for code in sorted(LANGUAGES - {"en"}):
            result = translate("en_" + code, ["The city council approved the new housing plan."])
            print(code, result, translate(code + "_en", result))
    else:
        Thread(target=work, daemon=True).start()
        print("Local translation ready", flush=True)
        ThreadingHTTPServer(("127.0.0.1", 53941), Handler).serve_forever()
