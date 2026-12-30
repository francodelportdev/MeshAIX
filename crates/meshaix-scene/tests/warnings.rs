use std::time::Instant;

use meshaix_scene::{ChangedParts, Scene, Warning, WarningKind};
use serde_json::{Value, json};

const TABLE: &str = include_str!("../../../examples/table.json");
const CHEST: &str = include_str!("../../../examples/chest.json");
const FLOATING_LEG: &str = include_str!("../../../examples/changes/table/floating-leg.json");
const LIFTED_LID: &str = include_str!("../../../examples/changes/chest/lifted-lid.json");
const HIDDEN_LATCH: &str = include_str!("../../../examples/changes/chest/hidden-latch.json");

fn open(request: &str) -> (Scene, ChangedParts) {
    let mut scene = Scene::default();
    let changed = scene.set_parts(request).expect("parts");
    (scene, changed)
}

fn open_parts(parts: &Value) -> (Scene, ChangedParts) {
    open(&json!({ "parts": parts }).to_string())
}

fn cube(name: &str, size: f64, position: [f64; 3]) -> Value {
    json!({ "name": name, "shape": { "op": "box", "size": [size, size, size], "position": position } })
}

fn only(changed: &ChangedParts, kind: WarningKind) -> &Warning {
    assert_eq!(changed.warnings.len(), 1, "{:#?}", changed.warnings);
    assert_eq!(changed.warnings[0].kind, kind);
    &changed.warnings[0]
}

fn assert_quiet(changed: &ChangedParts) {
    assert!(changed.warnings.is_empty(), "{:#?}", changed.warnings);
}

/// Sends the `place` that a warning suggests, as an agent would.
fn follow(scene: &mut Scene, warning: &Warning) -> ChangedParts {
    let (before, place) = warning.message.split_once("\"place\": ").expect("a place");
    let (_, part) = before.rsplit_once("move '").expect("a part");
    let (part, _) = part.split_once('\'').expect("a quote");
    let place: Value = serde_json::from_str(place).expect("JSON");
    let request = json!({ "parts": [{ "part_id": part, "place": place }] });
    scene.set_parts(&request.to_string()).expect("place")
}

#[test]
fn finished_models_give_no_warnings() {
    let wheel = include_str!("../../../examples/spoked-wheel.json");
    let wheel: Value = serde_json::from_str(wheel).expect("wheel");
    assert_quiet(&open(TABLE).1);
    assert_quiet(&open(CHEST).1);
    assert_quiet(&open_parts(&json!([{ "name": "Wheel", "shape": wheel }])).1);
}

#[test]
fn every_change_of_the_examples_that_is_not_a_mistake_is_quiet() {
    for (model, change) in [
        (
            TABLE,
            include_str!("../../../examples/changes/table/wider-tabletop.json"),
        ),
        (
            TABLE,
            include_str!("../../../examples/changes/table/thicker-tabletop.json"),
        ),
        (
            CHEST,
            include_str!("../../../examples/changes/chest/taller-chest.json"),
        ),
    ] {
        assert_quiet(&open(model).0.set_parts(change).expect("change"));
    }
    for (model, change) in [
        (
            TABLE,
            include_str!("../../../examples/changes/table/enlarge-table.json"),
        ),
        (
            TABLE,
            include_str!("../../../examples/changes/table/enlarge-one-leg.json"),
        ),
        (
            CHEST,
            include_str!("../../../examples/changes/chest/rotate-chest.json"),
        ),
    ] {
        assert_quiet(&open(model).0.transform_part(change).expect("change"));
    }
}

#[test]
fn a_part_alone_does_not_float() {
    assert_quiet(&open_parts(&json!([cube("Sword", 1.0, [0.0, 0.0, 5.0])])).1);
}

#[test]
fn a_blade_inside_its_handle_is_fine() {
    let parts = json!([
        { "name": "Handle", "shape": { "op": "cylinder", "radius": 0.02, "height": 0.2 } },
        { "name": "Blade", "shape": { "op": "box", "size": [0.03, 0.01, 0.9], "position": [0, 0, 0.45] } }
    ]);
    assert_quiet(&open_parts(&parts).1);
}

#[test]
fn a_wheel_on_a_round_axle_touches() {
    // The flat sides of both circles do not match, which leaves tiny gaps.
    let parts = json!([
        { "name": "Axle", "shape": { "op": "cylinder", "radius": 0.05, "height": 1, "segments": 18 } },
        { "name": "Peg", "shape": { "op": "box", "size": [0.1, 0.02, 0.02], "position": [0.1, 0, 0],
            "rotation": [0, 0, 0] } }
    ]);
    assert_quiet(&open_parts(&parts).1);
}

