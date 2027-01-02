use std::borrow::Cow;

use serde_json::{Deserializer, Value};

/// No tool has a field with this name.
const WRAPPER: &str = "arguments";

/// Removes what some models add around the arguments of a tool, if there is no doubt of what they
/// meant. Otherwise they stay as they are, and the tool explains what is wrong.
pub fn clean_arguments(text: &str) -> Cow<'_, str> {
    let Some((object, value)) = read_object(text) else {
        return text.into();
    };
    let wrapped = value.as_object().filter(|fields| fields.len() == 1);
    match wrapped.and_then(|fields| fields.get(WRAPPER)) {
        None => object.into(),
        Some(Value::String(inner)) => match read_object(inner) {
            Some((inner, _)) => inner.to_owned().into(),
            None => object.into(),
        },
        Some(inner @ Value::Object(_)) => inner.to_string().into(),
        Some(_) => object.into(),
    }
}

/// Reads a whole object, which can only have closing braces after it.
fn read_object(text: &str) -> Option<(&str, Value)> {
    let mut values = Deserializer::from_str(text).into_iter::<Value>();
    let value = values.next()?.ok().filter(Value::is_object)?;
    let (object, rest) = text.split_at(values.byte_offset());
    let is_extra = |letter: char| letter == '}' || letter.is_ascii_whitespace();
    rest.chars().all(is_extra).then_some((object, value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_what_has_no_other_meaning() {
        let good = r#"{"parts":[1]}"#;
        for text in [
            good,
            r#"{"parts":[1]}}"#,
            "{\"parts\":[1]}\n}} ",
            r#"{"arguments":{"parts":[1]}}"#,
            r#"{"arguments":{"parts":[1]}}}"#,
            r#"{"arguments":"{\"parts\":[1]}"}"#,
            r#"{"arguments":"{\"parts\":[1]}}"}"#,
        ] {
            assert_eq!(clean_arguments(text).trim_end(), good, "{text}");
        }
    }

    #[test]
    fn leaves_the_rest_for_the_tool_to_explain() {
        for text in [
            "",
            "{",
            r#"{"parts":[1]}]"#,
            r#"{"parts":[1]},{"name":"A"}]}"#,
            r#"{"parts":[1]}{"parts":[2]}"#,
            r#"{"parts":[1}]}"#,
            r#"{"arguments":{"parts":[1]},"parts":[2]}"#,
            r#"{"arguments":"parts"}"#,
            r#"{"arguments":[1]}"#,
            "[1]}",
        ] {
            assert_eq!(clean_arguments(text), text);
        }
    }
}
