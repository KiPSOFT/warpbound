#[test]
fn world_shaders_validate() {
    for kind in ["PLANET", "SHIP", "STATION", "RING", "SKY", "BAY", "CREW", "DECK", "VFX"] {
        for (ext, stage) in [
            ("VS", naga::ShaderStage::Vertex),
            ("FS", naga::ShaderStage::Fragment),
        ] {
            let source = if matches!(kind, "BAY" | "DECK") && ext == "VS" {
                "SHIP"
            } else {
                kind
            };
            let name = format!("assets/{source}.{ext}");
            let src = std::fs::read_to_string(&name).unwrap();
            let module = naga::front::glsl::Frontend::default()
                .parse(&stage.into(), &src)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            let info = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            let wgsl = naga::back::wgsl::write_string(
                &module,
                &info,
                naga::back::wgsl::WriterFlags::empty(),
            )
            .unwrap();
            if ext == "FS" && matches!(kind, "STATION" | "SHIP") {
                let shade = wgsl.split("fn shade(").nth(1).unwrap();
                let last_sample = shade.rfind("textureSample(").unwrap();
                assert!(
                    last_sample < shade.find("return").unwrap(),
                    "{name} samples after a material return"
                );
            }
            if let Ok(dir) = std::env::var("WARPBOUND_WGSL") {
                std::fs::write(
                    std::path::Path::new(&dir).join(format!("{kind}.{ext}.wgsl")),
                    wgsl,
                )
                .unwrap();
            }
        }
    }
}

fn validate_wgsl(path: &str) {
    let src = std::fs::read_to_string(path).unwrap();
    let module = naga::front::wgsl::parse_str(&src)
        .unwrap_or_else(|e| panic!("{path}: {}", e.emit_to_string(&src)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{path}: {e}"));
}

#[test]
fn post_shader_validates() {
    validate_wgsl("src/post.wgsl");
}

#[test]
fn ribbon_shader_validates() {
    validate_wgsl("src/ribbon.wgsl");
}

#[test]
fn sky_bake_shader_validates() {
    validate_wgsl("src/sky_bake.wgsl");
}
