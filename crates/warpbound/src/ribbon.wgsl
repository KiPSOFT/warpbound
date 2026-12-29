struct RibbonCam {
    proj: mat4x4f,
    right_time: vec4f,
    up: vec4f,
    forward: vec4f,
}

@group(0) @binding(0) var<uniform> cam: RibbonCam;

struct VsIn {
    @location(0) rel_pos: vec3f,
    @location(1) uv: vec2f,
    @location(2) color: vec4f,
}

struct VsOut {
    @builtin(position) clip_pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
}

@vertex
fn vs_ribbon(in: VsIn) -> VsOut {
    let view_pos = vec3f(
        dot(in.rel_pos, cam.right_time.xyz),
        dot(in.rel_pos, cam.up.xyz),
        dot(in.rel_pos, cam.forward.xyz),
    );
    var out: VsOut;
    out.clip_pos = cam.proj * vec4f(view_pos, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    return out;
}

@fragment
fn fs_ribbon(in: VsOut) -> @location(0) vec4f {
    let u = clamp(in.uv.x, 0.0, 1.0);
    let v = in.uv.y;
    let edge = 1.0 - smoothstep(0.58, 1.0, abs(v));
    let core = exp(-v * v * 18.0) * edge;
    let aura = exp(-v * v * 3.2) * edge;
    let head = smoothstep(0.0, 0.04, u);
    let tail = pow(max(1.0 - u, 0.0), 1.55);
    let flow = 0.90 + 0.10 * sin(u * 26.0 - cam.right_time.w * 15.0);
    let hot = mix(in.color.rgb, vec3f(1.0, 0.99, 0.97), 0.80) * core * 2.25;
    let glow = in.color.rgb * aura * 1.12 * flow;
    let col = (hot + glow) * head * tail * in.color.a;
    return vec4f(col, 1.0);
}
