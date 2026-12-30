struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) local: vec2f,
    @location(1) light: f32,
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) rect: vec4f,
              @location(1) brightness: f32) -> Vertex {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    return Vertex(vec4f(rect.xy + corner * rect.zw, 0.999998, 1.0), corner, brightness);
}

@fragment fn fs(v: Vertex) -> @location(0) vec4f {
    let d = dot(v.local, v.local);
    let boost = 1.0 + 2.4 * smoothstep(0.68, 1.0, v.light);
    let light = (exp(-12.0*d) + 0.12*exp(-4.0*d)) * v.light * boost;
    return vec4f(mix(vec3f(0.46,0.72,1.0), vec3f(1.0,0.91,0.77), v.light) * light, 1.0);
}
