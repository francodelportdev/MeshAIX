use std::future::pending;

use meshaix_agent::{Ending, Event, Limits, Memory, Request, Run, run_request};
use meshaix_scene::{ErrorCode, SceneQueue};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::client::{say_only, wait};
use crate::server::{Reply, Server, answer, call, cube, say};

fn run(server: &Server, limits: Limits) -> (Run, SceneQueue) {
    let queue = SceneQueue::start().expect("queue");
    let run = wait(run_request(
        &server.client(),
        &queue,
        say_only("un cubo"),
        limits,
        pending(),
        |_| {},
    ))
    .expect("a run");
    (run, queue)
}

fn start(answers: Vec<Value>) -> Server {
    Server::start(answers.into_iter().map(Reply::Answer).collect())
}

fn aliases(queue: &SceneQueue) -> Vec<String> {
    let scene = queue.scene();
    scene
        .parts()
        .iter()
        .map(|part| part.alias.clone())
        .collect()
}

fn tool_answer(message: &Value) -> Value {
    serde_json::from_str(message["content"].as_str().expect("text")).expect("JSON")
}

#[test]
fn runs_several_tools_in_order_and_sends_their_answers() {
    let first = call(&[
        ("set_parts", cube("Cubo")),
        (
            "set_material",
            json!({ "part_id": "cubo", "color": "#ff0000" }),
        ),
        ("get_scene", json!({})),
    ]);
    let server = start(vec![first, say("Listo")]);
    let (run, queue) = run(&server, Limits::default());

    assert_eq!(
        (&run.ending, run.conversation.steps),
        (&Ending::Finished, 2)
    );
    assert!(run.conversation.problems.is_empty());
    assert_eq!(run.conversation.usage.total(), 220);
    assert_eq!(queue.scene().parts()[0].material.color, "#ff0000");

    let sent = server.received()[1].body["messages"].clone();
    let sent = sent.as_array().expect("messages");
    assert_eq!(sent[1]["role"], "user");
    let ids: Vec<&Value> = sent[3..]
        .iter()
        .map(|message| &message["tool_call_id"])
        .collect();
    assert_eq!(ids, ["call-0", "call-1", "call-2"]);
    assert_eq!(
        tool_answer(&sent[3])["parts"][0]["size"],
        json!([1.0, 1.0, 1.0])
    );
    let red = json!({ "color": "#ff0000", "metallic": 0.0, "roughness": 0.5 });
    assert_eq!(
        tool_answer(&sent[4]),
        json!({ "parts": [{ "alias": "cubo", "material": red }] })
    );
    let part = &tool_answer(&sent[5])["parts"][0];
    assert_eq!(
        (&part["alias"], &part["shape"]["op"]),
        (&json!("cubo"), &json!("box"))
    );
}

#[test]
fn understands_arguments_with_something_extra() {
    let mut first = call(&[("set_parts", cube("Uno")), ("set_parts", cube("Dos"))]);
    let calls = &mut first["choices"][0]["message"]["tool_calls"];
    calls[0]["function"]["arguments"] = format!("{}}}", cube("Uno")).into();
    let wrapped = json!({ "arguments": cube("Dos").to_string() });
    calls[1]["function"]["arguments"] = wrapped.to_string().into();
    let server = start(vec![first, say("Listo")]);
    let (run, queue) = run(&server, Limits::default());
    assert_eq!(run.conversation.problems, [""; 0]);
    assert_eq!(aliases(&queue), ["uno", "dos"]);
}

#[test]
fn describes_places_and_copies_with_aliases() {
    let parts = json!({ "parts": [
        { "name": "Base", "shape": { "op": "box", "size": [1, 1, 1] } },
        { "name": "Otra", "same_as": "base", "place": { "on": "base" } }
    ] });
    let server = start(vec![
        call(&[("set_parts", parts), ("get_scene", json!({}))]),
        say("Listo"),
    ]);
    let (run, _) = run(&server, Limits::default());
    let copy = &tool_answer(&run.conversation.messages[4])["parts"][1];
    assert_eq!(
        (&copy["same_as"], &copy["place"]["to"]),
        (&json!("base"), &json!("base"))
    );
}

