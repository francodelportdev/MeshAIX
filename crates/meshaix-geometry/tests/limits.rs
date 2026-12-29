use std::thread;
use std::time::{Duration, Instant};

use meshaix_geometry::{BuildLimits, build_solid, build_solid_within, parse_shape};

const BOX: &str = r#"{ "op": "box", "size": [0.1, 0.1, 0.1] }"#;
const TOO_SLOW: &str = include_str!("../../../examples/too-slow.json");
const TOO_MANY_SHAPES: &str = include_str!("../../../examples/too-many-shapes.json");

fn error(recipe: &str) -> String {
    match parse_shape(recipe) {
        Ok(shape) => build_solid(&shape)
            .expect_err("a limit should stop it")
            .to_string(),
        Err(error) => error.to_string(),
    }
}

fn mirrors(count: usize) -> String {
    (0..count).fold(BOX.to_owned(), |shape, _| {
        format!(r#"{{ "op": "mirror", "axis": "x", "shape": {shape} }}"#)
    })
}

fn row(shape: &str, count: u32) -> String {
    format!(r#"{{ "op": "linear_array", "shape": {shape}, "count": {count}, "step": [2, 0, 0] }}"#)
}

#[test]
fn counts_every_copy_of_a_shape() {
    let message = error(TOO_MANY_SHAPES);
    assert!(message.starts_with(
        "the part has 400 shapes counting every copy, and the limit is 256. Lower count"
    ));

    let cut = format!(r#"{{ "op": "subtract", "from": {BOX}, "tools": [{BOX}, {BOX}] }}"#);
    assert!(error(&row(&cut, 100)).starts_with("the part has 300 shapes"));
    assert!(error(&mirrors(9)).starts_with("the part has 512 shapes"));
}

#[test]
fn allows_exactly_the_limit_of_shapes_and_levels() {
    let shape = parse_shape(&row(BOX, 256)).expect("recipe");
    assert!(build_solid(&shape).is_ok());

    let nested = (0..15).fold(BOX.to_owned(), |shape, _| {
        format!(r#"{{ "op": "union", "shapes": [{shape}, {BOX}] }}"#)
    });
    assert!(build_solid(&parse_shape(&nested).expect("recipe")).is_ok());
}

#[test]
fn counts_the_levels_of_nested_shapes() {
    assert!(error(&mirrors(16)).starts_with(
        "the part has 17 levels of shapes inside shapes, and the limit is 16. Put the shapes"
    ));
    assert!(error(&mirrors(500)).starts_with("the part has more than 60 levels"));
}

#[test]
fn counts_triangles_before_making_the_copies() {
    let ball = r#"{ "op": "sphere", "radius": 0.5, "segments": 128 }"#;
    let start = Instant::now();
    assert_eq!(
        error(&row(ball, 256)),
        "shape: 4128768 triangles in total, and the limit for a part is 50000. \
         Use fewer shapes or copies, lower segments, or simpler profiles"
    );
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn counts_the_triangles_of_a_single_shape() {
    let points: Vec<[f64; 2]> = (0..254)
        .map(|index| [1.0 + f64::from(index % 2), f64::from(index)])
        .chain([[0.0, 253.0], [0.0, 0.0]])
        .collect();
    let message = error(&format!(
        r#"{{ "op": "revolve", "profile": {points:?}, "segments": 128 }}"#
    ));
    assert!(message.contains("and the limit for a part is 50000"));
}

#[test]
fn counts_the_points_of_a_profile() {
    let points: Vec<[f64; 2]> = (0..300).map(|index| [f64::from(index), 0.0]).collect();
    let message = error(&format!(
        r#"{{ "op": "extrude", "profile": {points:?}, "height": 1 }}"#
    ));
    assert!(message.starts_with("profile: has 300 points, and the limit is 256. Remove points"));
}

#[test]
fn stops_in_the_middle_of_an_operation_and_keeps_working() {
    let slow = parse_shape(TOO_SLOW).expect("recipe");
    let limits = BuildLimits {
        time: Duration::from_millis(300),
        ..Default::default()
    };
    let start = Instant::now();
    let message = build_solid_within(&slow, &limits)
        .expect_err("it takes several seconds")
        .to_string();
    // Far more than it needs, so a busy computer does not fail the test.
    assert!(start.elapsed() < Duration::from_secs(3));
    assert!(message.starts_with("shape: stopped after "), "{message}");
    assert!(message.contains("the limit for a part is 0.3 s. Use fewer shapes"));

    let quick = parse_shape(&row(BOX, 3)).expect("recipe");
    assert!((build_solid(&quick).expect("solid").volume() - 0.003).abs() < 1e-12);
}

#[test]
fn stops_when_another_thread_cancels() {
    let slow = parse_shape(TOO_SLOW).expect("recipe");
    let limits = BuildLimits::default();
    let cancellation = limits.cancellation.clone();
    let start = Instant::now();
    let error = thread::scope(|scope| {
        scope.spawn(move || {
            thread::sleep(Duration::from_millis(300));
            cancellation.cancel();
        });
        build_solid_within(&slow, &limits).expect_err("it takes several seconds")
    });
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_eq!(error.problem, "the calculation was cancelled");
}
