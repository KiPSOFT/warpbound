#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
};
#define uCamPos vec3(0.0)
#define uCamRight rightTime.xyz
#define uCamUp upSpin.xyz
#define uCamFwd forwardType.xyz
#define uTime rightTime.w
#define uSpin upSpin.w
#define uConstruction (abs(forwardType.w - 1.0) < 0.5 || forwardType.w > 2.5)
#define uKragor (forwardType.w > 1.5)
#define uObjPos centerRadius.xyz
#define uRadius centerRadius.w
#define uScale centerRadius.w
#define uSunDir light.xyz
#define uStarColor tint.xyz
#define uRingColor tint.xyz
#define uObjRight objX.xyz
#define uObjUp objY.xyz
#define uObjFwd objZ.xyz
layout(location=0) out vec4 result;
layout(set=0,binding=1) uniform texture2D hull;
layout(set=0,binding=2) uniform sampler texSampler;



    layout(location=0) in vec3 vLocalPos;
    layout(location=1) in vec3 vLocalNorm;
    layout(location=2) in vec3 vWorldNorm;
    layout(location=3) in vec3 vViewDir;
    layout(location=4) in vec4 vColor;

    float hash2(vec2 p) {
      return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
    }

    float luma(vec3 c) {
      return dot(c, vec3(0.299, 0.587, 0.114));
    }

    void shade() {
      vec3 n = normalize(vWorldNorm);
      vec3 l = normalize(uSunDir);
      vec3 v = normalize(vViewDir);
      // Smooth 3D Triplanar Metallic Hull Plating Texture + Micro-Bump Relief!
      vec3 an = abs(normalize(vLocalNorm));
      vec3 blend = pow(an, vec3(4.0));
      blend /= (blend.x + blend.y + blend.z + 0.0001);
      float tileScale = 1.85;
      vec2 uvX = vLocalPos.zy * tileScale;
      vec2 uvY = vLocalPos.xz * tileScale;
      vec2 uvZ = vLocalPos.xy * tileScale;
      vec3 tx = texture(sampler2D(hull,texSampler), uvX).rgb;
      vec3 ty = texture(sampler2D(hull,texSampler), uvY).rgb;
      vec3 tz = texture(sampler2D(hull,texSampler), uvZ).rgb;
      vec3 texCol = tx * blend.x + ty * blend.y + tz * blend.z;

      vec2 domUV = an.y > 0.58 ? uvY : (an.x > an.z ? uvX : uvZ);
      float eps = 0.0028;
      float h0 = luma(texture(sampler2D(hull,texSampler), domUV).rgb);
      float hx = luma(texture(sampler2D(hull,texSampler), domUV + vec2(eps, 0.0)).rgb);
      float hy = luma(texture(sampler2D(hull,texSampler), domUV + vec2(0.0, eps)).rgb);

      float matCode = vColor.a;

      // Glowing emissive elements (shuttlebay forcefields, molten smelters, subspace dishes, docking beacons)
      if (matCode > 0.7) {
        float ndv = max(0.0, dot(n, v));
        float grid = 0.86 + 0.14 * smoothstep(-0.4, 0.7, sin(vLocalPos.x * 75.0 + vLocalPos.z * 75.0));
        vec3 core = mix(vColor.rgb * 0.78, vec3(0.92, 0.98, 1.0), pow(ndv, 2.0) * 0.42);
        result = vec4(core * grid * 1.08, 1.0);
        return;
      }

      // Glossy smoked-glass observation domes / skylights (matCode ~ 0.5)
      if (matCode > 0.4 && matCode <= 0.65) {
        float ndv = max(0.0, dot(n, v));
        float fresnel = pow(1.0 - ndv, 2.8);
        vec3 halfVec = normalize(l + v);
        float specSun = pow(max(0.0, dot(n, halfVec)), 120.0) * 1.45;
        vec3 glassCol = vec3(0.03, 0.05, 0.08) + vec3(0.45, 0.62, 0.80) * fresnel * 0.70 + vec3(0.95, 0.98, 1.0) * specSun;
        result = vec4(glassCol, 1.0);
        return;
      }

      vec3 bumpN = normalize(n + vec3(h0 - hx, h0 - hy, 0.0) * 0.72);

      float texLuma = luma(texCol);
      vec3 detailTint = mix(vec3(1.0), texCol * 1.34, 0.78);
      vec3 hullAlbedo = vColor.rgb * detailTint;

      // Crisp Architectural Viewport Windows on vertical hull walls (matCode ~ 0.25)
      float winMask = 0.0;
      if (matCode > 0.15 && an.y < 0.45) {
        vec2 triUV = an.x > an.z ? vLocalPos.zy : vLocalPos.xy;
        vec2 wUV = vec2(triUV.x * 38.0, vLocalPos.y * 32.0);
        vec2 wc = floor(wUV);
        vec2 wf = fract(wUV);
        vec2 pane = 1.0 - smoothstep(vec2(0.18, 0.10), vec2(0.28, 0.18), abs(wf - 0.5));
        float inPane = pane.x * pane.y;
        float deckRow = step(0.32, hash2(vec2(0.0, wc.y * 1.7)));
        float lit = step(0.40, hash2(wc + vec2(5.1, 2.7)));
        winMask = inPane * deckRow * lit;
      }

      // Machined 3-Point Metallic Aerospace Lighting
      float keyLight = max(0.0, dot(bumpN, l));
      float fillLight = max(0.0, dot(bumpN, normalize(vec3(-0.4, 0.5, -0.7)))) * 0.24;
      float backRim = pow(1.0 - max(0.0, dot(n, v)), 3.2) * (0.04 + 0.16 * keyLight);
      vec3 halfVec = normalize(l + v);
      float specMask = clamp(texLuma * 1.30, 0.25, 1.15);
      float spec = pow(max(0.0, dot(bumpN, halfVec)), 64.0) * 0.48 * specMask * keyLight;

      float rad = length(vLocalPos.xz);
      float ao = 0.78 + 0.22 * clamp(rad * 0.65 + abs(vLocalPos.y) * 0.8, 0.0, 1.0);
      vec3 lit = hullAlbedo * (0.17 + keyLight * 0.75 + fillLight) * ao
               + vec3(0.88, 0.94, 1.0) * spec
               + vec3(0.38, 0.72, 0.96) * backRim;

      lit = lit / (lit + vec3(0.45)) * 1.32;

      vec3 winColor = vec3(1.0, 0.86, 0.56);
      vec3 finalCol = mix(lit, winColor, winMask * 0.92);
      result = vec4(finalCol, 1.0);
    }

