// Each test file uses only some of these helpers.
#![allow(dead_code)]

use std::collections::HashSet;

use meshaix_geometry::{Solid, build_solid, parse_shape};

const TOLERANCE: f64 = 1e-9;

pub fn corners(solid: &Solid) -> impl Iterator<Item = [[f64; 3]; 3]> {
    solid
        .triangles
        .iter()
        .map(|triangle| triangle.map(|index| solid.positions[index as usize]))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn volume(solid: &Solid) -> f64 {
    corners(solid)
        .map(|[a, b, c]| dot(a, cross(b, c)) / 6.0)
        .sum()
}

pub fn area(solid: &Solid) -> f64 {
    corners(solid)
        .map(|[a, b, c]| {
            let u = std::array::from_fn(|axis| b[axis] - a[axis]);
            let v = std::array::from_fn(|axis| c[axis] - a[axis]);
            let normal = cross(u, v);
            dot(normal, normal).sqrt() / 2.0
        })
        .sum()
}

pub fn assert_closed(solid: &Solid) {
    let mut edges = HashSet::new();
    for [a, b, c] in &solid.triangles {
        for edge in [(*a, *b), (*b, *c), (*c, *a)] {
            assert!(edges.insert(edge), "edge {edge:?} is used twice");
        }
    }
    for (start, end) in &edges {
        assert!(edges.contains(&(*end, *start)), "open edge {start}-{end}");
    }
}

pub fn assert_measures(solid: &Solid, expected_volume: f64, expected_area: f64) {
    let (volume, area) = (volume(solid), area(solid));
    assert!((volume - expected_volume).abs() < TOLERANCE, "{volume}");
    assert!((area - expected_area).abs() < TOLERANCE, "{area}");
}

pub fn build(recipe: &str) -> Solid {
    let solid = build_solid(&parse_shape(recipe).expect("recipe")).expect("solid");
    assert_closed(&solid);
    solid
}

pub fn assert_near(value: f64, expected: f64, tolerance: f64) {
    assert!((value - expected).abs() <= tolerance, "{value}, {expected}");
}
