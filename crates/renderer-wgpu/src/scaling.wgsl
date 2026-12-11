// The renderer's scaling filters (docs/decisions/m9-scaling-filter.md),
// each drawing an NV12 picture as RGB into the part of the target it fills,
// in one pass (RCAS, the second pass of "FSR 1 (sharpened)", is in
// rcas.wgsl). The values are BT.709 in limited range, and the result is
// gamma-encoded, so the target must not add sRGB encoding.
//
// EASU and RCAS are ported from AMD's FidelityFX Super Resolution 1,
// `ffx_fsr1.h` (MIT; see NOTICE). EASU runs on the luma plane only, with
// the chroma plane sampled bilinearly.

struct Params {
    // The luma plane's size, in texels.
    luma_size: vec2<f32>,
    // The chroma plane's size, in texels.
    chroma_size: vec2<f32>,
    // The size of the part of the target the picture fills, in pixels.
    output_size: vec2<f32>,
    // Its top left corner in the target, in pixels.
    output_origin: vec2<f32>,
};

@group(0) @binding(0) var luma: texture_2d<f32>;
@group(0) @binding(1) var chroma: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;
@group(0) @binding(3) var<uniform> params: Params;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle that covers the viewport, with (0, 0) at its top left.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    var out: VertexOut;
    out.position = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

fn to_rgb(y_code: f32, c_code: vec2<f32>) -> vec4<f32> {
    let y = (y_code * 255.0 - 16.0) / 219.0;
    let c = (c_code * 255.0 - vec2<f32>(128.0)) / 224.0;
    let rgb = vec3<f32>(
        y + 1.5748 * c.y,
        y - 0.1873 * c.x - 0.4681 * c.y,
        y + 1.8556 * c.x,
    );
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

// ---- Bilinear: the renderer's filter today. ----

@fragment
fn fs_bilinear(in: VertexOut) -> @location(0) vec4<f32> {
    let y = textureSample(luma, linear_sampler, in.uv).r;
    let c = textureSample(chroma, linear_sampler, in.uv).rg;
    return to_rgb(y, c);
}

// ---- Convolution: Catmull-Rom and Lanczos-3, in one 2D pass. ----

const PI: f32 = 3.14159265;

fn catmull_rom(x: f32) -> f32 {
    let a = abs(x);
    if a < 1.0 {
        return (1.5 * a - 2.5) * a * a + 1.0;
    }
    if a < 2.0 {
        return ((-0.5 * a + 2.5) * a - 4.0) * a + 2.0;
    }
    return 0.0;
}

fn sinc(x: f32) -> f32 {
    if abs(x) < 1e-5 {
        return 1.0;
    }
    return sin(PI * x) / (PI * x);
}

fn lanczos3(x: f32) -> f32 {
    if abs(x) >= 3.0 {
        return 0.0;
    }
    return sinc(x) * sinc(x / 3.0);
}

fn weight(x: f32, kind: u32) -> f32 {
    if kind == 0u {
        return catmull_rom(x);
    }
    return lanczos3(x);
}

// The filter `kind` of `radius` at `uv` on a plane of `size` texels. When
// the output is smaller than the plane, the kernel is widened by the
// ratio, so that every texel counts ("correct downscaling" in mpv).
fn convolve(plane: texture_2d<f32>, uv: vec2<f32>, size: vec2<f32>, radius: f32, kind: u32) -> vec4<f32> {
    let scale = max(vec2<f32>(1.0), size / params.output_size);
    let position = uv * size - 0.5;
    let base = floor(position);
    let fraction = position - base;
    let reach = vec2<i32>(ceil(radius * scale));
    let last = vec2<i32>(size) - vec2<i32>(1);
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var j = 1 - reach.y; j <= reach.y; j++) {
        let wy = weight((f32(j) - fraction.y) / scale.y, kind);
        for (var i = 1 - reach.x; i <= reach.x; i++) {
            let wx = weight((f32(i) - fraction.x) / scale.x, kind);
            let texel = clamp(vec2<i32>(base) + vec2<i32>(i, j), vec2<i32>(0), last);
            let w = wx * wy;
            sum += textureLoad(plane, texel, 0) * w;
            total += w;
        }
    }
    return sum / total;
}

@fragment
fn fs_catmull_rom(in: VertexOut) -> @location(0) vec4<f32> {
    let y = convolve(luma, in.uv, params.luma_size, 2.0, 0u).r;
    let c = convolve(chroma, in.uv, params.chroma_size, 2.0, 0u).rg;
    return to_rgb(y, c);
}

@fragment
fn fs_lanczos3(in: VertexOut) -> @location(0) vec4<f32> {
    let y = convolve(luma, in.uv, params.luma_size, 3.0, 1u).r;
    let c = convolve(chroma, in.uv, params.chroma_size, 3.0, 1u).rg;
    return to_rgb(y, c);
}

