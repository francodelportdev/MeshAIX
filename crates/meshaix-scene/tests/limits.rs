use std::time::{Duration, Instant};

use meshaix_geometry::Cancellation;
use meshaix_scene::{Edit, ErrorCode, Scene, SceneError, WarningKind};
use serde_json::{Value, json};

fn cubes(count: usize) -> Vec<Value> {
    let cube = json!({ "op": "box", "size": [1, 1, 1] });
    (0..count)
        .map(|index| json!({ "name": format!("Box {index}"), "shape": cube }))
        .collect()
}

fn set_parts(scene: &mut Scene, parts: &[Value]) -> Result<(), SceneError> {
    let request = json!({ "parts": parts }).to_string();
    scene.set_parts(&request).map(|_| ())
}

fn assert_too_large(scene: &mut Scene, parts: &[Value], expected: &str) {
    let before = scene.to_saved();
    let error = set_parts(scene, parts).expect_err(expected);
    assert_eq!(error.code, ErrorCode::TooLarge, "{error}");
    assert!(error.to_string().contains(expected), "{error}");
    assert_eq!(scene.to_saved(), before, "nothing changes");
}

#[test]
fn rejects_a_part_over_the_limit() {
    let mut scene = Scene::default();
    set_parts(&mut scene, &cubes(2_000)).expect("as many as it takes");
    let another = json!({ "name": "Another", "same_as": "box-0" });
    assert_too_large(&mut scene, &[another], "2001 parts");
    Scene::from_saved(&scene.to_saved(), &Cancellation::default(), &|_| {})
        .expect("the biggest one opens");
}

#[test]
fn changes_the_tallest_tower_without_freezing() {
    let mut tower = cubes(1_999);
    for (index, part) in tower.iter_mut().enumerate().skip(1) {
        part["place"] = json!({ "on": format!("box-{}", index - 1) });
    }
    tower.push(json!({
        "name": "Far", "shape": { "op": "box", "size": [1, 1, 1], "position": [50, 0, 0] }
    }));
    let start = Instant::now();
    let mut scene = Scene::default();
    set_parts(&mut scene, &tower).expect("a tower");
    let places: Vec<Value> = (1..1_999)
        .map(|index| {
            let base = format!("box-{}", index - 1);
            json!({ "part_id": format!("box-{index}"), "place": { "on": base, "offset": [0.001, 0, 0] } })
        })
        .collect();
    let request = json!({ "parts": places }).to_string();
    let changed = scene.set_parts(&request).expect("another tower");
    // Looking for the group of each part again and again took minutes without optimizations.
    assert!(
        start.elapsed() < Duration::from_secs(40),
        "{:?}",
        start.elapsed()
    );
    let is_known = |kind| [WarningKind::Floating, WarningKind::Incomplete].contains(&kind);
    assert!(
        changed
            .warnings
            .iter()
            .all(|warning| is_known(warning.kind))
    );
}

#[test]
fn rejects_too_many_triangles_counting_the_copies() {
    let ball = json!({ "op": "sphere", "radius": 1, "segments": 128 });
    let mut scene = Scene::default();
    set_parts(&mut scene, &[json!({ "name": "Ball", "shape": ball })]).expect("a ball");
    let copies: Vec<Value> = (0..400)
        .map(|index| json!({ "name": format!("Copy {index}"), "same_as": "ball", "mirror": ["x"] }))
        .collect();
    assert_too_large(&mut scene, &copies, "triangles or more");
}

#[test]
fn rejects_numbers_too_big_to_calculate_with() {
    let mut scene = Scene::default();
    let mut tower = cubes(6);
    for (index, part) in tower.iter_mut().enumerate().skip(1) {
        part["place"] = json!({ "on": format!("box-{}", index - 1) });
    }
    set_parts(&mut scene, &tower).expect("a tower");
    let mut results = (0..6).map(|index| {
        let request = json!({ "part_id": format!("box-{index}"), "scale": 10_000 });
        let before = scene.to_saved();
        let result = scene.edit(Edit::TransformPart, &request.to_string());
        if result.is_err() {
            assert_eq!(scene.to_saved(), before, "nothing changes");
        }
        result
    });
    let error = results.find_map(Result::err).expect("too big");
    assert_eq!(error.code, ErrorCode::TooLarge, "{error}");
}
