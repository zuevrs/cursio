#!/usr/bin/env python3
"""Gives the far and the near layer of every scene of Project Grounds a BLEED and a slow drift of its own, and says so in plugin.toml.

A layer that drifts shows what lies beyond the edge of its picture, so each far and near picture is drawn again with `STEPS` steps of bleed: the picture the window shows (1920 by 1080) stays where it
is, in the middle, and 96 by 54 pixels for each step is added on every side, made of the picture's own last row and column carried outward (a ridge goes on as it was at the edge). The scene as the
window shows it at rest is the one that `make_scenes.py` draws, pixel for pixel; the script reads each picture back and stops if its middle is not what it was. The sky is opaque and stays where it lies.

Each far layer drifts a little to the right and back in `FAR_PERIOD` seconds and each near one in `NEAR_PERIOD`, the near one further, so that the layers part as the window's own scenes do: about a quarter
of a pixel a second for the far layer and half a pixel for the near. The loop alternates and starts where the picture lies at rest, so that nothing jumps when a scene begins to move. `plugin.toml` gets
`bleed` and `motion` on each of the two layers; a layer that has them already is left as it is, and a picture that is already larger than the window's is not drawn again, so the script can be run twice.

    python3 bleed_scenes.py

Needs Python with Pillow and numpy (the same as `make_scenes.py`).
"""
import argparse
import re
import sys
import tomllib
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
PLUGIN = HERE.parent
WINDOW = (1920, 1080)
STEP = 0.025
STEPS = 2
# How far each layer drifts to either side of where it lies at rest, in pixels of the picture the window shows, and how long a loop (there and back) takes.
FAR_DRIFT, NEAR_DRIFT = 36.0, 54.0
FAR_PERIOD, NEAR_PERIOD = 280.0, 220.0


def padded(path, steps):
    """The picture of `path` with `steps` of bleed, written over it (None where it has one already)."""
    image = Image.open(path)
    held = (WINDOW[0] + 96 * steps, WINDOW[1] + 54 * steps)
    if image.size == held:
        return None
    if image.size != WINDOW:
        sys.exit(f"bleed_scenes.py: {path.name} is {image.size[0]} by {image.size[1]}, not the {WINDOW[0]} by {WINDOW[1]} that the window shows")
    pixels = np.asarray(image.convert("RGBA"))
    wide = np.pad(pixels, ((54 * steps // 2, 54 * steps // 2), (96 * steps // 2, 96 * steps // 2), (0, 0)), mode="edge")
    bled = Image.fromarray(wide)
    if path.suffix == ".webp":
        bled.save(path, "WEBP", lossless=True, exact=True, quality=100, method=6)
    else:
        bled.save(path, "PNG", optimize=True)
    if not np.array_equal(np.asarray(core(path, steps)), pixels):
        sys.exit(f"bleed_scenes.py: the middle of {path.name} is not what it was; it was not written right")
    return held


def core(path, steps):
    """What the window shows of a picture that holds `steps` of bleed."""
    image = Image.open(path).convert("RGBA")
    left, top = 96 * steps // 2, 54 * steps // 2
    return image.crop((left, top, left + WINDOW[0], top + WINDOW[1]))


def table(layer, steps):
    """The `bleed` and the `motion` lines of a layer of Project Grounds, `far` or `near`."""
    drift, period = (FAR_DRIFT, FAR_PERIOD) if layer == "far" else (NEAR_DRIFT, NEAR_PERIOD)
    share = drift / (WINDOW[0] + 96 * steps)
    bleed = round(steps * STEP, 3)
    return f"bleed = {bleed:g}\nmotion = {{ period = {period:g}, ease = \"smooth\", alternate = true, phase = 0.25, keys = [ {{ at = 0, x = {-share:.4f} }}, {{ at = 1, x = {share:.4f} }} ] }}\n"


def main():
    argparse.ArgumentParser(description="Gives the far and near layers of Project Grounds a bleed and a slow drift.").parse_args()
    manifest = PLUGIN / "plugin.toml"
    text = manifest.read_text()
    data = tomllib.loads(text)
    out = text
    changed = 0
    for scene in data["backgrounds"]:
        for layer in scene["layers"]:
            found = re.fullmatch(r"img/([a-z]+)-(far|near)\.(png|webp)", layer["picture"])
            if not found:
                continue
            path = PLUGIN / layer["picture"]
            steps = STEPS
            if padded(path, steps):
                changed += 1
            if layer.get("motion") is None:
                block = f'picture = "{layer["picture"]}"\ndepth = {layer["depth"]:g}\n'
                if block not in out:
                    sys.exit(f"bleed_scenes.py: the layer {layer['picture']} is not written as `picture` and `depth` on two lines, which this script looks for")
                out = out.replace(block, block + table(found.group(2), steps), 1)
    if out != text:
        manifest.write_text(out)
    print(f"{changed} pictures drawn again with a bleed of {STEPS * STEP:g}; plugin.toml {'changed' if out != text else 'as it was'}")


if __name__ == "__main__":
    main()
