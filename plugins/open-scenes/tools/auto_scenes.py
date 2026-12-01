"""The scenes of Open Scenes that `parts.py` cuts into the parts that move, instead of the older hand-made layers of `open_scenes_table.py`.

For each scene this says only what the code cannot read from their stylesheet: how deep each stretch of their top-level children lies (how far it follows the pointer), the animations that stay where they
are (too small or too fast to be seen, or not a shift, a turn, a growth, a shear or a fade), the many small things that share an animation and are put into a few rhythms instead of a layer each, and what
is not drawn at rest. A scene that has more layers than the host reads loses the animations that would be seen least (`parts.trim`), which the report of a run lists.
"""
from dataclasses import dataclass, field


@dataclass
class Auto:
    id: str
    name: str  # what the list of Settings calls it, with the look it is made for
    file: str  # under hooks/scenes of their folder
    function: str
    look: str  # `light` or `dark`: the window that it is drawn for
    children: int  # how many top-level children the SVG has, which a version of their files may change
    depths: list  # [((first, last), depth)]: how far the stretch of top-level children follows the pointer (0.2 for the ground, 0.5 for the middle, 0.8 for what is nearest)
    skip: tuple = ()  # the names of their keyframes that are not played: what they animate stays as the still draws it
    nested: tuple = ()  # the names that are not played where the element is inside another that is (the glow along the shell of a creature)
    buckets: dict = field(default_factory=dict)  # name of their keyframes -> how many rhythms the many small things that share it are put into
    trails: dict = field(default_factory=dict)  # name of their keyframes -> into how many carriers the run of siblings that follow one path a little apart (the segments of a koi) is cut
    leave: tuple = ()  # classes of drawing elements that are not drawn at rest and not played
    lines: tuple = ()  # classes of drawing elements that their stylesheet draws along their length (a dash that slides: `stroke-dashoffset`): the host draws them as LINES (`strokes.py`), not as pictures
    most: int = 96  # the most layers (the host's own limit, `MAX_BACKGROUND_LAYERS`)
    stages: int = 0  # the lines that their stylesheet draws along their length (`stroke-dashoffset`) are cut into this many parts that come one after another (`stages.py`)
    note: str = ""  # what of their motion is not reproduced, and why




