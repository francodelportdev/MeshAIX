use meshaix_geometry::{Geometry, Shape, Solid, Transform, build_solid, parse_shape};
use serde::Deserialize;

#[derive(Deserialize)]
struct TransformCase {
    scale: [f64; 3],
    rotation: [f64; 3],
    position: [f64; 3],
    point: [f64; 3],
    expected: [f64; 3],
}

fn error(json: &str) -> String {
    parse_shape(json)
        .expect_err("the recipe should be rejected")
        .to_string()
}

#[test]
fn reads_a_box() {
    let shape = parse_shape(r#"{ "op": "box", "size": [1, 2, 3] }"#);
    let expected = Shape {
        geometry: Geometry::Box {
            size: [1.0, 2.0, 3.0],
            hollow: None,
        },
        transform: Transform::default(),
    };
    assert_eq!(shape, Ok(expected));
}

#[test]
fn reads_one_scale_for_every_axis() {
    let shape = parse_shape(r#"{ "op": "box", "size": [1, 1, 1], "scale": 2 }"#).expect("shape");
    assert_eq!(shape.transform.scale, [2.0; 3]);
}

#[test]
fn places_points_like_three_js() {
    let cases: Vec<TransformCase> =
        serde_json::from_str(include_str!("fixtures/transforms.json")).expect("cases");
    for case in cases {
        let transform = Transform {
            scale: case.scale,
            rotation: case.rotation,
            position: case.position,
        };
        let mut solid = Solid {
            positions: vec![case.point],
            triangles: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            facets: Vec::new(),
        };
        transform.apply(&mut solid);
        for (value, expected) in solid.positions[0].iter().zip(case.expected) {
            assert!((value - expected).abs() < 1e-12, "{:?}", case.rotation);
        }
    }
}

#[test]
fn keeps_quarter_turns_exact() {
    let recipe = r#"{ "op": "box", "size": [1, 2, 4], "rotation": [90, 0, -270] }"#;
    let solid = build_solid(&parse_shape(recipe).expect("shape")).expect("solid");
    for position in solid.positions {
        assert_eq!(position.map(f64::abs), [1.0, 2.0, 0.5]);
    }
}

#[test]
fn explains_a_wrong_size() {
    assert_eq!(
        error(r#"{ "op": "box", "size": [0.8, -0.5, 0.4] }"#),
        "size[1]: must be a number from 0.0001 to 10000 m, got -0.5. \
         Example: { \"op\": \"box\", \"size\": [0.8, 0.5, 0.4] }"
    );
}

#[test]
fn rejects_values_that_are_not_positive_numbers() {
    for size in [
        "[0, 1, 1]",
        "[\"1\", 1, 1]",
        "[null, 1, 1]",
        "[1e300, 1, 1]",
    ] {
        let message = error(&format!(r#"{{ "op": "box", "size": {size} }}"#));
        assert!(
            message.starts_with("size[0]: must be a number"),
            "{message}"
        );
    }
}

#[test]
fn shows_an_example_of_the_same_operation() {
    let message = error(r#"{ "op": "sphere", "radius": 0 }"#);
    assert!(message.ends_with(r#"Example: { "op": "sphere", "radius": 0.3 }"#));
}

#[test]
fn names_the_field_with_the_problem() {
    let cases = [
        (r#"{ "op": "box" }"#, "size: missing field"),
        (r#"{ "size": [1, 1, 1] }"#, "op: missing field"),
        (r#"{ "op": "cube" }"#, "op: unknown operation \"cube\""),
        (r#"{ "op": 3 }"#, "op: must be text, got 3"),
        (r#"{ "op": "box", "size": [1, 1] }"#, "size: must be a list"),
        (r#"{ "op": "sphere" }"#, "radius: missing field"),
        (
            r#"{ "op": "sphere", "radius": 1, "axis": "x" }"#,
            "axis: unknown field",
        ),
        (
            r#"{ "op": "cone", "radius": 1, "height": 1, "top_radius": -1 }"#,
            "top_radius: must be a number from 0 to",
        ),
        (
            r#"{ "op": "cylinder", "radius": 1, "height": 1, "axis": "w" }"#,
            r#"axis: must be "x", "y" or "z", got "w""#,
        ),
        (
            r#"{ "op": "sphere", "radius": 1, "segments": 2 }"#,
            "segments: must be a whole number from 3 to 128, got 2",
        ),
        (
            r#"{ "op": "sphere", "radius": 1, "segments": 8.5 }"#,
            "segments: must be a whole number",
        ),
        (
            r#"{ "op": "torus", "radius": 0.1, "tube_radius": 0.1 }"#,
            "tube_radius: must be smaller than radius",
        ),
        (
            r#"{ "op": "box", "size": [1, 1, 1], "color": "red" }"#,
            "color: unknown field",
        ),
        (
            r#"{ "op": "box", "size": [1, 1, 1], "scale": 0 }"#,
            "scale: must be a number",
        ),
        (
            r#"{ "op": "box", "size": [1, 1, 1], "scale": [1, -1, 1] }"#,
            "scale[1]: must be a number",
        ),
        (
            r#"{ "op": "extrude", "height": 1 }"#,
            r#"profile: missing field"#,
        ),
        (
            r#"{ "op": "extrude", "profile": { "oval": 1 }, "height": 1 }"#,
            r#"profile: must be a list of points [x, y], { "circle""#,
        ),
        (
            r#"{ "op": "extrude", "profile": { "circle": -1 }, "height": 1 }"#,
            r#"profile.circle: must be a number"#,
        ),
        (
            r#"{ "op": "extrude", "profile": { "rectangle": [1] }, "height": 1 }"#,
            r#"profile.rectangle: must be a list of 2 numbers, got [1]"#,
        ),
        (
            r#"{ "op": "extrude", "profile": { "rectangle": [1, 1] }, "height": 1, "segments": 8 }"#,
            r#"segments: only works when profile is a circle"#,
        ),
        (
            r#"{ "op": "extrude", "profile": [[0, 0], [1, 0]], "height": 1 }"#,
            r#"profile: must have from 3 to 256 points, got 2"#,
        ),
        (
            r#"{ "op": "extrude", "profile": [[0, 0], [1, "a"], [0, 1]], "height": 1 }"#,
            r#"profile[1][1]: must be a number"#,
        ),
        (
            r#"{ "op": "extrude", "profile": [[0, 0], [1, 1], [1, 0], [0, 1]], "height": 1 }"#,
            r#"profile: the side that starts at point 0 crosses or touches the side that starts at point 2"#,
        ),
        (
            r#"{ "op": "revolve", "profile": { "circle": 1 } }"#,
            r#"profile: must be a list of points [distance to the axis, height]"#,
        ),
        (
            r#"{ "op": "revolve", "profile": [[0, 0], [-0.1, 0], [0, 1]] }"#,
            r#"profile[1][0]: the distance to the axis must be 0 or at least 0.0001 m, got -0.1"#,
        ),
        (
            r#"{ "op": "box", "size": [1, 1, 1], "open": "top" }"#,
            r#"open: only works together with wall"#,
        ),
        (
            r#"{ "op": "box", "size": [1, 1, 1], "wall": 0.1, "open": "left" }"#,
            r#"open: must be "top", "bottom", "both" or "none", got "left""#,
        ),
        (
            r#"{ "op": "union", "shapes": [{ "op": "box", "size": [1, 1, 1] }] }"#,
            r#"shapes: must have 2 or more shapes, got 1"#,
        ),
        (
            r#"{ "op": "subtract", "from": { "op": "box", "size": [1, 1, 1] }, "tools": [] }"#,
            r#"tools: must have 1 or more shapes, got 0"#,
        ),
        (
            r#"{ "op": "subtract", "tools": [{ "op": "box", "size": [1, 1, 1] }] }"#,
            r#"from: missing field"#,
        ),
        (
            r#"{ "op": "subtract", "from": { "op": "box", "size": [1, 1, 1] }, "tools": [3] }"#,
            r#"tools[0]: a shape must be an object, got 3"#,
        ),
        (
            r#"{ "op": "subtract", "from": { "op": "union", "shapes": [{ "op": "box", "size": [1, 1, 1] }, { "op": "box", "size": [1, 0, 1] }] }, "tools": [{ "op": "box", "size": [1, 1, 1] }] }"#,
            r#"from.shapes[1].size[1]: must be a number"#,
        ),
        (
            r#"{ "op": "mirror", "shape": { "op": "box", "size": [1, 1, 1] } }"#,
            r#"axis: missing field"#,
        ),
        (
            r#"{ "op": "mirror", "axis": "x" }"#,
            r#"shape: missing field"#,
        ),
        (
            r#"{ "op": "linear_array", "shape": { "op": "box", "size": [1, 1, 1] }, "count": 1, "step": [1, 0, 0] }"#,
            r#"count: must be a whole number from 2 to 256, got 1"#,
        ),
        (
            r#"{ "op": "linear_array", "shape": { "op": "box", "size": [1, 1, 1] }, "count": 1e9, "step": [1, 0, 0] }"#,
            r#"count: must be a whole number from 2 to 256"#,
        ),
        (
            r#"{ "op": "linear_array", "shape": { "op": "box", "size": [1, 1, 1] }, "count": 3, "step": [0, 0, 0] }"#,
            r#"step: must move each copy at least 0.0001 m along some axis"#,
        ),
        (
            r#"{ "op": "radial_array", "shape": { "op": "box", "size": [1, 1, 1] }, "count": 2.5 }"#,
            r#"count: must be a whole number"#,
        ),
        (
            r#"{ "op": "radial_array", "shape": { "op": "box", "size": [1, 1, 1] }, "count": 3, "radius": -1 }"#,
            r#"radius: must be a number from 0 to"#,
        ),
        (
            r#"{ "op": "radial_array", "shape": { "op": "mirror", "shape": { "op": "sphere" }, "axis": "x" }, "count": 3 }"#,
            r#"shape.shape.radius: missing field"#,
        ),
        ("[]", "a shape must be an object"),
        (r#"{ "op": "box", "#, "not valid JSON"),
    ];
    for (json, expected) in cases {
        let message = error(json);
        assert!(message.starts_with(expected), "{message}");
    }
}

#[test]
fn says_which_measure_is_too_short_for_a_wall() {
    let cases = [
        (
            r#""op": "box", "size": [1, 0.3, 1], "wall": 0.15"#,
            "wall: size[1] is 0.3 m, too short for this wall. \
             The maximum for this shape is 0.14995 m, got 0.15",
        ),
        (
            r#""op": "box", "size": [1, 1, 0.05], "wall": 0.05"#,
            "wall: size[2] is 0.05 m, too short for this wall. \
             The maximum for this shape is 0.0499 m, got 0.05",
        ),
        (
            r#""op": "box", "size": [1, 1, 0.05], "wall": 0.05, "open": "bottom""#,
            "wall: size[2] is 0.05 m",
        ),
        (
            r#""op": "box", "size": [1, 1, 0.05], "wall": 0.03, "open": "none""#,
            "wall: size[2] is 0.05 m, too short for this wall. \
             The maximum for this shape is 0.02495 m, got 0.03",
        ),
        (
            r#""op": "cylinder", "radius": 1, "height": 0.05, "wall": 0.03, "open": "none""#,
            "wall: height is 0.05 m",
        ),
        (
            r#""op": "cylinder", "radius": 1, "height": 9, "segments": 3, "wall": 0.6"#,
            "wall: the radius, measured to a flat side, is 0.5 m, too short for this wall. \
             The maximum for this shape is 0.4999 m, got 0.6",
        ),
        (
            r#""op": "box", "size": [1, 0.0002, 1], "wall": 0.0001"#,
            "wall: size[1] is 0.0002 m, too short for any wall, got 0.0001",
        ),
    ];
    for (recipe, expected) in cases {
        let message = error(&format!("{{ {recipe} }}"));
        assert!(message.starts_with(expected), "{message}");
    }
}
