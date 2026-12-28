use meshaix_geometry::{build_solid, encode_maix, flat_shaded_mesh, parse_shape};

/// FNV-1a, which gives the same value on every platform and Rust version.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn mesh_hash(recipe: &str) -> u64 {
    let solid = build_solid(&parse_shape(recipe).expect("recipe"));
    hash(&encode_maix(&flat_shaded_mesh(&solid)).expect("mesh"))
}

/// Every platform in CI compares its meshes with these values.
#[test]
fn builds_the_same_meshes_on_every_platform() {
    let examples = [
        (
            "box",
            include_str!("../../../examples/box.json"),
            0x9006_e4a1_be45_9fab,
        ),
        (
            "rotated-box",
            include_str!("../../../examples/rotated-box.json"),
            0x229b_9769_bbd7_e51f,
        ),
        (
            "scaled-moved-box",
            include_str!("../../../examples/scaled-moved-box.json"),
            0x18ce_df67_9540_6d3f,
        ),
    ];
    let hashes = examples.map(|(name, recipe, _)| (name, mesh_hash(recipe)));
    let expected = examples.map(|(name, _, hash)| (name, hash));
    assert_eq!(hashes, expected);
}
