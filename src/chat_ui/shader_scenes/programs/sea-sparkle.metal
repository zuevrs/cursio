// Sea Sparkle. A three-ink linocut of a night sea seen from above: two dark inks and one luminous ink, all flat. Light is never a soft bloom here; it is stipple, carved grains whose size and count carry the
// brightness. Underneath, the ground is cut in slate by long swell gouges, nicks and rings; on top, plankton grains wake where the water is stirred, and on the water swim six moon jellies, a swarm of fry, a ray that
// glides a figure of eight round the margins and nine fish that circle the other way. They shy from a pointer, and a pressed, still pointer draws the fish and fry in to feed.
// Passes: `school` keeps where the swimmers are (a few texels, so they can shy from a pointer and drift back), `things` works out where each fry and jelly is this frame, `wake` keeps how stirred the water is (a
// quarter-scale sheet that fades over a few seconds, and on the very first frame is seeded with the wakes the swimmers would have laid in the seconds before), and the picture draws the sea over every pixel and
// the swimmers over it, in the order jellies, fry, ray, fish.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's.
//
// What the host tells it: params[0] is the message box as shares of the picture (left, 0, right, top), zeros while it is not known.

constant float2 SLIP = float2(1.6, -1.1);
constant int FISH_COUNT = 9;
constant int RAY_SLOT = 9;
constant int SWARM_SLOT = 10;
constant int FRY_COUNT = 22;
constant int JELLY_COUNT = 6;
constant float RAY_BIG = 1.4;
constant int SEED_STEPS = 28;

// Each fish: how far behind the leader along the path (radians), how far to the side of the path (points), where round a held finger it comes to feed (an angle), and its size.
constant float4 FISH[9] = {
    float4(0.0, 20.0, 0.0, 1.8), float4(0.13, -30.0, 1.05, 1.5), float4(0.26, 34.0, 2.1, 1.6), float4(0.39, -22.0, 3.14, 1.3), float4(0.52, 30.0, 4.19, 1.9),
    float4(0.65, -36.0, 5.24, 1.4), float4(3.2, 4.0, 0.5, 1.7), float4(3.33, -32.0, 2.6, 1.3), float4(3.46, 30.0, 4.7, 1.5)
};
// Moon jellies: where each drifts about (shares of the window), its size in points, its own phase.
constant float4 JELLY[6] = {
    float4(0.205, 0.5, 20.0, 0.4), float4(0.07, 0.1, 15.0, 2.1), float4(0.785, 0.52, 22.0, 3.3), float4(0.94, 0.1, 16.0, 4.9), float4(0.07, 0.9, 17.0, 5.6), float4(0.94, 0.88, 18.0, 1.3)
};

// ---- numbers from cells -----------------------------------------------------------------------------------------------------------------------------------------------
inline uint turned(uint h, uint by) { return (h << by) | (h >> (32u - by)); }
// An integer mix: two odd multipliers fold the cell in, then a rotate-xor, a multiply, an add-shift and a last multiply-xor.
inline uint cell_mix(float ix, float iy, uint salt) {
    uint h = uint(int(ix)) * 0x181f02b7u + uint(int(iy)) * 0x317adc0du + salt;
    h = (h ^ turned(h, 9u) ^ turned(h, 22u)) * 0x75ffbd1fu;
    h = h + (h >> 12);
    h = (h * 0x7a31bd2bu) ^ (h >> 18);
    return h;
}
// A second draw of numbers from a mix.
inline uint again(uint h) { return (h * 0x1ed77a81u) ^ (h >> 11); }
// Ten bits of a mix as a number from 0 to 1.
inline float share(uint h, uint from) { return float((h >> from) & 1023u) / 1024.0; }
// A soft-edged cut: 1 where `inside` (in points) is positive, blended over one pixel. `sharp` is pixels a point.
inline float cut_of(float inside, float sharp) { return clamp(0.5 + inside * sharp, 0.0, 1.0); }
inline float wrap(float x, float y) { return x - y * floor(x / y); }

// ---- the inks ----------------------------------------------------------------------------------------------------------------------------------------------------------
// Midnight proof: deep ink, slate ink, luminous mint. Morning proof: the same blocks pulled on pale paper, with deep teal where the luminous ink was.
struct Inks { float day; float3 deep; float3 slate; float3 glow; };
inline Inks inks_of(constant Frame& f) {
    Inks k;
    k.day = 1.0 - f.dark;
    k.deep = mix(float3(0.035, 0.055, 0.11), float3(0.925, 0.94, 0.932), k.day);
    k.slate = mix(float3(0.1, 0.165, 0.31), float3(0.78, 0.85, 0.875), k.day);
    k.glow = mix(float3(0.59, 0.96, 0.84), float3(0.115, 0.415, 0.5), k.day);
    return k;
}

// ---- where the swimmers are --------------------------------------------------------------------------------------------------------------------------------------------
inline float2 perp_of(float2 v) { return float2(-v.y, v.x); }
inline float2 jelly_home(constant Frame& f, float4 row) {
    return float2(f.size.x * (row.x + 0.02 * sin(f.time * 0.021 + row.w)), f.size.y * (row.y + 0.03 * cos(f.time * 0.017 + 2.0 * row.w)));
}
// The bell beats slowly.
inline float jelly_big(constant Frame& f, float4 row) { return row.z * (1.0 + 0.1 * sin(f.time * 1.4 + row.w * 3.0)); }

