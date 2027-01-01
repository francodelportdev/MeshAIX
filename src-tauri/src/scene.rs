use meshaix_geometry::encode_maix;
use meshaix_project::Source;
use meshaix_scene::{Edit, OpenRequest, PartNames, PartPose, Response, SceneError, SceneQueue};
use serde_json::Value;
use tauri::State;
use tauri::ipc::{self, Channel};

use crate::failure::Failure;
use crate::keeper::Keeper;

/// The answer to a request about the model.
pub type Outcome = Result<Response, Failure>;

// These commands are not async, because async ones may start out of order.
// They only queue the request, and the answer goes through the channel.

/// Cancels everything and replaces the whole model with new parts, as a project without a file.
#[tauri::command]
pub fn open_parts(
    queue: State<'_, SceneQueue>,
    keeper: State<'_, Keeper>,
    name: String,
    request: String,
    materials: Vec<Value>,
    names: PartNames,
    outcome: Channel<Outcome>,
) {
    let request = OpenRequest {
        parts: request,
        materials,
        names,
    };
    let keeper = keeper.inner().clone();
    queue.open(request, move |result| {
        if let Ok(response) = &result {
            keeper.open(Source::named(Some(name)), response.scene.clone());
        }
        send(&outcome, result.map_err(Failure::from));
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
fn finish_change(
    keeper: &Keeper,
    outcome: Channel<Outcome>,
) -> impl FnOnce(Result<Response, SceneError>) + Send + 'static {
    let keeper = keeper.clone();
    move |result| {
        if let Ok(response) = &result {
            keeper.store(response.scene.clone());
        }
        send(&outcome, result.map_err(Failure::from));
    }
}

/// Answers to the page.
pub fn send(channel: &Channel<Outcome>, result: Outcome) {
    if let Err(error) = channel.send(result) {
        eprintln!("could not answer a request: {error}");
    }
}

/// Stops the current request and empties the queue.
#[tauri::command]
pub fn cancel_parts(queue: State<'_, SceneQueue>) {
    queue.cancel();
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
