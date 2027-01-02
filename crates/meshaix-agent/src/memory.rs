use std::collections::VecDeque;

use serde_json::{Value, json};

use crate::conversation::{Ending, Request, Run};

/// About 3,000 tokens. They are sent again in every step, so more would spend most of the limit.
const MAX_SIZE: usize = 9_000;
/// The start of a text says what it was about.
const MAX_TEXT: usize = 1_200;
const MAX_NAMES: usize = 20;

/// The requests before this one, so the model understands "taller" or "like before".
///
/// It has what was said, and not the recipes: the model is the one that is open, and the user may
/// have changed it since then.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    requests: VecDeque<Value>,
}

impl Memory {
    /// Adds a request that ended. The oldest ones are forgotten when there are too many.
    pub fn remember(&mut self, request: &Request, run: &Run) {
        let is_unheard = matches!(run.ending, Ending::Provider(_)) && run.conversation.steps == 0;
        if is_unheard {
            return;
        }
        let names = |names: &[String]| -> Vec<String> {
            let names = names.iter().take(MAX_NAMES);
            names.map(|name| shorten(name)).collect()
        };
        self.requests.push_back(json!({
            "text": shorten(request.text),
            "your_answer": shorten(&run.conversation.reply),
            "ending": describe_ending(&run.ending),
            "changed_parts": names(&run.changes.changed),
            "deleted_parts": names(&run.changes.deleted),
        }));
        while self.size() > MAX_SIZE && self.requests.len() > 1 {
            self.requests.pop_front();
        }
    }

    /// Lists the requests, with the oldest first.
    pub(crate) fn describe(&self) -> Value {
        self.requests.iter().cloned().collect()
    }

    fn size(&self) -> usize {
        let sizes = self
            .requests
            .iter()
            .map(|request| request.to_string().len());
        sizes.sum()
    }
}

fn describe_ending(ending: &Ending) -> &'static str {
    match ending {
        Ending::Finished => "finished",
        Ending::Cancelled => "cancelled by the user, and nothing of it stayed",
        _ => "stopped before its end, and the parts listed here stayed",
    }
}

fn shorten(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}
