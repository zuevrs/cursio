// Garden Beetles. A small handheld-console pixel garden behind the conversation: paving tiles in rows, moss in the joints, nine beetles and ladybirds that walk the two side margins a pixel at a time
// leaving dotted footprints, three of them pushing a keycap, two files of ants along the cracks, two butterflies (moths at night) hopping between plants, dew, and a few motes on the air.
// A pointer brought near makes the walkers leave what they are doing, bolt to the nearest plant and tuck under it, two eyes among the leaves watching it; when it is quiet a head peeps out and they walk back.
// The stag beetle alone stands its ground and snaps its jaws.
// The whole window is one small screen of six-point pixels. A tiny sheet of 8-bit texels (`sim`, 16 by 5) remembers for each bug where it is on its loop and how scared it is; a second sheet (`draw`) holds the
// finished pixel picture, one texel a pixel, and keeps the age of each footprint in its alpha; the last pass only enlarges that with crisp edges. Nothing here is a bitmap: each bug is a row-by-row width profile and a
// few rules, each plant three or four discs, and each colour one of sixteen.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's.
//
// What the host tells it: params[0] is the message box as shares of the picture (left, 0, right, top), zeros while it is not known.

constant float PX = 6.0;
constant int BUGS = 9;
constant int LEAVES = 12;
constant int MOTES = 6;
constant int WINGS = 2;
constant float TILE = 16.0;
constant float INK = 7.0;
constant float CREAM = 8.0;

// The two palettes of sixteen, in 0 to 255: the first sixteen are the dusk's, the second sixteen the patio's.
//  0 tile   1 tile, second tone   2 joint   3 fresh footprint   4 leaf shade   5 leaf   6 leaf light   7 ink   8 cream
//  9 red   10 orange   11 teal   12 mint   13 amber   14 plum   15 brown
// One row per bug: where it lives (0 the left margin, 1 the right, 2 the whole window), its kind (0 ladybird, 1 scarab, 2 stag beetle), the colour of its shell and the colour of its glint (CAST).
// One row per bug: pixels walked a second, where on its loop it starts, the keycap it pushes (0 none, 1 semicolon, 2 brace, 3 bracket) and the seconds between rests (GAIT).
// Each bug's loop: six corners as shares of its home (across, up), then the first again; every leg runs straight across or straight up (ROUTE).
// The big plants the bugs hide under: home, across, up, and which way it is turned (HIDES; 0 to 3 are quarter turns of a three-leaf plant, 4 is the lucky one).
// Half the width of each bug, row by row from the head: ladybird, scarab, stag beetle (GIRTH); the rows the three pairs of legs leave from, for each kind (HIPS).
constant float3 PAINT[32] = {
    float3(38, 56, 57),
    float3(41, 61, 62),
    float3(29, 44, 46),
    float3(68, 96, 94),
    float3(24, 68, 48),
    float3(40, 106, 74),
    float3(70, 148, 92),
    float3(7, 12, 14),
    float3(242, 233, 207),
    float3(217, 84, 63),
    float3(241, 154, 91),
    float3(43, 156, 151),
    float3(143, 224, 196),
    float3(232, 176, 74),
    float3(138, 99, 194),
    float3(154, 95, 60),
    float3(236, 229, 211),
    float3(230, 222, 201),
    float3(214, 204, 179),
    float3(191, 179, 148),
    float3(60, 122, 72),
    float3(99, 168, 90),
    float3(156, 207, 120),
    float3(42, 40, 54),
    float3(255, 250, 240),
    float3(216, 79, 60),
    float3(243, 154, 98),
    float3(42, 157, 150),
    float3(159, 227, 205),
    float3(230, 169, 58),
    float3(139, 98, 196),
    float3(163, 100, 62)
};
constant float4 CAST[9] = {
    float4(0, 0, 9, 10),
    float4(0, 1, 11, 12),
    float4(0, 0, 13, 8),
    float4(0, 2, 15, 13),
    float4(1, 0, 13, 8),
    float4(1, 0, 9, 10),
    float4(1, 1, 14, 12),
    float4(1, 1, 11, 12),
    float4(0, 1, 14, 12)
};
constant float4 GAIT[9] = {
    float4(7, 0.1, 0, 9),
    float4(5, 0.55, 0, 13),
    float4(7, 0.3, 0, 8),
    float4(5, 0.08, 2, 16),
    float4(6, 0.35, 0, 11),
    float4(7, 0.05, 0, 7),
    float4(5, 0.6, 0, 14),
    float4(5, 0.3, 3, 12),
    float4(5, 0.58, 1, 16)
};
constant float2 ROUTE[63] = {
    float2(0.34, 0.86),
    float2(0.66, 0.86),
    float2(0.66, 0.68),
    float2(0.5, 0.68),
    float2(0.5, 0.76),
    float2(0.34, 0.76),
    float2(0.34, 0.86),
    float2(0.66, 0.59),
    float2(0.34, 0.59),
    float2(0.34, 0.41),
    float2(0.66, 0.41),
    float2(0.66, 0.41),
    float2(0.66, 0.59),
    float2(0.66, 0.59),
    float2(0.34, 0.32),
    float2(0.66, 0.32),
    float2(0.66, 0.14),
    float2(0.5, 0.14),
    float2(0.5, 0.22),
    float2(0.34, 0.22),
    float2(0.34, 0.32),
    float2(0.125, 0.95),
    float2(0.86, 0.95),
    float2(0.86, 0.05),
    float2(0.125, 0.05),
    float2(0.125, 0.05),
    float2(0.125, 0.95),
    float2(0.125, 0.95),
    float2(0.66, 0.86),
    float2(0.34, 0.86),
    float2(0.34, 0.68),
    float2(0.66, 0.68),
    float2(0.66, 0.68),
    float2(0.66, 0.86),
    float2(0.66, 0.86),
    float2(0.34, 0.59),
    float2(0.5, 0.59),
    float2(0.5, 0.51),
    float2(0.66, 0.51),
    float2(0.66, 0.41),
    float2(0.34, 0.41),
    float2(0.34, 0.59),
    float2(0.66, 0.32),
    float2(0.34, 0.32),
    float2(0.34, 0.14),
    float2(0.66, 0.14),
    float2(0.66, 0.14),
    float2(0.66, 0.32),
    float2(0.66, 0.32),
    float2(0.875, 0.95),
    float2(0.14, 0.95),
    float2(0.14, 0.05),
    float2(0.875, 0.05),
    float2(0.875, 0.05),
    float2(0.875, 0.95),
    float2(0.875, 0.95),
    float2(0.125, 0.95),
    float2(0.86, 0.95),
    float2(0.86, 0.05),
    float2(0.125, 0.05),
    float2(0.125, 0.05),
    float2(0.125, 0.95),
    float2(0.125, 0.95)
};
constant float4 HIDES[12] = {
    float4(0, 0.5, 0.77, 0),
    float4(0, 0.5, 0.5, 1),
    float4(0, 0.5, 0.23, 2),
    float4(0, 0.125, 0.36, 3),
    float4(0, 0.8, 0.64, 2),
    float4(1, 0.5, 0.77, 1),
    float4(1, 0.5, 0.5, 3),
    float4(1, 0.5, 0.23, 4),
    float4(1, 0.875, 0.64, 0),
    float4(1, 0.2, 0.36, 2),
    float4(2, 0.45, 0.99, 2),
    float4(2, 0.6, 0.01, 0)
};
constant float3 GIRTH[13] = {
    float3(0, 0, 0),
    float3(0, 2, 0),
    float3(3, 3, 3),
    float3(4, 4, 4),
    float3(5, 5, 3),
    float3(6, 5, 5),
    float3(6, 5, 5),
    float3(6, 5, 5),
    float3(6, 5, 5),
    float3(6, 5, 5),
    float3(5, 4, 4),
    float3(4, 3, 3),
    float3(0, 0, 0)
};
constant float3 HIPS[3] = {
    float3(5, 7, 9),
    float3(3, 6, 9),
    float3(3, 6, 9)
};

