// Ripple Tank. A two-ink print of a pond's skin: a teal plate for the water and a coral plate for what lives on it. The water is a real wave field kept on a small sheet, so every pointer is a dipper
// and several make true interference; the rings print as halftone dots, bigger where the water curves more sharply.
// Passes: `cast` is a tiny table of where every creature is, worked out once a frame (three texels each: where it is and which way it faces, what it remembers, what the water has carried it);
// `tank` is the wave field (one texel to four points, two time levels, stepped twice a frame); the picture prints the water, then lays the shadows and the creatures over it, back to front.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's.

constant int STRIDERS = 8;
constant int LEAVES = 3;
constant int DROPS = 2;
constant int BEETLES = 3;
constant int MINNOWS = 9;
constant int MIDGES = 5;
constant int LEAF0 = 8;
constant int DROP0 = 11;
constant int BEETLE0 = 13;
constant int MINNOW0 = 16;
constant int MIDGE0 = 25;

// One row for each creature. Striders: home x and y (shares of the window), seconds between darts, seed. Leaves: home x and y, seed, how fast it turns. Rain: middle x and y, seconds between drops, seed.
// Whirligig beetles: home x and y, seed, how fast it circles (the sign is its way round). Minnows: place in the shoal along and across, seed, size. Midges: home x and y, seed, size.
constant float4 ROLL[30] = {
    float4(0.075, 0.83, 3.1, 0.13), float4(0.19, 0.61, 2.6, 0.71), float4(0.07, 0.4, 3.7, 0.37), float4(0.18, 0.16, 2.9, 0.55),
    float4(0.93, 0.86, 3.4, 0.91), float4(0.815, 0.65, 2.7, 0.29), float4(0.925, 0.4, 3.9, 0.63), float4(0.825, 0.15, 3.2, 0.47),
    float4(0.062, 0.615, 1.3, 0.03), float4(0.94, 0.63, 4.1, -0.024), float4(0.205, 0.385, 2.6, 0.037), float4(0.13, 0.52, 2.3, 0.2),
    float4(0.87, 0.5, 3.1, 0.6), float4(0.205, 0.85, 0.3, 2.1), float4(0.775, 0.39, 1.7, -2.4), float4(0.8, 0.87, 2.9, 1.9),
    float4(0.9, 0.0, 0.1, 1.1), float4(0.45, 0.7, 0.9, 0.9), float4(0.35, -0.8, 1.7, 1.0), float4(0.0, 0.15, 2.3, 1.2),
    float4(-0.2, -0.6, 3.1, 0.85), float4(-0.5, 0.75, 3.8, 1.0), float4(-0.7, -0.1, 4.6, 0.95), float4(-1.0, 0.5, 5.2, 0.8),
    float4(-1.1, -0.7, 6.0, 0.9), float4(0.25, 0.27, 0.4, 1.5), float4(0.1, 0.6, 1.9, 1.3), float4(0.74, 0.86, 3.3, 1.65),
    float4(0.9, 0.26, 4.7, 1.35), float4(0.77, 0.5, 5.9, 1.5)
};

constant float STRIDER_SIZE[8] = { 1.3, 1.1, 1.4, 1.2, 1.2, 1.35, 1.1, 1.3 };
constant float LEAF_LONG[3] = { 50.0, 42.0, 33.0 };
constant float LEAF_WIDE[3] = { 0.5, 0.58, 0.46 };
constant float LEAF_BITE[3] = { 1.0, 0.0, 0.0 };
constant float ROAM = 46.0;
constant float BEETLE_BIG = 1.5;
// Light falls from the upper left, so a shadow on the bed lies this far to the lower right (up is positive).
constant float2 SHADOW = float2(9.0, -11.0);

// ---- numbers from cells ----------------------------------------------------------------------------------------------------------------------------------------------
// Two whole numbers stirred into one word: two odd multipliers fold them in, then xor-shift, multiply, xor-shift, multiply, xor-shift.
inline uint blend_word(int a, int b) {
    uint h = uint(a) * 1830299339u + uint(b) * 2706455657u;
    h = h ^ (h >> 15);
    h = h * 2276178419u;
    h = h ^ (h >> 12);
    h = h * 458427541u;
    return h ^ (h >> 17);
}
inline float low_of(uint h) { return float(h & 65535u) / 65536.0; }
inline float high_of(uint h) { return float(h >> 16) / 65536.0; }
inline float fract_of(float x) { return x - floor(x); }

// ---- the inks ----------------------------------------------------------------------------------------------------------------------------------------------------------
struct Inks {
    float day;
    float3 ground;
    float3 ring_teal;
    float3 ring_coral;
    float3 teal;
    float3 coral;
    float3 over;
    float3 shade;
    float3 minnow;
};

inline Inks inks_of(constant Frame& f) {
    Inks k;
    k.day = 1.0 - f.dark;
    k.ground = mix(float3(17.0, 46.0, 52.0), float3(214.0, 231.0, 224.0), k.day) / 255.0;
    k.ring_teal = mix(float3(35.0, 100.0, 96.0), float3(170.0, 213.0, 203.0), k.day) / 255.0;
    k.ring_coral = mix(float3(90.0, 50.0, 48.0), float3(243.0, 195.0, 182.0), k.day) / 255.0;
    k.teal = mix(float3(82.0, 199.0, 184.0), float3(22.0, 131.0, 125.0), k.day) / 255.0;
    k.coral = mix(float3(245.0, 132.0, 111.0), float3(238.0, 106.0, 85.0), k.day) / 255.0;
    k.over = mix(float3(59.0, 36.0, 51.0), float3(91.0, 58.0, 68.0), k.day) / 255.0;
    k.shade = mix(float3(9.0, 28.0, 33.0), float3(186.0, 215.0, 206.0), k.day) / 255.0;
    k.minnow = mix(float3(42.0, 117.0, 111.0), float3(140.0, 196.0, 185.0), k.day) / 255.0;
    return k;
}