// The ray glides a figure of eight that loops in both side margins, about two and a quarter minutes a lap. It crosses the middle, where the words are, a little faster than it rounds the margins.
inline float4 ray_home(constant Frame& f, float at) {
    const float along = 0.95 + at * 0.046;
    const float a = along + 0.15 * sin(2.0 * along);
    const float2 pos = float2(f.size.x * (0.5 + 0.42 * sin(a)), f.size.y * (0.5 + 0.27 * sin(2.0 * a)));
    const float2 dir = normalize(float2(f.size.x * 0.42 * cos(a), f.size.y * 0.54 * cos(2.0 * a)));
    return float4(pos, dir);
}
// The fish go round the window the other way on a lumpy ring.
inline float4 fish_home(constant Frame& f, float lag, float at) {
    const float a = 2.4 - at * 0.06 + lag;
    const float2 pos = float2(f.size.x * (0.5 + 0.41 * cos(a)), f.size.y * (0.5 + 0.32 * sin(a) + 0.06 * sin(3.0 * a + 1.0)));
    const float2 dir = normalize(float2(f.size.x * 0.41 * sin(a), -f.size.y * (0.32 * cos(a) + 0.18 * cos(3.0 * a + 1.0))));
    return float4(pos, dir);
}
// A swarm of fry wanders a slow path of its own; each fry circles the swarm's middle at its own pace.
inline float2 swarm_home(constant Frame& f, float at) {
    const float a = 5.5 + at * 0.031;
    return float2(f.size.x * (0.5 + 0.43 * sin(a)), f.size.y * (0.5 + 0.3 * sin(1.7 * a + 1.0)));
}
// Where fry number i is about the swarm's middle, and which way it heads: each circles on an oval of its own, at its own pace, weaving in and out.
inline float4 fry_about(constant Frame& f, float i) {
    const float reach = (12.0 + 34.0 * wrap(i * 0.37 + 0.11, 1.0)) * (1.0 + 0.28 * sin(f.time * 0.9 + i * 1.7));
    const float turn = i * 2.4 + f.time * (0.25 + 0.3 * wrap(i * 0.73, 1.0));
    const float flat_ = 0.5 + 0.45 * wrap(i * 0.53, 1.0);
    return float4(float2(cos(turn), flat_ * sin(turn)) * reach, normalize(float2(-sin(turn), flat_ * cos(turn))));
}

// The sheet of swimmers: 11 by 2 texels, 32-bit. Row 0: where each swimmer is and which way it faces. Row 1: how far it has shied from the pointers, eased twice over (a push moves the first stage, the first moves
// the second), so a scrubbed pointer cannot shake it or spin it. Slots 0 to 8 are the fish, 9 the ray, 10 the swarm.
fragment float4 fs_sea_school(SCENE_ARGS) {
    const int slot = int(in.pos.x);
    const bool shied_row = in.pos.y > 1.0;
    const float4 row = FISH[min(slot, 8)];
    float2 home = float2(0.0);
    float2 dir = float2(1.0, 0.0);
    float reach = 150.0;
    float far = 46.0;
    float ease = 0.4;
    float lured = 1.0;
    if (slot > 9) {
        home = swarm_home(f, f.time);
        reach = 170.0;
        far = 60.0;
        ease = 0.6;
    } else if (slot > 8) {
        const float4 ray = ray_home(f, f.time);
        home = ray.xy;
        dir = ray.zw;
        reach = 230.0;
        far = 36.0;
        ease = 0.9;
        lured = 0.0;
    } else {
        const float4 fish = fish_home(f, row.x, f.time);
        const float2 bob = float2(sin(f.time * 0.6 + float(slot) * 2.1), cos(f.time * 0.47 + float(slot) * 1.3)) * 5.0;
        home = fish.xy + perp_of(fish.zw) * row.y + bob;
        dir = fish.zw;
    }
    const float4 kept = s0.read(uint2(uint(slot), 1u));
    const float2 shied = kept.zw;
    // Its own place round a held finger, 56 points out.
    const float2 place = float2(cos(row.z), sin(row.z)) * 56.0;
    float2 push = float2(0.0);
    for (uint p = 0; p < f.count; p++) {
        const Pointer finger = f.pointers[p];
        const float2 away = home + shied - finger.at;
        const float d = length(away);
        const float hold = 1.0 - smoothstep(0.0, 0.8, finger.gone);
        // A pointer scares, moving or hovering. A finger pressed and held nearly still draws the fish and fry in to feed on what it stirs: each leaves its path by up to 80 points for its own place beside the finger.
        const float speed = length(finger.at - finger.was) / max(f.dt, 0.004);
        const float calm = lured * finger.down * smoothstep(0.3, 1.2, finger.age) * exp(-speed / 60.0);
        const float2 lure = finger.at + place - home;
        const float gap = length(lure);
        push = push + (away / max(d, 1.0)) * far * exp(-(d * d) / (reach * reach)) * hold * (1.0 - calm);
        push = push + (lure / max(gap, 1.0)) * min(gap, 80.0) * exp(-(gap * gap) / 90000.0) * hold * calm;
    }
    push = push * min(1.0, 80.0 / max(length(push), 1.0));
    const float gain = 1.0 - exp(-f.dt / ease);
    const float2 early = kept.xy + (push - kept.xy) * gain;
    const float2 next = shied + (early - shied) * gain;
    if (shied_row) { return float4(early, next); }
    // It turns a little toward where it is drifting, by the eased stages only.
    return float4(home + next, normalize(dir + (early - next) * 0.03));
}

