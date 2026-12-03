// Semicolony. A one-bit specimen sheet on which the punctuation of code lives as small creatures: brace jellies, semicolon tadpoles, arrow darters, tilde eels, plus-sign stars, pipe ferns,
// at-sign snails, question-mark seahorses, colon fry and, rarely, a crowned queen. Three passes: where the loupes of the pointers have rested (a loupe takes a patch of the sheet into focus,
// where each creature grows to twice its size and takes its colour), the sheet drawn small (one texel for each art pixel, 4 points wide), and the picture, which lays the sheet's ink over the paper.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's; the creatures are drawn pixel by pixel from whole-number rows, as small pictures are.

constant float ART = 4.0;        // points in one art pixel
constant float OPENING = 147.0;  // the clock begins here, at a moment whose first frame is well composed (the still picture is that frame)

// Eight whole numbers of a stirred pair, as in the bits of a word: `shares(h, k)` is the eight bits from bit k up as a number 0 up to 1.
inline uint stir_pair(int a, int b) {
    uint h = uint(a) * 3471823u + uint(b) * 5908417u + 733u;
    h ^= h >> 17;
    h *= 93827461u;
    h ^= h >> 11;
    h *= 2753197u;
    h ^= h >> 14;
    return h;
}
inline float share(uint h, uint shift) { return float((h >> shift) & 255u) / 256.0; }
// 1 where a whole number is another, 1 where it lies from `low` to `high`.
inline float same(float x, float y) { return step(abs(x - y), 0.25); }
inline float within(float x, float low, float high) { return step(low - 0.25, x) * step(x, high + 0.25); }
// A remainder that is never below nothing, as a ruler's is.
inline float wrap(float x, float y) { return x - y * floor(x / y); }
// Where a creature that grows is looked at: a creature drawn at twice its size spends two art pixels on each of its own.
inline float cut(float distance, float grown) { return floor(distance / (1.0 + grown)); }
constant uint SHELL_ROWS[6] = { 30u, 33u, 45u, 41u, 57u, 62u };
constant uint HORSE_ROWS[8] = { 8u, 24u, 8u, 16u, 32u, 35u, 18u, 12u };
// The rows of a small picture that are held as whole numbers: 1 where bit `column` of the row's number is set.
inline float bit(uint row, float column) { return float((row >> uint(column)) & 1u); }

// What the sheet holds at one art pixel while the creatures are laid on it.
struct Ink {
    float ink;     // 1 for ink that shows always; the most of what the creatures put here
    float kind;    // which creature's ink it is, 0 to 7: what colour it takes in focus
    float tinted;  // 1 where the creature is drawn in focus, which colours it all over
    float hidden;  // life that shows only where the sheet is in focus
};
inline void lay(thread Ink& s, float on, float id, float grown) {
    s.ink = max(s.ink, on);
    s.kind = mix(s.kind, id, on);
    s.tinted = mix(s.tinted, grown, on);
}

// Which texel of a small picture holds the place `up` (in points, upward). The art pixels are exactly 4 points square and counted from the foot of the sheet, so the top row may be cut short.
inline uint2 texel_at(texture2d<float> t, float2 up) {
    const int cols = int(t.get_width());
    const int rows = int(t.get_height());
    const int x = clamp(int(floor(up.x / ART)), 0, cols - 1);
    const int y = clamp(int(floor(up.y / ART)), 0, rows - 1);
    return uint2(uint(x), uint(rows - 1 - y));
}

// Whether the place `at` (in points, upward) lies in a loupe's focus.
inline float focused(texture2d<float> dwell, constant Frame& f, float2 at) {
    return step(0.5, dwell.read(texel_at(dwell, at)).g);
}

