"""strokes.py: the lines that their scenes draw along their length, as LINES for the host to draw (`plugin_proto::LayerStrokes`).

Their plotter draws each line of a map, the beam of the vector range runs along four ridges and the comet of the blueprint drags a trail behind it by one trick of a stylesheet: a dash of a path (`stroke-dasharray`)
that slides along it (`stroke-dashoffset`). A picture cannot do that, and `stages.py` only cut each such line into a few pictures that come one after another. A layer of lines can: it holds the points of each line,
and its table of motion says, key by key, where along the lines the visible stretch BEGINS (`along`, as the share of a line's length that a dash's offset is taken back from) and how much of it shows, as their
keyframes say it of the dash. Each line is its own place in the loop (their `animation-delay`), so a hundred lines of one job are one layer.

What it reads: the elements of the scene whose class is one of `auto.lines` (`ink` and `pen` of the plotter, `trace` of the vector range, `trailRun` of the blueprint), each with the path it draws (a `<use>` of a path
of the defs, or the path itself), its colour, width and opacity, its dash and the animation that moves the dash. Elements that share one animation, one carrier above them, one colour, one width and one dash are one
layer; the carriers above (a group that sways or drifts) are laid as nodes that carry it, with the table that `parts.fill` reads for them as for any other.

Written for this plugin from the behaviour of a dash pattern and of a keyframe, and not taken from anything of theirs.
"""
import math
import re
from dataclasses import dataclass, field

import css_motion as css
import parts
import stages

# The view box as the window shows it (see `parts.py`): 1600 units across and 900 down, 50 cut above.
ACROSS, DOWN, CUT_ABOVE = parts.ACROSS, parts.DOWN, parts.CUT_ABOVE
# How far a polyline may lie from the curve it stands for, in units of the view box (a unit is 1.2 pixels of the canvas's 1920 by 1200): well under a pixel.
FLAT = 0.12
PEN_FLAT = 0.4
# How many keys a table of motion may have (the host reads 128).
MOST_KEYS = 127
# How much of the loop the jump back takes where a loop does not end as it began (`parts.SEAM`).
SEAM = 0.0001
# How finely the easing of a stretch between two keys is sampled where it is not a straight line.
PIECES = 14
# The host's own limits for the lines of one layer (`plugin_proto`).
MOST_LINES, MOST_POINTS, MOST_TOTAL = 192, 512, 8192
# A window of less than this share of a line is a dot.
DOT = 1.0e-3


@dataclass(eq=False)
class Stroked(parts.Entry):
    """A layer of lines: it has no picture, its carriers are the layers above it, and what it draws is `lines`."""
    width: float = 0.0  # a share of the canvas's height
    color: tuple = (0, 0, 0)
    window: float = 0.0  # how much of a line shows at once, as a share of its length
    at_rest: float = 0.0  # where the visible stretch begins when the scene stands still
    lines: list = field(default_factory=list)  # [(points as a flat list of shares of the canvas's width and height, phase, opacity)]
    table: str = ""  # the `motion` of the layer, as the manifest says it
    note: str = ""
    kind: str = "sway"
    first_leaf: int = 0  # where the first of its lines comes in the document, which is where it lies among the pictures

    def is_node(self):
        return True


# ---- reading --------------------------------------------------------------------------------------------------------------------------------------

def inherited(el, name, default=None):
    """What the element says of a presentation property: its style, its attribute, then what is above it."""
    while el is not None:
        if name in el.decls:
            return el.decls[name]
        if el.raw.get(name) is not None:
            return el.raw.get(name)
        el = el.parent
    return default


def number_of(text, default=0.0):
    found = re.match(r"\s*(-?\d*\.?\d+(?:e-?\d+)?)", str(text)) if text is not None else None
    return float(found.group(1)) if found else default


def color_of(text):
    text = (text or "").strip()
    if re.fullmatch(r"#[0-9a-fA-F]{3}", text):
        text = "#" + "".join(ch * 2 for ch in text[1:])
    if not re.fullmatch(r"#[0-9a-fA-F]{6}", text):
        raise ValueError(f"strokes.py: the colour {text!r} is not a #rrggbb")
    return tuple(int(text[at:at + 2], 16) for at in (1, 3, 5))


