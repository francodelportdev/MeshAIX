use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use meshaix_agent::{
    Activity, Client, Connection, Ending, Event, GUIDE, Limits, Memory, Request, Run, definitions,
    run_request,
};
use meshaix_project::{ProjectError, replace_file};
use meshaix_scene::{PartChanges, Scene, SceneQueue, WarningKind};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::async_runtime::{self, Receiver, Sender};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::failure::{ChatErrorCode, Failure};
use crate::keeper::Keeper;
use crate::project::{DialogTexts, open_folder, pick_new_file};
use crate::provider::ConnectionDesk;

const EXTENSION: &str = "json";
/// A model can write a hundred words per second, and each message draws the page again.
const LIVE_PAUSE: Duration = Duration::from_millis(50);

/// The conversation about the open project. It is only in the memory of the app.
#[derive(Clone, Default)]
pub struct Chat(Arc<Mutex<Talk>>);

#[derive(Default)]
struct Talk {
    messages: Vec<Message>,
    /// The same with everything that was sent, for the file that the user can save.
    records: Vec<String>,
    memory: Memory,
    next_id: u32,
    live: Live,
    last_shown: Option<Instant>,
    is_working: bool,
    /// Dropping it stops the request.
    stop: Option<Sender<()>>,
    /// Dropping them wakes the ones who wait for the end.
    waiting: Vec<Sender<()>>,
    page: Option<Channel<ChatUpdate>>,
}

/// What the page gets.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatUpdate {
    /// Everything, when a request starts or ends.
    Whole {
        messages: Vec<Message>,
        is_working: bool,
        live: Live,
    },
    /// Only what changed in the request that is running.
    Live { live: Live },
}

/// What a request is doing.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Live {
    activity: Option<Activity>,
    /// The answer until now.
    text: String,
}

/// A request of the user, and how it ended.
#[derive(Clone, Serialize)]
pub struct Message {
    id: u32,
    text: String,
    /// The ID of the part that was selected, to ask the same again.
    selected_part: Option<String>,
    answer: Option<Answer>,
}

#[derive(Clone, Default, Serialize)]
struct Answer {
    reply: String,
    is_cancelled: bool,
    problem: Option<Failure>,
    /// What stayed in the model.
    changes: PartChanges,
    warnings: Vec<PlainWarning>,
    /// None if the server did not say it.
    tokens: Option<u64>,
    /// Tells whether the last answer was cut, so it used more than `tokens`.
    are_tokens_cut: bool,
}

/// A warning of the engine, for the page to write it in the language of the user.
#[derive(Clone, Serialize)]
struct PlainWarning {
    #[serde(rename = "type")]
    kind: WarningKind,
    /// The visible names of the parts.
    parts: Vec<String>,
}

/// What the user asks for.
pub struct Question {
    id: u32,
    text: String,
    selected_part: Option<String>,
    memory: Memory,
    stopped: Receiver<()>,
}

impl Chat {
    fn lock(&self) -> MutexGuard<'_, Talk> {
        // Every change is one step, so a panic cannot leave it half done.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells whether a request is running, also before the agent can touch the model.
    pub fn is_working(&self) -> bool {
        self.lock().is_working
    }

    /// Sends the conversation to a page now, and every time that it changes.
    pub fn watch(&self, updates: Channel<ChatUpdate>) {
        let mut talk = self.lock();
        talk.page = Some(updates);
        talk.show();
    }

    /// Forgets everything, because another project opened.
    pub fn clear(&self) {
        let mut talk = self.lock();
        talk.messages.clear();
        talk.records.clear();
        talk.memory = Memory::default();
        talk.show();
    }

    /// Adds a request to the conversation. It fails if another one is running.
    pub fn start(&self, text: String, selected_part: Option<String>) -> Result<Question, Failure> {
        let mut talk = self.lock();
        if talk.is_working {
            return Err(Failure::agent_working());
        }
        let (stop, stopped) = async_runtime::channel(1);
        let id = talk.next_id;
        talk.next_id += 1;
        talk.messages.push(Message {
            id,
            text: text.clone(),
            selected_part: selected_part.clone(),
            answer: None,
        });
        talk.live = Live::default();
        talk.is_working = true;
        talk.stop = Some(stop);
        talk.show();
        Ok(Question {
            id,
            text,
            selected_part,
            memory: talk.memory.clone(),
            stopped,
        })
    }

