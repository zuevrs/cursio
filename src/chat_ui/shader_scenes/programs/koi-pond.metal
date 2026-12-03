// Koi Pond: a pond seen from above, with real travelling ripples, koi that each steer themselves, and feeding. The bottom (silt, three sizes of stone, sunken maple leaves) and what lies on or over the
// surface (bank stones, pads, two lilies, reeds, duckweed, a maple bough) are painted once into sheets of their own; the water is the wave equation on a coarse grid that the pointers, the koi's mouths and the
// striders' feet push on; the koi steer themselves from a small table and are drawn into a layer, which the picture bends through the water's slope, lights, and drops shadows from.
// Passes: `bed` and `top` (painted once, and again if the window changes size), `table` (the koi, the pellets, the striders and fireflies, the leaves afloat and the last presses, one row each),
// `stir` (what pushes the water this frame), `wave` (two steps of the water a frame), `koi` (the koi drawn into a layer), `look` (the picture: bottom, light, koi and surface put together through the moving
// water) and the last pass, which lays the small floating things and the night's lights over it and the film's grain.
// Adapted for this app from the scene of the same name in the theme-examples plugin of Anthropic (Apache License 2.0; NOTICES.md says what was changed): rewritten for Metal in this app's table language,
// the passes, the formulas and the numbers of the look following the original's. THE SESSION: the host tells the pond what the Thread behind it is doing (`params` rows 1 and 2: busy, pace, waiting, making,
// trouble, helpers) and where the message box stands (row 0), and the pond answers it: while work goes on the koi string out on one slow circuit and midges touch the water, while the person is waited for every
// koi comes and hovers in a fan round the box, when a turn ends the gold one rolls and the others glide off from the box, trouble sends them all down and when it is mended they come up one after another and
// gulp, each helper at work brings a school of three fry, and while a file is written leaves drop from the bough. With every row zero the pond is as it always is.

constant float2 SUN = float2(-0.55, 0.83);
constant float PI_ = 3.14159265359;

// One layout unit: a point in a 1512x945 window, smaller in a smaller one, so the pond keeps its proportions.
inline float unit_of(constant Frame& f) { return sqrt(f.size.x * f.size.y) / 1195.0; }

// ---- numbers from cells ----------------------------------------------------------------------------------------------------------------------------------------------
// Integer mixing of a lattice point and a seed: three odd multipliers folded in, then two rounds of xor-shift and multiply, and a last xor-shift.
inline uint mix_i(int x, int y, int k) {
    uint h = uint(x) * 0x43e2d1ddu + uint(y) * 0x6d2a9e3bu + uint(k) * 0x2c7f0a8du;
    h = h ^ (h >> 14);
    h = h * 0x4e9d3a67u;
    h = h ^ (h >> 11);
    h = h * 0x35a6c2d9u;
    return h ^ (h >> 17);
}
// Four numbers from 0 to 1 out of one mixed word, a byte each.
inline float4 four(uint h) { return float4(float(h & 255u), float((h >> 8) & 255u), float((h >> 16) & 255u), float(h >> 24)) / 256.0; }
inline float one_i(int x, int y, int k) { return float(mix_i(x, y, k)) / 4294967296.0; }
inline float one(float x, float y, float k) { return one_i(int(x), int(y), int(k)); }
inline float4 four_f(float x, float y, float k) { return four(mix_i(int(x), int(y), int(k))); }
inline float sat(float x) { return clamp(x, 0.0, 1.0); }
inline float gmod(float x, float y) { return x - y * floor(x / y); }

// Smooth lattice noise, 0 to 1.
inline float lattice(float2 at, float seed) {
    const float2 corner = floor(at);
    const float2 ease = smoothstep(0.0, 1.0, at - corner);
    const float lo = mix(one(corner.x, corner.y, seed), one(corner.x + 1.0, corner.y, seed), ease.x);
    const float hi = mix(one(corner.x, corner.y + 1.0, seed), one(corner.x + 1.0, corner.y + 1.0, seed), ease.x);
    return mix(lo, hi, ease.y);
}
// Three sizes of it laid over each other, for mottling.
inline float layered(float2 at, float seed) { return lattice(at, seed) * 0.5 + lattice(at * 2.03 + 17.0, seed + 1.0) * 0.3 + lattice(at * 4.1 + 31.0, seed + 2.0) * 0.2; }

// How far a point is from the stroke that runs from a to b: its offset across the stroke, and how far it overshoots either end along it.
inline float stroke_away(float2 pt, float2 a, float2 b) {
    const float2 run = b - a;
    const float len = length(run);
    const float2 along = run / max(len, 0.001);
    const float2 rel = pt - a;
    const float t = dot(rel, along);
    const float across = rel.x * along.y - rel.y * along.x;
    const float past = max(max(-t, t - len), 0.0);
    return sqrt(across * across + past * past);
}

// Where the bottom rises into shallow shelves: 1 on the shelves beside the text, 0 in the deep middle.
inline float shelf_of(float2 uv, float wob) {
    const float l = 1.0 - smoothstep(0.1, 0.36, uv.x + wob - 0.05 * uv.y);
    const float r = 1.0 - smoothstep(0.08, 0.34, 1.0 - uv.x + wob - 0.08 * (1.0 - uv.y));
    return max(l, r);
}

// Where a texel of a state sheet lies, in the window's points from the lower left, and the sheet's own texel size in points.
inline float2 texel_point(constant Frame& f, texture2d<float> sheet, float2 frag) {
    const float2 dims = float2(sheet.get_width(), sheet.get_height());
    return float2(frag.x + 0.5, dims.y - (frag.y + 0.5)) * (f.size / dims);
}

// ---- the bottom -----------------------------------------------------------------------------------------------------------------------------------------------------------
constant float3 STONE[6] = { float3(0.46, 0.46, 0.43), float3(0.5, 0.44, 0.33), float3(0.43, 0.32, 0.24), float3(0.34, 0.38, 0.4), float3(0.58, 0.55, 0.46), float3(0.27, 0.27, 0.26) };

inline float3 stone_layer(constant Frame& f, float3 col, float2 q, float cell, float seed, float u, float thin) {
    const float2 g = q / cell;
    const float2 gi = floor(g);
    float best = 4.0;
    float2 bd = float2(1.0, 0.0);
    float4 bp = float4(0.0);
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            const float cx = gi.x + float(i);
            const float cy = gi.y + float(j);
            const float4 r = four_f(cx, cy, seed);
            const float2 c = float2(cx + 0.25 + 0.5 * r.x, cy + 0.25 + 0.5 * r.y);
            const float dens = max(shelf_of(c * cell * u / f.size, 0.03 * sin(c.y * 1.7)), 0.13) * thin;
            const float2 d = g - c;
            const float a = r.z * 3.1;
            const float ca = cos(a);
            const float sa = sin(a);
            const float2 e = float2(ca * d.x + sa * d.y, (ca * d.y - sa * d.x) * (1.1 + 0.5 * r.w));
            const float rad = 0.2 + 0.3 * r.w;
            const float gone = step(dens, fract(r.x * 13.7 + r.y * 5.3));
            const float t = length(e) / rad + gone * 9.0;
            if (t < best) {
                best = t;
                bd = d;
                bp = r;
            }
        }
    }
    // No stone is an ellipse: its outline is pushed in and out, and its foot lies under the silt.
    const float grain = lattice(q / (cell * 0.06), seed + 5.0);
    const float fuzz = lattice(q / (cell * 0.3), seed + 7.0);
    const float rim = best + (fuzz - 0.5) * 0.34;
    const float inside = smoothstep(1.0, 0.8, rim);
    const float2 dn = normalize(bd);
    const float lam = dot(dn, SUN) * min(best, 1.6);
    const float dome = sqrt(max(0.0, 1.0 - best * best));
    const float idx = floor(bp.w * 5.99);
    const float3 pal = STONE[int(idx)];
    float3 sc = pal * (0.84 + 0.1 * dome + 0.15 * lam) * (0.86 + 0.28 * grain);
    // Green fuzz furs the tops; silt buries the edges.
    sc = mix(sc, float3(0.29, 0.35, 0.19) * (0.75 + 0.5 * grain), smoothstep(0.42, 0.8, fuzz) * 0.6);
    sc = mix(sc, col, smoothstep(0.45, 1.0, rim) * 0.7);
    const float shade = smoothstep(1.5, 1.0, best) * (1.0 - inside) * clamp(0.5 - 0.6 * lam, 0.0, 1.0);
    return mix(col * (1.0 - 0.34 * shade), sc, inside);
}

inline float3 sunk_leaf(float3 col, float2 q, float seed) {
    const float cell = 190.0;
    const float2 g = q / cell;
    const float2 gi = floor(g);
    float3 out_ = col;
    for (int j = -1; j <= 0; j++) {
        for (int i = -1; i <= 0; i++) {
            const float cx = gi.x + float(i) + step(0.5, g.x - gi.x);
            const float cy = gi.y + float(j) + step(0.5, g.y - gi.y);
            const float4 r = four_f(cx, cy, seed);
            const float2 c = float2(cx + 0.2 + 0.6 * r.x, cy + 0.2 + 0.6 * r.y);
            const float2 d = (g - c) * cell;
            const float R = 15.0 + 12.0 * r.z;
            const float rr = length(d);
            const float a = atan2(d.y, d.x) - r.w * 6.3;
            const float lobe = abs(cos(a * 2.5));
            const float edge = R * (0.3 + 0.7 * pow(lobe, 1.1)) * (0.62 + 0.38 * cos(a));
            const float m = smoothstep(edge, edge - 1.5, rr) * step(fract(r.z * 9.1 + r.w * 3.3), 0.62);
            const float vein = pow(lobe, 20.0) * smoothstep(0.1, 0.5, rr / R);
            const float3 tone = mix(float3(0.36, 0.23, 0.13), float3(0.5, 0.36, 0.15), r.x);
            const float3 lc = tone * (0.85 + 0.3 * lattice(d / 5.0 + r.w * 40.0, 19.0)) + vein * 0.07;
            const float sh = smoothstep(edge + 4.0, edge - 1.0, length(d - float2(1.5, -2.0))) * 0.22;
            out_ = mix(out_ * (1.0 - sh * (1.0 - m)), lc, m * 0.9);
        }
    }
    return out_;
}

// The bottom, painted once: silt, three sizes of stone, sunken maple leaves. Alpha holds the depth. One texel to 1.4 points.
fragment float4 fs_koi_bed(SCENE_ARGS) {
    if (f.frame != 0u) return s0.read(uint2(in.pos.xy));
    const float u = unit_of(f);
    const float2 point = texel_point(f, s0, in.pos.xy);
    const float2 uv = point / f.size;
    const float2 q = point / u;
    const float n0 = layered(q / 260.0, 11.0);
    const float sh = shelf_of(uv, (n0 - 0.5) * 0.14);
    const float n1 = layered(q / 64.0, 23.0);
    const float n2 = lattice(q / 7.0, 31.0);
    float3 col = mix(float3(0.3, 0.29, 0.21), float3(0.41, 0.37, 0.26), n1);
    col = mix(col, float3(0.24, 0.29, 0.21), smoothstep(0.45, 0.8, n0) * 0.55);
    col = col * (0.9 + 0.2 * n2) * (0.84 + 0.32 * n0);
    // Grit: pale and dark specks too small to be stones.
    const float grit = one(floor(q.x / 2.6), floor(q.y / 2.6), 37.0);
    col = col * (1.0 + 0.2 * step(0.9, grit) - 0.2 * step(grit, 0.08));
    col = stone_layer(f, col, q, 22.0, 3.0, u, 1.25);
    col = stone_layer(f, col, q, 58.0, 5.0, u, 0.8);
    col = sunk_leaf(col, q, 7.0);
    col = stone_layer(f, col, q, 150.0, 9.0, u, 0.42);
    // A dusting of silt settles over everything and ties the stones to the bottom.
    col = mix(col, float3(0.36, 0.34, 0.25), 0.12 + 0.2 * smoothstep(0.4, 0.9, n1) * (1.0 - sh));
    return float4(col, clamp(0.76 - 0.56 * sh + 0.16 * (n0 - 0.5), 0.0, 1.0));
}

// ---- what lies on or over the surface -----------------------------------------------------------------------------------------------------------------------------
// Painted once, premultiplied. `acc` is the colour laid down so far (already weighed by its coverage in alpha).
inline float4 acc_over(float4 acc, float3 rgb, float a) { return float4(acc.rgb * (1.0 - a) + rgb * a, acc.a * (1.0 - a) + a); }
inline float4 acc_dim(float4 acc, float k) { return float4(acc.rgb * (1.0 - k), acc.a); }

