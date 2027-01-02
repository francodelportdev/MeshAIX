use std::error::Error;
use std::fmt;
use std::time::Duration;

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use reqwest::{RequestBuilder, Response, Url, redirect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::reason::Reason;
use crate::stream::Stream;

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
const HIDDEN_KEY: &str = "[key]";
/// Local servers accept any word as a key. Hiding a short one would break normal texts.
const MIN_SECRET: usize = 12;

/// How much a model thinks before it answers, with the values that DeepSeek documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reasoning {
    #[serde(rename = "none")]
    Off,
    Low,
    High,
    Max,
}

/// How to reach a model.
pub struct Connection {
    /// The base address, such as `https://api.example.com/v1`.
    pub address: String,
    pub model: String,
    /// Local models may not need one.
    pub key: Option<String>,
    /// Without it, the server decides. Not every server knows the option.
    pub reasoning: Option<Reasoning>,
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
            reasoning: None,
            max_wait: MAX_WAIT,
            retry_pause: RETRY_PAUSE,
        }
    }
}

/// Talks to a server with the chat format of OpenAI.
pub struct Client {
    http: reqwest::Client,
    base: String,
    is_local: bool,
    model: String,
    key: Option<String>,
    authorization: Option<HeaderValue>,
    reasoning: Option<Reasoning>,
    retry_pause: Duration,
}

/// Why there is no answer. It never has the key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    /// The HTTP status, if the server answered.
    pub status: Option<u16>,
    pub reason: Reason,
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

