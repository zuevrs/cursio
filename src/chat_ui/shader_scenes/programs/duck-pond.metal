// Duck Pond. Chunky four-colour pixel art with an ordered dither: rubber ducks and their ducklings on flat dithered water, lily pads, reeds, fish that are only shadows, a dragonfly over each clump of reeds.
// Everything is drawn on a grid of art pixels six points square, so the pixel art is real and not a filter. Four passes run each frame: the flock (eight ducks, a column of three texels each: where it is and how
// fast it goes, which way it faces, what it is after), the pond (a small wave field that ducks and pointers push on), the art (the finished pixel art, one texel an art pixel) and the picture, which lays
// a faint ruled grid over the art, as a display has between its pixels.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's. The small pictures are rows of hex digits, one digit a pixel; positions are counted in art pixels from the lower left.

constant float CELL = 6.0;
constant int DUCKS = 8;

// A duck's kin: whom it follows (-1 for a grown duck, which leads), where its home is as shares of the pond, and a phase that keeps the ducks out of step. Rows 0 to 2 are the grown ducks.
constant float4 KIN[8] = {
    float4(-1.0, 0.183, 0.494, 0.0), float4(-1.0, 0.5, 0.83, 5.03), float4(-1.0, 0.792, 0.587, 2.5), float4(0.0, 0.135, 0.494, 1.3),
    float4(3.0, 0.099, 0.494, 3.3), float4(4.0, 0.063, 0.494, 5.2), float4(2.0, 0.873, 0.582, 0.7), float4(6.0, 0.909, 0.582, 2.9),
};
// Lily pads: the centre as shares of the pond, whether the pad is the small sprite, whether it carries a flower.
constant float4 PADS[6] = {
    float4(0.115, 0.15, 0.0, 1.0), float4(0.2, 0.075, 1.0, 0.0), float4(0.925, 0.88, 0.0, 1.0), float4(0.83, 0.94, 1.0, 0.0), float4(0.95, 0.3, 1.0, 1.0), float4(0.84, 0.11, 0.0, 0.0),
};
// Fish under the surface: the lane each keeps to (a share of the height), how fast it swims, and a phase.
constant float3 FISH[3] = { float3(0.27, 0.031, -0.5), float3(0.74, 0.024, 0.35), float3(0.3, 0.037, 2.6) };
// The dither's thresholds, a tile of four by four in which each next threshold lies as far as it can from those before it.
constant int DITHER[16] = { 8, 0, 10, 2, 6, 14, 5, 13, 11, 3, 9, 1, 4, 12, 7, 15 };

// How a kind of sprite sits in SPRITES: the first row of its first sheet, its width and height, and the half axes of the ring it leaves at the water line.
struct Breed {
    int start;
    int wide;
    int tall;
    float ring_x;
    float ring_y;
};
constant Breed ADULT = { 0, 14, 12, 6.5, 2.0 };
constant Breed CHICK = { 48, 8, 7, 3.5, 1.5 };
// Pads, the flower and the reeds: first row and height (their width is the sheet's).
constant int PAD_BIG = 76, PAD_BIG_TALL = 10;
constant int PAD_SMALL = 86, PAD_SMALL_TALL = 7;
constant int FLOWER = 93, FLOWER_TALL = 3;
constant int REED = 96, REED_TALL = 18;

