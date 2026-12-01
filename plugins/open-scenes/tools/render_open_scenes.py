#!/usr/bin/env python3
"""Draws the pictures of the scenes of Open Scenes, and the motion of their layers, from the open scenes of the theme-examples plugin of Anthropic (Apache-2.0, see ../NOTICE).

Their scenes are TypeScript functions that return an SVG whose motion is CSS. The window paints pictures and moves them, so for each scene this script runs the function once with node (`svg_of.mjs`),
makes what a browser would work out true by hand (the look of the window, `light-dark()`, the resting state that reduced motion gives, a few custom properties), draws the SVG with rsvg-convert at
1920 by 1200 (the whole of their view box), and cuts it into layers. Their source stays where it is (`--src`): none of it is in this folder, only what the functions draw and the tables of motion that are written from what their
stylesheets do (their keyframes are read when the script runs).

Eighteen scenes are cut into PARTS (`auto_scenes.py` names them and says what each needs): `parts.py` walks the SVG with its stylesheet (`css_motion.py` reads the keyframes and the selectors, `animation`,
`translate`, `rotate` and `scale` alike), cuts out every element that an animation moves, with what hangs on it, as a picture of its own on the canvas of the scene (`frame`), and gives it a table of motion:
a loop of `period` seconds through keys, each a shift, a turn (`rotate`, about a `pivot`), a growth (`scale`), a shear (`skew`) and how much of it shows, in shares of the canvas, written so that a loop starts
where the picture lies at rest. An element that is carried by another (a flipper on a turtle that swims) is a layer that `follows` the one that carries it; an element that two animations move in different ways
is a chain of layers with no picture. Parts that do the same thing at the same time are one picture, and small ones of the same animation share a few rhythms, so that a scene stays within the layers, the keys
and the pixels that the host reads (`MOST_LAYERS`, `MOST_KEYS`, `MOST_PIXELS` of `parts.py`); where one would not, the parts of least size and amplitude stand still, and the run says how many. Each scene is
checked against the whole drawing (`--check`): the layers laid at rest are the SVG as it is drawn. A line that their stylesheet draws along its length (the plotter's, by `stroke-dashoffset`) is first cut
into a few parts that come one after another (`stages.py`), each of which is then a part like any other.

The other two (the halftone scenes) hold their layers by selectors, far and near (`open_scenes_table.py`): a layer holds the drawing elements that its selector picks, every drawing element
is in exactly one layer or is left out on purpose, and a layer that travels far enough to uncover its own edge is drawn on a larger view box about the same centre and holds more picture than the window shows
(`bleed`, in steps of a fortieth of the window's width and height), so that no edge of it comes into the window. Their motion is a shift and an opacity; a stroke that gets thicker is not reproduced,
and `--motion` says so.

    python3 render_open_scenes.py --src PATH/TO/theme-examples [--out DIR] [--manifest FILE] [--preview DIR] [--motion FILE] [--check] [--verbose] [--budget KiB] [SCENE ...]

Needs node 22.18 or newer (it reads TypeScript), rsvg-convert (librsvg) and Python 3.11 or newer with Pillow that has WebP. Written for theme-examples 0.6.0.
"""
import argparse
import io
import math
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Optional

from PIL import Image, ImageChops, ImageStat

import auto_scenes
import fixed_mask
import parts
import scene_answers
import stages

HERE = Path(__file__).resolve().parent
SIZE = (1920, 1200)
SVG = "http://www.w3.org/2000/svg"
ET.register_namespace("", SVG)
ET.register_namespace("xlink", "http://www.w3.org/1999/xlink")

# What a picture of this plugin may weigh: the host reads at most 2 MiB of one (`MAX_PICTURE_BYTES`), and this much is what the app is willing to carry for each.
HOST_LIMIT = 2 * 1024 * 1024
DEFAULT_BUDGET = 480 * 1024
# The lowest quality that a lossy WebP is written at, and the ones tried between lossless and it, best first.
QUALITIES = (96, 92, 88, 84, 80, 76, 72, 68, 64, 60)

# The children of the SVG that draw nothing by themselves: every layer keeps them, because a later child may use them.
KEEP = {"style", "defs", "clipPath", "mask", "pattern", "linearGradient", "radialGradient", "filter", "symbol"}
# What draws.
LEAVES = {"path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text", "image", "use"}

# The view box is 1600 by 1000 and the picture is all of it, 1.2 pixels to a unit: a window shows it as their `slice` does when the canvas is 1.6 wide for each high and is covered, whatever the shape of the window.
ACROSS, DOWN, CUT_ABOVE, PIXELS = parts.ACROSS, parts.DOWN, parts.CUT_ABOVE, parts.PIXELS
# The most layers that the host reads for a scene (`plugin_proto::MAX_BACKGROUND_LAYERS`), the most keys of a table (`MAX_MOTION_KEYS`), the shortest and longest period.
MAX_LAYERS, MAX_KEYS, MIN_PERIOD, MAX_PERIOD = 96, 128, 2.0, 3600.0
# How far a layer of depth 1 follows the pointer across and down, in points, for every scene: against it, as the view from a window does.
PARALLAX = (-24, -12)


# ---- the tables of motion -----------------------------------------------------------------------------------------------------------------------------

@dataclass
class Motion:
    """A table as the manifest has it, with the shifts in units of the view box (`emit` turns them into shares of the picture)."""
    period: float
    keys: list  # (at, dx, dy, opacity or None): the shift in units from where the layer lies at rest
    ease: str = "smooth"  # linear, smooth or steps
    steps: int = 0
    alternate: bool = False  # goes along the keys and back again in one period
    phase: Optional[float] = None  # None: the loop starts where the layer lies at rest


def eased(ease, steps, local):
    if ease == "linear":
        return local
    if ease == "smooth":
        return local * local * (3.0 - 2.0 * local)
    return 1.0 if local >= 1.0 else math.floor(local * max(steps, 1)) / max(steps, 1)


def pose_at(m, p, rest):
    """The shift and the opacity `p` of the way along the keys (0 to 1), as the window works them out."""
    keys = m.keys
    nxt = next((i for i, key in enumerate(keys) if key[0] >= p), len(keys) - 1)
    nxt = min(max(nxt, 1), len(keys) - 1)
    a, b = keys[nxt - 1], keys[nxt]
    span = b[0] - a[0]
    local = min(max((p - a[0]) / span, 0.0), 1.0) if span > 0 else 1.0
    share = eased(m.ease, m.steps, local)
    oa, ob = (rest if a[3] is None else a[3]), (rest if b[3] is None else b[3])
    return a[1] + (b[1] - a[1]) * share, a[2] + (b[2] - a[2]) * share, oa + (ob - oa) * share


