#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
  vec4 envGas, envCore, envSun;
};
layout(location=0) in vec3 aPos;
layout(location=0) out vec3 direction;

void main() {
    direction = aPos;
    vec3 local = vec3(dot(aPos,rightTime.xyz),dot(aPos,upSpin.xyz),dot(aPos,forwardType.xyz));
    vec4 clip = uProj * vec4(local * centerRadius.w, 1.0);
    gl_Position = vec4(clip.xy, clip.w * 0.999998, clip.w);
}