// Every small picture the pond has, one row a number: the digits of a row are its pixels, leftmost first, 0 for nothing and 1 to 3 for the three inks of the picture (ducks: 1 yellow, 2 accent, 3 the eye; pads:
// 1 pad, 2 plain water; flowers: 1 yellow, 2 accent; reeds: 1 stalk, 3 seed head). The ducks come first, four sheets each (side, front, back, dabbling), then the ducklings, the big pad, the small pad, the flower and the
// reeds. A fish is a row of eighteen bits, leftmost first.
constant ulong SPRITES[114] = {
    0x0000001111000000ul, 0x0000011111100000ul, 0x0000011131100000ul, 0x0000011111122200ul,
    0x0000011111122000ul, 0x1000001111000000ul, 0x1100011111100000ul, 0x1111111111110000ul,
    0x1112111111110000ul, 0x0111222211110000ul, 0x0211111111120000ul, 0x0022222222200000ul,
    0x0000111111000000ul, 0x0001111111100000ul, 0x0001311113100000ul, 0x0001112211100000ul,
    0x0001122221100000ul, 0x0000111111000000ul, 0x0001111111100000ul, 0x0011111111110000ul,
    0x0112111111211000ul, 0x0112111111211000ul, 0x0021111111120000ul, 0x0002222222200000ul,
    0x0000111111000000ul, 0x0001111111100000ul, 0x0001111111100000ul, 0x0001111111100000ul,
    0x0000111111000000ul, 0x0001111111100000ul, 0x0011111111110000ul, 0x0112111111211000ul,
    0x0112112211211000ul, 0x0111221122111000ul, 0x0021111111120000ul, 0x0002222222200000ul,
    0x0000000000000000ul, 0x0000000000000000ul, 0x0000001100000000ul, 0x0000011110000000ul,
    0x0000111111000000ul, 0x0001111111100000ul, 0x0001111111100000ul, 0x0001111111100000ul,
    0x0220111111022000ul, 0x0022111111220000ul, 0x0002111111200000ul, 0x0000222222000000ul,
    0x0001110000000000ul, 0x0001312200000000ul, 0x0001110000000000ul, 0x1011110000000000ul,
    0x1111110000000000ul, 0x0111110000000000ul, 0x0022220000000000ul, 0x0011110000000000ul,
    0x0031130000000000ul, 0x0012210000000000ul, 0x0111111000000000ul, 0x0111111000000000ul,
    0x0011110000000000ul, 0x0002200000000000ul, 0x0011110000000000ul, 0x0011110000000000ul,
    0x0011110000000000ul, 0x0111111000000000ul, 0x0112211000000000ul, 0x0011110000000000ul,
    0x0002200000000000ul, 0x0000000000000000ul, 0x0001100000000000ul, 0x0011110000000000ul,
    0x0011110000000000ul, 0x2011110200000000ul, 0x0211112000000000ul, 0x0022220000000000ul,
    0x0000222222220000ul, 0x0022111111112200ul, 0x0211111111111120ul, 0x2111111111111112ul,
    0x2111111211111112ul, 0x2111122111111112ul, 0x2112211111111112ul, 0x0221111111111120ul,
    0x0022111111112200ul, 0x0000222222220000ul, 0x0000222222000000ul, 0x0022111111220000ul,
    0x0211111111112000ul, 0x0211111211112000ul, 0x0211111122112000ul, 0x0022111111220000ul,
    0x0000222222000000ul, 0x0202000000000000ul, 0x2212200000000000ul, 0x0222000000000000ul,
    0x0000003000000000ul, 0x0000003000030000ul, 0x0030003000030000ul, 0x0030003000030010ul,
    0x0030001000030010ul, 0x0010001010010010ul, 0x0010001010010100ul, 0x0010101010010100ul,
    0x0010101010010100ul, 0x0010101001010100ul, 0x0100101001010100ul, 0x0100101001010010ul,
    0x0100011001010010ul, 0x0100011000110010ul, 0x0010011000110100ul, 0x0010011000110100ul,
    0x0010111001110100ul, 0x0011111101111100ul
};
constant uint FISH_ROWS[7] = { 0x00030u, 0x207f8u, 0x33ffeu, 0x1ffffu, 0x33ffeu, 0x207f8u, 0x00030u };

inline uint scramble(int a, int b, int c) {
    uint n = (uint(a) * 40193u) ^ (uint(b) * 27941u);
    n += uint(c) * 11579u;
    n ^= n >> 12;
    n = n * 59921u + 6871u;
    n ^= n << 9;
    n *= 31769u;
    n ^= n >> 14;
    return n;
}
// A share from 0 up to 1 out of ten bits of a scrambled word.
inline float share(uint n, uint from) { return float((n >> from) & 1023u) / 1024.0; }

// What a sprite has at a pixel: 0 nothing (or water), 1 to 3 its three inks.
inline int sprite(int row, float column) { return int((SPRITES[row] >> uint((15 - int(column)) * 4)) & 15ul); }

// The cell (art pixel, counted from the lower left) that a pixel of a small texture is, and the texel that holds a cell.
inline float2 cell_of(texture2d<float> t, float2 pos) { return float2(floor(pos.x), float(t.get_height()) - 1.0 - floor(pos.y)); }
inline float4 at_cell(texture2d<float> t, float2 cell) {
    const int x = clamp(int(cell.x), 0, int(t.get_width()) - 1);
    const int y = clamp(int(cell.y), 0, int(t.get_height()) - 1);
    return t.read(uint2(uint(x), t.get_height() - 1u - uint(y)));
}

// Every duck bobs once in a while and lowers its tail; this says how far through the bob it is, 0 to 1: up for the first half, down for the second. Paddling hurries it, never past about one a second.
inline float bob_of(int index, float phase, float paddled, float time) { return fract(time / 1.6 + phase * 0.37 + paddled * 0.06 + float(index) * 0.13); }

// The pond drops a bug of its own every eighteen seconds, on one side and then the other, and the ducks near it go for it. `beat` runs 0 to 1 through the eighteen; the bug lands at 0.
struct Drop {
    float2 at;
    float beat;
};
inline Drop ambient_drop(float2 world, float time) {
    const float slot = (time + 12.0) / 18.0;
    const float count = floor(slot);
    const uint roll = scramble(int(count), 17, 3);
    const float right = float(int(count) & 1);
    Drop d;
    d.at = float2(floor(world.x * (mix(0.06, 0.8, right) + 0.14 * share(roll, 0u))), floor(world.y * (0.25 + 0.5 * share(roll, 10u))));
    d.beat = slot - count;
    return d;
}

// The shape of every push on the water: it rises in the middle and sinks in a shallow moat twice as wide around it, so that over all none is added.
inline float hat(float away) { return exp(-away * away) - 0.25 * exp(-away * away * 0.25); }

