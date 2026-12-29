use std::sync::Arc;

use meshaix_scene::{Scene, SetPartsResponse};
use serde_json::{Value, json};

const TABLE: &str = include_str!("../../../examples/table.json");
const WIDER_TABLETOP: &str = include_str!("../../../examples/changes/table/wider-tabletop.json");
const CHEST: &str = include_str!("../../../examples/chest.json");
const TALLER_CHEST: &str = include_str!("../../../examples/changes/chest/taller-chest.json");

fn cube(size: f64) -> Value {
    json!({ "op": "box", "size": [size, size, size] })
}

fn open(request: &str) -> Scene {
    let mut scene = Scene::default();
    scene.set_parts(request).expect("parts");
    scene
}

fn send(scene: &mut Scene, parts: &Value) -> SetPartsResponse {
    let request = json!({ "parts": parts }).to_string();
    scene.set_parts(&request).expect("parts")
}

fn error(scene: &mut Scene, parts: &Value) -> String {
    let before = scene.clone();
    let request = json!({ "parts": parts }).to_string();
    let message = scene.set_parts(&request).expect_err("error").to_string();
    assert_eq!(scene.parts().len(), before.parts().len());
    for (before, after) in before.parts().iter().zip(scene.parts()) {
        assert_eq!(
            (&before.place, before.position),
            (&after.place, after.position)
        );
    }
    message
}

/// Checks the limits of a part in the model, as `[min, max]` for each axis.
fn assert_limits(scene: &Scene, part: &str, expected: [[f64; 2]; 3]) {
    let bounds = scene.find(part).expect(part).bounds();
    for (axis, [min, max]) in expected.into_iter().enumerate() {
        let actual = [bounds.min[axis], bounds.max[axis]];
        assert!(
            (actual[0] - min).abs() < 1e-9 && (actual[1] - max).abs() < 1e-9,
            "{part}, axis {axis}: {actual:?}, expected {:?}",
            [min, max]
        );
    }
}

fn position(scene: &Scene, part: &str) -> [f64; 3] {
    scene.find(part).expect(part).position
}

fn changes(response: &SetPartsResponse) -> Vec<(&str, bool)> {
    let parts = response.parts.iter();
    parts
        .map(|part| (&*part.alias, part.mesh_changed))
        .collect()
}

#[test]
fn widening_the_tabletop_moves_the_legs() {
    let mut scene = open(TABLE);
    assert_limits(
        &scene,
        "tabletop",
        [[-0.6, 0.6], [-0.35, 0.35], [0.7, 0.74]],
    );
    assert_limits(&scene, "leg-1", [[-0.55, -0.5], [-0.3, -0.25], [0.0, 0.7]]);
    assert_limits(&scene, "leg-4", [[0.5, 0.55], [0.25, 0.3], [0.0, 0.7]]);

    let before = scene.clone();
    let response = scene.set_parts(WIDER_TABLETOP).expect("change");
    assert_eq!(
        changes(&response),
        [
            ("tabletop", true),
            ("leg-1", false),
            ("leg-2", false),
            ("leg-3", false),
            ("leg-4", false)
        ]
    );
    assert_eq!(response.parts[1].position, position(&scene, "leg-1"));
    assert_limits(
        &scene,
        "tabletop",
        [[-0.8, 0.8], [-0.35, 0.35], [0.7, 0.74]],
    );
    assert_limits(&scene, "leg-1", [[-0.75, -0.7], [-0.3, -0.25], [0.0, 0.7]]);
    assert_limits(&scene, "leg-4", [[0.7, 0.75], [0.25, 0.3], [0.0, 0.7]]);
    for (before, after) in before.parts().iter().zip(scene.parts()).skip(1) {
        assert!(Arc::ptr_eq(&before.mesh, &after.mesh));
    }
}

#[test]
fn a_taller_chest_raises_the_lid_and_the_latch() {
    let mut scene = open(CHEST);
    assert_limits(&scene, "lid", [[-0.42, 0.42], [-0.27, 0.27], [0.4, 0.5]]);
    assert_limits(
        &scene,
        "latch",
        [[-0.04, 0.04], [-0.29, -0.27], [0.38, 0.5]],
    );

    let response = scene.set_parts(TALLER_CHEST).expect("change");
    assert_eq!(
        changes(&response),
        [("chest", true), ("lid", false), ("latch", false)]
    );
    assert_limits(&scene, "chest", [[-0.4, 0.4], [-0.25, 0.25], [0.0, 0.6]]);
    assert_limits(&scene, "lid", [[-0.42, 0.42], [-0.27, 0.27], [0.6, 0.7]]);
    assert_limits(
        &scene,
        "latch",
        [[-0.04, 0.04], [-0.29, -0.27], [0.58, 0.7]],
    );
}

