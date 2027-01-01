use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use meshaix_geometry::{Cancellation, encode_maix};
use meshaix_project::{ProjectError, read_project, save_project};
use meshaix_scene::{Edit, ErrorCode, Scene};
use serde_json::{Value, json};

/// A folder that is deleted at the end of the test.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("meshaix-test-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).expect("folder");
        Self(path)
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.0).expect("folder");
        let mut names: Vec<String> = entries
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .into_string()
                    .expect("name")
            })
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("folder");
    }
}

pub fn open(path: &Path) -> Result<Scene, ProjectError> {
    let (saved, _) = read_project(path)?;
    Scene::from_saved(&saved, &Cancellation::default(), &|_| {}).map_err(|error| match error.code {
        ErrorCode::TooLarge => ProjectError::TooLarge(error.problem),
        _ => ProjectError::Invalid(error.problem),
    })
}

pub fn save(scene: &Scene, path: &Path) {
    save_project(&scene.to_saved(), path, None).expect("save");
}

pub fn scene_of(parts: &str) -> Scene {
    let mut scene = Scene::default();
    scene.set_parts(parts).expect("parts");
    scene
}

/// Fails unless both models are the same in everything, bit by bit.
pub fn assert_same(actual: &Scene, expected: &Scene, what: &str) {
    assert_eq!(actual.to_saved(), expected.to_saved(), "{what}");
    assert_eq!(actual.parts().len(), expected.parts().len(), "{what}");
    for (part, other) in actual.parts().iter().zip(expected.parts()) {
        let what = format!("{what}, {}", other.alias);
        // The text of a number also tells 0 from -0.
        assert_eq!(
            format!("{:?} {:?}", part.frame, part.adjustment),
            format!("{:?} {:?}", other.frame, other.adjustment),
            "{what}"
        );
        assert_eq!(part.recipe, other.recipe, "{what}");
        assert_eq!(part.mirror, other.mirror, "{what}");
        assert_eq!(part.solid, other.solid, "{what}");
        assert_eq!(part.recipe_bounds, other.recipe_bounds, "{what}");
        let bytes = [&part.mesh, &other.mesh].map(|mesh| encode_maix(mesh).expect("mesh"));
        assert!(bytes[0] == bytes[1], "{what}: another mesh");
    }
    let sharing = |scene: &Scene| -> Vec<Option<usize>> {
        let ids: Vec<u64> = scene.parts().iter().map(|part| part.mesh_id).collect();
        ids.iter()
            .map(|id| ids.iter().position(|other| other == id))
            .collect()
    };
    assert_eq!(sharing(actual), sharing(expected), "{what}: shared meshes");
    assert_eq!(
        next_answer(actual),
        next_answer(expected),
        "{what}: next change"
    );
}

/// What the engine answers to the same change, with the sizes and warnings of the whole model.
fn next_answer(scene: &Scene) -> Option<Value> {
    let part = scene.parts().last()?;
    let request = json!({ "part_id": part.id, "position": [0.5, null, 0.25], "scale": 130 });
    let changed = scene
        .clone()
        .edit(Edit::TransformPart, &request.to_string());
    let mut answer = json!(changed.expect("a change"));
    for part in answer["parts"].as_array_mut().expect("parts") {
        // Each time a mesh is built, it gets another number.
        part["mesh_id"].take();
    }
    Some(answer)
}
