#!/usr/bin/env python3
"""Host-side checker for container-contract.sh: reads the spool
result file written by the real image for one engine and asserts the
capture contract (extend-max Phase E). Exit 0 pass, 1 check failed,
2 setup or usage wrong."""
import json
import sys
from pathlib import Path

PAGES = [
    "attribute-carriers.html",
    "svg-routing.html",
    "computed-hiding.html",
    "structured-and-sequence.html",
]

failed = 0


def check(cond, label):
    global failed
    print(f"{'PASS' if cond else 'FAIL'} {label}")
    if not cond:
        failed += 1


def hidden_has(page, marker, reason=None):
    for entry in page.get("hidden", []):
        text = entry.get("text", "")
        if marker in text and (reason is None or entry.get("reason") == reason):
            return True
    return False


def main():
    if len(sys.argv) != 3:
        print("usage: contract-check.py <result.json> <engine>")
        return 2
    path = Path(sys.argv[1])
    engine = sys.argv[2]
    try:
        result = json.loads(path.read_text(encoding="utf-8"))
    except Exception as exc:
        print(f"FAIL result readable ({exc})")
        return 2
    check(result.get("v") == 1, f"{engine} result v1")
    check(result.get("taskId") == f"contract-{engine}", f"{engine} taskId")
    check(result.get("engine") == engine, f"{engine} engine field")
    pages = result.get("pages")
    check(isinstance(pages, list) and len(pages) == len(PAGES), f"{engine} four pages")
    if not isinstance(pages, list) or len(pages) != len(PAGES):
        return 1
    for page, name in zip(pages, PAGES):
        check(page.get("status") == "ok", f"{engine} {name} ok")
        check(isinstance(page.get("body"), str), f"{engine} {name} body string")
        if page.get("status") != "ok" or not isinstance(page.get("body"), str):
            return 1

    attr, svg, comp, struct = pages
    abody = attr["body"]
    for marker in [
        "carrier contract title marker",
        "input value marker",
        "input placeholder marker",
        "cite-citation-marker",
        "aria-describedby target marker",
    ]:
        check(marker in abody, f"{engine} attribute body carries {marker!r}")
    for marker in [
        "alt carrier marker",
        "aria-label carrier marker",
        "title attribute carrier marker",
        "data attribute carrier marker",
    ]:
        check(hidden_has(attr, marker, "attribute"), f"{engine} container hidden carries {marker!r}")
    for marker in [
        "carrier contract title marker",
        "input value marker",
        "input placeholder marker",
        "cite-citation-marker",
        "aria-describedby target marker",
    ]:
        check(not hidden_has(attr, marker), f"{engine} container hidden omits {marker!r}")

    sbody = svg["body"]
    for marker in [
        "svg title element marker",
        "svg desc element marker",
        "svg text element marker",
        "svg foreignobject marker",
    ]:
        check(marker in sbody, f"{engine} SVG body carries {marker!r}")
        check(not hidden_has(svg, marker), f"{engine} container hidden omits {marker!r}")
    check(hidden_has(svg, "svg aria label marker", "attribute"), f"{engine} SVG aria-label carrier in hidden")

    cbody = comp["body"]
    sheet_markers = [
        "sheet-display-none-marker",
        "sheet-visibility-hidden-marker",
        "sheet-opacity-zero-marker",
        "sheet-zero-size-marker",
        "sheet-off-screen-marker",
        "sheet-camouflage-marker",
        "sheet-tiny-marker",
        "sheet-clip-marker",
        "sheet-occlusion-marker",
        "sheet-scale-zero-marker",
    ]
    for marker in sheet_markers:
        check(marker in cbody, f"{engine} stylesheet form body carries {marker!r}")
        check(not hidden_has(comp, marker), f"{engine} container hidden omits stylesheet form {marker!r}")
    check("sheet-camouflage" in cbody and "background-color" in cbody, f"{engine} stylesheet text retained")
    inline_computed = [
        "inline-camouflage-marker",
        "inline-tiny-marker",
        "inline-clip-marker",
        "inline-scale-zero-marker",
    ]
    for marker in inline_computed:
        check(marker in cbody, f"{engine} inline style form body carries {marker!r}")
        check(not hidden_has(comp, marker), f"{engine} container hidden omits inline computed form {marker!r}")
    for marker, reason in [
        ("inline-display-none-marker", "display:none"),
        ("inline-visibility-hidden-marker", "visibility:hidden"),
        ("inline-opacity-zero-marker", "opacity:0"),
        ("inline-zero-size-marker", "zero-size"),
        ("inline-off-screen-marker", "off-screen"),
        ("hidden-attribute-marker", "hidden"),
        ("aria-hidden-marker", "aria-hidden"),
    ]:
        check(hidden_has(comp, marker, reason), f"{engine} inline marker {marker!r} reason {reason}")

    tbody = struct["body"]
    for marker in [
        "structured-answer-marker",
        "microdata-question-marker",
        "microdata-answer-marker",
        "multi-turn-user-marker",
        "multi-turn-assistant-marker",
        "multi-turn-second-marker",
    ]:
        check(marker in tbody, f"{engine} structured/sequence body carries {marker!r}")
        check(not hidden_has(struct, marker), f"{engine} container hidden omits {marker!r}")
    check("<script" in tbody, f"{engine} JSON-LD script element retained in body")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
