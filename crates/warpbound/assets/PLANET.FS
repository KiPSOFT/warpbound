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





    layout(location=0) in vec3 vObjPos;
    layout(location=1) in vec3 vWorldNorm;
    layout(location=2) in vec3 vViewDir;

    float hash(vec3 p) {
      p = fract(p * 0.3183099 + vec3(0.1, 0.2, 0.3));
      p *= 17.0;
      return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
    }

    float noise(vec3 x) {
      vec3 i = floor(x);
      vec3 f = fract(x);
      f = f * f * (3.0 - 2.0 * f);
      return mix(
        mix(mix(hash(i + vec3(0,0,0)), hash(i + vec3(1,0,0)), f.x),
            mix(hash(i + vec3(0,1,0)), hash(i + vec3(1,1,0)), f.x), f.y),
        mix(mix(hash(i + vec3(0,0,1)), hash(i + vec3(1,0,1)), f.x),
            mix(hash(i + vec3(0,1,1)), hash(i + vec3(1,1,1)), f.x), f.y), f.z);
    }

    float fbm(vec3 p) {
      float v = 0.0;
      float a = 0.5;
      for (int i = 0; i < 5; i++) {
        v += a * noise(p);
        p = p * 2.08 + vec3(3.1, 1.7, 2.3);
        a *= 0.48;
      }
      return v;
    }

    void shade() {
      vec3 p = normalize(vObjPos);
      vec3 n = normalize(vWorldNorm);
      vec3 l = normalize(uSunDir);
      vec3 v = normalize(vViewDir);

      if (uPlanetType == 20) {
        // 20. True 3D Self-Luminous Star Sphere (boiling plasma convection + sunspots + fiery corona limb)
        float g1 = fbm(p * 6.5 + vec3(uTime * 0.08, -uTime * 0.05, uTime * 0.06));
        float g2 = fbm(p * 13.0 - vec3(uTime * 0.11, uTime * 0.07, -uTime * 0.09));
        float plasma = clamp(g1 * 0.65 + g2 * 0.35, 0.0, 1.0);
        float spots = smoothstep(0.22, 0.44, plasma);
        float ndv = max(0.0, dot(n, v));
        vec3 deepCol = uStarColor * 0.52;
        vec3 midCol = mix(uStarColor, vec3(1.0, 0.95, 0.86), 0.32);
        vec3 hotCol = mix(uStarColor, vec3(1.0, 1.0, 0.96), 0.78);
        vec3 surf = mix(deepCol, midCol, spots);
        surf = mix(surf, hotCol, smoothstep(0.54, 0.86, plasma) * (0.45 + 0.55 * ndv));
        float limb = pow(1.0 - ndv, 2.3);
        result = vec4(surf + uStarColor * limb * 0.52, 1.0);
        return;
      }

      float h0 = fbm(p * 4.5);
      float hx = fbm((p + vec3(0.02, 0.0, 0.0)) * 4.5);
      float hy = fbm((p + vec3(0.0, 0.02, 0.0)) * 4.5);
      vec3 bumpN = normalize(n + vec3(h0 - hx, h0 - hy, 0.0) * 1.45);

      vec3 albedo = vec3(0.5);
      vec3 atmoColor = vec3(0.35, 0.72, 1.0);
      vec3 emissive = vec3(0.0);
      float specStrength = 0.08;
      float atmoStrength = 0.78;
      vec3 useN = n;

      if (uPlanetType == 0) {
        // 0. Lava World: obsidian basalt plates cracked by incandescent magma rivers
        float h = fbm(p * 5.2);
        float rift = 1.0 - smoothstep(0.0, 0.11, abs(h - 0.50));
        albedo = mix(vec3(0.09, 0.07, 0.08), vec3(0.24, 0.16, 0.14), h);
        emissive = mix(vec3(0.95, 0.22, 0.02), vec3(1.0, 0.82, 0.25), rift) * rift * 1.35;
        useN = bumpN;
        atmoColor = vec3(1.0, 0.36, 0.10);
        specStrength = 0.12;
      } else if (uPlanetType == 1) {
        // 1. Scorched Rock: Mercury-like sun-baked silicate craters
        float h = fbm(p * 5.8);
        float cr = smoothstep(0.22, 0.45, noise(p * 14.0));
        albedo = mix(vec3(0.26, 0.22, 0.19), vec3(0.66, 0.58, 0.50), h * 0.65 + cr * 0.35);
        useN = bumpN;
        atmoColor = vec3(0.85, 0.65, 0.45);
        atmoStrength = 0.22;
      } else if (uPlanetType == 2) {
        // 2. Sulfur Volcanic (Io): vivid yellow-ochre sulfur plains & glowing vents
        float h = fbm(p * 4.8);
        float vent = smoothstep(0.74, 0.86, fbm(p * 9.0));
        albedo = mix(vec3(0.56, 0.44, 0.10), vec3(0.95, 0.86, 0.28), h);
        albedo = mix(albedo, vec3(0.45, 0.15, 0.06), smoothstep(0.62, 0.78, h0));
        emissive = vec3(1.0, 0.42, 0.05) * vent * 0.85;
        useN = bumpN;
        atmoColor = vec3(0.98, 0.80, 0.24);
        atmoStrength = 0.55;
      } else if (uPlanetType == 3) {
        // 3. Venusian Haze: dense swirling sulfuric golden-cream cloud deck
        float sw = fbm(p * 3.8 + vec3(uTime * 0.015, 0.0, 0.0));
        float band = sin(p.y * 10.0 + sw * 4.5) * 0.5 + 0.5;
        albedo = mix(vec3(0.76, 0.56, 0.22), vec3(0.96, 0.87, 0.62), band * 0.55 + sw * 0.45);
        atmoColor = vec3(1.0, 0.82, 0.42);
        specStrength = 0.18;
        atmoStrength = 1.05;
      } else if (uPlanetType == 4) {
        // 4. Hot Jupiter: super-heated crimson-amber gas giant with glowing thermal bands
        float sw = fbm(p * 4.5 + vec3(uTime * 0.022, 0.0, 0.0));
        float band = sin(p.y * 20.0 + sw * 5.0) * 0.5 + 0.5;
        albedo = mix(vec3(0.42, 0.08, 0.05), vec3(0.94, 0.42, 0.12), band);
        emissive = vec3(0.95, 0.28, 0.04) * smoothstep(0.68, 0.90, sw) * 0.55;
        atmoColor = vec3(1.0, 0.46, 0.18);
        specStrength = 0.15;
      } else if (uPlanetType == 5) {
        // 5. Terran (Anayurt): sapphire oceans, green/mountain continents, polar caps, drifting clouds
        float h = fbm(p * 3.2);
        float detail = fbm(p * 11.0);
        float isLand = smoothstep(0.495, 0.525, h);
        vec3 ocean = mix(vec3(0.04, 0.18, 0.44), vec3(0.10, 0.46, 0.72), smoothstep(0.30, 0.50, h));
        vec3 land = mix(vec3(0.16, 0.44, 0.24), vec3(0.62, 0.54, 0.34), smoothstep(0.54, 0.68, h + (detail - 0.5) * 0.16));
        land = mix(land, vec3(0.76, 0.74, 0.70), smoothstep(0.72, 0.84, h + detail * 0.12));
        albedo = mix(ocean, land, isLand);
        useN = normalize(mix(n, bumpN, isLand * 0.85));
        float polar = smoothstep(0.75, 0.88, abs(p.y) + (h - 0.5) * 0.18);
        albedo = mix(albedo, vec3(0.92, 0.96, 1.0), polar);
        float clouds = smoothstep(0.52, 0.74, fbm(p * 4.8 + vec3(uTime * 0.012, 0.0, uTime * 0.004)));
        albedo = mix(albedo, vec3(0.96, 0.98, 1.0), clouds * 0.68);
        specStrength = mix(0.55, 0.06, isLand) * (1.0 - clouds * 0.75);
        atmoColor = vec3(0.36, 0.78, 1.0);
      } else if (uPlanetType == 6) {
        // 6. Ocean World: deep global sea with turquoise coral archipelagos & cyclone clouds
        float h = fbm(p * 4.2);
        float isle = smoothstep(0.66, 0.71, h);
        vec3 sea = mix(vec3(0.02, 0.15, 0.38), vec3(0.08, 0.58, 0.74), smoothstep(0.35, 0.66, h));
        albedo = mix(sea, vec3(0.28, 0.64, 0.38), isle);
        float clouds = smoothstep(0.54, 0.76, fbm(p * 5.2 + vec3(uTime * 0.016, 0.0, 0.0)));
        albedo = mix(albedo, vec3(0.95, 0.99, 1.0), clouds * 0.72);
        specStrength = (1.0 - isle) * 0.65 * (1.0 - clouds * 0.7);
        atmoColor = vec3(0.24, 0.84, 1.0);
      } else if (uPlanetType == 7) {
        // 7. Desert Dune: golden ochre sand seas & wind-carved mesas
        float h = fbm(p * 4.4);
        float dunes = sin(p.x * 26.0 + p.z * 18.0 + h * 5.0) * 0.5 + 0.5;
        albedo = mix(vec3(0.64, 0.42, 0.18), vec3(0.92, 0.74, 0.42), h * 0.7 + dunes * 0.3);
        useN = bumpN;
        atmoColor = vec3(0.96, 0.76, 0.44);
        specStrength = 0.06;
        atmoStrength = 0.55;
      } else if (uPlanetType == 8) {
        // 8. Jungle Super-Earth: lush emerald-jade canopy continents & humid teal seas
        float h = fbm(p * 3.5);
        float isLand = smoothstep(0.42, 0.46, h);
        vec3 sea = vec3(0.04, 0.28, 0.36);
        vec3 canopy = mix(vec3(0.06, 0.34, 0.16), vec3(0.22, 0.62, 0.28), fbm(p * 9.0));
        albedo = mix(sea, canopy, isLand);
        float clouds = smoothstep(0.50, 0.72, fbm(p * 5.0 + vec3(uTime * 0.014, 0.0, 0.0)));
        albedo = mix(albedo, vec3(0.92, 0.98, 0.96), clouds * 0.62);
        useN = normalize(mix(n, bumpN, isLand * 0.7));
        specStrength = mix(0.45, 0.05, isLand);
        atmoColor = vec3(0.32, 0.90, 0.72);
      } else if (uPlanetType == 9) {
        // 9. Savanna Steppe: warm terracotta/amber plains & turquoise inland seas
        float h = fbm(p * 3.6);
        float isLand = smoothstep(0.44, 0.48, h);
        albedo = mix(vec3(0.08, 0.38, 0.52), mix(vec3(0.68, 0.52, 0.24), vec3(0.46, 0.52, 0.22), fbm(p * 8.0)), isLand);
        useN = normalize(mix(n, bumpN, isLand * 0.8));
        atmoColor = vec3(0.52, 0.82, 0.94);
        specStrength = mix(0.42, 0.07, isLand);
      } else if (uPlanetType == 10) {
        // 10. Iron Rust (Demirtaşı): Mars-like rust-iron strata, canyon ridges, dusty caps
        float h = fbm(p * 4.6);
        float band = sin(p.y * 12.0 + h * 4.5) * 0.5 + 0.5;
        albedo = mix(vec3(0.34, 0.12, 0.07), vec3(0.82, 0.40, 0.22), h * 0.68 + band * 0.32);
        albedo = mix(albedo, vec3(0.88, 0.86, 0.84), smoothstep(0.84, 0.93, abs(p.y)));
        useN = bumpN;
        atmoColor = vec3(0.92, 0.48, 0.28);
        specStrength = 0.07;
      } else if (uPlanetType == 11) {
        // 11. Bioluminescent World: deep indigo twilight world with glowing cyan-violet flora
        float h = fbm(p * 4.0);
        float isLand = smoothstep(0.48, 0.53, h);
        albedo = mix(vec3(0.05, 0.07, 0.22), vec3(0.14, 0.12, 0.34), isLand);
        float bio = smoothstep(0.58, 0.78, fbm(p * 10.0)) * isLand;
        emissive = mix(vec3(0.08, 0.92, 0.85), vec3(0.68, 0.28, 1.0), h0) * bio * 0.75;
        useN = normalize(mix(n, bumpN, isLand * 0.75));
        atmoColor = vec3(0.48, 0.52, 1.0);
        specStrength = mix(0.45, 0.08, isLand);
      } else if (uPlanetType == 12) {
        // 12. Tidally Locked Eyeball World: scorched sunward eye, green twilight ring, frozen night side
        float sunFace = dot(n, l);
        float h = fbm(p * 4.2);
        vec3 hotEye = mix(vec3(0.76, 0.46, 0.20), vec3(0.92, 0.76, 0.48), h);
        vec3 twilight = mix(vec3(0.06, 0.26, 0.48), vec3(0.16, 0.52, 0.30), smoothstep(0.48, 0.54, h));
        vec3 frozen = mix(vec3(0.55, 0.72, 0.86), vec3(0.90, 0.96, 1.0), h);
        albedo = mix(frozen, twilight, smoothstep(-0.12, 0.18, sunFace));
        albedo = mix(albedo, hotEye, smoothstep(0.32, 0.62, sunFace));
        useN = bumpN;
        atmoColor = vec3(0.58, 0.84, 1.0);
        specStrength = 0.28;
      } else if (uPlanetType == 13) {
        // 13. Blue Gas Giant (Mavi Dev): Neptune-like cobalt bands & bright storm swirls
        float swirl = fbm(p * 4.2 + vec3(uTime * 0.01, 0.0, 0.0));
        float bands = sin(p.y * 18.0 + swirl * 4.0) * 0.5 + 0.5;
        albedo = mix(vec3(0.09, 0.22, 0.46), vec3(0.48, 0.76, 0.96), bands);
        albedo = mix(albedo, vec3(0.80, 0.92, 1.0), smoothstep(0.66, 0.84, swirl) * 0.60);
        atmoColor = vec3(0.42, 0.78, 1.0);
        specStrength = 0.14;
      } else if (uPlanetType == 14) {
        // 14. Gold Ringed Giant (Saturn): warm champagne-ochre equatorial bands
        float swirl = fbm(p * 3.6 + vec3(uTime * 0.008, 0.0, 0.0));
        float bands = sin(p.y * 22.0 + swirl * 2.4) * 0.5 + 0.5;
        albedo = mix(vec3(0.66, 0.54, 0.34), vec3(0.94, 0.86, 0.66), bands);
        albedo = mix(albedo, vec3(0.48, 0.36, 0.22), smoothstep(0.75, 0.95, abs(p.y)) * 0.55);
        atmoColor = vec3(0.95, 0.84, 0.58);
        specStrength = 0.12;
      } else if (uPlanetType == 15) {
        // 15. Crimson Storm Giant (Jupiter): rust/cream turbulent belts & storm eddies
        float swirl = fbm(p * 5.0 + vec3(uTime * 0.014, 0.0, 0.0));
        float bands = sin(p.y * 24.0 + swirl * 4.2) * 0.5 + 0.5;
        albedo = mix(vec3(0.64, 0.26, 0.14), vec3(0.94, 0.84, 0.70), bands);
        albedo = mix(albedo, vec3(0.84, 0.22, 0.10), smoothstep(0.68, 0.82, swirl) * 0.65);
        atmoColor = vec3(0.96, 0.62, 0.40);
        specStrength = 0.12;
      } else if (uPlanetType == 16) {
        // 16. Emerald Gas Giant: exotic jade-teal swirling ammonia clouds
        float swirl = fbm(p * 4.4 + vec3(uTime * 0.012, 0.0, 0.0));
        float bands = sin(p.y * 19.0 + swirl * 3.8) * 0.5 + 0.5;
        albedo = mix(vec3(0.06, 0.36, 0.30), vec3(0.34, 0.84, 0.68), bands);
        albedo = mix(albedo, vec3(0.78, 0.98, 0.90), smoothstep(0.68, 0.85, swirl) * 0.5);
        atmoColor = vec3(0.32, 0.95, 0.76);
        specStrength = 0.14;
      } else if (uPlanetType == 17) {
        // 17. Ice World (Buzul): cryo-ice fractured shell with cyan subsurface rifts
        float h = fbm(p * 5.4);
        float crack = smoothstep(0.45, 0.51, abs(h - 0.5) * 4.2);
        albedo = mix(vec3(0.24, 0.50, 0.68), vec3(0.86, 0.95, 1.0), crack);
        useN = bumpN;
        atmoColor = vec3(0.58, 0.90, 1.0);
        specStrength = 0.42;
      } else if (uPlanetType == 18) {
        // 18. Methane Tundra (Titan): amber haze over dark hydrocarbon seas & frost
        float h = fbm(p * 4.6);
        float sea = smoothstep(0.44, 0.49, h);
        albedo = mix(vec3(0.10, 0.12, 0.18), vec3(0.68, 0.52, 0.32), sea);
        float haze = fbm(p * 3.2 + vec3(uTime * 0.009, 0.0, 0.0));
        albedo = mix(albedo, vec3(0.86, 0.64, 0.34), haze * 0.45);
        atmoColor = vec3(0.96, 0.68, 0.32);
        specStrength = mix(0.48, 0.08, sea);
        atmoStrength = 1.0;
      } else {
        // 19. Rocky Moon (Kaya): sharp cratered lunar surface with basalt maria
        float h = fbm(p * 5.2);
        float c2 = noise(p * 12.0);
        float craters = smoothstep(0.20, 0.42, c2);
        albedo = mix(vec3(0.28, 0.26, 0.25), vec3(0.72, 0.69, 0.65), h * 0.62 + craters * 0.38);
        useN = bumpN;
        atmoColor = vec3(0.65, 0.68, 0.72);
        specStrength = 0.05;
        atmoStrength = 0.18;
      }

      float ndl = dot(useN, l);
      float diffuse = smoothstep(-0.32, 0.78, ndl);
      float fillLight = max(0.0, dot(useN, normalize(vec3(-0.55, 0.35, -0.75)))) * 0.22;
      float fresnel = pow(1.0 - max(0.0, dot(n, v)), 2.8);
      vec3 halfVec = normalize(l + v);
      float spec = pow(max(0.0, dot(useN, halfVec)), 36.0) * specStrength * max(0.0, ndl);

      vec3 lit = albedo * (0.11 + diffuse * 0.96 + fillLight) + vec3(1.0, 0.96, 0.88) * spec + emissive;
      float atmoMask = fresnel * smoothstep(-0.45, 0.55, dot(n, l));
      vec3 finalColor = lit + atmoColor * atmoMask * atmoStrength;
      result = vec4(finalColor, 1.0);
    }

void main(){
  shade();
  result.rgb = pow(max(result.rgb,vec3(0.0)),vec3(2.2));
}
