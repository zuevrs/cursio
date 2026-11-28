#!/usr/bin/env python3
"""Draws the pictures of the scenes of Open Scenes from the open scenes of the theme-examples plugin of Anthropic (Apache-2.0, see ../NOTICE).

Their scenes are TypeScript functions that return an SVG whose motion is CSS. The window paints pictures, so for each scene this script runs the function once with node (`svg_of.mjs`),
makes what a browser would work out true by hand (the look of the window, `light-dark()`, the resting state that reduced motion gives, a few custom properties), draws the SVG with
rsvg-convert at 1920 by 1080, cuts it into layers where it is clearly far and near, and writes each layer as a WebP. Their source stays where it is (`--src`): none of it is in this folder,
only what the functions draw.

A cut is a run of the SVG's top-level children, counting the `<style>` as child 0 and the `<defs>` as child 1, and every layer lies over the one before it as the children lay over one another,
so that the layers laid back to front are the SVG as it was drawn; `--check` says how near (it is not exact where a child blends with what lies under it, as the halftone inks do). What does not
draw (`<style>`, `<defs>`, a clip, a mask, a gradient) goes into every layer, and each cut says how many children the SVG has, so that a version of their files that moved a child is found here and
not in a picture.

    python3 render_open_scenes.py --src PATH/TO/theme-examples [--out DIR] [--manifest FILE] [--preview DIR] [--check] [--budget KiB] [SCENE ...]

Needs node 22.18 or newer (it reads TypeScript), rsvg-convert (librsvg) and Python with Pillow that has WebP. Written for theme-examples 0.6.0.
"""
import argparse
import io
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

HERE = Path(__file__).resolve().parent
SIZE = (1920, 1080)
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


@dataclass(frozen=True)
class Layer:
    part: str  # the word of its file: img/ID-PART.webp
    depth: float  # how far it follows the pointer, in steps
    first: int  # the first and the last top-level child of the SVG that it holds
    last: int


@dataclass(frozen=True)
class Cut:
    children: int  # how many top-level children the SVG has, which a version of their files may change
    layers: tuple


@dataclass(frozen=True)
class Scene:
    id: str
    name: str  # what the list of Settings calls it, with the look it is made for
    file: str  # under hooks/scenes of their folder
    function: str
    look: str  # `light` or `dark`: the window that it is drawn for
    cut: Cut


# What each cut is, and why. Depth: 0.2 for the ground, 0.5 for the middle, 0.8 for what is nearest, as the layers of Project Grounds lie.
HALFTONE = Cut(5, (Layer("paper", 0.25, 2, 3), Layer("ink", 0.7, 4, 4)))  # the paper and the warm ink (the sun); the blue ink in front of both
PLOTTER = Cut(14, (Layer("paper", 0.25, 2, 5), Layer("lines", 0.7, 6, 13)))  # the paper and its pale shapes; all the pen lines over it
GARDEN = Cut(14, (Layer("ground", 0.2, 2, 4), Layer("leaves", 0.5, 5, 9), Layer("corner", 0.8, 10, 13)))  # the paper, the leaves at the sides, the leaves at the corner
DUNES = Cut(35, (Layer("sky", 0.2, 2, 5), Layer("far", 0.5, 6, 9), Layer("near", 0.8, 10, 34)))  # the sky and the sun, the two far dunes, the two near ones
STARS = Cut(8, (Layer("sky", 0.2, 2, 4), Layer("far", 0.5, 5, 5), Layer("near", 0.8, 6, 7)))  # the sky, the far ridge, the near ridge
RANGE = Cut(18, (Layer("sky", 0.25, 2, 8), Layer("range", 0.65, 9, 17)))  # the sky, the sun and the far mountains; the floor, the near mountains and the tube's glow
BLUEPRINT = Cut(25, (Layer("sheet", 0.2, 2, 10), Layer("compass", 0.7, 11, 24)))  # the sheet and its grid; the compass at the corner
AURORA = Cut(10, (Layer("sky", 0.2, 2, 4), Layer("ribbons", 0.5, 5, 7), Layer("ridge", 0.8, 8, 9)))  # the night, the ribbons, the black ridge with the veil that keeps the middle calm
CLOUDS = Cut(35, (Layer("sky", 0.2, 2, 30), Layer("deck", 0.5, 31, 31), Layer("near", 0.8, 32, 34)))  # the sky with its stars and the moon, the cloud deck, the low cloud and the hills
REEF = Cut(19, (Layer("water", 0.2, 2, 7), Layer("drift", 0.5, 8, 12), Layer("reef", 0.8, 13, 18)))  # the water and its light, what drifts in it, the ray and the turtle
HONU = Cut(93, (Layer("water", 0.2, 2, 6), Layer("island", 0.5, 7, 81), Layer("turtle", 0.8, 82, 92)))  # the water, the island of tiles, the coral and the turtle
KOI = Cut(69, (Layer("water", 0.25, 2, 3), Layer("pond", 0.7, 4, 68)))  # the water; the pads and the koi

