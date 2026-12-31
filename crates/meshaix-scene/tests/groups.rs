use std::sync::Arc;

use meshaix_scene::{ChangedParts, Scene};
use serde_json::{Value, json};

const TABLE: &str = include_str!("../../../examples/table.json");
const CHEST: &str = include_str!("../../../examples/chest.json");
const WIDER_TABLETOP: &str = include_str!("../../../examples/changes/table/wider-tabletop.json");
const TALLER_CHEST: &str = include_str!("../../../examples/changes/chest/taller-chest.json");
const ENLARGE_TABLE: &str = include_str!("../../../examples/changes/table/enlarge-table.json");
const ENLARGE_ONE_LEG: &str = include_str!("../../../examples/changes/table/enlarge-one-leg.json");
const ROTATE_CHEST: &str = include_str!("../../../examples/changes/chest/rotate-chest.json");

const LEGS: [&str; 4] = ["leg-1", "leg-2", "leg-3", "leg-4"];

fn open(request: &str) -> Scene {
    let mut scene = Scene::default();
    scene.set_parts(request).expect("parts");
    scene
}

fn send(scene: &mut Scene, parts: &Value) -> ChangedParts {
    let request = json!({ "parts": parts }).to_string();
    scene.set_parts(&request).expect("parts")
}

fn transform(scene: &mut Scene, request: &Value) -> ChangedParts {
    let meshes: Vec<_> = scene.parts().iter().map(|part| part.mesh.clone()).collect();
    let changed = scene
        .transform_part(&request.to_string())
        .expect("transform");
    assert!(changed.parts.iter().all(|part| !part.mesh_changed));
    let mut pairs = meshes.iter().zip(scene.parts());
    assert!(pairs.all(|(mesh, part)| Arc::ptr_eq(mesh, &part.mesh)));
    changed
}

fn aliases(changed: &ChangedParts) -> Vec<&str> {
    changed.parts.iter().map(|part| &*part.alias).collect()
}

fn assert_near(actual: [f64; 3], expected: [f64; 3], what: &str) {
    let mut pairs = actual.iter().zip(expected);
    assert!(
        pairs.all(|(actual, expected)| (actual - expected).abs() < 1e-9),
        "{what}: {actual:?}, expected {expected:?}"
    );
}

/// Checks the limits of a part in the model, as `[min, max]` for each axis.
fn assert_limits(scene: &Scene, part: &str, expected: [[f64; 2]; 3]) {
    let bounds = scene.find(part).expect(part).bounds();
    assert_near(bounds.min, expected.map(|[min, _]| min), part);
    assert_near(bounds.max, expected.map(|[_, max]| max), part);
}

/// Checks that a part sees another one exactly as in a scene that was never transformed.
fn assert_same_layout(scene: &Scene, plain: &Scene, base: &str, part: &str) {
    let points = |scene: &Scene| -> Vec<[f64; 3]> {
        let frame = scene.find(base).expect(base).frame.clone();
        let part = scene.find(part).expect(part);
        part.model_points().map(|point| frame.undo(point)).collect()
    };
    let (actual, expected) = (points(scene), points(plain));
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.into_iter().zip(expected) {
        assert_near(actual, expected, part);
    }
}

fn lowest(scene: &Scene, part: &str) -> f64 {
    scene.find(part).expect(part).bounds().min[2]
}

