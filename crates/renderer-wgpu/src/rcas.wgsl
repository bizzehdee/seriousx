// FSR 1's RCAS, the sharpening pass that follows EASU, ported from AMD's
// FidelityFX Super Resolution 1, `ffx_fsr1.h` (MIT; see NOTICE). It reads
// EASU's output, gamma-encoded RGB of the size of the part of the target
// the picture fills, without the optional noise reduction.

struct Params {
    // The top left corner of the part of the target the picture fills.
    output_origin: vec2<f32>,
    // Linear sharpness: exp2(-stops), 1.0 being the sharpest.
    sharpness: f32,
    _pad: f32,
};

@group(0) @binding(0) var scaled: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: Params;

// One triangle that covers the viewport.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn prx_med_rcp(a: f32) -> f32 {
    let b = bitcast<f32>(0x7ef19fffu - bitcast<u32>(a));
    return b * (-b * a + 2.0);
}

const RCAS_LIMIT: f32 = 0.25 - 1.0 / 16.0;

@fragment
fn fs_rcas(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let sp = vec2<i32>(floor(position.xy - params.output_origin));
    let last = vec2<i32>(textureDimensions(scaled)) - vec2<i32>(1);
    let b = textureLoad(scaled, clamp(sp + vec2<i32>(0, -1), vec2<i32>(0), last), 0).rgb;
    let d = textureLoad(scaled, clamp(sp + vec2<i32>(-1, 0), vec2<i32>(0), last), 0).rgb;
    let e = textureLoad(scaled, clamp(sp, vec2<i32>(0), last), 0).rgb;
    let f = textureLoad(scaled, clamp(sp + vec2<i32>(1, 0), vec2<i32>(0), last), 0).rgb;
    let h = textureLoad(scaled, clamp(sp + vec2<i32>(0, 1), vec2<i32>(0), last), 0).rgb;
    let mn4 = min(min(b, d), min(f, h));
    let mx4 = max(max(b, d), max(f, h));
    let peak = vec2<f32>(1.0, -4.0);
    let hit_min = min(mn4, e) / (4.0 * mx4);
    let hit_max = (peak.x - max(mx4, e)) / (4.0 * mn4 + peak.y);
    let lobe_rgb = max(-hit_min, hit_max);
    let lobe = max(-RCAS_LIMIT, min(max(max(lobe_rgb.r, lobe_rgb.g), lobe_rgb.b), 0.0)) * params.sharpness;
    let rcp_l = prx_med_rcp(4.0 * lobe + 1.0);
    let rgb = (lobe * b + lobe * d + lobe * h + lobe * f + e) * rcp_l;
    return vec4<f32>(rgb, 1.0);
}
