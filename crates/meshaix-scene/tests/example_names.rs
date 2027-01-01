use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::time::Duration;

use meshaix_scene::{Material, OpenRequest, PartNames, Scene, SceneQueue};
use serde_json::{Value, json};

const SPANISH: &str = include_str!("../../../examples/names/es.json");
const MATERIALS: &str = include_str!("../../../examples/materials.json");
const MODELS: [&str; 3] = [
    include_str!("../../../examples/treasure-chest.json"),
    include_str!("../../../examples/tavern-table.json"),
    include_str!("../../../examples/sword.json"),
];

fn open(queue: &SceneQueue, model: &str, names: PartNames) -> Scene {
    let (reply, outcome) = channel();
    let request = OpenRequest {
        parts: model.to_owned(),
        names,
        ..Default::default()
    };
    queue.open(request, queue.checkpoint(), move |result| {
        reply.send(result).expect("reply");
    });
    let outcome = outcome.recv_timeout(Duration::from_secs(30));
    outcome.expect("an answer").expect("a model");
    queue.scene()
}

#[test]
fn opens_the_examples_in_spanish_without_changing_the_model() {
    let queue = SceneQueue::start().expect("queue");
    let spanish: PartNames = serde_json::from_str(SPANISH).expect("names");
    for model in MODELS {
        let original = open(&queue, model, PartNames::new());
        let translated = open(&queue, model, spanish.clone());
        assert_eq!(original.parts().len(), translated.parts().len());
        for (old, new) in original.parts().iter().zip(translated.parts()) {
            assert_eq!(Some(&new.name), spanish.get(&old.name));
            assert_eq!(new.bounds(), old.bounds(), "{}", new.name);
            assert_eq!(new.same_as.is_some(), old.same_as.is_some());
        }
    }
    let chest = open(&queue, MODELS[0], spanish);
    assert_eq!(
        chest.find("flejes-de-la-tapa").expect("alias").name,
        "Flejes de la tapa"
    );
}

#[test]
fn keeps_the_names_without_a_translation() {
    let queue = SceneQueue::start().expect("queue");
    let names = PartNames::from([("Lid".to_owned(), "Tapa".to_owned())]);
    let scene = open(&queue, MODELS[0], names);
    assert!(scene.find("tapa").is_some());
    assert!(scene.find("body").is_some());
}

#[test]
fn every_part_of_the_examples_has_a_material_in_any_language() {
    let file: Value = serde_json::from_str(MATERIALS).expect("materials");
    let queue = SceneQueue::start().expect("queue");
    let spanish: PartNames = serde_json::from_str(SPANISH).expect("names");
    let examples = ["treasure-chest", "tavern-table", "sword"];
    for (example, model) in examples.into_iter().zip(MODELS) {
        let names: HashMap<String, String> =
            serde_json::from_value(file["parts"][example].clone()).expect(example);
        let materials: Vec<Value> = names
            .iter()
            .map(|(part, name)| {
                let mut request = file["materials"][name].clone();
                request["part_id"] = json!(part);
                request
            })
            .collect();
        for names in [PartNames::new(), spanish.clone()] {
            let (reply, outcome) = channel();
            let request = OpenRequest {
                parts: model.to_owned(),
                materials: materials.clone(),
                names,
            };
            queue.open(request, queue.checkpoint(), move |result| {
                reply.send(result).expect("reply")
            });
            let outcome = outcome.recv_timeout(Duration::from_secs(30));
            let response = outcome.expect("an answer").expect("a model");
            assert!(!response.can_undo);
            for part in response.changed.parts {
                assert_ne!(part.material, Material::default(), "{}", part.alias);
            }
        }
    }
}
