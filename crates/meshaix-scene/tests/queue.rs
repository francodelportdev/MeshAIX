use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use meshaix_scene::{
    ChangedParts, Checkpoint, Edit, ErrorCode, OpenRequest, Opening, Progress, SavedModel, Scene,
    SceneError, SceneQueue,
};
use serde_json::{Value, json};

type Outcome = Result<ChangedParts, SceneError>;

const CANCELLED: &str = "the request was cancelled. Nothing was changed";
/// Far more than any of these requests needs.
const PATIENCE: Duration = Duration::from_secs(30);

fn queue() -> SceneQueue {
    SceneQueue::start().expect("queue")
}

fn cube(height: f64) -> Value {
    json!({ "op": "box", "size": [1, 1, height] })
}

/// Takes about a second, so other requests arrive while it runs.
fn slow() -> Value {
    json!({
        "op": "radial_array", "count": 50,
        "shape": { "op": "sphere", "radius": 0.5, "segments": 32, "scale": [1, 0.3, 0.6] }
    })
}

/// Takes longer than the time limit of a part.
fn endless() -> Value {
    serde_json::from_str(include_str!("../../../examples/too-slow.json")).expect("recipe")
}

fn create(name: &str, shape: &Value) -> String {
    json!({ "parts": [{ "name": name, "shape": shape }] }).to_string()
}

fn change(part: &str, shape: &Value) -> String {
    json!({ "parts": [{ "part_id": part, "shape": shape }] }).to_string()
}

fn set_parts(queue: &SceneQueue, request: String) -> Receiver<Outcome> {
    let (reply, outcome) = channel();
    queue.edit(Edit::SetParts, request, move |result| {
        let changed = result.map(|response| response.changed);
        reply.send(changed).expect("reply");
    });
    outcome
}

fn open_parts(queue: &SceneQueue, request: String) -> Receiver<Outcome> {
    open_since(queue, request, queue.checkpoint())
}

fn open_since(queue: &SceneQueue, request: String, since: Checkpoint) -> Receiver<Outcome> {
    let (reply, outcome) = channel();
    let request = OpenRequest {
        parts: request,
        ..Default::default()
    };
    queue.open(request, since, move |result| {
        let changed = result.map(|response| response.changed);
        reply.send(changed).expect("reply");
    });
    outcome
}

/// Opens a saved model. The second one receives how much is built.
fn open_saved(
    queue: &SceneQueue,
    saved: SavedModel,
    opening: Opening,
) -> (Receiver<Outcome>, Receiver<Progress>) {
    let (reply, outcome) = channel();
    let (tell, progress) = channel();
    queue.open_saved(
        saved,
        opening,
        move |built| tell.send(built).expect("progress"),
        move |result| {
            let changed = result.map(|response| response.changed);
            reply.send(changed).expect("reply");
        },
    );
    (outcome, progress)
}

/// A quick part, two that copy it, and one that takes longer than the time limit of a part.
fn slow_project() -> SavedModel {
    let mut scene = Scene::default();
    let parts = json!({ "parts": [
        { "name": "Box", "shape": cube(1.0) },
        { "name": "Copy", "same_as": "box" },
        { "name": "Other copy", "same_as": "box" },
        { "name": "Slow", "shape": cube(2.0) }
    ] });
    scene.set_parts(&parts.to_string()).expect("parts");
    let mut saved = scene.to_saved();
    saved.shapes[3].shape = Some(endless());
    saved
}

fn wait(outcome: &Receiver<Outcome>) -> Outcome {
    outcome.recv_timeout(PATIENCE).expect("an answer")
}

fn error(outcome: &Receiver<Outcome>) -> String {
    wait(outcome).expect_err("it should fail").to_string()
}

fn aliases(queue: &SceneQueue) -> Vec<String> {
    let scene = queue.scene();
    scene
        .parts()
        .iter()
        .map(|part| part.alias.clone())
        .collect()
}

#[test]
fn applies_two_requests_sent_at_once() {
    let queue = queue();
    let first = set_parts(&queue, create("Slow", &slow()));
    let second = set_parts(&queue, create("Quick", &cube(1.0)));
    assert!(queue.scene().parts().is_empty(), "sending must not wait");

    assert_eq!(wait(&second).expect("second").parts[0].alias, "quick");
    let first = first.try_recv().expect("the first one answers before");
    assert_eq!(first.expect("first").parts[0].alias, "slow");
    assert_eq!(aliases(&queue), ["slow", "quick"]);
}

#[test]
fn applies_requests_in_the_order_they_arrive() {
    let queue = queue();
    let mut outcomes = vec![set_parts(&queue, create("Box", &cube(1.0)))];
    // Each one needs the part of the first, and the last one must win.
    outcomes
        .extend((2..=50).map(|height| set_parts(&queue, change("box", &cube(f64::from(height))))));
    for outcome in &outcomes {
        assert!(wait(outcome).is_ok());
    }
    assert_eq!(queue.scene().parts()[0].recipe.as_ref(), &cube(50.0));
}