// ---- where the loupes have rested ----------------------------------------------------------------------------------------------------------------------------------------
// Red keeps how long each art pixel has lain under a loupe lately, green whether it is in focus, blue how much of a loupe's rim it carries in this frame. A spot comes into focus after about
// a third of a second under glass and leaves it about four tenths of a second after the glass has gone, so the focus never switches a spot more than three times a second.
fragment float4 fs_semicolony_dwell(SCENE_ARGS) {
    const float2 res = float2(s0.get_width(), s0.get_height());
    const float2 spot = float2(in.pos.x, res.y - in.pos.y);
    float under = 0.0;
    float rim = 0.0;
    for (uint i = 0; i < f.count; i++) {
        const Pointer hand = f.pointers[i];
        // A loupe opens as its pointer arrives. After a hover leaves it lingers and then closes; after a press lifts it closes within a fifth of a second.
        const float open = clamp(hand.age * 3.3, 0.0, 1.0) * (1.0 - smoothstep(0.35 * (1.0 - hand.down), 1.0 - 0.8 * hand.down, hand.gone));
        const float2 off = spot - hand.at / ART;
        const float away = length(off);
        // The disc opens from nothing and closes to nothing; at rest its radius is 22 art pixels (88 points).
        const float reach = 22.0 * (1.0 - (1.0 - open) * (1.0 - open));
        under = max(under, step(away, reach) * step(0.02, open));
        // The rim: a ring one art pixel wide of beads, two on and two off, that step round it, and four ticks that point in at the middle and are longer while the pointer is pressed.
        const float along = abs(off.x) > abs(off.y) ? floor(spot.y) * sign(off.x) : -floor(spot.x) * sign(off.y);
        const float ring = step(abs(away - reach + 0.5), 0.5) * step(wrap(along + floor(f.time * 2.5), 4.0), 1.5);
        const float ticks = max(same(floor(off.x), 0.0), same(floor(off.y), 0.0)) * step(reach - 4.0 - 3.0 * hand.down, away) * step(away, reach);
        rim = max(rim, max(ring, ticks) * open);
    }
    const float4 was = s0.read(uint2(in.pos.xy));
    // The count runs fast below three tenths and above seven and slowly between them: 0.32 s to climb the middle, 0.4 s to fall.
    const float climbed = was.r < 0.295 ? min(0.302, was.r + f.dt * 6.0) : (was.r < 0.695 ? min(0.702, was.r + f.dt * 1.25) : min(1.0, was.r + f.dt * 6.0));
    const float fallen = was.r > 0.71 ? max(0.702, was.r - f.dt * 6.0) : (was.r > 0.31 ? max(0.302, was.r - f.dt) : max(0.0, was.r - f.dt * 6.0));
    const float filled = under > 0.5 ? climbed : fallen;
    // Focus comes on at the top of the middle and goes at the bottom, and keeps its last answer in between.
    const float focus = filled >= 0.7 ? 1.0 : (filled <= 0.305 ? 0.0 : step(0.5, was.g));
    return float4(filled, focus, rim, 1.0);
}

// ---- the creatures -------------------------------------------------------------------------------------------------------------------------------------------------------------
struct Sheet {
    float now;
    float qx;
    float qy;
    float2 at;
    float2 size;
    float2 res;
};

// Brace jellies rise in the gutters, opening and closing.
inline void jellies(thread Ink& s, thread const Sheet& g, constant Frame& f, texture2d<float> dwell) {
    const float lane = floor(g.at.x / 168.0 + 0.5);
    const uint lane_word = stir_pair(int(lane), 7);
    const float rise = g.now * (5.0 + 4.0 * share(lane_word, 0u)) + 470.0 * share(lane_word, 8u);
    const float cell = floor((g.at.y - rise) / 470.0);
    const uint h = stir_pair(int(lane), int(cell) + 288);
    const float beat = g.now / (2.4 + share(h, 0u)) + share(h, 8u);
    const float swell = sin(6.2832 * beat);
    const float cx = lane * 168.0 + 3.0 * sin(g.now * 0.31 + 6.0 * share(h, 16u));
    const float cy = (cell + 0.3 + 0.4 * share(h, 16u)) * 470.0 + rise + 3.0 * sin(6.2832 * beat - 1.2);
    const float grown = focused(dwell, f, float2(cx, cy + 20.0));
    const float lx = cut(g.qx - floor(cx / ART), grown) + 0.5;
    const float ly = cut(g.qy - floor(cy / ART), grown);
    const float half_wide = floor(2.2 + 1.2 * swell);
    const float col = abs(lx) - 0.5 - half_wide;
    const float row = min(ly, 10.0 - ly);
    // The brace is six rows of four, drawn once and mirrored top to bottom and left to right.
    const uint rows = 3u | (4u << 4) | (4u << 8) | (4u << 12) | (4u << 16) | (8u << 20);
    float body = 0.0;
    if (col >= 0.0 && col < 4.0 && row >= 0.0) { body = bit(rows, row * 4.0 + col); }
    const float blink = step(fract(g.now * 0.23 + share(h, 24u)), 0.95);
    const float eyes = same(ly, 5.0) * (same(abs(lx), 1.5) * step(1.5, half_wide) * blink + same(abs(lx), 0.5) * step(half_wide, 1.5));
    // Three dotted strands trail below and sway.
    const float depth = -1.0 - ly;
    const float sway = floor(sin(g.now * 1.6 + depth * 0.7 + 6.0 * share(h, 24u)) * depth * 0.22 + 0.5);
    const float sx = lx - 0.5 - sway;
    const float strand = within(depth, 1.0, 7.0 - 2.0 * step(1.0, abs(sx))) * same(fract(depth * 0.5), 0.5) * (same(sx, 0.0) + same(abs(sx), 3.0));
    // Two bubbles leave on each beat.
    float fizz = 0.0;
    for (int k = 0; k < 2; k++) {
        const float side = k == 0 ? -1.0 : 1.0;
        const float u = fract(beat + 0.25 * side);
        const float far = abs(ly - 12.0 - floor(u * 18.0)) + abs(lx - 0.5 - side * 2.0 - floor(sin(u * 9.0 + side) + 0.5));
        fizz = max(fizz, same(far, 0.0) * step(u, 0.8) + same(far, 1.0) * step(0.8, u) * step(u, 0.88));
    }
    const float edge = lane * 168.0;
    const float alive = step(share(h, 4u), 0.02 + 1.25 * abs(edge / g.size.x - 0.5)) * step(40.0, edge) * step(edge, g.size.x - 40.0);
    lay(s, body * alive, 1.0, grown);
    lay(s, eyes * alive, 0.0, grown);
    lay(s, strand * alive, 6.0, grown);
    lay(s, fizz * alive, 6.0, grown);
}

