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

      // Analytic fwidth filtering eliminates moire shimmering at grazing angles / far distance
      float fw = clamp(fwidth(t) * 14.0, 0.0, 1.0);
      float fineBands = 0.55 + 0.45 * sin(t * 44.0) * cos(t * 19.0);
      float bands = mix(fineBands, 0.55, fw);
      float gapWidth = mix(0.03, 0.01, fw);
      float gap = mix(smoothstep(gapWidth, 0.08, abs(t - 0.58)), 0.85, fw * 0.65);
      float edgeFade = smoothstep(0.01, 0.14, t) * smoothstep(0.99, 0.84, t);
      float alpha = edgeFade * gap * (0.28 + bands * 0.44);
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

      vec3 col = uRingColor * (0.22 + 0.78 * shadow) * (0.75 + bands * 0.35);
      result = vec4(col, alpha);
    }

void main(){
  shade();
  result.rgb = pow(max(result.rgb,vec3(0.0)),vec3(2.2));
}
