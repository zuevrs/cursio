"""Their block clouds drift under a mask that stays where it is, and a picture that is moved takes its own mask with it.

In `teletext-clouds` each cloud is a strip of cells inside `<g mask="url(#fade)">` that steps along (`driftA` and `driftB`: fourteen steps of twenty units over 112 seconds, and back again, from 140 units to the left of where it lies
at rest to 140 to the right), and the mask lies over the canvas: it shows a cloud near the two sides of the sky and fades it out towards the middle. A layer that was drawn at rest and then moved had the part of the strip that
lay in the window at rest, so the part that steps in from outside never showed: at the start, where the strip stands 140 units to the right of rest, the left hump of the cloud was missing.

So the cells of each strip are drawn once for each of the fourteen places it stands at, with the mask as it lies over the canvas, and each copy shows for the eight seconds that the strip stands there: a change of opacity, which
a layer plays, in the same cycle and at the same time of it as their drift. What travels along a strip (the blocks that light up, the puffs) stays in the group that drifts, which is now outside the mask: these lie at the sides of
the sky, where the mask lets everything through.
"""
import copy
import sys
import xml.etree.ElementTree as ET

SVG = "http://www.w3.org/2000/svg"
# `steps(14)` of `driftA` and `driftB`, the units from the left end of the drift to the right end, the seconds of one way, and their `-112s`.
STEPS, SPAN, ONE_WAY, DELAY = 14, 280.0, 112.0, 112.0
CYCLE = 2 * ONE_WAY
# Where the strip lies at rest, which is where the copy that shows when a window asks for less motion stands.
REST = STEPS // 2


def place(k):
    """The units that the strip is moved by at its k-th place, from 0 at the left end of the drift."""
    return -SPAN / 2 + k * SPAN / STEPS


def stretches(k):
    """The seconds of the cycle in which a strip that drifts as theirs does stands at its k-th place: going one way, the k-th eighth of the 112 seconds, and coming back, the same place from the other end (the place
    after the last one, the 140 units at the end, is stood at for no time at all, at the turn)."""
    step = ONE_WAY / STEPS
    spans = sorted([(k * step, (k + 1) * step), (CYCLE - (k + 1) * step, CYCLE - k * step)])
    merged = []
    for start, end in spans:
        if merged and start <= merged[-1][1] + 1e-9:
            merged[-1] = (merged[-1][0], max(merged[-1][1], end))
        else:
            merged.append((start, end))
    return merged


def keyframes(k):
    """Their `@keyframes` for the k-th copy: opaque in its stretches, clear in the others, each change at its moment (the `steps(1)` of the rule holds a value to the next stop)."""
    merged = stretches(k)
    stops = [(0.0, 1 if merged[0][0] <= 1e-9 else 0)]
    for start, end in merged:
        if start > 1e-9:
            stops.append((start / CYCLE * 100.0, 1))
        if end < CYCLE - 1e-9:
            stops.append((end / CYCLE * 100.0, 0))
    stops.append((100.0, 1 if merged[-1][1] >= CYCLE - 1e-9 else 0))
    body = "".join(f"{percent:.7f}%{{opacity:{value}}}" for percent, value in stops)
    return f"@keyframes bcp{k}{{{body}}}"


def rules():
    """The stylesheet of the copies: clear until their time comes, and the one at the rest place shows when nothing moves."""
    out = []
    for k in range(STEPS):
        out.append(f".bcp{k}{{opacity:{1 if k == REST else 0};animation:bcp{k} {CYCLE:g}s steps(1) -{DELAY:g}s infinite}}")
        out.append(keyframes(k))
    return "\n".join(out) + "\n"


def under_fixed_mask(svg):
    """Their SVG with each drifting strip of a masked group cut into the copies that show one after another, under the mask, and what travels along it left in the group that drifts, outside the mask."""
    ET.register_namespace("", SVG)
    ET.register_namespace("xlink", "http://www.w3.org/1999/xlink")
    root = ET.fromstring(svg)
    q = lambda name: f"{{{SVG}}}{name}"
    masked = [kid for kid in root if kid.get("mask")]
    if len(masked) != 1:
        sys.exit(f"fixed_mask.py: {len(masked)} children of the sky have a mask, and the cut was made for one")
    mask = masked[0]
    drifts = [kid for kid in mask if kid.tag == q("g") and ("driftA" in kid.get("style", "") or "driftB" in kid.get("style", ""))]
    if len(drifts) != 2:
        sys.exit(f"fixed_mask.py: the masked group has {len(drifts)} strips that drift, and the cut was made for two")
    left = []
    for drift in drifts:
        bodies = [kid for kid in drift if kid.tag == q("path") and "class" not in kid.attrib]
        if not bodies:
            sys.exit("fixed_mask.py: a strip that drifts has no cells of its own")
        for body in bodies:
            drift.remove(body)
        mask.remove(drift)
        left.append(drift)
        for k in range(STEPS):
            copy_of = ET.SubElement(mask, q("g"), {"class": f"bcp{k}", "transform": f"translate({place(k):g} 0)"})
            for body in bodies:
                copy_of.append(copy.deepcopy(body))
    after = list(root).index(mask) + 1
    for offset, drift in enumerate(left):
        root.insert(after + offset, drift)
    sheet = next(kid for kid in root if kid.tag == q("style"))
    sheet.text = (sheet.text or "") + "\n" + rules()
    return ET.tostring(root, encoding="unicode")


def prepare(scene_id, svg):
    """What the drawing of a scene is cut from: their SVG as it is, but for the scenes whose parts drift under a mask."""
    return under_fixed_mask(svg) if scene_id == "block-clouds" else svg
