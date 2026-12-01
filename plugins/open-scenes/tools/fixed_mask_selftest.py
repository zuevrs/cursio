#!/usr/bin/env python3
"""The red test of `fixed_mask`: the copies of a strip that drifts under a fixed mask show one at a time, the one that their `steps(14)` drift stands at, at every moment of the 224 seconds, and the cut keeps what travels.

    python3 fixed_mask_selftest.py        (no arguments; prints `ok` and exits 0, or says which case is wrong and exits 1)
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fixed_mask as fm


def opacity_at(k, c):
    """What the keyframes of the k-th copy say at second c of the cycle: the value of the last stop at or before it (`steps(1)` holds a value to the next stop)."""
    body = re.search(r"@keyframes bcp%d\{(.*)\}" % k, fm.rules()).group(1)
    stops = [(float(p), int(v)) for p, v in re.findall(r"([0-9.]+)%\{opacity:([01])\}", body)]
    value = stops[0][1]
    for percent, stop_value in stops:
        if percent / 100.0 * fm.CYCLE <= c + 1e-9:
            value = stop_value
    return value


def theirs(c):
    """The place that their `driftA` stands at second c of its 224: `steps(14)` jump-end over 112 s, and back again (the reverse way is stepped from its own end: the place after the last one is held for no time)."""
    if c < fm.ONE_WAY:
        return min(int(14 * c / fm.ONE_WAY), 13)
    return min(int(14 * (1 - (c - fm.ONE_WAY) / fm.ONE_WAY)), 13)


def check(case, ok):
    if not ok:
        print(f"WRONG: {case}")
        sys.exit(1)


# One copy shows at every moment, and it is the one that theirs stands at (the middle of each stretch of 8 seconds, so that no step is on an edge).
for tenth in range(0, 2240, 5):
    c = tenth / 10.0 + 0.0123
    shown = [k for k in range(fm.STEPS) if opacity_at(k, c) == 1]
    check(f"second {c:.2f}: copies shown {shown}, theirs stands at {theirs(c)}", shown == [theirs(c)])

# The copy that lies at rest is the middle one, with no shift, and the shifts run from the left end of the drift to the one before the right end.
check("the rest copy stands at no shift", fm.place(fm.REST) == 0.0)
check("the first copy is 140 units to the left", fm.place(0) == -140.0)
check("the last copy is 120 units to the right (140 is held for no time)", fm.place(fm.STEPS - 1) == 120.0)

# The ends of the cycle: the first copy is shown at 0 and at 224 (it is where the drift turns round), the last is shown through the turn at 112.
check("copy 0 is shown at both ends of the cycle", opacity_at(0, 0.0) == 1 and opacity_at(0, 223.9) == 1)
check("copy 13 is shown through the turn", opacity_at(13, 111.9) == 1 and opacity_at(13, 112.1) == 1 and opacity_at(13, 103.9) == 0 and opacity_at(13, 120.1) == 0)
check("the stretches of a middle copy are two and do not touch", len(fm.stretches(5)) == 2)
check("the stretches of the last copy are one, eight seconds each way", fm.stretches(13) == [(104.0, 120.0)])

# The cut of a small sheet: two strips under one mask, each with five cells and a group that travels.
SVG = "http://www.w3.org/2000/svg"
text = f"""<svg xmlns="{SVG}" viewBox="0 0 1600 1000"><style>.a{{x:1}}</style><defs/><rect width="1600" height="1000"/>
<g mask="url(#fade)"><g style="animation:driftA 112s steps(14) -112s infinite alternate"><path d="M0 0h20v20H0z"/><path d="M20 0h20v20H20z"/><g class="travel"><path class="travel" d="M0 0h2v2H0z"/></g></g>
<g style="animation:driftB 112s steps(14) -112s infinite alternate"><path d="M0 40h20v20H0z"/><g class="puff"><path class="puff" d="M0 0h2v2H0z"/></g></g></g><rect width="1" height="1"/></svg>"""
root = ET.fromstring(fm.under_fixed_mask(text))
q = lambda name: f"{{{SVG}}}{name}"
kids = list(root)
mask = next(kid for kid in kids if kid.get("mask"))
copies = [kid for kid in mask if "bcp" in kid.get("class", "")]
check("fourteen copies a strip under the mask", len(copies) == 28)
check("the first strip's copies hold its two cells each", all(len(list(copy)) == 2 for copy in copies[:14]) and all(len(list(copy)) == 1 for copy in copies[14:]))
check("no strip that drifts stays under the mask", not [kid for kid in mask if "drift" in kid.get("style", "")])
drifting = [kid for kid in kids if "drift" in kid.get("style", "")]
check("the strips that drift are siblings after the mask, outside it", len(drifting) == 2 and kids.index(drifting[0]) == kids.index(mask) + 1)
check("what travels stays in them", [len(list(drift)) for drift in drifting] == [1, 1])
check("the sky has two more children than it had (five), the strips that left the mask", len(kids) == 5 + 2)
check("the rules are in the stylesheet", ".bcp13{" in next(kid for kid in kids if kid.tag == q("style")).text)
print("ok")
