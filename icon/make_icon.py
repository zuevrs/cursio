#!/usr/bin/env python3
"""Draws the app icon for the light Mac and for the dark one.

    python3 icon/make_icon.py            writes AppIcon.icns and AppIcon-1024.png (Light), AppIconDark.icns and
                                         AppIconDark-1024.png (Dark), and the package AppIcon.icon
    python3 icon/make_icon.py --package  writes only the package (icon.json and its two assets)
    python3 icon/make_icon.py --check    looks at what is there: the ten sizes of each .icns (iconutil gives them back),
                                         that no picture is blank, that the 1024 files are the .icns's own, that the
                                         two mascots have one shape and one size, and the package: that it is what
                                         package_json() writes, that no plain key stands beside its specialisations, and,
                                         where Xcode is (DEVELOPER_DIR or xcode-select), that ictool draws each look right
                                         and actool compiles it

The mascots are the two masters in icon/art (cut from the owner's picture by icon/cut_art.py): black on a near-white
plate for Light, white on a near-black plate for Dark. Needs Pillow, numpy and macOS's iconutil, and no network.
Every size is drawn on its own at its own size (the plate's edge from a mask drawn at four times the size and scaled down,
the mascot from its master in one step), so no size is a scaled copy of another. The plate and its shadow are part of the
picture: macOS 26 draws such an icon as it is, and the macOS before it does not draw a plate at all.
"""
import filecmp
import json
import math
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
SIZE = 1024
# The grid of a macOS icon: the plate is 824 of the 1024, 100 from every edge.
INSET = 100
# The sizes of an .icns: each name and its size in pixels.
ICONSET = [
    ("icon_16x16.png", 16), ("icon_16x16@2x.png", 32), ("icon_32x32.png", 32), ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128), ("icon_128x128@2x.png", 256), ("icon_256x256.png", 256), ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512), ("icon_512x512@2x.png", 1024),
]
# The Light mascot's height in points of the 1024 grid; the Dark one is made to the same area, so that the icons are
# the same size when the Mac changes its look.
MASCOT_HEIGHT = 520
# Up to this many pixels an icon is drawn from the simplified master.
SMALL = 32


class Look:
    """What one icon is made of: the plate's colours and light, and which master stands on it."""

    def __init__(self, master, top, bottom, glow, rim, under, eyes_dark):
        self.master = master
        self.top, self.bottom = top, bottom
        self.glow = glow      # light on the plate's upper part: its alpha at the top, and how far down it reaches (0..1)
        self.rim = rim        # the 1 px inner highlight: its alpha at the top of the plate
        self.under = under    # the mascot's own soft shadow on the plate: its alpha, 0 for none
        self.eyes_dark = eyes_dark  # the master's eyes are darker than its body (the white mascot's are)


LIGHT = Look("mascot_light.png", (255, 255, 255), (240, 241, 244), glow=(0.0, 0.5), rim=0.9, under=0.22, eyes_dark=False)
DARK = Look("mascot_dark.png", (27, 27, 31), (11, 11, 13), glow=(0.07, 0.5), rim=0.16, under=0.0, eyes_dark=True)


def squircle(size, inset, exponent=5.0):
    """The shape of a macOS icon: a superellipse, not a rounded rectangle."""
    mask = Image.new("L", (size, size), 0)
    half = (size - 2 * inset) / 2
    centre = size / 2
    points = []
    for i in range(1440):
        t = 2 * math.pi * i / 1440
        c, s = math.cos(t), math.sin(t)
        points.append((centre + half * math.copysign(abs(c) ** (2 / exponent), c),
                       centre + half * math.copysign(abs(s) ** (2 / exponent), s)))
    ImageDraw.Draw(mask).polygon(points, fill=255)
    return mask


