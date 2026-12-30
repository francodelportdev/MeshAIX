use meshaix_geometry::encode_maix;
use meshaix_scene::{Edit, ErrorCode, OpenRequest, PartNames, Response, SceneError, SceneQueue};
use serde::Serialize;
use serde_json::Value;
use tauri::State;
use tauri::ipc::{self, Channel};

type Outcome = Result<Response, Failure>;

/// Why a request failed. The interface explains the code, and shows the detail folded.
#[derive(Clone, Serialize)]
pub struct Failure {
    code: ErrorCode,
    detail: String,
}

// These commands are not async, because async ones may start out of order.
// They only queue the request, and the answer goes through the channel.

/// Cancels everything and replaces the whole model with new parts.
#[tauri::command]
pub fn open_parts(
    queue: State<'_, SceneQueue>,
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
    queue.open(request, move |result| send(&outcome, result));
}

/// Changes the open model. It is one step to undo.
#[tauri::command]
pub fn edit_scene(
    queue: State<'_, SceneQueue>,
    edit: Edit,
    request: String,
    outcome: Channel<Outcome>,
) {
    queue.edit(edit, request, move |result| send(&outcome, result));
}

/// Goes back one step.
#[tauri::command]
pub fn undo(queue: State<'_, SceneQueue>, outcome: Channel<Outcome>) {
    queue.undo(move |result| send(&outcome, result));
}

/// Repeats the last step that was undone.
#[tauri::command]
pub fn redo(queue: State<'_, SceneQueue>, outcome: Channel<Outcome>) {
    queue.redo(move |result| send(&outcome, result));
}

fn send(channel: &Channel<Outcome>, result: Result<Response, SceneError>) {
    let outcome = result.map_err(|error| Failure {
        code: error.code,
        detail: error.to_string(),
    });
    if let Err(error) = channel.send(outcome) {
        eprintln!("could not answer a request: {error}");
    }
}

/// Stops the current request and empties the queue.
#[tauri::command]
pub fn cancel_parts(queue: State<'_, SceneQueue>) {
    queue.cancel();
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