#[test]
fn enlarging_one_leg_keeps_its_contact_with_the_tabletop() {
    let mut scene = open(TABLE);
    let changed = scene.transform_part(ENLARGE_ONE_LEG).expect("transform");
    assert_eq!(aliases(&changed), ["leg-1"]);
    // The numbers of the example in SPEC.md.
    assert_limits(
        &scene,
        "leg-1",
        [[-0.55, -0.475], [-0.3, -0.225], [-0.35, 0.7]],
    );
    assert_limits(
        &scene,
        "tabletop",
        [[-0.6, 0.6], [-0.35, 0.35], [0.7, 0.74]],
    );
    assert_limits(&scene, "leg-2", [[0.5, 0.55], [-0.3, -0.25], [0.0, 0.7]]);

    // The bigger leg keeps its size and its contact when the base changes.
    scene.set_parts(WIDER_TABLETOP).expect("change");
    assert_limits(
        &scene,
        "leg-1",
        [[-0.75, -0.675], [-0.3, -0.225], [-0.35, 0.7]],
    );
    let longer =
        json!([{ "part_id": "leg-1", "shape": { "op": "box", "size": [0.05, 0.05, 0.4] } }]);
    send(&mut scene, &longer);
    assert_limits(
        &scene,
        "leg-1",
        [[-0.75, -0.675], [-0.3, -0.225], [0.1, 0.7]],
    );
}

#[test]
fn enlarging_the_base_enlarges_the_table_on_the_floor() {
    let mut scene = open(TABLE);
    let changed = scene.transform_part(ENLARGE_TABLE).expect("transform");
    assert_eq!(
        aliases(&changed),
        ["tabletop", "leg-1", "leg-2", "leg-3", "leg-4"]
    );
    assert_limits(
        &scene,
        "tabletop",
        [[-0.9, 0.9], [-0.525, 0.525], [1.05, 1.11]],
    );
    assert_limits(
        &scene,
        "leg-1",
        [[-0.825, -0.75], [-0.45, -0.375], [0.0, 1.05]],
    );

    // The percentage is of the recipe, so the same one again changes nothing.
    let again = scene.transform_part(ENLARGE_TABLE).expect("transform");
    assert_eq!(aliases(&again), ["tabletop"]);
    transform(&mut scene, &json!({ "part_id": "tabletop", "scale": 100 }));
    for part in scene.parts().iter().map(|part| part.alias.clone()) {
        assert_same_layout(&scene, &open(TABLE), "tabletop", &part);
        assert_near(
            [lowest(&scene, &part); 3],
            [lowest(&open(TABLE), &part); 3],
            &part,
        );
    }
}

#[test]
fn turning_the_chest_turns_the_lid_and_the_latch() {
    let mut scene = open(CHEST);
    let changed = scene.transform_part(ROTATE_CHEST).expect("transform");
    assert_eq!(aliases(&changed), ["chest", "lid", "latch"]);
    let plain = open(CHEST);
    for part in ["lid", "latch"] {
        assert_same_layout(&scene, &plain, "chest", part);
        assert_eq!(
            scene.find(part).expect(part).frame.pose().rotation,
            [0.0, 0.0, 45.0]
        );
    }
    // The latch was at 0, -0.28 and turns around the center of the chest.
    let side = 0.28 / 2.0_f64.sqrt();
    let latch = scene.find("latch").expect("latch").frame.position;
    assert_near(latch, [side, -side, 0.44], "latch");
    assert_near(
        [lowest(&scene, "chest"), lowest(&scene, "lid"), 0.0],
        [0.0, 0.4, 0.0],
        "height",
    );
}

#[test]
fn a_new_recipe_keeps_a_turned_and_scaled_group_together() {
    let mut plain = open(CHEST);
    plain.set_parts(TALLER_CHEST).expect("change");

    // The result must be the same whether the recipe changes before or after.
    for order in ["change last", "change first", "scale first"] {
        let mut scene = open(CHEST);
        let turn = json!({ "part_id": "chest", "rotation": [0, 0, 45] });
        let grow = json!({ "part_id": "chest", "scale": 150 });
        let step = json!({ "part_id": "chest", "position": [3, 1, 0.3] });
        if order == "change first" {
            scene.set_parts(TALLER_CHEST).expect("change");
        }
        let steps = if order == "scale first" {
            [&grow, &turn]
        } else {
            [&turn, &grow]
        };
        for request in steps {
            transform(&mut scene, request);
        }
        if order == "change last" {
            transform(&mut scene, &step);
        }
        if order != "change first" {
            let changed = scene.set_parts(TALLER_CHEST).expect("change");
            assert_eq!(aliases(&changed), ["chest", "lid", "latch"]);
            let rebuilt: Vec<bool> = changed.parts.iter().map(|part| part.mesh_changed).collect();
            assert_eq!(rebuilt, [true, false, false]);
        }
        for part in ["chest", "lid", "latch"] {
            assert_same_layout(&scene, &plain, "chest", part);
        }
        assert_near([lowest(&scene, "chest"); 3], [0.0; 3], order);
        assert_near([lowest(&scene, "lid"); 3], [0.9; 3], order);
        let pose = scene.find("lid").expect("lid").frame.pose();
        assert_near([pose.scale; 3], [1.5; 3], order);
        assert_near(pose.rotation, [0.0, 0.0, 45.0], order);
    }
}

