// Star Chart: a copperplate celestial chart. Stars in three engraved sizes flare now and then, three drawing hands rule figure lines between them and let them fade, a slow meteor crosses with a dotted tail, and
// three small planets creep along a dotted ecliptic. Touch: the stars near a pointer rule stippled copper lines to it, the chart's own lines near it show in copper, and a press sets a graduated circle down;
// two to four pointers are joined by a copper thread that runs from star to star.
// The picture is a chart of 1512 by 945 points laid over the window (centred, filling it, cropped at the longer side). Everything is worked out by the pixel in the chart's own points.
// Passes: `glow` keeps what the pointers have inked at each star (a small sheet, one texel to a star's cell, eased in time so that a hand rushing past leaves only a trace), `figs` works out, for each star,
// how far the two drawing hands that claim its figure line have ruled it, and the picture draws the chart.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's.
//
// What the host tells it: nothing of its own; the chart takes the pointers.

constant float W = 1512.0;
constant float H = 945.0;
// One star lives in every cell of this many points.
constant float CELL = 120.0;
// A pointer rules lines to the stars within REACH, and lights the chart's own lines within GLOW.
constant float REACH = 175.0;
constant float GLOW = 210.0;
// Lines stop this far short of a star, as engraved lines do, and this far short of a pointer.
constant float CLEAR = 12.0;
constant float HAND = 7.0;
// A drawing hand rules the lines of the stars within this far of the spot it picked.
constant float FIGURE = 240.0;
constant float METEOR_EVERY = 21.0;
constant float METEOR_LEAD = 5.5;
constant float METEOR_SPEED = 50.0;
constant float PI_ = 3.14159265359;

// How the glyphs of the letters are laid out on a grid of 4 by 6, three rows each: a stroke from (x, y) to (x, y), or a ring written as its centre, a negative radius and 0, or four nines for no stroke.
// The hours in Roman numerals: the strokes (base 4, lowest first: 1 an I, 2 a V, 3 an X) and the width.
constant float4 LETTERS[33] = {
    float4(0.0, 0.0, 2.0, 3.0), float4(0.8, 6.0, 4.0, 0.0), float4(9.0, 9.0, 9.0, 9.0),
    float4(0.0, 4.5, 1.8, 0.0), float4(1.8, 0.0, 4.0, 4.5), float4(9.0, 9.0, 9.0, 9.0),
    float4(0.0, 4.6, 4.0, 4.6), float4(2.0, 4.6, 2.0, 0.7), float4(2.0, 0.7, 3.1, 0.0),
    float4(0.0, 4.6, 4.0, 4.6), float4(1.0, 4.6, 0.8, 0.0), float4(3.0, 4.6, 3.3, 0.0),
    float4(0.0, 5.0, 4.0, 0.0), float4(4.0, 5.0, 0.0, 0.0), float4(9.0, 9.0, 9.0, 9.0),
    float4(2.0, 4.6, 2.0, 0.8), float4(2.0, 0.8, 3.1, 0.0), float4(9.0, 9.0, 9.0, 9.0),
    float4(2.0, 2.3, -2.0, 0.0), float4(9.0, 9.0, 9.0, 9.0), float4(9.0, 9.0, 9.0, 9.0),
    float4(2.0, 2.0, -2.0, 0.0), float4(1.0, 3.8, 3.4, 6.0), float4(9.0, 9.0, 9.0, 9.0),
    float4(0.0, 4.8, 2.0, 2.0), float4(4.0, 4.8, 2.0, 2.0), float4(2.0, 2.0, 2.0, 0.0),
    float4(0.6, 4.6, 0.6, 0.0), float4(3.8, 4.6, 0.6, 2.2), float4(1.7, 2.9, 4.0, 0.0),
    float4(1.9, 2.0, -1.9, 0.0), float4(1.9, 3.9, 4.0, 3.9), float4(9.0, 9.0, 9.0, 9.0)
};
constant float2 NUMERALS[23] = {
    float2(1.0, 2.4), float2(5.0, 5.6), float2(21.0, 8.8), float2(9.0, 7.8), float2(2.0, 4.6),
    float2(6.0, 7.8), float2(22.0, 11.0), float2(86.0, 14.2), float2(13.0, 7.8), float2(3.0, 4.6),
    float2(7.0, 7.8), float2(23.0, 11.0), float2(87.0, 14.2), float2(39.0, 13.2), float2(11.0, 10.0),
    float2(27.0, 13.2), float2(91.0, 16.4), float2(347.0, 19.6), float2(55.0, 13.2), float2(15.0, 10.0),
    float2(31.0, 13.2), float2(95.0, 16.4), float2(351.0, 19.6)
};

constant float STAR_BIG[6] = { 0.147, 0.989, 1.543, 0.912, -0.411, 2.056 };
constant float STAR_MID[6] = { 0.138, 0.99, 0.912, 0.971, -0.238, 1.451 };
constant float2 CLUSTER[6] = { float2(0.0, 0.4), float2(3.4, 1.6), float2(-2.6, 3.1), float2(-3.0, -2.6), float2(2.1, -3.6), float2(0.3, 4.6) };
constant float2 POLE = float2(1209.6, 1247.4);
constant float2 ECLIPTIC_AT = float2(529.0, -1040.0);
constant float ECLIPTIC_R = 1600.0;
constant float ECLIPTIC_FROM = 1.9077;
constant float ECLIPTIC_SPAN = 0.9984;