// ---- the water --------------------------------------------------------------------------------------------------------------------------------------------------------
// How the creatures are made smaller in a narrow or a short window, so that the margins do not crowd.
inline float zoom_of(constant Frame& f) { return clamp(min(f.size.x / 1200.0, f.size.y / 760.0), 0.62, 1.0); }

// One turn of a wave, up and then down over `span` seconds, and then nothing.
inline float plop(float age, float span) { return sin(TAU * min(age / span, 1.0)); }

// The wave sheet's height at a place of the window (`up` is the share across and the share up from the foot), read smoothly; its neighbours by whole texels.
inline float height_at(texture2d<float> tank, float2 up) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    return tank.sample(lin, float2(up.x, 1.0 - up.y)).r;
}
// How the water leans at a place: its height a texel to the right minus a texel to the left, and a texel up minus a texel down.
inline float2 lean_at(texture2d<float> tank, float2 up) {
    const float2 step_ = 1.0 / float2(tank.get_width(), tank.get_height());
    return float2(
        height_at(tank, float2(up.x + step_.x, up.y)) - height_at(tank, float2(up.x - step_.x, up.y)),
        height_at(tank, float2(up.x, up.y + step_.y)) - height_at(tank, float2(up.x, up.y - step_.y)));
}

// The way a creature gives to the pointers: the push it would like, never large, and none when a pointer is right on it.
inline float2 give_way(constant Frame& f, float2 at, float wide, float far) {
    float2 shove = float2(0.0);
    for (uint i = 0; i < f.count; i++) {
        const Pointer finger = f.pointers[i];
        const float2 away = at - finger.at;
        const float hold = clamp(1.0 - finger.gone, 0.0, 1.0);
        shove += away * (1.1 * exp(-dot(away, away) / (wide * wide)) * hold * hold);
    }
    return shove / (1.0 + length(shove) / far);
}

// ---- the cast ----------------------------------------------------------------------------------------------------------------------------------------------------------
// Where a strider rests after its k-th dart: a point round its home, its reach depending on which dart it is.
inline float2 strider_stop(constant Frame& f, float4 card, float k) {
    const float2 home = f.size * card.xy;
    const uint h = blend_word(int(k), int(floor(card.w * 1000.0 + 0.5)));
    const float turn = k * 1.9 + low_of(h) * 1.2 + card.w * 6.0;
    const float reach = ROAM * zoom_of(f) * (0.45 + 0.55 * high_of(h));
    return home + float2(cos(turn), sin(turn)) * reach;
}