#[test]
fn a_change_that_moves_nothing_reports_only_the_part() {
    let mut scene = open(TABLE);
    let thicker =
        json!([{ "part_id": "tabletop", "shape": { "op": "box", "size": [1.2, 0.7, 0.12] } }]);
    assert_eq!(changes(&send(&mut scene, &thicker)), [("tabletop", true)]);
}

#[test]
fn lines_up_every_side() {
    // The base goes from 0 to 2 on every axis, and the part measures 1 off center.
    let base = json!({ "op": "box", "size": [2, 2, 2], "position": [1, 1, 1] });
    let part = json!({ "op": "box", "size": [1, 1, 1], "position": [5, 5, 5] });
    let cases = [
        ("min", 0.0),
        ("center", 0.5),
        ("max", 1.0),
        ("before", -1.0),
        ("after", 2.0),
    ];
    for (side, min) in cases {
        for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
            let mut scene = Scene::default();
            let align = json!({ name: side });
            send(
                &mut scene,
                &json!([
                    { "name": "Base", "shape": base },
                    { "name": "Part", "shape": part, "place": { "to": "base", "align": align } }
                ]),
            );
            // The other axes are centered on the base.
            let mut expected = [[0.5, 1.5]; 3];
            expected[axis] = [min, min + 1.0];
            assert_limits(&scene, "part", expected);
        }
    }
}

#[test]
fn rests_on_a_part_or_the_ground() {
    let mut scene = Scene::default();
    let moved = json!({ "op": "box", "size": [1, 1, 1], "position": [5, 5, 5] });
    send(
        &mut scene,
        &json!([
            { "name": "Base", "shape": moved },
            { "name": "Centered", "shape": cube(1.0), "place": { "on": "base" } },
            { "name": "Edge", "shape": cube(0.5), "place": {
                "on": "base", "align": { "x": "min", "y": "after" }, "offset": [0.1, 0, -0.1]
            } },
            { "name": "Floor", "shape": moved, "place": { "on": "ground" } },
            { "name": "Below", "shape": moved, "place": { "to": "ground", "align": { "z": "before" } } }
        ]),
    );
    assert_limits(&scene, "centered", [[4.5, 5.5], [4.5, 5.5], [5.5, 6.5]]);
    assert_limits(&scene, "edge", [[4.6, 5.1], [5.5, 6.0], [5.4, 5.9]]);
    assert_limits(&scene, "floor", [[-0.5, 0.5], [-0.5, 0.5], [0.0, 1.0]]);
    assert_limits(&scene, "below", [[-0.5, 0.5], [-0.5, 0.5], [-1.0, 0.0]]);
}

#[test]
fn centers_the_axes_without_align() {
    // Far from the origin, 2 x 4 x 6 m, and centered at 100, -50, 23.
    let base = json!({ "op": "box", "size": [2, 4, 6], "position": [100, -50, 23] });
    let recipes = [
        json!({ "op": "box", "size": [1, 1, 1] }),
        json!({ "op": "box", "size": [1, 1, 1], "position": [-7, 8, 9] }),
    ];
    for recipe in recipes {
        let mut scene = Scene::default();
        send(
            &mut scene,
            &json!([
                { "name": "Base", "shape": base },
                { "name": "Part", "shape": recipe, "place": { "to": "base" } }
            ]),
        );
        let center = [[99.5, 100.5], [-50.5, -49.5], [22.5, 23.5]];
        assert_limits(&scene, "part", center);

        let side = json!({ "to": "base", "align": { "x": "after" }, "offset": [0, 0.5, -1] });
        send(&mut scene, &json!([{ "part_id": "part", "place": side }]));
        let beside = [[101.0, 102.0], [-50.0, -49.0], [21.5, 22.5]];
        assert_limits(&scene, "part", beside);

        // The same place gives the same result from any earlier position.
        send(
            &mut scene,
            &json!([{ "part_id": "part", "place": { "on": "ground" } }]),
        );
        send(&mut scene, &json!([{ "part_id": "part", "place": side }]));
        assert_limits(&scene, "part", beside);

        let moved = json!({ "op": "box", "size": [2, 4, 6], "position": [200, 0, 0] });
        send(&mut scene, &json!([{ "part_id": "base", "shape": moved }]));
        assert_limits(&scene, "part", [[201.0, 202.0], [0.0, 1.0], [-1.5, -0.5]]);
    }
}

