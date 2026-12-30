use std::sync::Arc;

use meshaix_scene::{ChangedParts, Part, Scene};
use serde_json::{Value, json};

/// A shape without symmetry, from the origin to 0.4, 0.2 and 0.1 m.
fn wedge(width: f64) -> Value {
    json!({
        "op": "extrude",
        "profile": [[0, 0], [width, 0], [0, 0.2]],
        "height": 0.1,
        "position": [0, 0, 0.05]
    })
}

fn set(scene: &mut Scene, parts: &Value) -> ChangedParts {
    let request = json!({ "parts": parts }).to_string();
    scene.set_parts(&request).expect("parts")
}

fn error(scene: &mut Scene, parts: &Value) -> String {
    let request = json!({ "parts": parts }).to_string();
    scene
        .set_parts(&request)
        .expect_err("it should fail")
        .to_string()
}

fn part<'a>(scene: &'a Scene, alias: &str) -> &'a Part {
    scene.find(alias).expect(alias)
}

fn limits(scene: &Scene, alias: &str) -> [[f64; 3]; 2] {
    let bounds = part(scene, alias).bounds();
    [bounds.min, bounds.max]
}

/// A wedge, a copy of it and a copy of the copy, both reflected along X.
fn chain() -> Scene {
    let mut scene = Scene::default();
    set(
        &mut scene,
        &json!([
            { "name": "Second", "same_as": "first", "mirror": "x" },
            { "name": "Third", "same_as": "second", "mirror": ["x", "y"] },
            { "name": "First", "shape": wedge(0.4) }
        ]),
    );
    scene
}

#[test]
fn copies_share_the_mesh_and_reflect_the_shape() {
    let scene = chain();
    let first = part(&scene, "first");
    for alias in ["second", "third"] {
        let copy = part(&scene, alias);
        assert!(Arc::ptr_eq(&copy.mesh, &first.mesh));
        assert_eq!(copy.mesh_id, first.mesh_id);
        assert_eq!(copy.recipe, first.recipe);
        assert!((copy.solid.volume() - first.solid.volume()).abs() < 1e-12);
    }
    assert_eq!(limits(&scene, "first"), [[0.0; 3], [0.4, 0.2, 0.1]]);
    assert_eq!(
        limits(&scene, "second"),
        [[-0.4, 0.0, 0.0], [0.0, 0.2, 0.1]]
    );
    // X is reflected twice, so only Y stays reflected.
    assert_eq!(limits(&scene, "third"), [[0.0, -0.2, 0.0], [0.4, 0.0, 0.1]]);
}

#[test]
fn changing_the_original_changes_every_copy() {
    let mut scene = chain();
    let changed = set(
        &mut scene,
        &json!([{ "part_id": "first", "shape": wedge(0.6) }]),
    );
    let aliases: Vec<&str> = changed.parts.iter().map(|part| &*part.alias).collect();
    assert_eq!(aliases, ["first", "second", "third"]);
    assert!(changed.parts.iter().all(|part| part.mesh_changed));
    let mesh_id = changed.parts[0].mesh_id;
    assert!(changed.parts.iter().all(|part| part.mesh_id == mesh_id));
    assert_eq!(limits(&scene, "second")[0][0], -0.6);
    assert_eq!(limits(&scene, "third")[1][0], 0.6);
}

#[test]
fn placing_a_copy_keeps_its_mesh() {
    let mut scene = chain();
    let changed = set(
        &mut scene,
        &json!([{ "part_id": "second", "place": { "on": "first" } }]),
    );
    assert_eq!(changed.parts.len(), 1);
    assert!(!changed.parts[0].mesh_changed);
    assert!(part(&scene, "second").same_as.is_some());
    assert_eq!(limits(&scene, "second")[0], [0.0, 0.0, 0.1]);
}

#[test]
fn an_own_shape_stops_copying() {
    let mut scene = chain();
    set(
        &mut scene,
        &json!([{ "part_id": "second", "shape": wedge(1.0) }]),
    );
    assert!(part(&scene, "second").same_as.is_none());
    assert_eq!(limits(&scene, "second")[1][0], 1.0);
    assert_eq!(limits(&scene, "first")[1][0], 0.4);
    // The third one copies the second, not the first.
    assert_eq!(limits(&scene, "third")[0][0], -1.0);
}

