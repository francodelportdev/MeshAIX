use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use meshaix_project::{DraftSummary, Session, Source, Status};
use meshaix_scene::{Checkpoint, ErrorCode, Opening, Progress, SavedModel, SceneQueue};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{
    AppHandle, CloseRequestApi, Emitter, Manager, State, WebviewWindow, Window, async_runtime,
};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use crate::chat::Chat;
use crate::failure::Failure;
use crate::keeper::{Keeper, report};
use crate::scene::{Outcome, send};
use crate::window::PageReady;

const EXTENSION: &str = "meshaix";
/// Tells the page that the user wants to close the window, and that something would be lost.
const CLOSE_BLOCKED: &str = "close-blocked";
/// A model with many quick parts would send thousands of messages.
const PROGRESS_PAUSE: Duration = Duration::from_millis(100);

/// The file that the user picked to open. The page cannot name any other, only recent ones.
#[derive(Default)]
pub struct PickedFile(Mutex<Option<PathBuf>>);

impl PickedFile {
    /// Gives the file without taking it, because the page opens it again if the model changed.
    fn path(&self) -> Option<PathBuf> {
        let path = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        path.clone()
    }
}

/// What to open.
#[derive(Deserialize)]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum Origin {
    New,
    Picked,
    Recent { path: String },
    Draft,
}

/// What the page needs to know before opening another project.
#[derive(Serialize)]
pub struct Leaving {
    /// Nothing else can open until its request ends.
    pub is_agent_working: bool,
    pub is_lost: bool,
    /// Opening fails if something else was asked after this.
    pub since: Checkpoint,
}

/// The words of a file dialog in the language of the app.
#[derive(Deserialize)]
pub struct DialogTexts {
    title: String,
    file_type: String,
    /// The name to suggest for a new file.
    file_name: String,
}

/// Sends the status of the project now and every time that it changes.
#[tauri::command]
pub fn watch_project(keeper: State<'_, Keeper>, updates: Channel<Status>) {
    keeper.watch(updates);
}

/// Opens another project in place of the one on screen, unless it fails.
///
/// `since` is the one of `would_lose_changes`. It fails if something else was asked after it.
#[tauri::command]
pub fn open_project(
    app: AppHandle,
    keeper: State<'_, Keeper>,
    origin: Origin,
    since: Checkpoint,
    progress: Channel<Progress>,
    outcome: Channel<Outcome>,
) {
    // Before reading the file, so it can be cancelled from now on.
    let opening = app.state::<SceneQueue>().start_opening(since);
    let picked = app.state::<PickedFile>().path();
    let shared = keeper.inner().clone();
    let chat = app.state::<Chat>().inner().clone();
    keeper.run(move |session| match read(session, origin, picked) {
        Ok(project) => {
            let queue = app.state::<SceneQueue>();
            show(&queue, (shared, chat), project, opening, progress, outcome);
        }
        Err(failure) => send(&outcome, Err(failure)),
    });
}

/// Reads what the page asked to open. `picked` is the file that the user chose, if any.
pub fn read(
    session: &mut Session,
    origin: Origin,
    picked: Option<PathBuf>,
) -> Result<(SavedModel, Source), Failure> {
    let path = match origin {
        Origin::New => return Ok((SavedModel::default(), Source::named(None))),
        Origin::Draft => {
            return session
                .recover()?
                .ok_or_else(|| Failure::not_found("there is no draft to recover"));
        }
        Origin::Picked => picked.ok_or_else(|| Failure::not_found("no file was picked"))?,
        Origin::Recent { path } if session.is_recent(&path) => path.into(),
        Origin::Recent { path } => {
            return Err(Failure::not_found(&format!("{path} is not a recent file")));
        }
    };
    Ok(Session::read(&path)?)
}

/// Builds a project that was read, and follows it if it opens.
pub fn show(
    queue: &SceneQueue,
    (keeper, chat): (Keeper, Chat),
    (saved, source): (SavedModel, Source),
    opening: Opening,
    progress: Channel<Progress>,
    outcome: Channel<Outcome>,
) {
    queue.open_saved(
        saved,
        opening,
        report_progress(progress),
        move |result| match result {
            Ok(response) => {
                keeper.open(source, response.scene.clone());
                chat.clear();
                send(&outcome, Ok(response.version));
            }
            Err(error) => {
                let can_open = matches!(
                    error.code,
                    ErrorCode::Cancelled
                        | ErrorCode::ModelChanged
                        | ErrorCode::AgentWorking
                        | ErrorCode::EngineStopped
                );
                keeper.run(move |session| {
                    if can_open {
                        session.give_back(source);
                    } else {
                        session.set_aside(source);
                    }
                });
                send(&outcome, Err(error.into()));
            }
        },
    );
}

