// The renderer's scaling filters (docs/decisions/m9-scaling-filter.md),
// each drawing an NV12 picture as RGB into the part of the target it fills,
// in one pass (RCAS, the second pass of "FSR 1 (sharpened)", is in
// rcas.wgsl). The values are BT.709 in limited range, and the result is
// gamma-encoded, so the target must not add sRGB encoding.
//
// EASU and RCAS are ported from AMD's FidelityFX Super Resolution 1,
// `ffx_fsr1.h` (MIT; see NOTICE). EASU runs on the luma plane only, with
// the chroma plane sampled bilinearly.
//
// NIS is ported from NVIDIA Image Scaling's NVScaler, `NIS_Scaler.h` (MIT;
// see NOTICE), and runs on the luma plane only, as its own NV12 mode does.

struct Params {
    // The luma plane's size, in texels.
    luma_size: vec2<f32>,
    // The chroma plane's size, in texels.
    chroma_size: vec2<f32>,
    // The size of the part of the target the picture fills, in pixels.
    output_size: vec2<f32>,
    // Its top left corner in the target, in pixels.
    output_origin: vec2<f32>,
    // NIS's sharpening (nis.rs): the strength's minimum and scale, then the
    // limit's minimum and scale.
    nis: vec4<f32>,
};

@group(0) @binding(0) var luma: texture_2d<f32>;
@group(0) @binding(1) var chroma: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;
@group(0) @binding(3) var<uniform> params: Params;
// NIS's coefficients, one row per phase: the scaler's six taps in texels 0
// and 1, the unsharp mask's in texels 2 and 3.
@group(0) @binding(4) var nis_coefficients: texture_2d<f32>;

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

// Luma code values as levels, 0 for black and 1 for white.
fn luma_levels(codes: vec4<f32>) -> vec4<f32> {
    return (codes * 255.0 - 16.0) / 219.0;
}

fn to_rgb(y_code: f32, c_code: vec2<f32>) -> vec4<f32> {
    return level_to_rgb(luma_levels(vec4<f32>(y_code)).x, c_code);
}