def phase_of(m, rest):
    """Where in the loop a scene that starts at second 0 should be so that the layer lies as it does at rest (the nearest the loop comes to the rest shift and opacity)."""
    best, at = None, 0.0
    for i in range(2001):
        p = i / 2000
        x, y, o = pose_at(m, p, rest)
        cost = math.hypot(x, y) + abs(o - rest) * 400.0
        if best is None or cost < best - 1e-9:
            best, at = cost, p
    return at / 2 if m.alternate else at


def sway(one_way, a, b, ease="smooth", steps=0):
    """Goes from the shift `a` to `b` (units, from rest) in `one_way` seconds and back, so a loop of twice that."""
    return Motion(2 * one_way, [(0.0, a[0], a[1], None), (1.0, b[0], b[1], None)], ease, steps, True)


def sampled(period, f, n=8, ease="linear"):
    """A loop that goes through `f(at)` (an opacity, 0 to 1) at n + 1 points of the loop, which `f` must make the same at both ends."""
    return Motion(period, [(i / n, 0.0, 0.0, round(min(max(f(i / n), 0.0), 1.0), 3)) for i in range(n + 1)], ease)


def stops_of(period, stops, ease="smooth", steps=0, rest=None):
    """A loop of opacities, from stops `(at, opacity)`, which begins and ends at the same one."""
    return Motion(period, [(at, 0.0, 0.0, opacity) for at, opacity in stops], ease, steps)


def rocked(origin, a_deg, b_deg, one_way, ease="smooth"):
    """A turn about `origin` from `a_deg` to `b_deg` and back (0 is at rest), as the shift of the middle of the layer: a function of that middle, which is known once the layer is drawn."""
    def make(middle):
        def shift(deg):
            x, y = middle[0] - origin[0], middle[1] - origin[1]
            t = math.radians(deg)
            return (math.cos(t) - 1) * x - math.sin(t) * y, math.sin(t) * x + (math.cos(t) - 1) * y
        return sway(one_way, shift(a_deg), shift(b_deg), ease)
    return make


# ---- what their stylesheets say ----------------------------------------------------------------------------------------------------------------------

def block_end(css, open_at):
    """The index just after the brace that closes the one at `open_at`."""
    depth, at = 0, open_at
    while True:
        if css[at] == "{":
            depth += 1
        elif css[at] == "}":
            depth -= 1
            if depth == 0:
                return at + 1
        at += 1


def drop_blocks(css, opener):
    """`css` without every block that begins with `opener`, an at-rule's first words."""
    out, at = [], 0
    while True:
        start = css.find(opener, at)
        if start < 0:
            return "".join(out) + css[at:]
        out.append(css[at:start])
        at = block_end(css, css.index("{", start))


def hoist_blocks(css, opener, keep):
    """The blocks that begin with `opener` are replaced by the rules inside them where `keep` is true, and dropped where it is not."""
    out, at = [], 0
    while True:
        start = css.find(opener, at)
        if start < 0:
            return "".join(out) + css[at:]
        out.append(css[at:start])
        open_at = css.index("{", start)
        end = block_end(css, open_at)
        if keep:
            out.append(css[open_at + 1:end - 1])
        at = end


def light_dark(text, dark):
    """`light-dark(a, b)` as `a` or as `b`: the split is at the first comma that is not inside a bracket."""
    while True:
        at = text.find("light-dark(")
        if at < 0:
            return text
        start = at + len("light-dark(")
        i, depth, split = start, 1, None
        while depth:
            if text[i] == "(":
                depth += 1
            elif text[i] == ")":
                depth -= 1
            elif text[i] == "," and depth == 1 and split is None:
                split = i
            i += 1
        first, second = text[start:split], text[split + 1:i - 1]
        text = text[:at] + (second if dark else first).strip() + text[i:]


def settle(svg, dark):
    """The SVG as a browser draws it at its first frame in a window of this look that asks for reduced motion: at rest, in the colours of `dark`."""
    svg = light_dark(svg, dark)
    for opener in ("@media (prefers-color-scheme:dark)", "@media (prefers-color-scheme: dark)"):
        svg = hoist_blocks(svg, opener, dark)
    for opener in ("@media (prefers-reduced-motion: reduce)", "@media (prefers-reduced-motion:reduce)"):
        svg = hoist_blocks(svg, opener, True)
    svg = drop_blocks(svg, "@keyframes")
    svg = re.sub(r"animation[-a-z]*:[^;}\"]*;?", "", svg)
    # The halftone dots take their width from a custom property of each path, which rsvg-convert does not read: it becomes the attribute.
    svg = svg.replace("stroke-width:var(--w);", "")
    svg = re.sub(r'style="--w:([\d.]+)px;?"', r'stroke-width="\1"', svg)
    return rested_dashes(svg)


def dash_shows(pattern, offset, length):
    """What share of a path of `length` (in the units that its `pathLength` gives) a dash pattern shows from `offset`: 0 where none of it, 1 where all, in between where some. SVG starts the pattern `offset` into itself."""
    if len(pattern) % 2:
        pattern = pattern * 2
    period = sum(pattern)
    if period <= 0 or any(number < 0 for number in pattern):
        return 1.0
    shown = 0
    for step in range(400):
        at = (step + 0.5) / 400 * length + offset
        at -= math.floor(at / period) * period
        for at_dash, number in enumerate(pattern):
            if at < number:
                shown += 0 if at_dash % 2 else 1
                break
            at -= number
    return shown / 400


def rested_dashes(svg):
    """A path that a browser draws by its `pathLength` (a line that draws itself, a trace that runs along a ridge) is drawn by rsvg-convert, which ignores that length, in dashes of the plain unit: a line is dotted and a
    trace that sits beyond the end of its path is a faint dotted line. At rest (no animation) each one is as the pattern and the offset that it has at rest show it in the browser: a pattern that covers the path is a plain
    line, one that shows nothing is not drawn."""
    rule = re.search(r"\.(\w+)\{stroke-dasharray:([\d. ]+)\}", svg)
    classes = {rule.group(1): [float(n) for n in rule.group(2).split()]} if rule else {}
    # The same rule that the stylesheet gives a class becomes an inline style below, where the pattern is a plain line.
    for name, pattern in classes.items():
        if dash_shows(pattern, 0.0, 1.0) >= 1.0:
            svg = svg.replace(rule.group(0), f".{name}{{stroke-dasharray:none}}", 1)

    def tag(match):
        text = match.group(0)
        length = float(re.search(r'pathLength="([\d.]+)"', text).group(1))
        pattern = re.search(r'stroke-dasharray(?:="|:)([\d. ]+)', text)
        offset = re.search(r'stroke-dashoffset(?:="|:)(-?[\d.]+)', text)
        if not pattern:
            return text
        shows = dash_shows([float(n) for n in pattern.group(1).split()], float(offset.group(1)) if offset else 0.0, length)
        if shows <= 0.0:
            return text.replace("pathLength=", 'display="none" pathLength=', 1)
        if shows >= 1.0:
            return re.sub(r'stroke-dasharray(="|:)[\d. ]+', lambda found: "stroke-dasharray" + found.group(1) + "none", text, count=1)
        return text

    return re.sub(r"<[a-zA-Z]+\s[^>]*pathLength=[^>]*>", tag, svg)


