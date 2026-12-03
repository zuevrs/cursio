#!/usr/bin/env python3
"""Writes, reads and checks the look of the disk image's window: its size, the picture behind the icons, and where each icon stands.

    write_look.py write  MOUNT [--volume NAME] [--app NAME]    writes MOUNT/.DS_Store from layout.json, for the volume mounted at MOUNT
    write_look.py read   FILE|MOUNT                            prints what a .DS_Store says, as JSON
    write_look.py verify MOUNT [--volume NAME] [--app NAME] [--lenient]
                                                               reads MOUNT/.DS_Store back and checks it against layout.json and the volume;
                                                               says what is wrong, one line each, and exits 1 when anything is. Another
                                                               file in the image than the layout has a place for is wrong, unless --lenient

Finder reads the folder's window from the `.DS_Store` in the folder: the `bwsp` entry of the folder `.` has the window's frame, `icvp` has
the icon view (sizes, the background as an alias of the picture) and each icon has an `Iloc` entry with the place of its centre. This is
what the AppleScript way of making such an image makes Finder write, written directly, so that making the image needs no Finder, no
window server and no permission to control another application.

The picture is held to one rule that no other part of this file needs: it holds no word. It may differ from the ground only inside the arrow's
box of layout.json, and there only in the arrow's own colour (the ground mixed with it), so a line of text that is put on it, in any colour, anywhere
in the window, is found by `stray_ink` whatever drew it. That is read from the picture's own pixels and the layout, not from make_background.py.

The picture is `.background/background.tiff` when the volume has it (one file that holds the 1x and the 2x picture, from which Finder picks
the one that suits the screen), else `.background/background.png`. The alias is built from the picture as it is on the mounted volume,
because Finder finds a file again by the numbers that the volume gave it.
"""
import argparse
import json
import os
import plistlib
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsstore  # noqa: E402
import macalias  # noqa: E402
import pngio  # noqa: E402

LAYOUT = os.path.join(HERE, "layout.json")
PICTURES = (".background/background.tiff", ".background/background.png")
# What may stand in the picture's folder, and the hidden things that a volume or the look itself puts at the top of the image.
PICTURE_FILES = ("background.png", "background@2x.png", "background.tiff")
HIDDEN_OK = (".background", ".DS_Store", ".VolumeIcon.icns", ".fseventsd", ".Trashes", ".Spotlight-V100", ".TemporaryItems", ".DocumentRevisions-V100")


def load_layout(path=LAYOUT):
    with open(path) as handle:
        return json.load(handle)


def ground_of(layout):
    """The layout's ground colour as the three floats of Finder's view options: what Finder shows where the picture does not reach."""
    text = layout["ground"].lstrip("#")
    return tuple(int(text[i:i + 2], 16) / 255.0 for i in (0, 2, 4))


def window_bounds(layout):
    """The window's frame as Finder writes it: the content's size plus the title bar that Finder adds above it."""
    w = layout["window"]
    return "{{%d, %d}, {%d, %d}}" % (w["x"], w["y"], w["width"], w["height"] + w.get("title_bar", 28))


def item_names(layout, app):
    """The names the layout's places are for on this volume: the app under the name it really has, the rest as written."""
    out = {}
    for name, at in layout["items"].items():
        out[app if app and name.endswith(".app") else name] = at
    return out


def picture_in(mount):
    """The picture the volume has, as a path from its root, or None."""
    for relative in PICTURES:
        if os.path.isfile(os.path.join(mount, relative)):
            return relative
    return None


def records(layout, mount, volume, app):
    """The entries of the .DS_Store: the folder's window and view, and the place of each item that is on the volume."""
    picture = picture_in(mount)
    if picture is None:
        raise SystemExit("write_look.py: the volume has no picture in .background")
    alias = macalias.for_file(os.path.join(mount, picture), mount, volume, "/Volumes/" + volume)
    bwsp = {
        "ContainerShowSidebar": False,
        "PreviewPaneVisibility": False,
        "ShowPathbar": False,
        "ShowSidebar": False,
        "ShowStatusBar": False,
        "ShowTabView": False,
        "ShowToolbar": False,
        "SidebarWidth": 180,
        "WindowBounds": window_bounds(layout),
    }
    red, green, blue = ground_of(layout)
    icvp = {
        "viewOptionsVersion": 1,
        "backgroundType": 2,
        "backgroundColorRed": red,
        "backgroundColorGreen": green,
        "backgroundColorBlue": blue,
        "backgroundImageAlias": alias,
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "arrangeBy": "none",
        "showIconPreview": True,
        "showItemInfo": False,
        "labelOnBottom": True,
        "textSize": float(layout["text_size"]),
        "iconSize": float(layout["icon_size"]),
        "scrollPositionX": 0.0,
        "scrollPositionY": 0.0,
    }
    out = [
        (".", "bwsp", "blob", plistlib.dumps(bwsp, fmt=plistlib.FMT_BINARY)),
        (".", "icvp", "blob", plistlib.dumps(icvp, fmt=plistlib.FMT_BINARY)),
        (".", "vSrn", "long", 1),
        (".", "vstl", "type", "icnv"),
    ]
    for name, at in item_names(layout, app).items():
        if os.path.lexists(os.path.join(mount, name)):
            out.append((name, "Iloc", "blob", struct.pack(">IIII", at["x"], at["y"], 0xFFFFFFFF, 0xFFFF0000)))
    return out