SCENES = (
    Scene("halftone-dawn", "Halftone Dawn (light)", "halftone-dawn.ts", "halftoneDawnSvg", "light", HALFTONE),
    Scene("halftone-dusk", "Halftone Dusk (dark)", "halftone-dawn.ts", "halftoneDuskSvg", "dark", HALFTONE),
    Scene("plotter-tide", "Plotter Tide (light)", "plotter-tide.ts", "plotterTideSvg", "light", PLOTTER),
    Scene("plotter-tide-night", "Plotter Tide Night (dark)", "plotter-tide.ts", "plotterTideNightSvg", "dark", PLOTTER),
    Scene("paper-garden", "Paper Garden (light)", "paper-garden.ts", "paperGardenSvg", "light", GARDEN),
    Scene("paper-garden-kraft", "Paper Garden Kraft (dark)", "paper-garden.ts", "paperGardenKraftSvg", "dark", GARDEN),
    Scene("dither-dunes", "Dither Dunes (light)", "dither-dunes.ts", "ditherDunesSvg", "light", DUNES),
    Scene("dither-dunes-night", "Dither Dunes Night (dark)", "dither-dunes.ts", "ditherDunesNightSvg", "dark", DUNES),
    Scene("braille-stars", "Braille Stars (dark)", "braille-stars.ts", "brailleStarsSvg", "dark", STARS),
    Scene("vector-range", "Vector Range (dark)", "vector-range.ts", "vectorRangeSvg", "dark", RANGE),
    Scene("blueprint", "Blueprint (dark)", "blueprint.ts", "blueprintSvg", "dark", BLUEPRINT),
    Scene("aurora", "Aurora (dark)", "classic.ts", "auroraSvg", "dark", AURORA),
    Scene("block-clouds", "Block Clouds (dark)", "teletext-clouds.ts", "teletextCloudsSvg", "dark", CLOUDS),
    Scene("night-reef", "Night Reef (dark)", "night-reef.ts", "nightReefSvg", "dark", REEF),
    Scene("honu-lagoon", "Honu Lagoon (light)", "honu-lagoon.ts", "honuLagoonSvg", "light", HONU),
    Scene("koi-mosaic", "Koi Mosaic (light)", "koi-mosaic.ts", "koiMosaicSvg", "light", KOI),
)

# How far a layer of depth 1 follows the pointer across and down, in points, for every scene: against it, as the view from a window does.
PARALLAX = (-24, -12)


# ---- making what a browser works out true ------------------------------------------------------------------------------------------------------------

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
    return svg


def tree_of(svg):
    """The settled SVG as a tree that draws 1920 by 1080 and covers it as a window does (`slice`)."""
    root = ET.fromstring(svg)
    root.set("width", str(SIZE[0]))
    root.set("height", str(SIZE[1]))
    root.set("preserveAspectRatio", "xMidYMid slice")
    return root


def draw(root):
    """The tree drawn by rsvg-convert, with an alpha where nothing is."""
    picture = subprocess.run(["rsvg-convert", "-f", "png"], input=ET.tostring(root, encoding="unicode").encode(), capture_output=True, check=True)
    image = Image.open(io.BytesIO(picture.stdout)).convert("RGBA")
    if image.size != SIZE:
        sys.exit(f"render_open_scenes.py: rsvg-convert drew {image.size[0]} by {image.size[1]}, not {SIZE[0]} by {SIZE[1]}")
    return image


def local(tag):
    return tag.rsplit("}", 1)[-1]


def layer_tree(root, layer):
    """A copy of the tree that holds the children of `layer` and what does not draw."""
    tree = ET.fromstring(ET.tostring(root))
    for at, child in enumerate(list(tree)):
        if local(child.tag) not in KEEP and not layer.first <= at <= layer.last:
            tree.remove(child)
    return tree


