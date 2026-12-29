struct PostParams {
    texel_and_threshold: vec4f,
    tuning: vec4f,
}

struct VsOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}

@group(0) @binding(0) var<uniform> params: PostParams;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var lin_sampler: sampler;
@group(1) @binding(0) var bloom_tex: texture_2d<f32>;

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> VsOut {
    var out: VsOut;
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    out.pos = vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2f(x, y);
    return out;
}

fn sample_hdr(uv: vec2f) -> vec3f {
    return max(textureSample(src_tex, lin_sampler, uv).rgb, vec3f(0.0));
}

fn karis_weight(c: vec3f) -> f32 {
    let l = dot(c, vec3f(0.2126, 0.7152, 0.0722));
    return 1.0 / (1.0 + l);
}

fn downsample_boxes(uv: vec2f, t: vec2f) -> array<vec3f, 5> {
    let a = sample_hdr(uv + vec2f(-2.0, -2.0) * t);
    let b = sample_hdr(uv + vec2f(0.0, -2.0) * t);
    let c = sample_hdr(uv + vec2f(2.0, -2.0) * t);
    let d = sample_hdr(uv + vec2f(-1.0, -1.0) * t);
    let e = sample_hdr(uv + vec2f(1.0, -1.0) * t);
    let f = sample_hdr(uv + vec2f(-2.0, 0.0) * t);
    let g = sample_hdr(uv);
    let h = sample_hdr(uv + vec2f(2.0, 0.0) * t);
    let i = sample_hdr(uv + vec2f(-1.0, 1.0) * t);
    let j = sample_hdr(uv + vec2f(1.0, 1.0) * t);
    let k = sample_hdr(uv + vec2f(-2.0, 2.0) * t);
    let l = sample_hdr(uv + vec2f(0.0, 2.0) * t);
    let m = sample_hdr(uv + vec2f(2.0, 2.0) * t);

    let g0 = (d + e + i + j) * 0.25;
    let g1 = (a + b + f + g) * 0.25;
    let g2 = (b + c + g + h) * 0.25;
    let g3 = (f + g + k + l) * 0.25;
    let g4 = (g + h + l + m) * 0.25;
    return array<vec3f, 5>(g0, g1, g2, g3, g4);
}

@fragment
fn fs_prefilter(in: VsOut) -> @location(0) vec4f {
    let boxes = downsample_boxes(in.uv, params.texel_and_threshold.xy);
    let w0 = 0.5 * karis_weight(boxes[0]);
    let w1 = 0.125 * karis_weight(boxes[1]);
    let w2 = 0.125 * karis_weight(boxes[2]);
    let w3 = 0.125 * karis_weight(boxes[3]);
    let w4 = 0.125 * karis_weight(boxes[4]);
    let w_sum = max(w0 + w1 + w2 + w3 + w4, 1e-5);
    let c = (boxes[0] * w0 + boxes[1] * w1 + boxes[2] * w2 + boxes[3] * w3 + boxes[4] * w4) / w_sum;

    let threshold = params.texel_and_threshold.z;
    let knee = params.texel_and_threshold.w;
    let brightness = max(c.r, max(c.g, c.b));
    let soft = clamp(brightness - threshold + knee, 0.0, 2.0 * knee);
    let contrib = (soft * soft) / (4.0 * knee + 1e-5);
    let factor = max(contrib, brightness - threshold) / max(brightness, 1e-4);
    let out_col = clamp(c * factor, vec3f(0.0), vec3f(32.0));
    return vec4f(out_col, 1.0);
}

@fragment
fn fs_downsample(in: VsOut) -> @location(0) vec4f {
    let boxes = downsample_boxes(in.uv, params.texel_and_threshold.xy);
    let c = boxes[0] * 0.5 + (boxes[1] + boxes[2] + boxes[3] + boxes[4]) * 0.125;
    return vec4f(clamp(c, vec3f(0.0), vec3f(32.0)), 1.0);
}

@fragment
fn fs_upsample(in: VsOut) -> @location(0) vec4f {
    let r = 1.15 * params.texel_and_threshold.xy;
    let s0 = sample_hdr(in.uv + vec2f(-r.x, -r.y));
    let s1 = sample_hdr(in.uv + vec2f(0.0, -r.y)) * 2.0;
    let s2 = sample_hdr(in.uv + vec2f(r.x, -r.y));
    let s3 = sample_hdr(in.uv + vec2f(-r.x, 0.0)) * 2.0;
    let s4 = sample_hdr(in.uv) * 4.0;
    let s5 = sample_hdr(in.uv + vec2f(r.x, 0.0)) * 2.0;
    let s6 = sample_hdr(in.uv + vec2f(-r.x, r.y));
    let s7 = sample_hdr(in.uv + vec2f(0.0, r.y)) * 2.0;
    let s8 = sample_hdr(in.uv + vec2f(r.x, r.y));
    let tent = (s0 + s1 + s2 + s3 + s4 + s5 + s6 + s7 + s8) * (1.0 / 16.0);
    return vec4f(tent * params.tuning.x, 1.0);
}

fn agx_contrast(x: vec3f) -> vec3f {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2
        - 40.14 * x4 * x
        + 31.96 * x4
        - 6.868 * x2 * x
        + 0.4298 * x2
        + 0.1191 * x
        - 0.00232;
}

fn safe_pow(x: vec3f, p: f32) -> vec3f {
    return select(vec3f(0.0), pow(max(x, vec3f(1e-6)), vec3f(p)), x > vec3f(0.0));
}

@fragment
fn fs_tonemap(in: VsOut) -> @location(0) vec4f {
    let hdr = max(textureSample(src_tex, lin_sampler, in.uv).rgb, vec3f(0.0));
    let bloom = max(textureSample(bloom_tex, lin_sampler, in.uv).rgb, vec3f(0.0));
    var color = hdr + bloom * params.tuning.x;

    let d = in.uv - vec2f(0.5);
    color *= max(0.0, 1.0 - params.tuning.z * dot(d, d));
    color *= params.tuning.y;

    let agx_in = mat3x3f(
        vec3f(0.842479062253094, 0.0423282422610123, 0.0423756549057051),
        vec3f(0.0784335999999992, 0.878468636469772, 0.0784336),
        vec3f(0.0792237451477643, 0.0791661274605434, 0.879142973793104),
    );
    let agx_out = mat3x3f(
        vec3f(1.19687900512017, -0.0528968517574562, -0.0529716355144438),
        vec3f(-0.0980208811401368, 1.15190312990417, -0.0980434501171241),
        vec3f(-0.0990297440797205, -0.0989611768448433, 1.15107367264116),
    );

    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var val = agx_in * max(color, vec3f(0.0));
    val = clamp(log2(max(val, vec3f(1e-10))), vec3f(min_ev), vec3f(max_ev));
    val = (val - min_ev) / (max_ev - min_ev);
    val = max(agx_contrast(val), vec3f(0.0));

    // NMS Punchy look
    val = safe_pow(val, 1.06);
    let l = dot(val, vec3f(0.2126, 0.7152, 0.0722));
    val = clamp(vec3f(l) + (val - vec3f(l)) * 1.14, vec3f(0.0), vec3f(1.0));
    val = clamp(agx_out * val, vec3f(0.0), vec3f(1.0));

    if params.tuning.w < 0.5 {
        val = safe_pow(val, 2.2);
    }
    return vec4f(val, 1.0);
}