fn level_to_rgb(y: f32, c_code: vec2<f32>) -> vec4<f32> {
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

// ---- NIS (NVScaler), on the luma plane. ----
// Each pixel reads its own 6x6 luma support and works out its four edge
// map entries, where NVIDIA's compute shader shares both across a tile.
// The luma is taken as levels clamped to 0..1, because NIS's thresholds
// and its sharpening ramp are for display-referred values in that range.
// The arrays are indexed by constants where it matters: with loops that
// index them at run time, NIS took four to five times as long on the NVIDIA GPU
// (#199), though not on the Intel one.

alias NisSupport = array<array<f32, 6>, 6>;

const NIS_PHASES: f32 = 64.0;
// NVScalerUpdateConfig's values for SDR that do not depend on sharpness.
const NIS_DETECT_RATIO: f32 = 2.0 * 1127.0 / 1024.0;
const NIS_DETECT_THRES: f32 = 64.0 / 1024.0;
const NIS_MIN_CONTRAST_RATIO: f32 = 2.0;
const NIS_RATIO_NORM: f32 = 1.0 / (10.0 - 2.0);
const NIS_EPS: f32 = 1.0 / 255.0;
const NIS_SHARP_START_Y: f32 = 0.45;
const NIS_SHARP_SCALE_Y: f32 = 1.0 / (0.9 - 0.45);

// The luma levels of 2x2 texels of the support, gathered: those of rows
// `2r` and `2r + 1` and columns `2c` and `2c + 1`.
fn nis_quad(base: vec2<f32>, r: i32, c: i32) -> vec4<f32> {
    let corner = base + vec2<f32>(f32(2 * c - 1), f32(2 * r - 1));
    let codes = textureGather(0, luma, linear_sampler, corner / params.luma_size);
    return clamp(luma_levels(codes), vec4<f32>(0.0), vec4<f32>(1.0));
}

// The luma levels of the 6x6 texels from two above and left of `base` to
// three below and right of it, by row then column, in 9 gathers.
fn nis_support(p: ptr<function, NisSupport>, base: vec2<f32>) {
    let q00 = nis_quad(base, 0, 0);
    let q01 = nis_quad(base, 0, 1);
    let q02 = nis_quad(base, 0, 2);
    let q10 = nis_quad(base, 1, 0);
    let q11 = nis_quad(base, 1, 1);
    let q12 = nis_quad(base, 1, 2);
    let q20 = nis_quad(base, 2, 0);
    let q21 = nis_quad(base, 2, 1);
    let q22 = nis_quad(base, 2, 2);
    *p = NisSupport(
        array<f32, 6>(q00.w, q00.z, q01.w, q01.z, q02.w, q02.z),
        array<f32, 6>(q00.x, q00.y, q01.x, q01.y, q02.x, q02.y),
        array<f32, 6>(q10.w, q10.z, q11.w, q11.z, q12.w, q12.z),
        array<f32, 6>(q10.x, q10.y, q11.x, q11.y, q12.x, q12.y),
        array<f32, 6>(q20.w, q20.z, q21.w, q21.z, q22.w, q22.z),
        array<f32, 6>(q20.x, q20.y, q21.x, q21.y, q22.x, q22.y),
    );
}

// GetEdgeMap: the weights of the 0, 90, 45 and 135 degree filters, from
// the 3x3 texels of `p` from row `i` and column `j`.
fn nis_edge_map(p: ptr<function, NisSupport>, i: i32, j: i32) -> vec4<f32> {
    let g_0 = abs((*p)[i][j] + (*p)[i][j + 1] + (*p)[i][j + 2]
        - (*p)[i + 2][j] - (*p)[i + 2][j + 1] - (*p)[i + 2][j + 2]);
    let g_45 = abs((*p)[i + 1][j] + (*p)[i][j] + (*p)[i][j + 1]
        - (*p)[i + 2][j + 1] - (*p)[i + 2][j + 2] - (*p)[i + 1][j + 2]);
    let g_90 = abs((*p)[i][j] + (*p)[i + 1][j] + (*p)[i + 2][j]
        - (*p)[i][j + 2] - (*p)[i + 1][j + 2] - (*p)[i + 2][j + 2]);
    let g_135 = abs((*p)[i + 1][j] + (*p)[i + 2][j] + (*p)[i + 2][j + 1]
        - (*p)[i][j + 1] - (*p)[i][j + 2] - (*p)[i + 1][j + 2]);
    let g_0_90_max = max(g_0, g_90);
    let g_0_90_min = min(g_0, g_90);
    let g_45_135_max = max(g_45, g_135);
    let g_45_135_min = min(g_45, g_135);
    if g_0_90_max + g_45_135_max == 0.0 {
        return vec4<f32>(0.0);
    }
    let e_0_90 = min(g_0_90_max / (g_0_90_max + g_45_135_max), 1.0);
    let e_45_135 = 1.0 - e_0_90;
    let c_0_90 = g_0_90_max > g_0_90_min * NIS_DETECT_RATIO
        && g_0_90_max > NIS_DETECT_THRES && g_0_90_max > g_45_135_min;
    let c_45_135 = g_45_135_max > g_45_135_min * NIS_DETECT_RATIO
        && g_45_135_max > NIS_DETECT_THRES && g_45_135_max > g_0_90_min;
    let c_g_0_90 = g_0_90_max == g_0;
    let c_g_45_135 = g_45_135_max == g_45;
    let both = c_0_90 && c_45_135;
    let f_e_0_90 = select(1.0, e_0_90, both);
    let f_e_45_135 = select(1.0, e_45_135, both);
    return vec4<f32>(
        select(0.0, f_e_0_90, c_0_90 && c_g_0_90),
        select(0.0, f_e_0_90, c_0_90 && !c_g_0_90),
        select(0.0, f_e_45_135, c_45_135 && c_g_45_135),
        select(0.0, f_e_45_135, c_45_135 && !c_g_45_135),
    );
}

// The six taps of `phase`: the scaler's when `table` is 0, the unsharp
// mask's when it is 1.
fn nis_taps(table: i32, phase: i32) -> array<f32, 6> {
    let a = textureLoad(nis_coefficients, vec2<i32>(table * 2, phase), 0);
    let b = textureLoad(nis_coefficients, vec2<i32>(table * 2 + 1, phase), 0);
    return array<f32, 6>(a.x, a.y, a.z, a.w, b.x, b.y);
}

fn nis_dot6(a: array<f32, 6>, b: array<f32, 6>) -> f32 {
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3] + a[4] * b[4] + a[5] * b[5];
}