// The cast: texel (who, 0) is where it is and the way it faces, (who, 1) what it keeps from frame to frame, (who, 2) how far the water has carried it. Reads its own last frame and the last frame's waves.
fragment float4 fs_ripple_cast(SCENE_ARGS) {
    const uint who = uint(in.pos.x);
    const uint row = uint(in.pos.y);
    const float4 card = ROLL[who];
    const float4 kept = s0.read(uint2(who, 1u));
    const float2 carried = s0.read(uint2(who, 2u)).xy;
    const float time = f.time;
    const float dt = f.dt;
    float4 top = float4(0.0);
    float4 bottom = float4(0.0);
    float2 third = float2(0.0);
    if (who < uint(LEAF0)) {
        // A strider rests, darts and glides, on a path that is a function of the clock.
        const float g = time / card.z + card.w;
        const float n = floor(g);
        const float fr = g - n;
        const float2 a = strider_stop(f, card, n);
        const float2 b = strider_stop(f, card, n + 1.0);
        const float2 c = strider_stop(f, card, n + 2.0);
        const float left = 1.0 - min(fr / 0.36, 1.0);
        const float2 base = mix(a, b, 1.0 - left * left * left);
        const float2 ahead = normalize(b - a);
        const float2 facing = normalize(mix(ahead, normalize(c - b), smoothstep(0.58, 0.96, fr)));
        const float stroke = smoothstep(0.0, 0.06, fr) * (1.0 - smoothstep(0.08, 0.36, fr));
        const float2 shove = kept.zw + (give_way(f, base, 110.0, 44.0) - kept.zw) * (1.0 - exp(-dt * 6.0));
        const float2 ride = carried + (clamp(lean_at(s1, base / f.size) * -70.0, -8.0, 8.0) - carried) * (1.0 - exp(-dt * 4.0));
        top = float4(base + shove + ride, facing);
        bottom = float4(stroke, fr * card.z, shove);
        third = ride;
    } else if (who < uint(DROP0)) {
        // A leaf drifts and turns slowly; a pointer nudges it and the water rocks it.
        const float2 home = f.size * card.xy;
        const float2 base = float2(home.x + 22.0 * sin(time * 0.05 + card.z), home.y + 30.0 * sin(time * 0.037 + card.z * 2.0));
        const float2 shove = kept.zw + (give_way(f, base, 130.0, 56.0) - kept.zw) * (1.0 - exp(-dt * 1.6));
        const float2 lean = lean_at(s1, base / f.size);
        const float2 ride = carried + (clamp(lean * -80.0, -9.0, 9.0) - carried) * (1.0 - exp(-dt * 2.5));
        const float turn = card.z * 2.0 + card.w * time + 0.4 * sin(time * 0.11 + card.z) + clamp((ride.x - ride.y) * 0.02, -0.2, 0.2);
        top = float4(base + shove + ride, cos(turn), sin(turn));
        bottom = float4(0.0, 0.0, shove);
        third = ride;
    } else if (who < uint(BEETLE0)) {
        // A raindrop source wanders the margin, one drop every few seconds; it does not keep time, and now and then one does not fall.
        const float dg = time / card.z + card.w;
        const float dk = floor(dg);
        const uint dh = blend_word(int(dk), int(card.w * 77.0));
        const float fallen = high_of(dh) < 0.18 ? 99.0 : max((dg - dk) * card.z - low_of(dh) * 0.5 * card.z, 0.0);
        top = float4(f.size.x * (card.x + 0.08 * sin(dk * 2.4 + card.w * 9.0)), f.size.y * (card.y + 0.34 * sin(dk * 1.7 + card.w * 5.0)), fallen, dk);
        // A drop falls only if no pointer is there when it lands; once it has landed it finishes.
        const float landed = fallen < 0.07 ? (f.count > 0u ? 0.0 : 1.0) : kept.x;
        bottom = float4(landed, 0.0, 0.0, 0.0);
    } else if (who < uint(MINNOW0)) {
        // A whirligig beetle goes round and round, faster when a pointer comes near.
        const float2 home = f.size * card.xy;
        const float2 ring = float2(home.x + 26.0 * sin(time * 0.04 + card.z), home.y + 34.0 * sin(time * 0.031 + card.z * 2.0));
        float alarm = 0.0;
        for (uint i = 0; i < f.count; i++) {
            const Pointer finger = f.pointers[i];
            const float2 away = ring - finger.at;
            alarm = max(alarm, exp(-dot(away, away) / 26000.0) * clamp(1.0 - finger.gone, 0.0, 1.0));
        }
        const float calmer = kept.y + (alarm - kept.y) * (1.0 - exp(-dt * 3.0));
        const float swing = kept.x + card.w * (1.0 + 2.5 * calmer) * dt;
        const float angle = swing - floor(swing / TAU) * TAU;
        const float wide = 17.0 + 6.0 * sin(time * 0.6 + card.z * 3.0);
        const float spin = card.w < 0.0 ? -1.0 : 1.0;
        top = float4(ring.x + wide * cos(angle), ring.y + wide * sin(angle), -sin(angle) * spin, cos(angle) * spin);
        bottom = float4(angle, calmer, 0.0, 0.0);
    } else if (who < uint(MIDGE0)) {
        // A minnow has its place in a shoal that cruises the whole tank under the surface.
        const float2 cruise = float2(time * 0.043 + 1.0, time * 0.071);
        const float2 shoal = float2(f.size.x * (0.5 + 0.41 * sin(cruise.x)), f.size.y * (0.5 + 0.34 * sin(cruise.y)));
        const float2 heading = normalize(float2(f.size.x * 0.41 * 0.043 * cos(cruise.x), f.size.y * 0.34 * 0.071 * cos(cruise.y) + 0.01));
        const float2 across = float2(-heading.y, heading.x);
        const float2 place = shoal + heading * (card.x * 62.0 + 7.0 * sin(time * 0.7 + card.z)) + across * (card.y * 44.0 + 6.0 * sin(time * 0.53 + card.z * 2.0));
        const float2 shove = kept.zw + (give_way(f, place, 150.0, 80.0) - kept.zw) * (1.0 - exp(-dt * 4.0));
        const float2 nose = normalize(heading + across * (0.25 * sin(time * 0.53 + card.z * 2.0)) + shove * 0.02);
        top = float4(place + shove, nose);
        bottom = float4(card.z, card.w, shove);
    } else {
        // A midge glides in slow loops in the air over one patch of water.
        const float s = card.z;
        const float2 home = f.size * card.xy;
        const float2 patch = float2(home.x + 34.0 * sin(time * 0.05 + s), home.y + 44.0 * sin(time * 0.037 + s * 2.0));
        const float2 dance = float2(14.0 * sin(time * 1.3 + s * 7.0) + 5.0 * sin(time * 2.9 + s * 3.0), 12.0 * cos(time * 1.1 + s * 5.0) + 5.0 * sin(time * 2.3 + s));
        const float2 going = normalize(float2(18.0 * cos(time * 1.3 + s * 7.0) + 14.5 * cos(time * 2.9 + s * 3.0) + 0.01, -13.0 * sin(time * 1.1 + s * 5.0) + 11.5 * cos(time * 2.3 + s)));
        const float2 shove = kept.zw + (give_way(f, patch, 120.0, 70.0) - kept.zw) * (1.0 - exp(-dt * 8.0));
        top = float4(patch + dance + shove, going);
        bottom = float4(card.w, 0.0, shove);
    }
    return row == 0u ? top : (row == 1u ? bottom : float4(third, 0.0, 0.0));
}

// ---- the tank ----------------------------------------------------------------------------------------------------------------------------------------------------------
inline float2 tank_texel(texture2d<float> tank, int2 at, int dx, int dy) {
    const int2 last = int2(int(tank.get_width()) - 1, int(tank.get_height()) - 1);
    return tank.read(uint2(clamp(at + int2(dx, dy), int2(0), last))).rg;
}