#[test]
fn a_scaled_table_stays_on_the_floor_with_a_new_tabletop() {
    let mut scene = open(TABLE);
    transform(
        &mut scene,
        &json!({ "part_id": "tabletop", "scale": 150, "rotation": [0, 0, 30] }),
    );
    scene.set_parts(WIDER_TABLETOP).expect("change");
    let mut plain = open(TABLE);
    plain.set_parts(WIDER_TABLETOP).expect("change");
    for leg in LEGS {
        assert_same_layout(&scene, &plain, "tabletop", leg);
        assert_near([lowest(&scene, leg); 3], [0.0; 3], leg);
    }
}

#[test]
fn moves_groups_inside_groups() {
    let mut scene = open(CHEST);
    // A handle on the lid makes three levels, and the latch is on another branch.
    let handle = json!([{
        "name": "Handle", "shape": { "op": "box", "size": [0.2, 0.05, 0.05] }, "place": { "on": "lid" }
    }]);
    send(&mut scene, &handle);
    transform(
        &mut scene,
        &json!({ "part_id": "chest", "rotation": [0, 0, 90], "scale": 200 }),
    );

    let before = scene.clone();
    let changed = transform(
        &mut scene,
        &json!({ "part_id": "lid", "rotation": [0, 0, 30], "scale": 50 }),
    );
    assert_eq!(aliases(&changed), ["lid", "latch", "handle"]);
    assert_eq!(scene.parts()[0].frame, before.parts()[0].frame);
    for part in ["latch", "handle"] {
        assert_same_layout(&scene, &before, "lid", part);
    }
    // Own values multiply and add with the ones of the chest.
    let pose = scene.find("handle").expect("handle").frame.pose();
    assert_near(pose.rotation, [0.0, 0.0, 120.0], "handle");
    assert_near([pose.scale; 3], [1.0; 3], "handle");
    // The lid still rests on the chest, which is 0.8 m high now.
    assert_near([lowest(&scene, "lid"); 3], [0.8; 3], "lid");

    let changed = transform(
        &mut scene,
        &json!({ "part_id": "chest", "position": [5, 5, 5] }),
    );
    assert_eq!(aliases(&changed), ["chest", "lid", "latch", "handle"]);
    assert_eq!(changed.parts[0].pose.position, [5.0, 5.0, 5.0]);

    scene.set_parts(TALLER_CHEST).expect("change");
    let chest = scene.find("chest").expect("chest").bounds();
    assert_near([lowest(&scene, "lid"); 3], [chest.max[2]; 3], "lid");
    assert_same_layout(&scene, &before, "lid", "handle");
}