// This frame's places of the things that are worked out from the clock alone: row 0 holds each fry's offset about the swarm and its heading, row 1 each jelly's place, size and spin.
fragment float4 fs_sea_things(SCENE_ARGS) {
    const float i = floor(in.pos.x);
    if (in.pos.y < 1.0) { return i < float(FRY_COUNT) ? fry_about(f, i) : float4(0.0); }
    if (i >= float(JELLY_COUNT)) { return float4(0.0); }
    const float4 row = JELLY[int(i)];
    return float4(jelly_home(f, row), jelly_big(f, row), row.w + f.time * 0.04);
}

// How far a point is outside the column of text, 0 to 1: the column is as wide as the message box and stands over it. Before the app has measured the box, take a column 784 points wide in the middle. The swimmers' wakes and
// the plankton's own breathing are held down inside the column, so what passes behind the words stays gentle.
inline float margin_of(constant Frame& f, float x) {
    const float4 box = f.params[0];
    const float known = step(0.001, box.z - box.x);
    const float middle = mix(0.5, (box.x + box.z) * 0.5, known) * f.size.x;
    const float half_col = mix(392.0, (box.z - box.x) * 0.5 * f.size.x + 24.0, known);
    return smoothstep(half_col - 70.0, half_col + 90.0, abs(x - middle));
}

// How far a point is from the straight stretch between two places, in the stretch's own frame: across it, and along it only past either end. The second measure covers a stretch of no length, which has no frame.
inline float far_from_stretch(float2 point, float2 from, float2 to) {
    const float2 run = to - from;
    const float long_ = length(run);
    const float2 heading = run / max(long_, 0.001);
    const float2 off = point - from;
    const float along = dot(off, heading);
    const float across = dot(off, float2(-heading.y, heading.x));
    const float overshoot = along - clamp(along, 0.0, long_);
    return max(length(float2(overshoot, across)), length(off) - long_);
}

// What the ray's trailing edge stirs at one place: a ribbon off the whole edge, strongest at the wingtips.
inline float ray_stir(float2 q, float2 pos, float2 dir) {
    const float2 rel = (q - pos) / RAY_BIG;
    const float u = dot(rel, dir);
    const float v = abs(dot(rel, float2(-dir.y, dir.x)));
    const float reach_out = smoothstep(0.75, 1.0, v / 74.0);
    const float off = length(float2(u + 28.0 - 8.0 * reach_out, max(v - 74.0, 0.0))) * RAY_BIG;
    return mix(0.75, 1.3, reach_out) * exp(-off / mix(14.0, 18.0, reach_out));
}