    /// Stops the request that is running, and waits until the model is as it was before.
    pub async fn cancel(&self) {
        let mut ended = {
            let mut talk = self.lock();
            if !talk.is_working {
                return;
            }
            talk.stop = None;
            let (waiting, ended) = async_runtime::channel::<()>(1);
            talk.waiting.push(waiting);
            ended
        };
        ended.recv().await;
    }

    /// Sends a request to the model, and writes in the conversation what happens.
    pub async fn ask(
        &self,
        queue: &SceneQueue,
        keeper: &Keeper,
        question: Question,
        connection: Result<Connection, Failure>,
    ) {
        let start = Instant::now();
        let Question {
            id,
            text,
            selected_part,
            memory,
            mut stopped,
        } = question;
        let request = Request {
            text: &text,
            selected_part: selected_part.as_deref(),
            memory: &memory,
        };
        let limits = Limits::default();
        let outcome = async {
            let connection = connection?;
            let server = json!({
                "model": connection.model, "address": connection.address,
                "reasoning": connection.reasoning
            });
            let client = Client::new(connection)?;
            let cancel = async {
                // It only ends when the other side is dropped.
                stopped.recv().await;
            };
            let on_event = |event: Event| self.show_event(event);
            let run = run_request(&client, queue, request, limits, cancel, on_event).await?;
            Ok::<_, Failure>((run, client, server))
        };
        let (answer, record) = match outcome.await {
            Ok((run, client, server)) => {
                if !run.changes.is_empty() {
                    keeper.store(run.result.scene.clone());
                }
                let mut record = describe_run(&run, &request);
                record["server"] = server;
                record["seconds"] = start.elapsed().as_secs_f64().into();
                // The user may have written it in the request by mistake.
                let record = client.hide_key(&record.to_string());
                self.lock().memory.remember(&request, &run);
                (read_answer(run, limits), record)
            }
            Err(failure) => {
                let record = json!({ "request": text, "problem": failure });
                let answer = Answer {
                    problem: Some(failure),
                    ..Answer::default()
                };
                (answer, record.to_string())
            }
        };
        self.finish(id, answer, record);
    }

    fn finish(&self, id: u32, answer: Answer, record: String) {
        let mut talk = self.lock();
        // They are not there if another project opened.
        if let Some(message) = talk.messages.iter_mut().find(|message| message.id == id) {
            message.answer = Some(answer);
            talk.records.push(record);
        }
        talk.is_working = false;
        talk.stop = None;
        talk.live = Live::default();
        talk.show();
        talk.waiting.clear();
    }

    fn show_event(&self, event: Event) {
        let mut talk = self.lock();
        let is_urgent = match event {
            Event::Doing(activity) => {
                talk.live.activity = Some(activity);
                true
            }
            Event::Text(text) => {
                text.clone_into(&mut talk.live.text);
                false
            }
            Event::Step(_) => return,
        };
        let is_recent = talk
            .last_shown
            .is_some_and(|shown| shown.elapsed() < LIVE_PAUSE);
        if is_urgent || !is_recent {
            talk.last_shown = Some(Instant::now());
            let live = talk.live.clone();
            talk.send(ChatUpdate::Live { live });
        }
    }

    /// Writes the whole conversation, with what was sent and what failed, and without the key.
    pub fn describe(&self) -> Result<String, serde_json::Error> {
        let records: Vec<Value> = {
            let talk = self.lock();
            let records = talk.records.iter();
            records
                .map(|record| serde_json::from_str(record))
                .collect::<Result<_, _>>()?
        };
        let conversation = json!({
            "app_version": env!("CARGO_PKG_VERSION"),
            "requests": records,
            "instructions": GUIDE,
            "tools": definitions(),
        });
        Ok(format!("{conversation:#}\n"))
    }
}

impl Talk {
    fn show(&self) {
        self.send(ChatUpdate::Whole {
            messages: self.messages.clone(),
            is_working: self.is_working,
            live: self.live.clone(),
        });
    }

    fn send(&self, update: ChatUpdate) {
        let Some(page) = &self.page else { return };
        if let Err(error) = page.send(update) {
            eprintln!("could not show the conversation: {error}");
        }
    }
}

