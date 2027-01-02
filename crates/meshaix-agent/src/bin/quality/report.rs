use std::time::Duration;

use meshaix_agent::{Ending, Run, one_line};
use meshaix_scene::{Scene, WarningKind};
use serde_json::json;

use crate::options::Options;
use crate::requests::Request;

/// How a request went, and what it left.
pub struct Outcome {
    pub request: &'static Request,
    pub run: Run,
    pub time: Duration,
}

impl Outcome {
    /// The model that the request left.
    pub fn scene(&self) -> &Scene {
        &self.run.result.scene
    }

    /// Says in a few words how it went. Only the first one is a success.
    pub fn verdict(&self) -> String {
        match &self.run.ending {
            Ending::StepLimit => return "Stopped: too many steps".to_owned(),
            Ending::FailureLimit => return "Stopped: too many failures in a row".to_owned(),
            Ending::TokenLimit => return "Stopped: token limit".to_owned(),
            Ending::Interrupted(reason) => {
                return format!("Stopped by the server: {}", one_line(reason));
            }
            Ending::Provider(error) => return format!("Failed: {}", one_line(&error.to_string())),
            Ending::Cancelled => return "Cancelled".to_owned(),
            Ending::Finished => {}
        }
        if self.scene().parts().is_empty() {
            return "Empty model".to_owned();
        }
        if self.run.changes.is_empty() {
            return "Nothing changed".to_owned();
        }
        if self.count_floating() > 0 {
            return "Floating parts".to_owned();
        }
        "No errors".to_owned()
    }

    fn is_success(&self) -> bool {
        self.verdict() == "No errors"
    }

    fn count_floating(&self) -> usize {
        let warnings = self.scene().warnings().iter();
        warnings
            .filter(|warning| warning.kind == WarningKind::Floating)
            .count()
    }

    fn row(&self) -> String {
        let usage = self.run.conversation.usage;
        let estimated = if usage.is_estimated { "~" } else { "" };
        format!(
            "| {} | {} | {} | {} | {} | {} | {estimated}{} | {estimated}{} | {estimated}{} | {} s | |\n",
            self.request.id,
            escape(&self.verdict()),
            self.run.conversation.problems.len(),
            self.scene().warnings().len(),
            self.scene().parts().len(),
            self.run.conversation.steps,
            usage.input,
            usage.cached,
            usage.output,
            self.time.as_secs(),
        )
    }
}

/// Writes the results in Markdown, with the edits apart.
pub fn write_report(options: &Options, outcomes: &[Outcome]) -> String {
    let Options {
        model,
        reasoning,
        language,
        limits,
        ..
    } = options;
    let reasoning = match reasoning {
        Some(level) => json!(level).as_str().unwrap_or_default().to_owned(),
        None => "the usual of the server".to_owned(),
    };
    let (edits, creations): (Vec<&Outcome>, Vec<&Outcome>) = outcomes
        .iter()
        .partition(|outcome| outcome.request.start.is_some());
    format!(
        "# Quality results\n\n\
         - Model: {}\n\
         - Reasoning: {reasoning}\n\
         - Language of the requests: {language:?}\n\
         - Limits of each request: {} tokens and {} steps\n\n\
         \"No errors\" means that the request ended, the model has parts and none of them floats. \
         It does not mean that the model looks like what was asked: that is the score, from 1 to \
         5, which a person writes. \"Fixed errors\" are the tools that failed before the end.\n\n\
         ## New models\n\n{}\n## Changes to an example\n\n{}",
        escape(&one_line(model)),
        limits.tokens,
        limits.steps,
        write_table(&creations),
        write_table(&edits),
    )
}

fn write_table(outcomes: &[&Outcome]) -> String {
    if outcomes.is_empty() {
        return "None.\n".to_owned();
    }
    let rows: String = outcomes.iter().map(|outcome| outcome.row()).collect();
    let successes = outcomes.iter().filter(|outcome| outcome.is_success());
    format!(
        "| Request | Result | Fixed errors | Warnings | Parts | Steps | Input tokens | Cached \
         | Output tokens | Time | Score (1-5) |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n\
         {rows}\n{} of {} without errors.\n",
        successes.count(),
        outcomes.len(),
    )
}

/// Keeps a text from a server as text inside a table.
fn escape(text: &str) -> String {
    text.chars()
        .flat_map(|letter| {
            let needs_escape = letter.is_ascii_punctuation() && !".,:-'".contains(letter);
            needs_escape.then_some('\\').into_iter().chain([letter])
        })
        .collect()
}
