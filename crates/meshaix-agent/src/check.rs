use serde_json::{Value, json};

use crate::client::{Client, ProviderError, Usage};
use crate::reason::{Reason, is_refusal};

const QUESTION: &str = "This is a test of the connection. Call the tool `confirm` now.";

/// Sends a short message that asks the model to use a tool, and tells what it spent.
///
/// It fails with the reason if the model cannot build with this connection.
pub async fn check_connection(client: &Client) -> Result<Usage, ProviderError> {
    let messages = [json!({ "role": "user", "content": QUESTION })];
    // Without a limit of tokens, because some models refuse it and others need some to think.
    match client.ask_once(&messages, &confirm_tool()).await {
        Ok(answer) if !answer.tool_calls.is_empty() => Ok(answer.usage),
        Ok(_) => Err(ProviderError::new(
            Reason::NoTools,
            "the model answered without using the tool",
        )),
        Err(error) => Err(explain(client, error).await),
    }
}

fn confirm_tool() -> Value {
    json!([{ "type": "function", "function": {
        "name": "confirm",
        "description": "Confirms that the connection works",
        "parameters": { "type": "object", "properties": {} }
    } }])
}

/// Each provider refuses a wrong model in its own way, so its list of models tells it better.
pub(crate) async fn explain(client: &Client, error: ProviderError) -> ProviderError {
    let is_unclear = matches!(error.reason, Reason::WrongAddress | Reason::Other)
        && error.status.is_some_and(is_refusal);
    if !is_unclear {
        return error;
    }
    let problem = error.problem.replace(client.model(), "").to_lowercase();
    if problem.contains("tool") {
        return ProviderError {
            reason: Reason::NoTools,
            ..error
        };
    }
    match client.list_models().await {
        Ok(models) if !has_model(&models, client.model()) => ProviderError {
            reason: Reason::UnknownModel,
            ..error
        },
        // The address works, so the problem is something else.
        Ok(_) => ProviderError {
            reason: Reason::Other,
            ..error
        },
        Err(_) => error,
    }
}

fn has_model(models: &[String], name: &str) -> bool {
    // Ollama accepts a name without its version.
    let latest = format!("{name}:latest");
    models.iter().any(|model| model == name || *model == latest)
}
