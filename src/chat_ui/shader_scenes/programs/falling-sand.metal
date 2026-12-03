// Falling Sand. Coarse pixel-art sand on a grid of art pixels about six points wide: every texel is one grain of sand, a crab, a mote of dust or a piece of stone. Two stone pillars with stairs of shelves stand in the
// margins; a wooden chute runs from a nozzle on each pillar to the middle, where the message box is, and sand trickles down it from the nozzles and from the top of the picture, piles up on the shelves and the box, and
// is blown off again. Crabs walk the dunes; a gecko climbs the right pillar; the pointer parts falling sand, pours sand when it is pressed on the backdrop, and scares the crabs.
// Four things happen each frame: the places of the fixed things are worked out (`fs_sand_fixed`), the grains are moved three times (`fs_sand_run0` to `2`: a block automaton that only swaps two cells, so that nothing is
// lost or doubled in motion), the sheet is painted small (`fs_sand_art`) and the picture is that sheet, enlarged with crisp edges.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's. The small pictures are rows of hex digits, one digit a pixel; positions are counted in cells from the lower left.
//
// What the host tells it: params[0] is the message box as shares of the picture (left, 0, right, top) when it is known and zeros when it is not; the sheet's size in cells is the size of its texels.

constant float CELL = 6.0;

// CRAB: pose, row from the feet up
constant ulong CRAB[12] = { 0x2020002020000000ul, 0x0211111200000000ul, 0x0111111100000000ul, 0x1111111110000000ul, 0x1020002010000000ul, 0x0030003000000000ul, 0x0202020200000000ul, 0x0211111200000000ul, 0x1111111110000000ul, 0x1111111110000000ul, 0x0020002000000000ul, 0x0030003000000000ul };
constant ulong SMALL[6] = { 0x0002020000000000ul, 0x0011111000000000ul, 0x0003030000000000ul, 0x0020202000000000ul, 0x0011111000000000ul, 0x0003030000000000ul };
constant ulong GECKO[18] = { 0x0001000000000000ul, 0x0010000000000000ul, 0x2010200000000000ul, 0x0212000000000000ul, 0x0111000000000000ul, 0x0212000000000000ul, 0x2010200000000000ul, 0x0313000000000000ul, 0x0111000000000000ul, 0x0100000000000000ul, 0x0010000000000000ul, 0x0212000000000000ul, 0x2010200000000000ul, 0x0111000000000000ul, 0x2010200000000000ul, 0x0212000000000000ul, 0x0313000000000000ul, 0x0111000000000000ul };
constant ulong PLANT[7] = { 0x0010000000000000ul, 0x0010000000000000ul, 0x1110000000000000ul, 0x1011100000000000ul, 0x1010100000000000ul, 0x0010100000000000ul, 0x0010000000000000ul };
constant ulong SIGNS[8] = { 0x0110101100100110ul, 0x1100100110101100ul, 0x0010101000100010ul, 0x1000100010101000ul, 0x1001000100010010ul, 0x0001110001110000ul, 0x1000100000100000ul, 0x0000000000000000ul };

// A number from 0 up to 1 out of three whole numbers, for everything that is left to chance.
inline float rnd(float a, float b, float c) {
    uint h = uint(int(a)) * 58479u + 6251u;
    h ^= h << 7;
    h += uint(int(b)) * 60027u;
    h += (h << 13) | (h >> 19);
    h ^= uint(int(c)) * 28355u;
    h *= 1419110893u;
    h += (h << 19) | (h >> 13);
    h *= 918269209u;
    h ^= h >> 14;
    return float(h) / 4294967296.0;
}
// A remainder that is never below nothing, as a ruler's is.
inline float wrap(float x, float y) { return x - y * floor(x / y); }
inline float3 ink_of(float day, float3 night, float3 light) { return mix(night, light, day); }

// A sprite's pixel: 0 nothing, 1 to 3 its inks. A row is a number whose digits are its pixels, leftmost first.
inline int digit(ulong row, int column) { return int((row >> uint((15 - column) * 4)) & 15ul); }

// The cell (counted from the lower left) that a pixel of a small texture is, and the texel that holds a cell; a read beyond the texture gives its nearest edge.
inline float2 cell_of(texture2d<float> t, float2 pos) { return float2(floor(pos.x), float(t.get_height()) - 1.0 - floor(pos.y)); }
inline float4 at_cell(texture2d<float> t, float2 cell) {
    const int x = clamp(int(floor(cell.x)), 0, int(t.get_width()) - 1);
    const int y = clamp(int(floor(cell.y)), 0, int(t.get_height()) - 1);
    return t.read(uint2(uint(x), t.get_height() - 1u - uint(y)));
}

// ---- where the fixed things stand --------------------------------------------------------------------------------------------------------------------------------------
// All in cells. Each side margin holds a broken pillar and a stair of stone shelves. Shelves hang by turns from the window's edge and from the pillar, so a heap on one can only spill from its free end, onto the
// free end of the shelf below. A nozzle on each pillar's inner side feeds a wooden chute that ends over the message box, a few cells in from its end. On the right the nozzle sits high: a short chute tips its trickle
// into a field of pegs above the long one.
struct World {
    bool known;
    float cl, cr, ct;     // the message box: its left, its right and its top
    float lt;             // how low the chutes end
    float mL, mR;         // the margins at the two sides
    float pL, eL, fL;     // left pillar, where the shelves that hang from the window's edge end, where the ones that hang from the pillar begin
    float a1, a2, a3, a4; // the left shelves' tops
    float topL, spL, sL;
    float pR, eR, fR;
    float b1, b2, b3;     // the right shelves' tops
    float topR, spR, upR, pegRows, sR;
};

inline World make_world(constant Frame& f, float2 G) {
    World w;
    const float4 box = f.params[0];
    w.known = box.z - box.x > 0.02;
    const float reach = min(61.0, G.x * 0.4);
    w.cl = w.known ? floor(box.x * G.x + 0.5) : floor(G.x * 0.5 - reach);
    w.cr = w.known ? floor(box.z * G.x + 0.5) : floor(G.x * 0.5 + reach);
    w.ct = w.known ? floor(box.w * G.y + 0.5) : 0.0;
    w.lt = w.known ? w.ct : floor(G.y * 0.13);
    w.mL = max(w.cl, 0.0);
    w.mR = max(G.x - w.cr, 0.0);
    w.pL = floor(w.mL * 0.55);
    w.eL = floor(w.mL * 0.31);
    w.fL = w.eL - 3.0;
    w.a1 = floor(G.y * 0.75);
    w.a2 = floor(G.y * 0.58);
    w.a3 = floor(G.y * 0.41);
    w.a4 = floor(G.y * 0.25);
    w.topL = floor(G.y * 0.9);
    w.spL = w.lt + 12.0 + max(w.cl + 7.0 - (w.pL + 5.0), 0.0);
    w.sL = floor(w.mL * 0.14);
    w.pR = G.x - floor(w.mR * 0.5) - 5.0;
    w.eR = G.x - floor(w.mR * 0.3);
    w.fR = w.eR + 3.0;
    w.b1 = floor(G.y * 0.71);
    w.b2 = floor(G.y * 0.5);
    w.b3 = floor(G.y * 0.29);
    w.topR = floor(G.y * 0.79);
    w.spR = w.lt + 16.0 + max(w.pR - (w.cr - 8.0), 0.0);
    w.upR = min(w.spR + 46.0, w.topR - 4.0);
    w.pegRows = min(26.0, w.upR - w.spR - 20.0);
    w.sR = G.x - 1.0 - floor(w.mR * 0.14);
    return w;
}