// Semicolon tadpoles climb on a slant in loose schools, tails wriggling.
inline void tadpoles(thread Ink& s, thread const Sheet& g, constant Frame& f, texture2d<float> dwell) {
    const float u = g.at.x * 0.6 + g.at.y * 0.8;
    const float v = g.at.x * 0.8 - g.at.y * 0.6;
    const float lane = floor(v / 250.0);
    const uint lane_word = stir_pair(int(lane), 91);
    const float run = g.now * (9.0 + 5.0 * share(lane_word, 0u)) + 560.0 * share(lane_word, 8u);
    const float cell = floor((u - run) / 560.0);
    const uint h = stir_pair(int(lane), int(cell) + 323);
    const float uc = (cell + 0.35 + 0.3 * share(h, 4u)) * 560.0 + run;
    const float vc = (lane + 0.3 + 0.4 * share(h, 0u)) * 250.0;
    const float sx = 0.6 * uc + 0.8 * vc;
    const float sy = 0.8 * uc - 0.6 * vc;
    const float alive = step(share(h, 8u), 0.4);
    const float count = 2.0 + floor(share(h, 16u) * 2.99);
    const float2 offsets[4] = { float2(0.0, 0.0), float2(-28.0, -20.0), float2(22.0, -34.0), float2(-6.0, -56.0) };
    for (int i = 0; i < 4; i++) {
        const float phase = share(h, 24u) * 6.0 + float(i) * 1.9;
        const float cx = sx + offsets[i].x + 4.0 * sin(g.now * 0.7 + phase);
        const float cy = sy + offsets[i].y + 3.0 * sin(g.now * 0.9 + phase * 1.3);
        const float grown = focused(dwell, f, float2(cx + 4.0, cy + 16.0));
        const float lx = cut(g.qx - floor(cx / ART), grown);
        const float ly = cut(g.qy - floor(cy / ART), grown);
        const float wide = within(lx, 0.0, 1.0);
        const float d = 3.0 - ly;
        const float tail_x = floor(1.0 - 0.34 * d + 0.45 * d * sin(g.now * 3.4 + phase - d * 1.1) + 0.5);
        const float tail = within(ly, 0.0, 2.0) * same(lx, tail_x);
        const float body = max(wide * (within(ly, 6.0, 7.0) + within(ly, 3.0, 4.0)), tail);
        const float b = fract(g.now * 0.3 + phase);
        const float fizz = same(ly, 10.0 + floor(b * 12.0)) * same(lx, -2.0 - floor(b * 3.0)) * step(b, 0.7);
        const float there = alive * step(float(i), count - 0.5);
        lay(s, body * there, 2.0, grown);
        lay(s, fizz * there, 6.0, grown);
    }
}

// Arrow darters cross the sheet in darts and rests, stretching while they dart.
inline void darters(thread Ink& s, thread const Sheet& g, constant Frame& f, texture2d<float> dwell) {
    const float lane = floor(g.at.y / 189.0);
    const uint lane_word = stir_pair(int(lane), 17);
    const float dir = share(lane_word, 0u) < 0.5 ? -1.0 : 1.0;
    const float beat = g.now / 3.4 + share(lane_word, 8u);
    const float phase = fract(beat);
    const float slow = 1.0 - min(phase / 0.38, 1.0);
    const float run = dir * 96.0 * (floor(beat) + 1.0 - slow * slow * slow) + 700.0 * share(lane_word, 16u);
    const float cell = floor((g.at.x - run) / 700.0);
    const uint h = stir_pair(int(cell), int(lane) + 500);
    const float cx = (cell + 0.3 + 0.4 * share(h, 0u)) * 700.0 + run;
    const float cy = (lane + 0.5) * 189.0;
    const float grown = focused(dwell, f, float2(cx - dir * 12.0, cy));
    const float lx = cut((g.qx - floor(cx / ART)) * dir, grown);
    const float ry = cut(g.qy - floor(cy / ART), grown);
    const float ly = abs(ry);
    const float fast = step(phase, 0.22);
    const float fat = step(0.5, share(h, 16u));
    const float head = same(lx + ly, 0.0) * step(ly, 2.25 + fat);
    const float len = 5.0 + fat + 3.0 * fast;
    const float on_shaft = same(ly, fat);
    const float shaft = on_shaft * within(lx, -len, -1.0 - fat);
    const float flick = step(0.5, fract(g.now * 0.9 + share(h, 4u))) * (1.0 - fast);
    const float fin = same(lx, -len - 1.0) * same(ly, fat + 1.0) + flick * same(lx, -len - 2.0) * same(ly, fat + 2.0);
    const float streak = fast * on_shaft * (within(lx, -len - 5.0, -len - 4.0) + same(lx, -len - 8.0));
    const float b = fract(g.now * 0.37 + share(h, 4u));
    const float fizz = same(ry, 3.0 + floor(b * 11.0)) * same(lx, -len - floor(b * 5.0)) * step(b, 0.7);
    const float alive = step(share(h, 24u), 0.55) * step(0.3, share(lane_word, 24u));
    lay(s, max(max(head, fin), max(shaft, streak)) * alive, 3.0, grown);
    lay(s, fizz * alive, 6.0, grown);
}

