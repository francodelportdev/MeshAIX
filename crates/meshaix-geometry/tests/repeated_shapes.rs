mod common;

use std::f64::consts::PI;

use common::{assert_measures, assert_near, build, corners, volume};
use meshaix_geometry::Solid;

const PEG: &str = r#"{ "op": "box", "size": [0.2, 0.1, 0.1] }"#;

fn has_point(solid: &Solid, expected: [f64; 3]) -> bool {
    solid.positions.iter().any(|point| {
        point
            .iter()
            .zip(expected)
            .all(|(value, expected)| (value - expected).abs() < 1e-9)
    })
}

fn face_normal([a, b, c]: [[f64; 3]; 3]) -> [f64; 3] {
    let [u, v]: [[f64; 3]; 2] =
        [b, c].map(|point| std::array::from_fn(|axis| point[axis] - a[axis]));
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

fn assert_faces_out(solid: &Solid) {
    for (triangle, normals) in corners(solid).zip(&solid.normals) {
        let facing = face_normal(triangle);
        for normal in normals {
            let agreement: f64 = normal.iter().zip(facing).map(|(a, b)| a * b).sum();
            assert!(agreement > 0.0, "{triangle:?} {normal:?}");
        }
    }
}

#[test]
fn mirrors_a_shape_and_keeps_the_original() {
    let shape = r#"{ "op": "cone", "radius": 0.3, "height": 0.8, "position": [1, 2, 3] }"#;
    let original = build(shape);
    for (axis, tip) in [
        ("x", [-1.0, 2.0, 3.4]),
        ("y", [1.0, -2.0, 3.4]),
        ("z", [1.0, 2.0, -3.4]),
    ] {
        let solid = build(&format!(
            r#"{{ "op": "mirror", "shape": {shape}, "axis": "{axis}" }}"#
        ));
        assert_near(volume(&solid), 2.0 * volume(&original), 1e-9);
        assert!(has_point(&solid, [1.0, 2.0, 3.4]));
        assert!(has_point(&solid, tip), "axis {axis}");
        assert_faces_out(&solid);
    }
}

#[test]
fn mirrors_shapes_that_touch_or_cross_the_plane() {
    let mirror = |x: f64| {
        build(&format!(
            r#"{{ "op": "mirror", "shape": {{ "op": "box", "size": [1, 1, 1], "position": [{x}, 0, 0] }}, "axis": "x" }}"#
        ))
    };
    assert_measures(&mirror(0.5), 2.0, 10.0);
    assert_measures(&mirror(0.25), 1.5, 8.0);
    assert_measures(&mirror(0.0), 1.0, 6.0);
}

#[test]
fn mirrors_the_result_of_a_cut() {
    let cut = r#"{
        "op": "subtract",
        "from": { "op": "cylinder", "radius": 0.5, "height": 1, "position": [0.8, 0, 0] },
        "tools": [{ "op": "sphere", "radius": 0.4, "position": [1.2, 0.1, 0.3] }]
    }"#;
    let solid = build(&format!(
        r#"{{ "op": "mirror", "shape": {cut}, "axis": "y" }}"#
    ));
    assert!(volume(&solid) > volume(&build(cut)));
    assert_faces_out(&solid);
}

#[test]
fn repeats_a_shape_along_a_line() {
    let solid = build(&format!(
        r#"{{ "op": "linear_array", "shape": {PEG}, "count": 4, "step": [0.5, 0, 0.25] }}"#
    ));
    assert_near(volume(&solid), 4.0 * 0.002, 1e-12);
    for copy in 0..4 {
        let step = f64::from(copy);
        let corner = [0.1 + 0.5 * step, 0.05, 0.05 + 0.25 * step];
        assert!(has_point(&solid, corner), "copy {copy}");
    }
    assert!(!has_point(&solid, [0.1 + 0.5 * 4.0, 0.05, 1.05]));
}

#[test]
fn joins_copies_that_touch() {
    let solid = build(
        r#"{ "op": "linear_array", "shape": { "op": "box", "size": [0.1, 1, 1] }, "count": 256, "step": [0.1, 0, 0] }"#,
    );
    assert_measures(&solid, 25.6, 2.0 + 4.0 * 25.6);
}

#[test]
fn repeats_a_shape_around_the_axis() {
    for count in [2, 3, 4, 7, 12] {
        let solid = build(&format!(
            r#"{{ "op": "radial_array", "shape": {PEG}, "count": {count}, "radius": 1 }}"#
        ));
        assert_near(volume(&solid), f64::from(count) * 0.002, 1e-12);
        for copy in 0..count {
            let (sin, cos) = (2.0 * PI * f64::from(copy) / f64::from(count)).sin_cos();
            // The outer end of each copy keeps looking away from the center.
            let [x, y] = [1.1, 0.05];
            let corner = [x * cos - y * sin, x * sin + y * cos, 0.05];
            assert!(has_point(&solid, corner), "copy {copy} of {count}");
        }
        assert_faces_out(&solid);
    }
}

#[test]
fn repeats_around_the_axis_without_moving_the_shape_first() {
    let cross = build(&format!(
        r#"{{ "op": "radial_array", "shape": {PEG}, "count": 4 }}"#
    ));
    assert_near(volume(&cross), 2.0 * 0.002 - 0.001, 1e-12);
}
