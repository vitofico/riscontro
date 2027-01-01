"""Render the exact output of editorial-replay without rescoring or rewriting it."""
import json
import sys
from html import escape
from pathlib import Path
from urllib.parse import urlsplit


PAGE = """<!doctype html>
<html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="no-referrer">
<title>Riscontro · Automatic edition</title>
<style>
*{box-sizing:border-box}
body{margin:0;background:#fbf9f2;color:#172f2c;font:15px/1.45 system-ui,sans-serif}
main{max-width:760px;margin:auto;padding:24px clamp(15px,4vw,36px);overflow-wrap:anywhere}
header,summary,.meta,footer{display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap}
h1,h2{font-family:Georgia,serif;letter-spacing:-.03em;margin:0;text-wrap:pretty}
h1{font-size:34px}
h1:before{content:"";display:inline-block;width:19px;height:22px;background:#087568;
box-shadow:-7px 0 #f76d41;margin:0 10px 0 7px;transform:skewY(-12deg)}
header{border-bottom:2px solid;padding-bottom:14px}
header span,footer,.meta{font-size:12px;color:#49635b}
article{padding:17px 0;border-bottom:1px solid #c7d4cb}
h2{font-size:clamp(21px,3.8vw,26px);font-weight:500;line-height:1.15;margin:7px 0}
article:first-of-type h2{font-weight:bold;font-size:clamp(27px,5vw,36px)}
.meta b{letter-spacing:.08em;text-transform:uppercase;color:#006859}
summary{cursor:pointer;min-height:34px;color:#42615b;font-size:13px}
summary b{font-weight:600;color:#006859}
summary b:after{content:" ＋"}
details[open] summary b:after{content:" −"}
section{padding:12px 16px;background:#eff2eb;border-radius:12px}
section p{font-size:13px;margin:2px 0 10px}
a{color:#006859;text-underline-offset:3px}
section a,section div{display:block;color:#193e37;padding:10px 0;border-top:1px solid #c7d4cb}
section small{display:block;color:#466960;margin-bottom:3px}
.connection{display:inline-flex;align-items:center;color:#974321;font-size:14px;min-height:34px}
.connection:before,.branch summary:before{content:"";width:8px;height:8px;background:#b14a27;border-radius:50%;margin-right:8px}
.branch summary{justify-content:flex-start;gap:0;color:#974321;font-weight:600}
.branch summary:after{content:"＋";margin-left:7px}
.branch[open] summary:after{content:"−"}
.branch section{background:#f4ede3}
blockquote{font:17px/1.4 Georgia,serif;border-left:3px solid #087568;margin:8px 0;padding-left:12px}
footer{padding-top:15px}
@media(pointer:coarse){summary{min-height:44px}}
</style><main>"""


def source_link(source):
    url = source["url"]
    label = escape(source["outlet"]) + " · " + escape(source["language"].upper())
    text = f'<small>{label}</small>{escape(source["title"])}'
    try:
        parsed = urlsplit(url)
        if parsed.scheme in ("https", "http") and parsed.hostname:
            return f'<a href="{escape(url)}" target="_blank" rel="noopener noreferrer">{text}</a>'
    except ValueError:
        pass
    return f"<div>{text}</div>"


def number(n, label):
    return f"{n} {label}" + ("s" if n != 1 else "")


