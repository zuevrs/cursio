"""css_motion.py: what the stylesheets of their scenes do to the elements of a scene, read for the tables of motion (`render_open_scenes.py`, `parts.py`).

Their scenes are SVG whose motion is CSS: `@keyframes` blocks, and rules and inline styles that use them (`animation: name 11s ease-in-out -3s infinite alternate`). This is a small reader of exactly
the CSS that their scenes write (class, tag and id selectors with the descendant and the child combinator; no `calc()`, no `var()` once the SVG is settled), written for this plugin and not taken from
anything of theirs. It gives, for one element, the animations it has and, for each, the numbers of a table of ours: for each stop a shift of the element's pivot (units of the view box), a turn, a
growth and a shear (degrees), and an opacity; the period, the easing, whether it goes there and back, and how far into its loop the scene's first moment is.
"""
import math
import re
from dataclasses import dataclass, field
from typing import Optional

# What an animation may move, in the words of a keyframe: the shift, turn, growth and shear of an element, and its opacity (the stroke's and the fill's count as it where that is what they animate).
OPACITIES = ("opacity", "stroke-opacity", "fill-opacity")


# ---- the stylesheet --------------------------------------------------------------------------------------------------------------------------------

def block_end(text, open_at):
    """The index just after the brace that closes the one at `open_at`."""
    depth, at = 0, open_at
    while at < len(text):
        if text[at] == "{":
            depth += 1
        elif text[at] == "}":
            depth -= 1
            if depth == 0:
                return at + 1
        at += 1
    return len(text)


def top_blocks(css):
    """[(prelude, body)] at the top level of a stylesheet."""
    out, at = [], 0
    while True:
        brace = css.find("{", at)
        if brace < 0:
            return out
        end = block_end(css, brace)
        out.append((css[at:brace].strip(), css[brace + 1:end - 1]))
        at = end


def declarations(body):
    """{property: value} of a block of declarations (the semicolons inside brackets do not split)."""
    out = {}
    for part in re.split(r";(?![^()]*\))", body or ""):
        if ":" in part:
            key, value = part.split(":", 1)
            out[key.strip()] = value.strip()
    return out


def keyframes_of(css):
    """{name: [(offset, {property: value})]} of every `@keyframes`, also those inside a media query, the stops from 0 to 1 in order."""
    frames = {}
    for prelude, body in top_blocks(css):
        if prelude.startswith("@media"):
            frames.update(keyframes_of(body))
        elif prelude.startswith("@keyframes"):
            name = prelude.split()[1]
            stops = []
            for selector, decl in top_blocks(body):
                for word in selector.split(","):
                    word = word.strip()
                    at = 0.0 if word == "from" else 1.0 if word == "to" else float(word.rstrip("%")) / 100.0
                    stops.append((at, declarations(decl)))
            frames[name] = sorted(stops, key=lambda stop: stop[0])
    return frames


def rules_of(css):
    """[(selector, declarations)] of the plain rules, in the order they are written (the at-rules are left out, so what a media query of reduced motion says is not here)."""
    out = []
    for prelude, body in top_blocks(css):
        if prelude.startswith("@"):
            continue
        for selector in prelude.split(","):
            out.append((selector.strip(), declarations(body)))
    return out


def local(tag):
    return tag.rsplit("}", 1)[-1]


PLACES = re.compile(r":(first-child|last-child|nth-child\(\s*\d+\s*\))")


def matches(selector, stack):
    """Whether the element at the end of `stack` (a list of `(tag, classes, id, (place, of how many))`, the root first) is picked by a tiny selector: `.a`, `.a.b`, `tag`, `tag.a`, `#id`, `.a .b` and
    `.a > .b`, each of which may end in `:first-child`, `:last-child` or `:nth-child(N)`, and nothing else."""
    if any(c in PLACES.sub("", selector) for c in ("[", ":", "*", "+", "~")):
        return False
    parts = [piece for piece in re.split(r"\s*(>|\s)\s*", selector) if piece and piece not in (">", " ")]
    if not parts:
        return False

    def one(piece, node):
        tag, classes, ident = node[:3]
        place = PLACES.search(piece)
        if place:
            piece = piece[:place.start()]
            at, of = node[3] if len(node) > 3 else (0, 0)
            word = place.group(1)
            if not (word == "first-child" and at == 1 or word == "last-child" and at == of or word.startswith("nth-child") and at == int(re.search(r"\d+", word).group())):
                return False
        found = re.fullmatch(r"([a-zA-Z][\w-]*)?((?:\.[\w-]+)*)(#[\w-]+)?", piece)
        if not found:
            return False
        if found.group(1) and found.group(1) != tag:
            return False
        if found.group(2) and not set(found.group(2).strip(".").split(".")) <= classes:
            return False
        return not (found.group(3) and found.group(3)[1:] != ident)

    if not one(parts[-1], stack[-1]):
        return False
    at = len(stack) - 2
    for piece in reversed(parts[:-1]):
        while at >= 0 and not one(piece, stack[at]):
            at -= 1
        if at < 0:
            return False
        at -= 1
    return True


