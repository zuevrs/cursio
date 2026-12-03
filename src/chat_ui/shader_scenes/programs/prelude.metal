// What every scene program shares: the table the host fills each frame, the one triangle that covers the picture, and the small helpers that drawing by the pixel keeps needing.
// A scene is drawn by the pixel in WINDOW POINTS counted from the lower left (y grows upward, as a drawing's does, and the pointers of the table are in the same space); `f.px` says how many
// points one pixel is, so that a hairline stays a hairline at any scale.
#include <metal_stdlib>
using namespace metal;

// One pointer of the person's. `down` is 0 for a hover and 1 for a press; `over` is how much the pointer stands over the conversation instead of the margins (0 to 1);
// `age` is the seconds since it came and `gone` the seconds since it left (0 while it is there, a pointer that left is kept for a second so that its mark fades).
struct Pointer {
    float2 at;
    float2 was;
    float down;
    float over;
    float age;
    float gone;
    float live;
    float pad0;
    float pad1;
    float pad2;
};

// What the host says about the moment: the window's size in points, the points in one pixel, the scene's clock and the step since the last frame, whether the window is dark,
// the pointers, four rows of numbers the scene's table gives (how busy the work is, how much it waits ...), and the size in pixels of the still picture.
struct Frame {
    float2 size;
    float px;
    float time;
    float dt;
    uint frame;
    float dark;
    uint count;
    Pointer pointers[4];
    float4 params[4];
    float2 still_size;
    float2 pad;
};

struct VOut {
    float4 pos [[position]];
    float2 uv;
};

// One triangle that covers the picture; `uv` is 0 to 1 across and down.
vertex VOut vs_full(uint vid [[vertex_id]]) {
    float2 c = float2(float((vid << 1) & 2u), float(vid & 2u));
    VOut o;
    o.pos = float4(c * 2.0 - 1.0, 0.0, 1.0);
    o.uv = float2(c.x, 1.0 - c.y);
    return o;
}

#define SCENE_ARGS VOut in [[stage_in]], constant Frame& f [[buffer(0)]], texture2d<float> still [[texture(0)]], texture2d<float> s0 [[texture(1)]], texture2d<float> s1 [[texture(2)]], texture2d<float> s2 [[texture(3)]], texture2d<float> s3 [[texture(4)]]

constant float TAU = 6.28318530718;

// Where a pixel of the picture is, in the window's points from its lower left.
inline float2 pos_up(VOut in, constant Frame& f) { return float2(in.uv.x, 1.0 - in.uv.y) * f.size; }

// Where a window point (from the lower left) lies on the still: the still covers the window and is centred, as the window lays every picture; its own rows run from the top.
inline float2 still_uv(constant Frame& f, float2 up) {
    float2 point = float2(up.x, f.size.y - up.y);
    float k = max(f.size.x / f.still_size.x, f.size.y / f.still_size.y);
    float2 shown = f.still_size * k;
    return (point - (f.size - shown) * 0.5) / shown;
}

inline float3 still_at(texture2d<float> still, constant Frame& f, float2 up) {
    constexpr sampler lin(filter::linear, address::clamp_to_edge);
    return still.sample(lin, still_uv(f, up)).rgb;
}

// Whole numbers stirred into one word (a good hash for a cell of a grid), and a share of its bits as a number from 0 up to, not including, 1.
inline uint stir_word(uint a) {
    a ^= a >> 16;
    a *= 0x7feb352du;
    a ^= a >> 15;
    a *= 0x846ca68bu;
    a ^= a >> 16;
    return a;
}
inline uint cell_word(int2 c) { return stir_word(uint(c.x) * 0x9e3779b1u ^ stir_word(uint(c.y) + 0x85ebca6bu)); }
inline uint next_word(uint w) { return stir_word(w + 0x6a09e667u); }
inline float bits01(uint w, uint shift, uint mask) { return float((w >> shift) & mask) / float(mask + 1u); }

// How much of a pixel a stroke covers: `gap` is the distance from its middle line and `rad` its half width, both in points. A stroke thinner than a pixel is drawn a pixel wide and
// fainter, so that a hairline never breaks into dots.
inline float stroke(float gap, float rad, float px) {
    float wide = max(rad, 0.5 * px);
    float edge = saturate((wide - gap) / px + 0.5);
    return edge * min(1.0, 2.0 * rad / px);
}

// The same for a filled shape: `outside` is how far the pixel is beyond its edge.
inline float filled(float outside, float px) { return saturate(0.5 - outside / px); }

// A point's distance from a straight stroke given by its middle, its way (a unit vector) and half its length.
inline float seg_gap(float2 q, float2 mid, float2 way, float half_long) {
    float2 d = q - mid;
    return length(float2(max(abs(dot(d, way)) - half_long, 0.0), d.x * way.y - d.y * way.x));
}

// The distance to the nearest of a family of parallel lines spaced `every` apart.
inline float rule_gap(float v, float every) { return abs(fract(v / every + 0.5) - 0.5) * every; }
