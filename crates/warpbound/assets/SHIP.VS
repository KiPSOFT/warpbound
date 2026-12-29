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
    layout(location=2) in vec4 aColor;










    layout(location=0) out vec3 vLocalPos;
    layout(location=1) out vec3 vLocalNorm;
    layout(location=2) out vec3 vWorldNorm;
    layout(location=3) out vec3 vViewDir;
    layout(location=4) out vec4 vColor;

    void main() {
      vec3 worldOffset = (uObjRight * aPos.x + uObjUp * aPos.y + uObjFwd * aPos.z) * uScale;
      vec3 worldPos = uObjPos + worldOffset;
      vec3 worldNorm = normalize(uObjRight * aNorm.x + uObjUp * aNorm.y + uObjFwd * aNorm.z);
      vec3 rel = worldPos - uCamPos;
      vec3 viewPos = vec3(dot(rel, uCamRight), dot(rel, uCamUp), dot(rel, uCamFwd));
      vLocalPos = aPos;
      vLocalNorm = normalize(aNorm);
      vWorldNorm = worldNorm;
      vViewDir = normalize(uCamPos - worldPos);
      vColor = aColor;
      gl_Position = uProj * vec4(viewPos, 1.0);
    }