inline float dune_at(float x) { return floor(5.0 + 3.2 * sin(x * 0.07 + 0.6) + 1.3 * sin(x * 0.19 + 2.1)); }
inline bool slab(float y, float top) { return y < top && y >= top - 3.0; }

// What stands at a cell: 0 nothing, 1 outside, 2 dune, 3 message box, 4 shelf, 5 chute, 6 pillar.
inline float place_at(thread const World& w, float2 G, float x, float y) {
    if (x < 0.0 || x >= G.x || y < 0.0 || y >= G.y || (x < 0.5 && y > G.y - 1.5)) { return 1.0; }
    if (y < dune_at(x)) { return 2.0; }
    if (w.known && x >= w.cl && x < w.cr && y < w.ct) { return 3.0; }
    if (x < w.pL) {
        if (x < w.eL && (slab(y, w.a1) || slab(y, w.a3))) { return 4.0; }
        if (x >= w.fL && (slab(y, w.a2) || slab(y, w.a4))) { return 4.0; }
        return 0.0;
    }
    if (x < w.pL + 5.0) {
        const float d = x - w.pL;
        const float chipped = d < 0.5 ? 0.0 : d < 1.5 ? 2.0 : d < 2.5 ? 1.0 : d < 3.5 ? 4.0 : 3.0;
        return y < w.topL - chipped ? 6.0 : 0.0;
    }
    if (x <= w.cl + 7.0) {
        const float line = w.spL - 4.0 - (x - (w.pL + 5.0));
        return (y <= line && y > line - 2.0 && line > w.lt + 5.0) ? 5.0 : 0.0;
    }
    if (x >= w.pR + 5.0) {
        if (x >= w.eR && (slab(y, w.b1) || slab(y, w.b3))) { return 4.0; }
        if (x < w.fR && slab(y, w.b2)) { return 4.0; }
        return 0.0;
    }
    if (x >= w.pR) {
        const float d = x - w.pR;
        const float chipped = d < 0.5 ? 3.0 : d < 1.5 ? 0.0 : d < 2.5 ? 1.0 : d < 3.5 ? 2.0 : 5.0;
        return y < w.topR - chipped ? 6.0 : 0.0;
    }
    if (x >= w.cr - 8.0) {
        const float line = w.spR - 4.0 - (w.pR - 1.0 - x);
        const float high = w.upR - 4.0 - (w.pR - 1.0 - x);
        const float gx = x - (w.cr + 3.0);
        const float gy = y - (w.spR + 6.0);
        if (y <= line && y > line - 2.0 && line > w.lt + 5.0) { return 5.0; }
        if (x >= w.pR - 9.0 && y <= high && y > high - 2.0) { return 5.0; }
        // A field of pegs between the two chutes: two cells of peg, two of gap, each row set off by two, so that nothing falls straight through.
        if (gx >= 0.0 && x <= w.pR - 3.0 && gy >= 0.0 && gy < w.pegRows && wrap(gy, 5.0) < 0.5 && wrap(gx + 2.0 * wrap(floor(gy / 5.0), 2.0), 4.0) < 1.5) { return 4.0; }
    }
    return 0.0;
}

// What stands in each cell, worked out once a frame and read by the sand and by the art (each of which asks about a dozen neighbours of every cell).
fragment float4 fs_sand_fixed(SCENE_ARGS) {
    const float2 G = float2(s0.get_width(), s0.get_height());
    const float2 cell = cell_of(s0, in.pos.xy);
    const World w = make_world(f, G);
    return float4(place_at(w, G, cell.x, cell.y) / 8.0, 0.0, 0.0, 1.0);
}
inline float stands_at(texture2d<float> fixed, float2 G, float x, float y) {
    if (x < 0.0 || x >= G.x || y < 0.0 || y >= G.y) { return 1.0; }
    return floor(at_cell(fixed, float2(x, y)).r * 8.0 + 0.5);
}

// ---- the sand ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// Kinds: 0 air, 1 grain, 2 crab walking right, 3 crab walking left, 4 a mote of dust (which counts as air), 9 fixed.
inline bool is_air(float k) { return k < 0.5 || (k > 3.5 && k < 4.5); }
inline bool is_mote(float k) { return k > 3.5 && k < 4.5; }
inline bool is_grain(float k) { return k > 0.5 && k < 1.5; }
inline bool is_crab_r(float k) { return k > 1.5 && k < 2.5; }
inline bool is_crab_l(float k) { return k > 2.5 && k < 3.5; }
inline bool is_heavy(float k) { return k > 0.5 && k < 3.5; }
inline bool is_crab(float k) { return k > 1.5 && k < 3.5; }

// The kind of a cell given what it holds: the fixed things win.
inline float kind_here(texture2d<float> fixed, float2 G, float x, float y, float4 v) { return stands_at(fixed, G, x, y) > 0.5 ? 9.0 : floor(v.r * 5.0 + 0.5); }