def simplified(points, tolerance=FLAT):
    """Douglas and Peucker: the points of a polyline with the ones dropped that the line between their neighbours passes within `tolerance` of."""
    if len(points) < 3:
        return list(points)
    keep, work = {0, len(points) - 1}, [(0, len(points) - 1)]
    while work:
        first, last = work.pop()
        (x0, y0), (x1, y1) = points[first], points[last]
        length = math.hypot(x1 - x0, y1 - y0)
        worst, where = 0.0, None
        for index in range(first + 1, last):
            x, y = points[index]
            gap = math.hypot(x - x0, y - y0) if length == 0 else abs((x1 - x0) * (y0 - y) - (x0 - x) * (y1 - y0)) / length
            if gap > worst:
                worst, where = gap, index
        if where is not None and worst > tolerance:
            keep.add(where)
            work.extend([(first, where), (where, last)])
    return [points[index] for index in sorted(keep)]


def shares_of(points):
    """A line's points as the flat list of shares of the canvas that the host reads, to a ten-thousandth."""
    out = []
    for x, y in points:
        out.extend([round(x / ACROSS, 4), round((y - CUT_ABOVE) / DOWN, 4)])
    return out


def dash_of(pattern, offset, length):
    """Where the visible stretch of a line begins and how long it is, both as shares of the line's length: a pattern of one dash and its gap (`1 2`), or of a dash of nothing, a gap, the dash and a gap (`0 g d 3`), the
    pattern starting `offset` into itself. None where the pattern has more than one dash that shows."""
    sizes = list(pattern)
    if len(sizes) % 2:
        sizes = sizes * 2
    shown = [(at, size) for at, size in enumerate(sizes) if at % 2 == 0 and size > 0]
    if len(shown) != 1:
        return None
    at, size = shown[0]
    before = sum(sizes[:at])
    return (before - offset) / length, size / length


def bezier(x1, y1, x2, y2):
    """The easing `cubic-bezier(x1, y1, x2, y2)` as a function from the share of the time to the share of the way."""
    def at(t, a, b):
        return 3 * a * (1 - t) ** 2 * t + 3 * b * (1 - t) * t ** 2 + t ** 3

    def easing(u):
        if u <= 0:
            return 0.0
        if u >= 1:
            return 1.0
        low, high = 0.0, 1.0
        for _ in range(40):
            middle = (low + high) / 2
            if at(middle, x1, x2) < u:
                low = middle
            else:
                high = middle
        return at((low + high) / 2, y1, y2)
    return easing


def timing_of(text):
    """The easing of an animation as a function of the share of the time between two stops."""
    text = (text or "linear").strip()
    named = {"linear": (0, 0, 1, 1), "ease": (.25, .1, .25, 1), "ease-in": (.42, 0, 1, 1), "ease-out": (0, 0, .58, 1), "ease-in-out": (.42, 0, .58, 1)}
    if text in named:
        values = named[text]
    else:
        found = re.fullmatch(r"cubic-bezier\(\s*([-\d.]+)\s*,\s*([-\d.]+)\s*,\s*([-\d.]+)\s*,\s*([-\d.]+)\s*\)", text)
        if not found:
            raise ValueError(f"strokes.py: the timing function {text!r} is not read")
        values = tuple(float(v) for v in found.groups())
    return (lambda u: u) if values == (0, 0, 1, 1) else bezier(*values)


