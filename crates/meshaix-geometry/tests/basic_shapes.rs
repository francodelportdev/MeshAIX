mod common;

use std::f64::consts::PI;

use common::{assert_closed, volume};
use meshaix_geometry::{BooleanBackend, ManifoldBackend, Solid, build_solid, cuboid, parse_shape};

fn build(recipe: &str) -> Solid {
    let solid = build_solid(&parse_shape(recipe).expect("recipe"));
    assert_closed(&solid);
    solid
}

fn bounds(solid: &Solid) -> [[f64; 3]; 2] {
    let limit = |pick: fn(f64, f64) -> f64| {
        solid
            .positions
            .iter()
            .copied()
            .reduce(|a, b| std::array::from_fn(|axis| pick(a[axis], b[axis])))
            .expect("points")
    };
    [limit(f64::min), limit(f64::max)]
}

fn polygon_area(radius: f64, sides: f64) -> f64 {
    sides / 2.0 * radius * radius * (2.0 * PI / sides).sin()
}

fn assert_near(value: f64, expected: f64, tolerance: f64) {
    assert!((value - expected).abs() <= tolerance, "{value}, {expected}");
}

#[test]
fn measures_round_shapes_exactly() {
    let cases = [
        (r#"{ "op": "sphere", "radius": 0.5 }"#, [0.5, 0.5, 0.5]),
        (
            r#"{ "op": "cylinder", "radius": 0.3, "height": 1 }"#,
            [0.3, 0.3, 0.5],
        ),
        (
            r#"{ "op": "cone", "radius": 0.3, "height": 1 }"#,
            [0.3, 0.3, 0.5],
        ),
        (
            r#"{ "op": "torus", "radius": 0.5, "tube_radius": 0.25 }"#,
            [0.75, 0.75, 0.25],
        ),
        (r#"{ "op": "sphere", "radius": 0.001 }"#, [0.001; 3]),
        (r#"{ "op": "sphere", "radius": 0.04 }"#, [0.04; 3]),
        (
            r#"{ "op": "torus", "radius": 0.03, "tube_radius": 0.01 }"#,
            [0.04, 0.04, 0.01],
        ),
    ];
    for (recipe, expected) in cases {
        assert_eq!(
            bounds(&build(recipe)),
            [expected.map(|v| -v), expected],
            "{recipe}"
        );
    }
}

#[test]
fn fills_the_expected_volume() {
    let cylinder = build(r#"{ "op": "cylinder", "radius": 0.5, "height": 2, "segments": 32 }"#);
    assert_near(volume(&cylinder), polygon_area(0.5, 32.0) * 2.0, 1e-12);

    let cone = build(r#"{ "op": "cone", "radius": 0.5, "height": 3, "segments": 32 }"#);
    assert_near(volume(&cone), polygon_area(0.5, 32.0), 1e-12);

    let cut = r#"{ "op": "cone", "radius": 0.5, "top_radius": 1, "height": 3, "segments": 32 }"#;
    assert_near(volume(&build(cut)), polygon_area(0.5, 32.0) * 7.0, 1e-12);

    let sphere = volume(&build(r#"{ "op": "sphere", "radius": 0.5 }"#));
    assert_near(sphere / (PI / 6.0), 1.0, 0.01);

    let torus = r#"{ "op": "torus", "radius": 0.5, "tube_radius": 0.2 }"#;
    let expected = 2.0 * PI * PI * 0.5 * 0.2 * 0.2;
    assert_near(volume(&build(torus)) / expected, 1.0, 0.01);
}

#[test]
fn follows_the_requested_axis() {
    let cone = |axis: &str| {
        build(&format!(
            r#"{{ "op": "cone", "radius": 0.25, "height": 2, "axis": "{axis}" }}"#
        ))
    };
    for (index, axis) in ["x", "y", "z"].into_iter().enumerate() {
        let solid = cone(axis);
        let mut expected = [0.25; 3];
        expected[index] = 1.0;
        assert_eq!(bounds(&solid), [expected.map(|v| -v), expected]);
        assert!(volume(&solid) > 0.0);
        let mut tip = [0.0; 3];
        tip[index] = 1.0;
        assert!(solid.positions.contains(&tip), "tip along {axis}");
    }
}

#[test]
fn builds_every_number_of_segments() {
    for segments in 3..=128 {
        for shape in [
            r#""op": "sphere", "radius": 0.5"#,
            r#""op": "cylinder", "radius": 0.5, "height": 1"#,
            r#""op": "cone", "radius": 0.5, "height": 1"#,
            r#""op": "torus", "radius": 0.5, "tube_radius": 0.2"#,
        ] {
            let solid = build(&format!(r#"{{ {shape}, "segments": {segments} }}"#));
            assert!(volume(&solid) > 0.0, "{shape} with {segments}");
        }
    }
}

#[test]
fn aligns_a_four_sided_prism_with_the_axes() {
    let solid = build(r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "segments": 4 }"#);
    let half_side = 0.5 * 0.5_f64.sqrt();
    for [x, y, _] in solid.positions.iter().filter(|point| point[0] != 0.0) {
        assert_near(x.abs(), half_side, 1e-12);
        assert_near(y.abs(), half_side, 1e-12);
    }
}

#[test]
fn rests_a_lying_prism_on_a_flat_side() {
    for axis in ["x", "y"] {
        let solid = build(&format!(
            r#"{{ "op": "cylinder", "radius": 0.5, "height": 1, "segments": 5, "axis": "{axis}" }}"#
        ));
        let lowest = bounds(&solid)[0][2];
        let resting = solid
            .positions
            .iter()
            .filter(|point| (point[2] - lowest).abs() < 1e-12)
            .count();
        assert_eq!(resting, 4, "axis {axis}");
    }
}

#[test]
fn gives_solids_that_can_be_cut() {
    for recipe in [
        r#"{ "op": "sphere", "radius": 0.5 }"#,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "axis": "x" }"#,
        r#"{ "op": "cone", "radius": 0.5, "height": 1, "axis": "y" }"#,
        r#"{ "op": "torus", "radius": 0.5, "tube_radius": 0.2 }"#,
    ] {
        let solid = build(recipe);
        let half = Solid {
            positions: cuboid([2.0; 3])
                .positions
                .into_iter()
                .map(|[x, y, z]| [x + 1.0, y, z])
                .collect(),
            ..cuboid([2.0; 3])
        };
        let cut = ManifoldBackend.subtract(&solid, &half).expect("cut");
        assert_closed(&cut);
        assert_near(volume(&cut) / volume(&solid), 0.5, 1e-9);
    }
}