def cascade(rules, stack, inline):
    """What the rules and the element's own style say of it: the rules in order, then the style (specificity is not worked out: their rules do not need it)."""
    decls = {}
    for selector, rule in rules:
        if matches(selector, stack):
            decls.update(rule)
    decls.update(declarations(inline))
    return decls


# ---- animations ------------------------------------------------------------------------------------------------------------------------------------

# How much of a loop a jump that is made of two keys takes (the table's keys are written to a ten-thousandth).
JUMP = 0.0002

TIMING = {"ease", "linear", "ease-in", "ease-out", "ease-in-out", "step-start", "step-end"}
DIRECTION = {"normal", "reverse", "alternate", "alternate-reverse"}
FILL = {"none", "forwards", "backwards", "both"}


def seconds(text):
    """A time of a declaration as seconds; 0 for what is not a plain time."""
    found = re.match(r"\s*(-?[\d.]+)(m?s)", text)
    if not found:
        return 0.0
    return float(found.group(1)) / (1000.0 if found.group(2) == "ms" else 1.0)


def animations_of(decls):
    """The animations that a block of declarations asks for, as [{name, duration, delay, timing, direction, count}], the shorthand first and then each longhand over its first."""
    out = []
    if "animation" in decls:
        for one in re.split(r",(?![^()]*\))", decls["animation"]):
            anim = {"name": None, "duration": 0.0, "delay": 0.0, "timing": "ease", "direction": "normal", "count": "1"}
            times = []
            for token in re.findall(r"[^\s(]+(?:\([^)]*\))?", one):
                if re.fullmatch(r"-?[\d.]+m?s", token):
                    times.append(seconds(token))
                elif token in TIMING or token.startswith("steps(") or token.startswith("cubic-bezier("):
                    anim["timing"] = token
                elif token in DIRECTION:
                    anim["direction"] = token
                elif token == "infinite" or re.fullmatch(r"[\d.]+", token):
                    anim["count"] = token
                elif token in FILL or token in ("running", "paused"):
                    pass
                else:
                    anim["name"] = token
            anim["duration"] = times[0] if times else 0.0
            anim["delay"] = times[1] if len(times) > 1 else 0.0
            out.append(anim)
    for key, name in (("animation-name", "name"), ("animation-duration", "duration"), ("animation-delay", "delay"), ("animation-timing-function", "timing"),
                      ("animation-direction", "direction"), ("animation-iteration-count", "count")):
        if key not in decls:
            continue
        if not out:
            if key != "animation-name":
                continue
            out.append({"name": None, "duration": 0.0, "delay": 0.0, "timing": "ease", "direction": "normal", "count": "1"})
        value = decls[key].split(",")[0].strip()
        out[0][name] = seconds(value) if name in ("duration", "delay") else value
    return [anim for anim in out if anim["name"] and anim["name"] != "none"]


# ---- the numbers of a table -----------------------------------------------------------------------------------------------------------------------

@dataclass
class Track:
    """One animation as the numbers of a table of ours: `keys` are `(at, dx, dy, opacity or None, rotate, scale or None, skew, moves, down or None)`, the shifts in units of the view box (the pivot's shift), the
    angles in degrees, `moves` whether the stop says a transform at all (a stop that does not leaves the element as it is drawn) and `down` how much more the element is grown down than across (`scaleY`)."""
    period: float
    keys: list
    ease: str = "linear"
    steps: int = 0
    alternate: bool = False
    phase: float = 0.0
    opacity_prop: Optional[str] = None
    dropped: list = field(default_factory=list)
    name: str = ""
    family: frozenset = frozenset()  # which of "transform", "individual" (the properties `translate`, `rotate` and `scale`) and "opacity" it plays: animations of different families go together on one element