// Tilde eels: a slow travelling wave of pixels, on the baselines the arrows leave free.
inline void eels(thread Ink& s, thread const Sheet& g, constant Frame& f, texture2d<float> dwell) {
    const float lane = floor(g.at.y / 189.0);
    const uint lane_word = stir_pair(int(lane), 17);
    const float dir = share(lane_word, 0u) < 0.5 ? 1.0 : -1.0;
    const float run = dir * g.now * (5.0 + 3.0 * share(lane_word, 8u)) + 1100.0 * share(lane_word, 16u);
    const float cell = floor((g.at.x - run) / 1100.0);
    const uint h = stir_pair(int(cell), int(lane) + 700);
    const float cx = (cell + 0.3 + 0.4 * share(h, 0u)) * 1100.0 + run;
    const float cy = (lane + 0.5) * 189.0;
    const float grown = focused(dwell, f, float2(cx - dir * 30.0, cy));
    const float lx = cut((g.qx - floor(cx / ART)) * dir, grown);
    const float ly = cut(g.qy - floor(cy / ART), grown);
    const float wave = floor(1.45 * sin(lx * 0.62 + g.now * 2.2 + 6.0 * share(h, 16u)) + 0.5);
    const float body = same(ly, wave) * within(lx, -15.0, 0.0);
    const float head = same(ly, wave + 1.0) * within(lx, -1.0, 0.0);
    const float alive = step(share(h, 24u), 0.6) * step(share(lane_word, 24u), 0.3);
    const float b = fract(g.now * 0.33 + share(h, 4u));
    const float fizz = same(ly, 4.0 + floor(b * 9.0)) * same(lx, 1.0 - floor(b * 4.0)) * step(b, 0.7);
    lay(s, max(body, head) * alive, 4.0, grown);
    lay(s, fizz * alive, 6.0, grown);
}

// Plus-sign stars sit on the register crosses and turn to a times sign and back, with a sparkle at each turn.
inline void stars(thread Ink& s, thread const Sheet& g, constant Frame& f, texture2d<float> dwell) {
    const float cxi = floor(g.at.x / 168.0);
    const float cyi = floor(g.at.y / 189.0);
    const uint h = stir_pair(int(cxi), int(cyi) + 929);
    const float cx = (cxi + 0.5) * 168.0;
    const float cy = (cyi + 0.5) * 189.0;
    const float grown = focused(dwell, f, float2(cx, cy));
    const float lx = abs(cut(g.qx - floor(cx / ART), grown));
    const float ly = abs(cut(g.qy - floor(cy / ART), grown));
    const float turn = step(0.5, fract(g.now * 0.17 + share(h, 16u)));
    const float far = max(lx, ly);
    const float plus = same(min(lx, ly), 0.0);
    const float cross = same(lx, ly);
    const float spark = step(fract(2.0 * (g.now * 0.17 + share(h, 16u))), 0.1);
    const float on = mix(plus, cross, turn) * (step(far, 2.25) + spark * same(far, 4.0));
    lay(s, min(on, 1.0) * step(share(h, 0u), 0.1), 5.0, grown);
}

// Loose bubbles: single pixels rising everywhere, slowly.
inline void bubbles(thread Ink& s, thread const Sheet& g) {
    const float lane = floor(g.at.x / 84.0);
    const uint lane_word = stir_pair(int(lane), 29);
    const float rise = g.now * (4.0 + 5.0 * share(lane_word, 0u)) + 90.0 * share(lane_word, 8u);
    const float cell = floor((g.at.y - rise) / 90.0);
    const uint h = stir_pair(int(lane), int(cell) + 1300);
    const float cx = (lane + 0.15 + 0.7 * share(h, 0u)) * 84.0 + 3.0 * sin(g.now * 0.8 + 6.0 * share(h, 8u));
    const float cy = (cell + 0.5) * 90.0 + rise;
    lay(s, same(g.qx, floor(cx / ART)) * same(g.qy, floor(cy / ART)) * step(share(h, 16u), 0.24), 6.0, 0.0);
}

