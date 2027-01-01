use std::error::Error;
use std::fmt;
use std::time::Duration;

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use reqwest::{Response, Url, redirect};
use serde_json::{Value, json};

/// A busy server can take 10 minutes to start, and a model that thinks, a few more to answer.
const MAX_WAIT: Duration = Duration::from_secs(20 * 60);
const RETRY_PAUSE: Duration = Duration::from_secs(5);
const MAX_CONNECT_WAIT: Duration = Duration::from_secs(20);
/// Far more than any answer, so a broken server cannot fill the memory.
const MAX_ANSWER: usize = 16 * 1024 * 1024;
const MAX_PROBLEM: usize = 500;
const MAX_RETRIES: u32 = 2;
/// The server is busy or failed, so the same request may work later.
const TEMPORARY: [u16; 5] = [429, 500, 502, 503, 504];
/// The key, the balance, the address or the name of the model is wrong, so nothing will work.
const FINAL: [u16; 4] = [401, 402, 403, 404];
const HIDDEN_KEY: &str = "[key]";
/// Local servers accept any word as a key. Hiding a short one would break normal texts.
const MIN_SECRET: usize = 12;

/// How to reach a model.
pub struct Connection {
    /// The base address, such as `https://api.example.com/v1`.
    pub address: String,
    pub model: String,
    /// Local models may not need one.
    pub key: Option<String>,
    /// How long to wait for a whole answer.
    pub max_wait: Duration,
    /// How long to wait before the first retry. The next one waits four times more.
    pub retry_pause: Duration,
}

impl Connection {
    /// Describes a server with the usual waits.
    pub fn new(address: String, model: String, key: Option<String>) -> Self {
        Self {
            address,
            model,
            key,
            max_wait: MAX_WAIT,
            retry_pause: RETRY_PAUSE,
        }
    }
}

/// Talks to a server with the chat format of OpenAI.
pub struct Client {
    http: reqwest::Client,
    url: Url,
    model: String,
    key: Option<String>,
    authorization: Option<HeaderValue>,
    retry_pause: Duration,
}

/// Why there is no answer. It never has the key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    /// The HTTP status, if the server answered.
    pub status: Option<u16>,
    pub problem: String,
}

/// How many tokens were used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub input: u64,
    /// The part of the input that the server remembered, which is cheaper.
    pub cached: u64,
    pub output: u64,
    /// Tells whether the server did not report some of them.
    pub is_estimated: bool,
}

/// What a model answered.
pub struct Answer {
    /// The message to send back in the next step.
    pub message: Value,
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    /// Why it stopped writing, as the server calls it.
    pub finish_reason: String,
    pub usage: Usage,
}

/// A tool that the model wants to use.
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// JSON, if the model wrote it well.
    pub arguments: String,
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(status) = self.status {
            write!(f, "HTTP {status}: ")?;
        }
        write!(f, "{}", self.problem)
    }
}

impl Error for ProviderError {}

impl ProviderError {
    fn new(problem: impl Into<String>) -> Self {
        Self {
            status: None,
            problem: problem.into(),
        }
    }

    /// Tells whether any other request would fail too.
    pub fn is_final(&self) -> bool {
        self.status.is_some_and(|status| FINAL.contains(&status))
    }

    fn is_temporary(&self) -> bool {
        self.status
            .is_some_and(|status| TEMPORARY.contains(&status))
    }
}

impl Usage {
    /// The input and the output together.
    pub fn total(&self) -> u64 {
        self.input.saturating_add(self.output)
    }

    /// Adds what another answer used.
    pub fn add(&mut self, other: Self) {
        self.input = self.input.saturating_add(other.input);
        self.cached = self.cached.saturating_add(other.cached);
        self.output = self.output.saturating_add(other.output);
        self.is_estimated |= other.is_estimated;
    }

    /// Reads what the server reported, or guesses it from the texts.
    fn read(answer: &Value, sent: &str, message: &Value) -> Self {
        let count = |path: &str| answer.pointer(path).and_then(Value::as_u64);
        let input = count("/usage/prompt_tokens");
        let output = count("/usage/completion_tokens");
        Self {
            input: input.unwrap_or_else(|| estimate_tokens(sent)),
            cached: count("/usage/prompt_tokens_details/cached_tokens").unwrap_or(0),
            output: output.unwrap_or_else(|| estimate_tokens(&message.to_string())),
            is_estimated: input.is_none() || output.is_none(),
        }
    }
}

/// Guesses how many tokens a text has, a bit high.
pub fn estimate_tokens(text: &str) -> u64 {
    (text.len() / 3) as u64
}

impl Client {
    /// Checks the connection, without using the network.
    pub fn new(connection: Connection) -> Result<Self, ProviderError> {
        let url = read_address(&connection.address)?;
        let key = connection.key.filter(|key| !key.is_empty());
        let authorization = key.as_deref().map(read_key).transpose()?;
        let mut http = reqwest::Client::builder()
            // Another address could get the key.
            .redirect(redirect::Policy::none())
            .connect_timeout(MAX_CONNECT_WAIT)
            .timeout(connection.max_wait);
        if url.scheme() == "http" {
            // A proxy would take the key out of this computer without encryption.
            http = http.no_proxy();
        }
        let http = http
            .build()
            .map_err(|error| ProviderError::new(describe(&error)))?;
        Ok(Self {
            http,
            url,
            model: connection.model,
            key,
            authorization,
            retry_pause: connection.retry_pause,
        })
    }

