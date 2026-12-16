"""Checks that the files a comparison needs are on this computer, whole and as pinned.

Nothing is downloaded here. `plan` says what to fetch and from where; `verify` looks at what is in a folder:
each pinned file must exist, have the pinned size and the pinned SHA-256, and the disk must have room for
the files that are still missing, with a margin.
"""

import json
import os
import shutil

import wavtools

HERE = os.path.dirname(os.path.abspath(__file__))
PINS = os.path.join(HERE, "pins.json")


def load_pins(path=PINS):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def _existing_parent(path):
    path = os.path.abspath(path)
    while not os.path.exists(path):
        parent = os.path.dirname(path)
        if parent == path:
            break
        path = parent
    return path


def free_bytes(folder):
    """The bytes free on the disk that holds `folder` (or the nearest folder above it that exists)."""
    return shutil.disk_usage(_existing_parent(folder)).free


def verify(folder, pins=None):
    """One row per pinned file, `{"id", "status", "detail"}`, and the room that is left on the disk.

    The status is `ok`, `missing`, `wrong size` or `wrong digest`. The digest is read only when the size is right."""
    pins = pins or load_pins()
    rows = []
    missing_bytes = 0
    for asset in pins["stage"]["assets"]:
        path = os.path.join(folder, asset["path"])
        if not os.path.isfile(path):
            rows.append({"id": asset["id"], "status": "missing", "detail": "%s is not in the folder" % asset["path"]})
            missing_bytes += asset["size"]
            continue
        size = os.path.getsize(path)
        if size != asset["size"]:
            rows.append({"id": asset["id"], "status": "wrong size", "detail": "%d bytes, pinned %d" % (size, asset["size"])})
            missing_bytes += asset["size"]
            continue
        digest = wavtools.sha256(path)
        if digest != asset["sha256"]:
            rows.append({"id": asset["id"], "status": "wrong digest", "detail": "sha256 is %s" % digest})
            missing_bytes += asset["size"]
            continue
        rows.append({"id": asset["id"], "status": "ok", "detail": "%d bytes, sha256 matches" % size})
    need = int(missing_bytes * pins["stage"]["free_space_factor"])
    return {"rows": rows, "free_bytes": free_bytes(folder), "need_bytes": need, "room": free_bytes(folder) >= need}


def plan(folder, pins=None, windows=False):
    """The steps to stage the pinned files into `folder`, as lines of text."""
    pins = pins or load_pins()
    model = pins["model"]
    target = os.path.join(folder, model["file"])
    fetch = "curl.exe" if windows else "curl"
    route = pins["engine"]["python_route"]
    wheels = os.path.join(folder, "wheels")
    site = os.path.join(folder, "site")
    lines = [
        "Free space needed: about %d MB (twice the model, so a failed copy can be thrown away)." % int(model["size"] * pins["stage"]["free_space_factor"] / 1e6),
        "1. Download once, on a computer that may use the network:",
        '   %s -L --fail -o "%s.part" "%s"' % (fetch, target, model["url"]),
        "2. Rename the finished file: %s" % ('move "%s.part" "%s"' % (target, target) if windows else 'mv "%s.part" "%s"' % (target, target)),
        "3. Check it on the computer that will use it (no network needed):",
        "   python3 tools/speech_compare/speech_compare.py stage verify --dir \"%s\"" % folder,
        "   Pinned: %s bytes, sha256 %s" % (model["size"], model["sha256"]),
        "Licence of the model: %s." % model["licence"],
        "For a computer that has no compiler, the engine's own wheels are the engine (%s):" % " and ".join(route["packages"]),
        "   On the computer that may use the network (put the Python version of the computer that will run them in place of 3.12):",
        "   %s -m pip download --only-binary=:all: --platform %s --python-version 3.12 -d \"%s\" %s"
        % ("python" if windows else "python3", "win_amd64" if windows else "macosx_11_0_arm64", wheels, " ".join(route["packages"])),
        "   Write down the SHA-256 of each wheel. On the offline computer, with nothing installed on it:",
        "   %s -m pip install --no-index --no-cache-dir --find-links \"%s\" --target \"%s\" transcribe-cpp" % ("python" if windows else "python3", wheels, site),
        "   then run with --adapter transcribe-py --adapter-args \"--site %s --model %s\"." % (site, target),
    ]
    return lines