inline float4 pad(float4 acc, float2 pt, float2 c, float r, float notch, float beads, float u) {
    // Each pad has a character of its own, 0 to 1, which sets its squeeze, its green, its age and its notch.
    const float k = one(r, floor(notch * 10.0 + 0.5), 7.0);
    // No pad is a circle: each is squeezed a little one way or the other.
    const float2 d0 = (pt - c) / u;
    const float2 d = float2(d0.x / (1.0 - 0.2 * k), d0.y / (0.8 + 0.2 * k));
    const float rr = length(d);
    float4 out_ = acc;
    if (rr < r + 9.0) {
        const float ang = atan2(d.y, d.x);
        const float da = abs(gmod(ang - notch + PI_, 2.0 * PI_) - PI_);
        const float rough = lattice(d / 9.0 + k * 23.0, 47.0);
        const float edge = r * (1.0 + 0.06 * sin(ang * 3.0 + k * 9.0) + 0.03 * sin(ang * 5.0 + k * 4.0) + 0.07 * (rough - 0.5));
        const float slit = 1.0 - (1.0 - smoothstep(0.04 + 0.1 * k, 0.1 + 0.2 * k, da - 0.6 / (rr + 4.0))) * smoothstep(0.05 * r, 0.12 * r, rr);
        // Something has had a bite out of the rim.
        const float off = abs(gmod(ang - notch - 2.3 - k * 4.0 + PI_, 2.0 * PI_) - PI_);
        const float nib = smoothstep(0.11 * r, 0.11 * r + 2.2, length(float2(rr - 1.03 * r, off * r)));
        const float m = smoothstep(edge, edge - 2.2, rr) * slit * nib;
        const float rel = rr / r;
        const float vv = abs(sin((ang - notch) * 8.0));
        const float vw = 7.0 / (rr + 6.0);
        const float vein = (1.0 - smoothstep(vw * 0.5, vw * 1.5, vv)) * smoothstep(1.0, 0.78, rel) * smoothstep(0.04, 0.2, rel);
        const float n = lattice(d / 22.0 + k * 31.0, 41.0);
        const float n2 = lattice(d / 5.0 + k * 17.0, 43.0);
        const float2 dn = normalize(d);
        float3 g = mix(float3(0.16, 0.31, 0.14), float3(0.31, 0.43, 0.17), k);
        g = g * (0.78 + 0.44 * n) * (1.08 - 0.2 * smoothstep(0.55, 1.0, rel));
        // An older leaf yellows and browns from the rim inward, and never evenly.
        const float old = smoothstep(0.55, 1.05, rel + 0.5 * (n - 0.5) + 0.35 * (k - 0.5));
        g = mix(g, float3(0.47, 0.45, 0.17), old * 0.55);
        g = mix(g, float3(0.43, 0.53, 0.25), vein * 0.26);
        g = mix(g, float3(0.36, 0.27, 0.13), smoothstep(0.72, 0.86, n2) * 0.6);
        g = mix(g, float3(0.33, 0.22, 0.12), smoothstep(edge - 3.4, edge - 1.0, rr) * 0.3 * (0.4 + 1.2 * n));
        // The waxy top takes a broad soft shine from the sky on its sunward side.
        const float shine = smoothstep(1.1, 0.1, length(d / r - SUN * 0.4)) * (0.5 + 0.5 * rough);
        g = g + float3(0.13, 0.16, 0.15) * shine;
        g = g + 0.1 * smoothstep(edge - 3.0, edge - 1.2, rr) * max(0.0, dot(dn, SUN));
        // Beads of water sit on some pads, one or two: a lens with a bright point and a dark foot.
        for (int si = 0; si < 2; si++) {
            const float s = si == 0 ? 1.0 : -1.0;
            if (beads >= 1.5 - 0.5 * s) {
                const float2 o = float2(cos(notch + 1.9 * s + k * 3.0) * 0.5 * r, sin(notch + 1.9 * s + k * 3.0) * 0.46 * r);
                const float dd = length(d - o);
                const float br = 2.6 + k * 1.6;
                g = mix(g, g * 1.18 + 0.05, smoothstep(br, br - 0.8, dd));
                g = g * (1.0 - 0.35 * smoothstep(br + 0.9, br - 0.2, length(d - o - float2(0.9, -1.2))) * smoothstep(br - 0.9, br, dd));
                g = g + 0.75 * smoothstep(1.1, 0.3, length(d - o - float2(-0.9, 1.0)));
            }
        }
        out_ = acc_over(acc_dim(out_, smoothstep(edge + 6.0, edge - 1.0, length(d - float2(2.0, -3.0))) * 0.3 * (1.0 - m)), g, m);
    }
    return out_;
}

inline float4 lily(float4 acc, float2 pt, float2 c, float R, float rot, float pink, float u) {
    const float2 d = (pt - c) / u;
    const float rr = length(d) / R;
    float4 out_ = acc;
    if (rr < 1.3) {
        const float ang = atan2(d.y, d.x);
        out_ = acc_dim(out_, 0.4 * smoothstep(1.25, 0.7, length(d - float2(3.0, -4.5)) / R));
        for (int k = 0; k < 4; k++) {
            const float Rk = 1.0 - 0.23 * float(k);
            const float pa = ang + rot + float(k) * 0.41;
            const float cs = abs(cos(pa * (4.0 - 0.5 * float(k))));
            const float edge = Rk * (0.56 + 0.44 * pow(cs, 0.34));
            const float m = smoothstep(edge, edge - 0.06, rr);
            const float t = rr / edge;
            const float3 blush = mix(float3(0.96, 0.62, 0.74), float3(0.99, 0.96, 0.93), smoothstep(0.15, 0.8 - 0.5 * pink, t));
            const float3 petal = blush * (0.8 + 0.2 * cs) * (0.84 + 0.16 * t) * (1.0 - 0.2 * smoothstep(0.84, 1.0, t));
            out_ = acc_over(acc_dim(out_, 0.25 * smoothstep(edge + 0.12, edge, rr) * (1.0 - m)), petal, m);
        }
        const float heart = smoothstep(0.26, 0.19, rr);
        const float dots = 0.8 + 0.2 * sin(ang * 14.0) * smoothstep(0.05, 0.15, rr);
        out_ = acc_over(out_, float3(0.97, 0.72, 0.15) * dots, heart);
    }
    return out_;
}

inline float4 blade(float4 acc, float2 pt, float2 b, float2 tip, float bend, float w, float k) {
    const float2 ax = tip - b;
    const float len = length(ax);
    const float2 dir = ax / len;
    const float2 r = pt - b;
    const float a = dot(r, dir) / len;
    const float cr = r.x * dir.y - r.y * dir.x;
    float4 out_ = acc;
    if (a > -0.02 && a < 1.02) {
        const float off = bend * len * a * a;
        const float hw = w * pow(max(1.0 - a, 0.0), 0.6) * min(1.0, 0.35 + a * 6.0);
        const float dd = abs(cr - off) - hw;
        const float m = smoothstep(1.6, -1.6, dd) * step(0.0, a) * step(a, 1.0);
        const float mid = smoothstep(hw * 0.3, 0.0, abs(cr - off));
        const float3 g0 = mix(float3(0.2, 0.34, 0.13), float3(0.45, 0.47, 0.18), a * a * (0.4 + 0.6 * k));
        const float3 g = g0 * (0.84 + 0.26 * mid) * (0.88 + 0.24 * k) * (0.7 + 0.4 * a);
        out_ = acc_over(acc_dim(out_, smoothstep(6.0, 0.0, abs(cr - off - 2.5) - hw) * 0.2 * (1.0 - m) * step(0.0, a) * step(a, 1.0)), g, m);
    }
    return out_;
}

inline float4 maple_leaf(float4 acc, float2 pt, float2 c, float R, float rot, float hue, float u) {
    const float2 d = (pt - c) / u;
    const float rr = length(d);
    float4 out_ = acc;
    if (rr < R * 1.25) {
        const float a = atan2(d.y, d.x) - rot;
        const float lobe = abs(cos(a * 2.5));
        const float edge = R * (0.3 + 0.7 * pow(lobe, 0.8 + hue)) * (0.62 + 0.38 * cos(a)) * (1.0 + 0.05 * sin(a * 24.0)) * (1.0 - 0.16 * hue * sin(a + hue * 9.0));
        const float m = smoothstep(edge, edge - 2.6, rr);
        const float vein = pow(lobe, 26.0) * smoothstep(0.08, 0.4, rr / R);
        const float3 warm = mix(mix(float3(0.74, 0.15, 0.1), float3(0.9, 0.4, 0.1), smoothstep(0.0, 0.5, hue)), float3(0.93, 0.68, 0.18), smoothstep(0.5, 1.0, hue));
        const float3 worn = mix(warm, float3(0.45, 0.33, 0.2), 0.45) * (0.84 + 0.26 * sin(a));
        const float3 g = worn * (0.8 + 0.34 * lattice(d / 6.0 + rot * 7.0, 51.0)) * (1.06 - 0.26 * rr / R) * (1.0 + 0.3 * vein);
        out_ = acc_over(acc_dim(out_, 0.28 * smoothstep(edge + 5.0, edge - 1.0, length(d - float2(2.0, -3.0))) * (1.0 - m)), g, m);
    }
    return out_;
}

inline float4 rock(float4 acc, float2 pt, float2 c, float rx, float ry, float rot, float k, float u) {
    const float2 d0 = (pt - c) / u;
    const float ca = cos(rot);
    const float sa = sin(rot);
    const float2 e = float2((ca * d0.x + sa * d0.y) / rx, (ca * d0.y - sa * d0.x) / ry);
    const float t0 = length(e);
    float4 out_ = acc;
    if (t0 < 1.3) {
        const float n = layered(d0 / 38.0 + k * 13.0, 61.0);
        const float t = t0 + (n - 0.5) * 0.24;
        const float m = smoothstep(1.0, 0.97, t);
        const float dome = sqrt(max(0.0, 1.0 - t * t));
        const float lam = dot(normalize(d0), SUN) * min(t, 1.0);
        const float sp = lattice(d0 / 3.5, 63.0);
        float3 g = mix(float3(0.34, 0.34, 0.33), float3(0.43, 0.41, 0.37), k) * (0.62 + 0.3 * dome + 0.3 * lam) * (0.88 + 0.24 * sp);
        const float moss = smoothstep(0.46, 0.7, layered(d0 / 26.0 + 5.0 + k * 7.0, 67.0)) * smoothstep(0.98, 0.5, t);
        g = mix(g, float3(0.25, 0.36, 0.14) * (0.75 + 0.5 * sp), moss * 0.85);
        g = mix(g, g * 0.5, smoothstep(0.84, 1.0, t));
        out_ = acc_over(out_, g, m);
    }
    return out_;
}

constant float4 MAPLES[9] = {
    float4(-86.0, -120.0, 38.0, 0.5), float4(-150.0, -150.0, 24.0, 3.6), float4(-196.0, -118.0, 32.0, 1.2), float4(-256.0, -146.0, 20.0, 2.9),
    float4(-276.0, -206.0, 36.0, 0.2), float4(-336.0, -236.0, 26.0, 3.9), float4(-104.0, -176.0, 18.0, 5.7), float4(-236.0, -228.0, 28.0, 2.5), float4(-388.0, -262.0, 22.0, 0.9)
};
constant float MAPLE_HUE[9] = { 0.2, 0.05, 0.8, 0.15, 0.65, 0.95, 0.45, 0.7, 0.6 };