// One step of the waves: red is the height now, green the height a step ago. Two of these run each frame, and `pace` keeps the waves' speed the same when frames come slower than thirty a second.
inline float4 tank_step(float2 frag, constant Frame& f, texture2d<float> s0, texture2d<float> s1) {
    const int2 at = int2(frag);
    const float2 texels = float2(s0.get_width(), s0.get_height());
    const float2 point = float2(frag.x + 0.5, texels.y - (frag.y + 0.5)) * (f.size / texels);
    const float2 uv = point / f.size;
    const float2 me = tank_texel(s0, at, 0, 0);
    const float2 plus = tank_texel(s0, at, 1, 0) + tank_texel(s0, at, -1, 0) + tank_texel(s0, at, 0, 1) + tank_texel(s0, at, 0, -1);
    const float2 cross = tank_texel(s0, at, 1, 1) + tank_texel(s0, at, -1, 1) + tank_texel(s0, at, 1, -1) + tank_texel(s0, at, -1, -1);
    const float2 bend = (plus * 4.0 + cross - me * 20.0) / 6.0;
    // A beach round the rim soaks the waves up.
    const float rim = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    const float beach = 1.0 - smoothstep(0.0, 0.07, rim);
    const float pace = clamp(f.dt * 30.0, 0.6, 1.5);
    const float push = pace * pace;
    const float drag = 0.0045 * pace + 0.2 * beach * beach;
    float next = me.x + (1.0 - drag) * (me.x - me.y) + 0.15 * push * bend.x + 0.03 * (bend.x - bend.y);

    // Each pointer is a dipper: the water under it is held to a height that swings down and up (held to, not added to, so nothing can pile up however hard a finger scrubs). The dipper is drawn from where
    // the pointer was to where it is, so a fast one leaves a line and not beads, and the faster it goes the lighter it presses.
    for (uint i = 0; i < f.count; i++) {
        const Pointer finger = f.pointers[i];
        const float moved = length(finger.at - finger.was);
        const float2 aim = (finger.at - finger.was) / max(moved, 0.01);
        const float2 from = point - finger.was;
        const float along = dot(from, aim);
        const float beyond = max(max(-along, along - moved), 0.0);
        const float away = max(dot(from, from) - along * along, 0.0) + beyond * beyond;
        const float light = 1.0 / (1.0 + moved * moved / 400.0);
        const float hold = 1.0 - smoothstep(0.0, 0.35, finger.gone);
        const float press = (0.35 + 0.65 * finger.down) * (1.0 - 0.6 * finger.over);
        const float want = -0.55 * press * cos(TAU * 1.2 * finger.age);
        next += (want - next) * 0.5 * exp(-away / 200.0) * hold * light;
    }
    // With nobody there, two raindrops wander the margins.
    for (int j = DROP0; j < BEETLE0; j++) {
        const float4 drop = s1.read(uint2(uint(j), 0u));
        const float2 off = point - drop.xy;
        next += s1.read(uint2(uint(j), 1u)).x * push * 0.036 * plop(drop.z, 0.62) * exp(-dot(off, off) / 220.0);
    }
    // Each strider's push-off drops a small ripple.
    for (int j = 0; j < STRIDERS; j++) {
        const float2 off = point - s1.read(uint2(uint(j), 0u)).xy;
        next += push * 0.007 * plop(s1.read(uint2(uint(j), 1u)).y, 0.4) * exp(-dot(off, off) / 90.0);
    }
    // Each whirligig trails fine ripples.
    for (int j = BEETLE0; j < MINNOW0; j++) {
        const float2 off = point - s1.read(uint2(uint(j), 0u)).xy;
        next += (0.05 * sin(f.time * 15.0 + float(j)) - next) * 0.3 * exp(-dot(off, off) / 60.0);
    }
    return float4(clamp(next, -2.0, 2.0), me.x, 0.0, 1.0);
}

fragment float4 fs_ripple_tank_a(SCENE_ARGS) { return tank_step(in.pos.xy, f, s0, s1); }
fragment float4 fs_ripple_tank_b(SCENE_ARGS) { return tank_step(in.pos.xy, f, s0, s1); }

// ---- printing ----------------------------------------------------------------------------------------------------------------------------------------------------------
// 1 inside a shape whose edge is at `d` = 0, fading to 0 across the edge; `crisp` is one over the edge's full width.
inline float inside(float d, float crisp) { return clamp(0.5 - d * crisp, 0.0, 1.0); }
// An edge about a pixel and a half wide, never finer than a point.
inline float crisp_of(float px) { return 1.0 / max(px * 1.4, 0.9); }

// One halftone screen: dots on a turned grid, each as big as the tone under it asks.
inline float screen_dots(float2 at, float ca, float sa, float pitch, float tone, float crisp) {
    const float2 r = float2(at.x * ca + at.y * sa, at.y * ca - at.x * sa) / pitch;
    const float2 cell = floor(r);
    const float2 off = r - cell - 0.5;
    const float wobble = low_of(blend_word(int(cell.x), int(cell.y)));
    const float radius = pitch * 0.31 * sqrt(tone) * (0.85 + 0.25 * wobble);
    return inside(length(off) * pitch - radius, crisp) * step(0.01, tone);
}

// How far `at` is from the stroke that runs from a to b: how far along it the point lies, how far it overshoots either end, and how far to the side.
inline float to_line(float2 at, float2 a, float2 b) {
    const float reach = length(b - a);
    const float2 aim = (b - a) / reach;
    const float2 from = at - a;
    const float along = dot(from, aim);
    const float beyond = max(max(-along, along - reach), 0.0);
    const float aside = max(dot(from, from) - along * along, 0.0);
    return sqrt(aside + beyond * beyond);
}

