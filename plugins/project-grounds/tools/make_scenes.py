#!/usr/bin/env python3
"""Draws the pictures of the twelve scenes of Project Grounds into ../img/.

Each scene is three pictures from the back to the front: the sky (opaque: a soft gradient with a sun, a moon or stars, and a little grain), the far ridges (hazy and low in
contrast, dissolving into the sky at their foot), and a near ridge or foreground shapes whose edge is the one hard line of the scene, so that it reads as depth. The two front
pictures keep their alpha. The first eight are a sky, a few ridges and a near edge; the four that came after (Ink Wash, Cloud Sea, Lanterns and City) are each composed round the
reading column of the empty Thread, with the interest at the two sides and at the top and a quiet middle and foot, and none of them copies another's work. Paper and Dunes were drawn
again with more depth (cut sheets that cast shadows, dunes that have a lit face and a shaded one).

Pillow and numpy are all it needs, and nothing is read but this file. Every random choice comes from a generator seeded with the name of the scene and of the picture, so the same call
draws the same pictures on every run.

    python3 make_scenes.py                  draw all twelve into ../img/
    python3 make_scenes.py night paper      draw these two
    python3 make_scenes.py --out DIR        draw into another folder
    python3 make_scenes.py --preview        also write NAME-preview.png, the three pictures laid over one another
"""

import argparse
import math
import random
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

WIDTH, HEIGHT = 1920, 1080
# How much larger than the picture the shapes are drawn before they are brought down to it, so that the edge of a ridge is smooth.
SUPER = 3


# ---- colours ------------------------------------------------------------------------------------------------------------------------------------------

# The words of the Thread lie over a scene, and they are read against the colour of each block of it (about 120 by 90 pixels), so a big area of a picture may be only so bright in a
# dark look and only so dark in a light one, or the window veils the whole scene until the words read again. A scene is drawn inside the look it is for from the start: every colour
# that fills an area goes through `tone`, and only what is a few pixels wide (the stars, the line of light along a ridge, a lamp) is given more `room`.
LOOK = "dark"
# The most light, of white's 1, that an area of a dark scene has (a red or a blue is read against less than a grey of the same light, so the scenes that are red or blue at the horizon
# are given a little less), and the least that an area of a light scene has.
DARK_TOP = 0.0135
DARK_TOP_OF = {"dusk": 0.0098, "night": 0.0125}
LIGHT_FLOOR = 0.72
# How much more colour a dim colour is given in a dark look, so that it is a hue and not a grey; and the most of its own colour that a pale one keeps in a light look
# (it keeps what the room under white allows, a pale blue being able to be bluer than a pale yellow).
SATURATE = 1.45
SATURATE_OF = {"dusk": 1.12}
CHROMA = 0.6


def to_light(level):
    """A level, 0 to 255, as light, 0 to 1."""
    level /= 255.0
    return level / 12.92 if level <= 0.04045 else ((level + 0.055) / 1.055) ** 2.4


def to_level(light):
    """Light, 0 to 1, as a level, 0 to 255."""
    light = max(0.0, min(1.0, light))
    return 255.0 * (light * 12.92 if light <= 0.0031308 else 1.055 * light ** (1 / 2.4) - 0.055)


def tone(colour, room=1.0):
    """The colour as the look has it: in a dark look no brighter than `DARK_TOP` times `room` of white's light, in a light look no darker than `LIGHT_FLOOR` (a `room` of 2 lets it
    go twice as far from the ground as that), the hue kept."""
    light = [to_light(level) for level in colour]
    seen = 0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]
    if LOOK == "dark":
        if seen <= 0.0:
            return tuple(0.0 for _ in colour)
        light = [max(0.0, seen + (value - seen) * SATURATE) for value in light]
        now = 0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]
        top = DARK_TOP * room
        light = [value * (seen / (1.0 + seen / top)) / max(now, 1e-9) for value in light]
    else:
        target = 1.0 - min(1.0, (1.0 - LIGHT_FLOOR) * room) * (1.0 - seen)
        if seen <= 1e-6:
            light = [target] * 3
        else:
            ratio = [value / seen - 1.0 for value in light]
            reach = max(ratio)
            keep = CHROMA if reach <= 0.0 else min(CHROMA, (1.0 / target - 1.0) / reach)
            light = [max(0.0, target * (1.0 + keep * each)) for each in ratio]
    return tuple(to_level(value) for value in light)


def hexc(text, room=1.0):
    """A colour written `#rrggbb`, as a tuple of three floats, brought into the look that is being drawn (`tone`)."""
    text = text.lstrip("#")
    return tone(tuple(float(int(text[at:at + 2], 16)) for at in (0, 2, 4)), room)


def mix(a, b, share):
    """`a` at 0 and `b` at 1, tuples of any one length."""
    return tuple(x + (y - x) * share for x, y in zip(a, b))


def smooth(share):
    """0 up to 1 along a curve with no slope at either end."""
    share = min(1.0, max(0.0, share))
    return share * share * (3.0 - 2.0 * share)


def along(stops, share):
    """The colour that the list of `(position, colour)` has at `share`, 0 to 1, going from one stop to the next in a straight line."""
    if share <= stops[0][0]:
        return stops[0][1]
    for (left, a), (right, b) in zip(stops, stops[1:]):
        if share <= right:
            return mix(a, b, (share - left) / max(right - left, 1e-9))
    return stops[-1][1]


def whole(colour):
    """A colour for Pillow: whole numbers held between 0 and 255."""
    return tuple(max(0, min(255, int(round(value)))) for value in colour)


def stops_of(*pairs):
    """Stops from `(position, "#rrggbb")` pairs."""
    return [(position, hexc(colour)) for position, colour in pairs]


# ---- the parts every scene is made of -------------------------------------------------------------------------------------------------------------------

def rows(stops, alpha=False):
    """A picture of the size of the scenes whose rows follow `stops`: `(position, colour)` from the top (0) to the foot (1); the colours have an alpha as a fourth number when `alpha`."""
    column = Image.new("RGBA" if alpha else "RGB", (1, HEIGHT))
    cells = column.load()
    for y in range(HEIGHT):
        cells[0, y] = whole(along(stops, y / (HEIGHT - 1)))
    return column.resize((WIDTH, HEIGHT), Image.NEAREST)


def disk(centre, radius):
    """A mask, white where a disk is, with an edge that is smooth and about a pixel wide."""
    sheet = Image.new("L", (WIDTH * 2, HEIGHT * 2), 0)
    x, y = centre[0] * 2, centre[1] * 2
    ImageDraw.Draw(sheet).ellipse((x - radius * 2, y - radius * 2, x + radius * 2, y + radius * 2), fill=255)
    return sheet.resize((WIDTH, HEIGHT), Image.BOX)