// What lies on or over the surface, painted once, premultiplied. One texel to 1.25 points.
fragment float4 fs_koi_top(SCENE_ARGS) {
    if (f.frame != 0u) return s0.read(uint2(in.pos.xy));
    const float u = unit_of(f);
    const float2 pt = texel_point(f, s0, in.pos.xy);
    const float2 uv = pt / f.size;
    const float2 q = pt / u;
    // A place given as a share of the window and an offset in layout units.
    #define AT(ax, ay, dx, dy) float2((ax) * f.size.x + (dx) * u, (ay) * f.size.y + (dy) * u)
    float4 acc = float4(0.0);

    // Duckweed: tiny leaves packed into ragged mats along the banks and against the pad clusters; each frond is the nearest of a loose scatter and has a size and a green of its own, so no grid shows.
    const float ragged = layered(q / 70.0, 73.0);
    const float bank = smoothstep(0.09, 0.035, min(uv.x, 1.0 - uv.x) + 0.03 * sin(uv.y * 11.0));
    const float by_pads = max(smoothstep(215.0, 120.0, length(pt - AT(0.0, 1.0, 170.0, -225.0)) / u), smoothstep(215.0, 120.0, length(pt - AT(1.0, 0.0, -200.0, 235.0)) / u));
    const float raft = smoothstep(0.46, 0.6, ragged) * max(bank, by_pads * smoothstep(0.5, 0.62, ragged));
    const float2 wq = q / 5.0;
    const float2 wi = floor(wq);
    float nearest = 9.0;
    float4 frond = float4(0.0);
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            const float4 r = four_f(wi.x + float(i), wi.y + float(j), 71.0);
            const float away = length(wq - wi - float2(float(i), float(j)) - 0.1 - 0.8 * r.xy) / (0.24 + 0.34 * r.z);
            if (away < nearest) {
                nearest = away;
                frond = r;
            }
        }
    }
    const float speck = smoothstep(1.0, 0.72, nearest) * step(fract(frond.w * 7.7 + frond.z * 3.1), raft);
    acc = acc_over(acc, mix(float3(0.24, 0.35, 0.14), float3(0.4, 0.46, 0.2), frond.w) * (0.78 + 0.4 * frond.z), speck);

    // Pollen and dust lie on the water in a thin scatter, thicker toward the banks.
    const float2 fq = q / 15.0;
    const float2 fc = floor(fq);
    const float4 fr = four_f(fc.x, fc.y, 111.0);
    const float dust = smoothstep(0.1 + 0.06 * fr.z, 0.04, length(fq - fc - 0.2 - 0.6 * fr.xy)) * step(fr.w, 0.015 + 0.3 * smoothstep(0.3, 0.95, shelf_of(uv, 0.0)));
    acc = acc_over(acc, float3(0.8, 0.78, 0.6), dust * 0.3);

    // Lily pads, upper left and lower right, and two strays.
    acc = pad(acc, pt, AT(0.0, 1.0, 150.0, -175.0), 74.0, 0.6, 1.0, u);
    acc = pad(acc, pt, AT(0.0, 1.0, 92.0, -318.0), 58.0, 2.4, 0.0, u);
    acc = pad(acc, pt, AT(0.0, 1.0, 268.0, -118.0), 52.0, 4.1, 2.0, u);
    acc = pad(acc, pt, AT(0.0, 1.0, 222.0, -272.0), 40.0, 5.4, 0.0, u);
    acc = lily(acc, pt, AT(0.0, 1.0, 214.0, -196.0), 31.0, 0.3, 0.35, u);
    acc = pad(acc, pt, AT(1.0, 0.0, -145.0, 172.0), 80.0, 3.6, 1.0, u);
    acc = pad(acc, pt, AT(1.0, 0.0, -92.0, 330.0), 55.0, 5.9, 0.0, u);
    acc = pad(acc, pt, AT(1.0, 0.0, -278.0, 128.0), 49.0, 0.9, 1.0, u);
    acc = pad(acc, pt, AT(1.0, 0.0, -236.0, 262.0), 37.0, 2.2, 0.0, u);
    acc = lily(acc, pt, AT(1.0, 0.0, -212.0, 200.0), 25.0, 1.1, 0.9, u);
    acc = pad(acc, pt, AT(0.0, 0.0, 262.0, 196.0), 33.0, 1.9, 0.0, u);
    acc = pad(acc, pt, AT(1.0, 1.0, -300.0, -96.0), 41.0, 3.1, 1.0, u);

    // Bank stones in two corners.
    acc = rock(acc, pt, AT(0.0, 0.0, 196.0, -14.0), 92.0, 62.0, 0.3, 0.2, u);
    acc = rock(acc, pt, AT(0.0, 0.0, 22.0, 52.0), 118.0, 96.0, -0.4, 0.8, u);
    acc = rock(acc, pt, AT(1.0, 1.0, -212.0, 24.0), 84.0, 58.0, 0.2, 0.6, u);
    acc = rock(acc, pt, AT(1.0, 1.0, -28.0, -36.0), 112.0, 92.0, 0.5, 0.1, u);

    // Reeds lean out from the lower left bank.
    acc = blade(acc, pt, AT(0.0, 0.0, 62.0, 96.0), AT(0.0, 0.0, 238.0, 318.0), 0.16, 5.5 * u, 0.2);
    acc = blade(acc, pt, AT(0.0, 0.0, 38.0, 120.0), AT(0.0, 0.0, 118.0, 402.0), -0.12, 6.0 * u, 0.7);
    acc = blade(acc, pt, AT(0.0, 0.0, 96.0, 78.0), AT(0.0, 0.0, 322.0, 226.0), 0.2, 5.0 * u, 0.5);
    acc = blade(acc, pt, AT(0.0, 0.0, 20.0, 134.0), AT(0.0, 0.0, 44.0, 372.0), 0.1, 5.0 * u, 0.9);
    acc = blade(acc, pt, AT(0.0, 0.0, 118.0, 54.0), AT(0.0, 0.0, 356.0, 132.0), -0.14, 4.6 * u, 0.35);
    acc = blade(acc, pt, AT(0.0, 0.0, 74.0, 110.0), AT(0.0, 0.0, 176.0, 352.0), 0.05, 4.4 * u, 1.0);
    acc = blade(acc, pt, AT(0.0, 0.0, 140.0, 40.0), AT(0.0, 0.0, 300.0, 60.0), 0.25, 4.0 * u, 0.6);

    // A maple bough reaches in over the upper right corner.
    const float2 b0 = AT(1.0, 1.0, -40.0, -70.0);
    const float2 b1 = AT(1.0, 1.0, -330.0, -208.0);
    const float2 bx = b1 - b0;
    const float bl = length(bx);
    const float2 bdir = bx / bl;
    const float2 br = pt - b0;
    const float ba = clamp(dot(br, bdir) / bl, 0.0, 1.0);
    const float bcr = abs(br.x * bdir.y - br.y * bdir.x - sin(ba * 5.0) * 9.0 * u) - (7.0 - 4.5 * ba) * u;
    acc = acc_over(acc, float3(0.17, 0.13, 0.1), smoothstep(3.5 * u, -3.5 * u, bcr) * step(dot(br, bdir), bl) * 0.9);
    for (int l = 0; l < 9; l++) {
        acc = maple_leaf(acc, pt, AT(1.0, 1.0, MAPLES[l].x, MAPLES[l].y), MAPLES[l].z, MAPLES[l].w, MAPLE_HUE[l], u);
    }
    #undef AT
    return acc;
}

// ---- the small tables ---------------------------------------------------------------------------------------------------------------------------------------------------
// One sheet of 16 by 10 texels keeps everything that moves by itself. Rows 0 to 3: the koi (x is which), row 0 where it is, which way it faces and how fast it swims, row 1 its stroke's phase, its turn, its gulp and
// how near the surface it swims, row 2 where its mouth is and what its gulp pushes on the water, row 3 how far through a roll it is and whether it has come to its place at the box. Row 4: the fifteen slots of
// pellets and midges (x, y, age, state), the last texel a counter and the last tick of the midge clock it saw. Row 5: two water striders (x, y, kick) and five fireflies (x, y, glow). Row 6: the last four presses
// (x, y, time, strength) and a counter. Rows 7 and 8: four maple leaves afloat (place and speed; turn, spin, seconds since it landed, the last tick of the leaf clock it saw). Row 9: what the pond keeps of the
// session from frame to frame, two texels (`mood_texel`).
constant float K_LEN[7] = { 235.0, 205.0, 180.0, 165.0, 150.0, 135.0, 105.0 };
constant float K_CRUISE[7] = { 30.0, 34.0, 38.0, 40.0, 42.0, 44.0, 50.0 };
constant float2 K_HOME[7] = { float2(0.15, 0.42), float2(0.86, 0.6), float2(0.5, 0.5), float2(0.2, 0.64), float2(0.81, 0.36), float2(0.5, 0.44), float2(0.5, 0.56) };
constant float2 K_AMP[7] = { float2(0.09, 0.3), float2(0.08, 0.28), float2(0.42, 0.3), float2(0.13, 0.25), float2(0.12, 0.25), float2(0.4, 0.32), float2(0.44, 0.36) };
// Where each starts (as shares of the window) and which way it faces.
constant float3 K_INIT[7] = { float3(0.16, 0.42, 1.2), float3(0.86, 0.62, -1.9), float3(0.7, 0.27, 2.8), float3(0.25, 0.72, 0.3), float3(0.79, 0.36, 2.4), float3(0.33, 0.2, 0.5), float3(0.63, 0.8, 3.4) };
constant float K_REACH[7] = { 300.0, 300.0, 760.0, 380.0, 380.0, 760.0, 760.0 };
constant float K_CALM[7] = { 0.62, 0.3, 0.7, 0.78, 0.5, 0.2, 0.84 };
constant float3 FLY[5] = { float3(0.1, 0.42, 1.0), float3(0.2, 0.72, 2.3), float3(0.84, 0.24, 3.9), float3(0.9, 0.7, 5.1), float3(0.27, 0.2, 0.4) };
constant float3 LEAF_AT[4] = { float3(0.7, 0.65, 2.2), float3(0.92, 0.54, 4.9), float3(0.09, 0.44, 0.7), float3(0.27, 0.12, 3.3) };

// The water's height at a place of the window (`up`: shares across and up from the foot), read smoothly.
inline float wave_at(texture2d<float> wave, float2 up) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    return wave.sample(lin, float2(up.x, 1.0 - up.y)).r;
}
// How the water leans at a place, from a step of one and a half texels each way.
inline float2 wave_lean(texture2d<float> wave, float2 up) {
    const float2 e = 1.5 / float2(wave.get_width(), wave.get_height());
    return float2(wave_at(wave, up + float2(e.x, 0.0)) - wave_at(wave, up - float2(e.x, 0.0)), wave_at(wave, up + float2(0.0, e.y)) - wave_at(wave, up - float2(0.0, e.y)));
}

// What the host says of the Thread behind the pond (`params` rows 1 and 2): whether a turn runs, how lively the work is (0 to 4), whether the person is waited for, whether a file is being written, whether
// something failed and is not mended, and how many helpers are at work (0 to 4, eased by the host). The yes-or-no ones are read at one half, so a host that eases them gives the same answer a little later.
struct Work {
    float busy;
    float pace;
    float waiting;
    float making;
    float trouble;
    float helpers;
};
inline Work work_of(constant Frame& f) {
    return Work { step(0.5, f.params[1].x), f.params[1].y, step(0.5, f.params[1].z), step(0.5, f.params[1].w), step(0.5, f.params[2].x), f.params[2].y };
}

// What the pond keeps of the session from frame to frame, in two texels (row 9). First: x whether a turn ran a frame ago, y the seconds since a turn last ended, z a clock that ticks once for each midge that
// touches the water (quicker the livelier the work), w a clock that ticks once for each leaf that lets go of the bough while a file is written. Second: x whether there was trouble a frame ago, y the seconds
// since trouble last cleared.
inline float4 mood_texel(constant Frame& f, texture2d<float> tab, uint x) {
    const Work w = work_of(f);
    const float4 m = tab.read(uint2(0u, 9u));
    const float4 t = tab.read(uint2(1u, 9u));
    float since = (m.x > 0.5 && w.busy < 0.5) ? 0.0 : min(m.y + f.dt, 99.0);
    float mended = (t.x > 0.5 && w.trouble < 0.5) ? 0.0 : min(t.y + f.dt, 99.0);
    // Work goes on while a turn runs and while helpers are at work; the pace lingers after a turn ends, so it says how lively the work is and not whether there is any.
    const float working = max(w.busy, step(0.5, w.helpers));
    float midge = gmod(m.z + f.dt * working * (0.16 + 0.18 * min(w.pace, 3.0)), 4096.0);
    float leaf = gmod(m.w + f.dt * 0.2 * w.making, 4096.0);
    if (f.frame == 0u) {
        since = 99.0;
        mended = 99.0;
        midge = 0.0;
        leaf = 0.0;
    }
    return x == 0u ? float4(w.busy, since, midge, leaf) : float4(w.trouble, mended, 0.0, 0.0);
}

// The message box as the pond reads it: its left and right edge and its top (in points from the lower left of the picture) and the radius of the fan of koi above it. Where the host has measured no box (row 0 is all
// zeros) the box stands where a Thread's would, low and in the middle.
inline float4 box_of(constant Frame& f) {
    const float known = step(0.001, f.params[0].z - f.params[0].x);
    const float l = mix(0.257, f.params[0].x, known) * f.size.x;
    const float r = mix(0.743, f.params[0].z, known) * f.size.x;
    const float top = mix(0.13, f.params[0].w, known) * f.size.y;
    return float4(l, r, top, (r - l) * 0.3);
}

// Where koi `i` hovers while the person is waited for. The text lies over the middle of the pond like frosted glass, so the four koi that keep to the banks take places in the open water at the two sides of the
// box, and the three roamers a fan above the box itself. All of them face the box.
inline float2 slot_of(float4 box, uint i, float u) {
    const float2 mid = float2((box.x + box.y) * 0.5, box.z);
    switch (i) {
        case 0u: return float2(box.x - 34.0 * u, box.z + 165.0 * u);
        case 1u: return float2(box.y + 34.0 * u, box.z + 205.0 * u);
        case 2u: return mid + float2(0.0, box.w);
        case 3u: return float2(box.x - 22.0 * u, box.z + 330.0 * u);
        case 4u: return float2(box.y + 22.0 * u, box.z + 365.0 * u);
        case 5u: return mid + float2(0.5, 0.8) * box.w;
        default: return mid + float2(-0.5, 0.8) * box.w;
    }
}