// How stirred the water is: red the stir (fast), green the swimmers' trails (slow), blue the ripples, alpha the ring line. A quarter-scale sheet, read with a smooth filter.
fragment float4 fs_sea_wake(SCENE_ARGS) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    const float2 texels = float2(s0.get_width(), s0.get_height());
    const float2 q = float2(in.pos.x + 0.5, texels.y - (in.pos.y + 0.5)) * (f.size / texels);
    const float2 uv = float2(q.x, f.size.y - q.y) / f.size;
    const float dt = f.dt;
    const float time = f.time;
    const bool first = f.frame == 0u;
    // Slow eddies carry the old wake, so it curls and frays as it dies.
    const float2 eddy = float2(
        sin(q.y * 0.021 + time * 0.3) + 0.6 * sin(q.y * 0.047 - time * 0.4 + q.x * 0.013),
        cos(q.x * 0.019 - time * 0.25) + 0.6 * cos(q.x * 0.043 + time * 0.35 - q.y * 0.011)) * 15.0 + float2(3.0, 0.0);
    const float4 was = s0.sample(lin, uv - float2(eddy.x, -eddy.y) * dt / f.size);
    float stir = was.r * exp(-dt / 2.6);
    float trail = was.g * exp(-dt / 6.0);
    if (first) {
        // The wakes the swimmers would have laid down before the scene began, worked out from where their paths ran over the seconds before the start, so the first frame already has its veil and trails.
        trail = 0.0;
        for (int k = 0; k < SEED_STEPS; k++) {
            const float ago = float(k) * 0.5;
            const float faded = exp(-ago / 6.0);
            const float4 ray = ray_home(f, -ago);
            trail = max(trail, ray_stir(q, ray.xy, ray.zw) * faded);
            for (int i = 0; i < FISH_COUNT; i++) {
                const float4 row = FISH[i];
                const float4 now = fish_home(f, row.x, -ago);
                const float4 before = fish_home(f, row.x, -ago - 0.5);
                const float d = far_from_stretch(q,
                    now.xy + perp_of(now.zw) * row.y - now.zw * 16.0 * row.w,
                    before.xy + perp_of(before.zw) * row.y - before.zw * 16.0 * row.w);
                trail = max(trail, 1.2 * exp(-d / 10.0) * faded);
            }
        }
        trail = trail * (0.4 + 0.6 * margin_of(f, q.x));
    }
    // Ripples are kept apart and die fast, so a ring reads as a ring traveling and not as a filled pool.
    float ripple = was.b * exp(-dt / 0.45);
    // The ring itself, as a line for the slate ink: it dies faster still, so the line stays thin.
    float ring_line = was.a * exp(-dt / 0.1);
    // Inside the column of text every stamp is held down, the pointer's too, so the words stay easy to read.
    const float hush = 0.4 + 0.6 * margin_of(f, q.x);
    // Each pointer stamps the stretch it covered since last frame, so a fast stroke leaves no gaps.
    for (uint p = 0; p < f.count; p++) {
        const Pointer finger = f.pointers[p];
        const float d = far_from_stretch(q, finger.was, finger.at);
        const float here = 1.0 - step(0.0001, finger.gone);
        const float reach = 14.0 + 10.0 * finger.down * smoothstep(0.0, 1.5, finger.age);
        // Stirred past full: the grains read at most 1, so water stirred again and again stays lit and does not blink.
        const float power = (0.9 + 0.9 * finger.down) * (1.0 - 0.55 * finger.over) * hush;
        stir = max(stir, power * here * exp(-d / reach));
        // A press sends out a ripple, and another every 0.9 s while it is held still, two in the water at a time. A tap's ripple keeps traveling through the second its pointer lingers after lifting.
        // The ring is cut in the slate ink, which is close to the ground in tone, and wakes only a thin line of plankton as it passes, so that ripples crossing a spot one after another never add up to a flash.
        const float speed = length(finger.at - finger.was) / max(dt, 0.004);
        const float beat = wrap(finger.age, 0.9);
        const float reach_out = length(q - finger.at);
        const float lasting = finger.down * (1.0 - smoothstep(0.6, 1.0, finger.gone)) * (1.0 - 0.55 * finger.over) * exp(-speed / 60.0) * hush;
        for (int older = 0; older < 2; older++) {
            const float lived = beat + 0.9 * float(older);
            const float ring = abs(reach_out - 16.0 - 75.0 * lived);
            const float alive = lasting * step(0.9 * float(older), finger.age) * exp(-lived * 0.5);
            ripple = max(ripple, 0.8 * alive * exp(-ring / 4.0));
            ring_line = max(ring_line, alive * exp(-ring / 3.5));
        }
    }
    // Two or more pressed pointers: a thread of stirred water is strung between each pair.
    for (uint a = 0; a < 3; a++) {
        for (uint b = a + 1; b < 4; b++) {
            if (b >= f.count) { continue; }
            const Pointer one = f.pointers[a];
            const Pointer two = f.pointers[b];
            // Only between fingers that rest or move slowly: under four fast fingers the threads would fill the window.
            const float hurry = (length(one.at - one.was) + length(two.at - two.was)) / max(dt, 0.004);
            const float both = one.down * two.down * (1.0 - step(0.0001, one.gone)) * (1.0 - step(0.0001, two.gone)) * exp(-hurry / 240.0);
            stir = max(stir, 0.9 * both * hush * exp(-far_from_stretch(q, one.at, two.at) / 7.0));
        }
    }
    // The swimmers' own wakes, held down the same way.
    const float old = trail;
    // The ray sheds a veil of stirred water off its whole trailing edge, strongest at the wingtips.
    const float4 ray = s1.read(uint2(uint(RAY_SLOT), 0u));
    trail = max(trail, ray_stir(q, ray.xy, ray.zw));
    for (int i = 0; i < FISH_COUNT; i++) {
        const float4 fish = s1.read(uint2(uint(i), 0u));
        const float d = length(q - fish.xy + fish.zw * 16.0 * FISH[i].w);
        trail = max(trail, 1.2 * exp(-d / 10.0));
    }
    // The fry stir a faint cloud about their swarm.
    const float swarm = length(q - s1.read(uint2(uint(SWARM_SLOT), 0u)).xy);
    trail = max(trail, 0.42 * exp(-(swarm * swarm) / 2500.0));
    // Each jelly keeps a faint halo of stirred water about its rim.
    for (int i = 0; i < JELLY_COUNT; i++) {
        const float4 row = JELLY[i];
        const float rim = abs(length(q - jelly_home(f, row)) - jelly_big(f, row) * 1.3);
        trail = max(trail, 0.5 * exp(-rim / 7.0));
    }
    trail = max(old, trail * hush);
    return float4(stir, trail, ripple, ring_line);
}

