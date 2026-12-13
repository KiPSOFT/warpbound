#version 450
layout(set=0,binding=0,std140) uniform Scene {
  mat4 uProj;
  vec4 rightTime, upSpin, forwardType, centerRadius, light, tint, objX, objY, objZ;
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
layout(set=0,binding=1) uniform texture2D hull;
layout(set=0,binding=2) uniform sampler texSampler;




    layout(location=0) in vec3 vLocalPos;
    layout(location=1) in vec3 vLocalNorm;
    layout(location=2) in vec3 vWorldNorm;
    layout(location=3) in vec3 vViewDir;
    layout(location=4) in vec4 vColor;

    float hash2(vec2 p) {
      return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
    }

    float luma(vec3 c) {
      return dot(c, vec3(0.299, 0.587, 0.114));
    }

    void shade() {
      vec3 n = normalize(vWorldNorm);
      vec3 l = normalize(uSunDir);
      vec3 v = normalize(vViewDir);
      // Smooth 3D Triplanar Sampling of Sleek Brushed-Titanium Hull Texture
      vec3 an = abs(vLocalNorm);
      vec3 blend = pow(an, vec3(4.0));
      blend /= (blend.x + blend.y + blend.z + 0.0001);
      float tileScale = 1.25;
      vec2 uvX = vLocalPos.zy * tileScale;
      vec2 uvY = vLocalPos.xz * tileScale;
      vec2 uvZ = vLocalPos.xy * tileScale;
      vec3 tx = texture(sampler2D(hull,texSampler), uvX).rgb;
      vec3 ty = texture(sampler2D(hull,texSampler), uvY).rgb;
      vec3 tz = texture(sampler2D(hull,texSampler), uvZ).rgb;
      vec3 texCol = tx * blend.x + ty * blend.y + tz * blend.z;

      // Crisp subtle machined micro-relief (taut aerospace alloy, never puffy!)
      vec2 domUV = an.y > 0.58 ? uvY : (an.x > an.z ? uvX : uvZ);
      float eps = 0.0025;
      float h0 = luma(texture(sampler2D(hull,texSampler), domUV).rgb);
      float hx = luma(texture(sampler2D(hull,texSampler), domUV + vec2(eps, 0.0)).rgb);
      float hy = luma(texture(sampler2D(hull,texSampler), domUV + vec2(0.0, eps)).rgb);

      float matCode = vColor.a;

      // Segmented Starfleet Warp-Coil Plasma Grilles (matCode ~ 0.84)
      // Renders fine vertical magnetic warp-coil ribs, deep sapphire border -> electric cyan -> hot white core,
      // subtle plasma flow ripple, and a glossy transparent crystal housing highlight!
      if (matCode > 0.78 && matCode <= 0.90) {
        float coilWave = sin(vLocalPos.z * 175.0);
        float coilRib = 0.66 + 0.34 * smoothstep(-0.55, 0.75, coilWave);
        float subSeg = 0.90 + 0.10 * sin(vLocalPos.z * 38.0 - uTime * 3.0);
        float ndv = max(0.0, dot(n, v));
        // vColor.rgb interpolates from deep cobalt-sapphire at top/bottom edges to hot white-cyan at the centerline!
        vec3 plasma = vColor.rgb * coilRib * subSeg * (0.88 + 0.28 * ndv);
        // Glossy crystal housing specular reflection
        vec3 halfVec = normalize(l + v);
        float glassSpec = pow(max(0.0, dot(n, halfVec)), 110.0) * 0.85;
        float fresnel = pow(1.0 - ndv, 2.8) * 0.22;
        result = vec4(plasma + vec3(0.85, 0.96, 1.0) * glassSpec + vec3(0.08, 0.35, 0.75) * fresnel, 1.0);
        return;
      }

      // Hot-Core Plasma Thrusters, Deflector Dishes & Beacons (matCode > 0.90)
      if (matCode > 0.90) {
        float ndv = max(0.0, dot(n, v));
        float vanes = 0.84 + 0.16 * smoothstep(-0.4, 0.7, sin(vLocalPos.x * 130.0 + vLocalPos.y * 90.0));
        float pulse = 0.95 + 0.05 * sin(uTime * 6.5 + vLocalPos.x * 12.0);
        // Deep blue-cyan rim -> hot white-cyan center core!
        vec3 hotCore = mix(vColor.rgb * 0.72, vec3(0.90, 0.99, 1.0), pow(ndv, 1.6) * 0.65);
        result = vec4(hotCore * vanes * pulse * 1.12, 1.0);
        return;
      }

      // Glossy Smoked-Obsidian Reflective Cockpit Canopy Glass (matCode ~ 0.5)
      if (matCode > 0.4 && matCode <= 0.65) {
        float ndv = max(0.0, dot(n, v));
        float fresnel = pow(1.0 - ndv, 3.0);
        vec3 halfVec = normalize(l + v);
        float specSun = pow(max(0.0, dot(n, halfVec)), 140.0) * 1.65;
        vec3 halfFill = normalize(normalize(vec3(-0.35, 0.75, 0.45)) + v);
        float specSky = pow(max(0.0, dot(n, halfFill)), 28.0) * 0.38;
        // Deep smoked anthracite-black glass with crisp silver-ice horizon reflection (NOT bright blue!)
        vec3 baseGlass = vec3(0.025, 0.035, 0.052);
        vec3 rimRefl = vec3(0.52, 0.64, 0.76) * fresnel * 0.72;
        vec3 glassCol = baseGlass + rimRefl + vec3(0.78, 0.88, 0.98) * specSky + vec3(1.0, 0.99, 0.96) * specSun;
        result = vec4(glassCol, 1.0);
        return;
      }

      vec3 bumpN = normalize(n + vec3(h0 - hx, h0 - hy, 0.0) * 0.55);

      // Tint neutral brushed-titanium texture with ship-class hull palette
      float texLuma = luma(texCol);
      vec3 detailTint = mix(vec3(1.0), texCol * 1.32, 0.72);
      vec3 hullAlbedo = vColor.rgb * detailTint;

      // Crisp illuminated bridge / cabin viewport windows where matCode > 0.15
      float winMask = 0.0;
      if (matCode > 0.15 && an.y < 0.48) {
        vec2 wUV = vec2((an.x > an.z ? vLocalPos.z : vLocalPos.x) * 30.0, vLocalPos.y * 26.0);
        vec2 wc = floor(wUV);
        vec2 wf = fract(wUV);
        vec2 pane = 1.0 - smoothstep(vec2(0.18, 0.09), vec2(0.28, 0.18), abs(wf - 0.5));
        float inPane = pane.x * pane.y;
        float deckRow = step(0.35, hash2(vec2(0.0, wc.y * 1.7)));
        float lit = step(0.40, hash2(wc + vec2(5.1, 2.7)));
        winMask = inPane * deckRow * lit;
      }

      // Hard machined metallic 3-point aerospace lighting
      float keyLight = max(0.0, dot(bumpN, l));
      float fillLight = max(0.0, dot(bumpN, normalize(vec3(-0.4, 0.5, -0.7)))) * 0.24;
      float backRim = pow(1.0 - max(0.0, dot(n, v)), 3.2) * 0.26;
      vec3 halfVec = normalize(l + v);
      float specMask = clamp(texLuma * 1.30, 0.25, 1.15);
      float spec = pow(max(0.0, dot(bumpN, halfVec)), 72.0) * 0.58 * specMask * keyLight;

      float rad = length(vLocalPos.xz);
      float ao = 0.80 + 0.20 * clamp(rad * 0.65 + abs(vLocalPos.y) * 0.8, 0.0, 1.0);
      vec3 lit = hullAlbedo * (0.18 + keyLight * 0.76 + fillLight) * ao
               + vec3(0.90, 0.95, 1.0) * spec
               + vec3(0.38, 0.74, 0.98) * backRim;

      // Filmic tone-mapping
      lit = lit / (lit + vec3(0.45)) * 1.34;

      vec3 winColor = vec3(1.0, 0.88, 0.60);
      vec3 finalCol = mix(lit, winColor, winMask * 0.92);
      result = vec4(finalCol, 1.0);
    }

void main(){
  shade();
  result.rgb = pow(max(result.rgb,vec3(0.0)),vec3(2.2));
}