def function_list(text):
    """[(name, [numbers])] of a `transform`, in the order written; None where it has a function or a unit that this reader does not take (a percentage, a matrix)."""
    out = []
    for name, args in re.findall(r"([a-zA-Z]+)\(([^)]*)\)", text or ""):
        numbers = []
        for word in args.replace(",", " ").split():
            found = re.fullmatch(r"(-?[\d.]+(?:e-?\d+)?)(px|deg|turn|rad)?", word)
            if not found:
                return None
            value = float(found.group(1))
            unit = found.group(2)
            numbers.append(value * 360.0 if unit == "turn" else math.degrees(value) if unit == "rad" else value)
        if name not in ("translate", "translateX", "translateY", "rotate", "scale", "scaleX", "scaleY", "skewX"):
            return None
        out.append((name, numbers))
    return out


def multiply(m, n):
    """The matrices (a, b, c, d, e, f) of CSS (x' = a x + c y + e, y' = b x + d y + f) multiplied: the points go through `n` first."""
    return (m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3], m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5])


def pose_of(functions):
    """What a list of functions comes to: `(dx, dy, rotate, scale, skew, down, dropped)`. The shift is that of the pivot (the matrix product's translation), the angles are the sums of what was written (so
    that a turn of 360 degrees stays one), and a growth that is not the same along both axes is the growth along the width (`scale`) and the growth down on top of it (`down`, None where it is the same)."""
    matrix = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
    rotate = skew = 0.0
    scale = down = None
    dropped = []
    for name, numbers in functions:
        if name == "translate":
            step = (1.0, 0.0, 0.0, 1.0, numbers[0], numbers[1] if len(numbers) > 1 else 0.0)
        elif name == "translateX":
            step = (1.0, 0.0, 0.0, 1.0, numbers[0], 0.0)
        elif name == "translateY":
            step = (1.0, 0.0, 0.0, 1.0, 0.0, numbers[0])
        elif name == "rotate":
            c, s = math.cos(math.radians(numbers[0])), math.sin(math.radians(numbers[0]))
            step = (c, s, -s, c, 0.0, 0.0)
            rotate += numbers[0]
        elif name == "skewX":
            step = (1.0, 0.0, math.tan(math.radians(numbers[0])), 1.0, 0.0, 0.0)
            skew += numbers[0]
        else:
            x, y = (numbers[0], numbers[1] if len(numbers) > 1 else numbers[0]) if name == "scale" else (numbers[0], 1.0) if name == "scaleX" else (1.0, numbers[0])
            if x == 0.0:
                dropped.append(name)
                continue
            step = (x, 0.0, 0.0, y, 0.0, 0.0)
            even = abs(y - x) <= 1e-6
            if even or abs(x - 1.0) > 1e-9:
                scale = (scale if scale is not None else 1.0) * x
            if not even:
                down = (down if down is not None else 1.0) * (y / x)
        matrix = multiply(matrix, step)
    return matrix[4], matrix[5], rotate, scale, skew, down, dropped


def ease_of(timing):
    """How a timing function of theirs is worked out here: `(ease, steps)`, a table having `linear`, `smooth` and `steps`."""
    timing = timing.strip()
    if timing == "linear":
        return "linear", 0
    found = re.fullmatch(r"steps\(\s*(\d+)(?:\s*,\s*([\w-]+))?\s*\)", timing)
    if found:
        return "steps", max(int(found.group(1)), 1)
    if timing in ("step-start", "step-end"):
        return "steps", 1
    return "smooth", 0


def smooth(local_time):
    return local_time * local_time * (3.0 - 2.0 * local_time)


def inverse_smooth(share):
    """The `t` with smooth(t) = share, by bisection."""
    low, high = 0.0, 1.0
    for _ in range(40):
        middle = (low + high) / 2
        if smooth(middle) < share:
            low = middle
        else:
            high = middle
    return (low + high) / 2


