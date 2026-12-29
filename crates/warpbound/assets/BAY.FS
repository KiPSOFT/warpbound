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
layout(set=0,binding=3) uniform texture2D panorama;
layout(set=0,binding=1) uniform texture2D hull;
layout(set=0,binding=2) uniform sampler texSampler;




    layout(location=0) in vec3 vLocalPos;
    layout(location=1) in vec3 vLocalNorm;
    layout(location=2) in vec3 vWorldNorm;
    layout(location=3) in vec3 vViewDir;
    layout(location=4) in vec4 vColor;

void main() {
    vec3 p = vLocalPos;
    vec3 n = normalize(vLocalNorm);
    vec3 a = abs(n);
    vec2 uv = a.y > .6 ? p.xz : (a.x > .6 ? p.zy : p.xy);
    float grain = texture(sampler2D(hull,texSampler),uv*.078).r;
    vec3 port = tint.rgb;
    float code = vColor.a;
    vec3 col;
    // Reuse a bank of avionics on the sides exposed while crossing the sill.
    vec2 displayUV = vec2(fract(p.z/6.0),clamp((2.96-p.y)/3.42,0.,1.));
    vec3 display = texture(sampler2D(panorama,texSampler),vec2(.003,.36)+displayUV*vec2(.076,.102)).rgb;
    if (forwardType.w > 0.5) {
        // Pure 3D Blender hangar & windshield shading (no static photo projection)
        float downlight = .26 + .48*max(0.,n.y) + .18*abs(n.x) + .12*max(0.,-n.z);
        float pool = .5+.5*cos(p.z*.447);
        vec3 viewN = normalize(vWorldNorm);
        vec3 viewD = normalize(vViewDir);
        float spec = pow(max(0.,dot(n,normalize(vec3(.28,.94,.21)+viewD))),18.);
        float rim = pow(1.-abs(dot(viewN,viewD)),3.0);

        vec3 finish;
        if (forwardType.w > 1.5) {
            // Cockpit windshield struts: sleek dark brushed metal
            finish = vColor.rgb * (.42 + .58*grain) * (.35 + .45*max(0.,n.y) + .20*abs(n.x))
                   + vec3(.14,.18,.24)*spec + port*rim*.08;
        } else {
            // 3D Blender shuttlebay interior: arches, floor tracks, shuttles, wall bays, forcefield
            finish = vColor.rgb * (.54 + .72*grain) * downlight * (.66 + .38*pool)
                   + vec3(.34,.28,.22)*spec;
            finish += vec3(.24,.17,.10)*exp(-abs(p.y-1.2)*.42)*smoothstep(10.,18.,abs(p.x));
            finish += vec3(.20,.16,.12)*pool*grain*grain;
            finish += vec3(.06,.10,.15)*rim;
            if (code>.05 && code<.15) {
                vec2 tile = abs(fract(uv/5.5)-.5);
                finish *= 1.-.42*smoothstep(.482,.5,max(tile.x,tile.y));
                float track = abs(abs(p.x)-4.68);
                finish += port*(.32+.28*pool)*exp(-track*1.1);
                finish += vec3(.18,.16,.14)*pool*grain;
            }
            if (code > .5) {
                if (code > .65) {
                    finish = (port * (1.15 + .18*pool) + vec3(.12)) * 1.42;
                } else if (vColor.b < .3) {
                    finish = display * 1.15;
                } else {
                    finish = vColor.rgb * 1.15;
                }
            }
        }
        // Soft contact patch on the real deck as the player's hull settles.
        // It follows the active hull's footprint and fades in with descent.
        if (uSpin > 0.0 && n.y > 0.85 && abs(p.y + 8.0) < 0.3) {
            vec2 delta = (p.xz - light.xy) / (uSpin * vec2(0.86, 1.16));
            finish *= 1.0 - light.z * (1.0 - smoothstep(0.05, 1.0, dot(delta, delta)));
        }
        result = vec4(pow(max(finish,vec3(0.0)),vec3(2.2)),1.);
        return;
    }
    if (code > .5) {
        col = code>.65 ? (port*1.24+.16)*1.42 : vColor.rgb;
        if (code>.75) col *= .32+.85*pow(.5+.5*cos(p.z*.19-uTime*5.),4.);
    } else {
        vec3 base = code>.15 ? port : vColor.rgb;
        float shade = .42+.42*max(0.,n.y)+.17*abs(n.z);
        float pool = .5+.5*cos((p.z+36.)*.349);
        float rim = pow(abs(dot(n,normalize(vec3(.4,.7,.5)))),8.);
        col = base * (shade+.19) * (.48+.78*grain) * (.75+.39*pool);
        col += vec3(.98,.83,.65)*(.10*rim+.041*pool);
        col += vec3(.21,.12,.04)*exp(-abs(p.y-1.)*.29)*smoothstep(7.,16.,abs(p.x));
        if (code>.05 && code<.15) {
            vec2 tile = abs(fract(uv/6.)-.5);
            col *= 1.-.56*smoothstep(.484,.5,max(tile.x,tile.y));
            float rail = abs(abs(p.x)-4.6);
            col += port*(.24+.29*pool)*exp(-rail*.81);
            col += vec3(.36,.53,.71)*pool*pool*exp(-abs(abs(p.x)-17.)*.39)*grain;
        }
        col += vec3(.055,.087,.12)*pow(1.-abs(dot(normalize(vWorldNorm),normalize(vViewDir))),3.);
    }
    result = vec4(pow(max(col,vec3(0.)),vec3(2.2)),1.);
}