// ---- the flock ------------------------------------------------------------------------------------------------------------------------------------------------------------
// Row 0: x, y, speed x, speed y (cells, cells a second). Row 1: heading x, heading y, the way paddled so far, the view (0 right, 1 away from us, 2 left, 3 toward us; add 4 while it dabbles).
// Row 2: the spot it is after x, y, how keen it still is 0 to 1, whether bugs were dropped there (a press) 0 or 1.
fragment float4 fs_duck_flock(SCENE_ARGS) {
    const int index = int(in.pos.x);
    const int row = int(in.pos.y);
    const float2 world = f.size / CELL;
    const float time = f.time;
    const float dt = f.dt;
    const float4 kin = KIN[index];
    const bool grown = kin.x < -0.5;
    const float2 home = kin.yz * world;
    // A grown duck's slow closed path around its home. The second duck's path crosses the pond and lingers at each side, so that the ducks are mostly seen from the side and their rows stay level.
    const bool crossing = index == 1;
    const float turn = time * (crossing ? 0.03 : 0.09) + kin.w;
    const float roam = sin(turn);
    const float2 wander = float2(crossing ? world.x * (0.5 + 0.39 * roam * (1.5 - 0.5 * roam * roam)) : home.x + 14.0 * roam, home.y + 8.0 * sin(turn * 1.7 + kin.w * 2.0) + 3.0 * sin(turn * 4.1));
    if (f.frame == 0u) {
        // Everyone starts where the still picture shows them, facing into the pond.
        const float2 start = grown ? wander : home;
        const float inward = start.x < world.x / 2.0 ? 1.0 : -1.0;
        if (row == 0) { return float4(start, 0.0, 0.0); }
        if (row == 1) { return float4(inward, 0.0, 0.0, inward > 0.0 ? 0.0 : 2.0); }
        return float4(start, 0.0, 0.0);
    }
    const float4 a = s0.read(uint2(uint(index), 0u));
    const float4 b = s0.read(uint2(uint(index), 1u));
    const float4 g = s0.read(uint2(uint(index), 2u));
    const float2 at = a.xy;
    float2 speed = a.zw;
    float2 heading = b.xy;
    float view = b.w > 3.5 ? b.w - 4.0 : b.w;
    float2 goal = g.xy;
    float keen = g.z;
    float fed = g.w;

    // A duck goes after the nearest pointer that is on open water and not too far off. A pointer over the app's own text or controls is only watched.
    float pull = 0.0;
    float2 pull_at = float2(0.0);
    float press = 0.0;
    float look = 0.0;
    float2 look_at = float2(0.0);
    for (uint i = 0; i < f.count; i++) {
        const Pointer hand = f.pointers[i];
        const float live = 1.0 - smoothstep(0.0, 0.6, hand.gone);
        const float2 spot = hand.at / f.size * world;
        const float away = length(spot - at);
        const float score = live * (1.0 - smoothstep(70.0, 105.0, away)) / (12.0 + away);
        if (score * (1.0 - hand.over) > pull) {
            pull = score * (1.0 - hand.over);
            pull_at = spot;
            press = hand.down;
        }
        if (score * hand.over > look) {
            look = score * hand.over;
            look_at = spot;
        }
    }
    // The pond's own bug counts as a press where it lies for its first eight seconds, if no pointer is nearer.
    const Drop bug = ambient_drop(world, time);
    if (bug.beat > 0.03 && bug.beat < 0.45) {
        const float away = length(bug.at - at);
        const float score = 0.6 * (1.0 - smoothstep(60.0, 90.0, away)) / (12.0 + away);
        if (score > pull) {
            pull = score;
            pull_at = bug.at + 0.5;
            press = 1.0;
        }
    }
    if (pull > 0.0) {
        // It turns to a new spot quickly but not at once, so a scrubbed pointer only slides the goal about.
        goal = mix(goal, pull_at, keen < 0.05 ? 1.0 : 1.0 - exp(-dt * 5.0));
        keen = min(1.0, keen + dt * 3.0);
        fed = press;
    } else {
        // It remembers the spot for a few seconds after the pointer has gone.
        keen = max(0.0, keen - dt / 6.0);
    }
    // It only watches when it has nothing to go after, neither a pointer on the water nor a bug.
    const bool watching = look > 0.0 && pull <= 0.0 && keen < 0.05;

    float2 want = float2(0.0);
    float reach = 0.0;
    float pace = 0.0;
    if (grown) {
        const float eager = smoothstep(0.0, 0.5, keen);
        want = mix(wander, goal, eager);
        // It stops a little short of a hovering pointer and watches it; where bugs were dropped it goes right in. While it watches a pointer over the text it all but stops.
        reach = mix(1.5, 9.0 - 6.0 * fed, eager);
        pace = watching ? 0.4 : mix(3.2, 5.5 + 1.5 * fed, eager);
    } else {
        // A duckling keeps station behind the one it follows, a little further back when they swim up or down the window: a duck is about as tall as the gap, and they would overlap.
        const int lead_index = int(kin.x);
        const float4 lead = s0.read(uint2(uint(lead_index), 0u));
        const float4 lead_way = s0.read(uint2(uint(lead_index), 1u));
        const float gap = kin.x < 2.5 ? 12.0 : 9.0;
        want = lead.xy - lead_way.xy * float2(gap, gap * 1.35);
        reach = 0.8;
        pace = 8.0;
    }
    const float2 to = want - at;
    const float far = length(to);
    float2 wish = to / max(far, 0.01) * pace * smoothstep(reach, reach + 5.0, far);

    // It keeps clear of the other ducks, of the lily pads and of the edge.
    for (int other = 0; other < DUCKS; other++) {
        const float4 them = s0.read(uint2(uint(other), 0u));
        const float2 apart = at - them.xy;
        const float room = (grown ? 7.5 : 4.5) + (other < 3 ? 7.5 : 4.5);
        const float near = length(apart);
        if (abs(float(index - other)) > 0.5) { wish += apart / max(near, 0.01) * max(0.0, room - near) * 1.2; }
    }
    for (int p = 0; p < 6; p++) {
        const float2 apart = at - PADS[p].xy * world;
        const float near = length(float2(apart.x, apart.y * 1.6));
        wish += apart / max(near, 0.01) * max(0.0, (PADS[p].z > 0.5 ? 5.0 : 7.0) + 9.0 - near) * 1.5;
    }
    wish.x += max(0.0, 10.0 - at.x) - max(0.0, at.x - (world.x - 10.0));
    wish.y += max(0.0, 6.0 - at.y) - max(0.0, at.y - (world.y - 16.0));

    speed = mix(speed, wish, 1.0 - exp(-dt * 1.8));
    const float2 next = at + speed * dt;
    const float going = length(speed);

    // It faces the way it swims; once it has all but stopped near a pointer, or is watching one, it faces the pointer.
    float2 face = heading;
    if (going > 0.7) {
        face = speed / going;
    } else if (keen > 0.3 && grown) {
        face = (goal - at) / max(length(goal - at), 0.01);
    } else if (watching && grown) {
        face = (look_at - at) / max(length(look_at - at), 0.01);
    }
    heading = mix(heading, face, 1.0 - exp(-dt * 3.5));
    heading = heading / max(length(heading), 0.2);
    // The view changes only once the heading is well past the diagonal, so it never flickers between two sprites.
    const bool sideways = view < 0.5 || (view > 1.5 && view < 2.5);
    const float lean = sideways ? 1.5 : 0.67;
    if (abs(heading.x) * lean > abs(heading.y)) {
        if (sideways) {
            if (heading.x > 0.25) { view = 0.0; }
            if (heading.x < -0.25) { view = 2.0; }
        } else {
            view = heading.x > 0.0 ? 0.0 : 2.0;
        }
    } else {
        view = heading.y > 0.0 ? 1.0 : 3.0;
    }

    // Dabbling, tail in the air: a grown duck does it over dropped bugs, and now and then for no reason; a duckling does it when the one it follows does, on its own beat.
    bool dabble = false;
    if (grown) {
        const bool eating = fed > 0.5 && keen > 0.15 && length(goal - next) < reach + 5.0 && going < 1.5 && fract(time / 2.4 + kin.w) < 0.55;
        const float slot = time / 9.0 + kin.w;
        const bool whim = time > 12.0 && keen < 0.05 && share(scramble(index, int(floor(slot)), 5), 0u) < 0.22 && fract(slot) > 0.3 && fract(slot) < 0.55 && going < 2.2;
        dabble = eating || whim;
    } else {
        dabble = s0.read(uint2(uint(int(kin.x)), 1u)).w > 3.5 && going < 1.5 && fract(time / 2.4 + kin.w) < 0.6;
    }
    if (dabble) { view += 4.0; }

    if (row == 0) { return float4(next, speed); }
    if (row == 1) { return float4(heading, b.z + going * dt, view); }
    return float4(goal, keen, fed);
}