// ---- the sea -------------------------------------------------------------------------------------------------------------------------------------------------------------
// Ground and plankton.
inline float3 sea_ground(constant Frame& f, float2 q, float4 stirred, Inks ink) {
    const float time = f.time;
    const float sharp = 1.0 / f.px;
    // Swell cuts: rows of long lens-shaped gouges in the slate ink, sliding a few points a second, row against row.
    const float row_height = 54.0;
    const float row = floor(q.y / row_height + 0.5);
    const float side = wrap(row, 2.0) * 2.0 - 1.0;
    const float xs = q.x + side * time * 5.0 + row * 131.0;
    // The cuts ride up a little on stirred water, and settle as it calms.
    const float lift = 6.0 * min(stirred.r, 1.0);
    const float mid = row * row_height + 8.0 * sin(xs * 0.011 + row * 1.7) + 3.5 * sin(xs * 0.027 - row) + lift;
    const float fat = 3.1 * sin(xs * 0.018 + row * 2.3) + 1.3 * sin(xs * 0.049 + row) - 0.7;
    const float fine = 1.5 * sin(xs * 0.023 + row * 4.1 + 2.0) - 0.8;
    const float swell = max(cut_of(fat - abs(q.y - mid), sharp), cut_of(fine - abs(q.y - mid + 12.0), sharp));
    // Current nicks: short thin cuts of the same ink between the rows, drifting slowly the one way.
    const float2 qn = float2(q.x + 2.2 * time, q.y);
    const float2 cn = floor(qn / float2(46.0, 18.0));
    const uint hn = cell_mix(cn.x, cn.y, 71u);
    const uint hm = again(hn);
    const float2 nick_at = (cn + 0.5) * float2(46.0, 18.0) + (float2(share(hn, 10u), share(hn, 20u)) - 0.5) * float2(26.0, 9.0);
    const float nick_half = 4.0 + 5.0 * share(hm, 0u);
    const float nx = qn.x - nick_at.x;
    const float nick = cut_of(0.8 * (1.0 - abs(nx) / nick_half) - abs(qn.y - nick_at.y - (share(hm, 10u) - 0.5) * 0.16 * nx), sharp) * step(share(hn, 0u), 0.42);
    // Ripples from a press: rings in the slate ink, narrower as they spread. On pale paper that ink stands well off the ground, so there the rings print faint: a ring that sweeps a spot again and again must never count as a flash.
    const float rings = cut_of((stirred.a - 0.4) * 7.0, sharp) * (0.9 - 0.55 * ink.day);
    float3 color = mix(ink.deep, ink.slate, max(max(swell, rings), nick * 0.8));

    const float2 ql = q + SLIP;
    // Grains breathe on and off by themselves, most of all in slow drifting clouds where the plankton gather.
    const float cloud = 0.2 + 0.8 * smoothstep(-0.1, 0.8, sin(q.x * 0.0052 + time * 0.031 + 1.0) * sin(q.y * 0.0075 - time * 0.023) + 0.35 * sin((q.x + q.y) * 0.011 + time * 0.04));
    const float field = min(min(stirred.r, 1.0) + min(stirred.g, 1.0) + stirred.b, 1.0);
    // Water stirred hard prints its grains a little fatter.
    const float hot = 1.0 + 0.3 * smoothstep(1.0, 1.7, stirred.r);
    // The tide's breath: every two minutes a soft front crosses the sea, and plankton wake along it as it passes. It crosses 0.8 x + 0.6 y from 400 before the window to 400 past it, so it comes and goes out of sight.
    const float front = q.x * 0.8 + q.y * 0.6 + 40.0 * sin(q.y * 0.008 + time * 0.05) + 400.0 - wrap(time * 22.0 + 920.0, 0.8 * f.size.x + 0.6 * f.size.y + 800.0);
    const float quiet = 0.55 + 0.45 * margin_of(f, q.x);
    const float tide = exp(-(front * front) / 12000.0) * quiet;
    const float roused = cloud * cloud * 0.28 * quiet + 0.3 * tide;
    // Inside the front a grain spends more of its slow beat lit.
    const float wakeful = 0.86 - 0.5 * tide;

    // Pecks, one to a cell of 7.5 points. Each layer's lattice is turned so that no rows line up with the window.
    const float2 qa = float2(ql.x * 0.956 + ql.y * 0.292 - 3.2 * time, ql.y * 0.956 - ql.x * 0.292 + 1.1 * time);
    const float2 ca = floor(qa / 7.5);
    const uint ha = cell_mix(ca.x, ca.y, 17u);
    const uint hb = again(ha);
    const float2 center_a = (ca + 0.5) * 7.5 + (float2(share(ha, 0u), share(ha, 10u)) - 0.5) * 5.4;
    const float breath_a = smoothstep(0.0, 0.1, 0.06 + roused - share(hb, 0u)) * max(0.0, sin(time * (0.25 + 0.3 * share(hb, 10u)) + share(hb, 20u) * 6.283) - wakeful) * 7.0;
    const float lit_a = smoothstep(0.0, 0.3, field + breath_a - 0.03 - 0.95 * share(ha, 20u));
    const float rad_a = (1.0 + 1.2 * share(hb, 22u)) * lit_a * hot;
    const float peck = cut_of(rad_a - length(qa - center_a), sharp) * min(1.0, lit_a * 5.0);

    // Larger rice-grain cuts, one to a cell of 23 points, slanted the way the carver's hand sat.
    const float2 qb = float2(ql.x * 0.875 - ql.y * 0.485 + 4.6 * time, ql.y * 0.875 + ql.x * 0.485 - 0.8 * time);
    const float2 cb = floor(qb / 23.0);
    const uint hc = cell_mix(cb.x, cb.y, 91u);
    const uint hd = again(hc);
    const float2 center_b = (cb + 0.5) * 23.0 + (float2(share(hc, 0u), share(hc, 10u)) - 0.5) * 13.0;
    const float breath_b = smoothstep(0.0, 0.1, 0.12 + 2.0 * roused - share(hd, 0u)) * max(0.0, sin(time * (0.2 + 0.3 * share(hd, 10u)) + share(hd, 20u) * 6.283) - wakeful) * 7.0;
    const float lit_b = smoothstep(0.0, 0.3, field + breath_b - 0.05 - 0.95 * share(hc, 20u));
    const float2 d = qb - center_b;
    const float lean = 0.8 + 0.5 * (share(hd, 22u) - 0.5);
    const float ex = d.x * 0.6 + d.y * lean;
    const float ey = d.y * 0.6 - d.x * lean;
    const float half_len = 4.0 + 3.0 * share(hc, 22u);
    const float wide = 1.6 + share(hd, 12u);
    // A gouge mark: blunt where the tool went in, pointed where it came out.
    const float taper = 1.0 - 0.45 * clamp(ex / half_len, -1.0, 1.0);
    const float grain = cut_of(wide * lit_b * hot - length(float2((ex * wide) / half_len, ey / taper)), sharp) * min(1.0, lit_b * 5.0);
    // Some grains take the ink thin.
    const float thin = 1.0 - 0.4 * step(0.8, share(hd, 2u));

    // Sparks: where the water is stirred hard, a few four-pointed nicks, two crossed cuts each.
    const float2 qc = float2(ql.x * 0.766 + ql.y * 0.643 + 1.5 * time, ql.y * 0.766 - ql.x * 0.643 + 2.4 * time);
    const float2 cc = floor(qc / 41.0);
    const uint he = cell_mix(cc.x, cc.y, 53u);
    const float2 center_c = (cc + 0.5) * 41.0 + (float2(share(he, 0u), share(he, 10u)) - 0.5) * 26.0;
    const float lit_c = smoothstep(0.0, 0.35, field - 0.25 - 0.7 * share(he, 20u));
    const float2 dc = abs(qc - center_c);
    const float reach_c = (5.0 + 3.0 * share(he, 22u)) * lit_c;
    const float star = sqrt(dc.x) + sqrt(dc.y);
    const float spark = cut_of(reach_c - star * star, sharp * 0.5) * min(1.0, lit_c * 5.0);

    return mix(color, ink.glow, max(max(peck, grain * thin), spark));
}