#[test]
fn a_failure_does_not_stop_the_next_ones() {
    let queue = queue();
    let good = set_parts(&queue, create("Lid", &cube(1.0)));
    let bad = set_parts(&queue, create("Broken", &cube(-1.0)));
    let last = set_parts(&queue, create("Handle", &cube(1.0)));

    assert!(wait(&good).is_ok());
    assert!(error(&bad).starts_with("parts[0] \"Broken\": shape.size[2]"));
    assert!(wait(&last).is_ok());
    assert_eq!(aliases(&queue), ["lid", "handle"]);
}

#[test]
fn cancelling_stops_the_current_request_and_empties_the_queue() {
    let queue = queue();
    let done = set_parts(&queue, create("Done", &cube(1.0)));
    assert!(wait(&done).is_ok());
    let running = set_parts(&queue, create("Running", &endless()));
    let waiting = set_parts(&queue, create("Waiting", &cube(1.0)));
    std::thread::sleep(Duration::from_millis(200));

    let start = Instant::now();
    queue.cancel();
    let after = set_parts(&queue, create("After", &cube(1.0)));
    assert_eq!(error(&running), CANCELLED);
    assert_eq!(error(&waiting), CANCELLED);
    assert!(wait(&after).is_ok());
    // It would take 5 s to reach the time limit.
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(aliases(&queue), ["done", "after"]);
}

#[test]
fn opening_a_model_cancels_the_requests_of_the_old_one() {
    let queue = queue();
    let old = set_parts(&queue, create("Old", &endless()));
    let new = open_parts(&queue, create("New", &cube(1.0)));
    assert_eq!(error(&old), CANCELLED);
    assert!(wait(&new).is_ok());
    assert_eq!(aliases(&queue), ["new"]);
}

#[test]
fn does_not_open_over_a_change_that_nobody_asked_about() {
    let queue = queue();
    let since = queue.checkpoint();
    // It is still running, so the model on screen does not have it yet.
    let change = set_parts(&queue, create("Slow", &slow()));
    let refused = open_since(&queue, create("New", &cube(1.0)), since);
    let error = wait(&refused).expect_err("it should fail");
    assert_eq!(error.code, ErrorCode::ModelChanged);
    assert!(wait(&change).is_ok(), "nothing was cancelled");
    assert_eq!(aliases(&queue), ["slow"]);

    assert!(wait(&open_parts(&queue, create("New", &cube(1.0)))).is_ok());
    assert_eq!(aliases(&queue), ["new"]);
}

#[test]
fn tells_how_much_of_a_saved_model_is_built() {
    let queue = queue();
    let mut saved = slow_project();
    saved.shapes[3].shape = Some(cube(2.0));
    let (outcome, progress) = open_saved(&queue, saved, queue.start_opening(queue.checkpoint()));
    assert!(wait(&outcome).is_ok());
    let progress: Vec<Progress> = progress.try_iter().collect();
    let total = 2;
    let expected = [0, 1, 2].map(|built| Progress { built, total });
    assert_eq!(progress, expected, "the copies are not built");
}

#[test]
fn cancels_a_model_that_is_opening_and_keeps_the_changes() {
    let queue = queue();
    assert!(wait(&set_parts(&queue, create("Old", &cube(1.0)))).is_ok());
    let opening = queue.start_opening(queue.checkpoint());
    let (opened, progress) = open_saved(&queue, slow_project(), opening);
    let after = set_parts(&queue, create("Change", &cube(1.0)));
    // By then, the slow part is being built.
    while progress.recv_timeout(PATIENCE).expect("progress").built < 1 {}

    let start = Instant::now();
    queue.cancel_opening();
    let (done, pending) = channel();
    queue.after_pending(move || done.send(()).expect("done"));
    pending.recv_timeout(PATIENCE).expect("nothing pending");
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(error(&opened), CANCELLED);
    assert!(wait(&after).is_ok());
    assert_eq!(aliases(&queue), ["old", "change"]);
}

#[test]
fn cancels_a_model_before_its_file_is_read() {
    let queue = queue();
    let opening = queue.start_opening(queue.checkpoint());
    queue.cancel_opening();
    let change = set_parts(&queue, create("Slow", &slow()));
    let (opened, _) = open_saved(&queue, SavedModel::default(), opening);
    assert_eq!(error(&opened), CANCELLED);
    assert!(wait(&change).is_ok(), "the change was not cancelled");

    let first = queue.start_opening(queue.checkpoint());
    let second = queue.start_opening(queue.checkpoint());
    assert_eq!(
        error(&open_saved(&queue, slow_project(), first).0),
        CANCELLED
    );
    assert!(wait(&open_saved(&queue, SavedModel::default(), second).0).is_ok());
}
