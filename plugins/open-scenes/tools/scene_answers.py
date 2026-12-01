#!/usr/bin/env python3
"""scene_answers.py: what each scene says of the work and of the hand, as data (the window answers by it: `LayerAnswer` and `PointerAnswer` in src/plugin_proto.rs).

A scene names ONE answer to the hand in the margins beside the reading column (`pointer`: ripples, lure, grains or sparkle), and a layer says how it goes with the session (`answer`):
  busy     how much quicker (positive) or slower (negative) the layer's own motion goes at the full pace of work, as a share of its speed: 2 is three times as fast. The window eases it in and out.
  waiting  how much more of the layer shows in the slow breath while the person is waited for (added to its opacity, up to the whole of it); below zero it is how much LESS, so a land or a hill that
           stands over a lit sky lets the sky through in the breath.
  lure     how far the layer leans towards a morsel that a press dropped, in shares of its own width: only for a scene whose pointer is `lure`, and only for a creature.
The rest of what the session does to a scene is the window's, the same for every scene: it opens a little while the person is waited for and dims and cools in trouble, never past what the words bear.

  python3 scene_answers.py patch PLUGIN.TOML...   write `pointer` under each scene's `parallax` and `answer` at the end of each layer (what stood there is replaced)
  python3 scene_answers.py check PLUGIN.TOML...   say whether the tables are as this file says (exit 1 if not)

The tables of the two plugins are patched with the same file, and `render_open_scenes.py` takes its lines from `pointer_line` and `answer_line`, so a scene drawn again keeps them.
"""
import re
import sys
from pathlib import Path

# What a part does, by the kind of its motion (`motion.tsv` of the scenes: pulse, sway, steps, drift, twinkle, crossing; a part at rest has none).
BY_KIND = {
    "drift": {"busy": 1.5},
    "crossing": {"busy": 1.0},
    "sway": {"busy": 1.0},
    "twinkle": {"busy": 1.2, "waiting": 0.30},
    "pulse": {"busy": 1.0, "waiting": 0.22},
    "steps": {"busy": 0.8},
}

# What moves in each scene of Open Scenes, by part (their `motion.tsv`).
OPEN_SCENES = {
    "halftone-dawn": {**{f"sun-ring-{n}": "pulse" for n in range(11)}, **{f"hills-{n}": "pulse" for n in range(10)}},
    "halftone-dusk": {**{f"sun-ring-{n}": "pulse" for n in range(11)}, **{f"hills-{n}": "pulse" for n in range(10)}},
    "plotter-tide": {"lines-a": "pulse", "lines-b": "pulse", "lines-c": "pulse"},
    "plotter-tide-night": {"lines-a": "pulse", "lines-b": "pulse", "lines-c": "pulse"},
    "paper-garden": {"left": "sway", "right-a": "sway", "right-b": "sway", "corner-a": "sway", "corner-b": "sway"},
    "paper-garden-kraft": {"left": "sway", "right-a": "sway", "right-b": "sway", "corner-a": "sway", "corner-b": "sway"},
    "dither-dunes": {"sun": "steps", "dune-1": "steps", "dune-2": "steps", "dune-3": "steps", "dune-4": "steps", "dust-a": "drift", "dust-b": "drift"},
    "dither-dunes-night": {"sun": "steps", "dune-1": "steps", "dune-2": "steps", "dune-3": "steps", "dune-4": "steps", "dust-a": "drift", "dust-b": "drift"},
    "braille-stars": {"small-a": "twinkle", "large-a": "twinkle", "large-b": "twinkle", "first": "steps", "second": "steps", "shooting-star": "crossing"},
    "vector-range": {"lights-a": "twinkle", "lights-b": "twinkle", "far": "drift", "near-a": "sway", "near-b": "sway"},
    "blueprint": {"lines": "pulse", "comet": "crossing"},
    "aurora": {"haze": "pulse", "ribbon-a": "sway", "ribbon-b": "sway", "ribbon-c": "sway"},
    "block-clouds": {"stars-a": "twinkle", "stars-b": "twinkle", "stars-c": "twinkle", "deck": "steps", "clouds": "steps"},
    "night-reef": {"light": "drift", "plankton": "drift", "glow": "pulse", "ray": "crossing", "turtle": "crossing"},
    "honu-lagoon": {"field": "drift", "shade": "pulse", "coral": "drift", "turtle": "crossing", "stars": "twinkle"},
    "koi-mosaic": {"swell": "drift", "ripples-a": "pulse", "ripples-b": "pulse", "koi-right": "crossing", "koi-left": "crossing", "stones": "sway"},
}

