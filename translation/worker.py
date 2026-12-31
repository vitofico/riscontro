"""Loopback-only translator. No credentials, full articles or reader identifiers."""
from collections import Counter, defaultdict, OrderedDict
from contextlib import suppress
from functools import lru_cache
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from queue import PriorityQueue
from threading import Thread, Lock
from urllib.request import urlopen
from zipfile import ZipFile
import json
import re
import secrets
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
CACHE = OrderedDict()  # Translation and time of last use, least recent first.
CACHE_LIMIT = 16000
CACHE_SECONDS = 86400
LOCK = Lock()
QUEUE = PriorityQueue()  # What a reader waits for sorts before background work.
QUEUE_LIMIT = 8  # Unfinished tasks of each kind.
PENDING = set()
PROCESS = secrets.token_hex(8)  # Tells the server that the memory cache is new.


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


def discard(archive):
    # Only the unpacked model is used. A shared directory may be read-only.
    with suppress(OSError):
        archive.unlink(missing_ok=True)


BUNDLES = {}


def install():
    ROOT.mkdir(exist_ok=True, parents=True)
    for line in Path(__file__).with_name("models.sha256").read_text().splitlines():
        expected, filename = line.split()
        pair = filename.split("-")[1]
        dest = ROOT / (pair + "-" + expected)
        archive = ROOT / filename
        if dest.is_dir():
            BUNDLES[pair] = dest
            discard(archive)
            continue
        legacy = ROOT / pair
        if (legacy / ("v2-" + expected)).is_file():
            BUNDLES[pair] = legacy
            continue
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
        discard(archive)


@lru_cache(maxsize=ENGINE_LIMIT)
def engine(pair):
    import ctranslate2
    import sentencepiece
    path = BUNDLES[pair]
    processor = sentencepiece.SentencePieceProcessor(model_file=str(path / "sentencepiece.model"))
    translator = ctranslate2.Translator(str(path / "model"), device="cpu", compute_type="int8",
                                       inter_threads=1, intra_threads=2)
    return processor, translator


# Acronyms that change with the language. Every other one must stay as written.
ACRONYMS = [set(group.split()) for group in (
    "NATO OTAN", "UN ONU UNO", "EU UE", "US USA EEUU", "ECB BCE EZB", "IMF FMI IWF",
    "WHO OMS", "GDP PIL PIB BIP", "AIDS SIDA",
)]
# News labels in capitals are ordinary words, not names.
LABELS = set("""LIVE DIRECT DIRECTO DIRETTA LIVEBLOG LIVETICKER TICKER VIDEO VIDEOS FOTO FOTOS PHOTO PHOTOS PODCAST
BREAKING NEWS ULTIMA HORA ULTIMORA URGENT URGENTE EILMELDUNG EIL UPDATE EXCLUSIVE EXCLUSIVA EXCLUSIF ESCLUSIVA
EXKLUSIV OPINION INTERVIEW INTERVISTA ENTREVISTA""".split())