def keyframes(svg):
    """Every `@keyframes` of the stylesheet as {name: [(at, {property: text})]}, `at` from 0 to 1, for the layers' tables to be read from rather than copied by hand."""
    frames = {}
    for match in re.finditer(r"@keyframes\s+([\w-]+)\s*\{", svg):
        open_at = match.end() - 1
        body = svg[open_at + 1:block_end(svg, open_at) - 1]
        stops, at = [], 0
        while True:
            brace = body.find("{", at)
            if brace < 0:
                break
            close = body.index("}", brace)
            props = dict((p.split(":", 1)[0].strip(), p.split(":", 1)[1].strip()) for p in body[brace + 1:close].split(";") if ":" in p)
            for word in body[at:brace].split(","):
                word = word.strip()
                stops.append((0.0 if word == "from" else 1.0 if word == "to" else float(word.rstrip("%")) / 100.0, props))
            at = close + 1
        frames[match.group(1)] = sorted(stops, key=lambda stop: stop[0])
    return frames


def shifts(frames, name):
    """The `(at, x, y)` stops of one keyframes' `transform: translate(...)`, in units of the view box."""
    out = []
    for at, props in frames[name]:
        x = y = 0.0
        for fn, arg in re.findall(r"(translate[XY]?)\(([^)]*)\)", props.get("transform", "")):
            nums = [float(v.replace("px", "")) for v in arg.replace(",", " ").split()]
            if fn == "translate":
                x, y = nums[0], (nums[1] if len(nums) > 1 else 0.0)
            elif fn == "translateX":
                x = nums[0]
            else:
                y = nums[0]
        out.append((at, x, y))
    return out


def orbit(frames, name, rest, n=15):
    """The shifts, from the place `rest` = (angle in degrees, radius), of a point that the keyframes `name` carry round as `rotate(angle) translateX(radius)`: n + 1 points of one round, which begins
    where the point lies at rest (so that a scene that starts to move does not make it jump) and ends there."""
    stops = []
    for at, props in frames[name]:
        found = re.search(r"rotate\(([-\d.]+)deg\)\s*translateX\(([-\d.]+)px\)", props.get("transform", ""))
        if found:
            stops.append((at, float(found.group(1)), float(found.group(2))))

    def at_share(share):
        share = share % 1.0
        for (a0, r0, d0), (a1, r1, d1) in zip(stops, stops[1:]):
            if a0 <= share <= a1:
                local = (share - a0) / (a1 - a0) if a1 > a0 else 0.0
                return r0 + (r1 - r0) * local, d0 + (d1 - d0) * local
        return stops[-1][1], stops[-1][2]

    def place(share):
        angle, radius = at_share(share)
        return radius * math.cos(math.radians(angle)), radius * math.sin(math.radians(angle))

    home = (rest[1] * math.cos(math.radians(rest[0])), rest[1] * math.sin(math.radians(rest[0])))
    begin = min((i / 2000 for i in range(2000)), key=lambda share: math.hypot(place(share)[0] - home[0], place(share)[1] - home[1]))
    keys = []
    for k in range(n + 1):
        x, y = place(begin + k / n)
        keys.append((k / n, x - home[0], y - home[1], None))
    keys[0] = (0.0, 0.0, 0.0, None)
    keys[-1] = (1.0, 0.0, 0.0, None)
    return keys


def opacities(frames, name, prop="opacity"):
    """The `(at, opacity)` stops of one keyframes' property."""
    return [(at, float(props[prop])) for at, props in frames[name] if prop in props]


# ---- choosing what a layer holds ---------------------------------------------------------------------------------------------------------------------

@dataclass(frozen=True)
class Leaf:
    n: int  # its number among the drawing elements
    tag: str
    top: int  # the top-level child it stands under
    classes: frozenset  # its own classes and those of everything above it
    styles: str  # the style attributes of it and of everything above it
    delay: float  # the animation delay (seconds) of the nearest element that has one, 0 where there is none
    family: str  # the nearest class of the plotter's families above it, or ""


class Sel:
    """A choice of drawing elements that can be joined (`|`), narrowed (`&`) and turned over (`~`)."""

    def __init__(self, test):
        self.test = test

    def __call__(self, leaf):
        return self.test(leaf)

    def __or__(self, other):
        return Sel(lambda leaf: self(leaf) or other(leaf))

    def __and__(self, other):
        return Sel(lambda leaf: self(leaf) and other(leaf))

    def __invert__(self):
        return Sel(lambda leaf: not self(leaf))


def tops(*spec):
    """The elements under the top-level children named: a number, or a pair `(first, last)` that takes both and all between."""
    chosen = set()
    for item in spec:
        chosen.update(range(item[0], item[1] + 1) if isinstance(item, tuple) else [item])
    return Sel(lambda leaf: leaf.top in chosen)


def cls(*names):
    """The elements that have one of these classes, or stand under an element that has."""
    wanted = set(names)
    return Sel(lambda leaf: bool(leaf.classes & wanted))


def styled(text):
    """The elements whose own style, or that of an element above them, has this text in it."""
    return Sel(lambda leaf: text in leaf.styles)


FAMILY_PERIOD = {"e": 136.0, "w": 126.0, "i": 150.0, "f": 118.0, "g": 104.0, "j": 140.0}


def phased(period, low, high):
    """The elements whose animation, of this period (or of the period of the plotter's family that they stand in), began between `low` and `high` of a loop before the scene's start."""
    def test(leaf):
        loop = FAMILY_PERIOD.get(leaf.family, 120.0) if period is None else period
        return low <= ((-leaf.delay) % loop) / loop < high
    return Sel(test)


def delays(low, high):
    """The elements whose animation delay, in seconds, lies between `low` and `high` (a delay is the negative of how far into its loop the animation was at the scene's start)."""
    return Sel(lambda leaf: low <= leaf.delay <= high)


NOTHING = Sel(lambda leaf: False)
EVERYTHING = Sel(lambda leaf: True)