// The koi steer themselves: its place, heading, speed and mood from frame to frame.
inline float4 fish_texel(constant Frame& f, texture2d<float> tab, uint i, uint row) {
    const float u = unit_of(f);
    const float time = f.time;
    const float dt = f.dt;
    const float fi = float(i);
    const float4 s0 = tab.read(uint2(i, 0u));
    const float4 s1 = tab.read(uint2(i, 1u));
    const float L = K_LEN[i] * u;
    const Work work = work_of(f);
    const float4 box = box_of(f);
    const float2 box_mid = float2((box.x + box.y) * 0.5, box.z);
    const float2 slot_at = slot_of(box, i, u);
    const float2 face_box = normalize(box_mid - slot_at);
    float2 pos = s0.xy;
    float th = s0.z;
    float v = s0.w;
    float ph = s1.x;
    float trn = s1.y;
    float gulp = s1.z;
    float rise = s1.w;
    if (f.frame == 0u) {
        // A start in the middle of a wait begins with the koi already at the box, so that nothing is seen to jump.
        const float3 init = K_INIT[i];
        pos = mix(init.xy * f.size, slot_at - face_box * L * 0.33, work.waiting);
        th = mix(init.z, atan2(face_box.y, face_box.x), work.waiting);
        v = 8.0 * u;
        ph = fi * 1.3;
        trn = 0.0;
        gulp = 0.0;
        rise = K_CALM[i];
    }
    const float2 dir = float2(cos(th), sin(th));
    const float2 mouth = pos + dir * L * 0.33;
    // A slow waypoint on a closed path of its own; the koi follows it, and idles when it has caught up.
    const float2 idle_wp = K_HOME[i] + K_AMP[i] * float2(sin(time * (0.043 + 0.009 * fi) + fi * 1.7), sin(time * (0.061 + 0.007 * fi) + fi * 2.9));
    // While work goes on the koi have somewhere to be: they string out nose to tail on one slow circuit of the pond.
    const float round_ = time * 0.11 - fi * 0.62;
    const float working = max(work.busy, step(0.5, work.helpers));
    const float2 wp = mix(idle_wp, float2(0.5 + 0.37 * cos(round_), 0.5 + 0.35 * sin(round_)), working) * f.size;
    float2 goal = wp;
    float want = K_CRUISE[i] * u * (1.0 + 0.15 * working) * smoothstep(30.0 * u, 230.0 * u, length(wp - pos)) + 6.0 * u;
    // Food: each koi fancies a pellet by how near it is, with a taste of its own so they do not all pick the same one. They take it in turns to go for food, four of the seven at a time, and while work goes on two or
    // three: seven at one spot is a scrum. While work goes on the koi of a bank do not leave the circuit to cross the pond for food, and the roamers still go anywhere for it.
    float best_d = 90000.0;
    float2 food_at = float2(0.0);
    float has_food = 0.0;
    float bite = 0.0;
    for (uint k = 0; k < 15u; k++) {
        const float4 fd = tab.read(uint2(k, 4u));
        const float alive = step(0.85, fd.w) * mix(step(gmod(fi + floor(time / 9.0), 7.0), 3.5), step(gmod(fi + floor(time / 7.0), 3.0), 0.5), working);
        const float dm = length(fd.xy - mouth);
        const float reach = K_REACH[i] * u;
        const float d = dm + one_i(int(i), int(k), 5) * 170.0 * u + (1.0 - alive) * 90000.0 + step(fd.w, 0.95) * step(420.0 * u, dm) * 90000.0 + step(reach, dm) * 90000.0 * working;
        bite = max(bite, step(0.25, fd.w) * step(dm, 15.0 * u));
        if (d < best_d) {
            best_d = d;
            food_at = fd.xy;
            has_food = alive;
        }
    }
    const float d_food = length(food_at - mouth);
    if (has_food > 0.5) {
        goal = food_at - dir * L * 0.3;
        want = mix(18.0, mix(60.0, 52.0, working), smoothstep(15.0 * u, 190.0 * u, d_food)) * u;
    }
    // The box is the bank where a person stands. When the person is waited for every koi comes and hovers in a fan round it, facing it, mouths up, as pond koi do for someone at the edge. Food still comes first.
    const float called = work.waiting * (1.0 - has_food);
    const float to_slot = length(slot_at - mouth);
    const float there = called * smoothstep(90.0 * u, 25.0 * u, to_slot);
    goal = mix(goal, slot_at - dir * L * 0.3, called);
    want = mix(want, 95.0 * u * smoothstep(12.0 * u, 260.0 * u, to_slot), called);
    // When a turn ends the gold one rolls at the surface, and then they all glide off from the box for a while.
    const float since = tab.read(uint2(0u, 9u)).y;
    const float gold = i == 2u ? 1.0 : 0.0;
    const float roll = gold * step(since, 1.3) * sin(PI_ * clamp(since / 1.3, 0.0, 1.0));
    const float leaving = smoothstep(0.9, 1.6, since) * smoothstep(7.0, 4.0, since) * (1.0 - has_food);
    const float2 from_box = pos - box_mid;
    goal += (from_box / max(length(from_box), 1.0)) * 300.0 * u * leaving;
    want += 26.0 * u * leaving;
    // A fast hovering pointer makes a near koi shy away.
    float2 flee = float2(0.0);
    for (uint p = 0; p < f.count; p++) {
        const Pointer fg = f.pointers[p];
        const float live = (1.0 - step(0.0001, fg.gone)) * (1.0 - fg.down);
        const float sp = length(fg.at - fg.was) / max(dt, 0.004);
        const float2 away = pos - fg.at;
        const float dd = length(away);
        const float k = live * smoothstep(150.0, 800.0, sp) * smoothstep(200.0 * u, 70.0 * u, dd);
        flee += (away / max(dd, 1.0)) * k;
    }
    const float fear = min(length(flee), 1.0);
    // Keep a little room from the others, less so at the food.
    float2 sep = float2(0.0);
    for (uint j = 0; j < 7u; j++) {
        const float4 o = tab.read(uint2(j, 0u));
        const float2 dv = pos - o.xy;
        const float dd = length(dv);
        const float reach = (L + K_LEN[j] * u) * 0.32;
        const float k = smoothstep(reach, reach * 0.3, dd) * step(0.5, abs(float(j) - fi));
        sep += (dv / max(dd, 1.0)) * k;
    }
    const float mrg = 30.0 * u;
    const float2 inward = float2(smoothstep(mrg, -mrg, pos.x) - smoothstep(f.size.x - mrg, f.size.x + mrg, pos.x), smoothstep(mrg, -mrg, pos.y) - smoothstep(f.size.y - mrg, f.size.y + mrg, pos.y));
    const float2 to = goal - pos;
    const float2 to_box = box_mid - pos;
    const float2 to_n = mix(to / max(length(to), 1.0), to_box / max(length(to_box), 1.0), there);
    // A lazy swerve so that no path is a straight line.
    const float wa = (0.6 * sin(time * 0.21 + fi * 2.3) + 0.35 * sin(time * 0.37 + fi * 4.1)) * (1.0 - has_food) * (1.0 - called);
    const float cw = cos(wa);
    const float sw = sin(wa);
    const float2 des = float2(to_n.x * cw - to_n.y * sw, to_n.x * sw + to_n.y * cw) + sep * (1.1 - mix(0.4, 0.1, working) * has_food) + flee * 2.5 + inward * 3.0;
    const float err = atan2(dir.x * des.y - dir.y * des.x, dot(dir, des));
    // A koi going for food turns no faster than one at ease: a big fish that swings half round on the spot sweeps its markings across the water faster than is kind to the eye.
    const float max_t = (0.8 + 1.4 * fear) * (0.6 + (70.0 * u) / L);
    const float tgt = clamp(err * 2.0, -max_t, max_t);
    trn = trn + (tgt - trn) * (1.0 - exp(-dt * 3.5));
    th = gmod(th + trn * dt + PI_, 2.0 * PI_) - PI_;
    const float down = work.trouble * (1.0 - has_food);
    want = (want + fear * 70.0 * u) * (1.0 - 0.6 * down);
    v = v + (want * (0.8 + 0.2 * sin(ph * 0.5)) - v) * (1.0 - exp(-dt * 1.3));
    pos = pos + dir * v * dt;
    // A slow beat: big koi are languid, and a tail that sweeps less often is also kinder to the eye.
    ph = gmod(ph + dt * (1.8 + (v / u) * 0.018), 4.0 * PI_);
    // A waiting koi opens its mouth at the box now and then.
    const float beg = there * step(0.992, sin(time * 0.7 + fi * 2.4));
    // Trouble sends every koi down, dim and slow. When it is mended they come up one after another, and each takes a gulp of air at the top: a line of rings across the pond.
    const float mended = tab.read(uint2(1u, 9u)).y;
    const float cheer = step(0.25 + 0.16 * fi, mended) * step(mended, 0.4 + 0.16 * fi);
    gulp = max(gulp - dt / 0.8, max(bite, max(beg, cheer)));
    const float calm = K_CALM[i] + 0.14 * sin(time * 0.13 + fi * 1.9);
    const float up = step(mended, 1.8);
    const float rise_to = mix(mix(mix(calm, 1.0, has_food * smoothstep(210.0 * u, 60.0 * u, d_food)), 1.0, max(max(there * 0.9, roll), up)), 0.04, down);
    // Going down for trouble and coming up from it are slow, so trouble that comes and goes quickly barely shows.
    rise = rise + (rise_to - rise) * (1.0 - exp(-dt * mix(1.4, 0.45, max(down, up))));
    if (row == 0u) return float4(pos, th, v);
    if (row == 1u) return float4(ph, trn, gulp, rise);
    // Row 2, for the water: where the mouth is now, the kick of a gulp, and the push of a back breaking the surface.
    if (row == 2u) {
        const float splash = 24.0 * step(0.5, roll + step(since, 0.45) * gold) * step(since, 0.45) * sin(since * 7.0);
        return float4(pos + float2(cos(th), sin(th)) * L * 0.34, 9.0 * step(0.8, gulp) + splash, (1.3 * smoothstep(0.6, 1.0, rise) * v) / (90.0 * u));
    }
    // Row 3: how far through its roll, and whether it has reached its place at the box.
    return float4(roll, there, 0.0, 0.0);
}

// The pellets: fifteen slots in a ring, a counter in the last texel.
inline float4 food_texel(constant Frame& f, texture2d<float> tab, texture2d<float> wave, uint k) {
    const float u = unit_of(f);
    const float dt = f.dt;
    const float4 fd = tab.read(uint2(k, 4u));
    const float cnt = tab.read(uint2(15u, 4u)).x;
    float2 pos = fd.xy;
    float age = fd.z + dt;
    float state = fd.w;
    float spawned = 0.0;
    for (uint p = 0; p < f.count; p++) {
        const Pointer fg = f.pointers[p];
        const float live = (1.0 - step(0.0001, fg.gone)) * fg.down * (1.0 - fg.over);
        const float n0 = floor(fg.age / 0.7);
        const float n1 = floor((fg.age - dt) / 0.7);
        const float many = live * step(0.5, n0 - n1) * (n0 < 0.5 ? 3.0 : 1.0);
        const float rel = gmod(float(k) - cnt - spawned, 15.0);
        if (rel < many - 0.5 && k < 15u) {
            const float2 jit = float2(one_i(int(f.frame), int(k), 3) - 0.5, one_i(int(f.frame), int(k), 4) - 0.5);
            pos = fg.at + jit * 46.0 * u * step(0.5, rel) + jit * 8.0 * u;
            age = 0.0;
            state = 1.0;
        }
        spawned += many;
    }
    // While work goes on, a midge now and then touches the water in the margins and takes a slot too: 0.9 is one a koi will rise to, 0.8 is one that flies off again.
    const float tick = floor(tab.read(uint2(0u, 9u)).z);
    const float new_midge = step(0.5, tick - tab.read(uint2(15u, 4u)).y);
    const float rel_m = gmod(float(k) - cnt - spawned, 15.0);
    if (rel_m < new_midge - 0.5 && k < 15u) {
        const float side = one(tick, 1.0, 61.0);
        pos = float2(side < 0.5 ? 0.04 + 0.4 * side : 1.16 - 0.4 * side, 0.14 + 0.72 * one(tick, 2.0, 61.0)) * f.size;
        age = 0.0;
        state = one(tick, 3.0, 61.0) < 0.55 ? 0.9 : 0.8;
    }
    spawned += new_midge;
    // A midge does not stay: it is taken within a few seconds or it is gone.
    if (state > 0.75 && state < 0.95 && age > 4.5) state = 0.0;
    // A pellet near a mouth is taken; it lingers half a second as it goes down.
    float taken = 0.0;
    for (uint j = 0; j < 7u; j++) {
        const float4 s = tab.read(uint2(j, 0u));
        const float2 mouth = s.xy + float2(cos(s.z), sin(s.z)) * K_LEN[j] * u * 0.33;
        taken = max(taken, step(length(mouth - pos), 12.0 * u));
    }
    if (state > 0.85 && (taken > 0.5 || age > 45.0)) {
        state = 0.5;
        age = 0.0;
    }
    if (state < 0.75 && state > 0.25 && age > 0.45) state = 0.0;
    // Pellets ride the ripples a little and drift with a slow eddy.
    const float2 lean = wave_lean(wave, pos / f.size);
    const float2 eddy = float2(sin(pos.y / (140.0 * u) + f.time * 0.11), cos(pos.x / (170.0 * u) - f.time * 0.09));
    pos = pos + (eddy * 2.2 * u - lean * 26.0 * u) * dt;
    return k > 14u ? float4(gmod(cnt + spawned, 15.0), tick, 0.0, 0.0) : float4(pos, age, state);
}

