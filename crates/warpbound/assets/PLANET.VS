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

    layout(location=0) in vec3 aPos;
    layout(location=1) in vec3 aNorm;








    layout(location=0) out vec3 vObjPos;
    layout(location=1) out vec3 vWorldNorm;
    layout(location=2) out vec3 vViewDir;

    void main() {
      float c = cos(uSpin);
      float s = sin(uSpin);
      vec3 rotPos = vec3(aPos.x * c + aPos.z * s, aPos.y, -aPos.x * s + aPos.z * c);
      vec3 rotNorm = normalize(vec3(aNorm.x * c + aNorm.z * s, aNorm.y, -aNorm.x * s + aNorm.z * c));
      // objX.x is the atmosphere effect selector in PLANET.FS. Rebuild the
      // right axis from the two unit axes shared with the ring draw.
      mat3 axes = mat3(cross(uObjUp, uObjFwd), uObjUp, uObjFwd);
      vec3 worldPos = uObjPos + (axes * rotPos) * uRadius;
      vec3 rel = worldPos - uCamPos;
      vec3 viewPos = vec3(dot(rel, uCamRight), dot(rel, uCamUp), dot(rel, uCamFwd));
      vObjPos = aPos;
      vWorldNorm = axes * rotNorm;
      vViewDir = normalize(uCamPos - worldPos);
      gl_Position = uProj * vec4(viewPos, 1.0);
    }