def render(data):
    index = data["editorial"]
    stamp = escape(data["captured"][:16].replace("T", " "))
    events = {e["id"]: e for e in data["events"]}
    order = {item["lead"]: i for i, item in enumerate(index["items"], 1)}
    yield PAGE
    yield f'<header><h1>Riscontro</h1><span>Automatic edition · {stamp} UTC</span></header>'
    for item in index["items"]:
        lead = item["lead"]
        event = events[lead]
        i = order[lead]
        language = escape(event["language"])
        ids = [lead] + [ref for ref in item["members"] if ref != lead]
        sources = [s for ref in ids for s in events[ref]["sources"]]
        outlets = len({s["outlet"] for s in sources})
        status = event["status"]
        rating = (str(event["level"]) + "/5" if status in ("scored","documented") and event["level"]
                  else "Unrated" if status == "unknown" else status.capitalize())
        imprint = next((s["outlet"] for s in event["sources"] if s["title"] == event["title"]), None)
        byline = escape(imprint) if imprint else " · ".join(map(escape, item["topics"]))
        yield f'<article id="event-{i}"><div class="meta"><b>{i:02}　{byline}</b><span>{language.upper()}</span></div>'
        reading = event.get("reading") or {}
        headline = reading.get("headline") or event["title"]
        yield f'<h2 lang="{language}">{escape(headline)}</h2>'
        if reading.get("detail"):
            yield f'<p lang="{language}">{escape(reading["detail"])}</p>'
        for line in index["connections"]:
            if lead in (line["from"], line["to"]):
                other = line["to"] if lead == line["from"] else line["from"]
                yield f'<a class="connection" href="#event-{order[other]}">{escape(line["topic"])} → {order[other]:02}</a>'
        yield f'<details><summary><span>{number(len(sources),"report")} · {number(outlets,"outlet")}</span><b>Reliability · {escape(rating)}</b></summary>'
        yield '<section>'
        check = event.get("check", {})
        if check.get("fact") and check["fact"] not in (event["title"], headline):
            yield f'<p>Claim checked</p><blockquote>{escape(check["fact"])}</blockquote>'
        excerpt = check.get("excerpt", {})
        preview = data.get("previews", {}).get(excerpt.get("source"))
        reason = (preview and excerpt.get("reason")) or check.get("reason")
        if check.get("difference"):
            reason = "The outlets report different death tolls. Publication times alone cannot establish the latest count."
        if reading.get("detail") and event["level"]:
            yield "<p>The score applies only to the headline above.</p>"
        if reason:
            yield f'<p>{escape(reason)}</p>'
        if preview:
            label = "Supporting passage" if check.get("proofs") else "Source excerpt"
            yield f'<p>{label} · {escape(preview["outlet"])} · {escape(preview["language"].upper())}</p><blockquote lang="{escape(preview["language"])}">{escape(preview["text"])}</blockquote>'
            if not any(s.get("id") == excerpt["source"] for s in sources):
                yield source_link(preview)
        comparison = check.get("difference") or check.get("comparison")
        other = data.get("previews", {}).get(comparison)
        if (status == "unknown" and not check.get("proofs") and other and comparison != excerpt.get("source")
                and check.get("comparison_passage") and other["text"] == check["comparison_passage"]):
            yield (f'<p>Compare the reporting · {escape(other["outlet"])} · {escape(other["language"].upper())}</p>'
                   f'<blockquote lang="{escape(other["language"])}">{escape(other["text"])}</blockquote>')
            if not any(s.get("id") == comparison for s in sources):
                yield source_link(other)
        for proof in check.get("proofs", []):
            source = next((s for s in sources if s.get("id") == proof["source"]), None)
            if source:
                yield f'<p>{escape(source["outlet"])}</p><blockquote>{escape(proof["passage"])}</blockquote>'
        yield '<p>The index applies to the lead claim. Reports below include related coverage.</p>'
        for source in sources:
            if not check.get("difference") and not check.get("comparison_passage") and check.get("comparison") and source.get("id") == check["comparison"]:
                yield "<small>Compare the wording</small>"
            yield source_link(source)
        yield '</section></details>'
        if line := item.get("related"):
            yield f'<details class="branch"><summary>Explore · {escape(line["topic"])}</summary><section>'
            for edge in (line, item.get("continuation")):
                if not edge:
                    continue
                if edge.get("explanation"):
                    yield f'<p>{escape(edge["explanation"])}</p>'
                yield from map(source_link, events[edge["to"]]["sources"])
            yield '</section></details>'
        yield '</article>'
    paths = sum(bool(i.get("related")) for i in index["items"])
    yield (f'<footer><span>{index["candidates"]} candidates · {number(len(order),"event")} selected</span>'
           f'<span>{number(len(index["connections"]),"link")} within the edition · {number(paths,"optional path")}</span></footer></main></html>')


if __name__ == "__main__":
    print(*render(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))), sep=chr(10))