// Paper tooth: the solid inks do not quite cover. Two numbers, one for each plate.
inline float2 tooth_at(float2 at) {
    const float t = high_of(blend_word(int(at.x / 1.4), int(at.y / 1.4)));
    return float2(1.0 - 0.4 * step(0.9, t), 1.0 - 0.4 * step(t, 0.1));
}

// The two plates laid down as one premultiplied colour.
inline float4 printed(Inks k, float ink_teal, float ink_coral, float2 at) {
    const float2 tooth = tooth_at(at);
    const float t = ink_teal * tooth.x;
    const float c = ink_coral * tooth.y;
    return float4(k.teal * t * (1.0 - c) + k.coral * c * (1.0 - t) + k.over * t * c, 1.0 - (1.0 - t) * (1.0 - c));
}

// A shadow on the bed: a flat tint, premultiplied.
inline float4 shaded(Inks k, float shadow) { return float4(k.shade * shadow * 0.75, shadow * 0.75); }

// What the water's slope does to a place seen through it.
inline float2 sway_at(texture2d<float> tank, float2 up) { return clamp(lean_at(tank, up) * 40.0, -6.0, 6.0); }

// A leaf's blade in its own frame, one unit from middle to tip: round at the stalk, pointed at the tip, fine-toothed. Below zero is inside, in points.
inline float blade_of(float2 u, float long_, float wide) {
    const float x = clamp(u.x, -1.0, 1.0);
    const float half_ = wide * sqrt(1.0 + x) * (1.0 - x) * (0.918 + 0.03 * sin(x * 26.0));
    return (abs(u.y) - half_ + max(abs(u.x) - 1.0, 0.0)) * long_;
}

// A strider's body and feet in its own frame (x ahead, y out to the side, mirrored); `row` is how far into a stroke it is.
inline float strider_body(float2 at) { return min((length(float2((at.x + 2.0) / 12.5, at.y / 2.6)) - 1.0) * 2.6, length(float2(at.x - 11.8, at.y)) - 2.1); }
inline float2 mid_knee(float row) { return float2(6.5 - row, 13.0); }
inline float2 mid_foot(float row) { return float2(13.0 - 12.0 * row, 29.0); }
constant float2 HIND_KNEE = float2(-13.0, 10.0);
inline float2 hind_foot(float row) { return float2(-27.0 + 3.0 * row, 19.0); }
constant float2 FORE_FOOT = float2(15.5, 7.0);

inline float4 over_(float4 top, float4 under) { return top + under * (1.0 - top.a); }