// Two water striders (x, y, kick) and five fireflies (x, y, glow): a strider skates from one spot to the next in short hops, a firefly drifts on a slow loop of its own and glows and fades.
inline float4 cast_texel(constant Frame& f, uint k) {
    const float u = unit_of(f);
    const float time = f.time;
    const float fk = float(k);
    const float every = 4.3 + 1.8 * fk;
    const float beat = time / every + 0.37 * fk;
    const float n = floor(beat);
    const float fr = (beat - n) * every;
    const float2 from = float2(one(n, 1.0, 43.0 + fk), one(n, 2.0, 43.0 + fk));
    const float2 to = float2(one(n + 1.0, 1.0, 43.0 + fk), one(n + 1.0, 2.0, 43.0 + fk));
    const float2 a = mix(from, to, smoothstep(0.0, 0.45, fr));
    // Keep striders to the margins: fold the width out to the two sides.
    const float x = a.x < 0.5 ? a.x * 0.44 + 0.02 : 1.0 - (1.0 - a.x) * 0.44 - 0.02;
    if (k < 2u) return float4(float2(x, 0.1 + 0.8 * a.y) * f.size, step(fr, 0.1) + step(0.45, fr) * step(fr, 0.55), 0.0);
    const float3 fy = FLY[min(k - 2u, 4u)];
    const float2 at = fy.xy * f.size + float2(sin(time * 0.23 + fy.z * 3.0), cos(time * 0.17 + fy.z * 5.0)) * 46.0 * u;
    return float4(at, smoothstep(-0.2, 0.9, sin(time * 0.9 + fy.z * 2.1)), 0.0);
}

// Where and when the last four presses began (x, y, time, strength), and a counter in the last texel. A press is a plop at the place it began, and its rings leave that place whether the pointer stays or lifts.
inline float4 plop_texel(constant Frame& f, texture2d<float> tab, uint k) {
    const float time = f.time;
    const float dt = f.dt;
    const bool first = f.frame == 0u;
    const float4 old = tab.read(uint2(k, 6u));
    const float cnt = tab.read(uint2(4u, 6u)).x;
    float made = 0.0;
    float4 out_ = first ? float4(0.0, 0.0, -99.0, 0.0) : old;
    for (uint p = 0; p < f.count; p++) {
        const Pointer fg = f.pointers[p];
        const float live = (1.0 - step(0.0001, fg.gone)) * fg.down;
        // A pointer is new from the moment it presses: its age is 0 on the frame of the press and on no later one.
        const float began = live * (1.0 - step(0.5 * dt, fg.age));
        // A pressed pointer that leaves the circle of 45 units round its own press is dragging, and that press sends nothing more.
        const float reach = 45.0 * unit_of(f);
        if (live > 0.5 && began < 0.5 && abs(time - fg.age - out_.z) < 0.08 && length(fg.was - out_.xy) <= reach && length(fg.at - out_.xy) > reach && time - out_.z < 2.2) {
            out_ = float4(out_.xy, out_.z, 0.0);
        }
        if (began > 0.5 && abs(gmod(cnt + made, 4.0) - float(k)) < 0.5) {
            out_ = float4(fg.at, time, 1.0 - 0.5 * fg.over);
        }
        made += began;
    }
    return k > 3u ? float4(first ? 0.0 : gmod(cnt + made, 4.0), 0.0, 0.0, 0.0) : out_;
}

// Fallen leaves afloat: four maple leaves that drift on a slow eddy, slide down the face of a ripple, and are carried off when a pointer stirs the water beside them.
inline float4 afloat_texel(constant Frame& f, texture2d<float> tab, texture2d<float> wave, uint k, uint row) {
    const float u = unit_of(f);
    const float dt = f.dt;
    const float4 s = tab.read(uint2(k, 7u));
    const float4 r = tab.read(uint2(k, 8u));
    float2 pos = s.xy;
    float2 vel = s.zw;
    float ang = r.x;
    float spin = r.y;
    float landed = r.z + dt;
    if (f.frame == 0u) {
        const float3 init = LEAF_AT[k];
        pos = init.xy * f.size;
        vel = float2(0.0);
        ang = init.z;
        spin = 0.0;
        landed = 99.0;
    }
    // While a file is being written a leaf lets go of the bough now and then: the four take it in turn to be that leaf, and land on the water under it.
    const float fall = floor(tab.read(uint2(0u, 9u)).w);
    if (fall > r.w + 0.5 && abs(gmod(fall, 4.0) - float(k)) < 0.5) {
        pos = float2(0.76 + 0.18 * one(fall, 1.0, 67.0), 0.66 + 0.2 * one(fall, 2.0, 67.0)) * f.size;
        vel = float2(0.0);
        landed = 0.0;
    }
    const float2 lean = wave_lean(wave, pos / f.size);
    const float2 eddy = float2(sin(pos.y / (150.0 * u) + f.time * 0.07 + float(k)), cos(pos.x / (180.0 * u) - f.time * 0.06 + float(k) * 2.0));
    vel = vel + (eddy * 3.0 * u - vel) * (1.0 - exp(-dt * 0.5)) - lean * 420.0 * u * dt;
    for (uint p = 0; p < f.count; p++) {
        const Pointer fg = f.pointers[p];
        const float live = 1.0 - step(0.0001, fg.gone);
        const float2 mv = (fg.at - fg.was) / max(dt, 0.004);
        const float sp = length(mv);
        const float near = live * smoothstep(80.0 * u, 25.0 * u, length(pos - fg.at));
        const float2 carry = (mv / max(sp, 1.0)) * min(sp, 260.0) * 0.4;
        vel = vel + (carry - vel) * near * (1.0 - exp(-dt * 9.0));
        spin = spin + near * min(sp, 400.0) * 0.004 * (k < 2u ? 1.0 : -1.0) * dt * 30.0;
    }
    // Stay on the water: a soft push back from the edges.
    const float mrg = 40.0 * u;
    vel = vel + float2(smoothstep(mrg, 0.0, pos.x) - smoothstep(f.size.x - mrg, f.size.x, pos.x), smoothstep(mrg, 0.0, pos.y) - smoothstep(f.size.y - mrg, f.size.y, pos.y)) * 30.0 * u * dt;
    pos = pos + vel * dt;
    spin = clamp(spin, -2.0, 2.0) * exp(-dt * 0.8);
    ang = gmod(ang + (spin + 0.03) * dt, 2.0 * PI_);
    return row == 7u ? float4(pos, vel) : float4(ang, spin, min(landed, 99.0), fall);
}

// All of it, a texel each: reads its own last frame and the water's.
fragment float4 fs_koi_table(SCENE_ARGS) {
    const uint x = uint(in.pos.x);
    const uint y = uint(in.pos.y);
    if (y < 4u) return x < 7u ? fish_texel(f, s0, x, y) : float4(0.0);
    if (y == 4u) return food_texel(f, s0, s1, x);
    if (y == 5u) return x < 7u ? cast_texel(f, x) : float4(0.0);
    if (y == 6u) return x < 5u ? plop_texel(f, s0, x) : float4(0.0);
    if (y < 9u) return x < 4u ? afloat_texel(f, s0, s1, x, y) : float4(0.0);
    return x < 2u ? mood_texel(f, s0, x) : float4(0.0);
}

// ---- the water ----------------------------------------------------------------------------------------------------------------------------------------------------------------
// What pushes on the water this frame, one texel to 5 points: a stroke of a pointer along the way it went since the last frame, the presses (a plop with two weak echoes), a koi's mouth and back, the striders' feet.
fragment float4 fs_koi_stir(SCENE_ARGS) {
    const float u = unit_of(f);
    const float2 pt = texel_point(f, s1, in.pos.xy);
    float push = 0.0;
    for (uint p = 0; p < f.count; p++) {
        const Pointer fg = f.pointers[p];
        const float live = 1.0 - step(0.0001, fg.gone);
        const float ds = stroke_away(pt, fg.was, fg.at) / (22.0 * u);
        const float sp = length(fg.at - fg.was) / max(f.dt, 0.004);
        const float soft = 1.0 - 0.5 * fg.over;
        push -= 6.5 * smoothstep(20.0, 500.0, sp) * live * soft * exp(-ds * ds);
    }
    for (uint k = 0; k < 4u; k++) {
        const float4 pl = s0.read(uint2(k, 6u));
        const float age = f.time - pl.z;
        const float beat = step(age, 0.32) * sin(age * 9.8) + 0.6 * step(0.9, age) * step(age, 1.22) * sin((age - 0.9) * 9.8) + 0.36 * step(1.8, age) * step(age, 2.12) * sin((age - 1.8) * 9.8);
        const float d0 = length(pt - pl.xy) / (21.0 * u);
        push -= 68.0 * pl.w * beat * (1.0 - d0 * d0) * exp(-d0 * d0);
    }
    for (uint j = 0; j < 7u; j++) {
        const float4 lips = s0.read(uint2(j, 2u));
        const float dm = length(pt - lips.xy) / (20.0 * u);
        push -= (lips.z * (1.0 - dm * dm) + lips.w) * exp(-dm * dm);
    }
    for (uint k = 0; k < 2u; k++) {
        const float4 s = s0.read(uint2(k, 5u));
        const float dd = length(pt - s.xy) / (17.0 * u);
        push -= 2.0 * s.z * exp(-dd * dd);
    }
    // A midge's touch: a small clean ring where the newest one has just landed.
    const float4 newest = s0.read(uint2(uint(gmod(s0.read(uint2(15u, 4u)).x + 14.0, 15.0)), 4u));
    const float dn = length(pt - newest.xy) / (16.0 * u);
    push -= 16.0 * step(newest.z, 0.1) * step(0.75, newest.w) * step(newest.w, 0.95) * (1.0 - dn * dn) * exp(-dn * dn);
    // A leaf that has just dropped from the bough.
    const uint lk = uint(gmod(floor(s0.read(uint2(0u, 9u)).w), 4.0));
    const float dl = length(pt - s0.read(uint2(lk, 7u)).xy) / (20.0 * u);
    push -= 18.0 * step(s0.read(uint2(lk, 8u)).z, 0.12) * (1.0 - dl * dl) * exp(-dl * dl);
    return float4(push, 0.0, 0.0, 1.0);
}

// One step of the water: height in red, speed in green, and in blue and alpha how steep the surface is across and up, for the picture. Nothing is held at the edge: a soaking margin takes the waves up. Rows count from
// the top, so `up` is the row before.
inline float4 wave_step(constant Frame& f, texture2d<float> self, texture2d<float> stir, float2 frag) {
    const int2 cell = int2(frag);
    const int2 dims = int2(self.get_width(), self.get_height());
    const float u = unit_of(f);
    const float px = f.size.x / float(dims.x);
    const float4 c = self.read(uint2(cell));
    const int2 hi = dims - 1;
    const float l = self.read(uint2(clamp(cell + int2(-1, 0), int2(0), hi))).r;
    const float r = self.read(uint2(clamp(cell + int2(1, 0), int2(0), hi))).r;
    const float d = self.read(uint2(clamp(cell + int2(0, 1), int2(0), hi))).r;
    const float t = self.read(uint2(clamp(cell + int2(0, -1), int2(0), hi))).r;
    const float tl = self.read(uint2(clamp(cell + int2(-1, -1), int2(0), hi))).r;
    const float tr = self.read(uint2(clamp(cell + int2(1, -1), int2(0), hi))).r;
    const float bl = self.read(uint2(clamp(cell + int2(-1, 1), int2(0), hi))).r;
    const float br = self.read(uint2(clamp(cell + int2(1, 1), int2(0), hi))).r;
    // All eight neighbours, the four nearest weighing four times the corners: rings come out round, not square.
    const float lap = (4.0 * (l + r + d + t) + tl + tr + bl + br - 20.0 * c.r) / 6.0;
    const float cs = 84.0 * u;
    // Half a frame a turn, never more than the grid can carry, so a slow frame slows the water and cannot break it.
    const float tau = min(f.dt / 2.0, (0.62 * px) / cs);
    const float k2 = (cs * cs) / (px * px);
    const int ed = min(min(cell.x, dims.x - 1 - cell.x), min(cell.y, dims.y - 1 - cell.y));
    const float soak = 1.0 - smoothstep(0.0, 9.0, float(ed));
    const float vel = (c.g + k2 * lap * tau) * exp(-tau * (0.4 + 7.0 * soak));
    const float push = stir.read(uint2(cell)).r;
    const float h = clamp(c.r + (vel + push) * tau + 1.5 * tau * lap, -1.5, 1.5);
    return float4(h, vel, (2.0 * (r - l) + tr - tl + br - bl) / 4.0, (2.0 * (t - d) + tl - bl + tr - br) / 4.0);
}