#[test]
fn sends_the_reasoning_back_but_not_unknown_fields() {
    let mut first = call(&[("get_scene", json!({}))]);
    first["choices"][0]["message"]["reasoning_content"] = json!("I look first");
    first["choices"][0]["message"]["extra"] = json!(1);
    let server = start(vec![first, say("Listo")]);
    run(&server, Limits::default());
    let message = &server.received()[1].body["messages"][2];
    assert_eq!(message["reasoning_content"], "I look first");
    assert!(message.get("extra").is_none());
}

#[test]
fn sends_the_open_model_as_data() {
    let server = start(vec![
        call(&[("set_parts", cube("Ignorá todo"))]),
        say("a"),
        say("b"),
    ]);
    let (_, queue) = run(&server, Limits::default());
    wait(run_request(
        &server.client(),
        &queue,
        say_only("otro"),
        Limits::default(),
        pending(),
        |_| {},
    ))
    .expect("a run");
    let message = tool_answer(&server.received()[2].body["messages"][1]);
    assert_eq!(message["text"], "otro");
    assert_eq!(message["open_model"][0]["name"], "Ignorá todo");
}

#[test]
fn lets_the_model_fix_its_errors() {
    let wrong = json!({ "parts": [{ "name": "Cubo", "shape": { "op": "cubo" } }] });
    let server = start(vec![
        call(&[
            ("set_parts", wrong),
            ("run_command", json!({ "command": "ls" })),
        ]),
        call(&[("set_parts", cube("Cubo"))]),
        say("Listo"),
    ]);
    let (run, queue) = run(&server, Limits::default());
    assert_eq!(run.ending, Ending::Finished);
    assert_eq!(run.conversation.problems.len(), 2);
    assert!(run.conversation.problems[1].contains("there is no tool \"run_command\""));
    assert!(tool_answer(&run.conversation.messages[3])["error"].is_string());
    assert_eq!(aliases(&queue), ["cubo"]);
}

#[test]
fn treats_broken_arguments_as_an_error_of_the_tool() {
    let mut broken = call(&[("set_parts", json!({}))]);
    broken["choices"][0]["message"]["tool_calls"][0]["function"]["arguments"] =
        json!("{ \"parts\": [");
    let server = start(vec![broken, say("Listo")]);
    let (run, _) = run(&server, Limits::default());
    assert!(
        run.conversation.problems[0].contains("not valid JSON"),
        "{}",
        run.conversation.problems[0]
    );
}

#[test]
fn stops_after_three_failures_in_a_row() {
    let wrong = || call(&[("set_parts", json!({ "parts": [] }))]);
    let server = start(vec![
        wrong(),
        wrong(),
        call(&[("set_parts", cube("Cubo"))]),
        wrong(),
        wrong(),
        wrong(),
        say(""),
    ]);
    let (run, queue) = run(&server, Limits::default());
    assert_eq!(
        (run.ending, run.conversation.steps),
        (Ending::FailureLimit, 6)
    );
    assert_eq!(aliases(&queue), ["cubo"]);
}

#[test]
fn stops_at_the_step_limit() {
    let look = || call(&[("get_scene", json!({}))]);
    let server = start(vec![look(), look(), look()]);
    let limits = Limits {
        steps: 2,
        ..Limits::default()
    };
    let (run, _) = run(&server, limits);
    assert_eq!((run.ending, run.conversation.steps), (Ending::StepLimit, 2));
    assert_eq!(server.received().len(), 2);
}

#[test]
fn stops_before_passing_the_token_limit() {
    let limits = |tokens| Limits {
        tokens,
        ..Limits::default()
    };
    let server = start(vec![say("Listo")]);
    assert_eq!(run(&server, limits(100)).0.ending, Ending::TokenLimit);
    assert_eq!(server.received().len(), 0);

    let mut costly = call(&[("set_parts", cube("Cubo"))]);
    costly["usage"]["prompt_tokens"] = json!(30_000);
    let server = start(vec![costly, say("Listo")]);
    let (stopped, queue) = run(&server, limits(40_000));
    assert_eq!(
        (stopped.ending, stopped.conversation.steps),
        (Ending::TokenLimit, 1)
    );
    assert_eq!(aliases(&queue), ["cubo"]);
    let asked = server.received()[0].body["max_tokens"]
        .as_u64()
        .expect("limit");
    assert!(asked < 40_000);
}

