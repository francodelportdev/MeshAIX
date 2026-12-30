mod common;

use std::collections::HashMap;

use common::{area, assert_near, build, corners};
use meshaix_geometry::Solid;

type Vector = [f64; 3];
type Uv = [f64; 2];

const TOLERANCE: f64 = 1e-6;

const CYLINDER: &str = r#"{ "op": "cylinder", "radius": 0.5, "height": 1 }"#;
const VASE: &str = include_str!("../../../examples/vase.json");
/// A smooth wall that bulges like a barrel.
const BARREL: &str = r#"{ "op": "revolve", "profile": [
    [0, -0.4], [0.3, -0.4], [0.34, -0.2], [0.35, 0], [0.34, 0.2], [0.3, 0.4], [0, 0.4]
] }"#;

fn distance<const N: usize>(a: [f64; N], b: [f64; N]) -> f64 {
    let squares = a.iter().zip(b).map(|(a, b)| (a - b) * (a - b));
    squares.sum::<f64>().sqrt()
}

/// Positions and texture of each triangle.
fn triangles(solid: &Solid) -> impl Iterator<Item = ([Vector; 3], [Uv; 3])> {
    corners(solid).zip(solid.uvs.iter().copied())
}

/// How many meters of texture each meter of surface shows, on every edge.
fn edge_stretches(solid: &Solid) -> impl Iterator<Item = f64> {
    triangles(solid).flat_map(|(points, uvs)| {
        [(0, 1), (1, 2), (2, 0)]
            .into_iter()
            .map(move |(a, b)| (distance(points[a], points[b]), distance(uvs[a], uvs[b])))
            .filter(|(length, _)| *length > 1e-4)
            .map(|(length, texture)| texture / length)
    })
}

fn signed_uv_area([a, b, c]: [Uv; 3]) -> f64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
}

fn assert_exact(recipe: &str) {
    for stretch in edge_stretches(&build(recipe)) {
        assert_near(stretch, 1.0, TOLERANCE);
    }
}

/// The middle of each edge where the texture breaks between two triangles of a side wall.
fn wall_seams(solid: &Solid) -> Vec<Vector> {
    let mut edges: HashMap<(u32, u32), [Uv; 2]> = HashMap::new();
    let mut seams = Vec::new();
    for ((triangle, uvs), points) in solid.triangles.iter().zip(&solid.uvs).zip(corners(solid)) {
        if is_horizontal(points) {
            continue;
        }
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (start, end) = (triangle[a], triangle[b]);
            edges.insert((start, end), [uvs[a], uvs[b]]);
            let Some([other_end, other_start]) = edges.get(&(end, start)).copied() else {
                continue;
            };
            if distance(other_start, uvs[a]) > TOLERANCE || distance(other_end, uvs[b]) > TOLERANCE
            {
                seams.push(std::array::from_fn(|axis| {
                    (points[a][axis] + points[b][axis]) / 2.0
                }));
            }
        }
    }
    seams
}

fn is_horizontal(points: [Vector; 3]) -> bool {
    points
        .iter()
        .all(|point| (point[2] - points[0][2]).abs() < 1e-9)
}

/// The directions of the texture at the triangle whose middle is closest to a point.
fn texture_near(solid: &Solid, target: Vector) -> ([Vector; 3], [Uv; 3]) {
    let middle = |points: [Vector; 3]| -> Vector {
        std::array::from_fn(|axis| points.iter().map(|point| point[axis]).sum::<f64>() / 3.0)
    };
    triangles(solid)
        .min_by(|(a, _), (b, _)| {
            distance(middle(*a), target).total_cmp(&distance(middle(*b), target))
        })
        .expect("a triangle")
}

#[test]
fn shows_one_meter_of_texture_per_meter_of_surface() {
    for recipe in [
        r#"{ "op": "box", "size": [1, 2, 3] }"#,
        r#"{ "op": "box", "size": [1, 2, 3], "wall": 0.1 }"#,
        CYLINDER,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "axis": "x", "wall": 0.1 }"#,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "segments": 6 }"#,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "segments": 17 }"#,
        r#"{ "op": "cone", "radius": 0.5, "height": 1 }"#,
        r#"{ "op": "cone", "radius": 0.2, "top_radius": 0.5, "height": 1, "axis": "y" }"#,
        r#"{ "op": "cone", "radius": 0.5, "height": 1, "segments": 4 }"#,
        include_str!("../../../examples/star.json"),
        include_str!("../../../examples/bracket.json"),
        VASE,
    ] {
        assert_exact(recipe);
    }
}

