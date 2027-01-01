use std::fs;
use std::io::{Cursor, Write};

use crate::common::{Folder, open, save, scene_of};
use crate::dice::Dice;
use meshaix_geometry::Cancellation;
use meshaix_project::{ProjectError, VERSION, open_project, save_project};
use meshaix_scene::Scene;
use serde_json::{Value, json};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const CHEST: &str = include_str!("../../../../examples/chest.json");
const COPIES: &str = include_str!("../../../../examples/copies.json");

fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .expect("entry");
        writer.write_all(bytes).expect("bytes");
    }
    writer.finish().expect("zip").into_inner()
}

fn open_bytes(bytes: &[u8]) -> Result<Scene, ProjectError> {
    let folder = Folder::new();
    let path = folder.file("broken.meshaix");
    fs::write(&path, bytes).expect("file");
    open(&path)
}

fn bytes_of(scene: &Scene) -> Vec<u8> {
    let folder = Folder::new();
    let path = folder.file("whole.meshaix");
    save(scene, &path);
    fs::read(path).expect("file")
}

/// The two texts of a project, to change them.
fn texts_of(scene: &Scene) -> (Value, Value) {
    let saved = scene.to_saved().expect("saved");
    (
        json!({ "version": VERSION, "parts": json!(saved.parts) }),
        json!({ "parts": json!(saved.shapes) }),
    )
}

fn open_texts(project: &Value, model: &Value) -> Result<Scene, ProjectError> {
    open_bytes(&pack(&[
        ("project.json", project.to_string().as_bytes()),
        ("model.json", model.to_string().as_bytes()),
    ]))
}