fragment float4 fs_koi_wave_a(SCENE_ARGS) { return wave_step(f, s0, s1, in.pos.xy); }
fragment float4 fs_koi_wave_b(SCENE_ARGS) { return wave_step(f, s0, s1, in.pos.xy); }

// ---- the koi ------------------------------------------------------------------------------------------------------------------------------------------------------------------
// The seven koi by variety, in order: kohaku, showa, ogon, sanke, tancho, asagi, hi.
constant float3 WHITE = float3(0.89, 0.88, 0.81);
constant float3 RED = float3(0.9, 0.3, 0.11);
constant float3 INK = float3(0.1, 0.1, 0.12);
constant float3 GOLD = float3(0.96, 0.74, 0.22);
constant float3 SLATE = float3(0.42, 0.53, 0.64);
constant float3 ORANGE = float3(0.95, 0.47, 0.12);
constant float3 K_BASE[7] = { WHITE, INK, GOLD, WHITE, WHITE, SLATE, ORANGE };
constant float3 K_PATCH[7] = { RED, RED, float3(1.0, 0.86, 0.42), RED, WHITE, SLATE, float3(0.98, 0.62, 0.2) };
constant float K_THR[7] = { 0.47, 0.5, 0.45, 0.56, 2.0, 2.0, 0.5 };
constant float K_INKT[7] = { 2.0, 2.0, 2.0, 0.66, 2.0, 2.0, 2.0 };
constant float3 K_FIN[7] = { WHITE, float3(0.8), float3(1.0, 0.86, 0.45), WHITE, WHITE, float3(0.95, 0.55, 0.2), float3(1.0, 0.66, 0.3) };
constant float K_FINLEN[7] = { 1.0, 1.0, 1.5, 1.0, 1.1, 1.0, 1.15 };

// One paired fin: a rayed teardrop hinged at (s0, y0), swept back by the angle beta.
inline float fin(float sN, float ay, float s0, float y0, float beta, float len, float wid, float aa) {
    const float rx = sN - s0;
    const float ry = ay - y0;
    const float cb = cos(beta);
    const float sb = sin(beta);
    const float al = rx * cb + ry * sb;
    const float ac = ry * cb - rx * sb;
    const float t = clamp(al / len, 0.0, 1.0);
    const float hw = wid * sqrt(t) * sqrt(1.12 - t);
    const float m = smoothstep(aa, -aa, abs(ac) - hw) * step(0.0, al) * smoothstep(1.0, 0.9, al / len);
    const float rays = 0.5 + 0.5 * cos((ac / (al + 0.03)) * 26.0);
    return m * (0.36 + 0.16 * rays) * (1.0 - 0.6 * t);
}

// One koi at a point of its layer: premultiplied colour and cover. `lx` runs along the body in body lengths (the nose at 0.35), `ly` across. `px` is how many points a texel of the layer spans.
inline float4 koi_at(constant Frame& f, texture2d<float> tab, float2 pt, float px, uint id) {
    const float u = unit_of(f);
    const float4 s0 = tab.read(uint2(id, 0u));
    const float4 s1 = tab.read(uint2(id, 1u));
    const float roll = tab.read(uint2(id, 3u)).x;
    const float L = K_LEN[id] * u;
    const float fl = K_FINLEN[id];
    const float2 dir = float2(cos(s0.z), sin(s0.z));
    const float2 rel = pt - s0.xy;
    const float lx = dot(rel, dir) / L;
    const float ly0 = (rel.y * dir.x - rel.x * dir.y) / L;
    // The quad leans with the turn: its tail end is shifted sideways by the bend there.
    const float lx0 = -0.65 - 0.36 * fl;
    const float sx = (lx - lx0) / (0.38 - lx0);
    if (sx < 0.0 || sx > 1.0) return float4(0.0);
    const float lean_q = clamp(s1.y, -1.5, 1.5) * 0.11 * pow(0.78 + 0.36 * fl, 2.0) * (1.0 - sx);
    const float half_w = (0.37 + 0.16 * (fl - 1.0)) * (1.0 - 0.62 * roll);
    if (abs(ly0 - lean_q) > half_w) return float4(0.0);
    const float ly = ly0;
    const float sunSide = dir.x * SUN.y - dir.y * SUN.x;
    const float ph = s1.x;
    const float trn = s1.y;
    const float gulp = s1.z;
    const float rise = s1.w;
    // A fish lower in the water is seen less sharply.
    const float aa = ((0.8 * px) / L) * (1.0 + 1.6 * (1.0 - rise)) + 0.005 + 0.014 * (1.0 - rise);
    const float sN = 0.35 - lx;
    // The spine: a travelling wave that grows toward the tail, and a bend into the turn.
    const float env = 0.05 + 0.95 * min(sN * sN, 1.6);
    const float bendAt = max(sN - 0.22, 0.0);
    const float yc = 0.05 * env * sin(ph - 5.2 * sN) + clamp(trn, -1.5, 1.5) * 0.13 * bendAt * bendAt;
    const float y = ly - yc;
    const float ay = abs(y);
    const float nose = max(0.3 - sN, 0.0) / 0.3;
    const float hw = 0.148 * pow(clamp(1.0 - nose * nose, 0.0, 1.0), 0.62) * mix(1.0, 0.2, smoothstep(0.3, 1.0, sN));
    const float body0 = smoothstep(aa, -aa, ay - hw) * step(0.0, sN) * smoothstep(1.02, 0.97, sN);
    const float vN = clamp(y / max(hw, 0.004), -1.0, 1.0);
    const float eyeAt = length(float2(sN - 0.1, ay - 0.088));
    const float body = max(body0, smoothstep(0.012 + aa, 0.012 - aa * 0.5, eyeAt) * 0.85);

    // Patches that belong to this one fish: a few slow waves laid over each other, bent a little so that no border runs straight.
    const float own = float(id) * 2.4 + 1.0;
    const float sW = sN + 0.025 * sin(vN * 6.0 + own * 5.0);
    const float vW = vN + 0.16 * sin(sN * 21.0 + own * 3.0);
    const float pn = 0.5 + 0.27 * (sin(sW * 7.5 + own * 1.7) * cos(vW * 1.9 + own) + 0.7 * sin(sW * 12.3 - vW * 2.6 + own * 2.9));
    const float pn2 = 0.5 + 0.3 * (sin(sW * 19.0 + own * 3.1) * sin(vW * 4.3 + own * 1.3) + 0.6 * cos(sW * 31.0 - vW * 3.0 + own));
    const float3 base = K_BASE[id];
    const float thr = K_THR[id];
    const float su = sN / 0.03;
    const float row = floor(su);
    const float sv = y / 0.026 + 0.5 * gmod(row, 2.0);
    float3 c = mix(base, K_PATCH[id], smoothstep(thr - 0.1, thr + 0.1, pn));
    // Showa: white breaks through the ink. Sanke: small ink marks. Tancho: one red cap. Asagi: orange flanks.
    c = mix(c, WHITE, (id == 1u ? 1.0 : 0.0) * smoothstep(0.54, 0.72, pn2));
    const float inkAt = K_INKT[id];
    c = mix(c, INK, smoothstep(inkAt - 0.03, inkAt + 0.1, pn2));
    c = mix(c, RED, (id == 4u ? 1.0 : 0.0) * smoothstep(0.075, 0.045, length(float2(sN - 0.16, y)) + 0.05 * (pn - 0.5)));
    const float asagi = id == 5u ? 1.0 : 0.0;
    c = mix(c, ORANGE, asagi * max(smoothstep(0.5, 0.86, abs(vN)), smoothstep(0.2, 0.1, sN) * 0.7));
    // Scales: offset rows of arcs, faint except on the asagi; mostly they show in the wet shine.
    const float arc = length(float2(su - row - 0.2, sv - floor(sv) - 0.5));
    const float net = smoothstep(0.34, 0.52, arc) * smoothstep(0.2, 0.28, sN) * (1.0 - 0.5 * vN * vN);
    c = c * (1.0 - net * (0.085 + 0.07 * asagi)) * (1.0 - 0.09 * exp(-pow((sN - 0.225 - 0.05 * vN * vN) / 0.016, 2.0)));
    // A rounded back lit from the sun's side, with a wet streak.
    const float z = sqrt(max(1.0 - vN * vN, 0.0));
    const float back = exp(-pow((vN - 0.3 * sunSide) / 0.38, 2.0)) * z;
    const float wetLine = pow(back, 12.0) * (1.0 - 0.5 * net);
    c = c * (0.44 + 0.56 * z + 0.26 * sunSide * vN) * (0.93 + 0.14 * pn2) * (1.0 + 0.1 * back) + 0.14 * wetLine * smoothstep(0.35, 0.8, rise);
    // Head: eyes, and a mouth that opens for food.
    c = mix(c, float3(0.06, 0.06, 0.07), smoothstep(0.028 + aa, 0.008, eyeAt) * 0.9);
    const float open = smoothstep(0.1, 0.6, gulp);
    const float lips = length(float2((sN - 0.012) * 1.3, y));
    c = mix(c, float3(0.98, 0.88, 0.84), open * smoothstep(0.034 + aa, 0.034, lips));
    c = mix(c, float3(0.3, 0.1, 0.1), open * smoothstep(0.02 + aa, 0.02, lips));

    // Fins under the body: pectoral and pelvic pairs that scull, and a forked tail that fans with the stroke.
    const float scull = 0.25 * sin(ph * 0.5 + float(id));
    const float fp = fin(sN, ay, 0.26, 0.09, 1.02 + scull, 0.26 * fl, 0.095 * fl, aa);
    const float fv = fin(sN, ay, 0.56, 0.07, 1.1 + 0.5 * scull, 0.1 * fl, 0.036 * fl, aa);
    const float tN = (sN - 0.96) / (0.36 * fl);
    const float spread = (0.8 + 0.2 * abs(cos(ph - 5.2))) * fl;
    const float tw = 0.026 + 0.15 * spread * pow(clamp(tN, 0.0, 1.0), 0.8);
    const float fork = 1.0 - 0.3 * pow(clamp(1.0 - ay / max(tw, 0.004), 0.0, 1.0), 1.5);
    const float tail = smoothstep(aa, -aa, ay - tw) * step(0.0, tN) * smoothstep(fork, fork - 0.1, tN);
    const float trays = 0.5 + 0.5 * cos((y / max(tw, 0.004)) * 17.0);
    const float ft = tail * (0.36 + 0.14 * trays) * (1.0 - 0.6 * clamp(tN, 0.0, 1.0));
    const float fa = max(max(fp, fv), ft);
    const float3 finC = K_FIN[id];
    // The dorsal fin: a narrow ridge along the back.
    const float dt2 = clamp((sN - 0.36) / 0.36, 0.0, 1.0);
    const float dors = smoothstep(aa, -aa, abs(y) - 0.05 * dt2 * (1.0 - dt2)) * step(0.36, sN) * step(sN, 0.72);
    c = c * (1.0 - 0.14 * dors);
    // Barbels: two pale whiskers at the mouth, drawn only where the fish is seen sharply enough to show them.
    const float barb = smoothstep(0.0045 + aa, 0.0045, stroke_away(float2(sN, ay), float2(0.012, 0.028), float2(0.052, 0.078))) * smoothstep(0.014, 0.007, aa);

    // The water takes a fish's colour by how deep it lies, red first, and gives back its own green; the tail hangs a little lower than the head, and the flanks turn away into the water.
    const float down = (1.0 - rise) * (0.75 + 0.5 * smoothstep(0.3, 1.2, sN));
    const float3 water = float3(0.26, 0.42, 0.38);
    const float3 kept = float3(exp(-0.62 * down), exp(-0.3 * down), exp(-0.27 * down));
    const float veil = 1.0 - exp(-0.55 * down);
    // A koi rolling at the surface shows its pale belly; the roll rides with the koi's number, as a fraction under a half.
    const float rolled = clamp((0.45 * roll - 0.01) / 0.44, 0.0, 1.0);
    const float3 bodyC = mix(mix(mix(c, float3(0.93, 0.9, 0.8), 0.7 * rolled), water, 0.26 * abs(vN * vN * vN)) * kept, water, veil);
    const float finA = fa * (0.7 + 0.3 * rise) * (1.0 - body);
    const float3 finRGB = mix(finC * kept, water, min(veil + 0.12, 1.0));
    const float barbA = barb * (1.0 - body) * (1.0 - finA) * 0.8;
    // A thin soft shadow hugs the body, so a fish reads as lying over its own fins and over a fish beneath it.
    const float hug = smoothstep(0.04, 0.0, ay - hw) * (1.0 - body) * 0.3 * step(0.0, sN) * smoothstep(1.02, 0.97, sN);
    const float3 under = finRGB * finA + float3(0.95, 0.82, 0.74) * barbA;
    // A tail flung wide in a hard turn fades out at the quad's edge instead of being cut.
    const float lean_f = clamp(trn, -1.5, 1.5) * 0.11 * pow(0.78 + 0.36 * fl, 2.0) * (0.38 - lx) / (1.03 + 0.36 * fl);
    const float keep = smoothstep(1.0, 0.86, abs(ly - lean_f) / (0.37 + 0.16 * (fl - 1.0)));
    return float4(bodyC * body + under * (1.0 - hug), body + (finA + barbA) * (1.0 - hug) + hug) * keep;
}