def autos():
    out = []

    out.append(Auto(
        "night-reef", "Night Reef (dark)", "night-reef.ts", "nightReefSvg", "dark", 19,
        depths=[((2, 3), 0.2), ((4, 7), 0.3), ((8, 12), 0.5), ((13, 18), 0.8)],
        buckets={"speck": 2, "rim": 3, "ember": 2},
        note="the plankton twinkles in two shared rhythms and not one for each speck, the glow under each animal pulses over nine seconds; the glow along the shells of the creatures (rim, ember) pulses with the shell it lies on, the ones of a shell in three and two shared rhythms",
    ))

    out.append(Auto(
        "honu-lagoon", "Honu Lagoon (light)", "honu-lagoon.ts", "honuLagoonSvg", "light", 93,
        depths=[((2, 6), 0.2), ((7, 7), 0.35), ((8, 81), 0.5), ((82, 82), 0.65), ((83, 83), 0.8), ((84, 92), 0.2)],
        buckets={"dim": 3, "twinkle": 3},
        note="the squares of the floor that darken and the nine stars that twinkle go in three shared rhythms each and not a layer each",
    ))

    out.append(Auto(
        "koi-mosaic", "Koi Mosaic (light)", "koi-mosaic.ts", "koiMosaicSvg", "light", 69,
        depths=[((2, 15), 0.25), ((16, 47), 0.4), ((48, 65), 0.7), ((66, 68), 0.8)],
        buckets={"turn0": 1, "turn1": 1, "turn2": 1, "turn3": 1, "slow0": 2, "slow1": 2, "slow2": 2, "slow3": 2},
        trails={"swim": 8},
        note="each koi is eight pieces of body that follow the one path a few seconds apart (a table of keys for the first and `like` it for the others), where theirs is a piece for each cell, with a tail that flips between its two poses; the ripples that spread every five minutes share one rhythm and the quicker ones two",
    ))

    for id, name, function, look in (("paper-garden", "Paper Garden (light)", "paperGardenSvg", "light"), ("paper-garden-kraft", "Paper Garden Kraft (dark)", "paperGardenKraftSvg", "dark")):
        out.append(Auto(
            id, name, "paper-garden.ts", function, look, 14,
            depths=[((2, 4), 0.2), ((5, 9), 0.5), ((10, 13), 0.8)],
            note="the leaves and the flowers sway about their stems, each part in its own time",
        ))

    out.append(Auto(
        "blueprint", "Blueprint (dark)", "blueprint.ts", "blueprintSvg", "dark", 25,
        depths=[((2, 10), 0.2), ((11, 18), 0.5), ((19, 24), 0.7)],
        lines=("trailRun",),
        note="the comet goes round the corner of the sheet, the planet goes round the sun, the arms of the compass turn, and the trail that the comet drags is a dash of its orbit that rides with it",
    ))

    # The lines of the map are drawn along their length, each at its own time: the host draws them as lines (`strokes.py`), a layer for each job and each depth, with the pen dot that goes at the head of each line.
    for id, name, function, look in (("plotter-tide", "Plotter Tide (light)", "plotterTideSvg", "light"), ("plotter-tide-night", "Plotter Tide Night (dark)", "plotterTideNightSvg", "dark")):
        out.append(Auto(
            id, name, "plotter-tide.ts", function, look, 14,
            depths=[((2, 5), 0.25), ((6, 13), 0.7)],
            lines=("ink", "pen"),
            note="each line of the map draws itself behind its pen, rests, and is rubbed out the same way, every line at its own time of its job's loop, and the pen dot goes at the head of the line it draws",
        ))

    out.append(Auto(
        "aurora", "Aurora (dark)", "classic.ts", "auroraSvg", "dark", 10,
        depths=[((2, 2), 0.2), ((3, 4), 0.3), ((5, 7), 0.5), ((8, 9), 0.8)],
        note="the ribbons slide, lean and stretch (a growth down of 0.94 to 1.08, from the top edge)",
    ))

    out.append(Auto(
        "braille-stars", "Braille Stars (dark)", "braille-stars.ts", "brailleStarsSvg", "dark", 8,
        depths=[((2, 4), 0.2), ((5, 7), 0.6)],
        skip=("turn",),
        buckets={"breath": 2, "first": 2, "second": 2, "pulse": 2, "small": 2, "medium": 2, "large": 2, "wink": 2},
        note="the stars of one kind share two rhythms; the turn of the whole sky (three degrees in 280 seconds, in 560 steps) is not played",
    ))

    out.append(Auto(
        "vector-range", "Vector Range (dark)", "vector-range.ts", "vectorRangeSvg", "dark", 18,
        depths=[((2, 8), 0.25), ((9, 10), 0.4), ((11, 14), 0.5), ((15, 15), 0.65), ((16, 17), 0.8)],
        buckets={"breathe": 3, "creep": 3},
        lines=("trace",),
        note="the lights breathe in three shared rhythms; the lines that creep towards the viewer go in three; the beam that retraces the ridges is played as lines, and rests, where a window asks for less motion, where theirs rests: one head caught on one ridge",
    ))

    for id, name, function, look in (("dither-dunes", "Dither Dunes (light)", "ditherDunesSvg", "light"), ("dither-dunes-night", "Dither Dunes Night (dark)", "ditherDunesNightSvg", "dark")):
        out.append(Auto(
            id, name, "dither-dunes.ts", function, look, 35,
            depths=[((2, 3), 0.2), ((4, 4), 0.3), ((5, 6), 0.4), ((7, 8), 0.5), ((9, 10), 0.65), ((11, 34), 0.8)],
            buckets={"creep": 3, "grain": 4},
            note="the sun climbs and the dunes crawl in jumps; the dust blows in four shared rhythms",
        ))

    out.append(Auto(
        "block-clouds", "Block Clouds (dark)", "teletext-clouds.ts", "teletextCloudsSvg", "dark", 37,
        depths=[((2, 2), 0.2), ((3, 28), 0.2), ((29, 30), 0.2), ((31, 31), 0.5), ((32, 35), 0.65), ((36, 36), 0.8)],
        buckets={"star": 4},
        note="the stars of the sky share four rhythms; each cloud is drawn at each of the fourteen places it steps to, under the mask that stays where it is (`fixed_mask.py`), and the blocks that light up along it and the puffs are a layer each, as in theirs",
    ))

    # ---- the four that were not here ----------------------------------------------------------------------------------------------------------------
    out.append(Auto(
        "snow-pines", "Snow Pines (dark)", "snow-pines.ts", "snowPinesSvg", "dark", 55,
        depths=[((2, 2), 0.2), ((3, 27), 0.3), ((28, 40), 0.5), ((41, 54), 0.8)],
        buckets={"settle": 3},
        note="the snow of each of the three depths falls and sways as it does; the frost on the pines comes and goes in three shared rhythms",
    ))

    out.append(Auto(
        "departure-board", "Departure Board (dark)", "departure-board.ts", "departureBoardSvg", "dark", 8,
        depths=[((2, 6), 0.25), ((7, 7), 0.45)],
        buckets={"was": 6, "next": 6, "swell": 48, "lamp": 7},
        note="the board re-letters itself twice in a loop of 320 seconds, one row after another (a row is a carrier of its own and each of its letters is a layer, which turns over 0.4 of a second after the one before it, as in theirs): what was there goes out as what is next comes in, the lamp of each row lights as its row turns over, and the band of the swell goes down the left side stripe after stripe, each of its three parts at its own strength, as theirs does",
    ))

    out.append(Auto(
        "deep-water", "Deep Water (dark)", "classic.ts", "deepWaterSvg", "dark", 12,
        depths=[((2, 2), 0.2), ((3, 3), 0.3), ((4, 5), 0.4), ((6, 9), 0.6), ((10, 10), 0.8), ((11, 11), 0.2)],
        note="the shafts of light lean to and fro, the bands of light drift, the bubbles rise and the turtle glides across the bottom",
    ))

    out.append(Auto(
        "ember", "Ember (dark)", "classic.ts", "emberSvg", "dark", 14,
        depths=[((2, 2), 0.2), ((3, 6), 0.4), ((7, 12), 0.7), ((13, 13), 0.2)],
        note="the glows in the corners swell and settle, the embers lift and fade",
    ))

    return out
