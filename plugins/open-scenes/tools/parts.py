"""parts.py: a scene of theirs cut into the PARTS that move, each a picture of its own with its own track, and the ones that belong to another carried by it (`render_open_scenes.py` calls it for a scene
that `auto_scenes.py` lists).

Their scenes are an SVG whose elements carry animations (`animation: swayWide 19s ease-in-out -3s infinite alternate`), often one inside another: a branch that sways carries a stem that flexes
that carries a leaf that stirs. The older tables here cut such a scene by hand into a handful of layers that each shift as a whole. This reads the stylesheet and the tree instead, and for each element that
has an animation of the kinds a table can play (a shift, a turn, a growth, a shear, how much of it shows) makes a layer of its own: the element's drawing elements are the layer's picture, cut to the
box that they fill, and the layer follows the layer of the animated element above it, so that a flipper goes where the turtle goes and strokes on top. A layer is a picture or, where an element only carries
what is inside it, a node with no picture (`plugin_proto::PluginBackgroundLayer`).

What it does, in order:
  1. Reads the raw SVG (the stylesheet with its keyframes) and the settled one (what the first frame of the window draws) side by side, element by element.
  2. For each element reads what it animates (`css_motion.py`) and turns each key into a pose relative to how the settled drawing has the element at rest (a keyframe replaces the element's own
     transform, so the pose is the keyframe's matrix after the inverse of the rest one), in the coordinates of the canvas, about the element's `transform-origin`.
  3. Lays the drawing elements out in document order, so that the order of layers is the order of the picture: the leaves under one animated element, up to the next animated one, are one layer.
  4. Where a scene has more layers than the host reads, or more pixels, drops the animations that would be seen least (a small thing that moves a little) until it fits: what is dropped stays where it
     lies at rest, in the layer above it.
  5. Draws each layer, with the opacity of every animated element above it taken out of the drawing (the layers carry it), at the pixels it fills and no more, and says where that is.
"""
import io
import math
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field
from typing import Optional

from PIL import Image

import css_motion as css

IDENTITY = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)

# The canvas, in pixels: the whole view box of their scenes (1600 by 1000 units) at 1.2 pixels to a unit, so 1.6 across for each unit down, as their `slice` lays it over a window of any shape.
CANVAS = (1920, 1200)
# The pixels (of the canvas's 1920 by 1200) that a part may be drawn on: half the canvas's size beyond each side, which is what a frame may reach (`LayerFrame`).
FAR = (-960, -600, 2880, 1800)
# The first look at where a part lies is drawn this many times smaller.
COARSE = 8
# What is kept round a part beyond the pixels that it fills, for the soft edge of a stroke.
PAD = 12
# What the host reads of a scene (`plugin_proto`): layers, keys of a table, the pixels of all the pictures, the bytes of them.
MOST_LAYERS, MOST_KEYS, MOST_PIXELS, MOST_BYTES = 96, 128, 25_000_000, 8 * 1024 * 1024
# The view box, whole: 1600 units across and 1000 down, none cut above, drawn at 1.2 pixels to a unit. (Until the pack of 2026-12-01 the canvas was the 1920 by 1080 that a window of 16:9 shows of it, with 50 units cut
# above and below, so every window that was not 16:9 saw it nearer than theirs does: a window of 1.7 saw 5% too near, one of 1.6 or taller 11%.)
ACROSS, DOWN, CUT_ABOVE, PIXELS = 1600.0, 1000.0, 0.0, 1.2


# ---- matrices -------------------------------------------------------------------------------------------------------------------------------------

def apply(m, x, y):
    return m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]


def invert(m):
    det = m[0] * m[3] - m[1] * m[2]
    if abs(det) < 1e-12:
        return None
    a, b, c, d = m[3] / det, -m[1] / det, -m[2] / det, m[0] / det
    return (a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5]))


def numbers(text):
    return [float(word) for word in re.findall(r"-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?", text)]


def matrix_of(text):
    """The matrix of a `transform` written as an attribute or as CSS (translate, scale, rotate with or without a centre, skewX, skewY, matrix); None where something else stands in it."""
    m = IDENTITY
    for name, args in re.findall(r"([a-zA-Z]+)\s*\(([^)]*)\)", text or ""):
        n = numbers(args)
        if name == "translate" and n:
            step = (1.0, 0.0, 0.0, 1.0, n[0], n[1] if len(n) > 1 else 0.0)
        elif name == "translateX" and n:
            step = (1.0, 0.0, 0.0, 1.0, n[0], 0.0)
        elif name == "translateY" and n:
            step = (1.0, 0.0, 0.0, 1.0, 0.0, n[0])
        elif name == "scale" and n:
            step = (n[0], 0.0, 0.0, n[1] if len(n) > 1 else n[0], 0.0, 0.0)
        elif name == "scaleX" and n:
            step = (n[0], 0.0, 0.0, 1.0, 0.0, 0.0)
        elif name == "scaleY" and n:
            step = (1.0, 0.0, 0.0, n[0], 0.0, 0.0)
        elif name == "rotate" and n:
            c, s = math.cos(math.radians(n[0])), math.sin(math.radians(n[0]))
            step = (c, s, -s, c, 0.0, 0.0)
            if len(n) == 3:
                step = css.multiply(css.multiply((1.0, 0.0, 0.0, 1.0, n[1], n[2]), step), (1.0, 0.0, 0.0, 1.0, -n[1], -n[2]))
        elif name == "skewX" and n:
            step = (1.0, 0.0, math.tan(math.radians(n[0])), 1.0, 0.0, 0.0)
        elif name == "skewY" and n:
            step = (1.0, math.tan(math.radians(n[0])), 0.0, 1.0, 0.0, 0.0)
        elif name == "matrix" and len(n) == 6:
            step = tuple(n)
        else:
            return None
        m = css.multiply(m, step)
    return m


