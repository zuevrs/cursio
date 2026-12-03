// Field Lines. Technical pencil on lab graph paper, chalk on slate in the dark.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's.
// One pencil dash in every paper square turns along the field of two poles that wander in the side margins; six plotting compasses sit at the sheet's edges and graphite dust
// creeps where the field is strong. Every pointer is one more pole: a hover pushes like a north pole, a press like a south pole, and each is turned over once for every earlier
// pointer still there. A pointer lights nothing: it draws a thin ring under itself and makes the nearby dashes press a little harder.

constant float SQUARE = 28.0;                      // a paper square, in points
constant float2 FIRST_RULE = float2(14.0, 10.5);   // where the printed rules start, so that the middle of a 1512 x 945 window falls in the middle of a square
constant float SOFTEN = 500.0;                     // keeps a pole's field finite on the pole (points squared)
constant float REACH = 160.0;                      // a lone pole reads as a little under half strength this many points away

// How strong a field of this size reads: 0 far from every pole, 1 beside one.
inline float read_strength(float pull) {
    float s = pull * REACH;
    return saturate((s / (1.0 + s) - 0.3) * (1.0 / 0.45));
}

// What one pole adds to the field at a point.
inline float2 push(float2 from, float2 pole, float charge) {
    float2 d = from - pole;
    return d * (charge / (dot(d, d) + SOFTEN));
}

inline float between(float v, float low, float high) { return (v > low && v < high) ? 1.0 : 0.0; }

// Where a compass sits: the middle of a paper square, never nearer than 56 points to an edge of the window.
inline float2 seat(constant Frame& f, float2 share) {
    float2 p = clamp(f.size * share, float2(56.0), f.size - 56.0);
    return (floor((p - FIRST_RULE) / SQUARE) + 0.5) * SQUARE + FIRST_RULE;
}