def keys_of(stops, anim, base_offset, length, base_opacity, p0):
    """The keys of a layer's table from the stops of a dash's keyframes: (at, along, opacity or None). The dash offset and the opacity are each taken between the stops that name it, as a stylesheet does, and the
    stretch between two stops is sampled where its easing is not a straight line (the table is linear)."""
    easing = timing_of(anim["timing"])
    ats = sorted({0.0, 1.0} | {at for at, _ in stops})
    named_offset = any("stroke-dashoffset" in decl for _, decl in stops)
    named_opacity = any("opacity" in decl for _, decl in stops)

    def along_at(at):
        offset = stages.value_at(stops, "stroke-dashoffset", at, base_offset) if named_offset else base_offset
        return (p0 - offset) / length

    def opacity_at(at):
        return stages.value_at(stops, "opacity", at, base_opacity) if named_opacity else None

    keys = []
    straight = easing(0.5) == 0.5
    for first, last in zip(ats, ats[1:]):
        pieces = 1 if straight else PIECES
        for step in range(pieces):
            share = step / pieces
            at = first + (last - first) * share
            # An easing acts on the whole stretch between two stops: where the stops differ in a property, it is that property that is eased.
            u = easing(share)
            a0, a1 = along_at(first), along_at(last)
            o0, o1 = opacity_at(first), opacity_at(last)
            keys.append((at, a0 + (a1 - a0) * u, None if o0 is None else o0 + (o1 - o0) * u))
    keys.append((1.0, along_at(1.0), opacity_at(1.0)))
    return keys


def thinned(keys, most=MOST_KEYS):
    """The keys with the ones that matter least dropped until `most` are left (the key nearest what lies between its neighbours goes first)."""
    keys = list(keys)

    def miss(a, b, c):
        u = (b[0] - a[0]) / (c[0] - a[0]) if c[0] > a[0] else 0.0
        cost = abs(b[1] - (a[1] + (c[1] - a[1]) * u))
        if a[2] is not None and b[2] is not None and c[2] is not None:
            cost += abs(b[2] - (a[2] + (c[2] - a[2]) * u))
        return cost

    while len(keys) > most:
        worst = min(range(1, len(keys) - 1), key=lambda i: miss(keys[i - 1], keys[i], keys[i + 1]))
        del keys[worst]
    # Keys that lie on one straight line between their neighbours say nothing.
    kept = [keys[0]]
    for at in range(1, len(keys) - 1):
        if miss(kept[-1], keys[at], keys[at + 1]) > 1e-4:
            kept.append(keys[at])
    kept.append(keys[-1])
    return kept


def closed(keys, rest):
    """The keys with the jump where a loop does not end as it began (the host refuses a loop whose ends differ in opacity): the loop BEGINS as it ended (its first key says the last key's opacity) and takes on the
    first key's within a hair of its start, as a stylesheet jumps from the last stop of a loop to the first of the next."""
    first, last = keys[0], keys[-1]
    opacity = lambda key: rest if key[2] is None else key[2]  # noqa: E731
    if abs(opacity(first) - opacity(last)) <= 1e-5:
        return keys
    after = SEAM
    if len(keys) > 1 and after >= keys[1][0]:
        after = keys[1][0] / 2
    return [(0.0, first[1], last[2]), (after, first[1], first[2])] + keys[1:]


def number(value, places=5):
    text = f"{value:.{places}f}".rstrip("0").rstrip(".")
    return text if text not in ("", "-0") else "0"


def table_of(period, keys, rest):
    """The `motion` of a layer as the manifest has it."""
    keys = closed(thinned(keys), rest)
    rows = []
    for at, along, opacity in keys:
        text = f"at = {number(at, 4)}"
        if along:
            text += f", along = {number(along, 4)}"
        if opacity is not None:
            text += f", opacity = {number(opacity, 3)}"
        rows.append("{ " + text + " }")
    return "{ " + f'period = {number(period, 2)}, ease = "linear", keys = [ ' + ", ".join(rows) + " ] }", len(keys)


# ---- collecting -----------------------------------------------------------------------------------------------------------------------------------

def sources_of(auto, els, raw_root):
    """The elements that draw lines in this scene, each with the points it draws, in document order."""
    paths = {node.get("id"): node.get("d") for node in raw_root.iter() if node.get("id") and node.get("d")}
    found = []
    for el in els:
        if el.tag not in ("use", "path") or not (set(el.raw.get("class", "").split()) & set(auto.lines)):
            continue
        d = el.raw.get("d") if el.tag == "path" else paths.get((el.raw.get("{http://www.w3.org/1999/xlink}href") or el.raw.get("href") or "")[1:])
        if not d:
            continue
        found.append((el, d))
    return found