def read_look(data):
    """What a .DS_Store says about its folder's window, as plain data."""
    entries = dsstore.table(dsstore.read(data))
    here = entries.get(".", {})
    out = {"items": {}}
    if "bwsp" in here:
        out["window"] = plistlib.loads(here["bwsp"]).get("WindowBounds")
    if "icvp" in here:
        view = plistlib.loads(here["icvp"])
        out["icon_size"] = view.get("iconSize")
        out["text_size"] = view.get("textSize")
        out["background_type"] = view.get("backgroundType")
        out["ground"] = (view.get("backgroundColorRed"), view.get("backgroundColorGreen"), view.get("backgroundColorBlue"))
        if "backgroundImageAlias" in view:
            alias = macalias.parse(view["backgroundImageAlias"])
            out["picture"] = {"name": alias.get("unicode_name") or alias["file_name"], "volume": alias["volume_name"],
                              "path": alias.get("posix_path"), "cnid": alias["cnid"]}
    for name, kinds in entries.items():
        if "Iloc" in kinds:
            x, y = struct.unpack(">II", kinds["Iloc"][:8])
            out["items"][name] = {"x": x, "y": y}
    return out


def problems(layout, mount, volume, app, lenient=False):
    """The reasons the volume's .DS_Store does not give the window the layout asks for; an empty list when it does.

    Unless `lenient`, anything at the top of the image or in the picture's folder that the layout has no place for is a reason too: the
    image that is made may carry another file, the image that is released may not.
    """
    path = os.path.join(mount, ".DS_Store")
    if not os.path.isfile(path):
        return ["there is no .DS_Store in the image"]
    try:
        with open(path, "rb") as handle:
            look = read_look(handle.read())
    except (ValueError, KeyError, struct.error, plistlib.InvalidFileException) as why:
        return [".DS_Store cannot be read: %s" % why]
    found = picture_problems(layout, mount, lenient)
    if look.get("window") != window_bounds(layout):
        found.append("the window is %s and should be %s" % (look.get("window"), window_bounds(layout)))
    if look.get("icon_size") != float(layout["icon_size"]) or look.get("text_size") != float(layout["text_size"]):
        found.append("the icons are %s with text %s and should be %s with text %s"
                     % (look.get("icon_size"), look.get("text_size"), layout["icon_size"], layout["text_size"]))
    ground = look.get("ground")
    if ground is None or any(had is None or abs(had - want) > 1e-6 for had, want in zip(ground, ground_of(layout))):
        found.append("the ground colour is %s and should be %s" % (ground, ground_of(layout)))
    if look.get("background_type") != 2 or "picture" not in look:
        found.append(".DS_Store names no background picture")
    else:
        picture = look["picture"]
        shown = picture_in(mount)
        if shown is None:
            found.append(".DS_Store names %s and the image has no picture" % picture["path"])
        elif picture["path"] != "/" + shown:
            found.append("the background is %s and the picture in the image is /%s" % (picture["path"], shown))
        else:
            real = os.stat(os.path.join(mount, shown))
            if picture["cnid"] != real.st_ino:
                found.append("the background's number is %d and the picture's on the volume is %d" % (picture["cnid"], real.st_ino))
        if volume and picture["volume"] != volume:
            found.append("the background is on the volume %r and this one is %r" % (picture["volume"], volume))
    for name, at in item_names(layout, app).items():
        if not os.path.lexists(os.path.join(mount, name)):
            if name.endswith(".app") or name == "Applications":
                found.append("%s is not in the image" % name)
            continue
        if look["items"].get(name) != {"x": at["x"], "y": at["y"]}:
            found.append("%s stands at %s and should stand at (%d, %d)" % (name, look["items"].get(name), at["x"], at["y"]))
    for name in look["items"]:
        if not os.path.lexists(os.path.join(mount, name)):
            found.append("a place is kept for %r, which is not in the image" % name)
    allowed = set(item_names(layout, app)) | set(HIDDEN_OK)
    for name in sorted(os.listdir(mount)):
        if name not in allowed and not lenient:
            found.append("%s is in the image and the layout has no place for it" % name)
    return found