void main(){
  // In the docking cinematic only, remove the closed low-poly pressure
  // door and any shell faces in the existing detailed hangar's flight lane.
  // Normal flight still renders the original complete station model.
  if (uRingColor.x > 0.5) {
    vec2 port = vLocalPos.xy * uScale + uRingColor.yz;
    // Cut the complete flight channel, including any terminal skin in
    // front of the nominal collar. Keep the outer octagonal frame and all
    // supports outside the passage. objX holds the shared aperture bounds.
    if (abs(port.x) < uObjRight.x && port.y > uObjRight.y && port.y < uObjRight.z) discard;
  }
  shade();
  if (uConstruction) {
    // Unfinished steel stays matte; stand-alone worksite beacons remain legible
    // at a distance and pulse in sequence around the exposed frame.
    if (vColor.a > 0.7) {
      float pulse = 0.52 + 0.48 * pow(0.5 + 0.5 * sin(uTime * 2.6 + vLocalPos.z * 5.2), 3.0);
      result.rgb = vec3(1.0, 0.49, 0.075) * (0.85 + 0.75 * pulse);
    } else {
      result.rgb = mix(result.rgb, luma(result.rgb) * vec3(1.22, 0.82, 0.47), 0.18);
    }
  }
  if (uKragor) {
    float value = luma(result.rgb);
    if (vColor.a > 0.7) {
      result.rgb = vec3(1.0, 0.12, 0.085) * (0.78 + value * 0.75);
    } else {
      result.rgb = mix(result.rgb * 0.65, value * vec3(1.08, 0.29, 0.36), 0.7);
    }
  }
  result.rgb = pow(max(result.rgb,vec3(0.0)),vec3(2.2));
}
