mod common;

use std::f64::consts::PI;

use common::{build, corners};
use meshaix_geometry::{Solid, shaded_mesh};

type Vector = [f64; 3];

const TOLERANCE: f64 = 1e-3;

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(vector: Vector) -> Vector {
    let length = dot(vector, vector).sqrt();
    vector.map(|value| value / length)
}

fn is_same(a: Vector, b: Vector) -> bool {
    (dot(a, b) - 1.0).abs() < TOLERANCE * TOLERANCE
}

/// Every corner of a solid with its position and normal.
fn shaded_corners(solid: &Solid) -> Vec<(Vector, Vector)> {
    corners(solid)
        .zip(&solid.normals)
        .flat_map(|(positions, normals)| positions.into_iter().zip(*normals))
        .collect()
}

fn face_normal([a, b, c]: [Vector; 3]) -> Vector {
    let [u, v]: [Vector; 2] = [b, c].map(|point| std::array::from_fn(|axis| point[axis] - a[axis]));
    unit([
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ])
}

fn is_flat(solid: &Solid) -> bool {
    corners(solid)
        .zip(&solid.normals)
        .all(|(triangle, normals)| {
            let facing = face_normal(triangle);
            normals.iter().all(|normal| is_same(*normal, facing))
        })
}

fn polygon(sides: u32) -> Vec<[f64; 2]> {
    (0..sides)
        .map(|side| {
            let angle = 2.0 * PI * f64::from(side) / f64::from(sides);
            [angle.cos(), angle.sin()]
        })
        .collect()
}