inline float pick(float3 v, float kind) { return kind < 0.5 ? v.x : kind < 1.5 ? v.y : v.z; }

// A number from 0 up to 1 for a pair of whole numbers: a bit mixer of shifts, adds and exclusive-ors only.
inline float grit(float a, float b) {
    uint h = uint(int(a)) + (uint(int(b)) << 11) + 7717u;
    h += h << 14;
    h ^= h >> 8;
    h += h << 7;
    h ^= h >> 20;
    h += h << 18;
    h ^= h >> 22;
    h += h << 2;
    h ^= h >> 9;
    h += h << 23;
    h ^= h >> 7;
    return float(h) / 4294967296.0;
}
inline float wrap(float x, float y) { return x - y * floor(x / y); }

// Cells of the picture's sheet, counted from its lower left; a read beyond gives the nearest edge.
inline float2 cell_of(texture2d<float> t, float2 pos) { return float2(floor(pos.x), float(t.get_height()) - 1.0 - floor(pos.y)); }
inline float4 at_cell(texture2d<float> t, float2 cell) {
    const int x = clamp(int(floor(cell.x)), 0, int(t.get_width()) - 1);
    const int y = clamp(int(floor(cell.y)), 0, int(t.get_height()) - 1);
    return t.read(uint2(uint(x), t.get_height() - 1u - uint(y)));
}
// A texel of the small sheet of bugs: column, row, as they are written.
inline float4 sim_at(texture2d<float> t, float column, float row) { return t.read(uint2(uint(clamp(column, 0.0, 15.0)), uint(clamp(row, 0.0, 4.0)))); }

// ---- the garden's geometry -------------------------------------------------------------------------------------------------------------------------------------------------
// How wide a home is, in pixels: the margins run from the window's edge to the message box, and are never taken as less than 36.
inline float room(float home, float W, float4 box) {
    const bool known = box.z - box.x > 0.05;
    return home < 0.5 ? max((known ? box.x : 0.26) * W, 36.0) : home < 1.5 ? max((known ? 1.0 - box.z : 0.26) * W, 36.0) : W;
}
inline float across(float home, float share, float W, float4 box) {
    const float wide = room(home, W, box);
    return floor(home < 0.5 ? share * wide : home < 1.5 ? W - wide + share * wide : share * W);
}

// The pixel a given number of steps along bug i's loop, and which way the loop heads there: (x, y, head x, head y).
inline float4 spot(float i, float home, float steps, float W, float H, float4 box) {
    float x = 0.0;
    float y = 0.0;
    float head_x = 0.0;
    float head_y = 1.0;
    float done = 0.0;
    for (int k = 0; k < 6; k++) {
        const float2 a = ROUTE[int(i) * 7 + k];
        const float2 b = ROUTE[int(i) * 7 + k + 1];
        const float ax = across(home, a.x, W, box);
        const float ay = floor(a.y * H);
        const float bx = across(home, b.x, W, box);
        const float by = floor(b.y * H);
        const float leg = abs(bx - ax) + abs(by - ay);
        if (steps >= done && steps < done + leg) {
            const float into = floor(steps - done);
            head_x = sign(bx - ax);
            head_y = sign(by - ay);
            x = ax + head_x * into;
            y = ay + head_y * into;
        }
        done += leg;
    }
    return float4(x, y, head_x, head_y);
}
// Where an ant road runs in a margin: the up-and-down joint nearest the margin's middle.
inline float ant_lane(float road, float W, float4 box) { return floor(across(road, 0.5, W, box) / TILE + 0.5) * TILE; }

// An amount to add to an 8-bit lane this frame, as a whole number of its 255 steps: one more on some frames than on others, by the roll of the mixer, so that slow rates come out right at any frame rate and never stall.
inline float drip(constant Frame& f, float amount, float salt) { return floor(amount * 255.0 + grit(float(f.frame), salt)) / 255.0; }
// Two bytes for a whole number up to 65535.
inline float low(float n) { return (n - floor(n / 256.0) * 256.0) / 255.0; }
inline float high(float n) { return floor(n / 256.0) / 255.0; }
inline float whole(float lo, float hi) { return floor(lo * 255.0 + 0.5) + floor(hi * 255.0 + 0.5) * 256.0; }