def stray_ink(layout, width, height, rgba, scale):
    """The first pixel (x, y) of a picture drawn at `scale` that is neither the ground nor the arrow, or None when there is none. Outside the arrow's
    box (layout.json, `arrow`, in points) every pixel is the ground; inside it a pixel is the ground mixed with the arrow's colour, whatever the share,
    and nothing else. A word in black, grey or any other colour than the arrow's is stray ink wherever it stands; one in the arrow's own colour, inside
    its box, is the one thing this does not see."""
    ground = tuple(round(v * 255) for v in ground_of(layout))
    box = layout["arrow"]
    colour = tuple(int(box["colour"].lstrip("#")[i:i + 2], 16) for i in (0, 2, 4))
    left, right = int(box["left"] * scale), int(box["right"] * scale)
    top, bottom = int((box["y"] - box["reach"]) * scale), int((box["y"] + box["reach"]) * scale)
    bare = bytes(ground + (255,)) * width
    along = tuple(colour[k] - ground[k] for k in range(3))
    length2 = sum(v * v for v in along) or 1
    for y in range(height):
        row = rgba[4 * y * width:4 * (y + 1) * width]
        if row == bare:
            continue
        for x in range(width):
            pixel = row[4 * x:4 * x + 4]
            if all(abs(pixel[k] - ground[k]) <= 1 for k in range(3)) and pixel[3] == 255:
                continue
            if not (top <= y < bottom and left <= x < right):
                return (x, y)
            share = sum((pixel[k] - ground[k]) * along[k] for k in range(3)) / length2
            if not -0.02 <= share <= 1.02 or any(abs(pixel[k] - (ground[k] + along[k] * share)) > 4 for k in range(3)):
                return (x, y)
    return None


def picture_problems(layout, mount, lenient=False):
    """What is wrong with the picture's files in the volume: missing, the wrong size, or something else in their folder."""
    found = []
    folder = os.path.join(mount, ".background")
    if not os.path.isfile(os.path.join(folder, "background.png")):
        found.append("the image has no .background/background.png")
    if not os.path.isdir(folder):
        return found
    window = layout["window"]
    for name in sorted(os.listdir(folder)):
        if name not in PICTURE_FILES and not lenient:
            found.append(".background/%s is not one of the picture's files" % name)
    for name, scale in (("background.png", 1), ("background@2x.png", 2)):
        path = os.path.join(folder, name)
        if not os.path.isfile(path):
            continue
        try:
            got = pngio.info(path)[:2]
        except ValueError:
            found.append(".background/%s is not a PNG" % name)
            continue
        want = (window["width"] * scale, window["height"] * scale)
        if got != want:
            found.append(".background/%s is %d x %d and the window needs %d x %d" % (name, got[0], got[1], want[0], want[1]))
            continue
        width, height, rgba = pngio.read(path)
        at = stray_ink(layout, width, height, rgba, scale)
        if at is not None:
            found.append(".background/%s has something on it that is neither the ground nor the arrow, at (%.0f, %.0f) points: the picture holds no word"
                         % (name, at[0] / scale, at[1] / scale))
    return found


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("command", choices=("write", "read", "verify"))
    parser.add_argument("where")
    parser.add_argument("--volume", help="the volume's name (default: the layout's)")
    parser.add_argument("--app", help="the app's name in the image, when it is not the layout's")
    parser.add_argument("--lenient", action="store_true", help="verify: let other files be in the image (the layout has no place for them)")
    parser.add_argument("--layout", default=LAYOUT)
    args = parser.parse_args(argv)
    layout = load_layout(args.layout)
    volume = args.volume or layout["volume"]
    if args.command == "read":
        path = os.path.join(args.where, ".DS_Store") if os.path.isdir(args.where) else args.where
        with open(path, "rb") as handle:
            print(json.dumps(read_look(handle.read()), indent=2, sort_keys=True))
        return 0
    if args.command == "write":
        data = dsstore.build(records(layout, args.where, volume, args.app))
        target = os.path.join(args.where, ".DS_Store")
        with open(target, "wb") as handle:
            handle.write(data)
        print("write_look.py: wrote %s (%d bytes)" % (target, len(data)))
        return 0
    found = problems(layout, args.where, args.volume, args.app, args.lenient)
    for line in found:
        print("write_look.py: " + line, file=sys.stderr)
    if not found:
        print("write_look.py: the window's look is as the layout says")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