#[test]
fn a_floating_leg_says_how_to_reach_the_table() {
    let (mut scene, _) = open(TABLE);
    let changed = scene.set_parts(FLOATING_LEG).expect("change");
    let warning = only(&changed, WarningKind::Floating);
    assert_eq!(
        warning.part_ids,
        [scene.find("leg-3").expect("leg").id.clone()]
    );
    assert_eq!(
        warning.message,
        "'leg-3' does not touch any other part. It follows 'tabletop', 0.1 m up (+Z). \
         To fix it, move 'leg-3' 0.1 m up (+Z), for example with \"place\": { \"to\": \"tabletop\", \
         \"align\": { \"x\": \"min\", \"y\": \"max\", \"z\": \"before\" }, \"offset\": [0.05, -0.05, 0] }"
    );
    let warning = warning.clone();
    assert_quiet(&follow(&mut scene, &warning));
}

#[test]
fn a_group_floats_together() {
    let (mut scene, _) = open(CHEST);
    let changed = scene.transform_part(LIFTED_LID).expect("change");
    let warning = only(&changed, WarningKind::Floating);
    let ids = ["lid", "latch"].map(|alias| scene.find(alias).expect(alias).id.clone());
    assert_eq!(warning.part_ids, ids);
    // Its place is already on the chest, so sending it again would change nothing.
    let position = "use transform_part with \"position\": [0.0, 0.0, 0.45]";
    assert!(warning.message.ends_with(position), "{}", warning.message);
    let fixed = scene
        .transform_part(r#"{ "part_id": "lid", "position": [0, 0, 0.45] }"#)
        .expect("fix");
    assert_quiet(&fixed);
}

#[test]
fn a_part_resting_on_another_one_is_suggested_with_on() {
    let (mut scene, changed) = open_parts(&json!([
        cube("Base", 1.0, [0.0; 3]),
        cube("Top", 0.5, [0.0, 0.0, 1.0])
    ]));
    let warning = only(&changed, WarningKind::Floating).clone();
    let place = "0.25 m down (-Z), for example with \"place\": { \"on\": \"base\" }";
    assert!(warning.message.ends_with(place), "{}", warning.message);
    assert_quiet(&follow(&mut scene, &warning));
}

#[test]
fn a_diagonal_gap_names_every_direction() {
    let (mut scene, changed) = open_parts(&json!([
        cube("Base", 1.0, [0.0; 3]),
        cube("Far", 0.5, [1.05, -1.15, 0.1])
    ]));
    let warning = only(&changed, WarningKind::Floating).clone();
    let way = "0.3 m left (-X) and 0.4 m to the back (+Y)";
    assert!(warning.message.contains(way), "{}", warning.message);
    assert_quiet(&follow(&mut scene, &warning));
}

#[test]
fn suggestions_work_with_turned_and_scaled_parts() {
    let (mut scene, _) = open_parts(&json!([
        { "name": "Base", "shape": { "op": "cylinder", "radius": 0.5, "height": 1 } },
        { "name": "Ball", "shape": { "op": "sphere", "radius": 0.2, "position": [0.1, 0, 0] } }
    ]));
    let send = |scene: &mut Scene, request: Value| {
        scene
            .transform_part(&request.to_string())
            .expect("transform")
    };
    send(
        &mut scene,
        json!({ "part_id": "base", "rotation": [30, 20, 10], "scale": 150 }),
    );
    let request =
        json!({ "part_id": "ball", "rotation": [0, 70, 0], "scale": 60, "position": [2, 1, 1] });
    let changed = send(&mut scene, request);
    let warning = only(&changed, WarningKind::Floating).clone();
    let before = scene.find("ball").expect("ball").frame.clone();
    assert_quiet(&follow(&mut scene, &warning));
    let after = scene.find("ball").expect("ball").frame.clone();
    assert!((before.scale - after.scale).abs() < 1e-9);
}

/// A part with another one on it, so it counts as the model and the loose parts float.
fn based_model() -> Vec<Value> {
    let lid = json!({ "name": "Lid", "shape": { "op": "box", "size": [1, 1, 1] }, "place": { "on": "base" } });
    vec![cube("Base", 5.0, [0.0; 3]), lid]
}

#[test]
fn a_floating_group_warns_once_even_if_it_is_large() {
    let mut parts = based_model();
    parts.extend(
        (0..12).map(|index| cube(&format!("Link {index}"), 1.0, [f64::from(index), 0.0, 10.0])),
    );
    let (_, changed) = open_parts(&json!(parts));
    assert_eq!(only(&changed, WarningKind::Floating).part_ids.len(), 12);
    assert_eq!(changed.warnings_left_out, 0);
}

#[test]
fn gives_ten_warnings_with_the_changed_parts_first() {
    let mut parts = based_model();
    parts.extend((0..15).map(|index| {
        cube(
            &format!("Loose {index}"),
            1.0,
            [f64::from(index) * 2.0, 0.0, 10.0],
        )
    }));
    parts.push(
        json!({ "name": "Follower", "shape": { "op": "box", "size": [1, 1, 1] },
        "place": { "on": "loose-14", "offset": [0, 0, 3] } }),
    );
    let (mut scene, changed) = open_parts(&json!(parts));
    assert_eq!((changed.warnings.len(), changed.warnings_left_out), (10, 6));

    let first_ids = |scene: &Scene, changed: &ChangedParts| {
        assert_eq!((changed.warnings.len(), changed.warnings_left_out), (10, 6));
        let alias = |index: usize| {
            let id = &changed.warnings[index].part_ids[0];
            scene.find(id).expect("part").alias.clone()
        };
        [alias(0), alias(1), alias(2)]
    };
    let request = json!({ "part_id": "loose-14", "rotation": [0, 0, 5] });
    let changed = scene.transform_part(&request.to_string()).expect("turn");
    assert_eq!(
        first_ids(&scene, &changed),
        ["loose-14", "follower", "loose-0"]
    );

    let request = json!({ "parts": [{ "part_id": "loose-12", "shape": { "op": "box", "size": [1, 1, 0.9], "position": [24, 0, 10] } }] });
    let changed = scene.set_parts(&request.to_string()).expect("change");
    assert_eq!(
        first_ids(&scene, &changed),
        ["loose-12", "loose-0", "loose-1"]
    );
}

#[test]
fn a_ball_in_the_air_inside_a_box_floats() {
    let (mut scene, changed) = open_parts(&json!([
        { "name": "Box", "shape": { "op": "box", "size": [1, 1, 1], "wall": 0.1, "open": "none" } },
        { "name": "Ball", "shape": { "op": "sphere", "radius": 0.1, "position": [0, 0, -0.2] } }
    ]));
    let warning = only(&changed, WarningKind::Floating).clone();
    assert!(
        warning.message.contains("0.1 m down (-Z)"),
        "{}",
        warning.message
    );
    assert_quiet(&follow(&mut scene, &warning));
}

#[test]
fn a_base_is_never_placed_on_its_follower() {
    let (mut scene, _) = open_parts(&json!([
        cube("Small", 0.1, [0.0; 3]),
        { "name": "Large", "shape": { "op": "box", "size": [1, 1, 1] },
          "place": { "on": "small", "offset": [0, 0, 0.2] } },
        { "name": "Larger", "shape": { "op": "box", "size": [2, 2, 1] }, "place": { "on": "large" } }
    ]));
    let changed = scene
        .transform_part(r#"{ "part_id": "small", "rotation": [0, 0, 5] }"#)
        .expect("transform");
    let warning = only(&changed, WarningKind::Floating).clone();
    assert_quiet(&follow(&mut scene, &warning));
}

#[test]
fn a_hidden_part_says_how_much_and_the_way_out() {
    let (mut scene, _) = open(CHEST);
    let changed = scene.set_parts(HIDDEN_LATCH).expect("change");
    let warning = only(&changed, WarningKind::Overlap).clone();
    let ids = ["latch", "lid"].map(|alias| scene.find(alias).expect(alias).id.clone());
    assert_eq!(warning.part_ids, ids);
    assert_eq!(
        warning.message,
        "'latch' is 100 % inside 'lid', so it hardly shows. The shortest way out is 0.08 m up (+Z). \
         To fix it, move 'latch' 0.08 m up (+Z), for example with \"place\": { \"on\": \"lid\" }"
    );
    assert_quiet(&follow(&mut scene, &warning));
}

#[test]
fn only_an_almost_hidden_part_warns() {
    let share = |inside: f64| {
        let height = 0.5 + 0.05 - inside * 0.1;
        let parts = json!([
            cube("Large", 1.0, [0.0; 3]),
            cube("Small", 0.1, [0.0, 0.0, height])
        ]);
        open_parts(&parts).1
    };
    assert_quiet(&share(0.89));
    let hidden = share(0.92);
    let warning = only(&hidden, WarningKind::Overlap);
    assert!(
        warning.message.contains("is 92 % inside 'large'"),
        "{}",
        warning.message
    );
}

#[test]
fn something_kept_in_a_hollow_box_is_not_hidden() {
    let (_, changed) = open_parts(&json!([
        { "name": "Box", "shape": { "op": "box", "size": [1, 1, 1], "wall": 0.1 } },
        { "name": "Coin", "shape": { "op": "cylinder", "radius": 0.1, "height": 0.02 },
          "place": { "to": "box", "align": { "z": "min" }, "offset": [0, 0, 0.1] } }
    ]));
    assert_quiet(&changed);
}

#[test]
fn two_equal_parts_warn_once() {
    let (scene, changed) = open_parts(&json!([
        cube("First", 1.0, [0.0; 3]),
        cube("Second", 1.0, [0.0; 3])
    ]));
    let warning = only(&changed, WarningKind::Overlap);
    assert_eq!(warning.part_ids[0], scene.find("second").expect("part").id);
}

#[test]
fn answers_with_sizes_and_limits_in_meters() {
    let (mut scene, changed) = open(CHEST);
    let answer = serde_json::to_value(&changed).expect("JSON");
    assert_eq!(answer["parts"][0]["size"], json!([0.8, 0.5, 0.4]));
    let bounds = json!({ "min": [-0.4, -0.25, 0.0], "max": [0.4, 0.25, 0.4] });
    assert_eq!(answer["parts"][0]["bounds"], bounds);
    // The latch comes out 2 cm at the front of the lid.
    assert_eq!(answer["model"]["size"], json!([0.84, 0.56, 0.5]));
    assert_eq!(answer["warnings"], json!([]));

    let request = r#"{ "part_id": "chest", "scale": 200 }"#;
    let changed = scene.transform_part(request).expect("scale");
    let answer = serde_json::to_value(&changed).expect("JSON");
    assert_eq!(answer["parts"].as_array().expect("parts").len(), 3);
    assert_eq!(answer["parts"][0]["size"], json!([1.6, 1.0, 0.8]));
    assert_eq!(answer["model"]["size"], json!([1.68, 1.12, 1.0]));
}

/// A grid of touching balls, or a room full of furniture. Both are slow for different checks.
fn hundred_parts(room: bool) -> Value {
    let mut parts: Vec<Value> = (0..if room { 99 } else { 100 })
        .map(|index: i32| {
            let [x, y] = [index % 10, index / 10].map(f64::from);
            let shape = if room {
                json!({ "op": "box", "size": [0.5, 0.5, 0.5], "wall": 0.05, "position": [x, y, 0.25] })
            } else {
                json!({ "op": "sphere", "radius": 0.5, "position": [x, y, 0] })
            };
            json!({ "name": format!("Part {index}"), "shape": shape })
        })
        .collect();
    if room {
        parts.push(json!({ "name": "Room", "shape":
            { "op": "box", "size": [12, 12, 3], "wall": 0.1, "position": [4.5, 4.5, 1.4] } }));
    }
    json!(parts)
}

/// Run with `cargo test --release -p meshaix-scene --test warnings -- --ignored --nocapture`.
#[test]
#[ignore = "it measures time, which depends on the computer"]
fn measures_a_hundred_parts() {
    for (name, parts) in [
        ("100 touching balls", hundred_parts(false)),
        ("99 boxes in a room", hundred_parts(true)),
        (
            "100 separate balls",
            Value::Array(
                (0..100)
                    .map(|index| {
                        let place = [
                            f64::from(index % 10) * 1.1,
                            f64::from(index / 10) * 1.1,
                            0.0,
                        ];
                        json!({ "name": format!("Part {index}"),
                            "shape": { "op": "sphere", "radius": 0.5, "position": place } })
                    })
                    .collect(),
            ),
        ),
    ] {
        let (mut scene, _) = open_parts(&parts);
        let triangles: usize = scene
            .parts()
            .iter()
            .map(|part| part.solid.triangles.len())
            .sum();
        let mut times: Vec<f64> = Vec::new();
        let mut warnings = Vec::new();
        for turn in 0..10 {
            let request = json!({ "part_id": "part-0", "rotation": [0, 0, turn % 2] });
            let start = Instant::now();
            warnings = scene
                .transform_part(&request.to_string())
                .expect("turn")
                .warnings;
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        let is_complete = warnings
            .iter()
            .all(|warning| warning.kind != WarningKind::Incomplete);
        println!(
            "{name}: {triangles} triangles, median {:.1} ms, worst {:.1} ms, {} warnings, complete: {is_complete}",
            times[5],
            times[9],
            warnings.len()
        );
    }
}
