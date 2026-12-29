#version 450
layout(location=0) in vec3 normal;
layout(location=1) in vec3 viewDir;
layout(location=2) in vec4 color;
layout(location=0) out vec4 result;

void main() {
    vec3 n=normalize(normal), v=normalize(viewDir);
    float rim=pow(1.0-clamp(dot(n,v),0.0,1.0),2.6);
    float key=max(0.0,dot(n,normalize(vec3(-0.4,0.8,-0.45))));
    vec3 col=color.rgb*(0.62+0.52*key)+vec3(0.24,0.44,0.62)*rim;
    if (color.a>0.35) col=color.rgb;
    else if (color.a>0.25) {
        vec3 r=reflect(-v,n);
        col=color.rgb+vec3(0.16,0.60,0.88)*(rim*1.25+0.63*smoothstep(0.1,0.8,r.y));
        col+=vec3(0.62,0.86,1.0)*smoothstep(0.92,1.0,1.0-abs(r.y-0.37));
    } else if (color.a>0.15) col=mix(col,color.rgb,0.85);
    result=vec4(pow(max(col,vec3(0)),vec3(2.2)),1);
}