// ---- the pond -------------------------------------------------------------------------------------------------------------------------------------------------------------
// Red is the water's height at this cell, green its height a frame ago, blue the remaining life of a bug that floats here, 1 down to 0.
fragment float4 fs_duck_pond(SCENE_ARGS) {
    const float2 cell = cell_of(s0, in.pos.xy);
    const float2 world = f.size / CELL;
    const float2 spot = cell + 0.5;
    const float dt = f.dt;
    const float4 here = at_cell(s0, cell);
    if (f.frame == 0u) { return float4(0.0, 0.0, 0.0, 1.0); }
    const float sides = at_cell(s0, cell + float2(1.0, 0.0)).r + at_cell(s0, cell - float2(1.0, 0.0)).r + at_cell(s0, cell + float2(0.0, 1.0)).r + at_cell(s0, cell - float2(0.0, 1.0)).r;
    const float corners = at_cell(s0, cell + float2(1.0, 1.0)).r + at_cell(s0, cell + float2(-1.0, 1.0)).r + at_cell(s0, cell + float2(1.0, -1.0)).r + at_cell(s0, cell - float2(1.0, 1.0)).r;
    // Rings travel about twelve cells a second at any frame rate down to about twenty-two a second, and slower below that. Spreading over nine cells, not five, keeps them round on a square grid.
    const float courant = min(0.3, 144.0 * dt * dt);
    float height = here.r + (here.r - here.g) * (1.0 - 0.25 * dt) + courant * (4.0 * sides + corners - 20.0 * here.r) / 6.0;
    height *= 1.0 - 0.6 * dt;

    float push = 0.0;
    for (int index = 0; index < DUCKS; index++) {
        const float4 a = s1.read(uint2(uint(index), 0u));
        const float4 b = s1.read(uint2(uint(index), 1u));
        const float phase = KIN[index].w;
        const float blob = hat(length(spot - a.xy - float2(0.0, 0.5)) / (index < 3 ? 2.2 : 1.32)) * (index < 3 ? 1.0 : 0.45);
        // The moment a duck bobs down it sets one ring going; a paddling duck also pushes a small wake.
        const float going = length(a.zw);
        if (fract(bob_of(index, phase, b.z, f.time) + 0.5) < dt * (0.625 + 0.06 * going)) { height += blob * 3.5; }
        push += blob * 1.2 * going;
    }
    for (uint i = 0; i < f.count; i++) {
        const Pointer hand = f.pointers[i];
        // A pointer sheds one ring at a time, about three every two seconds, wherever it is then: a held one makes a set of rings inside each other.
        const float live = (hand.gone > 0.0 ? 0.0 : 1.0) * (1.0 - 0.4 * hand.over);
        const float2 now = hand.at / f.size * world;
        const float2 before = hand.was / f.size * world;
        if (fract(hand.age * 1.6) < 1.6 * dt) { height += hat(length(spot - now) / 1.8) * live * 4.0 * (0.85 + 0.15 * hand.down); }
        // Its wake: this frame's stroke, from where the pointer was to where it is, pushes the water along its whole length. A slow stroke and a quick one push about as hard; a very quick one pushes less, so hard scrubbing stays calm.
        const float2 stroke_by = now - before;
        const float run = length(stroke_by);
        if (run > 0.01) {
            const float2 way = stroke_by / run;
            const float2 from = spot - before;
            const float along = clamp(dot(from, way), 0.0, run);
            const float across = length(from - way * along);
            push += hat(across / 1.6) * live * 26.0 * min(run / max(dt, 0.001), 40.0) / 90.0;
        }
    }
    height += push * dt;

    // Bugs. A pressed pointer on open water drops a handful near itself in its first two seconds, then one every two seconds. Each floats for ten seconds unless a duck dabbles near it first.
    float bug = max(0.0, here.b - dt / 10.0);
    for (uint i = 0; i < f.count; i++) {
        const Pointer hand = f.pointers[i];
        const bool due = fract(hand.age * 2.5) < 2.5 * dt && (hand.age < 1.7 || fract(hand.age * 0.5) < 0.2);
        if (hand.down > 0.5 && hand.gone <= 0.0 && hand.over < 0.5 && due) {
            const float2 at = hand.at / f.size * world;
            const uint roll = scramble(int(floor(hand.age * 2.5)), int(floor(at.x)), int(floor(at.y)));
            // It lands in a loose ring around the pointer, 5 to 11 cells out, so that a duck sitting on the spot does not hide it.
            const float bearing = share(roll, 0u) * TAU;
            const float reach_out = 5.0 + share(roll, 10u) * 6.0;
            const float2 land = float2(floor(at.x + cos(bearing) * reach_out), floor(at.y + sin(bearing) * reach_out * 0.7));
            if (cell.x == land.x && cell.y == land.y) { bug = 1.0; }
        }
    }
    const Drop drop = ambient_drop(world, f.time);
    if (drop.beat < dt / 18.0) {
        if (cell.x == drop.at.x && cell.y == drop.at.y) { bug = 1.0; }
        height += hat(length(spot - drop.at - 0.5) / 1.8) * 2.5;
    }
    for (int index = 0; index < DUCKS; index++) {
        const float4 a = s1.read(uint2(uint(index), 0u));
        const bool dabbling = s1.read(uint2(uint(index), 1u)).w > 3.5;
        if (dabbling && length(spot - a.xy - float2(0.0, 1.0)) < (index < 3 ? 12.0 : 5.0)) { bug = 0.0; }
    }

    // Lily pads are solid, so that rings break on them and nothing floats on them; the pond's rim soaks waves up.
    for (int p = 0; p < 6; p++) {
        const bool small = PADS[p].z > 0.5;
        const float2 centre = float2(floor(PADS[p].x * world.x) - (small ? 1.5 : 0.0), floor(PADS[p].y * world.y) + (small ? 0.5 : 0.0));
        const float2 q = (spot - centre) / (small ? float2(5.5, 3.0) : float2(7.5, 4.5));
        if (dot(q, q) < 1.0) {
            height = 0.0;
            bug = 0.0;
        }
    }
    const float rim = min(min(spot.x, world.x - spot.x), min(spot.y, world.y - spot.y));
    height *= mix(0.8, 1.0, smoothstep(0.0, 8.0, rim));
    height = clamp(height, -6.0, 6.0);
    return float4(height, here.r, bug, 1.0);
}

