use std::{collections::BTreeSet, fs, path::Path};

fn material_codes(name: &str) -> BTreeSet<i32> {
    let bytes = fs::read(format!("assets/{name}.mesh")).unwrap();
    let num = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    assert!(
        (3..=u16::MAX as usize).contains(&num),
        "{name}: 16-bit mesh budget"
    );
    let (vertices, indices) = bytes[4..].split_at(num * 40);
    assert!(
        !indices.is_empty() && indices.len() % 6 == 0,
        "{name}: triangular indices"
    );
    let codes: Vec<i32> = vertices
        .chunks_exact(40)
        .map(|v| {
            let material = f32::from_le_bytes(v[36..40].try_into().unwrap());
            assert!(material.is_finite());
            (material * 100.).round() as i32
        })
        .collect();

    for tri in indices.chunks_exact(6) {
        let index = |i| u16::from_le_bytes([tri[i], tri[i + 1]]) as usize;
        let corners = [index(0), index(2), index(4)];
        assert!(
            corners.iter().all(|&i| i < num),
            "{name}: invalid vertex index"
        );
        if corners.iter().any(|&i| codes[i] > 105) {
            assert!(
                corners.iter().all(|&i| codes[i] == codes[corners[0]]),
                "{name}: Blender material IDs must not interpolate across faces"
            );
        }
    }
    codes.into_iter().collect()
}

#[test]
fn updated_fleet_uses_blender_materials_and_transparent_shipyard_art() {
    let allowed = BTreeSet::from([110, 120, 130, 142, 154, 165]);
    for name in ["poyraz", "siper", "atlas", "kesif"] {
        let codes = material_codes(name);
        assert!(
            codes.is_subset(&allowed),
            "{name}: unexpected material {codes:?}"
        );
        for code in [110, 120, 142, 154] {
            assert!(
                codes.contains(&code),
                "{name}: missing hull, metal, glass or thruster ({code})"
            );
        }

        let path = Path::new("../../web/assets").join(format!("ship-{name}.png"));
        let preview = image::open(path).unwrap().to_rgba8();
        assert!(preview.width() >= 380 && preview.height() >= 280);
        assert!(preview.pixels().any(|p| p[3] == 0));
        assert!(preview.pixels().filter(|p| p[3] > 240).count() > 8_000);
    }

    for name in ["mekik", "yuk_gemisi", "madenci", "kragor"] {
        assert!(
            material_codes(name).iter().all(|&code| code <= 100),
            "{name}: legacy materials must stay on the original shader path"
        );
    }
}
