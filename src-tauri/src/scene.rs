use std::sync::{Mutex, MutexGuard, PoisonError};

use meshaix_geometry::encode_maix;
use meshaix_scene::{Scene, SetPartsResponse};
use tauri::State;
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Response;

/// The model that is open.
#[derive(Default)]
pub struct SceneState(Mutex<Current>);

#[derive(Default)]
struct Current {
    scene: Scene,
    latest_request: u64,
}

impl SceneState {
    fn lock(&self) -> MutexGuard<'_, Current> {
        // The scene is replaced in one step, so a panic cannot leave it half changed.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self) -> (u64, Scene) {
        let mut current = self.lock();
        current.latest_request += 1;
        (current.latest_request, current.scene.clone())
    }

    fn finish(&self, request: u64, scene: Scene) -> Result<(), String> {
        let mut current = self.lock();
        if request != current.latest_request {
            return Err("a newer request replaced this one. Nothing was changed".to_owned());
        }
        current.scene = scene;
        Ok(())
    }
}

/// Changes a copy of the scene outside the lock, so a slow part never blocks another request.
async fn apply(
    state: &SceneState,
    request: u64,
    mut scene: Scene,
    parts: String,
) -> Result<SetPartsResponse, String> {
    // The engine may take seconds, so it must not run on the thread that draws the window.
    let (scene, response) = spawn_blocking(move || {
        let response = scene.set_parts(&parts).map_err(|error| error.to_string())?;
        Ok::<_, String>((scene, response))
    })
    .await
    .map_err(|error| error.to_string())??;
    state.finish(request, scene)?;
    Ok(response)
}

/// Replaces the whole model with new parts.
#[tauri::command]
pub async fn open_parts(
    state: State<'_, SceneState>,
    request: String,
) -> Result<SetPartsResponse, String> {
    let (number, _) = state.begin();
    apply(&state, number, Scene::default(), request).await
}

/// Creates or changes parts of the open model.
#[tauri::command]
pub async fn set_parts(
    state: State<'_, SceneState>,
    request: String,
) -> Result<SetPartsResponse, String> {
    let (number, scene) = state.begin();
    apply(&state, number, scene, request).await
}

/// Sends the mesh of one part in the MAIX binary format.
#[tauri::command]
pub async fn part_mesh(state: State<'_, SceneState>, part_id: String) -> Result<Response, String> {
    let mesh = state
        .lock()
        .scene
        .find(&part_id)
        .map(|part| part.mesh.clone())
        .ok_or_else(|| format!("there is no part {part_id:?}"))?;
    let bytes = encode_maix(&mesh).map_err(|error| error.to_string())?;
    Ok(Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::SceneState;

    #[test]
    fn a_slow_request_cannot_replace_a_newer_one() {
        let state = SceneState::default();
        let part = r#"{ "parts": [{ "name": "A", "shape": { "op": "box", "size": [1, 1, 1] } }] }"#;
        let (slow, mut old) = state.begin();
        old.set_parts(part).expect("part");
        let (newer, scene) = state.begin();

        assert!(state.finish(newer, scene).is_ok());
        assert!(state.finish(slow, old).is_err());
        assert!(state.lock().scene.parts().is_empty());
    }
}