def about(m, origin):
    """The matrix `m` about the point `origin`: the point stays where it is."""
    return css.multiply(css.multiply((1.0, 0.0, 0.0, 1.0, origin[0], origin[1]), m), (1.0, 0.0, 0.0, 1.0, -origin[0], -origin[1]))


def origin_of(text):
    """`transform-origin` as a point in units of the view box (percentages are taken of the 1600 by 1000 that it is); the default is the corner, as it is for an element of an SVG."""
    words = (text or "0 0").replace(",", " ").split()
    if len(words) == 1:
        words.append("50%")
    if words[0] in ("top", "bottom") or words[1] in ("left", "right"):
        words[0], words[1] = words[1], words[0]

    def one(word, whole):
        if word.endswith("%"):
            return float(word[:-1]) / 100.0 * whole
        if word in ("left", "top"):
            return 0.0
        if word == "center":
            return whole / 2.0
        if word in ("right", "bottom"):
            return whole
        return float(re.sub(r"px$", "", word))

    return one(words[0], 1600.0), one(words[1], 1000.0)


def matrix_attr(m):
    return "matrix(" + " ".join(f"{value:.6g}" for value in m) + ")"


def baked(e, root):
    """The transforms that the stylesheet or the style of an element gives it, set on the element as the attribute that rsvg-convert reads: it takes `transform` in CSS only without units and without `translateX`, `rotate(-143deg)` and
    the like, and so draws the turtle of Night Reef, the coral and the turtle of Honu Lagoon and the comet of Blueprint where they are not (their stylesheets put them in place with units). Each is turned, about its
    `transform-origin`, into a matrix, and the declarations are taken out so that nothing is done twice."""
    sheet = stylesheet(root)
    rules = css.rules_of(sheet)

    def visit(node, stack, place):
        here = stack + [(e.local(node.tag), set(node.get("class", "").split()), node.get("id"), place)]
        decls = css.cascade(rules, here, node.get("style", ""))
        if "transform" in decls or ("transform-origin" in decls and node.get("transform")):
            m = matrix_of(decls.get("transform", node.get("transform", "")))
            if m is not None:
                node.set("transform", matrix_attr(about(m, origin_of(decls.get("transform-origin")))))
        for at, child in enumerate(node):
            visit(child, here, (at + 1, len(node)))

    visit(root, [], (1, 1))
    strip = re.compile(r"(?<![\w-])transform(?:-origin)?\s*:[^;}\"]*;?")
    for node in root.iter():
        if e.local(node.tag) == "style" and node.text:
            node.text = strip.sub("", node.text)
        elif node.get("style"):
            node.set("style", strip.sub("", node.get("style")))
    return root


# ---- the elements ---------------------------------------------------------------------------------------------------------------------------------

@dataclass(eq=False)
class El:
    """One element of the tree, as it is in the raw SVG (the stylesheet with its animations) and in the settled one (what is drawn), and what its animation comes to."""
    n: int
    tag: str
    raw: object
    drawn: object
    parent: Optional["El"]
    top: int
    kids: list = field(default_factory=list)
    leaf: Optional[int] = None  # its number among the drawing elements, where it draws
    decls: dict = field(default_factory=dict)  # what the stylesheet and the style of the raw element say of it
    base: dict = field(default_factory=dict)  # the same of the settled one: how it lies at rest
    custom: dict = field(default_factory=dict)  # the custom properties it has, its own and those of everything above it
    origin: tuple = (0.0, 0.0)
    own: tuple = IDENTITY  # its own transform at rest, about its origin
    ctm: tuple = IDENTITY  # the transforms of everything above it and its own, at rest
    track: Optional[css.Track] = None
    live: bool = False  # whether its animation is played (it is not where the budget dropped it)
    lost: list = field(default_factory=list)  # animations of it that a table cannot play
    entry: object = None
    more: list = field(default_factory=list)  # the other animations that go on it together with `track` (a fall and a sway are two, one on `transform` and one on `translate`): each is a carrier inside the one before
    tail: object = None  # the layer of the last of those: what is under the element hangs on it
    merged_into: Optional["El"] = None  # the sibling whose layer carries this one too (the pieces of a trail that go in a few carriers)

    def label(self):
        classes = self.raw.get("class", "").split()
        return classes[0] if classes else self.tag