// ---- the bugs' sheet -------------------------------------------------------------------------------------------------------------------------------------------------------
// 16 by 5 texels. Column i is bug i. Row 0 keeps its state from frame to frame: the place on the loop (high byte, low byte), the dash (0 walking to 1 tucked under a leaf) and the nerves (1 just frightened, falling to 0 calm).
// Rows 1 to 4 are this frame's pose for the picture to read: where the bug is, where it left its loop, which way it faces (with whether it is bolting and whether it airs its wings), and where its keycap is.
// The seven columns past the bugs hold the ants' wariness: four stretches of road a texel, each four pixels long.
fragment float4 fs_beetles_sim(SCENE_ARGS) {
    const float column = floor(in.pos.x);
    const float row = floor(in.pos.y);
    const float i = column;
    const float W = float(s1.get_width());
    const float H = float(s1.get_height());
    const float4 box = f.params[0];
    const bool fresh = f.frame == 0u;
    const float dt = f.dt;
    const float time = f.time;

    // The seven spare columns: how wary each stretch of the two ant roads is. Wariness jumps up near a pointer and ebbs away slowly, so a pointer swept back and forth parts the file once instead of shaking it.
    if (i > 8.5) {
        if (row > 3.5) { return float4(0.0); }
        const float road = row < 1.5 ? 0.0 : 1.0;
        const float first4 = ((i - 9.0) * 2.0 + row - road * 2.0) * 4.0;
        const float4 was = sim_at(s0, column, row);
        float wary[4] = { was.r, was.g, was.b, was.a };
        const float lane = ant_lane(road, W, box);
        for (int k = 0; k < 4; k++) {
            const float up = (first4 + float(k)) * 4.0 + 2.0;
            const float rx = lane + wrap(floor(up / TILE), 2.0) * (TILE / 2.0);
            float near = 0.0;
            for (uint p = 0; p < f.count; p++) {
                const Pointer finger = f.pointers[p];
                const float ax = finger.at.x / PX - rx;
                const float ay = finger.at.y / PX - up;
                if (finger.gone < 0.3 && ax * ax + ay * ay < 170.0) { near = 1.0; }
            }
            wary[k] = fresh ? 0.0 : wary[k] + clamp(near - wary[k], -drip(f, dt / 1.6, i * 8.0 + float(k)), dt / 0.12);
        }
        return float4(wary[0], wary[1], wary[2], wary[3]);
    }

    const float4 who = CAST[int(i)];
    const float4 how = GAIT[int(i)];
    const float4 kept = sim_at(s0, i, 0.0);
    float place = whole(kept.g, kept.r) / 65536.0;
    float dash = kept.b;
    float nerves = kept.a;
    if (fresh) {
        place = how.y;
        dash = 0.0;
        nerves = 0.0;
    }

    // The loop's length, then where this place on it falls.
    float lap = 0.0;
    for (int k = 0; k < 6; k++) {
        const float2 a = ROUTE[int(i) * 7 + k];
        const float2 b = ROUTE[int(i) * 7 + k + 1];
        lap += abs(across(who.x, b.x, W, box) - across(who.x, a.x, W, box)) + abs(floor(b.y * H) - floor(a.y * H));
    }
    const float walked = place * lap;
    const float4 here = spot(i, who.x, walked, W, H, box);
    const float home_x = here.x;
    const float home_y = here.y;
    // The keycap a bug pushes rides eleven steps further along the same loop, so it turns each corner first.
    const float4 capped = spot(i, who.x, wrap(walked + 11.0, max(lap, 1.0)), W, H, box);

    // The nearest plant, counted in steps across plus steps up.
    float leaf_x = home_x;
    float leaf_y = home_y;
    float nearest = 100000.0;
    for (int j = 0; j < LEAVES; j++) {
        const float4 h = HIDES[j];
        const float x = across(h.x, h.y, W, box);
        const float y = floor(h.z * H);
        const float far = abs(x - home_x) + abs(y - home_y);
        if (far < nearest) {
            nearest = far;
            leaf_x = x;
            leaf_y = y;
        }
    }
    // Each bug has its own spot under a plant, so two that share one do not sit on the same pixels.
    leaf_x += (wrap(i, 3.0) - 1.0) * 3.0;
    leaf_y += (floor(i / 3.0) - 1.0) * 2.0;

    // The dash is L-shaped: the longer leg first, then the shorter.
    const float run_x = leaf_x - home_x;
    const float run_y = leaf_y - home_y;
    const float run_length = abs(run_x) + abs(run_y);
    const bool wide = abs(run_x) >= abs(run_y);
    const float far_along = floor(dash * run_length + 0.5);
    const float first_leg = wide ? abs(run_x) : abs(run_y);
    const float on_first = min(far_along, first_leg);
    const float on_second = far_along - on_first;
    const float x = home_x + sign(run_x) * (wide ? on_first : on_second);
    const float y = home_y + sign(run_y) * (wide ? on_second : on_first);
    const bool in_first = far_along < first_leg || run_length - first_leg < 0.5;
    const float run_head_x = (wide ? in_first : !in_first) ? sign(run_x) : 0.0;
    const float run_head_y = (wide ? in_first : !in_first) ? 0.0 : sign(run_y);

    // Who is near? Each live pointer frightens a circle; a press reaches further, a pointer over the app's own panels less far, and every extra pointer widens all of them.
    float live = 0.0;
    for (uint p = 0; p < f.count; p++) { live += 1.0 - step(0.3, f.pointers[p].gone); }
    float fright = 0.0;
    for (uint p = 0; p < f.count; p++) {
        const Pointer finger = f.pointers[p];
        const float fx = finger.at.x / PX;
        const float fy = finger.at.y / PX;
        const float reach = (17.0 + 9.0 * finger.down) * (1.0 - 0.3 * finger.over) * (1.0 + 0.25 * max(live - 1.0, 0.0));
        const float from_bug = sqrt((fx - x) * (fx - x) + (fy - y) * (fy - y));
        const float from_home = sqrt((fx - home_x) * (fx - home_x) + (fy - home_y) * (fy - home_y));
        if (finger.gone < 0.3 && (from_bug < reach || from_home < reach * 0.8)) { fright = 1.0; }
    }

    // Frightened: nerves jump to 1. Left alone they settle: tucked until 0.5, peeking until 0.14, then home. The stag beetle is the brave one: it never runs, it stops where it is and snaps its jaws.
    nerves = fright > 0.5 ? 1.0 : max(0.0, nerves - drip(f, dt / 3.6, i));
    const bool brave = who.y > 1.5;
    const float peek = clamp(1.0 - 8.0 / max(run_length, 1.0), 0.0, 1.0);
    const float goal = brave ? 0.0 : nerves > 0.5 ? 1.0 : nerves > 0.14 ? peek : 0.0;
    // It bolts at 90 pixels a second however far the plant is, edges out to peek at 16, and walks home at its own pace.
    const float pace = drip(f, (goal > dash ? 90.0 : goal > 0.001 ? 16.0 : how.x) * dt / max(run_length, 1.0), i + 40.0);
    dash += clamp(goal - dash, -pace, pace);

    // Walk on only when calm, with a short rest every so often.
    const float beat = fract(time / how.w + how.y * 7.0);
    float stride = step(0.2, beat);
    // Bugs 3 and 8 share a loop: whichever comes up close behind the other waits for it to move on.
    if (i == 3.0 || i == 8.0) {
        const float4 mate = sim_at(s0, i == 3.0 ? 8.0 : 3.0, 0.0);
        const float ahead = fract(whole(mate.g, mate.r) / 65536.0 - place) * lap;
        if (ahead < 32.0) { stride = 0.0; }
    }
    // In the middle of a rest a ladybird lifts its wing cases for a moment.
    const bool calm = dash < 0.002 && nerves < (brave ? 0.5 : 0.002);
    const float airing = calm && beat > 0.05 && beat < 0.15 ? 1.0 : 0.0;
    if (calm) { place = fract(place + stride * how.x * dt / max(lap, 1.0)); }

    // Which way it faces: along its loop, along the dash on the way in, and outward while tucked or coming out.
    float face_x = here.z;
    float face_y = here.w;
    if (dash > 0.002 && run_length > 0.5) {
        const float inward = goal > dash + 0.002 ? 1.0 : -1.0;
        face_x = run_head_x * inward;
        face_y = run_head_y * inward;
    }
    const float facing = face_y > 0.5 ? 0.0 : face_x > 0.5 ? 1.0 : face_y < -0.5 ? 2.0 : 3.0;

    const float steps = floor(place * 65536.0);
    if (row < 0.5) { return float4(high(steps), low(steps), dash, nerves); }
    if (row < 1.5) { return float4(low(x), high(x), low(y), high(y)); }
    if (row < 2.5) { return float4(low(home_x), high(home_x), low(home_y), high(home_y)); }
    if (row < 3.5) { return float4(facing / 3.0, goal > 0.999 ? 1.0 : 0.0, 0.0, airing); }
    return float4(low(capped.x), high(capped.x), low(capped.y), high(capped.y));
}

