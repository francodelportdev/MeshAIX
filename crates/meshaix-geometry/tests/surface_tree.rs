mod common;

use common::{assert_near, build};
use meshaix_geometry::{Gap, SearchStopped, SurfaceTree};

const SPHERE: &str = r#"{ "op": "sphere", "radius": 0.5 }"#;
const BOX: &str = r#"{ "op": "box", "size": [1, 1, 1] }"#;

fn tree(recipe: &str, offset: [f64; 3]) -> SurfaceTree {
    SurfaceTree::new(&build(recipe), |point| {
        std::array::from_fn(|axis| point[axis] + offset[axis])
    })
}

fn gap(first: &SurfaceTree, second: &SurfaceTree) -> Gap {
    let gap = first.gap_to(second, &|| false).expect("not stopped");
    gap.expect("surfaces")
}

#[test]
fn measures_faces_corners_and_edges() {
    let fixed = tree(BOX, [0.0; 3]);
    for (offset, distance) in [
        ([0.0, 0.0, 1.5], 0.5),
        ([1.3, 1.4, 0.0], 0.5),
        ([2.0, 3.0, 3.0], 3.0),
        ([1.0, 0.0, 0.0], 0.0),
        ([0.5, 0.5, 0.5], 0.0),
    ] {
        assert_near(gap(&fixed, &tree(BOX, offset)).distance, distance, 1e-12);
    }
}

#[test]
fn measures_crossed_edges() {
    let turned = r#"{ "op": "box", "size": [1, 1, 1], "rotation": [45, 0, 0] }"#;
    let across = r#"{ "op": "box", "size": [1, 1, 1], "rotation": [0, 45, 0] }"#;
    let height = 2.0_f64.sqrt() + 0.25;
    let gap = gap(&tree(turned, [0.0; 3]), &tree(across, [0.0, 0.0, height]));
    assert_near(gap.distance, 0.25, 1e-9);
}

#[test]
fn gives_the_way_from_one_surface_to_the_other() {
    let found = gap(&tree(SPHERE, [0.0; 3]), &tree(SPHERE, [3.0, 0.0, 0.0]));
    assert_near(found.distance, 2.0, 1e-9);
    assert_near(found.from[0], 0.5, 1e-9);
    assert_near(found.to[0], 2.5, 1e-9);
}

#[test]
fn compares_with_a_distance() {
    let [first, second] = [[0.0; 3], [0.0, 0.0, 1.5]].map(|offset| tree(SPHERE, offset));
    let is_within = |distance| first.is_within(&second, distance, &|| false);
    assert_eq!(is_within(0.51), Ok(true));
    assert_eq!(is_within(0.49), Ok(false));
}

#[test]
fn stops_when_asked() {
    let inside = r#"{ "op": "sphere", "radius": 0.45 }"#;
    let [outer, inner] = [SPHERE, inside].map(|recipe| tree(recipe, [0.0; 3]));
    assert_eq!(outer.gap_to(&inner, &|| true), Err(SearchStopped));
}

#[test]
fn knows_what_is_inside() {
    let hollow = tree(
        r#"{ "op": "box", "size": [1, 1, 1], "wall": 0.1, "open": "none" }"#,
        [0.0; 3],
    );
    assert!(hollow.contains([0.0, 0.0, 0.45]));
    assert!(!hollow.contains([0.0; 3]));
    assert!(!hollow.contains([0.0, 0.0, 2.0]));
}