// ---- the swimmers ----------------------------------------------------------------------------------------------------------------------------------------------------------
// Each draws one premultiplied layer: colour already scaled by its cover, and the cover.
inline float4 jelly_layer(constant Frame& f, float2 q, float4 thing, Inks ink) {
    const float big = thing.z;
    const float2 local = (q - thing.xy) / big;
    if (abs(local.x) > 1.36 || abs(local.y) > 1.36) { return float4(0.0); }
    const float sharp = 1.0 / f.px;
    const float spin = thing.w;
    // The slate block: a scalloped disc, seen from above.
    const float r = length(local);
    const float disc = cut_of((1.0 + 0.05 * cos(8.0 * (atan2(local.y, local.x) - spin)) - r) * big, sharp);
    // The luminous block, slipped: the rim, a rosette of four rings, sixteen rim ticks and a fringe of pecks.
    const float2 pl = local - SLIP / big;
    const float rl = length(pl);
    const float around = ((atan2(pl.y, pl.x) - spin) * 16.0) / 6.2832;
    const float rim = cut_of(0.6 - abs(rl - 0.97 - 0.0485 * cos(around * 3.1416)) * big, sharp);
    const float2 folded = float2(abs(pl.x * cos(spin) + pl.y * sin(spin)), abs(pl.y * cos(spin) - pl.x * sin(spin)));
    const float rosette = cut_of(0.6 - abs(length(folded - 0.2546) - 0.2) * big, sharp);
    const float spoke = abs(wrap(around, 1.0) - 0.5) * 0.3927 * rl * big;
    const float ticks = cut_of(0.4 - spoke, sharp) * step(0.68, rl) * step(rl, 0.86);
    const float between = (wrap(around + 0.5, 1.0) - 0.5) * 0.3927 * rl * big;
    const float fringe = cut_of(0.9 - length(float2((rl - 1.18) * big, between)), sharp);
    const float lit = max(max(rim, rosette), max(ticks, fringe));
    const float cover = max(disc * 0.85, lit);
    return float4(mix(ink.slate, ink.glow, lit) * cover, cover);
}

inline float4 fry_layer(constant Frame& f, float2 q, float swarm_at_x, float swarm_at_y, float i, float4 fry, Inks ink) {
    const float2 rel = q - float2(swarm_at_x, swarm_at_y) - fry.xy;
    const float2 local = float2(dot(rel, fry.zw), dot(rel, perp_of(fry.zw))) / 1.5;
    if (local.x < -7.5 || local.x > 6.0 || abs(local.y) > 3.2) { return float4(0.0); }
    const float u = local.x;
    // A sliver with a forked tail, wriggling.
    const float v = abs(local.y - 0.7 * clamp((2.0 - u) / 6.0, 0.0, 1.0) * sin(u * 0.9 + f.time * 11.0 + i * 2.3));
    const float t = clamp((u + 3.5) / 9.0, 0.0, 1.0);
    const float body = min(6.2 * t * (1.0 - t) * (0.5 + 0.5 * t) - v, u + 3.5);
    const float back = clamp((-3.0 - u) / 3.0, 0.0, 1.0);
    const float tail = min(min(0.35 + 1.5 * back - v, v - (back - 0.45) * 1.6), min(-3.0 - u, u + 6.0));
    const float cover = cut_of(max(body, tail), 1.5 / f.px) * 0.9;
    return float4(ink.glow * cover, cover);
}

