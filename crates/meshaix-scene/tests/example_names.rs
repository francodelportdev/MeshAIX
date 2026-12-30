use std::sync::mpsc::channel;
use std::time::Duration;

use meshaix_scene::{PartNames, Scene, SceneQueue};

const SPANISH: &str = include_str!("../../../examples/names/es.json");
const MODELS: [&str; 3] = [
    include_str!("../../../examples/treasure-chest.json"),
    include_str!("../../../examples/tavern-table.json"),
    include_str!("../../../examples/sword.json"),
];

fn open(queue: &SceneQueue, model: &str, names: PartNames) -> Scene {
    let (reply, outcome) = channel();
    queue.open_parts(model.to_owned(), names, move |result| {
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