#[test]
fn moving_a_follower_keeps_the_distance_when_the_base_changes() {
    let mut scene = open(CHEST);
    transform(
        &mut scene,
        &json!({ "part_id": "chest", "rotation": [0, 0, 90] }),
    );
    let changed = transform(
        &mut scene,
        &json!({ "part_id": "lid", "position": [0.3, 0, 0.45] }),
    );
    assert_eq!(aliases(&changed), ["lid", "latch"]);
    assert_eq!(changed.parts[0].pose.position, [0.3, 0.0, 0.45]);
    scene.set_parts(TALLER_CHEST).expect("change");
    let lid = scene.find("lid").expect("lid").frame.pose();
    assert_eq!(lid.position, [0.3, 0.0, 0.65]);

    // The same place again, as an agent may send it, keeps what was moved by hand.
    send(
        &mut scene,
        &json!([{ "part_id": "lid", "place": { "on": "chest" } }]),
    );
    assert_eq!(scene.find("lid").expect("lid").frame.pose(), lid);
    // Another place does not depend on where the part was.
    let side = json!({ "on": "chest", "align": { "x": "min" } });
    send(&mut scene, &json!([{ "part_id": "lid", "place": side }]));
    let mut fresh = open(CHEST);
    fresh.set_parts(TALLER_CHEST).expect("change");
    send(&mut fresh, &json!([{ "part_id": "lid", "place": side }]));
    assert_same_layout(&scene, &fresh, "chest", "lid");
}

#[test]
fn a_scaled_table_placed_again_scales_from_its_new_place() {
    let mut scene = open(TABLE);
    transform(&mut scene, &json!({ "part_id": "tabletop", "scale": 150 }));
    let higher = json!({ "on": "ground", "offset": [2, 0, 0.8] });
    send(
        &mut scene,
        &json!([{ "part_id": "tabletop", "place": higher }]),
    );
    // At 100 % the legs would end 0.1 m above the floor, and that point stays.
    assert_limits(
        &scene,
        "leg-1",
        [[1.175, 1.25], [-0.45, -0.375], [0.1, 1.15]],
    );
}

#[test]
fn turns_around_the_origin_of_the_recipe() {
    let mut scene = Scene::default();
    let post = json!({ "op": "box", "size": [1, 1, 1], "position": [2, 0, 0.5] });
    send(&mut scene, &json!([{ "name": "Post", "shape": post }]));
    transform(
        &mut scene,
        &json!({ "part_id": "post", "rotation": [0, 0, 90] }),
    );
    assert_limits(&scene, "post", [[-0.5, 0.5], [1.5, 2.5], [0.0, 1.0]]);
    // Scaling keeps the center of the bottom, although the origin is elsewhere.
    transform(&mut scene, &json!({ "part_id": "post", "scale": 200 }));
    assert_limits(&scene, "post", [[-1.0, 1.0], [1.0, 3.0], [0.0, 2.0]]);
    // Turning a scaled part does not move its origin either.
    let origin = scene.parts()[0].frame.position;
    transform(
        &mut scene,
        &json!({ "part_id": "post", "rotation": [0, 90, 0] }),
    );
    assert_near(scene.parts()[0].frame.position, origin, "origin");
    // With both, the position wins.
    let both = json!({ "part_id": "post", "position": [1, 2, 3], "scale": 50 });
    assert_eq!(
        transform(&mut scene, &both).parts[0].pose.position,
        [1.0, 2.0, 3.0]
    );
}

#[test]
fn a_tilted_group_keeps_its_lowest_height_when_scaled() {
    let mut scene = open(CHEST);
    transform(
        &mut scene,
        &json!({ "part_id": "chest", "rotation": [37, 20, 10] }),
    );
    let lowest_of_all = |scene: &Scene| {
        let parts = scene.parts().iter();
        parts
            .map(|part| part.bounds().min[2])
            .fold(f64::INFINITY, f64::min)
    };
    let before = lowest_of_all(&scene);
    transform(&mut scene, &json!({ "part_id": "chest", "scale": 300 }));
    assert_near([lowest_of_all(&scene); 3], [before; 3], "lowest point");
    for part in ["lid", "latch"] {
        assert_same_layout(&scene, &open(CHEST), "chest", part);
    }
}

