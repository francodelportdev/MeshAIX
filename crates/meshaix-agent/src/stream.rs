use serde_json::{Map, Value, json};

use crate::client::{ProviderError, read_refusal};
use crate::reason::Reason;

/// Far more than any answer, so a broken server cannot fill the memory. Each word of an answer
/// comes in a message of its own, which is much longer than it.
const MAX_RECEIVED: usize = 128 * 1024 * 1024;
const MAX_LINE: usize = 16 * 1024 * 1024;

/// An answer that arrives piece by piece, or whole if the server does not do it otherwise.
#[derive(Default)]
pub struct Stream {
    /// The bytes after the last whole line.
    rest: Vec<u8>,
    received: usize,
    format: Option<Format>,
    content: String,
    reasoning: String,
    calls: Vec<Call>,
    finish_reason: Value,
    usage: Value,
    has_message: bool,
    is_done: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    /// One message per line.
    Pieces,
    /// A single JSON text.
    Whole,
}

/// A tool that the model is asking for.
struct Call {
    index: Option<u64>,
    id: String,
    name: String,
    arguments: String,
}

/// What the last bytes added.
#[derive(Default)]
pub struct Growth {
    pub has_text: bool,
    pub has_tool: bool,
}

impl Stream {
    /// Reads the next bytes. It fails if they have an error of the server.
    pub fn add(&mut self, bytes: &[u8]) -> Result<Growth, ProviderError> {
        self.received += bytes.len();
        self.rest.extend_from_slice(bytes);
        if self.format.is_none() {
            let first = self.rest.iter().find(|byte| !byte.is_ascii_whitespace());
            // The lines start with the name of a field, or with a colon if they are only noise.
            self.format = first.map(|first| match first {
                b':' | b'a'..=b'z' => Format::Pieces,
                _ => Format::Whole,
            });
        }
        if self.received > MAX_RECEIVED || self.rest.len() > MAX_LINE {
            return Err(ProviderError::new(Reason::Other, "the answer is too long"));
        }
        let mut growth = Growth::default();
        if self.format != Some(Format::Pieces) {
            return Ok(growth);
        }
        let Some(end) = self.rest.iter().rposition(|byte| *byte == b'\n') else {
            return Ok(growth);
        };
        let rest = self.rest.split_off(end + 1);
        let lines = std::mem::replace(&mut self.rest, rest);
        for line in String::from_utf8_lossy(&lines).lines() {
            self.read_line(line, &mut growth)?;
        }
        Ok(growth)
    }

    /// Tells whether the server said that there is no more.
    pub fn is_done(&self) -> bool {
        self.is_done
    }

    /// The text for the user until now.
    pub fn text(&self) -> &str {
        &self.content
    }

    /// The name and the arguments of the tool that the model is writing.
    pub fn tool(&self) -> Option<(&str, &str)> {
        let call = self.calls.last()?;
        Some((&call.name, &call.arguments))
    }

    /// Gives the answer as if it had arrived whole.
    pub fn finish(mut self) -> Result<String, ProviderError> {
        if self.format != Some(Format::Pieces) {
            return Ok(String::from_utf8_lossy(&self.rest).into_owned());
        }
        // The last line may come without its end.
        let rest = std::mem::take(&mut self.rest);
        self.read_line(&String::from_utf8_lossy(&rest), &mut Growth::default())?;
        if !self.has_message {
            return Ok(json!({}).to_string());
        }
        if !self.is_done && self.finish_reason.is_null() {
            return Err(ProviderError::new(
                Reason::ConnectionLost,
                "the answer ended in the middle",
            ));
        }
        let mut message = Map::new();
        let content = match &*self.content {
            "" => Value::Null,
            text => text.into(),
        };
        message.insert("content".to_owned(), content);
        if !self.reasoning.is_empty() {
            message.insert("reasoning_content".to_owned(), self.reasoning.into());
        }
        if !self.calls.is_empty() {
            let calls: Value = self.calls.into_iter().map(Call::describe).collect();
            message.insert("tool_calls".to_owned(), calls);
        }
        let choice = json!({ "message": message, "finish_reason": self.finish_reason });
        Ok(json!({ "choices": [choice], "usage": self.usage }).to_string())
    }

    fn read_line(&mut self, line: &str, growth: &mut Growth) -> Result<(), ProviderError> {
        let Some(data) = line.strip_prefix("data:").map(str::trim) else {
            return Ok(());
        };
        if self.is_done || data.is_empty() {
            return Ok(());
        }
        if data == "[DONE]" {
            self.is_done = true;
            return Ok(());
        }
        let piece: Value = serde_json::from_str(data).map_err(|error| {
            let problem = format!("the answer of the server is not valid JSON: {error}");
            ProviderError::new(Reason::WrongAddress, problem)
        })?;
        if !piece["error"].is_null() {
            return Err(read_error(&piece, data));
        }
        if !piece["usage"].is_null() {
            self.usage = piece["usage"].clone();
        }
        let choice = &piece["choices"][0];
        if choice.is_null() {
            return Ok(());
        }
        self.has_message = true;
        if !choice["finish_reason"].is_null() {
            self.finish_reason = choice["finish_reason"].clone();
        }
        self.read_delta(&choice["delta"], growth);
        Ok(())
    }

    fn read_delta(&mut self, delta: &Value, growth: &mut Growth) {
        if let Some(text) = delta["reasoning_content"].as_str() {
            self.reasoning.push_str(text);
        }
        if let Some(text) = delta["content"].as_str().filter(|text| !text.is_empty()) {
            self.content.push_str(text);
            growth.has_text = true;
        }
        for piece in delta["tool_calls"].as_array().into_iter().flatten() {
            self.read_call(piece);
            growth.has_tool = true;
        }
    }

    fn read_call(&mut self, piece: &Value) {
        let index = piece["index"].as_u64();
        let id = piece["id"].as_str().unwrap_or_default();
        // Some servers give the same index to every call, or none.
        let known = self
            .calls
            .iter()
            .rposition(|call| call.index == index && (id.is_empty() || call.id == id));
        let position = known.unwrap_or_else(|| {
            self.calls.push(Call {
                index,
                id: id.to_owned(),
                name: String::new(),
                arguments: String::new(),
            });
            self.calls.len() - 1
        });
        let call = &mut self.calls[position];
        let function = &piece["function"];
        call.name
            .push_str(function["name"].as_str().unwrap_or_default());
        match &function["arguments"] {
            Value::Null => {}
            Value::String(text) => call.arguments.push_str(text),
            // Some servers send it already read.
            value => call.arguments = value.to_string(),
        }
    }
}

impl Call {
    fn describe(self) -> Value {
        json!({
            "id": self.id,
            "type": "function",
            "function": { "name": self.name, "arguments": self.arguments }
        })
    }
}

/// Reads what failed after the server started to answer, when the status was already sent.
fn read_error(piece: &Value, text: &str) -> ProviderError {
    let status = piece["error"]["code"].as_u64();
    let status = status.and_then(|status| u16::try_from(status).ok());
    ProviderError {
        status,
        ..read_refusal(status.unwrap_or_default(), piece, text)
    }
}
