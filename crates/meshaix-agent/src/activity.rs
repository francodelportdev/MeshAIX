use meshaix_scene::Scene;
use serde::Serialize;
use serde_json::Deserializer;

/// What the agent is doing, for the interface to say it in plain words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Activity {
    pub kind: ActivityKind,
    /// The visible name of the part, if it is already known.
    pub part: Option<String>,
}

/// The kinds of work of the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Thinking,
    /// Only text, for the user.
    Writing,
    /// The server is busy, so the same is going to be asked again.
    Retrying,
    Looking,
    Building,
    Changing,
    Painting,
    Moving,
    Deleting,
}

impl Activity {
    pub(crate) fn new(kind: ActivityKind) -> Self {
        Self { kind, part: None }
    }

    /// Reads it from a tool, even if its arguments are still being written.
    pub(crate) fn of_tool(tool: &str, arguments: &str, scene: &Scene) -> Self {
        let new = find_last(arguments, "\"name\"");
        let existing = find_last(arguments, "\"part_id\"");
        let is_new = new.as_ref().map(|found| found.0) > existing.as_ref().map(|found| found.0);
        let kind = match tool {
            "get_scene" => ActivityKind::Looking,
            "set_parts" if is_new || existing.is_none() => ActivityKind::Building,
            "set_parts" => ActivityKind::Changing,
            "set_material" => ActivityKind::Painting,
            "transform_part" => ActivityKind::Moving,
            "delete_part" => ActivityKind::Deleting,
            _ => ActivityKind::Thinking,
        };
        let part = if is_new {
            new.map(|(_, name)| name)
        } else {
            existing.and_then(|(_, reference)| name_part(&reference, scene))
        };
        Self { kind, part }
    }
}

/// Finds the last whole text with that name, and where it is.
fn find_last(arguments: &str, key: &str) -> Option<(usize, String)> {
    let (before, after) = arguments.rsplit_once(key)?;
    let value = after.trim_start().strip_prefix(':')?;
    let text = Deserializer::from_str(value)
        .into_iter::<String>()
        .next()?
        .ok()?;
    Some((before.len(), text))
}

fn name_part(reference: &str, scene: &Scene) -> Option<String> {
    if let Some(part) = scene.find(reference) {
        return Some(part.name.clone());
    }
    if reference.starts_with("part_") {
        return None;
    }
    // It may be in the same answer, which has not run yet. The alias comes from its name.
    let words = reference.replace('-', " ");
    let mut letters = words.chars();
    let first = letters.next()?;
    Some(first.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(tool: &str, arguments: &str) -> (ActivityKind, Option<String>) {
        let mut scene = Scene::default();
        scene
            .set_parts(r#"{"parts":[{"name":"Tapa Grande","shape":{"op":"box","size":[1,1,1]}}]}"#)
            .expect("parts");
        let Activity { kind, part } = Activity::of_tool(tool, arguments, &scene);
        (kind, part)
    }

    #[test]
    fn names_the_part_that_is_being_written() {
        let part = |name: &str| Some(name.to_owned());
        let parts = r#"{"parts":[{"name":"Base","shape":{}},{"name": "Rueda \"1\"","sha"#;
        assert_eq!(
            read("set_parts", parts),
            (ActivityKind::Building, part("Rueda \"1\""))
        );
        assert_eq!(
            read("set_parts", r#"{"parts":[{"name":"Ba"#),
            (ActivityKind::Building, None)
        );
        let change = r#"{"parts":[{"name":"Base"},{"part_id":"tapa-grande","#;
        assert_eq!(
            read("set_parts", change),
            (ActivityKind::Changing, part("Tapa Grande"))
        );
        assert_eq!(
            read("set_material", r#"{"part_id":"left-side"}"#),
            (ActivityKind::Painting, part("Left side"))
        );
        assert_eq!(
            read("delete_part", r#"{"part_id":"part_gone"}"#),
            (ActivityKind::Deleting, None)
        );
        assert_eq!(read("get_scene", ""), (ActivityKind::Looking, None));
    }
}