    /// Removes the key from a text that will be shown or written.
    pub fn hide_key(&self, text: &str) -> String {
        match &self.key {
            Some(key) if key.len() >= MIN_SECRET => text.replace(key, HIDDEN_KEY),
            _ => text.to_owned(),
        }
    }

    /// Sends the whole conversation, and waits for the answer.
    pub(crate) async fn complete(
        &self,
        messages: &[Value],
        tools: &Value,
        max_tokens: Option<u64>,
    ) -> Result<Answer, ProviderError> {
        let mut body = json!({
            "model": self.model, "messages": messages, "tools": tools, "stream": false
        });
        if let Some(max_tokens) = max_tokens {
            body["max_tokens"] = max_tokens.into();
        }
        let body = body.to_string();
        let mut pause = self.retry_pause;
        for _ in 0..MAX_RETRIES {
            match self.send(&body).await {
                Err(error) if error.is_temporary() => tokio::time::sleep(pause).await,
                result => return result,
            }
            pause *= 4;
        }
        self.send(&body).await
    }

    async fn send(&self, body: &str) -> Result<Answer, ProviderError> {
        let mut request = self
            .http
            .post(self.url.clone())
            .header(CONTENT_TYPE, "application/json")
            .body(body.to_owned());
        if let Some(authorization) = &self.authorization {
            request = request.header(AUTHORIZATION, authorization.clone());
        }
        let response = request
            .send()
            .await
            .map_err(|error| ProviderError::new(self.hide_key(&describe(&error))))?;
        let status = response.status();
        // Before reading it, so the key cannot reach the conversation.
        let text = self.hide_key(&read_text(response).await?);
        if !status.is_success() {
            return Err(ProviderError {
                status: Some(status.as_u16()),
                problem: describe_refusal(&text),
            });
        }
        read_answer(&text, body)
    }
}

fn read_address(address: &str) -> Result<Url, ProviderError> {
    let wrong = |problem: &str| ProviderError::new(format!("the address {problem}"));
    let address = format!("{}/chat/completions", address.trim_end_matches('/'));
    let url = Url::parse(&address).map_err(|error| wrong(&format!("is not valid: {error}")))?;
    if !url.username().is_empty() || url.password().is_some() || url.query().is_some() {
        return Err(wrong("must not have a user, a password or a query"));
    }
    let is_local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match url.scheme() {
        "https" => Ok(url),
        "http" if is_local => Ok(url),
        _ => Err(wrong(
            "must start with https://. Only this computer can use http://",
        )),
    }
}

fn read_key(key: &str) -> Result<HeaderValue, ProviderError> {
    let mut value = HeaderValue::from_str(&format!("Bearer {key}"))
        .map_err(|_| ProviderError::new("the key has characters that no key has"))?;
    value.set_sensitive(true);
    Ok(value)
}

async fn read_text(mut response: Response) -> Result<String, ProviderError> {
    let mut bytes = Vec::new();
    while let Some(piece) = response
        .chunk()
        .await
        .map_err(|error| ProviderError::new(describe(&error)))?
    {
        if bytes.len() + piece.len() > MAX_ANSWER {
            return Err(ProviderError::new("the answer is too long"));
        }
        bytes.extend_from_slice(&piece);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The error of the library only says that it failed. The reason is in its causes.
fn describe(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        return "the server took too long to answer".to_owned();
    }
    let mut problem = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        problem = format!("{problem}: {error}");
        cause = error.source();
    }
    problem
}

fn describe_refusal(text: &str) -> String {
    let answer: Option<Value> = serde_json::from_str(text).ok();
    let message = answer
        .as_ref()
        .and_then(|answer| answer.pointer("/error/message"))
        .and_then(Value::as_str)
        .unwrap_or(text);
    message.chars().take(MAX_PROBLEM).collect()
}

fn read_answer(text: &str, sent: &str) -> Result<Answer, ProviderError> {
    let wrong = |problem: String| ProviderError::new(format!("the answer {problem}"));
    let answer: Value = serde_json::from_str(text)
        .map_err(|error| wrong(format!("of the server is not valid JSON: {error}")))?;
    let choice = answer
        .pointer("/choices/0")
        .ok_or_else(|| wrong("of the server has no message".to_owned()))?;
    let message = keep_known_fields(&choice["message"]);
    let usage = Usage::read(&answer, sent, &message);
    Ok(Answer {
        text: read_string(&message["content"]),
        tool_calls: read_tool_calls(&message),
        finish_reason: read_string(&choice["finish_reason"]),
        usage,
        message,
    })
}

/// Some servers refuse their own extra fields. DeepSeek refuses a message without its reasoning.
fn keep_known_fields(message: &Value) -> Value {
    let mut kept = json!({ "role": "assistant", "content": message["content"] });
    for field in ["reasoning_content", "tool_calls"] {
        if let Some(value) = message.get(field).filter(|value| !value.is_null()) {
            kept[field] = value.clone();
        }
    }
    kept
}

fn read_tool_calls(message: &Value) -> Vec<ToolCall> {
    let calls = message["tool_calls"].as_array();
    calls
        .into_iter()
        .flatten()
        .map(|call| ToolCall {
            id: read_string(&call["id"]),
            name: read_string(&call["function"]["name"]),
            arguments: match &call["function"]["arguments"] {
                Value::String(text) => text.clone(),
                // Some servers send it already read.
                value => value.to_string(),
            },
        })
        .collect()
}

fn read_string(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}