def blob(centre, half, soft):
    """A mask of a soft light: an ellipse of half the width and height `half`, blurred by `soft`. It is made at a quarter of the size and brought up, so that it is smooth by nature."""
    small = Image.new("L", (WIDTH // 4, HEIGHT // 4), 0)
    x, y = centre[0] / 4, centre[1] / 4
    ImageDraw.Draw(small).ellipse((x - half[0] / 4, y - half[1] / 4, x + half[0] / 4, y + half[1] / 4), fill=255)
    small = small.filter(ImageFilter.GaussianBlur(soft / 4))
    return small.resize((WIDTH, HEIGHT), Image.BICUBIC)


def scaled(mask, share):
    """The mask with every level multiplied by `share`."""
    return mask.point([int(round(level * share)) for level in range(256)])


def pour(picture, colour, mask):
    """`colour` laid over `picture` wherever `mask` is white (an RGB picture, changed in place)."""
    picture.paste(Image.new("RGB", picture.size, whole(colour)), (0, 0), mask)


def grain(picture, rng, amount):
    """The picture with a little noise added, a few levels either way and the same for the three colours: it hides the steps of a soft gradient and gives it a tooth."""
    one = Image.frombytes("L", picture.size, rng.randbytes(WIDTH * HEIGHT))
    two = Image.frombytes("L", picture.size, rng.randbytes(WIDTH * HEIGHT))
    triangle = ImageChops.add(one, two, scale=2.0)
    noise = triangle.point([int(round(128 + (level - 127.5) / 127.5 * amount)) for level in range(256)]).convert("RGB")
    return ImageChops.add(picture, noise, 1.0, -128)


def scatter(picture, rng, count, colour, reach, keep_clear=(), strength=1.0):
    """Stars over the top of the picture: `count` points, most of them faint, thinning out toward `reach` (the row where the sky is low), none inside the circles of `keep_clear`
    (`(x, y, radius)`)."""
    over = 2
    sheet = Image.new("L", (WIDTH * over, HEIGHT * over), 0)
    draw = ImageDraw.Draw(sheet)
    made = 0
    while made < count:
        x, y = rng.uniform(0, WIDTH), reach * rng.uniform(0, 1) ** 0.8
        if any(math.hypot(x - cx, y - cy) < radius for cx, cy, radius in keep_clear):
            continue
        made += 1
        size = rng.choice((0.5, 0.55, 0.7, 0.8, 1.0, 1.25)) * over
        light = int(255 * strength * min(1.0, rng.uniform(0.2, 1.0) ** 1.5 * 1.3) * (1 - 0.6 * (y / reach) ** 2))
        draw.ellipse((x * over - size, y * over - size, x * over + size, y * over + size), fill=light)
    pour(picture, colour, sheet.resize((WIDTH, HEIGHT), Image.BOX))


def sky_of(stops, lights=(), disks=(), stars=None, grain_of=2.0, rng=None, details=()):
    """The sky: the rows of `stops`, then each light `(centre, half, soft, colour, share)`, each disk `(centre, radius, colour)`, the stars `(count, colour, reach, keep_clear,
    strength)`, whatever else the `details` (functions of the picture) draw, and the grain."""
    picture = rows(stops)
    for centre, half, soft, colour, share in lights:
        pour(picture, colour, scaled(blob(centre, half, soft), share))
    for centre, radius, colour in disks:
        pour(picture, colour, disk(centre, radius))
    if stars:
        count, colour, reach, keep_clear, strength = stars
        scatter(picture, rng, count, colour, reach, keep_clear, strength)
    for detail in details:
        detail(picture)
    return grain(picture, rng, grain_of)


# ---- ridgelines ---------------------------------------------------------------------------------------------------------------------------------------

def ridgeline(rng, base, amp, rough, tilt=0.0, steps=11):
    """The height, in pixels from the top, of a ridge at each column. It is made by midpoint displacement: the line has two ends, and each halving moves its new middle by a random
    amount that is `rough` times what the one before moved by, so that a high number is a jagged ridge and a low one a soft one. The line is then brought to `base` plus or minus
    `amp`, and `tilt` takes it down by that many pixels toward the right (and up toward the left) in a straight line."""
    count = 2 ** steps
    points = [0.0] * (count + 1)
    points[0], points[count] = rng.uniform(-1, 1), rng.uniform(-1, 1)
    spread, step = 1.0, count
    while step > 1:
        half = step // 2
        for at in range(half, count, step):
            points[at] = (points[at - half] + points[at + half]) / 2 + rng.uniform(-spread, spread)
        spread *= rough
        step = half
    low, high = min(points), max(points)
    points = [(point - low) / (high - low) * 2 - 1 for point in points]
    line = []
    for x in range(WIDTH):
        at = x / (WIDTH - 1) * count
        left = int(at)
        share = at - left
        right = min(left + 1, count)
        line.append(base + amp * (points[left] * (1 - share) + points[right] * share) + tilt * (x / (WIDTH - 1) - 0.5))
    return line


def dune_line(rng, base, amp, count):
    """The edge of a row of about `count` dunes: three waves of different lengths laid together, each leaning to one side (a dune is steeper on the side the wind leaves it), with a
    little of the roughness of a ridge on the line so that no two crests are alike."""
    texture = ridgeline(rng, 0.0, amp * 0.06, 0.5)
    waves = [(WIDTH / count * rng.uniform(0.9, 1.15) * scale, rng.uniform(0, 2 * math.pi), weight) for scale, weight in ((1.0, 0.55), (0.55, 0.30), (0.3, 0.15))]
    line = []
    for x in range(WIDTH):
        lift = sum(weight * (math.sin(2 * math.pi * x / length + phase) + 0.34 * math.sin(4 * math.pi * x / length + 2 * phase + 0.6)) / 1.25 for length, phase, weight in waves)
        line.append(base - amp * lift + texture[x])
    return line


def headlands(line, lift, reach=2.0):
    """The ridge `line` raised at the two ends by up to `lift` pixels and left alone in the middle, so that two headlands stand either side of open water."""
    return [y - lift * min(1.0, abs(x / (WIDTH - 1) * 2 - 1) ** reach) for x, y in enumerate(line)]


def polygons_mask(polygons):
    """A mask that is white inside any of the polygons (lists of points in picture pixels)."""
    sheet = Image.new("L", (WIDTH * SUPER, HEIGHT * SUPER), 0)
    draw = ImageDraw.Draw(sheet)
    for polygon in polygons:
        draw.polygon([(x * SUPER, y * SUPER) for x, y in polygon], fill=255)
    return sheet.resize((WIDTH, HEIGHT), Image.BOX)


def sailboat(x, y, size):
    """The polygons of a sailboat seen from the side, on the waterline `y`: the hull, the mast, and the two sails."""
    unit = size / 100.0
    hull = [(x - 55 * unit, y - 9 * unit), (x + 60 * unit, y - 9 * unit), (x + 44 * unit, y + 2 * unit), (x - 40 * unit, y + 2 * unit)]
    mast = [(x - 1.2 * unit, y - 9 * unit), (x + 1.2 * unit, y - 9 * unit), (x + 0.8 * unit, y - 108 * unit), (x - 0.8 * unit, y - 108 * unit)]
    main = [(x + 4 * unit, y - 12 * unit), (x + 4 * unit, y - 102 * unit), (x + 50 * unit, y - 14 * unit)]
    jib = [(x - 4 * unit, y - 12 * unit), (x - 4 * unit, y - 92 * unit), (x - 46 * unit, y - 14 * unit)]
    return [hull, mast, main, jib]


def ground_mask(line, extra=()):
    """A mask that is white at and below the ridge `line`; `extra` are more polygons (lists of points in picture pixels) that are white too."""
    sheet = Image.new("L", (WIDTH * SUPER, HEIGHT * SUPER), 0)
    draw = ImageDraw.Draw(sheet)
    top = [(x * SUPER, y * SUPER) for x, y in enumerate(line)]
    draw.polygon(top + [(WIDTH * SUPER, HEIGHT * SUPER), (0, HEIGHT * SUPER)], fill=255)
    for polygon in extra:
        draw.polygon([(x * SUPER, y * SUPER) for x, y in polygon], fill=255)
    return sheet.resize((WIDTH, HEIGHT), Image.BOX)


def rim_of(mask, thick, soft=0.8):
    """The strip under the upper edge of `mask`, `thick` pixels deep: where light from above lies on a ridge."""
    moved = Image.new("L", mask.size, 0)
    moved.paste(mask, (0, thick))
    strip = ImageChops.subtract(mask, moved)
    return strip.filter(ImageFilter.GaussianBlur(soft)) if soft else strip


def pine(x, foot, height, width, rng):
    """The points of a pine seen from the side: a spire whose branches droop in tiers, each side a little different from the other, and the whole of it leaning a little."""
    tiers = rng.randint(6, 9)
    lean = rng.uniform(-0.06, 0.06) * height
    right, left = [], []
    for tier in range(tiers):
        share = (tier + 1) / tiers
        top = foot - height * (1 - (tier + 0.15) / tiers)
        bottom = foot - height * (1 - share)
        shift = lean * (1 - share)
        reach = width * (0.25 + 0.75 * share) * rng.uniform(0.8, 1.15)
        other = width * (0.25 + 0.75 * share) * rng.uniform(0.8, 1.15)
        notch = rng.uniform(0.35, 0.55)
        right += [(x + shift + reach * notch, top + (bottom - top) * 0.15), (x + shift + reach, bottom + (bottom - top) * 0.12)]
        left += [(x + shift - other * notch, top + (bottom - top) * 0.15), (x + shift - other, bottom + (bottom - top) * 0.12)]
    return [(x + lean, foot - height)] + right + [(x + width * 0.1, foot + 4), (x - width * 0.1, foot + 4)] + left[::-1]


def treeline(line, rng, size, spacing, sink=0.0):
    """Polygons of pines standing along the ridge `line`, one about every `spacing` pixels and `size` pixels tall on the average, each sunk `sink` pixels into the ridge."""
    polygons = []
    x = rng.uniform(0, spacing)
    while x < WIDTH:
        height = size * rng.uniform(0.6, 1.35)
        width = height * rng.uniform(0.2, 0.3)
        polygons.append(pine(x, line[int(min(WIDTH - 1, x))] + sink, height, width, rng))
        x += spacing * rng.uniform(0.5, 1.5)
    return polygons


# ---- layers -------------------------------------------------------------------------------------------------------------------------------------------

def below_the_edge(line, hold, fade):
    """A mask that goes from white to black down every column: white for `hold` pixels under the edge `line` and then fading out over `fade` pixels, which is the mist at the foot of a
    ridge. It follows the edge of the ridge, so a low part of the ridge keeps its edge as sharp as a high part does."""
    pad = HEIGHT
    strip = Image.new("L", (1, pad + HEIGHT * 2))
    cells = strip.load()
    for at in range(strip.height):
        under = at - pad
        cells[0, at] = int(round(255 * (1 - smooth((under - hold) / fade)))) if under >= 0 else 0
    ramp = Image.new("L", (WIDTH, HEIGHT))
    for x in range(WIDTH):
        top = pad - int(round(line[x]))
        ramp.paste(strip.crop((0, top, 1, top + HEIGHT)), (x, 0))
    return ramp


def far_ridge(sky_stops, line, extra, tint, haze, hold, fade, alpha=1.0, foot=None, mirror=0.0):
    """One ridge of the far layer: the body is `tint`, mixed toward the colour of the sky behind it by `haze`, more so as it goes down, and it dissolves as it goes down (it is
    whole for `hold` pixels under its edge and gone `fade` pixels after that). A ridge that stands in water has a `foot`, the row of the waterline: it ends there, dissolving
    over the last `fade` pixels, and `mirror` (an alpha) is how much of it lies again under the line, upside down. Returns the picture and its mask."""
    ground = ground_mask(line, extra)
    if foot is None:
        mask = ImageChops.multiply(ground, scaled(below_the_edge(line, hold, fade), alpha))
    else:
        ramp = Image.new("L", (1, HEIGHT))
        cells = ramp.load()
        for y in range(HEIGHT):
            cells[0, y] = int(round(255 * alpha * (1 - smooth((y - (foot - fade)) / fade)))) if y < foot else 0
        mask = ImageChops.multiply(ground, ramp.resize((WIDTH, HEIGHT), Image.NEAREST))
        if mirror:
            flipped = mask.transpose(Image.FLIP_TOP_BOTTOM)
            under = Image.new("L", (WIDTH, HEIGHT), 0)
            under.paste(flipped, (0, int(round(2 * foot - HEIGHT + 1))))
            fall = Image.new("L", (1, HEIGHT))
            cells = fall.load()
            for y in range(HEIGHT):
                cells[0, y] = int(round(255 * mirror * (1 - smooth((y - foot) / (HEIGHT * 0.2))))) if y >= foot else 0
            under = ImageChops.multiply(under, fall.resize((WIDTH, HEIGHT), Image.NEAREST)).filter(ImageFilter.GaussianBlur(2.2))
            mask = ImageChops.lighter(mask, under)
    crest = min(line)
    stops = []
    for y in range(0, HEIGHT, 6):
        sky = along(sky_stops, y / (HEIGHT - 1))
        stops.append((y / (HEIGHT - 1), whole(mix(tint, sky, haze * (0.5 + 0.5 * smooth((y - crest) / (hold + fade))))) + (255,)))
    stops.append((1.0, stops[-1][1]))
    return rows(stops, alpha=True), mask


def near_ridge(line, extra, stops, rim=None, rim_thick=3, rim_share=0.5):
    """The ridge in front: opaque, with the colours of `stops` down its height and a strip of light under its edge, `rim`, a colour."""
    mask = ground_mask(line, extra)
    strip = (rim_of(mask, rim_thick), rim, rim_share) if rim else None
    return mask, rows(stops, alpha=True), strip


def layer_of(shapes):
    """A transparent picture with the shapes laid over one another, the first at the back: each is `(mask, rows, rim)`, the body that `rows` gives wherever the mask is white, and
    the `rim` (`(mask, colour, share)`) lit over it where that is given."""
    layer = Image.new("RGBA", (WIDTH, HEIGHT), (0, 0, 0, 0))
    for mask, fill, rim in shapes:
        body = fill.copy()
        body.putalpha(ImageChops.multiply(fill.getchannel("A"), mask))
        layer = Image.alpha_composite(layer, body)
        if rim:
            strip, colour, share = rim
            light = Image.new("RGBA", (WIDTH, HEIGHT), whole(colour) + (255,))
            light.putalpha(scaled(ImageChops.multiply(strip, mask), share))
            layer = Image.alpha_composite(layer, light)
    return layer


def lit_slopes(line, reach, strength, side=1.0):
    """A mask of the light on the slopes of a ridge or a dune that face the light: it is strongest where the edge `line` climbs toward the light (`side` is 1 for light that comes from the left, -1 from the right)
    and fades `reach` pixels below the edge, so a dune has a bright face and a body, and a ridge has a lit flank, and not only a line along the top."""
    padded = np.pad(np.array(line, dtype=np.float64), 24, mode="edge")
    smoothed = np.convolve(padded, np.ones(49) / 49, mode="valid")
    slope = np.gradient(smoothed) * -side
    amount = np.clip((slope + 0.02) / 0.16, 0.0, 1.0)
    amount = np.convolve(np.pad(amount, 40, mode="edge"), np.ones(81) / 81, mode="valid") * strength
    depth = np.arange(HEIGHT, dtype=np.float64)[:, None] - np.array(line)[None, :]
    mask = amount[None, :] * np.exp(-np.clip(depth, 0, None) / reach) * (depth >= 0)
    return Image.fromarray(np.clip(np.rint(mask * 255), 0, 255).astype(np.uint8))


def far_layer(rng, sky_stops, ridges):
    """The far layer of a scene from the list of ridges, each a dictionary: where it stands (`base`, `amp`, as shares of the height), how rough (`rough`), its colour (`tint`), how
    hazy (`haze`), how long it keeps its colour under its edge and how long it takes to dissolve after that (`hold`, `fade`, shares of the height), and perhaps `tilt`, `lit` (the light on the
    flank that faces it: `(colour, reach as a share of the height, strength, side)`), `trees`
    (`size` and `spacing` in pixels), `alpha`, `lift` (a share of the height by which the two ends are raised, headlands), and `foot` and `mirror` for a ridge that stands in
    water."""
    shapes = []
    for ridge in ridges:
        line = ridgeline(rng, ridge["base"] * HEIGHT, ridge["amp"] * HEIGHT, ridge["rough"], ridge.get("tilt", 0.0) * HEIGHT)
        if "lift" in ridge:
            line = headlands(line, ridge["lift"] * HEIGHT)
        trees = ()
        if "trees" in ridge:
            size, spacing = ridge["trees"]
            trees = treeline(line, rng, size, spacing, sink=size * 0.2)
        foot = ridge["foot"] * HEIGHT if "foot" in ridge else None
        body, mask = far_ridge(sky_stops, line, trees, hexc(ridge["tint"]), ridge["haze"], ridge.get("hold", 0.05) * HEIGHT, ridge["fade"] * HEIGHT, ridge.get("alpha", 1.0), foot, ridge.get("mirror", 0.0))
        shapes.append((mask, body, None))
        if "lit" in ridge:
            colour, reach, strength, side = ridge["lit"]
            light = ImageChops.multiply(mask, lit_slopes(line, reach * HEIGHT, strength, side))
            shapes.append((light, rows([(0.0, hexc(colour, room=3) + (255.0,)), (1.0, hexc(colour, room=3) + (255.0,))], alpha=True), None))
    return layer_of(shapes)


# The scenes whose far and near pictures are kept as lossless WebP: the same pixels in a file a third to four fifths smaller than a PNG of them. The first eight stay PNG, as they were drawn.
WEBP_LAYERS = {"paper", "dunes", "inkwash", "cloudsea", "lanterns", "city"}


def save(picture, path, sky=False, quality=94, lossless=False):
    """Writes the picture as what it is for: the sky is opaque and goes as a WebP (a dark one lossless, because the blocks of a lossy one show in a gradient that runs over only a few dozen
    levels), a layer that has an alpha goes as a PNG, or as a lossless WebP where the name of the file says so (`WEBP_LAYERS`)."""
    if sky:
        picture.convert("RGB").save(path, "WEBP", lossless=lossless, quality=100 if lossless else quality, method=6)
    elif path.suffix == ".webp":
        picture.save(path, "WEBP", lossless=True, quality=100, method=6)
    else:
        picture.save(path, "PNG", optimize=True)


# ---- the scenes ---------------------------------------------------------------------------------------------------------------------------------------

def seeded(scene, part):
    """The generator of one picture: the same for the same scene and part on every run, and different from every other."""
    return random.Random(f"project-grounds/{scene}/{part}")


def opaque(*pairs, room=1.0):
    """Stops for a body with no alpha, from `(position, "#rrggbb")` pairs; a thin body (a pier, a boat) is given `room`, because it covers only a little of a block."""
    return [(position, hexc(colour, room) + (255.0,)) for position, colour in pairs]


def streaks(*each):
    """Lights that are long and thin, clouds that the sun lies along: each `(centre, length, thickness, colour, share)`."""
    return [(centre, (length / 2, thick / 2), thick * 0.8, hexc(colour, room=3), share) for centre, length, thick, colour, share in each]


def moon_face(centre, radius, shade):
    """The marks on a moon: its edge a little darker than its middle, and four soft patches of the colour `shade`."""
    def draw(picture):
        face = disk(centre, radius)
        middle = blob(centre, (radius * 0.72, radius * 0.72), radius * 0.30)
        pour(picture, shade, scaled(ImageChops.subtract(face, middle), 0.30))
        for dx, dy, size in ((-0.30, -0.18, 0.34), (0.26, -0.34, 0.22), (0.12, 0.30, 0.30), (-0.38, 0.26, 0.17)):
            patch = blob((centre[0] + dx * radius, centre[1] + dy * radius), (size * radius, size * radius * 0.8), radius * 0.14)
            pour(picture, shade, scaled(ImageChops.multiply(patch, face), 0.34))
    return draw


def night():
    sky = stops_of((0.0, "#03050e"), (0.34, "#070d24"), (0.62, "#1c3066"), (0.72, "#2e4c92"), (1.0, "#050814"))
    moon = (1230, 250)
    picture = sky_of(
        sky,
        lights=[(moon, (330, 330), 190, hexc("#7f97cf"), 0.26), (moon, (150, 150), 90, hexc("#b5c6ee"), 0.30), ((960, 700), (900, 150), 140, hexc("#34457a"), 0.22)],
        disks=[(moon, 44, hexc("#c6dcff"))],
        stars=(430, hexc("#dfe7ff", room=40), 560, [(moon[0], moon[1], 130)], 1.0),
        rng=seeded("night", "sky"),
        details=[moon_face(moon, 44, hexc("#97a6c6"))],
    )
    far = far_layer(seeded("night", "far"), sky, [
        dict(base=0.605, amp=0.045, rough=0.55, tint="#18284e", haze=0.50, fade=0.22),
        dict(base=0.655, amp=0.050, rough=0.55, tint="#101c3a", haze=0.40, fade=0.24),
        dict(base=0.705, amp=0.045, rough=0.58, tint="#0a1228", haze=0.30, fade=0.26),
    ])
    line = ridgeline(seeded("night", "near"), 0.83 * HEIGHT, 0.06 * HEIGHT, 0.55, tilt=0.05 * HEIGHT)
    near = layer_of([near_ridge(line, (), opaque((0.0, "#060914"), (0.55, "#04060d"), (1.0, "#03040a")), rim=hexc("#6a84c4", room=6), rim_thick=3, rim_share=0.45)])
    return picture, far, near


def dusk():
    sky = stops_of((0.0, "#0d0c2a"), (0.28, "#241b4a"), (0.46, "#58306a"), (0.58, "#b0506a"), (0.645, "#e07a60"), (0.70, "#4a2a5a"), (1.0, "#150f26"))
    sun = (760, 640)
    picture = sky_of(
        sky,
        lights=[(sun, (620, 240), 230, hexc("#ff6a64"), 0.50), (sun, (220, 130), 110, hexc("#ff8a6a"), 0.55)]
        + streaks(((1180, 470), 700, 22, "#ff7a7a", 0.16), ((420, 400), 520, 18, "#e56a7a", 0.14), ((1450, 560), 520, 16, "#ff8f78", 0.16)),
        rng=seeded("dusk", "sky"),
    )
    far = far_layer(seeded("dusk", "far"), sky, [
        dict(base=0.625, amp=0.040, rough=0.55, tint="#34204a", haze=0.45, fade=0.22),
        dict(base=0.675, amp=0.050, rough=0.55, tint="#1e1536", haze=0.35, fade=0.24),
        dict(base=0.725, amp=0.050, rough=0.58, tint="#170f2a", haze=0.25, fade=0.26),
    ])
    line = ridgeline(seeded("dusk", "near"), 0.835 * HEIGHT, 0.06 * HEIGHT, 0.55, tilt=-0.04 * HEIGHT)
    near = layer_of([near_ridge(line, (), opaque((0.0, "#0b0816"), (0.55, "#080610"), (1.0, "#05040b")), rim=hexc("#e58f72", room=6), rim_thick=3, rim_share=0.5)])
    return picture, far, near


def dawn():
    sky = stops_of((0.0, "#2f3f6d"), (0.28, "#566798"), (0.46, "#9e89a9"), (0.58, "#e7b196"), (0.645, "#f4cfa4"), (0.70, "#9c8aa0"), (1.0, "#55506f"))
    sun = (1180, 628)
    picture = sky_of(
        sky,
        lights=[(sun, (600, 220), 230, hexc("#ffd3a2"), 0.50), (sun, (200, 110), 100, hexc("#fff0cf"), 0.50)]
        + streaks(((760, 470), 640, 20, "#f9d3b8", 0.20), ((1380, 420), 520, 16, "#f3c2b2", 0.16), ((300, 520), 420, 14, "#f7d6bf", 0.16)),
        disks=[(sun, 50, hexc("#fff3d8"))],
        rng=seeded("dawn", "sky"),
    )
    far = far_layer(seeded("dawn", "far"), sky, [
        dict(base=0.625, amp=0.040, rough=0.55, tint="#9d96b4", haze=0.55, fade=0.22),
        dict(base=0.675, amp=0.050, rough=0.55, tint="#7c7ba2", haze=0.45, fade=0.24),
        dict(base=0.725, amp=0.050, rough=0.58, tint="#5f6890", haze=0.35, fade=0.26),
    ])
    line = ridgeline(seeded("dawn", "near"), 0.835 * HEIGHT, 0.06 * HEIGHT, 0.55, tilt=0.04 * HEIGHT)
    near = layer_of([near_ridge(line, (), opaque((0.0, "#2e3a5c"), (0.55, "#252f4e"), (1.0, "#1d2640")), rim=hexc("#f6bf9c", room=6), rim_thick=3, rim_share=0.5)])
    return picture, far, near


def paper_edge(rng, base, amp, tilt=0.0):
    """The edge of a sheet of paper that has been torn along a line: a slow ridge, and a rough fine fibre on it that is a few pixels deep."""
    slow = ridgeline(rng, base, amp, 0.52, tilt)
    fine = ridgeline(rng, 0.0, 0.0045 * HEIGHT, 0.82)
    return [y + fine[x] for x, y in enumerate(slow)]


def paper_fibres(picture, rng, count):
    """Short faint hairs, light and dark, over a paper picture (changed in place), such as the fibres of a handmade sheet: they are what makes it paper and not a gradient."""
    sheet = Image.new("L", (WIDTH * 2, HEIGHT * 2), 128)
    draw = ImageDraw.Draw(sheet)
    for _ in range(count):
        x, y = rng.uniform(0, WIDTH), rng.uniform(0, HEIGHT)
        angle = rng.uniform(0, math.pi)
        length = rng.uniform(8, 38)
        level = rng.choice((116, 120, 124, 133, 137, 141))
        draw.line([(x * 2, y * 2), ((x + math.cos(angle) * length) * 2, (y + math.sin(angle) * length) * 2)], fill=level, width=2)
    fibres = sheet.resize((WIDTH, HEIGHT), Image.BOX).convert("RGB")
    picture.paste(ImageChops.add(picture, fibres, 1.0, -128))


def paper():
    """Layers of cut paper in sage and cream under a pale sun: each ridge a torn sheet with a bright thin edge that casts a soft shadow on the sheet behind it, paper pines
    along the two ends of the nearest, and a sky that is a sheet with fibres in it."""
    sky = stops_of((0.0, "#f1ece0"), (0.45, "#eee7d6"), (0.62, "#e8dfca"), (0.70, "#ddd3bc"), (1.0, "#d3c9b2"))
    sun = (1200, 330)
    picture = sky_of(
        sky,
        lights=[(sun, (360, 360), 200, hexc("#f4dcb8"), 0.55)],
        disks=[(sun, 70, hexc("#f9f4e8"))],
        grain_of=3.4,
        rng=seeded("paper", "sky"),
    )
    paper_fibres(picture, seeded("paper", "fibres"), 5200)
    shade = hexc("#5f6e62", room=9)

    def sheet(shapes, line, body, rim, rim_thick, cast):
        """Lays one sheet on the list: first the shadow it casts on what is behind it, then its body and the bright thin edge."""
        mask = ground_mask(line)
        lifted = Image.new("L", mask.size, 0)
        lifted.paste(mask, (0, -cast))
        shadow = scaled(ImageChops.subtract(lifted, mask).filter(ImageFilter.GaussianBlur(cast * 0.55)), 0.34)
        shapes.append((shadow, rows([(0.0, whole(shade) + (255.0,)), (1.0, whole(shade) + (255.0,))], alpha=True), None))
        shapes.append(near_ridge(line, (), body, rim=hexc("#fffdf6", room=6), rim_thick=rim_thick, rim_share=rim))

    rng = seeded("paper", "far")
    shapes = []
    for base, amp, stops in (
        (0.600, 0.050, ((0.0, "#cfd6cb"), (1.0, "#c3cbc0"))),
        (0.665, 0.055, ((0.0, "#b9c4b9"), (1.0, "#adb9ae"))),
        (0.730, 0.050, ((0.0, "#a4b3a6"), (1.0, "#98a89b"))),
    ):
        sheet(shapes, paper_edge(rng, base * HEIGHT, amp * HEIGHT), opaque(*stops), 0.8, 2, 7)
    far = layer_of(shapes)
    rng = seeded("paper", "near")
    line = paper_edge(rng, 0.835 * HEIGHT, 0.06 * HEIGHT, tilt=-0.03 * HEIGHT)
    pines = [polygon for polygon in treeline(line, rng, 120, 80, sink=24) if polygon[0][0] < 0.24 * WIDTH or polygon[0][0] > 0.78 * WIDTH]
    shapes = []
    sheet(shapes, line, opaque((0.0, "#7c8c7d"), (0.55, "#6f7f71"), (1.0, "#657565")), 0.9, 3, 10)
    cut = polygons_mask(pines)
    shapes.append((cut, rows(opaque((0.0, "#5f7262"), (1.0, "#4f6252"), room=1.7), alpha=True), None))
    near = layer_of(shapes)
    return picture, far, near


def ripples(rng, top, foot, colour, share, count, length=(120, 520)):
    """Lights that are long and thin on a stretch of water between the rows `top` and `foot`: more of them, and shorter, toward the far side."""
    lights = []
    for _ in range(count):
        near = rng.random() ** 0.8
        y = top + (foot - top) * near
        long = rng.uniform(*length) * (0.35 + 0.65 * near)
        lights.append(((rng.uniform(0, WIDTH), y), (long / 2, 1.6 + 3.0 * near), 3.0 + 4.0 * near, hexc(colour, room=4), share * rng.uniform(0.4, 1.0)))
    return lights


def fjord():
    sky = stops_of((0.0, "#050a14"), (0.30, "#0c1c30"), (0.50, "#1f4a68"), (0.60, "#3a7a96"), (0.70, "#1c4058"), (0.86, "#0e2236"), (1.0, "#060f1a"))
    sun = (720, 360)
    rng = seeded("fjord", "sky")
    picture = sky_of(
        sky,
        lights=[(sun, (480, 300), 200, hexc("#9fd6f0"), 0.30), (sun, (180, 120), 100, hexc("#cfe9ff"), 0.42), ((960, 560), (900, 60), 70, hexc("#a6d4e6"), 0.35)]
        + ripples(rng, 0.66 * HEIGHT, 0.90 * HEIGHT, "#dfe9ee", 0.10, 90)
        + streaks(((1280, 250), 760, 18, "#cfdbe3", 0.12), ((520, 190), 560, 14, "#cfdbe3", 0.10)),
        disks=[(sun, 52, hexc("#bfe6ff"))],
        rng=rng,
    )
    far = far_layer(seeded("fjord", "far"), sky, [
        dict(base=0.44, amp=0.15, rough=0.52, tint="#0e2a3c", haze=0.42, hold=0.10, fade=0.20, foot=0.615, mirror=0.30),
        dict(base=0.50, amp=0.15, rough=0.50, tint="#091c2a", haze=0.30, hold=0.10, fade=0.18, foot=0.635, mirror=0.34),
        dict(base=0.57, amp=0.12, rough=0.52, tint="#07151f", haze=0.20, hold=0.10, fade=0.15, foot=0.66, mirror=0.38),
    ])
    rng = seeded("fjord", "near")
    line = ridgeline(rng, 0.86 * HEIGHT, 0.06 * HEIGHT, 0.5, tilt=-0.34 * HEIGHT)
    trees = treeline(line, rng, 66, 17, sink=10)
    near = layer_of([near_ridge(line, trees, opaque((0.0, "#050c14"), (0.5, "#040910"), (1.0, "#03070c")), rim=hexc("#86a6bf", room=6), rim_thick=3, rim_share=0.40)])
    return picture, far, near


def slip_line(rng, base, amp, widths, lean=0.72):
    """The edge of a row of dunes with a long windward slope and a short slip face: each is `widths` wide (the least and the most) and up to `amp` tall, its crest `lean` of the way along it, so that the wind
    can be seen in the shape, and the crests are a little rounded and a little rough."""
    line = [float(base)] * WIDTH
    x = -rng.uniform(0, widths[1])
    while x < WIDTH:
        width = rng.uniform(*widths)
        height = amp * rng.uniform(0.55, 1.0)
        for at in range(max(0, int(x)), min(WIDTH, int(x + width) + 1)):
            share = min(1.0, max(0.0, (at - x) / width))
            rise = (share / lean) ** 1.3 if share < lean else 1 - ((share - lean) / (1 - lean)) ** 0.75
            line[at] = base - height * rise
        x += width
    padded = [line[0]] * 8 + line + [line[-1]] * 8
    soft = [sum(padded[at:at + 17]) / 17 for at in range(WIDTH)]
    texture = ridgeline(rng, 0.0, amp * 0.05, 0.5)
    return [y + texture[at] for at, y in enumerate(soft)]


def dunes_lines(rng, mask, base, count, gap, share):
    """Thin lines that follow a dune's edge down its side, as the wind leaves them: `count` copies of the edge, each `gap` pixels (and a little more each time) below the one before."""
    sheet = Image.new("L", (WIDTH * SUPER, HEIGHT * SUPER), 0)
    draw = ImageDraw.Draw(sheet)
    for number in range(1, count + 1):
        drop = gap * number * (1 + 0.12 * number)
        draw.line([(x * SUPER, (y + drop + 2.5 * math.sin(x / 140.0 + number)) * SUPER) for x, y in enumerate(base)], fill=255, width=SUPER + 1)
    lines = sheet.resize((WIDTH, HEIGHT), Image.BOX).filter(ImageFilter.GaussianBlur(0.6))
    return scaled(ImageChops.multiply(lines, mask), share)


def dunes():
    """Dunes in the last light: long windward slopes that the sun lights and short slip faces in shade, three hazy rows far off and two near, the crests sharp, under a low sun
    in a sky from blue to peach."""
    sky = stops_of((0.0, "#3a4a70"), (0.30, "#6b7a9e"), (0.50, "#c9aeaa"), (0.60, "#eccaa0"), (0.665, "#f3d7ad"), (0.74, "#c99a79"), (1.0, "#84595a"))
    sun = (1040, 560)
    picture = sky_of(
        sky,
        lights=[(sun, (640, 260), 240, hexc("#ffd7a0"), 0.50), (sun, (210, 120), 100, hexc("#fff0cf"), 0.50)]
        + streaks(((420, 360), 560, 16, "#f0cdb8", 0.16), ((1500, 300), 640, 18, "#e9c4b6", 0.14)),
        disks=[(sun, 58, hexc("#fff2d6"))],
        rng=seeded("dunes", "sky"),
    )
    rng = seeded("dunes", "far")
    glow = lambda colour: rows([(0.0, hexc(colour, room=3) + (255.0,)), (1.0, hexc(colour, room=3) + (255.0,))], alpha=True)
    shapes = []
    for base, amp, widths, tint, haze, hold, fade, lit in (
        (0.655, 0.040, (260, 480), "#dcab8c", 0.60, 0.05, 0.20, ("#fff3e2", 0.040, 0.55)),
        (0.715, 0.055, (320, 560), "#c78f77", 0.48, 0.06, 0.22, ("#ffeadb", 0.050, 0.65)),
        (0.785, 0.070, (380, 640), "#ab7160", 0.36, 0.07, 0.24, ("#ffe6d2", 0.060, 0.75)),
    ):
        line = slip_line(rng, base * HEIGHT, amp * HEIGHT, widths)
        body, mask = far_ridge(sky, line, (), hexc(tint), haze, hold * HEIGHT, fade * HEIGHT)
        shapes.append((mask, body, None))
        colour, reach, strength = lit
        shapes.append((ImageChops.multiply(mask, lit_slopes(line, reach * HEIGHT, strength, 1.0)), glow(colour), None))
    far = layer_of(shapes)
    rng = seeded("dunes", "near")
    back = slip_line(rng, 0.865 * HEIGHT, 0.085 * HEIGHT, (420, 720))
    front = slip_line(rng, 0.975 * HEIGHT, 0.070 * HEIGHT, (520, 900))
    back_mask, front_mask = ground_mask(back), ground_mask(front)
    shapes = [
        near_ridge(back, (), opaque((0.0, "#a06a50"), (0.5, "#7c5040"), (1.0, "#5e3f35")), rim=hexc("#f8cc9c", room=6), rim_thick=5, rim_share=0.70),
        (ImageChops.multiply(back_mask, lit_slopes(back, 0.14 * HEIGHT, 0.95, 1.0)), glow("#ffe2c8"), None),
        near_ridge(front, (), opaque((0.0, "#5c3c2e"), (0.5, "#46302a"), (1.0, "#352420")), rim=hexc("#e6a884", room=6), rim_thick=4, rim_share=0.55),
        (ImageChops.multiply(front_mask, lit_slopes(front, 0.11 * HEIGHT, 0.90, 1.0)), glow("#ffd6ba"), None),
    ]
    layer = layer_of(shapes)
    wind = Image.new("RGBA", (WIDTH, HEIGHT), whole(hexc("#f0b890")) + (255,))
    wind.putalpha(dunes_lines(rng, back_mask, back, 6, 15, 0.20))
    layer = Image.alpha_composite(layer, wind)
    return picture, far, layer


def forest():
    sky = stops_of((0.0, "#04080a"), (0.34, "#0a1c1c"), (0.54, "#1e4a3e"), (0.63, "#3a7a5a"), (0.70, "#1e4a3c"), (0.86, "#0c2a24"), (1.0, "#071513"))
    sun = (1180, 400)
    picture = sky_of(
        sky,
        lights=[(sun, (520, 300), 220, hexc("#a8e0c8"), 0.38), (sun, (170, 120), 90, hexc("#d0f0e0"), 0.45), ((700, 640), (900, 70), 80, hexc("#b4e0c8"), 0.30)]
        + streaks(((620, 420), 700, 22, "#dfe8d8", 0.16), ((1300, 560), 620, 18, "#dfe8d8", 0.16)),
        disks=[(sun, 50, hexc("#c9f0e0"))],
        rng=seeded("forest", "sky"),
    )
    far = far_layer(seeded("forest", "far"), sky, [
        dict(base=0.575, amp=0.035, rough=0.55, tint="#103228", haze=0.40, hold=0.06, fade=0.20, trees=(20, 7)),
        dict(base=0.635, amp=0.040, rough=0.55, tint="#0c261f", haze=0.30, hold=0.07, fade=0.22, trees=(32, 10)),
        dict(base=0.700, amp=0.045, rough=0.58, tint="#081a16", haze=0.20, hold=0.08, fade=0.24, trees=(50, 15)),
    ])
    rng = seeded("forest", "near")
    back = ridgeline(rng, 0.84 * HEIGHT, 0.03 * HEIGHT, 0.5, tilt=-0.02 * HEIGHT)
    front = ridgeline(rng, 0.90 * HEIGHT, 0.025 * HEIGHT, 0.5, tilt=0.03 * HEIGHT)
    near = layer_of([
        near_ridge(back, treeline(back, rng, 150, 30, sink=16), opaque((0.0, "#07120f"), (0.5, "#050d0b"), (1.0, "#040a08")), rim=hexc("#8bb6a0", room=6), rim_thick=2, rim_share=0.30),
        near_ridge(front, treeline(front, rng, 215, 62, sink=24), opaque((0.0, "#040a09"), (0.5, "#030807"), (1.0, "#020504")), rim=hexc("#79a58f", room=6), rim_thick=3, rim_share=0.34),
    ])
    return picture, far, near


def harbor():
    sky = stops_of((0.0, "#27384f"), (0.28, "#4b6280"), (0.46, "#9a9fae"), (0.56, "#e2bfa4"), (0.60, "#f0cfa8"), (0.605, "#d6ab93"), (0.70, "#8a8196"), (0.84, "#4b5a74"), (1.0, "#27344b"))
    sun = (1180, 586)
    rng = seeded("harbor", "sky")
    picture = sky_of(
        sky,
        lights=[(sun, (600, 220), 220, hexc("#ffd3a0"), 0.42), (sun, (190, 100), 90, hexc("#fff0cf"), 0.46)]
        + streaks(((560, 430), 640, 18, "#f2cdb4", 0.16), ((1500, 380), 520, 14, "#f0c8b0", 0.14))
        + [((sun[0], 770), (46, 150), 40, hexc("#ffe0b0"), 0.34)]
        + ripples(rng, 0.62 * HEIGHT, 0.92 * HEIGHT, "#f3d2ae", 0.14, 70, (100, 380))
        + ripples(rng, 0.62 * HEIGHT, 0.92 * HEIGHT, "#9fb0c4", 0.10, 40, (140, 460)),
        disks=[(sun, 40, hexc("#fff1d2"))],
        rng=rng,
    )
    waterline = 0.603
    rng = seeded("harbor", "far")
    far = far_layer(rng, sky, [
        dict(base=0.590, amp=0.022, rough=0.45, tint="#a79fb0", haze=0.55, hold=0.03, fade=0.05, foot=waterline, mirror=0.22, lift=0.05),
        dict(base=0.600, amp=0.020, rough=0.45, tint="#8b869f", haze=0.45, hold=0.03, fade=0.05, foot=waterline + 0.004, mirror=0.26, lift=0.025),
    ])
    # The hint line of the empty Thread runs along the waterline from the left edge of the reading column, so the boats stand to the right of it, with the sun, and none crosses a word.
    boats = []
    for x, y, size in ((940, 0.609, 34), (1330, 0.617, 56), (1640, 0.611, 44)):
        boats += sailboat(x, y * HEIGHT, size)
    boat_body = rows([(0.0, hexc("#6d6a86", room=2.5) + (255.0,)), (1.0, hexc("#6d6a86", room=2.5) + (255.0,))], alpha=True)
    far = Image.alpha_composite(far, layer_of([(scaled(polygons_mask(boats), 0.92), boat_body, None)]))

    rng = seeded("harbor", "near")
    # A jetty that runs out toward the horizon from the lower left, on posts, with a lamp at its end.
    tip = (1120, 0.705 * HEIGHT)
    start = (-40, 0.845 * HEIGHT)
    def deck(x):
        return start[1] + (tip[1] - start[1]) * (x - start[0]) / (tip[0] - start[0])
    def thick(x):
        return 4 + 15 * (1 - (x - start[0]) / (tip[0] - start[0])) ** 1.4
    xs = list(range(start[0], tip[0] + 1, 10))
    plank = [(x, deck(x)) for x in xs] + [(x, deck(x) + thick(x)) for x in reversed(xs)]
    shapes = [plank]
    for number in range(0, 12):
        x = start[0] + (tip[0] - start[0]) * (1 - 0.82 ** number) / (1 - 0.82 ** 12) * 1.0
        reach = 1 - (x - start[0]) / (tip[0] - start[0])
        width = 3 + 8 * reach
        top = deck(x) + thick(x) - 1
        shapes.append([(x - width / 2, top), (x + width / 2, top), (x + width / 2 * 0.8, top + 22 + 120 * reach), (x - width / 2 * 0.8, top + 22 + 120 * reach)])
    lamp_x, lamp_y = tip[0] - 40, deck(tip[0] - 40)
    shapes.append([(lamp_x - 1.6, lamp_y), (lamp_x + 1.6, lamp_y), (lamp_x + 1.4, lamp_y - 44), (lamp_x - 1.4, lamp_y - 44)])
    shapes.append([(lamp_x - 7, lamp_y - 44), (lamp_x + 7, lamp_y - 44), (lamp_x + 5, lamp_y - 55), (lamp_x - 5, lamp_y - 55)])
    pier = polygons_mask(shapes)
    pier_body = rows(opaque((0.0, "#2a2a42"), (1.0, "#1b1d32"), room=2.2), alpha=True)
    rocks = ridgeline(rng, 0.955 * HEIGHT, 0.028 * HEIGHT, 0.5, tilt=-0.03 * HEIGHT)
    near = layer_of([(pier, pier_body, (rim_of(pier, 2), hexc("#f2c9a2"), 0.45)), near_ridge(rocks, (), opaque((0.0, "#1d2033"), (1.0, "#14172a")), rim=hexc("#d9b199", room=6), rim_thick=3, rim_share=0.35)])
    return picture, far, near


def pine_branch(rng, start, end, bend, thick, reach):
    """A mask of a pine branch in ink, from `start` to `end` (points in picture pixels) with its middle pushed `bend` pixels to one side: a stem that tapers from `thick`, short
    twigs that leave it on both sides and each end in a fan of needles `reach` pixels long. Drawn at three times the size and brought down, so that every needle is smooth."""
    sheet = Image.new("L", (WIDTH * SUPER, HEIGHT * SUPER), 0)
    draw = ImageDraw.Draw(sheet)
    (x0, y0), (x1, y1) = start, end
    length = math.hypot(x1 - x0, y1 - y0)
    nx, ny = -(y1 - y0) / length, (x1 - x0) / length
    middle = ((x0 + x1) / 2 + nx * bend, (y0 + y1) / 2 + ny * bend)

    def at(share):
        return (
            (1 - share) ** 2 * x0 + 2 * (1 - share) * share * middle[0] + share ** 2 * x1,
            (1 - share) ** 2 * y0 + 2 * (1 - share) * share * middle[1] + share ** 2 * y1,
        )

    def stroke(a, b, width):
        draw.line([(a[0] * SUPER, a[1] * SUPER), (b[0] * SUPER, b[1] * SUPER)], fill=255, width=max(1, int(round(width * SUPER))))

    def fan(root, heading, size, count):
        for number in range(count):
            turn = heading + (number / max(count - 1, 1) - 0.5) * math.radians(rng.uniform(70, 100))
            long = size * rng.uniform(0.7, 1.15)
            tip = (root[0] + math.cos(turn) * long, root[1] + math.sin(turn) * long)
            stroke(root, tip, rng.uniform(0.8, 1.25))

    steps = 60
    for number in range(steps):
        stroke(at(number / steps), at((number + 1) / steps), thick * (1 - 0.8 * number / steps))
    for number in range(1, 22):
        share = 0.06 + 0.9 * number / 22
        root = at(share)
        ahead = at(min(1.0, share + 0.01))
        along = math.atan2(ahead[1] - root[1], ahead[0] - root[0])
        for side in (-1, 1):
            if rng.random() < 0.22:
                continue
            heading = along + side * math.radians(rng.uniform(35, 70))
            run = reach * rng.uniform(0.9, 1.7) * (1.15 - 0.7 * share)
            tip = (root[0] + math.cos(heading) * run, root[1] + math.sin(heading) * run)
            stroke(root, tip, max(1.0, thick * 0.32 * (1 - share)))
            fan(tip, heading, reach, rng.randint(6, 9))
    fan(at(1.0), math.atan2(y1 - at(0.97)[1], x1 - at(0.97)[0]), reach * 1.1, 11)
    return sheet.resize((WIDTH, HEIGHT), Image.BOX)


def crag(corners, rng, rough, depth=5):
    """The points of a rock edge through `corners` (points in picture pixels): each side is halved `depth` times and every new middle is pushed off the side by a random amount that
    is `rough` of the side's length, less at each halving, so that the edge is broken like a cliff and not drawn with a ruler."""
    points = list(corners)
    spread = rough
    for _ in range(depth):
        more = []
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            length = math.hypot(x1 - x0, y1 - y0)
            nx, ny = -(y1 - y0) / max(length, 1e-9), (x1 - x0) / max(length, 1e-9)
            push = rng.uniform(-1, 1) * spread * length
            more += [(x0, y0), ((x0 + x1) / 2 + nx * push, (y0 + y1) / 2 + ny * push)]
        points = more + [points[-1]]
        spread *= 0.62
    return points


def brush_marks(edge, rng, count, reach, share):
    """A mask of thin curved strokes that follow `edge` (a list of points) a little below it and shorter the lower they are, the marks that a brush leaves on a rock: `count` of them, up to
    `reach` pixels under the edge, each as strong as up to `share` of white."""
    sheet = Image.new("L", (WIDTH * SUPER, HEIGHT * SUPER), 0)
    draw = ImageDraw.Draw(sheet)
    for _ in range(count):
        start = rng.randint(0, max(1, len(edge) - 40))
        run = rng.randint(14, 34)
        down = rng.uniform(10, reach)
        points = []
        for at in range(start, min(len(edge), start + run)):
            x, y = edge[at]
            points.append(((x + down * 0.35) * SUPER, (y + down) * SUPER))
        if len(points) > 3:
            draw.line(points, fill=int(255 * share * rng.uniform(0.5, 1.0)), width=int(SUPER * rng.uniform(1.0, 2.2)), joint="curve")
    return sheet.resize((WIDTH, HEIGHT), Image.BOX)


def inkwash():
    """Ink on rice paper: a pale sheet with a small red sun, three ranks of mountains in thinning grey-blue wash that rise at the two sides and leave mist in the middle, and
    the only dark of the scene in two corners, a pine branch at the top left and a rock of wash and brush marks at the bottom right."""
    sky = stops_of((0.0, "#f4f0e6"), (0.50, "#f0e8d8"), (0.66, "#ece2cf"), (1.0, "#e6dac4"))
    sun = (1570, 250)
    picture = sky_of(
        sky,
        lights=[(sun, (300, 260), 190, hexc("#f6d9b4"), 0.50)] + streaks(((520, 250), 640, 18, "#d8d2c4", 0.22), ((1130, 400), 520, 14, "#d8d2c4", 0.18), ((420, 480), 420, 12, "#d8d2c4", 0.16)),
        disks=[(sun, 36, (205.0, 74.0, 50.0))],
        grain_of=3.0,
        rng=seeded("inkwash", "sky"),
    )
    far = far_layer(seeded("inkwash", "far"), sky, [
        dict(base=0.470, amp=0.080, rough=0.66, tint="#a8b3b7", haze=0.50, hold=0.04, fade=0.34, lift=0.20),
        dict(base=0.560, amp=0.075, rough=0.64, tint="#8999a1", haze=0.38, hold=0.05, fade=0.32, lift=0.17),
        dict(base=0.660, amp=0.070, rough=0.62, tint="#6b7f88", haze=0.26, hold=0.06, fade=0.30, lift=0.13),
    ])
    rng = seeded("inkwash", "near")
    ink = opaque((0.0, "#2a373d"), (1.0, "#33424a"), room=8)
    twig = pine_branch(rng, (-60, 70), (560, 235), -70, 7, 34)
    twig = ImageChops.lighter(twig, pine_branch(rng, (-60, 260), (330, 360), -40, 5, 26))
    edge = crag([(0.665 * WIDTH, HEIGHT + 30), (0.705 * WIDTH, 0.86 * HEIGHT), (0.775 * WIDTH, 0.745 * HEIGHT), (0.86 * WIDTH, 0.70 * HEIGHT), (WIDTH + 40, 0.60 * HEIGHT)], rng, 0.11)
    rock = polygons_mask([edge + [(WIDTH + 40, HEIGHT + 30)]])
    wash = opaque((0.0, "#a9b5b9"), (1.0, "#c9d1d3"))
    near = layer_of([
        (twig, rows(ink, alpha=True), None),
        (rock, rows(wash, alpha=True), (rim_of(rock, 3, soft=0.6), hexc("#2a373d", room=8), 0.85)),
        (brush_marks(edge, rng, 70, 190, 0.55), rows(ink, alpha=True), None),
    ])
    return picture, far, near


def fbm(rng, across, octaves=6, gain=0.5, tall=0.5):
    """Smooth noise, 0 to 1, the size of the picture: `octaves` sheets of random values brought up smoothly, the first with `across` cells from side to side and each next twice as fine and `gain` times as strong.
    `tall` is how much taller than wide a cell is (under 1: stretched across, as a bank of cloud is)."""
    total = np.zeros((HEIGHT, WIDTH), dtype=np.float32)
    weight, norm = 1.0, 0.0
    for octave in range(octaves):
        cols = max(2, int(across * 2 ** octave))
        rows = max(2, int(cols * HEIGHT / WIDTH / tall))
        grid = np.array([[rng.random() for _ in range(cols + 2)] for _ in range(rows + 2)], dtype=np.float32)
        total += weight * np.asarray(Image.fromarray(grid).resize((WIDTH, HEIGHT), Image.BICUBIC), dtype=np.float32)
        norm += weight
        weight *= gain
    return np.clip(total / norm, 0.0, 1.0)


def soft_cloud(rng, top, band, lit, body, shade, towards, sky_stops=None, haze=0.0, fade=1.6, across=3, thin=0.62, glow=None):
    """A bank of cloud made of noise: its upper edge follows `top` (a height for every column) broken up by the noise, it is dense `band` pixels under the edge and dissolves below `fade` bands. Where the noise
    thins toward the light (`towards`, a step in pixels, e.g. up and to the right) it is `lit`, in the middle it is `body`, and the far side and the belly of the bank are `shade`; the sky's colours are
    mixed in by `haze`, and a `glow` (`(centre, half, colour, share)`) takes the colour toward the warmth of the sun round it."""
    n = fbm(rng, across)
    yy = np.arange(HEIGHT, dtype=np.float32)[:, None]
    v = (yy - np.array(top, dtype=np.float32)[None, :]) / band
    density = 0.42 * np.clip(v, -0.4, 1.3) + 1.0 * n
    alpha = np.clip((density - thin) / 0.07, 0.0, 1.0)
    alpha = alpha * alpha * (3 - 2 * alpha)
    alpha *= 1 - np.clip((v - 1.0) / (fade - 1.0), 0.0, 1.0)
    smoothed = np.asarray(Image.fromarray(np.clip(density * 190.0, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(5)), dtype=np.float32) / 190.0
    step_y, step_x = int(towards[1]), int(towards[0])
    padded = np.pad(smoothed, ((max(0, -step_y), max(0, step_y)), (max(0, -step_x), max(0, step_x))), mode="edge")
    top_at, left_at = max(0, step_y), max(0, step_x)
    ahead = padded[top_at:top_at + HEIGHT, left_at:left_at + WIDTH]
    lit_by = np.clip(0.55 - 9.0 * (ahead - smoothed), 0.0, 1.0)
    belly = np.clip((v - 0.35) / 0.9, 0.0, 1.0)
    level = np.clip(lit_by * 1.15 - 0.45 * belly, 0.0, 1.0)
    low = np.array(shade, dtype=np.float32)[None, None, :]
    mid = np.array(body, dtype=np.float32)[None, None, :]
    high = np.array(lit, dtype=np.float32)[None, None, :]
    first = np.clip(level * 2, 0.0, 1.0)[:, :, None]
    second = np.clip(level * 2 - 1, 0.0, 1.0)[:, :, None]
    colour = low * (1 - first) + mid * first
    colour = colour * (1 - second) + high * second
    if sky_stops is not None and haze:
        wash = np.array([whole(along(sky_stops, y / (HEIGHT - 1))) for y in range(HEIGHT)], dtype=np.float32)[:, None, :]
        colour = colour * (1 - haze) + wash * haze
    if glow is not None:
        (cx, cy), (hx, hy), warm, share = glow
        xx = np.arange(WIDTH, dtype=np.float32)[None, :]
        near_sun = share * np.exp(-(((xx - cx) / hx) ** 2 + ((yy - cy) / hy) ** 2))
        colour = colour * (1 - near_sun[:, :, None]) + np.array(warm, dtype=np.float32)[None, None, :] * near_sun[:, :, None]
    return Image.fromarray(np.clip(np.rint(np.dstack([colour, alpha * 255.0])), 0, 255).astype(np.uint8))


def cloudsea():
    """A sea of cloud at sunrise seen from above: a sky from blue to peach with the sun low at the right and a far range of peaks, and banks of soft cloud, each nearer one
    whiter, lowest in the middle where the words are and tall at the two sides."""
    sky = stops_of((0.0, "#c3d8f6"), (0.38, "#dde3f7"), (0.58, "#f5e4e6"), (0.76, "#fbe0cb"), (1.0, "#fbe8d6"))
    sun = (1400, 520)
    picture = sky_of(
        sky,
        lights=[(sun, (560, 320), 300, hexc("#ffd2a8"), 0.66), (sun, (170, 130), 110, hexc("#fff0dc", room=3), 0.85)] + streaks(((520, 300), 700, 20, "#ffffff", 0.30), ((1120, 190), 520, 14, "#ffffff", 0.24)),
        disks=[(sun, 34, hexc("#fffaf1", room=3))],
        grain_of=2.4,
        rng=seeded("cloudsea", "sky"),
    )
    rng = seeded("cloudsea", "far")

    def levels(base, dip, lift):
        """A height for each column: `base` of the picture's height, `dip` lower in the middle and `lift` higher at the two ends."""
        return [HEIGHT * (base + dip * (1 - abs(x / (WIDTH - 1) * 2 - 1) ** 1.6) - lift * abs(x / (WIDTH - 1) * 2 - 1) ** 1.6) for x in range(WIDTH)]

    peaks = ridgeline(rng, 0.50 * HEIGHT, 0.10 * HEIGHT, 0.6)
    peaks = [y - 0.20 * HEIGHT * smooth((0.36 - x / WIDTH) / 0.36) for x, y in enumerate(peaks)]
    body, mask = far_ridge(sky, peaks, (), hexc("#9fb0d8"), 0.40, 0.05 * HEIGHT, 0.20 * HEIGHT)
    far = layer_of([(mask, body, None)])
    for base, dip, lift, lit, body, shade, haze, across in (
        (0.60, 0.03, 0.07, "#fff4ea", "#e6e4f4", "#c9cbe8", 0.40, 5),
        (0.68, 0.03, 0.09, "#fffaf0", "#eeeaf6", "#cfcbe6", 0.25, 6),
    ):
        bank = soft_cloud(rng, levels(base, dip, lift), 0.20 * HEIGHT, whole(hexc(lit, room=3)), whole(hexc(body, room=1.5)), whole(hexc(shade, room=2.2)), (10, -10), sky, haze, across=across, glow=(sun, (700, 260), whole(hexc("#ffd9b8", room=1.2)), 0.55))
        far = Image.alpha_composite(far, bank)
    rng = seeded("cloudsea", "near")
    near = soft_cloud(rng, levels(0.80, 0.07, 0.11), 0.22 * HEIGHT, whole(hexc("#fffbf4", room=3)), whole(hexc("#f2eef8", room=1.5)), whole(hexc("#d3cde8", room=2.2)), (12, -12), across=7, thin=0.60, glow=(sun, (800, 300), whole(hexc("#ffd9b8", room=1.2)), 0.45))
    return picture, far, near


def lantern(layer, centre, size, glow, rng, crisp=True):
    """One sky lantern laid on `layer` (an RGBA picture, changed in place): a soft halo of warm light round it, and, when `crisp`, the paper body, a rounded shape that is deeper orange at the top and bright where
    the flame is, with a core. `size` is its width in pixels; a lantern that is not `crisp` is out of focus, a soft round of light and no more (the bokeh of a lantern that is near)."""
    x, y = centre
    halo = scaled(blob(centre, (size * 1.5, size * 1.7), size * 1.3), glow * (0.0 if size < 8 else 0.42))
    light = Image.new("RGBA", (WIDTH, HEIGHT), whole(hexc("#ff9a48", room=40)) + (255,))
    light.putalpha(halo)
    layer.alpha_composite(light)
    if not crisp:
        soft = Image.new("RGBA", (WIDTH, HEIGHT), whole(hexc("#ffb060", room=40)) + (255,))
        soft.putalpha(scaled(blob(centre, (size * 0.50, size * 0.50), size * 0.30), glow * 0.34))
        layer.alpha_composite(soft)
        return
    half = size / 2
    body = Image.new("L", (WIDTH * SUPER, HEIGHT * SUPER), 0)
    draw = ImageDraw.Draw(body)
    top = (x - half * 0.92, y - size * 0.62, x + half * 0.92, y + size * 0.05)
    draw.ellipse([value * SUPER for value in top], fill=255)
    draw.polygon([((x - half * 0.92) * SUPER, (y - size * 0.30) * SUPER), ((x + half * 0.92) * SUPER, (y - size * 0.30) * SUPER), ((x + half * 0.50) * SUPER, (y + size * 0.42) * SUPER), ((x - half * 0.50) * SUPER, (y + size * 0.42) * SUPER)], fill=255)
    body = body.resize((WIDTH, HEIGHT), Image.BOX)
    paper = rows([(0.0, whole(hexc("#e8741f", room=30)) + (255,)), (1.0, whole(hexc("#e8741f", room=30)) + (255,))], alpha=True)
    paper.putalpha(body)
    layer.alpha_composite(paper)
    flame = Image.new("RGBA", (WIDTH, HEIGHT), whole(hexc("#ffd37a", room=40)) + (255,))
    flame.putalpha(ImageChops.multiply(body, blob((x, y + size * 0.22), (size * 0.34, size * 0.40), size * 0.22)))
    layer.alpha_composite(flame)
    core = Image.new("RGBA", (WIDTH, HEIGHT), whole(hexc("#fff3c4", room=60)) + (255,))
    core.putalpha(scaled(blob((x, y + size * 0.26), (size * 0.12, size * 0.14), size * 0.07), 0.95))
    layer.alpha_composite(core)


def lanterns():
    """A night of sky lanterns let go from the hills: a deep blue sky with a few stars and a warmth at the foot, hazy far hills with tiny lights climbing out of them, and
    lanterns, sharp or out of focus, rising up the two sides and leaving the middle dark."""
    sky = stops_of((0.0, "#04061a"), (0.30, "#0a1034"), (0.58, "#1e2a68"), (0.74, "#4a2f5e"), (0.86, "#5a2f3a"), (1.0, "#0a0a18"))
    picture = sky_of(
        sky,
        lights=[((960, 800), (800, 200), 200, hexc("#a8503a"), 0.34), ((300, 760), (420, 200), 180, hexc("#9a4a4a"), 0.22), ((1620, 760), (420, 200), 180, hexc("#9a4a4a"), 0.22)],
        stars=(300, hexc("#dfe7ff", room=40), 440, [], 0.9),
        rng=seeded("lanterns", "sky"),
    )
    rng = seeded("lanterns", "far")
    far = far_layer(rng, sky, [
        dict(base=0.70, amp=0.05, rough=0.58, tint="#2c2a58", haze=0.42, fade=0.24, lift=0.10),
        dict(base=0.76, amp=0.05, rough=0.58, tint="#1a1a3c", haze=0.30, fade=0.24, lift=0.08),
    ])
    for _ in range(90):
        side = rng.random() < 0.5
        x = rng.uniform(0.02, 0.34) * WIDTH if side else rng.uniform(0.66, 0.98) * WIDTH
        y = rng.uniform(0.22, 0.72) * HEIGHT
        lantern(far, (x, y), rng.uniform(4, 9), rng.uniform(0.25, 0.5), rng, crisp=True)
    rng = seeded("lanterns", "near")
    line = ridgeline(rng, 0.90 * HEIGHT, 0.04 * HEIGHT, 0.55, tilt=-0.03 * HEIGHT)
    near = layer_of([near_ridge(line, (), opaque((0.0, "#070812"), (1.0, "#04050c")), rim=hexc("#c8683a", room=8), rim_thick=3, rim_share=0.5)])
    for centre, size, glow, crisp in (
        ((250, 360), 44, 0.55, True), ((470, 210), 34, 0.50, True), ((120, 640), 90, 0.40, False), ((410, 520), 32, 0.45, True), ((330, 80), 70, 0.30, False),
        ((1610, 300), 46, 0.55, True), ((1440, 120), 32, 0.50, True), ((1790, 560), 84, 0.40, False), ((1500, 470), 30, 0.45, True), ((1700, 150), 60, 0.35, False), ((1330, 330), 26, 0.40, True),
    ):
        lantern(near, centre, size, glow, rng, crisp)
    return picture, far, near


def skyline(rng, floor, height_at, widths, windows=None, scale=1.0):
    """The buildings of a street seen from far off, side by side from the left edge to the right: each `widths` wide (the least and the most), as tall as `height_at` (a function of its middle, 0 to 1 across)
    says give or take a fifth, some with a step near the top, some with a mast and a red light or a tank, and, when `windows` (`(chance of a lit one, colours)`) is given, rows of windows. Returns the polygons of
    the bodies, the windows `(x, y, w, h, colour)` and the lights of the masts `(x, y)`; `scale` makes the windows and their spacing smaller for a skyline that is far."""
    bodies, panes, lamps = [], [], []
    x = -rng.uniform(0, 40)
    while x < WIDTH:
        width = rng.uniform(*widths)
        tall = height_at((x + width / 2) / WIDTH) * rng.uniform(0.8, 1.2)
        top = floor - tall
        bodies.append([(x, floor + 4), (x, top), (x + width, top), (x + width, floor + 4)])
        if rng.random() < 0.45 and width > 60:
            inset = width * rng.uniform(0.15, 0.3)
            rise = rng.uniform(14, 40)
            bodies.append([(x + inset, top), (x + inset, top - rise), (x + width - inset, top - rise), (x + width - inset, top)])
            top -= rise
        if rng.random() < 0.30:
            mast = x + width * rng.uniform(0.3, 0.7)
            reach = rng.uniform(40, 110)
            bodies.append([(mast - 1.2, top), (mast - 0.6, top - reach), (mast + 0.6, top - reach), (mast + 1.2, top)])
            lamps.append((mast, top - reach))
        elif rng.random() < 0.25 and width > 50:
            tank = x + width * rng.uniform(0.25, 0.6)
            bodies.append([(tank, top), (tank, top - 16), (tank + 18, top - 16), (tank + 18, top)])
            bodies.append([(tank - 2, top - 16), (tank + 9, top - 28), (tank + 20, top - 16)])
        if windows and width > 64:
            chance, colours = windows
            chance *= rng.uniform(0.4, 1.5)
            across, down = 15 * scale, 20 * scale
            for column in range(int((width - 12) // across)):
                for row in range(int((floor - top - 40) // down)):
                    if rng.random() < chance:
                        px = x + 8 + column * across
                        py = top + 14 + row * down
                        if py + 10 < HEIGHT * 0.84:
                            panes.append((px, py, 7 * scale, 10 * scale, rng.choice(colours)))
        x += width + rng.uniform(0, 6)
    return bodies, panes, lamps


def city():
    """A city across a river at the blue hour: a sky from night blue to a band of plum and rose at the foot, a far skyline in haze with a few lit windows, and near towers with
    lit windows and red lights on their masts at the two sides, stepping down to a low dark middle."""
    sky = stops_of((0.0, "#04061a"), (0.34, "#0a1236"), (0.60, "#1a2c66"), (0.74, "#4a2d68"), (0.86, "#7a3a5c"), (1.0, "#0a0a18"))
    picture = sky_of(
        sky,
        lights=[((960, 880), (900, 160), 160, hexc("#b84a68"), 0.38), ((960, 760), (700, 200), 200, hexc("#5a3a8a"), 0.30)],
        stars=(160, hexc("#dfe7ff", room=40), 380, [], 0.8),
        rng=seeded("city", "sky"),
    )
    rng = seeded("city", "far")
    far = Image.new("RGBA", (WIDTH, HEIGHT), (0, 0, 0, 0))
    glints = [whole(hexc("#ffd27a", room=40)), whole(hexc("#ffb55a", room=40)), whole(hexc("#9fd0ff", room=30))]
    for floor, reach, tint, haze, fade, chance in ((0.78, 0.36, "#3a3466", 0.50, 0.24, 0.05), (0.84, 0.30, "#272450", 0.32, 0.24, 0.07)):
        bodies, panes, lamps = skyline(rng, floor * HEIGHT, lambda at, reach=reach: HEIGHT * reach * (0.30 + 0.70 * abs(at * 2 - 1) ** 1.1), (40, 100), windows=(chance, glints), scale=0.55)
        mask = polygons_mask(bodies)
        body = far_ridge(sky, [HEIGHT * (floor - reach)] * WIDTH, (), hexc(tint), haze, 0.04 * HEIGHT, fade * HEIGHT, 1.0)[0]
        body.putalpha(ImageChops.multiply(body.getchannel("A"), mask))
        far = Image.alpha_composite(far, body)
        draw = ImageDraw.Draw(far)
        for px, py, w, h, colour in panes:
            draw.rectangle((px, py, px + w, py + h), fill=colour + (200,))
        for lx, ly in lamps:
            draw.ellipse((lx - 1, ly - 1, lx + 1, ly + 1), fill=whole(hexc("#ff3a2a", room=40)) + (255,))
    rng = seeded("city", "near")
    bodies, panes, lamps = skyline(rng, 0.97 * HEIGHT, lambda at: HEIGHT * (0.12 + 0.62 * smooth((abs(at * 2 - 1) - 0.42) / 0.58)), (80, 190), windows=(0.20, [whole(hexc("#ffd27a", room=60)), whole(hexc("#ffb55a", room=60)), whole(hexc("#fff0c0", room=60)), whole(hexc("#9fd0ff", room=50))]))
    mask = polygons_mask(bodies)
    near = layer_of([(mask, rows(opaque((0.0, "#0a0e1e"), (0.55, "#070a16"), (1.0, "#04060d")), alpha=True), (rim_of(mask, 2, soft=0.5), hexc("#a85a82", room=10), 0.40))])
    draw = ImageDraw.Draw(near)
    for px, py, w, h, colour in panes:
        draw.rectangle((px, py, px + w, py + h), fill=colour + (255,))
    for lx, ly in lamps:
        draw.ellipse((lx - 2, ly - 2, lx + 2, ly + 2), fill=whole(hexc("#ff3a2a", room=60)) + (255,))
    return picture, far, near


# What the sky of a scene is saved at (a WebP): the paper has the most grain on the lightest ground, which a lower number turns into patches.
QUALITY = {"paper": 96}

# The look each scene is drawn for: the six that are dusk or night are for a dark look, and the six that are made of daylight for a light one. In the other look a scene shows quietly.
LOOK_OF = {"dawn": "light", "dusk": "dark", "night": "dark", "paper": "light", "fjord": "dark", "dunes": "light", "harbor": "light", "forest": "dark", "inkwash": "light", "cloudsea": "light", "lanterns": "dark", "city": "dark"}

SCENES = {"dawn": dawn, "dusk": dusk, "night": night, "paper": paper, "fjord": fjord, "dunes": dunes, "forest": forest, "harbor": harbor, "inkwash": inkwash, "cloudsea": cloudsea, "lanterns": lanterns, "city": city}


def preview(sky, far, near):
    """The three pictures laid over one another, as the window lays them at rest."""
    top = sky.convert("RGBA")
    top = Image.alpha_composite(top, far)
    top = Image.alpha_composite(top, near)
    return top.convert("RGB")


def main():
    parser = argparse.ArgumentParser(description="Draws the pictures of the scenes of Project Grounds.")
    parser.add_argument("names", nargs="*", help="the scenes to draw (all of them when none is named)")
    parser.add_argument("--out", type=Path, default=Path(__file__).resolve().parent.parent / "img", help="the folder the pictures go into")
    parser.add_argument("--preview", action="store_true", help="also write NAME-preview.png beside the pictures")
    arguments = parser.parse_args()
    names = arguments.names or list(SCENES)
    unknown = [name for name in names if name not in SCENES]
    if unknown:
        sys.exit(f"make_scenes.py: no scene called {', '.join(unknown)}; the scenes are {', '.join(SCENES)}")
    arguments.out.mkdir(parents=True, exist_ok=True)
    global LOOK, DARK_TOP, SATURATE
    DARK_TOP_ALL, SATURATE_ALL = DARK_TOP, SATURATE
    for name in names:
        LOOK = LOOK_OF[name]
        DARK_TOP = DARK_TOP_OF.get(name, DARK_TOP_ALL)
        SATURATE = SATURATE_OF.get(name, SATURATE_ALL)
        sky, far, near = SCENES[name]()
        save(sky, arguments.out / f"{name}-sky.webp", sky=True, quality=QUALITY.get(name, 94), lossless=LOOK == "dark")
        kind = "webp" if name in WEBP_LAYERS else "png"
        save(far, arguments.out / f"{name}-far.{kind}")
        save(near, arguments.out / f"{name}-near.{kind}")
        if arguments.preview:
            preview(sky, far, near).save(arguments.out / f"{name}-preview.png")
        sizes = [(arguments.out / f"{name}-{part}.{ext}").stat().st_size for part, ext in (("sky", "webp"), ("far", kind), ("near", kind))]
        print(f"{name}: sky {sizes[0]} far {sizes[1]} near {sizes[2]} bytes")


if __name__ == "__main__":
    main()