#[test]
fn keeps_the_real_size_with_the_scale_of_a_recipe() {
    for recipe in [
        r#"{ "op": "box", "size": [1, 1, 1], "scale": [1, 2, 3], "rotation": [10, 20, 30] }"#,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "scale": [1, 3, 2] }"#,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "axis": "x", "scale": [3, 1, 2] }"#,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "axis": "y", "scale": [3, 1, 2] }"#,
        r#"{ "op": "cone", "radius": 0.5, "height": 1, "scale": [2, 2, 5] }"#,
        r#"{ "op": "extrude", "profile": [[0, 0], [1, 0], [0, 1]], "height": 1, "scale": [2, 3, 4] }"#,
        r#"{ "op": "union", "scale": 3, "shapes": [
            { "op": "box", "size": [1, 1, 1], "rotation": [0, 0, 30], "scale": 0.5 },
            { "op": "cylinder", "radius": 0.1, "height": 2 }
        ] }"#,
    ] {
        assert_exact(recipe);
    }
}

#[test]
fn keeps_the_area_on_surfaces_that_cannot_be_unrolled() {
    for (recipe, tolerance) in [
        (r#"{ "op": "sphere", "radius": 0.5 }"#, 0.01),
        (
            r#"{ "op": "sphere", "radius": 0.5, "scale": [1, 1, 0.4] }"#,
            0.01,
        ),
        (
            r#"{ "op": "torus", "radius": 0.45, "tube_radius": 0.05 }"#,
            0.01,
        ),
        (BARREL, 0.05),
    ] {
        let solid = build(recipe);
        let texture: f64 = solid.uvs.iter().map(|uvs| signed_uv_area(*uvs)).sum();
        assert_near(texture / area(&solid), 1.0, tolerance);
    }
}

#[test]
fn barely_stretches_barrels_and_thin_rings() {
    for recipe in [
        BARREL,
        r#"{ "op": "torus", "radius": 0.45, "tube_radius": 0.05 }"#,
    ] {
        for stretch in edge_stretches(&build(recipe)) {
            assert_near(stretch, 1.0, 0.12);
        }
    }
}

#[test]
fn never_mirrors_the_texture() {
    for recipe in [
        CYLINDER,
        VASE,
        BARREL,
        include_str!("../../../examples/die.json"),
        include_str!("../../../examples/open-chest.json"),
        include_str!("../../../examples/pail.json"),
        include_str!("../../../examples/spoked-wheel.json"),
        include_str!("../../../examples/star.json"),
        r#"{ "op": "mirror", "axis": "x", "shape":
            { "op": "cone", "radius": 0.2, "height": 1, "position": [1, 0, 0] } }"#,
        r#"{ "op": "mirror", "axis": "z", "shape":
            { "op": "sphere", "radius": 0.2, "position": [0, 0, 1] } }"#,
    ] {
        let solid = build(recipe);
        for ((points, uvs), index) in triangles(&solid).zip(0..) {
            let [a, b, c] = points;
            let shortest = distance(a, b).min(distance(b, c)).min(distance(c, a));
            assert!(
                signed_uv_area(uvs) > 0.0 || shortest < 1e-4,
                "triangle {index} of {recipe}: {points:?} {uvs:?}"
            );
        }
    }
}

#[test]
fn hides_the_only_seam_at_the_back() {
    for recipe in [
        CYLINDER,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "segments": 17 }"#,
        r#"{ "op": "cone", "radius": 0.5, "height": 1 }"#,
        r#"{ "op": "sphere", "radius": 0.5 }"#,
        BARREL,
        r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "rotation": [0, 0, 90] }"#,
    ] {
        let seams = wall_seams(&build(recipe));
        assert!(!seams.is_empty(), "{recipe}");
        for [x, y, _] in seams {
            assert!(y > 0.0 && x.abs() < 0.1, "seam at {x}, {y} in {recipe}");
        }
    }
}

#[test]
fn hides_the_seam_of_lying_shapes() {
    // Without the rims, where the texture of the ends starts.
    let long_seams = |recipe: &str, axis: usize| {
        let mut seams = wall_seams(&build(recipe));
        seams.retain(|seam| seam[axis].abs() < 0.49);
        assert!(!seams.is_empty(), "{recipe}");
        seams
    };
    let along_x = r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "axis": "x" }"#;
    let turned = r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "rotation": [0, 90, 0] }"#;
    for recipe in [along_x, turned] {
        assert!(long_seams(recipe, 0).iter().all(|[_, y, _]| *y > 0.49));
    }
    // The back is one of the ends here, so the seam goes to the bottom.
    let along_y = r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "axis": "y" }"#;
    let turned = r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "rotation": [90, 0, 0] }"#;
    for recipe in [along_y, turned] {
        assert!(long_seams(recipe, 1).iter().all(|[_, _, z]| *z < -0.49));
    }
}