def substituted(text, custom):
    """`var(--name)` and `var(--name, fallback)` in a value, from the custom properties of the element that the animation is on; a name that is not there and has no fallback is left, and the value is then not read."""
    def one(found):
        name, fallback = found.group(1), found.group(2)
        if name in custom:
            return custom[name]
        return fallback.strip() if fallback is not None else found.group(0)
    text = re.sub(r"var\(\s*(--[\w-]+)\s*(?:,([^)]*))?\)", one, text)
    return calculated(text)


def calculated(text):
    """`calc(...)` of numbers (with one unit, or none) in a value, worked out: `calc(-80px * -1)` is `80px`. What it cannot read is left as it was."""
    def work(found):
        tokens = re.findall(r"(-?\d*\.?\d+(?:e-?\d+)?)([a-z%]*)|([-+*/()])", found.group(1))
        at = [0]

        def peek():
            return tokens[at[0]] if at[0] < len(tokens) else None

        def number():
            token = peek()
            if token is None:
                raise ValueError
            at[0] += 1
            if token[2] == "(":
                value = total()
                if peek() is None or peek()[2] != ")":
                    raise ValueError
                at[0] += 1
                return value
            if token[2]:
                raise ValueError
            return float(token[0]), token[1]

        def product():
            value, unit = number()
            while peek() is not None and peek()[2] in ("*", "/"):
                op = peek()[2]
                at[0] += 1
                other, other_unit = number()
                if op == "*":
                    value, unit = value * other, unit or other_unit
                else:
                    value = value / other
            return value, unit

        def total():
            value, unit = product()
            while peek() is not None and peek()[2] in ("+", "-"):
                op = peek()[2]
                at[0] += 1
                other, other_unit = product()
                if other_unit != unit and other_unit and unit:
                    raise ValueError
                value = value + other if op == "+" else value - other
                unit = unit or other_unit
            return value, unit

        try:
            value, unit = total()
            if at[0] != len(tokens):
                raise ValueError
        except (ValueError, ZeroDivisionError):
            return found.group(0)
        return f"{value:.6g}{unit}"

    for _ in range(4):
        done = re.sub(r"calc\(([^()]*(?:\([^()]*\)[^()]*)*)\)", work, text)
        if done == text:
            break
        text = done
    return text


def stops_of(frames, name, custom=None):
    """The stops of a keyframes block as `(stops, prop)`, a stop being `(at, functions, opacity or None)`; None where it animates nothing that a table has (a dash, a stroke width) or something that this reader
    cannot take."""
    stops = []
    prop = None
    family = set()
    for at, props in frames[name]:
        functions = []
        text = []
        for single, arity in (("translate", 2), ("rotate", 1), ("scale", 2)):
            value = props.get(single, "none").strip()
            if value != "none":
                words = substituted(value, custom or {}).split()
                if len(words) > arity or (single == "rotate" and not words[0].endswith(("deg", "rad", "turn"))):
                    return None
                text.append(f"{single}(" + ", ".join(words) + ")")
                family.add("individual")
        if "transform" in props and props["transform"] != "none":
            text.append(props["transform"])
            family.add("transform")
        if text:
            functions = function_list(substituted(" ".join(text), custom or {}))
            if functions is None:
                return None
        opacity = None
        for key in OPACITIES:
            if key in props:
                try:
                    opacity = float(substituted(props[key], custom or {}))
                except ValueError:
                    return None
                prop = prop or key
                family.add("opacity")
        timing = props.get("animation-timing-function", "").strip()
        hold = None
        if timing == "step-end" or re.fullmatch(r"steps\(\s*1\s*(,\s*(end|jump-end)\s*)?\)", timing):
            hold = "end"
        elif timing == "step-start" or re.fullmatch(r"steps\(\s*1\s*,\s*(start|jump-start)\s*\)", timing):
            hold = "start"
        stops.append((at, functions, opacity, hold))
    if not any(functions for _, functions, _, _ in stops) and not any(opacity is not None for _, _, opacity, _ in stops):
        return None
    return stops, prop, frozenset(family)


def lerp(a, b, u):
    return a + (b - a) * u


def eased_share(ease, steps, u):
    """How far along the way between two stops that name a property the easing has gone at the share `u` of that way (CSS puts the easing on the interval between the stops that name the property)."""
    if ease == "smooth":
        return smooth(u)
    if ease == "steps":
        return 1.0 if u >= 1.0 else math.floor(u * steps) / steps
    return u