// Pipe sea fern grows from the ruler at the foot of the sheet, taller toward the sheet's edges, and sways.
inline void ferns(thread Ink& s, thread const Sheet& g) {
    const float lane = floor(g.at.x / 28.0);
    const uint h = stir_pair(int(lane), 2100);
    const float edge = abs((lane + 0.5) * 28.0 / g.size.x - 0.5) * 2.0;
    const float tall = floor((4.0 + 20.0 * share(h, 0u)) * (0.3 + 0.7 * edge * edge));
    const float up = g.qy - 3.0;
    const float lean = floor(sin(g.now * 0.7 + 6.0 * share(h, 8u) + up * 0.16) * up * 0.09 + 0.5);
    const float lx = g.qx - floor(((lane + 0.5) * 28.0 + 6.0 * (share(h, 16u) - 0.5)) / ART) - lean;
    // Stacked pipes: three pixels of stalk, one of gap, and a loose tip.
    const float joint = same(wrap(up, 4.0), 3.0);
    const float bud = joint * same(lx, wrap(up, 8.0) < 4.0 ? 1.0 : -1.0) * within(up, 3.0, tall - 1.0);
    const float stalk = same(lx, 0.0) * within(up, 0.0, tall) * (1.0 - joint) + same(lx, 0.0) * same(up, tall + 2.0) + bud;
    lay(s, min(stalk, 1.0) * step(share(h, 24u), 0.25 + 0.45 * edge), 4.0, 0.0);
}

// At-sign snails creep along the ruler, feelers waving, three dots of trail behind.
inline void snails(thread Ink& s, thread const Sheet& g, constant Frame& f, texture2d<float> dwell) {
    const float run = g.now * 2.2;
    const float cell = floor((g.at.x - run) / 540.0);
    const uint h = stir_pair(int(cell), 2469);
    const float cx = (cell + 0.2 + 0.6 * share(h, 0u)) * 540.0 + run;
    const float grown = focused(dwell, f, float2(cx, 24.0));
    const float lx = cut(floor(cx / ART) - g.qx, grown) + 4.0;
    const float ly = cut(g.qy - 3.0, grown);
    // The shell is six rows of six; then come the foot and the head.
    float shell = 0.0;
    if (lx >= 0.0 && lx < 6.0 && ly >= 0.0 && ly < 6.0) { shell = bit(SHELL_ROWS[5 - int(ly)], lx); }
    const float foot = same(ly, 0.0) * within(lx, -4.0, -1.0) + same(ly, 1.0) * same(lx, -4.0);
    const float wave = step(0.5, fract(g.now * 0.9 + share(h, 8u)));
    const float feelers = same(lx, -5.0) * same(ly, 2.0 + wave) + same(lx, -3.0) * same(ly, 3.0 - wave);
    const float trail = same(ly, 0.0) * within(lx, 8.0, 12.0) * same(wrap(lx, 2.0), 0.0);
    lay(s, min(shell + foot + feelers + trail, 1.0) * step(share(h, 16u), 0.6), 7.0, grown);
}

// Question-mark seahorses hang in the lower water, bobbing, a fin flickering at the back.
inline void seahorses(thread Ink& s, thread const Sheet& g, constant Frame& f, texture2d<float> dwell) {
    const float cxi = floor(g.at.x / 216.0);
    const uint h = stir_pair(int(cxi), 2520);
    const float edge = abs((cxi + 0.5) * 216.0 / g.size.x - 0.5) * 2.0;
    const float cx = (cxi + 0.25 + 0.5 * share(h, 0u)) * 216.0 + 3.0 * sin(g.now * 0.4 + 6.0 * share(h, 8u));
    const float cy = 70.0 + 150.0 * share(h, 16u) + 7.0 * sin(g.now * 0.9 + 6.0 * share(h, 8u));
    const float grown = focused(dwell, f, float2(cx + 12.0, cy + 20.0));
    const float lx = cut(g.qx - floor(cx / ART), grown);
    const float ly = cut(g.qy - floor(cy / ART), grown);
    // A question mark drawn as a seahorse: crest, snout, long neck, belly. Eight rows of six, never mirrored, so that it stays a question mark.
    float body = 0.0;
    if (lx >= 0.0 && lx < 6.0 && ly >= 2.0 && ly < 10.0) { body = bit(HORSE_ROWS[int(ly) - 2], lx); }
    // Its dot is a curled tail tip that flicks, and a fin flickers behind the neck.
    const float flick = step(0.5, fract(g.now * 0.45 + share(h, 8u)));
    const float tail = same(ly, 0.0) * within(lx, 2.0 + flick, 3.0 + flick);
    const float fin = same(lx, 6.0) * same(ly, 5.0 + step(0.5, fract(g.now * 0.9 + share(h, 8u))));
    const float b = fract(g.now * 0.28 + share(h, 24u));
    const float fizz = same(lx, -2.0 - floor(b * 2.0)) * same(ly, 9.0 + floor(b * 12.0)) * step(b, 0.75);
    const float alive = step(share(h, 12u), 0.15 + 0.6 * edge);
    lay(s, min(body + tail + fin, 1.0) * alive, 3.0, grown);
    lay(s, fizz * alive, 6.0, grown);
}