#[test]
fn leaving_the_group_keeps_the_place_turn_and_size() {
    for deletes_the_base in [true, false] {
        let mut scene = open(CHEST);
        transform(
            &mut scene,
            &json!({ "part_id": "chest", "rotation": [20, 45, 70], "scale": 150 }),
        );
        transform(
            &mut scene,
            &json!({ "part_id": "lid", "rotation": [5, 0, 10], "scale": 80 }),
        );
        let before = scene.clone();
        if deletes_the_base {
            scene.delete_part("chest").expect("delete");
        } else {
            send(&mut scene, &json!([{ "part_id": "lid", "place": null }]));
        }
        // Another change places every part again.
        send(
            &mut scene,
            &json!([{ "name": "Other", "shape": { "op": "sphere", "radius": 1 } }]),
        );
        for part in ["lid", "latch"] {
            let old: Vec<_> = before.find(part).expect(part).model_points().collect();
            let new = scene.find(part).expect(part).model_points();
            for (new, old) in new.zip(old) {
                assert_near(new, old, part);
            }
        }
    }
}

#[test]
fn explains_what_is_wrong_with_a_transform() {
    let cases = [
        (json!([]), "must be an object, got []"),
        (json!({ "scale": 150 }), "part_id: missing field"),
        (json!({ "part_id": 5 }), "part_id: must be text, got 5"),
        (
            json!({ "part_id": "lid" }),
            "\"lid\": needs \"position\", \"rotation\" or \"scale\"",
        ),
        (
            json!({ "part_id": "lid", "size": 2 }),
            "\"lid\": size: unknown field, use only: part_id",
        ),
        (
            json!({ "part_id": "lid", "scale": 0 }),
            "\"lid\": scale: must be a number from 1 to 10000 %, got 0",
        ),
        (
            json!({ "part_id": "lid", "scale": [1, 1, 2] }),
            "\"lid\": scale: must be a number",
        ),
        (
            json!({ "part_id": "lid", "rotation": 45 }),
            "\"lid\": rotation: must be a list of 3 numbers, got 45",
        ),
        (
            json!({ "part_id": "lid", "position": [0, "a", 0] }),
            "\"lid\": position[1]: must be a number",
        ),
        (
            json!({ "part_id": "cover", "scale": 50 }),
            "\"cover\": there is no part \"cover\". The parts are: chest, lid, latch",
        ),
    ];
    for (request, problem) in cases {
        let mut scene = open(CHEST);
        let error = scene
            .transform_part(&request.to_string())
            .expect_err("error");
        let message = error.to_string();
        assert!(message.starts_with(problem), "{message}");
        assert!(message.ends_with("Nothing was changed"));
        let (before, after) = (open(CHEST), scene);
        let mut pairs = before.parts().iter().zip(after.parts());
        assert!(pairs.all(|(before, after)| before.frame == after.frame));
    }
}

/// Compares how big a part is and which way it looks, wherever it is.
fn assert_same_look(before: &Scene, after: &Scene, part: &str) {
    let look = |scene: &Scene| {
        let frame = scene.find(part).expect(part).frame.clone();
        (frame.rotation, frame.scale)
    };
    let ((old_turn, old_scale), (new_turn, new_scale)) = (look(before), look(after));
    for (old, new) in old_turn.into_iter().zip(new_turn) {
        assert_near(new, old, part);
    }
    assert_near([new_scale; 3], [old_scale; 3], part);
}

/// A chest at 150 % and 30 degrees, next to a crate at 200 % and tilted.
fn two_groups() -> Scene {
    let mut scene = open(CHEST);
    let crate_box = json!({ "op": "box", "size": [1, 1, 1] });
    let place = json!({ "on": "ground", "offset": [4, 0, 0] });
    send(
        &mut scene,
        &json!([{ "name": "Crate", "shape": crate_box, "place": place }]),
    );
    transform(
        &mut scene,
        &json!({ "part_id": "chest", "rotation": [0, 0, 30], "scale": 150 }),
    );
    transform(
        &mut scene,
        &json!({ "part_id": "crate", "rotation": [15, 0, -70], "scale": 200 }),
    );
    scene
}