// CalcLTI: less sharpening where one side of the sample has much more
// contrast than the other, which would ring.
fn nis_lti(p: array<f32, 6>, phase: i32) -> f32 {
    let near_first = phase <= 32;
    let a_min = min(min(p[1], p[2]), select(p[3], p[0], near_first));
    let a_max = max(max(p[1], p[2]), select(p[3], p[0], near_first));
    let b_min = min(min(p[3], p[4]), select(p[5], p[2], near_first));
    let b_max = max(max(p[3], p[4]), select(p[5], p[2], near_first));
    let a_cont = a_max - a_min;
    let b_cont = b_max - b_min;
    let cont_ratio = max(a_cont, b_cont) / (min(a_cont, b_cont) + NIS_EPS);
    return 1.0 - saturate((cont_ratio - NIS_MIN_CONTRAST_RATIO) * NIS_RATIO_NORM);
}

// EvalPoly6: six texels along one direction, scaled and sharpened.
fn nis_poly6(p: array<f32, 6>, phase: i32) -> f32 {
    let y = nis_dot6(nis_taps(0, phase), p);
    var y_usm = nis_dot6(nis_taps(1, phase), p);
    let y_scale = 1.0 - saturate((y - NIS_SHARP_START_Y) * NIS_SHARP_SCALE_Y);
    y_usm *= y_scale * params.nis.y + params.nis.x;
    let limit = (y_scale * params.nis.w + params.nis.z) * y;
    y_usm = min(limit, max(-limit, y_usm));
    y_usm *= nis_lti(p, phase);
    return y + y_usm;
}

// FilterNormal: the 6x6 texels scaled with the scaler's taps on each axis,
// each row along x first and then the rows along y, which is the same sum.
fn nis_normal(p: ptr<function, NisSupport>, phase: vec2<i32>) -> f32 {
    let taps_x = nis_taps(0, phase.x);
    let rows = array<f32, 6>(
        nis_dot6(taps_x, (*p)[0]),
        nis_dot6(taps_x, (*p)[1]),
        nis_dot6(taps_x, (*p)[2]),
        nis_dot6(taps_x, (*p)[3]),
        nis_dot6(taps_x, (*p)[4]),
        nis_dot6(taps_x, (*p)[5]),
    );
    return nis_dot6(nis_taps(0, phase.y), rows);
}