// ---- the drawing rules -----------------------------------------------------------------------------------------------------------------------------------------------------
// Each returns a code, not a colour: 0 nothing, 1 ink, 2 body, 3 sheen, 4 cream, and for a bug 5 is a leg or a feeler.

// One pixel of a bug seen from above with its head up. `side` is pixels right of its middle, `row` counts from 0 at the head to 12 at the tail, `legs` is 0 or 1 (the two frames of its gait), `twitch` is 1 while the feeler
// on this side is flicked, `airing` is 1 while a ladybird holds its wing cases open.
inline float bug_pixel(float kind, float side, float row, float legs, float twitch, float airing) {
    const float lat = abs(side);
    const float wide = pick(GIRTH[clamp(int(row), 0, 12)], kind);
    const float above = pick(GIRTH[clamp(int(row) - 1, 0, 12)], kind);
    const float below = pick(GIRTH[clamp(int(row) + 1, 0, 12)], kind);
    float code = 0.0;
    if (row > 0.5 && row < 11.5 && lat < wide) {
        const bool rim = lat > wide - 1.5 || lat >= above || lat >= below;
        code = rim ? 1.0 : 2.0;
        if (!rim) {
            if (kind < 0.5) {
                // Ladybird: dark head with two pale eyes, a seam and three spots a side.
                if (row < 3.5) { code = 1.0; }
                if (row == 3.0 && lat == 2.0) { code = 4.0; }
                if (row > 3.5 && lat == 0.0) { code = 1.0; }
                if ((row == 5.0 && lat == 2.0) || (row == 7.0 && lat == 3.0) || (row == 9.0 && lat == 2.0)) { code = 1.0; }
                // Wing cases lifted: the wings show down the middle.
                if (airing > 0.5 && row > 5.5 && lat == 1.0) { code = 3.0; }
            } else if (kind < 1.5) {
                // Scarab: small dark head, a bright collar, a seam and one groove of sheen down each wing case.
                if (row < 2.5) { code = 1.0; }
                if (row == 2.0 && lat == 1.0) { code = 4.0; }
                if (row > 2.5 && row < 4.5) { code = 3.0; }
                if (row > 4.5 && lat == 0.0) { code = 1.0; }
                // The sheen slides a row with every step, as it would on a polished shell.
                if (row > 5.5 + legs && row < 8.5 + legs && lat == 2.0) { code = 3.0; }
            } else {
                // Stag beetle: broad head with pale eyes, a narrow waist, a seam, sheen on the shoulders.
                if (row == 3.0 && lat == 2.0) { code = 4.0; }
                if (row == 4.0) { code = 1.0; }
                if (row > 4.5 && lat == 0.0) { code = 1.0; }
                if (row > 5.5 && row < 8.5 && lat == 3.0) { code = 3.0; }
            }
        }
        // A ladybird airing its wings shows their tips past its tail.
        if (kind < 0.5 && airing > 0.5 && row == 11.0 && lat < 2.5 && lat > 0.5) { code = 4.0; }
    }
    // Legs: one pixel at the hip, one beyond it a row ahead or behind. Front and hind legs of one side move with the middle leg of the other, and the two frames swap them.
    const float right = side > 0.0 ? 1.0 : 0.0;
    const float3 hip = HIPS[int(kind)];
    for (int j = 0; j < 3; j++) {
        const float at = j == 0 ? hip.x : j == 1 ? hip.y : hip.z;
        const float reach = pick(GIRTH[clamp(int(at), 0, 12)], kind);
        const float swing = wrap(float(j) + right + legs, 2.0) * 2.0 - 1.0;
        if ((row == at && lat == reach) || (row == at + swing && lat == reach + 1.0)) { code = 5.0; }
    }
    // Feelers (and the stag's jaws, which close when it twitches).
    if (kind < 0.5) {
        if (row == 1.0 && lat == 1.0) { code = 5.0; }
        if (row == 0.0 && lat == 2.0 - twitch) { code = 5.0; }
    } else if (kind < 1.5) {
        if (row == 0.0 && lat == 2.0 && twitch < 0.5) { code = 5.0; }
        if (row == 1.0 && lat == 3.0 && twitch > 0.5) { code = 5.0; }
    } else {
        // The jaws take the sheen colour so they show on dark paving too.
        if (row == 1.0 && lat == 3.0) { code = 3.0; }
        if (row == 0.0 && (lat == 3.0 - twitch || lat == 2.0 - twitch)) { code = 3.0; }
    }
    return code;
}