/// Tells the page how much is built, at first, at the end and a few times per second.
fn report_progress(updates: Channel<Progress>) -> impl Fn(Progress) + Send + 'static {
    let last_sent = Cell::new(None);
    move |progress| {
        let is_recent = last_sent
            .get()
            .is_some_and(|sent: Instant| sent.elapsed() < PROGRESS_PAUSE);
        if is_recent && progress.built < progress.total {
            return;
        }
        last_sent.set(Some(Instant::now()));
        if let Err(error) = updates.send(progress) {
            eprintln!("could not show how much is built: {error}");
        }
    }
}

/// Lets the user pick a file to open. Tells whether there is one.
#[tauri::command]
pub async fn pick_project(
    window: WebviewWindow,
    keeper: State<'_, Keeper>,
    picked: State<'_, PickedFile>,
    texts: DialogTexts,
) -> Result<bool, Failure> {
    let folder = keeper.ask(open_folder).await?;
    let dialog = file_dialog(&window, &texts, folder, EXTENSION);
    let path = wait_for(|done| dialog.pick_file(done)).await;
    let has_path = path.is_some();
    *picked.0.lock().unwrap_or_else(PoisonError::into_inner) = path;
    Ok(has_path)
}

/// Writes the project in its file now. The status tells whether it worked.
#[tauri::command]
pub async fn save_project(keeper: State<'_, Keeper>, replaces: bool) -> Result<(), Failure> {
    keeper
        .ask(move |session| report(session.save(replaces)))
        .await
}

/// Lets the user pick where to save the project. Tells whether it was saved there.
#[tauri::command]
pub async fn save_project_as(
    window: WebviewWindow,
    keeper: State<'_, Keeper>,
    texts: DialogTexts,
) -> Result<bool, Failure> {
    let folder = keeper.ask(open_folder).await?;
    let Some(path) = pick_new_file(&window, &texts, folder, EXTENSION).await else {
        return Ok(false);
    };
    let cleaned = keeper.ask(move |session| session.save_as(&path)).await??;
    report(cleaned);
    Ok(true)
}

/// Lets the user pick where to write a file, and completes its name with the extension.
pub async fn pick_new_file(
    window: &WebviewWindow,
    texts: &DialogTexts,
    mut folder: Option<PathBuf>,
    extension: &str,
) -> Option<PathBuf> {
    let mut name = format!("{}.{extension}", file_name(&texts.file_name));
    loop {
        let dialog = file_dialog(window, texts, folder, extension).set_file_name(&name);
        let path = wait_for(|done| dialog.save_file(done)).await?;
        let Some(complete) = add_extension(&path, extension) else {
            return Some(path);
        };
        if !complete.exists() {
            return Some(complete);
        }
        // The dialog asked about replacing another name, so it has to ask again about this one.
        folder = complete.parent().map(Path::to_owned);
        name = complete
            .file_name()
            .map_or(name, |name| name.to_string_lossy().into_owned());
    }
}

/// Tells whether opening another project would lose something, when every change is done.
#[tauri::command]
pub async fn would_lose_changes(
    queue: State<'_, SceneQueue>,
    keeper: State<'_, Keeper>,
    chat: State<'_, Chat>,
) -> Result<Leaving, Failure> {
    find_losses(&queue, &keeper, &chat).await
}

/// Waits for the changes, and tells whether another project would take something with it.
pub async fn find_losses(
    queue: &SceneQueue,
    keeper: &Keeper,
    chat: &Chat,
) -> Result<Leaving, Failure> {
    // Before the rest, because a request that ends in the meantime may leave changes to lose.
    let is_agent_working = chat.is_working();
    // Before waiting, so what arrives in the meantime counts as new.
    let since = queue.checkpoint();
    let (done, mut pending) = async_runtime::channel::<()>(1);
    // Dropping the sender is what wakes the one who waits.
    queue.after_pending(move || drop(done));
    pending.recv().await;
    let is_lost = keeper.ask(would_lose).await?;
    Ok(Leaving {
        is_agent_working,
        is_lost,
        since,
    })
}

/// Describes what the app was doing when it closed without warning, if it can be recovered.
#[tauri::command]
pub async fn abandoned_draft(keeper: State<'_, Keeper>) -> Result<Option<DraftSummary>, Failure> {
    let draft = keeper.ask(|session| session.abandoned_draft()).await?;
    Ok(draft.unwrap_or_else(|error| {
        report(Err(error));
        None
    }))
}

/// Deletes the draft that `abandoned_draft` describes.
#[tauri::command]
pub async fn discard_draft(keeper: State<'_, Keeper>) -> Result<(), Failure> {
    keeper
        .ask(|session| report(session.discard_abandoned()))
        .await
}

/// Closes the app without the changes that are not in a file.
#[tauri::command]
pub async fn close_without_saving(
    window: WebviewWindow,
    keeper: State<'_, Keeper>,
) -> Result<(), Failure> {
    keeper.ask(|session| report(session.end())).await?;
    close(&window.as_ref().window());
    Ok(())
}

