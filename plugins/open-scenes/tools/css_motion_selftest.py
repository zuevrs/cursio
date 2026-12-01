#!/usr/bin/env python3
"""The red test of `css_motion.filled`: a stop that leaves out a property is worked out between the stops that name it, as CSS does, and a table made of it keeps a bubble rising the whole of its loop.

    python3 css_motion_selftest.py        (no arguments; prints `ok` and exits 0, or says which case is wrong and exits 1)
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import css_motion as css


def close(a, b):
    return abs(a - b) < 1e-6


def stops(text, name="x"):
    found = css.stops_of(css.keyframes_of(text), name, {})
    return found[0]


def shift(stop):
    functions = stop[1]
    return functions[0][1][-1] if functions else None


def main():
    bad = []

    # A bubble: `from` and `to` name the transform, 12% and 85% name only the opacity. It is 12 % of the way up at 12 % and 85 % at 85 %, not still at its start until 85 %.
    rise = stops("@keyframes x{from{transform:translateY(0);opacity:0}12%{opacity:1}85%{opacity:1}to{transform:translateY(-1150px);opacity:0}}")
    made = css.filled(rise, "linear", 0)
    for stop, want in zip(made, (0.0, -138.0, -977.5, -1150.0)):
        if shift(stop) is None or not close(shift(stop), want):
            bad.append(f"rise: at {stop[0]} the shift is {shift(stop)}, wanted {want}")

    # A meteor: the transform at 0% and 95% (no move), none at 95.5% and 99.2%, and the whole run at 100%.
    shoot = stops("@keyframes x{0%,95%{stroke-opacity:0;transform:translate(0,0)}95.5%{stroke-opacity:1}99.2%{stroke-opacity:.9}100%{stroke-opacity:0;transform:translate(260px,162px)}}")
    made = css.filled(shoot, "linear", 0)
    for stop, want in zip(made, (0.0, 0.0, 26.0, 218.4, 260.0)):
        x = stop[1][0][1][0] if stop[1] else None
        if x is None or not close(x, want):
            bad.append(f"shoot: at {stop[0]} the shift is {x}, wanted {want}")

    # An end that no stop names is the element as it is drawn: a transform of nothing at 0%, and opacity between the two stops that name it (the end that none names stays the layer's own).
    ends = stops("@keyframes x{0%{opacity:.2}50%{transform:translateX(10px)}100%{opacity:.8;transform:translateX(30px)}}")
    made = css.filled(ends, "linear", 0)
    if not close(shift(made[0]), 0.0) or not close(shift(made[1]), 10.0) or not close(shift(made[2]), 30.0):
        bad.append(f"ends: the shifts are {[shift(s) for s in made]}, wanted 0, 10, 30")
    if made[1][2] is None or not close(made[1][2], 0.5):
        bad.append(f"ends: the opacity at 50% is {made[1][2]}, wanted 0.5")
    first = stops("@keyframes x{0%{transform:translateX(5px)}50%{opacity:1}100%{opacity:.4;transform:translateX(5px)}}")
    if css.filled(first, "linear", 0)[0][2] is not None:
        bad.append("ends: an opacity that no stop before names was made up")

    # Where every stop names the transform, or the stops name different functions, nothing is made up; a smooth easing lies on the interval between the stops that name the property.
    whole = stops("@keyframes x{0%{transform:translateX(0)}50%{transform:translateX(10px)}100%{transform:translateX(20px)}}")
    if css.filled(whole, "linear", 0) != whole:
        bad.append("whole: a block that names the transform at every stop was changed")
    mixed = stops("@keyframes x{0%{transform:translateX(0)}50%{opacity:1}100%{transform:rotate(90deg)}}")
    if css.filled(mixed, "linear", 0)[1][1]:
        bad.append("mixed: a transform was made up between stops that name different functions")
    smooth = css.filled(stops("@keyframes x{from{transform:translateX(0)}25%{opacity:1}to{transform:translateX(100px)}}"), "smooth", 0)
    if not close(shift(smooth[1]), 100.0 * css.smooth(0.25)):
        bad.append(f"smooth: at 25% the shift is {shift(smooth[1])}, wanted {100.0 * css.smooth(0.25)}")

    # A block that names only its `to` (the planet of the blueprint, `to{transform:rotate(-360deg)}`): the `from` that is left out is the element as it is drawn, so the planet turns the whole way round and does not
    # stand at the pose of its one stop.
    anim = {"name": "orbit", "duration": 120.0, "delay": 0.0, "timing": "linear", "direction": "normal", "count": "infinite"}
    track = css.track_of(css.keyframes_of("@keyframes orbit{to{transform:rotate(-360deg)}}"), anim, {})
    if track is None or not (close(track.keys[0][4], 0.0) and close(track.keys[-1][4], -360.0) and close(track.keys[0][0], 0.0) and close(track.keys[-1][0], 1.0)):
        bad.append(f"open block: the keys are {track and [(k[0], k[4]) for k in track.keys]}, wanted a turn from 0 to -360")
    track = css.track_of(css.keyframes_of("@keyframes x{from{transform:translateX(10px)}}"), {**anim, "name": "x"}, {})
    if track is None or not (close(track.keys[0][1], 10.0) and close(track.keys[-1][1], 0.0)):
        bad.append(f"open block: a block that names only its `from` ends as the element is drawn: {track and [(k[0], k[1]) for k in track.keys]}")

    # A growth that is not the same both ways is the growth along the width and the growth down on top of it: the ribbon of the aurora (`translateX skewX scaleY`) stretches, `scaleX(2)` is twice as wide and
    # half as tall as it, and a growth that is the same both ways has none down.
    dx, dy, rotate, scale, skew, down, lost = css.pose_of([("translateX", [10.0]), ("skewX", [7.0]), ("scaleY", [1.08])])
    if not (close(dx, 10.0) and close(skew, 7.0) and scale is None and down is not None and close(down, 1.08) and not lost):
        bad.append(f"stretch: {(dx, skew, scale, down, lost)}, wanted a shift of 10, a lean of 7, no growth and 1.08 down")
    *_, scale, _, down, _ = css.pose_of([("scaleX", [2.0])])
    if not (close(scale, 2.0) and close(down, 0.5)):
        bad.append(f"scaleX: the growth is {scale} and {down} down, wanted 2 and 0.5")
    *_, scale, _, down, _ = css.pose_of([("scale", [1.5])])
    if not (close(scale, 1.5) and down is None):
        bad.append(f"scale: the growth is {scale} and {down} down, wanted 1.5 and none")
    *_, scale, _, down, _ = css.pose_of([("scale", [2.0, 3.0]), ("scaleY", [0.5])])
    if not (close(scale, 2.0) and down is not None and close(down, 0.75)):
        bad.append(f"scale and scaleY: the growth is {scale} and {down} down, wanted 2 and 0.75")
    *_, dropped = css.pose_of([("scale", [0.0, 1.0])])
    if dropped != ["scale"]:
        bad.append(f"a growth of nothing across is dropped: {dropped}")

    for line in bad:
        print("WRONG", line)
    if bad:
        sys.exit(1)
    print("ok")


main()