// Plankton: small swarms of single pixels, each mote circling its own spot in the swarm.
inline void plankton(thread Ink& s, thread const Sheet& g) {
    const float lane = floor(g.at.y / 270.0);
    const uint lane_word = stir_pair(int(lane), 2700);
    const float run = g.now * (2.0 + 3.0 * share(lane_word, 0u)) * (share(lane_word, 4u) < 0.5 ? -1.0 : 1.0) + 400.0 * share(lane_word, 8u);
    const float cell = floor((g.at.x - run) / 400.0);
    const uint h = stir_pair(int(cell), int(lane) + 2800);
    const float cx = (cell + 0.3 + 0.4 * share(h, 0u)) * 400.0 + run;
    const float cy = (lane + 0.3 + 0.4 * share(h, 8u)) * 270.0 + 10.0 * sin(g.now * 0.23 + 6.0 * share(h, 16u));
    // Each swarm has the same loose shape, flipped and scaled.
    const float spread = (share(h, 4u) < 0.5 ? -1.0 : 1.0) * (0.7 + 0.5 * share(h, 12u));
    float motes = 0.0;
    for (int i = 0; i < 9; i++) {
        const float swing = g.now * (0.9 - 0.06 * float(i)) + float(i) * 2.4 + 6.0 * share(h, 16u);
        const float mx = cx + spread * 30.0 * sin(float(i) * 2.4) + 6.0 * sin(swing + 1.571);
        const float my = cy + spread * 20.0 * sin(float(i) * 1.7 + 2.0) + 5.0 * sin(swing);
        motes = max(motes, same(g.qx, floor(mx / ART)) * same(g.qy, floor(my / ART)));
    }
    lay(s, motes * step(share(h, 24u), 0.55), 6.0, 0.0);
}

// Colon fry: shoals of small colons in a loose wavering line.
inline void fry(thread Ink& s, thread const Sheet& g) {
    const float lane = floor(g.at.y / 236.0);
    const uint lane_word = stir_pair(int(lane), 3100);
    const float dir = share(lane_word, 0u) < 0.5 ? -1.0 : 1.0;
    const float run = dir * g.now * (7.0 + 3.0 * share(lane_word, 8u)) + 700.0 * share(lane_word, 16u);
    const float cell = floor((g.at.x - run) / 700.0);
    const uint h = stir_pair(int(cell), int(lane) + 3200);
    const float cx = (cell + 0.3 + 0.4 * share(h, 0u)) * 700.0 + run;
    const float cy = (lane + 0.5) * 236.0 + 60.0 * (share(h, 8u) - 0.5);
    float shoal = 0.0;
    for (int i = 0; i < 7; i++) {
        const float fx = cx - dir * float(i) * 14.0;
        const float fy = cy + 7.0 * sin(g.now * 1.3 + float(i) * 0.8 + 6.0 * share(h, 16u)) + 5.0 * wrap(float(i), 2.0);
        const float ly = g.qy - floor(fy / ART);
        shoal = max(shoal, same(g.qx, floor(fx / ART)) * (same(ly, 0.0) + same(ly, 2.0)));
    }
    lay(s, shoal * step(share(h, 24u), 0.5), 2.0, 0.0);
}

// The queen: a semicolon set at a larger size and crowned, climbing slowly on the same slant as the schools. Queens are rare: the sheet seldom holds more than one.
inline void queen(thread Ink& s, thread const Sheet& g) {
    const float u = g.at.x * 0.6 + g.at.y * 0.8;
    const float v = g.at.x * 0.8 - g.at.y * 0.6;
    const float lane = floor(v / 520.0);
    const float run = g.now * 6.0 + 4000.0 * share(stir_pair(int(lane), 4355), 8u);
    const float cell = floor((u - run) / 4000.0);
    const uint h = stir_pair(int(lane), int(cell) + 4200);
    const float uc = (cell + 0.5) * 4000.0 + run;
    const float vc = (lane + 0.3 + 0.4 * share(h, 0u)) * 520.0;
    const float lx = g.qx - floor((0.6 * uc + 0.8 * vc + 5.0 * sin(g.now * 0.5)) / ART);
    const float ly = g.qy - floor((0.8 * uc - 0.6 * vc) / ART);
    // Head and body are two rings with a row between them; the head has an eye.
    const float rings = step(abs(length(float2(lx - 4.0, ly - 19.0)) - 3.0), 0.55) + step(abs(length(float2(lx - 4.0, ly - 11.0)) - 3.0), 0.55);
    const float eye = same(lx, 5.0) * same(ly, 20.0);
    // The tail is two pixels thick and waves more toward its tip.
    const float d = 8.0 - ly;
    const float tail_x = floor(4.0 - 0.3 * d + 0.3 * d * sin(g.now * 2.4 - d * 0.6) + 0.5);
    const float tail = within(ly, 0.0, 7.0) * within(lx - tail_x, 0.0, 1.0);
    const float crown = same(ly, 23.0) * within(lx, 2.0, 6.0) + same(ly, 24.0) * within(lx, 2.0, 6.0) * same(wrap(lx, 2.0), 0.0);
    const float b = fract(g.now * 0.25 + share(h, 8u));
    const float fizz = same(lx, -2.0 - floor(b * 3.0)) * same(ly, 24.0 + floor(b * 14.0)) * step(b, 0.75);
    const float alive = step(share(h, 16u), 0.8);
    lay(s, min(rings + eye + tail, 1.0) * alive, 2.0, 0.0);
    lay(s, min(crown, 1.0) * alive, 1.0, 0.0);
    lay(s, fizz * alive, 6.0, 0.0);
}