def nothing_of(functions):
    """The same functions that change nothing: a shift of none, a turn of none, a growth of one."""
    return [(name, [1.0 if name.startswith("scale") else 0.0 for _ in numbers]) for name, numbers in functions]


def filled(stops, ease, steps):
    """The stops with what a stop leaves out worked out as CSS does: a property that a stop does not name goes by the easing between the stops that do name it, and where no stop before (or after) names it
    the element as it is drawn stands at that end (a transform of nothing at 0%, nothing at 100%). A bubble that is `translateY(0)` at 0% and `translateY(-1150px)` at 100% and has an opacity at 12% and at 85%
    is a quarter of the way up at 12%, not still at the bottom until 85%. Opacity is filled only between two stops that name it (the end that none names is the layer's own opacity at rest, which a table
    says by leaving it out); a transform is filled only where the stops that name it name the same functions, else each stop's own pose is all that there is."""
    out = list(stops)
    named = [i for i, (_, functions, _, _) in enumerate(stops) if functions]
    if named and len(named) < len(stops) and len({tuple(name for name, _ in stops[i][1]) for i in named}) == 1:
        for i, (at, functions, opacity, hold) in enumerate(stops):
            if functions:
                continue
            before = max((j for j in named if j < i), default=None)
            after = min((j for j in named if j > i), default=None)
            a_at, a_functions = (stops[before][0], stops[before][1]) if before is not None else (0.0, nothing_of(stops[after][1]))
            b_at, b_functions = (stops[after][0], stops[after][1]) if after is not None else (1.0, nothing_of(stops[before][1]))
            share = eased_share(ease, steps, (at - a_at) / (b_at - a_at) if b_at > a_at else 1.0)
            made = [(name, [lerp(x, y, share) for x, y in zip(xs, ys)]) for (name, xs), (_, ys) in zip(a_functions, b_functions)]
            out[i] = (at, made, opacity, hold)
    shown = [i for i, (_, _, opacity, _) in enumerate(out) if opacity is not None]
    if shown and len(shown) < len(out):
        for i, (at, functions, opacity, hold) in enumerate(out):
            before = max((j for j in shown if j < i), default=None)
            after = min((j for j in shown if j > i), default=None)
            if opacity is not None or before is None or after is None:
                continue
            a_at, b_at = out[before][0], out[after][0]
            share = eased_share(ease, steps, (at - a_at) / (b_at - a_at) if b_at > a_at else 1.0)
            out[i] = (at, functions, lerp(out[before][2], out[after][2], share), hold)
    return out