# What a part of a scene that `parts.py` cut does, by the name of the animation it plays (their keyframes, lower case): the kinds are the same as above, so a part answers the work as the older layers did.
# A creature's way, its headings and its poses go at one pace (they are the same clock, so they all say `crossing` and stay in step); a plant's sway and the things that hang on it say `sway`.
AUTO_KIND = {
    "turtleway": "crossing", "rayway": "crossing", "swim": "crossing", "honux": "crossing", "honuy": "crossing", "cometrun": "crossing", "shoot": "crossing",
    "legup": "crossing", "legdown": "crossing", "legleft": "crossing", "legright": "crossing", "pose2a": "crossing", "pose2b": "crossing", "pose3a": "crossing", "pose3b": "crossing", "pose3c": "crossing",
    "turn": "crossing", "flipa": "crossing", "flipb": "crossing", "glide": "crossing",
    "sway": "sway", "swaywide": "sway", "swayback": "sway", "flex": "sway", "stir": "sway", "nod": "sway", "open": "sway", "openback": "sway", "lift": "sway", "rockx": "sway", "rocky": "sway", "wave": "sway",
    "speck": "twinkle", "twinkle": "twinkle", "star": "twinkle", "small": "twinkle", "medium": "twinkle", "large": "twinkle",
    "rim": "pulse", "ember": "pulse", "halo": "pulse", "breathe": "pulse", "dim": "pulse", "ring": "pulse",
    "drift": "drift", "caustic": "drift", "swell": "drift",
}
# A line of the plotter that is drawn in parts (`stages.py`): each part goes quicker with the work and is no lighter for the waiting, for a part that is not there yet is not to be seen as a ghost.
AUTO_KIND.update({f"ink-{job}-s{part}": "sway" for job in "ewifgj" for part in range(8)})

# The creatures that lean to a morsel in a scene that `parts.py` cut, by the name of the animation that carries them (the layer that carries leans, and what follows it goes with it), in shares of the canvas.
AUTO_LURE = {
    ("koi-mosaic", "swim"): 0.06,
    ("honu-lagoon", "honux"): 0.06,
    ("night-reef", "rayway"): 0.05, ("night-reef", "turtleway"): 0.06,
    ("deep-water", "glide"): 0.05,
}


def auto_label(ent):
    """The name that a part's kind and lean are found by: the animation it plays."""
    return re.sub(r"[^a-z0-9]+", "-", ent.track.name.lower()).strip("-") if ent.track is not None else ""


def auto_kind(label, moves, steps):
    if label in AUTO_KIND:
        return AUTO_KIND[label]
    if steps:
        return "steps"
    return "drift" if moves else "pulse"


def auto_kind_of(ent):
    """The kind of a layer that plays an animation, or None where it plays none."""
    if getattr(ent, "lines", None) is not None:
        return ent.kind  # a layer of lines (`strokes.py`) goes at the pace of the work, as the parts of a line of the plotter did
    if ent.track is None or ent.keys is None:
        return None
    moves = any(key[1] or key[2] or key[4] or key[6] or (key[5] is not None and abs(key[5] - 1.0) > 1e-9) or (key[7] is not None and abs(key[7] - 1.0) > 1e-9) for key in ent.keys)
    return auto_kind(auto_label(ent), moves, ent.track.ease == "steps")


def answer_by_kind(scene, label, kind):
    answer = dict(BY_KIND.get(kind, {}))
    if POINTER.get(scene) == "lure" and (scene, label) in AUTO_LURE:
        answer["lure"] = AUTO_LURE[(scene, label)]
    return answer


def answer_text(answer):
    if not answer:
        return None
    return "answer = { " + ", ".join(f"{key} = {number(answer[key])}" for key in ("busy", "waiting", "lure") if key in answer) + " }"


def auto_answer_line(scene, ent):
    kind = auto_kind_of(ent)
    return answer_text(answer_by_kind(scene, auto_label(ent), kind)) if kind else None


# What each Project Grounds scene moves: the far and the near layer drift, the sky stands.
PROJECT_GROUNDS = {name: {"far": "drift", "near": "drift"} for name in ("dawn", "dusk", "night", "paper", "fjord", "dunes", "harbor", "forest", "inkwash", "cloudsea", "lanterns", "city")}

# The one answer to the hand a scene names: water that takes a ring (ripples), water or a sea that takes a morsel the creatures lean to (lure), sand that is poured (grains), or points of light (sparkle).
POINTER = {
    "koi-mosaic": "lure", "honu-lagoon": "lure", "night-reef": "lure",
    "dither-dunes": "grains", "dither-dunes-night": "grains",
    "braille-stars": "sparkle", "block-clouds": "sparkle", "aurora": "sparkle", "vector-range": "sparkle",
    "halftone-dawn": "sparkle", "halftone-dusk": "sparkle", "paper-garden": "sparkle", "paper-garden-kraft": "sparkle",
    "plotter-tide": "ripples", "plotter-tide-night": "ripples", "blueprint": "ripples",
    "dawn": "sparkle", "dusk": "sparkle", "night": "sparkle", "paper": "sparkle", "forest": "sparkle", "lanterns": "sparkle", "city": "sparkle", "cloudsea": "sparkle",
    "fjord": "ripples", "harbor": "ripples", "inkwash": "ripples",
    "dunes": "grains",
    # The four that were not here: water that takes a morsel for the turtle to lean to, and points of light for snow, the lamps of a board and embers.
    "deep-water": "lure", "snow-pines": "sparkle", "departure-board": "sparkle", "ember": "sparkle",
}

