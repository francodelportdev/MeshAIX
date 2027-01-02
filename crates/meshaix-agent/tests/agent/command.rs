use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use meshaix_project::read_project;
use serde_json::{Value, json};

use crate::server::{KEY, Reply, Server, call, cube, say};

const SPEC: &str = include_str!("../../../../SPEC.md");

/// A folder that is deleted at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("meshaix-quality-{}-{number}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).expect(file)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // A command that refused its options never created it.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(server: &Server, folder: &Folder, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_quality"))
        .args(["--address", &server.address, "--model", "mock", "--output"])
        .arg(&folder.0)
        .args(options)
        .env("MESHAIX_API_KEY", KEY)
        .output()
        .expect("command")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn saves_the_model_the_conversation_and_the_results() {
    let server = Server::start(vec![
        Reply::Answer(call(&[("set_parts", cube("Cofre"))])),
        Reply::Answer(say(&format!("Listo\u{1b}[2J {KEY}"))),
    ]);
    let folder = Folder::new();
    let options = ["--request", "chest", "--reasoning", "low"];
    let output = run(&server, &folder, &options);
    let printed = text(&output.stdout) + &text(&output.stderr);
    assert!(output.status.success(), "{printed}");
    assert_eq!(server.received()[0].body["reasoning_effort"], "low");
    assert!(!printed.contains('\u{1b}'));

    let (saved, _) = read_project(&folder.0.join("run-1/chest.meshaix")).expect("project");
    assert_eq!(saved.parts[0].name, "Cofre");
    let conversation = folder.read("run-1/chest.json");
    let read: Value = serde_json::from_str(&conversation).expect("JSON");
    assert_eq!(read["result"], "No errors");
    assert_eq!(read["messages"].as_array().expect("messages").len(), 5);
    let report = folder.read("run-1/results.md");
    assert!(
        report.contains("| chest | No errors | 0 | 0 | 1 | 2 | 200 | 80 | 20 |"),
        "{report}"
    );
    assert!(report.contains("- Reasoning: low\n"), "{report}");
    assert!(report.contains("1 of 1 without errors."));
    for written in [&printed, &conversation, &report] {
        assert!(!written.contains(KEY));
    }
}

#[test]
fn never_replaces_other_results() {
    let server = Server::start(vec![Reply::Answer(say("a")), Reply::Answer(say("b"))]);
    let folder = Folder::new();
    for _ in 0..2 {
        run(&server, &folder, &["--request", "bell"]);
    }
    assert!(
        folder
            .read("run-1/results.md")
            .contains("| bell | Empty model |")
    );
    assert!(
        folder
            .read("run-2/results.md")
            .contains("| bell | Empty model |")
    );
}

#[test]
fn reports_floating_parts_and_edits_apart() {
    let floating = json!({ "parts": [
        { "name": "A", "shape": { "op": "box", "size": [1, 1, 1] }, "place": { "on": "ground" } },
        { "name": "B", "shape": { "op": "box", "size": [1, 1, 1], "position": [0, 0, 5] } }
    ] });
    let iron = json!({ "part_id": "guarda", "color": "#5b5e62" });
    let server = Server::start(vec![
        Reply::Answer(call(&[("set_parts", floating)])),
        Reply::Answer(say("Listo")),
        Reply::Answer(call(&[("set_material", iron)])),
        Reply::Answer(say("Listo")),
        Reply::Answer(say("No sé")),
        Reply::Answer(say("No sé")),
    ]);
    let folder = Folder::new();
    let options = ["cart", "edit-sword", "edit-table", "edit-chest"];
    let options: Vec<&str> = options.iter().flat_map(|id| ["--request", id]).collect();
    run(&server, &folder, &options);
    let report = folder.read("run-1/results.md");
    let (creations, edits) = report
        .split_once("## Changes to an example")
        .expect("two tables");
    assert!(creations.contains("| cart | Floating parts |"), "{report}");
    assert!(creations.contains("0 of 1 without errors."));
    assert!(edits.contains("| edit-sword | No errors | 0 |"), "{report}");
    // The warnings are not here, because on a busy computer there is one about the time.
    assert!(edits.contains("| 5 | 2 | 200 |"), "{report}");
    for id in ["edit-table", "edit-chest"] {
        assert!(
            edits.contains(&format!("| {id} | Nothing changed | 0 |")),
            "{report}"
        );
    }
    assert!(edits.contains("1 of 3 without errors."));
}

