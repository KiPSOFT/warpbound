// Coordinates are in logical pixels, positive Y down like the cockpit canvas.
struct Hud {
    @builtin(position) position: vec4f,
    @location(0) pixel: vec2f,
    @location(1) tip: vec2f,
    @location(2) scale: f32,
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) params: vec4f,
              @location(1) scale: f32) -> Hud {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let p = corner * 56.0;
    return Hud(vec4f(p * params.xy, 0.0, 1.0), p, params.zw, scale);
}

fn stroke(p: vec2f, half_size: vec2f, scale: f32) -> f32 {
    let coverage = saturate((half_size - abs(p)) * scale + 0.5);
    return coverage.x * coverage.y;
}

@fragment fn fs(v: Hud) -> @location(0) vec4f {
    let p = v.pixel;
    let horizontal = stroke(vec2f(abs(p.x)-8.0,p.y),vec2f(4.0,0.6),v.scale);
    let vertical = stroke(p+vec2f(0.0,7.0),vec2f(0.6,3.0),v.scale);
    let amber = 0.55 * max(horizontal,vertical);
    var teal = 0.0;
    if max(abs(v.tip.x),abs(v.tip.y)) > 0.68 {
        let axis = normalize(v.tip);
        let half_len = length(v.tip)*0.5;
        let local = vec2f(dot(p,axis)-half_len,dot(p,vec2f(-axis.y,axis.x)));
        let line = 0.5 * stroke(local,vec2f(half_len,0.6),v.scale);
        let ring = 0.5 * saturate((0.6-abs(length(p-v.tip)-3.5))*v.scale+0.5);
        teal = line + ring*(1.0-line);
    }
    // Canvas composites in sRGB. Convert the result for the sRGB surface.
    let rgb = (vec3f(242,166,73)*amber*(1.0-teal)+vec3f(79,209,197)*teal)/255.0;
    let linear = select(rgb/12.92,pow((rgb+0.055)/1.055,vec3f(2.4)),rgb>vec3f(0.04045));
    return vec4f(linear,teal+amber*(1.0-teal));
}