# Word patterns for negation or refusal, condition, plan, likelihood and
# confirmation. Each language has its own set: "mai" is never in Italian and
# May in French, "plant" is a verb only in German. Patterns leave accents out,
# except for conditions, where "würde" and "wurde" differ.
MARKERS = {
    "en": (
        "not no never cannot nobody none nothing den(?:y|ies|ied|ying|ials?) reject(?:s|ed|ing|ion)? "
        "refus(?:e|es|ed|ing|al) retracts withdrew",
        "could would might conditional",
        "propos(?:e|es|ed|ing|als?) plans planned planning",
        "likely probable probably",
        "confirm(?:s|ed|ing|ation)?",
    ),
    "it": (
        "non no mai nessun[oa]? niente nulla rifiut(?:a|ano|o|are|at[oaie]) respin(?:ge|gono|gere|se|sero|t[oaie]) "
        "neg(?:a|ano|o|are|at[oaie]) smenti(?:sce|scono|re|rono|t[oaie])?",
        r"\w*(?<!c)rebbe(?:ro)?",
        "propo(?:ne|ngono|st[oaie]) progett(?:a|ano|at[oaie]) pianific(?:a|ano|at[oaie]) previsto",
        "probabil[ei] probabilmente",
        "conferm(?:a|ano|o|are|at[oaie])",
    ),
    "es": (
        "no nunca jamas ningun[oa]? nadie nada rechaz(?:an?|o|ar|aron|ad[oa]s?) (?:de)?nieg(?:an?|o) "
        "(?:de)?neg(?:o|ar|aron|ad[oa]s?) desm(?:ienten?|intio|intieron|entir|entid[oa]s?) rehus(?:an?|o|ar|aron)",
        "(?:podr|habr|deber|tendr|har|estar)[ií]an? serían?",
        "proponen? propuest[oa]s? previsto plane(?:an?|ad[oa]s?) planteado planific(?:an?|ad[oa]s?)",
        "probables? probablemente",
        "confirm(?:an?|o|ar|aron|ad[oa]s?|acion)",
    ),
    "fr": (
        "non pas jamais aucune? rien refus(?:e|es|ent|er|ee|ees)? rejet(?:te|tent|er|e|es|ee|ees)? "
        "ni(?:e|ent|er|es|ee|ees) dement(?:ent|ir|i|is|ie|ies)?",
        # Conditional endings, but not retirait, espérait or retrait.
        r"\w*(?:er|rr|[lnu]dr|evr|ttr|îtr|aur|(?<!\bt)(?<!\bret)(?<!\batt)(?<!sp|xp|dm)ir)ai(?:t|ent)",
        "propos(?:e|es|ent|er|ee|ees) propositions? envisage(?:nt)? prevu prevoi(?:t|ent) planifi(?:e|ent|ee|ees)",
        "probables? probablement",
        "confirm(?:e|es|ent|er|ee|ees|ation)",
    ),
    "de": (
        "nicht nichts nie niemals nein kein(?:e|en|em|er|es)? niemand(?:en|em)? "
        "lehn(?:t|en|te|ten) (?:abge|ab)lehn(?:t|en|te|ten) abzulehnen ablehnung (?:ver)?weiger(?:t|n|te|ten) verweigerung "
        "bestreite[nt] bestreitet bestritt(?:en)? dementier(?:t|en|te|ten) dementi (?:ge)?leugne(?:t|n|te|ten) "
        "zuruckweisen zuruckzuweisen zuruckgewiesen",
        "(?:würd|könnt|dürft|müsst|wär|hätt)en? sollten?",
        "vorgeschlagen vorschlage? geplant(?:e|en|er|es)? plan(?:t|en|te|ten)",
        "wahrscheinlich(?:e|en|er|es)?",
        "bestatig(?:t|en|te|ten|ung)",
    ),
}
# Words that carry a condition or a plan only in some sentences. They agree
# with a text that has the marker and with one that does not.
OPEN = {
    "en": ("dismiss(?:es|ed|al)? declin(?:es?|ed)", "should expected", "plan", "", ""),
    "it": ("", "", "pian[oi]", "", ""),
    "es": ("", "", "plan(?:es)?", "", ""),
    "fr": ("", "", "plans?", "", ""),
    "de": ("", "soll(?:en)?", "plane?", "", ""),
}
MARKERS, OPEN = ({lang: [re.compile("|".join(group.split()) or "(?!)") for group in groups]
                  for lang, groups in table.items()} for table in (MARKERS, OPEN))


def flags(lang, text):
    lower = unicodedata.normalize("NFC", text.lower())
    if lang == "en":
        lower = re.sub(r"n['’]t\b", " not", lower)
    if lang == "fr":
        lower = lower.replace("pas-de-calais", "")
    words = set(re.findall(r"\w+", lower))
    # "Personne" means nobody only next to "ne". Otherwise it is a person.
    if lang == "fr" and "personne" in words and words & {"ne", "n"}:
        words.add("aucun")
    # A separated German verb means rejects only with both of its parts.
    if lang == "de" and words & {"weist", "weisen", "wies", "wiesen"} and "zurück" in words:
        words.add("zuruckweisen")
    plain = {"".join(c for c in unicodedata.normalize("NFD", word) if not unicodedata.combining(c)) for word in words}
    result = []
    for index, (sure, unsure) in enumerate(zip(MARKERS[lang], OPEN[lang], strict=True)):
        forms = words if index == 1 else plain
        found = any(map(sure.fullmatch, forms))
        result.append(None if not found and any(map(unsure.fullmatch, forms)) else found)
    # The month is capitalised, the verb is not.
    if lang == "en" and re.search(r"\bmay\b", text):
        result[1] = True
    return result