@dataclass(eq=False)
class Entry:
    """A layer: the picture that holds the drawing elements `leaves` (none for a node), the layer it follows, and its own table."""
    top: int
    el: Optional[El] = None  # the element whose animation this layer plays
    parent: Optional["Entry"] = None
    leaves: list = field(default_factory=list)
    track: Optional[css.Track] = None
    name: str = ""
    rest: float = 1.0
    keys: Optional[list] = None  # (at, x, y, opacity or None, rotate, scale or None, skew) with the shifts in units of the view box
    pivot: Optional[tuple] = None  # units of the view box
    individual: bool = False  # its table is of the properties `translate`, `rotate` and `scale`, which lie outside the element's own transform
    reach: float = 0.0  # how far in pixels this layer, and what it follows, goes from where it lies at rest
    image: object = None
    box: Optional[tuple] = None  # the pixels it fills, on the 1920 by 1200 of the canvas: (left, top, right, bottom)
    depth: float = 0.5
    area: int = 0
    lost: list = field(default_factory=list)
    keeps_rest: bool = False  # a layer of lines says its own rest opacity: a pen is hidden until its animation shows it, and `fill` leaves that as it is

    def is_node(self):
        return not self.leaves


# ---- reading the tree -----------------------------------------------------------------------------------------------------------------------------

def stylesheet(root):
    return "".join((node.text or "") for node in root.iter() if node.tag.rsplit("}", 1)[-1] == "style")


def build(e, raw_root, drawn_root, skip, nested=()):
    """The elements of the two trees, in the order of the document, with what each animates. Returns (elements, the top-level ones)."""
    raw_css, drawn_css = stylesheet(raw_root), stylesheet(drawn_root)
    frames = css.keyframes_of(raw_css)
    raw_rules, drawn_rules = css.rules_of(raw_css), css.rules_of(drawn_css)
    els = []

    def visit(raw, drawn, parent, top, stack, custom, place=(0, 0)):
        tag = e.local(raw.tag)
        if e.local(drawn.tag) != tag or len(raw) != len(drawn):
            sys.exit(f"parts.py: the raw and the settled SVG differ at <{tag}> (element {len(els)}): {len(raw)} children against {len(drawn)}")
        el = El(len(els), tag, raw, drawn, parent, top)
        els.append(el)
        here = stack + [(tag, set(raw.get("class", "").split()), raw.get("id"), place)]
        el.decls = css.cascade(raw_rules, here, raw.get("style", ""))
        el.base = css.cascade(drawn_rules, here, drawn.get("style", ""))
        el.custom = dict(custom)
        el.custom.update({key: value for key, value in el.decls.items() if key.startswith("--")})
        el.origin = origin_of(el.base.get("transform-origin") or el.decls.get("transform-origin"))
        own = matrix_of(el.base.get("transform", drawn.get("transform", "")))
        el.own = about(own, el.origin) if own is not None else IDENTITY
        el.ctm = css.multiply(parent.ctm, el.own) if parent else el.own
        if own is None:
            el.lost.append("a transform that is not read")
        if tag in e.LEAVES:
            el.leaf = int(drawn.get("data-leaf"))
        else:
            for at, (raw_child, drawn_child) in enumerate(zip(raw, drawn)):
                if e.local(raw_child.tag) in e.KEEP:
                    continue
                kid = visit(raw_child, drawn_child, el, top, here, el.custom, (at + 1, len(raw)))
                el.kids.append(kid)
        anims = css.animations_of(el.decls)
        tracks = []
        for anim in anims:
            if anim["name"] in skip:
                continue
            track = css.track_of(frames, anim, el.custom)
            if track is None or not varies(track):
                if track is None and anim["name"] in frames:
                    el.lost.append(anim["name"])
                continue
            tracks.append(track)
        if len(tracks) > 1:
            # Animations of one property go as the last one says; those of different properties go together, each in a carrier of its own.
            kept = []
            for track in tracks:
                el.lost.extend(other.name for other in kept if other.family & track.family)
                kept = [other for other in kept if not other.family & track.family] + [track]
            tracks = kept
        el.track = tracks[0] if tracks else None
        el.more = tracks[1:]
        el.live = el.track is not None
        return el

    tops = []
    for at, (raw_child, drawn_child) in enumerate(zip(raw_root, drawn_root)):
        if e.local(raw_child.tag) in e.KEEP:
            continue
        here = [(e.local(raw_root.tag), set(raw_root.get("class", "").split()), raw_root.get("id"), (1, 1))]
        tops.append(visit(raw_child, drawn_child, None, at, here, {}, (at + 1, len(raw_root))))
    # What a scene says is not played where it is inside something that is played (the glow along the edge of a creature's shell) is let be.
    for el in els:
        if el.track is not None and el.track.name in nested:
            above = el.parent
            while above is not None and above.track is None:
                above = above.parent
            if above is not None:
                el.track, el.live = None, False
    return els, tops


def varies(track):
    """Whether the keys of a track differ from one another in anything that is played."""
    first = track.keys[0]
    for key in track.keys[1:]:
        if abs(key[1] - first[1]) > 1e-6 or abs(key[2] - first[2]) > 1e-6 or abs(key[4] - first[4]) > 1e-6 or abs(key[6] - first[6]) > 1e-6:
            return True
        if abs((1.0 if key[8] is None else key[8]) - (1.0 if first[8] is None else first[8])) > 1e-6:
            return True
        if abs((1.0 if key[5] is None else key[5]) - (1.0 if first[5] is None else first[5])) > 1e-6:
            return True
        if key[3] is not None and first[3] is not None and abs(key[3] - first[3]) > 1e-6:
            return True
        if (key[3] is None) != (first[3] is None):
            return True
    return False


def base_opacity(el, prop):
    """How much of the element shows at rest, by the property that its animation moves."""
    value = el.base.get(prop, el.drawn.get(prop))
    try:
        return float(value) if value is not None else 1.0
    except ValueError:
        return 1.0