// ---- the art --------------------------------------------------------------------------------------------------------------------------------------------------------------
// What one duck puts on an art pixel. `ink`: 0 nothing, 1 yellow, 2 accent, 3 the eye's dark ink, 4 its glint. `under`: what it puts on the water around it, 1 the ring at its water line, 2 a fleck of its reflection.
struct Mark {
    int ink;
    int under;
    float depth;
};

// How far a point is from the middle of an oval, 1 on its edge: its half axes are `rx` and `ry`.
inline float oval(float x, float y, float rx, float ry) { return x * x / (rx * rx) + y * y / (ry * ry); }

inline Mark duck_at(texture2d<float> flock, float2 cell, int index, Breed kind, float time) {
    const float4 a = flock.read(uint2(uint(index), 0u));
    const float4 b = flock.read(uint2(uint(index), 1u));
    const float middle = floor(a.x);
    const float water = floor(a.y);
    const float down = step(0.5, bob_of(index, KIN[index].w, b.z, time));
    const float view = b.w;
    // Sheet 0 side, 1 front, 2 back, 3 dabbling; the side view is mirrored to face left.
    const int sheet = view > 3.5 ? 3 : view > 2.5 ? 1 : view > 1.5 ? 0 : view > 0.5 ? 2 : 0;
    const int top = kind.start + sheet * kind.tall;
    const float wide = float(kind.wide);
    float across = cell.x - (middle - wide / 2.0);
    Mark mark = { 0, 0, a.y };
    if (across >= 0.0 && across < wide) {
        if (view > 1.5 && view < 2.5) { across = wide - 1.0 - across; }
        // On the down beat the whole duck sits one pixel lower and the water line hides its bottom row.
        const float up = cell.y - water + down;
        if (cell.y >= water && up < float(kind.tall)) {
            const int row = int(up);
            int ink = sprite(top + kind.tall - 1 - row, across);
            const bool blink = fract(time / 4.3 + float(index) * 0.37) < 0.035;
            if (ink == 3 && blink) { ink = 1; }
            // A grown duck's eye has a glint: one light pixel just above it.
            if (kind.tall > 10 && index != 1 && !blink && ink == 1 && row >= 1) {
                if (sprite(top + kind.tall - row, across) == 3) { ink = 4; }
            }
            // The second duck, the one that crosses the pond, wears shades: dark lenses with one pixel of shine.
            if (index == 1 && ink > 0 && sheet < 2) {
                const bool side = sheet == 0;
                const int from_top = kind.tall - row;
                if (from_top == 3) {
                    if (side && across >= 6.0 && across <= 9.0) { ink = across == 9.0 ? 4 : 3; }
                    if (!side && across >= 3.0 && across <= 10.0) { ink = across == 4.0 ? 4 : 3; }
                }
                if (from_top == 4) {
                    if (side && across >= 8.0 && across <= 9.0) { ink = 3; }
                    if (!side && (across == 4.0 || across == 5.0 || across == 8.0 || across == 9.0)) { ink = 3; }
                }
            }
            mark.ink = ink;
        }
        // One checkered row of reflection a little under the water line.
        const int checker = (int(cell.x + cell.y + down)) & 1;
        if (water - cell.y == 2.0 && checker == 0 && sprite(top + kind.tall - 2, across) > 0) { mark.under = 2; }
    }
    // The two-frame ring at the water line: a small oval, then a wider broken one. Only its near half is drawn.
    const float ring_x = kind.ring_x + 2.0 * down;
    const float ring_y = kind.ring_y + down;
    const float dx = cell.x + 0.5 - middle;
    const float dy = cell.y + 0.5 - water;
    if (dy < 0.0 && oval(dx, dy, ring_x, ring_y) <= 1.0 && (oval(dx + sign(dx), dy, ring_x, ring_y) > 1.0 || oval(dx, dy - 1.0, ring_x, ring_y) > 1.0)) {
        if (down < 0.5 || ((int(cell.x) >> 1) & 1) == 0) { mark.under = max(mark.under, 1); }
    }
    // Dabbling throws up two drops that hop on two frames.
    if (sheet == 3) {
        const float hop = step(fract(time * 1.4 + float(index) * 0.3), 0.5);
        const float px = cell.x - middle;
        const float py = cell.y - water;
        const float reach = kind.wide < 10 ? 4.0 : 6.0;
        const float high = kind.wide < 10 ? 5.0 : 8.0;
        if ((px == -reach - hop && py == high + hop) || (px == reach - 1.0 + hop && py == high + 1.0 - hop)) { mark.under = max(mark.under, 1); }
    }
    return mark;
}