// ---- FSR 1 EASU, on the luma plane. ----

fn prx_lo_rcp(a: f32) -> f32 {
    return bitcast<f32>(0x7ef07ebbu - bitcast<u32>(a));
}

fn prx_lo_rsq(a: f32) -> f32 {
    return bitcast<f32>(0x5f347d74u - (bitcast<u32>(a) >> 1u));
}

fn prx_med_rcp(a: f32) -> f32 {
    let b = bitcast<f32>(0x7ef19fffu - bitcast<u32>(a));
    return b * (-b * a + 2.0);
}

// FsrEasuSetF: accumulates direction and length for one of the four
// bilinear corners, `w` being that corner's bilinear weight.
fn easu_set(dir: ptr<function, vec2<f32>>, len: ptr<function, f32>, w: f32,
            l_a: f32, l_b: f32, l_c: f32, l_d: f32, l_e: f32) {
    let dc = l_d - l_c;
    let cb = l_c - l_b;
    var len_x = prx_lo_rcp(max(abs(dc), abs(cb)));
    let dir_x = l_d - l_b;
    (*dir).x += dir_x * w;
    len_x = clamp(abs(dir_x) * len_x, 0.0, 1.0);
    len_x *= len_x;
    *len += len_x * w;
    let ec = l_e - l_c;
    let ca = l_c - l_a;
    var len_y = prx_lo_rcp(max(abs(ec), abs(ca)));
    let dir_y = l_e - l_a;
    (*dir).y += dir_y * w;
    len_y = clamp(abs(dir_y) * len_y, 0.0, 1.0);
    len_y *= len_y;
    *len += len_y * w;
}

// FsrEasuTapF for one channel.
fn easu_tap(sum: ptr<function, f32>, total: ptr<function, f32>, off: vec2<f32>,
            dir: vec2<f32>, len: vec2<f32>, lob: f32, clp: f32, c: f32) {
    var v = vec2<f32>(off.x * dir.x + off.y * dir.y, off.x * -dir.y + off.y * dir.x);
    v *= len;
    let d2 = min(v.x * v.x + v.y * v.y, clp);
    var w_b = 2.0 / 5.0 * d2 - 1.0;
    var w_a = lob * d2 - 1.0;
    w_b *= w_b;
    w_a *= w_a;
    w_b = 25.0 / 16.0 * w_b - (25.0 / 16.0 - 1.0);
    let w = w_b * w_a;
    *sum += c * w;
    *total += w;
}

