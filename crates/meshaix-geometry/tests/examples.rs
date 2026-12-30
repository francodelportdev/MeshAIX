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
            0xf68d_6ee6_084f_7eac,
        ),
        (
            "scaled-moved-box",
            include_str!("../../../examples/scaled-moved-box.json"),
            0xdc36_cfe3_1ae8_aa38,
        ),
        (
            "sphere",
            include_str!("../../../examples/sphere.json"),
            0xa5ba_1ebe_d0c1_480c,
        ),
        (
            "cylinder",
            include_str!("../../../examples/cylinder.json"),
            0x78e1_5193_7807_3923,
        ),
        (
            "wheel",
            include_str!("../../../examples/wheel.json"),
            0x8cfe_5256_98b8_4bcd,
        ),
        (
            "cone",
            include_str!("../../../examples/cone.json"),
            0x5813_5651_b653_4d57,
        ),
        (
            "bucket",
            include_str!("../../../examples/bucket.json"),
            0xd5ed_fdae_8054_ff7b,
        ),
        (
            "pyramid",
            include_str!("../../../examples/pyramid.json"),
            0x5901_bad0_4690_4993,
        ),
        (
            "torus",
            include_str!("../../../examples/torus.json"),
            0x1388_4521_d7ae_b70b,
        ),
        (
            "low-poly-sphere",
            include_str!("../../../examples/low-poly-sphere.json"),
            0x6d0a_b4d6_f10d_ef57,
        ),
        (
            "star",
            include_str!("../../../examples/star.json"),
            0xe5ad_4eb3_8ba8_ac2c,
        ),
        (
            "bracket",
            include_str!("../../../examples/bracket.json"),
            0x1674_cafe_e2d6_7c74,
        ),
        (
            "vase",
            include_str!("../../../examples/vase.json"),
            0x750a_f44d_2451_37ae,
        ),
        (
            "die",
            include_str!("../../../examples/die.json"),
            0x5f22_03c6_0610_c786,
        ),
        (
            "open-chest",
            include_str!("../../../examples/open-chest.json"),
            0x2d28_1027_4552_8993,
        ),
        (
            "pail",
            include_str!("../../../examples/pail.json"),
            0xa73e_0d6c_0bd3_8766,
        ),
        (
            "ring",
            include_str!("../../../examples/ring.json"),
            0xcf1a_529f_34cd_5af5,
        ),
        (
            "tray",
            include_str!("../../../examples/tray.json"),
            0xeb3c_e7eb_e5f6_76a0,
        ),
        (
            "cut-cylinder",
            include_str!("../../../examples/cut-cylinder.json"),
            0x2890_8ad4_00a0_b57c,
        ),
        (
            "spoked-wheel",
            include_str!("../../../examples/spoked-wheel.json"),
            0x0f8a_a7c4_7ad7_e3d0,
        ),
        (
            "ladder",
            include_str!("../../../examples/ladder.json"),
            0xbf74_10fb_ba99_6000,
        ),
    ];
    let hashes = examples.map(|(name, recipe, _)| (name, mesh_hash(recipe)));
    let expected = examples.map(|(name, _, hash)| (name, hash));
    assert_eq!(hashes, expected);
}
