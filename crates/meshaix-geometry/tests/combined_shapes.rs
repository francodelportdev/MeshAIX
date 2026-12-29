mod common;

use common::{area, assert_closed, assert_measures, assert_near, build, volume};
use meshaix_geometry::{build_solid, parse_shape};

fn combine(op: &str, first: &str, second: &str) -> String {
    match op {
        "subtract" => format!(r#"{{ "op": "subtract", "from": {first}, "tools": [{second}] }}"#),
        _ => format!(r#"{{ "op": "{op}", "shapes": [{first}, {second}] }}"#),
    }
}

fn cube_at(x: f64) -> String {
    format!(r#"{{ "op": "box", "size": [1, 1, 1], "position": [{x}, 0, 0] }}"#)
}

fn build_error(recipe: &str) -> String {
    build_solid(&parse_shape(recipe).expect("recipe"))
        .expect_err("nothing should be left")
        .to_string()
}

#[test]
fn combines_two_cubes() {
    let (first, second) = (cube_at(0.0), cube_at(0.5));
    assert_measures(&build(&combine("union", &first, &second)), 1.5, 8.0);
    assert_measures(&build(&combine("intersect", &first, &second)), 0.5, 4.0);
    assert_measures(&build(&combine("subtract", &first, &second)), 0.5, 4.0);
}

#[test]
fn joins_cubes_that_share_a_face() {
    let solid = build(&combine("union", &cube_at(0.0), &cube_at(1.0)));
    assert_measures(&solid, 2.0, 10.0);
}

#[test]
fn keeps_apart_cubes_that_do_not_touch() {
    let solid = build(&combine("union", &cube_at(0.0), &cube_at(3.0)));
    assert_measures(&solid, 2.0, 12.0);
}

#[test]
fn keeps_volumes_consistent_between_round_shapes() {
    let shapes = [
        r#"{ "op": "sphere", "radius": 0.5 }"#,
        r#"{ "op": "cylinder", "radius": 0.3, "height": 1.4, "rotation": [20, 35, 0] }"#,
        r#"{ "op": "torus", "radius": 0.45, "tube_radius": 0.15, "axis": "x" }"#,
        r#"{ "op": "cone", "radius": 0.5, "height": 1, "position": [0.2, 0.1, 0] }"#,
        include_str!("../../../examples/vase.json"),
        include_str!("../../../examples/star.json"),
    ];
    for (index, first) in shapes.iter().enumerate() {
        for second in &shapes[index + 1..] {
            let measure = |op| volume(&build(&combine(op, first, second)));
            let [whole, tool] = [first, second].map(|recipe| volume(&build(recipe)));
            let shared = measure("intersect");
            assert!(shared > 0.0);
            assert_near(measure("union"), whole + tool - shared, 1e-9);
            assert_near(measure("subtract"), whole - shared, 1e-9);
        }
    }
}

#[test]
fn applies_the_transform_after_combining() {
    let recipe = r#"{
        "op": "subtract",
        "from": { "op": "box", "size": [1, 1, 1] },
        "tools": [{ "op": "box", "size": [0.5, 0.5, 2] }],
        "scale": 2,
        "position": [5, 0, 0]
    }"#;
    let solid = build(recipe);
    assert_measures(&solid, 6.0, 30.0);
    assert!(solid.positions.iter().all(|point| point[0] >= 4.0));
}

#[test]
fn cuts_a_hundred_holes_at_once() {
    let tools: Vec<String> = (0..100)
        .map(|index| {
            let [x, y] = [index % 10, index / 10].map(|step| f64::from(step) * 0.1 - 0.45);
            format!(
                r#"{{ "op": "cylinder", "radius": 0.03, "height": 1, "segments": 4, "position": [{x}, {y}, 0] }}"#
            )
        })
        .collect();
    let plate = r#"{ "op": "box", "size": [1, 1, 0.1] }"#;
    let solid = build(&combine("subtract", plate, &tools.join(", ")));
    let hole_area = 2.0 * 0.03 * 0.03;
    assert_near(volume(&solid), 0.1 - 100.0 * hole_area * 0.1, 1e-9);
}

#[test]
fn hollows_a_box_from_each_end() {
    let inner = |height: f64| 0.8 * 0.8 * height;
    for (open, height) in [("top", 1.9), ("bottom", 1.9), ("both", 2.0), ("none", 1.8)] {
        let solid = build(&format!(
            r#"{{ "op": "box", "size": [1, 1, 2], "wall": 0.1, "open": "{open}" }}"#
        ));
        assert_near(volume(&solid), 2.0 - inner(height), 1e-9);
        let rim = |z: f64| solid.positions.iter().filter(|point| point[2] == z).count();
        let expected = |is_open: bool| if is_open { 8 } else { 4 };
        assert_eq!(
            rim(1.0),
            expected(open == "top" || open == "both"),
            "{open}"
        );
        assert_eq!(
            rim(-1.0),
            expected(open == "bottom" || open == "both"),
            "{open}"
        );
    }
}

#[test]
fn opens_the_top_when_only_the_wall_is_given() {
    assert_eq!(
        build(r#"{ "op": "box", "size": [1, 1, 1], "wall": 0.1 }"#),
        build(r#"{ "op": "box", "size": [1, 1, 1], "wall": 0.1, "open": "top" }"#)
    );
}

#[test]
fn gives_a_four_sided_cylinder_the_same_wall_as_a_box() {
    let side = 2.0 * 0.5 * 0.5_f64.sqrt();
    let prism =
        build(r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "segments": 4, "wall": 0.1 }"#);
    let tray = build(&format!(
        r#"{{ "op": "box", "size": [{side}, {side}, 1], "wall": 0.1 }}"#
    ));
    assert_near(volume(&prism), volume(&tray), 1e-9);
    assert_near(area(&prism), area(&tray), 1e-9);
}

#[test]
fn opens_a_cylinder_towards_the_positive_side_of_its_axis() {
    let recipe = r#"{ "op": "cylinder", "radius": 0.5, "height": 1, "axis": "x", "wall": 0.1 }"#;
    let solid = build(recipe);
    let rim = |x: f64| solid.positions.iter().filter(|point| point[0] == x).count();
    // The closed end is a disk of 64 sides with a point in the center.
    assert_eq!([rim(0.5), rim(-0.5)], [128, 65]);
}

#[test]
fn hollows_prisms_and_round_cylinders() {
    for segments in (3..=17).chain([64, 127, 128]) {
        let solid = build(&format!(
            r#"{{ "op": "cylinder", "radius": 0.5, "height": 1, "segments": {segments}, "wall": 0.05 }}"#
        ));
        assert_closed(&solid);
        assert!(volume(&solid) > 0.0);
    }
}

#[test]
fn explains_when_nothing_is_left() {
    let (small, far) = (cube_at(0.0), cube_at(5.0));
    let message = build_error(&combine("intersect", &small, &far));
    assert!(message.starts_with("shapes: these shapes share no volume"));

    let message = build_error(&combine("subtract", &small, &small));
    assert!(message.starts_with("tools: these shapes remove everything"));

    let nested = combine("union", &far, &combine("subtract", &small, &small));
    assert!(build_error(&nested).starts_with("shapes[1].tools: "));
}

#[test]
fn ignores_the_height_of_a_ring() {
    let ring = r#""op": "cylinder", "radius": 0.5, "height": 0.05, "segments": 4"#;
    let solid = build(&format!(r#"{{ {ring}, "wall": 0.1, "open": "both" }}"#));
    let side = 2.0 * 0.5 * 0.5_f64.sqrt();
    let inner = side - 0.2;
    assert_near(volume(&solid), (side * side - inner * inner) * 0.05, 1e-12);
}

#[test]
fn counts_only_the_floor_of_a_low_tray() {
    for open in ["top", "bottom"] {
        let solid = build(&format!(
            r#"{{ "op": "box", "size": [1, 1, 0.05], "wall": 0.03, "open": "{open}" }}"#
        ));
        assert_near(volume(&solid), 0.05 - 0.94 * 0.94 * 0.02, 1e-12);
    }
}

#[test]
fn builds_the_thickest_wall_that_the_error_offers() {
    for (open, wall) in [("both", 0.49995), ("top", 0.0499), ("none", 0.02495)] {
        let solid = build(&format!(
            r#"{{ "op": "box", "size": [1, 1, 0.05], "wall": {wall}, "open": "{open}" }}"#
        ));
        assert!(volume(&solid) < 0.05, "{open}");
    }
}

#[test]
fn joins_shapes_that_touch_at_decimal_positions() {
    let recipe = r#"{ "op": "union", "shapes": [
        { "op": "box", "size": [1, 1, 0.1], "position": [0, 0, 0.05] },
        { "op": "box", "size": [1, 1, 0.2], "position": [0, 0, 0.2] },
        { "op": "box", "size": [1, 1, 0.3], "position": [0, 0, 0.45] },
        { "op": "box", "size": [1, 1, 0.1], "position": [0, 0, 0.65] }
    ] }"#;
    assert_measures(&build(recipe), 0.7, 2.0 + 4.0 * 0.7);
}