#[test]
fn a_part_that_leaves_and_comes_back_is_as_before() {
    let mut scene = two_groups();
    let before = scene.clone();
    let steps = [
        json!([{ "part_id": "lid", "place": null }]),
        json!([{ "part_id": "lid", "place": { "on": "ground" } }]),
        json!([{ "part_id": "lid", "place": { "on": "crate" } }]),
        json!([{ "part_id": "lid", "place": { "on": "chest" } }]),
    ];
    for step in steps {
        send(&mut scene, &step);
        assert_same_look(&before, &scene, "lid");
        assert_same_look(&before, &scene, "latch");
        assert_same_layout(&scene, &before, "lid", "latch");
    }
    // Exactly 100 % and without a turn, not 225 % and 60 degrees.
    let lid = scene.find("lid").expect("lid");
    assert_eq!(
        (lid.adjustment.rotation, lid.adjustment.scale),
        ([0.0; 3], 1.0)
    );
    assert_same_layout(&scene, &before, "chest", "lid");
}

#[test]
fn a_part_with_own_values_keeps_them_after_coming_back() {
    let mut scene = two_groups();
    transform(
        &mut scene,
        &json!({ "part_id": "lid", "rotation": [0, 0, 10], "scale": 70 }),
    );
    // Upright, because a turn is around the origin and tilting would move the bottom.
    transform(
        &mut scene,
        &json!({ "part_id": "crate", "rotation": [0, 0, -70] }),
    );
    let before = scene.clone();
    send(
        &mut scene,
        &json!([{ "part_id": "lid", "place": { "on": "crate" } }]),
    );
    assert_same_look(&before, &scene, "lid");
    // On the crate, it touches the top with the center of its bottom.
    let crate_frame = &scene.find("crate").expect("crate").frame;
    let lid_frame = &scene.find("lid").expect("lid").frame;
    let (top, bottom) = (
        crate_frame.apply([0.0, 0.0, 0.5]),
        lid_frame.apply([0.0, 0.0, -0.05]),
    );
    assert_near(bottom, top, "contact");

    send(
        &mut scene,
        &json!([{ "part_id": "lid", "place": { "on": "chest" } }]),
    );
    let lid = scene.find("lid").expect("lid");
    assert_eq!(
        (lid.adjustment.rotation, lid.adjustment.scale),
        ([0.0, 0.0, 10.0], 0.7)
    );
    assert_same_layout(&scene, &before, "chest", "lid");
}

#[test]
fn changes_several_bases_in_one_request() {
    let mut scene = two_groups();
    let before = scene.clone();
    // The latch is listed first, although the lid, its new base's base, changes too.
    let swap = json!([
        { "part_id": "latch", "place": { "on": "chest" } },
        { "part_id": "chest", "place": { "on": "lid" } },
        { "part_id": "lid", "place": { "on": "crate" } }
    ]);
    send(&mut scene, &swap);
    for part in ["crate", "chest", "lid", "latch"] {
        assert_same_look(&before, &scene, part);
    }
}

#[test]
fn a_new_part_takes_the_size_and_turn_of_the_group() {
    let mut scene = two_groups();
    let small = json!({ "op": "box", "size": [0.1, 0.1, 0.1] });
    let parts = json!([
        { "name": "Handle", "shape": small, "place": { "on": "lid" } },
        // An old part that goes on a new one keeps its look.
        { "part_id": "crate", "place": { "on": "handle" } }
    ]);
    let before = scene.clone();
    send(&mut scene, &parts);
    let handle = scene.find("handle").expect("handle").frame.pose();
    assert_near(handle.rotation, [0.0, 0.0, 30.0], "handle");
    assert_near([handle.scale; 3], [1.5; 3], "handle");
    assert_same_look(&before, &scene, "crate");
}