// FsrEasuF on the luma plane, for the output pixel `ip`. The luma used
// for direction is twice the code value, as FSR's "luma times 2".
fn easu_luma(ip: vec2<f32>) -> f32 {
    let in_size = params.luma_size;
    let ratio = in_size / params.output_size;
    var pp = ip * ratio + (0.5 * ratio - 0.5);
    let fp = floor(pp);
    pp -= fp;
    let rcp = 1.0 / in_size;
    let p0 = fp * rcp + vec2<f32>(1.0, -1.0) * rcp;
    let p1 = p0 + vec2<f32>(-1.0, 2.0) * rcp;
    let p2 = p0 + vec2<f32>(1.0, 2.0) * rcp;
    let p3 = p0 + vec2<f32>(0.0, 4.0) * rcp;
    let bczz = textureGather(0, luma, linear_sampler, p0);
    let ijfe = textureGather(0, luma, linear_sampler, p1);
    let klhg = textureGather(0, luma, linear_sampler, p2);
    let zzon = textureGather(0, luma, linear_sampler, p3);
    let b_l = bczz.x * 2.0;
    let c_l = bczz.y * 2.0;
    let i_l = ijfe.x * 2.0;
    let j_l = ijfe.y * 2.0;
    let f_l = ijfe.z * 2.0;
    let e_l = ijfe.w * 2.0;
    let k_l = klhg.x * 2.0;
    let l_l = klhg.y * 2.0;
    let h_l = klhg.z * 2.0;
    let g_l = klhg.w * 2.0;
    let o_l = zzon.z * 2.0;
    let n_l = zzon.w * 2.0;

    var dir = vec2<f32>(0.0);
    var len = 0.0;
    easu_set(&dir, &len, (1.0 - pp.x) * (1.0 - pp.y), b_l, e_l, f_l, g_l, j_l);
    easu_set(&dir, &len, pp.x * (1.0 - pp.y), c_l, f_l, g_l, h_l, k_l);
    easu_set(&dir, &len, (1.0 - pp.x) * pp.y, f_l, i_l, j_l, k_l, n_l);
    easu_set(&dir, &len, pp.x * pp.y, g_l, j_l, k_l, l_l, o_l);

    let dir2 = dir * dir;
    var dir_r = dir2.x + dir2.y;
    let zero = dir_r < 1.0 / 32768.0;
    dir_r = prx_lo_rsq(dir_r);
    dir_r = select(dir_r, 1.0, zero);
    dir.x = select(dir.x, 1.0, zero);
    dir *= dir_r;
    len = len * 0.5;
    len *= len;
    let stretch = (dir.x * dir.x + dir.y * dir.y) * prx_lo_rcp(max(abs(dir.x), abs(dir.y)));
    let len2 = vec2<f32>(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
    let lob = 0.5 + ((1.0 / 4.0 - 0.04) - 0.5) * len;
    let clp = prx_lo_rcp(lob);

    let min4 = min(min(ijfe.z, klhg.w), min(ijfe.y, klhg.x));
    let max4 = max(max(ijfe.z, klhg.w), max(ijfe.y, klhg.x));
    var sum = 0.0;
    var total = 0.0;
    easu_tap(&sum, &total, vec2<f32>(0.0, -1.0) - pp, dir, len2, lob, clp, bczz.x);
    easu_tap(&sum, &total, vec2<f32>(1.0, -1.0) - pp, dir, len2, lob, clp, bczz.y);
    easu_tap(&sum, &total, vec2<f32>(-1.0, 1.0) - pp, dir, len2, lob, clp, ijfe.x);
    easu_tap(&sum, &total, vec2<f32>(0.0, 1.0) - pp, dir, len2, lob, clp, ijfe.y);
    easu_tap(&sum, &total, vec2<f32>(0.0, 0.0) - pp, dir, len2, lob, clp, ijfe.z);
    easu_tap(&sum, &total, vec2<f32>(-1.0, 0.0) - pp, dir, len2, lob, clp, ijfe.w);
    easu_tap(&sum, &total, vec2<f32>(1.0, 1.0) - pp, dir, len2, lob, clp, klhg.x);
    easu_tap(&sum, &total, vec2<f32>(2.0, 1.0) - pp, dir, len2, lob, clp, klhg.y);
    easu_tap(&sum, &total, vec2<f32>(2.0, 0.0) - pp, dir, len2, lob, clp, klhg.z);
    easu_tap(&sum, &total, vec2<f32>(1.0, 0.0) - pp, dir, len2, lob, clp, klhg.w);
    easu_tap(&sum, &total, vec2<f32>(1.0, 2.0) - pp, dir, len2, lob, clp, zzon.z);
    easu_tap(&sum, &total, vec2<f32>(0.0, 2.0) - pp, dir, len2, lob, clp, zzon.w);
    return min(max4, max(min4, sum / total));
}

@fragment
fn fs_easu(in: VertexOut) -> @location(0) vec4<f32> {
    let y = easu_luma(floor(in.position.xy - params.output_origin));
    let c = textureSample(chroma, linear_sampler, in.uv).rg;
    return to_rgb(y, c);
}

// ---- Catmull-Rom in 9 bilinear taps, for making larger only. ----
// The usual form on GPUs: the middle two of each axis's four weights are
// merged into one bilinear tap, and the corners are left out, as their
// weights are small and of the same sign.

fn catmull_rom_9(plane: texture_2d<f32>, uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let position = uv * size;
    let centre = floor(position - 0.5) + 0.5;
    let f = position - centre;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let offset12 = w2 / w12;
    let t0 = (centre - 1.0) / size;
    let t3 = (centre + 2.0) / size;
    let t12 = (centre + offset12) / size;
    var sum = vec4<f32>(0.0);
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t0.x, t0.y), 0.0) * w0.x * w0.y;
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t12.x, t0.y), 0.0) * w12.x * w0.y;
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t3.x, t0.y), 0.0) * w3.x * w0.y;
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t0.x, t12.y), 0.0) * w0.x * w12.y;
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t12.x, t12.y), 0.0) * w12.x * w12.y;
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t3.x, t12.y), 0.0) * w3.x * w12.y;
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t0.x, t3.y), 0.0) * w0.x * w3.y;
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t12.x, t3.y), 0.0) * w12.x * w3.y;
    sum += textureSampleLevel(plane, linear_sampler, vec2<f32>(t3.x, t3.y), 0.0) * w3.x * w3.y;
    return sum;
}

@fragment
fn fs_catmull_rom_9(in: VertexOut) -> @location(0) vec4<f32> {
    let y = catmull_rom_9(luma, in.uv, params.luma_size).r;
    let c = catmull_rom_9(chroma, in.uv, params.chroma_size).rg;
    return to_rgb(y, c);
}
