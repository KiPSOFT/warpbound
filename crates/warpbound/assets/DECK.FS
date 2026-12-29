#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
  vec4 envGas, envCore, envSun;
};
layout(set=0,binding=1) uniform texture2D hull;
layout(set=0,binding=2) uniform sampler texSampler;
layout(location=0) in vec3 vLocalPos;
layout(location=1) in vec3 vLocalNorm;
layout(location=2) in vec3 vWorldNorm;
layout(location=3) in vec3 vViewDir;
layout(location=4) in vec4 vColor;
layout(location=0) out vec4 result;

// Segmented instrument digits. No texture atlas, and no fabricated
// telemetry: speed, heading, fuel, hull and ETA come from the pilot state.
float barSDF(vec2 p,vec2 c,vec2 halfSize) {
    vec2 d=abs(p-c)-halfSize;
    return length(max(d,vec2(0.)))+min(max(d.x,d.y),0.);
}
// Rounded-stroke numeric instrument type, avoiding the toy-like segmented font.
float stroke(vec2 p,vec2 a,vec2 b) {
    vec2 u=p-a,v=b-a; return length(u-v*clamp(dot(u,v)/max(dot(v,v),.00001),0.,1.));
}
float digitMask(vec2 p,int d) {
    if (p.x<0.||p.x>1.||p.y<0.||p.y>1.) return 0.;
    p=(p-vec2(.5,.5))*vec2(1.,1.1); float t=2.;
    vec2 tl=vec2(-.25,.43),tr=vec2(.25,.43),bl=vec2(-.25,-.43),br=vec2(.25,-.43);
    vec2 ml=vec2(-.26,0.),mr=vec2(.26,0.);
    float top=stroke(p,tl,tr),bot=stroke(p,bl,br),mid=stroke(p,ml,mr);
    float ul=stroke(p,tl,ml),ur=stroke(p,tr,mr),ll=stroke(p,ml,bl),lr=stroke(p,mr,br);
    if(d==0) {t=abs(length(p/vec2(.30,.47))-1.)*.30;}
    else if(d==1) {t=min(stroke(p,vec2(-.19,.27),vec2(.04,.43)),min(stroke(p,vec2(.04,.43),vec2(.04,-.43)),bot));}
    else if(d==2) {t=min(min(top,ur),min(stroke(p,mr,bl),bot));}
    else if(d==3) {t=min(min(top,bot),min(mid,min(ur,lr)));}
    else if(d==4) {t=min(stroke(p,tl,vec2(-.31,-.09)),min(stroke(p,vec2(-.31,-.09),vec2(.36,-.09)),stroke(p,tr,br)));}
    else if(d==5) {t=min(min(top,ul),min(mid,min(lr,bot)));}
    else if(d==6) {t=min(min(top,ul),min(ll,min(mid,min(lr,bot))));}
    else if(d==7) {t=min(top,stroke(p,tr,vec2(-.13,-.43)));}
    else if(d==8) {float upper=abs(length((p-vec2(0.,.23))/vec2(.25,.22))-1.)*.23;float lower=abs(length((p+vec2(0.,.23))/vec2(.29,.23))-1.)*.24;t=min(upper,lower);}
    else {t=min(min(top,ul),min(ur,min(mid,lr)));t=min(t,bot);}
    return 1.-smoothstep(.044,.076,t);
}
float number3(vec2 p,float value) {
    p.x*=3.;
    int slot=int(floor(p.x));
    if(slot<0||slot>=3)return 0.;
    int v=int(floor(clamp(value,0.,999.)+.5));
    int d=slot==0?v/100:(slot==1?(v/10)%10:v%10);
    return digitMask(vec2(fract(p.x),p.y),d);
}
float number4(vec2 p,float value) {
    p.x*=4.;
    int slot=int(floor(p.x));
    if(slot<0||slot>=4)return 0.;
    int v=int(floor(clamp(value,0.,9999.)+.5));
    int d=slot==0?v/1000:(slot==1?(v/100)%10:(slot==2?(v/10)%10:v%10));
    return digitMask(vec2(fract(p.x),p.y),d);
}

