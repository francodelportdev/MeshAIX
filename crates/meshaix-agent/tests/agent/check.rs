use std::net::TcpListener;
use std::time::Duration;

use meshaix_agent::{Client, ProviderError, Reason, Server as Place, Usage, check_connection};
use serde_json::{Value, json};

use crate::client::{raw, wait};
use crate::server::{KEY, Reply, Server, call, say};

fn check(server: &Server) -> Result<Usage, ProviderError> {
    wait(check_connection(&server.client()))
}

/// What the interface has to explain when the server answers this.
fn reason(replies: Vec<Reply>) -> Reason {
    let server = Server::start(replies);
    check(&server).expect_err("a problem").reason
}

fn refusal(status: u16, error: Value) -> Reply {
    raw(status, &json!({ "error": error }).to_string())
}

fn list(models: &[&str]) -> Reply {
    let models: Vec<Value> = models.iter().map(|id| json!({ "id": id })).collect();
    Reply::Answer(json!({ "object": "list", "data": models }))
}

#[test]
fn passes_when_the_model_uses_the_tool() {
    let server = Server::start(vec![Reply::Answer(call(&[("confirm", json!({}))]))]);
    assert_eq!(check(&server).expect("it works").total(), 110);

    let received = server.received();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].body["model"], "mock");
    assert_eq!(received[0].body["tools"].as_array().map(Vec::len), Some(1));
}

#[test]
fn tells_what_the_status_means() {
    for (status, expected) in [
        (401, Reason::WrongKey),
        (402, Reason::NoBalance),
        (403, Reason::NotAllowed),
        (429, Reason::Busy),
        (503, Reason::Busy),
        (307, Reason::WrongAddress),
    ] {
        let found = reason(vec![refusal(status, json!({ "message": "no" }))]);
        assert_eq!(found, expected, "{status}");
    }
}

#[test]
fn tells_an_account_without_balance_from_a_busy_server() {
    for error in [
        json!({ "message": "no", "type": "insufficient_quota", "code": "something_new" }),
        json!({ "message": "no", "code": "credit_balance_exhausted" }),
        json!({ "message": "no", "code": "project_spend_limit_exceeded" }),
    ] {
        assert_eq!(reason(vec![refusal(429, error)]), Reason::NoBalance);
    }
    let limit = json!({ "message": "no", "type": "rate_limit_error", "code": "slow_down" });
    assert_eq!(reason(vec![refusal(429, limit)]), Reason::Busy);
}

#[test]
fn finds_out_that_the_model_does_not_exist() {
    // OpenAI says it with a code.
    let error = json!({ "message": "no", "code": "model_not_found" });
    assert_eq!(reason(vec![refusal(404, error)]), Reason::UnknownModel);
    // Others only with words, so the list tells it.
    for status in [400, 404] {
        let replies = vec![
            refusal(status, json!({ "message": "Model Not Exist" })),
            list(&["a", "b"]),
        ];
        assert_eq!(reason(replies), Reason::UnknownModel, "{status}");
    }
    for name in ["mock", "mock:latest"] {
        let replies = vec![
            refusal(400, json!({ "message": "temperature is too high" })),
            list(&[name]),
        ];
        assert_eq!(reason(replies), Reason::Other, "{name}");
    }
    // Without a list, the address is the suspect.
    let replies = vec![raw(404, "not found"), raw(404, "not found")];
    assert_eq!(reason(replies), Reason::WrongAddress);
}

#[test]
fn finds_out_that_the_model_has_no_tools() {
    assert_eq!(reason(vec![Reply::Answer(say("Done"))]), Reason::NoTools);
    for (status, error) in [
        (
            400,
            json!({ "message": "registry/mock does not support tools" }),
        ),
        (
            404,
            json!({ "message": "No endpoints found that support tool use" }),
        ),
    ] {
        assert_eq!(reason(vec![refusal(status, error)]), Reason::NoTools);
    }
    // Here "tool" is only in the name of the model.
    let server = Server::start(vec![
        refusal(400, json!({ "message": "toolmaker does not exist" })),
        list(&["a"]),
    ]);
    let mut connection = server.connection();
    connection.model = "toolmaker".to_owned();
    let client = Client::new(connection).expect("client");
    let error = wait(check_connection(&client)).expect_err("a problem");
    assert_eq!(error.reason, Reason::UnknownModel);
}

#[test]
fn reads_an_error_inside_a_good_answer() {
    let top = json!({ "error": { "code": 402, "message": "Insufficient credits" } });
    assert_eq!(reason(vec![Reply::Answer(top)]), Reason::NoBalance);
    let inside = json!({ "choices": [{ "error": { "code": 502, "message": "down" } }] });
    assert_eq!(reason(vec![Reply::Answer(inside)]), Reason::Busy);
}

#[test]
fn tells_a_server_that_is_off_from_one_that_is_slow_or_is_something_else() {
    let port = TcpListener::bind("127.0.0.1:0").expect("port");
    let mut connection = Server::start(Vec::new()).connection();
    connection.address = format!("http://{}", port.local_addr().expect("address"));
    drop(port);
    let client = Client::new(connection).expect("client");
    let error = wait(check_connection(&client)).expect_err("a problem");
    assert_eq!(error.reason, Reason::ServerOff);

    let mut connection = Server::start(vec![Reply::Silence]).connection();
    connection.max_wait = Duration::from_millis(200);
    let client = Client::new(connection).expect("client");
    let error = wait(check_connection(&client)).expect_err("a problem");
    assert_eq!(error.reason, Reason::TimedOut);

    let page = vec![raw(200, "<html>Welcome</html>")];
    assert_eq!(reason(page), Reason::WrongAddress);
}

#[test]
fn lists_the_models() {
    let server = Server::start(vec![list(&["b", "a", "b"])]);
    assert_eq!(
        wait(server.client().list_models()),
        Ok(vec!["a".into(), "b".into()])
    );
    let received = server.received();
    assert!(received[0].headers.starts_with("GET /v1/models "));
    assert!(received[0].headers.contains(KEY));

    for reply in [raw(404, "not found"), raw(200, "{}"), raw(200, "hello")] {
        let server = Server::start(vec![reply]);
        let error = wait(server.client().list_models()).expect_err("a problem");
        assert_eq!(error.reason, Reason::WrongAddress);
    }
}

#[test]
fn knows_where_a_key_belongs() {
    let origin = |address| Place::read(address).expect("address").origin;
    assert_eq!(
        origin("https://api.example.com/v1/"),
        "https://api.example.com"
    );
    assert_eq!(
        origin("https://API.example.com:443"),
        "https://api.example.com"
    );
    assert_ne!(
        origin("https://api.example.com:8443"),
        "https://api.example.com"
    );
    assert!(Place::read("http://localhost:1234/v1").is_ok_and(|place| place.is_local));
    assert!(Place::read("https://localhost.example.com").is_ok_and(|place| !place.is_local));
}
