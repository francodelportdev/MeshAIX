use std::future::pending;

use meshaix_agent::{Limits, Memory, Request, Run, run_request};
use meshaix_scene::SceneQueue;
use serde_json::{Value, json};

use crate::client::{raw, wait};
use crate::server::{Reply, Server, call, cube, say};

/// Asks for something, and remembers it as the app does.
fn ask(server: &Server, queue: &SceneQueue, memory: &mut Memory, text: &str) -> Run {
    let before = memory.clone();
    let request = Request {
        text,
        selected_part: None,
        memory: &before,
    };
    let limits = Limits::default();
    let client = server.client();
    let run = run_request(&client, queue, request, limits, pending(), |_| {});
    let run = wait(run).expect("a run");
    memory.remember(&request, &run);
    run
}

/// What the model got with the last request.
fn last_message(server: &Server) -> Value {
    let received = server.received();
    let messages = received.last().expect("a request").body["messages"].clone();
    let messages = messages.as_array().expect("messages");
    let asked = messages.iter().find(|message| message["role"] == "user");
    let content = asked.expect("a message")["content"].as_str().expect("text");
    serde_json::from_str(content).expect("JSON")
}

#[test]
fn sends_the_earlier_requests_and_the_open_model() {
    let server = Server::start(vec![
        Reply::Answer(call(&[("set_parts", cube("Tapa"))])),
        Reply::Answer(say("Hice la tapa")),
        Reply::Answer(say("Más alta")),
    ]);
    let queue = SceneQueue::start().expect("queue");
    let mut memory = Memory::default();
    ask(&server, &queue, &mut memory, "una tapa");
    ask(&server, &queue, &mut memory, "más alto");
    let message = last_message(&server);
    assert_eq!(message["text"], "más alto");
    assert_eq!(message["open_model"][0]["name"], "Tapa");
    assert_eq!(
        message["earlier_requests"],
        json!([{
            "text": "una tapa", "your_answer": "Hice la tapa", "ending": "finished",
            "changed_parts": ["Tapa"], "deleted_parts": []
        }])
    );
}

#[test]
fn forgets_the_oldest_requests_but_never_the_open_model() {
    let long = "palabra ".repeat(400);
    let mut replies = vec![Reply::Answer(call(&[("set_parts", cube("Tapa"))]))];
    replies.extend((0..30).map(|_| Reply::Answer(say(&long))));
    let server = Server::start(replies);
    let queue = SceneQueue::start().expect("queue");
    let mut memory = Memory::default();
    for number in 0..30 {
        ask(
            &server,
            &queue,
            &mut memory,
            &format!("pedido {number} {long}"),
        );
    }
    let message = last_message(&server);
    let earlier = message["earlier_requests"].as_array().expect("requests");
    assert!((2..10).contains(&earlier.len()), "{}", earlier.len());
    let last = earlier.last().expect("a request")["text"].as_str();
    assert!(last.expect("text").starts_with("pedido 28 "));
    assert!(message["earlier_requests"].to_string().len() < 10_000);
    assert_eq!(message["open_model"][0]["name"], "Tapa");
}

#[test]
fn remembers_what_stayed_after_a_failure_but_not_what_nobody_heard() {
    let server = Server::start(vec![
        raw(401, "no"),
        Reply::Answer(call(&[("set_parts", cube("Tapa"))])),
        raw(401, "no"),
        Reply::Answer(say("Listo")),
    ]);
    let queue = SceneQueue::start().expect("queue");
    let mut memory = Memory::default();
    for text in ["uno", "dos", "tres"] {
        ask(&server, &queue, &mut memory, text);
    }
    let earlier = &last_message(&server)["earlier_requests"];
    assert_eq!(earlier.as_array().map(Vec::len), Some(1));
    assert_eq!(earlier[0]["text"], "dos");
    assert_eq!(earlier[0]["changed_parts"], json!(["Tapa"]));
    assert!(
        earlier[0]["ending"]
            .as_str()
            .expect("text")
            .starts_with("stopped")
    );
}