// A pale keycap seven pixels wide and nine tall with a sign on it. x and y count from its lower left.
inline float keycap(float mark, float x, float y) {
    if (x < 0.0 || x > 6.0 || y < 0.0 || y > 8.0) { return 0.0; }
    const bool edge_x = x == 0.0 || x == 6.0;
    const bool edge_y = y == 0.0 || y == 8.0;
    if (edge_x && edge_y) { return 0.0; }
    if (edge_x || edge_y) { return 1.0; }
    const float col = x - 2.0;
    const float row_up = y - 2.0;
    bool on = false;
    if (col >= 0.0 && col <= 2.0 && row_up >= 0.0 && row_up <= 4.0) {
        if (mark < 1.5) {
            // a semicolon
            on = (col == 1.0 && (row_up == 4.0 || row_up == 2.0 || row_up == 1.0)) || (col == 0.0 && row_up == 0.0);
        } else if (mark < 2.5) {
            // an opening brace
            on = (col == 2.0 && (row_up == 4.0 || row_up == 0.0)) || (col == 1.0 && row_up != 2.0) || (col == 0.0 && row_up == 2.0);
        } else {
            // a closing bracket
            on = col == 2.0 || (col == 1.0 && (row_up == 4.0 || row_up == 0.0));
        }
    }
    return on ? 1.0 : 4.0;
}

// One pixel of a big plant, measured from its middle. `turn` 0 to 3 is a quarter turn; 4 has four leaves. Codes: 1 shade, 2 leaf, 3 light, 4 a glinting drop of dew (only while `dew` is 1).
inline float plant(float turn, float x0, float y0, float dew) {
    const float x = turn < 0.5 ? x0 : turn < 1.5 ? -y0 : turn < 2.5 ? -x0 : turn < 3.5 ? y0 : x0;
    const float y = turn < 0.5 ? y0 : turn < 1.5 ? x0 : turn < 2.5 ? -y0 : turn < 3.5 ? -x0 : y0;
    const bool lucky = turn > 3.5;
    // Squared distance to each leaflet's middle.
    const float top_y = lucky ? 5.0 : 4.0;
    const float top = x * x + (y - top_y) * (y - top_y);
    const float west = lucky ? (x + 5.0) * (x + 5.0) + y * y : (x + 4.0) * (x + 4.0) + (y + 3.0) * (y + 3.0);
    const float east = lucky ? (x - 5.0) * (x - 5.0) + y * y : (x - 4.0) * (x - 4.0) + (y + 3.0) * (y + 3.0);
    const float south = lucky ? x * x + (y + 5.0) * (y + 5.0) : 1000.0;
    const float nearest = min(min(top, west), min(east, south));
    float code = 0.0;
    if (nearest <= 17.0) {
        code = nearest >= 11.0 ? 1.0 : 2.0;
        // A dark crease where two leaflets of the three meet: where the nearest two are all but equally near.
        const float second = top + west + east - nearest - max(max(top, west), east);
        if (!lucky && second - nearest < 2.5) { code = 1.0; }
        // The pale chevron each leaflet wears, two pixels out from the middle of the plant.
        if (code == 2.0 && nearest >= 3.0 && nearest <= 6.0
            && ((top == nearest && y < top_y) || (south == nearest && y > -5.0) || (west == nearest && x > (lucky ? -5.0 : -4.0)) || (east == nearest && x < (lucky ? 5.0 : 4.0)))) { code = 3.0; }
    }
    if (dew > 0.5 && x == -1.0 && y == (lucky ? 6.0 : 5.0)) { code = 4.0; }
    // The stalk, from the middle out between the two lower leaflets.
    if (!lucky && code == 0.0 && ((x == 0.0 && y < 0.0 && y > -7.5) || (x == 1.0 && y == -8.0))) { code = 1.0; }
    return code;
}

// A small plant sprig, five pixels square, from its lower left: 1 dark, 2 leaf.
inline float sprig(float x, float y) {
    if (x < 0.0 || x > 4.0 || y < 0.0 || y > 4.0) { return 0.0; }
    if (x == 2.0 && y < 2.5) { return 1.0; }
    if ((y == 3.0 && x != 2.0) || (y == 2.0 && (x == 1.0 || x == 3.0)) || (y == 4.0 && (x == 0.0 || x == 4.0))) { return 2.0; }
    return 0.0;
}