@dataclass
class Part:
    name: str  # the word of its file: img/ID-NAME.webp
    pick: Sel
    depth: float  # how far it follows the pointer, in steps: 0.2 for the ground, 0.5 for the middle, 0.8 for what is nearest
    rest: float = 1.0  # how much of it shows at rest: 0 for a picture that only a moving scene shows
    motion: object = None  # a Motion, or a function of the middle of the drawn layer that makes one
    css: str = ""  # rules added to the layer's stylesheet, to draw what the still hides
    widen: float = 1.0  # the factor that the width of every stroke is multiplied by
    kind: str = ""  # drift, sway, twinkle, pulse, steps or crossing: what the motion is, for the table `--motion` writes
    what: str = ""  # what moves, in a few words
    anim: tuple = ()  # the names of their keyframes (or of the rule) that the table follows, to find the line of their source, or `file.ts:line` where the name is built by a template
    like: str = ""  # the name of another layer of the scene (or names, with commas between) whose elements this one draws again, in its own way (wider strokes): it claims none of its own
    only: Sel = EVERYTHING  # for a `like` layer: of the elements of that layer it draws only these (the rings of a sun that swell together are one layer of the sun drawn again)


@dataclass
class Scene:
    id: str
    name: str  # what the list of Settings calls it, with the look it is made for
    file: str  # under hooks/scenes of their folder
    function: str
    look: str  # `light` or `dark`: the window that it is drawn for
    children: int  # how many top-level children the SVG has, which a version of their files may change
    parts: list
    leave: Sel = NOTHING  # drawing elements that no layer holds because they do not draw at rest
    note: str = ""  # what of their motion is not reproduced, and why
    crop: bool = False  # every layer is written as the smallest picture that holds what it draws, and says where it lies on the canvas (`frame`)


def local(tag):
    return tag.rsplit("}", 1)[-1]


def annotate(root):
    """The drawing elements of the tree, each marked with its number, and what a selector may ask of them."""
    leaves = []

    def walk(node, top, classes, styles, delay, family):
        for child in node:
            tag = local(child.tag)
            if tag in KEEP:
                continue
            c = classes | frozenset(child.get("class", "").split())
            s = styles + " " + child.get("style", "")
            found = re.search(r"animation-delay:\s*(-?[\d.]+)s", child.get("style", ""))
            d = float(found.group(1)) if found else delay
            f = next((word for word in child.get("class", "").split() if word in FAMILY_PERIOD and len(word) == 1), family)
            if tag in LEAVES:
                child.set("data-leaf", str(len(leaves)))
                leaves.append(Leaf(len(leaves), tag, top, c, s, d, f))
            else:
                walk(child, top, c, s, d, f)

    for at, child in enumerate(root):
        tag = local(child.tag)
        if tag in KEEP:
            continue
        c = frozenset(child.get("class", "").split())
        s = child.get("style", "")
        found = re.search(r"animation-delay:\s*(-?[\d.]+)s", s)
        d = float(found.group(1)) if found else 0.0
        f = next((word for word in child.get("class", "").split() if word in FAMILY_PERIOD and len(word) == 1), "")
        if tag in LEAVES:
            child.set("data-leaf", str(len(leaves)))
            leaves.append(Leaf(len(leaves), tag, at, c, s, d, f))
        else:
            walk(child, at, c, s, d, f)
    return leaves


# ---- drawing --------------------------------------------------------------------------------------------------------------------------------------------

def tree_of(svg):
    """The settled SVG as a tree that draws 1920 by 1200, the whole of its view box."""
    root = ET.fromstring(svg)
    if root.get("viewBox", "").split() != ["0", "0", "1600", "1000"]:
        sys.exit(f"render_open_scenes.py: the view box is {root.get('viewBox')!r}, not 0 0 1600 1000, which the numbers of the tables are made for")
    root.set("width", str(SIZE[0]))
    root.set("height", str(SIZE[1]))
    root.set("preserveAspectRatio", "xMidYMid slice")
    return root


# A layer that moves and has something at an edge that its shift would uncover is drawn with a BLEED: the picture holds more than the window shows, `STEP_BLEED` of the window's width on the left and on
# the right and of its height above and below for each step (`bleed = k * STEP_BLEED` in the manifest). The canvas's own share of it is 1920 by 1200 and the picture is that plus 96 by 60 pixels for each
# step, so that the margins are whole pixels; the host reads at most `MOST_PIXELS` of one picture, which is eight steps.
STEP_BLEED = 0.025
MOST_STEPS = 8


def size_of(steps):
    """The size in pixels of a picture that holds `steps` of bleed."""
    return SIZE[0] + 96 * steps, SIZE[1] + 60 * steps


def draw(root, steps=0):
    """The tree drawn by rsvg-convert, with an alpha where nothing is, and with `steps` of bleed: more of the scene is drawn round what the window shows."""
    size = size_of(steps)
    if steps:
        root = ET.fromstring(ET.tostring(root))
        bleed = steps * STEP_BLEED
        root.set("viewBox", f"{-ACROSS * bleed:g} {CUT_ABOVE - DOWN * bleed:g} {ACROSS * (1 + 2 * bleed):g} {DOWN * (1 + 2 * bleed):g}")
        root.set("width", str(size[0]))
        root.set("height", str(size[1]))
    picture = subprocess.run(["rsvg-convert", "-f", "png"], input=ET.tostring(root, encoding="unicode").encode(), capture_output=True, check=True)
    image = Image.open(io.BytesIO(picture.stdout)).convert("RGBA")
    if image.size != size:
        sys.exit(f"render_open_scenes.py: rsvg-convert drew {image.size[0]} by {image.size[1]}, not {size[0]} by {size[1]}")
    return image


def core_of(image, steps):
    """What the window shows of a picture that holds `steps` of bleed."""
    if not steps:
        return image
    return image.crop((48 * steps, 30 * steps, 48 * steps + SIZE[0], 30 * steps + SIZE[1]))


def bleed_for(image, motion):
    """How many steps of bleed the layer needs: as many as its table shifts it by, where something of the layer lies in the strip that a shift would uncover at an edge of the window (a cloud in the
    middle of the sky needs none, a band of ribbon that runs off the edge, or a fish that comes in from outside, does)."""
    if motion is None:
        return 0
    xs, ys = [key[1] for key in motion.keys] + [0.0], [key[2] for key in motion.keys] + [0.0]
    alpha = image.getchannel("A")
    width, height = alpha.size
    need = 0.0

    def lit(box):
        left, top, right, bottom = box
        if right <= left or bottom <= top:
            return 0.0
        region = alpha.crop(box)
        return 1.0 - region.histogram()[0] / (region.size[0] * region.size[1])

    for shift, box, whole in (
        (max(xs), (0, 0, round(max(xs) / ACROSS * width), height), ACROSS),
        (-min(xs), (width - round(-min(xs) / ACROSS * width), 0, width, height), ACROSS),
        (max(ys), (0, 0, width, round(max(ys) / DOWN * height)), DOWN),
        (-min(ys), (0, height - round(-min(ys) / DOWN * height), width, height), DOWN),
    ):
        if shift > 0 and lit(box) > 0.005:
            need = max(need, shift / whole)
    return min(MOST_STEPS, math.ceil(need / STEP_BLEED - 1e-6))


