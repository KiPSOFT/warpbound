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

    float fbm3(vec3 p) {
      float v = 0.0;
      float a = 0.5;
      for (int i = 0; i < 3; i++) {
        v += a * noise(p);
        p = p * 2.08 + vec3(3.1, 1.7, 2.3);
        a *= 0.48;
      }
      return v;
    }

    float terranCloud(vec3 pt) {
      vec3 cloudP = pt * 7.4 + vec3(uTime * 0.012, 0.0, uTime * 0.004);
      vec3 wind = vec3(noise(cloudP * 1.4), noise(cloudP * 1.7 + 3.0), noise(cloudP * 1.9 - 3.0)) - 0.5;
      float veil = fbm(cloudP + wind * 0.66);
      float cloudDetail = fbm(cloudP * 3.8 + wind * 0.7);
      return smoothstep(0.47, 0.72, veil * 0.73 + cloudDetail * 0.27);
    }

    float terranCloudShadow(vec3 pt) {
      vec3 cloudP = pt * 7.4 + vec3(uTime * 0.012, 0.0, uTime * 0.004);
      return smoothstep(0.42, 0.70, fbm3(cloudP));
    }

    vec3 worldToObjDir(vec3 w, mat3 invAxes, float cs, float sn) {
      vec3 r = invAxes * w;
      return vec3(r.x * cs - r.z * sn, r.y, r.x * sn + r.z * cs);
    }

    void shade() {
      vec3 p = normalize(vObjPos);
      vec3 n = normalize(vWorldNorm);
      vec3 l = normalize(uSunDir);
      vec3 v = normalize(vViewDir);

      if (uPlanetType == 24) {
        // Volumetric Rayleigh/Mie outer atmospheric limb shell (backface-only)
        vec3 ray = normalize(uObjPos + vWorldNorm * uRadius);
        if (dot(ray, n) <= 0.0 || dot(ray, uObjPos) <= 0.0) discard;
        vec3 offset = ray * dot(ray, uObjPos) - uObjPos;
        float offLen = length(offset);
        float h = max(0.0, offLen * 1.052 / uRadius - 1.0);
        vec3 radial = offLen > 0.0001 ? (offset / offLen) : n;
        float sunDot = dot(radial, l);
        float dayScatter = smoothstep(-0.32, 0.55, sunDot);
        float twilight = smoothstep(-0.30, 0.02, sunDot) * (1.0 - smoothstep(0.02, 0.36, sunDot));
        float mie = pow(max(0.0, dot(ray, l)), 6.0) * smoothstep(-0.45, 0.25, sunDot);
        float density = exp(-h * 58.0) * (1.0 - smoothstep(0.036, 0.052, h));
        vec3 scatterCol = mix(uRingColor, vec3(1.0, 0.46, 0.18), twilight * 0.62) * (0.10 + 1.18 * dayScatter)
                        + mix(uRingColor, envSun.rgb, 0.55) * mie * 1.45;
        result = vec4(scatterCol * density * objX.x * 1.35, 0.0);
        return;
      }

      if (uPlanetType == 25) {
        // Frosted crystalline ring-ice & dark silicate boulder material
        float coarse = fbm(vObjPos * 7.5);
        float facets = fbm(vObjPos * 34.0);
        float crystal = noise(vObjPos * 115.0);
        float iceMask = smoothstep(0.36, 0.72, coarse + 0.22 * facets);
        vec3 silicate = mix(vec3(0.16, 0.15, 0.14), vec3(0.38, 0.36, 0.34), facets);
        vec3 ice = mix(uRingColor * 0.85, vec3(0.86, 0.96, 1.0), 0.52) * (0.85 + 0.28 * crystal);
        vec3 bAlbedo = mix(silicate, ice, iceMask);
        float day = max(dot(n, l), 0.0);
        vec3 hVec = normalize(l + v);
        float glint = pow(max(0.0, dot(n, hVec)), mix(24.0, 96.0, iceMask)) * (0.35 + 1.25 * crystal) * iceMask * day;
        float sss = pow(clamp(dot(-v, l) * 0.5 + 0.5, 0.0, 1.0), 2.5) * iceMask * 0.28;
        float rim = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 2.6);
        vec3 nebAmb = (envGas.rgb * 0.14 + envCore.rgb * 0.08) * envGas.w;
        vec3 lit = bAlbedo * (vec3(0.16, 0.19, 0.23) + nebAmb + day * 1.18)
                 + mix(uRingColor, vec3(0.85, 0.96, 1.0), 0.55) * sss
                 + mix(vec3(0.95, 0.98, 1.0), envSun.rgb, 0.45) * glint
                 + mix(uRingColor, envGas.rgb * 0.6 + vec3(0.35), 0.5) * rim * (0.14 + 0.42 * day);
        result = vec4(lit, 1.0);
        return;
      }

      if (uPlanetType == 21) {
        // Evaluate only the far side of the transparent shell. Impact is
        // measured in photosphere radii, independent of field of view.
        vec3 ray = normalize(uObjPos + vWorldNorm * uRadius);
        if (dot(ray,n) <= 0.0) discard;
        vec3 offset = ray * dot(ray,uObjPos) - uObjPos;
        float h = max(0.0, length(offset) * max(1.65,objX.y) / uRadius - 1.0);
        vec3 radial = normalize(offset);
        float phase = uTime * 0.22 + uRadius * 0.013;
        float flux = fbm(radial * 8.0 + vec3(phase * 0.28));
        float threads = noise(radial * 64.0 + vec3(flux * 4.0 - h * 5.0));
        float eruption = smoothstep(0.53,0.79,flux) * (0.45 + threads);
        float reach = 0.036 + 0.17 * eruption;
        float fire = 0.68 * exp(-h / reach) + 0.36 * exp(-h * 5.8);
        fire *= 1.0 - smoothstep(0.42,0.62,h);
        // A diffuse local corona enhancement backs the actual world-space
        // prominence meshes submitted separately by the renderer.
        float outburst=objX.x;
        vec3 centerRay=normalize(uObjPos);
        vec3 magnetic=vec3(.78,.31,.44);
        vec3 projected=magnetic-centerRay*dot(magnetic,centerRay);
        vec3 axis=normalize(projected+vec3(.0001));
        float plume=pow(max(0.,dot(radial,axis)),12.);
        float local=outburst*plume*(.36+.64*threads);
        fire+=local*.56*exp(-h/(.10+.31*outburst))*(1.-smoothstep(.53,.98,h));
        vec3 corona=uStarColor*vec3(1.0,.88,.76)*fire * 1.65;
        result=vec4(corona,0.);
        return;
      }

      if (uPlanetType == 23) {
        // Layered carbonaceous/silicate stone. Surface variation, rather than
        // faceted gray paint, preserves the irregular silhouette in sunlight.
        float coarse = fbm(vObjPos*8.0);
        float pebbles = fbm(vObjPos*39.0);
        float grains = noise(vObjPos*126.0);
        float fissure = 1.0-smoothstep(.008,.057,abs(coarse+.16*pebbles-.45));
        vec3 mineral = mix(vec3(.14,.12,.105),vec3(.40,.36,.32),smoothstep(.20,.71,coarse));
        mineral *= (.78+.40*pebbles+.18*grains)*(1.0-.43*fissure);
        float day = max(dot(n,l),0.0);
        float rim = pow(1.0-clamp(dot(n,v),0.0,1.0),2.4);
        vec3 nebAmb = (envGas.rgb * 0.08 + envCore.rgb * 0.04) * envGas.w;
        result=vec4(mineral*(vec3(.23)+1.23*day+nebAmb)+vec3(.053,.061,.075)*rim*(.20+.80*day),1.0);
        return;
      }

      if (uPlanetType == 22) {
        // A comet is exceptionally dark, porous organic-rich rubble and ice.
        // Retain real dark hemispheres instead of treating it as a gray
        // shiny asteroid. Fine crust, pits and dirty ice catch the sun.
        float v1=fbm(p*12.8),v2=fbm(p*58.0);
        float crevice=1.-smoothstep(.009,.075,abs(v1+.13*v2-.52));
        float ice=smoothstep(.62,.79,fbm(p*23.5+.25*v1))*smoothstep(.36,.72,v2);
        vec3 coal=mix(vec3(.12,.105,.09),vec3(.30,.28,.25),v1);
        vec3 crust=mix(coal,vec3(.55,.56,.55),ice*.60);
        crust*=1.-.38*crevice;
        float day=max(0.,dot(n,l));
        float reflected=pow(max(0.,dot(n,normalize(l+v))),12.)*ice*.12;
        vec3 lit=crust*(.05+1.1*day)+vec3(.64,.69,.71)*reflected;
        lit+=vec3(.07,.09,.11)*pow(1.-clamp(dot(n,v),0.,1.),3.)*day*.21;
        result=vec4(lit,1.);
        return;
      }

      if (uPlanetType == 20) {
        float t = uTime * 0.085 + uRadius * 0.013;
        vec3 flow = vec3(fbm(p*4.0 + t), fbm(p*5.0 - t), noise(p*8.0 + t));
        vec3 q = p + 0.135 * (flow - 0.5);
        float field = fbm(q*7.0 + vec3(0,t,0));
        float cells = fbm(q*42.0 - vec3(t,0,t));
        float filaments = 1.0 - smoothstep(0.008,0.075,abs(field + 0.19*cells - 0.61));
        float heat = smoothstep(0.21,0.79,0.55*field + 0.45*cells);
        vec3 ember = uStarColor * vec3(0.72,0.32,0.18);
        vec3 hot = mix(uStarColor,vec3(1.0),0.46);
        vec3 surface = mix(ember, hot, heat);
        surface += uStarColor * (0.28 * filaments + 0.17 * cells);
        float limb = 1.0 - clamp(dot(n,v),0.0,1.0);
        if (objX.y>0.0) {
            float g1=fbm(q*102.0+vec3(t*.1,0.,0.));
            float g2=noise(q*215.0);
            float cell=1.0-smoothstep(.008,.062,abs(g1-.56));
            float fineHeat=clamp(.44+.55*g1+.10*g2,0.,1.);
            vec3 warm=mix(uStarColor*vec3(.82,.65,.51),mix(uStarColor,vec3(1.),.56),fineHeat);
            float region=pow(max(0.,dot(p,normalize(vec3(.77,.35,.47)))),85.);
            float spot=smoothstep(.33,.69,noise(q*46.0))*region;
            warm*=1.0-.67*spot;
            warm+=vec3(.10,.06,.022)*cell;
            surface=mix(surface,warm,.81*objX.y);
        }
        result = vec4((surface * (1.0 - 0.25*limb) + hot * pow(limb,5.0)*0.52) * 1.55,1.0);
        return;
      }

      // Object-space ridges stay attached to the rotating crust.
      float pixSize = length(fwidth(p));
      float detailLod = smoothstep(0.035, 0.015, pixSize);
      float cs = cos(uSpin), sn = sin(uSpin);
      float grain = 0.49;
      vec3 bumpN = n;
      if (detailLod > 0.001) {
        grain = mix(0.49, fbm(p * 36.0 + vec3(noise(p * 7.0) * 3.0)), detailLod);
        vec3 tangent = normalize(cross(abs(p.y) < 0.95 ? vec3(0,1,0) : vec3(1,0,0), p));
        vec3 bitangent = cross(p, tangent);
        float base = noise(p * 24.0);
        vec3 slope = (tangent * (base - noise(p * 24.0 + tangent * 0.18))
                   + bitangent * (base - noise(p * 24.0 + bitangent * 0.18))) * detailLod;
        bumpN = normalize(n + vec3(cs*slope.x + sn*slope.z, slope.y, cs*slope.z - sn*slope.x));
      }
      float relief = abs(grain - 0.49);
      mat3 invAxes = transpose(mat3(cross(uObjUp, uObjFwd), uObjUp, uObjFwd));
      vec3 objSunTan = worldToObjDir(l - n * dot(n, l), invAxes, cs, sn);
      vec3 objViewTan = worldToObjDir(v - n * dot(n, v), invAxes, cs, sn);
      vec3 p_cloud = normalize(p + objViewTan * 0.008);
      vec3 p_shadow = normalize(p + objSunTan * 0.018);

      vec3 albedo = vec3(0.5);
      vec3 atmoColor = vec3(0.35, 0.72, 1.0);
      vec3 emissive = vec3(0.0);
      float specStrength = 0.08;
      float atmoStrength = 0.78;
      vec3 useN = n;
      float clouds = 0.0;
      float cloudShadow = 0.0;
      float cloudOpacity = 0.0;
      vec3 cloudCol = vec3(0.92, 0.96, 0.99);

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
        albedo = mix(albedo, vec3(0.45, 0.15, 0.06), smoothstep(0.62, 0.78, grain));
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
        // Terran surface: deep ocean, terrain biomes, smaller coastal
        // shallows and separate moving cloud wisps. Keep the same procedural
        // world silhouette; change material/exposure rather than geography.
        float h=fbm(p*3.2)+(grain-.49)*.12;
        float detail=fbm(p*11.0);
        float terrain=h+(detail-.5)*.07;
        float isLand=smoothstep(.495,.525,h);
        float coast=exp(-abs(h-.495)*38.);
        vec3 ocean=mix(vec3(.035,.09,.185),vec3(.095,.30,.38),coast*.75);
        float dry=smoothstep(.48,.78,terrain+.13*noise(p*25.));
        vec3 vegetated=mix(vec3(.10,.22,.12),vec3(.24,.34,.17),detail);
        vec3 soil=mix(vec3(.35,.28,.18),vec3(.57,.49,.36),detail);
        vec3 land=mix(vegetated,soil,dry);
        land=mix(land,vec3(.73,.71,.65),smoothstep(.72,.86,h+detail*.12));
        albedo=mix(ocean,land,isLand);
        useN=normalize(mix(n,bumpN,isLand*.74));
        float polar=smoothstep(.75,.88,abs(p.y)+(h-.5)*.18);
        albedo=mix(albedo,vec3(.86,.90,.94),polar);
        clouds = terranCloud(p_cloud);
        if (dot(n, l) > -0.18) {
          cloudShadow = terranCloudShadow(p_shadow);
        }
        cloudOpacity = 0.86;
        cloudCol = vec3(0.86, 0.90, 0.93);
        specStrength = mix(.32, .045, isLand);
        atmoColor=vec3(.23,.51,.80);
        atmoStrength=.70;
      } else if (uPlanetType == 6) {
        // 6. Ocean World: deep global sea with turquoise coral archipelagos & cyclone clouds
        float h = fbm(p * 4.2);
        float isle = smoothstep(0.66, 0.71, h);
        vec3 sea = mix(vec3(0.02, 0.15, 0.38), vec3(0.08, 0.58, 0.74), smoothstep(0.35, 0.66, h));
        albedo = mix(sea, vec3(0.28, 0.64, 0.38), isle);
        clouds = smoothstep(0.54, 0.76, fbm(p_cloud * 5.2 + vec3(uTime * 0.016, 0.0, 0.0)));
        if (dot(n, l) > -0.18) {
          cloudShadow = smoothstep(0.49, 0.71, fbm3(p_shadow * 5.2 + vec3(uTime * 0.016, 0.0, 0.0)));
        }
        cloudOpacity = 0.76;
        cloudCol = vec3(0.95, 0.99, 1.0);
        specStrength = (1.0 - isle) * 0.65;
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
        clouds = smoothstep(0.50, 0.72, fbm(p_cloud * 5.0 + vec3(uTime * 0.014, 0.0, 0.0)));
        if (dot(n, l) > -0.18) {
          cloudShadow = smoothstep(0.45, 0.67, fbm3(p_shadow * 5.0 + vec3(uTime * 0.014, 0.0, 0.0)));
        }
        cloudOpacity = 0.66;
        cloudCol = vec3(0.92, 0.98, 0.96);
        useN = normalize(mix(n, bumpN, isLand * 0.7));
        specStrength = mix(0.45, 0.05, isLand);
        atmoColor = vec3(0.32, 0.90, 0.72);
      } else if (uPlanetType == 9) {
        // 9. Savanna Steppe: warm terracotta/amber plains & turquoise inland seas
        float h = fbm(p * 3.6);
        float isLand = smoothstep(0.44, 0.48, h);
        albedo = mix(vec3(0.08, 0.38, 0.52), mix(vec3(0.68, 0.52, 0.24), vec3(0.46, 0.52, 0.22), fbm(p * 8.0)), isLand);
        clouds = smoothstep(0.55, 0.78, fbm(p_cloud * 5.4 + vec3(uTime * 0.013, 0.0, 0.0)));
        if (dot(n, l) > -0.18) {
          cloudShadow = smoothstep(0.50, 0.72, fbm3(p_shadow * 5.4 + vec3(uTime * 0.013, 0.0, 0.0)));
        }
        cloudOpacity = 0.52;
        cloudCol = vec3(0.95, 0.96, 0.94);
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
        emissive = mix(vec3(0.08, 0.92, 0.85), vec3(0.68, 0.28, 1.0), grain) * bio * 0.75;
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

      if (uPlanetType == 4 || (uPlanetType >= 13 && uPlanetType <= 16)) {
        // Sheared jet streams with narrow, turbulent cloud edges.
        float latitude = p.y + 0.085 * fbm(p * 6.0 + vec3(uTime * 0.009)) + 0.012 * grain;
        float jet = sin(latitude * 115.0 + 2.4 * grain);
        albedo *= 0.93 + 0.11 * jet + 0.28 * (grain - 0.48);
        albedo = mix(albedo, vec3(1.0,0.96,0.9), 0.21 * smoothstep(0.78,1.0,jet));
      } else {
        albedo *= 0.90 + 0.82 * relief + 0.24 * (grain - 0.48);
      }

      if (cloudOpacity > 0.0) {
        float shadowMask = 1.0 - 0.56 * cloudShadow * (1.0 - clouds * 0.85);
        albedo *= shadowMask;
        specStrength *= shadowMask * (1.0 - clouds * cloudOpacity);
        float cloudBump = clamp(0.88 + 0.16 * (clouds - cloudShadow), 0.72, 1.08);
        float cloudTerm = exp(-pow((dot(n, l) - 0.04) * 4.5, 2.0));
        vec3 sunsetCloud = mix(cloudCol, vec3(1.0, 0.64, 0.48), cloudTerm * 0.58) * cloudBump;
        albedo = mix(albedo, sunsetCloud, clouds * cloudOpacity);
        useN = normalize(mix(useN, n, clouds * cloudOpacity * 0.75));
      }

      float ndl = dot(useN, l);
      float day = smoothstep(-0.14, 0.2, dot(n,l));
      float diffuse = sqrt(max(0.0, ndl)) * day;
      float edge = 1.0 - clamp(dot(n,v), 0.0, 1.0);
      vec3 halfVec = normalize(l + v);
      float gloss = smoothstep(0.16, 0.52, specStrength);
      float spec = pow(max(0.0, dot(useN, halfVec)), mix(28.0, 128.0, gloss))
                 * specStrength * day * (0.65 + edge);
      vec3 nebAmb = (envGas.rgb * 0.08 + envCore.rgb * 0.04) * envGas.w;
      vec3 lit = albedo * (vec3(0.085,0.105,0.15) + nebAmb + diffuse * 0.98)
               + mix(vec3(1.0, 0.96, 0.88), envSun.rgb, 0.40) * spec + emissive * 1.45;
      float scatter = smoothstep(-0.38, 0.52, dot(n,l));
      float terminator = exp(-pow(dot(n,l) * 4.2, 2.0)) * atmoStrength * 0.26;
      vec3 twilight = mix(atmoColor, vec3(1.0, 0.48, 0.24), 0.65) * terminator;
      float rayleigh = atmoStrength * (0.08 + 0.96 * scatter) * pow(edge, 2.2);
      float mieBacklit = atmoStrength * pow(max(0.0, dot(-v, l)), 5.0) * pow(edge, 3.2) * smoothstep(-0.42, 0.25, dot(n, l));
      vec3 rayleighCol = mix(atmoColor, vec3(1.0, 0.54, 0.26), terminator * 0.85);
      vec3 mieCol = mix(atmoColor, envSun.rgb, 0.55) * 1.35;
      vec3 finalColor = lit + twilight + rayleigh * (0.74 * rayleighCol + 0.48 * pow(edge, 5.5)) + mieBacklit * mieCol;

      // Only on atmospheric planets. A tilted magnetic axis rotates with the
      // planet and confines the emission to two narrow high-latitude ovals.
      if (objX.x == 2.0) {
        float polar = abs(dot(p,normalize(vec3(0.14,1.0,0.12))));
        if (polar > 0.76) {
          vec3 q = vec3(p.x,0.0,p.z);
          float fold = noise(q*12.0+vec3(0.0,uTime*0.16,0.0));
          float band = polar - 0.886 + 0.077*(fold-0.5);
          float curtain = exp(-abs(band)*60.0) + 0.26*exp(-abs(band-0.042)*101.0);
          float rays = 0.48 + 0.65*noise(q*96.0+vec3(0.0,uTime*0.6,0.0));
          vec3 hue = mix(vec3(0.10,1.0,0.68),vec3(0.48,0.24,1.0),smoothstep(0.0,0.047,band));
          finalColor += hue * curtain * rays * (1.0 - 0.67*day) * 1.45;
        }
      } else if (objX.x == 4.0) {
        // Brief luminous ablation tracks confined to the atmospheric disc.
        for (int i=0; i<6; ++i) {
          float meteorTime=objX.z>0.5?objX.y:uTime;
          float seq = float(i)*1.618+meteorTime*(objX.z>0.5?.47+.09*float(i):.64);
          float age = fract(seq);
          vec3 shift = vec3(float(i),floor(seq),7.8);
          float a = 6.283185*hash(shift);
          vec3 start = normalize(vec3(cos(a), hash(shift+1.0)-.5, sin(a)));
          vec3 track = normalize(cross(start,vec3(.23,1.,.2)));
          vec3 delta = p-start;
          float x = age*.28 - dot(delta,track);
          float y = dot(delta,cross(start,track));
          float flash = smoothstep(.0,.16,age)*(1.-smoothstep(.6,.96,age));
          float streak = exp(-abs(y)*340.-max(0.,x)*24.+min(0.,x)*270.);
          float variation=.58+.42*hash(shift+4.0);
          finalColor += mix(vec3(.79,.65,.47),vec3(.87,.83,.72),variation)
              *flash*streak*smoothstep(.85,.97,dot(start,p)) * 1.45;
        }
      }
      result = vec4(finalColor, 1.0);
    }

void main(){
  shade();
  result.rgb = pow(max(result.rgb,vec3(0.0)),vec3(2.2));
}