// A cell holds: red the kind, green a grain's colour (or a crab's own number), blue how lately it moved, alpha a life or a mark.
// The top left texel is the clock. It counts the steps itself (alpha is the step in four, green the fours), so the automaton never depends on how large the frame number has grown. Blue carries the part of a step
// left over from the last frame, in sixteenths, so that the steps keep to sixty a second at any frame rate, and one bit for the crab arrival it last saw, so that none is missed on a frame that takes no step.
// The sheet is run three times a frame (`turn` 0 to 2), and a run with no step due hands every cell back as it was.
inline float4 sand_run(VOut in, constant Frame& f, texture2d<float> sand, texture2d<float> fixed, float turn) {
    const float2 G = float2(sand.get_width(), sand.get_height());
    const World W = make_world(f, G);
    const float2 cell = cell_of(sand, in.pos.xy);
    const float cx = cell.x;
    const float cy = cell.y;
    const bool fresh = f.frame == 0u;
    const float time = f.time;
    const float4 clock = at_cell(sand, float2(0.0, G.y - 1.0));
    const float beat = floor(clock.a * 4.0 + 0.5);
    const float tick = floor(clock.g * 255.0 + 0.5) * 4.0 + beat;
    const float stamp = tick * 8.0 + 8192.0 * wrap(floor(time / 34.0), 512.0);
    const float banked = floor(clock.b * 32.0 + 0.5);
    const float carry = wrap(banked, 16.0);
    const float seen_slot = floor(banked / 16.0);
    const float owed = carry + floor(f.dt * 960.0 + 0.5);
    const float due = min(floor(owed / 16.0), 3.0);
    const bool is_clock = cx < 0.5 && cy > G.y - 1.5;
    if (turn > due - 0.5 && !fresh) {
        // No step is due on this run: every cell stays as it is, and on the frame's last run the clock banks the remainder.
        const float4 kept = at_cell(sand, cell);
        return is_clock && turn > 1.5 ? float4(kept.r, kept.g, (min(owed - due * 16.0, 15.0) + 16.0 * seen_slot) / 32.0, kept.a) : kept;
    }
    // Four block offsets in turn, so that every pair of neighbours shares a block at some step.
    const float oy = wrap(beat, 2.0);
    const float ox = floor(beat / 2.0);
    const float bx = floor((cx + ox) / 2.0) * 2.0 - ox;
    const float by = floor((cy + oy) / 2.0) * 2.0 - oy;
    const float qx = cx - bx;
    const float qy = cy - by;
    const float4 vBL = at_cell(sand, float2(bx, by));
    const float4 vBR = at_cell(sand, float2(bx + 1.0, by));
    const float4 vTL = at_cell(sand, float2(bx, by + 1.0));
    const float4 vTR = at_cell(sand, float2(bx + 1.0, by + 1.0));
    const float kBL = kind_here(fixed, G, bx, by, vBL);
    const float kBR = kind_here(fixed, G, bx + 1.0, by, vBR);
    const float kTL = kind_here(fixed, G, bx, by + 1.0, vTL);
    const float kTR = kind_here(fixed, G, bx + 1.0, by + 1.0, vTR);
    // The cells beside and below the block: read to decide, never written from here.
    #define BEYOND(ix, iy) kind_here(fixed, G, bx + (ix), by + (iy), at_cell(sand, float2(bx + (ix), by + (iy))))
    const float eW0 = BEYOND(-1.0, 0.0);
    const float eE0 = BEYOND(2.0, 0.0);
    const float eW1 = BEYOND(-1.0, 1.0);
    const float eE1 = BEYOND(2.0, 1.0);
    const float eWd = BEYOND(-1.0, -1.0);
    const float eD0 = BEYOND(0.0, -1.0);
    const float eD1 = BEYOND(1.0, -1.0);
    const float eEd = BEYOND(2.0, -1.0);
    #undef BEYOND
    const float r1 = rnd(bx, by, stamp + 1.0);
    const float r2 = rnd(bx, by, stamp + 2.0);
    const float2 cp = f.size / G;

    // A hovering pointer parts falling sand: near it a lone grain steps aside, away from the pointer. A pressed pointer on bare backdrop scares the crabs under and beside it: they turn away and run (scare is -1 for
    // run left, 1 for run right).
    float jit_l = 0.04;
    float jit_r = 0.04;
    float scare = 0.0;
    for (uint i = 0; i < f.count; i++) {
        const Pointer hand = f.pointers[i];
        const float hx = hand.at.x / cp.x - (bx + 1.0);
        const float hy = hand.at.y / cp.y - (by + 1.0);
        if (hand.down < 0.5 && hand.gone < 0.001 && hx * hx + hy * hy < 60.0) {
            jit_l = hx < 0.0 ? 0.8 : 0.0;
            jit_r = hx < 0.0 ? 0.0 : 0.8;
        }
        if (hand.down > 0.5 && hand.over < 0.5 && hand.gone < 0.001 && abs(hx) < 16.0 && hy > -3.0) { scare = hx < 0.0 ? 1.0 : -1.0; }
    }

    const bool fall_l0 = is_heavy(kTL) && is_air(kBL);
    const bool fall_r0 = is_heavy(kTR) && is_air(kBR);
    const bool step_l = fall_l0 && is_grain(kTL) && is_air(kTR) && is_air(kBR) && r1 < jit_l;
    const bool step_r = fall_r0 && is_grain(kTR) && is_air(kTL) && is_air(kBL) && r1 < jit_r;
    const bool slide_lr0 = step_l || (is_grain(kTL) && !is_air(kBL) && is_air(kTR) && is_air(kBR));
    const bool slide_rl0 = step_r || (is_grain(kTR) && !is_air(kBR) && is_air(kTL) && is_air(kBL));
    const bool flat = !is_air(kBL) && !is_air(kBR);
    const bool under = !is_air(eD0) && !is_air(eD1);
    const bool open = is_air(kTL) && is_air(kTR);
    const float creep = 0.65;
    const bool creep_top0 = (is_grain(kTL) && is_air(kTR) && flat && is_air(eE0) && r2 < creep) || (is_grain(kTR) && is_air(kTL) && flat && is_air(eW0) && r2 < creep);
    const bool creep_bot0 = (is_grain(kBL) && is_air(kBR) && open && under && is_air(eEd) && r2 < creep) || (is_grain(kBR) && is_air(kBL) && open && under && is_air(eWd) && r2 < creep);

    // Crabs walk in short bursts, and only in a block where no grain moves this step. Each crab rests now and then for a couple of seconds, by its own number.
    const bool quiet = !(fall_l0 || fall_r0 || slide_lr0 || slide_rl0 || creep_top0 || creep_bot0);
    const bool walking = wrap(tick, 24.0) < (abs(scare) > 0.5 ? 16.0 : 4.0) && quiet;
    const float own = is_crab(kBL) ? vBL.g : is_crab(kBR) ? vBR.g : is_crab(kTL) ? vTL.g : vTR.g;
    const bool awake = walking && (abs(scare) > 0.5 || rnd(own * 255.0, floor(time / 2.5), 31.0) < 0.72);
    // A right walker, by where it stands in the block.
    const bool rBL = is_crab_r(kBL) && awake;
    const bool rTL = is_crab_r(kTL) && awake;
    const bool rBR = is_crab_r(kBR) && awake;
    const bool r_walk_bot = rBL && is_air(kBR);
    const bool r_climb = rBL && !is_air(kBR) && open;
    const bool r_dig_l = rBL && !is_air(kBR) && is_grain(kTL);
    const bool r_down = rTL && !is_air(kBL) && is_air(kTR) && is_air(kBR);
    const bool r_walk_top = rTL && is_air(kTR) && !is_air(kBR);
    const bool r_hop = rBR && !is_air(eE0) && is_air(eE1) && is_air(kTR);
    const bool r_turn = (rBR && !is_air(eE0) && !is_air(eE1)) || (rBL && !is_air(kBR) && !is_air(kTR) && !is_grain(kTL));
    const bool r_acts = r_walk_bot || r_climb || r_dig_l || r_down || r_walk_top || r_hop;
    // A left walker, mirrored.
    const bool lBR = is_crab_l(kBR) && awake && !r_acts;
    const bool lTR = is_crab_l(kTR) && awake && !r_acts;
    const bool lBL = is_crab_l(kBL) && awake && !r_acts;
    const bool l_walk_bot = lBR && is_air(kBL);
    const bool l_climb = lBR && !is_air(kBL) && open;
    const bool l_dig_r = lBR && !is_air(kBL) && is_grain(kTR);
    const bool l_down = lTR && !is_air(kBR) && is_air(kTL) && is_air(kBL);
    const bool l_walk_top = lTR && is_air(kTL) && !is_air(kBL);
    const bool l_hop = lBL && !is_air(eW0) && is_air(eW1) && is_air(kTL);
    const bool l_turn = (lBL && !is_air(eW0) && !is_air(eW1)) || (lBR && !is_air(kBL) && !is_air(kTL) && !is_grain(kTR));

    // Dust drifts on the wind where nothing else moves: mostly sideways, sometimes up.
    const bool calm = quiet && !(r_acts || l_walk_bot || l_climb || l_dig_r || l_down || l_walk_top || l_hop);
    const float gust = 0.18 + 0.15 * sin(time * 0.13);
    const bool drift_top = calm && r1 < gust && is_mote(kTL) && kTR < 0.5;
    const bool drift_bot = calm && r1 < gust && is_mote(kBL) && kBR < 0.5 && !drift_top;
    const bool lift_l = calm && r1 > 0.9 && is_mote(kBL) && kTL < 0.5;
    const bool lift_r = calm && r1 > 0.9 && is_mote(kBR) && kTR < 0.5;

    // A crab in mid air steps onto the ledge beside it instead of falling back.
    const bool fall_l = fall_l0 && !step_l && !(r_walk_top && is_crab_r(kTL));
    const bool fall_r = fall_r0 && !step_r && !(l_walk_top && is_crab_l(kTR));
    const bool up_l = r_dig_l || l_hop || lift_l;
    const bool up_r = l_dig_r || r_hop || lift_r;
    const bool diag_lr = slide_lr0 || r_down || l_climb;
    const bool diag_rl = slide_rl0 || l_down || r_climb;
    const bool swap_top = creep_top0 || r_walk_top || l_walk_top || drift_top;
    const bool swap_bot = creep_bot0 || r_walk_bot || l_walk_bot || drift_bot;

    // Which two cells of the block swap: the two of one column (up or down), the two on a diagonal, or the two of one row. This cell takes what the other had.
    const bool vert = (qx < 0.5 && (fall_l || up_l)) || (qx > 0.5 && (fall_r || up_r));
    const bool diag = (diag_lr && abs(qx - qy) > 0.5) || (diag_rl && abs(qx - qy) < 0.5);
    const bool hori = (swap_top && qy > 0.5) || (swap_bot && qy < 0.5);
    float sx = qx;
    float sy = qy;
    if (vert) {
        sy = 1.0 - sy;
    } else if (diag) {
        sx = 1.0 - sx;
        sy = 1.0 - sy;
    } else if (hori) {
        sx = 1.0 - sx;
    }
    const bool moved = vert || diag || hori;
    const float4 lo = sx < 0.5 ? vBL : vBR;
    const float4 hi = sx < 0.5 ? vTL : vTR;
    const float4 src = sy < 0.5 ? lo : hi;
    const float k_lo = sx < 0.5 ? kBL : kBR;
    const float k_hi = sx < 0.5 ? kTL : kTR;
    float k = sy < 0.5 ? k_lo : k_hi;
    // Blue remembers motion: 1 for a fall, a little less for a slide, fading over about a tenth of a second. The art draws a grain in motion in a quiet tone, so that sand on the move never makes a cell blink.
    const float stir = moved && is_grain(k) ? (vert || step_l || step_r ? 1.0 : 0.85) : max(src.b - 0.12, 0.0);
    float oR = src.r;
    float oG = src.g;
    float oB = stir;
    float oA = src.a;

    // A crab turns round where it stands.
    const bool turn_here = (r_turn && ((qx > 0.5 && qy < 0.5 && is_crab_r(kBR)) || (qx < 0.5 && qy < 0.5 && is_crab_r(kBL)))) || (l_turn && ((qx < 0.5 && qy < 0.5 && is_crab_l(kBL)) || (qx > 0.5 && qy < 0.5 && is_crab_l(kBR))));
    const float k_stand = qy < 0.5 ? (qx < 0.5 ? kBL : kBR) : qx < 0.5 ? kTL : kTR;
    const bool flee = (is_crab_r(k_stand) && scare < -0.5) || (is_crab_l(k_stand) && scare > 0.5);
    if ((turn_here || flee) && !moved) {
        k = 5.0 - k;
        oR = k * 0.2;
    }
    // Crabs leave at the window's sides and tire after a few minutes.
    if (k > 1.5 && k < 3.5) {
        if (wrap(tick, 64.0) < 0.5) { oA = oA - 0.004; }
        if (cx < 0.5 || cx > G.x - 1.5 || oA < 0.01) { k = 0.0; }
    }

    const float me = stands_at(fixed, G, cx, cy);
    if (me > 0.0) { k = 9.0; }

    // Wind takes resting grains from the top of a heap, so that the page returns to calm: hardly at all up among the shelves, slowly on the message box, faster over the dunes the higher a mound stands, and much more
    // slowly for sand a person poured (alpha is 0.5 for it).
    const float k_up = qx < 0.5 ? kTL : kTR;
    const float blow = cy >= (cx < G.x * 0.5 ? W.a4 : W.b3) - 4.0 ? 0.0004 : oA < 0.75 ? 0.001 : (W.known && cx >= W.cl && cx < W.cr) ? 0.003 : 0.006 * (1.0 + (cy - dune_at(cx)) / 5.0);
    if (qy < 0.5 && !moved && is_grain(k) && is_air(k_up) && rnd(cx, cy, stamp + 5.0) < blow) {
        k = 4.0;
        oR = 0.8;
        oB = 0.0;
        oA = 1.0;
    }
    // A mote thins out and is gone in a few seconds.
    if (is_mote(k)) {
        oA = oA - 0.006;
        if (oA < 0.02) { k = 0.0; }
    }

    if (k < 0.5 || k > 8.0) {
        oR = 0.0;
        oG = 0.0;
        oB = 0.0;
        oA = 0.0;
    }

    // New things. Grains and dust are born on every second step (the two falls of sand on every fourth): from the falls, the nozzles and pressed pointers, and as puffs. A crab comes in at a side every seven seconds.
    if (k < 0.5) {
        const bool even = wrap(beat, 2.0) < 0.5;
        const float r3 = rnd(cx, cy, stamp + 3.0);
        const float r4 = rnd(cx, cy, stamp + 4.0);
        const float flow_l = clamp(0.6 + 0.55 * sin(time * 0.21) + 0.25 * sin(time * 0.53 + 1.0), 0.0, 1.0);
        const float flow_r = clamp(0.6 + 0.55 * sin(time * 0.17 + 2.0) + 0.25 * sin(time * 0.47 + 4.0), 0.0, 1.0);
        float born = 0.0;
        float poured = 0.0;
        float hue = time * 0.09;
        if (abs(cy - (G.y - 2.0)) < 0.5 && beat < 0.5) {
            if (abs(cx - W.sL) < 0.5 && r3 < flow_l) { born = 1.0; }
            if (abs(cx - W.sR) < 0.5 && r3 < flow_r) { born = 1.0; }
        }
        // The nozzles trickle.
        if (even && abs(cx - (W.pL + 5.0)) < 0.5 && abs(cy - W.spL) < 0.5 && r3 < 0.06 + 0.2 * flow_r) { born = 1.0; }
        if (even && abs(cx - (W.pR - 1.0)) < 0.5 && abs(cy - W.upR) < 0.5 && r3 < 0.06 + 0.2 * flow_l) { born = 1.0; }
        for (uint i = 0; i < f.count; i++) {
            const Pointer hand = f.pointers[i];
            const float pour = even ? hand.down * (1.0 - hand.over) * (hand.gone > 0.0 ? 0.0 : 1.0) : 0.0;
            // The stroke the pointer drew since the last frame, in cells: where it began, how long it is, which way it heads. This cell is then some way along the stroke and some way off to its side.
            const float from_x = hand.was.x / cp.x;
            const float from_y = hand.was.y / cp.y;
            const float run_x = hand.at.x / cp.x - from_x;
            const float run_y = hand.at.y / cp.y - from_y;
            const float reach = sqrt(run_x * run_x + run_y * run_y);
            const float per_cell = 1.0 / max(reach, 0.01);
            const float off_x = cx + 0.5 - from_x;
            const float off_y = cy + 0.5 - from_y;
            const float along = (off_x * run_x + off_y * run_y) * per_cell;
            const float aside = abs(off_x * run_y - off_y * run_x) * per_cell;
            const float past = max(max(-along, along - reach), 0.0);
            // A pointer that has not moved is a dot, not a stroke.
            const float away = reach < 0.01 ? sqrt(off_x * off_x + off_y * off_y) : sqrt(aside * aside + past * past);
            // The faster the stroke, the less it pours: a hard scrub only scatters a few grains.
            const float chance = pour * (away < 0.8 ? 0.6 : 0.2) / (1.0 + 0.35 * reach * reach);
            if (away < 1.6 && r3 < chance) {
                born = 1.0;
                poured = 1.0;
                hue = time * 0.3 + (time - hand.age) * 0.77;
            }
        }
        // A crab comes in from a side now and then.
        const float slot = floor((time + 3.0) / 7.0);
        const float pick = rnd(slot, 5.0, 41.0);
        if (abs(wrap(slot, 2.0) - seen_slot) > 0.5) {
            if (pick < 0.5 && abs(cx - 1.0) < 0.5 && abs(cy - dune_at(1.0) - 1.0) < 0.5) { born = 2.0; }
            if (pick > 0.5 && abs(cx - (G.x - 2.0)) < 0.5 && abs(cy - dune_at(G.x - 2.0) - 1.0) < 0.5) { born = 3.0; }
        }
        // A puff of dust beside a grain that has just come to rest.
        const float4 nL = at_cell(sand, float2(cx - 1.0, cy));
        const float4 nR = at_cell(sand, float2(cx + 1.0, cy));
        const bool landed_l = nL.r > 0.1 && nL.r < 0.3 && nL.b > 0.93 && !is_air(kind_here(fixed, G, cx - 1.0, cy - 1.0, at_cell(sand, float2(cx - 1.0, cy - 1.0))));
        const bool landed_r = nR.r > 0.1 && nR.r < 0.3 && nR.b > 0.93 && !is_air(kind_here(fixed, G, cx + 1.0, cy - 1.0, at_cell(sand, float2(cx + 1.0, cy - 1.0))));
        if (even && born < 0.5 && (landed_l || landed_r) && r4 > 0.9) {
            born = 4.0;
            hue = landed_l ? nL.g : nR.g;
        }
        if (born > 0.5) {
            oR = born * 0.2;
            oG = born < 1.5 ? (floor(wrap(hue, 4.0)) + r4) / 4.0 : born > 3.5 ? hue : r4;
            oB = born < 1.5 ? 1.0 : 0.0;
            oA = born > 3.5 ? 0.6 : born < 1.5 && poured > 0.5 ? 0.5 : 1.0;
        }
    }

    if (fresh) {
        // The first frame, and the first after the sheet was made again at another size: heaps on the shelves, and two crabs on each side, one grown and one young, all walking inward.
        oR = 0.0;
        oG = 0.0;
        oB = 0.0;
        oA = 0.0;
        const float r5 = rnd(cx, cy, 77.0);
        const float strata = (floor(wrap(cy * 0.5 + cx * 0.13 + r5 * 0.8, 4.0)) + r5) / 4.0;
        bool heap = false;
        if (cx < W.pL) {
            const float hE = min(10.0, floor((W.eL - 1.0 - cx) / 2.0));
            const float hP = floor((cx - W.fL) / 2.0);
            heap = (cx < W.eL && ((cy >= W.a1 && cy < W.a1 + hE) || (cy >= W.a3 && cy < W.a3 + hE))) || (cx >= W.fL && ((cy >= W.a2 && cy < W.a2 + hP) || (cy >= W.a4 && cy < W.a4 + hP)));
        } else if (cx >= W.pR + 5.0) {
            const float hE = min(10.0, floor((cx - W.eR) / 2.0));
            const float hP = floor((W.fR - 1.0 - cx) / 2.0);
            heap = (cx >= W.eR && ((cy >= W.b1 && cy < W.b1 + hE) || (cy >= W.b3 && cy < W.b3 + hE))) || (cx < W.fR && cy >= W.b2 && cy < W.b2 + hP);
        }
        if (me < 1.0 && heap) {
            oR = 0.2;
            oG = strata;
            oA = 1.0;
        }
        #define CRAB_AT(at, kind, young) if (abs(cx - (at)) < 0.5 && abs(cy - dune_at(at)) < 0.5) { oR = (kind) * 0.2; oG = (young); oA = 1.0; }
        CRAB_AT(floor(W.mL * 0.22), 2.0, 0.8)
        CRAB_AT(floor(W.mL * 0.07) + 1.0, 2.0, 0.2)
        CRAB_AT(G.x - floor(W.mR * 0.24), 3.0, 0.7)
        CRAB_AT(G.x - floor(W.mR * 0.06) - 2.0, 3.0, 0.3)
        #undef CRAB_AT
    }
    if (is_clock) {
        oR = 0.0;
        const float now_slot = wrap(floor((time + 3.0) / 7.0), 2.0);
        oB = fresh ? 0.0 : ((turn > 1.5 ? owed - 48.0 : carry) + 16.0 * now_slot) / 32.0;
        oA = fresh ? 0.0 : wrap(beat + 1.0, 4.0) / 4.0;
        oG = fresh ? 0.0 : wrap(floor(clock.g * 255.0 + 0.5) + (beat > 2.5 ? 1.0 : 0.0), 256.0) / 255.0;
    }
    return float4(oR, oG, oB, oA);
}