def plate_mask(size, inset_points=0.0):
    """The plate's coverage at `size`, from a mask drawn at four times (eight below 128) and scaled down."""
    scale = 8 if size < 128 else 4
    return squircle(size * scale, (INSET + inset_points) * size / SIZE * scale).resize((size, size), Image.LANCZOS)


def layer(rgb, alpha):
    """An RGBA picture from a colour (or an array of colours) and a 0..1 array of alpha."""
    height, width = alpha.shape
    colour = np.broadcast_to(np.asarray(rgb, np.float32), (height, width, 3))
    pixels = np.concatenate([colour, alpha[..., None] * 255.0], axis=2)
    return Image.fromarray(np.clip(pixels + 0.5, 0, 255).astype(np.uint8))


def unit(image):
    return np.asarray(image, np.float32) / 255.0


def ramp(size, top, bottom):
    """A vertical gradient: `size` x `size` x 3."""
    t = np.linspace(0.0, 1.0, size, dtype=np.float32)[:, None, None]
    return np.broadcast_to(np.array(top, np.float32) * (1 - t) + np.array(bottom, np.float32) * t, (size, size, 3))


_MASTERS = {}


def master_of(look):
    """The master, and what is read from it once: its box, the mass of its alpha and where that mass is."""
    if look.master not in _MASTERS:
        master = Image.open(os.path.join(HERE, "art", look.master)).convert("RGBA")
        alpha = np.asarray(master.getchannel("A"), np.float32) / 255.0
        ys, xs = np.nonzero(alpha > 0.5)
        box = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
        _MASTERS[look.master] = (master, box, float(alpha.sum()), (float(xs.mean()), float(ys.mean())))
    return _MASTERS[look.master]


