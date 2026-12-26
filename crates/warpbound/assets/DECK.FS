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
    vec3 irradiance = vec3(.095,.105,.13);
    vec3 highlight = vec3(0.0);
    float atten=0.0, spec=0.0;
    for (int side=0; side<2; side++) {
        for (int row=-1;row<=1;row++) {
            float z=nearestZ+float(row)*baySpacing;
            vec3 lamp=vec3(side==0 ? -5.5 : 5.5,29.0,z);
            vec3 delta=lamp-p;
            vec3 l=normalize(delta);
            float power=2.25/(1.0+dot(delta,delta)*.010);
            float nl=max(dot(n,l),0.0);
            float sh=pow(max(dot(n,normalize(l+eye)),0.0),code>.26 && code<.36 ? 36.0 : 19.0);
            irradiance += vec3(1.0,.91,.79)*nl*power;
            highlight += vec3(.79,.86,.93)*sh*power*.13;
            atten=max(atten,power);
            spec=max(spec,sh);
        }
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
    vec3 col=(base*irradiance+highlight+vec3(.31,.38,.45)*rim)*contact;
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
            vec3 ink=vec3(.004,.012,.017) + vec3(.026,.075,.072)*fineGrid*.25;
            if (code < .515) {
                float horizon=.52+.022*sin(q.x*4.5);
                float hud=1.-smoothstep(.003,.010,abs(q.y-horizon));
                float ladder=(1.-smoothstep(.012,.038,abs(fract(q.y*9.)-.5)))*step(abs(q.x-.5),.18);
                float tape=(step(q.x,.08)+step(.92,q.x))*(1.-smoothstep(.006,.04,abs(fract(q.y*18.)-.5)));
                ink += vec3(.16,.46,.37)*(hud+ladder*.8+tape*.65)+vec3(.018,.035,.058)*step(.5,q.y);
            } else if (code < .525) {
                float rr=length(d);
                float circles=1.-smoothstep(.004,.015,abs(fract(rr*7.)-.5));
                circles*=1.-smoothstep(.38,.42,rr);
                float aim=atan(d.y,d.x);
                float spokes=(1.-smoothstep(.010,.04,abs(sin(aim*4.))))*step(rr,.41);
                float sweep=pow(max(0.,dot(normalize(d+vec2(.0001)),vec2(.83,.55))),28.)*step(rr,.40);
                float icon=exp(-length(d-vec2(.17,-.11))*155.0)+exp(-length(d+vec2(.12,-.21))*155.0);
                ink += vec3(.12,.46,.40)*(circles*.60+spokes*.35+sweep*.47+icon*.9);
            } else {
                float curve=1.-smoothstep(.005,.015,abs(q.y-(.62+.04*sin(q.x*15.)+.025*sin(q.x*40.))))*step(.40,q.x);
                // The display's two vertical bars are real local ship
                // telemetry, read-only: fuel fraction and hull fraction.
                float fuel=step(.76,q.x)*step(q.x,.83)*step(q.y,clamp(upSpin.w,0.,1.))*step(fract(q.y*14.),.55);
                float hull=step(.87,q.x)*step(q.x,.94)*step(q.y,clamp(forwardType.w,0.,1.))*step(fract(q.y*14.),.55);
                ink += vec3(.11,.41,.34)*(bars*.52+curve*.72)+vec3(.40,.29,.11)*fuel*.68+vec3(.12,.48,.37)*hull*.68;
            }
            ink+=vec3(.39,.30,.12)*tick*.7;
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