#[test]
fn an_existing_part_can_become_a_copy() {
    let mut scene = chain();
    set(
        &mut scene,
        &json!([{ "name": "Other", "shape": wedge(1.0) }]),
    );
    let changed = set(
        &mut scene,
        &json!([{ "part_id": "other", "same_as": "first" }]),
    );
    assert!(changed.parts[0].mesh_changed);
    assert_eq!(changed.parts[0].mesh_id, part(&scene, "first").mesh_id);
}

#[test]
fn copies_keep_the_recipe_when_the_original_is_deleted() {
    for deleted in ["first", "second"] {
        let mut scene = chain();
        let kept: Vec<&str> = ["first", "second", "third"]
            .into_iter()
            .filter(|alias| *alias != deleted)
            .collect();
        let before: Vec<_> = kept.iter().map(|alias| limits(&scene, alias)).collect();
        scene.delete_part(deleted).expect("delete");
        let after: Vec<_> = kept.iter().map(|alias| limits(&scene, alias)).collect();
        assert_eq!(before, after);

        // A new recipe keeps every part reflected as it was.
        let original = kept[0];
        assert!(part(&scene, original).same_as.is_none());
        set(
            &mut scene,
            &json!([{ "part_id": original, "shape": wedge(0.6) }]),
        );
        for (alias, [min, max]) in kept.iter().zip(before) {
            let wider = [min, max].map(|[x, y, z]| [x * 1.5, y, z]);
            for (actual, expected) in limits(&scene, alias)
                .iter()
                .flatten()
                .zip(wider.iter().flatten())
            {
                assert!(
                    (actual - expected).abs() < 1e-9,
                    "{alias}: {actual}, {expected}"
                );
            }
        }
    }
}

#[test]
fn reports_the_parts_that_follow_a_new_size() {
    let mut scene = Scene::default();
    let cube = |size: f64| json!({ "op": "box", "size": [size, size, size] });
    set(
        &mut scene,
        &json!([
            { "name": "Body", "shape": cube(1.0), "place": { "on": "ground" } },
            { "name": "Lid", "shape": cube(0.5), "place": { "on": "body" } },
            { "name": "Knob", "shape": cube(0.1), "place": { "on": "lid" } },
            { "name": "Twin", "same_as": "body", "place": { "to": "body", "align": { "x": "after" } } },
            { "name": "Other", "shape": cube(1.0) }
        ]),
    );
    let changed = set(
        &mut scene,
        &json!([{ "part_id": "body", "shape": cube(2.0) }]),
    );
    let followers: Vec<_> = changed
        .followers
        .iter()
        .map(|part| (&*part.alias, &*part.follows, part.size))
        .collect();
    assert_eq!(
        followers,
        [("lid", "body", [0.5; 3]), ("knob", "lid", [0.1; 3])]
    );

    let with_lid = json!([
        { "part_id": "body", "shape": cube(1.0) },
        { "part_id": "lid", "shape": cube(1.0) }
    ]);
    let changed = set(&mut scene, &with_lid);
    assert_eq!(changed.followers.len(), 1);
    assert_eq!(changed.followers[0].alias, "knob");

    let same_size = json!([{ "part_id": "body", "shape": cube(1.0) }]);
    assert!(set(&mut scene, &same_size).followers.is_empty());
}

#[test]
fn explains_wrong_copies() {
    let mut scene = chain();
    for (parts, problem) in [
        (json!([{ "name": "A", "same_as": "nothing" }]), "same_as: "),
        (
            json!([{ "name": "A", "same_as": "first", "shape": wedge(1.0) }]),
            "both \"shape\" and \"same_as\"",
        ),
        (
            json!([{ "name": "A", "shape": wedge(1.0), "mirror": "x" }]),
            "only works together with \"same_as\"",
        ),
        (
            json!([{ "name": "A", "same_as": "first", "mirror": "w" }]),
            "must be \"x\", \"y\", \"z\" or a list",
        ),
        (
            json!([{ "name": "A", "same_as": "first", "mirror": ["x", "x"] }]),
            "twice",
        ),
        (
            json!([{ "part_id": "first", "same_as": "third" }]),
            "copy each other in a circle: first -> third -> second -> first",
        ),
        (json!([{ "name": "A", "same_as": "a" }]), "circle: a -> a"),
    ] {
        let message = error(&mut scene, &parts);
        assert!(message.contains(problem), "{message}");
        assert_eq!(scene.parts().len(), 3);
    }
}