def layer_tree(root, keep, part):
    """A copy of the tree that holds the drawing elements numbered in `keep` and what does not draw, with the rules and the stroke factor of the part."""
    tree = ET.fromstring(ET.tostring(root))

    def prune(node):
        for child in list(node):
            tag = local(child.tag)
            if tag in KEEP:
                continue
            if tag in LEAVES:
                if int(child.get("data-leaf")) not in keep:
                    node.remove(child)
                elif part.widen != 1.0 and child.get("stroke-width"):
                    child.set("stroke-width", f"{float(child.get('stroke-width')) * part.widen:g}")
            else:
                prune(child)
                if len(child) == 0 and tag in ("g", "a", "switch"):
                    node.remove(child)

    prune(tree)
    if part.css:
        style = next(child for child in tree if local(child.tag) == "style")
        style.text = (style.text or "") + part.css
    return tree


def cropped(image):
    """The smallest picture that holds what a layer draws (a pixel more on each side), and where it lies on the canvas, as shares of it: (picture, (x, y, width, height))."""
    box = image.getchannel("A").getbbox() or (0, 0, SIZE[0], SIZE[1])
    left, top = max(box[0] - 1, 0), max(box[1] - 1, 0)
    right, bottom = min(box[2] + 1, SIZE[0]), min(box[3] + 1, SIZE[1])
    return image.crop((left, top, right, bottom)), (left / SIZE[0], top / SIZE[1], (right - left) / SIZE[0], (bottom - top) / SIZE[1])


def middle_of(image):
    """The middle of what a layer draws, weighted by how much it covers, in units of the view box (what a turn about a point moves)."""
    rows = SIZE[1] // 10
    small = image.getchannel("A").resize((192, rows), Image.BOX)
    data = small.load()
    total = sx = sy = 0.0
    for v in range(rows):
        for u in range(192):
            a = data[u, v]
            if a:
                total += a
                sx += a * (u + 0.5)
                sy += a * (v + 0.5)
    if total == 0:
        return None
    return sx / total * 10 / PIXELS, sy / total * 10 / PIXELS + CUT_ABOVE


def svg_of(src, scene):
    """What their function draws, as text."""
    wrapper = HERE / "svg_of.mjs"
    done = subprocess.run(["node", "--no-warnings", str(wrapper), str(src / "hooks" / "scenes" / scene.file), scene.function], capture_output=True, text=True)
    if done.returncode != 0 or not done.stdout.strip().startswith("<svg"):
        sys.exit(f"render_open_scenes.py: {scene.file} gives no SVG from {scene.function}:\n{done.stderr.strip()}")
    # The lines that they draw along their length are cut into parts that come one after another, which a layer can play.
    return stages.stage_dashes(fixed_mask.prepare(scene.id, done.stdout), getattr(scene, "stages", 0))


def pictures_of(src, scene):
    """The layers of a scene, back to front, as images with their motions made; the whole of it drawn in one piece; and its keyframes."""
    raw = svg_of(src, scene)
    svg = settle(raw, scene.look == "dark")
    if "var(" in svg:
        sys.exit(f"render_open_scenes.py: {scene.id} still has a var() after it was settled, which rsvg-convert does not read: {svg[svg.index('var('):][:60]!r}")
    root = tree_of(svg)
    if len(list(root)) != scene.children:
        sys.exit(f"render_open_scenes.py: {scene.id} has {len(list(root))} top-level children and its cut was made for {scene.children}: the cut has to be looked at again")
    seen = annotate(root)
    parts.baked(sys.modules[__name__], root)
    leaves = annotate(ET.fromstring(raw))
    if len(leaves) != len(seen):
        sys.exit(f"render_open_scenes.py: {scene.id}: the settled SVG has {len(seen)} drawing elements and the one as it was written {len(leaves)}")
    by_name = {part.name: part for part in scene.parts}

    def pick_of(part):
        if not part.like:
            return part.pick
        chosen = NOTHING
        for name in part.like.split(","):
            chosen = chosen | by_name[name].pick
        return chosen & part.only

    claims = {}
    for part in scene.parts:
        if part.like:
            continue
        for leaf in leaves:
            if part.pick(leaf):
                claims.setdefault(leaf.n, []).append(part.name)
    for leaf in leaves:
        if scene.leave(leaf):
            claims.setdefault(leaf.n, []).append("(left out)")
    twice = [(n, names) for n, names in claims.items() if len(names) > 1]
    none = [leaf for leaf in leaves if leaf.n not in claims]
    if twice or none:
        what = ", ".join(f"#{n} in {names}" for n, names in twice[:4])
        what2 = ", ".join(f"#{leaf.n} <{leaf.tag}> under child {leaf.top} classes {sorted(leaf.classes)}" for leaf in none[:4])
        sys.exit(f"render_open_scenes.py: {scene.id}: {len(twice)} elements are in two layers ({what}) and {len(none)} in none ({what2})")
    images, motions, bleeds = [], [], []
    for part in scene.parts:
        keep = {leaf.n for leaf in leaves if pick_of(part)(leaf)}
        if not keep:
            sys.exit(f"render_open_scenes.py: {scene.id}: the layer {part.name} holds no element")
        tree = layer_tree(root, keep, part)
        image = draw(tree)
        motion = motion_of(scene, part, image)
        steps = bleed_for(image, motion)
        images.append(draw(tree, steps) if steps else image)
        motions.append(motion)
        bleeds.append(steps)
    return images, motions, bleeds, root, keyframes(raw)


def laid(layers, scene=None, bleeds=None):
    """The layers laid over one another, back to front, each as much as it shows at rest (what the window shows of each: a bleed is cut off)."""
    image = None
    for index, layer in enumerate(layers):
        layer = core_of(layer, bleeds[index] if bleeds else 0)
        rest = scene.parts[index].rest if scene else 1.0
        if rest <= 0:
            continue
        if rest < 1.0:
            layer = layer.copy()
            layer.putalpha(layer.getchannel("A").point(lambda a, rest=rest: round(a * rest)))
        image = layer if image is None else Image.alpha_composite(image, layer)
    return image