float naturalNumber(vec2 p,float value,int places) {
    p.x*=float(places); int slot=int(floor(p.x));
    if(slot<0||slot>=places)return 0.;
    int v=int(floor(clamp(value,0.,9999.)+.5));
    int div=1;for(int j=0;j<3;j++){if(j<places-1-slot)div*=10;}
    if(slot<places-1&&v<div)return 0.;
    return digitMask(vec2(fract(p.x),p.y),(v/div)%10);
}
// Compact DIN-style instrument lettering. Continuous strokes, not a
// chunky 5x7 bitmap. Every glyph has consistent stroke weight and optical
// spacing, and remains antialiased on a panel viewed at an angle.
float seg(vec2 p,float ax,float ay,float bx,float by) {
    return stroke(p,vec2(ax,ay),vec2(bx,by));
}
float labelPixel(vec2 p,int g) {
    if(p.x<0.||p.x>1.||p.y<0.||p.y>1.||g==32)return 0.;
    p=(p-vec2(.5,.5))*vec2(1.,1.10);
    float d=2.;
    float top=seg(p,-.30,.42,.30,.42), bottom=seg(p,-.30,-.42,.30,-.42);
    float left=seg(p,-.30,-.42,-.30,.42), right=seg(p,.30,-.42,.30,.42);
    float mid=seg(p,-.30,0.,.28,0.);
    float upper=seg(p,.30,0.,.30,.42);
    float lower=seg(p,-.30,-.42,-.30,0.);
    if(g==65) d=min(min(seg(p,-.32,-.42,0.,.42),seg(p,0.,.42,.32,-.42)),seg(p,-.20,-.06,.20,-.06));
    else if(g==66) d=min(min(left,min(top,bottom)),min(mid,right));
    else if(g==67) {d=min(min(top,bottom),left); if(p.x>0.26 && abs(p.y)<.30)d=1.;}
    else if(g==68) d=min(left,min(min(seg(p,-.30,.42,.12,.42),seg(p,.12,.42,.30,.24)),min(seg(p,.30,.24,.30,-.24),min(seg(p,.30,-.24,.12,-.42),seg(p,.12,-.42,-.30,-.42)))));
    else if(g==69)d=min(left,min(top,min(mid,bottom)));
    else if(g==70)d=min(left,min(top,mid));
    else if(g==71)d=min(min(left,min(top,bottom)),min(seg(p,.30,-.42,.30,-.02),seg(p,.30,-.02,.04,-.02)));
    else if(g==72)d=min(left,min(right,mid));
    else if(g==73)d=min(seg(p,0.,-.42,0.,.42),min(seg(p,-.22,.42,.22,.42),seg(p,-.22,-.42,.22,-.42)));
    else if(g==75)d=min(left,min(seg(p,-.30,-.03,.30,.42),seg(p,-.12,.10,.32,-.42)));
    else if(g==76)d=min(left,bottom);
    else if(g==77)d=min(min(left,right),min(seg(p,-.30,.42,0.,-.11),seg(p,0.,-.11,.30,.42)));
    else if(g==78)d=min(min(left,right),seg(p,-.30,.42,.30,-.42));
    else if(g==79)d=abs(length(p/vec2(.30,.43))-1.)*.30;
    else if(g==80)d=min(left,min(top,min(mid,upper)));
    else if(g==82)d=min(left,min(top,min(mid,min(upper,seg(p,-.03,0.,.32,-.42)))));
    else if(g==83)d=min(min(top,bottom),min(mid,min(seg(p,-.30,.42,-.30,0.),seg(p,.30,0.,.30,-.42))));
    else if(g==84)d=min(top,seg(p,0.,.42,0.,-.42));
    else if(g==85)d=min(min(left,right),bottom);
    else if(g==86)d=min(seg(p,-.32,.42,0.,-.42),seg(p,0.,-.42,.32,.42));
    else if(g==87)d=min(min(seg(p,-.34,.42,-.19,-.42),seg(p,-.19,-.42,0.,.04)),min(seg(p,0.,.04,.19,-.42),seg(p,.19,-.42,.34,.42)));
    else if(g==88)d=min(seg(p,-.32,.42,.32,-.42),seg(p,-.32,-.42,.32,.42));
    else if(g==89)d=min(min(seg(p,-.32,.42,0.,.0),seg(p,.32,.42,0.,.0)),seg(p,0.,0.,0.,-.42));
    else if(g==47)d=seg(p,-.30,-.42,.30,.42);
    else if(g==37)d=min(seg(p,-.31,-.42,.31,.42),min(abs(length(p-vec2(-.20,.29))-.105),abs(length(p-vec2(.20,-.29))-.105)));
    return 1.-smoothstep(.045,.071,d);
}
float label4(vec2 p,ivec4 chars) {
    p.x*=4.;
    int slot=int(floor(p.x));
    if(slot<0||slot>=4)return 0.;
    int g=slot==0?chars.x:(slot==1?chars.y:(slot==2?chars.z:chars.w));
    return labelPixel(vec2(fract(p.x)*1.16,p.y),g);
}