def poses(el, track, individual=False):
    """The keys of the element's table, relative to how it lies at rest and in the coordinates of the canvas, the shifts in units of the view box; and the pivot, in the same units, where a key turns, grows or
    shears. None for the keys where the transform is not one that this reads."""
    parent_ctm = el.parent.ctm if el.parent else IDENTITY
    flip = -1.0 if parent_ctm[0] * parent_ctm[3] - parent_ctm[1] * parent_ctm[2] < 0 else 1.0
    base = IDENTITY if individual else matrix_of(el.base.get("transform", el.drawn.get("transform", "")))
    inverse = invert(base) if base is not None else None
    angle_b = math.degrees(math.atan2(base[1], base[0])) if base is not None else 0.0
    scale_b = math.hypot(base[0], base[1]) if base is not None else 1.0
    out = []
    turns = False
    for at, dx, dy, opacity, rotate, scale, skew, moves, down in track.keys:
        if not moves or inverse is None:
            out.append((at, 0.0, 0.0, opacity, 0.0, None, 0.0, None))
            continue
        c, s = math.cos(math.radians(rotate)), math.sin(math.radians(rotate))
        grown = 1.0 if scale is None else scale
        deep = 1.0 if down is None else down
        k = math.tan(math.radians(skew))
        # The turn, then the shear, then the growth (down more than across by `deep`), as the window composes them (`plugin_scenes::nest::local_of`): R * K * S.
        linear = (c * grown, s * grown, (c * k - s) * grown * deep, (s * k + c) * grown * deep)
        key = (linear[0], linear[1], linear[2], linear[3], dx, dy)
        d = css.multiply(key, inverse)
        # What the parents above turn and stretch the shift by, as it is at rest.
        x = parent_ctm[0] * d[4] + parent_ctm[2] * d[5]
        y = parent_ctm[1] * d[4] + parent_ctm[3] * d[5]
        turn = (rotate - angle_b) * flip
        growth = grown / scale_b
        shear = skew * flip
        if abs(turn) > 1e-6 or abs(growth - 1.0) > 1e-6 or abs(shear) > 1e-6 or abs(deep - 1.0) > 1e-6:
            turns = True
        out.append((at, x, y, opacity, turn, None if abs(growth - 1.0) < 1e-9 else growth, shear, None if abs(deep - 1.0) < 1e-9 else deep))
    pivot = apply(parent_ctm, *el.origin) if turns else None
    return out, pivot


# ---- laying the layers out ------------------------------------------------------------------------------------------------------------------------

def depth_of(auto, top):
    for (low, high), depth in auto.depths:
        if low <= top <= high:
            return depth
    return 0.5