#[test]
fn points_the_normals_of_a_sphere_away_from_its_center() {
    let sphere = build(r#"{ "op": "sphere", "radius": 0.5, "segments": 32 }"#);
    for (position, normal) in shaded_corners(&sphere) {
        let is_pole = position[0] == 0.0 && position[1] == 0.0;
        assert!(is_pole || is_same(normal, unit(position)), "{position:?}");
        assert!(!is_pole || is_same(normal, [0.0, 0.0, position[2] * 2.0]));
    }
}

#[test]
fn points_the_normals_of_a_torus_away_from_its_tube() {
    for segments in [16, 64] {
        let torus = build(&format!(
            r#"{{ "op": "torus", "radius": 0.5, "tube_radius": 0.2, "segments": {segments} }}"#
        ));
        for ([x, y, z], normal) in shaded_corners(&torus) {
            let distance = x.hypot(y);
            let center = [x / distance * 0.5, y / distance * 0.5];
            assert!(is_same(normal, unit([x - center[0], y - center[1], z])));
        }
    }
}

#[test]
fn keeps_the_caps_of_a_cylinder_sharp() {
    let cylinder = build(r#"{ "op": "cylinder", "radius": 0.5, "height": 1 }"#);
    for ([x, y, z], normal) in shaded_corners(&cylinder) {
        let is_cap = is_same(normal, [0.0, 0.0, z * 2.0]);
        assert!(is_cap || is_same(normal, unit([x, y, 0.0])));
    }
}

#[test]
fn looks_low_poly_below_sixteen_segments() {
    for shape in [
        r#""op": "sphere", "radius": 0.5"#,
        r#""op": "cylinder", "radius": 0.5, "height": 1"#,
        r#""op": "cone", "radius": 0.5, "height": 1"#,
        r#""op": "torus", "radius": 0.5, "tube_radius": 0.2"#,
        r#""op": "cylinder", "radius": 0.5, "height": 1, "wall": 0.1"#,
        r#""op": "revolve", "profile": [[0, 0], [0.5, 0], [0.52, 0.5], [0.5, 1], [0, 1]]"#,
    ] {
        let has_flat_sides =
            |segments: u32| is_flat(&build(&format!(r#"{{ {shape}, "segments": {segments} }}"#)));
        assert!((3..16).all(has_flat_sides), "{shape}");
        assert!(!has_flat_sides(16), "{shape}");
    }
}

#[test]
fn smooths_outlines_that_turn_little() {
    let extrude = |points: &[[f64; 2]]| {
        build(&format!(
            r#"{{ "op": "extrude", "profile": {points:?}, "height": 1 }}"#
        ))
    };
    assert!(is_flat(&extrude(&polygon(4))));
    assert!(is_flat(&extrude(&polygon(15))));
    for ([x, y, _], normal) in shaded_corners(&extrude(&polygon(16))) {
        assert!(normal[2].abs() == 1.0 || is_same(normal, unit([x, y, 0.0])));
    }
}

#[test]
fn keeps_only_the_wide_corners_of_a_profile_sharp() {
    let profile = "[[0, 0], [0.5, 0], [0.55, 0.5], [0.5, 1], [0, 1]]";
    let solid = build(&format!(
        r#"{{ "op": "revolve", "profile": {profile}, "segments": 64 }}"#
    ));
    for ([x, y, z], normal) in shaded_corners(&solid) {
        if z == 0.5 {
            assert!(is_same(normal, unit([x, y, 0.0])));
        }
        if z == 0.0 {
            assert!(normal[2] == -1.0 || normal[2].abs() < 0.1);
        }
    }
}

#[test]
fn keeps_curves_smooth_and_edges_sharp_after_a_cut() {
    let ball = r#"{ "op": "sphere", "radius": 0.5, "segments": 64 }"#;
    let block = r#"{ "op": "box", "size": [1, 1, 1], "position": [0.51, 0.52, 0.53] }"#;
    let is_flat_side = |normal: Vector| normal.iter().any(|value| value.abs() > 0.999_999);

    let cut_ball = build(&format!(
        r#"{{ "op": "subtract", "from": {ball}, "tools": [{block}] }}"#
    ));
    let cut_block = build(&format!(
        r#"{{ "op": "subtract", "from": {block}, "tools": [{ball}] }}"#
    ));
    for (solid, direction) in [(cut_ball, 1.0), (cut_block, -1.0)] {
        let shaded = shaded_corners(&solid);
        let is_round = |(position, normal): &(Vector, Vector)| {
            dot(*normal, unit(*position)) * direction > 0.999
        };
        assert!(shaded.iter().any(is_round));
        assert!(
            shaded
                .iter()
                .all(|corner| is_round(corner) || is_flat_side(corner.1))
        );
    }
}

#[test]
fn tilts_the_normals_of_a_stretched_sphere() {
    let recipe = r#"{ "op": "sphere", "radius": 0.5, "segments": 64, "scale": [1, 2, 0.5] }"#;
    for ([x, y, z], normal) in shaded_corners(&build(recipe)) {
        if x != 0.0 || y != 0.0 {
            assert!(is_same(normal, unit([x, y / 4.0, z * 4.0])));
        }
    }
}

#[test]
fn shares_the_vertices_of_smooth_surfaces() {
    let mesh = shaded_mesh(&build(
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "segments": 64 }"#,
    ));
    // Two caps of 65 and two rings of 64, plus copies where the texture changes direction.
    assert_eq!(mesh.indices.len(), 256 * 3);
    assert!(mesh.vertices.len() <= 2 * 65 + 2 * (64 + 4));
}

#[test]
fn faces_every_normal_out_of_the_examples() {
    for recipe in [
        include_str!("../../../examples/cut-cylinder.json"),
        include_str!("../../../examples/die.json"),
        include_str!("../../../examples/open-chest.json"),
        include_str!("../../../examples/pail.json"),
        include_str!("../../../examples/vase.json"),
    ] {
        let solid = build(recipe);
        for (triangle, normals) in corners(&solid).zip(&solid.normals) {
            let facing = face_normal(triangle);
            assert!(normals.iter().all(|normal| dot(*normal, facing) > 0.95));
        }
    }
}
