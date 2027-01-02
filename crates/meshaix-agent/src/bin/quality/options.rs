use std::path::PathBuf;

use meshaix_agent::{Limits, Reasoning};
use serde_json::json;

use crate::requests::{Language, REQUESTS, Request};

/// What was asked in the terminal. The key never comes here, because others can see it.
pub struct Options {
    pub address: String,
    pub model: String,
    pub reasoning: Option<Reasoning>,
    pub requests: Vec<&'static Request>,
    pub language: Language,
    pub limits: Limits,
    pub output: PathBuf,
}

/// Reads the options, or explains what is wrong with them.
pub fn read_options(arguments: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut arguments = arguments;
    let (mut address, mut model) = (None, None);
    let mut reasoning = None;
    let mut requests = Vec::new();
    let mut language = Language::Spanish;
    let mut limits = Limits::default();
    let mut output = PathBuf::from("quality-results");
    while let Some(option) = arguments.next() {
        let mut value = || {
            arguments
                .next()
                .filter(|value| !value.starts_with("--"))
                .ok_or_else(|| format!("{option} needs a value"))
        };
        match &*option {
            "--address" => address = Some(value()?),
            "--model" => model = Some(value()?),
            "--reasoning" => reasoning = Some(read_reasoning(&value()?)?),
            "--request" => requests.push(find_request(&value()?)?),
            "--language" => language = read_language(&value()?)?,
            "--max-tokens" => limits.tokens = read_count(&option, &value()?)?,
            "--max-steps" => limits.steps = read_count(&option, &value()?)?,
            "--output" => output = value()?.into(),
            // Its text could be a key, so it is not repeated.
            _ => return Err("there is an unknown option".to_owned()),
        }
    }
    if requests.is_empty() {
        requests = REQUESTS.iter().collect();
    }
    Ok(Options {
        address: address.ok_or("--address is missing")?,
        model: model.ok_or("--model is missing")?,
        reasoning,
        requests,
        language,
        limits,
        output,
    })
}

fn find_request(id: &str) -> Result<&'static Request, String> {
    REQUESTS
        .iter()
        .find(|request| request.id == id)
        .ok_or_else(|| {
            let ids: Vec<&str> = REQUESTS.iter().map(|request| request.id).collect();
            format!("there is no such request. Use one of: {}", ids.join(", "))
        })
}

fn read_reasoning(level: &str) -> Result<Reasoning, String> {
    serde_json::from_value(json!(level))
        .map_err(|_| "--reasoning must be none, low, high or max".to_owned())
}

fn read_language(code: &str) -> Result<Language, String> {
    match code {
        "es" => Ok(Language::Spanish),
        "en" => Ok(Language::English),
        _ => Err("--language must be es or en".to_owned()),
    }
}

fn read_count<T: TryFrom<u64>>(option: &str, value: &str) -> Result<T, String> {
    value
        .parse::<u64>()
        .ok()
        .filter(|count| *count > 0)
        .and_then(|count| T::try_from(count).ok())
        .ok_or_else(|| format!("{option} must be a whole number above 0"))
}
