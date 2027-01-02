use std::collections::HashMap;

use meshaix_scene::{ChangedParts, Edit, Scene, Work};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::arguments::clean_arguments;

/// What a tool answers to the model.
pub struct ToolResult {
    /// JSON.
    pub content: String,
    /// Why it did nothing, if it failed.
    pub problem: Option<String>,
}

impl ToolResult {
    fn done(content: &Value) -> Self {
        Self {
            content: content.to_string(),
            problem: None,
        }
    }

    fn failed(problem: String) -> Self {
        Self {
            content: json!({ "error": problem }).to_string(),
            problem: Some(problem),
        }
    }
}

/// Describes the tools in the format of OpenAI.
pub fn definitions() -> Value {
    let part_id = json!({ "type": "string", "description": "The ID or the alias of the part" });
    let three_numbers = json!({ "type": "array", "items": { "type": ["number", "null"] }, "minItems": 3, "maxItems": 3 });
    let share = json!({ "type": "number", "minimum": 0, "maximum": 1 });
    let color = json!({ "type": "string", "description": "As #rrggbb" });
    let material = json!({ "color": color, "metallic": share, "roughness": share });
    let describe = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "type": "function",
            "function": {
                "name": name,
                "description": description,
                "parameters": {
                    "type": "object", "properties": properties, "required": required,
                    "additionalProperties": false
                }
            }
        })
    };
    json!([
        describe(
            "get_scene",
            "Lists the parts of the open model, with their recipes, places, sizes and materials.",
            json!({}),
            &[]
        ),
        describe(
            "set_parts",
            "Creates parts, or changes the recipe, the place or the material of parts that exist. \
             If one part is wrong, nothing changes and the error says how to fix it.",
            json!({
                "parts": {
                    "type": "array",
                    "minItems": 1,
                    "items": {
                        "type": "object",
                        "properties": {
                            "part_id": {
                                "type": "string",
                                "description": "To change a part: its ID or alias"
                            },
                            "name": {
                                "type": "string",
                                "description": "To create a part: its visible name"
                            },
                            "shape": { "type": "object", "description": "The recipe" },
                            "same_as": {
                                "type": "string",
                                "description": "Instead of shape: the part whose recipe it uses"
                            },
                            "mirror": {
                                "type": "array",
                                "items": { "type": "string", "enum": ["x", "y", "z"] },
                                "description": "Only with same_as: reflects the copy"
                            },
                            "place": {
                                "type": ["object", "null"],
                                "description": "Where it goes. Null stops following its base"
                            },
                            "material": {
                                "type": "object",
                                "properties": material,
                                "additionalProperties": false,
                                "description": "What is not sent stays as it was"
                            }
                        },
                        "additionalProperties": false
                    }
                }
            }),
            &["parts"]
        ),
        describe(
            "set_material",
            "Changes only the color or the finish of a part. What is not sent stays as it was.",
            json!({
                "part_id": part_id,
                "color": color,
                "metallic": share,
                "roughness": share
            }),
            &["part_id"]
        ),
        describe(
            "transform_part",
            "Moves, turns or scales a part and the ones placed on it. Null keeps an axis.",
            json!({
                "part_id": part_id,
                "position": three_numbers,
                "rotation": three_numbers,
                "scale": { "type": "number", "description": "In percent. 100 is the size of the recipe" }
            }),
            &["part_id"]
        ),
        describe(
            "delete_part",
            "Deletes a part.",
            json!({ "part_id": part_id }),
            &["part_id"]
        )
    ])
}