// The koi, each into a layer of its own (one texel to a point), cleared every frame. Later ones lie over earlier ones.
fragment float4 fs_koi_layer(SCENE_ARGS) {
    const float2 pt = texel_point(f, s1, in.pos.xy);
    const float px = f.size.x / float(s1.get_width());
    float4 acc = float4(0.0);
    for (uint id = 0; id < 7u; id++) {
        const float4 k = koi_at(f, s0, pt, px, id);
        acc = k + acc * (1.0 - k.a);
    }
    // Helpers: each helper at work brings a school of three fry, which keeps to a loop of its own in open water. They are drawn into this layer, so the water bends, lights and shades them as it does the koi.
    const float u = unit_of(f);
    const float helpers = work_of(f).helpers;
    for (uint i = 0; i < 12u; i++) {
        const float school = floor(float(i) / 3.0);
        const float shown = clamp(helpers - school, 0.0, 1.0);
        if (shown < 0.02) continue;
        const float own = float(i) * 2.1;
        const float2 mid = school < 0.5 ? float2(0.3, 0.3) : school < 1.5 ? float2(0.72, 0.7) : school < 2.5 ? float2(0.3, 0.64) : float2(0.7, 0.34);
        const float t = f.time * 0.5 + school * 1.7;
        const float2 at = mid * f.size + (float2(cos(t), sin(t * 1.3)) * 60.0 + float2(cos(t * 2.3 + own), sin(t * 1.9 + own)) * 16.0) * u;
        const float2 going = normalize(float2(-sin(t) * 30.0 - sin(t * 2.3 + own) * 18.4, cos(t * 1.3) * 39.0 + cos(t * 1.9 + own) * 15.2));
        // The fry's own square, 26 units a side, and the body in it: a short teardrop, wider at the head.
        const float2 local = (pt - at) / u;
        if (abs(local.x) > 13.0 || abs(local.y) > 13.0) continue;
        const float along = local.x * going.x + local.y * going.y;
        const float across = local.y * going.x - local.x * going.y;
        const float body = smoothstep(1.0, 0.6, length(float2(along / 10.0, across / (1.1 + 1.7 * smoothstep(-10.0, 3.0, along)))));
        const float4 fry = float4(float3(0.5, 0.54, 0.46) * body * shown * 0.9, body * shown * 0.9);
        acc = fry + acc * (1.0 - fry.a);
    }
    return acc;
}

// ---- the light ----------------------------------------------------------------------------------------------------------------------------------------------------------------
// The resting swell: two sets of slow sine trains from all round the compass, one long and one short (the short set is the long one turned a quarter turn and drawn finer). Each gives the surface a curvature, which
// focuses the light on the bottom: threads of light lie where the sheet of light folds, which is where the determinant below passes through zero. The net is the finer of the two sets' folds, the short set a little
// fainter, so a bold net carries a faint one inside its cells. The long set also gives the slope that bends what is seen.
struct Swell { float kx; float ky; float om; float tilt; float fold; };
inline Swell swell(float lambda, float deg, float speed, float focus) {
    const float k = (2.0 * PI_) / lambda;
    const float a = (deg * PI_) / 180.0;
    return Swell { k * cos(a), k * sin(a), k * speed, (focus * lambda * lambda) / (6400.0 * PI_), focus / (k * k) };
}
// The slope in red and green, the broad net in blue and the thin threads in alpha, at a place in layout units.
inline float4 glim_at(float2 q, float time) {
    const Swell LONG[6] = { swell(205.0, 17.0, 13.0, 0.78), swell(164.0, 71.0, 11.0, 0.72), swell(232.0, 133.0, 12.0, 0.78), swell(150.0, 186.0, 9.0, 0.7), swell(190.0, 247.0, 10.0, 0.74), swell(138.0, 309.0, 8.0, 0.66) };
    float gx = 0.0, gy = 0.0, hxx = 0.0, hxy = 0.0, hyy = 0.0, sxx = 0.0, sxy = 0.0, syy = 0.0;
    for (int i = 0; i < 6; i++) {
        const Swell w = LONG[i];
        const float th = q.x * w.kx + q.y * w.ky - time * w.om;
        const float sn = sin(th) * w.fold;
        const float cs = cos(th) * w.tilt;
        gx += w.kx * cs;
        gy += w.ky * cs;
        hxx -= w.kx * w.kx * sn;
        hxy -= w.kx * w.ky * sn;
        hyy -= w.ky * w.ky * sn;
        // The short set: the same trains turned a quarter turn, 1.62 times as fine and a little slower.
        const float s2 = sin((q.y * w.kx - q.x * w.ky) * 1.62 - time * w.om * 0.8) * w.fold * 0.92;
        sxx -= w.ky * w.ky * s2;
        sxy += w.kx * w.ky * s2;
        syy -= w.kx * w.kx * s2;
    }
    const float det = min(abs((1.0 + hxx) * (1.0 + hyy) - hxy * hxy), abs((1.0 + sxx) * (1.0 + syy) - sxy * sxy) + 0.12);
    return float4(gx * 2.0 + 0.5, gy * 2.0 + 0.5, clamp(0.3 / (det + 0.3), 0.0, 1.0), clamp(0.125 / (det + 0.07), 0.0, 1.0));
}

// What hangs over the pond. r: what the surface mirrors, which is open sky (1) over the middle of the pond and the dark of boughs (0) over its banks, with a ragged leafy border between. g: the shade the boughs throw,
// which the sun carries off to one side of them in broad soft patches. b: cloud, which makes the sky's brightness uneven. a: roughly how deep the water is there.
inline float4 overhead_at(float2 uv, constant Frame& f) {
    const float2 q = uv * f.size / unit_of(f);
    const float ragged = layered(q / 230.0, 101.0) - 0.5;
    const float leafy = lattice(q / 26.0, 103.0) - 0.5;
    const float mid = 1.0 - abs(uv.x - 0.5) * 2.0;
    const float sky = smoothstep(0.2, 0.62, mid + ragged * 0.8 + leafy * 0.22);
    const float shade = layered(q / 340.0 + 9.0, 107.0) - 0.3 * (uv.x + uv.y - 1.0);
    const float deep = clamp(0.76 - 0.56 * shelf_of(uv, (layered(q / 260.0, 11.0) - 0.5) * 0.14), 0.0, 1.0);
    return float4(sky, smoothstep(0.48, 0.74, shade), layered(q / 420.0 + 5.0, 113.0), deep);
}

// A shadow's soft edge: the alpha of a sheet read as a mip level would, as the mean of a ring of reads about a point. `lod` is how many halvings of the sheet; the reach is that many texels.
inline float soft_alpha(texture2d<float> sheet, float2 up, float lod) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    const float2 texel = 1.0 / float2(sheet.get_width(), sheet.get_height());
    const float reach = 0.5 * exp2(lod);
    float sum = sheet.sample(lin, float2(up.x, 1.0 - up.y)).a;
    float wsum = 1.0;
    for (int i = 0; i < 8; i++) {
        const float a = 2.39996 * float(i + 1);
        const float r = reach * sqrt((float(i) + 0.5) / 8.0);
        const float w = 1.0 - 0.5 * (r / max(reach, 0.001));
        sum += w * sheet.sample(lin, float2(up.x + cos(a) * r * texel.x, 1.0 - (up.y + sin(a) * r * texel.y))).a;
        wsum += w;
    }
    return sum / wsum;
}
// The same for the bottom's colour, over a reach that never passes a texel.
inline float4 soft_colour(texture2d<float> sheet, float2 up, float lod) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    const float2 texel = 1.0 / float2(sheet.get_width(), sheet.get_height());
    const float4 here = sheet.sample(lin, float2(up.x, 1.0 - up.y));
    const float r = 0.5 * (exp2(clamp(lod, 0.0, 2.0)) - 1.0) + 0.0001;
    float4 sum = here;
    sum += sheet.sample(lin, float2(up.x + r * texel.x, 1.0 - (up.y + r * texel.y)));
    sum += sheet.sample(lin, float2(up.x - r * texel.x, 1.0 - (up.y + r * texel.y)));
    sum += sheet.sample(lin, float2(up.x + r * texel.x, 1.0 - (up.y - r * texel.y)));
    sum += sheet.sample(lin, float2(up.x - r * texel.x, 1.0 - (up.y - r * texel.y)));
    return sum * 0.2;
}

