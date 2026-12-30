use meshaix_geometry::encode_maix;
use meshaix_scene::{ChangedParts, PartNames, SceneQueue};
use tauri::State;
use tauri::ipc::{Channel, Response};

type Outcome = Result<ChangedParts, String>;

// These commands are not async, because async ones may start out of order.
// They only queue the request, and the answer goes through the channel.

/// Cancels everything and replaces the whole model with new parts.
#[tauri::command]
pub fn open_parts(
    queue: State<'_, SceneQueue>,
    request: String,
    names: PartNames,
    outcome: Channel<Outcome>,
) {
    queue.open_parts(request, names, move |result| {
        send(&outcome, result.map_err(|error| error.to_string()));
    });
}

/// Creates or changes parts of the open model.
#[tauri::command]
pub fn set_parts(queue: State<'_, SceneQueue>, request: String, outcome: Channel<Outcome>) {
    queue.set_parts(request, move |result| {
        send(&outcome, result.map_err(|error| error.to_string()));
    });
}

/// Moves, turns or scales a part and the ones that follow it.
#[tauri::command]
pub fn transform_part(queue: State<'_, SceneQueue>, request: String, outcome: Channel<Outcome>) {
    queue.transform_part(request, move |result| {
        send(&outcome, result.map_err(|error| error.to_string()));
    });
}

fn send(channel: &Channel<Outcome>, outcome: Outcome) {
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
pub async fn part_mesh(queue: State<'_, SceneQueue>, mesh_id: u64) -> Result<Response, String> {
    let scene = queue.scene();
    let Some(mesh) = scene.find_mesh(mesh_id) else {
        return Ok(Response::new(Vec::new()));
    };
    let bytes = encode_maix(mesh).map_err(|error| error.to_string())?;
    Ok(Response::new(bytes))
}