/// Runs a tool and waits for its result. Only the ones in `definitions` exist.
pub async fn run_tool(work: &Work, name: &str, arguments: &str) -> ToolResult {
    let edit = match name {
        "get_scene" => return ToolResult::done(&describe_scene(&work.scene())),
        "set_parts" => Edit::SetParts,
        "set_material" => Edit::SetMaterial,
        "transform_part" => Edit::TransformPart,
        "delete_part" => Edit::DeletePart,
        _ => {
            return ToolResult::failed(format!(
                "there is no tool {name:?}. Use get_scene, set_parts, set_material, \
                 transform_part or delete_part"
            ));
        }
    };
    let (reply, outcome) = oneshot::channel();
    let arguments = clean_arguments(arguments).into_owned();
    work.edit(edit, arguments, move |result| {
        // Nobody waits if the request was dropped.
        let _ = reply.send(result);
    });
    match outcome.await {
        Ok(Ok(response)) if edit == Edit::SetMaterial => {
            ToolResult::done(&describe_materials(&response.changed))
        }
        Ok(Ok(response)) => ToolResult::done(&describe_changes(&response.changed)),
        Ok(Err(error)) => ToolResult::failed(error.to_string()),
        Err(_) => ToolResult::failed("the engine stopped".to_owned()),
    }
}

/// What the model needs to know about a change. The rest is only for the viewer.
fn describe_changes(changed: &ChangedParts) -> Value {
    let parts: Vec<Value> = changed
        .parts
        .iter()
        .map(|part| {
            let (size, bounds) = (part.extent.size, part.extent.bounds);
            json!({ "part_id": part.part_id, "alias": part.alias, "size": size, "bounds": bounds })
        })
        .collect();
    json!({
        "parts": parts,
        "followers": changed.followers,
        "model": changed.model,
        "warnings": changed.warnings,
        "warnings_left_out": changed.warnings_left_out
    })
}

/// A color changes no size and no warning, so they are not sent again.
fn describe_materials(changed: &ChangedParts) -> Value {
    let parts = changed.parts.iter();
    let parts: Vec<Value> = parts
        .map(|part| json!({ "alias": part.alias, "material": part.material }))
        .collect();
    json!({ "parts": parts })
}

/// Lists the parts in a few words, to send them with every request.
pub fn summarize_scene(scene: &Scene) -> Value {
    let parts = scene.parts().iter().map(|part| {
        let bounds = part.bounds();
        let size = [0, 1, 2].map(|axis| round(bounds.max[axis] - bounds.min[axis]));
        json!({ "part_id": part.id, "alias": part.alias, "name": part.name, "size": size })
    });
    parts.collect()
}

fn describe_scene(scene: &Scene) -> Value {
    let aliases: HashMap<&str, &str> = scene
        .parts()
        .iter()
        .map(|part| (&*part.id, &*part.alias))
        .collect();
    let saved = scene.to_saved();
    let parts: Vec<Value> = scene
        .parts()
        .iter()
        .zip(saved.shapes)
        .map(|(part, shape)| {
            let bounds = part.bounds();
            let [min, max] = [bounds.min, bounds.max].map(|point| point.map(round));
            let mut described = json!({
                "part_id": part.id,
                "alias": part.alias,
                "name": part.name,
                "visible": part.is_visible,
                "material": part.material,
                "bounds": { "min": min, "max": max },
                "rotation": part.adjustment.rotation.map(round),
                "scale": round(part.adjustment.scale * 100.0),
            });
            if let Some(original) = &shape.same_as {
                described["same_as"] = name_part(&aliases, original).into();
            }
            for (field, value) in [
                ("shape", shape.shape),
                ("mirror", shape.mirror),
                ("place", shape.place),
            ] {
                if let Some(value) = value {
                    described[field] = value;
                }
            }
            // The model knows the parts by their aliases, and the project by their IDs.
            if let Some(Value::String(base)) = described.pointer_mut("/place/to") {
                *base = name_part(&aliases, base);
            }
            described
        })
        .collect();
    json!({ "parts": parts })
}

fn name_part(aliases: &HashMap<&str, &str>, id: &str) -> String {
    aliases.get(id).copied().unwrap_or(id).to_owned()
}

/// Tenths of a millimeter, or of anything else, are enough to understand a model.
fn round(value: f64) -> f64 {
    (value * 1e4).round() / 1e4
}