// ---- numbers from cells ----------------------------------------------------------------------------------------------------------------------------------------------
// Two whole numbers folded into one word: two multiplies fold the pair, then two rounds of a doubled xor-shift and a multiply, and one last xor-shift.
inline uint weave(uint x, uint y) {
    uint h = x * 0x2d8a61b7u + y * 0x6e13c94du + 1309u;
    h = h ^ (h >> 9) ^ (h >> 22);
    h = h * 0x3b52a7e9u;
    h = h ^ (h >> 12) ^ (h << 7);
    h = h * 0x51f6d24bu;
    return h ^ (h >> 14);
}
inline uint wv(int x, int y) { return weave(uint(x), uint(y)); }
inline float low_of(uint h) { return float(h & 65535u) / 65536.0; }
inline float high_of(uint h) { return float(h >> 16) / 65536.0; }
inline float sat(float x) { return clamp(x, 0.0, 1.0); }
inline float gmod(float x, float y) { return x - y * floor(x / y); }

// ---- the chart's frame --------------------------------------------------------------------------------------------------------------------------------------------------
// The chart fills the window: one scale for both axes, centred, cropped at the longer side.
inline float zoom_of(constant Frame& f) { return max(f.size.x / W, f.size.y / H); }
inline float2 to_chart(constant Frame& f, float2 at) { return (at - f.size * 0.5) / zoom_of(f) + float2(W * 0.5, H * 0.5); }
// A place in the part of the chart that shows: (0, 0) its bottom left, (1, 1) its top right.
inline float2 in_view(constant Frame& f, float2 share) { return float2(W * 0.5, H * 0.5) + (share - 0.5) * f.size / zoom_of(f); }

// Where the star of cell (i, j) is, on the chart.
inline float2 star_pos(int i, int j) {
    const uint h = wv(i, j);
    return float2((float(i) + 0.05 + 0.9 * low_of(h)) * CELL, (float(j) + 0.05 + 0.9 * high_of(h)) * CELL);
}

// How much a pointer counts: it eases in when it comes, out over the second after it lifts, and is dimmer over the app's own text.
inline float hold_of(Pointer p) { return (1.0 - smoothstep(0.0, 1.0, p.gone)) * smoothstep(0.0, 0.2, p.age) * (1.0 - 0.35 * p.over); }

// How strongly a pointer at `at` rules a line to the star at `s`.
inline float pull(float2 s, float2 at) {
    const float r = length(at - s) / REACH;
    return sat(1.0 - r * r * r * r);
}

// ---- the thread between pointers ---------------------------------------------------------------------------------------------------------------------------------------
// The thread between two consecutive pointers runs through one star in each column between them (each row, for a steep pair). The pair is laid out along x, left to right, whichever way it really runs.
struct Pair {
    bool wide;
    float strength;
    float2 left;
    float2 right;
    float first;
    float last;
    float slope;
};
inline Pair pair_of(constant Frame& f, int k) {
    const Pointer a = f.pointers[k];
    const Pointer b = f.pointers[k + 1];
    const float2 pa = to_chart(f, a.at);
    const float2 pb = to_chart(f, b.at);
    const float2 d = pb - pa;
    Pair r;
    r.wide = abs(d.x) >= abs(d.y);
    const float lean = abs(abs(d.x) - abs(d.y)) / max(abs(d.x) + abs(d.y), 1.0);
    r.strength = step(float(k) + 1.5, float(f.count)) * hold_of(a) * hold_of(b) * smoothstep(70.0, 150.0, length(d)) * smoothstep(0.0, 0.12, lean);
    const float2 ea = r.wide ? pa : float2(pa.y, pa.x);
    const float2 eb = r.wide ? pb : float2(pb.y, pb.x);
    const bool flip = ea.x > eb.x;
    r.left = flip ? eb : ea;
    r.right = flip ? ea : eb;
    r.first = floor(r.left.x / CELL);
    r.last = floor(r.right.x / CELL);
    r.slope = (r.right.y - r.left.y) / max(r.right.x - r.left.x, 1.0);
    return r;
}
// Which row the pair's thread takes in a column, as a row number with its fraction.
inline float row_at(Pair pair, float col) { return (pair.left.y + pair.slope * (clamp((col + 0.5) * CELL, pair.left.x, pair.right.x) - pair.left.x)) / CELL; }
// A thread lets go of a star as its line nears the edge of the star's row, so that it never jumps from one star to the next.
inline float grip(float row) { return smoothstep(0.0, 0.15, min(row - floor(row), 1.0 - row + floor(row))); }

// How strongly the threads hold the star of cell (i, j).
inline float threaded(constant Frame& f, int i, int j) {
    float best = 0.0;
    for (int k = 0; k < 3; k++) {
        const Pair pair = pair_of(f, k);
        const float ci = pair.wide ? float(i) : float(j);
        const float cj = pair.wide ? float(j) : float(i);
        const float row = row_at(pair, ci);
        best = max(best, (ci >= pair.first && ci <= pair.last && cj == floor(row)) ? pair.strength * grip(row) : 0.0);
    }
    return best;
}

inline float ease(float was, float goal, float up, float down, float dt) { return was + (goal - was) * (1.0 - exp(-dt * (goal > was ? up : down))); }

// What the pointers have inked at each star: red how lit the star's figure line is, green how strong its lines to pointers may be, blue how strong its links in a thread. Texel (x, y) is the star of cell (x - 1, y - 1).
fragment float4 fs_chart_glow(SCENE_ARGS) {
    const int i = int(in.pos.x) - 1;
    const int j = int(in.pos.y) - 1;
    const float2 s = star_pos(i, j);
    float lit = 0.0;
    float fan = 0.0;
    for (uint k = 0; k < f.count; k++) {
        const Pointer p = f.pointers[k];
        const float2 at = to_chart(f, p.at);
        const float d = length(at - s) / GLOW;
        lit = max(lit, sat(1.0 - d * d * d) * hold_of(p));
        fan = max(fan, pull(s, at) * hold_of(p));
    }
    const float strung = threaded(f, i, j);
    const float4 was = s0.read(uint2(in.pos.xy));
    return float4(ease(was.x, max(lit, strung), 5.0, 1.3, f.dt), ease(was.y, fan, 6.0, 4.0, f.dt), ease(was.z, strung, 6.0, 4.0, f.dt), 1.0);
}

