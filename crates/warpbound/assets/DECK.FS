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
float digitMask(vec2 p,int d) {
    if (p.x<0.||p.x>1.||p.y<0.||p.y>1.) return 0.;
    int bits=0;
    if(d==0)bits=63;else if(d==1)bits=6;else if(d==2)bits=91;
    else if(d==3)bits=79;else if(d==4)bits=102;else if(d==5)bits=109;
    else if(d==6)bits=125;else if(d==7)bits=7;else if(d==8)bits=127;else bits=111;
    float dist=1.;
    if((bits&1)!=0)dist=min(dist,barSDF(p,vec2(.5,.91),vec2(.34,.038)));
    if((bits&2)!=0)dist=min(dist,barSDF(p,vec2(.86,.72),vec2(.040,.145)));
    if((bits&4)!=0)dist=min(dist,barSDF(p,vec2(.86,.28),vec2(.040,.145)));
    if((bits&8)!=0)dist=min(dist,barSDF(p,vec2(.5,.09),vec2(.34,.038)));
    if((bits&16)!=0)dist=min(dist,barSDF(p,vec2(.14,.28),vec2(.040,.145)));
    if((bits&32)!=0)dist=min(dist,barSDF(p,vec2(.14,.72),vec2(.040,.145)));
    if((bits&64)!=0)dist=min(dist,barSDF(p,vec2(.5,.50),vec2(.34,.038)));
    return 1.-smoothstep(.002,.028,dist);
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
        if (code > .505) {
            // Glass instrument panels use true per-vertex UVs. Restrained
            // backlit mission instruments, attitude bands and radar arcs.
            vec2 q=vColor.rg;
            vec2 d=(q-.5)*vec2(1.0,1.30);
            float frame=step(.018,q.x)*step(q.x,.982)*step(.025,q.y)*step(q.y,.975);
            float fineGrid=(1.-smoothstep(.008,.017,abs(fract(q.x*12.)-.5)))
                         +(1.-smoothstep(.008,.017,abs(fract(q.y*7.)-.5)));
            float tick=step(.84,fract(q.x*22.))*step(q.y,.09);
            float bars=step(fract(q.y*11.),.40)*step(.08,q.x)*step(q.x,.30+.18*sin(floor(q.y*11.)*2.3));
            float telemetryMask=0.;
            vec3 telemetryInk=vec3(.31,.77,.63);
            vec3 ink=vec3(.004,.012,.017) + vec3(.026,.075,.072)*fineGrid*.25;
            if (code < .515) {
                float horizon=.52+.022*sin(q.x*4.5);
                float hud=1.-smoothstep(.003,.010,abs(q.y-horizon));
                float ladder=(1.-smoothstep(.012,.038,abs(fract(q.y*9.)-.5)))*step(abs(q.x-.5),.18);
                float tape=(step(q.x,.08)+step(.92,q.x))*(1.-smoothstep(.006,.04,abs(fract(q.y*18.)-.5)));
                ink += vec3(.16,.46,.37)*(hud+ladder*.8+tape*.65)+vec3(.018,.035,.058)*step(.5,q.y);
                telemetryMask=number4((q-vec2(.06,.66))/vec2(.32,.18),light.w);
                float legends=max(label4((q-vec2(.06,.87))/vec2(.21,.070),ivec4(83,80,68,32)),
                    label4((q-vec2(.29,.86))/vec2(.16,.065),ivec4(77,47,83,32)));
                ink+=vec3(.45,.59,.62)*legends;
                telemetryInk=vec3(.77,.89,.87);
            } else if (code < .525) {
                float rr=length(d);
                float circles=1.-smoothstep(.004,.015,abs(fract(rr*7.)-.5));
                circles*=1.-smoothstep(.38,.42,rr);
                float aim=atan(d.y,d.x);
                float spokes=(1.-smoothstep(.010,.04,abs(sin(aim*4.))))*step(rr,.41);
                float sweep=pow(max(0.,dot(normalize(d+vec2(.0001)),vec2(.83,.55))),28.)*step(rr,.40);
                // No fabricated traffic blips. Show the actual ship heading.
                ink += vec3(.12,.46,.40)*(circles*.60+spokes*.35+sweep*.25);
                telemetryMask=number3((q-vec2(.34,.73))/vec2(.32,.15),mod(objX.w+360.,360.));
                ink+=vec3(.45,.59,.62)*label4((q-vec2(.37,.88))/vec2(.25,.075),ivec4(72,68,71,32));
                telemetryInk=vec3(.70,.84,.78);
            } else if (code < .535) {
                float curve=1.-smoothstep(.005,.015,abs(q.y-(.62+.04*sin(q.x*15.)+.025*sin(q.x*40.))))*step(.40,q.x);
                // The display's two vertical bars are real local ship
                // telemetry, read-only: fuel fraction and hull fraction.
                float fuel=step(.76,q.x)*step(q.x,.83)*step(q.y,clamp(upSpin.w,0.,1.))*step(fract(q.y*14.),.55);
                float hull=step(.87,q.x)*step(q.x,.94)*step(q.y,clamp(forwardType.w,0.,1.))*step(fract(q.y*14.),.55);
                ink += vec3(.11,.41,.34)*(bars*.38+curve*.52)+vec3(.40,.29,.11)*fuel*.68+vec3(.12,.48,.37)*hull*.68;
                float left=number3((q-vec2(.07,.65))/vec2(.30,.17),upSpin.w*100.);
                float right=number3((q-vec2(.40,.65))/vec2(.30,.17),forwardType.w*100.);
                ink+=vec3(.48,.60,.61)*max(label4((q-vec2(.07,.85))/vec2(.28,.065),ivec4(70,85,69,76)),
                    label4((q-vec2(.40,.85))/vec2(.28,.065),ivec4(72,85,76,76)));
                telemetryMask=max(left,right);
                telemetryInk=vec3(.83,.80,.50);
            } else {
                // Overhead autopilot ETA readout; four digits in seconds.
                telemetryMask=number4((q-vec2(.40,.16))/vec2(.42,.68),tint.w);
                float status=step(.04,q.x)*step(q.x,.25)*step(.26,q.y)*step(q.y,.74);
                ink=vec3(.006,.014,.018)+vec3(.027,.16,.09)*status;
                ink+=vec3(.50,.78,.62)*label4((q-vec2(.065,.34))/vec2(.18,.38),ivec4(65,80,32,32));
                ink+=vec3(.56,.53,.37)*label4((q-vec2(.25,.30))/vec2(.15,.39),ivec4(69,84,65,32));
                ink+=vec3(.56,.53,.37)*label4((q-vec2(.85,.30))/vec2(.11,.39),ivec4(83,32,32,32));
                telemetryInk=vec3(.82,.71,.36);
            }
            ink+=vec3(.39,.30,.12)*tick*.7;
            ink=mix(ink,telemetryInk,telemetryMask*.92);
            col=mix(vec3(.006,.010,.014),ink*.63,frame)+vec3(.015)*pow(1.-ndv,3.)+highlight*.13;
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