fn read_answer(run: Run, limits: Limits) -> Answer {
    let used = run.conversation.usage;
    let problem = match &run.ending {
        Ending::Finished | Ending::Cancelled => None,
        Ending::Provider(error) => Some(error.clone().into()),
        Ending::Interrupted(reason) => Some(Failure::chat(ChatErrorCode::Interrupted, reason)),
        Ending::StepLimit => Some(Failure::chat(
            ChatErrorCode::StepLimit,
            &format!("the model gave {} answers without finishing", limits.steps),
        )),
        Ending::FailureLimit => Some(Failure::chat(
            ChatErrorCode::FailureLimit,
            run.conversation.problems.last().map_or("", |last| last),
        )),
        Ending::TokenLimit => Some(Failure::chat(
            ChatErrorCode::TokenLimit,
            &format!("used {} of {} tokens", used.total(), limits.tokens),
        )),
    };
    let warnings = if run.changes.is_empty() {
        // The ones that were there before are not about this request.
        Vec::new()
    } else {
        name_warnings(&run.result.scene)
    };
    Answer {
        reply: run.conversation.reply,
        is_cancelled: run.ending == Ending::Cancelled,
        problem,
        changes: run.changes,
        warnings,
        tokens: (!used.is_estimated && used.total() > 0).then(|| used.total()),
        are_tokens_cut: run.conversation.is_usage_cut,
    }
}

fn name_warnings(scene: &Scene) -> Vec<PlainWarning> {
    let name = |id: &String| scene.find(id).map(|part| part.name.clone());
    let warnings = scene.warnings().iter();
    warnings
        .map(|warning| PlainWarning {
            kind: warning.kind,
            parts: warning.part_ids.iter().filter_map(name).collect(),
        })
        .collect()
}

fn describe_run(run: &Run, request: &Request) -> Value {
    let conversation = &run.conversation;
    let usage = conversation.usage;
    json!({
        "request": request.text,
        "selected_part": request.selected_part,
        "ending": format!("{:?}", run.ending),
        "reply": conversation.reply,
        "errors": conversation.problems,
        "warnings": run.result.scene.warnings(),
        "changes": run.changes,
        "tokens": {
            "input": usage.input,
            "cached": usage.cached,
            "output": usage.output,
            "is_estimated": usage.is_estimated,
            "is_last_answer_missing": conversation.is_usage_cut,
        },
        "steps": conversation.steps,
        // The first one is the instructions, which go once in the file.
        "messages": conversation.messages.get(1..).unwrap_or_default(),
    })
}

/// Sends the conversation now and every time that it changes.
#[tauri::command]
pub fn watch_chat(chat: State<'_, Chat>, updates: Channel<ChatUpdate>) {
    chat.watch(updates);
}

/// Sends a request to the connection in use. What happens goes through `watch_chat`.
#[tauri::command]
pub fn send_message(
    app: AppHandle,
    chat: State<'_, Chat>,
    text: String,
    selected_part: Option<String>,
) -> Result<(), Failure> {
    let question = chat.start(text, selected_part)?;
    let chat = chat.inner().clone();
    async_runtime::spawn(async move {
        let connection = app.state::<ConnectionDesk>().chosen().await;
        let (queue, keeper) = (app.state::<SceneQueue>(), app.state::<Keeper>());
        chat.ask(&queue, &keeper, question, connection).await;
    });
    Ok(())
}

/// Stops the request that is running. When it returns, the model is as it was before.
#[tauri::command]
pub async fn cancel_message(chat: State<'_, Chat>) -> Result<(), Failure> {
    chat.cancel().await;
    Ok(())
}

/// Lets the user pick a file, and writes the conversation there. Tells whether it was saved.
#[tauri::command]
pub async fn save_conversation(
    window: WebviewWindow,
    chat: State<'_, Chat>,
    keeper: State<'_, Keeper>,
    texts: DialogTexts,
) -> Result<bool, Failure> {
    let folder = keeper.ask(open_folder).await?;
    let Some(path) = pick_new_file(&window, &texts, folder, EXTENSION).await else {
        return Ok(false);
    };
    let text = chat
        .describe()
        .map_err(|_| Failure::stopped("the part that keeps the conversation"))?;
    replace_file(&path, text.as_bytes()).map_err(ProjectError::Write)?;
    Ok(true)
}