fragment float4 fs_ripple_view(SCENE_ARGS) {
    const float2 pt = pos_up(in, f);
    const float2 uv = pt / f.size;
    const float time = f.time;
    const float crisp = crisp_of(f.px);
    const float zoom = zoom_of(f);
    const Inks k = inks_of(f);
    texture2d<float> crew = s0;
    texture2d<float> tank = s1;

    // ---- the water: a ripple tank shows waves by how they bend light, a crest is a lens, so what prints is not the water's height but how sharply it curves (its height here against the water a step away on four
    // sides). Long slow swells curve too gently to print at all; only true crests and troughs do.
    const float ux = 12.0 / f.size.x;
    const float uy = 12.0 / f.size.y;
    const float height = height_at(tank, uv);
    const float east = height_at(tank, float2(uv.x + ux, uv.y));
    const float west = height_at(tank, float2(uv.x - ux, uv.y));
    const float north = height_at(tank, float2(uv.x, uv.y + uy));
    const float south = height_at(tank, float2(uv.x, uv.y - uy));
    const float curve = height - (east + west + north + south) / 4.0;
    const float2 sway = clamp(float2(east - west, north - south) * 26.0, -6.0, 6.0);
    // Crests print on the teal screen, troughs fainter on the coral screen; the sharper the crest, the bigger its dots.
    const float crest_dots = screen_dots(pt, 0.966, 0.259, 7.5, smoothstep(0.006, 0.07, curve), crisp);
    const float trough_dots = screen_dots(pt, 0.259, 0.966, 7.5, smoothstep(0.006, 0.07, -curve) * 0.6, crisp);

    // Pebbles on the bed, seen through the water: a flat tint, bent by the waves over it.
    const float2 bq = (pt + sway * 2.4) / 118.0;
    const float2 bcell = floor(bq);
    const uint bh = blend_word(int(bcell.x) + 31, int(bcell.y) + 17);
    const float bturn = high_of(bh) * 6.3;
    const float2 brel = (bq - bcell - float2(0.3 + 0.4 * low_of(bh), 0.3 + 0.4 * high_of(bh))) * 118.0;
    const float bsize = 6.0 + 9.0 * fract_of(low_of(bh) * 5.7);
    const float2 blong = float2(brel.x * cos(bturn) + brel.y * sin(bturn), (brel.y * cos(bturn) - brel.x * sin(bturn)) * 1.5);
    const float pebble = inside(length(blong) - bsize, 0.4) * step(0.55, fract_of(high_of(bh) * 3.1));

    // A film of pollen: fine specks that ride the slope, so a passing ring is seen moving through them.
    const float2 q = pt + sway * 2.0 + float2(time * 3.2, time * -1.9);
    const float2 dq = q / 23.0;
    const float2 dcell = floor(dq);
    const uint dh = blend_word(int(dcell.x) + 7, int(dcell.y));
    const float dust = inside(length(dq - dcell - float2(0.25 + 0.5 * low_of(dh), 0.25 + 0.5 * high_of(dh))) * 23.0 - 0.75, crisp) * step(0.5, fract_of(low_of(dh) * 7.3));

    // Small things afloat, one to a cell: bubbles, seeds, a pair of duckweed fronds. The water moves them but, unlike the pollen, hardly bends them.
    const float2 fq = (pt + sway * 0.6 + float2(time * 3.2, time * -1.9)) / 70.0;
    const float2 fcell = floor(fq);
    const uint fh = blend_word(int(fcell.x), int(fcell.y));
    const float kind = fract_of(low_of(fh) * 13.7);
    const float2 frel = (fq - fcell - float2(0.22 + 0.56 * low_of(fh), 0.22 + 0.56 * high_of(fh))) * 70.0;
    const float fsize = fract_of(high_of(fh) * 9.1);
    const float bubble = inside(abs(length(frel) - 1.9 - 1.6 * fsize) - 0.55, crisp) * step(0.42, kind) * step(kind, 0.68);
    const float2 lie = float2(cos(fsize * 6.3), sin(fsize * 6.3));
    const float lies = dot(frel, lie);
    const float spill = max(abs(lies) - 2.6, 0.0);
    const float seed = inside(sqrt(max(dot(frel, frel) - lies * lies, 0.0) + spill * spill) - 0.9, crisp) * step(0.68, kind) * step(kind, 0.9);
    const float frond = inside(min(length(frel - lie * 1.5), length(frel + lie * 1.6) + 0.5) - 1.7, crisp) * step(0.9, kind);

    float3 water = mix(k.ground, k.shade, pebble * 0.4);
    water = mix(water, k.ring_teal, crest_dots);
    water = mix(water, k.ring_coral, trough_dots);
    water = mix(water, k.ring_teal, dust * 0.8);
    water = mix(water, mix(k.ring_teal, k.teal, 0.5), max(bubble, frond));
    water = mix(water, mix(k.ring_coral, k.coral, 0.6), seed);
    float4 color = float4(water, 1.0);

    const float2 slope = sway_at(tank, uv);

    // ---- minnows, under the surface: flat tints, bent by the water over them.
    for (int i = 0; i < MINNOWS; i++) {
        const float4 top = crew.read(uint2(uint(MINNOW0 + i), 0u));
        const float4 bottom = crew.read(uint2(uint(MINNOW0 + i), 1u));
        const float2 off = pt - top.xy;
        if (abs(off.x) > 30.0 || abs(off.y) > 30.0) continue;
        const float2 rel = (off + slope * 1.8) / (bottom.y * zoom);
        const float2 nose = top.zw;
        const float x = dot(rel, nose);
        const float wag = sin(time * 6.0 + bottom.x * 5.0);
        // The tail swings and the body follows a little.
        const float back = clamp((2.0 - x) / 14.0, 0.0, 1.0);
        const float y = nose.x * rel.y - nose.y * rel.x - wag * 4.5 * back * back;
        const float body = (length(float2((x - 3.0) / 9.5, y / 3.1)) - 1.0) * 3.1;
        // A forked tail: a wedge with a notch cut into its end.
        const float tail = max(abs(y) - 0.5 - clamp((-6.0 - x) / 7.0, 0.0, 1.0) * 4.2, max(-13.0 + (4.2 - abs(y)) * 0.7 - x, x + 5.0));
        const float fins = to_line(float2(x, abs(y)), float2(5.0, 2.6), float2(1.5, 6.0)) - 0.8;
        const float ink = inside(min(min(body, tail), fins), crisp) * 0.9;
        color = over_(float4(k.minnow * ink, ink), color);
    }

    // ---- shadows lie on the bed, under everything that floats, so they are laid down before the creatures on the surface.
    for (int i = 0; i < LEAVES; i++) {
        const float4 top = crew.read(uint2(uint(LEAF0 + i), 0u));
        const float long_ = LEAF_LONG[i] * zoom;
        const float2 off = pt - (top.xy + SHADOW * 1.3);
        const float half_ = long_ * 1.05 + 14.0;
        if (abs(off.x) > half_ || abs(off.y) > half_) continue;
        const float2 from = off + slope * 1.6;
        const float2 u = float2(from.x * top.z + from.y * top.w, from.y * top.z - from.x * top.w) / long_;
        color = over_(shaded(k, inside(blade_of(u, long_, LEAF_WIDE[i]), 0.2)), color);
    }
    for (int i = 0; i < STRIDERS; i++) {
        const float4 top = crew.read(uint2(uint(i), 0u));
        const float row = crew.read(uint2(uint(i), 1u)).x;
        const float big = STRIDER_SIZE[i] * zoom;
        const float2 off = pt - (top.xy + SHADOW);
        const float half_ = 41.0 * big + 12.0;
        if (abs(off.x) > half_ || abs(off.y) > half_) continue;
        const float2 nose = top.zw;
        const float2 rel = (off + slope * 1.6) / big;
        const float2 s = float2(dot(rel, nose), abs(nose.x * rel.y - nose.y * rel.x));
        // Each dimple throws a round shadow much bigger than the foot, and the body a thin one.
        const float edge = big / 4.4;
        const float dimples = max(max(inside(length(s - mid_foot(row)) - 7.5, edge), inside(length(s - hind_foot(row)) - 6.5, edge)),
                                  max(inside(length(s - FORE_FOOT) - 3.8, edge), inside(strider_body(s) - 0.5, edge) * 0.7));
        color = over_(shaded(k, dimples), color);
    }
    // The beetles' shadows, and the midges', which fall far from them because they are in the air.
    for (int i = 0; i < BEETLES + MIDGES; i++) {
        const bool beetle = i < BEETLES;
        const uint who = uint(BEETLE0 + i + (beetle ? 0 : MINNOWS));
        const float4 top = crew.read(uint2(who, 0u));
        const float big = (beetle ? BEETLE_BIG : crew.read(uint2(who, 1u)).x) * zoom;
        const float half_ = beetle ? 24.0 : 15.0;
        const float2 off = pt - (top.xy + SHADOW * (beetle ? 0.7 * big : 1.7));
        if (abs(off.x) > half_ || abs(off.y) > half_) continue;
        const float long_ = beetle ? 8.0 * big : 4.2 * big;
        const float wide = beetle ? 1.0 : 1.6;
        const float2 from = off + slope;
        const float2 nose = top.zw;
        color = over_(shaded(k, inside(length(float2(dot(from, nose) / wide, nose.x * from.y - nose.y * from.x)) - long_ / wide, 0.3) * 0.9), color);
    }

    // ---- a crown of droplets where a raindrop has just landed.
    for (int i = 0; i < DROPS; i++) {
        const float4 drop = crew.read(uint2(uint(DROP0 + i), 0u));
        const float2 rel = pt - drop.xy;
        if (abs(rel.x) > 46.0 || abs(rel.y) > 46.0) continue;
        const float landed = crew.read(uint2(uint(DROP0 + i), 1u)).x;
        const float fly = clamp(drop.z / 0.8, 0.0, 1.0);
        const float spoke = floor(atan2(rel.y, rel.x) / 0.898 + 0.5);
        const float luck = low_of(blend_word(int(spoke), int(drop.w)));
        const float far = 5.0 + (16.0 + 16.0 * luck) * (1.0 - (1.0 - fly) * (1.0 - fly));
        const float bead = length(rel - float2(cos(spoke * 0.898), sin(spoke * 0.898)) * far);
        const float big = (1.3 + 1.3 * luck) * (1.0 - fly);
        color = over_(printed(k, landed * inside(bead - big, crisp) * step(fly, 0.98) * step(0.001, fly), 0.0, pt), color);
    }

    // ---- the leaves.
    for (int i = 0; i < LEAVES; i++) {
        const float4 top = crew.read(uint2(uint(LEAF0 + i), 0u));
        const float long_ = LEAF_LONG[i] * zoom;
        const float wide = LEAF_WIDE[i];
        const float2 off = pt - top.xy;
        const float half_ = long_ * 1.38 + 6.0;
        if (abs(off.x) > half_ || abs(off.y) > half_) continue;
        const float ca = top.z;
        const float sa = top.w;
        const float2 ut = float2(off.x * ca + off.y * sa, off.y * ca - off.x * sa) / long_;
        // The teal plate lies true; the coral plate is a little out of register, more so where the water leans.
        const float2 shifted = off + float2(1.5, -1.1) + slope * 0.35;
        const float2 uc = float2(shifted.x * ca + shifted.y * sa, shifted.y * ca - shifted.x * sa) / long_;
        const float bite = LEAF_BITE[i];
        const float nib_t = bite * inside((length(float2(ut.x - 0.2, ut.y - wide * 0.86)) - 0.2) * long_, crisp);
        const float nib_c = bite * inside((length(float2(uc.x - 0.2, uc.y - wide * 0.86)) - 0.2) * long_, crisp);
        const float fill = inside(blade_of(uc, long_, wide), crisp) * (1.0 - nib_c);
        const float on_leaf = inside(blade_of(ut, long_, wide), crisp) * (1.0 - nib_t);
        const float within = inside(blade_of(ut, long_, wide) + 2.8, 0.625) * (1.0 - nib_t);
        const float rib = inside(abs(ut.y) * long_ - 1.0, crisp) * step(-1.32, ut.x) * step(ut.x, 0.86);
        const float lane = (ut.x - 1.15 * abs(ut.y)) * 3.3;
        const float vein = inside(abs(lane - floor(lane) - 0.5) * long_ / 5.0 - 0.7, crisp) * within * step(-0.8, ut.x);
        const float shade = screen_dots(pt, 0.966, 0.259, 5.5, 0.62, crisp) * on_leaf * step(ut.y, 0.0);
        // Two beads of water sit on the blade.
        const float2 m0 = float2(0.3, -wide * 0.4);
        const float2 m1 = float2(-0.45, wide * 0.45);
        const float bead0 = inside(abs(length(ut - m0) * long_ - 3.2) - 0.7, crisp) * step(0.25, length(ut - m0 - float2(0.03, 0.03)) * long_ / 3.2);
        const float bead1 = inside(abs(length(ut - m1) * long_ - 2.3) - 0.7, crisp) * step(0.25, length(ut - m1 - float2(0.03, 0.03)) * long_ / 2.3);
        const float beads = max(bead0, bead1) * on_leaf;
        color = over_(printed(k, max(max(rib, vein), max(shade, beads)), fill, pt), color);
    }

    // ---- the whirligig beetles.
    for (int i = 0; i < BEETLES; i++) {
        const float4 top = crew.read(uint2(uint(BEETLE0 + i), 0u));
        const float2 off = pt - top.xy;
        if (abs(off.x) > 22.0 || abs(off.y) > 22.0) continue;
        const float big = BEETLE_BIG * zoom;
        const float w = crisp * big;
        const float2 nose = top.zw;
        const float2 at = float2(dot(off, nose) / big, abs(nose.x * off.y - nose.y * off.x) / big);
        const float shell = (length(float2(at.x / 7.4, at.y / 4.8)) - 1.0) * 4.8;
        // A seam down the back, a collar and two pairs of oar legs are the coral plate's share.
        const float seam = inside(at.y - 0.6, w) * inside(shell + 1.0, w) * step(at.x, 3.0);
        const float collar = inside(abs(at.x - 3.4) - 0.55, w) * inside(shell + 1.0, w);
        const float oars = inside(min(to_line(at, float2(-1.5, 4.0), float2(-7.0, 9.5)), to_line(at, float2(3.0, 4.0), float2(6.5, 8.0))) - 0.7, w);
        color = over_(printed(k, inside(shell, w), max(max(seam, collar), oars), pt), color);
    }

    // ---- the water striders.
    for (int i = 0; i < STRIDERS; i++) {
        const float4 top = crew.read(uint2(uint(i), 0u));
        const float row = crew.read(uint2(uint(i), 1u)).x;
        const float big = STRIDER_SIZE[i] * zoom;
        const float2 off = pt - top.xy;
        const float half_ = 41.0 * big + 4.0;
        if (abs(off.x) > half_ || abs(off.y) > half_) continue;
        const float w = crisp * big;
        const float2 nose = top.zw;
        // Its own frame: x ahead, y out to the side, mirrored. The teal plate lies true, the coral plate is out of register.
        const float2 rel_t = off / big;
        const float2 rel_c = (off + float2(1.5, -1.1) + slope * 0.35) / big;
        const float2 t = float2(dot(rel_t, nose), abs(nose.x * rel_t.y - nose.y * rel_t.x));
        const float2 c = float2(dot(rel_c, nose), abs(nose.x * rel_c.y - nose.y * rel_c.x));
        const float2 knee = mid_knee(row);
        const float2 foot = mid_foot(row);
        const float2 hind = hind_foot(row);
        const float legs = min(min(to_line(c, float2(2.5, 1.4), knee), to_line(c, knee, foot)),
                               min(min(to_line(c, float2(-3.0, 1.4), HIND_KNEE), to_line(c, HIND_KNEE, hind)), to_line(c, float2(7.5, 1.2), FORE_FOOT)));
        const float knees = min(length(c - knee), length(c - HIND_KNEE)) - 1.35;
        const float feeler = to_line(c, float2(13.0, 0.9), float2(19.0, 4.6)) - 0.4;
        const float coral = max(max(inside(strider_body(c), w), inside(legs - 0.8, w)), max(inside(knees, w), inside(feeler, w)));
        // A dimple under each foot: a ring, heavier on its outer side.
        const float dimple_m = inside(abs(length(t - foot) - 5.4) - 1.0, w) * (0.5 + 0.5 * clamp((t.y - foot.y) / 5.4 + 0.3, -1.0, 1.0));
        const float dimple_h = inside(abs(length(t - hind) - 4.8) - 1.0, w) * (0.5 + 0.5 * clamp((t.y - hind.y) / 4.8 + 0.3, -1.0, 1.0));
        const float dimple_f = inside(abs(length(t - FORE_FOOT) - 3.0) - 1.0, w) * (0.5 + 0.5 * clamp((t.y - FORE_FOOT.y) / 3.0 + 0.3, -1.0, 1.0));
        // The teal plate also carries a stripe down the back, three bands across the tail, and the eyes.
        const float stripe = inside(length(float2(t.x - clamp(t.x, -1.0, 7.0), t.y)) - 0.6, w);
        const float bands = inside(abs(t.x + 7.5 - 3.0 * clamp(floor((t.x + 7.5) / 3.0 + 0.5), -1.0, 1.0)) - 0.45, w) * inside(t.y - 2.2, w);
        const float eyes = inside(length(float2(t.x - 12.6, t.y - 1.6)) - 0.95, w);
        const float teal = max(max(max(dimple_m, dimple_h), max(dimple_f, stripe)), max(bands, eyes));
        color = over_(printed(k, teal, coral, pt), color);
    }

    // ---- the midges dance in the air over the water.
    for (int i = 0; i < MIDGES; i++) {
        const float4 top = crew.read(uint2(uint(MIDGE0 + i), 0u));
        const float big = crew.read(uint2(uint(MIDGE0 + i), 1u)).x * zoom;
        const float2 off = pt - top.xy;
        const float half_ = 8.0 * big + 3.0;
        if (abs(off.x) > half_ || abs(off.y) > half_) continue;
        const float w = crisp * big;
        const float2 nose = top.zw;
        const float2 at = float2(dot(off, nose) / big, abs(nose.x * off.y - nose.y * off.x) / big);
        const float body = (length(float2(at.x / 3.6, at.y / 1.2)) - 1.0) * 1.2;
        // Wings beat too fast to see: each prints as a pale fan.
        const float wing = (length(float2((at.x + 1.2 - at.y * 0.45) / 2.3, (at.y - 3.0) / 3.0)) - 1.0) * 2.3;
        color = over_(printed(k, inside(wing, w) * 0.7, inside(body, w), pt), color);
    }
    return float4(color.rgb, 1.0);
}
