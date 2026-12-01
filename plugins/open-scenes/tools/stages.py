"""stages.py: a line that is drawn along its length, as parts that come one after another.

Their plotter scenes draw each line of a map by `stroke-dashoffset` (`ink-e` and the like): a dash that covers the whole line slides along it, so the line grows from its start to its end, holds, and is rubbed
out from its start to its end. A layer of ours has a place, a turn, a size and an opacity and no length to be drawn along, so each such line is cut at equal lengths into a few parts of its own, and each part
is a picture that comes in when the line's growth reaches it and goes when the rubbing out has passed it. `stage_dashes` writes that SVG (the parts as paths of their own, a stylesheet for each of them that is
read off their keyframes, nothing else changed) and the converter cuts it as it cuts any other.

Written for this plugin from the behaviour of their stylesheet (a dash pattern, an offset that moves along a loop) and not taken from anything of theirs.
"""
import bisect
import math
import re

import css_motion as css

PER_SEGMENT = 12  # the straight steps that a curved segment of a line is drawn with
MOMENTS = 600  # the moments of a loop at which the share of a part that shows is read
SHARES = 200  # the points of a part at which it is asked whether the dash covers it (so that the share that shows grows in a straight line, with no steps)
TOLERANCE = 0.006  # how far from the share a key of a part's opacity may lie (the whole of it is 1)


def curve(start, control, end):
    """The points of a quadratic curve after its start, in PER_SEGMENT steps."""
    out = []
    for step in range(1, PER_SEGMENT + 1):
        t = step / PER_SEGMENT
        a, b, c = (1 - t) ** 2, 2 * (1 - t) * t, t * t
        out.append((a * start[0] + b * control[0] + c * end[0], a * start[1] + b * control[1] + c * end[1]))
    return out


def points_of(d):
    """The points of a path of M, L, Q, T and Z, all absolute (what their plotter writes), as a line of straight steps."""
    tokens = re.findall(r"[A-Za-z]|-?\d*\.?\d+(?:e-?\d+)?", d)
    points, at, start, control, last, command, index = [], None, None, None, "", "", 0

    def number():
        nonlocal index
        value = float(tokens[index])
        index += 1
        return value

    while index < len(tokens):
        if tokens[index].isalpha():
            command = tokens[index]
            index += 1
            if command in ("Z", "z"):
                if at is not None and start is not None and at != start:
                    points.append(start)
                    at = start
                last = "Z"
                continue
        if command == "M":
            at = (number(), number())
            start = at
            points.append(at)
            command, last = "L", "M"
        elif command == "L":
            at = (number(), number())
            points.append(at)
            last = "L"
        elif command == "Q":
            ctl, end = (number(), number()), (number(), number())
            points.extend(curve(at, ctl, end))
            at, control, last = end, ctl, "Q"
        elif command == "T":
            ctl = (2 * at[0] - control[0], 2 * at[1] - control[1]) if last in ("Q", "T") else at
            end = (number(), number())
            points.extend(curve(at, ctl, end))
            at, control, last = end, ctl, "T"
        else:
            raise ValueError(f"stages.py: the path command {command!r} is one that is not read")
    return points


def lengths_of(points):
    """The way along the line to each of its points."""
    total, out = 0.0, [0.0]
    for before, after in zip(points, points[1:]):
        total += math.dist(before, after)
        out.append(total)
    return out


def cut(points, way, low, high):
    """The part of the line between the shares `low` and `high` of its length, as points."""
    whole = way[-1]
    if whole <= 0:
        return []

    def at(share):
        along = share * whole
        step = min(max(bisect.bisect_right(way, along) - 1, 0), len(points) - 2)
        span = way[step + 1] - way[step]
        u = 0.0 if span <= 0 else (along - way[step]) / span
        return (points[step][0] + (points[step + 1][0] - points[step][0]) * u, points[step][1] + (points[step + 1][1] - points[step][1]) * u)

    first, last = bisect.bisect_right(way, low * whole), bisect.bisect_left(way, high * whole)
    out = [at(low)] + points[first:last] + [at(high)]
    kept = [out[0]]
    for point in out[1:]:
        if math.dist(point, kept[-1]) > 1e-6:
            kept.append(point)
    return kept


def path_text(points):
    def shown(value):
        return f"{value:.2f}".rstrip("0").rstrip(".")

    return "M" + "L".join(f"{shown(x)} {shown(y)}" for x, y in points)


def covered(pattern, offset, share):
    """Whether the point at `share` of a line (in the units of its pathLength) lies under a dash of the pattern, which starts `offset` into itself."""
    if len(pattern) % 2:
        pattern = pattern * 2
    here = (share + offset) % sum(pattern)
    for index, size in enumerate(pattern):
        if here < size:
            return index % 2 == 0
        here -= size
    return True


