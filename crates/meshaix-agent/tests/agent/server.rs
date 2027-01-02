use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use meshaix_agent::{Client, Connection};
use serde_json::{Value, json};

pub const KEY: &str = "sk-very-secret-0123456789";

/// What the server does with one request.
pub enum Reply {
    Answer(Value),
    /// A status, more headers and a body.
    Raw(u16, String, String),
    /// Bytes that arrive one by one, without saying how many there are.
    Stream(String),
    /// Like `Stream`, but the connection breaks before the end.
    Broken(String),
    Silence,
}

/// What arrived.
#[derive(Clone)]
pub struct Received {
    pub headers: String,
    pub body: Value,
}

/// A provider that answers what the test says, in order, and then fails.
pub struct Server {
    pub address: String,
    received: Arc<Mutex<Vec<Received>>>,
}

impl Server {
    pub fn start(replies: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("port");
        let address = format!("http://{}/v1", listener.local_addr().expect("address"));
        let received = Arc::new(Mutex::new(Vec::new()));
        let shared = received.clone();
        thread::spawn(move || {
            let mut replies = replies.into_iter();
            let mut silent = Vec::new();
            for stream in listener.incoming() {
                let mut stream = stream.expect("connection");
                let request = read_request(&stream);
                shared.lock().expect("requests").push(request);
                match replies.next() {
                    Some(Reply::Answer(body)) => write(&mut stream, 200, "", &body.to_string()),
                    Some(Reply::Raw(status, headers, body)) => {
                        write(&mut stream, status, &headers, &body);
                    }
                    Some(Reply::Stream(body)) => write_slowly(&mut stream, "", &body),
                    Some(Reply::Broken(body)) => {
                        write_slowly(&mut stream, "content-length: 1000000\r\n", &body);
                    }
                    // Dropping it would close the connection.
                    Some(Reply::Silence) => silent.push(stream),
                    None => write(&mut stream, 400, "", "the test expected no more requests"),
                }
            }
        });
        Self { address, received }
    }

    pub fn received(&self) -> Vec<Received> {
        self.received.lock().expect("requests").clone()
    }

    pub fn connection(&self) -> Connection {
        let mut connection = Connection::new(
            self.address.clone(),
            "mock".to_owned(),
            Some(KEY.to_owned()),
        );
        connection.max_wait = Duration::from_secs(30);
        connection.retry_pause = Duration::from_millis(1);
        connection
    }

    pub fn client(&self) -> Client {
        Client::new(self.connection()).expect("client")
    }
}

fn read_request(stream: &TcpStream) -> Received {
    let mut reader = BufReader::new(stream);
    let mut headers = String::new();
    while !headers.ends_with("\r\n\r\n") {
        reader.read_line(&mut headers).expect("headers");
    }
    let length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            (name.eq_ignore_ascii_case("content-length")).then(|| value.trim().parse().ok())?
        })
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).expect("body");
    Received {
        headers,
        // Asking for something has no body.
        body: serde_json::from_slice(&body).unwrap_or_default(),
    }
}

fn write(stream: &mut TcpStream, status: u16, headers: &str, body: &str) {
    let length = body.len();
    // The client may have left because the answer is too long or too late.
    let _ = write!(
        stream,
        "HTTP/1.1 {status} Test\r\nconnection: close\r\ncontent-length: {length}\r\n{headers}\r\n{body}"
    );
}

fn write_slowly(stream: &mut TcpStream, headers: &str, body: &str) {
    stream.set_nodelay(true).expect("no delay");
    let _ = write!(
        stream,
        "HTTP/1.1 200 Test\r\nconnection: close\r\n{headers}\r\n"
    );
    for byte in body.as_bytes() {
        let _ = stream.write_all(&[*byte]);
    }
}

/// An answer without tools, which ends the request.
pub fn say(text: &str) -> Value {
    answer(json!({ "role": "assistant", "content": text }), "stop")
}

/// An answer that uses tools.
pub fn call(tools: &[(&str, Value)]) -> Value {
    let calls: Vec<Value> = tools
        .iter()
        .enumerate()
        .map(|(index, (name, arguments))| {
            json!({
                "id": format!("call-{index}"), "type": "function",
                "function": { "name": name, "arguments": arguments.to_string() }
            })
        })
        .collect();
    let message = json!({ "role": "assistant", "content": null, "tool_calls": calls });
    answer(message, "tool_calls")
}

pub fn answer(message: Value, finish_reason: &str) -> Value {
    json!({
        "choices": [{ "index": 0, "message": message, "finish_reason": finish_reason }],
        "usage": {
            "prompt_tokens": 100, "completion_tokens": 10,
            "prompt_tokens_details": { "cached_tokens": 40 }
        }
    })
}

/// A box on the floor.
pub fn cube(name: &str) -> Value {
    json!({ "parts": [{
        "name": name, "shape": { "op": "box", "size": [1, 1, 1] }, "place": { "on": "ground" }
    }] })
}
