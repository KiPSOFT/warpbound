#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
  vec4 envGas, envCore, envSun;
};
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNorm;
layout(location=2) in vec4 aColor;
layout(location=0) out vec3 normal;
layout(location=1) out vec3 viewDir;
layout(location=2) out vec4 color;

mat3 yaw(float a) {
    return mat3(cos(a),0,-sin(a), 0,1,0, sin(a),0,cos(a));
}
mat3 swing(float a) {
    return mat3(1,0,0, 0,cos(a),-sin(a), 0,sin(a),cos(a));
}
void main() {
    // scripts/crew.py stores rigid joint and material together in alpha.
    int joint=int(aColor.a+0.01);
    color=vec4(aColor.rgb,fract(aColor.a+0.001));
    if (abs(color.a-0.1)<0.02) {
        if (upSpin.w>2.5) color.rgb=vec3(0.35,0.63,1);
        else if (upSpin.w>1.5) color.rgb=vec3(1,0.72,0.08);
        else if (upSpin.w>0.5) color.rgb=vec3(0.06,0.83,0.76);
    }
    float side=joint>=7 ? 1.0 : -1.0;
    int part=joint>=7 ? joint-5 : joint;
    float stride=objY.y, idle=objY.z;
    vec3 shift=vec3(objZ.z,objY.x-0.91,0);
    mat3 rot=yaw(-stride*0.085);
    vec3 p;
    if (part==0) {
        p=shift+rot*aPos;
    } else if (part==1) {
        rot=yaw(-0.42*idle)*swing(-0.36*idle);
        vec3 neck=vec3(0,1.48,0);
        p=shift+neck+rot*(aPos-neck);
    } else if (part<=4) {
        vec3 foot=side<0 ? light.xyz : tint.xyz;
        float x=side*0.101;
        if (part==4) {
            rot=yaw(side<0 ? objZ.x : objZ.y);
            p=foot+rot*(aPos-vec3(x,0.095,0));
        } else {
            // Solve the knee in the forward plane of the hip-to-ankle axis.
            vec3 hip=vec3(x+shift.x,objY.x,0);
            float len=distance(foot,hip);
            vec3 axis=(foot-hip)/len;
            vec3 bend=normalize(vec3(0,0,1)-axis*axis.z);
            float k=(0.445*0.445-0.435*0.435+len*len)/(2.0*len);
            vec3 knee=hip+axis*k+bend*sqrt(max(0.0,0.445*0.445-k*k));
            vec3 a=part==2 ? hip : knee;
            vec3 b=part==2 ? knee : foot;
            vec3 up=normalize(a-b);
            vec3 across=normalize(cross(up,vec3(0,0,1)));
            rot=mat3(across,up,cross(across,up));
            float h=part==2 ? (aPos.y-0.91)/0.445 : (aPos.y-0.465)/0.37;
            p=a+rot*vec3(aPos.x-x,h*distance(a,b),aPos.z);
        }
    } else {
        vec3 shoulder=vec3(side*0.239,1.39,0);
        vec3 origin=shift+rot*shoulder;
        float check=side<0 ? idle : 0.0;
        rot=rot*swing(side*stride*0.34-0.09+0.49*check);
        if (part==6) {
            origin+=rot*vec3(0,-0.28,0);
            shoulder.y-=0.28;
            rot=rot*yaw(0.63*check)*swing(0.24+1.16*check);
        }
        p=origin+rot*(aPos-shoulder);
    }
    vec3 f=objX.xyz;
    mat3 basis=mat3(vec3(f.z,0,-f.x),vec3(0,1,0),f);
    vec3 rel=centerRadius.xyz+basis*p;
    normal=basis*rot*aNorm;
    viewDir=-rel;
    gl_Position=uProj*vec4(dot(rel,rightTime.xyz),dot(rel,upSpin.xyz),dot(rel,forwardType.xyz),1);
}