def pictures_auto(src, auto):
    """The layers of a scene that `parts.py` cuts, drawn: (the layers, the whole tree)."""
    raw = svg_of(src, auto)
    svg = settle(raw, auto.look == "dark")
    if "var(" in svg:
        sys.exit(f"render_open_scenes.py: {auto.id} still has a var() after it was settled, which rsvg-convert does not read: {svg[svg.index('var('):][:60]!r}")
    root = tree_of(svg)
    if len(list(root)) != auto.children:
        sys.exit(f"render_open_scenes.py: {auto.id} has {len(list(root))} top-level children and its cut was made for {auto.children}: the cut has to be looked at again")
    seen = annotate(root)
    if len(seen) != len(annotate(ET.fromstring(raw))):
        sys.exit(f"render_open_scenes.py: {auto.id}: the settled SVG and the one as it was written have not the same drawing elements")
    entries, _ = parts.compile_scene(sys.modules[__name__], auto, ET.fromstring(raw), root)
    return entries, root


def laid_auto(entries):
    """The layers of a cut scene laid over one another in their order, each as much as it shows at rest (its own and that of what it follows)."""
    canvas = Image.new("RGBA", SIZE, (0, 0, 0, 0))
    for ent in entries:
        if ent.image is None:
            continue
        rest = 1.0
        for link in parts.chain(ent):
            rest *= link.rest
        if rest <= 0:
            continue
        left, top, right, bottom = ent.box
        layer = ent.image
        if rest < 1.0:
            layer = layer.copy()
            layer.putalpha(layer.getchannel("A").point(lambda a, rest=rest: round(a * rest)))
        x0, y0, x1, y1 = max(left, 0), max(top, 0), min(right, SIZE[0]), min(bottom, SIZE[1])
        if x1 <= x0 or y1 <= y0:
            continue
        piece = layer.crop((x0 - left, y0 - top, x1 - left, y1 - top))
        canvas.alpha_composite(piece, dest=(x0, y0))
    return canvas


# ---- writing ----------------------------------------------------------------------------------------------------------------------------------------

def encode(image, path, budget):
    """Writes the layer as a WebP: lossless where that is within `budget` bytes, because a lossy one shows blocks in a gradient that runs over only a few dozen levels, and otherwise the best
    quality that is. A layer that has no alpha is written without one. Returns how it was written."""
    opaque = image.getchannel("A").getextrema() == (255, 255)
    picture = image.convert("RGB") if opaque else image
    tries = [("lossless", dict(lossless=True, quality=100))] + [(f"q{quality}", dict(lossless=False, quality=quality)) for quality in QUALITIES]
    for how, options in tries:
        picture.save(path, "WEBP", method=6, **options)
        if path.stat().st_size <= budget:
            return how
    if path.stat().st_size > HOST_LIMIT:
        sys.exit(f"render_open_scenes.py: {path.name} is {path.stat().st_size} bytes at the lowest quality, and the host reads at most {HOST_LIMIT}")
    return f"q{QUALITIES[-1]} (over the budget of {budget} bytes)"


def checked(scene, part, motion):
    """The limits of the host, said here first, so that a table that it would refuse is found while the pictures are drawn."""
    where = f"{scene.id}/{part.name}"
    if not MIN_PERIOD <= motion.period <= MAX_PERIOD:
        sys.exit(f"render_open_scenes.py: {where} has a period of {motion.period}")
    if not 2 <= len(motion.keys) <= MAX_KEYS:
        sys.exit(f"render_open_scenes.py: {where} has {len(motion.keys)} keys")
    if motion.keys[0][0] != 0.0 or motion.keys[-1][0] != 1.0:
        sys.exit(f"render_open_scenes.py: {where}: the keys must run from 0 to 1")
    for before, after in zip(motion.keys, motion.keys[1:]):
        if after[0] < before[0]:
            sys.exit(f"render_open_scenes.py: {where}: the keys are not in order")
    for key in motion.keys:
        if abs(key[1]) / ACROSS > 1.5 or abs(key[2]) / DOWN > 1.5 or (key[3] is not None and not 0.0 <= key[3] <= 1.0):
            sys.exit(f"render_open_scenes.py: {where}: a key is out of the limits {key}")
    if not motion.alternate:
        first, last = motion.keys[0], motion.keys[-1]
        if abs(first[1] - last[1]) > 1e-6 or abs(first[2] - last[2]) > 1e-6 or abs((first[3] if first[3] is not None else part.rest) - (last[3] if last[3] is not None else part.rest)) > 1e-6:
            sys.exit(f"render_open_scenes.py: {where}: a loop that does not alternate must end where it began: {first} {last}")


def motion_of(scene, part, image):
    """The part's table as a Motion, once the layer is drawn (a turn needs the middle of what is drawn), with its phase worked out."""
    motion = part.motion
    if motion is None:
        return None
    if callable(motion):
        middle = middle_of(image)
        if middle is None:
            sys.exit(f"render_open_scenes.py: {scene.id}/{part.name} draws nothing")
        motion = motion(middle)
    if motion.phase is None:
        motion = Motion(motion.period, motion.keys, motion.ease, motion.steps, motion.alternate, round(phase_of(motion, part.rest), 4))
    checked(scene, part, motion)
    return motion


def number(value, places=5):
    text = f"{value:.{places}f}".rstrip("0").rstrip(".")
    return text if text not in ("", "-0") else "0"


def toml_of(motion, steps=0):
    """The table as the manifest has it: the shifts as shares of the picture, which is `1 + 2 * bleed` times what the window shows."""
    keys = []
    held = 1.0 + 2.0 * steps * STEP_BLEED
    for at, dx, dy, opacity in motion.keys:
        key = f"at = {number(at, 4)}"
        if dx:
            key += f", x = {number(dx / ACROSS / held)}"
        if dy:
            key += f", y = {number(dy / DOWN / held)}"
        if opacity is not None:
            key += f", opacity = {number(opacity, 3)}"
        keys.append("{ " + key + " }")
    out = f"period = {number(motion.period, 2)}, ease = \"{motion.ease}\""
    if motion.ease == "steps":
        out += f", steps = {motion.steps}"
    if motion.alternate:
        out += ", alternate = true"
    if motion.phase:
        out += f", phase = {number(motion.phase, 4)}"
    return "{ " + out + ", keys = [ " + ", ".join(keys) + " ] }"