// How far the drawing hands have ruled each star's figure line: the two hands with the strongest claim on it, as (strength, share ruled) each. Each hand picks a spot in a side margin and rules the lines near it outward, then the figure fades.
fragment float4 fs_chart_figs(SCENE_ARGS) {
    const int i = int(in.pos.x) - 1;
    const int j = int(in.pos.y) - 1;
    const float2 s = star_pos(i, j);
    const float rank = high_of(weave(wv(i, j), 7u));
    float a1 = 0.0;
    float g1 = 0.0;
    float a2 = 0.0;
    float g2 = 0.0;
    const float periods[3] = { 34.0, 43.0, 55.0 };
    const float shifts[3] = { 12.0, 10.5, 0.0 };
    const int seeds[3] = { 8, 12, 130 };
    const float sides[3] = { 0.0, 1.0, 1.0 };
    for (int k = 0; k < 3; k++) {
        const float tt = f.time + shifts[k];
        const float turn = floor(tt / periods[k]);
        const float tau = tt - turn * periods[k];
        const uint hs = wv(int(turn), seeds[k]);
        const float mx = 0.04 + 0.2 * low_of(hs);
        const float2 share = float2(gmod(turn + sides[k], 2.0) > 0.5 ? 1.0 - mx : mx, 0.18 + 0.64 * high_of(hs));
        // The first figures stand where the still shows them; later ones keep to the part of the chart that shows.
        const float2 seed = turn < 0.5 ? share * float2(W, H) : in_view(f, share);
        const float dist = length(s - seed);
        const float member = (1.0 - smoothstep(0.7 * FIGURE, FIGURE, dist)) * step(rank, 0.85);
        const float gk = sat((tau - 1.0 - 6.0 * dist / FIGURE) / 1.8);
        const float ak = member * (1.0 - smoothstep(20.0, 27.0, tau)) * step(0.001, gk);
        if (ak > a1) {
            a2 = a1;
            g2 = g1;
            a1 = ak;
            g1 = gk;
        } else if (ak > a2) {
            a2 = ak;
            g2 = gk;
        }
    }
    return float4(a1, g1, a2, g2);
}

// ---- inks and strokes -----------------------------------------------------------------------------------------------------------------------------------------------
// Two inks over a flat ground: the chart's ink and a copper ink, each with a dark plate and a light one.
struct Plates { float3 ground; float3 arc; float3 line; float3 star; float3 copper; };
inline Plates plates_of(constant Frame& f) {
    const float day = 1.0 - f.dark;
    Plates p;
    p.ground = mix(float3(0.063, 0.106, 0.188), float3(0.925, 0.886, 0.792), day);
    p.arc = mix(float3(0.3, 0.4, 0.56), float3(0.55, 0.45, 0.3), day);
    p.line = mix(float3(0.62, 0.71, 0.86), float3(0.24, 0.29, 0.42), day);
    p.star = mix(float3(0.96, 0.9, 0.74), float3(0.13, 0.16, 0.26), day);
    p.copper = mix(float3(0.93, 0.6, 0.36), float3(0.74, 0.33, 0.18), day);
    return p;
}

// How much of a pixel a stroke of half-width `half` inks, between lo and hi along it; its ends taper, as a burin's cut does.
inline float swell(float t, float n, float lo, float hi, float half_, float ipx) {
    const float within = min(t - lo, hi - t);
    return sat((half_ * (0.6 + 0.4 * sat(within * 0.06)) - abs(n)) * ipx + 0.5) * sat(within * ipx + 0.5);
}

// A pixel in the frame of a stroke that runs from `from` along the unit heading `dir`: along it and to its side.
inline float2 along_side(float2 pt, float2 from, float2 dir) {
    const float2 rel = pt - from;
    return float2(dot(rel, dir), dot(rel, float2(-dir.y, dir.x)));
}

// A star with four long points and four short ones, folded into one eighth: two edges, each a unit normal and an offset.
inline float pointed_star(float a, float b, constant float* S) { return min(a * S[0] + b * S[1] - S[2], a * S[3] + b * S[4] - S[5]); }

inline float4 over_(float4 top, float4 under) { return top + under * (1.0 - top.a); }
inline float4 ink_of(float3 ink, float cover) { return float4(ink * cover, cover); }

// The place of the ecliptic's n-th dot.
inline float2 ecliptic_at(float turn) { return ECLIPTIC_AT + ECLIPTIC_R * float2(cos(turn), sin(turn)); }