// ---- the picture's sheet ---------------------------------------------------------------------------------------------------------------------------------------------------
// The finished pixel picture, one texel per big pixel. rgb is the colour; alpha is how fresh the footprint on that pixel is.
fragment float4 fs_beetles_draw(SCENE_ARGS) {
    const float2 cell = cell_of(s0, in.pos.xy);
    const float x = cell.x;
    const float y = cell.y;
    const float W = float(s0.get_width());
    const float H = float(s0.get_height());
    const float4 box = f.params[0];
    const float time = f.time;
    const float dt = f.dt;
    const float day = 1.0 - f.dark;

    // Paving: rows of tiles, every other row shifted half a tile, one tile in three a shade off.
    const float course = floor(y / TILE);
    const float shifted = x + wrap(course, 2.0) * (TILE / 2.0);
    const float tile = floor(shifted / TILE);
    const float in_x = shifted - tile * TILE;
    const float in_y = y - course * TILE;
    const float roll = grit(tile, course);
    float slot = roll < 0.3 ? 1.0 : 0.0;
    if (in_x == 0.0 || in_y == 0.0) { slot = 2.0; }
    // A chipped corner here and there, a hairline crack across one tile in ten, and moss in the joints.
    if (roll > 0.86 && ((in_x == 1.0 && in_y == 1.0) || (in_x == 2.0 && in_y == 1.0) || (in_x == 1.0 && in_y == 2.0))) { slot = 2.0; }
    const float flaw = grit(tile + 53.0, course + 7.0);
    if (flaw < 0.1 && in_x > 3.5 && in_x < 10.5 && in_x + floor(flaw * 60.0) == in_y + 4.0 + floor(in_x / 4.0)) { slot = 2.0; }
    const bool mossy = slot == 2.0 && flaw > 0.8 && grit(x, y) < 0.2;

    // Moss is the quiet green of each palette: the pale one by day, the deep one at dusk.
    if (mossy) { slot = day > 0.5 ? 6.0 : 4.0; }

    // Footprints fade in two steps. They lie on the paving, under everything that grows or walks. A print lasts about seven seconds.
    float print = max(at_cell(s0, cell).a - drip(f, dt / 7.0, x * 7.0 + y * 131.0), 0.0);
    if (print > 0.5) { slot = 3.0; }
    else if (print > 0.1 && slot != 2.0) { slot = 2.0; }

    // Small plant sprigs grow out of some joints.
    const float lot = grit(tile + 31.0, course + 17.0);
    if (lot < 0.16) {
        const float s = sprig(in_x - floor(lot * 60.0), in_y + 2.0 - floor(lot * 12.0));
        if (s > 0.5) { slot = 5.0; }
    }
    const float lot2 = grit(tile + 5.0, course + 71.0);
    if (lot2 < 0.08) {
        const float s = sprig(in_x - 6.0 - floor(lot2 * 90.0), in_y - 7.0 - floor(lot2 * 60.0));
        if (s > 0.5) { slot = s < 1.5 ? 5.0 : 6.0; }
    }
    // And, rarely, a four-petalled flower.
    const float lot3 = grit(tile + 97.0, course + 41.0);
    if (lot3 < 0.07) {
        const float petal_x = abs(in_x - 4.0 - floor(lot3 * 120.0));
        const float petal_y = abs(in_y - 5.0 - floor(lot3 * 100.0));
        if (petal_x + petal_y == 1.0) { slot = 14.0; }
        if (petal_x + petal_y == 0.0) { slot = 13.0; }
    }

    // Two files of ants follow the cracks up one margin and down the other: up a joint, along to the next, up again. Near a pointer they break file to either side, and drift back into line when it has gone.
    for (int side = 0; side < 2; side++) {
        const float lane = ant_lane(float(side), W, box);
        const float jog = wrap(course, 2.0) * (TILE / 2.0);
        const float off = x - lane - jog;
        // How wary this stretch of road is, from the sheet's spare texels.
        const float stretch = min(floor(y / 4.0), 55.0);
        const float4 kept = sim_at(s1, 9.0 + floor(stretch / 8.0), float(side) * 2.0 + floor(wrap(stretch, 8.0) / 4.0));
        const float which = wrap(stretch, 4.0);
        const float shy = which < 0.5 ? kept.r : which < 1.5 ? kept.g : which < 2.5 ? kept.b : kept.a;
        // How far along the road this pixel is: 24 to a course, 16 up the joint and 8 along to the next.
        const bool on_joint = in_y > 0.5 || off == 0.0;
        const float along = on_joint ? course * 24.0 + in_y : course * 24.0 - 8.0 + (wrap(course, 2.0) > 0.5 ? x - lane : lane + TILE / 2.0 - x);
        const bool on_link = in_y == 0.0 && x >= lane && x <= lane + TILE / 2.0;
        // The road is cut into places of seven pixels; seven in ten hold an ant, somewhere in the first four pixels of its place, so the file is ragged and not a dashed line.
        const float march = along + (side == 0 ? -1.0 : 1.0) * time * 5.0;
        const float ant = floor(march / 7.0);
        const float luck = grit(ant, float(side) + 3.0);
        const float part = march - ant * 7.0 - wrap(floor(luck * 29.0), 4.0);
        const float stray = floor(shy * 3.0 + 0.5) * (wrap(ant, 2.0) * 2.0 - 1.0);
        if (luck > 0.3 && ((on_joint && off == stray) || (on_link && !on_joint && shy < 0.1))) {
            // Tail, then head, then (for one in three) the crumb it carries in front.
            const float front = side == 0 ? part : 2.999 - part;
            if (front >= 0.0 && front < 1.0) { slot = 15.0; }
            else if (front >= 1.0 && front < 2.0) { slot = day > 0.5 ? INK : 15.0; }
            else if (front >= 2.0 && front < 3.0 && luck > 0.75) { slot = luck > 0.92 ? 12.0 : CREAM; }
        }
    }

    // Shadows first: every plant, keycap and bug darkens the paving one pixel down and to the right.
    float shade = 0.0;
    for (int j = 0; j < LEAVES; j++) {
        const float4 h = HIDES[j];
        const float lx = x - 1.0 - across(h.x, h.y, W, box);
        const float ly = y + 1.0 - floor(h.z * H);
        if (abs(lx) < 10.5 && abs(ly) < 10.5 && plant(h.w, lx, ly, 0.0) > 0.5) { shade = 1.0; }
    }

    // Where the pointers are, taken together: tucked bugs glance that way.
    float seen_x = 0.0;
    float seen = 0.0;
    for (uint p = 0; p < f.count; p++) {
        const float live = f.pointers[p].gone < 0.3 ? 1.0 : 0.0;
        seen_x += live * f.pointers[p].at.x / PX;
        seen += live;
    }

    float alarm = 0.0;
    float watching = 0.0;
    float limb = 0.0;
    for (int i = 0; i < BUGS; i++) {
        const float4 state = sim_at(s1, float(i), 0.0);
        const float4 here = sim_at(s1, float(i), 1.0);
        const float4 home = sim_at(s1, float(i), 2.0);
        const float4 pose = sim_at(s1, float(i), 3.0);
        const float4 who = CAST[i];
        const float4 how = GAIT[i];
        const float bx = whole(here.r, here.g);
        const float by = whole(here.b, here.a);
        const float hx = whole(home.r, home.g);
        const float hy = whole(home.b, home.a);
        const float dash = state.b;
        const float facing = floor(pose.r * 3.0 + 0.5);
        const float fx = facing == 1.0 ? 1.0 : facing == 3.0 ? -1.0 : 0.0;
        const float fy = facing == 0.0 ? 1.0 : facing == 2.0 ? -1.0 : 0.0;
        const float dx = x - bx;
        const float dy = y - by;
        // Where a margin is too slim for a lane around the patches, the keycap pushers stay away.
        const bool shown = how.z < 0.5 || room(who.x, W, box) > 50.0;

        // Stamp a footprint under the tail on every third step, left foot and right foot in turn.
        const float trod = fx != 0.0 ? bx : by;
        const float foot = wrap(floor(trod / 3.0), 2.0) * 2.0 - 1.0;
        if (shown && dash < 0.97 && wrap(trod, 3.0) < 0.5 && dx == -3.0 * fx + 2.0 * foot * fy && dy == -3.0 * fy - 2.0 * foot * fx) { print = 1.0; }

        // The keycap it pushes: the sheet keeps it eleven steps ahead on the loop, and there it stays when the bug bolts.
        if (shown && how.z > 0.5) {
            const float4 cap = sim_at(s1, float(i), 4.0);
            const float kx = whole(cap.r, cap.g);
            const float ky = whole(cap.b, cap.a);
            const float k = keycap(how.z, x - kx + 3.0, y - ky + 4.0);
            if (k > 0.5) { slot = k > 3.5 ? CREAM : INK; }
            else if (keycap(how.z, x - kx + 2.0, y - ky + 5.0) > 0.5) { shade = 1.0; }
        }
        // Four specks of dust lie where it bolted from while a pointer is near, and for about a second after.
        const bool bolted = shown && state.a > 0.75 && dash > 0.05;
        if (bolted && ((x == hx - 6.0 && y == hy - 1.0) || (x == hx + 5.0 && y == hy + 2.0) || (x == hx - 1.0 && y == hy - 6.0) || (x == hx + 6.0 && y == hy - 2.0))) { slot = 3.0; }

        if (shown && abs(dx) < 7.5 && abs(dy) < 7.5) {
            const float row = 6.0 - (dx * fx + dy * fy);
            const float side = dx * fy - dy * fx;
            // Feelers flick now and then, each side in its own time. A stag beetle with a pointer near snaps its jaws.
            const float beat = grit(floor(time + float(i) * 0.37), float(i) * 13.0 + 3.0);
            const float flick = side < 0.0 ? step(0.82, beat) : 1.0 - step(0.16, beat);
            const float twitch = who.y > 1.5 && state.a > 0.5 ? step(0.5, fract(time)) : flick;
            // Its legs swap every four pixels walked, feet to the ground: under one full swing a second at every pace a bug walks its loop or walks home.
            const float stepping = wrap(floor((bx + by) / 4.0), 2.0);
            // Bolting, it is drawn as a smear: a dark head and the rest of its shape in its shell colour, with no outline, legs or markings.
            const bool bolting = pose.g > 0.5 && dash < 0.97;
            const float code = bug_pixel(who.y, side, row, stepping, twitch, pose.a);
            // Its shadow: bare paving is shaded where the bug covers the pixel up and to the left of it.
            if (code < 0.5 && bug_pixel(who.y, side - fy - fx, row + fx - fy, stepping, twitch, pose.a) > 0.5) { shade = 1.0; }
            if (bolting && code > 0.5) {
                shade = 0.0;
                if (code < 4.5) { slot = row < (who.y < 0.5 ? 3.5 : 2.5) ? INK : who.z; }
            } else if (code > 0.5) {
                shade = 0.0;
                // Legs and feelers are ink by day and brown at dusk, where ink would vanish into the paving.
                slot = code < 1.5 ? INK : code < 2.5 ? who.z : code < 3.5 ? (who.y < 0.5 ? 10.0 : who.w) : code < 4.5 ? CREAM : day > 0.5 ? INK : 15.0;
                // One glint, always from the upper left of the screen whichever way the bug is turned.
                const float gx = dx + 2.0 * fx;
                const float gy = dy + 2.0 * fy;
                if (code == 2.0 && ((gx == -2.0 && gy == 2.0) || (gx == -3.0 && gy == 1.0))) { slot = who.w; }
                // And a shade along the lower right, borrowed from a darker colour of the palette.
                if (code == 2.0 && gx - gy > 3.5) { slot = who.z == 9.0 ? 15.0 : who.z == 13.0 ? 10.0 : who.z == 11.0 ? 5.0 : who.z; }
            }
        }
        // Tucked under its plant it keeps watch: two pale eyes among the leaves that blink and glance toward the pointers, and the tips of its feelers above them.
        if (shown && dash > 0.97) {
            const float glance = seen < 0.5 ? 0.0 : seen_x / seen - bx > 6.0 ? 1.0 : seen_x / seen - bx < -6.0 ? -1.0 : 0.0;
            if (y == by && abs(dx - glance) == 1.0 && fract(time * 0.37 + float(i) * 0.31) > 0.07) { watching = 1.0; }
            if (y == by + 2.0 && abs(dx) == 2.0) { limb = 1.0; }
        }
        // A startled mark stands where it bolted from, and stays there as long as the dust does.
        if (bolted) {
            const float ex = x - hx - 6.0;
            const float ey = y - hy - 5.0;
            if (ex >= 0.0 && ex <= 2.0 && ey >= 0.0 && ey <= 6.0) { alarm = ex == 1.0 && (ey == 1.0 || ey > 2.5) && ey < 5.5 ? 2.0 : 1.0; }
        }
    }

    // A shadow only darkens bare paving.
    if (shade > 0.5 && (slot < 1.5 || slot == 3.0)) { slot = 2.0; }

    // The big plants lie over everything that walks. Now and then a drop of dew on one catches the light.
    for (int j = 0; j < LEAVES; j++) {
        const float4 h = HIDES[j];
        const float lx = x - across(h.x, h.y, W, box);
        const float ly = y - floor(h.z * H);
        if (abs(lx) < 10.5 && abs(ly) < 10.5) {
            const float code = plant(h.w, lx, ly, fract(time * 0.13 + float(j) * 0.37) < 0.06 ? 1.0 : 0.0);
            if (code > 0.5) { slot = code < 1.5 ? 4.0 : code < 2.5 ? 5.0 : code < 3.5 ? 6.0 : CREAM; }
        }
    }
    if (limb > 0.5) { slot = day > 0.5 ? INK : 15.0; }
    if (watching > 0.5) { slot = CREAM; }
    if (alarm > 0.5) { slot = alarm > 1.5 ? 13.0 : INK; }

    // Two butterflies (moths, by night) flit from plant to plant in their own margin: a few seconds perched with slow wings, then a hop in an arc. A pointer nearby pushes them off course.
    for (int b = 0; b < WINGS; b++) {
        const float hop = time / 9.0 + float(b) * 0.45;
        const float leg = floor(hop);
        const float part = fract(hop);
        const float4 from = HIDES[b * 5 + int(wrap(leg, 5.0))];
        const float4 to = HIDES[b * 5 + int(wrap(leg + 1.0, 5.0))];
        const float flight = clamp((part - 0.6) / 0.4, 0.0, 1.0);
        const float glide = flight * flight * (3.0 - 2.0 * flight);
        const float lift = 4.0 * glide * (1.0 - glide);
        float wx = mix(across(from.x, from.y, W, box), across(to.x, to.y, W, box), glide) + 1.0;
        float wy = mix(floor(from.z * H), floor(to.z * H), glide) + 3.0 + lift * 9.0;
        for (uint p = 0; p < f.count; p++) {
            const Pointer finger = f.pointers[p];
            const float ax = wx - finger.at.x / PX;
            const float ay = wy - finger.at.y / PX;
            const float away = sqrt(ax * ax + ay * ay);
            // The push eases off over the second a lifted pointer lingers, so the butterfly glides back.
            const float push = clamp(1.0 - finger.gone, 0.0, 1.0) * clamp(1.0 - away / 24.0, 0.0, 1.0) * 12.0 / max(away, 1.0);
            wx += ax * push;
            wy += ay * push;
        }
        const float ux = x - floor(wx);
        const float uy = y - floor(wy);
        // Wings beat quickly in flight and slowly at rest: wide open, or folded to a sliver.
        const bool open_wings = fract(time * (flight > 0.001 && flight < 0.999 ? 1.0 : 0.6) + float(b) * 0.3) < 0.55;
        const float spread = abs(ux);
        // Its shadow falls further away the higher it flies.
        const float height = 2.0 + floor(lift * 3.0);
        const float sx = abs(ux - height);
        const float sy = uy + height;
        if (sy >= -1.0 && sy <= 1.0 && (sx == 0.0 || (open_wings ? sx <= 2.0 && !(sx == 2.0 && sy == -1.0) : sx == 1.0 && sy >= 0.0)) && (slot < 1.5 || slot == 3.0)) { slot = 2.0; }
        if (uy >= -1.0 && uy <= 1.0) {
            if (spread == 0.0) { slot = INK; }
            else if (open_wings && spread <= 2.0 && !(spread == 2.0 && uy == -1.0)) { slot = spread == 2.0 && uy == 1.0 ? CREAM : b == 0 ? 10.0 : 12.0; }
            else if (!open_wings && spread == 1.0 && uy >= 0.0) { slot = b == 0 ? 10.0 : 12.0; }
        }
    }

    // Six motes drift across on the air, one pixel each: fireflies at dusk, pollen by day. Each blinks out now and then.
    for (int m = 0; m < MOTES; m++) {
        const float from = grit(float(m), 11.0);
        const float level = grit(float(m), 29.0);
        const float speed = (from - 0.5) * 3.0;
        const float mx = floor(wrap(from * W + time * speed, W));
        const float my = floor(level * H + abs(fract(time * 0.11 + from) - 0.5) * 12.0);
        if (x == mx && y == my && fract(time * 0.19 + level) < 0.72) { slot = 13.0; }
    }

    const int index = int(slot);
    const float3 colour = mix(PAINT[index], PAINT[index + 16], day);
    return float4(colour / 255.0, print);
}

// ---- the picture -----------------------------------------------------------------------------------------------------------------------------------------------------------
// Each big pixel enlarged, with edges one screen pixel soft so they stay crisp at any sharpness.
fragment float4 fs_beetles_view(SCENE_ARGS) {
    const float2 cells = float2(s0.get_width(), s0.get_height());
    const float2 spot = pos_up(in, f) / f.size * cells;
    const float2 cell = floor(spot);
    const float2 part = spot - cell;
    const float grow = PX / f.px;
    const float2 lean = clamp(part * grow, 0.0, 0.5) - 0.5 + clamp((part - 1.0) * grow + 0.5, 0.0, 0.5);
    const float2 at = cell + 0.5 + lean;
    const float2 base = floor(at - 0.5);
    const float2 share = at - 0.5 - base;
    const float3 a = at_cell(s0, base).rgb;
    const float3 b = at_cell(s0, base + float2(1.0, 0.0)).rgb;
    const float3 c = at_cell(s0, base + float2(0.0, 1.0)).rgb;
    const float3 d = at_cell(s0, base + 1.0).rgb;
    return float4(mix(mix(a, b, share.x), mix(c, d, share.x), share.y), 1.0);
}
