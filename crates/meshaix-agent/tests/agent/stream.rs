use std::future::pending;

use meshaix_agent::{ActivityKind, Ending, Event, Limits, Reason, Run, run_request};
use meshaix_scene::SceneQueue;
use serde_json::{Value, json};

use crate::client::{say_only, wait};
use crate::server::{KEY, Reply, Server, call, cube, say};

/// Writes the pieces of an answer as a server does.
fn lines(pieces: &[Value]) -> String {
    let pieces = pieces.iter().map(|piece| format!("data: {piece}\n\n"));
    pieces.collect()
}

fn delta(delta: Value) -> Value {
    json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": null }], "usage": null })
}

fn end(reason: &str) -> Value {
    json!({ "choices": [{ "index": 0, "delta": {}, "finish_reason": reason }] })
}

fn tool(index: Option<u64>, id: &str, name: &str, arguments: &str) -> Value {
    let function = json!({ "name": name, "arguments": arguments });
    delta(json!({ "tool_calls": [{ "index": index, "id": id, "function": function }] }))
}

/// Runs a request, and gives what the interface would show.
fn run(replies: Vec<Reply>) -> (Run, Vec<String>, Server) {
    let server = Server::start(replies);
    let queue = SceneQueue::start().expect("queue");
    let mut shown = Vec::new();
    let run = wait(run_request(
        &server.client(),
        &queue,
        say_only("un cubo"),
        Limits::default(),
        pending(),
        |event| match event {
            Event::Doing(activity) => shown.push(format!(
                "{:?} {}",
                activity.kind,
                activity.part.unwrap_or_default()
            )),
            Event::Text(text) => shown.push(text.to_owned()),
            Event::Step(_) => {}
        },
    ));
    (run.expect("a run"), shown, server)
}

#[test]
fn joins_the_pieces_of_an_answer() {
    let arguments = cube("Baúl").to_string();
    let (start, rest) = arguments.split_at(arguments.find("shape").expect("shape"));
    let first = [
        delta(json!({ "role": "assistant", "content": "", "reasoning_content": "I " })),
        delta(json!({ "reasoning_content": "think" })),
        delta(json!({ "content": "Aquí " })),
        delta(json!({ "content": "va" })),
        tool(Some(0), "a", "set_parts", ""),
        tool(Some(0), "", "", start),
        tool(Some(0), "", "", rest),
        tool(
            Some(1),
            "b",
            "set_material",
            r##"{"part_id":"baul","color":"#ff0000"}"##,
        ),
        end("tool_calls"),
        json!({ "choices": [], "usage": {
            "prompt_tokens": 70, "completion_tokens": 7,
            "prompt_tokens_details": { "cached_tokens": 5 }
        } }),
    ];
    let first = format!(": keep-alive\n\n{}data: [DONE]\n\n", lines(&first));
    let last = lines(&[delta(json!({ "content": "Listo" })), end("stop")]).replace('\n', "\r\n");
    let (run, shown, server) = run(vec![Reply::Stream(first), Reply::Stream(last)]);

    assert_eq!(run.ending, Ending::Finished);
    assert_eq!(run.conversation.reply, "Listo");
    assert_eq!(run.changes.changed, ["Baúl"]);
    assert_eq!(run.result.scene.parts()[0].material.color, "#ff0000");
    // How much arrives at once depends on the system, but not how each part ends.
    let text = shown.iter().position(|shown| shown == "Aquí va");
    let tool = shown.iter().position(|shown| shown.starts_with("Building"));
    assert!(text < tool && text.is_some(), "{shown:?}");
    assert!(
        shown.ends_with(
            &[
                "Building Baúl",
                "Painting Baúl",
                "Thinking ",
                "Listo",
                "Writing "
            ]
            .map(str::to_owned)
        ),
        "{shown:?}"
    );

    let received = server.received();
    assert_eq!(received[0].body["stream"], true);
    assert_eq!(received[0].body["stream_options"]["include_usage"], true);
    let message = &received[1].body["messages"][2];
    assert_eq!(message["content"], "Aquí va");
    assert_eq!(message["reasoning_content"], "I think");
    assert_eq!(
        message["tool_calls"][0]["function"]["arguments"],
        *arguments
    );
    assert_eq!(message["tool_calls"][1]["id"], "b");
}

#[test]
fn reads_the_tokens_of_the_last_piece() {
    let mut last = end("stop");
    last["usage"] = json!({ "prompt_tokens": 70, "completion_tokens": 7 });
    let body = lines(&[delta(json!({ "content": "Listo" })), last]);
    let (run, ..) = run(vec![Reply::Stream(body)]);
    let usage = run.conversation.usage;
    assert_eq!((usage.total(), usage.is_estimated), (77, false));
}

#[test]
fn tells_apart_calls_that_share_an_index() {
    for index in [Some(0), None] {
        let pieces = [
            tool(index, "a", "set_parts", &cube("Uno").to_string()),
            tool(index, "b", "set_parts", &cube("Dos").to_string()),
            end("tool_calls"),
        ];
        let (run, ..) = run(vec![
            Reply::Stream(lines(&pieces)),
            Reply::Answer(say("Listo")),
        ]);
        assert_eq!(run.changes.changed, ["Uno", "Dos"]);
    }
}

#[test]
fn says_what_stayed_when_the_connection_breaks() {
    let half = lines(&[
        delta(json!({ "content": "Ahora la tapa" })),
        tool(Some(0), "a", "set_parts", &cube("Tapa").to_string()),
    ]);
    for cut in [Reply::Stream(half.clone()), Reply::Broken(half)] {
        let built = Reply::Answer(call(&[("set_parts", cube("Cubo"))]));
        let (run, ..) = run(vec![built, cut]);
        let Ending::Provider(error) = &run.ending else {
            panic!("expected a provider error, got {:?}", run.ending);
        };
        assert_eq!(error.reason, Reason::ConnectionLost);
        assert_eq!(run.changes.changed, ["Cubo"]);
        assert!(run.result.can_undo);
        assert_eq!(run.conversation.usage.total(), 110);
        assert!(run.conversation.is_usage_cut);
    }
}

#[test]
fn reads_an_error_in_the_middle_of_an_answer() {
    let failed = |code: Value| {
        let error = json!({ "error": { "code": code, "message": "no more" }, "choices": [] });
        Reply::Stream(lines(&[delta(json!({ "content": "Ho" })), error]))
    };
    let (retried, shown, _) = run(vec![failed(502.into()), Reply::Answer(say("Listo"))]);
    assert_eq!(retried.ending, Ending::Finished);
    assert!(shown.contains(&format!("{:?} ", ActivityKind::Retrying)));

    let (stopped, ..) = run(vec![failed("broken".into())]);
    let Ending::Provider(error) = stopped.ending else {
        panic!("expected a provider error");
    };
    assert_eq!((error.reason, &*error.problem), (Reason::Other, "no more"));
}

#[test]
fn hides_a_key_that_arrives_in_two_pieces() {
    let (start, rest) = KEY.split_at(9);
    let pieces = [
        delta(json!({ "content": start })),
        delta(json!({ "content": rest })),
        end("stop"),
    ];
    let (run, shown, _) = run(vec![Reply::Stream(lines(&pieces))]);
    assert_eq!(run.conversation.reply, "[key]");
    assert!(!shown.concat().contains(KEY));
    assert!(!json!(run.conversation.messages).to_string().contains(KEY));
}
