use meshaix_scene::{ChangedParts, Edit, ErrorCode, Scene};
use serde_json::{Value, json};

const CHEST: &str = include_str!("../../../examples/chest.json");

fn open() -> Scene {
    let mut scene = Scene::default();
    scene.set_parts(CHEST).expect("parts");
    scene
}

fn send(scene: &mut Scene, edit: Edit, request: &Value) -> ChangedParts {
    scene.edit(edit, &request.to_string()).expect("a change")
}

fn error(edit: Edit, request: &Value) -> (ErrorCode, String) {
    let error = open()
        .edit(edit, &request.to_string())
        .expect_err("it should fail");
    (error.code, error.to_string())
}

#[test]
fn renaming_changes_the_alias_and_keeps_the_rest() {
    let mut scene = open();
    let id = scene.find("lid").expect("lid").id.clone();
    let request = json!({ "part_id": "chest", "name": " Baúl viejo " });
    let changed = send(&mut scene, Edit::RenamePart, &request);
    assert_eq!(changed.parts.len(), 1);
    assert_eq!(changed.parts[0].name, "Baúl viejo");
    assert_eq!(changed.parts[0].alias, "baul-viejo");

    // The lid still follows the part, because it knows its ID.
    let request = json!({ "part_id": "baul-viejo", "position": [5, 0, 0] });
    send(&mut scene, Edit::TransformPart, &request);
    let lid = scene.find("lid").expect("lid");
    assert_eq!((lid.id.clone(), lid.frame.position[0].round()), (id, 5.0));
}

#[test]
fn a_name_whose_alias_is_taken_gets_a_number() {
    let mut scene = open();
    let request = json!({ "part_id": "chest", "name": "LID" });
    let changed = send(&mut scene, Edit::RenamePart, &request);
    assert_eq!(changed.parts[0].name, "LID");
    assert_eq!(changed.parts[0].alias, "lid-2");
    // Its own alias does not count as taken.
    let request = json!({ "part_id": "lid-2", "name": "Lid 2" });
    let changed = send(&mut scene, Edit::RenamePart, &request);
    assert_eq!(changed.parts[0].alias, "lid-2");
}

#[test]
fn placing_a_part_on_the_floor_moves_its_whole_group() {
    let mut scene = open();
    let gap = |scene: &Scene| {
        let height = |alias: &str| scene.find(alias).expect(alias).bounds().min[2];
        (height("chest"), height("lid") - height("chest"))
    };
    let (_, distance) = gap(&scene);
    let request = json!({ "part_id": "chest", "position": [0, 0, -2], "rotation": [20, 0, 0] });
    send(&mut scene, Edit::TransformPart, &request);
    let changed = send(&mut scene, Edit::PlaceOnFloor, &json!({ "part_id": "lid" }));
    assert_eq!(changed.model.bounds.min[2], 0.0);

    // Resetting removes the turn and the move, and the lid comes along.
    send(&mut scene, Edit::ResetPart, &json!({ "part_id": "chest" }));
    let (height, now) = gap(&scene);
    assert!(height.abs() < 1e-9 && (now - distance).abs() < 1e-9);
}

#[test]
fn material_and_visibility_change_only_what_was_sent() {
    let mut scene = open();
    let request = json!({ "part_id": "lid", "color": "#8A5A33", "metallic": 0.25 });
    let changed = send(&mut scene, Edit::SetMaterial, &request);
    assert_eq!(changed.parts.len(), 1);
    assert!(!changed.parts[0].mesh_changed);
    let request = json!({ "part_id": "lid", "roughness": 0.75 });
    send(&mut scene, Edit::SetMaterial, &request);
    let changed = send(
        &mut scene,
        Edit::SetVisibility,
        &json!({ "part_id": "lid", "visible": false }),
    );
    let part = serde_json::to_value(&changed.parts[0]).expect("json");
    let material = json!({ "color": "#8a5a33", "metallic": 0.25, "roughness": 0.75 });
    assert_eq!(part["material"], material);
    assert_eq!(part["visible"], false);
}

#[test]
fn deleting_the_last_part_leaves_an_empty_model() {
    let mut scene = open();
    while let Some(part) = scene.parts().first().map(|part| part.id.clone()) {
        let changed = send(&mut scene, Edit::DeletePart, &json!({ "part_id": part }));
        assert!(!changed.order.contains(&part));
        assert!(changed.model.size.iter().all(|size| size.is_finite()));
    }
}

#[test]
fn errors_have_a_code_and_say_how_to_fix_the_request() {
    let cases = [
        (
            Edit::DeletePart,
            json!({ "part_id": "nose" }),
            ErrorCode::UnknownPart,
            "\"nose\": there is no part \"nose\". The parts are: chest, lid",
        ),
        (
            Edit::RenamePart,
            json!({ "part_id": "lid", "name": "?" }),
            ErrorCode::InvalidName,
            "\"lid\": name: must have at least one letter or number",
        ),
        (
            Edit::RenamePart,
            json!({ "part_id": "lid" }),
            ErrorCode::InvalidRequest,
            "\"lid\": name: missing field. Example: {",
        ),
        (
            Edit::SetMaterial,
            json!({ "part_id": "lid", "color": "red" }),
            ErrorCode::InvalidRequest,
            "\"lid\": color: must be a color such as \"#8a5a33\", got \"red\"",
        ),
        (
            Edit::SetMaterial,
            json!({ "part_id": "lid", "roughness": 2 }),
            ErrorCode::InvalidRequest,
            "\"lid\": roughness: must be a number from 0 to 1",
        ),
        (
            Edit::SetMaterial,
            json!({ "part_id": "lid" }),
            ErrorCode::InvalidRequest,
            "\"lid\": needs \"color\", \"metallic\" or \"roughness\"",
        ),
        (
            Edit::SetVisibility,
            json!({ "part_id": "lid", "visible": "no" }),
            ErrorCode::InvalidRequest,
            "\"lid\": visible: must be true or false, got \"no\"",
        ),
        (
            Edit::ResetPart,
            json!({ "part_id": "lid", "scale": 2 }),
            ErrorCode::InvalidRequest,
            "\"lid\": scale: unknown field, use only: part_id",
        ),
        (
            Edit::SetParts,
            json!({ "parts": [{ "part_id": "lid", "shape": { "op": "box" } }] }),
            ErrorCode::InvalidShape,
            "parts[0] \"lid\": shape.size",
        ),
    ];
    for (edit, request, code, start) in cases {
        let (actual, message) = error(edit, &request);
        assert_eq!(actual, code, "{message}");
        assert!(message.starts_with(start), "{message}");
    }
}

#[test]
fn names_what_changed_but_not_what_only_followed() {
    let old = open();
    let mut scene = old.clone();
    assert!(scene.changes_since(&old).is_empty());
    let shape = json!({ "op": "box", "size": [2, 2, 2] });
    let request = json!({ "parts": [
        { "part_id": "chest", "shape": shape }, { "name": "Foot", "shape": shape }
    ] });
    let moved = send(&mut scene, Edit::SetParts, &request);
    assert!(moved.parts.iter().any(|part| part.alias == "lid"));
    let changes = scene.changes_since(&old);
    assert_eq!(changes.changed, ["Chest", "Foot"]);
    assert!(changes.deleted.is_empty());

    send(&mut scene, Edit::DeletePart, &json!({ "part_id": "chest" }));
    assert_eq!(scene.changes_since(&old).deleted, ["Chest"]);
}
