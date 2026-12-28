use std::collections::HashSet;

use meshaix_geometry::{
    BooleanBackend, BooleanError, ManifoldBackend, Mesh, Solid, cuboid, encode_maix,
    flat_shaded_mesh,
};

const TOLERANCE: f64 = 1e-9;

fn corners(solid: &Solid) -> impl Iterator<Item = [[f64; 3]; 3]> {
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

fn volume(solid: &Solid) -> f64 {
    corners(solid)
        .map(|[a, b, c]| dot(a, cross(b, c)) / 6.0)
        .sum()
}

fn area(solid: &Solid) -> f64 {
    corners(solid)
        .map(|[a, b, c]| {
            let u = std::array::from_fn(|axis| b[axis] - a[axis]);
            let v = std::array::from_fn(|axis| c[axis] - a[axis]);
            let normal = cross(u, v);
            dot(normal, normal).sqrt() / 2.0
        })
        .sum()
}

fn assert_closed(solid: &Solid) {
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

fn assert_measures(solid: &Solid, expected_volume: f64, expected_area: f64) {
    let (volume, area) = (volume(solid), area(solid));
    assert!((volume - expected_volume).abs() < TOLERANCE, "{volume}");
    assert!((area - expected_area).abs() < TOLERANCE, "{area}");
}

fn moved(mut solid: Solid, offset: [f64; 3]) -> Solid {
    for position in &mut solid.positions {
        *position = std::array::from_fn(|axis| position[axis] + offset[axis]);
    }
    solid
}

fn cut_cube(tool: &Solid) -> Solid {
    ManifoldBackend
        .subtract(&cuboid([1.0; 3]), tool)
        .expect("cut")
}

fn assert_sharp(mesh: &Mesh) {
    for vertex in &mesh.vertices {
        let largest = vertex.normal.iter().map(|n| n.abs()).fold(0.0, f32::max);
        assert_eq!(largest, 1.0, "normal {:?} is tilted", vertex.normal);
    }
}

#[test]
fn builds_a_closed_box() {
    let solid = cuboid([1.0, 2.0, 3.0]);
    assert_closed(&solid);
    assert_measures(&solid, 6.0, 22.0);
}

#[test]
fn cuts_a_square_hole_through_a_cube() {
    let solid = cut_cube(&cuboid([0.5, 0.5, 2.0]));
    assert_closed(&solid);
    assert_measures(&solid, 0.75, 7.5);
}

#[test]
fn cuts_with_both_ends_flush_with_the_cube() {
    let solid = cut_cube(&cuboid([0.5, 0.5, 1.0]));
    assert_closed(&solid);
    assert_measures(&solid, 0.75, 7.5);
}

#[test]
fn cuts_a_pocket_with_one_face_flush_with_the_cube() {
    let solid = cut_cube(&moved(cuboid([0.5; 3]), [0.0, 0.0, 0.25]));
    assert_closed(&solid);
    assert_measures(&solid, 0.875, 7.0);
}

#[test]
fn repeats_the_same_result() {
    let cut = || encode_maix(&flat_shaded_mesh(&cut_cube(&cuboid([0.5, 0.5, 2.0])))).expect("mesh");
    let first = cut();
    for _ in 0..20 {
        assert_eq!(cut(), first);
    }
}

#[test]
fn keeps_the_edges_of_a_cut_sharp() {
    assert_sharp(&flat_shaded_mesh(&cut_cube(&cuboid([0.5, 0.5, 2.0]))));
}

#[test]
fn rejects_an_open_shape() {
    let mut open = cuboid([1.0; 3]);
    open.triangles.pop();
    let result = ManifoldBackend.subtract(&open, &cuboid([0.5; 3]));
    assert!(matches!(result, Err(BooleanError::InvalidInput { .. })));
}