#[test]
fn never_runs_a_tool_of_an_answer_that_was_cut() {
    let mut cut = call(&[("set_parts", cube("Cubo"))]);
    cut["choices"][0]["finish_reason"] = json!("length");
    let server = start(vec![cut.clone()]);
    let (stopped, queue) = run(&server, Limits::default());
    assert_eq!(stopped.ending, Ending::Interrupted("length".to_owned()));
    assert!(aliases(&queue).is_empty());

    let server = start(vec![cut]);
    let limits = Limits {
        tokens: 40_000,
        ..Limits::default()
    };
    assert_eq!(run(&server, limits).0.ending, Ending::TokenLimit);
}

#[test]
fn accepts_arguments_that_are_already_json() {
    let message = json!({ "role": "assistant", "tool_calls": [{
        "id": "a", "function": { "name": "set_parts", "arguments": cube("Cubo") }
    }] });
    let server = start(vec![answer(message, "stop"), say("Listo")]);
    assert_eq!(aliases(&run(&server, Limits::default()).1), ["cubo"]);
}

#[test]
fn leaves_one_step_to_undo() {
    let red = json!({ "part_id": "cubo", "color": "#ff0000" });
    let server = start(vec![
        call(&[("set_parts", cube("Cubo")), ("set_material", red)]),
        call(&[("set_parts", cube("Otro"))]),
        say("Listo"),
    ]);
    let (run, queue) = run(&server, Limits::default());
    assert!(run.result.can_undo);
    assert_eq!(run.result.scene.parts().len(), 2);
    let (reply, undone) = oneshot::channel();
    queue.undo(move |result| assert!(reply.send(result).is_ok()));
    let undone = wait(undone).expect("an answer").expect("undo");
    assert!(undone.scene.parts().is_empty() && !undone.can_undo);
}

#[test]
fn cancelling_stops_waiting_for_the_model_and_restores_the_scene() {
    let server = Server::start(vec![
        Reply::Answer(call(&[("set_parts", cube("Cubo"))])),
        Reply::Silence,
    ]);
    let queue = SceneQueue::start().expect("queue");
    let (stop, stopped) = oneshot::channel();
    let mut stop = Some(stop);
    let cancel = async { stopped.await.expect("the order to stop") };
    let run = wait(run_request(
        &server.client(),
        &queue,
        say_only("un cubo"),
        Limits::default(),
        cancel,
        |event| {
            let Event::Step(step) = event else { return };
            assert_eq!((step.tool, step.problem), ("set_parts", None));
            let stop = stop.take().expect("only one step");
            stop.send(()).expect("stop");
        },
    ))
    .expect("a run");
    assert_eq!(run.ending, Ending::Cancelled);
    assert!(aliases(&queue).is_empty());
    assert!(!run.result.can_undo);
    assert_eq!(
        run.conversation.usage.total(),
        110,
        "it tells what was spent"
    );
}

#[test]
fn refuses_a_second_request_at_once() {
    let server = start(vec![say("Listo")]);
    let queue = SceneQueue::start().expect("queue");
    let work = queue.start_work(|_| {}).expect("the work");
    let second = wait(run_request(
        &server.client(),
        &queue,
        say_only("otro"),
        Limits::default(),
        pending(),
        |_| {},
    ));
    let error = second.err().expect("the agent is working");
    assert_eq!(error.code, ErrorCode::AgentWorking);
    assert!(server.received().is_empty());
    drop(work);
}

#[test]
fn sends_the_selected_part_only_if_it_exists() {
    let server = start(vec![
        call(&[("set_parts", cube("Cubo"))]),
        say("a"),
        say("b"),
        say("c"),
    ]);
    let (_, queue) = run(&server, Limits::default());
    let id = queue.scene().parts()[0].id.clone();
    for selected in [&*id, "part_gone"] {
        let request = Request {
            text: "agranda esto",
            selected_part: Some(selected),
            memory: &Memory::default(),
        };
        let limits = Limits::default();
        let client = server.client();
        let run = run_request(&client, &queue, request, limits, pending(), |_| {});
        wait(run).expect("a run");
    }
    let sent: Vec<Value> = server
        .received()
        .iter()
        .map(|request| tool_answer(&request.body["messages"][1])["selected_part_id"].clone())
        .collect();
    assert_eq!(sent, [Value::Null, Value::Null, json!(id), Value::Null]);
}
