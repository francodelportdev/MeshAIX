use meshaix_geometry::{build_solid, encode_maix, flat_shaded_mesh, parse_shape};

/// FNV-1a, which gives the same value on every platform and Rust version.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn mesh_hash(recipe: &str) -> u64 {
    let solid = build_solid(&parse_shape(recipe).expect("recipe")).expect("solid");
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
        (
            "sphere",
            include_str!("../../../examples/sphere.json"),
            0x3037_472f_5974_4f9b,
        ),
        (
            "cylinder",
            include_str!("../../../examples/cylinder.json"),
            0x45a2_8ee6_6428_ea8b,
        ),
        (
            "wheel",
            include_str!("../../../examples/wheel.json"),
            0x170e_cb68_5a26_082b,
        ),
        (
            "cone",
            include_str!("../../../examples/cone.json"),
            0x6e4c_3293_304f_cceb,
        ),
        (
            "bucket",
            include_str!("../../../examples/bucket.json"),
            0x9128_e6bf_f29e_8813,
        ),
        (
            "pyramid",
            include_str!("../../../examples/pyramid.json"),
            0xa07b_35f0_43ae_81f8,
        ),
        (
            "torus",
            include_str!("../../../examples/torus.json"),
            0xd6fe_2b73_2ca8_ee0b,
        ),
        (
            "low-poly-sphere",
            include_str!("../../../examples/low-poly-sphere.json"),
            0xcdee_5238_9f0a_0764,
        ),
        (
            "star",
            include_str!("../../../examples/star.json"),
            0x6dda_f29f_f9bb_fc1b,
        ),
        (
            "bracket",
            include_str!("../../../examples/bracket.json"),
            0x474d_b55d_0ed3_0f0b,
        ),
        (
            "vase",
            include_str!("../../../examples/vase.json"),
            0x5704_20a5_79c1_ce5e,
        ),
        (
            "die",
            include_str!("../../../examples/die.json"),
            0xda93_2527_8904_86ae,
        ),
        (
            "open-chest",
            include_str!("../../../examples/open-chest.json"),
            0x0dbc_1f50_37bd_d209,
        ),
        (
            "pail",
            include_str!("../../../examples/pail.json"),
            0xcdaf_a19d_faf6_5687,
        ),
        (
            "ring",
            include_str!("../../../examples/ring.json"),
            0xfc76_d800_1e61_83c4,
        ),
        (
            "tray",
            include_str!("../../../examples/tray.json"),
            0x7248_6a38_d0e2_5e2b,
        ),
    ];
    let hashes = examples.map(|(name, recipe, _)| (name, mesh_hash(recipe)));
    let expected = examples.map(|(name, _, hash)| (name, hash));
    assert_eq!(hashes, expected);
}
