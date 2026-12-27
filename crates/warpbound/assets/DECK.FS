#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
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
    float g = dot(grain,vec3(.299,.587,.114));
    float f = dot(fine,vec3(.299,.587,.114));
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
    float micro=fract(sin(dot(floor(uv*vec2(42.,9.)),vec2(21.37,73.19)))*9375.2);
    float beaten=fract(sin(dot(floor(uv*vec2(11.,27.)),vec2(49.17,3.14)))*6239.1);
    // Satin alloy has directional fine abrasion; fabric is woven rather
    // than glossy painted plastic. Restrict it to the new cockpit trim.
    float metallic=step(.27,code)*(1.-step(.385,code));
    float fabric=step(.435,code)*(1.-step(.448,code));
    float weave=(.5+.5*sin(uv.x*38.0))* (.5+.5*sin(uv.y*37.0));
    base*=mix(1.,mix(.91,1.09,micro)*mix(.94,1.05,beaten),cockpit*metallic);
    base*=mix(1.,.78+.36*weave,cockpit*fabric);
    vec3 irradiance = mix(vec3(.095,.105,.13),vec3(.067,.075,.084),cockpit);
    vec3 highlight = vec3(0.0);
    float atten=0.0, spec=0.0;
    for (int side=0; side<2; side++) {
        for (int row=-1;row<=1;row++) {
            float z=nearestZ+float(row)*baySpacing;
            vec3 lamp=vec3(side==0 ? -5.5 : 5.5,29.0,z);
            vec3 delta=lamp-p;
            vec3 l=normalize(delta);
            float power=mix(2.25,1.36,cockpit)/(1.0+dot(delta,delta)*.010);
            float nl=max(dot(n,l),0.0);
            float sh=pow(max(dot(n,normalize(l+eye)),0.0),code>.26 && code<.36 ? 36.0 : 19.0);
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
            float power=3.1/(1.+dot(delta,delta)*.019);
            irradiance+=vec3(.89,.94,1.)*max(0.,dot(n,l))*power*cockpit;
        }
        float spill=exp(-abs(p.y-10.5)*.52)*exp(-abs(p.z-(halfLength-5.2))*.20);
        irradiance+=cockpit*vec3(.04,.11,.13)*spill;
    }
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
    col+=cockpit*metallic*vec3(.035,.046,.06)*pow(1.-ndv,2.6);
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
            float mark=label4((vColor.rg-vec2(.09,.19))/vec2(.86,.61),chars);
            col=vec3(.035,.041,.046)*(1.+.16*f)+vec3(.53,.55,.49)*mark+highlight*.20;
        } else if (code > .505) {
            // Conventional avionics hierarchy: off-white type, selected amber
            // and muted green states, black glass and actual read-only telemetry.
            // No decorative radar contacts, random curves or fictitious attitude.
            vec2 q=vColor.rg;
            float edgeDist=min(min(q.x,1.-q.x),min(q.y,1.-q.y));
            float frame=smoothstep(.014,.025,edgeDist);
            vec3 grey=vec3(.47,.56,.57),white=vec3(.78,.83,.79),amber=vec3(.83,.59,.29),green=vec3(.36,.66,.53);
            vec3 ink=vec3(.008,.013,.018);
            float heading=mod(objX.w+360.,360.);
            float speed=max(light.w,0.);
            float rule=(1.-smoothstep(.002,.006,abs(q.y-.76)))*step(.05,q.x)*step(q.x,.95);
            if(code<.515) {
                // Primary flight display: a real attitude reference derived
                // from the same pilot basis as the flight HUD, not guessed
                // animation. Speed scale and true heading readout surround it.
                float pitch=objY.w, roll=objZ.w;
                float cs=cos(roll),sn=sin(roll);
                vec2 att=(q-vec2(.60,.475))*vec2(1.,1.34);
                vec2 rotated=vec2(att.x*cs-att.y*sn,att.x*sn+att.y*cs);
                float r=length(att);
                float face=1.-smoothstep(.28,.286,r);
                float horizon=clamp(pitch/90.,-1.,1.)*.24;
                float relative_y=rotated.y+horizon;
                vec3 sky=vec3(.033,.093,.134), ground=vec3(.085,.062,.040);
                ink=mix(ink,mix(ground,sky,smoothstep(-.005,.005,relative_y)),face);
                float hline=(1.-smoothstep(.002,.006,abs(relative_y)))*step(abs(rotated.x),.26)*face;
                ink+=white*hline*.78;
                for(int i=-2;i<=2;i++) {
                    if(i!=0) {
                        float y=relative_y-float(i)*.058;
                        float l=abs(i)==2?.10:.072;
                        ink+=face*white*(1.-smoothstep(.002,.006,abs(y)))*step(abs(rotated.x),l)*.57;
                    }
                }
                // Fixed reference symbol, roll bezel and short bank indexes.
                float symbol=(1.-smoothstep(.003,.007,abs(att.y)))*step(.022,abs(att.x))*step(abs(att.x),.12);
                symbol=max(symbol,(1.-smoothstep(.004,.009,abs(length(att)-.016))));
                ink+=amber*symbol;
                ink+=grey*.45*(1.-smoothstep(.003,.007,abs(r-.293)));
                float ang=atan(att.x,att.y);
                ink+=grey*.55*(1.-smoothstep(.025,.06,abs(sin(ang*6.))))*step(.29,r)*step(r,.32);
                // Indicated speed tape, graduated around actual speed.
                vec2 rail=(q-vec2(.045,.17))/vec2(.23,.57);
                float inRail=step(0.,rail.x)*step(rail.x,1.)*step(0.,rail.y)*step(rail.y,1.);
                ink+=inRail*vec3(.029,.043,.047);
                float baseSpeed=floor(speed/50.)*50.;
                for(int i=-3;i<=3;i++) {
                    float val=baseSpeed+float(i)*50.;
                    float y=.455+(val-speed)/250.*.46;
                    if(val>=0. && y>.18 && y<.73) {
                        ink+=grey*.68*(1.-smoothstep(.002,.005,abs(q.y-y)))*step(.22,q.x)*step(q.x,.274);
                        ink+=grey*.66*naturalNumber((q-vec2(.058,y-.021))/vec2(.135,.043),val,3);
                    }
                }
                float box=1.-smoothstep(0.,.005,barSDF(q,vec2(.155,.455),vec2(.138,.052)));
                ink=mix(ink,vec3(.009,.016,.020),box);
                float border=(1.-smoothstep(.002,.005,abs(barSDF(q,vec2(.155,.455),vec2(.138,.052)))));
                ink+=white*.73*border;
                ink+=white*naturalNumber((q-vec2(.038,.419))/vec2(.232,.072),speed,4);
                ink+=grey*label4((q-vec2(.07,.865))/vec2(.17,.062),ivec4(83,80,68,32));
                ink+=grey*label4((q-vec2(.07,.785))/vec2(.17,.052),ivec4(77,47,83,32));
                ink+=grey*label4((q-vec2(.37,.865))/vec2(.18,.062),ivec4(65,84,84,32));
                ink+=grey*label4((q-vec2(.70,.865))/vec2(.15,.061),ivec4(72,68,71,32));
                ink+=white*number3((q-vec2(.83,.85))/vec2(.14,.085),heading);
                ink+=grey*.31*(1.-smoothstep(.002,.006,abs(q.y-.81)))*step(.04,q.x)*step(q.x,.96);
                // Flight mode and ETA have a dedicated overhead display.
                // Keep the lower edge of this document-style face quiet.
            } else if(code<.525) {
                // Heading rose represents heading only; fixed aircraft symbol.
                float lbl=label4((q-vec2(.07,.87))/vec2(.24,.065),ivec4(72,68,71,32));
                ink+=grey*lbl+grey*.25*rule;
                ink+=white*number3((q-vec2(.38,.79))/vec2(.38,.13),heading);
                vec2 d=(q-vec2(.50,.35))*vec2(1.0,1.70);
                float rad=length(d),ang=atan(d.x,d.y)+radians(heading);
                float ticks=(1.-smoothstep(.028,.067,abs(sin(ang*18.))))*step(.27,rad)*step(rad,.33);
                float mainTicks=(1.-smoothstep(.021,.055,abs(sin(ang*4.))))*step(.24,rad)*step(rad,.34);
                float circle=(1.-smoothstep(.003,.009,abs(rad-.35)));
                float stem=(1.-smoothstep(.006,.012,abs(d.x)))*step(-.07,d.y)*step(d.y,.17);
                float wings=(1.-smoothstep(.006,.013,abs(d.y+.015)))*step(abs(d.x),.12);
                ink+=grey*(circle*.4+ticks*.5+mainTicks*.9)+white*max(stem,wings);
                ink+=amber*(1.-smoothstep(.007,.015,abs(d.x)))*step(.34,d.y)*step(d.y,.39);
                // Cardinal letters rotate with the true heading.
                for(int i=0;i<4;i++) {
                    float a=float(i)*1.5707963-radians(heading);
                    vec2 c=vec2(.50,.35)+vec2(sin(a)*.205,cos(a)*.121);
                    int g=i==0?78:(i==1?69:(i==2?83:87));
                    ink+=grey*labelPixel((q-c+vec2(.016,.025))/vec2(.032,.050),g);
                }
            } else if(code<.535) {
                // System status page modeled on aircraft system displays:
                // exact percent quantities, ruled scales, thresholds and
                // continuous pointers (no blocky video-game progress tiles).
                float fuel=clamp(upSpin.w,0.,1.),integrity=clamp(forwardType.w,0.,1.);
                ink+=grey*label4((q-vec2(.07,.865))/vec2(.22,.068),ivec4(83,89,83,32));
                ink+=grey*label4((q-vec2(.68,.865))/vec2(.26,.068),ivec4(83,84,65,84));
                ink+=rule*grey*.35;
                for(int r=0;r<2;r++) {
                    float y=.55-float(r)*.37;
                    float val=r==0?fuel:integrity;
                    ivec4 label=r==0?ivec4(70,85,69,76):ivec4(72,85,76,76);
                    vec3 state=val<.12?vec3(.69,.20,.15):(val<.25?amber:green);
                    ink+=grey*label4((q-vec2(.065,y+.13))/vec2(.24,.063),label);
                    ink+=white*naturalNumber((q-vec2(.72,y+.10))/vec2(.16,.12),val*100.,3);
                    ink+=grey*labelPixel((q-vec2(.90,y+.13))/vec2(.038,.057),37);
                    vec2 b=(q-vec2(.08,y))/vec2(.84,.067);
                    float inside=step(0.,b.x)*step(b.x,1.)*step(0.,b.y)*step(b.y,1.);
                    ink+=inside*(vec3(.038,.050,.052)+state*.60*step(b.x,val));
                    float border=(1.-smoothstep(.0015,.0035,abs(barSDF(b,vec2(.5),vec2(.50)))))*step(-.001,b.x)*step(b.x,1.001);
                    ink+=grey*.23*border;
                    float pointer=abs(q.x-(.08+.84*val))+(q.y-y-.087)*.40;
                    ink+=white*(1.-smoothstep(.014,.020,pointer))*step(y+.069,q.y)*step(q.y,y+.105);
                    for(int i=0;i<=4;i++) {
                        float tick=.08+float(i)*.21;
                        ink+=grey*.68*(1.-smoothstep(.002,.004,abs(q.x-tick)))*step(y-.024,q.y)*step(q.y,y);
                    }
                    for(int i=0;i<=2;i++){
                        float tick=.08+float(i)*.42;
                        ink+=grey*.60*naturalNumber((q-vec2(tick-.032,y-.063))/vec2(.068,.031),float(i)*50.,3);
                    }
                    // A low-state mark, useful only when its threshold is met.
                    ink+=state*.6*(1.-smoothstep(.003,.007,abs(q.x-.289)))*step(y,q.y)*step(q.y,y+.067);
                }
            } else {
                float lbl=label4((q-vec2(.055,.29))/vec2(.19,.44),ivec4(65,80,32,32));
                ink+=green*lbl;
                ink+=grey*label4((q-vec2(.25,.29))/vec2(.18,.44),ivec4(69,84,65,32));
                ink+=white*naturalNumber((q-vec2(.48,.21))/vec2(.37,.56),tint.w,4);
                ink+=grey*label4((q-vec2(.89,.29))/vec2(.08,.44),ivec4(83,32,32,32));
            }
            // Anti-reflective glass: subtle diagonal reflection and soft edge seal.
            float refl=exp(-pow((q.x-q.y*.68-.18)*9.,2.))*.010+pow(1.-ndv,4.)*.029;
            refl+=.009*smoothstep(.73,1.,q.y);
            col=mix(vec3(.003,.006,.009),ink*.82,frame)+vec3(.75,.82,.92)*refl+highlight*.07;
        } else {
        vec2 grid = uv*vec2(.52,.64);
        float row = 1.0-smoothstep(.014,.07,abs(fract(grid.y)-.5));
        float trace = 1.0-smoothstep(.02,.075,abs(fract(grid.y*.58)-(.52+.18*sin(grid.x*3.0)+.08*sin(grid.x*9.0))));
        float blocks = step(.57,fract(grid.x*.73))*step(.68,fract(grid.y*.9));
        vec3 phosphor = mix(vec3(.08,.38,.40),vec3(.48,.42,.17),blocks);
        col = vec3(.011,.020,.028)+phosphor*(.07*row+.34*trace+.12*blocks)
             + vec3(.15,.20,.24)*spec*atten*.23+vec3(.02)*pow(1.0-ndv,3.0);
        }
    } else if (code > .55 && code < .65) {
        col = base*.52 + tint.rgb*.17;
    } else if (code > .65 && code < .75) {
        col = vec3(.74,.70,.61) + base*.10;
    } else if (code > .75) {
        float diagonal = step(.49,fract((uv.x+uv.y)*.21));
        col = mix(vec3(.022),vec3(.24,.15,.043),diagonal)*(.30+.35*atten);
    }
    result = vec4(clamp(col,0.0,1.0),1.0);
}