// AddDirFilters: the directional filters, each by its weight in `w`.
fn nis_directional(p: ptr<function, NisSupport>, frac: vec2<f32>, phase: vec2<i32>, w: vec4<f32>) -> f32 {
    var f = 0.0;
    if w.x > 0.0 {
        let line = array<f32, 6>(
            mix((*p)[0][2], (*p)[0][3], frac.x),
            mix((*p)[1][2], (*p)[1][3], frac.x),
            mix((*p)[2][2], (*p)[2][3], frac.x),
            mix((*p)[3][2], (*p)[3][3], frac.x),
            mix((*p)[4][2], (*p)[4][3], frac.x),
            mix((*p)[5][2], (*p)[5][3], frac.x),
        );
        f += nis_poly6(line, phase.y) * w.x;
    }
    if w.y > 0.0 {
        let line = array<f32, 6>(
            mix((*p)[2][0], (*p)[3][0], frac.y),
            mix((*p)[2][1], (*p)[3][1], frac.y),
            mix((*p)[2][2], (*p)[3][2], frac.y),
            mix((*p)[2][3], (*p)[3][3], frac.y),
            mix((*p)[2][4], (*p)[3][4], frac.y),
            mix((*p)[2][5], (*p)[3][5], frac.y),
        );
        f += nis_poly6(line, phase.x) * w.y;
    }
    if w.z > 0.0 {
        var across = 0.5 + 0.5 * (frac.x - frac.y);
        var steps: array<f32, 7>;
        steps[1] = mix((*p)[2][1], (*p)[1][2], across);
        steps[3] = mix((*p)[3][2], (*p)[2][3], across);
        steps[5] = mix((*p)[4][3], (*p)[3][4], across);
        across -= 0.5;
        let up = across >= 0.0;
        steps[0] = mix((*p)[1][1], select((*p)[2][0], (*p)[0][2], up), abs(across));
        steps[2] = mix((*p)[2][2], select((*p)[3][1], (*p)[1][3], up), abs(across));
        steps[4] = mix((*p)[3][3], select((*p)[4][2], (*p)[2][4], up), abs(across));
        steps[6] = mix((*p)[4][4], select((*p)[5][3], (*p)[3][5], up), abs(across));
        var along = frac.x + frac.y;
        let shift = select(0, 1, along >= 1.0);
        along -= f32(shift);
        var line: array<f32, 6>;
        for (var i = 0; i < 6; i++) {
            line[i] = steps[i + shift];
        }
        f += nis_poly6(line, i32(along * NIS_PHASES)) * w.z;
    }
    if w.w > 0.0 {
        var across = 0.5 * (frac.x + frac.y);
        var steps: array<f32, 7>;
        steps[1] = mix((*p)[3][1], (*p)[4][2], across);
        steps[3] = mix((*p)[2][2], (*p)[3][3], across);
        steps[5] = mix((*p)[1][3], (*p)[2][4], across);
        across -= 0.5;
        let up = across >= 0.0;
        steps[0] = mix((*p)[4][1], select((*p)[3][0], (*p)[5][2], up), abs(across));
        steps[2] = mix((*p)[3][2], select((*p)[2][1], (*p)[4][3], up), abs(across));
        steps[4] = mix((*p)[2][3], select((*p)[1][2], (*p)[3][4], up), abs(across));
        steps[6] = mix((*p)[1][4], select((*p)[0][3], (*p)[2][5], up), abs(across));
        var along = 1.0 + frac.x - frac.y;
        let shift = select(0, 1, along >= 1.0);
        along -= f32(shift);
        var line: array<f32, 6>;
        for (var i = 0; i < 6; i++) {
            line[i] = steps[i + shift];
        }
        f += nis_poly6(line, i32(along * NIS_PHASES)) * w.w;
    }
    return f;
}

@fragment
fn fs_nis(in: VertexOut) -> @location(0) vec4<f32> {
    let scale = params.luma_size / params.output_size;
    let position = (floor(in.position.xy - params.output_origin) + 0.5) * scale - 0.5;
    let base = floor(position);
    let frac = position - base;
    let phase = vec2<i32>(frac * NIS_PHASES);
    var p: NisSupport;
    nis_support(&p, base);
    // The edge maps of the 2x2 texels around the sample, blended by its
    // position between them.
    let w = mix(
        mix(nis_edge_map(&p, 1, 1), nis_edge_map(&p, 1, 2), frac.x),
        mix(nis_edge_map(&p, 2, 1), nis_edge_map(&p, 2, 2), frac.x),
        frac.y,
    );
    let y = nis_normal(&p, phase) * (1.0 - w.x - w.y - w.z - w.w)
        + nis_directional(&p, frac, phase, w);
    let c = textureSampleLevel(chroma, linear_sampler, in.uv, 0.0).rg;
    return level_to_rgb(y, c);
}
