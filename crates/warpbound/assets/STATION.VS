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
    layout(location=2) in vec4 aColor; // rgb = base hull/glow color, a = material code: 0.0=hull, 0.25=windowed hull, 0.95=emissive glow








    layout(location=0) out vec3 vLocalPos;
    layout(location=1) out vec3 vLocalNorm;
    layout(location=2) out vec3 vWorldNorm;
    layout(location=3) out vec3 vViewDir;
    layout(location=4) out vec4 vColor;

    void main() {
      float c = cos(uSpin);
      float s = sin(uSpin);
      // Hero 3/4 tilt so players see full top & side architectural detail as they approach
      float tilt = uRingColor.x > 0.5 ? 0.0 : -0.49;
      float ct = cos(tilt), st = sin(tilt);
      vec3 p = vec3(aPos.x * c + aPos.z * s, aPos.y, -aPos.x * s + aPos.z * c);
      vec3 n = vec3(aNorm.x * c + aNorm.z * s, aNorm.y, -aNorm.x * s + aNorm.z * c);
      p = vec3(p.x, p.y * ct - p.z * st, p.y * st + p.z * ct);
      n = normalize(vec3(n.x, n.y * ct - n.z * st, n.y * st + n.z * ct));

      vec3 worldPos = uObjPos + p * uRadius;
      vec3 rel = worldPos - uCamPos;
      vec3 viewPos = vec3(dot(rel, uCamRight), dot(rel, uCamUp), dot(rel, uCamFwd));
      vLocalPos = aPos;
      vLocalNorm = normalize(aNorm);
      vWorldNorm = n;
      vViewDir = normalize(uCamPos - worldPos);
      vColor = aColor;
      gl_Position = uProj * vec4(viewPos, 1.0);
    }