#[test]
fn stops_if_the_server_refuses_the_key() {
    let refusal = json!({ "error": { "message": format!("{KEY} is | not valid") } }).to_string();
    let server = Server::start(vec![Reply::Raw(401, String::new(), refusal)]);
    let folder = Folder::new();
    let output = run(&server, &folder, &[]);
    assert!(!output.status.success());
    assert_eq!(server.received().len(), 1);
    assert!(!(text(&output.stdout) + &text(&output.stderr)).contains(KEY));
    assert!(folder.read("run-1/results.md").contains("is \\| not valid"));
}

#[test]
fn reports_the_token_limit() {
    let server = Server::start(Vec::new());
    let folder = Folder::new();
    run(
        &server,
        &folder,
        &["--request", "boat", "--max-tokens", "50"],
    );
    assert!(
        folder
            .read("run-1/results.md")
            .contains("| boat | Stopped: token limit |")
    );
}

/// Runs every request in a language, and gives what the model received.
fn send_all(options: &[&str]) -> (Vec<Value>, String) {
    let server = Server::start((0..13).map(|_| Reply::Answer(say("Listo"))).collect());
    let folder = Folder::new();
    run(&server, &folder, options);
    let messages = server.received().into_iter().map(|request| {
        let message = request.body["messages"][1]["content"].as_str();
        serde_json::from_str(message.expect("text")).expect("JSON")
    });
    (messages.collect(), folder.read("run-1/results.md"))
}

#[test]
fn sends_the_requests_of_the_specification() {
    let (spanish, spanish_report) = send_all(&[]);
    let (english, english_report) = send_all(&["--language", "en"]);
    assert_eq!((spanish.len(), english.len()), (13, 13));
    for (es, en) in spanish.iter().zip(&english) {
        let line = format!("\"{}\" / \"{}\"\n", text_of(es), text_of(en));
        assert!(SPEC.contains(&line), "{line}");
    }
    assert!(spanish_report.contains("Language of the requests: Spanish"));
    assert!(english_report.contains("Language of the requests: English"));
    let lid =
        |messages: &[Value], name: &str| messages[10]["open_model"].to_string().contains(name);
    assert!(lid(&spanish, "\"Tapa\"") && lid(&english, "\"Lid\""));
}

fn text_of(message: &Value) -> &str {
    message["text"].as_str().expect("text")
}

#[test]
fn never_repeats_an_unknown_option() {
    let server = Server::start(Vec::new());
    for options in [
        vec![KEY],
        vec!["--key", KEY],
        vec!["--request", KEY],
        vec!["--max-tokens", KEY],
    ] {
        let output = run(&server, &Folder::new(), &options);
        assert!(!output.status.success());
        assert!(!(text(&output.stdout) + &text(&output.stderr)).contains(KEY));
    }
    assert_eq!(server.received().len(), 0);
}

#[test]
fn never_sends_the_key_of_a_local_server_to_a_proxy() {
    let server = Server::start(vec![Reply::Answer(say("Listo"))]);
    let proxy = Server::start(vec![Reply::Answer(say("Listo"))]);
    let folder = Folder::new();
    Command::new(env!("CARGO_BIN_EXE_quality"))
        .args([
            "--address",
            &server.address,
            "--model",
            "mock",
            "--request",
            "bell",
        ])
        .arg("--output")
        .arg(&folder.0)
        .env("MESHAIX_API_KEY", KEY)
        .env("http_proxy", proxy.address.trim_end_matches("/v1"))
        .env_remove("no_proxy")
        .env_remove("NO_PROXY")
        .output()
        .expect("command");
    assert_eq!((proxy.received().len(), server.received().len()), (0, 1));
}