# The creatures that lean to a morsel, by scene and part, in shares of their own width.
LURE = {
    ("koi-mosaic", "koi-right"): 0.06, ("koi-mosaic", "koi-left"): 0.06,
    ("honu-lagoon", "turtle"): 0.06,
    ("night-reef", "ray"): 0.05, ("night-reef", "turtle"): 0.06,
}

# Project Grounds: the near edge goes quicker than the far one, as it drifts further.
PROJECT_BUSY = {"far": 1.5, "near": 2.0}
# And in the breath of waiting the hills let the sky through, the far ones more than the near (a ground has no creature and no light of its own to lift, and its sky is what the person sees come up).
PROJECT_WAITING = {"far": -0.30, "near": -0.25}


def kinds_of(scene):
    return OPEN_SCENES.get(scene) or PROJECT_GROUNDS.get(scene) or {}


def answer_of(scene, part):
    """The answer of one layer as a dict of the fields that are not zero (none when it has none)."""
    kind = kinds_of(scene).get(part)
    answer = dict(BY_KIND.get(kind, {}))
    if scene in PROJECT_GROUNDS and part in PROJECT_BUSY:
        answer["busy"] = PROJECT_BUSY[part]
        answer["waiting"] = PROJECT_WAITING[part]
    if POINTER.get(scene) == "lure" and (scene, part) in LURE:
        answer["lure"] = LURE[(scene, part)]
    return answer


def number(value):
    text = f"{value:.3f}".rstrip("0").rstrip(".")
    return text if "." in text else text + ".0"


def answer_line(scene, part):
    """`answer = { busy = 2.0, waiting = 0.3 }` for the layer, or None where it has none."""
    answer = answer_of(scene, part)
    if not answer:
        return None
    fields = ", ".join(f"{key} = {number(answer[key])}" for key in ("busy", "waiting", "lure") if key in answer)
    return "answer = { " + fields + " }"


def pointer_line(scene):
    kind = POINTER.get(scene)
    return f'pointer = "{kind}"' if kind else None


def patched(text):
    """The text of a plugin.toml with the lines of every scene and layer as the tables here say: nothing else of it changes, to the byte."""
    out, scene = [], None
    for block in re.split(r"(?m)^(?=\[\[backgrounds(?:\.layers)?\]\]$)", text):
        # The block's own lines are the ones up to the first blank line; what follows (a comment, the next paragraph) is kept as it is.
        head, gap, rest = block.partition("\n\n")
        core = head.rstrip("\n")
        newlines = head[len(core):]
        lines = core.split("\n")
        if lines[0].strip() == "[[backgrounds]]":
            lines = [line for line in lines if not line.startswith("pointer = ")]
            found = re.search(r'(?m)^id = "([^"]+)"$', core)
            scene = found.group(1) if found else None
            line = pointer_line(scene)
            if line:
                at = next((i for i, text in enumerate(lines) if text.startswith("parallax = ")), len(lines) - 1)
                lines.insert(at + 1, line)
        elif lines[0].strip() == "[[backgrounds.layers]]":
            lines = [line for line in lines if not line.startswith("answer = ")]
            comment = re.search(r"(?m)^# part: (\S+)(?: kind: (\w+))?$", core)
            if comment:
                # A layer of a scene that `parts.py` cut says its own name and kind in a comment, as it may have no picture to be named by.
                label = re.sub(r"^\d+-", "", comment.group(1))
                line = answer_text(answer_by_kind(scene, label, comment.group(2))) if comment.group(2) else None
            else:
                found = re.search(r'(?m)^picture = "img/([^"]+)\.(?:webp|png)"$', core)
                stem = found.group(1) if found else ""
                part = stem[len(scene) + 1:] if scene and stem.startswith(scene + "-") else stem
                line = answer_line(scene, part)
            if line:
                lines.append(line)
        out.append("\n".join(lines) + newlines + gap + rest)
    return "".join(out)


def main(argv):
    if len(argv) < 3 or argv[1] not in ("patch", "check"):
        print(__doc__)
        return 2
    bad = 0
    for name in argv[2:]:
        path = Path(name)
        text = path.read_text()
        want = patched(text)
        if argv[1] == "patch":
            if want != text:
                path.write_text(want)
                print(f"{path}: written")
            else:
                print(f"{path}: as it was")
        elif want != text:
            print(f"{path}: not as the tables say")
            bad = 1
        else:
            print(f"{path}: as the tables say")
    return bad


if __name__ == "__main__":
    sys.exit(main(sys.argv))