def manifest_of(scenes, motions, bleeds, texts=None, frames=None):
    """The `[[backgrounds]]` of plugin.toml for these scenes, as it holds them. A scene that is cropped says its canvas and each layer its frame; a layer whose table is another's but for its phase says `like`."""
    out = []
    for scene in scenes:
        if texts and scene.id in texts:
            out.append(texts[scene.id])
            continue
        head = f'[[backgrounds]]\nid = "{scene.id}"\nname = "{scene.name}"\nparallax = {{ x = {PARALLAX[0]}, y = {PARALLAX[1]} }}\n'
        # What the scene says of the hand and of the work is `scene_answers.py`'s: the same lines patch a table that was not drawn again.
        if scene_answers.pointer_line(scene.id):
            head += scene_answers.pointer_line(scene.id) + "\n"
        if scene.crop:
            head += f"canvas = {SIZE[0] / SIZE[1]:g}\n"
        out.append(head)
        seen = {}
        for index, part in enumerate(scene.parts):
            text = f'[[backgrounds.layers]]\npicture = "img/{scene.id}-{part.name}.webp"\ndepth = {part.depth}\n'
            if part.rest != 1.0:
                text += f"opacity = {number(part.rest, 3)}\n"
            steps = bleeds[(scene.id, part.name)]
            if steps:
                text += f"bleed = {number(steps * STEP_BLEED, 3)}\n"
            if scene.crop:
                x, y, width, height = frames[(scene.id, part.name)]
                text += f"frame = {{ x = {number(x)}, y = {number(y)}, width = {number(width)}, height = {number(height)} }}\n"
            motion = motions[(scene.id, part.name)]
            if motion:
                signature = (motion.period, tuple(motion.keys), motion.ease, motion.steps, motion.alternate)
                if scene.crop and signature in seen:
                    text += f"motion = {{ like = {seen[signature]}, phase = {number(motion.phase or 0.0, 4)} }}\n"
                else:
                    seen.setdefault(signature, index)
                    text += f"motion = {toml_of(motion, steps)}\n"
            if scene_answers.answer_line(scene.id, part.name):
                text += scene_answers.answer_line(scene.id, part.name) + "\n"
            out.append(text)
    return "\n".join(out)


def source_line(src, scene, names):
    """`file:line` of the first of their keyframes (or rules) named, in the file of their scene, for the table that says where each motion comes from: the stylesheet's own words first, then
    where the name is given to a wave or a rule in the TypeScript, then anywhere it stands."""
    path = src / "hooks" / "scenes" / scene.file
    lines = path.read_text().splitlines()
    for name in names:
        if re.fullmatch(r"[\w.-]+\.ts:\d+", name):
            return name  # a stylesheet that their TypeScript builds from a template has no name to look for: the table says the line
        word = re.escape(name)
        for pattern in (rf"@keyframes\s+{word}\b", rf"animation(-name)?\s*:\s*{word}\b", rf"name:\s*'{word}'", rf"\.{word}\b\s*\{{", rf"['\"`]{word}['\"`]", rf"\b{word}\b"):
            for at, line in enumerate(lines, 1):
                if re.search(pattern, line):
                    return f"{scene.file}:{at}"
    return "-"


def motion_rows(src, scene, motions):
    rows = []
    for part in scene.parts:
        motion = motions[(scene.id, part.name)]
        if motion is None:
            rows.append([scene.id, part.name, "still", "-", "-", "what lies at rest", "-"])
            continue
        ease = motion.ease + (f"({motion.steps})" if motion.ease == "steps" else "") + (", there and back" if motion.alternate else "")
        rows.append([scene.id, part.name, part.kind, f"{number(motion.period, 1)} s", ease, part.what, source_line(src, scene, part.anim) if part.anim else "-"])
    return rows


ORDER = ["halftone-dawn", "halftone-dusk", "plotter-tide", "plotter-tide-night", "paper-garden", "paper-garden-kraft", "dither-dunes", "dither-dunes-night", "braille-stars", "vector-range", "blueprint", "aurora",
         "block-clouds", "night-reef", "honu-lagoon", "koi-mosaic", "snow-pines", "departure-board", "deep-water", "ember"]


def make_auto(arguments, auto, texts, rows):
    """Draws a scene that `parts.py` cuts: the pictures into `--out`, the scene's text of the manifest into `texts`, its rows of the table of motion into `rows`; returns the bytes of its pictures."""
    entries, root = pictures_auto(arguments.src, auto)
    written = set()
    sizes = []
    for ent in entries:
        if ent.image is None:
            continue
        path = arguments.out / f"{auto.id}-{ent.name}.webp"
        how = encode(ent.image, path, arguments.budget * 1024)
        written.add(path.name)
        sizes.append(f"{ent.name} {path.stat().st_size} ({how}) {ent.box[2] - ent.box[0]}x{ent.box[3] - ent.box[1]}")
    # The pictures of an earlier cut of this scene, which no layer holds now, go (a scene is named by the longest id that its file begins with, so that the other scene beside it is left).
    for old in arguments.out.glob(f"{auto.id}-*.webp"):
        owner = max((scene_id for scene_id in ORDER + [auto.id] if old.name.startswith(scene_id + "-")), key=len)
        if owner == auto.id and old.name not in written:
            old.unlink()
    weight = sum((arguments.out / name).stat().st_size for name in written)
    pixels = parts.total_pixels(entries)
    if len(entries) > MAX_LAYERS or pixels > parts.MOST_PIXELS or weight > parts.MOST_BYTES:
        sys.exit(f"render_open_scenes.py: {auto.id} has {len(entries)} layers, {pixels} pixels and {weight} bytes of pictures, and the host reads {MAX_LAYERS}, {parts.MOST_PIXELS} and {parts.MOST_BYTES}")
    texts[auto.id] = auto_text(auto, entries)
    moving = [ent for ent in entries if ent.keys is not None]
    print(f"{auto.id}: {len(entries)} layers of which {len(moving)} move, {pixels / 1e6:.1f} Mpx, {weight} bytes")
    if arguments.preview:
        laid_auto(entries).convert("RGB").save(arguments.preview / f"{auto.id}.png")
    if arguments.check:
        full = parts.baked(sys.modules[__name__], tree_of(settle(svg_of(arguments.src, auto), auto.look == "dark")))
        gap = ImageChops.difference(laid_auto(entries).convert("RGB"), draw(full).convert("RGB"))
        print(f"{auto.id}: against the whole: most {max(high for _, high in gap.getextrema())}, mean {sum(ImageStat.Stat(gap).mean) / 3:.3f} of 255")
        if arguments.preview:
            gap.point(lambda value: min(255, value * 8)).save(arguments.preview / f"{auto.id}.gap.png")
    if arguments.verbose:
        for line in sizes:
            print("  " + line)
    for ent in entries:
        if ent.keys is not None:
            rows.append(auto_row(arguments.src, auto, ent, entries))
    return weight