def ancestors_of(el):
    """The elements above it that have an animation that is played, the outermost first."""
    chain = []
    above = el.parent
    while above is not None:
        if above.track is not None and above.live:
            chain.append(above)
        above = above.parent
    return list(reversed(chain))


def compile_lines(auto, els, raw_root, frames):
    """The layers of lines of a scene: [Stroked] and the carriers above them (`parts.Entry` nodes), in the order that they are to be laid, each carrier before what it carries, none of them filled yet."""
    groups = {}
    order = []
    for el, d in sources_of(auto, els, raw_root):
        anims = css.animations_of(el.decls)
        anim = anims[0] if anims else None
        if anim is not None:
            # A timing function that has commas in it (`cubic-bezier(.3,.1,.7,.9)`) is split where a list of animations is, so it is read again from the declarations.
            found = re.search(r"cubic-bezier\([^)]*\)", el.decls.get("animation-timing-function", "") + " " + el.decls.get("animation", ""))
            if found:
                anim = {**anim, "timing": found.group(0)}
        pattern = [float(n) for n in re.findall(r"[\d.]+", str(inherited(el, "stroke-dasharray", "1 0")))]
        length = number_of(el.raw.get("pathLength"), 1.0) or 1.0
        offset = number_of(inherited(el, "stroke-dashoffset", 0.0), 0.0)
        shown = dash_of(pattern, offset, length)
        if shown is None:
            print(f"strokes.py: {auto.id}: the line {el.raw.get('id') or el.raw.get('class')} has a dash pattern that is not read: {pattern}")
            continue
        at_rest, window = shown
        base_opacity = number_of(el.decls.get("opacity", el.raw.get("opacity")), 1.0)
        color = color_of(inherited(el, "stroke"))
        width = number_of(inherited(el, "stroke-width", 1.0), 1.0) / DOWN
        carriers = tuple(id(above) for above in ancestors_of(el))
        key = (carriers, anim["name"] if anim else None, anim["duration"] if anim else 0.0, color, round(width, 6), round(window, 6), round(at_rest, 6), round(base_opacity, 4), tuple(pattern))
        if key not in groups:
            groups[key] = {"el": el, "anim": anim, "pattern": pattern, "length": length, "offset": offset, "window": window, "rest": at_rest, "opacity": base_opacity, "color": color, "width": width, "lines": [], "carriers": ancestors_of(el), "first": el.leaf}
            order.append(key)
        # A pen is a dot nine pixels wide: its line may lie further from the curve than the ink's, which is a hair wide (and the pen's line is the ink's line again, so the manifest saves half).
        points = shares_of(simplified(stages.points_of(d), PEN_FLAT if window < DOT else FLAT))
        phase = 0.0
        if anim and anim["delay"] < 0:
            period = anim["duration"] * (2.0 if anim["direction"] in ("alternate", "alternate-reverse") else 1.0)
            phase = round(((-anim["delay"]) % period) / period, 5)
        elif anim and anim["delay"] > 0:
            raise ValueError(f"strokes.py: {auto.id}: a line that waits {anim['delay']} s before its first loop is not read")
        stroke_opacity = number_of(el.raw.get("stroke-opacity", el.decls.get("stroke-opacity")), 1.0)
        groups[key]["lines"].append((points, phase, round(stroke_opacity, 3)))
    nodes = {}
    out = []
    for key in order:
        group = groups[key]
        parent = None
        for above in group["carriers"]:
            if id(above) not in nodes:
                node = parts.Entry(above.top, above, parent, track=above.track, depth=parts.depth_of(auto, above.top), individual="individual" in above.track.family and "transform" not in above.track.family)
                nodes[id(above)] = node
                out.append(node)
            parent = nodes[id(above)]
        el, anim = group["el"], group["anim"]
        total = sum(len(points) // 2 for points, _, _ in group["lines"])
        if len(group["lines"]) > MOST_LINES or total > MOST_TOTAL or any(len(points) // 2 > MOST_POINTS for points, _, _ in group["lines"]):
            raise ValueError(f"strokes.py: {auto.id}: a layer of {len(group['lines'])} lines and {total} points is over what the host reads ({MOST_LINES}, {MOST_TOTAL}, {MOST_POINTS})")
        stroked = Stroked(el.top, el, parent, depth=parts.depth_of(auto, el.top), rest=group["opacity"], width=group["width"], color=group["color"], window=group["window"], at_rest=group["rest"], lines=group["lines"], keeps_rest=True)
        if anim is not None and anim["name"] in frames:
            keys = keys_of(frames[anim["name"]], anim, group["offset"], group["length"], group["opacity"], _p0(group["pattern"]))
            stroked.table, count = table_of(anim["duration"] * (2.0 if anim["direction"] in ("alternate", "alternate-reverse") else 1.0), keys, group["opacity"])
            stroked.note = f"{anim['name']} {number(anim['duration'], 0)} s, {len(group['lines'])} lines, {count} keys"
        stroked.first_leaf = group["first"]
        out.append(stroked)
    return out


def _p0(pattern):
    """How far into the pattern the dash that shows begins."""
    sizes = list(pattern)
    if len(sizes) % 2:
        sizes = sizes * 2
    for at, size in enumerate(sizes):
        if at % 2 == 0 and size > 0:
            return sum(sizes[:at])
    return 0.0


# ---- writing --------------------------------------------------------------------------------------------------------------------------------------

def layer_toml(scene_id, entries, ent, answer_line):
    """One `[[backgrounds.layers]]` of lines. The keys of the layer come before its `[backgrounds.layers.strokes]` table, which takes every key after it."""
    text = "[[backgrounds.layers]]\n"
    text += f"# part: {ent.name} kind: {ent.kind}\n"
    text += 'picture = ""\n'
    text += f"depth = {ent.depth}\n"
    if abs(ent.rest - 1.0) > 1e-9:
        text += f"opacity = {number(ent.rest, 3)}\n"
    if ent.parent is not None:
        text += f"follows = {parts.index_of(entries, ent.parent)}\n"
    if ent.table:
        text += f"motion = {ent.table}\n"
    if answer_line:
        text += answer_line + "\n"
    text += "[backgrounds.layers.strokes]\n"
    text += f"width = {number(ent.width, 6)}\ncolor = [{ent.color[0]}, {ent.color[1]}, {ent.color[2]}]\n"
    text += f"window = {number(ent.window, 5)}\n"
    if ent.at_rest:
        text += f"at_rest = {number(ent.at_rest, 4)}\n"
    for points, phase, opacity in ent.lines:
        text += "[[backgrounds.layers.strokes.lines]]\n"
        text += "points = [" + ", ".join(number(value, 4) for value in points) + "]\n"
        if phase:
            text += f"phase = {number(phase, 5)}\n"
        if abs(opacity - 1.0) > 1e-9:
            text += f"opacity = {number(opacity, 3)}\n"
    return text


def name_of(ent, at):
    """The name of a layer of lines: its number and what its lines are."""
    word = re.sub(r"[^a-z0-9]+", "-", (ent.el.raw.get("class", "").split() or ["lines"])[0].lower()).strip("-")
    return f"{at:02d}-lines-{word}"


def laid_among(entries, extras):
    """The layers of lines laid among the picture layers in the order of the document: each layer of lines (with its carriers just before it) goes after the last picture layer whose first drawing element comes
    before its first line, so that a ridge nearer than the one that a beam runs along covers the beam where it stands in front, as it does in their drawing."""
    out = list(entries)
    groups, current = [], []
    for ent in extras:
        current.append(ent)
        if isinstance(ent, Stroked):
            groups.append(current)
            current = []
    for group in sorted(groups, key=lambda group: group[-1].first_leaf):
        first = group[-1].first_leaf
        at = 0
        for index, ent in enumerate(out):
            if ent.leaves and min(ent.leaves) < first:
                at = index + 1
        out[at:at] = group
    # Two layers of lines under one carrier may land in different places (the carrier came with the first of them): a carrier has no picture, so it moves to just before its first follower.
    moved = True
    while moved:
        moved = False
        place = {id(ent): at for at, ent in enumerate(out)}
        for ent in out:
            holder = ent.parent
            if holder is not None and place[id(holder)] > place[id(ent)]:
                out.remove(holder)
                out.insert(out.index(ent), holder)
                moved = True
                break
    return out
