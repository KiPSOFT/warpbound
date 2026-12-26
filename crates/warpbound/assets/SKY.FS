#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
};
layout(location=0) in vec3 direction;
layout(location=0) out vec4 result;

// Vectorised lattice noise. Sample directions in 3D to avoid polar seams.
vec4 hash4(vec4 p) {
    p = fract(p * 0.1031);
    p *= p + 33.33;
    return fract(p * (p + p));
}
float fog(vec3 p) {
    vec3 cell = floor(p);
    vec3 t = fract(p);
    t = t*t*(3.0-2.0*t);
    vec4 corners = dot(cell,vec3(1,57,113)) + vec4(0,1,57,58);
    vec4 h = mix(hash4(corners),hash4(corners+113.0),t.z);
    vec2 row = mix(h.xz,h.yw,t.x);
    return mix(row.x,row.y,t.y);
}
float cloud(vec3 p) {
    float f = 0.0;
    float a = 0.49;
    for (int i=0; i<6; i++) {
        f += a * fog(p);
        p = p.yzx * 2.13 + vec3(8.1,2.7,4.3);
        a *= 0.53;
    }
    return f;
}
void main() {
    vec3 ray = normalize(direction);
    float seed = forwardType.w;
    float c = cos(upSpin.w), s = sin(upSpin.w);
    vec3 d = vec3(c*ray.x+s*ray.y,c*ray.y-s*ray.x,ray.z);
    vec3 shift = 19.0*fract(seed*vec3(0.127,0.071,0.349));
    int mode = int(objX.x);
    vec3 rgb = vec3(0.021,0.028,0.062);
    float belt = 0.18;
    if (mode == 1) {
        vec3 p = d*3.1 + shift;
        float curl = cloud(p) - 0.5;
        float latitude = d.y + 0.56*curl + 0.13*d.z;
        belt = exp(-10.0*latitude*latitude);
        vec3 q = p*2.6 + vec3(curl*2.4,curl*3.8,0.0);
        float gas = cloud(q);
        float dust = cloud(q*2.3 + vec3(gas*2.6));
        float ridge = latitude + 0.32*(gas-0.5) + 0.15*(dust-0.5);
        float knots = smoothstep(0.38,0.81,gas*0.7+dust*0.3);
        float lane = exp(-195.0*ridge*ridge);
        float veil = smoothstep(0.29,0.76,dust);
        rgb += light.rgb * (0.08+0.66*belt) * (0.13+knots);
        rgb += tint.rgb * belt * (0.12+0.74*knots) * (0.24+veil);
        rgb += vec3(0.58,0.78,1.0) * belt * knots*knots * 0.36;
        rgb *= 1.0 - 0.87*lane*(1.0-0.42*veil);
        rgb *= 0.72 + 0.38*veil;
    } else if (mode == 3) {
        // Project the anti-stellar vector onto the observer's sky. An end-on
        // tail foreshortens to the coma rather than flipping across the head.
        vec3 head = objY.xyz;
        vec3 away = objZ.xyz;
        vec3 projected = away - head*dot(away,head);
        float extent = length(projected);
        vec3 along = projected/max(extent,0.0001);
        float x = dot(ray,along);
        float y = dot(ray,cross(head,along));
        float r = length(ray-head);
        float u = max(0.0,x)/max(extent,.04);
        float ion = exp(-abs(y)/(0.002+0.015*u));
        float dust = exp(-abs(y+0.21*x*x)/(0.004+0.09*u));
        float fade = smoothstep(-0.003,0.01,x)*exp(-u*(objX.z>0.5?3.6:5.3))*smoothstep(0.4,0.94,dot(ray,head));
        rgb += (vec3(0.24,0.62,1.0)*ion + vec3(0.83,0.72,0.51)*dust)*fade*smoothstep(.01,.1,extent)*(objX.z>0.5?1.65:1.0);
        rgb += vec3(0.54,0.96,1.0)*(1.6*exp(-r*250.0)+0.42*exp(-r*36.0));
    }
    // A short, distant reflected meteoroid stream (cosmetic, no collision).
    // All pilots use the synchronized event clock instead of their own launch time.
    if (mode == 4 && objX.y >= 0.0) {
        vec3 radiant=normalize(vec3(sin(seed),.37,cos(seed)));
        vec3 axis=normalize(cross(vec3(.12,1.0,.22),radiant));
        vec3 acrossAxis=cross(radiant,axis);
        for (int i=0;i<16;i++) {
            float k=float(i), phase=fract(objX.y*.20+k*.61803);
            float spread=.38*sin(k*2.39996);
            vec3 head=normalize(radiant+axis*(phase-.5)*.92+acrossAxis*spread);
            vec3 drift=normalize(axis-head*dot(axis,head));
            float along=dot(ray-head,drift), across=dot(ray-head,cross(head,drift));
            float band=exp(-abs(across)*390.0)*smoothstep(-.058,-.002,along)
                *(1.0-smoothstep(.001,.006,along))*smoothstep(.85,.995,dot(ray,head));
            float tip=exp(-length(ray-head)*270.0);
            float flash=pow(sin(phase*3.14159),1.3);
            rgb += vec3(.56,.67,.78)*(band*.82+tip*1.2)*flash;
        }
    }
    // Compress bright knots so instrument labels remain readable.
    rgb /= 1.0 + 0.48*max(rgb.r,max(rgb.g,rgb.b));

    // A sparse second layer of distant stars, fixed in the same sky as the gas.
    vec3 grid = ray*96.0 + shift;
    vec4 randoms = hash4(dot(floor(grid),vec3(1,241,583)) + vec4(0,17,39,97));
    vec3 delta = fract(grid) - (0.26 + 0.48*randoms.xyz);
    float width = clamp(length(fwidth(grid))*0.42,0.054,0.19);
    float star = exp(-dot(delta,delta)/(width*width));
    float intensity = smoothstep(0.73,1.0,randoms.w) * (0.17 + belt*0.65);
    vec3 sparkle = mix(vec3(0.43,0.69,1.0),vec3(1.0,0.84,0.62),randoms.y);
    result = vec4(pow(rgb,vec3(2.2)) + sparkle*star*intensity,0.0);
}
