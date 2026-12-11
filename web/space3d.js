// YÖRÜNGE — Zero-Dependency WebGL 3D Engine: Detailed Planets, 3D Rings & Starfleet-Style Hull-Plated 3D Starbases
(() => {
  // --- Vertex & Fragment Shaders ---
  const VS_PLANET = `
    attribute vec3 aPos;
    attribute vec3 aNorm;
    uniform mat4 uProj;
    uniform vec3 uCamPos;
    uniform vec3 uCamRight;
    uniform vec3 uCamUp;
    uniform vec3 uCamFwd;
    uniform vec3 uObjPos;
    uniform float uRadius;
    uniform float uSpin;
    varying vec3 vObjPos;
    varying vec3 vWorldNorm;
    varying vec3 vViewDir;

    void main() {
      float c = cos(uSpin);
      float s = sin(uSpin);
      vec3 rotPos = vec3(aPos.x * c + aPos.z * s, aPos.y, -aPos.x * s + aPos.z * c);
      vec3 rotNorm = normalize(vec3(aNorm.x * c + aNorm.z * s, aNorm.y, -aNorm.x * s + aNorm.z * c));
      vec3 worldPos = uObjPos + rotPos * uRadius;
      vec3 rel = worldPos - uCamPos;
      vec3 viewPos = vec3(dot(rel, uCamRight), dot(rel, uCamUp), dot(rel, uCamFwd));
      vObjPos = aPos;
      vWorldNorm = rotNorm;
      vViewDir = normalize(uCamPos - worldPos);
      gl_Position = uProj * vec4(viewPos, 1.0);
    }
  `;

  const FS_PLANET = `
    precision highp float;
    uniform vec3 uSunDir;
    uniform vec3 uStarColor;
    uniform int uPlanetType; // 0..19 (20 astrophysical planet archetypes) + 20 = 3D Star!
    uniform float uTime;
    varying vec3 vObjPos;
    varying vec3 vWorldNorm;
    varying vec3 vViewDir;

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

    void main() {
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
        gl_FragColor = vec4(surf + uStarColor * limb * 0.52, 1.0);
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
      gl_FragColor = vec4(finalColor, 1.0);
    }
  `;

  const VS_RING = `
    attribute vec3 aPos;
    uniform mat4 uProj;
    uniform vec3 uCamPos;
    uniform vec3 uCamRight;
    uniform vec3 uCamUp;
    uniform vec3 uCamFwd;
    uniform vec3 uObjPos;
    uniform float uRadius;
    varying vec3 vLocalPos;
    varying vec3 vWorldPos;

    void main() {
      float tx = 0.38;
      float tz = -0.24;
      vec3 p = aPos;
      p = vec3(p.x, p.y * cos(tx) - p.z * sin(tx), p.y * sin(tx) + p.z * cos(tx));
      p = vec3(p.x * cos(tz) - p.y * sin(tz), p.x * sin(tz) + p.y * cos(tz), p.z);
      vec3 worldPos = uObjPos + p * uRadius;
      vec3 rel = worldPos - uCamPos;
      vec3 viewPos = vec3(dot(rel, uCamRight), dot(rel, uCamUp), dot(rel, uCamFwd));
      vLocalPos = aPos;
      vWorldPos = worldPos;
      gl_Position = uProj * vec4(viewPos, 1.0);
    }
  `;

  const FS_RING = `
    precision highp float;
    uniform vec3 uObjPos;
    uniform float uRadius;
    uniform vec3 uSunDir;
    uniform vec3 uRingColor;
    varying vec3 vLocalPos;
    varying vec3 vWorldPos;

    void main() {
      float r = length(vLocalPos.xz);
      float t = (r - 1.38) / (2.25 - 1.38);
      if (t < 0.0 || t > 1.0) discard;

      float bands = 0.55 + 0.45 * sin(t * 44.0) * cos(t * 19.0);
      float gap = smoothstep(0.03, 0.08, abs(t - 0.58));
      float edgeFade = smoothstep(0.0, 0.12, t) * smoothstep(1.0, 0.85, t);
      float alpha = edgeFade * gap * (0.28 + bands * 0.44);

      vec3 rel = vWorldPos - uObjPos;
      vec3 sun = normalize(uSunDir);
      float proj = dot(rel, sun);
      float shadow = 1.0;
      if (proj < 0.0) {
        vec3 perp = rel - sun * proj;
        float d = length(perp) / uRadius;
        shadow = smoothstep(0.95, 1.08, d);
      }

      vec3 col = uRingColor * (0.22 + 0.78 * shadow) * (0.75 + bands * 0.35);
      gl_FragColor = vec4(col, alpha);
    }
  `;

  // --- Detailed Sci-Fi Hull-Plated & Lit-Window 3D Station Shader ---
  const VS_STATION = `
    attribute vec3 aPos;
    attribute vec3 aNorm;
    attribute vec4 aColor; // rgb = base hull/glow color, a = material code: 0.0=hull, 0.25=windowed hull, 0.95=emissive glow
    uniform mat4 uProj;
    uniform vec3 uCamPos;
    uniform vec3 uCamRight;
    uniform vec3 uCamUp;
    uniform vec3 uCamFwd;
    uniform vec3 uObjPos;
    uniform float uRadius;
    uniform float uSpin;
    varying vec3 vLocalPos;
    varying vec3 vLocalNorm;
    varying vec3 vWorldNorm;
    varying vec3 vViewDir;
    varying vec4 vColor;

    void main() {
      float c = cos(uSpin);
      float s = sin(uSpin);
      // Hero 3/4 tilt so players see full top & side architectural detail as they approach
      float tilt = 0.42;
      float ct = cos(tilt), st = sin(tilt);
      vec3 p = vec3(aPos.x * c + aPos.z * s, aPos.y, -aPos.x * s + aPos.z * c);
      vec3 n = vec3(aNorm.x * c + aNorm.z * s, aNorm.y, -aNorm.x * s + aNorm.z * c);
      p = vec3(p.x, p.y * ct - p.z * st, p.y * st + p.z * ct);
      n = normalize(vec3(n.x, n.y * ct - n.z * st, n.y * st + n.z * ct));

      vec3 worldPos = uObjPos + p * uRadius;
      vec3 rel = worldPos - uCamPos;
      vec3 viewPos = vec3(dot(rel, uCamRight), dot(rel, uCamUp), dot(rel, uCamFwd));
      vLocalPos = aPos;
      vLocalNorm = normalize(aNorm);
      vWorldNorm = n;
      vViewDir = normalize(uCamPos - worldPos);
      vColor = aColor;
      gl_Position = uProj * vec4(viewPos, 1.0);
    }
  `;

  const FS_STATION = `
    precision highp float;
    uniform vec3 uSunDir;
    uniform sampler2D uHullTex;
    varying vec3 vLocalPos;
    varying vec3 vLocalNorm;
    varying vec3 vWorldNorm;
    varying vec3 vViewDir;
    varying vec4 vColor;

    float hash2(vec2 p) {
      return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
    }

    float luma(vec3 c) {
      return dot(c, vec3(0.299, 0.587, 0.114));
    }

    void main() {
      vec3 n = normalize(vWorldNorm);
      vec3 l = normalize(uSunDir);
      vec3 v = normalize(vViewDir);
      float matCode = vColor.a;

      // Glowing emissive elements (shuttlebay forcefields, molten smelters, subspace dishes, docking beacons)
      if (matCode > 0.7) {
        float ndv = max(0.0, dot(n, v));
        float grid = 0.86 + 0.14 * smoothstep(-0.4, 0.7, sin(vLocalPos.x * 75.0 + vLocalPos.z * 75.0));
        vec3 core = mix(vColor.rgb * 0.78, vec3(0.92, 0.98, 1.0), pow(ndv, 2.0) * 0.42);
        gl_FragColor = vec4(core * grid * 1.08, 1.0);
        return;
      }

      // Glossy smoked-glass observation domes / skylights (matCode ~ 0.5)
      if (matCode > 0.4 && matCode <= 0.65) {
        float ndv = max(0.0, dot(n, v));
        float fresnel = pow(1.0 - ndv, 2.8);
        vec3 halfVec = normalize(l + v);
        float specSun = pow(max(0.0, dot(n, halfVec)), 120.0) * 1.45;
        vec3 glassCol = vec3(0.03, 0.05, 0.08) + vec3(0.45, 0.62, 0.80) * fresnel * 0.70 + vec3(0.95, 0.98, 1.0) * specSun;
        gl_FragColor = vec4(glassCol, 1.0);
        return;
      }

      // Smooth 3D Triplanar Metallic Hull Plating Texture + Micro-Bump Relief!
      vec3 an = abs(normalize(vLocalNorm));
      vec3 blend = pow(an, vec3(4.0));
      blend /= (blend.x + blend.y + blend.z + 0.0001);
      float tileScale = 1.85;
      vec2 uvX = vLocalPos.zy * tileScale;
      vec2 uvY = vLocalPos.xz * tileScale;
      vec2 uvZ = vLocalPos.xy * tileScale;
      vec3 tx = texture2D(uHullTex, uvX).rgb;
      vec3 ty = texture2D(uHullTex, uvY).rgb;
      vec3 tz = texture2D(uHullTex, uvZ).rgb;
      vec3 texCol = tx * blend.x + ty * blend.y + tz * blend.z;

      vec2 domUV = an.y > 0.58 ? uvY : (an.x > an.z ? uvX : uvZ);
      float eps = 0.0028;
      float h0 = luma(texture2D(uHullTex, domUV).rgb);
      float hx = luma(texture2D(uHullTex, domUV + vec2(eps, 0.0)).rgb);
      float hy = luma(texture2D(uHullTex, domUV + vec2(0.0, eps)).rgb);
      vec3 bumpN = normalize(n + vec3(h0 - hx, h0 - hy, 0.0) * 0.72);

      float texLuma = luma(texCol);
      vec3 detailTint = mix(vec3(1.0), texCol * 1.34, 0.78);
      vec3 hullAlbedo = vColor.rgb * detailTint;

      // Crisp Architectural Viewport Windows on vertical hull walls (matCode ~ 0.25)
      float winMask = 0.0;
      if (matCode > 0.15 && an.y < 0.45) {
        vec2 triUV = an.x > an.z ? vLocalPos.zy : vLocalPos.xy;
        vec2 wUV = vec2(triUV.x * 38.0, vLocalPos.y * 32.0);
        vec2 wc = floor(wUV);
        vec2 wf = fract(wUV);
        vec2 pane = 1.0 - smoothstep(vec2(0.18, 0.10), vec2(0.28, 0.18), abs(wf - 0.5));
        float inPane = pane.x * pane.y;
        float deckRow = step(0.32, hash2(vec2(0.0, wc.y * 1.7)));
        float lit = step(0.40, hash2(wc + vec2(5.1, 2.7)));
        winMask = inPane * deckRow * lit;
      }

      // Machined 3-Point Metallic Aerospace Lighting
      float keyLight = max(0.0, dot(bumpN, l));
      float fillLight = max(0.0, dot(bumpN, normalize(vec3(-0.4, 0.5, -0.7)))) * 0.24;
      float backRim = pow(1.0 - max(0.0, dot(n, v)), 3.2) * (0.04 + 0.16 * keyLight);
      vec3 halfVec = normalize(l + v);
      float specMask = clamp(texLuma * 1.30, 0.25, 1.15);
      float spec = pow(max(0.0, dot(bumpN, halfVec)), 64.0) * 0.48 * specMask * keyLight;

      float rad = length(vLocalPos.xz);
      float ao = 0.78 + 0.22 * clamp(rad * 0.65 + abs(vLocalPos.y) * 0.8, 0.0, 1.0);
      vec3 lit = hullAlbedo * (0.17 + keyLight * 0.75 + fillLight) * ao
               + vec3(0.88, 0.94, 1.0) * spec
               + vec3(0.38, 0.72, 0.96) * backRim;

      lit = lit / (lit + vec3(0.45)) * 1.32;

      vec3 winColor = vec3(1.0, 0.86, 0.56);
      vec3 finalCol = mix(lit, winColor, winMask * 0.92);
      gl_FragColor = vec4(finalCol, 1.0);
    }
  `;

  // --- Oriented 3D Ship Vertex & Textured Triplanar PBR Fragment Shader ---
  const VS_SHIP = `
    attribute vec3 aPos;
    attribute vec3 aNorm;
    attribute vec4 aColor;
    uniform mat4 uProj;
    uniform vec3 uCamPos;
    uniform vec3 uCamRight;
    uniform vec3 uCamUp;
    uniform vec3 uCamFwd;
    uniform vec3 uObjPos;
    uniform vec3 uObjRight;
    uniform vec3 uObjUp;
    uniform vec3 uObjFwd;
    uniform float uScale;
    varying vec3 vLocalPos;
    varying vec3 vLocalNorm;
    varying vec3 vWorldNorm;
    varying vec3 vViewDir;
    varying vec4 vColor;

    void main() {
      vec3 worldOffset = (uObjRight * aPos.x + uObjUp * aPos.y + uObjFwd * aPos.z) * uScale;
      vec3 worldPos = uObjPos + worldOffset;
      vec3 worldNorm = normalize(uObjRight * aNorm.x + uObjUp * aNorm.y + uObjFwd * aNorm.z);
      vec3 rel = worldPos - uCamPos;
      vec3 viewPos = vec3(dot(rel, uCamRight), dot(rel, uCamUp), dot(rel, uCamFwd));
      vLocalPos = aPos;
      vLocalNorm = normalize(aNorm);
      vWorldNorm = worldNorm;
      vViewDir = normalize(uCamPos - worldPos);
      vColor = aColor;
      gl_Position = uProj * vec4(viewPos, 1.0);
    }
  `;

  const FS_SHIP = `
    precision highp float;
    uniform vec3 uSunDir;
    uniform float uTime;
    uniform sampler2D uHullTex;
    varying vec3 vLocalPos;
    varying vec3 vLocalNorm;
    varying vec3 vWorldNorm;
    varying vec3 vViewDir;
    varying vec4 vColor;

    float hash2(vec2 p) {
      return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
    }

    float luma(vec3 c) {
      return dot(c, vec3(0.299, 0.587, 0.114));
    }

    void main() {
      vec3 n = normalize(vWorldNorm);
      vec3 l = normalize(uSunDir);
      vec3 v = normalize(vViewDir);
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
        gl_FragColor = vec4(plasma + vec3(0.85, 0.96, 1.0) * glassSpec + vec3(0.08, 0.35, 0.75) * fresnel, 1.0);
        return;
      }

      // Hot-Core Plasma Thrusters, Deflector Dishes & Beacons (matCode > 0.90)
      if (matCode > 0.90) {
        float ndv = max(0.0, dot(n, v));
        float vanes = 0.84 + 0.16 * smoothstep(-0.4, 0.7, sin(vLocalPos.x * 130.0 + vLocalPos.y * 90.0));
        float pulse = 0.95 + 0.05 * sin(uTime * 6.5 + vLocalPos.x * 12.0);
        // Deep blue-cyan rim -> hot white-cyan center core!
        vec3 hotCore = mix(vColor.rgb * 0.72, vec3(0.90, 0.99, 1.0), pow(ndv, 1.6) * 0.65);
        gl_FragColor = vec4(hotCore * vanes * pulse * 1.12, 1.0);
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
        gl_FragColor = vec4(glassCol, 1.0);
        return;
      }

      // Smooth 3D Triplanar Sampling of Sleek Brushed-Titanium Hull Texture
      vec3 an = abs(vLocalNorm);
      vec3 blend = pow(an, vec3(4.0));
      blend /= (blend.x + blend.y + blend.z + 0.0001);
      float tileScale = 1.25;
      vec2 uvX = vLocalPos.zy * tileScale;
      vec2 uvY = vLocalPos.xz * tileScale;
      vec2 uvZ = vLocalPos.xy * tileScale;
      vec3 tx = texture2D(uHullTex, uvX).rgb;
      vec3 ty = texture2D(uHullTex, uvY).rgb;
      vec3 tz = texture2D(uHullTex, uvZ).rgb;
      vec3 texCol = tx * blend.x + ty * blend.y + tz * blend.z;

      // Crisp subtle machined micro-relief (taut aerospace alloy, never puffy!)
      vec2 domUV = an.y > 0.58 ? uvY : (an.x > an.z ? uvX : uvZ);
      float eps = 0.0025;
      float h0 = luma(texture2D(uHullTex, domUV).rgb);
      float hx = luma(texture2D(uHullTex, domUV + vec2(eps, 0.0)).rgb);
      float hy = luma(texture2D(uHullTex, domUV + vec2(0.0, eps)).rgb);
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
      gl_FragColor = vec4(finalCol, 1.0);
    }
  `;

  // --- Procedural 3D Geometry Builders ---
  function createSphereData(latBands, lonBands) {
    const pos = [], norm = [], idx = [];
    for (let lat = 0; lat <= latBands; lat++) {
      const theta = (lat * Math.PI) / latBands;
      const sinT = Math.sin(theta), cosT = Math.cos(theta);
      for (let lon = 0; lon <= lonBands; lon++) {
        const phi = (lon * 2 * Math.PI) / lonBands;
        const x = Math.cos(phi) * sinT, y = cosT, z = Math.sin(phi) * sinT;
        pos.push(x, y, z);
        norm.push(x, y, z);
      }
    }
    for (let lat = 0; lat < latBands; lat++) {
      for (let lon = 0; lon < lonBands; lon++) {
        const a = lat * (lonBands + 1) + lon;
        const b = a + lonBands + 1;
        idx.push(a, b, a + 1, b, b + 1, a + 1);
      }
    }
    return { pos: new Float32Array(pos), norm: new Float32Array(norm), idx: new Uint16Array(idx) };
  }

  function createRingData(innerR, outerR, segs) {
    const pos = [], idx = [];
    for (let i = 0; i <= segs; i++) {
      const a = (i / segs) * Math.PI * 2;
      const c = Math.cos(a), s = Math.sin(a);
      pos.push(c * innerR, 0, s * innerR, c * outerR, 0, s * outerR);
    }
    for (let i = 0; i < segs; i++) {
      const a = i * 2;
      idx.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
    }
    return { pos: new Float32Array(pos), idx: new Uint16Array(idx) };
  }

  class StationMeshBuilder {
    constructor() {
      this.pos = [];
      this.norm = [];
      this.col = [];
      this.idx = [];
    }

    _v(x, y, z, nx, ny, nz, rgba) {
      const id = this.pos.length / 3;
      this.pos.push(x, y, z);
      const l = Math.hypot(nx, ny, nz) || 1;
      this.norm.push(nx / l, ny / l, nz / l);
      this.col.push(rgba[0], rgba[1], rgba[2], rgba[3]);
      return id;
    }

    // Surface of revolution (Lathe) — emits clean per-band colors & smooth normals (zero diagonal color sawteeth!)
    addLathe(profile, segs, defaultRgba) {
      const rings = profile.length;
      const rNorm = profile.map((_, r) => {
        const prev = profile[Math.max(0, r - 1)];
        const next = profile[Math.min(rings - 1, r + 1)];
        const dr = next[0] - prev[0];
        const dy = next[1] - prev[1];
        const nLen = Math.hypot(dy, dr) || 1;
        return [dy / nLen, -dr / nLen];
      });
      for (let r = 0; r < rings - 1; r++) {
        const [rad0, y0, col0] = profile[r];
        const [rad1, y1] = profile[r + 1];
        const rgba = col0 || defaultRgba;
        const [nr0, ny0] = rNorm[r];
        const [nr1, ny1] = rNorm[r + 1];
        const base = this.pos.length / 3;
        for (let i = 0; i <= segs; i++) {
          const a = (i / segs) * Math.PI * 2;
          const c = Math.cos(a), s = Math.sin(a);
          this._v(c * rad0, y0, s * rad0, c * nr0, ny0, s * nr0, rgba);
          this._v(c * rad1, y1, s * rad1, c * nr1, ny1, s * nr1, rgba);
        }
        for (let i = 0; i < segs; i++) {
          const a = base + i * 2;
          this.idx.push(a, a + 2, a + 1, a + 1, a + 2, a + 3);
        }
      }
    }

    // Offset vertical Lathe (around Y axis at cx, cz) — clean per-band colors, zero sawtooth edges!
    addOffsetLatheY(cx, cz, profile, segs, defaultRgba) {
      const rings = profile.length;
      const rNorm = profile.map((_, r) => {
        const prev = profile[Math.max(0, r - 1)];
        const next = profile[Math.min(rings - 1, r + 1)];
        const dr = next[0] - prev[0];
        const dy = next[1] - prev[1];
        const nLen = Math.hypot(dy, dr) || 1;
        return [dy / nLen, -dr / nLen];
      });
      for (let r = 0; r < rings - 1; r++) {
        const [rad0, y0, col0] = profile[r];
        const [rad1, y1] = profile[r + 1];
        const rgba = col0 || defaultRgba;
        const [nr0, ny0] = rNorm[r];
        const [nr1, ny1] = rNorm[r + 1];
        const base = this.pos.length / 3;
        for (let i = 0; i <= segs; i++) {
          const a = (i / segs) * Math.PI * 2;
          const c = Math.cos(a), s = Math.sin(a);
          this._v(cx + c * rad0, y0, cz + s * rad0, c * nr0, ny0, s * nr0, rgba);
          this._v(cx + c * rad1, y1, cz + s * rad1, c * nr1, ny1, s * nr1, rgba);
        }
        for (let i = 0; i < segs; i++) {
          const a = base + i * 2;
          this.idx.push(a, a + 2, a + 1, a + 1, a + 2, a + 3);
        }
      }
    }

    // Horizontal Lathe along Z axis (forward = +Z, centered at cx, cy) — clean per-band colors, zero sawteeth!
    addLatheZ(cx, cy, profile, segs, defaultRgba) {
      const rings = profile.length;
      const rNorm = profile.map((_, r) => {
        const prev = profile[Math.max(0, r - 1)];
        const next = profile[Math.min(rings - 1, r + 1)];
        const dr = ((next[0] + next[1]) - (prev[0] + prev[1])) * 0.5;
        const dz = next[2] - prev[2];
        const nLen = Math.hypot(dz, dr) || 1;
        return [dz / nLen, -dr / nLen];
      });
      for (let r = 0; r < rings - 1; r++) {
        const [rx0, ry0, z0, col0] = profile[r];
        const [rx1, ry1, z1] = profile[r + 1];
        const rgba = col0 || defaultRgba;
        const [nr0, nz0] = rNorm[r];
        const [nr1, nz1] = rNorm[r + 1];
        const base = this.pos.length / 3;
        for (let i = 0; i <= segs; i++) {
          const a = (i / segs) * Math.PI * 2;
          const c = Math.cos(a), s = Math.sin(a);
          this._v(cx + c * rx0, cy + s * ry0, z0, c * nr0, s * nr0, nz0, rgba);
          this._v(cx + c * rx1, cy + s * ry1, z1, c * nr1, s * nr1, nz1, rgba);
        }
        for (let i = 0; i < segs; i++) {
          const a = base + i * 2;
          this.idx.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
        }
      }
    }

    // CAD-Grade Symmetric Cross-Section Loft along Z (stern -> bow).
    // Each station = { z, halfPts: [[x0,y0], [x1,y1], ..., [xK,yK]], segStyles: [[rgba, smoothGroup], ...] }
    // where x0 = 0 (bottom center), x1..x_{K-1} >= 0 (starboard perimeter), xK = 0 (top center),
    // and segStyles has length K (one [rgba, group] per segment along the half-ring).
    // Produces smooth averaged normals within identical smoothGroups and crisp creases between groups,
    // plus flat -Z / +Z endcaps with clean axial normals (zero polar pinch artifacts!).
    addSymLoftZ(stations, backCapRgba, frontCapRgba) {
      const S = stations.length;
      if (S < 2) return;
      const K = stations[0].halfPts.length - 1; // segments per half
      const N = K * 2; // total perimeter segments around full closed ring

      // Build full closed ring of N points + N segment styles at each station (CCW in x,y: bottom -> +X -> top -> -X)
      const rings = stations.map((st) => {
        const pts = [];
        const styles = [];
        for (let k = 0; k < K; k++) {
          pts.push([st.halfPts[k][0], st.halfPts[k][1]]);
          styles.push(st.segStyles[k]);
        }
        for (let k = K; k > 0; k--) {
          pts.push([-st.halfPts[k][0], st.halfPts[k][1]]);
          styles.push(st.segStyles[k - 1]);
        }
        return { z: st.z, pts, styles };
      });

      // Compute face normals for every quad [s][i] (s in 0..S-2, i in 0..N-1)
      const qNorm = [];
      for (let s = 0; s < S - 1; s++) {
        const row = [];
        const z0 = rings[s].z, z1 = rings[s + 1].z;
        for (let i = 0; i < N; i++) {
          const i1 = (i + 1) % N;
          const a0 = rings[s].pts[i], a1 = rings[s].pts[i1];
          const b0 = rings[s + 1].pts[i], b1 = rings[s + 1].pts[i1];
          // Perimeter tangent t (average of back & front edge) and forward tangent f (average of left & right edge)
          const tx = (a1[0] - a0[0]) + (b1[0] - b0[0]);
          const ty = (a1[1] - a0[1]) + (b1[1] - b0[1]);
          const tz = 0;
          const fx = ((b0[0] - a0[0]) + (b1[0] - a1[0])) * 0.5;
          const fy = ((b0[1] - a0[1]) + (b1[1] - a1[1])) * 0.5;
          const fz = z1 - z0;
          // Outward normal = t x f
          let nx = ty * fz - tz * fy;
          let ny = tz * fx - tx * fz;
          let nz = tx * fy - ty * fx;
          const l = Math.hypot(nx, ny, nz) || 1;
          row.push([nx / l, ny / l, nz / l]);
        }
        qNorm.push(row);
      }

      // Emit each quad with smooth-group-aware corner normals (smooth across matching group, sharp across creases!)
      const cornerNorm = (sVert, iVert, group) => {
        let sx = 0, sy = 0, sz = 0;
        for (const ds of [-1, 0]) {
          const qs = sVert + ds;
          if (qs < 0 || qs >= S - 1) continue;
          for (const di of [-1, 0]) {
            const qi = (iVert + di + N) % N;
            if (rings[qs].styles[qi][1] === group) {
              const fn = qNorm[qs][qi];
              sx += fn[0]; sy += fn[1]; sz += fn[2];
            }
          }
        }
        const l = Math.hypot(sx, sy, sz) || 1;
        return [sx / l, sy / l, sz / l];
      };

      for (let s = 0; s < S - 1; s++) {
        const z0 = rings[s].z, z1 = rings[s + 1].z;
        for (let i = 0; i < N; i++) {
          const i1 = (i + 1) % N;
          const [rgba, grp] = rings[s].styles[i];
          const p00 = rings[s].pts[i], p01 = rings[s].pts[i1];
          const p10 = rings[s + 1].pts[i], p11 = rings[s + 1].pts[i1];
          const n00 = cornerNorm(s, i, grp);
          const n01 = cornerNorm(s, i1, grp);
          const n10 = cornerNorm(s + 1, i, grp);
          const n11 = cornerNorm(s + 1, i1, grp);
          const base = this.pos.length / 3;
          this._v(p00[0], p00[1], z0, n00[0], n00[1], n00[2], rgba);
          this._v(p01[0], p01[1], z0, n01[0], n01[1], n01[2], rgba);
          this._v(p11[0], p11[1], z1, n11[0], n11[1], n11[2], rgba);
          this._v(p10[0], p10[1], z1, n10[0], n10[1], n10[2], rgba);
          this.idx.push(base, base + 2, base + 1, base, base + 3, base + 2);
        }
      }

      // Flat axial endcaps (-Z stern, +Z bow) so noses & tails never have pinched radial normal dots!
      const addCap = (ring, nz, capCol) => {
        if (!capCol) return;
        let cx = 0, cy = 0;
        for (const p of ring.pts) { cx += p[0]; cy += p[1]; }
        cx /= N; cy /= N;
        const cIdx = this._v(cx, cy, ring.z, 0, 0, nz, capCol);
        const start = this.pos.length / 3;
        for (let i = 0; i < N; i++) {
          this._v(ring.pts[i][0], ring.pts[i][1], ring.z, 0, 0, nz, capCol);
        }
        for (let i = 0; i < N; i++) {
          const i1 = (i + 1) % N;
          if (nz > 0) this.idx.push(cIdx, start + i, start + i1);
          else this.idx.push(cIdx, start + i1, start + i);
        }
      };
      addCap(rings[0], -1, backCapRgba);
      addCap(rings[S - 1], 1, frontCapRgba);
    }

    // Arbitrary 8-corner sloped prism (p0..p3 = back quad BL,BR,TR,TL; p4..p7 = front quad BL,BR,TR,TL)
    addPrism(p0, p1, p2, p3, p4, p5, p6, p7, rgba) {
      const quad = (a, b, c, d) => {
        const ux = b[0] - a[0], uy = b[1] - a[1], uz = b[2] - a[2];
        const vx = d[0] - a[0], vy = d[1] - a[1], vz = d[2] - a[2];
        const nx = uy * vz - uz * vy;
        const ny = uz * vx - ux * vz;
        const nz = ux * vy - uy * vx;
        const base = this.pos.length / 3;
        this._v(a[0], a[1], a[2], nx, ny, nz, rgba);
        this._v(b[0], b[1], b[2], nx, ny, nz, rgba);
        this._v(c[0], c[1], c[2], nx, ny, nz, rgba);
        this._v(d[0], d[1], d[2], nx, ny, nz, rgba);
        this.idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
      };
      quad(p0, p3, p2, p1); // back
      quad(p4, p5, p6, p7); // front
      quad(p3, p7, p6, p2); // top
      quad(p0, p1, p5, p4); // bottom
      quad(p1, p2, p6, p5); // right
      quad(p4, p7, p3, p0); // left
    }

    // Axis-aligned box helper for ships
    addShipBox(cx, cy, cz, sx, sy, sz, rgba) {
      const x0 = cx - sx * 0.5, x1 = cx + sx * 0.5;
      const y0 = cy - sy * 0.5, y1 = cy + sy * 0.5;
      const z0 = cz - sz * 0.5, z1 = cz + sz * 0.5;
      this.addPrism(
        [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
        [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
        rgba
      );
    }

    // Sloped strut / wing / pylon connecting (x0,y0,z0) to (x1,y1,z1) with thickness (thY, thZ)
    addStrut(x0, y0, z0, x1, y1, z1, thY, thZ, rgba) {
      const hy = thY * 0.5, hz = thZ * 0.5;
      this.addPrism(
        [x0, y0 - hy, z0 - hz], [x1, y1 - hy, z1 - hz], [x1, y1 + hy, z1 - hz], [x0, y0 + hy, z0 - hz],
        [x0, y0 - hy, z0 + hz], [x1, y1 - hy, z1 + hz], [x1, y1 + hy, z1 + hz], [x0, y0 + hy, z0 + hz],
        rgba
      );
    }

    // Continuous watertight curved sweeping docking pylon (shared cross-section rings = ZERO gaps!)
    addCurvedPylon(angle, pts, rgba) {
      const ca = Math.cos(angle), sa = Math.sin(angle);
      const tx = -sa, tz = ca;
      const rings = [];

      for (let k = 0; k < pts.length; k++) {
        const [r, y, tr, w] = pts[k];
        const prev = pts[Math.max(0, k - 1)];
        const next = pts[Math.min(pts.length - 1, k + 1)];
        const dr = next[0] - prev[0];
        const dy = next[1] - prev[1];
        const l = Math.hypot(dr, dy) || 1;
        const nr = -dy / l;
        const ny = dr / l;
        const mkPt = (offN, offT) => [
          ca * (r + nr * offN) + tx * offT,
          y + ny * offN,
          sa * (r + nr * offN) + tz * offT,
        ];
        rings.push({
          a: mkPt(tr, -w),
          b: mkPt(tr, w),
          c: mkPt(-tr, w),
          d: mkPt(-tr, -w),
          nOut: [ca * nr, ny, sa * nr],
          nIn: [-ca * nr, -ny, -sa * nr],
        });
      }

      const quad = (p0, p1, p2, p3, n) => {
        const b = this.pos.length / 3;
        this._v(p0[0], p0[1], p0[2], n[0], n[1], n[2], rgba);
        this._v(p1[0], p1[1], p1[2], n[0], n[1], n[2], rgba);
        this._v(p2[0], p2[1], p2[2], n[0], n[1], n[2], rgba);
        this._v(p3[0], p3[1], p3[2], n[0], n[1], n[2], rgba);
        this.idx.push(b, b + 1, b + 2, b, b + 2, b + 3);
      };

      for (let k = 0; k < rings.length - 1; k++) {
        const r0 = rings[k];
        const r1 = rings[k + 1];
        const nOut = [
          (r0.nOut[0] + r1.nOut[0]) * 0.5,
          (r0.nOut[1] + r1.nOut[1]) * 0.5,
          (r0.nOut[2] + r1.nOut[2]) * 0.5,
        ];
        const nIn = [-nOut[0], -nOut[1], -nOut[2]];
        quad(r0.a, r0.b, r1.b, r1.a, nOut);
        quad(r0.c, r0.d, r1.d, r1.c, nIn);
        quad(r0.b, r0.c, r1.c, r1.b, [tx, 0, tz]);
        quad(r0.d, r0.a, r1.a, r1.d, [-tx, 0, -tz]);
      }
      // Cap both ends cleanly
      const first = rings[0];
      const last = rings[rings.length - 1];
      quad(first.d, first.c, first.b, first.a, [0, -1, 0]);
      quad(last.a, last.b, last.c, last.d, [0, 1, 0]);
    }

    // Chamfered architectural Starbase ring (octagonal beveled cross-section + clean sealed endcaps on open C-arcs!)
    addBeveledRing(innerR, outerR, height, bevel, segs, topRgba, sideRgba, yOff = 0, arcStart = 0, arcSpan = Math.PI * 2) {
      const h = height * 0.5;
      const b = Math.min(bevel, (outerR - innerR) * 0.32, h * 0.45);
      // 8-point chamfered cross-section profile in (r, y) going CCW around the ring tube
      const prof = [
        [innerR + b, yOff + h,     0,  1,    topRgba],  // 0: top inner
        [outerR - b, yOff + h,     0,  1,    topRgba],  // 1: top outer
        [outerR,     yOff + h - b, 0.7, 0.7, topRgba],  // 2: outer upper chamfer
        [outerR,     yOff - h + b, 1,  0,    sideRgba], // 3: outer wall bottom
        [outerR - b, yOff - h,     0.7,-0.7, topRgba],  // 4: outer lower chamfer
        [innerR + b, yOff - h,     0, -1,    topRgba],  // 5: bottom inner
        [innerR,     yOff - h + b,-0.7,-0.7, topRgba],  // 6: inner lower chamfer
        [innerR,     yOff + h - b,-1,  0,    sideRgba], // 7: inner wall top
      ];
      const P = prof.length;
      const segNorms = [
        [0, 1], [0.707, 0.707], [1, 0], [0.707, -0.707],
        [0, -1], [-0.707, -0.707], [-1, 0], [-0.707, 0.707],
      ];
      const segCols = [topRgba, topRgba, sideRgba, topRgba, topRgba, topRgba, sideRgba, topRgba];
      for (let i = 0; i < segs; i++) {
        const a0 = arcStart + (i / segs) * arcSpan;
        const a1 = arcStart + ((i + 1) / segs) * arcSpan;
        const c0 = Math.cos(a0), s0 = Math.sin(a0);
        const c1 = Math.cos(a1), s1 = Math.sin(a1);
        for (let k = 0; k < P; k++) {
          const k1 = (k + 1) % P;
          const [r0, y0] = prof[k];
          const [r1, y1] = prof[k1];
          const [nr, ny] = segNorms[k];
          const rgba = segCols[k];
          const base = this.pos.length / 3;
          this._v(c0 * r0, y0, s0 * r0, c0 * nr, ny, s0 * nr, rgba);
          this._v(c0 * r1, y1, s0 * r1, c0 * nr, ny, s0 * nr, rgba);
          this._v(c1 * r1, y1, s1 * r1, c1 * nr, ny, s1 * nr, rgba);
          this._v(c1 * r0, y0, s1 * r0, c1 * nr, ny, s1 * nr, rgba);
          this.idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
        }
      }
      // Seal both ends cleanly if this is an open C-arc!
      if (arcSpan < Math.PI * 2 - 0.01) {
        const addEndCap = (ang, dirSign) => {
          const ca = Math.cos(ang), sa = Math.sin(ang);
          const nx = -sa * dirSign, nz = ca * dirSign;
          const rMid = (innerR + outerR) * 0.5;
          const cIdx = this._v(ca * rMid, yOff, sa * rMid, nx, 0, nz, sideRgba);
          const start = this.pos.length / 3;
          for (let k = 0; k < P; k++) {
            this._v(ca * prof[k][0], prof[k][1], sa * prof[k][0], nx, 0, nz, sideRgba);
          }
          for (let k = 0; k < P; k++) {
            const k1 = (k + 1) % P;
            if (dirSign > 0) this.idx.push(cIdx, start + k, start + k1);
            else this.idx.push(cIdx, start + k1, start + k);
          }
        };
        addEndCap(arcStart, -1);
        addEndCap(arcStart + arcSpan, 1);
      }
    }

    // Flat-beveled architectural Starbase ring (can be full 360 or open C-arc!)
    addFlatRing(innerR, outerR, height, segs, rgba, yOff = 0, arcStart = 0, arcSpan = Math.PI * 2) {
      const h = height * 0.5;
      for (let i = 0; i < segs; i++) {
        const a0 = arcStart + (i / segs) * arcSpan;
        const a1 = arcStart + ((i + 1) / segs) * arcSpan;
        const c0 = Math.cos(a0), s0 = Math.sin(a0);
        const c1 = Math.cos(a1), s1 = Math.sin(a1);

        // Top face
        let b = this.pos.length / 3;
        this._v(c0 * innerR, yOff + h, s0 * innerR, 0, 1, 0, rgba);
        this._v(c0 * outerR, yOff + h, s0 * outerR, 0, 1, 0, rgba);
        this._v(c1 * outerR, yOff + h, s1 * outerR, 0, 1, 0, rgba);
        this._v(c1 * innerR, yOff + h, s1 * innerR, 0, 1, 0, rgba);
        this.idx.push(b, b + 1, b + 2, b, b + 2, b + 3);

        // Bottom face
        b = this.pos.length / 3;
        this._v(c0 * outerR, yOff - h, s0 * outerR, 0, -1, 0, rgba);
        this._v(c0 * innerR, yOff - h, s0 * innerR, 0, -1, 0, rgba);
        this._v(c1 * innerR, yOff - h, s1 * innerR, 0, -1, 0, rgba);
        this._v(c1 * outerR, yOff - h, s1 * outerR, 0, -1, 0, rgba);
        this.idx.push(b, b + 1, b + 2, b, b + 2, b + 3);

        // Outer wall (windows!)
        b = this.pos.length / 3;
        this._v(c0 * outerR, yOff - h, s0 * outerR, c0, 0, s0, rgba);
        this._v(c0 * outerR, yOff + h, s0 * outerR, c0, 0, s0, rgba);
        this._v(c1 * outerR, yOff + h, s1 * outerR, c1, 0, s1, rgba);
        this._v(c1 * outerR, yOff - h, s1 * outerR, c1, 0, s1, rgba);
        this.idx.push(b, b + 1, b + 2, b, b + 2, b + 3);

        // Inner wall (windows!)
        b = this.pos.length / 3;
        this._v(c0 * innerR, yOff + h, s0 * innerR, -c0, 0, -s0, rgba);
        this._v(c0 * innerR, yOff - h, s0 * innerR, -c0, 0, -s0, rgba);
        this._v(c1 * innerR, yOff - h, s1 * innerR, -c1, 0, -s1, rgba);
        this._v(c1 * innerR, yOff + h, s1 * innerR, -c1, 0, -s1, rgba);
        this.idx.push(b, b + 1, b + 2, b, b + 2, b + 3);
      }
    }

    addCylinder(cx, cy, cz, rTop, rBot, height, segs, rgba) {
      const base = this.pos.length / 3;
      const half = height * 0.5;
      for (let i = 0; i <= segs; i++) {
        const a = (i / segs) * Math.PI * 2;
        const c = Math.cos(a), s = Math.sin(a);
        this._v(cx + c * rTop, cy + half, cz + s * rTop, c, 0.12, s, rgba);
        this._v(cx + c * rBot, cy - half, cz + s * rBot, c, -0.12, s, rgba);
      }
      for (let i = 0; i < segs; i++) {
        const a = base + i * 2;
        this.idx.push(a, a + 2, a + 1, a + 1, a + 2, a + 3);
      }
      const topC = this._v(cx, cy + half, cz, 0, 1, 0, rgba);
      const botC = this._v(cx, cy - half, cz, 0, -1, 0, rgba);
      for (let i = 0; i < segs; i++) {
        const a = base + i * 2;
        this.idx.push(topC, a, a + 2);
        this.idx.push(botC, a + 3, a + 1);
      }
    }

    addSphere(cx, cy, cz, rx, ry, rz, segs, rgba) {
      const base = this.pos.length / 3;
      const latB = Math.max(8, Math.floor(segs * 0.6));
      for (let lat = 0; lat <= latB; lat++) {
        const th = (lat * Math.PI) / latB;
        const st = Math.sin(th), ct = Math.cos(th);
        for (let lon = 0; lon <= segs; lon++) {
          const ph = (lon * 2 * Math.PI) / segs;
          const nx = Math.cos(ph) * st, ny = ct, nz = Math.sin(ph) * st;
          this._v(cx + nx * rx, cy + ny * ry, cz + nz * rz, nx, ny, nz, rgba);
        }
      }
      for (let lat = 0; lat < latB; lat++) {
        for (let lon = 0; lon < segs; lon++) {
          const a = base + lat * (segs + 1) + lon;
          const b = a + segs + 1;
          this.idx.push(a, b, a + 1, b, b + 1, a + 1);
        }
      }
    }

    addBox(cx, cy, cz, sx, sy, sz, rotY, rgba) {
      const hx = sx * 0.5, hy = sy * 0.5, hz = sz * 0.5;
      const c = Math.cos(rotY), s = Math.sin(rotY);
      const faces = [
        { n: [0, 0, 1], v: [[-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]] },
        { n: [0, 0, -1], v: [[hx, -hy, -hz], [-hx, -hy, -hz], [-hx, hy, -hz], [hx, hy, -hz]] },
        { n: [1, 0, 0], v: [[hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz]] },
        { n: [-1, 0, 0], v: [[-hx, -hy, -hz], [-hx, -hy, hz], [-hx, hy, hz], [-hx, hy, -hz]] },
        { n: [0, 1, 0], v: [[-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz], [-hx, hy, -hz]] },
        { n: [0, -1, 0], v: [[-hx, -hy, -hz], [hx, -hy, -hz], [hx, -hy, hz], [-hx, -hy, hz]] },
      ];
      for (const f of faces) {
        const b = this.pos.length / 3;
        const rnx = f.n[0] * c + f.n[2] * s;
        const rnz = -f.n[0] * s + f.n[2] * c;
        for (const pt of f.v) {
          const rx = pt[0] * c + pt[2] * s;
          const rz = -pt[0] * s + pt[2] * c;
          this._v(cx + rx, cy + pt[1], cz + rz, rnx, f.n[1], rnz, rgba);
        }
        this.idx.push(b, b + 1, b + 2, b, b + 2, b + 3);
      }
    }

    build(gl) {
      const mk = (arr, target) => {
        const buf = gl.createBuffer();
        gl.bindBuffer(target, buf);
        gl.bufferData(target, arr, gl.STATIC_DRAW);
        return buf;
      };
      return {
        vbPos: mk(new Float32Array(this.pos), gl.ARRAY_BUFFER),
        vbNorm: mk(new Float32Array(this.norm), gl.ARRAY_BUFFER),
        vbCol: mk(new Float32Array(this.col), gl.ARRAY_BUFFER),
        ib: mk(new Uint16Array(this.idx), gl.ELEMENT_ARRAY_BUFFER),
        count: this.idx.length,
      };
    }
  }

  // Faithful 1-to-1 Textured 3D Starbase Models matching web/assets/station-*.png!
  function buildStationMesh(gl, kind) {
    const b = new StationMeshBuilder();
    // Material codes in alpha: 0.0 = textured hull, 0.25 = windowed hull, 0.50 = smoked glass, 0.95 = glowing emissive
    const pearl = [0.86, 0.90, 0.96, 0.0];
    const pearlWin = [0.84, 0.89, 0.95, 0.25];
    const silver = [0.68, 0.74, 0.82, 0.0];
    const slate = [0.42, 0.49, 0.60, 0.0];
    const darkSteel = [0.22, 0.25, 0.30, 0.0];
    const gunmetal = [0.44, 0.44, 0.45, 0.0];
    const steelWin = [0.54, 0.53, 0.52, 0.25];
    const rust = [0.48, 0.34, 0.24, 0.0];
    const obsidian = [0.04, 0.05, 0.07, 0.0];
    const glass = [0.06, 0.12, 0.20, 0.50];
    const cyan = [0.24, 0.90, 1.0, 0.95];
    const amber = [1.0, 0.72, 0.26, 0.95];
    const violet = [0.48, 0.52, 1.0, 0.95];

    if (kind === "hub") {
      // MERKEZ LİMANI: 1-to-1 with web/assets/station-hub.png!
      // Wide chamfered orbital habitat ring + central domed core with recessed glowing cyan shuttlebay + 3 sweeping T-shaped docking arms!
      b.addBeveledRing(0.56, 0.90, 0.17, 0.045, 56, pearl, pearlWin, 0.0);
      b.addBeveledRing(0.60, 0.86, 0.04, 0.012, 56, silver, slate, 0.092);
      b.addBeveledRing(0.60, 0.86, 0.04, 0.012, 56, slate, darkSteel, -0.092);

      // Central tiered command dome core (r = 0.43)
      b.addLathe([
        [0.01, -0.22, slate],
        [0.24, -0.20, darkSteel],
        [0.36, -0.13, silver],
        [0.43, -0.05, pearlWin],
        [0.44,  0.07, pearlWin],
        [0.38,  0.16, pearl],
        [0.25,  0.22, pearlWin],
        [0.16,  0.27, silver],
        [0.10,  0.30, pearl],
        [0.01,  0.31, pearl],
      ], 44, pearl);

      // Recessed glowing cyan central shuttlebay cavern on +Z face (matching station-hub.png!)
      b.addPrism(
        [-0.22, -0.02, 0.30], [0.22, -0.02, 0.30], [0.18, 0.13, 0.28], [-0.18, 0.13, 0.28],
        [-0.24, -0.02, 0.45], [0.24, -0.02, 0.45], [0.19, 0.12, 0.43], [-0.19, 0.12, 0.43],
        darkSteel
      );
      b.addShipBox(0, 0.055, 0.445, 0.34, 0.095, 0.03, cyan);
      b.addShipBox(0, -0.055, 0.448, 0.28, 0.045, 0.025, cyan);

      // 3 Sweeping T-Shaped Hammerhead Docking Arms (120° apart, arching smoothly over the main ring!)
      for (let i = 0; i < 3; i++) {
        const a = (i / 3) * Math.PI * 2 + Math.PI * 0.5 + Math.PI / 3;
        const ca = Math.cos(a), sa = Math.sin(a);
        // Radial arm bridge from central core out past the ring to r = 1.12
        b.addBox(ca * 0.74, 0.075, sa * 0.74, 0.78, 0.095, 0.20, -a, pearl);
        b.addBox(ca * 0.74, 0.125, sa * 0.74, 0.74, 0.022, 0.11, -a, silver);
        b.addBox(ca * 0.74, -0.055, sa * 0.74, 0.72, 0.08, 0.18, -a, slate);
        // Swept T-bar hammerhead docking pier at r = 1.12 (with glowing docking bay windows)
        b.addBox(ca * 1.12, 0.04, sa * 1.12, 0.18, 0.11, 0.64, -a, pearlWin);
        b.addBox(ca * 1.12, 0.098, sa * 1.12, 0.13, 0.02, 0.56, -a, silver);
        // Glowing docking bay portal on outer tip of each T-arm
        b.addBox(ca * 1.215, 0.035, sa * 1.215, 0.03, 0.06, 0.16, -a, darkSteel);
        b.addBox(ca * 1.225, 0.035, sa * 1.225, 0.015, 0.04, 0.12, -a, amber);
      }
    } else if (kind === "refinery") {
      // KUŞAK RAFİNERİSİ: 1-to-1 with web/assets/station-refinery.png!
      // 6 Towering Ribbed Cylindrical Ore Silos + 3 Molten-Amber Smelter Furnaces + Huge Octagonal Open Hangar Bay!
      const siloPos = [
        [-0.58, 0.22, -0.18, 0.88],
        [-0.30, 0.26, -0.44, 0.94],
        [ 0.02, 0.28, -0.52, 0.96],
        [ 0.34, 0.26, -0.42, 0.92],
        [ 0.58, 0.20, -0.16, 0.86],
        [-0.46, 0.12,  0.18, 0.78],
      ];
      for (const [sx, sy, sz, sh] of siloPos) {
        const yB = sy - sh * 0.5, yT = sy + sh * 0.5;
        b.addOffsetLatheY(sx, sz, [
          [0.01, yB - 0.06, darkSteel],
          [0.14, yB, darkSteel],
          [0.20, yB + 0.08, gunmetal],
          [0.20, yT - 0.10, steelWin],
          [0.15, yT, gunmetal],
          [0.08, yT + 0.05, darkSteel],
          [0.01, yT + 0.06, darkSteel],
        ], 20, gunmetal);
        // Industrial armor collar bands & vertical antenna mast
        b.addOffsetLatheY(sx, sz, [
          [0.215, sy - 0.14, darkSteel],
          [0.215, sy - 0.08, darkSteel],
        ], 16, darkSteel);
        b.addShipBox(sx, yT + 0.16, sz, 0.018, 0.22, 0.018, silver);
      }

      // 3 Glowing Molten-Amber Smelter Furnaces in the heart of the refinery + overhead exhaust conduits!
      for (let i = -1; i <= 1; i++) {
        const fx = i * 0.24, fz = -0.02;
        b.addOffsetLatheY(fx, fz, [
          [0.11, -0.18, darkSteel],
          [0.10, -0.04, amber],
          [0.095, 0.06, amber],
          [0.085, 0.10, darkSteel],
          [0.075, 0.26, rust],
          [0.01,  0.28, darkSteel],
        ], 18, rust);
        // Curved exhaust pipe arching back to the rear silos
        b.addStrut(fx, 0.26, fz, fx, 0.34, -0.32, 0.055, 0.055, darkSteel);
      }
      // Overhead steel truss gantry bridge spanning the silos
      b.addShipBox(0.0, 0.44, -0.26, 1.18, 0.055, 0.07, darkSteel);
      b.addShipBox(0.0, 0.36, -0.26, 1.18, 0.035, 0.05, gunmetal);

      // Massive Front Chamfered Octagonal Open Hangar Bay (+Z) with warm golden interior deck & landing apron!
      b.addLatheZ(0.08, -0.14, [
        [0.01, 0.01, -0.45, darkSteel],
        [0.48, 0.32, -0.42, gunmetal],
        [0.48, 0.32,  0.48, gunmetal],
        [0.44, 0.29,  0.54, darkSteel],
        // Step inward into deep lit hangar cavern!
        [0.34, 0.21,  0.54, obsidian],
        [0.32, 0.19,  0.12, amber],
        [0.01, 0.01,  0.10, amber],
      ], 8, gunmetal);
      // Extended front landing apron & approach guide beacons
      b.addShipBox(0.08, -0.34, 0.66, 0.64, 0.045, 0.32, darkSteel);
      b.addShipBox(-0.24, -0.31, 0.78, 0.04, 0.03, 0.04, amber);
      b.addShipBox( 0.40, -0.31, 0.78, 0.04, 0.03, 0.04, amber);
      // Heavy rear ballast hull block
      b.addShipBox(0.0, -0.24, -0.24, 1.05, 0.28, 0.72, darkSteel);
    } else if (kind === "research") {
      // SINIR ARAŞTIRMA İSTASYONU: 1-to-1 with web/assets/station-research.png!
      // Tall multi-tiered science spire + BOTH Inner & Outer C-Rings cleanly open toward +Z + Unobstructed Parabolic Blue-Violet Dish!
      b.addLathe([
        [0.01, -1.04, slate],
        [0.025,-0.74, silver],
        [0.14, -0.58, darkSteel],
        [0.24, -0.42, pearlWin],
        [0.32, -0.18, pearlWin],
        [0.36,  0.06, pearlWin],
        [0.32,  0.22, slate],
        [0.42,  0.30, pearlWin], // Upper saucer observation collar (matching station-research.png!)
        [0.42,  0.37, pearl],
        [0.26,  0.46, pearl],
        [0.14,  0.54, silver],
        [0.025, 0.66, silver],
        [0.012, 1.14, silver],
        [0.004, 1.18, cyan],
      ], 44, pearl);
      // Secondary dorsal & ventral antenna needle arrays (matching station-research.png!)
      for (const [ax, az, ay0, ay1] of [
        [-0.08, -0.06, 0.50, 0.94],
        [ 0.09, -0.04, 0.50, 0.84],
        [-0.06,  0.07, 0.50, 0.76],
        [ 0.07,  0.06, -0.92, -0.52],
        [-0.06, -0.05, -0.86, -0.52],
      ]) {
        b.addShipBox(ax, (ay0 + ay1) * 0.5, az, 0.014, ay1 - ay0, 0.014, silver);
      }

      // BOTH Inner & Outer Beveled C-Rings cleanly open toward +Z (angle = PI/2)! ZERO clipping with the dish!
      const openHalfAngle = 0.56; // ~64° unobstructed front aperture for the subspace dish!
      const cStart = Math.PI * 0.5 + openHalfAngle;
      const cSpan = Math.PI * 2 - openHalfAngle * 2;
      b.addBeveledRing(0.88, 1.14, 0.13, 0.036, 48, pearl, pearlWin, -0.02, cStart, cSpan);
      b.addBeveledRing(0.54, 0.72, 0.15, 0.040, 40, pearl, pearlWin,  0.02, cStart + 0.14, cSpan - 0.28);

      // Cylindrical research lab modules connecting central core -> inner C-ring & transit spokes -> outer C-ring!
      const spokeAngles = [Math.PI * 0.5 + 1.18, Math.PI * 0.5 - 1.18, Math.PI * 1.5 + 0.65, Math.PI * 1.5 - 0.65];
      for (const a of spokeAngles) {
        const ca = Math.cos(a), sa = Math.sin(a);
        b.addBox(ca * 0.44, 0.02, sa * 0.44, 0.26, 0.11, 0.13, -a, steelWin);
        b.addBox(ca * 0.80, 0.00, sa * 0.80, 0.22, 0.065, 0.075, -a, silver);
      }

      // Unobstructed Concave Parabolic Blue-Violet Subspace Deflector Dish aimed straight out through the +Z C-ring gap!
      b.addLatheZ(0, 0.02, [
        [0.01, 0.01, 0.30, darkSteel],
        [0.16, 0.16, 0.34, silver],
        [0.18, 0.18, 0.46, pearl],
        // Outer parabolic dish rim flaring out at z = +0.58 (completely clear of both C-rings!)
        [0.34, 0.34, 0.60, silver],
        [0.35, 0.35, 0.62, darkSteel],
        // Deep concave glowing blue-violet dish interior!
        [0.32, 0.32, 0.62, violet],
        [0.22, 0.22, 0.53, violet],
        [0.10, 0.10, 0.49, cyan],
        // Central forward subspace receiver emitter cone
        [0.055, 0.055, 0.56, slate],
        [0.028, 0.028, 0.64, cyan],
        [0.004, 0.004, 0.66, pearl],
      ], 36, violet);
    } else if (kind === "mining") {
      // 5. Heavy Asteroid Mining Rig: central plasma ore-crusher core, 6 ore silos & 3 heavy extractor cranes!
      b.addCylinder(0, 0.0, 0, 0.24, 0.30, 1.15, 20, darkSteel);
      b.addCylinder(0, 0.12, 0, 0.36, 0.32, 0.34, 24, pearlWin);
      b.addCylinder(0, -0.28, 0, 0.20, 0.14, 0.42, 18, amber); // Glowing plasma ore-crusher funnel
      b.addBeveledRing(0.44, 0.56, 0.08, 0.015, 28, slate, darkSteel, 0.42);
      b.addCylinder(0, 0.68, 0, 0.08, 0.02, 0.44, 12, pearl);
      // 6 pressurized cylindrical ore silos around the core
      for (let i = 0; i < 6; i++) {
        const a = (i / 6) * Math.PI * 2;
        const sx = Math.cos(a) * 0.44, sz = Math.sin(a) * 0.44;
        b.addCylinder(sx, -0.06, sz, 0.11, 0.11, 0.52, 14, silver);
        b.addCylinder(sx, 0.22, sz, 0.11, 0.07, 0.08, 14, amber);
      }
      // 3 heavy radial crane booms with glowing drill/grapple tips
      for (let i = 0; i < 3; i++) {
        const a = (i / 3) * Math.PI * 2 + 0.35;
        const ca = Math.cos(a), sa = Math.sin(a);
        b.addBox(ca * 0.72, 0.14, sa * 0.72, 0.78, 0.09, 0.12, -a, slate);
        b.addBox(ca * 1.08, -0.10, sa * 1.08, 0.12, 0.48, 0.14, -a, darkSteel);
        b.addBox(ca * 1.08, -0.36, sa * 1.08, 0.16, 0.08, 0.16, -a, cyan);
      }
    } else if (kind === "shipyard") {
      // 6. Sleek Orbital Drydock / Shipyard (stationary, Starfleet-inspired open cylindrical truss cradle!)
      // Twin longitudinal cylindrical keel rails (port & starboard)
      for (const sgn of [-1, 1]) {
        b.addBox(sgn * 0.44, -0.26, 0, 0.065, 0.065, 1.56, 0, darkSteel);
        b.addBox(sgn * 0.44,  0.34, 0, 0.055, 0.055, 1.56, 0, silver);
        b.addBox(sgn * 0.40, -0.21, 0, 0.024, 0.024, 1.50, 0, cyan); // Glowing drydock guide rails
      }
      // 6 slender beveled structural cradle ribs spanning the drydock bay
      for (let i = 0; i < 6; i++) {
        const z = -0.65 + i * 0.26;
        b.addBox(-0.44, 0.04, z, 0.048, 0.62, 0.048, 0, pearl);
        b.addBox( 0.44, 0.04, z, 0.048, 0.62, 0.048, 0, pearl);
        b.addBox(0,  0.36, z, 0.92, 0.048, 0.055, 0, pearlWin);
        b.addBox(0, -0.28, z, 0.92, 0.044, 0.055, 0, slate);
        b.addBox(-0.40, 0.14, z, 0.018, 0.16, 0.028, 0, cyan);
        b.addBox( 0.40, 0.14, z, 0.018, 0.16, 0.028, 0, cyan);
      }
      // Sleek dorsal command bridge module & beacon spire (port-aft)
      b.addCylinder(0, 0.46, -0.26, 0.20, 0.24, 0.14, 24, pearlWin);
      b.addCylinder(0, 0.56, -0.26, 0.12, 0.16, 0.08, 24, glass);
      b.addCylinder(0, 0.68, -0.26, 0.025, 0.01, 0.18, 12, amber);
    } else {
      // YÖRÜNGE PAZARI / İLERİ KARAKOL: 1-to-1 with web/assets/station-outpost.png!
      // Multi-tiered circular terraced command saucer + raised control tower + 4 X-shaped radial piers with glowing cyan docking bays & twin side pads!
      b.addLathe([
        [0.01, -0.32, darkSteel],
        [0.24, -0.26, slate],
        [0.48, -0.16, silver],
        [0.68, -0.06, darkSteel],
        [0.72,  0.02, pearlWin],
        [0.64,  0.10, pearl],
        [0.54,  0.14, slate],
        [0.50,  0.22, pearlWin],
        [0.38,  0.28, pearl],
        [0.28,  0.34, darkSteel],
        [0.24,  0.42, glass],
        [0.16,  0.48, pearl],
        [0.01,  0.50, pearl],
      ], 48, pearl);
      // Glowing cyan accent ring around saucer terrace + top control bridge tower with antennas
      b.addBeveledRing(0.52, 0.56, 0.024, 0.006, 48, cyan, cyan, 0.145);
      b.addShipBox(0, 0.56, 0, 0.18, 0.12, 0.22, silver);
      b.addShipBox(0, 0.58, 0.112, 0.14, 0.045, 0.015, glass);
      b.addShipBox(-0.05, 0.70, -0.04, 0.015, 0.18, 0.015, silver);
      b.addShipBox( 0.05, 0.68, -0.02, 0.012, 0.14, 0.012, silver);

      // 4 Heavy Radial X-Shaped Docking Piers (90° apart) with beveled roofs, cyan end hangars & twin side landing pads!
      for (let i = 0; i < 4; i++) {
        const a = (i / 4) * Math.PI * 2 + Math.PI * 0.25;
        const ca = Math.cos(a), sa = Math.sin(a);
        const px = -sa, pz = ca; // perpendicular tangent vector
        // Main armored pier body + raised beveled roof spine
        b.addBox(ca * 0.78, 0.00, sa * 0.78, 0.82, 0.16, 0.26, -a, pearlWin);
        b.addBox(ca * 0.76, 0.095, sa * 0.76, 0.76, 0.045, 0.19, -a, pearl);
        // End-cap glowing cyan hangar bay door
        b.addBox(ca * 1.195, -0.005, sa * 1.195, 0.04, 0.13, 0.22, -a, darkSteel);
        b.addBox(ca * 1.215, -0.005, sa * 1.215, 0.018, 0.085, 0.16, -a, cyan);
        // Twin projecting cyan-lit shuttle landing pads flanking BOTH sides of each pier!
        for (const sgn of [-1, 1]) {
          for (const distR of [0.84, 1.02]) {
            const lx = ca * distR + px * (sgn * 0.21);
            const lz = sa * distR + pz * (sgn * 0.21);
            b.addBox(lx, -0.04, lz, 0.095, 0.024, 0.16, -a, slate);
            b.addBox(ca * distR + px * (sgn * 0.135), 0.00, sa * distR + pz * (sgn * 0.135), 0.065, 0.055, 0.02, -a, cyan);
          }
        }
      }
    }
    return b.build(gl);
  }

  function compileProgram(gl, vsSrc, fsSrc) {
    const compile = (type, src) => {
      const sh = gl.createShader(type);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
        console.error("WebGL shader error:", gl.getShaderInfoLog(sh));
        return null;
      }
      return sh;
    };
    const vs = compile(gl.VERTEX_SHADER, vsSrc);
    const fs = compile(gl.FRAGMENT_SHADER, fsSrc);
    if (!vs || !fs) return null;
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.error("WebGL link error:", gl.getProgramInfoLog(prog));
      return null;
    }
    return prog;
  }

  function makeProjectionMatrix(aspect, near, far) {
    // Natural ~62° vertical FOV (2 * 0.83 = 1.66): continuous hardware perspective with minimal edge stretch
    const f = 1.66;
    const nf = 1.0 / (far - near);
    return new Float32Array([
      f / aspect, 0, 0, 0,
      0, f, 0, 0,
      0, 0, (far + near) * nf, 1,
      0, 0, -2 * far * near * nf, 0,
    ]);
  }

  const PLANET_TYPE_INDEX = {
    lava_world: 0, scorched_rock: 1, sulfur_volcanic: 2, venusian_haze: 3, hot_jupiter: 4,
    terran: 5, ocean_world: 6, desert_dune: 7, jungle_super: 8, savanna_steppe: 9,
    iron_rust: 10, biolum_world: 11, eyeball_locked: 12,
    gas_giant_blue: 13, gas_giant_gold: 14, gas_giant_crimson: 15, gas_giant_emerald: 16,
    ice_world: 17, methane_tundra: 18, rocky_moon: 19,
  };

  function planetTypeFromBody(b) {
    if (b && b.planet_type && PLANET_TYPE_INDEX[b.planet_type] !== undefined) {
      return PLANET_TYPE_INDEX[b.planet_type];
    }
    const id = (b && b.id) || "";
    if (id === "anayurt") return 5;
    if (id === "demirtasi") return 10;
    if (id === "mavi_dev") return 13;
    if (id === "buzul") return 17;
    if (id === "kaya") return 19;
    if (b && b.kind === "moon") return 19;
    let h = 0;
    for (let i = 0; i < id.length; i++) h = ((h * 31) + id.charCodeAt(i)) | 0;
    return Math.abs(h) % 20;
  }

  // --- 1-to-1 Procedural 3D Models for All 4 WARPBOUND Ship Classes (+Z = Bow, +Y = Dorsal, +X = Starboard) ---
  function buildShipMesh(gl, shipId) {
    const mb = new StationMeshBuilder();
    const white = [0.88, 0.91, 0.95, 0.0];
    const silver = [0.74, 0.78, 0.84, 0.0];
    const slate = [0.36, 0.41, 0.48, 0.0];
    const dark = [0.17, 0.21, 0.26, 0.0];
    const glass = [0.05, 0.12, 0.22, 0.50]; // Glossy reflective tinted cockpit canopy glass!
    const gunmetal = [0.30, 0.34, 0.39, 0.0];
    const darkSteel = [0.19, 0.22, 0.26, 0.0];
    const rust = [0.46, 0.33, 0.24, 0.0];
    const bronze = [0.58, 0.34, 0.16, 0.0];
    const winHull = [0.84, 0.88, 0.93, 0.25];
    const cyanGlow = [0.22, 0.92, 1.0, 0.95];
    const blueGlow = [0.24, 0.56, 1.0, 0.95];
    const amberGlow = [1.0, 0.74, 0.26, 0.95];

    const obsidian = [0.03, 0.035, 0.045, 0.0];
    const darkBronze = [0.34, 0.21, 0.11, 0.0];
    const warpEdge = [0.06, 0.62, 0.96, 0.84]; // Luminous Starfleet turquoise-sapphire warp grille border
    const warpCore = [0.84, 1.00, 1.00, 0.84]; // Hot incandescent white-cyan warp coil core

    // Helper: Starfleet recessed dark-beveled warp grille with curved 2-band sapphire->white-cyan ribbed plasma coils!
    const addWarpGrilleStrip = (xBack, xFront, cy, halfH, zBack, zFront, sideDir) => {
      // 1. Sleek dark gunmetal recessed housing bezel framing the plasma grille
      const bPadZ = 0.022, bPadY = halfH + 0.011;
      mb.addPrism(
        [xBack - sideDir * 0.008, cy - bPadY, zBack - bPadZ],
        [xBack + sideDir * 0.003, cy - bPadY, zBack - bPadZ],
        [xBack + sideDir * 0.003, cy + bPadY, zBack - bPadZ],
        [xBack - sideDir * 0.008, cy + bPadY, zBack - bPadZ],
        [xFront - sideDir * 0.008, cy - bPadY, zFront + bPadZ],
        [xFront + sideDir * 0.003, cy - bPadY, zFront + bPadZ],
        [xFront + sideDir * 0.003, cy + bPadY, zFront + bPadZ],
        [xFront - sideDir * 0.008, cy + bPadY, zFront + bPadZ],
        darkSteel
      );
      // 2. Curved 2-band plasma face (bottom sapphire edge -> bowed hot white-cyan center -> top sapphire edge)
      const xbEdge = xBack + sideDir * 0.0045, xfEdge = xFront + sideDir * 0.0045;
      const xbMid = xBack + sideDir * 0.0095, xfMid = xFront + sideDir * 0.0095;
      const emitQuad = (ya0, xa0, xa1, colA, yb0, xb0, xb1, colB, nyBias) => {
        const base = mb.pos.length / 3;
        mb._v(xa0, ya0, zBack, sideDir, nyBias, 0, colA);
        mb._v(xb0, yb0, zBack, sideDir, nyBias * 0.3, 0, colB);
        mb._v(xb1, yb0, zFront, sideDir, nyBias * 0.3, 0, colB);
        mb._v(xa1, ya0, zFront, sideDir, nyBias, 0, colA);
        if (sideDir > 0) {
          mb.idx.push(base, base + 2, base + 1, base, base + 3, base + 2);
        } else {
          mb.idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
        }
      };
      emitQuad(cy - halfH, xbEdge, xfEdge, warpEdge, cy, xbMid, xfMid, warpCore, -0.35);
      emitQuad(cy + halfH, xbEdge, xfEdge, warpEdge, cy, xbMid, xfMid, warpCore, 0.35);
    };

    // Helper: Recessed armored impulse engine nozzle (-Z facing) with sapphire rim -> cyan mid -> white-hot core!
    const addImpulseNozzle = (cx, cy, cz, w, h) => {
      // Outer beveled gunmetal shroud
      mb.addPrism(
        [cx - w * 0.56, cy - h * 0.62, cz - 0.022], [cx + w * 0.56, cy - h * 0.62, cz - 0.022],
        [cx + w * 0.50, cy + h * 0.62, cz - 0.022], [cx - w * 0.50, cy + h * 0.62, cz - 0.022],
        [cx - w * 0.62, cy - h * 0.68, cz + 0.025], [cx + w * 0.62, cy - h * 0.68, cz + 0.025],
        [cx + w * 0.56, cy + h * 0.68, cz + 0.025], [cx - w * 0.56, cy + h * 0.68, cz + 0.025],
        darkSteel
      );
      // Deep recessed obsidian throat collar
      mb.addShipBox(cx, cy, cz - 0.012, w * 0.96, h * 0.94, 0.016, obsidian);
      // Sapphire outer plasma glow ring + hot white-cyan center plasma core (using warpGrille ribbed shader!)
      const zFace = cz - 0.021;
      const hw = w * 0.44, hh = h * 0.40;
      const base = mb.pos.length / 3;
      const cIdx = mb._v(cx, cy, zFace - 0.003, 0, 0, -1, warpCore);
      mb._v(cx - hw, cy - hh, zFace, -0.2, -0.25, -1, warpEdge);
      mb._v(cx + hw, cy - hh, zFace, 0.2, -0.25, -1, warpEdge);
      mb._v(cx + hw * 0.92, cy + hh, zFace, 0.2, 0.25, -1, warpEdge);
      mb._v(cx - hw * 0.92, cy + hh, zFace, -0.2, 0.25, -1, warpEdge);
      mb.idx.push(
        cIdx, base + 2, base + 1,
        cIdx, base + 3, base + 2,
        cIdx, base + 4, base + 3,
        cIdx, base + 1, base + 4
      );
      // Vertical thrust vectoring vane splitting each nozzle cleanly
      mb.addShipBox(cx, cy, zFace - 0.002, 0.010, hh * 1.9, 0.008, darkSteel);
    };

    if (shipId === "mekik") {
      // SWIFT M-1 (Kırlangıç M-1) — 1-to-1 CAD Cross-Section Loft Model of web/assets/ship-mekik.png
      const mkStation = (z, w, yBot, yRubB, yRubT, yShld, wCheek, yCheek, wIn, yIn, yCenter, innerCol, innerGrp, topCol, topGrp, isBumperTip = false) => {
        const cHull = isBumperTip ? darkSteel : white;
        const cStripe = isBumperTip ? darkSteel : slate;
        return {
          z,
          halfPts: [
            [0.0, yBot],                              // 0: belly center
            [w * 0.68, yBot + 0.010],                 // 1: flat-ish belly outer
            [w * 1.02, yRubB],                        // 2: rub-rail bottom lip
            [w * 1.03, yRubT],                        // 3: rub-rail top lip
            [w * 0.98, yRubT + 0.020],                // 4: lower hull above rub-rail
            [w * 0.89, (yRubT + yShld) * 0.50],       // 5: mid curved flank
            [w * 0.70, yShld],                        // 6: upper shoulder outer
            [w * 0.64, yShld + 0.009],                // 7: flush dark shoulder stripe inner
            [wCheek, yCheek],                         // 8: sculpted white cheek / A-pillar ridge
            [wIn, yIn],                               // 9: recessed cockpit bezel / spine wall
            [0.0, yCenter],                           // 10: centerline (windshield glass / deck / nose hood)
          ],
          segStyles: [
            [darkSteel, 1],
            [darkSteel, 2],
            [darkSteel, 2],
            [darkSteel, 2],
            [cHull, 3],
            [cHull, 3],
            [cStripe, 4],     // crisp shoulder accent stripe
            [cHull, 3],
            [innerCol, innerGrp],
            [topCol, topGrp],
          ],
        };
      };

      const fuselageStations = [
        // Sculpted white aft rim tapering around recessed dark gunmetal impulse bay (no giant flat black pentagon!)
        mkStation(-0.97, 0.22, -0.088, -0.064, -0.040, 0.105, 0.140, 0.130, 0.090, 0.198, 0.200, silver, 5, slate, 6),
        mkStation(-0.92, 0.29, -0.110, -0.075, -0.045, 0.138, 0.172, 0.162, 0.108, 0.255, 0.258, white, 5, slate, 6),
        mkStation(-0.82, 0.38, -0.132, -0.086, -0.052, 0.170, 0.198, 0.190, 0.122, 0.306, 0.310, white, 5, slate, 6),
        mkStation(-0.62, 0.435, -0.144, -0.094, -0.058, 0.186, 0.215, 0.205, 0.130, 0.316, 0.320, white, 5, slate, 6),
        mkStation(-0.36, 0.465, -0.150, -0.098, -0.062, 0.195, 0.225, 0.214, 0.135, 0.320, 0.324, white, 5, slate, 6),
        mkStation(-0.10, 0.470, -0.150, -0.098, -0.062, 0.198, 0.230, 0.218, 0.145, 0.312, 0.316, white, 5, white, 5),
        mkStation(0.04,  0.456, -0.146, -0.095, -0.058, 0.190, 0.244, 0.214, 0.160, 0.232, 0.236, white, 3, white, 3),
        // Forehead hatch ahead of cupola
        mkStation(0.15,  0.440, -0.142, -0.094, -0.058, 0.182, 0.240, 0.208, 0.165, 0.226, 0.230, white, 3, white, 3),
        mkStation(0.23,  0.425, -0.138, -0.092, -0.056, 0.174, 0.235, 0.200, 0.185, 0.210, 0.214, darkSteel, 4, darkSteel, 4),
        // RECESSED FLUSH SMOKED-OBSIDIAN PANORAMIC WINDSHIELD (sitting BETWEEN raised white cheek fenders!)
        mkStation(0.26,  0.418, -0.136, -0.092, -0.056, 0.170, 0.232, 0.198, 0.188, 0.180, 0.184, darkSteel, 4, glass, 7),
        mkStation(0.42,  0.390, -0.131, -0.090, -0.056, 0.152, 0.214, 0.174, 0.168, 0.152, 0.156, darkSteel, 4, glass, 7),
        mkStation(0.58,  0.354, -0.126, -0.089, -0.056, 0.128, 0.194, 0.144, 0.146, 0.120, 0.124, darkSteel, 4, glass, 7),
        mkStation(0.73,  0.312, -0.120, -0.087, -0.056, 0.100, 0.168, 0.108, 0.122, 0.084, 0.088, darkSteel, 4, glass, 7),
        mkStation(0.85,  0.272, -0.114, -0.086, -0.056, 0.076, 0.146, 0.076, 0.102, 0.054, 0.056, darkSteel, 4, glass, 7),
        // Flush dark charcoal U-cowl collar right at the base of the windshield
        mkStation(0.91,  0.246, -0.110, -0.085, -0.056, 0.060, 0.130, 0.058, 0.085, 0.042, 0.044, darkSteel, 4, darkSteel, 4),
        // Sleek white sloped nose hood ahead of the U-cowl
        mkStation(0.95,  0.224, -0.106, -0.084, -0.056, 0.046, 0.115, 0.040, 0.065, 0.032, 0.034, white, 3, white, 3),
        mkStation(1.02,  0.178, -0.098, -0.080, -0.054, 0.015, 0.088, 0.008, 0.045, 0.002, 0.004, white, 3, white, 3),
        // Wrap-around dark charcoal nose bumper tip
        mkStation(1.06,  0.132, -0.090, -0.076, -0.050, -0.022, 0.062, -0.026, 0.030, -0.030, -0.030, darkSteel, 2, darkSteel, 2, true),
        mkStation(1.085, 0.078, -0.080, -0.070, -0.050, -0.038, 0.036, -0.040, 0.016, -0.042, -0.042, darkSteel, 2, darkSteel, 2, true),
      ];
      mb.addSymLoftZ(fuselageStations, darkSteel, darkSteel);
      mb.addShipBox(0, 0.322, -0.48, 0.054, 0.010, 0.72, slate);

      // Smooth rounded dorsal cupola dome at z = -0.03 with continuous wrap-around smoked-obsidian visor band!
      mb.addOffsetLatheY(0, -0.03, [
        [0.195, 0.226, darkSteel],
        [0.188, 0.246, glass],
        [0.176, 0.280, glass],
        [0.162, 0.296, white],
        [0.110, 0.320, white],
        [0.005, 0.328, white],
      ], 32, white);

      // Crisp angled side-window divider mullions inside the recessed windshield (1 wide center pane + 2 side panes!)
      for (const side of [-1, 1]) {
        mb.addStrut(side * 0.132, 0.184, 0.26, side * 0.080, 0.058, 0.85, 0.015, 0.014, darkSteel);
        mb.addStrut(side * 0.184, 0.165, 0.36, side * 0.108, 0.130, 0.56, 0.014, 0.012, darkSteel);
        mb.addShipBox(side * 0.255, -0.070, 0.80, 0.022, 0.024, 0.085, silver);
      }
      mb.addShipBox(0, 0.230, 0.19, 0.075, 0.012, 0.032, darkSteel);
      // Sculpted twin recessed aft impulse thruster nozzles + recessed upper transom cooling louver
      addImpulseNozzle(-0.088, 0.018, -0.972, 0.135, 0.068);
      addImpulseNozzle(0.088, 0.018, -0.972, 0.135, 0.068);
      mb.addShipBox(0, 0.125, -0.968, 0.19, 0.026, 0.018, obsidian);

      // Swept Trapezoidal Wings + Streamlined Pylons + 4 Hollow-Throated Slender Warp Nacelles (positioned aft like ship-mekik.png!)
      for (const side of [-1, 1]) {
        mb.addPrism(
          [side * 0.38, 0.015, -0.64], [side * 0.74, 0.045, -0.68], [side * 0.74, 0.088, -0.68], [side * 0.38, 0.082, -0.64],
          [side * 0.41, 0.015, -0.22], [side * 0.74, 0.045, -0.38], [side * 0.74, 0.088, -0.38], [side * 0.41, 0.082, -0.22],
          white
        );
        mb.addShipBox(side * 0.56, 0.087, -0.49, 0.17, 0.010, 0.22, slate);
        mb.addStrut(side * 0.38, -0.065, -0.44, side * 0.74, -0.105, -0.52, 0.042, 0.18, silver);
        mb.addPrism(
          [side * 0.735, -0.11, -0.62], [side * 0.785, -0.11, -0.62], [side * 0.785, 0.125, -0.62], [side * 0.735, 0.125, -0.62],
          [side * 0.745, -0.11, -0.40], [side * 0.775, -0.11, -0.40], [side * 0.775, 0.125, -0.40], [side * 0.745, 0.125, -0.40],
          silver
        );

        for (const ny of [0.125, -0.115]) {
          const nx = side * 0.77;
          mb.addLatheZ(nx, ny, [
            // Clean recessed dark rear nacelle cap (ZERO grey center dot!)
            [0.002, 0.002, -0.89, obsidian],
            [0.026, 0.026, -0.90, obsidian],
            [0.038, 0.038, -0.92, darkSteel],
            [0.052, 0.052, -0.90, silver],
            [0.066, 0.066, -0.82, white],
            [0.068, 0.068, -0.13, white],
            // Two crisp ultra-thin sapphire-cyan collar rings (like ship-mekik.png!)
            [0.0695, 0.0695, -0.115, warpEdge],
            [0.0695, 0.0695, -0.102, warpCore],
            [0.068, 0.068, -0.095, silver],
            [0.068, 0.068, -0.062, white],
            [0.069, 0.069, -0.052, warpEdge],
            [0.069, 0.069, -0.040, warpCore],
            [0.065, 0.065, -0.032, silver],
            [0.055, 0.055, 0.05, darkBronze],
            [0.045, 0.045, 0.10, darkBronze],
            [0.036, 0.036, 0.10, obsidian],
            [0.020, 0.020, 0.04, obsidian],
            [0.002, 0.002, 0.03, obsidian],
          ], 28, white);
          // Recessed dark-framed ribbed Starfleet plasma warp grilles on outer & inner nacelle sides!
          addWarpGrilleStrip(nx + side * 0.063, nx + side * 0.064, ny, 0.021, -0.76, -0.17, side);
          addWarpGrilleStrip(nx - side * 0.063, nx - side * 0.064, ny, 0.018, -0.74, -0.19, -side);
        }
      }
    } else if (shipId === "yuk_gemisi") {
      // CARAVAN Y-4 (Kervan Y-4) — Sculpted Wedge Command Nose + 16 Armored Cargo Pods + Sculpted Aft Hull & Twin Nacelles!
      const mkNose = (z, w, yBot, yTop, wTop, colHull, colStripe, colTop) => ({
        z,
        halfPts: [
          [0.0, yBot],
          [w * 0.72, yBot + 0.010],
          [w * 1.02, yBot + 0.038],
          [w * 1.02, yBot + 0.068],
          [w * 0.94, (yBot + yTop) * 0.52],
          [w * 0.72, yTop - 0.012],
          [wTop, yTop],
          [0.0, yTop + 0.012],
        ],
        segStyles: [
          [darkSteel, 1],
          [darkSteel, 2],
          [darkSteel, 2],
          [colHull, 3],
          [colStripe, 4],
          [colHull, 3],
          [colTop, 5],
        ],
      });
      mb.addSymLoftZ([
        mkNose(0.56, 0.37, -0.145, 0.165, 0.23, silver, slate, white),
        mkNose(0.76, 0.355, -0.135, 0.152, 0.21, white, slate, white),
        mkNose(1.02, 0.295, -0.112, 0.112, 0.165, white, darkSteel, silver),
        mkNose(1.24, 0.215, -0.090, 0.062, 0.115, silver, darkSteel, silver),
        mkNose(1.36, 0.145, -0.070, 0.028, 0.075, darkSteel, darkSteel, darkSteel),
      ], darkSteel, darkSteel);
      // Recessed circular cyan bow spotlight/deflector + twin amber side marker lights (matching ship-yuk_gemisi.png!)
      mb.addLatheZ(0, -0.02, [
        [0.068, 0.056, 1.360, darkSteel],
        [0.052, 0.044, 1.368, obsidian],
        [0.044, 0.038, 1.364, warpEdge],
        [0.022, 0.020, 1.368, warpCore],
        [0.002, 0.002, 1.370, warpCore],
      ], 28, warpCore);
      for (const side of [-1, 1]) {
        mb.addShipBox(side * 0.092, -0.022, 1.362, 0.026, 0.014, 0.014, warpCore);
        mb.addShipBox(side * 0.22, -0.055, 1.16, 0.016, 0.014, 0.065, amberGlow);
        // Sculpted dual dorsal intake manifolds behind bridge (matching ship-yuk_gemisi.png!)
        mb.addStrut(side * 0.165, 0.162, 0.60, side * 0.140, 0.150, 0.88, 0.038, 0.034, darkSteel);
        mb.addStrut(side * 0.125, 0.172, 0.60, side * 0.108, 0.160, 0.86, 0.026, 0.026, silver);
      }
      // Sculpted raised command bridge cupola with smoked glass + warm amber illuminated bridge slits!
      mb.addPrism(
        [-0.145, 0.14, 0.66], [0.145, 0.14, 0.66], [0.105, 0.242, 0.72], [-0.105, 0.242, 0.72],
        [-0.112, 0.11, 0.98], [0.112, 0.11, 0.98], [0.086, 0.196, 0.96], [-0.086, 0.196, 0.96],
        white
      );
      mb.addPrism(
        [-0.105, 0.12, 0.98], [0.105, 0.12, 0.98], [0.082, 0.192, 0.962], [-0.082, 0.192, 0.962],
        [-0.085, 0.105, 1.07], [0.085, 0.105, 1.07], [0.068, 0.142, 1.05], [-0.068, 0.142, 1.05],
        glass
      );
      for (const bx of [-0.042, 0, 0.042]) {
        mb.addShipBox(bx, 0.156, 1.02, 0.020, 0.014, 0.015, amberGlow);
      }

      // 2. Central armored spine, cross-ribs & twin dorsal conduits
      mb.addShipBox(0, 0.02, -0.08, 0.26, 0.23, 1.48, darkSteel);
      mb.addShipBox(0, 0.155, -0.06, 0.16, 0.045, 1.44, slate);
      for (const px of [-0.088, 0.088]) {
        mb.addShipBox(px, 0.185, -0.04, 0.030, 0.030, 1.38, silver);
      }
      for (let k = 0; k < 5; k++) {
        mb.addShipBox(0, 0.182, 0.46 - k * 0.28, 0.22, 0.022, 0.036, gunmetal);
      }

      // 3. 16 Chamfered Industrial Cargo Containers (4 lengthwise x 2 stacked high x port & starboard!)
      for (const side of [-1, 1]) {
        for (let k = 0; k < 4; k++) {
          const cz = 0.40 - k * 0.30;
          for (const cy of [0.108, -0.108]) {
            const cx = side * 0.335;
            // Main container body + lighter top bevel plate + recessed side frame + warm amber lock bar
            mb.addShipBox(cx, cy, cz, 0.265, 0.178, 0.245, gunmetal);
            mb.addShipBox(cx, cy + 0.092, cz, 0.225, 0.014, 0.205, silver);
            mb.addShipBox(cx + side * 0.134, cy, cz, 0.012, 0.145, 0.205, darkSteel);
            mb.addShipBox(cx + side * 0.139, cy + 0.048, cz, 0.010, 0.018, 0.11, amberGlow);
          }
        }
      }

      // 4. Sculpted Chamfered Aft Engineering Hull (replaces plain grey shoebox!) + Twin Rear Nacelles
      const mkAft = (z, w, yBot, yTop, wTop, colSide, colTop) => ({
        z,
        halfPts: [
          [0.0, yBot],
          [w * 0.78, yBot + 0.012],
          [w, yBot + 0.055],
          [w * 0.96, (yBot + yTop) * 0.55],
          [wTop, yTop],
          [0.0, yTop + 0.015],
        ],
        segStyles: [
          [darkSteel, 1],
          [darkSteel, 2],
          [colSide, 3],
          [slate, 4],
          [colTop, 5],
        ],
      });
      mb.addSymLoftZ([
        mkAft(-1.24, 0.21, -0.10, 0.145, 0.15, darkSteel, slate),
        mkAft(-1.14, 0.25, -0.115, 0.168, 0.18, silver, white),
        mkAft(-0.82, 0.26, -0.120, 0.175, 0.19, silver, white),
        mkAft(-0.68, 0.24, -0.115, 0.165, 0.17, slate, silver),
      ], darkSteel, darkSteel);
      mb.addOffsetLatheY(0, -0.84, [
        [0.115, 0.182, darkSteel],
        [0.095, 0.212, silver],
        [0.070, 0.222, slate],
        [0.005, 0.226, white],
      ], 28, silver);
      addImpulseNozzle(-0.095, 0.02, -1.242, 0.135, 0.075);
      addImpulseNozzle(0.095, 0.02, -1.242, 0.135, 0.075);

      for (const side of [-1, 1]) {
        // Swept angled twin-pylon wing mount (matching ship-yuk_gemisi.png!)
        mb.addPrism(
          [side * 0.22, 0.04, -1.08], [side * 0.76, 0.20, -1.04], [side * 0.76, 0.255, -1.04], [side * 0.22, 0.10, -1.08],
          [side * 0.23, 0.04, -0.80], [side * 0.76, 0.20, -0.82], [side * 0.76, 0.255, -0.82], [side * 0.23, 0.10, -0.80],
          silver
        );
        mb.addShipBox(side * 0.49, 0.155, -0.94, 0.24, 0.014, 0.16, slate);
        const nx = side * 0.78, ny = 0.29;
        mb.addLatheZ(nx, ny, [
          [0.003, 0.003, -1.25, obsidian],
          [0.048, 0.048, -1.27, darkSteel],
          [0.075, 0.075, -1.24, darkSteel],
          [0.096, 0.096, -1.12, silver],
          [0.100, 0.100, -0.22, white],
          [0.104, 0.104, -0.19, darkSteel],
          [0.098, 0.098, -0.14, glass],
          [0.082, 0.082, -0.06, glass],
          [0.052, 0.052, -0.01, warpEdge],
          [0.022, 0.022, 0.01, warpCore],
          [0.003, 0.003, 0.015, warpCore],
        ], 28, white);
        addWarpGrilleStrip(nx + side * 0.093, nx + side * 0.096, ny, 0.026, -1.08, -0.26, side);
        addWarpGrilleStrip(nx - side * 0.093, nx - side * 0.096, ny, 0.022, -1.06, -0.28, -side);
      }
    } else if (shipId === "madenci") {
      // DRILLER D-3 (Kazıcı D-3) — Heavy Industrial Asteroid Mining Rig (1-to-1 with ship-madenci.png!)
      // 1. Massive front octagonal mining bore with DEEP RECESSED MATTE-BLACK THROAT + hydraulic clamp arms
      mb.addLatheZ(0, -0.02, [
        [0.01, 0.01, 0.58, darkSteel],
        [0.33, 0.29, 0.62, gunmetal],
        [0.31, 0.27, 0.82, rust],
        [0.25, 0.25, 0.92, darkSteel],
        [0.24, 0.24, 1.12, gunmetal],
        [0.19, 0.19, 1.15, darkSteel],
        [0.14, 0.14, 1.15, obsidian],
        [0.11, 0.11, 0.98, obsidian],
        [0.055, 0.055, 0.96, amberGlow],
        [0.004, 0.004, 0.95, amberGlow],
      ], 8, gunmetal);
      mb.addShipBox(0, -0.25, 0.96, 0.40, 0.055, 0.44, darkSteel);
      for (const side of [-1, 1]) {
        mb.addStrut(side * 0.26, -0.04, 0.70, side * 0.21, -0.22, 1.14, 0.060, 0.070, gunmetal);
        mb.addStrut(side * 0.24, 0.14, 0.72, side * 0.20, 0.08, 1.08, 0.052, 0.062, rust);
      }

      // 2. Sculpted Chamfered Industrial Core + Exposed Diagonal Truss Spine + Warm Amber Cabin Windows!
      const mkCore = (z, w, yBot, yTop) => ({
        z,
        halfPts: [
          [0.0, yBot],
          [w * 0.80, yBot],
          [w, yBot + 0.06],
          [w, yTop - 0.07],
          [w * 0.76, yTop],
          [0.0, yTop + 0.01],
        ],
        segStyles: [
          [darkSteel, 1],
          [darkSteel, 2],
          [gunmetal, 3],
          [slate, 4],
          [gunmetal, 5],
        ],
      });
      mb.addSymLoftZ([
        mkCore(-0.92, 0.34, -0.20, 0.24),
        mkCore(-0.56, 0.30, -0.21, 0.25),
        mkCore(0.08,  0.27, -0.21, 0.23),
        mkCore(0.64,  0.26, -0.19, 0.21),
      ], darkSteel, darkSteel);
      // Raised aft command superstructure + sensor turret + twin whip antennas
      mb.addPrism(
        [-0.22, 0.22, -0.68], [0.22, 0.22, -0.68], [0.17, 0.36, -0.64], [-0.17, 0.36, -0.64],
        [-0.20, 0.22, -0.10], [0.20, 0.22, -0.10], [0.15, 0.35, -0.14], [-0.15, 0.35, -0.14],
        slate
      );
      mb.addOffsetLatheY(0, -0.34, [
        [0.105, 0.355, darkSteel],
        [0.088, 0.392, silver],
        [0.055, 0.405, slate],
        [0.005, 0.410, silver],
      ], 24, silver);
      // Warm amber illuminated industrial work-lights & cabin windows (matching ship-madenci.png!)
      for (const side of [-1, 1]) {
        mb.addShipBox(side * 0.272, 0.10, 0.44, 0.018, 0.065, 0.085, amberGlow);
        mb.addShipBox(side * 0.285, 0.12, -0.18, 0.018, 0.060, 0.080, amberGlow);
        mb.addShipBox(side * 0.195, 0.28, -0.22, 0.018, 0.045, 0.065, amberGlow);
        // Exposed dorsal truss rails + diagonal X-girders!
        mb.addShipBox(side * 0.145, 0.25, 0.24, 0.032, 0.045, 0.66, darkSteel);
        mb.addStrut(side * 0.145, 0.20, -0.04, side * 0.265, 0.06, 0.18, 0.026, 0.026, rust);
        mb.addStrut(side * 0.145, 0.20, 0.38, side * 0.265, 0.06, 0.16, 0.026, 0.026, rust);
      }
      mb.addShipBox(-0.075, 0.49, -0.46, 0.012, 0.26, 0.012, silver);
      mb.addShipBox(0.050, 0.46, -0.42, 0.010, 0.20, 0.010, silver);

      // 3. Two Chamfered Octagonal Ribbed Ore Pods on Port & Starboard (tapered both front & back — zero blocky slabs!)
      for (const side of [-1, 1]) {
        mb.addStrut(side * 0.26, 0.02, 0.16, side * 0.56, 0.02, 0.16, 0.09, 0.11, darkSteel);
        mb.addStrut(side * 0.26, -0.04, -0.26, side * 0.56, -0.04, -0.26, 0.09, 0.11, darkSteel);
        const px = side * 0.68;
        mb.addLatheZ(px, -0.02, [
          [0.01, 0.01, -0.58, darkSteel],
          [0.14, 0.15, -0.54, darkSteel],
          [0.19, 0.20, -0.42, gunmetal],
          [0.19, 0.20, 0.32, gunmetal],
          [0.14, 0.15, 0.46, silver],
          [0.09, 0.10, 0.49, darkSteel],
          [0.01, 0.01, 0.50, darkSteel],
        ], 8, gunmetal);
        // Flush octagonal cooling ribs wrapping cleanly around each ore pod!
        for (let r = 0; r < 6; r++) {
          const rz = 0.24 - r * 0.12;
          mb.addLatheZ(px, -0.02, [
            [0.192, 0.202, rz - 0.022, darkSteel],
            [0.206, 0.216, rz - 0.014, darkSteel],
            [0.206, 0.216, rz + 0.014, darkSteel],
            [0.192, 0.202, rz + 0.022, darkSteel],
          ], 8, darkSteel);
        }
      }

      // 4. TRIPLE Industrial Segmented Jet-Bell Thruster Nozzles with Recessed Hollow Plasma Cones (ZERO cyan balloons!)
      const thrusters = [
        [-0.48, -0.02, -0.88],
        [0.0, 0.08, -0.92],
        [0.48, -0.02, -0.88],
      ];
      for (const [tx, ty, tz] of thrusters) {
        mb.addLatheZ(tx, ty, [
          // Deep recessed incandescent white-cyan -> cobalt-blue hollow exhaust cone INSIDE the dark metal bell!
          [0.004, 0.004, tz - 0.04, warpCore],
          [0.065, 0.065, tz - 0.08, warpCore],
          [0.115, 0.115, tz - 0.16, warpEdge],
          [0.138, 0.138, tz - 0.22, obsidian],
          // Outer heavy dark-steel segmented rocket bell + thin glowing cyan cooling ring!
          [0.158, 0.158, tz - 0.22, darkSteel],
          [0.172, 0.172, tz - 0.12, gunmetal],
          [0.178, 0.178, tz - 0.09, warpCore],
          [0.176, 0.176, tz - 0.07, warpEdge],
          [0.180, 0.180, tz - 0.05, darkSteel],
          [0.184, 0.184, tz + 0.06, gunmetal],
          [0.165, 0.165, tz + 0.18, darkSteel],
        ], 28, darkSteel);
      }
    } else if (shipId === "kesif") {
      // HORIZON K-7 (Ufuk K-7) — 48-Segment Constitution/Sovereign Starfleet Explorer (matches ship-kesif.png 1-to-1!)
      // 1. Wide sleek multi-tiered circular Primary Saucer Section (zero sawteeth, low-profile bridge dome!)
      mb.addOffsetLatheY(0, 0.46, [
        [0.005, 0.11, warpCore],
        [0.08, 0.115, warpEdge],
        [0.16, 0.13, slate],
        [0.28, 0.155, silver],
        [0.64, 0.195, white],
        [0.79, 0.215, winHull],
        [0.79, 0.245, winHull],
        [0.64, 0.268, white],
        [0.36, 0.292, white],
        [0.23, 0.315, silver],
        [0.16, 0.340, winHull],
        [0.09, 0.360, white],
        [0.005, 0.366, white],
      ], 48, white);
      mb.addShipBox(0, 0.235, -0.24, 0.24, 0.065, 0.16, slate);
      addImpulseNozzle(-0.055, 0.235, -0.320, 0.075, 0.036);
      addImpulseNozzle(0.055, 0.235, -0.320, 0.075, 0.036);

      // 2. Swept dorsal neck pylon with illuminated deck windows connecting saucer to engineering hull
      mb.addPrism(
        [-0.08, -0.18, -0.16], [0.08, -0.18, -0.16], [0.07, 0.16, 0.06], [-0.07, 0.16, 0.06],
        [-0.08, -0.18, 0.12],  [0.08, -0.18, 0.12],  [0.07, 0.16, 0.34], [-0.07, 0.16, 0.34],
        winHull
      );

      // 3. Smooth Secondary Engineering Hull + Multi-Ring Concentric Glowing Blue-White Deflector Dish + Aft Shuttlebay!
      mb.addLatheZ(0, -0.25, [
        [0.005, 0.005, -0.80, darkSteel],
        [0.065, 0.055, -0.82, slate],
        [0.105, 0.095, -0.74, silver],
        [0.158, 0.155, -0.46, white],
        [0.195, 0.195, 0.06, winHull],
        [0.206, 0.206, 0.22, silver],
        [0.190, 0.190, 0.255, darkSteel],
        [0.165, 0.165, 0.255, obsidian],
        [0.148, 0.148, 0.215, warpEdge],
        [0.105, 0.105, 0.195, warpCore],
        [0.065, 0.065, 0.215, darkSteel],
        [0.042, 0.042, 0.238, warpCore],
        [0.004, 0.004, 0.244, white],
      ], 40, white);

      // 4. Two tall swept-back diagonal wing pylons + Sleek Box-Beveled Starfleet Warp Nacelles (matching ship-kesif.png!)
      for (const side of [-1, 1]) {
        mb.addStrut(side * 0.12, -0.20, -0.30, side * 0.66, 0.33, -0.52, 0.048, 0.22, white);
        const nx = side * 0.68, ny = 0.36;
        mb.addPrism(
          [nx - 0.075, ny - 0.062, -1.18], [nx + 0.075, ny - 0.062, -1.18], [nx + 0.062, ny + 0.068, -1.18], [nx - 0.062, ny + 0.068, -1.18],
          [nx - 0.092, ny - 0.072, 0.04],  [nx + 0.092, ny - 0.072, 0.04],  [nx + 0.078, ny + 0.078, 0.04],  [nx - 0.078, ny + 0.078, 0.04],
          white
        );
        mb.addPrism(
          [nx - 0.092, ny - 0.072, 0.04], [nx + 0.092, ny - 0.072, 0.04], [nx + 0.078, ny + 0.078, 0.04], [nx - 0.078, ny + 0.078, 0.04],
          [nx - 0.072, ny - 0.058, 0.14], [nx + 0.072, ny - 0.058, 0.14], [nx + 0.062, ny + 0.064, 0.14], [nx - 0.062, ny + 0.064, 0.14],
          darkSteel
        );
        mb.addShipBox(nx, ny + 0.003, 0.142, 0.11, 0.088, 0.015, obsidian);
        mb.addPrism(
          [nx - 0.045, ny - 0.038, -1.28], [nx + 0.045, ny - 0.038, -1.28], [nx + 0.038, ny + 0.042, -1.28], [nx - 0.038, ny + 0.042, -1.28],
          [nx - 0.075, ny - 0.062, -1.18], [nx + 0.075, ny - 0.062, -1.18], [nx + 0.062, ny + 0.068, -1.18], [nx - 0.062, ny + 0.068, -1.18],
          silver
        );
        addWarpGrilleStrip(nx + side * 0.072, nx + side * 0.088, ny + 0.004, 0.026, -1.06, -0.02, side);
        addWarpGrilleStrip(nx - side * 0.072, nx - side * 0.088, ny + 0.004, 0.022, -1.04, -0.04, -side);
      }
    } else if (shipId === "kragor") {
      // Klingon Bird-of-Prey inspired Kragor Raider: dark olive armored hull, swept-down predator wings, forward cobra neck, crimson core & green wingtip disruptors!
      const kGreen = [0.22, 0.33, 0.23, 0.0];
      const kDark = [0.12, 0.18, 0.14, 0.0];
      const kArmor = [0.32, 0.40, 0.29, 0.0];
      const redGlow = [1.0, 0.20, 0.14, 0.96];
      const greenGlow = [0.20, 1.0, 0.36, 0.96];

      // 1. Main Armored Aft Engineering Hull
      mb.addPrism(
        [-0.36, -0.14, -0.92], [0.36, -0.14, -0.92], [0.28, 0.18, -0.92], [-0.28, 0.18, -0.92],
        [-0.44, -0.16, 0.18],  [0.44, -0.16, 0.18],  [0.34, 0.22, 0.18],  [-0.34, 0.22, 0.18],
        kGreen
      );
      // Dorsal Armored Spine & Ridges
      mb.addPrism(
        [-0.14, 0.16, -0.82], [0.14, 0.16, -0.82], [0.09, 0.30, -0.78], [-0.09, 0.30, -0.78],
        [-0.18, 0.20, 0.16],  [0.18, 0.20, 0.16],  [0.12, 0.32, 0.12],  [-0.12, 0.32, 0.12],
        kArmor
      );
      // Aft Glowing Red Impulse Thruster Bar
      mb.addShipBox(0, 0.02, -0.95, 0.52, 0.14, 0.06, redGlow);
      mb.addShipBox(0, 0.02, -0.91, 0.62, 0.20, 0.05, kDark);

      // 2. Long Forward Predator Neck
      mb.addPrism(
        [-0.16, -0.07, 0.14], [0.16, -0.07, 0.14], [0.12, 0.13, 0.14], [-0.12, 0.13, 0.14],
        [-0.10, -0.06, 1.06], [0.10, -0.06, 1.06], [0.08, 0.08, 1.06], [-0.08, 0.08, 1.06],
        kDark
      );
      // Armored Neck Rib Plates
      for (let z = 0.34; z <= 0.88; z += 0.26) {
        mb.addShipBox(0, 0.08, z, 0.24, 0.06, 0.10, kArmor);
      }

      // 3. Bulbous Cobra / Bird-of-Prey Command Bridge Head
      mb.addPrism(
        [-0.24, -0.10, 0.98], [0.24, -0.10, 0.98], [0.20, 0.14, 0.98], [-0.20, 0.14, 0.98],
        [-0.16, -0.08, 1.46], [0.16, -0.08, 1.46], [0.12, 0.09, 1.46], [-0.12, 0.09, 1.46],
        kGreen
      );
      // Glowing Crimson Forward Torpedo Launcher & Bridge Visor
      mb.addShipBox(0, -0.02, 1.48, 0.14, 0.07, 0.04, redGlow);
      mb.addShipBox(0, 0.11, 1.24, 0.26, 0.045, 0.12, redGlow);

      // 4. Swept-Down Predator Bird-of-Prey Wings (Attack Stance) + Wingtip Disruptor Cannons
      for (const side of [-1, 1]) {
        // Inner armored wing section
        mb.addPrism(
          [side * 0.36, -0.08, -0.62], [side * 0.98, -0.18, -0.34], [side * 0.98, -0.10, -0.34], [side * 0.36, 0.08, -0.62],
          [side * 0.38, -0.08, 0.12],  [side * 0.98, -0.18, 0.22],  [side * 0.98, -0.10, 0.22],  [side * 0.38, 0.08, 0.12],
          kGreen
        );
        // Outer sharply angled-down wing blade
        mb.addPrism(
          [side * 0.96, -0.18, -0.34], [side * 1.66, -0.44, -0.06], [side * 1.66, -0.37, -0.06], [side * 0.96, -0.10, -0.34],
          [side * 0.96, -0.18, 0.22],  [side * 1.64, -0.44, 0.36],  [side * 1.64, -0.37, 0.36],  [side * 0.96, -0.10, 0.22],
          kArmor
        );
        // Crimson War-Stripe Decal along Wing
        mb.addShipBox(side * 1.15, -0.22, -0.02, 0.36, 0.03, 0.16, redGlow);
        // Wingtip Heavy Disruptor Cannon Barrel + Glowing Emerald Emitter Tip
        mb.addShipBox(side * 1.66, -0.40, 0.42, 0.075, 0.075, 0.72, kDark);
        mb.addShipBox(side * 1.66, -0.40, 0.80, 0.09, 0.09, 0.14, greenGlow);
      }
    }

    return mb.build(gl);
  }

  function buildAsteroidMesh(gl, seed) {
    const mb = new StationMeshBuilder();
    const latN = 8, lonN = 12;
    const verts = [];
    const disp = (x, y, z) => {
      const n1 = Math.sin(x * 3.1 + seed * 1.7) * Math.cos(y * 2.7 - seed * 0.9) * Math.sin(z * 3.4 + seed);
      const n2 = Math.cos(x * 6.3 - z * 5.2 + seed * 2.3) * Math.sin(y * 5.8 + seed);
      return 1.0 + n1 * 0.28 + n2 * 0.11;
    };
    for (let i = 0; i <= latN; i++) {
      const th = (i / latN) * Math.PI;
      const st = Math.sin(th), ct = Math.cos(th);
      const row = [];
      for (let j = 0; j <= lonN; j++) {
        const ph = (j / lonN) * Math.PI * 2;
        const ux = st * Math.cos(ph), uy = ct, uz = st * Math.sin(ph);
        const r = disp(ux, uy, uz);
        const shade = 0.24 + (r - 0.7) * 0.35;
        const col = [
          Math.max(0.14, Math.min(0.52, shade * 1.06)),
          Math.max(0.13, Math.min(0.48, shade * 0.98)),
          Math.max(0.12, Math.min(0.44, shade * 0.90)),
          0.0,
        ];
        row.push({ p: [ux * r, uy * r, uz * r], col });
      }
      verts.push(row);
    }
    const pushTri = (a, b, c) => {
      const ux = b.p[0] - a.p[0], uy = b.p[1] - a.p[1], uz = b.p[2] - a.p[2];
      const vx = c.p[0] - a.p[0], vy = c.p[1] - a.p[1], vz = c.p[2] - a.p[2];
      let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
      const nl = Math.hypot(nx, ny, nz) || 1;
      nx /= nl; ny /= nl; nz /= nl;
      const base = mb.pos.length / 3;
      mb._v(a.p[0], a.p[1], a.p[2], nx, ny, nz, a.col);
      mb._v(b.p[0], b.p[1], b.p[2], nx, ny, nz, b.col);
      mb._v(c.p[0], c.p[1], c.p[2], nx, ny, nz, c.col);
      mb.idx.push(base, base + 1, base + 2);
    };
    for (let i = 0; i < latN; i++) {
      for (let j = 0; j < lonN; j++) {
        const v00 = verts[i][j], v10 = verts[i + 1][j];
        const v01 = verts[i][j + 1], v11 = verts[i + 1][j + 1];
        if (i > 0) pushTri(v00, v01, v10);
        if (i < latN - 1) pushTri(v10, v01, v11);
      }
    }
    return mb.build(gl);
  }

  function shipIdFromName(name) {
    const n = String(name || "").toLowerCase();
    if (n.includes("kervan") || n.includes("caravan") || n.includes("yük") || n.includes("yuk") || n.includes("freighter")) return "yuk_gemisi";
    if (n.includes("kazıcı") || n.includes("driller") || n.includes("madenci") || n.includes("mining")) return "madenci";
    if (n.includes("ufuk") || n.includes("horizon") || n.includes("keşif") || n.includes("kesif") || n.includes("explorer")) return "kesif";
    return "mekik";
  }

  class Space3DRenderer {
    constructor(canvas) {
      this.canvas = canvas;
      this.gl = canvas.getContext("webgl", { alpha: true, antialias: true, premultipliedAlpha: false });
      this.ready = false;
      if (!this.gl) return;
      const gl = this.gl;

      this.progPlanet = compileProgram(gl, VS_PLANET, FS_PLANET);
      this.progRing = compileProgram(gl, VS_RING, FS_RING);
      this.progStation = compileProgram(gl, VS_STATION, FS_STATION);
      this.progShip = compileProgram(gl, VS_SHIP, FS_SHIP);
      if (!this.progPlanet || !this.progRing || !this.progStation || !this.progShip) return;

      // Create 1x1 neutral fallback texture, then load generated seamless metallic hull plating texture
      this.shipHullTex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, this.shipHullTex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([196, 200, 206, 255]));
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      const hullImg = new Image();
      hullImg.crossOrigin = "anonymous";
      hullImg.onload = () => {
        try {
          // Resample to 1024x1024 power-of-two so gl.REPEAT + mipmaps work on all WebGL1 GPUs
          const pot = document.createElement("canvas");
          pot.width = 1024;
          pot.height = 1024;
          const pctx = pot.getContext("2d");
          pctx.drawImage(hullImg, 0, 0, 1024, 1024);
          gl.bindTexture(gl.TEXTURE_2D, this.shipHullTex);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, pot);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
          gl.generateMipmap(gl.TEXTURE_2D);
        } catch {
          // keep neutral fallback
        }
      };
      hullImg.src = "assets/ship-hull-tex.jpg";

      const sp = createSphereData(48, 36);
      this.spherePos = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.spherePos);
      gl.bufferData(gl.ARRAY_BUFFER, sp.pos, gl.STATIC_DRAW);
      this.sphereNorm = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.sphereNorm);
      gl.bufferData(gl.ARRAY_BUFFER, sp.norm, gl.STATIC_DRAW);
      this.sphereIdx = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.sphereIdx);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, sp.idx, gl.STATIC_DRAW);
      this.sphereCount = sp.idx.length;

      const rg = createRingData(1.38, 2.25, 64);
      this.ringPos = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.ringPos);
      gl.bufferData(gl.ARRAY_BUFFER, rg.pos, gl.STATIC_DRAW);
      this.ringIdx = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ringIdx);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, rg.idx, gl.STATIC_DRAW);
      this.ringCount = rg.idx.length;

      this.stationMeshes = {
        hub: buildStationMesh(gl, "hub"),
        refinery: buildStationMesh(gl, "refinery"),
        research: buildStationMesh(gl, "research"),
        outpost: buildStationMesh(gl, "outpost"),
        mining: buildStationMesh(gl, "mining"),
        shipyard: buildStationMesh(gl, "shipyard"),
      };

      this.shipMeshes = {
        mekik: buildShipMesh(gl, "mekik"),
        yuk_gemisi: buildShipMesh(gl, "yuk_gemisi"),
        madenci: buildShipMesh(gl, "madenci"),
        kesif: buildShipMesh(gl, "kesif"),
        kragor: buildShipMesh(gl, "kragor"),
      };
      this.asteroidMeshes = [
        buildAsteroidMesh(gl, 1.3),
        buildAsteroidMesh(gl, 3.7),
        buildAsteroidMesh(gl, 6.1),
      ];

      this.ready = true;
    }

    _computeEffectiveCam(cam, camOpts) {
      if (!camOpts || !camOpts.external) return cam;
      const yaw = camOpts.orbitYaw || 0;
      const pitch = camOpts.orbitPitch !== undefined ? camOpts.orbitPitch : 0.26;
      const dist = (camOpts.zoom || 38) * 1.46;
      const cp = Math.cos(pitch), sp = Math.sin(pitch);
      const cy = Math.cos(yaw), sy = Math.sin(yaw);
      // Camera offset in ship-local frame: behind (-Z), slightly above (+Y), orbiting by yaw/pitch
      const lx = sy * cp;
      const ly = sp;
      const lz = -cy * cp;
      const ox = cam.right[0] * lx + cam.up[0] * ly + cam.fwd[0] * lz;
      const oy = cam.right[1] * lx + cam.up[1] * ly + cam.fwd[1] * lz;
      const oz = cam.right[2] * lx + cam.up[2] * ly + cam.fwd[2] * lz;
      const ePos = [cam.pos[0] + ox * dist, cam.pos[1] + oy * dist, cam.pos[2] + oz * dist];

      // Aim slightly above ship center so ship sits heroically in lower-center of screen
      const tx = cam.pos[0] + cam.up[0] * 2.4;
      const ty = cam.pos[1] + cam.up[1] * 2.4;
      const tz = cam.pos[2] + cam.up[2] * 2.4;
      let fx = tx - ePos[0], fy = ty - ePos[1], fz = tz - ePos[2];
      const fl = Math.hypot(fx, fy, fz) || 1;
      fx /= fl; fy /= fl; fz /= fl;

      // eRight = normalize(cross(cam.up, eFwd)) — left-handed basis matching WASM Basis!
      let rx = cam.up[1] * fz - cam.up[2] * fy;
      let ry = cam.up[2] * fx - cam.up[0] * fz;
      let rz = cam.up[0] * fy - cam.up[1] * fx;
      const rl = Math.hypot(rx, ry, rz) || 1;
      rx /= rl; ry /= rl; rz /= rl;

      // eUp = cross(eFwd, eRight)
      const ux = fy * rz - fz * ry;
      const uy = fz * rx - fx * rz;
      const uz = fx * ry - fy * rx;
      return {
        pos: ePos,
        right: [rx, ry, rz],
        up: [ux, uy, uz],
        fwd: [fx, fy, fz],
      };
    }

    _drawShipMesh(gl, mesh, pos, right, up, fwd, scale) {
      const aPos = gl.getAttribLocation(this.progShip, "aPos");
      const aNorm = gl.getAttribLocation(this.progShip, "aNorm");
      const aCol = gl.getAttribLocation(this.progShip, "aColor");
      gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbPos);
      gl.enableVertexAttribArray(aPos);
      gl.vertexAttribPointer(aPos, 3, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbNorm);
      gl.enableVertexAttribArray(aNorm);
      gl.vertexAttribPointer(aNorm, 3, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbCol);
      gl.enableVertexAttribArray(aCol);
      gl.vertexAttribPointer(aCol, 4, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.ib);

      gl.uniform3fv(gl.getUniformLocation(this.progShip, "uObjPos"), pos);
      gl.uniform3fv(gl.getUniformLocation(this.progShip, "uObjRight"), right);
      gl.uniform3fv(gl.getUniformLocation(this.progShip, "uObjUp"), up);
      gl.uniform3fv(gl.getUniformLocation(this.progShip, "uObjFwd"), fwd);
      gl.uniform1f(gl.getUniformLocation(this.progShip, "uScale"), scale);
      gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_SHORT, 0);
    }

    render(frame, hideForHangarOrWarp, camOpts) {
      if (!this.ready) return;
      const gl = this.gl;
      const dpr = Math.min(window.devicePixelRatio || 1, 1.25);
      const w = this.canvas.clientWidth;
      const h = this.canvas.clientHeight;
      if (this.canvas.width !== Math.floor(w * dpr) || this.canvas.height !== Math.floor(h * dpr)) {
        this.canvas.width = Math.floor(w * dpr);
        this.canvas.height = Math.floor(h * dpr);
      }
      gl.viewport(0, 0, this.canvas.width, this.canvas.height);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

      if (hideForHangarOrWarp || !frame.cam || !frame.world3d) return;

      const aspect = Math.max(0.2, w / Math.max(1, h));
      const proj = makeProjectionMatrix(aspect, 2.5, 280000.0);
      const shipCam = frame.cam;
      const cam = this._computeEffectiveCam(shipCam, camOpts);
      const sunDir = frame.sun_dir || [-0.6, 0.35, 0.7];
      const time = frame.time || 0;

      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.disable(gl.CULL_FACE);

      // 1. Render True 3D Planets & Moons
      gl.disable(gl.BLEND);
      gl.useProgram(this.progPlanet);
      gl.uniformMatrix4fv(gl.getUniformLocation(this.progPlanet, "uProj"), false, proj);
      gl.uniform3fv(gl.getUniformLocation(this.progPlanet, "uCamPos"), cam.pos);
      gl.uniform3fv(gl.getUniformLocation(this.progPlanet, "uCamRight"), cam.right);
      gl.uniform3fv(gl.getUniformLocation(this.progPlanet, "uCamUp"), cam.up);
      gl.uniform3fv(gl.getUniformLocation(this.progPlanet, "uCamFwd"), cam.fwd);
      gl.uniform3fv(gl.getUniformLocation(this.progPlanet, "uSunDir"), sunDir);
      gl.uniform1f(gl.getUniformLocation(this.progPlanet, "uTime"), time);

      const aPPos = gl.getAttribLocation(this.progPlanet, "aPos");
      const aPNorm = gl.getAttribLocation(this.progPlanet, "aNorm");
      gl.bindBuffer(gl.ARRAY_BUFFER, this.spherePos);
      gl.enableVertexAttribArray(aPPos);
      gl.vertexAttribPointer(aPPos, 3, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.sphereNorm);
      gl.enableVertexAttribArray(aPNorm);
      gl.vertexAttribPointer(aPNorm, 3, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.sphereIdx);

      const parseHexRgb = (hex) => {
        const s = String(hex || "#ffdca8").replace("#", "");
        if (s.length !== 6) return [1.0, 0.86, 0.66];
        const n = parseInt(s, 16);
        if (!Number.isFinite(n)) return [1.0, 0.86, 0.66];
        return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
      };

      const starBody = frame.world3d.bodies.find((b) => b.kind === "star");
      const ringedBodies = [];
      for (const b of frame.world3d.bodies) {
        if (b.kind !== "planet" && b.kind !== "moon" && b.kind !== "star") continue;
        const isStar = b.kind === "star";
        // True physical lighting direction from the system's actual star to each planet!
        let pSunDir = sunDir;
        if (!isStar && starBody && starBody.pos) {
          const dx = starBody.pos[0] - b.pos[0];
          const dy = starBody.pos[1] - b.pos[1];
          const dz = starBody.pos[2] - b.pos[2];
          const dl = Math.hypot(dx, dy, dz) || 1;
          pSunDir = [dx / dl, dy / dl, dz / dl];
        }
        gl.uniform3fv(gl.getUniformLocation(this.progPlanet, "uSunDir"), pSunDir);
        if (isStar) {
          gl.uniform3fv(gl.getUniformLocation(this.progPlanet, "uStarColor"), parseHexRgb(b.color));
        }
        gl.uniform3fv(gl.getUniformLocation(this.progPlanet, "uObjPos"), b.pos);
        gl.uniform1f(gl.getUniformLocation(this.progPlanet, "uRadius"), b.radius);
        gl.uniform1f(gl.getUniformLocation(this.progPlanet, "uSpin"), time * (isStar ? 0.02 : 0.045));
        gl.uniform1i(gl.getUniformLocation(this.progPlanet, "uPlanetType"), isStar ? 20 : planetTypeFromBody(b));
        gl.drawElements(gl.TRIANGLES, this.sphereCount, gl.UNSIGNED_SHORT, 0);
        if (!isStar && b.rings) ringedBodies.push(b);
      }

      // 2. Render Hull-Plated, Window-Lit 3D Space Stations
      gl.useProgram(this.progStation);
      gl.uniformMatrix4fv(gl.getUniformLocation(this.progStation, "uProj"), false, proj);
      gl.uniform3fv(gl.getUniformLocation(this.progStation, "uCamPos"), cam.pos);
      gl.uniform3fv(gl.getUniformLocation(this.progStation, "uCamRight"), cam.right);
      gl.uniform3fv(gl.getUniformLocation(this.progStation, "uCamUp"), cam.up);
      gl.uniform3fv(gl.getUniformLocation(this.progStation, "uCamFwd"), cam.fwd);
      gl.uniform3fv(gl.getUniformLocation(this.progStation, "uSunDir"), sunDir);

      const aSPos = gl.getAttribLocation(this.progStation, "aPos");
      const aSNorm = gl.getAttribLocation(this.progStation, "aNorm");
      const aSCol = gl.getAttribLocation(this.progStation, "aColor");
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.shipHullTex);
      gl.uniform1i(gl.getUniformLocation(this.progStation, "uHullTex"), 0);

      for (const st of frame.world3d.stations) {
        const mesh = this.stationMeshes[st.kind] || this.stationMeshes.hub;
        gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbPos);
        gl.enableVertexAttribArray(aSPos);
        gl.vertexAttribPointer(aSPos, 3, gl.FLOAT, false, 0, 0);
        gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbNorm);
        gl.enableVertexAttribArray(aSNorm);
        gl.vertexAttribPointer(aSNorm, 3, gl.FLOAT, false, 0, 0);
        gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbCol);
        gl.enableVertexAttribArray(aSCol);
        gl.vertexAttribPointer(aSCol, 4, gl.FLOAT, false, 0, 0);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.ib);

        gl.uniform3fv(gl.getUniformLocation(this.progStation, "uObjPos"), st.pos);
        gl.uniform1f(gl.getUniformLocation(this.progStation, "uRadius"), st.radius * 1.18);
        const stSpin = st.kind === "shipyard" ? 0.0 : st.kind === "mining" ? time * 0.04 : time * 0.10;
        gl.uniform1f(gl.getUniformLocation(this.progStation, "uSpin"), stSpin);
        gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_SHORT, 0);
      }

      // 2.5 Render 3D Player Ship (in External 3rd-Person Camera) + All 3D Remote Player & NPC Ships!
      const drawPlayerShip = Boolean(camOpts && camOpts.external);
      const worldShips = (frame.world3d && frame.world3d.ships) || [];
      const worldAsteroids = (frame.world3d && frame.world3d.asteroids) || [];
      if (drawPlayerShip || worldShips.length > 0 || worldAsteroids.length > 0) {
        gl.useProgram(this.progShip);
        gl.uniformMatrix4fv(gl.getUniformLocation(this.progShip, "uProj"), false, proj);
        // Camera-relative rendering in 64-bit JS prevents float32 jitter at 50–200km outer-system coordinates!
        gl.uniform3fv(gl.getUniformLocation(this.progShip, "uCamPos"), [0, 0, 0]);
        gl.uniform3fv(gl.getUniformLocation(this.progShip, "uCamRight"), cam.right);
        gl.uniform3fv(gl.getUniformLocation(this.progShip, "uCamUp"), cam.up);
        gl.uniform3fv(gl.getUniformLocation(this.progShip, "uCamFwd"), cam.fwd);
        gl.uniform3fv(gl.getUniformLocation(this.progShip, "uSunDir"), sunDir);
        gl.uniform1f(gl.getUniformLocation(this.progShip, "uTime"), time);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, this.shipHullTex);
        gl.uniform1i(gl.getUniformLocation(this.progShip, "uHullTex"), 0);

        if (drawPlayerShip) {
          const sid = (camOpts && camOpts.shipId) || "mekik";
          const mesh = this.shipMeshes[sid] || this.shipMeshes.mekik;
          const shipScale = sid === "yuk_gemisi" ? 16.0 : sid === "kesif" ? 15.5 : sid === "madenci" ? 14.5 : 12.5;
          // Gentle living hover + flight banking roll when steering
          const bank = (camOpts && camOpts.bankAngle) || 0;
          const cb = Math.cos(bank), sb = Math.sin(bank);
          const rRight = [
            shipCam.right[0] * cb + shipCam.up[0] * sb,
            shipCam.right[1] * cb + shipCam.up[1] * sb,
            shipCam.right[2] * cb + shipCam.up[2] * sb,
          ];
          const rUp = [
            shipCam.up[0] * cb - shipCam.right[0] * sb,
            shipCam.up[1] * cb - shipCam.right[1] * sb,
            shipCam.up[2] * cb - shipCam.right[2] * sb,
          ];
          const bob = Math.sin(time * 2.2) * 0.28;
          const sPos = [
            (shipCam.pos[0] + rUp[0] * bob) - cam.pos[0],
            (shipCam.pos[1] + rUp[1] * bob) - cam.pos[1],
            (shipCam.pos[2] + rUp[2] * bob) - cam.pos[2],
          ];
          this._drawShipMesh(gl, mesh, sPos, rRight, rUp, shipCam.fwd, shipScale);
        }

        for (const rs of worldShips) {
          const rsid = rs.kind === "kragor" ? "kragor" : rs.kind === "npc" ? "yuk_gemisi" : shipIdFromName(rs.ship_name);
          const mesh = this.shipMeshes[rsid] || this.shipMeshes.mekik;
          const sc = rsid === "kragor" ? 26.0 : rsid === "yuk_gemisi" ? 20.0 : rsid === "kesif" ? 19.0 : rsid === "madenci" ? 17.5 : 16.0;
          // Build orthonormal 3D ship basis from its true flight direction vector!
          let fx = (rs.dir && rs.dir[0]) || 0;
          let fy = (rs.dir && rs.dir[1]) || 0;
          let fz = (rs.dir && rs.dir[2]) || -1;
          const fl = Math.hypot(fx, fy, fz);
          if (fl > 0.001) { fx /= fl; fy /= fl; fz /= fl; }
          else { fx = 0; fy = 0; fz = -1; }
          // worldUp = (0,1,0) unless flying straight up/down
          const upRef = Math.abs(fy) > 0.95 ? [1, 0, 0] : [0, 1, 0];
          let rx = upRef[1] * fz - upRef[2] * fy;
          let ry = upRef[2] * fx - upRef[0] * fz;
          let rz = upRef[0] * fy - upRef[1] * fx;
          const rl = Math.hypot(rx, ry, rz) || 1;
          rx /= rl; ry /= rl; rz /= rl;
          const ux = fy * rz - fz * ry;
          const uy = fz * rx - fx * rz;
          const uz = fx * ry - fy * rx;
          const relPos = [rs.pos[0] - cam.pos[0], rs.pos[1] - cam.pos[1], rs.pos[2] - cam.pos[2]];
          this._drawShipMesh(gl, mesh, relPos, [rx, ry, rz], [ux, uy, uz], [fx, fy, fz], sc);
        }

        // 2.6 Render True 3D Rocky Asteroids with Hardware Depth Buffer Occlusion!
        for (let ai = 0; ai < worldAsteroids.length; ai++) {
          const ast = worldAsteroids[ai];
          const relPos = [ast.pos[0] - cam.pos[0], ast.pos[1] - cam.pos[1], ast.pos[2] - cam.pos[2]];
          const ang = (ast.phase || 0) + (frame.time || 0) * 0.14;
          const ca = Math.cos(ang), sa = Math.sin(ang);
          const tilt = ((ai % 5) - 2) * 0.28;
          const ct = Math.cos(tilt), st = Math.sin(tilt);
          const right = [ca, 0, -sa];
          const up = [sa * st, ct, ca * st];
          const fwd = [sa * ct, -st, ca * ct];
          const mesh = this.asteroidMeshes[ai % this.asteroidMeshes.length];
          this._drawShipMesh(gl, mesh, relPos, right, up, fwd, ast.radius || 28);
        }
      }

      // 3. Render Translucent 3D Tilted Planetary Rings
      if (ringedBodies.length > 0) {
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
        gl.depthMask(false);
        gl.useProgram(this.progRing);
        gl.uniformMatrix4fv(gl.getUniformLocation(this.progRing, "uProj"), false, proj);
        gl.uniform3fv(gl.getUniformLocation(this.progRing, "uCamPos"), cam.pos);
        gl.uniform3fv(gl.getUniformLocation(this.progRing, "uCamRight"), cam.right);
        gl.uniform3fv(gl.getUniformLocation(this.progRing, "uCamUp"), cam.up);
        gl.uniform3fv(gl.getUniformLocation(this.progRing, "uCamFwd"), cam.fwd);
        gl.uniform3fv(gl.getUniformLocation(this.progRing, "uSunDir"), sunDir);

        const aRPos = gl.getAttribLocation(this.progRing, "aPos");
        gl.bindBuffer(gl.ARRAY_BUFFER, this.ringPos);
        gl.enableVertexAttribArray(aRPos);
        gl.vertexAttribPointer(aRPos, 3, gl.FLOAT, false, 0, 0);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ringIdx);

        for (const b of ringedBodies) {
          gl.uniform3fv(gl.getUniformLocation(this.progRing, "uObjPos"), b.pos);
          gl.uniform1f(gl.getUniformLocation(this.progRing, "uRadius"), b.radius);
          const rc = b.id === "mavi_dev" ? [0.68, 0.84, 0.98] : [0.86, 0.90, 0.94];
          gl.uniform3fv(gl.getUniformLocation(this.progRing, "uRingColor"), rc);
          gl.drawElements(gl.TRIANGLES, this.ringCount, gl.UNSIGNED_SHORT, 0);
        }
        gl.depthMask(true);
        gl.disable(gl.BLEND);
      }
    }
  }

  window.YorungeSpace3D = Space3DRenderer;
})();
