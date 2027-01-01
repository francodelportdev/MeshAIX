use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use meshaix_scene::{
    ChangedParts, Checkpoint, Edit, ErrorCode, OpenRequest, SceneError, SceneQueue,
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