fn problem_of(result: Result<Scene, ProjectError>, what: &str) -> String {
    match result {
        Ok(_) => panic!("{what}: it opened"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn rejects_a_file_cut_at_any_point() {
    let bytes = bytes_of(&scene_of(CHEST));
    for length in 0..bytes.len() {
        let error = open_bytes(&bytes[..length]).expect_err("a cut file");
        let is_clear = matches!(error, ProjectError::Damaged(_))
            || (length < 4 && matches!(error, ProjectError::NotAProject));
        assert!(is_clear, "{length}: {error:?}");
    }
}

#[test]
fn never_opens_another_model_when_bytes_change() {
    let scene = scene_of(CHEST);
    let bytes = bytes_of(&scene);
    let mut dice = Dice(3);
    let mut rejected = 0;
    for round in 0..4_000 {
        let mut broken = bytes.clone();
        for _ in 0..=dice.roll(3) {
            let place = dice.roll(broken.len());
            broken[place] = u8::try_from(dice.roll(256)).expect("a byte");
        }
        // Some bytes do not matter, such as the dates.
        match open_bytes(&broken) {
            Ok(opened) => assert_eq!(opened.to_saved(), scene.to_saved(), "round {round}"),
            Err(_) => rejected += 1,
        }
    }
    assert!(rejected > 3_000, "only {rejected} were rejected");
}

#[test]
fn rejects_what_is_not_a_project() {
    let other_zip = pack(&[("word/document.xml", b"<xml/>")]);
    for bytes in [
        &b""[..],
        b"hello",
        b"{\"parts\":[]}",
        b"\x89PNG\r\n",
        &other_zip,
    ] {
        let error = open_bytes(bytes).expect_err("another file");
        assert!(matches!(error, ProjectError::NotAProject), "{error:?}");
    }
    let folder = Folder::new();
    let error = open(&folder.file("")).expect_err("a folder");
    assert!(matches!(error, ProjectError::NotAProject), "{error:?}");
    let error = open(&folder.file("missing.meshaix")).expect_err("nothing");
    assert!(matches!(error, ProjectError::Read(_)), "{error:?}");
}

#[test]
fn explains_that_a_newer_version_needs_an_update() {
    // A newer version may have files and fields that this app does not know.
    let project = json!({ "version": VERSION + 1, "bones": [], "parts": "elsewhere" });
    let bytes = pack(&[
        ("project.json", project.to_string().as_bytes()),
        ("assets/textures/wood.png", b"image"),
    ]);
    let error = open_bytes(&bytes).expect_err("a newer version");
    assert!(
        matches!(error, ProjectError::NewerVersion { found, supported }
            if found == VERSION + 1 && supported == VERSION),
        "{error:?}"
    );
    assert!(error.to_string().contains("Update MeshAIX"));
}

#[test]
fn rejects_other_files_inside_also_with_paths_that_leave() {
    let (project, model) = texts_of(&scene_of(CHEST));
    let (project, model) = (project.to_string(), model.to_string());
    for name in [
        "../../.bashrc",
        "/etc/passwd",
        "..\\evil.dll",
        "C:\\evil.dll",
        "assets/../../evil",
        "./model.json",
        "MODEL.JSON",
        "notes.txt",
        "cache/",
    ] {
        let bytes = pack(&[
            ("project.json", project.as_bytes()),
            ("model.json", model.as_bytes()),
            (name, b""),
        ]);
        let folder = Folder::new();
        let path = folder.file("evil.meshaix");
        fs::write(&path, bytes).expect("file");
        let problem = problem_of(open(&path), name);
        assert!(
            problem.contains("does not belong inside"),
            "{name}: {problem}"
        );
        assert_eq!(folder.names(), ["evil.meshaix"], "{name}: wrote a file");
    }
}

#[test]
fn rejects_files_with_the_same_name_inside() {
    let (project, model) = texts_of(&scene_of(CHEST));
    let bytes = pack(&[
        ("project.json", project.to_string().as_bytes()),
        ("model.json", model.to_string().as_bytes()),
        ("nodel.json", b"{\"parts\":[]}"),
    ]);
    let twice: Vec<u8> = {
        let mut bytes = bytes;
        while let Some(at) = bytes.windows(10).position(|name| name == b"nodel.json") {
            bytes[at] = b'm';
        }
        bytes
    };
    let problem = problem_of(open_bytes(&twice), "twice");
    assert!(problem.contains("same name"), "{problem}");
}

#[test]
fn stops_before_a_small_file_fills_the_memory() {
    let (project, _) = texts_of(&scene_of(CHEST));
    let bomb = vec![b' '; 200 * 1024 * 1024];
    let bytes = pack(&[
        ("project.json", project.to_string().as_bytes()),
        ("model.json", &bomb),
    ]);
    assert!(bytes.len() < 1024 * 1024);
    let error = open_bytes(&bytes).expect_err("a bomb");
    assert!(matches!(error, ProjectError::TooLarge(_)), "{error:?}");

    let folder = Folder::new();
    let path = folder.file("huge.meshaix");
    let file = fs::File::create(&path).expect("file");
    file.set_len(64 * 1024 * 1024 + 1).expect("size");
    let error = open(&path).expect_err("a huge file");
    assert!(matches!(error, ProjectError::TooLarge(_)), "{error:?}");
}

#[test]
fn rejects_too_many_parts_and_triangles() {
    let part = json!({ "op": "box", "size": [1, 1, 1] });
    let parts: Vec<Value> = (0..2_001)
        .map(|index| json!({ "name": format!("Box {index}"), "shape": part }))
        .collect();
    let mut scene = Scene::default();
    // One request each would be slow, and the checks of overlaps stop on their own.
    scene
        .set_parts(&json!({ "parts": parts }).to_string())
        .expect("parts");
    let folder = Folder::new();
    let error = save_project(&scene, &folder.file("many.meshaix")).expect_err("too many");
    assert!(error.to_string().contains("2001 parts"), "{error}");
    assert!(folder.names().is_empty());

    let ball = json!({ "op": "sphere", "radius": 1, "segments": 128 });
    let (mut project, mut model) = texts_of(&scene_of(
        &json!({ "parts": [{ "name": "Ball", "shape": ball }] }).to_string(),
    ));
    let id = project["parts"][0]["id"].clone();
    for index in 0..400 {
        let copy = format!("part_{index:08}");
        let mut part = project["parts"][0].clone();
        part["id"] = json!(copy);
        part["alias"] = json!(copy.replace('_', "-"));
        project["parts"].as_array_mut().expect("parts").push(part);
        let shapes = model["parts"].as_array_mut().expect("shapes");
        shapes.push(json!({ "id": copy, "same_as": id, "mirror": ["x"] }));
    }
    let error = open_texts(&project, &model).expect_err("too many triangles");
    assert!(error.to_string().contains("triangles or more"), "{error}");
}

#[test]
fn stops_when_it_is_cancelled() {
    let folder = Folder::new();
    let path = folder.file("chest.meshaix");
    save(&scene_of(CHEST), &path);
    let cancellation = Cancellation::default();
    cancellation.cancel();
    let error = open_project(&path, &cancellation).expect_err("cancelled");
    assert!(matches!(error, ProjectError::Cancelled), "{error:?}");
}

#[test]
fn explains_what_is_wrong_in_an_altered_project() {
    let scene = scene_of(CHEST);
    let [chest, lid] = [0, 1].map(|index| scene.parts()[index].id.clone());
    let looped = json!({ "to": lid });
    let cases = [
        ("project", "/version", json!(0), "version 0"),
        ("project", "/version", json!("1"), "expected u64"),
        ("project", "/parts/0/id", json!("chest"), "is not an ID"),
        (
            "project",
            "/parts/0/id",
            json!(lid),
            "two parts have this ID",
        ),
        (
            "project",
            "/parts/0/id",
            json!("part_00000000"),
            "do not match",
        ),
        (
            "project",
            "/parts/0/name",
            json!(" "),
            "at least one letter",
        ),
        ("project", "/parts/0/alias", json!("lid"), "has the alias"),
        (
            "project",
            "/parts/0/alias",
            json!("ground"),
            "is not an alias",
        ),
        ("project", "/parts/0/alias", json!("a_b"), "is not an alias"),
        ("project", "/parts/0/visible", json!(1), "boolean"),
        ("project", "/parts/0/material/color", json!("red"), "color"),
        (
            "project",
            "/parts/0/material/metallic",
            json!(2),
            "metallic",
        ),
        ("project", "/parts/0/material", json!({}), "needs \"color\""),
        ("project", "/parts/0/transform/scale", json!(0), "not valid"),
        (
            "project",
            "/parts/0/transform/scale",
            json!(-1),
            "not valid",
        ),
        (
            "project",
            "/parts/0/transform/shift",
            json!([1e300, 0, 0]),
            "not valid",
        ),
        (
            "project",
            "/parts/0/transform/shift",
            json!([1, 2]),
            "length 2",
        ),
        (
            "project",
            "/parts/0/transform/rotation",
            json!([null, 0, 0]),
            "f64",
        ),
        ("project", "/parts", json!([]), "do not match"),
        ("model", "/parts/0/shape", json!({ "op": "melt" }), "shape"),
        ("model", "/parts/0/shape/size", json!([0, 1, 1]), "size"),
        ("model", "/parts/0/shape", Value::Null, "needs either"),
        ("model", "/parts/1/place", looped, "depends on itself"),
        (
            "model",
            "/parts/1/place",
            json!({ "to": "part_00000000" }),
            "no part",
        ),
        (
            "model",
            "/parts/1/place",
            json!({ "to": "chest" }),
            "no part",
        ),
        (
            "model",
            "/parts/1/place/offset",
            json!([1e9, 0, 0]),
            "offset",
        ),
        (
            "model",
            "/parts/1",
            json!({ "id": lid, "same_as": lid }),
            "depends on itself",
        ),
        (
            "model",
            "/parts/1",
            json!({ "id": lid, "same_as": "lid" }),
            "no part",
        ),
        (
            "model",
            "/parts/1",
            json!({ "id": lid, "same_as": chest, "mirror": "w" }),
            "mirror",
        ),
        (
            "model",
            "/parts/1",
            json!({ "id": lid, "same_as": chest, "x": 1 }),
            "unknown field",
        ),
    ];
    for (file, place, value, expected) in cases {
        let what = format!("{file} {place} = {value}");
        let (mut project, mut model) = texts_of(&scene);
        let text = if file == "project" {
            &mut project
        } else {
            &mut model
        };
        *text.pointer_mut(place).expect(&what) = value;
        let result = open_texts(&project, &model);
        assert!(
            matches!(result, Err(ProjectError::Invalid(_))),
            "{what}: {result:?}"
        );
        let problem = problem_of(result, &what);
        assert!(problem.contains(expected), "{what}: {problem}");
    }
}

/// Changes a random value for another kind of value, deep inside.
fn alter(value: &mut Value, dice: &mut Dice) {
    let inner: Vec<&mut Value> = match value {
        Value::Array(items) => items.iter_mut().collect(),
        Value::Object(fields) => fields.values_mut().collect(),
        _ => Vec::new(),
    };
    if !inner.is_empty() && dice.roll(8) > 0 {
        let chosen = dice.roll(inner.len());
        alter(inner.into_iter().nth(chosen).expect("a value"), dice);
        return;
    }
    let others = [
        Value::Null,
        json!(true),
        json!(-1),
        json!(0),
        json!(1e18),
        json!(1e308),
        json!(u64::MAX),
        json!(""),
        json!("x"),
        json!("ground"),
        json!("part_00000000"),
        json!([]),
        json!([0, 0, 0]),
        json!([1e30, -1e30, 0.5]),
        json!({}),
        json!({ "op": "sphere", "radius": 0.5 }),
    ];
    *value = others[dice.roll(others.len())].clone();
}

#[test]
fn survives_random_changes_inside_the_texts() {
    let scene = scene_of(COPIES);
    let (project, model) = texts_of(&scene);
    let mut dice = Dice(11);
    let mut rejected = 0;
    for round in 0..3_000 {
        let (mut project, mut model) = (project.clone(), model.clone());
        let text = if round % 2 == 0 {
            &mut project
        } else {
            &mut model
        };
        alter(text, &mut dice);
        let Ok(opened) = open_texts(&project, &model) else {
            rejected += 1;
            continue;
        };
        // What does open has to be a model like any other.
        bytes_of(&opened);
    }
    assert!(
        (1_000..3_000).contains(&rejected),
        "{rejected} were rejected"
    );
}