def track_of(frames, anim, custom=None):
    """The animation `anim` (of `animations_of`) as a Track, or None where it moves nothing that a table moves. A shift and a turn that go together (`rotate(a) translateX(r)`) are sampled along the way,
    because a table goes straight from one key to the next and that way is a curve; a smooth easing is then laid into the keys (it is the keys' own), and the table is linear."""
    if anim["name"] not in frames:
        return None
    found = stops_of(frames, anim["name"], custom)
    if found is None or anim["duration"] <= 0:
        return None
    stops, prop, family = found
    ease, steps = ease_of(anim["timing"])
    stops = filled(stops, ease, steps)
    # A block that leaves out its `from` or its `to` (`@keyframes orbit{to{transform:rotate(-360deg)}}`): the stop that is missing is the element as it is drawn, a pose of nothing, as CSS has it, and not the
    # pose of the stop that is there (which would be a turn that goes nowhere).
    if stops and stops[0][0] > 0.0:
        stops.insert(0, (0.0, nothing_of(stops[0][1]), None, None))
    if stops and stops[-1][0] < 1.0:
        stops.append((1.0, nothing_of(stops[-1][1]), None, None))
    # A stop that says `step-end` (or `step-start`) for the way to the next one holds its pose until just before the next and then jumps (or jumps at once): the table has no such step, so it gets a key a hair away.
    held = []
    for i, (at, functions, opacity, hold) in enumerate(stops):
        held.append((at, functions, opacity))
        if hold and i + 1 < len(stops):
            nat, nfunctions, nopacity, _ = stops[i + 1]
            gap = JUMP if nat - at > 2 * JUMP else (nat - at) / 2
            held.append((nat - gap, functions, opacity) if hold == "end" else (at + gap, nfunctions, nopacity))
    stops = held
    alternate = anim["direction"] in ("alternate", "alternate-reverse")
    if anim["direction"] in ("reverse", "alternate-reverse"):
        stops = [(1.0 - at, functions, opacity) for at, functions, opacity in reversed(stops)]
    # The functions of every stop, aligned: the same names in the same order, else the stop's own pose is all that there is.
    names = [[name for name, _ in functions] for _, functions, _ in stops if functions]
    aligned = bool(names) and all(sequence == names[0] for sequence in names) and all(functions for _, functions, _ in stops)
    sequence = names[0] if aligned else []
    curved = aligned and any(name in ("rotate", "scale", "scaleX", "scaleY", "skewX") and any(later.startswith("translate") for later in sequence[at + 1:]) for at, name in enumerate(sequence))
    dropped = []

    def key_of(at, functions, opacity):
        dx, dy, rotate, scale, skew, down, lost = pose_of(functions)
        dropped.extend(lost)
        return (at, dx, dy, opacity, rotate, scale, skew, bool(functions), down)

    keys = []
    if curved and ease != "steps":
        # Sampled: each segment in pieces, the easing laid into where the pieces are, the poses worked out by function from the progress.
        for (a, fa, oa), (b, fb, ob) in zip(stops, stops[1:]):
            turn = max([abs(y - x) for (_, xs), (_, ys) in zip(fa, fb) for x, y in zip(xs, ys)] + [0.0])
            pieces = max(4, min(24, math.ceil(turn / 12.0)))
            for i in range(pieces + 1):
                share = i / pieces
                local_time = inverse_smooth(share) if ease == "smooth" else share
                at = lerp(a, b, local_time)
                functions = [(name, [lerp(x, y, share) for x, y in zip(xs, ys)]) for (name, xs), (_, ys) in zip(fa, fb)]
                opacity = None if oa is None or ob is None else lerp(oa, ob, share)
                if i == 0 and keys:
                    continue
                keys.append(key_of(at, functions, opacity))
        ease = "linear"
    else:
        keys = [key_of(at, functions, opacity) for at, functions, opacity in stops]
    # The first and the last stop are the ends of the loop, where a stop is missing (`from` and `to` may be left out in a block).
    if keys[0][0] > 0.0:
        keys.insert(0, (0.0,) + keys[0][1:])
    if keys[-1][0] < 1.0:
        keys.append((1.0,) + keys[-1][1:])
    period = anim["duration"] * (2.0 if alternate else 1.0)
    delay = anim["delay"]
    phase = round(((-delay) % period) / period, 5) if delay < 0 else 0.0
    return Track(period, keys, ease, steps, alternate, phase, prop, sorted(set(dropped)), anim["name"], family)


def thinned(keys, most):
    """The keys with the ones that matter least taken out until `most` are left: the key whose shift, turn, growth, shear and opacity are nearest what lies between its neighbours goes first. The first and the last stay."""
    keys = list(keys)

    def at_between(a, b, c):
        u = (b[0] - a[0]) / (c[0] - a[0]) if c[0] > a[0] else 0.0
        miss = 0.0
        for i, weight in ((1, 1.0), (2, 1.0), (4, 3.0), (6, 3.0)):
            miss += abs(b[i] - lerp(a[i], c[i], u)) * weight
        miss += abs((1.0 if b[5] is None else b[5]) - lerp(1.0 if a[5] is None else a[5], 1.0 if c[5] is None else c[5], u)) * 200.0
        # (the keys of a layer, as `parts.poses` leaves them, end with the growth down)
        if len(b) > 7:
            miss += abs((1.0 if b[7] is None else b[7]) - lerp(1.0 if a[7] is None else a[7], 1.0 if c[7] is None else c[7], u)) * 200.0
        if a[3] is not None and b[3] is not None and c[3] is not None:
            miss += abs(b[3] - lerp(a[3], c[3], u)) * 200.0
        return miss

    while len(keys) > most:
        worst = min(range(1, len(keys) - 1), key=lambda i: at_between(keys[i - 1], keys[i], keys[i + 1]))
        del keys[worst]
    return keys
