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
    pub texts: Texts,
    /// The model to change. Without one, it starts from nothing.
    pub start: Option<Example>,
}

/// The same request in each language.
pub struct Texts {
    es: &'static str,
    en: &'static str,
}

/// The language of the requests, and of the names of the parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Spanish,
    English,
}

impl Texts {
    pub fn get(&self, language: Language) -> &'static str {
        match language {
            Language::Spanish => self.es,
            Language::English => self.en,
        }
    }
}

/// A model of the Examples menu.
pub struct Example {
    /// As in the list of materials.
    name: &'static str,
    parts: &'static str,
}

const fn create(id: &'static str, texts: Texts) -> Request {
    Request {
        id,
        texts,
        start: None,
    }
}

pub const REQUESTS: [Request; 13] = [
    create(
        "chest",
        Texts {
            es: "Hazme un cofre con tapa",
            en: "Make me a chest with a lid",
        },
    ),
    create(
        "table",
        Texts {
            es: "Hazme una mesa de madera con cuatro patas",
            en: "Make me a wooden table with four legs",
        },
    ),
    create(
        "sword",
        Texts {
            es: "Hazme una espada medieval",
            en: "Make me a medieval sword",
        },
    ),
    create(
        "barrel",
        Texts {
            es: "Hazme un barril con aros de metal",
            en: "Make me a barrel with metal hoops",
        },
    ),
    create(
        "lantern",
        Texts {
            es: "Hazme un farol para colgar",
            en: "Make me a hanging lantern",
        },
    ),
    create(
        "shield",
        Texts {
            es: "Hazme un escudo redondo",
            en: "Make me a round shield",
        },
    ),
    create(
        "bell",
        Texts {
            es: "Hazme una campana dorada",
            en: "Make me a golden bell",
        },
    ),
    create(
        "cart",
        Texts {
            es: "Hazme una carreta de dos ruedas",
            en: "Make me a cart with two wheels",
        },
    ),
    create(
        "house",
        Texts {
            es: "Hazme una casa pequeña con techo a dos aguas",
            en: "Make me a small house with a gable roof",
        },
    ),
    create(
        "boat",
        Texts {
            es: "Hazme un barco con una vela",
            en: "Make me a boat with one sail",
        },
    ),
    Request {
        id: "edit-chest",
        texts: Texts {
            es: "haz la tapa más alta",
            en: "make the lid taller",
        },
        start: Some(Example {
            name: "treasure-chest",
            parts: include_str!("../../../../../examples/treasure-chest.json"),
        }),
    },
    Request {
        id: "edit-table",
        texts: Texts {
            es: "ponle seis patas",
            en: "give it six legs",
        },
        start: Some(Example {
            name: "tavern-table",
            parts: include_str!("../../../../../examples/tavern-table.json"),
        }),
    },
    Request {
        id: "edit-sword",
        texts: Texts {
            es: "haz la guarda de hierro",
            en: "make the guard out of iron",
        },
        start: Some(Example {
            name: "sword",
            parts: include_str!("../../../../../examples/sword.json"),
        }),
    },
];

/// Opens an example as the app does in that language.
pub async fn open_example(
    queue: &SceneQueue,
    example: &Example,
    language: Language,
) -> Result<(), Box<dyn Error>> {
    let request = OpenRequest {
        parts: example.parts.to_owned(),
        materials: read_materials(example.name)?,
        names: match language {
            Language::Spanish => serde_json::from_str(SPANISH_NAMES)?,
            Language::English => HashMap::new(),
        },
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