def plan_trails(auto, tops):
    """Where a scene says that the pieces of one creature that follow one path a little apart (the segments of a koi, each a few seconds behind the one before it) go in a few carriers, the run of
    siblings that play one animation is cut into as many pieces as the scene says and each piece is carried by the one in its middle."""
    def close(run):
        # One creature is where the phases go on by about the same step; a jump of them is where the next creature begins.
        steps = sorted((b.track.phase - a.track.phase) % 1.0 for a, b in zip(run, run[1:]))
        usual = steps[len(steps) // 2] if steps else 0.0
        creatures, here = [], [run[0]]
        for a, b in zip(run, run[1:]):
            if (b.track.phase - a.track.phase) % 1.0 > max(usual * 2.5, 1e-4):
                creatures.append(here)
                here = []
            here.append(b)
        creatures.append(here)
        count = auto.trails[run[0].track.name]
        for creature in creatures:
            if len(creature) <= count:
                continue
            size = math.ceil(len(creature) / count)
            for start in range(0, len(creature), size):
                chunk = creature[start:start + size]
                keeper = chunk[len(chunk) // 2]
                for member in chunk:
                    if member is not keeper:
                        member.merged_into = keeper

    def plan(kids):
        run = []
        for kid in kids:
            trail = kid.live and kid.track.name in auto.trails
            if run and not (trail and kid.track.name == run[0].track.name):
                close(run)
                run = []
            if trail:
                run.append(kid)
        if run:
            close(run)
        for kid in kids:
            plan(kid.kids)

    if auto.trails:
        plan(tops)


def lay_out(auto, tops):
    """The layers, in the order of the picture. Every element that has a live animation is a layer that carries what is under it; the leaves under it, up to the next animated element, join it as its picture
    (or are a layer that follows it, where an animated element has come between)."""
    entries = []

    def node(el, parent):
        ent = Entry(el.top, el, parent, track=el.track, depth=depth_of(auto, el.top), individual="individual" in el.track.family and "transform" not in el.track.family)
        entries.append(ent)
        el.entry = el.tail = ent
        for track in el.more:
            ent = Entry(el.top, el, ent, track=track, depth=depth_of(auto, el.top), individual="individual" in track.family and "transform" not in track.family)
            entries.append(ent)
            el.tail = ent
        return el.entry

    def left_out(el):
        return any(name in auto.leave or name in auto.lines for name in el.raw.get("class", "").split())

    def add(owner, el):
        if left_out(el):
            return
        last = entries[-1] if entries else None
        depth = depth_of(auto, el.top)
        if owner is not None and last is owner:
            owner.leaves.append(el.leaf)
        elif last is not None and last.el is None and last.parent is owner and last.depth == depth:
            last.leaves.append(el.leaf)
        else:
            entries.append(Entry(el.top, None, owner, [el.leaf], depth=depth))

    def walk(el, owner):
        if el.leaf is not None:
            add(owner, el)
            return
        for kid in el.kids:
            if kid.live:
                visit(kid, owner)
            else:
                walk(kid, owner)

    def visit(kid, owner):
        keeper = kid.merged_into or kid
        if keeper.entry is None:
            node(keeper, owner)
        if kid.leaf is not None:
            add(keeper.tail, kid)
        else:
            walk(kid, keeper.tail)

    for top in tops:
        if top.live:
            visit(top, None)
        else:
            walk(top, None)
    return entries


def prune_empty(entries):
    """A node that nothing is under is dropped, and a layer that follows it follows what it followed."""
    while True:
        holders = {id(ent.parent) for ent in entries if ent.parent is not None}
        empty = [ent for ent in entries if ent.is_node() and id(ent) not in holders]
        if not empty:
            return entries
        gone = {id(ent) for ent in empty}
        entries = [ent for ent in entries if id(ent) not in gone]


def same_table(track):
    """What makes two tables the same: the pictures that play one of them under one carrier are one picture."""
    return (track.name, round(track.period, 4), round(track.phase, 5), track.ease, track.steps, track.alternate, track.opacity_prop,
            tuple(tuple(None if v is None else round(v, 5) for v in key[:7]) + (None if key[8] is None else round(key[8], 5),) for key in track.keys))


def unify_twins(entries):
    """Pictures of one carrier that play one and the same table (the two tail poses of the segments of a koi, one for each segment) are one picture that holds all their leaves."""
    holders = {id(ent.parent) for ent in entries if ent.parent is not None}
    seen, out = {}, []
    for ent in entries:
        if ent.parent is not None and ent.track is not None and ent.leaves and id(ent) not in holders:
            key = (id(ent.parent), same_table(ent.track), ent.depth)
            first = seen.get(key)
            if first is not None:
                first.leaves.extend(ent.leaves)
                ent.el.entry = first
                continue
            seen[key] = ent
        out.append(ent)
    return out


def merge_rhythms(auto, entries):
    """Where a scene says that the many small things that share an animation (the specks that twinkle) go in a few rhythms, they do: the layers of one animation under one carrier are sorted by where in its
    loop each begins and cut into as many as the scene says, each of which keeps the track of the one in the middle of its run and holds the leaves of all."""
    for name, count in auto.buckets.items():
        groups = {}
        for ent in entries:
            if ent.track is not None and ent.track.name == name and ent.leaves and not any(other.parent is ent for other in entries):
                groups.setdefault((id(ent.parent), ent.depth), []).append(ent)
        for members in groups.values():
            if len(members) <= count:
                continue
            members.sort(key=lambda ent: ent.track.phase)
            size = math.ceil(len(members) / count)
            for start in range(0, len(members), size):
                chunk = members[start:start + size]
                keeper = chunk[len(chunk) // 2]
                first = min(entries.index(ent) for ent in chunk)
                for ent in chunk:
                    if ent is not keeper:
                        keeper.leaves.extend(ent.leaves)
                        entries.remove(ent)
                        ent.el.entry = keeper
                entries.remove(keeper)
                entries.insert(min(first, len(entries)), keeper)
    return entries


def chain(ent):
    out = []
    while ent is not None:
        out.append(ent)
        ent = ent.parent
    return out


def fill(entries):
    """The poses, the pivots, the rest opacity and the reach of each layer that has an animation."""
    for ent in entries:
        ent.keys, ent.pivot = None, None
        if not ent.keeps_rest:
            ent.rest = 1.0
        if ent.track is None:
            continue
        keys, pivot = poses(ent.el, ent.track, ent.individual)
        ent.keys, ent.pivot = keys, pivot
        if ent.track.opacity_prop:
            ent.rest = base_opacity(ent.el, ent.track.opacity_prop)
    for ent in entries:
        reach = 0.0
        for link in chain(ent):
            if link.keys:
                reach += max(math.hypot(key[1], key[2]) for key in link.keys) * PIXELS
                span = max(abs(key[4]) for key in link.keys)
                if span:
                    reach += math.radians(min(span, 180.0)) * 250.0
        ent.reach = reach


# ---- drawing --------------------------------------------------------------------------------------------------------------------------------------

def marked(drawn_root, els, forced):
    """The forced elements of the settled tree are marked in it (`data-force`), so that the copy that is pruned still knows them."""
    for el in els:
        el.drawn.attrib.pop("data-force", None)
    for n, prop in forced.items():
        els[n].drawn.set("data-force", prop)


def layer_tree(e, drawn_root, ent, els):
    keep = set(ent.leaves)
    forced = {}
    by_leaf = {el.leaf: el for el in els if el.leaf is not None}
    for n in keep:
        el = by_leaf[n]
        while el is not None:
            if el.live:
                for track in [el.track] + el.more:
                    if track is not None and track.opacity_prop:
                        forced[el.n] = track.opacity_prop
            el = el.parent
    marked(drawn_root, els, forced)
    tree = ET.fromstring(ET.tostring(drawn_root))

    def prune(node):
        for child in list(node):
            tag = e.local(child.tag)
            if tag in e.KEEP:
                continue
            if tag in e.LEAVES:
                if int(child.get("data-leaf")) not in keep:
                    node.remove(child)
                continue
            prune(child)
            if len(child) == 0 and tag in ("g", "a", "switch"):
                node.remove(child)

    prune(tree)
    for node in tree.iter():
        # A custom property left in a `style` (`--peak:1`, `--dx:4px`: their sheet reads it through `var()`, which `settle` has done) makes the renderer drop the WHOLE attribute, and with it the
        # `fill-opacity:1` or `opacity:1` that shows a part that rests invisible (the swell of the departure board, the grains of the dunes were blank pictures for that).
        style = node.get("style")
        if style and "--" in style:
            kept = [item.strip() for item in style.split(";") if item.strip() and not item.strip().startswith("--")]
            if kept:
                node.set("style", ";".join(kept))
            else:
                del node.attrib["style"]
    for node in tree.iter():
        prop = node.get("data-force")
        if prop:
            node.set("style", (node.get("style", "").rstrip("; ") + ";" if node.get("style") else "") + f"{prop}:1")
            del node.attrib["data-force"]
    marked(drawn_root, els, {})
    return tree


def render(tree, box, scale=1.0):
    """The tree drawn over the pixels `box` of the canvas's 1920 by 1200 (which may reach beyond it), at `scale` of their size, as RGBA."""
    left, top, right, bottom = box
    width, height = max(round((right - left) * scale), 1), max(round((bottom - top) * scale), 1)
    copy = ET.fromstring(ET.tostring(tree))
    copy.set("viewBox", f"{left / PIXELS:.6f} {top / PIXELS + CUT_ABOVE:.6f} {(right - left) / PIXELS:.6f} {(bottom - top) / PIXELS:.6f}")
    copy.set("width", str(width))
    copy.set("height", str(height))
    copy.set("preserveAspectRatio", "none")
    done = subprocess.run(["rsvg-convert", "-f", "png"], input=ET.tostring(copy, encoding="unicode").encode(), capture_output=True, check=True)
    image = Image.open(io.BytesIO(done.stdout)).convert("RGBA")
    if image.size != (width, height):
        sys.exit(f"parts.py: rsvg-convert drew {image.size[0]} by {image.size[1]}, not {width} by {height}")
    return image


def where(tree, window):
    """The pixels that a layer fills, as a box on the 1920 by 1200 (None for one that draws nothing): found on a drawing a few times smaller of the far box, then kept to `window`, and a little more."""
    small = render(tree, FAR, 1.0 / COARSE)
    found = small.getchannel("A").point(lambda a: 255 if a else 0).getbbox()
    if found is None:
        return None
    box = (FAR[0] + found[0] * COARSE - PAD, FAR[1] + found[1] * COARSE - PAD, FAR[0] + found[2] * COARSE + PAD, FAR[1] + found[3] * COARSE + PAD)
    left, top, right, bottom = max(box[0], window[0]), max(box[1], window[1]), min(box[2], window[2]), min(box[3], window[3])
    if right <= left or bottom <= top:
        return None
    return (int(left), int(top), int(right), int(bottom))


def window_of(ent):
    """The pixels that a layer may be drawn on: the window and as far beyond it as the layer, and the layers it follows, can go."""
    reach = min(ent.reach, 960.0)
    down = reach * CANVAS[1] / CANVAS[0]
    return (max(FAR[0], round(-reach)), max(FAR[1], round(-down)), min(FAR[2], round(CANVAS[0] + reach)), min(FAR[3], round(CANVAS[1] + down)))


# ---- the budget -----------------------------------------------------------------------------------------------------------------------------------

def worth(ent, entries):
    """How much the animation of a layer is worth to the person: the pixels it fills (of itself and of what it carries) times how far it goes, the sum of what its keys travel, turn and fade."""
    if ent.keys is None:
        return 0.0
    keys = ent.keys
    shift = max(math.hypot(a[1] - b[1], a[2] - b[2]) for a in keys for b in keys) * PIXELS
    turn = max(abs(a[4] - b[4]) for a in keys for b in keys)
    fade = 0.0
    if ent.track and ent.track.opacity_prop:
        values = [ent.rest if key[3] is None else key[3] for key in keys]
        fade = max(values) - min(values)
    carried = sum(other.area for other in entries if ent in chain(other))
    return max(carried, 1) * (shift + turn * 2.0 + fade * 40.0 + 1.0)


def trim(auto, entries):
    """Drops the animations that are worth least until the scene has no more layers than it may: the layer stays, still, in the layer it followed (a node that is left with nothing is dropped)."""
    stilled = 0
    while len(entries) > auto.most:
        stilled += 1
        movers = [ent for ent in entries if ent.track is not None and ent.el is not None]
        if not movers:
            sys.exit(f"parts.py: {auto.id} has {len(entries)} layers, none of which moves, and the host reads {auto.most}")
        loser = min(movers, key=lambda ent: worth(ent, entries))
        loser.track = None
        loser.el.live = False
        loser.keys, loser.pivot, loser.rest = None, None, 1.0
        # What follows it follows what it followed.
        for ent in entries:
            if ent.parent is loser:
                ent.parent = loser.parent
        if loser.is_node():
            entries.remove(loser)
        else:
            loser.el = None
            loser.image = loser.box = None
        entries = coalesce(entries)
    if stilled:
        print(f"{auto.id}: {stilled} animations of least worth stand still, to keep to {auto.most} layers")
    return entries


def coalesce(entries):
    """Still layers that lie one after the other, with the same carrier and the same depth, are one layer."""
    out = []
    for ent in entries:
        before = out[-1] if out else None
        holder = any(other.parent is ent for other in entries)
        if before is not None and not ent.is_node() and not before.is_node() and ent.track is None and before.track is None and ent.el is None and \
                before.el is None and ent.parent is before.parent and ent.depth == before.depth and not holder and not any(other.parent is before for other in entries):
            before.leaves.extend(ent.leaves)
            before.image = before.box = None
            continue
        out.append(ent)
    return out


# ---- the whole -------------------------------------------------------------------------------------------------------------------------------------

def measure(e, drawn_root, entries, els):
    """Where each layer that has leaves lies, by a first look at a drawing a few times smaller; a layer that draws nothing is dropped."""
    out = []
    for ent in entries:
        if ent.leaves and ent.box is None:
            box = where(layer_tree(e, drawn_root, ent, els), window_of(ent))
            if box is None:
                continue
            ent.box = box
            ent.area = (box[2] - box[0]) * (box[3] - box[1])
        out.append(ent)
    return prune_empty(out)


def compile_scene(e, auto, raw_root, drawn_root):
    """The layers of a scene, drawn: (entries, elements)."""
    els, tops = build(e, raw_root, drawn_root, set(auto.skip), set(auto.nested))
    baked(e, drawn_root)
    plan_trails(auto, tops)
    entries = prune_empty(lay_out(auto, tops))
    entries = coalesce(merge_rhythms(auto, unify_twins(entries)))
    fill(entries)
    entries = measure(e, drawn_root, entries, els)
    entries = trim(auto, entries)
    fill(entries)
    entries = measure(e, drawn_root, entries, els)
    for ent in entries:
        if ent.leaves:
            ent.image = render(layer_tree(e, drawn_root, ent, els), ent.box)
    # A picture with no pixel in it (the first look at a coarser scale found a speck that the full one does not) is not a layer.
    blank = {id(ent) for ent in entries if ent.image is not None and ent.image.getchannel("A").getextrema()[1] == 0 and not any(other.parent is ent for other in entries)}
    if blank:
        entries = prune_empty([ent for ent in entries if id(ent) not in blank])
    fill(entries)
    for at, ent in enumerate(entries):
        ent.name = name_of(ent, at)
    if auto.lines:
        # The lines that their stylesheet draws along their length are layers of lines, laid among the pictures where they come in the document, each carrier of them before them.
        import strokes
        extras = strokes.compile_lines(auto, els, raw_root, css.keyframes_of(stylesheet(raw_root)))
        fill(extras)
        entries = strokes.laid_among(entries, extras)
        for at, ent in enumerate(entries):
            if isinstance(ent, strokes.Stroked):
                ent.name = strokes.name_of(ent, at)
            elif ent in extras:
                ent.name = name_of(ent, at)
    return entries, els


def label_of(ent):
    if ent.track is not None:
        word = ent.track.name
    elif ent.el is not None:
        word = ent.el.label()
    elif ent.parent is not None:
        word = "still-" + label_of(ent.parent)
    else:
        word = "still"
    return re.sub(r"[^a-z0-9]+", "-", word.lower()).strip("-") or "part"


def name_of(ent, at):
    return f"{at:02d}-{label_of(ent)}"


def index_of(entries, ent):
    return next(at for at, other in enumerate(entries) if other is ent)


# ---- the manifest ---------------------------------------------------------------------------------------------------------------------------------

def number(value, places=5):
    text = f"{value:.{places}f}".rstrip("0").rstrip(".")
    return text if text not in ("", "-0") else "0"


# How much of a loop the jump back takes where their loop jumps at its seam (a fall that begins again at the top, a bubble that is born again at the bottom): a ten-thousandth, which is under one frame
# of any loop that is longer than a second and a half, so that the table ends as it began and the jump is as sudden as theirs.
SEAM = 0.0001


def stops(ent):
    """The keys of a layer's table, as many as the host reads at most; a loop that does not end where it began jumps back within `SEAM` of it, as their CSS does at the end of each of its loops."""
    keys = css.thinned(ent.keys, MOST_KEYS - 1)
    if closes(keys, ent.rest, ent.track.alternate):
        return keys
    first, last = keys[0], keys[-1]
    back = last[0] - SEAM
    if len(keys) > 1 and back <= keys[-2][0]:
        back = (keys[-2][0] + last[0]) / 2
    return keys[:-1] + [(back,) + tuple(last[1:]), (last[0],) + tuple(first[1:])]


def closes(keys, rest, alternate):
    """Whether a loop that does not go there and back ends where it began, in every channel (the host refuses one that does not)."""
    if alternate:
        return True
    first, last = keys[0], keys[-1]
    turn = abs(first[4] - last[4]) % 360.0
    return (abs(first[1] - last[1]) < 1e-6 and abs(first[2] - last[2]) < 1e-6 and (turn < 1e-6 or 360.0 - turn < 1e-6)
            and abs((1.0 if first[5] is None else first[5]) - (1.0 if last[5] is None else last[5])) < 1e-6 and abs(first[6] - last[6]) < 1e-6
            and abs((1.0 if first[7] is None else first[7]) - (1.0 if last[7] is None else last[7])) < 1e-6
            and abs((rest if first[3] is None else first[3]) - (rest if last[3] is None else last[3])) < 1e-6)


# A table of at least this many keys that an earlier layer of the scene plays too is not written out again: the layer says `like = N` and its own phase (`plugin_host::backgrounds::share_tables`).
SHARE_KEYS = 8


def motion_pieces(ent):
    """The table of a layer as the manifest has it, in the pieces that tell whether two layers play the same one: (what comes before the phase, the pivot, the keys, the phase). The shifts are shares of the
    canvas, the angles degrees."""
    track = ent.track
    keys = []
    for at, dx, dy, opacity, rotate, scale, skew, down in stops(ent):
        text = f"at = {number(at, 4)}"
        if dx:
            text += f", x = {number(dx / ACROSS)}"
        if dy:
            text += f", y = {number(dy / DOWN)}"
        if opacity is not None:
            text += f", opacity = {number(opacity, 3)}"
        if rotate:
            text += f", rotate = {number(rotate, 3)}"
        if scale is not None:
            text += f", scale = {number(scale, 4)}"
        if skew:
            text += f", skew = {number(skew, 3)}"
        if down is not None:
            text += f", scale_y = {number(down, 4)}"
        keys.append("{ " + text + " }")
    head = f"period = {number(track.period, 2)}, ease = \"{track.ease}\""
    if track.ease == "steps":
        head += f", steps = {track.steps}"
    if track.alternate:
        head += ", alternate = true"
    pivot = ""
    if ent.pivot is not None:
        pivot = f", pivot = [{number(ent.pivot[0] / ACROSS)}, {number((ent.pivot[1] - CUT_ABOVE) / DOWN)}]"
    return head, pivot, ", ".join(keys), track.phase


def motion_signature(ent):
    """What two layers must have the same for one to be like the other: everything of the table but the phase. None for a table too short to be worth it."""
    head, pivot, keys, _ = motion_pieces(ent)
    return (head, pivot, keys) if keys.count("{ at = ") >= SHARE_KEYS else None


def motion_toml(ent, like=None):
    """The table of a layer as the manifest has it; `like` is the number of the earlier layer whose table it plays (the phase is always its own)."""
    head, pivot, keys, phase = motion_pieces(ent)
    if like is not None:
        return "{ like = " + str(like) + ", phase = " + (number(phase, 4) if phase else "0") + " }"
    out = head
    if phase:
        out += f", phase = {number(phase, 4)}"
    return "{ " + out + pivot + ", keys = [ " + keys + " ] }"


def layer_toml(scene_id, entries, ent, answer_line, kind=None, like=None):
    """One `[[backgrounds.layers]]` of a scene. A layer that plays an animation says its name and kind in a comment (the tool that patches the answers reads it, and a node has no picture to be named by)."""
    if getattr(ent, "lines", None) is not None:
        import strokes
        return strokes.layer_toml(scene_id, entries, ent, answer_line)
    text = "[[backgrounds.layers]]\n"
    if kind or ent.is_node():
        text += f"# part: {ent.name}" + (f" kind: {kind}" if kind else "") + "\n"
    text += 'picture = ""\n' if ent.is_node() else f'picture = "img/{scene_id}-{ent.name}.webp"\n'
    text += f"depth = {ent.depth}\n"
    if abs(ent.rest - 1.0) > 1e-9:
        text += f"opacity = {number(ent.rest, 3)}\n"
    if ent.box is not None:
        left, top, right, bottom = ent.box
        text += f"frame = {{ x = {number(left / CANVAS[0])}, y = {number(top / CANVAS[1])}, width = {number((right - left) / CANVAS[0])}, height = {number((bottom - top) / CANVAS[1])} }}\n"
    if ent.parent is not None:
        text += f"follows = {index_of(entries, ent.parent)}\n"
    if ent.keys is not None:
        text += f"motion = {motion_toml(ent, like)}\n"
    if answer_line:
        text += answer_line + "\n"
    return text


def total_pixels(entries):
    return sum(ent.area for ent in entries if ent.image is not None)


def what_of(ent, entries):
    """What a layer's table does, in a few words, for the table of motion."""
    keys = ent.keys
    shift = max(math.hypot(a[1] - b[1], a[2] - b[2]) for a in keys for b in keys)
    turn = max(abs(a[4] - b[4]) for a in keys for b in keys)
    grown = [1.0 if key[5] is None else key[5] for key in keys]
    lean = max(abs(a[6] - b[6]) for a in keys for b in keys)
    values = [ent.rest if key[3] is None else key[3] for key in keys]
    bits = []
    if shift > 0.5:
        bits.append(f"goes {round(shift)} units")
    if turn > 0.05:
        bits.append(f"turns {number(turn, 1)} degrees")
    if max(grown) - min(grown) > 0.005:
        bits.append(f"grows to {number(max(grown), 2)} times")
    if lean > 0.05:
        bits.append(f"leans {number(lean, 1)} degrees")
    if max(values) - min(values) > 0.02:
        bits.append(f"shows {number(min(values), 2)} to {number(max(values), 2)}")
    word = ent.el.label() if ent.el is not None else "the part"
    carries = " and carries what is on it" if any(other.parent is ent for other in entries) else ""
    return f"{word}: " + (", ".join(bits) or "stays") + carries

