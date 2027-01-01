use meshaix_scene::SceneQueue;
use serde_json::{Value, json};

use crate::client::{Answer, Client, ProviderError, Usage, estimate_tokens};
use crate::guide::GUIDE;
use crate::tools::{definitions, run_tool, summarize_scene};

/// Servers stop long before this on their own, and some refuse a number that is too high.
const LONG_ANSWER: u64 = 64_000;

/// When to stop a request that does not end.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// How many answers the model can give.
    pub steps: u32,
    /// How many times in a row `set_parts` can fail.
    pub failures: u32,
    /// Everything sent and received, adding every step.
    pub tokens: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            steps: 20,
            failures: 3,
            tokens: 200_000,
        }
    }
}

/// Why a request ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The model said that it is done.
    Finished,
    StepLimit,
    FailureLimit,
    TokenLimit,
    /// The answer stopped before its end, for the reason that the server gives.
    Interrupted(String),
    Provider(ProviderError),
}

/// Everything that happened in a request. What was applied stays, however it ended.
pub struct Run {
    pub ending: Ending,
    /// The last thing that the model wrote for the user.
    pub reply: String,
    /// The whole conversation, as it was sent.
    pub messages: Vec<Value>,
    pub usage: Usage,
    pub steps: u32,
    /// The tools that failed, with their reason.
    pub problems: Vec<String>,
}

/// A tool that just ran.
pub struct Step<'a> {
    pub number: u32,
    pub tool: &'a str,
    pub problem: Option<&'a str>,
}

/// Sends a request of the user, and lets the model use the tools until it finishes.
pub async fn run_request(
    client: &Client,
    queue: &SceneQueue,
    text: &str,
    limits: Limits,
    mut on_step: impl FnMut(Step),
) -> Run {
    let tools = definitions();
    // As data, so the name of a part cannot pass for an order of the user.
    let request = json!({ "text": text, "open_model": summarize_scene(&queue.scene()) });
    let mut run = Run {
        ending: Ending::StepLimit,
        reply: String::new(),
        messages: vec![
            json!({ "role": "system", "content": GUIDE }),
            json!({ "role": "user", "content": request.to_string() }),
        ],
        usage: Usage::default(),
        steps: 0,
        problems: Vec::new(),
    };
    let mut next_input = estimate_tokens(&tools.to_string())
        + run.messages.iter().map(estimate_message).sum::<u64>();
    let mut failures = 0;
    while run.steps < limits.steps {
        let left = limits
            .tokens
            .saturating_sub(run.usage.total())
            .saturating_sub(next_input);
        if left == 0 {
            run.ending = Ending::TokenLimit;
            return run;
        }
        let max_tokens = (left < LONG_ANSWER).then_some(left);
        let answer = match client.complete(&run.messages, &tools, max_tokens).await {
            Ok(answer) => answer,
            Err(error) => {
                run.ending = Ending::Provider(error);
                return run;
            }
        };
        run.steps += 1;
        run.usage.add(answer.usage);
        run.messages.push(answer.message.clone());
        if !answer.text.is_empty() {
            run.reply.clone_from(&answer.text);
        }
        if let Some(ending) = find_ending(&answer, max_tokens.is_some()) {
            run.ending = ending;
            return run;
        }
        next_input = answer.usage.total();
        for call in &answer.tool_calls {
            let result = run_tool(queue, &call.name, &call.arguments).await;
            on_step(Step {
                number: run.steps,
                tool: &call.name,
                problem: result.problem.as_deref(),
            });
            let message =
                json!({ "role": "tool", "tool_call_id": call.id, "content": result.content });
            next_input += estimate_message(&message);
            run.messages.push(message);
            if call.name == "set_parts" {
                failures = if result.problem.is_some() {
                    failures + 1
                } else {
                    0
                };
            }
            if let Some(problem) = result.problem {
                run.problems.push(format!("{}: {problem}", call.name));
            }
            if failures >= limits.failures {
                run.ending = Ending::FailureLimit;
                return run;
            }
        }
    }
    run
}

fn find_ending(answer: &Answer, was_limited: bool) -> Option<Ending> {
    match &*answer.finish_reason {
        // Its last tool call may be cut in the middle.
        "length" if was_limited => Some(Ending::TokenLimit),
        reason @ ("length" | "content_filter" | "insufficient_system_resource" | "aborted") => {
            Some(Ending::Interrupted(reason.to_owned()))
        }
        _ if answer.tool_calls.is_empty() => Some(Ending::Finished),
        _ => None,
    }
}

fn estimate_message(message: &Value) -> u64 {
    estimate_tokens(&message.to_string())
}
