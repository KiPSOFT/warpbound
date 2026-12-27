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
uvec2 glyphBits(int g) {
    if(g==65) return uvec2(589284910u,17u);
    if(g==68) return uvec2(588826174u,30u);
    if(g==69) return uvec2(554648095u,31u);
    if(g==70) return uvec2(554648095u,16u);
    if(g==71) return uvec2(589021711u,15u);
    if(g==72) return uvec2(589284913u,17u);
    if(g==76) return uvec2(554189328u,31u);
    if(g==77) return uvec2(588961649u,17u);
    if(g==80) return uvec2(554649150u,16u);
    if(g==83) return uvec2(35078671u,30u);
    if(g==84) return uvec2(138547359u,4u);
    if(g==85) return uvec2(588826161u,14u);
    if(g==47) return uvec2(545392673u,16u);
    if(g==37) return uvec2(646056761u,19u);
    if(g==67) return uvec2(587743790u,14u);
    if(g==73) return uvec2(138547342u,14u);
    if(g==75) return uvec2(625758801u,17u);
    if(g==78) return uvec2(588896049u,17u);
    if(g==79) return uvec2(588826158u,14u);
    if(g==82) return uvec2(625952318u,17u);
    if(g==86) return uvec2(353945137u,4u);
    if(g==87) return uvec2(727369265u,10u);
    if(g==88) return uvec2(581052977u,17u);
    if(g==89) return uvec2(138553905u,4u);
    if(g==32) return uvec2(0u,0u);
    return uvec2(0u);
}
float labelPixel(vec2 p,int g) {
    if(p.x<0.||p.x>=1.||p.y<0.||p.y>=1.)return 0.;
    int col=int(floor(p.x*5.)),row=6-int(floor(p.y*7.));
    uvec2 bits=glyphBits(g);
    uint line=row==6?bits.y:(bits.x>>uint(row*5))&31u;
    return float((line>>uint(4-col))&1u);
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
    base *= mix(.48,1.28,g) * mix(.65,1.21,f) * mix(.83,1.11,variation);
    float halfLength = max(light.y,12.0);
    float baySpacing = 2.0*halfLength / max(light.z,1.0);
    float nearestZ = -halfLength+baySpacing*(floor((p.z+halfLength)/baySpacing)+.5);
    vec3 eye = normalize(vec3(dot(vViewDir,objX.xyz),dot(vViewDir,objY.xyz),dot(vViewDir,objZ.xyz)));
    float ndv = max(dot(n,eye),0.0);
    float cockpit=smoothstep(halfLength-20.,halfLength-5.,p.z);
    float micro=fract(sin(dot(floor(uv*vec2(42.,9.)),vec2(21.37,73.19)))*9375.2);
    float beaten=fract(sin(dot(floor(uv*vec2(11.,27.)),vec2(49.17,3.14)))*6239.1);
    // Satin alloy has directional fine abrasion; fabric is woven rather
    // than glossy painted plastic. Restrict it to the new cockpit trim.
    float metallic=step(.27,code)*(1.-step(.385,code));
    float fabric=step(.435,code)*(1.-step(.448,code));
    float weave=(.5+.5*sin(uv.x*38.0))* (.5+.5*sin(uv.y*37.0));
    base*=mix(1.,mix(.81,1.18,micro)*mix(.89,1.08,beaten),cockpit*metallic);
    base*=mix(1.,.78+.36*weave,cockpit*fabric);
    vec3 irradiance = mix(vec3(.095,.105,.13),vec3(.042,.059,.082),cockpit);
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
            highlight += mix(vec3(.79,.86,.93),vec3(.66,.79,.95),cockpit)*sh*power*gloss;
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
            float mark=label4((vColor.rg-vec2(.12,.28))/vec2(.82,.43),chars);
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
                float lbl=label4((q-vec2(.07,.86))/vec2(.21,.067),ivec4(83,80,68,32));
                lbl=max(lbl,label4((q-vec2(.72,.86))/vec2(.18,.067),ivec4(77,47,83,32)));
                float digits=naturalNumber((q-vec2(.16,.43))/vec2(.48,.235),speed,3);
                ink+=grey*(lbl+rule*.28)+white*digits;
                // Small laminated lines and a data unit adjacent to the value.
                ink+=grey*label4((q-vec2(.69,.45))/vec2(.22,.070),ivec4(77,47,83,32));
                ink+=grey*label4((q-vec2(.07,.31))/vec2(.19,.055),ivec4(83,80,68,32));
                // A scaled indicated-speed tape and the actual value marker.
                float scale=clamp(speed/550.,0.,1.);
                vec2 b=(q-vec2(.10,.19))/vec2(.80,.075);
                float inBar=step(0.,b.x)*step(b.x,1.)*step(0.,b.y)*step(b.y,1.);
                ink+=inBar*(vec3(.045,.055,.061)+green*.50*step(b.x,scale));
                float ticks=step(abs(fract((q.x-.10)/.08)-.5),.045)*step(.11,q.y)*step(q.y,.16)*step(.10,q.x)*step(q.x,.90);
                ink+=ticks*grey*.70;
                for(int k=0;k<=5;k++){
                    float xpos=.10+float(k)*.16;
                    ink+=grey*.80*naturalNumber((q-vec2(xpos-.036,.055))/vec2(.072,.041),float(k)*110.,3);
                }
                ink+=amber*(1.-smoothstep(.006,.013,abs(q.x-(.10+.80*scale))))*step(.16,q.y)*step(q.y,.29);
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
                float fuel=clamp(upSpin.w,0.,1.),integrity=clamp(forwardType.w,0.,1.);
                for(int r=0;r<2;r++) {
                    float y=.65-float(r)*.42;
                    float val=r==0?fuel:integrity;
                    ivec4 label=r==0?ivec4(70,85,69,76):ivec4(72,85,76,76);
                    ink+=grey*label4((q-vec2(.065,y+.21))/vec2(.23,.065),label);
                    ink+=white*naturalNumber((q-vec2(.68,y+.16))/vec2(.21,.14),val*100.,3);
                    ink+=grey*labelPixel((q-vec2(.91,y+.19))/vec2(.036,.058),37);
                    vec2 b=(q-vec2(.07,y))/vec2(.86,.093);
                    float inside=step(0.,b.x)*step(b.x,1.)*step(0.,b.y)*step(b.y,1.);
                    float split=step(.11,fract(b.x*20.));
                    vec3 state=val<.20?amber:green;
                    ink+=inside*(vec3(.035,.045,.052)+state*.68*step(b.x,val)*split);
                }
            } else {
                float lbl=label4((q-vec2(.055,.29))/vec2(.19,.44),ivec4(65,80,32,32));
                ink+=green*lbl;
                ink+=grey*label4((q-vec2(.25,.29))/vec2(.18,.44),ivec4(69,84,65,32));
                ink+=white*naturalNumber((q-vec2(.48,.21))/vec2(.37,.56),tint.w,4);
                ink+=grey*label4((q-vec2(.89,.29))/vec2(.08,.44),ivec4(83,32,32,32));
            }
            // Anti-reflective glass: subtle diagonal reflection and soft edge seal.
            float refl=exp(-pow((q.x-q.y*.68-.18)*9.,2.))*.012+pow(1.-ndv,4.)*.021;
            col=mix(vec3(.003,.006,.009),ink*.74,frame)+vec3(.75,.82,.92)*refl+highlight*.07;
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