#[test]
fn follows_a_long_chain_in_any_order() {
    let count = 200;
    // Every box rests on the next one of the list, and the last one on the ground.
    let parts: Vec<Value> = (0..count)
        .map(|index| {
            let base = if index == count - 1 {
                "ground".to_owned()
            } else {
                format!("box-{}", index + 1)
            };
            json!({ "name": format!("Box {index}"), "shape": cube(0.1), "place": { "on": base } })
        })
        .collect();
    let mut scene = Scene::default();
    send(&mut scene, &json!(parts));
    assert_limits(
        &scene,
        "box-0",
        [[-0.05, 0.05], [-0.05, 0.05], [19.9, 20.0]],
    );

    let last = format!("box-{}", count - 1);
    let response = send(
        &mut scene,
        &json!([{ "part_id": last, "shape": cube(1.1) }]),
    );
    assert_eq!(response.parts.len(), count);
    assert_eq!(
        response
            .parts
            .iter()
            .filter(|part| part.mesh_changed)
            .count(),
        1
    );
    assert_limits(
        &scene,
        "box-0",
        [[-0.05, 0.05], [-0.05, 0.05], [20.9, 21.0]],
    );
    // Whole nanometers, without the rounding errors of 200 sums.
    assert_eq!(position(&scene, "box-0"), [0.0, 0.0, 20.95]);
}

#[test]
fn rejects_circles() {
    let mut scene = open(CHEST);
    let place = |part: &str, base: &str| json!({ "part_id": part, "place": { "on": base } });
    let hint =
        "Place one of them on \"ground\" or on a part outside the circle. Nothing was changed";
    assert_eq!(
        error(&mut scene, &json!([place("chest", "latch")])),
        format!(
            "parts[0] \"chest\": place: the parts follow each other in a circle: \
             chest -> latch -> lid -> chest. {hint}"
        )
    );
    assert!(error(&mut scene, &json!([place("lid", "lid")])).contains("circle: lid -> lid."));

    // The first part only leads to the circle, so the error names the second.
    let new = json!([
        { "name": "A", "shape": cube(1.0), "place": { "on": "b" } },
        { "name": "B", "shape": cube(1.0), "place": { "on": "c" } },
        { "name": "C", "shape": cube(1.0), "place": { "to": "b" } }
    ]);
    let message = error(&mut scene, &new);
    assert!(message.starts_with("parts[1] \"B\": place: "), "{message}");
    assert!(message.contains("circle: b -> c -> b."), "{message}");

    // Both changes together are fine, although the first one alone is not.
    send(
        &mut scene,
        &json!([place("chest", "latch"), place("lid", "ground")]),
    );
    assert_limits(&scene, "lid", [[-0.42, 0.42], [-0.27, 0.27], [0.0, 0.1]]);
}

#[test]
fn lists_the_aliases_when_the_base_does_not_exist() {
    let mut scene = open(CHEST);
    for field in ["on", "to"] {
        let handle = json!([
            { "name": "Handle", "shape": cube(0.1), "place": { field: "cover" } }
        ]);
        assert_eq!(
            error(&mut scene, &handle),
            format!(
                "parts[0] \"Handle\": place.{field}: there is no part \"cover\". \
                 The parts are: chest, lid, latch, handle. For the floor, use \"ground\". \
                 Nothing was changed"
            )
        );
    }
}

