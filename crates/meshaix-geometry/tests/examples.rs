use meshaix_geometry::{build_solid, encode_maix, parse_shape, shaded_mesh};

/// FNV-1a, which gives the same value on every platform and Rust version.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn mesh_hash(recipe: &str) -> u64 {
    let solid = build_solid(&parse_shape(recipe).expect("recipe")).expect("solid");
    hash(&encode_maix(&shaded_mesh(&solid)).expect("mesh"))
}

/// Every platform in CI compares its meshes with these values.
#[test]
fn builds_the_same_meshes_on_every_platform() {
    let examples = [
        (
            "box",
            include_str!("../../../examples/box.json"),
            0x5029_fa39_ae3e_2f44,
        ),
        (
            "rotated-box",
            include_str!("../../../examples/rotated-box.json"),
            0x4217_2887_2a12_f0f8,
        ),
        (
            "scaled-moved-box",
            include_str!("../../../examples/scaled-moved-box.json"),
            0x9192_a962_d7ae_6108,
        ),
        (
            "sphere",
            include_str!("../../../examples/sphere.json"),
            0x6d42_bbb5_aa81_18e5,
        ),
        (
            "cylinder",
            include_str!("../../../examples/cylinder.json"),
            0x4cd9_8afc_012e_2c5b,
        ),
        (
            "wheel",
            include_str!("../../../examples/wheel.json"),
            0x51a4_1120_d17f_893f,
        ),
        (
            "cone",
            include_str!("../../../examples/cone.json"),
            0x06ed_371b_c3b0_43d1,
        ),
        (
            "bucket",
            include_str!("../../../examples/bucket.json"),
            0x6ded_3f66_8a59_a7f7,
        ),
        (
            "pyramid",
            include_str!("../../../examples/pyramid.json"),
            0x3862_4442_3ae7_b8e4,
        ),
        (
            "torus",
            include_str!("../../../examples/torus.json"),
            0x8ec8_5b4b_5691_63ce,
        ),
        (
            "low-poly-sphere",
            include_str!("../../../examples/low-poly-sphere.json"),
            0xe76c_1d9f_debc_034b,
        ),
        (
            "star",
            include_str!("../../../examples/star.json"),
            0xfebd_e68c_1203_c3ac,
        ),
        (
            "bracket",
            include_str!("../../../examples/bracket.json"),
            0xeced_bac9_ac20_c904,
        ),
        (
            "vase",
            include_str!("../../../examples/vase.json"),
            0xda88_1078_d9ca_ea65,
        ),
        (
            "die",
            include_str!("../../../examples/die.json"),
            0x0679_8740_d3c3_8c51,
        ),
        (
            "open-chest",
            include_str!("../../../examples/open-chest.json"),
            0xf4e4_1ffc_2c62_2f8d,
        ),
        (
            "pail",
            include_str!("../../../examples/pail.json"),
            0xe0f6_6aca_9020_bb45,
        ),
        (
            "ring",
            include_str!("../../../examples/ring.json"),
            0x6146_5c67_3ef2_2f85,
        ),
        (
            "tray",
            include_str!("../../../examples/tray.json"),
            0xe304_3a2d_96d2_77c0,
        ),
        (
            "cut-cylinder",
            include_str!("../../../examples/cut-cylinder.json"),
            0x6bd8_6a83_7fe0_79c9,
        ),
        (
            "spoked-wheel",
            include_str!("../../../examples/spoked-wheel.json"),
            0x1ae2_f2c9_e63d_8c6b,
        ),
        (
            "ladder",
            include_str!("../../../examples/ladder.json"),
            0xb556_eeea_7c4b_ffb1,
        ),
    ];
    let hashes = examples.map(|(name, recipe, _)| (name, mesh_hash(recipe)));
    let expected = examples.map(|(name, _, hash)| (name, hash));
    assert_eq!(hashes, expected);
}
