mod common;

use common::{assert_closed, assert_measures};
use meshaix_geometry::{
    BooleanBackend, BooleanError, ManifoldBackend, Mesh, Solid, cuboid, encode_maix, shaded_mesh,
};

fn moved(mut solid: Solid, offset: [f64; 3]) -> Solid {
    for position in &mut solid.positions {
        *position = std::array::from_fn(|axis| position[axis] + offset[axis]);
    }
    solid
}

fn cut_cube(tool: Solid) -> Solid {
    ManifoldBackend::default()
        .subtract(&cuboid([1.0; 3]), &[tool])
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
    let solid = cut_cube(cuboid([0.5, 0.5, 2.0]));
    assert_closed(&solid);
    assert_measures(&solid, 0.75, 7.5);
}

#[test]
fn cuts_with_both_ends_flush_with_the_cube() {
    let solid = cut_cube(cuboid([0.5, 0.5, 1.0]));
    assert_closed(&solid);
    assert_measures(&solid, 0.75, 7.5);
}

#[test]
fn cuts_a_pocket_with_one_face_flush_with_the_cube() {
    let solid = cut_cube(moved(cuboid([0.5; 3]), [0.0, 0.0, 0.25]));
    assert_closed(&solid);
    assert_measures(&solid, 0.875, 7.0);
}

#[test]
fn repeats_the_same_result() {
    let cut = || encode_maix(&shaded_mesh(&cut_cube(cuboid([0.5, 0.5, 2.0])))).expect("mesh");
    let first = cut();
    for _ in 0..20 {
        assert_eq!(cut(), first);
    }
}

#[test]
fn keeps_the_edges_of_a_cut_sharp() {
    assert_sharp(&shaded_mesh(&cut_cube(cuboid([0.5, 0.5, 2.0]))));
}

#[test]
fn rejects_an_open_shape() {
    let mut open = cuboid([1.0; 3]);
    open.triangles.pop();
    let result = ManifoldBackend::default().subtract(&open, &[cuboid([0.5; 3])]);
    assert!(matches!(result, Err(BooleanError::InvalidInput { .. })));
}