fragment float4 fs_sand_run0(SCENE_ARGS) { return sand_run(in, f, s0, s1, 0.0); }
fragment float4 fs_sand_run1(SCENE_ARGS) { return sand_run(in, f, s0, s1, 1.0); }
fragment float4 fs_sand_run2(SCENE_ARGS) { return sand_run(in, f, s0, s1, 2.0); }

// ---- the art ------------------------------------------------------------------------------------------------------------------------------------------------------------------
// A hand-made four by four threshold order that fills along diagonals, so that shading comes out as a slanted hatch.
inline float hatch(float x, float y) {
    const float u = wrap(x - y, 4.0);
    const float a = u < 0.5 ? 0.0 : u < 1.5 ? 8.0 : u < 2.5 ? 12.0 : 4.0;
    return (a + wrap(y, 4.0) + 0.5) / 16.0;
}

// The crab, nine by six, from the feet up, in two poses (1 shell, 2 dark, 3 light); the young crab is five by three inside the same nine columns. Which cell of a crab's picture a cell is: a right walker's picture is
// mirrored, and the legs change with each step.
inline int crab_cell(float kind, float across, float row, float own, float x, float time) {
    if (kind < 0.5) { return 0; }
    const float pose = wrap(x + across - 4.0 + floor(time * 1.5), 2.0);
    const int column = int(kind < 2.5 ? 8.0 - across : across);
    const int r = int(row);
    if (own < 0.4) { return r < 3 ? digit(SMALL[int(pose) * 3 + r], column) : 0; }
    return digit(CRAB[int(pose) * 6 + r], column);
}

