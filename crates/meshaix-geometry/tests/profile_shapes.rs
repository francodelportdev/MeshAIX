mod common;

use std::f64::consts::PI;

use common::{assert_closed, assert_near, build, volume};
use meshaix_geometry::{
    BooleanBackend, Contour, ContourError, ManifoldBackend, build_solid, cuboid, parse_shape,
};

const STAR: &str = include_str!("../../../examples/star.json");
const VASE: &str = include_str!("../../../examples/vase.json");

fn extrude(points: &[[f64; 2]], height: f64) -> String {
    format!(r#"{{ "op": "extrude", "profile": {points:?}, "height": {height} }}"#)
}

fn revolve(points: &[[f64; 2]], segments: u32) -> String {
    format!(r#"{{ "op": "revolve", "profile": {points:?}, "segments": {segments} }}"#)
}

fn area(points: &[[f64; 2]]) -> f64 {
    let next = points.iter().cycle().skip(1);
    let double: f64 = points
        .iter()
        .zip(next)
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum();
    double.abs() / 2.0
}

/// A polygon with every second point closer to the center.
fn gear(count: u32) -> Vec<[f64; 2]> {
    (0..count)
        .map(|index| {
            let angle = 2.0 * PI * f64::from(index) / f64::from(count);
            let radius = if index % 2 == 0 { 1.0 } else { 0.4 };
            [radius * angle.cos(), radius * angle.sin()]
        })
        .collect()
}

/// Two arms wound around each other, where few corners can be cut at first.
fn spiral(turns: u32) -> Vec<[f64; 2]> {
    let arm = |offset: f64| {
        (0..turns * 12).map(move |step| {
            let angle = PI / 6.0 * f64::from(step);
            let radius = 0.2 + offset + 0.05 * angle;
            [radius * angle.cos(), radius * angle.sin()]
        })
    };
    let inner: Vec<_> = arm(0.0).collect();
    arm(0.1).chain(inner.into_iter().rev()).collect()
}

#[test]
fn extrudes_concave_outlines_in_both_directions() {
    let bracket = vec![
        [0.0, 0.0],
        [3.0, 0.0],
        [3.0, 1.0],
        [1.0, 1.0],
        [1.0, 2.0],
        [0.0, 2.0],
    ];
    for mut points in [bracket, gear(256), spiral(8)] {
        let expected = area(&points) * 0.5;
        assert_near(volume(&build(&extrude(&points, 0.5))), expected, 1e-9);
        points.reverse();
        assert_near(volume(&build(&extrude(&points, 0.5))), expected, 1e-9);
    }
}

#[test]
fn extrudes_outlines_with_points_along_straight_sides() {
    let points = [
        [0.0, 0.0],
        [0.5, 0.0],
        [1.0, 0.0],
        [1.0, 0.3],
        [1.0, 1.0],
        [0.4, 1.0],
        [0.0, 1.0],
        [0.0, 0.7],
    ];
    assert_near(volume(&build(&extrude(&points, 2.0))), 2.0, 1e-12);
}

#[test]
fn accepts_the_first_point_repeated_at_the_end() {
    let open = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
    let closed = [open[0], open[1], open[2], open[0]];
    assert_eq!(build(&extrude(&open, 1.0)), build(&extrude(&closed, 1.0)));
}

#[test]
fn extrudes_a_circle_and_a_rectangle_like_the_basic_shapes() {
    assert_eq!(
        build(r#"{ "op": "extrude", "profile": { "circle": 0.3 }, "height": 1, "segments": 6 }"#),
        build(r#"{ "op": "cylinder", "radius": 0.3, "height": 1, "segments": 6 }"#)
    );
    assert_eq!(
        build(r#"{ "op": "extrude", "profile": { "rectangle": [1, 2] }, "height": 3 }"#),
        cuboid([1.0, 2.0, 3.0])
    );
}

#[test]
fn revolves_like_a_cylinder_and_a_ring() {
    let prism_area = |radius: f64| 16.0 * radius * radius * (PI / 16.0).sin();
    let mut full = vec![[0.0, 0.0], [0.5, 0.0], [0.5, 2.0], [0.0, 2.0]];
    assert_near(
        volume(&build(&revolve(&full, 32))),
        prism_area(0.5) * 2.0,
        1e-12,
    );
    full.reverse();
    assert_near(
        volume(&build(&revolve(&full, 32))),
        prism_area(0.5) * 2.0,
        1e-12,
    );

    let ring = [[0.3, 0.0], [0.5, 0.0], [0.5, 2.0], [0.3, 2.0]];
    let expected = (prism_area(0.5) - prism_area(0.3)) * 2.0;
    assert_near(volume(&build(&revolve(&ring, 32))), expected, 1e-12);
}

#[test]
fn ignores_extra_points_along_the_axis() {
    let points = [[0.0, 0.0], [0.5, 0.0], [0.5, 1.0], [0.0, 1.0], [0.0, 0.5]];
    let solid = build(&revolve(&points, 16));
    assert!(!solid.positions.contains(&[0.0, 0.0, 0.5]));
}

#[test]
fn separates_the_sides_that_touch_on_the_axis() {
    let solid = build(&revolve(&[[0.0, 0.0], [1.0, -1.0], [1.0, 1.0]], 16));
    let on_axis = solid
        .positions
        .iter()
        .filter(|point| **point == [0.0; 3])
        .count();
    assert_eq!(on_axis, 2);
    let half = ManifoldBackend::default()
        .subtract(&solid, &[cuboid([4.0, 4.0, 0.5])])
        .expect("cut");
    assert_closed(&half);
}

#[test]
fn gives_solids_that_can_be_cut() {
    for recipe in [STAR, VASE] {
        let solid = build(recipe);
        let cut = ManifoldBackend::default()
            .subtract(&solid, &[cuboid([0.2, 2.0, 0.2])])
            .expect("cut");
        assert_closed(&cut);
        assert!(volume(&cut) > 0.0 && volume(&cut) < volume(&solid));
    }
}

#[test]
fn rejects_outlines_that_are_not_simple() {
    let cases = [
        (
            vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]],
            ContourError::Crossing {
                first: 0,
                second: 2,
            },
        ),
        (
            vec![[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 0.0], [0.0, 1.0]],
            ContourError::Crossing {
                first: 0,
                second: 2,
            },
        ),
        (
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            ContourError::ShortSide { start: 1, end: 2 },
        ),
        (
            vec![[0.0, 0.0], [2.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            ContourError::DoublesBack { corner: 1 },
        ),
        (
            vec![[0.0, 0.0], [1.0, 0.0], [0.5, 0.000_000_002]],
            ContourError::NoArea,
        ),
        (
            vec![[0.0, 0.0], [1.0, 0.0], [0.0, 0.0]],
            ContourError::TooFewPoints,
        ),
    ];
    for (points, expected) in cases {
        assert_eq!(Contour::new(points), Err(expected));
    }
}

#[test]
fn builds_profiles_along_every_axis() {
    let extrude = |extra: &str| {
        let recipe = format!(
            r#"{{ "op": "extrude", "profile": [[0, 0], [0.4, 0], [0, 0.3]], "height": 0.1{extra} }}"#
        );
        build_solid(&parse_shape(&recipe).expect("recipe")).expect("solid")
    };
    // From the front, X goes right. From the right side, Y does.
    let front = extrude(r#", "axis": "y""#).bounds();
    assert_eq!(
        [front.min, front.max],
        [[0.0, -0.05, 0.0], [0.4, 0.05, 0.3]]
    );
    let side = extrude(r#", "axis": "x""#).bounds();
    assert_eq!([side.min, side.max], [[-0.05, 0.0, 0.0], [0.05, 0.4, 0.3]]);
    let turned = extrude(r#", "rotation": [90, 0, 0]"#);
    assert_eq!(extrude(r#", "axis": "y""#).positions, turned.positions);

    for (axis, index) in [("x", 0), ("y", 1), ("z", 2)] {
        let recipe = format!(
            r#"{{ "op": "revolve", "profile": [[0, 0], [0.2, 0], [0, 0.5]], "axis": "{axis}" }}"#
        );
        let cone = build_solid(&parse_shape(&recipe).expect("recipe")).expect("solid");
        assert!(cone.volume() > 0.0);
        assert_eq!(cone.bounds().min[index], 0.0);
        assert_eq!(cone.bounds().max[index], 0.5);
    }
}