#[test]
fn deleting_the_base_leaves_the_parts_in_place() {
    let mut scene = open(CHEST);
    let (lid, latch) = (position(&scene, "lid"), position(&scene, "latch"));
    scene.delete_part("chest").expect("delete");
    assert!(scene.find("chest").is_none());
    assert_eq!(
        (position(&scene, "lid"), position(&scene, "latch")),
        (lid, latch)
    );
    assert!(scene.find("lid").expect("lid").place.is_none());

    // The latch still follows the lid.
    let up = json!([{ "part_id": "lid", "place": { "on": "ground", "offset": [0, 0, 1] } }]);
    assert_eq!(
        changes(&send(&mut scene, &up)),
        [("lid", false), ("latch", false)]
    );
    assert_limits(
        &scene,
        "latch",
        [[-0.04, 0.04], [-0.29, -0.27], [0.98, 1.1]],
    );

    // A new part with the same name is not the old base.
    send(
        &mut scene,
        &json!([{ "name": "Chest", "shape": cube(3.0) }]),
    );
    assert_limits(&scene, "lid", [[-0.42, 0.42], [-0.27, 0.27], [1.0, 1.1]]);
    let message = scene.delete_part("cover").expect_err("error").to_string();
    assert_eq!(
        message,
        "\"cover\": there is no part \"cover\". The parts are: lid, latch, chest. Nothing was changed"
    );
}

#[test]
fn removing_the_relation_leaves_the_part_in_place() {
    let mut scene = open(CHEST);
    let lid = position(&scene, "lid");
    let id = scene.find("lid").expect("lid").id.clone();
    send(&mut scene, &json!([{ "part_id": id, "place": null }]));
    assert_eq!(position(&scene, "lid"), lid);
    let response = scene.set_parts(TALLER_CHEST).expect("change");
    assert_eq!(changes(&response), [("chest", true)]);
    assert_eq!(position(&scene, "lid"), lid);
}

#[test]
fn a_new_shape_keeps_the_relation() {
    let mut scene = open(CHEST);
    let thick = json!([{ "part_id": "lid", "shape": { "op": "box", "size": [0.84, 0.54, 0.2] } }]);
    assert_eq!(
        changes(&send(&mut scene, &thick)),
        [("lid", true), ("latch", false)]
    );
    assert_limits(&scene, "lid", [[-0.42, 0.42], [-0.27, 0.27], [0.4, 0.6]]);
}

#[test]
fn uses_the_limits_of_a_rotated_recipe() {
    let mut scene = Scene::default();
    let tilted = json!({ "op": "box", "size": [1, 1, 1], "rotation": [0, 45, 0] });
    send(
        &mut scene,
        &json!([
            { "name": "Base", "shape": tilted, "place": { "on": "ground" } },
            { "name": "Top", "shape": cube(1.0), "place": { "on": "base" } }
        ]),
    );
    let height = 2.0_f64.sqrt();
    assert_limits(
        &scene,
        "top",
        [[-0.5, 0.5], [-0.5, 0.5], [height, height + 1.0]],
    );
}

#[test]
fn explains_what_is_wrong_with_a_place() {
    let cases = [
        (json!(3), "place: must be an object or null, got 3"),
        (json!({}), "place: needs \"on\" or \"to\""),
        (json!({ "on": "lid", "to": "lid" }), "place: has both"),
        (json!({ "on": 5 }), "place.on: must be text, got 5"),
        (
            json!({ "on": "lid", "side": 1 }),
            "place.side: unknown field, use only: on, to, align, offset",
        ),
        (
            json!({ "on": "lid", "align": { "z": "max" } }),
            "place.align.z: cannot go with \"on\"",
        ),
        (
            json!({ "to": "lid", "align": "x" }),
            "place.align: must be an object",
        ),
        (
            json!({ "to": "lid", "align": { "w": "min" } }),
            "place.align.w: unknown axis",
        ),
        (
            json!({ "to": "lid", "align": { "x": "left" } }),
            "place.align.x: must be \"min\"",
        ),
        (
            json!({ "to": "lid", "offset": [1, 2] }),
            "place.offset: must be a list of 3 numbers",
        ),
        (
            json!({ "to": "lid", "offset": [0, "a", 0] }),
            "place.offset[1]: must be a number",
        ),
    ];
    for (place, problem) in cases {
        let message = error(
            &mut open(CHEST),
            &json!([{ "part_id": "latch", "place": place }]),
        );
        assert!(
            message.starts_with(&format!("parts[0] \"latch\": {problem}")),
            "{message}"
        );
    }
    let message = error(&mut open(CHEST), &json!([{ "part_id": "lid" }]));
    assert!(
        message.contains("needs \"shape\", \"place\" or both"),
        "{message}"
    );
}
