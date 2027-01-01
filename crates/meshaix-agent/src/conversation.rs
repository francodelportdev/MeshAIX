use std::future::poll_fn;
use std::pin::pin;
use std::task::Poll;

use meshaix_scene::{Response, Scene, SceneError, SceneQueue, Work};
use serde_json::{Value, json};
use tokio::sync::oneshot;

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
    /// The user stopped it, and the model is as it was before.
    Cancelled,
    StepLimit,
    FailureLimit,
    TokenLimit,
    /// The answer stopped before its end, for the reason that the server gives.
    Interrupted(String),
    Provider(ProviderError),
}

/// How a request went. What was applied stays, unless it was cancelled.
pub struct Run {
    pub ending: Ending,
    pub conversation: Conversation,
    /// The model that it left.
    pub result: Response,
}

/// What the user asks for.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub text: &'a str,
    /// The ID of the part that is selected, for when the user says "this".
    pub selected_part: Option<&'a str>,
}

/// Everything that was said and done in a request.
#[derive(Default)]
pub struct Conversation {
    /// The last thing that the model wrote for the user.
    pub reply: String,
    /// The whole conversation, as it was sent.
    pub messages: Vec<Value>,
    pub usage: Usage,
    pub steps: u32,
    /// The tools that failed, with their reason.
    pub problems: Vec<String>,
}

impl Conversation {
    fn start(&mut self, request: Request, scene: &Scene) {
        // As data, so the name of a part cannot pass for an order of the user.
        let request = json!({
            "text": request.text,
            // The user may have sent it just after deleting the part.
            "selected_part_id": request.selected_part.filter(|part| scene.find(part).is_some()),
            "open_model": summarize_scene(scene)
        });
        self.messages = vec![
            json!({ "role": "system", "content": GUIDE }),
            json!({ "role": "user", "content": request.to_string() }),
        ];
    }
}

/// A tool that just ran.
pub struct Step<'a> {
    pub number: u32,
    pub tool: &'a str,
    pub problem: Option<&'a str>,
}

/// Sends a request of the user, and lets the model use the tools until it finishes.
///
/// All its changes are one step to undo. When `cancel` ends, it stops and the model goes back to
/// what it was. It fails only if the agent is already working or the engine stopped.
pub async fn run_request(
    client: &Client,
    queue: &SceneQueue,
    request: Request<'_>,
    limits: Limits,
    cancel: impl Future<Output = ()>,
    on_step: impl FnMut(Step),
) -> Result<Run, SceneError> {
    let (start, started) = oneshot::channel();
    let work = queue.start_work(move |scene| {
        // Nobody waits if it was cancelled.
        let _ = start.send(scene);
    })?;
    let mut conversation = Conversation::default();
    let ending = {
        let talk = async {
            let scene = started.await.map_err(|_| SceneError::engine_stopped())?;
            conversation.start(request, &scene);
            Ok(converse(client, &work, &mut conversation, limits, on_step).await)
        };
        stop_when(cancel, talk).await.transpose()?
    };
    let (reply, outcome) = oneshot::channel();
    let reply = move |result| {
        // Nobody waits if the request was dropped.
        let _ = reply.send(result);
    };
    match ending {
        Some(_) => work.finish(reply),
        None => work.cancel(reply),
    }
    let result = outcome.await.map_err(|_| SceneError::engine_stopped())??;
    Ok(Run {
        ending: ending.unwrap_or(Ending::Cancelled),
        conversation,
        result,
    })
}

/// Runs something until it ends or `cancel` does. In the second case there is no result.
async fn stop_when<T>(
    cancel: impl Future<Output = ()>,
    work: impl Future<Output = T>,
) -> Option<T> {
    let (mut cancel, mut work) = (pin!(cancel), pin!(work));
    poll_fn(|context| {
        if cancel.as_mut().poll(context).is_ready() {
            return Poll::Ready(None);
        }
        work.as_mut().poll(context).map(Some)
    })
    .await
}

async fn converse(
    client: &Client,
    work: &Work,
    run: &mut Conversation,
    limits: Limits,
    mut on_step: impl FnMut(Step),
) -> Ending {
    let tools = definitions();
    let mut next_input = estimate_tokens(&tools.to_string())
        + run.messages.iter().map(estimate_message).sum::<u64>();
    let mut failures = 0;
    while run.steps < limits.steps {
        let left = limits
            .tokens
            .saturating_sub(run.usage.total())
            .saturating_sub(next_input);
        if left == 0 {
            return Ending::TokenLimit;
        }
        let max_tokens = (left < LONG_ANSWER).then_some(left);
        let answer = match client.complete(&run.messages, &tools, max_tokens).await {
            Ok(answer) => answer,
            Err(error) => {
                return Ending::Provider(error);
            }
        };
        run.steps += 1;
        run.usage.add(answer.usage);
        run.messages.push(answer.message.clone());
        if !answer.text.is_empty() {
            run.reply.clone_from(&answer.text);
        }
        if let Some(ending) = find_ending(&answer, max_tokens.is_some()) {
            return ending;
        }
        next_input = answer.usage.total();
        for call in &answer.tool_calls {
            let result = run_tool(work, &call.name, &call.arguments).await;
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
                return Ending::FailureLimit;
            }
        }
    }
    Ending::StepLimit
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
