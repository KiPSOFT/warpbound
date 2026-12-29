#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
  vec4 envGas, envCore, envSun;
};
#define uCamPos vec3(0.0)
#define uCamRight rightTime.xyz
#define uCamUp upSpin.xyz
#define uCamFwd forwardType.xyz
#define uTime rightTime.w
#define uSpin upSpin.w
#define uPlanetType int(forwardType.w)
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
    layout(location=1) in vec3 vWorldPos;

    void shade() {
      float r = length(vLocalPos.xz);
      float t = clamp((r - 1.38) / (2.25 - 1.38), 0.0, 1.0);
      float phi = atan(vLocalPos.z, vLocalPos.x);

      // Analytic fwidth filtering eliminates moire shimmering at grazing angles / far distance
      float fw = clamp(fwidth(t) * 14.0, 0.0, 1.0);
      float fwMicro = clamp(fwidth(t) * 65.0, 0.0, 1.0);
      float fineBands = 0.55 + 0.45 * sin(t * 44.0) * cos(t * 19.0);
      float microRinglets = 0.5 + 0.5 * sin(t * 185.0 + sin(t * 47.0) * 1.6);
      float keplerClump = 0.5 + 0.5 * sin(phi * 16.0 + t * 92.0 + uTime * 0.04) * cos(phi * 9.0 - t * 53.0);
      float microDetail = mix(mix(microRinglets, keplerClump, 0.42), 0.52, fwMicro);
      float bands = mix(fineBands, 0.55, fw);
      float gapWidth = mix(0.03, 0.01, fw);
      float cassini = mix(smoothstep(gapWidth, 0.08, abs(t - 0.58)), 0.85, fw * 0.65);
      float enckeWidth = mix(0.012, 0.004, fw);
      float encke = mix(smoothstep(enckeWidth, 0.032, abs(t - 0.84)), 0.92, fw * 0.70);
      float gap = cassini * encke;
      float edgeFade = smoothstep(0.01, 0.14, t) * smoothstep(0.99, 0.84, t);
      float alpha = edgeFade * gap * (0.26 + bands * 0.34 + microDetail * 0.14);
      if (alpha < 0.004) discard;

      vec3 rel = vWorldPos - uObjPos;
      vec3 sun = normalize(uSunDir);
      float proj = dot(rel, sun);
      float shadow = 1.0;
      if (proj < 0.0) {
        vec3 perp = rel - sun * proj;
        float d = length(perp) / uRadius;
        shadow = smoothstep(0.95, 1.08, d);
      }

      float mie = pow(max(0.0, dot(normalize(vWorldPos), sun)), 5.0) * shadow * 0.24;
      float planetshine = (1.0 - shadow) * 0.06 * smoothstep(2.2, 1.38, r);
      vec3 col = uRingColor * (0.22 + 0.78 * shadow + planetshine) * (0.72 + bands * 0.28 + microDetail * 0.16)
               + mix(uRingColor, envSun.rgb, 0.55) * mie * (0.65 + 0.55 * microDetail);
      result = vec4(col, alpha);
    }

void main(){
  shade();
  result.rgb = min(pow(max(result.rgb,vec3(0.0)),vec3(2.2)),vec3(0.86));
}
