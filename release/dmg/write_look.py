#!/usr/bin/env python3
"""Writes, reads and checks the look of the disk image's window: its size, the picture behind the icons, and where each icon stands.

    write_look.py write  MOUNT [--volume NAME] [--app NAME]    writes MOUNT/.DS_Store from layout.json, for the volume mounted at MOUNT
    write_look.py read   FILE|MOUNT                            prints what a .DS_Store says, as JSON
    write_look.py verify MOUNT [--volume NAME] [--app NAME]    reads MOUNT/.DS_Store back and checks it against layout.json and the volume;
                                                               says what is wrong, one line each, and exits 1 when anything is

Finder reads the folder's window from the `.DS_Store` in the folder: the `bwsp` entry of the folder `.` has the window's frame, `icvp` has
the icon view (sizes, the background as an alias of the picture) and each icon has an `Iloc` entry with the place of its centre. This is
what the AppleScript way of making such an image makes Finder write, written directly, so that making the image needs no Finder, no
window server and no permission to control another application.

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

LAYOUT = os.path.join(HERE, "layout.json")
PICTURES = (".background/background.tiff", ".background/background.png")
# The ground of the picture (Cursio Dark's 131313), as the colour Finder shows where no picture reaches.
GROUND = 0x13 / 255.0


def load_layout(path=LAYOUT):
    with open(path) as handle:
        return json.load(handle)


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
    for relative in PICTURES:
        if os.path.isfile(os.path.join(mount, relative)):
            return relative
    raise SystemExit("write_look.py: the volume has no picture in .background")


def records(layout, mount, volume, app):
    """The entries of the .DS_Store: the folder's window and view, and the place of each item that is on the volume."""
    picture = picture_in(mount)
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
    icvp = {
        "viewOptionsVersion": 1,
        "backgroundType": 2,
        "backgroundColorRed": GROUND,
        "backgroundColorGreen": GROUND,
        "backgroundColorBlue": GROUND,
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
        if "backgroundImageAlias" in view:
            alias = macalias.parse(view["backgroundImageAlias"])
            out["picture"] = {"name": alias.get("unicode_name") or alias["file_name"], "volume": alias["volume_name"],
                              "path": alias.get("posix_path"), "cnid": alias["cnid"]}
    for name, kinds in entries.items():
        if "Iloc" in kinds:
            x, y = struct.unpack(">II", kinds["Iloc"][:8])
            out["items"][name] = {"x": x, "y": y}
    return out


def problems(layout, mount, volume, app):
    """The reasons the volume's .DS_Store does not give the window the layout asks for; an empty list when it does."""
    path = os.path.join(mount, ".DS_Store")
    if not os.path.isfile(path):
        return ["there is no .DS_Store in the image"]
    try:
        with open(path, "rb") as handle:
            look = read_look(handle.read())
    except (ValueError, KeyError, struct.error, plistlib.InvalidFileException) as why:
        return [".DS_Store cannot be read: %s" % why]
    found = []
    if look.get("window") != window_bounds(layout):
        found.append("the window is %s and should be %s" % (look.get("window"), window_bounds(layout)))
    if look.get("icon_size") != float(layout["icon_size"]) or look.get("text_size") != float(layout["text_size"]):
        found.append("the icons are %s with text %s and should be %s with text %s"
                     % (look.get("icon_size"), look.get("text_size"), layout["icon_size"], layout["text_size"]))
    if look.get("background_type") != 2 or "picture" not in look:
        found.append(".DS_Store names no background picture")
    else:
        picture = look["picture"]
        shown = picture_in(mount)
        want = "/" + shown
        if picture["path"] != want:
            found.append("the background is %s and the picture in the image is %s" % (picture["path"], want))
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
    return found


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("command", choices=("write", "read", "verify"))
    parser.add_argument("where")
    parser.add_argument("--volume", help="the volume's name (default: the layout's)")
    parser.add_argument("--app", help="the app's name in the image, when it is not the layout's")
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
    found = problems(layout, args.where, args.volume, args.app)
    for line in found:
        print("write_look.py: " + line, file=sys.stderr)
    if not found:
        print("write_look.py: the window's look is as the layout says")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
