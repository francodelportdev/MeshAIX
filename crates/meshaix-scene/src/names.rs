use std::collections::HashMap;

use serde_json::Value;

use crate::alias::alias_of;

/// The visible names of an example in another language, by the names in its file.
pub type PartNames = HashMap<String, String>;

/// Renames the new parts of a request, and the references between them.
///
/// A name without a translation stays as it is.
pub fn translate_names(request: &mut Value, names: &PartNames) {
    // A name without an alias is rejected later, when the request is read.
    let aliases: HashMap<String, String> = names
        .iter()
        .filter_map(|(old, new)| Some((alias_of(old).ok()?, alias_of(new).ok()?)))
        .collect();
    let Some(parts) = request.get_mut("parts").and_then(Value::as_array_mut) else {
        return;
    };
    for part in parts {
        replace(part.get_mut("name"), names);
        replace(part.get_mut("same_as"), &aliases);
        let Some(place) = part.get_mut("place") else {
            continue;
        };
        for field in ["on", "to"] {
            replace(place.get_mut(field), &aliases);
        }
    }
}

fn replace(text: Option<&mut Value>, translations: &HashMap<String, String>) {
    let Some(Value::String(text)) = text else {
        return;
    };
    if let Some(translation) = translations.get(text.as_str()) {
        text.clone_from(translation);
    }
}
