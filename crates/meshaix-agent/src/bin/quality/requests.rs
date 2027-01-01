use std::collections::HashMap;
use std::error::Error;

use meshaix_scene::{OpenRequest, SceneQueue};
use serde_json::{Map, Value};
use tokio::sync::oneshot;

const MATERIALS: &str = include_str!("../../../../../examples/materials.json");
const SPANISH_NAMES: &str = include_str!("../../../../../examples/names/es.json");

/// A request of SPEC.md. They never change, so the results can be compared.
pub struct Request {
    /// Also the name of its files.
    pub id: &'static str,
    pub text: &'static str,
    /// The model to change. Without one, it starts from nothing.
    pub start: Option<Example>,
}

/// A model of the Examples menu.
pub struct Example {
    /// As in the list of materials.
    name: &'static str,
    parts: &'static str,
}

const fn create(id: &'static str, text: &'static str) -> Request {
    Request {
        id,
        text,
        start: None,
    }
}

pub const REQUESTS: [Request; 13] = [
    create("chest", "Haceme un cofre con tapa"),
    create("table", "Haceme una mesa de madera con cuatro patas"),
    create("sword", "Haceme una espada medieval"),
    create("barrel", "Haceme un barril con aros de metal"),
    create("lantern", "Haceme un farol para colgar"),
    create("shield", "Haceme un escudo redondo"),
    create("bell", "Haceme una campana dorada"),
    create("cart", "Haceme una carreta de dos ruedas"),
    create("house", "Haceme una casa chica con techo a dos aguas"),
    create("boat", "Haceme un barco con una vela"),
    Request {
        id: "edit-chest",
        text: "hacé la tapa más alta",
        start: Some(Example {
            name: "treasure-chest",
            parts: include_str!("../../../../../examples/treasure-chest.json"),
        }),
    },
    Request {
        id: "edit-table",
        text: "ponele seis patas",
        start: Some(Example {
            name: "tavern-table",
            parts: include_str!("../../../../../examples/tavern-table.json"),
        }),
    },
    Request {
        id: "edit-sword",
        text: "hacé la guarda de hierro",
        start: Some(Example {
            name: "sword",
            parts: include_str!("../../../../../examples/sword.json"),
        }),
    },
];

/// Opens an example as the app does in Spanish, the language of the requests.
pub async fn open_example(queue: &SceneQueue, example: &Example) -> Result<(), Box<dyn Error>> {
    let request = OpenRequest {
        parts: example.parts.to_owned(),
        materials: read_materials(example.name)?,
        names: serde_json::from_str(SPANISH_NAMES)?,
    };
    let (reply, outcome) = oneshot::channel();
    queue.open(request, queue.checkpoint(), move |result| {
        // Nobody waits if the command was stopped.
        let _ = reply.send(result);
    });
    outcome.await??;
    Ok(())
}

fn read_materials(example: &str) -> Result<Vec<Value>, Box<dyn Error>> {
    let file: Value = serde_json::from_str(MATERIALS)?;
    let parts: HashMap<String, String> = serde_json::from_value(file["parts"][example].clone())?;
    parts
        .into_iter()
        .map(|(part, material)| {
            let mut request: Map<String, Value> =
                serde_json::from_value(file["materials"][&material].clone())?;
            request.insert("part_id".to_owned(), part.into());
            Ok(Value::Object(request))
        })
        .collect()
}