#[test]
fn hides_the_seam_of_a_mirrored_copy() {
    let solid = build(
        r#"{ "op": "mirror", "axis": "y", "shape":
            { "op": "cylinder", "radius": 0.1, "height": 1, "position": [0, 1, 0] } }"#,
    );
    let seams = wall_seams(&solid);
    assert!(seams.iter().any(|[_, y, _]| (y - 1.1).abs() < 1e-6));
    assert!(seams.iter().any(|[_, y, _]| (y + 0.9).abs() < 1e-6));
    assert!(
        seams
            .iter()
            .all(|[_, y, _]| (y.abs() - 1.0 - 0.1 * y.signum()).abs() < 1e-6)
    );
}

#[test]
fn keeps_the_texture_upright() {
    let mirrored = |axis: &str, position: &str| {
        format!(
            r#"{{ "op": "mirror", "axis": "{axis}", "shape":
                {{ "op": "box", "size": [1, 1, 1], "position": {position} }} }}"#
        )
    };
    let boxes = [
        r#"{ "op": "box", "size": [1, 1, 1] }"#.to_owned(),
        mirrored("x", "[2, 0, 0]"),
        mirrored("y", "[0, 2, 0]"),
        mirrored("z", "[0, 0, 2]"),
    ];
    for recipe in &boxes {
        for (points, uvs) in triangles(&build(recipe)) {
            let up = if is_horizontal(points) { 1 } else { 2 };
            for corner in [1, 2] {
                let rise = points[corner][up] - points[0][up];
                assert_near(uvs[corner][1] - uvs[0][1], rise, TOLERANCE);
            }
        }
    }
}

#[test]
fn reads_upright_inside_a_vase() {
    let solid = build(VASE);
    // Outside at the front, and inside at the back, which is what shows from the front.
    for target in [[0.0, -0.3, -0.3], [0.0, 0.22, 0.05], [0.0, -0.22, 0.05]] {
        let (points, uvs) = texture_near(&solid, target);
        let highest = |values: [f64; 3]| (0..3).max_by(|a, b| values[*a].total_cmp(&values[*b]));
        let lowest = |values: [f64; 3]| (0..3).min_by(|a, b| values[*a].total_cmp(&values[*b]));
        let heights = points.map(|point| point[2]);
        let texture = uvs.map(|uv| uv[1]);
        let rise = |at: Option<usize>, from: Option<usize>| {
            heights[at.expect("corner")] - heights[from.expect("corner")]
        };
        assert!(rise(highest(texture), lowest(texture)) > 0.0, "{target:?}");
    }
}

#[test]
fn cuts_do_not_move_the_texture() {
    for (shape, tool) in [
        (
            r#"{ "op": "box", "size": [1, 1, 1] }"#,
            r#"{ "op": "cylinder", "radius": 0.2, "height": 3, "axis": "y" }"#,
        ),
        (
            CYLINDER,
            r#"{ "op": "box", "size": [0.3, 3, 0.3], "rotation": [0, 20, 0] }"#,
        ),
        (
            r#"{ "op": "sphere", "radius": 0.5 }"#,
            r#"{ "op": "cylinder", "radius": 0.2, "height": 3 }"#,
        ),
    ] {
        let whole = build(shape);
        let cut = build(&format!(
            r#"{{ "op": "subtract", "from": {shape}, "tools": [{tool}] }}"#
        ));
        let mut found = 0;
        for (points, uvs) in triangles(&cut) {
            // Corners at a seam have two textures, so whole triangles are compared by their middle.
            let middle: Vector = std::array::from_fn(|axis| {
                points.iter().map(|point| point[axis]).sum::<f64>() / 3.0
            });
            let middle_uv: Uv =
                std::array::from_fn(|axis| uvs.iter().map(|uv| uv[axis]).sum::<f64>() / 3.0);
            let Some(expected) = uv_on(&whole, middle) else {
                continue;
            };
            assert!(distance(expected, middle_uv) < TOLERANCE, "{points:?}");
            found += 1;
        }
        assert!(found > 20, "only {found} triangles kept the surface");
    }
}

/// The texture of a solid at a point, or `None` if its surface does not pass there.
fn uv_on(solid: &Solid, point: Vector) -> Option<Uv> {
    triangles(solid).find_map(|([a, b, c], uvs)| {
        let sub =
            |a: Vector, b: Vector| -> Vector { std::array::from_fn(|axis| a[axis] - b[axis]) };
        let cross = |a: Vector, b: Vector| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let dot = |a: Vector, b: Vector| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let normal = cross(sub(b, a), sub(c, a));
        let size = dot(normal, normal);
        let weights = [(b, c), (c, a), (a, b)]
            .map(|(start, end)| dot(cross(sub(end, start), sub(point, start)), normal) / size);
        let is_inside = weights.iter().all(|weight| *weight > 1e-6);
        let is_on_plane = dot(sub(point, a), normal).abs() < 1e-9 * size.sqrt();
        (is_inside && is_on_plane).then(|| {
            std::array::from_fn(|axis| {
                (0..3)
                    .map(|corner| uvs[corner][axis] * weights[corner])
                    .sum()
            })
        })
    })
}