fragment float4 fs_field_lines(SCENE_ARGS) {
    const float px = f.px;
    const float2 at = pos_up(in, f);
    const float t = f.time;
    const float night = f.dark;

    const float3 paper = mix(float3(0.953, 0.945, 0.906), float3(0.133, 0.153, 0.165), night);
    const float3 ruled = mix(float3(0.56, 0.73, 0.90), float3(0.25, 0.32, 0.37), night);
    const float3 lead = mix(float3(0.27, 0.28, 0.33), float3(0.91, 0.90, 0.86), night);
    const float3 red_lead = mix(float3(0.79, 0.23, 0.16), float3(0.92, 0.45, 0.37), night);

    // The paper's tooth: one faint grain, which is also what breaks up the graphite.
    const float tooth = bits01(cell_word(int2(floor(at / 1.5)) + int2(11, 5)), 3u, 255u);

    // Printed rules, heavier every fifth.
    const float fine = max(stroke(rule_gap(at.x - FIRST_RULE.x, SQUARE), 0.4, px), stroke(rule_gap(at.y - FIRST_RULE.y, SQUARE), 0.4, px));
    const float bold = max(stroke(rule_gap(at.x - FIRST_RULE.x, 5.0 * SQUARE), 0.55, px), stroke(rule_gap(at.y - FIRST_RULE.y, 5.0 * SQUARE), 0.55, px));

    // The two wandering poles, each in a lane of its own side margin; in a narrow window the lane is held clear of the compasses'.
    const float lane = max(0.06 * f.size.x, 56.0) + 70.0;
    const float2 north_at = float2(max(f.size.x * (0.155 + 0.04 * sin(0.043 * t + 0.6)), lane), f.size.y * (0.52 + 0.31 * sin(0.031 * t + 1.1)));
    const float2 south_at = float2(min(f.size.x * (0.845 + 0.04 * sin(0.037 * t + 2.4)), f.size.x - lane), f.size.y * (0.46 + 0.31 * sin(0.027 * t + 4.0)));

    // The compasses: three on each side, each filling nine squares.
    const float2 hubs[6] = {
        seat(f, float2(0.04, 0.82)), seat(f, float2(0.06, 0.47)), seat(f, float2(0.04, 0.14)),
        seat(f, float2(0.94, 0.90)), seat(f, float2(0.96, 0.60)), seat(f, float2(0.94, 0.25)),
    };
    const int2 square = int2(floor((at - FIRST_RULE) / SQUARE));
    const float2 middle = (float2(square) + 0.5) * SQUARE + FIRST_RULE;
    // The field is read at the square's middle, or at the pivot inside a compass's nine squares.
    float2 read_at = middle;
    float on_hub = 0.0;
    int hub_no = 0;
    for (int n = 0; n < 6; n++) {
        float2 d = at - hubs[n];
        if (max(abs(d.x), abs(d.y)) < 1.5 * SQUARE) {
            read_at = hubs[n];
            on_hub = 1.0;
            hub_no = n;
        }
    }

    float2 field = push(read_at, north_at, 1.0) + push(read_at, south_at, -1.0);
    const float calm = read_strength(length(field));

    float turned = 1.0, ring_red = 0.0, ring_lead = 0.0;
    for (uint i = 0; i < f.count; i++) {
        Pointer p = f.pointers[i];
        float here = saturate(p.age / 0.35) * (1.0 - saturate(p.gone / 0.5));
        float charge = (1.0 - 2.0 * p.down) * turned;
        // A pole flung across the paper is gone before the needles can follow: its pull is halved at 84 points a frame and keeps falling, so a hard scrub stirs the sheet only a little.
        float rush = length(p.at - p.was) / 84.0;
        float pull = here * mix(1.4, 0.5, p.over) / (1.0 + rush * rush);
        field += push(read_at, p.at, charge * pull);
        float ring = stroke(abs(length(at - p.at) - 12.0), 0.5, px) * pull * 0.45;
        ring_red = max(ring_red, ring * max(charge, 0.0));
        ring_lead = max(ring_lead, ring * max(-charge, 0.0));
        turned *= 1.0 - 2.0 * here;
    }
    const float strength = length(field);
    // Where the poles cancel there is no direction, and a dash lies level.
    const float2 dir = strength > 1e-6 ? field / strength : float2(1.0, 0.0);
    const float stirred = read_strength(strength);
    // How hard the pencil pressed: by the wandering poles' field, and only a little more for a pointer, so that a pointer turns the dashes and does not darken the paper under itself.
    const float heavy = calm * calm + 0.35 * max(stirred * stirred - calm * calm, 0.0);

    // The square's dash, set down by hand (a little off the middle), longer and darker where the field is strong.
    const uint h = cell_word(square);
    const float2 nudge = float2(bits01(h, 0u, 15u) - 0.5, bits01(h, 4u, 15u) - 0.5) * (3.0 - 3.0 * heavy);
    const float2 rel = at - middle - nudge;
    const float along = dot(rel, dir);
    const float reach = 6.2 + 5.8 * heavy + 0.8 * bits01(h, 8u, 7u);
    const float stop = clamp(along, -reach, reach);
    const float across = rel.x * dir.y - rel.y * dir.x + 0.5 * sin(along * 0.16 + 6.0 * bits01(h, 11u, 7u));
    const float lift = stop / reach;
    const float half_w = (0.52 + 0.78 * heavy + 0.2 * bits01(h, 14u, 7u)) * (1.0 - 0.5 * lift * lift);
    const float press = 0.33 + 0.48 * heavy + 0.14 * bits01(h, 17u, 7u);
    const float dash = stroke(length(float2(along - stop, across)), half_w, px) * press * (0.68 + 0.32 * tooth);

    // Graphite dust: up to four specks a square, shown where the field is strong and creeping along it.
    float dust = 0.0;
    uint word = h;
    for (int n = 0; n < 4; n++) {
        word = next_word(word);
        float2 home = float2(bits01(word, 0u, 31u) - 0.5, bits01(word, 5u, 31u) - 0.5) * 16.0;
        float beat = fract(t * 0.08 + bits01(word, 10u, 31u));
        float2 speck = middle + home + dir * ((beat - 0.5) * 10.0);
        float need = 0.15 + 0.62 * bits01(word, 18u, 15u);
        float shown = saturate((stirred - need) * 6.0) * sin(0.5 * TAU * beat);
        float grit = 0.6 + 0.9 * bits01(word, 15u, 7u);
        dust = max(dust, saturate((grit - length(at - speck)) / px + 0.5) * shown);
    }

    // No dash or dust is drawn across a wandering pole's own mark.
    const float2 a = at - north_at;
    const float2 b = at - south_at;
    const float clear = saturate((min(length(a), length(b)) - 16.5) * 0.5);
    float ink_lead = max(dash, dust * 0.8) * (1.0 - on_hub) * clear;
    float ink_red = 0.0;

    // A compass: two rings, sixteen ticks, pencil shading on the far side, a diamond needle with a red north half and a hatched south half, and a pivot.
    if (on_hub > 0.5) {
        const float2 c = at - hubs[hub_no];
        const float r = length(c);
        const float rim = max(stroke(abs(r - 33.0), 0.8, px), stroke(abs(r - 29.5), 0.3, px) * 0.7);
        const float far = max(abs(c.x), abs(c.y));
        const float near = min(abs(c.x), abs(c.y));
        const float ticks = max(stroke(near, 0.55, px) * between(r, 23.5, 29.5),
                                max(stroke((far - near) * 0.707, 0.4, px) * between(r, 25.0, 29.5), stroke(abs(far * 0.3827 - near * 0.9239), 0.3, px) * between(r, 26.6, 29.5)));
        const float shade = (r < 28.6 && length(c - float2(-6.0, 6.0)) > 27.5) ? stroke(rule_gap(c.x + c.y, 3.6) * 0.707, 0.3, px) * 0.5 : 0.0;
        const float sway = 0.045 * sin(t * 1.7 + float(hub_no) * 2.1) + 0.025 * sin(t * 2.9 + float(hub_no));
        const float2 aim = float2(dir.x - dir.y * sway, dir.y + dir.x * sway);
        const float na = dot(c, aim);
        const float nc = c.x * aim.y - c.y * aim.x;
        const float edge = (abs(nc) * 24.0 + abs(na) * 5.0 - 120.0) / 24.5;   // a diamond 24 points long and 5 wide
        const float hole = r > 2.6 ? 1.0 : 0.0;
        const float body = filled(edge, px) * hole;
        const float north = na > 0.0 ? 1.0 : 0.0;
        const float outline = stroke(abs(edge), 0.45, px) * hole;
        const float south_hatch = stroke(rule_gap(na, 2.8), 0.3, px) * 0.55 * (1.0 - north);
        const float crease = stroke(abs(nc), 0.25, px) * 0.45;
        const float pivot = max(stroke(abs(r - 2.6), 0.45, px), filled(r - 0.9, px));
        ink_red = body * north * (nc > 0.0 ? 0.95 : 0.72) * (0.84 + 0.16 * tooth);
        ink_lead = max(max(rim * 0.82, max(ticks * 0.7, shade)), max(max(outline * 0.85, body * max(south_hatch, crease)), pivot * 0.9));
    }

    // The wandering poles' marks: a ringed N in red pencil and a ringed S in graphite.
    const float letter_n = min(seg_gap(a, float2(-4.0, 0.0), float2(0.0, 1.0), 6.0), min(seg_gap(a, float2(0.0, 0.0), float2(0.5547, -0.8321), 7.21), seg_gap(a, float2(4.0, 0.0), float2(0.0, 1.0), 6.0)));
    const float mark_n = max(stroke(abs(length(a) - 15.0), 0.85, px), stroke(letter_n, 0.7, px));
    const float2 up = b - float2(0.0, 3.2);
    const float2 low = b + float2(0.0, 3.2);
    const float up_gap = (up.x > 0.0 && up.y < 0.0) ? 9.0 : abs(length(up) - 3.2);
    const float low_gap = (low.x < 0.0 && low.y > 0.0) ? 9.0 : abs(length(low) - 3.2);
    const float mark_s = max(stroke(abs(length(b) - 15.0), 0.85, px), stroke(min(up_gap, low_gap), 0.7, px));

    ink_red = max(ink_red, max(mark_n * 0.88, ring_red));
    ink_lead = max(ink_lead, max(mark_s * 0.88, ring_lead));

    float3 color = paper * (1.0 - 0.035 * (tooth - 0.5));
    color = mix(color, ruled, max(fine * 0.45, bold * 0.8));
    color = mix(color, lead, ink_lead);
    color = mix(color, red_lead, ink_red);
    return float4(color, 1.0);
}