def eyes_of(master, dark_eyes, step=4):
    """The two eyes of a master, each as (middle x, middle y, length, width, angle of its long side) in its pixels, found
    at 1/`step` of its size: the brightest (in the white mascot the darkest) pieces that are tall and narrow, which the
    rim and the gloss are not."""
    small = master.resize((master.width // step, master.height // step), Image.BOX)
    pixels = np.asarray(small.convert("RGB"), np.float32).mean(axis=2)
    alpha = np.asarray(small.getchannel("A"), np.float32) / 255.0
    candidate = (pixels < 70) if dark_eyes else (pixels > 205)
    picture = Image.fromarray(((candidate & (alpha > 0.99)) * 255).astype(np.uint8)).copy()
    found = []
    for y, x in zip(*np.nonzero(np.asarray(picture) == 255)):
        if picture.getpixel((int(x), int(y))) != 255:
            continue
        ImageDraw.floodfill(picture, (int(x), int(y)), 100)
        piece = np.asarray(picture) == 100
        picture.paste(0, (0, 0), Image.fromarray((piece * 255).astype(np.uint8)))
        ys, xs = np.nonzero(piece)
        if not 5000 / step**2 < len(xs) < 150000 / step**2:
            continue
        px, py = xs - xs.mean(), ys - ys.mean()
        _, vectors = np.linalg.eigh(np.cov(np.stack([px, py])))
        (ax, ay), (bx, by) = vectors[:, 1], vectors[:, 0]
        along, across = ax * px + ay * py, bx * px + by * py
        length, width = along.max() - along.min(), across.max() - across.min()
        if length / width >= 1.8 and len(xs) / (length * width) > 0.6:
            shift = (along.max() + along.min()) / 2
            found.append(((xs.mean() + 0.5 + ax * shift) * step, (ys.mean() + 0.5 + ay * shift) * step,
                          length * step, width * step, math.atan2(ay, ax)))
    found.sort(key=lambda eye: -eye[2] * eye[3])
    if len(found) < 2:
        raise SystemExit(f"{len(found)} eyes found in a master that has two")
    return sorted(found[:2])


def blurred(plane, sigma, step=4):
    """A Gaussian blur of a float plane, done at 1/`step` of its size, where the kernel is small."""
    height, width = plane.shape
    small = np.asarray(Image.fromarray(plane).resize((width // step, height // step), Image.BOX), np.float32)
    sigma /= step
    reach = int(3 * sigma) + 1
    kernel = np.exp(-0.5 * (np.arange(-reach, reach + 1) / sigma) ** 2)
    kernel /= kernel.sum()
    for axis in (0, 1):
        padded = np.pad(small, [(reach, reach) if i == axis else (0, 0) for i in range(2)], mode="edge")
        small = sum(w * np.take(padded, range(i, i + small.shape[axis]), axis=axis) for i, w in enumerate(kernel))
    return np.asarray(Image.fromarray(np.asarray(small, np.float32)).resize((width, height), Image.BILINEAR), np.float32)


def simplified(look):
    """The master as the small sizes are drawn from: the gloss and the rim smoothed away, the eyes drawn again as larger
    pills (as Apple's own small icons are drawn), since at 16 and 32 points the fine eyes of the master are mud."""
    master, _, _, _ = master_of(look)
    dark_eyes = look.eyes_dark
    eyes = eyes_of(master, dark_eyes)
    rgb = np.asarray(master.convert("RGB"), np.float32)
    alpha = np.asarray(master.getchannel("A"), np.float32) / 255.0
    height, width = alpha.shape
    yy, xx = np.mgrid[0:height, 0:width].astype(np.float32)

    def pill(eye, grow_length, grow_width, softness):
        """The coverage of a pill the shape of `eye`, made longer and wider; a stadium's distance, one pixel soft."""
        x, y, length, thick, angle = eye
        length, thick = length * grow_length, thick * grow_width
        u = (xx - x) * math.cos(angle) + (yy - y) * math.sin(angle)
        v = -(xx - x) * math.sin(angle) + (yy - y) * math.cos(angle)
        reach = max((length - thick) / 2, 0)
        distance = np.hypot(np.maximum(np.abs(u) - reach, 0), v) - thick / 2
        return np.clip(0.5 - distance / softness, 0, 1)

    original_eyes = np.max([pill(eye, 1.12, 1.35, 1.0) for eye in eyes], axis=0)
    # The body without its eyes: what is around them is smoothed in (a blur that counts only what is not an eye).
    keep = (alpha * (1 - original_eyes)).astype(np.float32)
    smooth = np.stack([blurred(rgb[..., c] * keep, 28) / np.maximum(blurred(keep, 28), 1e-4) for c in range(3)], axis=2)
    body = np.where(original_eyes[..., None] > 0.01, smooth, 0.3 * rgb + 0.7 * smooth)
    colour = np.array([10, 10, 12] if dark_eyes else [250, 250, 252], np.float32)
    big = np.max([pill(eye, 1.2, 1.7, 1.5) for eye in eyes], axis=0)[..., None]
    out = body * (1 - big) + colour * big
    pic = np.concatenate([out, alpha[..., None] * 255.0], axis=2)
    return Image.fromarray(np.clip(pic + 0.5, 0, 255).astype(np.uint8))


_SIMPLE = {}


def fit_scale(look):
    """How much a master is scaled on the 1024 grid: Light stands MASCOT_HEIGHT tall and Dark is made to Light's area."""
    _, box, area, _ = master_of(look)
    _, light_box, light_area, _ = master_of(LIGHT)
    return MASCOT_HEIGHT / (light_box[3] - light_box[1]) * math.sqrt(light_area / area)


def optical_middle(box, mass):
    """The point of a master, in the pixels of its box, that goes in the middle of the plate: half-way between the
    middle of the box and the centre of mass."""
    return ((box[2] - box[0]) / 2 + (mass[0] - box[0])) / 2, ((box[3] - box[1]) / 2 + (mass[1] - box[1])) / 2


def mascot_on(size, look):
    """The mascot sized for a canvas of `size`, and the corner of the canvas that it goes at.

    Its height is the same for both looks up to the area: Dark is scaled until it covers what Light covers. What goes
    in the middle of the plate is not the box of a mascot that points to the right but half-way between the middle of
    its box and its centre of mass, which sits further left."""
    master, box, area, mass = master_of(look)
    scale = fit_scale(look) * size / SIZE
    if size <= SMALL:
        # Small sizes: the simplified master, and a little larger on the plate, as there is no room for the margin.
        if look.master not in _SIMPLE:
            _SIMPLE[look.master] = simplified(look)
        master = _SIMPLE[look.master]
        scale *= 1.0 + 0.2 * (SMALL - size) / SMALL + 0.1
    trimmed = master.crop(box)
    pic = trimmed.resize((max(1, round(trimmed.width * scale)), max(1, round(trimmed.height * scale))), Image.LANCZOS)
    middle = optical_middle(box, mass)
    return pic, (round(size / 2 - middle[0] * scale), round(size / 2 - middle[1] * scale))


def draw(look, size=SIZE):
    """One icon of `size` pixels: the shadow, the plate, its light and rim, the mascot."""
    k = size / SIZE
    plate = plate_mask(size)
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))

    # The shadow of the plate: blur 28 as a design tool counts it (a sigma of 14), 12 down, 30 % black.
    shadow = Image.new("L", (size, size), 0)
    shadow.paste(plate, (0, round(12 * k)))
    shadow = shadow.filter(ImageFilter.GaussianBlur(max(14 * k, 0.4)))
    image = Image.alpha_composite(image, layer((0, 0, 0), unit(shadow) * 0.30))

    # The plate, with a light that fades out down its upper part.
    body = ramp(size, look.top, look.bottom)
    strength, reach = look.glow
    if strength:
        y = np.linspace(0.0, 1.0, size, dtype=np.float32)[:, None, None]
        fade = np.clip(1.0 - y / reach, 0.0, 1.0) ** 1.6 * strength
        body = body * (1 - fade) + 255.0 * fade
    image = Image.alpha_composite(image, layer(body, unit(plate)))

    # The 1 px inner highlight, brighter at the top than at the foot.
    if size >= 128:
        ring = unit(ImageChops.subtract(plate, plate_mask(size, inset_points=1.2)))
        y = np.linspace(0.0, 1.0, size, dtype=np.float32)[:, None]
        image = Image.alpha_composite(image, layer((255, 255, 255), ring * look.rim * np.clip(1.0 - y * 1.1, 0.12, 1.0)))

    pic, corner = mascot_on(size, look)
    if look.under:
        under = Image.new("L", image.size, 0)
        under.paste(pic.getchannel("A"), (corner[0], corner[1] + round(14 * k)))
        under = under.filter(ImageFilter.GaussianBlur(max(12 * k, 0.4)))
        image = Image.alpha_composite(image, layer((0, 0, 0), unit(under) * look.under))
    image.alpha_composite(pic, corner)
    return image


def pack(look, target):
    """The ten pictures of an iconset, each drawn at its own size, packed by iconutil."""
    with tempfile.TemporaryDirectory() as scratch:
        folder = os.path.join(scratch, "icons.iconset")
        os.makedirs(folder)
        for name, pixels in ICONSET:
            draw(look, pixels).save(os.path.join(folder, name), optimize=True)
        subprocess.run(["iconutil", "-c", "icns", folder, "-o", target], check=True)


# The two icons: the look, and the name of its files in this folder.
ICONS = ((LIGHT, "AppIcon"), (DARK, "AppIconDark"))

# The same icon as an Icon Composer package, which macOS 26 draws as Liquid Glass and follows the Mac's look with. The
# plate is not drawn here: it is the package's fill, and the package's canvas is the plate itself (the system puts it on the
# Mac's grid and adds its shadow), so what the .icns draws on the 824-point plate is blown up by FULL. One layer, the mascot:
# its image and place change with the look. What was found out about the format, each point seen with Xcode 26.3's ictool:
#  * The BASE value of a key that is specialised goes inside its array, as the entry that has no "appearance". A plain
#    "image-name" or "fill" beside "image-name-specializations" or "fill-specializations" is read, and the array is then
#    silently ignored: no error, the Dark icon is the Light one. (check_package looks for it.)
#  * "tinted" is the art of FOUR looks: Tinted Light and Dark and Clear Light and Dark. They are made by the system out of the
#    layer, and the black mascot turns into a grey ghost there, so they are given the white one.
#  * Glass shows only with the layer's "glass" and the group's "specular" both true; the mascot has its gloss painted in.
#  * actool tells nothing of a key it does not know, and a package it cannot read is a warning with exit status 0: look for
#    Assets.car (bundle.sh does), and look at a render (ictool, see check_package) to know that a key did anything.
PACKAGE = "AppIcon.icon"
FULL = SIZE / (SIZE - 2 * INSET)


def srgb(rgb):
    return "srgb:%.5f,%.5f,%.5f,1.00000" % tuple(c / 255.0 for c in rgb)


def plate_fill(look):
    """The plate: a gradient from the top colour to the foot's, as the .icns has it. (Its faint light at the top is the
    system's edge light in the package.)"""
    return {"linear-gradient": [srgb(look.top), srgb(look.bottom)],
            "orientation": {"start": {"x": 0.5, "y": 0}, "stop": {"x": 0.5, "y": 1}}}


def placed(look):
    """Where a master goes in the package: its scale and where its middle is moved to, in points of the 1024-point canvas.
    A layer stands in the middle of the canvas whole (its transparent margin too), one pixel of it one point, and the
    translation is added to that, not scaled, down and to the right. The point to bring to the middle is the same optical
    middle that mascot_on() uses, so the package and the .icns put the mascot in the same place on the plate."""
    master, box, _, mass = master_of(look)
    scale = fit_scale(look) * FULL
    mx, my = optical_middle(box, mass)
    return {"scale": round(scale, 5),
            "translation-in-points": [round(-(box[0] + mx - master.width / 2) * scale, 3),
                                      round(-(box[1] + my - master.height / 2) * scale, 3)]}


def package_json():
    """icon.json: Default is the Light icon, Dark the white mascot on the near-black plate, and Tinted (and so Clear) the
    white mascot as well, with the plate the system makes."""
    light, dark = placed(LIGHT), placed(DARK)
    return {
        "fill-specializations": [{"value": plate_fill(LIGHT)}, {"appearance": "dark", "value": plate_fill(DARK)}],
        "groups": [{
            "layers": [{
                "name": "Mascot",
                "glass": False,
                "image-name-specializations": [{"value": LIGHT.master}, {"appearance": "dark", "value": DARK.master},
                                               {"appearance": "tinted", "value": DARK.master}],
                "position-specializations": [{"value": light}, {"appearance": "dark", "value": dark},
                                             {"appearance": "tinted", "value": dark}],
            }],
            "shadow": {"kind": "neutral", "opacity": 0.5},
            "translucency": {"enabled": False, "value": 0.5},
            "specular": False,
        }],
        "supported-platforms": {"squares": ["macOS"]},
    }


def write_package():
    """icon/AppIcon.icon: icon.json and the two masters as its assets."""
    folder = os.path.join(HERE, PACKAGE)
    assets = os.path.join(folder, "Assets")
    os.makedirs(assets, exist_ok=True)
    with open(os.path.join(folder, "icon.json"), "w") as out:
        out.write(json.dumps(package_json(), indent=2) + "\n")
    names = [look.master for look in (LIGHT, DARK)]
    for name in names:
        shutil.copyfile(os.path.join(HERE, "art", name), os.path.join(assets, name))
    for stale in set(os.listdir(assets)) - set(names):
        os.remove(os.path.join(assets, stale))
    print("wrote", PACKAGE)


def build():
    for look, stem in ICONS:
        draw(look).save(os.path.join(HERE, stem + "-1024.png"), optimize=True)
        pack(look, os.path.join(HERE, stem + ".icns"))
        print("wrote", stem + ".icns and", stem + "-1024.png")
    write_package()


def shapes_agree():
    """How well the two masters' silhouettes cover each other once the Dark one has the Light one's area and both stand
    on their centres of mass (intersection over union), and what the Dark one's area is of the Light one's."""
    flags, areas = [], []
    for look in (LIGHT, DARK):
        master = master_of(look)[0]
        flags.append(np.asarray(master.getchannel("A")) > 127)
        areas.append(int(flags[-1].sum()))
    ratio = areas[1] / areas[0]
    dark = Image.fromarray((flags[1] * 255).astype(np.uint8))
    shrink = 1 / math.sqrt(ratio)
    dark = dark.resize((round(dark.width * shrink), round(dark.height * shrink)), Image.LANCZOS)
    flags[1] = np.asarray(dark) > 127
    reach = 2000
    canvases = []
    for mask in flags:
        ys, xs = np.nonzero(mask)
        canvas = np.zeros((reach, reach), bool)
        top, left = reach // 2 - round(ys.mean()), reach // 2 - round(xs.mean())
        canvas[top:top + mask.shape[0], left:left + mask.shape[1]] = mask
        canvases.append(canvas)
    return float((canvases[0] & canvases[1]).sum() / (canvases[0] | canvases[1]).sum()), ratio


def xcode_tool(relative):
    """A tool of Xcode by its path under the developer folder (DEVELOPER_DIR, else xcode-select's), or None. The Command
    Line Tools have no actool and no Icon Composer, and a Mac or a runner without Xcode is not a failure here."""
    root = os.environ.get("DEVELOPER_DIR")
    if not root:
        run = subprocess.run(["xcode-select", "-p"], capture_output=True, text=True)
        root = run.stdout.strip() if run.returncode == 0 else None
    path = os.path.normpath(os.path.join(root, relative)) if root else None
    return path if path and os.access(path, os.X_OK) else None


ACTOOL = "usr/bin/actool"
ICTOOL = "../Applications/Icon Composer.app/Contents/Executables/ictool"


def plain_beside_array(node, where="icon.json"):
    """The places where a key stands beside its own `-specializations` array (see the note above PACKAGE), and the places
    where such an array has no entry for the base look, or two."""
    found = []
    if isinstance(node, dict):
        for key, value in node.items():
            if key.endswith("-specializations"):
                if key[:-len("-specializations")] in node:
                    found.append(f"{where}: '{key[:-len('-specializations')]}' stands beside '{key}'")
                if sum(1 for entry in value if "appearance" not in entry) != 1:
                    found.append(f"{where}: '{key}' needs exactly one entry without an appearance (the base)")
            found += plain_beside_array(value, f"{where}.{key}")
    elif isinstance(node, list):
        for i, value in enumerate(node):
            found += plain_beside_array(value, f"{where}[{i}]")
    return found


def luminance(pixels):
    return 0.2126 * pixels[..., 0] + 0.7152 * pixels[..., 1] + 0.0722 * pixels[..., 2]


def check_package(need):
    """The package against what package_json() writes and, where Xcode is, against its own tools: ictool draws each look
    and the plate and the mascot of each are what they should be, and actool turns the package into an Assets.car that has
    the three looks of macOS 26."""
    folder = os.path.join(HERE, PACKAGE)
    path = os.path.join(folder, "icon.json")
    if not need(os.path.exists(path), f"{PACKAGE}: icon.json is there"):
        return
    with open(path) as f:
        doc = json.load(f)
    need(doc == package_json(), f"{PACKAGE}/icon.json is what package_json() writes (a hand edit, or a new colour or master, shows here)")
    for look in (LIGHT, DARK):
        asset = os.path.join(folder, "Assets", look.master)
        need(os.path.exists(asset) and filecmp.cmp(asset, os.path.join(HERE, "art", look.master), shallow=False),
             f"{PACKAGE}/Assets/{look.master} is icon/art/{look.master}")
    found = plain_beside_array(doc)
    need(not found, "every specialised key has its base inside its array" + ("" if not found else ": " + "; ".join(found)))

    ictool = xcode_tool(ICTOOL)
    if ictool is None:
        print("skip  ictool: no Xcode here (DEVELOPER_DIR or xcode-select), so no render of the package")
    else:
        with tempfile.TemporaryDirectory() as scratch:
            seen = {}
            for rendition in ("Default", "Dark", "TintedLight", "TintedDark", "ClearLight", "ClearDark"):
                out = os.path.join(scratch, rendition + ".png")
                run = subprocess.run([ictool, folder, "--export-image", "--output-file", out, "--platform", "macOS", "--rendition",
                                      rendition, "--width", "256", "--height", "256", "--scale", "1"],
                                     capture_output=True, text=True, timeout=120)
                if not need(run.returncode == 0 and os.path.exists(out), f"ictool draws {rendition} ({run.stderr.strip() or 'no complaint'})"):
                    continue
                pixels = luminance(np.asarray(Image.open(out).convert("RGBA"), np.float32))
                # The plate at a tenth of the width in the middle (clear of the mascot) and the middle fifth of the canvas.
                seen[rendition] = (float(pixels[128, 26]), float(pixels[98:158, 98:158].mean()))
            # Numbers of the render at 256 px: Default plate 249 and mascot 73, Dark plate 20 and mascot 183.
            if "Default" in seen:
                plate, mascot = seen["Default"]
                need(plate > 235 and mascot < 110, f"Default: a light plate ({plate:.0f}) with the black mascot ({mascot:.0f})")
            if "Dark" in seen:
                plate, mascot = seen["Dark"]
                need(plate < 45 and mascot > 140, f"Dark: a near-black plate ({plate:.0f}) with the white mascot ({mascot:.0f})")
            for rendition in ("TintedLight", "TintedDark", "ClearLight", "ClearDark"):
                if rendition in seen:
                    plate, mascot = seen[rendition]
                    need(mascot > plate + 25, f"{rendition}: the white mascot ({mascot:.0f}) is lighter than the plate ({plate:.0f}); the black one is not")

    actool = xcode_tool(ACTOOL)
    if actool is None:
        print("skip  actool: no Xcode here, so the package is not compiled")
        return
    with tempfile.TemporaryDirectory() as scratch:
        # actool names the asset by the package's folder name, and exits 0 when it cannot read a package: look for the file.
        # The oldest system is the app's own, macOS 15.0: bundle.sh compiles this same package for it and Info.plist asks for it
        # (release/check_minimum_test.sh pins those two), so this check must compile what the release compiles.
        run = subprocess.run([actool, folder, "--compile", scratch, "--output-format", "human-readable-text", "--notices",
                              "--warnings", "--errors", "--output-partial-info-plist", os.path.join(scratch, "icon.plist"),
                              "--app-icon", "AppIcon", "--target-device", "mac", "--minimum-deployment-target", "15.0",
                              "--platform", "macosx"], capture_output=True, text=True, timeout=300)
        car = os.path.join(scratch, "Assets.car")
        said = (run.stdout + run.stderr).strip()
        if not need(os.path.exists(car) and "warning" not in said,
                    f"actool compiles {PACKAGE} to an Assets.car ({'no warning' if os.path.exists(car) else (said.splitlines() or ['no output'])[-1]})"):
            return
        info = subprocess.run(["xcrun", "assetutil", "--info", car], capture_output=True, text=True)
        groups = sorted(e.get("Appearance", "") for e in json.loads(info.stdout) if e.get("AssetType") == "IconGroup") if info.returncode == 0 else []
        need(groups == ["ISAppearanceTintable", "NSAppearanceNameAqua", "NSAppearanceNameDarkAqua"],
             f"Assets.car holds the three looks of macOS 26 ({', '.join(groups) or 'none'})")
        # bundle.sh writes CFBundleIconName itself (and Info.plist has CFBundleIconFile): they are the names that actool says.
        with open(os.path.join(scratch, "icon.plist"), "rb") as f:
            keys = plistlib.load(f)
        need(keys.get("CFBundleIconName") == "AppIcon" and keys.get("CFBundleIconFile") == "AppIcon",
             f"actool's plist names the icon as bundle.sh does (CFBundleIconName {keys.get('CFBundleIconName')}, CFBundleIconFile {keys.get('CFBundleIconFile')})")


def check():
    """Looks at the files that build() wrote, and says what is wrong with them; the exit status is 1 if anything is."""
    problems = []

    def need(good, what):
        print(("ok    " if good else "FAIL  ") + what)
        if not good:
            problems.append(what)
        return good

    for look, stem in ICONS:
        icns, png = os.path.join(HERE, stem + ".icns"), os.path.join(HERE, stem + "-1024.png")
        if not need(os.path.exists(icns) and os.path.exists(png), f"{stem}: the .icns and the 1024 picture are there"):
            continue
        with tempfile.TemporaryDirectory() as scratch:
            folder = os.path.join(scratch, "back.iconset")
            run = subprocess.run(["iconutil", "-c", "iconset", icns, "-o", folder], capture_output=True, text=True)
            if not need(run.returncode == 0, f"{stem}.icns: iconutil reads it ({run.stderr.strip() or 'no complaint'})"):
                continue
            given = sorted(os.listdir(folder))
            need(given == sorted(name for name, _ in ICONSET), f"{stem}.icns gives {len(given)} sizes back, the ten that an iconset has")
            for name, pixels in ICONSET:
                if not os.path.exists(os.path.join(folder, name)):
                    continue
                pic = Image.open(os.path.join(folder, name)).convert("RGBA")
                alpha = unit(pic.getchannel("A"))
                solid = alpha > 0.99
                grey = np.asarray(pic.convert("L"), np.float32)[solid]
                # The plate covers about 0.6 of its square (shadow included); a mascot makes the plate's pixels differ a lot.
                need(pic.size == (pixels, pixels) and 0.45 < alpha.mean() < 0.75 and grey.size > 0 and grey.std() > 20,
                     f"{stem} {name}: {pic.width} x {pic.height}, plate covers {alpha.mean():.2f}, "
                     f"spread of the plate's grey {grey.std() if grey.size else 0:.0f}: a mascot is on it")
            biggest = Image.open(os.path.join(folder, "icon_512x512@2x.png")).convert("RGBA")
            same = np.array_equal(np.asarray(biggest), np.asarray(Image.open(png).convert("RGBA")))
            need(same, f"{stem}-1024.png is the 1024 picture of {stem}.icns")

    overlap, ratio = shapes_agree()
    need(overlap > 0.985, f"the two mascots have one shape: {overlap:.4f} overlap once the Dark one is "
                          f"{ratio:.3f} of the Light one's area and shrunk to it")
    sizes = []
    for look, _ in ICONS:
        pic, _ = mascot_on(SIZE, look)
        sizes.append(float(np.asarray(pic.getchannel("A"), np.float32).sum()) / 255.0)
    need(abs(sizes[1] / sizes[0] - 1) < 0.01, f"the two mascots are drawn at one size: Dark covers {sizes[1] / sizes[0]:.4f} of Light")
    check_package(need)
    if problems:
        print(f"check: {len(problems)} things wrong")
        return 1
    print("check: all good")
    return 0


def main():
    if "--check" in sys.argv[1:]:
        return check()
    if "--package" in sys.argv[1:]:
        write_package()
        return 0
    build()


if __name__ == "__main__":
    sys.exit(main())