// Whether a bug lives at a cell, and what its legs are doing: -1 no bug, 0 legs up, 1 legs out, 2 legs pulled in (an old bug's last second).
inline int bug_legs(float life, float2 at, float time) {
    if (life <= 0.001) { return -1; }
    if (life < 0.1) { return 2; }
    return int(floor(time / 0.45 + at.x * 0.37 + at.y * 0.61)) & 1;
}

// Tone numbers: 0 water, 1 the water's second tone, 2 yellow, 3 accent, 4 the eye's dark ink, 5 its glint.
fragment float4 fs_duck_art(SCENE_ARGS) {
    const float2 cell = cell_of(s0, in.pos.xy);
    const float2 world = f.size / CELL;
    const float time = f.time;
    const float grain = float(DITHER[(int(cell.x) & 3) + ((int(cell.y) & 3) << 2)]);

    // The water. Its second tone is laid as ordered dither in long wavy bands, like slow streaks on a pond. Water that is disturbed, here or in the next cell, loses its dots, so a ring always reads against plain water.
    const float4 water = at_cell(s0, cell);
    const float wave = water.r;
    const float4 westward = at_cell(s0, cell - float2(1.0, 0.0));
    const float4 eastward = at_cell(s0, cell + float2(1.0, 0.0));
    const float west = westward.r;
    const float east = eastward.r;
    const float south = at_cell(s0, cell - float2(0.0, 1.0)).r;
    const float north = at_cell(s0, cell + float2(0.0, 1.0)).r;
    const float stir = max(max(abs(wave), max(abs(west), abs(east))), max(abs(south), abs(north)));
    const float streak = 1.8 * sin(cell.y * 0.085 + 1.6 * sin(cell.x * 0.011 + 0.8) + 0.4) + 0.5 * sin(cell.x * 0.023 - cell.y * 0.031);
    const float level = 0.7 + streak - 14.0 * stir;
    int tone = int(step(grain + 0.5, level));

    // Fish glide under the surface: each is a checkered shadow whose tail wags on two frames. A ripple passing overhead hides them.
    for (int n = 0; n < 3; n++) {
        const float turn = time * FISH[n].y + FISH[n].z;
        const float facing = cos(turn) >= 0.0 ? 1.0 : -1.0;
        const float column = 9.0 + floor(cell.x - world.x * (0.5 + 0.46 * sin(turn))) * facing;
        const float wag = column < 4.0 && fract(time * 1.3 + float(n) * 0.4) < 0.5 ? 1.0 : 0.0;
        const float row = 3.0 - floor(cell.y - world.y * (FISH[n].x + 0.1 * sin(turn * 1.9 + FISH[n].z * 2.3))) + wag;
        if (column >= 0.0 && column < 18.0 && row >= 0.0 && row < 7.0 && abs(wave) < 0.25) {
            if (((FISH_ROWS[int(row)] >> uint(17 - int(column))) & 1u) != 0u) { tone = (int(cell.x + cell.y)) & 1; }
        }
    }

    // A ring is the crest line of a wave, one art pixel wide, drawn where the crest stands proud of the water on either side. As the wave weakens the dither breaks the line into dashes and then dots.
    const bool crest = west + east < south + north ? (wave > west && wave >= east) : (wave > south && wave >= north);
    const float proud = 2.0 * wave - min(west + east, south + north);
    if (crest && wave > 0.02 && proud > 0.07 && proud * 3.0 > (grain + 0.5) / 16.0) { tone = 1; }

    bool padded = false;
    for (int p = 0; p < 6; p++) {
        const bool small = PADS[p].z > 0.5;
        const int first_row = small ? PAD_SMALL : PAD_BIG;
        const float tall = float(small ? PAD_SMALL_TALL : PAD_BIG_TALL);
        const float left = floor(PADS[p].x * world.x) - 8.0;
        const float bottom = floor(PADS[p].y * world.y) - floor(tall / 2.0);
        const float column = cell.x - left;
        const float up = cell.y - bottom;
        if (column >= 0.0 && column < 16.0 && up >= 0.0 && up < tall) {
            const int ink = sprite(first_row + int(tall - 1.0 - up), column);
            if (ink > 0) {
                tone = ink == 1 ? 1 : 0;
                padded = true;
            }
        }
        if (PADS[p].w > 0.5) {
            const float petal_column = column - (small ? 5.0 : 7.0);
            const float petal_up = up - (small ? 3.0 : 4.0);
            if (petal_column >= 0.0 && petal_column < 8.0 && petal_up >= 0.0 && petal_up < float(FLOWER_TALL)) {
                const int ink = sprite(FLOWER + FLOWER_TALL - 1 - int(petal_up), petal_column);
                if (ink > 0) { tone = ink + 1; }
            }
        }
    }

    // Reeds stand in the shallows at the two bottom corners; their tops lean one pixel over and back, slowly.
    for (int n = 0; n < 2; n++) {
        const float row = float(REED_TALL) - 1.0 - cell.y;
        const float lean = row < 6.0 && fract(time / 3.4 + float(n) * 0.5) < 0.5 ? 1.0 : 0.0;
        const float column = cell.x - (n == 0 ? 1.0 : world.x - 18.0) - lean;
        if (row >= 0.0 && column >= 0.0 && column < 16.0) {
            const int ink = sprite(REED + int(row), column);
            if (ink > 0) {
                tone = ink == 1 ? 1 : 3;
                padded = true;
            }
        }
    }

    // Bugs: three pixels of accent that wriggle between a V and a dash.
    const float2 below = cell - float2(0.0, 1.0);
    const int leg_up_a = bug_legs(at_cell(s0, below + float2(1.0, 0.0)).b, below + float2(1.0, 0.0), time);
    const int leg_up_b = bug_legs(at_cell(s0, below - float2(1.0, 0.0)).b, below - float2(1.0, 0.0), time);
    const int leg_out_a = bug_legs(eastward.b, cell + float2(1.0, 0.0), time);
    const int leg_out_b = bug_legs(westward.b, cell - float2(1.0, 0.0), time);
    if (water.b > 0.001 || leg_up_a == 0 || leg_up_b == 0 || leg_out_a == 1 || leg_out_b == 1) { tone = 3; }

    // Sparkles: now and then one pixel of yellow opens into a small cross and closes again.
    const float2 tile = float2(floor(cell.x / 26.0), floor(cell.y / 20.0));
    const float tick = time / 2.6 + share(scramble(int(tile.x), int(tile.y), 3), 5u);
    const uint dice = scramble(int(tile.x), int(tile.y), int(floor(tick)) + 77);
    if (share(dice, 0u) < 0.12 && !padded) {
        const float sx = tile.x * 26.0 + 3.0 + floor(share(dice, 10u) * 20.0);
        const float sy = tile.y * 20.0 + 3.0 + floor(share(dice, 20u) * 14.0);
        const float phase = fract(tick);
        const float reach = abs(cell.x - sx) + abs(cell.y - sy);
        const float arms = phase > 0.2 && phase < 0.4 ? 1.5 : 0.5;
        if (phase < 0.6 && (cell.x == sx || cell.y == sy) && reach < arms) { tone = 2; }
    }

    // The ducks. Where two overlap, the one nearer the bottom of the window is in front.
    int ink = 0;
    float front = 100000.0;
    int under = 0;
    for (int index = 0; index < DUCKS; index++) {
        const Mark duck = duck_at(s1, cell, index, index < 3 ? ADULT : CHICK, time);
        if (duck.ink > 0 && duck.depth < front) {
            ink = duck.ink;
            front = duck.depth;
        }
        under = max(under, duck.under);
    }
    if (under > 0) { tone = under; }
    if (ink > 0) { tone = ink + 1; }

    // A dragonfly over each clump of reeds: a long accent body and yellow wings that beat on two frames. It hovers, and every few seconds glides to another spot of its patch.
    for (int n = 0; n < 2; n++) {
        const float beat = time / 4.2 + float(n) * 0.5;
        const float count = floor(beat);
        const uint roll_a = scramble(int(count), n, 41);
        const uint roll_b = scramble(int(count) + 1, n, 41);
        const float left = n == 0 ? 6.0 : world.x - 58.0;
        const float2 from = float2(left + share(roll_a, 0u) * 52.0, 8.0 + share(roll_a, 10u) * 44.0);
        const float2 to = float2(left + share(roll_b, 0u) * 52.0, 8.0 + share(roll_b, 10u) * 44.0);
        const float2 fly = mix(from, to, smoothstep(0.7, 1.0, beat - count));
        const float column = (cell.x - floor(fly.x)) * (to.x >= from.x ? 1.0 : -1.0);
        const float row = cell.y - floor(fly.y);
        const bool spread = fract(time / 0.7 + float(n) * 0.5) < 0.5;
        if (row == 0.0 && column >= -3.0 && column <= 1.0) { tone = 3; }
        if (abs(row) == 1.0 && (column == 0.0 || (spread && column == -1.0))) { tone = 2; }
    }

    // Four colours a mode, and two more that only a duck's face uses: a dark ink for the eye and a light glint.
    const float day = 1.0 - f.dark;
    const float3 plain = mix(float3(0.06, 0.14, 0.2), float3(0.91, 0.925, 0.85), day);
    const float3 second = mix(float3(0.135, 0.375, 0.445), float3(0.69, 0.9, 0.875), day);
    const float3 yellow = mix(float3(0.96, 0.77, 0.205), float3(0.96, 0.74, 0.15), day);
    const float3 accent = mix(float3(0.94, 0.44, 0.24), float3(0.77, 0.29, 0.12), day);
    const float3 eye = float3(0.17, 0.115, 0.085);
    const float3 glint = mix(float3(0.955, 0.93, 0.845), float3(0.91, 0.925, 0.85), day);
    const float3 color = tone == 0 ? plain : tone == 1 ? second : tone == 2 ? yellow : tone == 3 ? accent : tone == 4 ? eye : glint;
    return float4(color, 1.0);
}