def svg_of(src, scene):
    """What their function draws, as text."""
    wrapper = HERE / "svg_of.mjs"
    done = subprocess.run(["node", "--no-warnings", str(wrapper), str(src / "hooks" / "scenes" / scene.file), scene.function], capture_output=True, text=True)
    if done.returncode != 0 or not done.stdout.strip().startswith("<svg"):
        sys.exit(f"render_open_scenes.py: {scene.file} gives no SVG from {scene.function}:\n{done.stderr.strip()}")
    return done.stdout


def pictures_of(src, scene):
    """The layers of a scene, back to front, and the whole of it drawn in one piece."""
    svg = settle(svg_of(src, scene), scene.look == "dark")
    if "var(" in svg:
        sys.exit(f"render_open_scenes.py: {scene.id} still has a var() after it was settled, which rsvg-convert does not read: {svg[svg.index('var('):][:60]!r}")
    root = tree_of(svg)
    if len(list(root)) != scene.cut.children:
        sys.exit(f"render_open_scenes.py: {scene.id} has {len(list(root))} top-level children and its cut was made for {scene.cut.children}: the cut has to be looked at again")
    return [draw(layer_tree(root, layer)) for layer in scene.cut.layers], root


def laid(layers):
    """The layers laid over one another, back to front."""
    image = layers[0]
    for layer in layers[1:]:
        image = Image.alpha_composite(image, layer)
    return image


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


def manifest_of(scenes):
    """The `[[backgrounds]]` of plugin.toml for these scenes, as it holds them."""
    out = []
    for scene in scenes:
        out.append(f'[[backgrounds]]\nid = "{scene.id}"\nname = "{scene.name}"\nparallax = {{ x = {PARALLAX[0]}, y = {PARALLAX[1]} }}\n')
        for layer in scene.cut.layers:
            out.append(f'[[backgrounds.layers]]\npicture = "img/{scene.id}-{layer.part}.webp"\ndepth = {layer.depth}\n')
    return "\n".join(out)


def main():
    parser = argparse.ArgumentParser(description="Draws the pictures of the scenes of Open Scenes from the scenes of theme-examples.")
    parser.add_argument("names", nargs="*", help="the scenes to draw (all of them when none is named)")
    parser.add_argument("--src", type=Path, required=True, help="their folder, the one that has hooks/scenes in it")
    parser.add_argument("--out", type=Path, default=HERE.parent / "img", help="the folder the pictures go into")
    parser.add_argument("--manifest", type=Path, help="also write the [[backgrounds]] of plugin.toml for the scenes drawn into this file")
    parser.add_argument("--preview", type=Path, help="also write ID.png (the layers laid at rest) into this folder")
    parser.add_argument("--check", action="store_true", help="say how far the layers laid back to front are from the SVG drawn whole")
    parser.add_argument("--budget", type=int, default=DEFAULT_BUDGET // 1024, help="the KiB that a picture may weigh before its quality is lowered (default %(default)s)")
    arguments = parser.parse_args()
    known = {scene.id: scene for scene in SCENES}
    unknown = [name for name in arguments.names if name not in known]
    if unknown:
        sys.exit(f"render_open_scenes.py: no scene called {', '.join(unknown)}; the scenes are {', '.join(known)}")
    if not (arguments.src / "hooks" / "scenes").is_dir():
        sys.exit(f"render_open_scenes.py: {arguments.src} has no hooks/scenes: --src is the folder of the theme-examples plugin")
    scenes = [known[name] for name in arguments.names] or list(SCENES)
    arguments.out.mkdir(parents=True, exist_ok=True)
    if arguments.preview:
        arguments.preview.mkdir(parents=True, exist_ok=True)
    total = 0
    for scene in scenes:
        layers, root = pictures_of(arguments.src, scene)
        made = []
        for layer, image in zip(scene.cut.layers, layers):
            path = arguments.out / f"{scene.id}-{layer.part}.webp"
            how = encode(image, path, arguments.budget * 1024)
            made.append(f"{layer.part} {path.stat().st_size} ({how})")
            total += path.stat().st_size
        line = f"{scene.id}: " + ", ".join(made)
        whole = laid(layers)
        if arguments.preview:
            whole.convert("RGB").save(arguments.preview / f"{scene.id}.png")
        if arguments.check:
            gap = ImageChops.difference(whole.convert("RGB"), draw(root).convert("RGB"))
            line += f"; against the whole: most {max(high for _, high in gap.getextrema())}, mean {sum(ImageStat.Stat(gap).mean) / 3:.3f} of 255"
        print(line)
    print(f"{len(scenes)} scenes, {total} bytes of pictures")
    if arguments.manifest:
        arguments.manifest.write_text(manifest_of(scenes))


if __name__ == "__main__":
    main()