// Caret moths: small life seen only where the sheet is in focus, one to each patch of the sheet, so that a loupe seldom finds none. Each flaps between a caret and its upside-down and wanders its
// patch, drawn at twice its size.
inline float moths(thread const Sheet& g) {
    const float cxi = floor(g.at.x / 100.0);
    const float cyi = floor(g.at.y / 100.0);
    const uint h = stir_pair(int(cxi), int(cyi) + 5100);
    const float cx = (cxi + 0.5) * 100.0 + 30.0 * sin(g.now * 0.21 + 6.0 * share(h, 0u));
    const float cy = (cyi + 0.5) * 100.0 + 30.0 * sin(g.now * 0.17 + 6.0 * share(h, 8u));
    const float lx = cut(g.qx - floor(cx / ART), 1.0);
    const float ly = cut(g.qy - floor(cy / ART), 1.0);
    const float flap = step(0.5, fract(g.now * 0.8 + share(h, 16u)));
    return within(ly, 0.0, 1.0) * same(abs(lx), mix(1.0 - ly, ly, flap));
}

// A press sends a ring of eight bubbles outward from the pointer; they slow, and pop.
inline float burst(thread const Sheet& g, constant Frame& f) {
    float lit = 0.0;
    for (uint i = 0; i < f.count; i++) {
        const Pointer hand = f.pointers[i];
        const float reach = 5.0 + 22.0 * (1.0 - exp(-2.2 * hand.age));
        const float2 from = hand.at / ART;
        const float live = hand.down * step(hand.age, 1.0);
        // Each bubble keeps to its own eighth of the circle, so only the one on this side needs looking at.
        const float i8 = wrap(floor(atan2(g.qy + 0.5 - from.y, g.qx + 0.5 - from.x) / 0.7854 + 0.5), 8.0);
        const float turn = i8 * 0.7854 + 0.3 * sin(i8 * 5.1);
        const float out = reach * (1.0 + 0.14 * sin(i8 * 3.3));
        const float far = abs(g.qx - floor(from.x + out * sin(turn + 1.571))) + abs(g.qy - floor(from.y + out * sin(turn)));
        lit = max(lit, live * (same(far, 0.0) * step(hand.age, 0.85) + same(far, 1.0) * step(0.85, hand.age)));
    }
    return lit;
}

// ---- the sheet drawn small -----------------------------------------------------------------------------------------------------------------------------------------------
// Red holds ink (a half for ink that shows only in focus), green which creature the ink belongs to (an eighth for each), blue the sheet's faint printing and alpha whether the creature is drawn in focus.
fragment float4 fs_semicolony_art(SCENE_ARGS) {
    Sheet g;
    // The clock begins at the well composed moment; the still picture is that very frame.
    g.now = f.time + OPENING;
    g.res = float2(s0.get_width(), s0.get_height());
    g.qx = floor(in.pos.x);
    g.qy = g.res.y - 1.0 - floor(in.pos.y);
    g.at = float2(g.qx + 0.5, g.qy + 0.5) * ART;
    g.size = f.size;

    Ink s = { 0.0, 0.0, 0.0, 0.0 };
    jellies(s, g, f, s0);
    tadpoles(s, g, f, s0);
    darters(s, g, f, s0);
    eels(s, g, f, s0);
    stars(s, g, f, s0);
    bubbles(s, g);
    ferns(s, g);
    snails(s, g, f, s0);
    seahorses(s, g, f, s0);
    plankton(s, g);
    fry(s, g);
    queen(s, g);
    s.hidden = moths(g);
    lay(s, burst(g, f), 6.0, 0.0);

    // The sheet's printing: dotted gutter rules, dotted baselines, a register cross in each column, a tally on each baseline.
    const float gx = floor(abs(g.at.x - floor(g.at.x / 168.0 + 0.5) * 168.0) / ART) - floor(36.0 / ART);
    const float gy = g.qy - floor((floor(g.at.y / 189.0) + 0.5) * 189.0 / ART);
    const float dotted = same(fract((g.qx + g.qy) * 0.5), 0.0);
    const float rule = min(same(gx, 0.0) * dotted + same(gy, 0.0) * dotted * same(fract(g.qx * 0.25), 0.0), 1.0);
    const float ux = g.qx - floor((floor(g.at.x / 168.0) + 0.5) * 168.0 / ART);
    const float cross = step(abs(ux), 1.25) * step(abs(gy), 1.25) * max(same(ux, 0.0), same(gy, 0.0));
    const float tally_count = wrap(floor(g.at.y / 189.0), 5.0) + 1.0;
    const float tally = within(g.qx, 3.0, 1.0 + 2.0 * tally_count) * same(fract(g.qx * 0.5), 0.5) * within(gy, 2.0, 4.0);
    // The foot of the sheet is a ruler: a line, a tick every third pixel, a longer one every fifteenth.
    const float ruler = same(g.qy, 2.0) + same(wrap(g.qx, 3.0), 0.0) * within(g.qy, 0.0, 1.0) * step(1.0, g.qy + same(wrap(g.qx, 15.0), 0.0));
    // Above the ruler lies a little silt, shaded the one-bit way: an ordered scatter of dots that thins as it rises.
    const float silt = within(g.qy, 3.0, 12.0) * step(wrap(g.qx * 5.0 + g.qy * 3.0, 8.0) + 0.5, 7.0 - 0.75 * g.qy) * 0.5;
    // Nothing swims over the ruler. Full ink is seen always; half ink is the life that only a place in focus shows.
    const float open = step(2.5, g.qy);
    const float veiled = s.hidden * (1.0 - s.ink) * open;
    return float4(s.ink * open + 0.5 * veiled, mix(s.kind, 5.0, veiled) / 8.0, max(max(0.5 * rule, silt), max(max(cross, tally), min(ruler, 1.0))), s.tinted);
}