// The ray's outline in its own units: positive inside. Swept wings with hooked tips, a broad head with the mouth bitten out between two head fins, a whip tail that sways. `flap` runs -1 to 1 over a wingbeat.
struct RayShape { float inside; float s; float lead; float rear; float down; float sway; };
inline RayShape ray_shape(float time, float u, float v, float flap) {
    const float span = 76.0 + 7.0 * flap;
    const float back = 5.0 - 5.0 * flap;
    const float s = abs(v) / span;
    const float s2 = s * s;
    const float lead = 30.0 - (22.0 + back) * s2 - 22.0 * s2 * s2;
    const float rear = -34.0 + 34.0 * s - back * s2 - 14.0 * s2 * s;
    const float wing = min(lead - u, u - rear) * 0.8;
    const float mouth = (1.0 - length(float2((u - 46.0) / 9.0, v / 8.5))) * 8.5;
    const float head = min((1.0 - length(float2((u - 24.0) / 20.0, v / 17.0))) * 17.0, -mouth);
    const float down = clamp((-30.0 - u) / 92.0, 0.0, 1.0);
    const float sway = 11.0 * down * down * sin(u * 0.05 + time * 1.3 + 0.6);
    const float tail = min(2.7 - 2.4 * down - abs(v - sway), min(-28.0 - u, u + 122.0));
    // The knife wanders a little: a small wobble on every edge.
    const float wobble = 0.5 * sin(u * 0.83 + v * 0.31) * sin(v * 0.71 - u * 0.27);
    // Two small pelvic fins at the root of the tail.
    const float pelvic = (1.0 - length(float2((u + 36.0) / 7.0, (abs(v) - 6.5 + 0.25 * (u + 36.0)) / 3.4))) * 3.4;
    RayShape r;
    r.inside = max(max(wing, head), max(tail, pelvic)) + wobble;
    r.s = s;
    r.lead = lead;
    r.rear = rear;
    r.down = down;
    r.sway = sway;
    return r;
}
inline float4 ray_layer(constant Frame& f, float2 q, float4 ray, Inks ink) {
    const float2 across = float2(-ray.w, ray.z);
    const float2 rel = (q - ray.xy) / RAY_BIG;
    const float2 local = float2(dot(rel, ray.zw), dot(rel, across));
    if (local.x < -129.0 || local.x > 51.0 || abs(local.y) > 90.0) { return float4(0.0); }
    // The luminous block's slip, turned into the ray's own frame.
    const float2 slip = float2(dot(SLIP, ray.zw), dot(SLIP, across)) / RAY_BIG;
    const float edge = RAY_BIG / f.px;
    const float flap = sin(f.time * 1.6 + 0.58);
    // The slate block: the silhouette, with a spine and four gill slits a side carved back to the deep ink.
    const float u = local.x;
    const float v = local.y;
    const float body = cut_of(ray_shape(f.time, u, v, flap).inside, edge);
    const float spine = cut_of(0.6 - abs(v), edge) * step(-30.0, u) * step(u, 14.0);
    const float slit = abs(wrap(u + 0.35 * abs(v) - 1.0, 4.5) - 2.25);
    const float gills = cut_of(0.6 - slit, edge) * step(3.0, u) * step(u, 21.0) * step(6.0, abs(v)) * step(abs(v), 13.5);
    // The luminous block, slipped. Under the slate it prints the whole outline a touch fat, so a bright sliver shows along one side; over it, a dashed rim on the leading edges, eyes, stipple on the back and beads down the tail.
    const float ul = u - slip.x;
    const float vl = v - slip.y;
    const RayShape lum = ray_shape(f.time, ul, vl, flap);
    const float under = cut_of(lum.inside + 0.8, edge);
    const float behind = lum.lead - ul;
    const float dash = step(wrap(lum.s * 11.0, 1.0), 0.7) * step(0.16, lum.s) * step(lum.s, 0.98);
    const float rim = cut_of(1.7 * (1.0 - 0.5 * lum.s) - abs(behind - 2.8), edge) * dash;
    const float eyes = cut_of(1.8 - length(float2(ul - 33.0, abs(vl) - 11.0)), edge);
    // Stipple shading on the back, densest just behind the rim, thinning toward the trailing edge.
    const float2 cell = floor(float2(ul, vl) / 5.0);
    const uint hs = cell_mix(cell.x, cell.y, 29u);
    const float2 place = (cell + 0.5) * 5.0 + (float2(share(hs, 0u), share(hs, 10u)) - 0.5) * 2.4;
    const float deep_in = clamp(behind / max(lum.lead - lum.rear, 1.0), 0.0, 1.0);
    const float take = step(share(hs, 20u), 1.0 - 1.4 * deep_in) * step(5.5, behind) * step(0.14, lum.s) * step(lum.s, 1.0) * step(lum.rear + 3.0, ul);
    const float stipple = cut_of(0.65 + 0.65 * share(hs, 22u) - length(float2(ul, vl) - place), edge) * take;
    const float tip_beads = cut_of(1.9 - 1.4 * lum.down - abs(vl - lum.sway), edge) * step(0.45, lum.down) * step(-122.0, ul) * step(wrap(ul, 8.0), 4.5);
    // Two remoras keep station behind the wings: small fish, fatter at the head, with a forked tail.
    const float along = (ul + 54.0) / 8.0;
    const float aside = abs(abs(vl) - 15.0 - 0.5 * sin(ul * 0.5 + f.time * 3.0));
    const float fork = clamp((-0.8 - along) / 0.6, 0.0, 1.0);
    const float remora = cut_of(max(min(1.9 * (1.0 - along * along) * (1.0 + 0.3 * along) - aside, 1.0 - abs(along)),
                                    min(min(2.0 * fork - aside, aside - (fork - 0.55) * 2.2), min(-0.8 - along, along + 1.4))), edge);
    const float lit = max(max(rim, eyes), max(max(stipple * 0.75, tip_beads), remora));
    float3 color = mix(ink.glow, mix(ink.slate, ink.deep, max(spine, gills) * 0.9), body);
    color = mix(color, ink.glow, lit);
    const float cover = max(max(body, under), lit);
    return float4(color * cover, cover);
}