fragment float4 fs_sand_art(SCENE_ARGS) {
    const float2 G = float2(s0.get_width(), s0.get_height());
    const World W = make_world(f, G);
    const float2 cell = cell_of(s0, in.pos.xy);
    const float x = cell.x;
    const float y = cell.y;
    const float time = f.time;
    // Light or dark.
    const float m = 1.0 - f.dark;
    #define INK(d, l) ink_of(m, d, l)
    const float4 v = at_cell(s0, cell);
    const float k = floor(v.r * 5.0 + 0.5);
    const float w = stands_at(s1, G, x, y);
    const float th = hatch(x, y);

    // The sky: two flat tones meeting in a hatched seam, a far line of dunes, a few specks.
    const float seam = G.y * 0.34;
    float3 col = INK(float3(0.11, 0.08, 0.14), float3(0.96, 0.92, 0.84));
    if (th < clamp((seam - y) / 16.0, 0.0, 1.0)) { col = INK(float3(0.15, 0.1, 0.17), float3(0.94, 0.88, 0.78)); }
    const float far_dunes = 13.0 + 5.0 * sin(x * 0.045 + 2.0) + 2.0 * sin(x * 0.11);
    if (y < far_dunes - 1.0 || (y < far_dunes && th < 0.5)) { col = INK(float3(0.19, 0.12, 0.18), float3(0.92, 0.85, 0.74)); }
    if (y > seam && rnd(x, y, 9.0) < 0.004) { col = INK(float3(0.33, 0.27, 0.36), float3(0.9, 0.83, 0.71)); }

    // A big quiet disc between the left pillar and the text, three quarters of the way up: the moon by night, the sun by day.
    const float disc_r = min(12.0, (W.cl - W.pL - 5.0) * 0.42);
    const float dxs = x + 0.5 - (W.pL + 5.0 + (W.cl - W.pL - 5.0) * 0.5);
    const float dys = y + 0.5 - G.y * 0.72;
    const float dd = dxs * dxs + dys * dys;
    if (dd < disc_r * disc_r && (dd < (disc_r - 1.5) * (disc_r - 1.5) || th < 0.5) && (dxs - dys < disc_r * 0.35 || th < 0.6)) { col = INK(float3(0.2, 0.15, 0.23), float3(0.99, 0.96, 0.9)); }

    // Stone: the pillars and the shelves, a quiet tone near the sky's, lit from the upper left.
    const float3 stone = INK(float3(0.23, 0.17, 0.24), float3(0.84, 0.76, 0.66));
    const float3 stone_lit = INK(float3(0.31, 0.24, 0.31), float3(0.9, 0.83, 0.74));
    const float3 stone_dim = INK(float3(0.16, 0.11, 0.17), float3(0.75, 0.66, 0.56));
    if (w > 5.5) {
        const float d = x < G.x * 0.5 ? x - W.pL : x - W.pR;
        col = d < 0.5 ? stone_lit : d > 3.5 ? stone_dim : stone;
        // Drum joints, a chipped top, a few pits, and a sign carved into most drums (three by five shapes of their own).
        const float drum = floor(y / 11.0);
        const float in_drum = y - drum * 11.0;
        if (in_drum < 0.5 || stands_at(s1, G, x, y + 1.0) < 5.5) { col = d > 3.5 ? stone : stone_dim; }
        if (rnd(x, y, 13.0) < 0.03 && d > 0.5) { col = stone_dim; }
        const float sign_index = floor(rnd(drum, 1.0, x < G.x * 0.5 ? 51.0 : 52.0) * 9.0);
        if (d > 0.5 && d < 3.5 && in_drum > 2.5 && in_drum < 7.5 && digit(SIGNS[min(int(sign_index), 7)], int((in_drum - 3.0) * 3.0 + d - 1.0)) > 0) { col = stone_dim; }
    }
    if (w > 3.5 && w < 4.5) {
        col = stone;
        const float above = stands_at(s1, G, x, y + 1.0);
        const float below_w = stands_at(s1, G, x, y - 1.0);
        const bool roof = above < 3.5 || above > 4.5;
        const bool foot = below_w < 3.5 || below_w > 4.5;
        if (roof && foot) { col = INK(float3(0.5, 0.36, 0.24), float3(0.72, 0.56, 0.4)); }
        else if (roof) { col = stone_lit; }
        else if (foot || wrap(x * 3.0 + y * 5.0, 11.0) < 0.5) { col = stone_dim; }
    }
    // Stone brackets under the shelves (drawn only).
    if (w < 0.5) {
        #define BRACKET(top) ((y < (top) - 3.0 && y >= (top) - 6.0) ? (top) - 3.0 - y : 9.0)
        const float e_l = min(BRACKET(W.a1), BRACKET(W.a3));
        const float i_l = min(BRACKET(W.a2), BRACKET(W.a4));
        const float e_r = min(BRACKET(W.b1), BRACKET(W.b3));
        const float i_r = BRACKET(W.b2);
        #undef BRACKET
        if ((x < 4.0 - e_l && x < W.eL) || (x >= W.pL - 4.0 + i_l && x < W.pL && x >= W.fL) || (x >= G.x - 4.0 + e_r && x >= W.eR) || (x < W.pR + 9.0 - i_r && x >= W.pR + 5.0 && x < W.fR)) { col = stone_dim; }
    }
    // Wooden chutes, and the nozzles that feed them.
    if (w > 4.5 && w < 5.5) {
        col = INK(float3(0.36, 0.24, 0.2), float3(0.66, 0.5, 0.37));
        if (stands_at(s1, G, x, y + 1.0) > 4.5 || wrap(x, 6.0) < 0.5) { col = INK(float3(0.24, 0.16, 0.16), float3(0.52, 0.38, 0.29)); }
    }
    const bool nozzle_l = abs(x - (W.pL + 5.0)) < 0.5 && abs(y - W.spL - 1.0) < 1.0;
    const bool nozzle_r = abs(x - (W.pR - 1.0)) < 0.5 && abs(y - W.upR - 1.0) < 1.0;
    if ((nozzle_l || nozzle_r) && w < 0.5) { col = y > (nozzle_l ? W.spL : W.upR) + 0.5 ? stone_lit : stone_dim; }

    // The dunes along the bottom: old sand, hatched darker with depth, a lit crest.
    if (w > 1.5 && w < 2.5) {
        const float depth = dune_at(x) - 1.0 - y;
        col = INK(float3(0.45, 0.29, 0.19), float3(0.86, 0.72, 0.52));
        if (depth < 0.5) { col = INK(float3(0.62, 0.42, 0.22), float3(0.92, 0.8, 0.61)); }
        else if (th < clamp((depth - 1.0) / 7.0, 0.0, 0.85)) { col = INK(float3(0.34, 0.21, 0.16), float3(0.78, 0.62, 0.42)); }
    }

    // Things that grow, drawn only on bare sky: vines hang under the shelves and sway a cell, a cactus stands on each side.
    if (w < 0.5) {
        const float3 green = INK(float3(0.22, 0.3, 0.24), float3(0.55, 0.6, 0.42));
        // How far this cell hangs under a shelf, and which shelf (its top row tells the vines of one shelf from another's).
        float hang = 99.0;
        float shelf = 0.0;
        #define HANG(top, spans) if ((spans) && y < (top) - 3.0 && y >= (top) - 13.0) { hang = (top) - 3.0 - y; shelf = (top); }
        HANG(W.a1, x < W.eL)
        HANG(W.a3, x < W.eL)
        HANG(W.a2, x >= W.fL && x < W.pL)
        HANG(W.a4, x >= W.fL && x < W.pL)
        HANG(W.b1, x >= W.eR)
        HANG(W.b3, x >= W.eR)
        HANG(W.b2, x >= W.pR + 5.0 && x < W.fR)
        #undef HANG
        if (hang < 50.0) {
            for (int s = -1; s <= 1; s++) {
                const float root = x - float(s);
                const float len = 2.0 + floor(9.0 * rnd(root, shelf, 23.0));
                const float lean = floor(0.5 + 0.9 * sin(time * 0.7 + root * 1.7) * (hang / 9.0));
                if (rnd(root, shelf, 29.0) < 0.16 && hang <= len && abs(lean - float(s)) < 0.5) { col = wrap(hang + root, 3.0) < 0.5 ? INK(float3(0.3, 0.4, 0.3), float3(0.44, 0.52, 0.36)) : green; }
            }
        }
        const float plant_x = x < G.x * 0.5 ? floor(W.pL * 0.78) : G.x - 5.0;
        const float px = x - plant_x + 2.0;
        const float py = y - dune_at(plant_x);
        if (px > -0.5 && px < 4.5 && py > -0.5 && py < 6.5 && digit(PLANT[int(py)], int(px)) > 0) { col = px > 2.5 ? INK(float3(0.17, 0.24, 0.2), float3(0.45, 0.5, 0.35)) : green; }
    }

    // Dry tufts on the dune crests (drawn only, sand buries them).
    const float crest = dune_at(x);
    if (w < 0.5 && rnd(x, 2.0, 17.0) < 0.07 && y >= crest && y < crest + 1.0 + floor(2.0 * rnd(x, 4.0, 17.0))) { col = INK(float3(0.3, 0.24, 0.16), float3(0.66, 0.56, 0.38)); }

    // A gecko goes up and down the right pillar, a cell at a time, and rests at each end.
    const float lap = fract(time / 64.0);
    const float climb = clamp(abs(lap * 2.0 - 1.0) * 1.5 - 0.25, 0.0, 1.0);
    const float g_low = W.spR + 6.0;
    const float g_at = floor(g_low + (W.topR - 16.0 - g_low) * climb);
    const float gx = x - W.pR;
    const float gy0 = y - g_at;
    const float gy = lap < 0.5 ? 8.0 - gy0 : gy0;
    int gecko = 0;
    if (gx > -0.5 && gx < 4.5 && gy0 > -0.5 && gy0 < 8.5) { gecko = digit(GECKO[int(wrap(g_at + floor(time * 0.4), 2.0)) * 9 + int(gy)], int(gx)); }

    // Grains.
    #define KIND_AT(ix, iy) (stands_at(s1, G, x + (ix), y + (iy)) > 0.0 ? 9.0 : floor(at_cell(s0, float2(x + (ix), y + (iy))).r * 5.0 + 0.5))
    const float4 sand_below = at_cell(s0, float2(x, y - 1.0));
    float3 ground = col;
    if (w < 0.5 && is_grain(k)) {
        const float up = KIND_AT(0.0, 1.0);
        const float lf = KIND_AT(-1.0, 0.0);
        const float rt = KIND_AT(1.0, 0.0);
        const float up2 = KIND_AT(0.0, 2.0);
        const float colour_index = floor(v.g * 4.0);
        const float3 base = INK(colour_index < 0.5 ? float3(0.89, 0.65, 0.29) : colour_index < 1.5 ? float3(0.79, 0.52, 0.23) : colour_index < 2.5 ? float3(0.65, 0.35, 0.2) : float3(0.95, 0.86, 0.68),
                                colour_index < 0.5 ? float3(0.77, 0.44, 0.24) : colour_index < 1.5 ? float3(0.83, 0.6, 0.25) : colour_index < 2.5 ? float3(0.56, 0.35, 0.24) : float3(0.86, 0.66, 0.51));
        // A grain in motion wears a quiet tone of its colour: close to the sky in brightness (about 0.15 of linear luminance away, whatever the colour), and told from it by hue. It takes its full colour once it has
        // lain still for a moment. That keeps every fall, pour and slide from making the cells it crosses blink.
        const float3 hush = INK(colour_index < 0.5 ? float3(0.62, 0.38, 0.1) : colour_index < 1.5 ? float3(0.58, 0.4, 0.14) : colour_index < 2.5 ? float3(0.58, 0.32, 0.18) : float3(0.5, 0.43, 0.28),
                                colour_index < 0.5 ? float3(1.0, 0.81, 0.64) : colour_index < 1.5 ? float3(0.98, 0.84, 0.5) : colour_index < 2.5 ? float3(0.94, 0.82, 0.76) : float3(1.0, 0.8, 0.74));
        const float3 glint = INK(float3(1.0, 0.93, 0.76), float3(1.0, 0.95, 0.85));
        const float3 murk = INK(float3(0.2, 0.1, 0.12), float3(0.42, 0.24, 0.18));
        col = mix(murk, base, 0.95);
        if (v.b > 0.3) { col = hush; }
        else if (is_air(up)) { col = INK(mix(base, glint, 0.38), mix(murk, base, 0.86)); }
        else if (is_air(lf)) { col = INK(mix(base, glint, 0.2), mix(murk, base, 0.8)); }
        else if (is_air(rt)) { col = mix(murk, base, INK(float3(0.74), float3(0.62)).x); }
        else if (fract(v.g * 4.0) > 0.97) { col = mix(base, glint, INK(float3(0.45), float3(0.3)).x); }
        else if (!is_air(up2) && th < 0.19) { col = mix(murk, base, 0.86); }
    } else if (w < 0.5 && is_mote(k)) {
        const float ci = floor(v.g * 4.0);
        const float3 hush = INK(ci < 0.5 ? float3(0.62, 0.38, 0.1) : ci < 1.5 ? float3(0.58, 0.4, 0.14) : ci < 2.5 ? float3(0.58, 0.32, 0.18) : float3(0.5, 0.43, 0.28),
                                ci < 0.5 ? float3(1.0, 0.81, 0.64) : ci < 1.5 ? float3(0.98, 0.84, 0.5) : ci < 2.5 ? float3(0.94, 0.82, 0.76) : float3(1.0, 0.8, 0.74));
        col = mix(ground, hush, v.a > 0.5 ? 0.8 : 0.45);
    } else if (w < 0.5 && is_air(k)) {
        // The tail of a falling grain, so that a steady pour reads as a ribbon and not as blinking dots.
        const float4 low = at_cell(s0, float2(x, y - 2.0));
        const float4 lower = at_cell(s0, float2(x, y - 3.0));
        #define HUSH(g) INK(floor((g) * 4.0) < 0.5 ? float3(0.62, 0.38, 0.1) : floor((g) * 4.0) < 1.5 ? float3(0.58, 0.4, 0.14) : floor((g) * 4.0) < 2.5 ? float3(0.58, 0.32, 0.18) : float3(0.5, 0.43, 0.28), \
                    floor((g) * 4.0) < 0.5 ? float3(1.0, 0.81, 0.64) : floor((g) * 4.0) < 1.5 ? float3(0.98, 0.84, 0.5) : floor((g) * 4.0) < 2.5 ? float3(0.94, 0.82, 0.76) : float3(1.0, 0.8, 0.74))
        if (sand_below.r > 0.1 && sand_below.r < 0.3 && sand_below.b > 0.93) { col = mix(ground, HUSH(sand_below.g), 0.85); }
        else if (low.r > 0.1 && low.r < 0.3 && low.b > 0.93 && sand_below.r < 0.1) { col = mix(ground, HUSH(low.g), 0.65); }
        else if (lower.r > 0.1 && lower.r < 0.3 && lower.b > 0.93 && sand_below.r < 0.1 && low.r < 0.1) { col = mix(ground, HUSH(lower.g), 0.45); }
        #undef HUSH
    }
    #undef KIND_AT

    if (gecko > 0 && !is_grain(k)) { col = gecko < 2 ? INK(float3(0.2, 0.6, 0.55), float3(0.13, 0.48, 0.45)) : gecko < 3 ? INK(float3(0.09, 0.33, 0.35), float3(0.08, 0.3, 0.3)) : INK(float3(0.95, 0.86, 0.68), float3(1.0, 0.96, 0.88)); }

    // Crabs, drawn over everything: look for a crab's foot cell under and beside this cell (two crabs may stand close enough for their pictures to overlap, so two are remembered).
    float kind_a = 0.0, across_a = 0.0, row_a = 0.0, own_a = 0.0;
    float kind_b = 0.0, across_b = 0.0, row_b = 0.0, own_b = 0.0;
    for (int j = 0; j < 6; j++) {
        // A read below the grid gives the bottom row again, so a crab standing on the bottom row would be found once more for every row read below it; rows below the grid are not counted.
        const bool in_grid = y - float(j) >= 0.0;
        for (int i = 0; i < 9; i++) {
            const float4 n = at_cell(s0, float2(x + float(i) - 4.0, y - float(j)));
            const float nk = floor(n.r * 5.0 + 0.5);
            if (in_grid && nk > 1.5 && nk < 3.5) {
                if (kind_a < 0.5) {
                    kind_a = nk; across_a = float(i); row_a = float(j); own_a = n.g;
                } else {
                    kind_b = nk; across_b = float(i); row_b = float(j); own_b = n.g;
                }
            }
        }
    }
    const int cell_a = crab_cell(kind_a, across_a, row_a, own_a, x, time);
    const int cell_b = crab_cell(kind_b, across_b, row_b, own_b, x, time);
    const int code = cell_b > 0 ? cell_b : cell_a;
    const float hit_row = cell_b > 0 ? row_b : row_a;
    if (code > 0) {
        col = code < 2 ? INK(float3(0.25, 0.72, 0.66), float3(0.16, 0.57, 0.53)) : code < 3 ? INK(float3(0.07, 0.27, 0.3), float3(0.07, 0.23, 0.24)) : INK(float3(0.95, 0.86, 0.68), float3(1.0, 0.96, 0.88));
        if (code < 2 && hit_row < 1.5) { col = INK(float3(0.16, 0.55, 0.52), float3(0.11, 0.44, 0.42)); }
    }
    #undef INK
    return float4(col, 1.0);
}