/// What is known of an answer before it ends.
pub enum Piece<'a> {
    /// The server is busy, and the same question goes again.
    Retry,
    /// The whole text for the user until now.
    Text(&'a str),
    /// The tool that the model is writing, which may be cut anywhere.
    Tool { name: &'a str, arguments: &'a str },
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
    pub(crate) fn new(reason: Reason, problem: impl Into<String>) -> Self {
        Self {
            status: None,
            reason,
            problem: problem.into(),
        }
    }

    /// Tells whether any other request would fail too.
    pub fn is_final(&self) -> bool {
        matches!(
            self.reason,
            Reason::WrongKey
                | Reason::NoBalance
                | Reason::NotAllowed
                | Reason::UnknownModel
                | Reason::WrongAddress
        )
    }

    fn is_temporary(&self) -> bool {
        let may_change = self
            .status
            .is_some_and(|status| TEMPORARY.contains(&status));
        may_change && !self.is_final()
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
        let server = Server::read(&connection.address)?;
        let key = connection.key.filter(|key| !key.is_empty());
        let authorization = key.as_deref().map(read_key).transpose()?;
        let mut http = reqwest::Client::builder()
            // Another address could get the key.
            .redirect(redirect::Policy::none())
            .connect_timeout(MAX_CONNECT_WAIT)
            .timeout(connection.max_wait);
        if server.is_plain {
            // A proxy would take the key out of this computer without encryption.
            http = http.no_proxy();
        }
        let http = http
            .build()
            .map_err(|error| ProviderError::new(Reason::Other, describe(&error)))?;
        Ok(Self {
            http,
            base: server.base,
            is_local: server.is_local,
            model: connection.model,
            key,
            authorization,
            reasoning: connection.reasoning,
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

    pub(crate) fn model(&self) -> &str {
        &self.model
    }

    /// Asks for the names of the models, in order. Not every server tells them.
    pub async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let text = self.fetch(self.http.get(self.url("models"))).await?;
        let list: Value = serde_json::from_str(&text).map_err(|_| no_list())?;
        let models = list["data"].as_array().ok_or_else(no_list)?;
        let mut names: Vec<String> = models
            .iter()
            .filter_map(|model| model["id"].as_str().map(str::to_owned))
            .collect();
        names.sort_unstable();
        names.dedup();
        Ok(names)
    }

    /// Sends the whole conversation, and tells the answer as it arrives.
    pub(crate) async fn complete(
        &self,
        messages: &[Value],
        tools: &Value,
        max_tokens: Option<u64>,
        mut on_piece: impl FnMut(Piece),
    ) -> Result<Answer, ProviderError> {
        let mut body = self.write_request(messages, tools);
        if let Some(max_tokens) = max_tokens {
            body["max_tokens"] = max_tokens.into();
        }
        let body = body.to_string();
        let mut pause = self.retry_pause;
        for _ in 0..MAX_RETRIES {
            match self.send(&body, &mut on_piece).await {
                Err(error) if error.is_temporary() => on_piece(Piece::Retry),
                result => return result,
            }
            tokio::time::sleep(pause).await;
            pause *= 4;
        }
        self.send(&body, &mut on_piece).await
    }

    /// Sends a conversation without trying again if the server is busy.
    pub(crate) async fn ask_once(
        &self,
        messages: &[Value],
        tools: &Value,
    ) -> Result<Answer, ProviderError> {
        self.send(&self.write_request(messages, tools).to_string(), |_| {})
            .await
    }

    fn write_request(&self, messages: &[Value], tools: &Value) -> Value {
        let mut request = json!({
            "model": self.model, "messages": messages, "tools": tools,
            // Without the option, most servers do not tell what was used.
            "stream": true, "stream_options": { "include_usage": true }
        });
        if let Some(reasoning) = self.reasoning {
            request["reasoning_effort"] = json!(reasoning);
        }
        request
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{path}", self.base)
    }

    async fn send(
        &self,
        body: &str,
        mut on_piece: impl FnMut(Piece),
    ) -> Result<Answer, ProviderError> {
        let request = self
            .http
            .post(self.url("chat/completions"))
            .header(CONTENT_TYPE, "application/json")
            .body(body.to_owned());
        let mut response = self.open(request).await?;
        let mut stream = Stream::default();
        while let Some(bytes) = self.next_bytes(&mut response).await? {
            let growth = stream
                .add(&bytes)
                .map_err(|error| self.hide_key_in(error))?;
            if growth.has_text {
                on_piece(Piece::Text(&self.hide_key(stream.text())));
            }
            if growth.has_tool
                && let Some((name, arguments)) = stream.tool()
            {
                on_piece(Piece::Tool { name, arguments });
            }
            if stream.is_done() {
                break;
            }
        }
        let text = stream.finish().map_err(|error| self.hide_key_in(error))?;
        // Before reading it, so the key cannot reach the conversation.
        read_answer(&self.hide_key(&text), body)
    }

    async fn fetch(&self, request: RequestBuilder) -> Result<String, ProviderError> {
        let response = self.open(request).await?;
        self.read_text(response).await
    }

    /// Sends a request, and fails if the server refuses it.
    async fn open(&self, mut request: RequestBuilder) -> Result<Response, ProviderError> {
        if let Some(authorization) = &self.authorization {
            request = request.header(AUTHORIZATION, authorization.clone());
        }
        let response = request.send().await.map_err(|error| self.explain(&error))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let text = self.read_text(response).await?;
        let answer = serde_json::from_str(&text).unwrap_or_default();
        Err(read_refusal(status.as_u16(), &answer, &text))
    }

    async fn read_text(&self, mut response: Response) -> Result<String, ProviderError> {
        let mut text = Vec::new();
        while let Some(bytes) = self.next_bytes(&mut response).await? {
            if text.len() + bytes.len() > MAX_ANSWER {
                return Err(ProviderError::new(Reason::Other, "the answer is too long"));
            }
            text.extend_from_slice(&bytes);
        }
        Ok(self.hide_key(&String::from_utf8_lossy(&text)))
    }

    async fn next_bytes(&self, response: &mut Response) -> Result<Option<Vec<u8>>, ProviderError> {
        let bytes = response.chunk().await;
        let bytes = bytes.map_err(|error| self.explain(&error))?;
        Ok(bytes.map(Into::into))
    }

    fn explain(&self, error: &reqwest::Error) -> ProviderError {
        let reason = Reason::of_failure(error, self.is_local);
        ProviderError::new(reason, self.hide_key(&describe(error)))
    }

    fn hide_key_in(&self, error: ProviderError) -> ProviderError {
        ProviderError {
            problem: self.hide_key(&error.problem),
            ..error
        }
    }
}

/// Where the requests go.
pub struct Server {
    base: String,
    is_plain: bool,
    /// The scheme, the name and the port. A key belongs to them.
    pub origin: String,
    /// Tells whether it is in this computer.
    pub is_local: bool,
}

impl Server {
    /// Checks an address, without using the network.
    pub fn read(address: &str) -> Result<Self, ProviderError> {
        let wrong = |problem: &str| {
            ProviderError::new(Reason::InvalidAddress, format!("the address {problem}"))
        };
        let base = address.trim_end_matches('/');
        let url = Url::parse(base).map_err(|error| wrong(&format!("is not valid: {error}")))?;
        let has_extras = !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some();
        if has_extras {
            return Err(wrong("must not have a user, a password or a query"));
        }
        let is_local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        let is_plain = url.scheme() == "http";
        if url.scheme() != "https" && !(is_plain && is_local) {
            return Err(wrong(
                "must start with https://. Only this computer can use http://",
            ));
        }
        Ok(Self {
            base: base.to_owned(),
            is_plain,
            origin: url.origin().ascii_serialization(),
            is_local,
        })
    }
}

fn no_list() -> ProviderError {
    ProviderError::new(Reason::WrongAddress, "the answer is not a list of models")
}

fn read_key(key: &str) -> Result<HeaderValue, ProviderError> {
    let mut value = HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| {
        ProviderError::new(Reason::InvalidKey, "the key has characters that no key has")
    })?;
    value.set_sensitive(true);
    Ok(value)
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

pub(crate) fn read_refusal(status: u16, answer: &Value, text: &str) -> ProviderError {
    let error = &answer["error"];
    // Ollama can send only the message.
    let message = error["message"].as_str().or(error.as_str()).unwrap_or(text);
    let codes = [&error["code"], &error["type"]].map(|code| code.as_str().unwrap_or_default());
    ProviderError {
        status: Some(status),
        reason: Reason::of_status(status, &codes),
        problem: message.chars().take(MAX_PROBLEM).collect(),
    }
}

fn read_answer(text: &str, sent: &str) -> Result<Answer, ProviderError> {
    let wrong =
        |problem: String| ProviderError::new(Reason::WrongAddress, format!("the answer {problem}"));
    let answer: Value = serde_json::from_str(text)
        .map_err(|error| wrong(format!("of the server is not valid JSON: {error}")))?;
    let choice = &answer["choices"][0];
    // OpenRouter tells here what failed after it started to answer.
    for holder in [&answer, choice] {
        if let Some(status) = holder["error"]["code"].as_u64() {
            let status = u16::try_from(status).unwrap_or_default();
            return Err(read_refusal(status, holder, text));
        }
    }
    if choice.is_null() {
        return Err(wrong("of the server has no message".to_owned()));
    }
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
