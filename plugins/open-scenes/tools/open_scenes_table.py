"""The scenes of Open Scenes that are not cut into parts by `parts.py` (and the older tables of the ones that are, which `auto_scenes.py` puts in their place): for each, the layers from the back to the front, what each holds, and how each moves (`render_open_scenes.py` draws and writes them).

A layer's table follows what the stylesheet of their scene does to the same elements, in numbers of our own: a period is theirs where a calm scene should keep it and is made shorter where theirs is
so long that nothing could be seen to move in a minute, and an amount is theirs. The names of their keyframes that a table follows are in `anim`, so that `--motion` can say where each comes from.
"""
import math


def scenes(e, frames_of):
    Part, Scene = e.Part, e.Scene
    tops, cls, styled, phased = e.tops, e.cls, e.styled, e.phased
    Motion, sway, sampled, stops_of, rocked = e.Motion, e.sway, e.sampled, e.stops_of, e.rocked
    out = []

    # ---- Halftone Dawn and Dusk: the dots swell and shrink in WAVES that run away from the sun (their `halftone-dawn.ts:35-37, 120-145`) -------------------------------------------------------------------
    # A dot is a stroke of zero length, so its width is its size, and their stylesheet gives each ring of the sun (12 units of distance from its middle) and each band of the hills (12 units of distance from the
    # sun's own column) the same loop of widths a little later than the ring or band before it: `lag = ((band + 0.5) * 12 / length) % 1` of the loop. The sun's loop is 24 s and its length 132, so eleven rings
    # make one wave and the rings that are eleven apart swell together: ELEVEN LAYERS of the sun, each the dots of those rings. The hills' loop is 40 s and its length 560, which is forty-seven bands to a wave;
    # these are cut into ten layers, a tenth of a wave (four seconds) apart. A width between two drawings is a fade between them (the thinner one under, the wider one over, by the share of the area that
    # the width asks for), so no dot is wider or thinner than the two drawings, which are the extremes of their loop.
    RING_WAVE = (0.8, 1.32, 1.4)  # the scale of a dot at the thinnest, at the widest, and how sharp the crest is: `SUN_WAVE` of theirs
    HILL_WAVE = (1.03, 0.7, 1.5)  # `HILL_WAVE` of theirs: here the crest is the thinnest
    RINGS, SUN_LOOP, HILL_LOOP, HILL_GROUPS = 11, 24, 40, 10

    def fade(wave, thin, wide, loop, n):
        """The loop of the wider drawing's opacity over the thinner one: the area of a dot at the width of their keyframes at the place of the loop, as a share of the area between the two drawings."""
        rest, peak, sharp = wave

        def at(u):
            size = rest + (peak - rest) * ((1 + math.cos(2 * math.pi * u)) / 2) ** sharp
            return (size * size - thin * thin) / (wide * wide - thin * thin)

        return sampled(loop, at, n)

    def started(motion, phase):
        """The loop that begins `phase` of the way round: where their stylesheet's delay puts the elements at the start of the scene."""
        return Motion(motion.period, motion.keys, motion.ease, motion.steps, motion.alternate, round(phase, 4))

    def halftone(id, name, function, look):
        steady = lambda loop, opacity: Motion(loop, [(0.0, 0.0, 0.0, opacity), (1.0, 0.0, 0.0, opacity)], "linear", 0, False, 0.0)  # noqa: E731
        sun, hills = tops(3), tops(4)
        sun_loop = fade(RING_WAVE, 0.8, 1.32, SUN_LOOP, 24)
        hill_loop = fade(HILL_WAVE, 0.7, 1.0, HILL_LOOP, 20)
        # The place of the loop that the elements of a group stand at when the scene begins is the share of a loop that their delay is before it: `(-delay) % loop / loop`.
        rings = [Part(f"sun-ring-{ring}", e.NOTHING, 0.7, like="sun", only=phased(SUN_LOOP, (RINGS - 0.5 - ring) / RINGS - 0.02, (RINGS - 0.5 - ring) / RINGS + 0.02), rest=0.0, widen=1.32,
                      motion=started(sun_loop, (RINGS - 0.5 - ring) / RINGS), kind="pulse", what=f"the dots of every {RINGS}th ring, from ring {ring}, swell by two thirds and shrink as the wave of the sun passes them", anim=("breathe",))
                 for ring in range(RINGS)]
        bands = [Part(f"hills-{band}", hills & phased(HILL_LOOP, band / HILL_GROUPS, (band + 1) / HILL_GROUPS), 0.7, motion=started(hill_loop, (band + 0.5) / HILL_GROUPS), kind="pulse",
                      what=f"the dots of a tenth of the hills' wave (number {band}) shrink to the thin ones as the wave passes and swell back", anim=("mist",)) for band in range(HILL_GROUPS)]
        return Scene(id, name, "halftone-dawn.ts", function, look, 5, [
            Part("paper", tops(2), 0.25),
            Part("sun", sun, 0.7, motion=steady(SUN_LOOP, 0.0), kind="rest", what="the sun as it is drawn at rest, put away while the scene moves and the thin sun and the rings take its place"),
            Part("sun-thin", e.NOTHING, 0.7, like="sun", rest=0.0, widen=RING_WAVE[0], motion=steady(SUN_LOOP, 1.0), kind="pulse", what="every dot of the sun at its thinnest, which is what the rings swell from", anim=("breathe",)),
            *rings,
            Part("hills-thin", e.NOTHING, 0.7, like=",".join(f"hills-{band}" for band in range(HILL_GROUPS)), rest=0.0, widen=HILL_WAVE[1], motion=steady(HILL_LOOP, 1.0), kind="pulse",
                 what="every dot of the hills at its thinnest, which the bands fade back to and from", anim=("mist",)),
            *bands,
        ], note="the width of a dot is a fade between two drawings of it; the eleven rings and the ten bands of the hills have each their own phase of the loop, and a dot of a band is up to a twentieth of a loop off its own wave's phase", crop=True)

    out.append(halftone("halftone-dawn", "Halftone Dawn (light)", "halftoneDawnSvg", "light"))
    out.append(halftone("halftone-dusk", "Halftone Dusk (dark)", "halftoneDuskSvg", "dark"))

    # ---- Paper Garden: the plants sway about their roots ------------------------------------------------------------------------------------------------
    def garden(id, name, function, look):
        return Scene(id, name, "paper-garden.ts", function, look, 14, [
            Part("ground", tops((2, 4)), 0.2),
            Part("left", tops(5, 6), 0.5, motion=rocked((190, 1130), -2.4, 2.8, 38), kind="sway", what="the plant at the left edge leans a little each way", anim=("sway",)),
            Part("right-a", tops(7, 8), 0.5, motion=rocked((1680, 318), -4.0, 4.5, 19), kind="sway", what="the branch that hangs from the top right corner", anim=("swayWide",)),
            Part("right-b", tops(9), 0.5, motion=rocked((1672, 282), -4.0, 4.5, 14), kind="sway", what="the second branch, quicker", anim=("swayWide",)),
            Part("corner-a", tops(10, 11), 0.8, motion=rocked((1630, 1060), -4.0, 4.5, 14), kind="sway", what="the leaves at the bottom right corner", anim=("swayBack", "swayWide")),
            Part("corner-b", tops(12, 13), 0.8, motion=rocked((1570, 1100), -4.0, 4.5, 20), kind="sway", what="the flower and the leaves beside them", anim=("swayWide",)),
        ], note="a turn about the root is the shift of the middle of the layer; the opening of a flower and the nod of a stem are not shown")

    out.append(garden("paper-garden", "Paper Garden (light)", "paperGardenSvg", "light"))
    out.append(garden("paper-garden-kraft", "Paper Garden Kraft (dark)", "paperGardenKraftSvg", "dark"))

    # ---- Dither Dunes: the sun climbs and the dunes crawl in jumps of five units, dust blows over them ------------------------------------------
    def dunes(id, name, function, look):
        even = tops(*range(13, 35, 2))
        odd = tops(*range(14, 35, 2))

        def blown(period):
            return Motion(period, [(0.0, 0.0, 0.0, 0.0), (0.08, 17.6, 0.0, 1.0), (0.8, 176.0, 0.0, 1.0), (1.0, 220.0, 0.0, 0.0), (1.0, 0.0, 0.0, 0.0)], "linear")

        return Scene(id, name, "dither-dunes.ts", function, look, 35, [
            Part("sky", tops(2, 3), 0.2),
            Part("sun", tops(4), 0.3, motion=sway(200, (0.0, 0.0), (0.0, -190.0), "steps", 38), kind="steps", what="the dithered sun climbs in jumps of five units, 190 in all, and comes down", anim=("rise",)),
            Part("dune-1", tops(5, 6), 0.4, motion=sway(200, (0.0, 0.0), (40.0, 0.0), "steps", 8), kind="steps", what="the farthest dune crawls sideways in jumps of five units", anim=("drift",)),
            Part("dune-2", tops(7, 8), 0.5, motion=sway(150, (0.0, 0.0), (-60.0, 0.0), "steps", 12), kind="steps", what="the second dune crawls the other way", anim=("drift", "undrift")),
            Part("dune-3", tops(9, 10), 0.65, motion=sway(120, (0.0, 0.0), (80.0, 0.0), "steps", 16), kind="steps", what="the third dune, faster", anim=("drift",)),
            Part("dune-4", tops(11, 12), 0.8, motion=sway(100, (0.0, 0.0), (-100.0, 0.0), "steps", 20), kind="steps", what="the nearest dune, fastest, the other way", anim=("undrift",)),
            Part("dust-a", even, 0.8, rest=0.0, css=".grain{opacity:1}", motion=blown(40), kind="drift", what="streaks of dust come out of nothing, blow 220 units to the right and fade", anim=("grain",)),
            Part("dust-b", odd, 0.8, rest=0.0, css=".grain{opacity:1}", motion=blown(52), kind="drift", what="the other half of the streaks, on a longer loop", anim=("grain",)),
        ], note="the dust is not drawn at rest (reduced motion hides it) and a moving scene shows it")

    out.append(dunes("dither-dunes", "Dither Dunes (light)", "ditherDunesSvg", "light"))
    out.append(dunes("dither-dunes-night", "Dither Dunes Night (dark)", "ditherDunesNightSvg", "dark"))

    # ---- Braille Stars: stars that change their characters and wink, a shooting star every so often ------------------------------------------
    def keyed(name, prop="stroke-opacity"):
        return e.opacities(frames_of("braille-stars.ts", "brailleStarsSvg"), name, prop)

    first, second = cls("first"), cls("second")
    tw_a, tw_b = cls("t0", "t2", "t4"), cls("t1", "t3", "t5")
    bright = cls("medium", "large")
    shoot_keys = [(0.0, 0.0, 0.0, 0.0), (0.95, 0.0, 0.0, 0.0), (0.955, 26.0, 16.2, 1.0), (0.992, 218.4, 136.1, 0.9), (1.0, 260.0, 162.0, 0.0), (1.0, 0.0, 0.0, 0.0)]
    out.append(Scene("braille-stars", "Braille Stars (dark)", "braille-stars.ts", "brailleStarsSvg", "dark", 8, [
        Part("sky", tops(2, 3) & ~(first | second | (tw_a & cls("small")) | (tw_a & bright) | (tw_b & bright)), 0.2),
        Part("small-a", tw_a & cls("small"), 0.2, motion=stops_of(13, keyed("small"), "steps", 1), kind="twinkle", what="the small stars of three of the six sets dim and go out", anim=("small",)),
        Part("large-a", tw_a & bright, 0.2, rest=0.0, css=".tw .medium,.tw .large{stroke-opacity:1}", motion=stops_of(13, keyed("medium"), "steps", 1), kind="twinkle",
             what="the same stars as larger characters, in two flashes of a loop", anim=("medium", "large")),
        Part("large-b", tw_b & bright, 0.2, rest=0.0, css=".tw .medium,.tw .large{stroke-opacity:1}", motion=stops_of(17, keyed("medium"), "steps", 1), kind="twinkle",
             what="the larger characters of the other three sets, on another loop", anim=("medium", "large")),
        Part("first", first, 0.2, motion=stops_of(40, keyed("first"), "steps", 1), kind="steps", what="a set of stars shows one character and goes dim in four steps", anim=("first",)),
        Part("second", second, 0.2, rest=0.0, css=".second{stroke-opacity:1}", motion=stops_of(40, keyed("second"), "steps", 1), kind="steps", what="the other character of the same stars comes up as the first goes", anim=("second",)),
        Part("shooting-star", tops(4), 0.2, rest=0.0, css=".shoot{stroke-opacity:1}", motion=Motion(46, shoot_keys, "linear", 0, False, 0.78), kind="crossing",
             what="a shooting star crosses 260 by 162 units in two seconds of the 46", anim=("shoot",)),
        Part("ridges", tops(5, 6, 7), 0.6),
    ], note="the sky's turn of three degrees in 560 seconds is not shown (a tenth of a unit a second, and one table cannot be shared by the layers that wink); the swelling of the three glows is not shown"))

    # ---- Block Clouds: teletext stars, a deck of cloud and a low cloud that move a block at a time -------------------------------------------------
    star_table = lambda period: Motion(period, [(0.0, 0.0, 0.0, 1.0), (0.5, 0.0, 0.0, 0.5), (1.0, 0.0, 0.0, 1.0)], "steps", 2)
    s1, s2, s3 = (styled("duration:7s") | styled("duration:13s")), (styled("duration:11s") | styled("duration:17s")), styled("duration:19s")
    stars = tops((3, 28))
    clouds = styled("driftA") | styled("driftB")
    out.append(Scene("block-clouds", "Block Clouds (dark)", "teletext-clouds.ts", "teletextCloudsSvg", "dark", 35, [
        Part("sky", tops(2, 29, 30), 0.2),
        Part("stars-a", stars & s1, 0.2, motion=star_table(8), kind="twinkle", what="the stars of two of the five rhythms dim by half in two steps", anim=("star",)),
        Part("stars-b", stars & s2, 0.2, motion=star_table(12), kind="twinkle", what="two more rhythms", anim=("star",)),
        Part("stars-c", stars & s3, 0.2, motion=star_table(19), kind="twinkle", what="the slowest rhythm", anim=("star",)),
        Part("deck", tops(31), 0.5, motion=sway(360, (-240.0, 0.0), (240.0, 0.0), "steps", 24), kind="steps", what="the deck of cloud moves a block of twenty units every fifteen seconds", anim=("driftDeck",)),
        Part("clouds", clouds, 0.65, motion=sway(112, (-140.0, 0.0), (140.0, 0.0), "steps", 14), kind="steps", what="the two low clouds move a block of twenty units every eight seconds", anim=("driftA", "driftB")),
        Part("near", tops(32, 33, 34) & ~clouds, 0.8),
    ], note="the puffs that flicker out and back and the blocks that travel along a cloud are not shown"))

    # ---- Aurora: the ribbons slide and the haze breathes ---------------------------------------------------------------------------------------------------
    out.append(Scene("aurora", "Aurora (dark)", "classic.ts", "auroraSvg", "dark", 10, [
        Part("sky", tops(2), 0.2),
        Part("haze", tops(3, 4), 0.3, motion=Motion(60, [(0.0, 0.0, 0.0, 0.55), (1.0, 0.0, 0.0, 1.0)], "smooth", 0, True), kind="pulse", what="the two glows behind the ribbons dim and come back", anim=("breathe",)),
        Part("ribbon-a", tops(5), 0.5, motion=sway(44, (-70.0, 0.0), (70.0, 0.0)), kind="sway", what="the first ribbon slides 140 units across and back", anim=("wave",)),
        Part("ribbon-b", tops(6), 0.5, motion=sway(63, (70.0, 0.0), (-70.0, 0.0)), kind="sway", what="the second ribbon, the other way", anim=("wave",)),
        Part("ribbon-c", tops(7), 0.5, motion=sway(90, (-70.0, 0.0), (70.0, 0.0)), kind="sway", what="the third, the slowest", anim=("wave",)),
        Part("ridge", tops(8, 9), 0.8),
    ], note="the lean (a skew of seven degrees) and the stretch of a ribbon are not shown, only its slide"))

    # ---- Vector Range: the lights breathe, the mountains sway ------------------------------------------------------------------------------------------
    lights = cls("breathe")
    out.append(Scene("vector-range", "Vector Range (dark)", "vector-range.ts", "vectorRangeSvg", "dark", 18, [
        Part("sky", tops(2, 3, 5, 6, 7, 8, 4) & ~lights, 0.25),
        Part("lights-a", lights & (styled("duration:7s") | styled("duration:10s")), 0.25, rest=0.55, css=".breathe{stroke-opacity:1}", motion=stops_of(8, [(0.0, 0.12), (0.5, 1.0), (1.0, 0.12)]), kind="twinkle",
             what="the lights above the range swell and dim, two of the five rhythms", anim=("breathe",)),
        Part("lights-b", lights & ~(styled("duration:7s") | styled("duration:10s")), 0.25, rest=0.55, css=".breathe{stroke-opacity:1}", motion=stops_of(16, [(0.0, 0.12), (0.5, 1.0), (1.0, 0.12)]), kind="twinkle",
             what="the other three rhythms", anim=("breathe",)),
        Part("floor", tops(9, 10), 0.4),
        Part("far", tops(11, 12, 13, 14), 0.5, motion=sway(130, (-60.0, 0.0), (60.0, 0.0)), kind="drift", what="the far mountains drift to and fro a hundred and twenty units", anim=("drift",)),
        Part("near-a", tops(15), 0.65, motion=sway(120, (-15.0, 0.0), (15.0, 0.0)), kind="sway", what="the nearer mountains sway thirty units", anim=("sway",)),
        Part("near-b", tops(16), 0.8, motion=sway(120, (-40.0, 0.0), (40.0, 0.0)), kind="sway", what="the nearest mountains sway eighty units", anim=("sway",)),
        Part("glow", tops(17), 0.8),
    ], note="the lines of the floor that creep towards the viewer and the traces of light along the ridges are not shown"))

    # ---- Blueprint: a comet goes round the corner of the sheet --------------------------------------------------------------------------------------
    frames = frames_of("blueprint.ts", "blueprintSvg")
    out.append(Scene("blueprint", "Blueprint (dark)", "blueprint.ts", "blueprintSvg", "dark", 25, [
        Part("sheet", tops((2, 10)), 0.2),
        Part("compass", tops((11, 18)), 0.5),
        Part("lines", tops((19, 23)), 0.7, motion=Motion(180, [(0.0, 0.0, 0.0, 1.0), (0.03, 0.0, 0.0, 0.0), (0.97, 0.0, 0.0, 0.0), (1.0, 0.0, 0.0, 1.0)], "linear", 0, False, 0.0), kind="pulse", what="the trail and the lines to the comet are left out while it goes round, since they would stay behind", anim=("trailRun",)),
        Part("comet", tops(24), 0.7, motion=Motion(180, e.orbit(frames, "cometRun", (-143.3, 294.5)), "linear", 0, False, 0.0), kind="crossing", what="the comet goes once round the corner of the sheet, a loop of 180 seconds", anim=("cometRun",)),
    ], note="the comet's tail and its radius are not drawn along, and the slow turn of the compass about the corner is not shown"))

    # ---- Night Reef: the water shimmers, plankton drifts, a turtle and a ray swim past ---------------------------------------------------------------
    def passing(period, start, end, fade=4.0, swim=56.0):
        """A creature that swims from `start` to `end` (units, from where it lies at rest) in `swim` seconds, fading in over `fade` before and out over `fade` after, and is back at `start` unseen."""
        a, b, c = fade / period, (fade + swim) / period, (fade + swim + fade) / period
        return Motion(period, [(0.0, start[0], start[1], 0.0), (a, start[0], start[1], 1.0), (b, end[0], end[1], 1.0), (c, end[0], end[1], 0.0), (1.0, start[0], start[1], 0.0)], "linear")

    out.append(Scene("night-reef", "Night Reef (dark)", "night-reef.ts", "nightReefSvg", "dark", 19, [
        Part("water", tops(2), 0.2),
        Part("light", tops(3), 0.2, motion=sway(110, (-90.0, 0.0), (90.0, 0.0)), kind="drift", what="the slanting beams of light in the water slide a hundred and eighty units and back", anim=("caustic",)),
        Part("depth", tops((4, 7)), 0.3),
        Part("plankton", tops((8, 11)), 0.5, motion=sway(55, (0.0, 0.0), (36.0, -14.0)), kind="drift", what="the four drifts of specks go together the way most of them go", anim=("drift",)),
        Part("reef", tops((12, 14)), 0.8),
        Part("glow", tops(15, 16), 0.8, css=".rim{opacity:1}.ember{opacity:1}", rest=0.6, motion=stops_of(14, [(0.0, 0.2), (0.5, 0.9), (1.0, 0.2)]), kind="pulse", what="the glow of the reef's rim and embers rises and falls", anim=("rim", "ember")),
        Part("ray", tops(17), 0.8, motion=passing(70, (0.0, -100.0), (0.0, 180.0)), kind="crossing", what="the ray comes down the left side in 56 seconds, fading in at the top and out at the bottom", anim=("rayway",)),
        Part("turtle", tops(18), 0.8, motion=passing(70, (0.0, 130.0), (0.0, -150.0)), kind="crossing", what="the turtle swims up the right side in 56 seconds, fading in at the bottom and out at the top", anim=("turtleway",)),
    ], note="the flippers keep the pose that the still has, so each creature crosses once the way it faces and not the way back"))

    # ---- Honu Lagoon: stars twinkle, the water glints, the turtle and the coral go to and fro ---------------------------------------------------------
    out.append(Scene("honu-lagoon", "Honu Lagoon (light)", "honu-lagoon.ts", "honuLagoonSvg", "light", 93, [
        Part("water", tops((2, 6)), 0.2),
        Part("field", tops(7), 0.35, motion=Motion(52, [(0.0, -40.0, -12.0, 0.4), (0.5, 0.0, 0.0, 1.0), (1.0, 40.0, 12.0, 0.4)], "smooth", 0, True), kind="drift", what="the field of rays on the water drifts across, 80 units, and back, brightest in the middle of its way", anim=("drift", "breathe")),
        Part("island", tops((8, 60)), 0.5),
        Part("shade", tops((61, 81)), 0.5, rest=0.0, css=".dim{opacity:1}", motion=Motion(22, [(0.0, 0.0, 0.0, 0.0), (1.0, 0.0, 0.0, 0.3)], "smooth", 0, True), kind="pulse", what="the squares of the island's floor darken a little and clear", anim=("dim",)),
        Part("coral", tops(82), 0.65, motion=Motion(90, [(0.0, 0.0, 0.0, None), (0.5, 210.0, 0.0, None), (1.0, 0.0, 0.0, None)], "smooth"), kind="drift", what="the pink coral drifts 210 units to the right and comes back", anim=("coralY",)),
        Part("turtle", tops(83), 0.8, motion=Motion(170, [(0.0, 0.0, 0.0, None), (0.45, 60.0, 180.0, None), (1.0, 0.0, 0.0, None)], "smooth"), kind="crossing", what="the turtle swims 60 units across and 180 down in 76 seconds, and back", anim=("honuX", "honuY")),
        Part("stars", tops((84, 92)), 0.2, motion=stops_of(9, [(0.0, 0.0), (0.5, 0.8), (1.0, 0.0)]), kind="twinkle", what="the nine stars come and go", anim=("twinkle",)),
    ], note="the four poses of the turtle's flippers are not cycled"))

    # ---- Koi Mosaic: the water's light slides, ripples spread, the koi swim in at the edge of the pond, the stones rock ----------------------------
    rings_a = cls("turn0", "turn1", "slow0", "slow1")
    rings_b = cls("turn2", "turn3", "slow2", "slow3")
    koi = tops(48, 49, 50)
    rock = e.shifts(frames_of("koi-mosaic.ts", "koiMosaicSvg"), "rockX")

    def along(period, to, still=0.5):
        """A fish that comes in over four seconds, swims the way `to` points over most of the loop and goes out over four; the still is `still` of the way along."""
        a, b, c = 4.0 / period, 1.0 - 8.0 / period, 1.0 - 4.0 / period
        start = (to[0] * -still, to[1] * -still)
        end = (to[0] * (1 - still), to[1] * (1 - still))
        return Motion(period, [(0.0, start[0], start[1], 0.0), (a, start[0], start[1], 1.0), (b, end[0], end[1], 1.0), (c, end[0], end[1], 0.0), (1.0, start[0], start[1], 0.0)], "linear")

    out.append(Scene("koi-mosaic", "Koi Mosaic (light)", "koi-mosaic.ts", "koiMosaicSvg", "light", 69, [
        Part("water", tops(2, (4, 15)), 0.25),
        Part("swell", tops(3), 0.25, motion=sway(67, (-50.0, -16.0), (60.0, 22.0)), kind="drift", what="the broad swells of light on the water slide a hundred and ten units and back", anim=("swell",)),
        Part("ripples-a", tops((16, 47)) & rings_a, 0.4, rest=0.0, css=".ring{opacity:1}", motion=stops_of(36, e.opacities(frames_of("koi-mosaic.ts", "koiMosaicSvg"), "slow0")), kind="pulse", what="the first rings of the ripples light and fade", anim=("koi-mosaic.ts:407",)),
        Part("ripples-b", tops((16, 47)) & rings_b, 0.4, rest=0.0, css=".ring{opacity:1}", motion=stops_of(36, e.opacities(frames_of("koi-mosaic.ts", "koiMosaicSvg"), "slow2")), kind="pulse", what="the outer rings, a little later", anim=("koi-mosaic.ts:407",)),
        Part("koi-right", koi & e.delays(-90.0, -30.0), 0.7, motion=along(80, (-30.0, 300.0)), kind="crossing", what="the koi along the right edge swims down it, fading in and out at the ends", anim=("swim",)),
        Part("koi-left", koi & e.delays(-1000.0, -130.0), 0.7, motion=along(80, (-20.0, -300.0)), kind="crossing", what="the koi at the left edge swims up it, coming in from below", anim=("swim",)),
        Part("pads", tops((51, 65)), 0.7),
        Part("stones", tops((66, 68)), 0.8, motion=Motion(41, [(at, x, y, None) for at, x, y in rock], "smooth"), kind="sway", what="the stones rock round a square of twenty units", anim=("rockX", "rockY")),
    ], note="the koi do not turn or flick their tails, and swim along the edge and not round the whole pond"))

    order = ["halftone-dawn", "halftone-dusk", "plotter-tide", "plotter-tide-night", "paper-garden", "paper-garden-kraft", "dither-dunes", "dither-dunes-night", "braille-stars", "vector-range", "blueprint", "aurora",
             "block-clouds", "night-reef", "honu-lagoon", "koi-mosaic"]
    return sorted(out, key=lambda scene: order.index(scene.id))
