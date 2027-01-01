use std::fs;

use crate::common::{Folder, assert_same, open, save, scene_of};
use crate::dice::Dice;
use meshaix_scene::{Edit, Scene};
use serde_json::{Value, json};

const MODELS: [&str; 6] = [
    include_str!("../../../../examples/treasure-chest.json"),
    include_str!("../../../../examples/tavern-table.json"),
    include_str!("../../../../examples/sword.json"),
    include_str!("../../../../examples/table.json"),
    include_str!("../../../../examples/chest.json"),
    include_str!("../../../../examples/copies.json"),
];
const CHANGES_PER_MODEL: usize = 60;
/// Opening after every change would take minutes.
const CHANGES_PER_SAVE: usize = 5;

fn edit(scene: &mut Scene, edit: Edit, request: &Value) {
    scene.edit(edit, &request.to_string()).expect("a change");
}

#[test]
fn opens_the_same_model_that_was_saved() {
    let folder = Folder::new();
    for (index, model) in MODELS.iter().enumerate() {
        let scene = scene_of(model);
        let path = folder.file(&format!("model {index} ñ.meshaix"));
        save(&scene, &path);
        assert_same(&open(&path).expect("a project"), &scene, &index.to_string());
    }
}

#[test]
fn opens_an_empty_model() {
    let folder = Folder::new();
    let path = folder.file("empty.meshaix");
    save(&Scene::default(), &path);
    assert!(open(&path).expect("a project").parts().is_empty());
}

#[test]
fn opens_the_same_model_after_random_changes() {
    let folder = Folder::new();
    let path = folder.file("random.meshaix");
    for seed in 1..=12 {
        let mut dice = Dice(seed);
        let mut scene = scene_of(MODELS[dice.roll(MODELS.len())]);
        for step in 0..CHANGES_PER_MODEL {
            let (kind, request) = dice.edit(&scene, step);
            // Some changes are wrong on purpose, and those leave the model as it was.
            let _ = scene.edit(kind, &request.to_string());
            if step % CHANGES_PER_SAVE > 0 {
                continue;
            }
            save(&scene, &path);
            let what = format!("seed {seed}, step {step}, {kind:?} {request}");
            assert_same(&open(&path).expect(&what), &scene, &what);
        }
    }
}

#[test]
fn keeps_every_digit_of_a_number() {
    let folder = Folder::new();
    let path = folder.file("digits.meshaix");
    let mut dice = Dice(7);
    for _ in 0..300 {
        // Divisions fill every digit, where reading fast is not exact.
        let mut number = || dice.number(1.0, 9.0) / dice.number(3.0, 7.0);
        let size = [number(), number(), number()];
        let position = [number(), number(), number()];
        let rotation = [number(), number(), number()];
        let shape = json!({ "op": "box", "size": size });
        let mut scene =
            scene_of(&json!({ "parts": [{ "name": "Box", "shape": shape }] }).to_string());
        let request = json!({
            "part_id": "box", "position": position, "rotation": rotation, "scale": number() * 50.0,
        });
        edit(&mut scene, Edit::TransformPart, &request);
        save(&scene, &path);
        assert_same(&open(&path).expect("a project"), &scene, "digits");
    }
}

#[test]
fn keeps_names_materials_and_hidden_parts() {
    let folder = Folder::new();
    let path = folder.file("chest.meshaix");
    let mut scene = scene_of(MODELS[4]);
    let name = "Baúl \"viejo\" 🗝 \\ </script>\n箱";
    edit(
        &mut scene,
        Edit::RenamePart,
        &json!({ "part_id": "lid", "name": name }),
    );
    edit(
        &mut scene,
        Edit::RenamePart,
        &json!({ "part_id": "latch", "name": name }),
    );
    edit(
        &mut scene,
        Edit::SetVisibility,
        &json!({ "part_id": "chest", "visible": false }),
    );
    let material =
        json!({ "part_id": "chest", "color": "#8A5A33", "metallic": 0.1, "roughness": 1 });
    edit(&mut scene, Edit::SetMaterial, &material);
    save(&scene, &path);

    let opened = open(&path).expect("a project");
    let [chest, lid, latch] = opened.parts() else {
        panic!("another number of parts");
    };
    assert!(!chest.is_visible && lid.is_visible);
    assert_eq!(chest.material.color, "#8a5a33");
    assert_eq!((&*lid.name, &*latch.name), (name, name));
    assert_eq!(latch.alias, format!("{}-2", lid.alias));
    assert_same(&opened, &scene, "chest");
}

#[test]
fn keeps_what_a_copy_inherits_when_its_original_is_deleted() {
    let folder = Folder::new();
    let path = folder.file("copies.meshaix");
    let mut scene = scene_of(MODELS[5]);
    while let Some(first) = scene.parts().first().map(|part| part.id.clone()) {
        save(&scene, &path);
        assert_same(&open(&path).expect("a project"), &scene, &first);
        edit(&mut scene, Edit::DeletePart, &json!({ "part_id": first }));
    }
}

#[test]
fn gives_the_same_file_for_the_same_model() {
    let folder = Folder::new();
    let [first, second] = ["first.meshaix", "second.meshaix"].map(|name| folder.file(name));
    let scene = scene_of(MODELS[0]);
    save(&scene, &first);
    save(&open(&first).expect("a project"), &second);
    assert!(fs::read(first).expect("file") == fs::read(second).expect("file"));
}

/// Every later version of the app must open this file too.
#[test]
fn opens_a_file_of_version_1() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/version-1.meshaix"
    );
    let scene = open(path.as_ref()).expect("a project");
    let aliases: Vec<&str> = scene.parts().iter().map(|part| &*part.alias).collect();
    assert_eq!(aliases, ["chest", "old-lid", "latch"]);
    let lid = scene.find("old-lid").expect("lid");
    assert_eq!(lid.material.color, "#8a5a33");
    assert_eq!(lid.adjustment.rotation, [0.0, 0.0, 12.5]);
    assert!(!scene.find("latch").expect("latch").is_visible);
}
