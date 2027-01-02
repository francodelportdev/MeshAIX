use meshaix_agent::{GUIDE, definitions, run_tool};
use meshaix_geometry::read_shape;
use meshaix_scene::{Material, Scene, SceneQueue};
use serde_json::{Value, json};

use crate::client::wait;

/// Words of the requests that measure the quality. An example of one would give the answer away.
const REQUESTED: [&str; 40] = [
    "chest", "trunk", "coffer", "lid", "table", "tabletop", "desk", "leg", "legs", "sword",
    "dagger", "blade", "guard", "hilt", "barrel", "cask", "keg", "hoop", "hoops", "lantern",
    "shield", "bell", "cart", "wagon", "wheel", "wheels", "spoke", "house", "cabin", "hut", "roof",
    "gable", "boat", "ship", "hull", "sail", "mast", "strap", "straps", "iron",
];
/// They arrive in stage 1c.
const LATER: [&str; 5] = ["edge_radius", "loft", "sweep", "smooth", "bevel"];

fn blocks() -> Vec<Value> {
    GUIDE
        .split("```json\n")
        .skip(1)
        .map(|block| {
            let (json, _) = block.split_once("```").expect("end of the block");
            serde_json::from_str(json).expect("valid JSON")
        })
        .collect()
}

fn examples() -> Vec<Value> {
    blocks()
        .into_iter()
        .filter(|block| block["parts"].is_array())
        .collect()
}

fn find_words(text: &str, words: &[&str]) -> Vec<String> {
    text.to_lowercase()
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .filter(|word| words.contains(word))
        .map(str::to_owned)
        .collect()
}

#[test]
fn has_no_example_like_the_requests() {
    assert_eq!(find_words(GUIDE, &REQUESTED), [""; 0]);
    assert_eq!(find_words(&definitions().to_string(), &REQUESTED), [""; 0]);
}

#[test]
fn errors_have_no_example_like_the_requests() {
    let queue = SceneQueue::start().expect("queue");
    let work = queue.start_work(|_| {}).expect("the work");
    let shape = json!({ "op": "box", "size": [1, 1, 1] });
    let requests = [
        ("set_parts", json!({})),
        (
            "set_parts",
            json!({ "parts": [{ "name": "A", "shape": shape, "place": {} }] }),
        ),
        (
            "set_parts",
            json!({ "parts": [{ "name": "A", "shape": shape, "mirror": 1 }] }),
        ),
        (
            "set_parts",
            json!({ "parts": [{ "name": "A", "same_as": 1 }] }),
        ),
        (
            "set_parts",
            json!({ "parts": [{ "name": "A", "shape": {} }] }),
        ),
        ("set_material", json!({})),
        ("transform_part", json!({})),
        ("delete_part", json!({})),
        ("other", json!({})),
    ];
    for (tool, arguments) in requests {
        let problem = wait(run_tool(&work, tool, &arguments.to_string())).problem;
        let problem = problem.expect("an error");
        assert_eq!(find_words(&problem, &REQUESTED), [""; 0], "{problem}");
    }
}

#[test]
fn names_only_operations_that_exist() {
    assert_eq!(find_words(GUIDE, &LATER), [""; 0]);
    let operations = blocks()
        .into_iter()
        .find(Value::is_array)
        .expect("the list");
    let operations = operations.as_array().expect("the list");
    assert_eq!(operations.len(), 13);
    for operation in operations {
        read_shape(operation).expect("a valid shape");
    }
}

#[test]
fn examples_build_without_warnings() {
    let examples = examples();
    let [bench, clock_body, clock_details] = &examples[..] else {
        panic!("a bench, and a clock in two passes");
    };
    for passes in [vec![bench], vec![clock_body, clock_details]] {
        let mut scene = Scene::default();
        for pass in passes {
            scene.set_parts(&pass.to_string()).expect("a valid pass");
            assert_eq!(scene.warnings(), []);
        }
        let floor = scene.parts().iter().map(|part| part.bounds().min[2]);
        assert!(floor.fold(f64::INFINITY, f64::min).abs() < 1e-6);
        let gray = Material::default();
        assert!(scene.parts().iter().all(|part| part.material != gray));
    }
}

#[test]
fn short_recipes_build_what_they_say() {
    let recipes: Vec<Value> = blocks()
        .into_iter()
        .filter(|block| block["op"].is_string())
        .collect();
    let mut scene = Scene::default();
    let names = ["Groove", "Slope", "Body", "Sheet", "Circle", "Turns"];
    assert_eq!(recipes.len(), names.len());
    for (name, recipe) in names.iter().zip(&recipes) {
        let parts = json!({ "parts": [{ "name": name, "shape": recipe }] });
        scene.set_parts(&parts.to_string()).expect(name);
    }
    let size = |name: &str| {
        let bounds = scene.find(name).expect("a part").bounds();
        [0, 1, 2].map(|axis| ((bounds.max[axis] - bounds.min[axis]) * 1e3).round())
    };
    assert_eq!(size("groove"), [500.0, 40.0, 200.0]);
    assert_eq!(size("slope"), [1200.0, 600.0, 450.0]);
    assert_eq!(size("body"), [180.0, 160.0, 200.0]);
    let [length, _, height] = size("sheet");
    assert_eq!((length, height), (500.0, 150.0));
    let [width, depth, height] = size("circle");
    assert_eq!((width, depth), (height, 10.0));
    let turns = scene.find("turns").expect("the turns");
    assert!(turns.mesh.indices.len() / 3 < 10_000);
}

#[test]
fn a_longer_bench_lists_its_backrest() {
    let mut scene = Scene::default();
    scene
        .set_parts(&examples()[0].to_string())
        .expect("a bench");
    let longer = json!({ "parts": [{
        "part_id": "seat", "shape": { "op": "box", "size": [2, 0.39, 0.04] }
    }] });
    let changed = scene
        .set_parts(&longer.to_string())
        .expect("a longer bench");
    let followers = serde_json::to_string(&changed.followers).expect("JSON");
    let backrest = scene.find("backrest").expect("the backrest");
    assert!(followers.contains(&backrest.id), "{followers}");
    let side = scene.find("left-side").expect("the side").bounds();
    assert!((side.min[0] - (-1.0 + 0.12)).abs() < 1e-6);
}
