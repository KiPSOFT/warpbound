struct SkyBakeUniform {
    gas_mode: vec4f,
    core_tilt: vec4f,
    face_seed: vec4f,
}

struct VsOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}

@group(0) @binding(0) var<uniform> u: SkyBakeUniform;

@vertex
fn vs_bake(@builtin(vertex_index) vid: u32) -> VsOut {
    var out: VsOut;
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    out.pos = vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2f(x, y);
    return out;
}

fn cube_dir(uv: vec2f, face: u32) -> vec3f {
    let sc = 2.0 * uv.x - 1.0;
    let tc = 1.0 - 2.0 * uv.y;
    switch face {
        case 0u: { return normalize(vec3f( 1.0,  tc, -sc)); }
        case 1u: { return normalize(vec3f(-1.0,  tc,  sc)); }
        case 2u: { return normalize(vec3f( sc,  1.0, -tc)); }
        case 3u: { return normalize(vec3f( sc, -1.0,  tc)); }
        case 4u: { return normalize(vec3f( sc,  tc,  1.0)); }
        default: { return normalize(vec3f(-sc,  tc, -1.0)); }
    }
}

fn hash4(p_in: vec4f) -> vec4f {
    var p = fract(p_in * 0.1031);
    p *= p + 33.33;
    return fract(p * (p + p));
}

fn fog(p: vec3f) -> f32 {
    let cell = floor(p);
    var t = fract(p);
    t = t * t * (3.0 - 2.0 * t);
    let corners = dot(cell, vec3f(1.0, 57.0, 113.0)) + vec4f(0.0, 1.0, 57.0, 58.0);
    let h = mix(hash4(corners), hash4(corners + 113.0), t.z);
    let row = mix(h.xz, h.yw, t.x);
    return mix(row.x, row.y, t.y);
}

fn cloud(p_in: vec3f) -> f32 {
    var p = p_in;
    var f = 0.0;
    var a = 0.49;
    for (var i = 0; i < 6; i++) {
        f += a * fog(p);
        p = p.yzx * 2.13 + vec3f(8.1, 2.7, 4.3);
        a *= 0.53;
    }
    return f;
}

@fragment
fn fs_bake(in: VsOut) -> @location(0) vec4f {
    let face = u32(u.face_seed.x + 0.5);
    let ray = cube_dir(in.uv, face);
    let seed = u.face_seed.y;
    let c = cos(u.core_tilt.w);
    let s = sin(u.core_tilt.w);
    let d = vec3f(c * ray.x + s * ray.y, c * ray.y - s * ray.x, ray.z);
    let shift = 19.0 * fract(seed * vec3f(0.127, 0.071, 0.349));
    let is_dense = u.gas_mode.w > 0.5;
    let gas_col = u.gas_mode.xyz;
    let core_col = u.core_tilt.xyz;

    var rgb = vec3f(0.014, 0.020, 0.044) + gas_col * 0.032 + core_col * 0.018;
    let p = d * 3.1 + shift;
    let curl = cloud(p) - 0.5;
    let latitude = d.y + 0.56 * curl + 0.13 * d.z;
    let belt = select(
        max(exp(-8.5 * latitude * latitude), 0.10),
        max(exp(-5.5 * latitude * latitude), 0.24),
        is_dense,
    );
    let q = p * 2.6 + vec3f(curl * 2.4, curl * 3.8, 0.0);
    let gas = cloud(q);
    let dust = cloud(q * 2.3 + vec3f(gas * 2.6));
    let ridge = latitude + 0.32 * (gas - 0.5) + 0.15 * (dust - 0.5);
    let filament = exp(-52.0 * ridge * ridge);
    let knots = smoothstep(0.38, 0.81, gas * 0.7 + dust * 0.3);
    let lane = exp(-195.0 * ridge * ridge);
    let veil = smoothstep(0.29, 0.76, dust);
    var neb = gas_col * (0.08 + 0.66 * belt) * (0.13 + knots)
            + core_col * belt * (0.12 + 0.74 * knots) * (0.24 + veil)
            + mix(core_col, vec3f(0.58, 0.78, 1.0), 0.45) * belt * filament * 0.54
            + vec3f(0.58, 0.78, 1.0) * belt * knots * knots * 0.36;
    neb *= 1.0 - 0.87 * lane * (1.0 - 0.42 * veil);
    neb *= 0.72 + 0.38 * veil;
    if !is_dense {
        neb *= 0.66;
    }
    rgb += neb;
    return vec4f(rgb, 1.0);
}
