use std::future::pending;
use std::sync::LazyLock;
use std::time::Duration;

use meshaix_agent::{
    Client, Connection, Ending, Limits, Memory, Reasoning, Request, Run, one_line, run_request,
};
use meshaix_scene::SceneQueue;
use serde_json::json;

use crate::server::{KEY, Reply, Server, answer, say};

fn ask(client: &Client) -> Run {
    let queue = SceneQueue::start().expect("queue");
    wait(run_request(
        client,
        &queue,
        say_only("hola"),
        Limits::default(),
        pending(),
        |_| {},
    ))
    .expect("a run")
}

pub fn say_only(text: &str) -> Request<'_> {
    static NOTHING: LazyLock<Memory> = LazyLock::new(Memory::default);
    Request {
        text,
        selected_part: None,
        memory: &NOTHING,
    }
}

pub fn wait<T>(work: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    runtime.expect("runtime").block_on(work)
}

fn problem(run: &Run) -> String {
    match &run.ending {
        Ending::Provider(error) => error.to_string(),
        ending => panic!("expected a provider error, got {ending:?}"),
    }
}

pub fn raw(status: u16, body: &str) -> Reply {
    Reply::Raw(status, String::new(), body.to_owned())
}

#[test]
fn sends_the_key_only_in_its_header() {
    let server = Server::start(vec![Reply::Answer(say("Listo"))]);
    let run = ask(&server.client());
    assert_eq!(
        (run.ending, &*run.conversation.reply),
        (Ending::Finished, "Listo")
    );

    let received = server.received();
    assert!(
        received[0]
            .headers
            .starts_with("POST /v1/chat/completions ")
    );
    assert!(received[0].headers.contains(&format!("Bearer {KEY}")));
    assert!(!received[0].headers.to_lowercase().contains("user-agent"));
    assert!(!received[0].body.to_string().contains(KEY));
}

#[test]
fn sends_the_reasoning_only_if_it_was_chosen() {
    let levels = [
        (None, json!(null)),
        (Some(Reasoning::Off), json!("none")),
        (Some(Reasoning::Low), json!("low")),
        (Some(Reasoning::High), json!("high")),
        (Some(Reasoning::Max), json!("max")),
    ];
    for (reasoning, sent) in levels {
        let server = Server::start(vec![Reply::Answer(say("Listo"))]);
        let mut connection = server.connection();
        connection.reasoning = reasoning;
        ask(&Client::new(connection).expect("client"));
        assert_eq!(server.received()[0].body["reasoning_effort"], sent);
    }
}

#[test]
fn works_without_a_key_and_after_empty_lines() {
    let server = Server::start(vec![raw(200, &format!("\n\n\n{}", say("Listo")))]);
    let mut connection = server.connection();
    connection.key = Some(String::new());
    let run = ask(&Client::new(connection).expect("client"));
    assert_eq!(run.ending, Ending::Finished);
    assert!(
        !server.received()[0]
            .headers
            .to_lowercase()
            .contains("authorization")
    );
}

#[test]
fn explains_an_error_without_the_key() {
    let body = json!({ "error": { "message": format!("Wrong key: {KEY}") } }).to_string();
    let server = Server::start(vec![raw(401, &body)]);
    let run = ask(&server.client());
    assert_eq!(problem(&run), "HTTP 401: Wrong key: [key]");
    assert!(matches!(&run.ending, Ending::Provider(error) if error.is_final()));
    assert_eq!(server.received().len(), 1);
}

#[test]
fn hides_the_key_in_a_normal_answer() {
    let server = Server::start(vec![Reply::Answer(say(&format!("Your key is {KEY}")))]);
    let run = ask(&server.client());
    assert_eq!(run.conversation.reply, "Your key is [key]");
    assert!(!json!(run.conversation.messages).to_string().contains(KEY));
}

#[test]
fn retries_only_what_can_work_later() {
    let busy = || raw(503, "busy");
    let server = Server::start(vec![busy(), busy(), Reply::Answer(say("Listo"))]);
    assert_eq!(ask(&server.client()).ending, Ending::Finished);

    let server = Server::start(vec![busy(), busy(), busy(), busy()]);
    assert_eq!(problem(&ask(&server.client())), "HTTP 503: busy");
    assert_eq!(server.received().len(), 3);

    // OpenAI uses the status of a busy server for an account without balance.
    let unpaid = json!({ "error": { "message": "no", "code": "credit_balance_exhausted" } });
    let server = Server::start(vec![raw(429, &unpaid.to_string())]);
    assert_eq!(problem(&ask(&server.client())), "HTTP 429: no");
    assert_eq!(server.received().len(), 1);
}

#[test]
fn stops_waiting_for_a_slow_server() {
    let server = Server::start(vec![Reply::Silence]);
    let mut connection = server.connection();
    connection.max_wait = Duration::from_millis(200);
    let run = ask(&Client::new(connection).expect("client"));
    assert_eq!(problem(&run), "the server took too long to answer");
}

#[test]
fn rejects_an_answer_that_is_not_valid() {
    for (body, expected) in [
        (
            "{ \"choices\": [",
            "the answer of the server is not valid JSON",
        ),
        ("{}", "the answer of the server has no message"),
    ] {
        let server = Server::start(vec![raw(200, body)]);
        let problem = problem(&ask(&server.client()));
        assert!(problem.starts_with(expected), "{problem}");
    }
    let server = Server::start(vec![raw(200, &" ".repeat(17 * 1024 * 1024))]);
    assert_eq!(problem(&ask(&server.client())), "the answer is too long");
}

#[test]
fn never_follows_a_redirect() {
    let other = Server::start(vec![Reply::Answer(say("Listo"))]);
    let location = format!("location: {}/chat/completions\r\n", other.address);
    let server = Server::start(vec![Reply::Raw(307, location, String::new())]);
    assert!(problem(&ask(&server.client())).starts_with("HTTP 307"));
    assert_eq!(other.received().len(), 0);
}

#[test]
fn accepts_http_only_for_this_computer() {
    let connect = |address: &str| {
        let connection = Connection::new(address.to_owned(), "mock".to_owned(), None);
        Client::new(connection)
            .map(|_| ())
            .map_err(|error| error.to_string())
    };
    for address in [
        "https://example.com",
        "http://localhost:11434/v1",
        "http://[::1]:1/",
    ] {
        assert_eq!(connect(address), Ok(()), "{address}");
    }
    for address in [
        "http://example.com",
        "http://localhost.example.com",
        "http://192.168.0.1",
        "https://user:word@example.com",
        "https://example.com?key=1",
        "file:///etc",
        "example.com",
    ] {
        assert!(connect(address).is_err(), "{address}");
    }
}

#[test]
fn counts_the_tokens_or_guesses_them() {
    let server = Server::start(vec![Reply::Answer(say("Listo"))]);
    let usage = ask(&server.client()).conversation.usage;
    assert_eq!((usage.input, usage.cached, usage.output), (100, 40, 10));
    assert!(!usage.is_estimated);

    let mut without = answer(json!({ "role": "assistant", "content": "Listo" }), "stop");
    without["usage"].take();
    let server = Server::start(vec![Reply::Answer(without)]);
    let usage = ask(&server.client()).conversation.usage;
    assert!(usage.is_estimated && usage.input > 1000 && usage.output > 0);
}

#[test]
fn cleans_the_texts_for_the_terminal() {
    assert_eq!(one_line("a\u{1b}[31m\r\nb\u{202e}c\u{9b}d"), "a [31m b c d");
}
