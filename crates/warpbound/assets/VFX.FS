#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
  vec4 envGas, envCore, envSun;
};
#define uCamRight rightTime.xyz
#define uCamUp upSpin.xyz
#define uCamFwd forwardType.xyz
#define uTime rightTime.w
#define uSpin upSpin.w
#define uVfxKind int(forwardType.w + 0.5)
#define uObjPos centerRadius.xyz
#define uRadius centerRadius.w
#define uSunDir light.xyz
#define uTint tint.xyz
#define uObjX objX.xyz
#define uObjY objY.xyz
#define uObjZ objZ.xyz

layout(location=0) out vec4 result;

layout(location=0) in vec2 vUv;
layout(location=1) in vec2 vExtra;

float hash21(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float vnoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  float a = hash21(i);
  float b = hash21(i + vec2(1.0, 0.0));
  float c = hash21(i + vec2(0.0, 1.0));
  float d = hash21(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbm(vec2 p) {
  float v = 0.0;
  float a = 0.52;
  mat2 rot = mat2(0.80, -0.60, 0.60, 0.80);
  for (int i = 0; i < 4; i++) {
    v += a * vnoise(p);
    p = rot * p * 2.03 + vec2(13.7, 7.3);
    a *= 0.5;
  }
  return v;
}

void shade() {
  int kind = uVfxKind;

  if (kind == 0) {
    // Volumetric 3D ion/plasma engine plume (additive)
    float x = vUv.x;
    float u = vUv.y;
    float alpha = uObjY.x;
    float boost = uObjY.y;
    float seed = uSpin;
    float alignFade = 1.0 - smoothstep(0.90, 0.992, vExtra.x);

    float uc = clamp(u, 0.0, 1.0);
    float widthProfile = (0.72 + 0.28 * sin(min(uc * 6.5, 1.570796)))
      * mix(1.0, 0.16, pow(uc, 0.78));
    float sway = sin(uc * 14.0 - uTime * 22.0 + seed * 6.28318) * 0.055 * uc;
    float rx = (x - sway) / max(widthProfile, 0.06);

    float edgeKill = 1.0 - smoothstep(0.62, 1.0, abs(x));
    float outerGlow = exp(-rx * rx * 3.2) * edgeKill;
    float innerCore = exp(-rx * rx * 14.0) * edgeKill;

    float headFade = smoothstep(0.0, 0.075, uc);
    float tailFade = pow(max(1.0 - uc, 0.0), 1.55) * (1.0 - smoothstep(0.80, 1.0, uc));
    float coreFade = pow(max(1.0 - uc, 0.0), 2.15) * smoothstep(0.0, 0.055, uc);

    float flow = 0.85 + 0.15 * sin(uc * 18.0 - uTime * 24.0 + seed * 11.3)
      * cos(uc * 7.5 - uTime * 13.0 + seed * 4.1);
    float diamondPhase = fract(uc * 3.8 - uTime * (2.6 + boost * 1.8) + seed) - 0.5;
    float diamond = exp(-(diamondPhase * diamondPhase) * 26.0)
      * exp(-rx * rx * 9.0) * (1.0 - uc) * (0.28 + boost * 0.22);

    vec3 outerCol = uTint * outerGlow * headFade * tailFade * flow * (0.64 + boost * 0.24) * 1.22;
    vec3 coreCol = mix(uTint, vec3(1.0, 0.99, 0.97), 0.84)
      * (innerCore * coreFade * (1.12 + boost * 0.34) + diamond * headFade) * 1.55;
    vec3 col = (outerCol + coreCol) * alpha * alignFade;

    if (dot(col, vec3(1.0)) < 0.002) discard;
    result = vec4(col, 1.0);
    return;
  }

  if (kind == 1) {
    // Soft radial engine nozzle glow (additive)
    float d = length(vUv);
    if (d >= 1.0) discard;
    float alpha = uObjY.x;
    float boost = uObjY.y;
    float edgeKill = 1.0 - smoothstep(0.42, 1.0, d);
    float pulse = 0.93 + 0.07 * sin(uTime * 21.0 + uSpin * 7.3);
    float halo = exp(-d * d * 4.0) * edgeKill;
    float core = exp(-d * d * 18.0) * edgeKill;
    vec3 col = (uTint * halo * (0.62 + boost * 0.22) * 1.25
      + mix(uTint, vec3(1.0, 0.99, 0.96), 0.88) * core * (1.20 + boost * 0.30) * 1.60)
      * alpha * pulse;
    if (dot(col, vec3(1.0)) < 0.002) discard;
    result = vec4(col, 1.0);
    return;
  }

  if (kind == 2) {
    // Crisp glowing 3D spark streak (additive)
    float x = vUv.x;
    float u = vUv.y;
    float alpha = uObjY.x;
    float edgeKill = 1.0 - smoothstep(0.15, 1.0, abs(x));
    float core = exp(-x * x * 12.0) * edgeKill;
    float glow = exp(-x * x * 3.0) * edgeKill;
    float along = smoothstep(0.0, 0.20, u) * (1.0 - smoothstep(0.78, 1.0, u)) * (0.30 + 0.70 * u);
    vec3 col = (uTint * glow * 0.85 + vec3(1.0, 0.98, 0.90) * core * 1.40 * 1.65) * along * alpha;
    if (dot(col, vec3(1.0)) < 0.002) discard;
    result = vec4(col, 1.0);
    return;
  }

  if (kind == 7) {
    // Short, intense optical flash at the breakup origin. The hot white
    // core falls off before the broad veil; no hard transparent disc.
    float d=length(vUv);
    if (d >= 1.0) discard;
    float intensity=uObjY.x;
    float edge=1.-smoothstep(.58,1.,d);
    float core=exp(-d*d*38.)*2.4*1.45;
    float halo=exp(-d*d*7.5)*.69;
    float flare=exp(-abs(vUv.y)*56.)*exp(-abs(vUv.x)*7.)*.14;
    vec3 warm=uTint*halo+vec3(1.,.97,.91)*(core+flare);
    vec3 col=warm*intensity*edge;
    if (dot(col,vec3(1.)) < .002) discard;
    result=vec4(col,0.);
    return;
  }

  if (kind == 6) {
    // Chaotic incandescent gas and vapor, briefly visible in vacuum.
    // Turbulent contours cool from white to amber (or blue ion wisps).
    float age=uObjY.y;
    float ang=uSpin*.37+age*.54;
    vec2 ruv=mat2(cos(ang),-sin(ang),sin(ang),cos(ang))*vUv;
    vec2 seed=vec2(uSpin*2.21,uSpin*1.43);
    float n1=fbm(ruv*3.4+seed+vec2(age*.55,-age*.90));
    float n2=fbm(ruv*7.7+vec2(n1*.82,-n1*.53)-seed+vec2(age*.35,age*.41));
    float d=length(ruv*vec2(.83,1.17)+vec2((n1-.5)*.2,(n2-.5)*.23));
    if (d >= 1.0) discard;
    float irregular=exp(-d*d*4.8)*(1.-smoothstep(.48,.98,d));
    float filament=smoothstep(.28,.70,n1*.64+n2*.36+(1.-d)*.22);
    float holes=smoothstep(.30,.57,n2+(.90-d)*.29);
    float hot=exp(-d*d*12.)*smoothstep(.38,.75,n1+(.90-d)*.22)*pow(1.-age,2.0);
    vec3 outer=uTint*irregular*filament*holes*(.46+uObjY.z*.24);
    vec3 inner=mix(uTint,vec3(1.,.97,.91),.72)*hot*irregular*1.55*1.45;
    vec3 col=(outer+inner)*uObjY.x;
    if (dot(col,vec3(1.)) < .002) discard;
    result=vec4(col,0.);
    return;
  }

  if (kind == 5) {
    // Depth-tested world-space coronal plasma filament. The segment is
    // one piece of a curved magnetic loop; its phase continues across
    // neighboring pieces instead of repeated glowing beads.
    float x=vUv.x;
    float u=vUv.y;
    float f=uObjY.x;
    float phase=uObjY.y+u*uObjY.z;
    float ripple=.016*sin(phase*88.+uSpin*.70)+.010*sin(phase*177.+uSpin);
    float shifted=x-ripple;
    float thread=exp(-shifted*shifted*37.);
    float sheath=exp(-x*x*5.6)*(1.-smoothstep(.72,1.,abs(x)));
    float knot=.55+.45*sin(phase*29.-uSpin*1.80+sin(phase*83.));
    float thinning=.46+.54*vnoise(vec2(phase*95.,uSpin*0.28));
    float endBlend=.80+.20*sin(clamp(u,0.,1.)*3.14159);
    vec3 chromo=mix(vec3(.72,.17,.04),vec3(.98,.56,.25),clamp(knot,.0,1.));
    vec3 core=mix(vec3(.95,.36,.10),vec3(1.,.88,.62),clamp(knot*.80,.0,1.));
    vec3 col=(sheath*.20*chromo+thread*(.80+.48*knot)*core)*f*thinning*endBlend*1.45;
    result=vec4(col,0.);
    return;
  }

  if (kind == 4) {
    // Optical column density of tenuous dusty gas, lit from the actual
    // star. Unlike a glowing cartoon disk, the density is asymmetric
    // and diffuse, vanishing at the outer edge.
    vec2 sunV=normalize(vec2(dot(uSunDir,uCamRight),dot(uSunDir,uCamUp))+vec2(.0001));
    vec2 perp=vec2(-sunV.y,sunV.x);
    float along=dot(vUv,sunV), side=dot(vUv,perp);
    float d=length(vec2(along*.92,side*1.28));
    float grain=fbm(vUv*12.+vec2(uSpin*3.,uSpin*1.2));
    float density=exp(-d*d*4.6)*(1.-smoothstep(.46,.98,d))*(.35+.65*grain);
    float scattering=.52+.48*clamp(.5+.5*along,0.,1.);
    result=vec4(uTint*density*scattering*uObjY.x*.28,0.);
    return;
  }

  if (kind == 8) {
    // 3D HDR Navigation Strobe & Cross-Starburst Flare (additive)
    float d = length(vUv);
    if (d >= 1.0) discard;
    float intensity = uObjY.x;
    float edge = 1.0 - smoothstep(0.55, 1.0, d);
    float core = exp(-d * d * 42.0) * 2.4;
    float halo = exp(-d * d * 6.5);
    float flareH = exp(-abs(vUv.y) * 48.0) * exp(-abs(vUv.x) * 5.5) * 0.45;
    float flareV = exp(-abs(vUv.x) * 48.0) * exp(-abs(vUv.y) * 5.5) * 0.25;
    vec3 col = (uTint * halo + mix(uTint, vec3(1.0, 0.98, 0.94), 0.78) * (core + flareH + flareV))
             * intensity * edge;
    if (dot(col, vec3(1.0)) < 0.002) discard;
    result = vec4(col, 0.0);
    return;
  }

  // kind == 3: Volumetric FBM-billowed damaged ship smoke (alpha-blended)
  float d = length(vUv);
  if (d >= 1.0) discard;

  float alphaIn = uObjY.x;
  float age = uObjY.y;
  float ember = uObjY.z;

  float ang = uSpin + age * 1.15;
  float cs = cos(ang);
  float sn = sin(ang);
  vec2 ruv = vec2(vUv.x * cs - vUv.y * sn, vUv.x * sn + vUv.y * cs);
  vec2 seedOff = vec2(uSpin * 3.7, uSpin * 2.1);

  float n1 = fbm(ruv * 2.35 + seedOff + vec2(0.0, -age * 1.15));
  float n2 = fbm(ruv * 4.30 - seedOff + vec2(n1 * 0.85, age * 0.85));
  float cloud = mix(n1, n2, 0.45);

  float radial = exp(-d * d * 3.3) * (1.0 - smoothstep(0.28, 0.98, d));
  float thresh = mix(0.18, 0.44, age);
  float wisp = smoothstep(thresh, thresh + 0.54, cloud * 0.78 + (1.0 - d) * 0.48);
  float a = clamp(radial * wisp * alphaIn * 1.35, 0.0, 0.86);
  if (a < 0.004) discard;

  vec3 puffN = normalize(vec3(
    vUv.x + (n1 - 0.5) * 0.45,
    vUv.y + (n2 - 0.5) * 0.45,
    sqrt(max(0.08, 1.0 - d * d))
  ));
  vec3 sunV = normalize(vec3(
    dot(uSunDir, uCamRight),
    dot(uSunDir, uCamUp),
    dot(uSunDir, uCamFwd)
  ));
  float ndl = clamp(dot(puffN, sunV) * 0.5 + 0.5, 0.0, 1.0);

  vec3 darkSmoke = vec3(0.07, 0.08, 0.11);
  vec3 litSmoke = uTint * (0.68 + 0.32 * cloud);
  vec3 col = mix(darkSmoke, litSmoke, 0.24 + 0.76 * ndl);

  if (ember > 0.01) {
    float fire = exp(-d * d * 6.8) * smoothstep(0.32, 0.84, n2) * ember;
    vec3 fireCol = mix(
      vec3(0.96, 0.30, 0.05),
      vec3(1.0, 0.80, 0.34),
      smoothstep(0.35, 0.85, fire)
    );
    col = mix(col, fireCol * 1.65, clamp(fire * 1.35, 0.0, 0.92));
  }

  result = vec4(col, a);
}

void main() {
  shade();
  result.rgb = pow(max(result.rgb, vec3(0.0)), vec3(2.2));
}
