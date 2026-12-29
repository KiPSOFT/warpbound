#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
  vec4 envGas, envCore, envSun;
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
    int mode = int(objX.x + 0.5);
    vec3 rgb = vec3(0.014, 0.020, 0.044) + light.rgb * 0.032 + tint.rgb * 0.018;
    vec3 p = d * 3.1 + shift;
    float curl = cloud(p) - 0.5;
    float latitude = d.y + 0.56 * curl + 0.13 * d.z;
    float belt = (mode == 1)
        ? max(exp(-5.5 * latitude * latitude), 0.24)
        : max(exp(-8.5 * latitude * latitude), 0.10);
    vec3 q = p * 2.6 + vec3(curl * 2.4, curl * 3.8, 0.0);
    float gas = cloud(q);
    float dust = cloud(q * 2.3 + vec3(gas * 2.6));
    float ridge = latitude + 0.32 * (gas - 0.5) + 0.15 * (dust - 0.5);
    float filament = exp(-52.0 * ridge * ridge);
    float knots = smoothstep(0.38, 0.81, gas * 0.7 + dust * 0.3);
    float lane = exp(-195.0 * ridge * ridge);
    float veil = smoothstep(0.29, 0.76, dust);
    vec3 neb = light.rgb * (0.08 + 0.66 * belt) * (0.13 + knots)
             + tint.rgb * belt * (0.12 + 0.74 * knots) * (0.24 + veil)
             + mix(tint.rgb, vec3(0.58, 0.78, 1.0), 0.45) * belt * filament * 0.54
             + vec3(0.58, 0.78, 1.0) * belt * knots * knots * 0.36;
    neb *= 1.0 - 0.87 * lane * (1.0 - 0.42 * veil);
    neb *= 0.72 + 0.38 * veil;
    if (mode != 1) {
        neb *= 0.66;
    }
    rgb += neb;
    if (mode == 2) {
        float lat = abs(d.y + 0.18 * curl);
        float curtain = exp(-pow((lat - 0.42) * 5.2, 2.0));
        float rays = 0.45 + 0.55 * sin(atan(d.z, d.x) * 14.0 + gas * 8.0 + rightTime.w * 0.45);
        vec3 auroraCol = mix(vec3(0.12, 0.92, 0.68), vec3(0.46, 0.32, 0.98), smoothstep(0.25, 0.75, dust));
        rgb += auroraCol * curtain * rays * (0.22 + 0.28 * veil);
    }
    // Gentle highlight shoulder compression before adding HDR celestial phenomena.
    rgb /= 1.0 + 0.24 * max(rgb.r, max(rgb.g, rgb.b));
    if (mode == 3) {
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
        if (objX.z > 0.0) {
            // An actual two-tail structure. Ion filaments follow the anti-solar
            // direction; larger dust grains spread into a curved neutral fan.
            // Subtle irregular density prevents a smooth cartoon glow.
            float grain = fog(vec3(x*430.0,y*790.0,seed*.37));
            float ripple = fog(vec3(x*75.0,y*250.0,seed*.11));
            float angularScale=max(.65,objX.z);
            float uu=u/angularScale;
            float ionWidth=(.0018+.012*uu)*angularScale;
            float strandOffset=.0014*sin(x*170.0+seed)*sqrt(max(uu,.001))*angularScale;
            float spine=exp(-pow((y-strandOffset)/ionWidth,2.0));
            float thread1=exp(-pow((y-ionWidth*.64-ripple*.0018)/(ionWidth*.39+.0005),2.0));
            float thread2=exp(-pow((y+ionWidth*.87-grain*.0016)/(ionWidth*.47+.0005),2.0));
            float ion=(spine*.53+thread1*.23+thread2*.21)*(.57+.43*grain);
            float curvature=.14*x*x+.020*x;
            float fanWidth=(.003+.095*uu)*angularScale;
            float dust=exp(-pow((y+curvature)/(fanWidth),2.0))
                *(.36+.64*ripple)*(1.0-.42*smoothstep(.28,.80,grain));
            float front=smoothstep(-.002,.009,x)*smoothstep(.52,.99,dot(ray,head));
            float tail=(exp(-uu*2.5))*front*smoothstep(.014,.10,extent);
            rgb += (vec3(.32,.49,.72)*ion*2.8 + vec3(.73,.65,.52)*dust*2.10)*tail;
            // Dust coma is not a drawn disk. A compact warm nucleus and
            // diffuse neutral coma decay smoothly without neon outlines.
            float nucleus=exp(-r*420./angularScale);
            float coma=exp(-r*118./angularScale)*(.75+.25*grain);
            rgb += vec3(.91,.86,.77)*nucleus*1.70 + vec3(.52,.55,.54)*coma*1.04;
        } else {
            float ion = exp(-abs(y)/(0.002+0.015*u));
            float dust = exp(-abs(y+0.21*x*x)/(0.004+0.09*u));
            float fade = smoothstep(-0.003,0.01,x)*exp(-u*5.3)*smoothstep(0.4,0.94,dot(ray,head));
            rgb += (vec3(0.24,0.62,1.0)*ion + vec3(0.83,0.72,0.51)*dust)*fade*smoothstep(.01,.1,extent);
            rgb += vec3(0.54,0.96,1.0)*(1.6*exp(-r*250.0)+0.42*exp(-r*36.0));
        }
    }
    // A short, distant reflected meteoroid stream (cosmetic, no collision).
    // All pilots use the synchronized event clock instead of their own launch time.
    if (mode == 4 && objX.y >= 0.0) {
        vec3 radiant=normalize(vec3(sin(seed),.37,cos(seed)));
        vec3 axis=normalize(cross(vec3(.12,1.0,.22),radiant));
        vec3 acrossAxis=cross(radiant,axis);
        for (int i=0;i<24;i++) {
            float k=float(i);
            vec4 rnd=hash4(vec4(k+seed,k*13.7,k*19.1,k*2.9)+vec4(1.7,5.,13.,9.));
            float speed=.07+.25*rnd.x;
            float phase=fract(objX.y*speed+rnd.y);
            float spread=(rnd.z-.5)*.82;
            float width=(.00115+.00175*rnd.w);
            float trailLen=.018+.068*rnd.z*rnd.z;
            vec3 head=normalize(radiant+axis*(phase-.5)*1.15+acrossAxis*spread+acrossAxis*.05*sin(k*13.4+phase*5.));
            vec3 drift=normalize(axis-head*dot(axis,head)+acrossAxis*(rnd.x-.5)*.16);
            float along=dot(ray-head,drift), across=dot(ray-head,cross(head,drift));
            float tail=exp(-pow(across/width,2.0))*smoothstep(-trailLen,-.001,along)
                *(1.0-smoothstep(.001,.005,along))*smoothstep(.90,.995,dot(ray,head));
            float tip=exp(-length(ray-head)/(width*.88));
            // Brief irregular reflected glints, varied sizes and a coherent
            // velocity stream. Most particles are dim; no uniform blue dots.
            float flash=pow(max(0.,sin(phase*3.14159)),1.35)*(.46+.54*rnd.y);
            float twinkle=.70+.30*pow(.5+.5*sin(phase*21.0+k*3.9),3.0);
            vec3 neutral=mix(vec3(.69,.65,.57),vec3(.57,.65,.71),rnd.x);
            rgb += neutral*(tail*1.18+tip*1.72)*flash*twinkle;
        }
    }
    // A sparse second layer of distant stars, fixed in the same sky as the gas.
    vec3 grid = ray*96.0 + shift;
    vec4 randoms = hash4(dot(floor(grid),vec3(1,241,583)) + vec4(0,17,39,97));
    vec3 delta = fract(grid) - (0.26 + 0.48*randoms.xyz);
    float width = clamp(length(fwidth(grid))*0.42,0.054,0.19);
    float star = exp(-dot(delta,delta)/(width*width));
    float intensity = smoothstep(0.73,1.0,randoms.w) * (0.17 + belt*0.65)
                    * (1.0 + 0.65 * smoothstep(0.88, 1.0, randoms.w));
    vec3 sparkle = mix(vec3(0.43,0.69,1.0),vec3(1.0,0.84,0.62),randoms.y);
    result = vec4(pow(rgb,vec3(2.2)) + sparkle*star*intensity,0.0);
}