// The picture: bottom, light, koi and surface put together through the moving water. Reads the bottom, the surface sheet, the koi's layer and the water.
fragment float4 fs_koi_look(SCENE_ARGS) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    const float u = unit_of(f);
    const float m = 1.0 - f.dark;
    const float2 uv = float2(in.uv.x, 1.0 - in.uv.y);
    const float2 point = uv * f.size;
    // This pass reads, in order: the bottom, the sheet over the surface, the koi, the water.
    const float4 rest = glim_at(point / u, f.time);
    const float gx = (rest.r - 0.5) * 0.5;
    const float gy = (rest.g - 0.5) * 0.5;
    // The net of light: wide dim cells, thin bright threads, and knots where threads cross.
    const float net = 0.8 + 0.3 * clamp(rest.b * 2.0 - 0.4, 0.0, 1.5) + 0.5 * clamp(rest.a * 2.4 - 0.65, 0.0, 1.6);
    // The live ripples from the water: two reads half a cell apart, averaged, so the slope turns smoothly across the grid's cells.
    const float2 half_cell = float2(0.5 / float(s3.get_width()), 0.5 / float(s3.get_height()));
    const float4 ripple = (s3.sample(lin, float2(uv.x + half_cell.x, 1.0 - (uv.y + half_cell.y))) + s3.sample(lin, float2(uv.x - half_cell.x, 1.0 - (uv.y - half_cell.y)))) * 0.5;
    const float2 live = float2(clamp(ripple.b, -3.0, 3.0) * 0.8, clamp(ripple.a, -3.0, 3.0) * 0.8);
    const float2 g0 = float2(gx, gy) + live * 5.0;
    const float2 g = clamp(g0 / (1.0 + 4.5 * length(g0)), -0.22, 0.22);
    // Refraction: everything under the surface is seen shifted by the slope above it, deeper things more.
    const float2 bend = (g * u) / f.size;
    const float2 up = uv + g * 0.12;
    const float4 over2 = overhead_at(up, f);
    const float4 b = soft_colour(s0, uv + bend * 58.0, over2.a * 1.1);
    const float depth = b.a;
    // The koi lie nearer the surface than the bottom does, so even the steepest ripple moves the sight of them only about five units.
    const float4 ko = s2.sample(lin, float2(uv.x + (bend * 48.0 * min(1.0, 0.1 / max(length(g), 0.001))).x, 1.0 - (uv.y + (bend * 48.0 * min(1.0, 0.1 / max(length(g), 0.001))).y)));
    // One sun. Shadows fall away from it onto the bottom, farther and softer the deeper the bottom lies: down and right by day, down and left under the moon.
    const float2 fall = (mix(float2(-30.0, -40.0), float2(38.0, -52.0), m) * u) / f.size;
    const float kSh = soft_alpha(s2, uv + bend * 58.0 - fall * (0.7 + depth), 1.5 + 2.4 * depth);
    // What floats is not nailed down: a passing slope carries pads and leaves a few points with it.
    const float2 tpu = uv + bend * 16.0;
    const float4 tp = s1.sample(lin, float2(tpu.x, 1.0 - tpu.y));
    const float tSh = soft_alpha(s1, uv + bend * 42.0 - fall * (0.3 + 1.1 * depth), 1.4 + 2.0 * depth);
    const float shadow = 1.0 - (1.0 - 0.72 * (1.0 - 0.45 * depth) * kSh) * (1.0 - 0.8 * tSh);
    // The boughs overhead shade the water in broad soft patches; the sun and its net of light fail there.
    const float shade = over2.g;
    const float sunlit = (1.0 - shadow) * (1.0 - 0.86 * shade);
    // By night a lantern on the left bank throws a warm pool across the water; beyond it there is only the moon.
    const float2 toLamp = (point - float2(-0.03, 0.52) * f.size) / (400.0 * u);
    const float lamp = (1.0 - m) / (1.0 + dot(toLamp, toLamp) * 1.6);
    // Caustics: light gathers where the surface curves like a lens. Only the slow swell draws the net, so a pointer moved hard to and fro cannot make it flicker.
    const float causAt = 1.0 + (net - 1.0) * max(1.5 - 1.7 * depth, 0.14) * mix(0.15, 1.0, m);
    // Sun is warm and about two stops over the cool shade.
    const float3 sun = mix(float3(0.2, 0.25, 0.4), float3(1.02, 0.9, 0.68), m) + float3(1.0, 0.6, 0.26) * lamp;
    const float3 amb = mix(float3(0.07, 0.095, 0.16), float3(0.3, 0.37, 0.43), m) * (1.0 - 0.2 * shade);
    const float3 light = amb + sun * causAt * sunlit;
    const float clear = exp(-depth * mix(2.3, 1.75, m));
    const float3 murk = mix(float3(0.012, 0.03, 0.055), float3(0.045, 0.13, 0.095), m) * (0.62 + 0.38 * sunlit) * (0.94 + 0.06 * net);
    float3 col = mix(murk, b.rgb * light, clear);
    // Koi, lit from above, with the net of light playing over their backs and the shade of pads and boughs on them.
    const float3 koiLight = (amb * 1.15 + sun * (0.3 + 0.7 * causAt) * (1.0 - 0.6 * tSh) * (1.0 - 0.7 * shade)) * mix(0.8, 1.0, m);
    col = col * (1.0 - ko.a) + ko.rgb * koiLight;
    // The surface itself is seen only by what it mirrors, and from straight above calm water mirrors little: a faint pale sky over the middle of the pond, broken by cloud, and the dark of boughs by the banks. A slope
    // mirrors far more, so every ripple carries a band of sky.
    const float open = over2.r;
    const float3 sky = mix(float3(0.13, 0.18, 0.3), float3(0.66, 0.8, 0.93), m) * (0.78 + 0.44 * over2.b);
    const float3 boughs = mix(float3(0.015, 0.025, 0.045), float3(0.07, 0.11, 0.07), m);
    // The slope's share is signed: the flank of a ripple that faces the light carries sky, the other is clear.
    const float facing = max(dot(g, SUN), 0.0);
    const float wet = (1.0 - tp.a) * clamp(0.02 + 0.07 * open * (0.3 + over2.b) + 0.85 * facing, 0.0, 0.26);
    col = col * (1.0 - 0.5 * wet) + mix(boughs, sky, open) * wet;
    // Each ripple also has a face toward the light and a face away from it.
    const float tilt = dot(live, SUN) * 18.0;
    const float flank = (tilt / (1.0 + abs(tilt))) * (1.0 - tp.a);
    col = col + mix(float3(0.03, 0.038, 0.06), float3(0.03, 0.033, 0.03), m) * flank * (1.15 - col.g);
    // Pads, reeds, stones and leaves sit on top, in the air; by night they lose most of their colour.
    const float3 topLight = amb * 1.25 + sun * 0.8 * (1.0 - 0.82 * shade);
    const float3 topC = mix(float3(dot(tp.rgb, float3(0.3, 0.6, 0.1))), tp.rgb, mix(0.45, 1.0, m));
    col = col * (1.0 - tp.a) + topC * topLight;
    // The camera: light falls off away from the sun's side and toward the corners, colour is a little spent.
    const float2 off = uv - 0.5;
    col = col * (1.0 + 0.09 * dot(off, SUN) - 0.1 * dot(off, off));
    col = mix(float3(dot(col, float3(0.3, 0.6, 0.1))), col, 0.9);
    // A soft shoulder, as film has: sunlit stones and white koi come close to clipping and do not clip.
    col = clamp((col * 1.36) / (1.0 + 0.38 * col), 0.0, 1.0);
    // Then a gentle S, so deep water and the shade under pads go near black and sunlit things stand out.
    col = mix(col, col * col * (3.0 - 2.0 * col), 0.28);
    return float4(col, 1.0);
}

// ---- what lies over it ------------------------------------------------------------------------------------------------------------------------------------------------
constant float2 MOON_AT = float2(0.942, 0.58);

inline float4 over_(float4 under, float4 over) { return over + under * (1.0 - over.a); }

// A floating maple leaf: premultiplied colour and a dark foot all round it. `d` is in the leaf's own 26-unit square.
inline float4 afloat_leaf(float2 d, uint id, float m) {
    const float R = 17.0 - float(id);
    const float rr = length(d);
    const float a = atan2(d.y, d.x);
    const float lobe = abs(cos(a * 2.5));
    const float edge = R * (0.3 + 0.7 * pow(lobe, 1.1)) * (0.62 + 0.38 * cos(a)) * (1.0 + 0.05 * sin(a * 24.0));
    const float mk = smoothstep(edge, edge - 1.3, rr);
    const float vein = pow(lobe, 26.0) * smoothstep(0.08, 0.4, rr / R);
    const float hues[4] = { 0.5, 0.15, 0.85, 0.3 };
    const float hue = hues[id];
    const float3 warm = mix(mix(float3(0.74, 0.15, 0.1), float3(0.9, 0.4, 0.1), smoothstep(0.0, 0.5, hue)), float3(0.93, 0.68, 0.18), smoothstep(0.5, 1.0, hue));
    const float3 lit = mix(float3(0.3, 0.4, 0.62), float3(1.0), m);
    const float3 c = mix(warm, float3(0.45, 0.33, 0.2), 0.4) * (0.8 + 0.34 * lattice(d / 6.0 + float(id) * 7.0, 51.0)) * (1.06 - 0.26 * rr / R) * (1.0 + 0.3 * vein) * lit;
    // The leaf dents the water: a soft dark foot all round it.
    const float foot = smoothstep(edge + 6.0, edge - 1.0, rr) * 0.25 * (1.0 - mk);
    return float4(c * mk, mk + foot);
}

// The last pass: the picture, its grain, and what lies over the water: leaves afloat, pellets, striders, and at night the glitter of the moon and the lantern and the fireflies.
fragment float4 fs_koi_final(SCENE_ARGS) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    const float u = unit_of(f);
    const float m = 1.0 - f.dark;
    const float night = 1.0 - m;
    const float2 uv = float2(in.uv.x, 1.0 - in.uv.y);
    const float2 pt = uv * f.size;
    // Written once at the pixel's scale: the grain is a tile of 128 pixels each way that never changes.
    const float grain = one_i(int(in.pos.x) & 127, int(in.pos.y) & 127, 131);
    float3 col = s0.sample(lin, float2(uv.x, 1.0 - uv.y)).rgb + (grain - 0.5) * 0.028;
    // By night two lights lie on the water as broken columns of glitter: the moon's, cool, on the right, and the lantern's, warm, reaching out from the left bank. The swell breaks them into soft moving glints.
    if (night > 0.5) {
        const float4 rest = glim_at(pt / u, f.time);
        const float2 tiltA = (rest.rg - 0.5) * 0.5 - float2(0.03, 0.045);
        const float2 tiltB = (rest.rg - 0.5) * 0.5 + float2(0.05, -0.015);
        const float threads = exp(-dot(tiltA, tiltA) * 1400.0) + exp(-dot(tiltB, tiltB) * 1400.0);
        for (int i = 0; i < 2; i++) {
            const float2 half_box = i == 0 ? float2(64.0, 230.0) : float2(260.0, 52.0);
            const float2 mid = i == 0 ? MOON_AT * f.size : float2(0.07, 0.52) * f.size;
            const float2 a = (pt - mid) / u;
            if (abs(a.x) > half_box.x || abs(a.y) > half_box.y) continue;
            const float isMoon = i == 0 ? 1.0 : 0.0;
            const float along = mix(a.x, a.y, isMoon);
            const float across = mix(a.y, a.x, isMoon);
            const float glow = exp(-pow(across / mix(30.0, 34.0, isMoon), 2.0) - pow(along / mix(130.0, 115.0, isMoon), 2.0)) * (0.12 + 0.75 * threads) * mix(1.0, 1.15, isMoon);
            col += mix(float3(0.75, 0.48, 0.2), float3(0.62, 0.68, 0.8), isMoon) * glow * night;
        }
    }
    float4 acc = float4(0.0);
    // Fallen leaves, one quad each, turned about their middle.
    for (uint i = 0; i < 4u; i++) {
        const float4 s = s1.read(uint2(i, 7u));
        const float4 r = s1.read(uint2(i, 8u));
        const float half_w = 26.0 * u * (0.25 + 0.75 * smoothstep(0.0, 0.4, r.z));
        const float2 rel = pt - s.xy;
        const float ca = cos(r.x);
        const float sa = sin(r.x);
        const float2 sxy = float2(rel.x * ca + rel.y * sa, -rel.x * sa + rel.y * ca) / half_w;
        if (abs(sxy.x) <= 1.0 && abs(sxy.y) <= 1.0) {
            acc = over_(acc, afloat_leaf(sxy * 26.0, i, m));
        }
    }
    // Pellets: one point each.
    for (uint i = 0; i < 15u; i++) {
        const float4 fd = s1.read(uint2(i, 4u));
        if (fd.w < 0.25) continue;
        const float2 d = float2(pt.x - fd.x, -(pt.y - fd.y)) / (11.0 * u);
        if (abs(d.x) > 1.0 || abs(d.y) > 1.0) continue;
        const float grow = smoothstep(0.0, 0.2, fd.z);
        const float k = fd.w > 0.75 ? 0.6 + 0.4 * grow : 1.0 - smoothstep(0.0, 0.4, fd.z);
        const float r = length(d);
        const float midge = step(0.75, fd.w) * step(fd.w, 0.95);
        const float rad = mix(0.36 * k, 0.1, midge);
        const float body = smoothstep(rad + 0.12, rad - 0.05, r);
        const float lit = 0.75 + 0.4 * dot(d, float2(-0.55, -0.83)) / max(rad, 0.05);
        const float3 c = mix(float3(0.8, 0.58, 0.3), float3(0.1, 0.08, 0.06), midge) * clamp(lit, 0.45, 1.3) * mix(0.5, 1.0, m);
        // The dimple the pellet presses into the surface: a soft dark foot round it.
        const float ring = smoothstep(0.98, 0.7, r) * smoothstep(rad - 0.05, rad + 0.25, r) * k;
        acc = over_(acc, float4(c * body, body + (1.0 - body) * ring * 0.22));
    }
    // Water striders: a small brown smudge and, beside it, the four round shadows its feet press into the light on the bottom.
    for (uint i = 0; i < 2u; i++) {
        const float4 s = s1.read(uint2(i, 5u));
        const float2 dv = float2(pt.x - s.x, -(pt.y - s.y)) / u;
        if (abs(dv.x) > 17.0 || abs(dv.y) > 17.0) continue;
        const float body = smoothstep(1.6, 0.4, length(float2(dv.x * 0.3 + 1.2, dv.y + 1.0)));
        const float2 foot = float2(abs(dv.x - 4.0) - 7.5, abs(dv.y - 4.5) - 5.0);
        const float dimples = smoothstep(3.4, 1.2, length(foot));
        acc = over_(acc, float4(float3(0.16, 0.1, 0.05) * body * 0.7, clamp(0.7 * body + 0.3 * dimples, 0.0, 1.0)));
    }
    col = col * (1.0 - acc.a) + acc.rgb;
    if (night > 0.5) {
        // Fireflies drift over the margins at night, each on a slow loop of its own, glowing and fading.
        for (uint i = 0; i < 5u; i++) {
            const float4 fy = s1.read(uint2(i + 2u, 5u));
            const float d = length(pt - fy.xy) / (22.0 * u);
            if (d > 1.0) continue;
            const float g = fy.z * night * (clamp(1.6 - d * 11.0, 0.0, 1.0) * 0.8 + (0.16 / (1.0 + d * d * 6.0)) * smoothstep(1.0, 0.6, d));
            col += float3(0.8, 1.0, 0.4) * g;
        }
    }
    return float4(col, 1.0);
}