#[test]
fn a_whole_table_keeps_its_size_when_it_leaves_a_group() {
    let mut scene = open(TABLE);
    let floor = json!({ "op": "box", "size": [4, 4, 0.1] });
    send(
        &mut scene,
        &json!([
            { "name": "Stage", "shape": floor, "place": { "on": "ground" } },
            { "part_id": "tabletop", "place": { "on": "stage", "offset": [0, 0, 0.7] } }
        ]),
    );
    transform(&mut scene, &json!({ "part_id": "stage", "scale": 150 }));
    let before = scene.clone();
    let place = json!({ "on": "ground", "offset": [0, 0, 0.7] });
    send(
        &mut scene,
        &json!([{ "part_id": "tabletop", "place": place }]),
    );
    for part in ["tabletop", "leg-1", "leg-4"] {
        assert_same_look(&before, &scene, part);
    }
    for leg in LEGS {
        assert_same_layout(&scene, &before, "tabletop", leg);
        assert_near([lowest(&scene, leg); 3], [0.0; 3], leg);
    }
}

#[test]
fn a_null_axis_keeps_its_exact_value() {
    let mut scene = open(CHEST);
    let turn = json!({ "part_id": "chest", "rotation": [10.123456789012, 0, 45] });
    let step = json!({ "part_id": "chest", "position": [0.536629832, 0, 0] });
    transform(&mut scene, &turn);
    transform(&mut scene, &step);
    let turn = json!({ "part_id": "chest", "rotation": [null, 5, null] });
    let step = json!({ "part_id": "chest", "position": [null, 2, null] });
    transform(&mut scene, &turn);
    transform(&mut scene, &step);
    let chest = scene.find("chest").expect("chest");
    assert_eq!(chest.adjustment.rotation, [10.123456789012, 5.0, 45.0]);
    assert_near(chest.frame.position, [0.536629832, 2.0, 0.0], "chest");
}

#[test]
fn a_preview_gives_the_same_poses_as_the_change_and_changes_nothing() {
    let mut scene = open(TABLE);
    for request in [
        ENLARGE_ONE_LEG,
        ENLARGE_TABLE,
        r#"{ "part_id": "tabletop", "rotation": [0, 0, 30], "position": [1, null, 2] }"#,
    ] {
        let before = scene.clone();
        let preview = scene.preview_transform(request).expect("preview");
        assert!(scene.is_like(&before));
        let changed = scene.transform_part(request).expect("transform");
        let poses: Vec<_> = changed
            .parts
            .iter()
            .map(|part| (part.part_id.clone(), part.pose))
            .collect();
        let previewed: Vec<_> = preview
            .into_iter()
            .map(|part| (part.part_id, part.pose))
            .collect();
        assert_eq!(previewed, poses);
    }
    assert!(
        scene
            .preview_transform(r#"{ "part_id": "nose", "scale": 50 }"#)
            .is_err()
    );
}

#[test]
fn tells_the_base_and_the_own_values_of_a_part() {
    let mut scene = open(CHEST);
    let id = |scene: &Scene, alias: &str| scene.find(alias).expect(alias).id.clone();
    let changed = scene.transform_part(ROTATE_CHEST).expect("transform");
    let [chest, lid, _] = &changed.parts[..] else {
        panic!("the three parts move");
    };
    assert_eq!((&chest.follows, chest.is_adjusted), (&None, true));
    assert_eq!(chest.own_rotation, [0.0, 0.0, 45.0]);
    assert_eq!((lid.own_rotation, lid.own_scale), ([0.0; 3], 1.0));
    assert_eq!(lid.follows, Some(id(&scene, "chest")));
    assert!(!lid.is_adjusted);

    // The lid looks the same without its base, but the turn is now its own.
    let changed = scene.delete_part("chest").expect("delete");
    let lid = &changed.parts[0];
    assert_eq!((&lid.alias[..], &lid.follows), ("lid", &None));
    assert_eq!(lid.own_rotation, [0.0, 0.0, 45.0]);
}