def figures(text):
    """Digit groups, with 10,000 and 10 mila both read as 10000."""
    text = re.sub(r"(?<!\d)(?<!\d[.,])\d{1,3}(?:[.,'’ \u00a0\u202f]\d{3})+(?!\d)",
                  lambda m: re.sub(r"\D", "", m[0]), text)
    # Leave "10 mil millones" alone, which other languages write as 10 billion.
    text = re.sub(r"(\d)\s*(?:mila|mil|mille|tausend|thousand)\b(?!\s+mil[il])", r"\g<1>000", text, flags=re.I)
    return re.findall(r"\d+", text)


def faithful(pair, source, target):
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
    names = set(re.findall(r"\b(?:[A-Z]{3,}|[A-Z][a-z]+[A-Z]\w+)\b", source)) - LABELS
    undotted = re.sub(r"\b(?:[A-Z]\.){2,}", lambda m: m[0].replace(".", ""), target)
    for name in names:
        accepted = next((group for group in ACRONYMS if name in group), {name})
        if not any(re.search(r"\b" + word + r"\b", undotted) for word in accepted):
            return False
    known, translated = (flags(lang, text) for lang, text in zip(pair.split("_"), (source, target), strict=True))
    return (all(a is None or b is None or a == b for a, b in zip(known, translated, strict=True))
            and figures(source) == figures(target))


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
        elif faithful(pair, texts[index], value):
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


def trim(now):
    while CACHE and (len(CACHE) > CACHE_LIMIT or now - next(iter(CACHE.values()))[1] > CACHE_SECONDS):
        CACHE.popitem(last=False)


def recall(key, now):
    if key not in CACHE:
        return None
    value, _ = CACHE.pop(key)
    CACHE[key] = value, now
    return value


def overtaken():
    """Whether a reader's task waits. Only the working thread takes tasks."""
    with QUEUE.mutex:
        return bool(QUEUE.queue) and not QUEUE.queue[0][0]


def process(task, background=False):
    groups = defaultdict(list)
    for source, target, text in task:
        groups[source, target].append(text)
    failed = Counter()
    for (source, target), texts in groups.items():
        with LOCK:
            missing = [t for t in texts if cache_key((source, target, t)) not in CACHE]
        for start in range(0, len(missing), 32):
            while background and overtaken():
                run(*QUEUE.get())
            # The reader's task may have translated some of these meanwhile.
            with LOCK:
                batch = [t for t in missing[start:start + 32] if cache_key((source, target, t)) not in CACHE]
            if not batch:
                continue
            try:
                output = via_english(source, target, batch)
            except Exception as exc:
                # A broken model must not hold up the other languages.
                failed[source, target, type(exc).__name__] += 1
                continue
            with LOCK:
                now = time.monotonic()
                for text, value in zip(batch, output):
                    CACHE[cache_key((source, target, text))] = value, now
                trim(now)
    for (source, target, reason), batches in failed.items():
        print(f"Translation failed {source}_{target} {reason} batches={batches}", flush=True)


def run(background, queued, task):
    started = time.monotonic()
    try:
        process(task, background)
    finally:
        with LOCK:
            PENDING.discard((background, task))
        if os.environ.get("TRANSLATION_TIMINGS") == "1":
            print(json.dumps(dict(queue_ms=round(1000*(started-queued)),
                                  execution_ms=round(1000*(time.monotonic()-started)),
                                  engines=engine.cache_info()._asdict())), flush=True)


def work():
    while True:
        run(*QUEUE.get())


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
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
            trim(time.monotonic())
            poll=self.headers.get("X-Cache-Only")=="1"
            background=self.headers.get("X-Background")=="1"
            entry=(background, task)
            if (not poll and entry not in PENDING and sum(kind == background for kind, _ in PENDING) < QUEUE_LIMIT
                    and any(cache_key(key) not in CACHE for key in task)):
                PENDING.add(entry)
                QUEUE.put((background, time.monotonic(), task))
        deadline = time.monotonic() + (.45 if poll else 1.5)
        while time.monotonic() < deadline:
            with LOCK:
                if (all(cache_key(key) in CACHE for key in task) if poll else entry not in PENDING):
                    break
            time.sleep(.05)
        with LOCK:
            pending=entry in PENDING
            now = time.monotonic()
            body = json.dumps([recall(cache_key(key), now) for key in task], ensure_ascii=False).encode()
        self.send_response(200)
        self.send_header("X-Model-Bundle", BUNDLE)
        self.send_header("X-Process", PROCESS)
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
