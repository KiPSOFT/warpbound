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

layout(location=0) in vec3 aPos;

layout(location=0) out vec2 vUv;
layout(location=1) out vec2 vExtra;

void main() {
  int kind = uVfxKind;
  vec3 worldPos;
  vec2 extra = vec2(0.0);

  if (kind == 0 || kind == 2 || kind == 5) {
    // Axis-locked camera-facing volumetric beam (engine plume or spark streak)
    vec3 axisVec = uObjX;
    float segLen = length(axisVec);
    vec3 dir = axisVec / max(segLen, 0.0001);
    float u = aPos.y * 0.5 + 0.5;
    vec3 mid = uObjPos + axisVec * 0.5;
    vec3 toCam = normalize(-mid);
    vec3 side = cross(dir, toCam);
    float sideLen = length(side);
    side = sideLen > 0.001 ? (side / sideLen) : uCamRight;
    extra.x = abs(dot(dir, toCam));
    worldPos = uObjPos + dir * (segLen * u) + side * (aPos.x * uRadius);
    vUv = vec2(aPos.x, u);
  } else {
    // Camera-facing billboard (nozzle glow or volumetric smoke cloud)
    worldPos = uObjPos + (uCamRight * aPos.x + uCamUp * aPos.y) * uRadius;
    vUv = aPos.xy;
  }

  vec3 viewPos = vec3(dot(worldPos, uCamRight), dot(worldPos, uCamUp), dot(worldPos, uCamFwd));
  vExtra = extra;
  gl_Position = uProj * vec4(viewPos, 1.0);
}