/// Closes the window only if nothing would be lost and the agent is not working. If not, the page
/// asks.
pub fn check_before_closing(window: &Window, api: &CloseRequestApi) {
    // Without the page nobody could answer. The draft stays, and the app offers it next time.
    if !window.state::<PageReady>().is_ready() {
        return;
    }
    api.prevent_close();
    let (queue, keeper) = (window.state::<SceneQueue>(), window.state::<Keeper>());
    if window.state::<Chat>().is_working() {
        ask_before_closing(window);
        return;
    }
    let window = window.clone();
    settle(&queue, &keeper, move |is_lost| {
        if is_lost {
            ask_before_closing(&window);
        } else {
            close(&window);
        }
    });
}

fn ask_before_closing(window: &Window) {
    if let Err(error) = window.emit(CLOSE_BLOCKED, ()) {
        eprintln!("could not ask before closing: {error}");
    }
}

/// Waits for the changes, and tells whether closing now would lose something.
///
/// It does not wait for a project that is opening: it cancels it.
pub fn settle(queue: &SceneQueue, keeper: &Keeper, done: impl FnOnce(bool) + Send + 'static) {
    let keeper = keeper.clone();
    queue.cancel_opening();
    queue.after_pending(move || keeper.run(move |session| done(would_lose(session))));
}

/// Waits until every change is written, or until `patience` ends. Tells whether all of them are.
///
/// It does not wait for a project that is opening: it cancels it.
pub fn finish_pending(queue: &SceneQueue, keeper: &Keeper, patience: Duration) -> bool {
    let (done, written) = mpsc::channel();
    let keeper = keeper.clone();
    queue.cancel_opening();
    queue.after_pending(move || {
        // Dropping the sender is what wakes the one who waits.
        keeper.run(move |_| drop(done));
    });
    written.recv_timeout(patience) == Err::<(), _>(RecvTimeoutError::Disconnected)
}

fn close(window: &Window) {
    if let Err(error) = window.destroy() {
        eprintln!("could not close the window: {error}");
    }
}

fn would_lose(session: &mut Session) -> bool {
    let (is_lost, cleaned) = session.would_lose();
    report(cleaned);
    is_lost
}

/// The folder of the open project, if it has a file.
pub fn open_folder(session: &mut Session) -> Option<PathBuf> {
    session.path()?.parent().map(Path::to_owned)
}

fn file_dialog(
    window: &WebviewWindow,
    texts: &DialogTexts,
    folder: Option<PathBuf>,
    extension: &str,
) -> FileDialogBuilder<tauri::Wry> {
    let dialog = window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(&texts.title)
        .add_filter(&texts.file_type, &[extension]);
    let paths = window.path();
    let usual = || paths.document_dir().or_else(|_| paths.home_dir()).ok();
    match folder.or_else(usual) {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

async fn wait_for(ask: impl FnOnce(Box<dyn FnOnce(Option<FilePath>) + Send>)) -> Option<PathBuf> {
    let (reply, mut answer) = async_runtime::channel(1);
    ask(Box::new(move |path| {
        if reply.try_send(path).is_err() {
            eprintln!("nobody waits for the file that was picked");
        }
    }));
    answer.recv().await.flatten()?.into_path().ok()
}

/// The path with its extension, if it was missing.
fn add_extension(path: &Path, extension: &str) -> Option<PathBuf> {
    let has_it = path
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension));
    if has_it {
        return None;
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(extension);
    Some(name.into())
}

/// A name that every system accepts for a file.
fn file_name(name: &str) -> String {
    let is_forbidden = |letter: char| letter.is_control() || r#"/\:*?"<>|"#.contains(letter);
    name.replace(is_forbidden, "-").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn tells_the_start_and_the_end_of_an_opening_but_not_every_part() {
        let sent = Arc::new(Mutex::new(0));
        let updates = Channel::new({
            let sent = sent.clone();
            move |_| {
                *sent.lock().expect("sent") += 1;
                Ok(())
            }
        });
        let report = report_progress(updates);
        for built in 0..=2_000 {
            report(Progress {
                built,
                total: 2_000,
            });
        }
        let sent = *sent.lock().expect("sent");
        assert!((2..100).contains(&sent), "{sent} messages");
    }

    #[test]
    fn adds_the_extension_only_if_it_is_missing() {
        let complete = |path| add_extension(Path::new(path), EXTENSION);
        assert_eq!(complete("/a/boat"), Some("/a/boat.meshaix".into()));
        assert_eq!(
            complete("/a/boat v1.2"),
            Some("/a/boat v1.2.meshaix".into())
        );
        assert_eq!(complete("/a/boat.meshaix"), None);
        assert_eq!(complete("/a/boat.MESHAIX"), None);
    }

    #[test]
    fn suggests_names_that_every_system_accepts() {
        assert_eq!(file_name("Cofre del tesoro"), "Cofre del tesoro");
        assert_eq!(file_name("a/b: \"c\"?"), "a-b- -c--");
    }
}