fragment float4 fs_chart_view(SCENE_ARGS) {
    const float2 win = pos_up(in, f);
    const float zoom = zoom_of(f);
    const float2 pt = (win - f.size * 0.5) / zoom + float2(W * 0.5, H * 0.5);
    const float grain = f.px / zoom;
    const float ipx = 1.0 / grain;
    const float time = f.time;
    const Plates k = plates_of(f);
    texture2d<float> glow = s0;
    texture2d<float> figs = s1;

    // ---- the ground: flat, with the chart's coordinate arcs and a band of hatching. Circles and meridians about a pole above the chart, with a ladder of ticks on the circles.
    const float2 rel = pt - POLE;
    const float rad = length(rel);
    const float off = gmod(rad + 80.0, 160.0) - 80.0;
    const float ang = atan2(rel.y, rel.x);
    const float sect = PI_ / 12.0;
    const float merid = abs(fract(ang / sect + 0.5) - 0.5) * sect * rad;
    const float tick = abs(fract((ang * 6.0) / sect + 0.5) - 0.5) * (sect / 6.0) * rad;
    const float arcs = max(max(sat((0.5 - min(abs(off), abs(off - 5.0))) * ipx + 0.5), sat((0.5 - merid) * ipx + 0.5)), sat((0.45 - tick) * ipx + 0.5) * step(0.0, off) * step(off, 5.0));
    // The way an engraver shades the Milky Way. Too fine for a coarse picture, so it turns to a flat tone there.
    const float band_at = dot(pt - float2(W * 0.87, H * 0.5), float2(0.978, -0.208)) + 40.0 * sin(dot(pt, float2(0.208, 0.978)) / 170.0);
    const float band = 1.0 - smoothstep(50.0, 115.0, abs(band_at));
    const float hatch = sat((0.4 - abs(fract((pt.x - pt.y) / 9.9) - 0.5) * 7.0) * ipx + 0.5);
    const float shade = band * mix(0.11, hatch, sat(1.7 - grain));
    float4 color = float4(mix(k.ground, k.arc, max(arcs * 0.24, shade * 0.16)), 1.0);

    // ---- the hours in Roman numerals where the meridians cross two of the circles.
    for (int n = 0; n < 46; n++) {
        const int hour = n % 23 + 1;
        const float turn = -float(hour) * PI_ / 12.0;
        const float2 radial = float2(cos(turn), sin(turn));
        const float2 tangent = float2(-radial.y, radial.x);
        const float2 row = NUMERALS[hour - 1];
        const float2 centre = POLE + radial * ((n < 23 ? 800.0 : 1280.0) + 15.0) + tangent * (row.y * 0.675 + 5.0);
        const float2 here = pt - centre;
        const float lx = dot(here, tangent);
        const float ly = -dot(here, radial);
        const float reach_x = (row.y * 0.5 + 1.2) * 1.35 + grain;
        const float reach_y = 4.4 * 1.35 + grain;
        if (abs(lx) > reach_x || abs(ly) > reach_y) continue;
        // Drawn at 1.35 times the size the strokes are written in.
        const float x = lx / 1.35;
        const float y = ly / 1.35;
        const float half_ = row.y * 0.5;
        float pen = -half_;
        float code = floor(row.x + 0.5);
        float d = 99.0;
        for (int stroke = 0; stroke < 5; stroke++) {
            const float sym = gmod(code, 4.0);
            code = floor(code / 4.0);
            const bool wide = sym > 1.5;
            // An I is one upright; a V is two strokes to a foot; an X is two that cross.
            const float mid = pen + (wide ? 2.3 : 1.2);
            const float lean = wide ? 2.0 : 0.0;
            const float foot = sym > 2.5 ? lean : 0.0;
            const float t = sat((3.0 - y) / 6.0);
            const float one = abs(x - (mid - lean + (lean + foot) * t));
            const float two = abs(x - (mid + lean - (lean + foot) * t));
            d = sym > 0.5 ? min(d, min(one, two)) : d;
            pen += sym > 0.5 ? (wide ? 4.6 : 2.4) + 0.8 : 0.0;
        }
        const float ipx_n = ipx * 1.35;
        const float strokes = sat((0.4 - d) * ipx_n + 0.5) * sat((3.0 - abs(y)) * ipx_n + 0.5);
        const float bars = sat((0.32 - abs(abs(y) - 3.3)) * ipx_n + 0.5) * sat((half_ + 0.7 - abs(x)) * ipx_n + 0.5);
        color = over_(ink_of(k.arc, 0.7 * max(strokes, bars)), color);
    }

    // ---- the ecliptic: a dotted copper circle across the chart, every sixth dot a small ring.
    {
        const float2 from_centre = pt - ECLIPTIC_AT;
        if (abs(length(from_centre) - ECLIPTIC_R) < 6.0) {
            const float vf = (ECLIPTIC_FROM - atan2(from_centre.y, from_centre.x)) / 0.00624;
            for (int step_ = -1; step_ <= 1; step_++) {
                const float v = floor(vf + 0.5) + float(step_);
                if (v < 0.0 || v > 160.0) continue;
                const float r = gmod(v, 6.0) < 0.5 ? 2.1 : 0.75;
                const float d = length(pt - ecliptic_at(ECLIPTIC_FROM - v * 0.00624));
                const float cover = 0.75 * (r > 1.0 ? sat((0.4 - abs(d - 1.6)) * ipx + 0.5) : sat((r - d) * ipx + 0.5));
                color = over_(ink_of(k.copper, cover), color);
            }
        }
    }

    // ---- stipple: fine specks on a grid of their own, breathing slowly.
    {
        const int si = int(floor(pt.x / 46.0));
        const int sj = int(floor(pt.y / 46.0));
        if (si >= 0 && si < 33 && sj >= 0 && sj < 21) {
            const uint hd = wv(si + 911, sj - 577);
            const float r = 0.7 + 0.7 * fract(low_of(hd) * 13.7);
            const float shown = step(fract(high_of(hd) * 7.3), 0.7) * (0.55 + 0.25 * sin(time * 0.6 + low_of(hd) * 40.0));
            const float2 at = float2((float(si) + 0.12 + 0.76 * low_of(hd)) * 46.0, (float(sj) + 0.12 + 0.76 * high_of(hd)) * 46.0);
            if (shown >= 0.01) {
                color = over_(ink_of(k.star, sat((r - length(pt - at)) * ipx + 0.5) * shown), color);
            }
        }
    }

    // ---- a few clusters, marked the way a star chart marks them: a dashed circle with a handful of dots inside.
    for (int n = 0; n < 24; n++) {
        const int ci = n % 6;
        const int cj = n / 6;
        const uint h = wv(ci + 73, cj + 401);
        if (fract(high_of(h) * 5.7) > 0.4) continue;
        const float2 at = float2((float(ci) + 0.15 + 0.7 * low_of(h)) * 270.0, (float(cj) + 0.15 + 0.7 * high_of(h)) * 260.0);
        const float2 corner = pt - at;
        if (abs(corner.x) > 10.0 + grain || abs(corner.y) > 10.0 + grain) continue;
        // A mark that would sit on a star is left out.
        float clear = 1e4;
        for (int oy = -1; oy <= 1; oy++) {
            for (int ox = -1; ox <= 1; ox++) {
                clear = min(clear, length(star_pos(int(floor(at.x / CELL)) + ox, int(floor(at.y / CELL)) + oy) - at));
            }
        }
        if (clear < 32.0) continue;
        const float turn = low_of(h) * 40.0;
        const float2 a = float2(corner.x * cos(turn) + corner.y * sin(turn), corner.y * cos(turn) - corner.x * sin(turn));
        const float r = length(a);
        float cover = sat((0.4 - abs(r - 8.5)) * ipx + 0.5) * step(abs(fract(atan2(a.y, a.x) / (PI_ / 6.0)) - 0.5), 0.3);
        for (int d = 0; d < 6; d++) cover = max(cover, sat((0.85 - length(a - CLUSTER[d])) * ipx + 0.5));
        color = over_(ink_of(k.line, cover * 0.8), color);
    }

    // The stars near this pixel: every star's marks reach no further than a part of a cell.
    const int cell_i = int(floor(pt.x / CELL));
    const int cell_j = int(floor(pt.y / CELL));

    // ---- each star's one figure line to a neighbour. Three drawing hands rule them; pointers light them in copper.
    for (int dj = -1; dj <= 1; dj++) {
        for (int di = -1; di <= 1; di++) {
            const int i = cell_i + di;
            const int j = cell_j + dj;
            if (i < -1 || i > 13 || j < -1 || j > 8) continue;
            const float2 s = star_pos(i, j);
            const uint h2 = weave(wv(i, j), 7u);
            // Even columns may rule east, north-east, north or north-west; odd ones east or north.
            const float pick = low_of(h2);
            const float q = gmod(float(i), 2.0) < 0.5 ? floor(pick * 4.0) : floor(pick * 2.0) * 2.0;
            const int dx = q < 1.5 ? 1 : (q < 2.5 ? 0 : -1);
            const int dy = q < 0.5 ? 0 : 1;
            const float2 d = star_pos(i + dx, j + dy) - s;
            const float len = length(d);
            const float4 ruled = figs.read(uint2(uint(i + 1), uint(j + 1)));
            const float lit = min(glow.read(uint2(uint(i + 1), uint(j + 1))).x, glow.read(uint2(uint(i + dx + 1), uint(j + dy + 1))).x);
            if (ruled.x + lit < 0.004) continue;
            const float full = len - CLEAR;
            // A line being ruled gets a wider quad, for the burr beside it.
            const float working = max(step(0.004, ruled.x) * step(0.002, ruled.y) * step(ruled.y, 0.998), step(0.004, ruled.z) * step(0.002, ruled.w) * step(ruled.w, 0.998));
            const float2 dir = d / max(len, 0.01);
            const float2 tn = along_side(pt, s, dir);
            const float half_ = 1.0 + 3.5 * working;
            if (tn.x < CLEAR - grain || tn.x > full + grain || abs(tn.y) > half_ + grain) continue;
            // What one hand has made of the line: its ink as far as it has ruled, the burin at the tip while it rules, and the burr the burin throws up to either side, which stays where it fell and fades as the tip moves on.
            float chart = 0.0;
            float tool = 0.0;
            for (int hand = 0; hand < 2; hand++) {
                const float strength = hand == 0 ? ruled.x : ruled.z;
                const float share = hand == 0 ? ruled.y : ruled.w;
                const float to = CLEAR + (full - CLEAR) * share;
                const float busy = strength * step(0.002, share) * step(share, 0.998);
                const float nib = busy * sat((2.0 - abs(tn.x - to) - abs(tn.y)) * ipx + 0.5);
                const float behind = to - tn.x;
                const float beat = fract(tn.x / 10.0);
                const float burr = busy * step(1.0, behind) * sat(1.0 - behind / 40.0) * 0.8 * sat((0.9 - length(float2((abs(beat - 0.5) - 0.25) * 10.0, tn.y - (beat < 0.5 ? 2.4 : -2.4)))) * ipx + 0.5);
                // Where two hands' figures share a line, the eye gets the stronger ink at each place, so no line ever starts over.
                chart = max(chart, strength * 0.85 * swell(tn.x, tn.y, CLEAR, to, 0.6, ipx));
                tool = max(tool, max(nib, burr));
            }
            const float copper = max(lit * 0.9 * swell(tn.x, tn.y, CLEAR, full, 0.55, ipx), tool);
            color = over_(float4(mix(k.line * chart, k.copper, copper), chart + copper - chart * copper), color);
        }
    }

    // ---- letters beside the brighter stars, as a star chart names them.
    for (int dj = -1; dj <= 1; dj++) {
        for (int di = -1; di <= 1; di++) {
            const int i = cell_i + di;
            const int j = cell_j + dj;
            if (i < -1 || i > 13 || j < -1 || j > 8) continue;
            const uint h3 = weave(wv(i, j), 19u);
            const uint h4 = weave(h3, 5u);
            const float rank = low_of(h3);
            if (rank > 0.58 || (rank > 0.16 && low_of(h4) > 0.5)) continue;
            const float tip = rank < 0.16 ? 10.5 : 6.6;
            // Far enough out that a flaring star's strokes stop short of it.
            const float2 corner = pt - (star_pos(i, j) + float2(tip + 11.5, -tip * 0.5 - 11.5));
            if (abs(corner.x) > 3.8 + grain || abs(corner.y) > 5.3 + grain) continue;
            const float2 g = corner / 1.5 + float2(2.0, 3.0);
            const int id = int(floor(high_of(h4) * 11.0));
            // How far this pixel is from the letter's nearest stroke, in grid units.
            float far_ = 99.0;
            for (int row_ = 0; row_ < 3; row_++) {
                const float4 row = LETTERS[id * 3 + row_];
                const float2 from = g - row.xy;
                // The pixel in the stroke's own frame: along the stroke and to its side.
                const float2 run = row.zw - row.xy;
                const float reach = length(run);
                const float2 heading = run / max(reach, 0.001);
                const float along = from.x * heading.x + from.y * heading.y;
                const float side = from.x * heading.y - from.y * heading.x;
                const float stroke = length(float2(along - clamp(along, 0.0, reach), side));
                const float ring = abs(length(from) + row.z);
                far_ = row.x > 8.5 ? far_ : min(far_, row.z < 0.0 ? ring : stroke);
            }
            color = over_(ink_of(k.line, 0.8 * sat((0.5 - far_ * 1.5) * ipx + 0.5)), color);
        }
    }

    // ---- three wanderers creep along the ecliptic, each a small engraved planet with a few dots in its wake.
    for (int n = 0; n < 3; n++) {
        const float periods[3] = { 140.0, 230.0, 330.0 };
        const float starts[3] = { 0.1, 0.815, 0.67 };
        const float along_ = fract(time / periods[n] + starts[n]);
        const float turn = ECLIPTIC_FROM - along_ * ECLIPTIC_SPAN;
        const float2 dir = float2(sin(turn), -cos(turn));
        const float2 tn = along_side(pt, ecliptic_at(turn), dir);
        if (tn.x < -50.0 - grain || tn.x > 18.0 + grain || abs(tn.y) > 16.0 + grain) continue;
        const float alive = smoothstep(0.0, 0.03, along_) * (1.0 - smoothstep(0.97, 1.0, along_));
        // Drawn at 1.8 times the size the numbers below are written in.
        const float ipx_w = ipx * 1.8;
        const float x = tn.x / 1.8;
        const float y = tn.y / 1.8;
        const float r = length(float2(x, y));
        // A ringed one: a disc, and an ellipse that passes behind it.
        const float ringed = max(sat((3.0 - r) * ipx_w + 0.5), sat((0.45 - abs(length(float2(x, y * 2.8)) - 7.2)) * ipx_w + 0.5) * max(step(3.9, r), step(y, 0.0)));
        // A crescent: a disc with a bite out of it.
        const float crescent = sat((4.2 - r) * ipx_w + 0.5) * sat((length(float2(x - 1.9, y - 0.9)) - 3.7) * ipx_w + 0.5);
        // One with a moon: a small disc, a dotted orbit, and a moon going round it.
        const float turn_m = atan2(y, x);
        const float moon = max(max(sat((2.6 - r) * ipx_w + 0.5), sat((1.0 - length(float2(x - 6.8 * cos(time * 0.7), y - 6.8 * sin(time * 0.7)))) * ipx_w + 0.5)),
                               0.7 * sat((0.45 - length(float2(abs(fract(turn_m / (PI_ / 5.0) + 0.5) - 0.5) * (PI_ / 5.0) * r, r - 6.8))) * ipx_w + 0.5));
        const float body = n == 0 ? ringed : (n == 1 ? crescent : moon);
        // Dots in its wake, smaller the further back.
        const float back = -x - 8.5;
        const float wake = step(0.0, back) * step(back, 20.0) * (1.0 - back / 26.0) * sat((1.0 - back / 40.0 - length(float2((fract(back / 5.0) - 0.5) * 5.0, y))) * ipx_w + 0.5);
        color = over_(ink_of(k.copper, max(body, wake) * alive * 0.9), color);
    }

    // ---- the thread's links: for each pair of pointers, one link back from each column's star toward the pointer the thread starts from, and one on from the last star to the pointer at the far end.
    for (int pair_i = 0; pair_i < 3; pair_i++) {
        const Pair pair = pair_of(f, pair_i);
        if (pair.strength < 0.0005) continue;
        for (int c = 0; c < 16; c++) {
            const bool is_last = c > 14;
            const float ci = is_last ? pair.last : float(c) - 1.0;
            const float row = row_at(pair, ci);
            const float before = row_at(pair, ci - 1.0);
            const bool is_first = ci == pair.first;
            const int cell_a = pair.wide ? int(ci) : int(floor(row));
            const int cell_b = pair.wide ? int(floor(row)) : int(ci);
            const float2 s = star_pos(cell_a, cell_b);
            const float2 prev = pair.wide ? star_pos(int(ci) - 1, int(floor(before))) : star_pos(int(floor(before)), int(ci) - 1);
            const bool to_hand = is_last || is_first;
            const float2 end = is_last ? pair.right : pair.left;
            const float2 target = to_hand ? (pair.wide ? end : float2(end.y, end.x)) : prev;
            const float w = ((ci >= pair.first && ci <= pair.last) ? 1.0 : 0.0) * pair.strength * grip(row) * (to_hand ? 1.0 : grip(before));
            const float alpha = min(w, glow.read(uint2(uint(clamp(cell_a + 1, 0, 15)), uint(clamp(cell_b + 1, 0, 15)))).z);
            if (alpha < 0.004) continue;
            const float2 d = target - s;
            const float len = length(d);
            const float reach = len - (to_hand ? HAND : CLEAR);
            const float2 tn = along_side(pt, s, d / max(len, 0.01));
            if (tn.x < CLEAR - grain || tn.x > reach + grain || abs(tn.y) > 1.0 + grain) continue;
            color = over_(ink_of(k.copper, alpha * 0.9 * swell(tn.x, tn.y, CLEAR, reach, 0.75, ipx)), color);
        }
    }

    // ---- each pointer's lines to the stars around it: the sixteen cells about the pointer hold every star within REACH.
    for (uint p = 0; p < f.count; p++) {
        const Pointer finger = f.pointers[p];
        const float2 at = to_chart(f, finger.at);
        for (int slot = 0; slot < 16; slot++) {
            const int ci = int(floor(at.x / CELL - 0.5)) - 1 + slot % 4;
            const int cj = int(floor(at.y / CELL - 0.5)) - 1 + slot / 4;
            const float2 s = star_pos(ci, cj);
            const float2 d = at - s;
            const float len = length(d);
            const float alpha = min(pull(s, at) * hold_of(finger), glow.read(uint2(uint(clamp(ci + 1, 0, 15)), uint(clamp(cj + 1, 0, 15)))).y);
            if (alpha < 0.004) continue;
            const float2 tn = along_side(pt, s, d / max(len, 0.01));
            const float reach = len - HAND;
            if (tn.x < CLEAR - grain || tn.x > reach + grain || abs(tn.y) > 1.3 + grain) continue;
            // A hairline with a row of dots on it that runs toward the pointer, slowly enough that no spot on the line sees a dot pass more than about once a second.
            const float inner = sat(min(tn.x - CLEAR, reach - tn.x) * ipx + 0.5);
            const float dots = sat((1.15 - length(float2((fract(tn.x / 7.0 - time * 0.9) - 0.5) * 7.0, tn.y))) * ipx + 0.5);
            const float hair = 0.4 * sat((0.3 - abs(tn.y)) * ipx + 0.5);
            color = over_(ink_of(k.copper, alpha * 0.9 * inner * max(dots, hair)), color);
        }
    }

    // ---- pressing sets a pair of dividers down: a graduated copper circle about the pointer, inked over the first half second of the press.
    for (uint p = 0; p < f.count; p++) {
        const Pointer finger = f.pointers[p];
        const float w = finger.down * hold_of(finger) * smoothstep(0.1, 0.5, finger.age);
        const float2 corner = pt - to_chart(f, finger.at);
        if (w < 0.004 || abs(corner.x) > 67.0 + grain || abs(corner.y) > 67.0 + grain) continue;
        const float r = length(corner);
        const float turn = atan2(corner.y, corner.x);
        const float circle = sat((0.4 - abs(r - 58.0)) * ipx + 0.5);
        const float is_long = step(abs(fract(turn / (PI_ / 4.0) + 0.5) - 0.5) * (PI_ / 4.0) * r, 1.5);
        const float ticks = sat((0.4 - abs(fract(turn / (PI_ / 12.0) + 0.5) - 0.5) * (PI_ / 12.0) * r) * ipx + 0.5) * step(58.0, r) * step(r, 61.5 + 3.5 * is_long);
        const float stipple = 0.8 * sat((0.7 - length(float2(abs(fract(turn / (PI_ / 30.0) + 0.5) - 0.5) * (PI_ / 30.0) * r, r - 51.0))) * ipx + 0.5);
        color = over_(ink_of(k.copper, w * 0.8 * max(circle, max(ticks, stipple))), color);
    }

    // ---- the stars, in three engraved sizes: eight-point with a glory of fine strokes, four-point, and a small ring. Now and then one flares, and the ones a pointer has linked flare too.
    for (int dj = -1; dj <= 1; dj++) {
        for (int di = -1; di <= 1; di++) {
            const int i = cell_i + di;
            const int j = cell_j + dj;
            if (i < -1 || i > 13 || j < -1 || j > 8) continue;
            const uint h3 = weave(wv(i, j), 19u);
            const float rank = low_of(h3);
            const float every = 7.0 + 12.0 * high_of(h3);
            const float flare = sin(PI_ * sat(fract(time / every + rank * 7.3) * every / 2.6));
            const float4 lit = glow.read(uint2(uint(i + 1), uint(j + 1)));
            const float reach = max(flare * flare, max(lit.y, lit.z));
            const float tip = rank < 0.16 ? 10.5 : 6.6;
            const float half_ = ((rank < 0.16 || reach > 0.01) ? tip + 6.0 + 7.0 * reach : tip + 1.0) + grain;
            const float2 a = pt - star_pos(i, j);
            if (abs(a.x) > half_ || abs(a.y) > half_) continue;
            const bool is_big = rank < 0.16;
            const float near = length(a);
            const float2 q = abs(a);
            const float qa = max(q.x, q.y);
            const float qb = min(q.x, q.y);
            const float pointed = sat(-(is_big ? pointed_star(qa, qb, STAR_BIG) : pointed_star(qa, qb, STAR_MID)) * ipx + 0.5) * (is_big ? sat((near - 1.5) * ipx + 0.5) : 1.0);
            const float ring = sat((0.75 - abs(near - 3.0)) * ipx + 0.5);
            const float taper = sat(1.0 - (qa - tip) / (9.0 * reach + 0.01));
            const float ray = sat((0.65 * taper - qb) * ipx + 0.5) * step(tip - 0.5, qa) * sat(taper * 6.0);
            // The glory: sixteen short strokes around the star, which lengthen when it flares.
            const float across = abs(fract(atan2(qb, qa) / (PI_ / 8.0)) - 0.5) * (PI_ / 8.0) * near;
            const float glory = sat((0.45 - across) * ipx + 0.5) * step(tip + 2.5, near) * sat((tip + 6.0 + 7.0 * reach - near) * 0.5) * (is_big ? 1.0 : reach);
            const float cover = rank > 0.58 ? max(ring, glory * reach) : max(pointed, max(ray, glory * 0.85));
            color = over_(ink_of(k.star, cover), color);
        }
    }

    // ---- two faint shooting specks, each a head with a short row of dots left on its path, gone in a breath.
    for (int n = 0; n < 2; n++) {
        const float every = n == 0 ? 4.7 : 7.3;
        const float tt = time + (n == 0 ? 2.2 : 4.1);
        const float turn = floor(tt / every);
        const float tau = tt - turn * every;
        const uint h = wv(int(turn), n * 31 + 7);
        const uint h2 = weave(h, 3u);
        const float heading = -PI_ / 2.0 + (low_of(h2) - 0.5) * 2.2;
        const float uh = 90.0 * tau;
        const float life = sin(PI_ * sat(tau / 1.3));
        if (life < 0.01) continue;
        const float2 tn = along_side(pt, in_view(f, float2(0.03 + 0.94 * low_of(h), 0.2 + 0.8 * high_of(h))), float2(cos(heading), sin(heading)));
        if (tn.x < uh - 46.0 - grain || tn.x > uh + 3.0 + grain || abs(tn.y) > 2.0 + grain) continue;
        const float back = uh - tn.x;
        // The dots stay where they were left and shrink as the head moves on.
        const float dots = sat((1.2 * (1.0 - back / 46.0) - length(float2((fract(tn.x / 6.0) - 0.5) * 6.0, tn.y))) * ipx + 0.5) * step(2.0, back) * step(0.0, tn.x);
        const float head = sat((1.3 - length(float2(back, tn.y))) * ipx + 0.5);
        color = over_(ink_of(k.star, max(dots, head) * life * 0.8), color);
    }

    // ---- the meteor, in its own frame: u runs along its path from where it began, v across it.
    {
        const float turn = floor((time + METEOR_LEAD) / METEOR_EVERY);
        const float tau = time + METEOR_LEAD - turn * METEOR_EVERY;
        const uint h = wv(int(turn), 4934);
        const uint h2 = weave(h, 99u);
        const float mx = 0.07 + 0.13 * low_of(h);
        const float2 share = float2(gmod(turn, 2.0) > 0.5 ? 1.0 - mx : mx, 0.85 + 0.2 * high_of(h));
        // The first meteor is where the still shows it; later ones keep to the part of the chart that shows.
        const float2 start = turn < 0.5 ? share * float2(W, H) : in_view(f, share);
        const float ang_m = -PI_ / 2.0 + (low_of(h2) - 0.5) * 0.7;
        const float life = smoothstep(0.0, 1.0, tau) * (1.0 - smoothstep(10.5, 12.0, tau));
        const float uh = METEOR_SPEED * tau;
        const float2 tn = along_side(pt, start, float2(cos(ang_m), sin(ang_m)));
        if (life >= 0.004 && tn.x >= uh - 360.0 - grain && tn.x <= uh + 13.0 + grain && abs(tn.y) <= 26.0 + grain) {
            const float u = tn.x;
            const float v = tn.y;
            const float back = uh - u;
            const float av = abs(v);
            // Its head is an eight-point star with a pricked centre.
            const float head = sat(-pointed_star(max(abs(back), av), min(abs(back), av), STAR_BIG) * ipx + 0.5) * sat((length(float2(back, v)) - 1.5) * ipx + 0.5);
            // Five engraved strokes in its wake, the middle one longest.
            const float lane = clamp(floor(v / 3.2 + 0.5), -2.0, 2.0);
            const float wake_len = 84.0 - 28.0 * abs(lane);
            const float wake = sat((0.45 - abs(v - lane * 3.2)) * ipx + 0.5) * step(12.0, back) * sat((wake_len - back) / (0.5 * wake_len));
            // The dotted tail: dots left on the path, each shrinking with its age.
            const float uk = (floor(u / 13.0) + 0.5) * 13.0;
            const float young = step(0.0, uh - 14.0 - uk) * sat(1.0 - (uh - 14.0 - uk) / METEOR_SPEED / 6.0) * step(0.0, u);
            const float dots = sat((0.7 + 2.3 * young - length(float2(u - uk, v))) * ipx + 0.5) * step(0.001, young);
            // Stippled dust in copper: three sets of finer specks that drift off the path as they age.
            float dust = 0.0;
            for (int layer = 0; layer < 3; layer++) {
                const float gap = 5.0 + 2.0 * float(layer);
                const float k2 = floor(u / gap);
                const uint hk = weave(uint(int(k2)), uint(int(floor(float(h2 >> 22) + 0.5)) + layer * 57));
                const float uk2 = (k2 + 0.2 + 0.6 * low_of(hk)) * gap;
                const float age = (uh - uk2) / METEOR_SPEED;
                const float vk = (high_of(hk) - 0.5) * 2.0 * (3.0 + 18.0 * sat(age / 7.0));
                dust = max(dust, sat((0.9 + 0.7 * fract(low_of(hk) * 9.1) - length(float2(u - uk2, v - vk))) * ipx + 0.5) * step(0.0, age) * sat(1.0 - age / 7.0) * step(0.0, u));
            }
            const float copper = dust * 0.85 * life;
            const float dark = max(head, max(wake * 0.7, dots * 0.9)) * life;
            color = over_(float4(mix(k.copper * copper, k.star, dark), copper + dark - copper * dark), color);
        }
    }
    return float4(color.rgb, 1.0);
}