// ---- the picture ----------------------------------------------------------------------------------------------------------------------------------------------------------
// The art is shown so that every art pixel comes out the same size at any sharpness: a screen pixel that straddles the line between two art pixels takes its share of each, and every other one takes exactly one.
// The display's own flaw is laid over it, a faint ruled grid between art pixels. It is averaged over the screen pixel, so that it never shimmers, and at low sharpness it melts into an even tone.
fragment float4 fs_duck_view(SCENE_ARGS) {
    const float2 at = pos_up(in, f) / CELL;
    const float wide = f.px / CELL;
    const float2 edge = floor(at + 0.5);
    const float2 share_of_next = clamp((at - edge) / wide + 0.5, 0.0, 1.0);
    const float3 low_left = at_cell(s0, edge - 1.0).rgb;
    const float3 low_right = at_cell(s0, edge + float2(0.0, -1.0)).rgb;
    const float3 high_left = at_cell(s0, edge + float2(-1.0, 0.0)).rgb;
    const float3 high_right = at_cell(s0, edge).rgb;
    // The cell to the left of the edge is the one before it; the share is how much of the pixel lies past the edge.
    const float3 color = mix(mix(low_left, low_right, share_of_next.x), mix(high_left, high_right, share_of_next.x), share_of_next.y);
    const float gap = 1.0 / CELL;
    const float2 top = at + wide / 2.0;
    const float2 bottom = at - wide / 2.0;
    const float2 cover = ((floor(top) * gap + min(fract(top), gap)) - (floor(bottom) * gap + min(fract(bottom), gap))) / wide;
    const float line = 1.0 - (1.0 - cover.x) * (1.0 - cover.y);
    return float4(color * (1.0 - 0.055 * line), 1.0);
}
