use meshaix_geometry::encode_maix;
use meshaix_project::Source;
use meshaix_scene::{
    Checkpoint, Edit, OpenRequest, PartNames, PartPose, Response, SceneError, SceneQueue,
};
use serde::Deserialize;
use serde_json::Value;
use tauri::State;
use tauri::ipc::{self, Channel};

use crate::chat::Chat;
use crate::failure::Failure;
use crate::keeper::Keeper;

/// The answer to a request about the model: the version where it is done.
///
/// What changed goes through `watch_scene`.
pub type Outcome = Result<u64, Failure>;

// These commands are not async, because async ones may start out of order.
// They only queue the request, and the answer goes through the channel.

/// A model to open that does not come from a file.
#[derive(Deserialize)]
pub struct NewModel {
    /// What to call the project.
    name: String,
    /// The parts to create, as `set_parts` takes them.
    request: String,
    materials: Vec<Value>,
    names: PartNames,
}

/// Sends the whole model now, and then every change of it, whoever makes it.
#[tauri::command]
pub fn watch_scene(queue: State<'_, SceneQueue>, updates: Channel<Response>) {
    send_changes(&queue, updates);
}

/// Sends the model and its changes to a page, in place of the one before.
pub fn send_changes(queue: &SceneQueue, updates: Channel<Response>) {
    queue.watch(move |response| {
        if let Err(error) = updates.send(response) {
            eprintln!("could not show a change of the model: {error}");
        }
    });
}

/// Cancels everything and replaces the whole model with new parts, as a project without a file.
///
/// `since` is the one of `would_lose_changes`. It fails if something else was asked after it.
#[tauri::command]
pub fn open_parts(
    queue: State<'_, SceneQueue>,
    keeper: State<'_, Keeper>,
    chat: State<'_, Chat>,
    model: NewModel,
    since: Checkpoint,
    outcome: Channel<Outcome>,
) {
    show_new(&queue, &keeper, &chat, model, since, outcome);
}

/// Builds a model that does not come from a file, and follows it if it opens.
pub fn show_new(
    queue: &SceneQueue,
    keeper: &Keeper,
    chat: &Chat,
    model: NewModel,
    since: Checkpoint,
    outcome: Channel<Outcome>,
) {
    let request = OpenRequest {
        parts: model.request,
        materials: model.materials,
        names: model.names,
    };
    let (keeper, chat) = (keeper.clone(), chat.clone());
    queue.open(request, since, move |result| {
        if let Ok(response) = &result {
            keeper.open(Source::named(Some(model.name)), response.scene.clone());
            chat.clear();
        }
        send(
            &outcome,
            result
                .map(|response| response.version)
                .map_err(Failure::from),
        );
    });
}

/// Changes the open model. It is one step to undo.
#[tauri::command]
pub fn edit_scene(
    queue: State<'_, SceneQueue>,
    keeper: State<'_, Keeper>,
    edit: Edit,
    request: String,
    outcome: Channel<Outcome>,
) {
    queue.edit(edit, request, finish_change(&keeper, outcome));
}

/// Goes back one step.
#[tauri::command]
pub fn undo(queue: State<'_, SceneQueue>, keeper: State<'_, Keeper>, outcome: Channel<Outcome>) {
    queue.undo(finish_change(&keeper, outcome));
}

/// Repeats the last step that was undone.
#[tauri::command]
pub fn redo(queue: State<'_, SceneQueue>, keeper: State<'_, Keeper>, outcome: Channel<Outcome>) {
    queue.redo(finish_change(&keeper, outcome));
}

/// Saves the model that a change left, and answers to the page.
pub fn finish_change(
    keeper: &Keeper,
    outcome: Channel<Outcome>,
) -> impl FnOnce(Result<Response, SceneError>) + Send + 'static {
    let keeper = keeper.clone();
    move |result| {
        if let Ok(response) = &result {
            keeper.store(response.scene.clone());
        }
        send(
            &outcome,
            result
                .map(|response| response.version)
                .map_err(Failure::from),
        );
    }
}

/// Answers to the page.
pub fn send(channel: &Channel<Outcome>, result: Outcome) {
    if let Err(error) = channel.send(result) {
        eprintln!("could not answer a request: {error}");
    }
}

/// Stops the model that is opening. The one on screen stays, with its changes.
#[tauri::command]
pub fn cancel_opening(queue: State<'_, SceneQueue>) {
    queue.cancel_opening();
}

/// Tells where a move, turn or scale would leave the parts, while the user drags a control.
#[tauri::command]
pub async fn preview_transform(
    queue: State<'_, SceneQueue>,
    request: String,
) -> Result<Vec<PartPose>, Failure> {
    Ok(queue.scene().preview_transform(&request)?)
}

/// Sends a mesh in the MAIX binary format, or nothing if a later request already replaced it.
#[tauri::command]
pub async fn part_mesh(
    queue: State<'_, SceneQueue>,
    mesh_id: u64,
) -> Result<ipc::Response, String> {
    let scene = queue.scene();
    let Some(mesh) = scene.find_mesh(mesh_id) else {
        return Ok(ipc::Response::new(Vec::new()));
    };
    let bytes = encode_maix(mesh).map_err(|error| error.to_string())?;
    Ok(ipc::Response::new(bytes))
}
