"""Compare editorial-replay outputs from one capture without changing their order."""
import json
import sys
from html import escape
from pathlib import Path

from editorial_preview import PAGE


def metrics(data):
    plan = data["editorial"]
    events = {event["id"]: event for event in data["events"]}
    items = plan["items"]
    ids = {item["lead"] for item in items}
    if len(ids) != len(items) or len(items) > 5:
        raise ValueError("Duplicate or excess leads")
    members = set()
    linked = set()
    for edge in plan["connections"]:
        pair = {edge["from"], edge["to"]}
        if len(pair) != 2 or not pair <= ids:
            raise ValueError("Invalid link between leads")
        linked.update(pair)
    for item in items:
        group = set(item["members"])
        if item["lead"] not in group or members & group or not group <= events.keys():
            raise ValueError("Missing or overlapping coverage")
        members.update(group)
    targets = set()
    for item in items:
        edge = item.get("related")
        if edge:
            target = edge["to"]
            if (edge["from"] != item["lead"] or item["lead"] in linked
                    or target in members or target in targets or target not in events):
                raise ValueError("Invalid optional path")
            targets.add(target)
        if extra := item.get("continuation"):
            target = extra["to"]
            if (not edge or extra["from"] != edge["to"] or extra["topic"] != edge["topic"]
                    or not extra.get("explanation", "").strip()
                    or target in members or target in targets or target not in events):
                raise ValueError("Invalid continuation")
            targets.add(target)
    leads = [events[item["lead"]] for item in items]
    def has_comparison(event):
        check = event.get("check", {})
        other = check.get("difference") or check.get("comparison")
        passage = check.get("comparison_passage")
        return bool(other and passage and check.get("status") == "unknown"
                    and not check.get("proofs") and other != check.get("excerpt", {}).get("source")
                    and data.get("previews", {}).get(other, {}).get("text") == passage)

    return {
        "Leads": len(leads),
        data["language"].upper(): sum(e["language"] == data["language"] for e in leads),
        "Safety¹": sum(i["impact"] == "safety" or "Road safety" in i["topics"] for i in items),
        "Rated": sum(e["level"] is not None for e in leads),
        "Excerpts": sum(e.get("check", {}).get("excerpt", {}).get("source") in data.get("previews", {}) for e in leads),
        "Second passages": sum(has_comparison(e) for e in leads),
        "Links": len(plan["connections"]),
        "Paths": sum(bool(item.get("related")) for item in items),
    }


def compare(runs):
    first = runs[0][1]
    keys = ("captured", "refresh", "language", "records")
    if any(d[k] != first[k] for _, d in runs for k in keys):
        raise ValueError("Run all versions on the same captured publication and language")
    rows = [(name, metrics(data)) for name, data in runs]
    yield PAGE.replace("Automatic edition", "Edition comparison")
    yield """<style>
    table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}
    td,th{padding:10px 6px;text-align:right;border-bottom:1px solid #c7d4cb}
    th:first-child{text-align:left}
    .scroll{overflow-x:auto}li{margin:12px 0}li small{display:block;color:#42615b}
    </style><header><h1>Riscontro</h1><span>Edition comparison</span></header>"""
    stamp = escape(first["refresh"][:19].replace("T", " "))
    yield f'<p>Published {stamp} UTC · {int(first["records"]):,} input records</p>'
    yield '<div class="scroll"><table><thead><tr><th>Version</th>'
    yield from (f"<th>{escape(label)}</th>" for label in rows[0][1])
    yield "</tr></thead><tbody>"
    for name, counts in rows:
        yield f'<tr><th>{escape(name)}</th>'
        yield from (f"<td>{value}</td>" for value in counts.values())
        yield "</tr>"
    yield """</tbody></table></div>
    <p><small>¹ Includes road safety. Ratings count leads with a numeric reliability
    index. Excerpts count leads with a source passage in the reliability panel.
    Links join two leads. Paths open other stories outside the edition.</small></p>"""
    for name, data in runs:
        events = {e["id"]: e for e in data["events"]}
        yield f'<article><h2>{escape(name)}</h2><ol>'
        for item in data["editorial"]["items"]:
            lead = events[item["lead"]]
            reading = lead.get("reading") or {}
            yield f'<li>{escape(reading.get("headline") or lead["title"])}'
            if reading.get("detail"):
                yield f'<small>{escape(reading["detail"])}</small>'
            for edge in (item.get("related"), item.get("continuation")):
                if not edge:
                    continue
                if edge.get("explanation"):
                    yield f'<small>{escape(edge["explanation"])}</small>'
                target = events[edge["to"]]
                yield f'<small>{escape(edge["topic"])} → {escape(target["title"])}</small>'
            yield "</li>"
        yield '</ol></article>'
    yield "</main></html>"


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit("Usage: editorial_compare.py BEFORE.json AFTER.json [MORE.json ...]")
    inputs = [(p.stem, json.loads(p.read_text(encoding="utf-8"))) for p in map(Path, sys.argv[1:])]
    print(*compare(inputs), sep="\n")