// A fish's outline in its own units: positive inside. The body swims: a wave runs down it, widest at the tail.
struct FishShape { float inside; float v; float side; float girth; };
inline FishShape fish_shape(float u, float v0, float beat) {
    const float bend = clamp((7.0 - u) / 24.0, 0.0, 1.0);
    const float v = v0 - 3.4 * bend * bend * sin(u * 0.3 + beat);
    const float side = abs(v);
    const float t = clamp((u + 11.0) / 24.0, 0.0, 1.0);
    const float girth = max(9.3 * t * sqrt(1.0 - t) * (0.4 + 0.6 * t), 0.65);
    const float body = min(girth - side, min(13.0 - u, u + 11.0));
    const float tt = clamp((-10.0 - u) / 9.0, 0.0, 1.0);
    const float tail = min(min(0.65 + 3.5 * tt - side, side - (tt - 0.5) * 4.2), min(-10.0 - u, u + 19.0));
    const float fa = -(u - 5.5) * 0.64 + (side - 2.9) * 0.77;
    const float fb = (u - 5.5) * 0.77 + (side - 2.9) * 0.64;
    const float fin = min(0.95 * (1.0 - fa / 5.2) - abs(fb), min(fa, 5.2 - fa));
    FishShape s;
    s.inside = max(max(body, tail), fin);
    s.v = v;
    s.side = side;
    s.girth = girth;
    return s;
}
inline float4 fish_layer(constant Frame& f, float2 q, float4 fish, float i, Inks ink) {
    const float big = FISH[int(i)].w;
    const float2 across = float2(-fish.w, fish.z);
    const float2 rel = (q - SLIP - fish.xy) / big;
    const float2 local = float2(dot(rel, fish.zw), dot(rel, across));
    if (local.x < -23.5 || local.x > 16.5 || abs(local.y) > 12.0) { return float4(0.0); }
    const float2 slip = float2(dot(SLIP, fish.zw), dot(SLIP, across)) / big;
    const float u = local.x;
    const float edge = big / f.px;
    const float beat = f.time * 6.5 + i * 1.9 + 0.8;
    // The luminous block: the fish itself, with a spine, a gill cut, two eyes and three scale nicks a side carved out.
    const FishShape lum = fish_shape(u, local.y, beat);
    const float shape = cut_of(lum.inside, edge);
    const float spine = cut_of(0.42 - lum.side, edge) * step(-7.0, u) * step(u, 4.5);
    const float gill = cut_of(0.42 - abs(u - 8.2 + 0.14 * lum.v * lum.v), edge) * step(lum.side, 2.6);
    const float eye = cut_of(0.55 - length(float2(u - 9.7, lum.side - 1.55)), edge);
    const float slant = u + 0.556 * (lum.side - 0.95) - 0.5;
    const float scales = cut_of(0.3 - abs(wrap(slant - 0.7, 3.0) - 1.5), edge) * step(0.95, lum.side) * step(lum.side, min(2.3, lum.girth * 0.78)) * step(-4.3, slant) * step(slant, 2.7);
    // The slate block prints the same fish a little fat underneath, so each one keeps a dark keyline among the plankton.
    const float key = cut_of(fish_shape(u + slip.x, local.y + slip.y, beat).inside + 1.5 / big, edge);
    float3 color = mix(ink.slate, ink.glow, shape);
    color = mix(color, ink.deep, max(max(spine, gill), max(eye, scales)) * shape);
    const float cover = max(key, shape);
    return float4(color * cover, cover);
}

// The picture: the sea, then the swimmers laid over it in turn.
fragment float4 fs_sea_view(SCENE_ARGS) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    const float2 q = pos_up(in, f);
    const Inks ink = inks_of(f);
    const float4 stirred = s0.sample(lin, in.uv);
    float3 color = sea_ground(f, q, stirred, ink);
    // Premultiplied "over": the layer's colour plus what is under it, less its cover.
    #define LAY(layer) { const float4 l = layer; color = l.rgb + color * (1.0 - l.a); }
    for (int i = 0; i < JELLY_COUNT; i++) { LAY(jelly_layer(f, q, s2.read(uint2(uint(i), 1u)), ink)) }
    const float2 swarm = s1.read(uint2(uint(SWARM_SLOT), 0u)).xy;
    for (int i = 0; i < FRY_COUNT; i++) { LAY(fry_layer(f, q, swarm.x, swarm.y, float(i), s2.read(uint2(uint(i), 0u)), ink)) }
    LAY(ray_layer(f, q, s1.read(uint2(uint(RAY_SLOT), 0u)), ink))
    for (int i = 0; i < FISH_COUNT; i++) { LAY(fish_layer(f, q, s1.read(uint2(uint(i), 0u)), float(i), ink)) }
    #undef LAY
    return float4(color, 1.0);
}