// ---- the picture ---------------------------------------------------------------------------------------------------------------------------------------------------------------
fragment float4 fs_semicolony(SCENE_ARGS) {
    // Where this pixel is on the sheet, in points counted upward from its foot, and the art pixel that holds it.
    const float2 up = pos_up(in, f);
    const uint2 cell = texel_at(s1, up);
    const float2 spot = up / ART;
    const float4 lens = s0.read(cell);
    const float glass = step(0.5, lens.g);
    const float rim = lens.b;
    const float4 seen = s1.read(cell);
    // Full ink shows everywhere; half ink is the life that only a place in focus shows.
    const float ink = seen.r > 0.75 ? 1.0 : (seen.r > 0.25 ? glass : 0.0);
    const float kind = floor(seen.g * 8.0 + 0.5);
    const float print = seen.b;

    // The palette follows the paper of the still picture, read just off the sheet's middle (22 of the picture's units right of its centre and 24 above, in a window of 1512 by 945).
    const float3 paper = still_at(still, f, float2(0.5146, 0.5254) * f.size);
    const float day = step(0.4, dot(paper, float3(0.3, 0.6, 0.1)));
    const float3 ink_tone = mix(float3(0.66, 0.69, 0.76), float3(0.3, 0.32, 0.4), day);
    // In focus each creature takes the colour of a part of speech.
    float3 hue = ink_tone;
    if (kind > 0.5) { hue = mix(float3(0.9, 0.76, 0.42), float3(0.6, 0.42, 0.04), day); }
    if (kind > 1.5) { hue = mix(float3(0.93, 0.56, 0.7), float3(0.72, 0.22, 0.42), day); }
    if (kind > 2.5) { hue = mix(float3(0.45, 0.8, 0.88), float3(0.05, 0.45, 0.58), day); }
    if (kind > 3.5) { hue = mix(float3(0.6, 0.84, 0.52), float3(0.22, 0.5, 0.16), day); }
    if (kind > 4.5) { hue = mix(float3(0.74, 0.64, 0.96), float3(0.45, 0.3, 0.75), day); }
    if (kind > 5.5) { hue = mix(float3(0.62, 0.8, 0.95), float3(0.26, 0.42, 0.62), day); }
    if (kind > 6.5) { hue = mix(float3(0.95, 0.62, 0.4), float3(0.72, 0.36, 0.1), day); }
    // Ink is coloured where the sheet is in focus, and all over a creature that is drawn in focus, even where it pokes out.
    const float3 tone = mix(ink_tone, hue, max(glass, step(0.5, seen.a)));

    // In focus the sheet also shows its pixel grid, one faint dot at each art pixel's corner.
    const float grid = glass * step(fract(spot.x), 0.25) * step(fract(spot.y), 0.25);
    // On light paper the loupe's own marks are drawn fainter: a mark that follows the pointer must not change a spot's brightness much.
    const float faint = 0.13 * step(0.25, print) + 0.09 * step(0.75, print) + (0.12 - 0.02 * day) * grid + (0.24 - 0.1 * day) * rim;
    const float3 ground = mix(paper, ink_tone, faint);
    return float4(mix(ground, tone, ink), 1.0);
}