// ---- the picture ----------------------------------------------------------------------------------------------------------------------------------------------------------
// The sheet enlarged with crisp cell edges. A pixel reads the middle of its cell, which is that cell's pure colour, except within half a picture pixel of the cell's edge, where it slides toward the neighbour, so that
// the edge is one picture pixel soft at any sharpness. The cells are stretched to the picture's height: the sheet's rows are the texture's rows.
fragment float4 fs_sand_view(SCENE_ARGS) {
    const float2 cells = float2(s0.get_width(), s0.get_height());
    const float2 spot = pos_up(in, f) / f.size * cells;
    const float2 cell = floor(spot);
    const float2 in_cell = spot - cell;
    const float crisp = f.size.x / (cells.x * f.px);
    const float2 toward_low = clamp(in_cell * crisp - 0.5, -0.5, 0.0);
    const float2 toward_high = clamp((in_cell - 1.0) * crisp + 0.5, 0.0, 0.5);
    // A linear read at the point (cell + 0.5 + shift) of the sheet: the weights of the two cells on each axis.
    const float2 at = cell + 0.5 + toward_low + toward_high;
    const float2 base = floor(at - 0.5);
    const float2 share = at - 0.5 - base;
    const float3 a = at_cell(s0, base).rgb;
    const float3 b = at_cell(s0, base + float2(1.0, 0.0)).rgb;
    const float3 c = at_cell(s0, base + float2(0.0, 1.0)).rgb;
    const float3 d = at_cell(s0, base + 1.0).rgb;
    return float4(mix(mix(a, b, share.x), mix(c, d, share.x), share.y), 1.0);
}