def shown_of(pattern, offset, low, high):
    """The share of the stretch from `low` to `high` that the pattern shows at that offset."""
    return sum(covered(pattern, offset, low + (high - low) * (n + 0.5) / SHARES) for n in range(SHARES)) / SHARES


def value_at(stops, name, at, base):
    """What a keyframes block gives a property at `at` of its loop (0 to 1): straight between the stops that name it, and the base before the first and after the last."""
    known = [(offset, float(decl[name])) for offset, decl in stops if name in decl]
    if not known or known[0][0] > 0:
        known.insert(0, (0.0, base))
    if known[-1][0] < 1:
        known.append((1.0, base))
    for (a, x), (b, y) in zip(known, known[1:]):
        if a <= at <= b:
            return x if b <= a else x + (y - x) * (at - a) / (b - a)
    return known[-1][1]


def simplified(samples):
    """[(at, value)] with the moments dropped that a straight line between the neighbours that are kept passes within TOLERANCE of."""
    keep, work = {0, len(samples) - 1}, [(0, len(samples) - 1)]
    while work:
        first, last = work.pop()
        (t0, v0), (t1, v1) = samples[first], samples[last]
        worst, where = 0.0, None
        for index in range(first + 1, last):
            t, v = samples[index]
            line = v0 if t1 <= t0 else v0 + (v1 - v0) * (t - t0) / (t1 - t0)
            if abs(v - line) > worst:
                worst, where = abs(v - line), index
        if where is not None and worst > TOLERANCE:
            keep.add(where)
            work.extend([(first, where), (where, last)])
    return [samples[index] for index in sorted(keep)]


def keyframes_text(name, stops, pattern, low, high):
    """`@keyframes` for the part of a line between the shares `low` and `high`: its opacity is the share of it that the dash shows, times the opacity of the line."""
    moments = sorted({step / MOMENTS for step in range(MOMENTS + 1)} | {offset for offset, _ in stops})
    samples = [(at, shown_of(pattern, value_at(stops, "stroke-dashoffset", at, 0.0), low, high) * value_at(stops, "opacity", at, 1.0)) for at in moments]
    body = "".join(f"{round(at * 100, 3):g}%{{opacity:{round(value, 3):g}}}" for at, value in simplified(samples))
    return f"@keyframes {name}{{{body}}}"


def stage_dashes(svg, stages):
    """The SVG with each line that is drawn by `stroke-dashoffset` (`class="ink"` of a job whose keyframes are `ink-JOB`) replaced by `stages` parts of it, each with the opacity that the dash gives it."""
    found = re.search(r"<style>(.*?)</style>", svg, re.S)
    if not found or stages < 2:
        return svg
    style = found.group(1)
    frames = css.keyframes_of(style)
    rules = css.rules_of(style)
    pattern = [float(n) for n in re.findall(r"[\d.]+", next(decls["stroke-dasharray"] for selector, decls in rules if selector == ".ink" and "stroke-dasharray" in decls))]
    runs = {}
    for selector, decls in rules:
        job = re.fullmatch(r"\.(\w+) \.ink", selector)
        if job and "animation" in decls:
            words = decls["animation"].split()
            runs[job.group(1)] = (words[0], words[1])
    shapes = {}
    for shape in re.finditer(r'<path id="(\w+)" pathLength="1" d="([^"]*)"\s*/>', svg):
        shapes[shape.group(1)] = shape.group(2)
    used = []

    def clones(match):
        ident, rest = match.group(1), match.group(2)
        used.append(ident)
        return "".join(f'<use href="#{ident}_s{k}" class="ink-s{k}"{rest}/>' for k in range(stages))

    out = re.sub(r'<use href="#(\w+)" class="ink"([^>]*?)/>', clones, svg)
    windows = []
    for ident in dict.fromkeys(used):
        points = points_of(shapes[ident])
        way = lengths_of(points)
        for k in range(stages):
            piece = cut(points, way, k / stages, (k + 1) / stages)
            windows.append(f'<path id="{ident}_s{k}" style="stroke-linecap:butt" d="{path_text(piece)}"/>')
    out = out.replace("</defs>", "".join(windows) + "</defs>", 1)
    added = []
    for job, (name, duration) in runs.items():
        for k in range(stages):
            added.append(f".{job} .ink-s{k}{{animation:{name}-s{k} {duration} linear infinite}}")
            added.append(keyframes_text(f"{name}-s{k}", frames[name], pattern, k / stages, (k + 1) / stages))
    return out.replace("</style>", "\n" + "\n".join(added) + "\n</style>", 1)
