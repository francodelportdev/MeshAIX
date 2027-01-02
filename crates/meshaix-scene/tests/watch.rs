use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use meshaix_scene::{ChangeKind, Edit, OpenRequest, Response, SceneError, SceneQueue};
use serde_json::{Value, json};

/// Far more than any of these requests needs.
const PATIENCE: Duration = Duration::from_secs(30);

fn watch(queue: &SceneQueue) -> Receiver<Response> {
    let (tell, updates) = channel();
    // A test may stop listening before the end.
    queue.watch(move |update| drop(tell.send(update)));
    updates
}

fn create(name: &str) -> String {
    json!({ "parts": [{ "name": name, "shape": { "op": "box", "size": [1, 1, 1] } }] }).to_string()
}

fn next(updates: &Receiver<Response>) -> Response {
    updates.recv_timeout(PATIENCE).expect("an update")
}

/// Waits for an answer, and gives its version.
fn version(ask: impl FnOnce(Box<dyn FnOnce(Result<Response, SceneError>) + Send>)) -> Option<u64> {
    let (reply, outcome) = channel();
    ask(Box::new(move |result| {
        reply.send(result).expect("reply");
    }));
    let outcome = outcome.recv_timeout(PATIENCE).expect("an answer");
    outcome.ok().map(|response| response.version)
}

fn names(update: &Response) -> Vec<&str> {
    let parts = update.changed.parts.iter();
    parts.map(|part| &*part.name).collect()
}

#[test]
fn tells_every_change_once_in_order_whoever_makes_it() {
    let queue = SceneQueue::start().expect("queue");
    let updates = watch(&queue);
    let start = next(&updates);
    assert_eq!((start.kind, start.version), (ChangeKind::Whole, 0));

    let request = OpenRequest {
        parts: create("Model"),
        ..Default::default()
    };
    queue.open(request, queue.checkpoint(), |_| {});
    queue.edit(Edit::SetParts, create("User"), |_| {});
    queue.edit(Edit::SetParts, "wrong".to_owned(), |_| {});
    let work = queue.start_work(|_| {}).expect("the work");
    work.edit(Edit::SetParts, create("Agent"), |_| {});
    work.edit(Edit::SetParts, create("Agent 2"), |_| {});
    work.finish(|_| {});
    assert_eq!(version(|reply| queue.undo(reply)), Some(7));

    let all: Vec<Response> = updates.try_iter().collect();
    let versions: Vec<u64> = all.iter().map(|update| update.version).collect();
    assert_eq!(versions, [1, 2, 3, 4, 5, 6, 7], "before the answer");
    let told: Vec<Vec<&str>> = all.iter().map(names).collect();
    let expected: [&[&str]; 7] = [
        &["Model"],
        &["User"],
        &[],
        &["Agent"],
        &["Agent 2"],
        &[],
        &[],
    ];
    assert_eq!(told, expected, "the start and the end have no parts");
    let working: Vec<bool> = all.iter().map(|update| update.is_agent_working).collect();
    assert_eq!(working, [false, false, true, true, true, false, false]);
    assert_eq!(all[0].kind, ChangeKind::Opened);
    assert!(
        all[1..]
            .iter()
            .all(|update| update.kind == ChangeKind::Change)
    );
    assert!(all[5].can_undo && all[6].can_redo);
    assert_eq!(all[6].changed.order.len(), 2);
}

#[test]
fn a_new_watcher_gets_the_whole_model_and_replaces_the_old_one() {
    let queue = SceneQueue::start().expect("queue");
    let old = watch(&queue);
    for name in ["One", "Two"] {
        version(|reply| queue.edit(Edit::SetParts, create(name), reply));
    }
    assert_eq!(old.try_iter().count(), 3);

    let new = watch(&queue);
    let whole = next(&new);
    assert_eq!((whole.kind, whole.version), (ChangeKind::Whole, 2));
    assert_eq!(names(&whole), ["One", "Two"]);
    assert_eq!(whole.changed.order.len(), 2);
    assert!(whole.can_undo);
    let sent = serde_json::to_value(&whole).expect("JSON");
    assert_eq!(
        (&sent["kind"], &sent["version"]),
        (&json!("whole"), &json!(2))
    );
    assert_eq!(sent.get("scene"), None::<&Value>);

    version(|reply| queue.undo(reply));
    assert_eq!(next(&new).version, 3);
    assert!(old.try_recv().is_err());
}

#[test]
fn cancelling_the_agent_tells_how_to_go_back() {
    let queue = SceneQueue::start().expect("queue");
    version(|reply| queue.edit(Edit::SetParts, create("User"), reply));
    let updates = watch(&queue);
    let work = queue.start_work(|_| {}).expect("the work");
    version(|reply| work.edit(Edit::SetParts, create("Agent"), reply));
    assert_eq!(version(|reply| work.cancel(reply)), Some(4));
    let last = updates.try_iter().last().expect("an update");
    assert_eq!((last.version, last.changed.order.len()), (4, 1));
}

#[test]
fn tells_a_page_that_loads_again_whether_the_agent_works() {
    let queue = SceneQueue::start().expect("queue");
    let is_working = || next(&watch(&queue)).is_agent_working;
    assert!(!is_working());
    for end in ["finish", "cancel", "fail"] {
        let work = queue.start_work(|_| {}).expect("the work");
        assert!(is_working(), "{end}");
        match end {
            "finish" => work.finish(|_| {}),
            "cancel" => work.cancel(|_| {}),
            _ => drop(work),
        }
        assert!(!is_working(), "{end}");
    }
}