def auto_text(auto, entries):
    """The `[[backgrounds]]` of a scene that `parts.py` cut, with its layers."""
    head = f'[[backgrounds]]\nid = "{auto.id}"\nname = "{auto.name}"\nparallax = {{ x = {PARALLAX[0]}, y = {PARALLAX[1]} }}\n'
    if scene_answers.pointer_line(auto.id):
        head += scene_answers.pointer_line(auto.id) + "\n"
    out = [head + f"canvas = {SIZE[0] / SIZE[1]:g}\n"]
    seen = {}
    for ent in entries:
        like = None
        signature = parts.motion_signature(ent) if ent.keys is not None and getattr(ent, "lines", None) is None else None
        if signature is not None:
            if signature in seen:
                like = seen[signature]
            else:
                seen[signature] = parts.index_of(entries, ent)
        out.append(parts.layer_toml(auto.id, entries, ent, scene_answers.auto_answer_line(auto.id, ent), scene_answers.auto_kind_of(ent), like))
    return "\n".join(out)


def auto_row(src, auto, ent, entries):
    """One row of the table of motion for a layer that moves."""
    track = ent.track
    ease = track.ease + (f"({track.steps})" if track.ease == "steps" else "") + (", there and back" if track.alternate else "")
    return [auto.id, ent.name, scene_answers.auto_kind_of(ent), f"{number(track.period, 1)} s", ease, parts.what_of(ent, entries), source_line(src, auto, (track.name,))]


# ---- the scenes ---------------------------------------------------------------------------------------------------------------------------------------

def main():
    parser = argparse.ArgumentParser(description="Draws the pictures and the motion of the scenes of Open Scenes from the scenes of theme-examples.")
    parser.add_argument("names", nargs="*", help="the scenes to draw (all of them when none is named)")
    parser.add_argument("--src", type=Path, required=True, help="their folder, the one that has hooks/scenes in it")
    parser.add_argument("--out", type=Path, default=HERE.parent / "img", help="the folder the pictures go into")
    parser.add_argument("--manifest", type=Path, help="also write the [[backgrounds]] of plugin.toml for the scenes drawn into this file")
    parser.add_argument("--preview", type=Path, help="also write ID.png (the layers laid at rest) into this folder")
    parser.add_argument("--motion", type=Path, help="also write the table of what moves in each scene (a TSV) into this file")
    parser.add_argument("--check", action="store_true", help="say how far the layers laid back to front are from the SVG drawn whole")
    parser.add_argument("--verbose", action="store_true", help="also list the pictures of a scene that is cut into parts, with their sizes")
    parser.add_argument("--budget", type=int, default=DEFAULT_BUDGET // 1024, help="the KiB that a picture may weigh before its quality is lowered (default %(default)s)")
    arguments = parser.parse_args()
    if not (arguments.src / "hooks" / "scenes").is_dir():
        sys.exit(f"render_open_scenes.py: {arguments.src} has no hooks/scenes: --src is the folder of the theme-examples plugin")
    sys.path.insert(0, str(HERE))
    from open_scenes_table import scenes as make_scenes
    cache = {}

    def frames_of(scene_file, function):
        key = (scene_file, function)
        if key not in cache:
            cache[key] = keyframes(svg_of(arguments.src, Scene("", "", scene_file, function, "light", 0, [])))
        return cache[key]

    autos = auto_scenes.autos()
    table = [scene for scene in make_scenes(sys.modules[__name__], frames_of) if scene.id not in {auto.id for auto in autos}]
    # The order of the scenes is the order of the plugin's manifest.
    table = sorted(table + autos, key=lambda scene: ORDER.index(scene.id) if scene.id in ORDER else len(ORDER))
    known = {scene.id: scene for scene in table}
    unknown = [name for name in arguments.names if name not in known]
    if unknown:
        sys.exit(f"render_open_scenes.py: no scene called {', '.join(unknown)}; the scenes are {', '.join(known)}")
    scenes = [known[name] for name in arguments.names] or list(table)
    arguments.out.mkdir(parents=True, exist_ok=True)
    if arguments.preview:
        arguments.preview.mkdir(parents=True, exist_ok=True)
    total, motions, bleeds, rows, texts, frames = 0, {}, {}, [], {}, {}
    for scene in scenes:
        if isinstance(scene, auto_scenes.Auto):
            total += make_auto(arguments, scene, texts, rows)
            continue
        if len(scene.parts) > MAX_LAYERS:
            sys.exit(f"render_open_scenes.py: {scene.id} has {len(scene.parts)} layers and the host reads {MAX_LAYERS}")
        layers, moves, steps, root, _ = pictures_of(arguments.src, scene)
        made = []
        for part, image, motion, held in zip(scene.parts, layers, moves, steps):
            path = arguments.out / f"{scene.id}-{part.name}.webp"
            if scene.crop:
                if held:
                    sys.exit(f"render_open_scenes.py: {scene.id}/{part.name} moves by shifts, and a cropped picture has no bleed to move over")
                written, frames[(scene.id, part.name)] = cropped(image)
            else:
                written = image
            how = encode(written, path, arguments.budget * 1024)
            motions[(scene.id, part.name)] = motion
            bleeds[(scene.id, part.name)] = held
            made.append(f"{part.name} {path.stat().st_size} ({how}{f', bleed {held * STEP_BLEED:g}' if held else ''})")
            total += path.stat().st_size
        line = f"{scene.id}: " + ", ".join(made)
        whole = laid(layers, scene, steps)
        if arguments.preview:
            whole.convert("RGB").save(arguments.preview / f"{scene.id}.png")
        if arguments.check:
            full = parts.baked(sys.modules[__name__], tree_of(settle(svg_of(arguments.src, scene), scene.look == "dark")))
            gap = ImageChops.difference(whole.convert("RGB"), draw(full).convert("RGB"))
            line += f"; against the whole: most {max(high for _, high in gap.getextrema())}, mean {sum(ImageStat.Stat(gap).mean) / 3:.3f} of 255"
        print(line)
        rows.extend(motion_rows(arguments.src, scene, motions))
    moving = sum(1 for motion in motions.values() if motion)
    print(f"{len(scenes)} scenes, {len(motions)} layers of which {moving} move, {total} bytes of pictures")
    if arguments.manifest:
        arguments.manifest.write_text(manifest_of(scenes, motions, bleeds, texts, frames))
    if arguments.motion:
        head = ["scene", "part", "kind", "period", "easing", "what moves", "source"]
        arguments.motion.write_text("\n".join("\t".join(row) for row in [head] + rows) + "\n")


if __name__ == "__main__":
    main()