void main() {
    vec3 p = vLocalPos, n = normalize(vLocalNorm);
    vec3 an = abs(n);
    vec2 uv = an.y > .65 ? p.xz : (an.x > .65 ? p.zy : p.xy);
    vec3 grain = texture(sampler2D(hull,texSampler),uv * .056).rgb;
    vec3 fine = texture(sampler2D(hull,texSampler),uv * .23).rgb;
    vec3 fineX = texture(sampler2D(hull,texSampler),uv * .23 + vec2(0.004, 0.0)).rgb;
    vec3 fineY = texture(sampler2D(hull,texSampler),uv * .23 + vec2(0.0, 0.004)).rgb;
    float g = dot(grain,vec3(.299,.587,.114));
    float f = dot(fine,vec3(.299,.587,.114));
    float fx = dot(fineX,vec3(.299,.587,.114));
    float fy = dot(fineY,vec3(.299,.587,.114));
    float code = vColor.a;
    // Scuffed brushed alloy. Fine machining, gentle panel-to-panel colour,
    // tarnished low points and roughness change under the ceiling lights.
    vec3 base = pow(max(vColor.rgb,vec3(.025)),vec3(2.2));
    vec2 pattern = floor(uv/vec2(9.7,12.4));
    float variation = fract(sin(dot(pattern,vec2(57.32,113.91)))*43758.5);
    float halfLength = max(light.y,12.0);
    float cockpit=smoothstep(halfLength-20.,halfLength-5.,p.z);
    // In the flight deck the panels are powder-coated or anodized: their
    // texture is finer and much less contrasted than the utility bay steel.
    // Keep the existing rear-deck surface appearance completely unchanged.
    float deckGrain=mix(.48,1.28,g)*mix(.65,1.21,f)*mix(.83,1.11,variation);
    float avionicsGrain=mix(.82,1.13,g)*mix(.92,1.07,f)*mix(.96,1.035,variation);
    base *= mix(deckGrain,avionicsGrain,cockpit);
    float baySpacing = 2.0*halfLength / max(light.z,1.0);
    float nearestZ = -halfLength+baySpacing*(floor((p.z+halfLength)/baySpacing)+.5);
    vec3 eye = normalize(vec3(dot(vViewDir,objX.xyz),dot(vViewDir,objY.xyz),dot(vViewDir,objZ.xyz)));
    float ndv = max(dot(n,eye),0.0);
    // Subtle brushed-metal micro-normal relief on alloy walls, ribs, consoles & floor tiles;
    // keep display glass (code 0.45..0.55) smooth using n.
    vec2 microSlope = vec2(f - fx, f - fy);
    vec3 tangentOff = an.y > .65
        ? vec3(microSlope.x, 0.0, microSlope.y)
        : (an.x > .65 ? vec3(0.0, microSlope.y, microSlope.x) : vec3(microSlope.x, microSlope.y, 0.0));
    tangentOff -= n * dot(tangentOff, n);
    vec3 bumpN = normalize(n + tangentOff * mix(1.15, 0.68, cockpit));
    vec3 litN = (code > .45 && code < .55) ? n : bumpN;
    float ndvLit = max(dot(litN, eye), 0.0);
    float micro=fract(sin(dot(floor(uv*vec2(42.,9.)),vec2(21.37,73.19)))*9375.2);
    float beaten=fract(sin(dot(floor(uv*vec2(11.,27.)),vec2(49.17,3.14)))*6239.1);
    // Satin alloy has directional fine abrasion; fabric is woven rather
    // than glossy painted plastic. Restrict it to the new cockpit trim.
    float metallic=step(.27,code)*(1.-step(.385,code));
    float fabric=step(.435,code)*(1.-step(.448,code));
    float weave=(.5+.5*sin(uv.x*38.0))* (.5+.5*sin(uv.y*37.0));
    base*=mix(1.,mix(.91,1.09,micro)*mix(.94,1.05,beaten),cockpit*metallic);
    base*=mix(1.,.78+.36*weave,cockpit*fabric);
    vec3 irradiance = mix(vec3(.095,.105,.13),vec3(.034,.045,.056),cockpit);
    vec3 highlight = vec3(0.0);
    float atten=0.0, spec=0.0;
    for (int side=0; side<2; side++) {
        for (int row=-1;row<=1;row++) {
            float z=nearestZ+float(row)*baySpacing;
            vec3 lamp=vec3(side==0 ? -5.5 : 5.5,29.0,z);
            vec3 delta=lamp-p;
            vec3 l=normalize(delta);
            float power=mix(2.25,0.92,cockpit)/(1.0+dot(delta,delta)*.010);
            float nl=max(dot(litN,l),0.0);
            float sh=pow(max(dot(litN,normalize(l+eye)),0.0),code>.26 && code<.36 ? 36.0 : 19.0);
            irradiance += vec3(1.0,.91,.79)*nl*power;
            float gloss=mix(.13,.28,metallic*cockpit)*(1.-.82*fabric);
            highlight += mix(vec3(.79,.86,.93),vec3(.78,.83,.88),cockpit)*sh*power*gloss;
            atten=max(atten,power);
            spec=max(spec,sh);
        }
    }
    // Focused forward task lamps and reflected instrument glass spill.
    // They are actual matching fixtures modelled in the cabin ceiling.
    if(cockpit>.001) {
        for(int side=0;side<2;side++){
            vec3 task=vec3(side==0?-4.8:4.8,28.95,halfLength-5.1);
            vec3 delta=task-p;
            vec3 l=normalize(delta);
            float power=2.1/(1.+dot(delta,delta)*.019);
            irradiance+=vec3(.89,.94,1.)*max(0.,dot(litN,l))*power*cockpit;
        }
        float spill=exp(-abs(p.y-10.5)*.52)*exp(-abs(p.z-(halfLength-5.2))*.20);
        irradiance+=cockpit*vec3(.04,.11,.13)*spill;
    }
    // Exterior starlight & nebula window spill entering through side windows & bridge windshield
    float winSide = smoothstep(light.x - 11.0, light.x - 1.5, abs(p.x))
                  * smoothstep(4.0, 14.0, p.y)
                  * (1.0 - smoothstep(22.0, 27.0, p.y));
    float winFront = smoothstep(halfLength - 18.0, halfLength - 1.5, p.z)
                   * smoothstep(7.0, 16.0, p.y);
    float winSpill = winSide * 0.24 + winFront * 0.30;
    vec3 extNebula = (envGas.rgb * 0.55 + envCore.rgb * 0.35) * envGas.w;
    vec3 extLight = extNebula + envSun.rgb * 0.30;
    vec3 extDir = normalize(vec3(p.x >= 0.0 ? 0.65 : -0.65, 0.35, 0.15 + 0.70 * winFront));
    irradiance += extLight * winSpill * (0.35 + 0.65 * max(dot(litN, extDir), 0.0)) * 0.58;
    highlight += extLight * winSpill * pow(1.0 - ndvLit, 2.6) * mix(0.26, 0.48, metallic * cockpit) * (1.0 - 0.75 * fabric);
    float ribZ=abs(abs(p.z-nearestZ)-baySpacing*.5);
    float edge=light.x-abs(p.x);
    float corner=min(edge,halfLength-abs(p.z));
    float contact=1.0;
    // Local contact shadows under actual side consoles & structural ribs.
    if (p.y<1.0) {
        float under=exp(-max(0.0,abs(abs(p.x)-(light.x-3.1))-2.1)*.52);
        float along=exp(-max(0.0,abs(p.z-nearestZ)-3.8)*.48);
        contact *= 1.0-.48*under*along;
        contact *= 1.0-.33*exp(-max(0.0,edge)*.26)*exp(-ribZ*.48);
    }
    contact *= mix(.49,1.0,smoothstep(.0,5.2,corner));
    if (an.x>.65) contact*=mix(.60,1.0,smoothstep(0.0,5.5,p.y))*mix(.72,1.,smoothstep(.0,3.4,ribZ));
    float rim=pow(1.-ndv,4.)*.035;
    // A local footwell/seat contact occlusion stays independent from the
    // broader station and exterior lighting.
    if (p.y<3. && cockpit>.0) {
        float seatShade=exp(-pow(p.x/3.7,2.)-pow((p.z-(halfLength-7.2))/4.5,2.));
        contact*=1.-.58*seatShade;
    }
    vec3 col=(base*irradiance+highlight+vec3(.31,.38,.45)*rim)*contact;
    col+=cockpit*metallic*vec3(.017,.023,.03)*pow(1.-ndv,2.6);
    if (code > .17 && code < .24) {
        vec2 tile = abs(fract(p.xz/8.0)-.5);
        col *= 1.0-.64*smoothstep(.453,.498,max(tile.x,tile.y));
        float scuff=smoothstep(.55,.92,g)*smoothstep(.2,.8,f);
        col += vec3(.032,.028,.018)*scuff*contact;
        vec2 antiSlip=fract(p.xz*vec2(.82,1.75));
        float lo=exp(-abs(antiSlip.x-.5)*16.0)*smoothstep(.30,.50,antiSlip.y)*(1.0-smoothstep(.75,.97,antiSlip.y));
        col*=1.0-.12*lo;
    } else if (code > .45 && code < .55) {
        // Dark functional displays: fine graphs and occasional small status
        // pixels over anti-reflective glass, not solid glowing tablet faces.
        if (code > .541) {
            // Printed legends on recessed rubber keycaps, not glowing cubes.
            int key=int(floor(vColor.b*32.+.5));
            ivec4 chars=ivec4(32);
            if(key==1)chars=ivec4(78,65,86,32);
            else if(key==2)chars=ivec4(83,89,83,32);
            else if(key==3)chars=ivec4(65,80,32,32);
            else if(key==4)chars=ivec4(72,68,71,32);
            else if(key==5)chars=ivec4(70,85,69,76);
            else if(key==6)chars=ivec4(72,85,76,76);
            else if(key==7)chars=ivec4(82,69,70,32);
            else if(key==8)chars=ivec4(80,87,82,32);
            else if(key==9)chars=ivec4(83,80,68,32);
            float mark=label4((vColor.rg-vec2(.18,.26))/vec2(.76,.48),chars);
            col=vec3(.035,.041,.046)*(1.+.16*f)+vec3(.53,.55,.49)*mark+highlight*.20;
        } else if (code > .505) {
            // Mission-oriented multifunction display. Neutral LCD black,
            // fine warm-white symbology and restrained amber reference marks.
            // The flight display uses the actual inertial basis; there is no
            // fabricated horizon terrain or decorative sensor contact.
            vec2 q=vColor.rg;
            float edgeDist=min(min(q.x,1.-q.x),min(q.y,1.-q.y));
            float frame=smoothstep(.009,.018,edgeDist);
            vec3 grey=vec3(.32,.43,.46),white=vec3(.79,.83,.80)*1.18,amber=vec3(.94,.63,.26)*1.28,green=vec3(.36,.71,.58)*1.26;
            vec3 ink=vec3(.003,.007,.012);
            float heading=mod(objX.w+360.,360.);
            float speed=max(light.w,0.);
            float lineTop=(1.-smoothstep(.001,.004,abs(q.y-.825)))*step(.035,q.x)*step(q.x,.965);
            ink+=grey*.45*lineTop;
            if(code<.515) {
                // Primary display: speed tape, inertial attitude ladder,
                // heading tape and measured signed pitch. Clear glass, no
                // large cartoon blue/brown circle.
                float pitch=objY.w, roll=objZ.w;
                vec2 att=(q-vec2(.59,.47))*vec2(1.,1.22);
                float cs=cos(roll),sn=sin(roll);
                vec2 rot=vec2(att.x*cs-att.y*sn,att.x*sn+att.y*cs);
                float field=step(.285,q.x)*step(q.x,.925)*step(.16,q.y)*step(q.y,.77);
                float dy=rot.y+clamp(pitch/90.,-1.,1.)*.30;
                // Sparse pitch grid, each tick is indexed to actual pitch.
                for(int i=-4;i<=4;i++){
                    float y=dy-float(i)*.058;
                    float len=i==0?.24:(i%2==0?.125:.067);
                    float tick=(1.-smoothstep(.0015,.0045,abs(y)))*step(abs(rot.x),len);
                    if(i!=0)tick*=step(.037,abs(rot.x));
                    ink+=field*tick*(i==0?white:grey)*(i==0?.90:.77);
                    if(i!=0&&i%2==0){
                        float a=abs(float(i))*10.;
                        ink+=field*grey*.7*naturalNumber((rot-vec2(len+.014,float(i)*.058-clamp(pitch/90.,-1.,1.)*.30-.018))/vec2(.053,.035),a,2);
                    }
                }
                // Fixed flight reference, graduated bank scale.
                ink+=amber*(1.-smoothstep(.002,.005,abs(att.y)))*step(.020,abs(att.x))*step(abs(att.x),.102);
                ink+=amber*(1.-smoothstep(.002,.006,abs(length(att)-.015)));
                float r=length(att);
                float ang=atan(att.x,att.y);
                ink+=grey*.70*(1.-smoothstep(.002,.005,abs(r-.276)))*step(.09,att.y);
                ink+=white*.65*(1.-smoothstep(.016,.04,abs(sin(ang*9.))))*step(.255,r)*step(r,.29)*step(.10,att.y);
                ink+=amber*(1.-smoothstep(.004,.010,abs(sin(ang-roll))))*step(.278,r)*step(r,.31)*step(.11,att.y);
                // Velocity readout and actual rolling scale at left.
                float rail=step(.045,q.x)*step(q.x,.243)*step(.17,q.y)*step(q.y,.77);
                ink+=rail*vec3(.012,.022,.028);
                float baseSpeed=floor(speed/25.)*25.;
                for(int i=-4;i<=4;i++){
                    float val=baseSpeed+float(i)*25.;
                    float y=.47+(val-speed)/150.*.50;
                    if(val>=0. && y>.18 && y<.76){
                        ink+=grey*(1.-smoothstep(.001,.004,abs(q.y-y)))*step(i%2==0?.18:.21,q.x)*step(q.x,.243);
                        if(i%2==0)ink+=white*.86*naturalNumber((q-vec2(.05,y-.018))/vec2(.12,.036),val,4);
                    }
                }
                float box=barSDF(q,vec2(.143,.47),vec2(.109,.043));
                ink=mix(ink,vec3(.003,.010,.015),1.-smoothstep(0.,.003,box));
                ink+=amber*(1.-smoothstep(.0015,.004,abs(box)));
                ink+=white*naturalNumber((q-vec2(.053,.441))/vec2(.175,.057),speed,4);
                ink+=grey*label4((q-vec2(.045,.872))/vec2(.14,.046),ivec4(83,80,68,32));
                ink+=grey*label4((q-vec2(.43,.872))/vec2(.19,.046),ivec4(65,84,84,32));
                ink+=grey*label4((q-vec2(.72,.872))/vec2(.12,.046),ivec4(72,68,71,32));
                ink+=amber*number3((q-vec2(.855,.86))/vec2(.11,.059),heading);
                ink+=grey*label4((q-vec2(.047,.095))/vec2(.14,.042),ivec4(77,47,83,32));
                ink+=grey*label4((q-vec2(.35,.095))/vec2(.17,.042),ivec4(80,73,84,32));
                ink+=white*naturalNumber((q-vec2(.58,.08))/vec2(.12,.06),abs(pitch),3);
                ink+=white*(1.-smoothstep(.001,.004,abs(q.y-.11)))*step(.55,q.x)*step(q.x,.57)*step(pitch,0.);
                ink+=grey*.35*(1.-smoothstep(.001,.004,abs(q.y-.155)))*step(.05,q.x)*step(q.x,.95);
            } else if(code<.525) {
                // Dedicated navigation compass, not an invented radar plot.
                // Rotating true heading rose, graduated bearing and ownship.
                ink+=grey*label4((q-vec2(.055,.872))/vec2(.18,.049),ivec4(78,65,86,32));
                ink+=grey*label4((q-vec2(.64,.872))/vec2(.13,.049),ivec4(72,68,71,32));
                ink+=white*number3((q-vec2(.80,.86))/vec2(.15,.063),heading);
                vec2 d=(q-vec2(.5,.425))*vec2(1.,1.27);
                float rad=length(d),ang=atan(d.x,d.y)+radians(heading);
                for(int i=1;i<=3;i++){
                    float rr=.30*float(i)/3.;
                    ink+=grey*.38*(1.-smoothstep(.0015,.004,abs(rad-rr)));
                }
                float ticks=(1.-smoothstep(.015,.040,abs(sin(ang*36.))))*step(.315,rad)*step(rad,.34);
                float major=(1.-smoothstep(.022,.05,abs(sin(ang*6.))))*step(.30,rad)*step(rad,.35);
                ink+=grey*(ticks*.64+major*.98);
                ink+=grey*.52*(1.-smoothstep(.0015,.004,abs(rad-.35)));
                float own=(1.-smoothstep(.002,.005,stroke(d,vec2(0.,.044),vec2(-.035,-.020))));
                own=max(own,1.-smoothstep(.002,.005,stroke(d,vec2(0.,.044),vec2(.035,-.020))));
                own=max(own,1.-smoothstep(.002,.005,abs(d.y+.020)))*step(abs(d.x),.041);
                ink+=amber*own;
                ink+=amber*(1.-smoothstep(.003,.006,abs(d.x)))*step(.34,d.y)*step(d.y,.38);
                for(int i=0;i<12;i++){
                    float a=float(i)*.5235988-radians(heading);
                    vec2 c=vec2(.5,.425)+vec2(sin(a)*.26,cos(a)*.204);
                    if(i%3==0){
                        int g=i==0?78:(i==3?69:(i==6?83:87));
                        ink+=white*labelPixel((q-c+vec2(.014,.019))/vec2(.028,.038),g);
                    }else{
                        ink+=grey*.83*naturalNumber((q-c+vec2(.026,.016))/vec2(.052,.032),float(i)*30.,3);
                    }
                }
                ink+=grey*label4((q-vec2(.075,.075))/vec2(.16,.045),ivec4(72,68,71,32));
                ink+=amber*number3((q-vec2(.29,.065))/vec2(.14,.062),heading);
                ink+=grey*label4((q-vec2(.60,.075))/vec2(.16,.045),ivec4(83,80,68,32));
                ink+=white*naturalNumber((q-vec2(.78,.067))/vec2(.17,.060),speed,4);
            } else if(code<.535) {
                // Systems page: independent gauge channels with reserve
                // thresholds, tiny indexes and measured numerical readouts.
                float fuel=clamp(upSpin.w,0.,1.), integrity=clamp(forwardType.w,0.,1.);
                ink+=grey*label4((q-vec2(.045,.872))/vec2(.16,.048),ivec4(83,89,83,32));
                ink+=grey*label4((q-vec2(.75,.872))/vec2(.20,.048),ivec4(83,84,65,84));
                float divider=(1.-smoothstep(.001,.004,abs(q.x-.5)))*step(.21,q.y)*step(q.y,.80);
                ink+=grey*.36*divider;
                for(int i=0;i<2;i++){
                    float x=.25+float(i)*.5;
                    float val=i==0?fuel:integrity;
                    ivec4 label=i==0?ivec4(70,85,69,76):ivec4(72,85,76,76);
                    vec3 state=val<.12?vec3(.80,.24,.17):(val<.25?amber:green);
                    ink+=grey*label4((q-vec2(x-.145,.70))/vec2(.29,.055),label);
                    vec2 d=(q-vec2(x,.415))*vec2(1.,1.10);
                    float rr=length(d);
                    float angle=atan(d.x,d.y);
                    float progress=clamp((angle+2.25)/4.50,0.,1.);
                    float arc=step(abs(angle),2.25);
                    ink+=grey*.45*arc*(1.-smoothstep(.003,.006,abs(rr-.176)));
                    ink+=state*.90*arc*step(progress,val)*(1.-smoothstep(.005,.010,abs(rr-.164)));
                    ink+=grey*.9*arc*(1.-smoothstep(.022,.052,abs(sin((angle+2.25)*13.96))))*step(.177,rr)*step(rr,.197);
                    float mark=val*4.50-2.25;
                    ink+=white*(1.-smoothstep(.008,.025,abs(angle-mark)))*step(.13,rr)*step(rr,.185);
                    ink+=white*naturalNumber((q-vec2(x-.103,.373))/vec2(.18,.09),val*100.,3);
                    ink+=grey*labelPixel((q-vec2(x+.080,.383))/vec2(.032,.056),37);
                    ink+=grey*naturalNumber((q-vec2(x-.17,.264))/vec2(.05,.036),0.,1);
                    ink+=grey*naturalNumber((q-vec2(x+.105,.264))/vec2(.08,.036),100.,3);
                    // Measured normalized status, drawn as a fine linear strip.
                    vec2 b=(q-vec2(x-.17,.157))/vec2(.34,.024);
                    float inside=step(0.,b.x)*step(b.x,1.)*step(0.,b.y)*step(b.y,1.);
                    ink+=inside*(vec3(.035,.048,.052)+state*.64*step(b.x,val));
                    ink+=amber*(1.-smoothstep(.001,.003,abs(b.x-.25)))*inside;
                    ink+=grey*label4((q-vec2(x-.15,.087))/vec2(.18,.036),ivec4(76,73,77,32));
                    ink+=grey*naturalNumber((q-vec2(x+.035,.080))/vec2(.09,.05),25.,2);
                }
            } else {
                // Small annunciator strip: real autopilot mode and ETA.
                bool ap=tint.w>=0.;
                ink+=(ap?green:grey)*label4((q-vec2(.065,.32))/vec2(.14,.32),ap?ivec4(65,80,32,32):ivec4(70,76,84,32));
                ink+=grey*label4((q-vec2(.27,.32))/vec2(.17,.32),ap?ivec4(69,84,65,32):ivec4(83,80,68,32));
                ink+=white*naturalNumber((q-vec2(.61,.24))/vec2(.24,.48),ap?tint.w:light.w,4);
                ink+=grey*label4((q-vec2(.87,.32))/vec2(.12,.32),ap?ivec4(83,32,32,32):ivec4(77,47,83,32));
            }
            // Anti-reflective glass: subtle diagonal reflection and soft edge seal.
            float refl=exp(-pow((q.x-q.y*.68-.18)*9.,2.))*.010+pow(1.-ndv,4.)*.029;
            refl+=.009*smoothstep(.73,1.,q.y);
            vec3 glassTint=mix(vec3(0.75,0.82,0.92),envGas.rgb*0.7+vec3(0.55),0.35*envGas.w);
            col=mix(vec3(.003,.007,.012),ink*.94,frame)+glassTint*refl+highlight*.07;
        } else {
            // Recessed deck monitor: all values come from the same uniform
            // payload as the main cockpit. No imaginary waveform/heatmaps.
            vec2 q=vColor.rg;
            vec3 ink=vec3(.003,.007,.012),dim=vec3(.37,.48,.51),white=vec3(.78,.83,.80)*1.18;
            vec3 amber=vec3(.87,.59,.28)*1.28,green=vec3(.31,.67,.53)*1.26;
            float autoMode=step(0.,tint.w);
            ink+=dim*label4((q-vec2(.052,.865))/vec2(.16,.072),ivec4(83,89,83,32));
            ink+=white*label4((q-vec2(.21,.865))/vec2(.16,.072),ivec4(77,79,78,32));
            ink+=mix(dim,green,autoMode)*label4((q-vec2(.78,.865))/vec2(.17,.072),autoMode>.5?ivec4(65,80,32,32):ivec4(70,76,84,32));
            for(int row=0;row<2;row++){
                float y=.59-float(row)*.25;
                float value=row==0?clamp(upSpin.w,0.,1.):clamp(forwardType.w,0.,1.);
                ivec4 name=row==0?ivec4(70,85,69,76):ivec4(72,85,76,76);
                vec3 state=value<.12?vec3(.8,.26,.18):value<.25?amber:green;
                ink+=dim*label4((q-vec2(.063,y+.10))/vec2(.20,.065),name);
                ink+=white*naturalNumber((q-vec2(.78,y+.09))/vec2(.13,.086),value*100.,3);
                ink+=dim*labelPixel((q-vec2(.915,y+.10))/vec2(.033,.060),37);
                vec2 gauge=(q-vec2(.065,y))/vec2(.87,.055);
                float inside=step(0.,gauge.x)*step(gauge.x,1.)*step(0.,gauge.y)*step(gauge.y,1.);
                ink+=inside*(vec3(.03,.05,.06)+state*.7*step(gauge.x,value));
                for(int j=0;j<=4;j++){
                    float x=.065+float(j)*.2175;
                    ink+=dim*.7*(1.-smoothstep(.001,.004,abs(q.x-x)))*step(y-.025,q.y)*step(q.y,y);
                }
                ink+=white*(1.-smoothstep(.002,.006,abs(q.x-(.065+value*.87))))*step(y-.006,q.y)*step(q.y,y+.061);
            }
            ink+=dim*.65*(1.-smoothstep(.001,.003,abs(q.y-.825)))*step(.04,q.x)*step(q.x,.96);
            ink+=dim*.45*(1.-smoothstep(.001,.003,abs(q.y-.245)))*step(.04,q.x)*step(q.x,.96);
            ink+=dim*label4((q-vec2(.065,.145))/vec2(.13,.056),ivec4(72,68,71,32));
            ink+=white*number3((q-vec2(.205,.135))/vec2(.15,.080),mod(objX.w+360.,360.));
            ink+=dim*label4((q-vec2(.43,.145))/vec2(.14,.056),autoMode>.5?ivec4(69,84,65,32):ivec4(83,80,68,32));
            ink+=white*naturalNumber((q-vec2(.60,.135))/vec2(.22,.080),autoMode>.5?tint.w:light.w,4);
            ink+=dim*label4((q-vec2(.83,.145))/vec2(.11,.056),autoMode>.5?ivec4(83,32,32,32):ivec4(77,47,83,32));
            float edge=min(min(q.x,1.-q.x),min(q.y,1.-q.y));
            float refl=exp(-pow((q.x-q.y*.68-.18)*9.,2.))*.008;
            vec3 glassTint=mix(vec3(0.75,0.82,0.92),envGas.rgb*0.7+vec3(0.55),0.35*envGas.w);
            col=mix(vec3(.003,.007,.012),ink*.94,smoothstep(.008,.02,edge))+glassTint*refl;
        }
    } else if (code > .55 && code < .65) {
        vec3 led = tint.rgb * 1.65 + vec3(0.16, 0.20, 0.24);
        if (p.z > halfLength - 4.0 && p.y > 13.0) {
            led = mix(led, base * 2.2 + vec3(0.10, 0.34, 0.18), 0.78);
        } else if (forwardType.w < 0.32) {
            float alert = 0.5 + 0.5 * sin(rightTime.w * 5.5);
            float aftZone = 1.0 - smoothstep(halfLength - 18.0, halfLength - 8.0, p.z);
            led = mix(led, vec3(1.85, 0.28, 0.08), alert * aftZone * 0.82);
        }
        col = led;
    } else if (code > .65 && code < .75) {
        col = vec3(1.58, 1.48, 1.34) + base * 0.15;
    } else if (code > .75) {
        float diagonal = step(.49,fract((uv.x+uv.y)*.21));
        col = mix(vec3(.022),vec3(.24,.15,.043),diagonal)*(.30+.35*atten);
    }
    result = vec4(max(col, vec3(0.0)), 1.0);
}
