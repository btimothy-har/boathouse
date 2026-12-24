use crate::until;
use boathouse_fake_engine::Script;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A running server, and the person's own way to ask it.
pub struct Server {
    child: Child,
    host: String,
    key: String,
}

#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
}

impl Server {
    pub(crate) fn start(mut command: Command, home: &Path) -> Self {
        let child = command.arg("serve").stdout(Stdio::piped()).spawn();
        let mut child = child.expect("start the server");
        let mut said = BufReader::new(child.stdout.take().expect("its output"));
        let host = loop {
            let mut line = String::new();
            let read = said.read_line(&mut line).expect("read its output");
            assert!(read > 0, "the server ended before it listened");
            if let Some((_, host)) = line.trim().split_once("listening on http://") {
                break host.to_owned();
            }
        };
        let key = std::fs::read_to_string(home.join("config/key")).expect("the key");
        Self {
            child,
            host,
            key: key.trim().to_owned(),
        }
    }

    /// As a crash or a power cut would.
    pub fn kill(mut self) {
        self.child.kill().expect("kill");
        self.child.wait().expect("wait");
    }

    pub fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Answer {
        let mut stream = TcpStream::connect(&self.host).expect("the server");
        // Closing an agent waits for its program to end.
        let limit = Some(Duration::from_secs(60));
        stream.set_read_timeout(limit).expect("a time limit");
        let body = body.map(Value::to_string).unwrap_or_default();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: Bearer {}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            self.host,
            self.key,
            body.len()
        );
        stream.write_all(request.as_bytes()).expect("ask");
        let mut raw = String::new();
        stream.read_to_string(&mut raw).expect("an answer");
        let (head, body) = raw.split_once("\r\n\r\n").expect("a whole answer");
        let status = head.split(' ').nth(1).and_then(|s| s.parse().ok());
        Answer {
            status: status.expect("a status"),
            body: serde_json::from_str(body).unwrap_or(Value::Null),
        }
    }

    fn good(&self, method: &str, path: &str, body: Option<&Value>) -> Value {
        let answer = self.ask(method, path, body);
        assert_eq!(answer.status / 100, 2, "{method} {path}: {}", answer.body);
        answer.body
    }

    pub fn get(&self, path: &str) -> Value {
        self.good("GET", path, None)
    }

    pub fn post(&self, path: &str, body: &Value) -> Value {
        self.good("POST", path, Some(body))
    }

    pub fn open_dock(&self, place: &Path) -> Agent<'_> {
        self.post("/api/v1/places", &json!({"key": place}));
        Agent::new(self, &self.post("/api/v1/docks", &json!({"place": place})))
    }

    pub fn open_boat(&self, place: &Path, name: &str) -> Agent<'_> {
        let wanted = json!({"place": place, "name": name});
        Agent::new(self, &self.post("/api/v1/boats", &wanted))
    }

    pub fn agent(&self, id: &str) -> Agent<'_> {
        Agent::new(self, &self.get(&format!("/api/v1/agents/{id}")))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One agent, as the person sees it.
pub struct Agent<'a> {
    server: &'a Server,
    pub id: String,
    line: i64,
}

impl<'a> Agent<'a> {
    fn new(server: &'a Server, seen: &Value) -> Self {
        Self {
            server,
            id: seen["person"]["agent_id"]
                .as_str()
                .expect("an id")
                .to_owned(),
            line: seen["conversation_id"].as_i64().expect("a line"),
        }
    }

    pub fn path(&self, what: &str) -> String {
        format!("/api/v1/agents/{}{what}", self.id)
    }

    pub fn now(&self) -> Value {
        self.server.get(&self.path(""))
    }

    /// Waits for one of these states.
    pub fn reaches(&self, wanted: &[&str]) -> Value {
        let mut blocked = None;
        until(&format!("{wanted:?} of {}", self.id), || {
            let now = self.now();
            let state = now["state"].as_str().expect("a state");
            if wanted.contains(&state) {
                return Some(now);
            }
            let over = ["failed", "ended"].contains(&state);
            assert!(!over, "{now}\n{}", self.screen());
            self.waits_for_nobody(&now, &mut blocked);
            None
        })
    }

    /// Nobody would answer. An engine may still ask and answer itself a moment later.
    fn waits_for_nobody(&self, now: &Value, blocked: &mut Option<Instant>) {
        if now["state"] != "blocked" {
            *blocked = None;
            return;
        }
        let since = blocked.get_or_insert_with(Instant::now);
        let passes = since.elapsed() < Duration::from_secs(5);
        assert!(passes, "{now}\n{}", self.screen());
    }

    pub fn screen(&self) -> String {
        let answer = self.server.ask("GET", &self.path("/screen"), None);
        let text = answer.body["text"].as_str().map(str::to_owned);
        text.unwrap_or_else(|| answer.body.to_string())
    }

    /// Where it works, once it has its working copy.
    pub fn folder(&self) -> std::path::PathBuf {
        let now = self.now();
        now["copy"]["path"].as_str().expect("a copy").into()
    }

    pub fn act(&self, what: &str) -> Value {
        self.server.good("POST", &self.path(what), None)
    }

    /// Posts in its direct line and answers with the post's id.
    pub fn tell(&self, script: &Script) -> i64 {
        let path = format!("/api/v1/conversations/{}/posts", self.line);
        let post = self.server.post(&path, &json!({"text": script.words()}));
        post["id"].as_i64().expect("an id")
    }

    /// Everything said in its direct line, oldest first.
    pub fn line(&self) -> Vec<Value> {
        let path = format!("/api/v1/conversations/{}/posts?limit=200", self.line);
        let page = self.server.get(&path);
        page["posts"].as_array().expect("posts").clone()
    }

    /// Waits until a post got this far.
    pub fn progress(&self, post: i64, wanted: &str) {
        let mut blocked = None;
        until(&format!("{wanted} for {post} of {}", self.id), || {
            let all = self.line();
            let post = all.iter().find(|p| p["id"] == post).expect("the post");
            if post["receipts"][0]["progress"] == wanted {
                return Some(());
            }
            self.waits_for_nobody(&self.now(), &mut blocked);
            None
        });
    }

    /// Has it say these words, and waits until the person has them, once.
    pub fn answers(&self, words: &str) {
        let post = self.tell(&Script::say(words));
        self.progress(post, "answered");
        self.said_once(words);
    }

    pub fn said_once(&self, words: &str) {
        let line = self.line();
        let said = line.iter().filter(|post| post["text"] == words);
        assert_eq!(said.count(), 1, "{words}: {line:#?}");
    }

    /// Its conversation from the beginning.
    pub fn transcript(&self) -> Vec<Value> {
        let page = self.server.get(&self.path("/transcript"));
        page["entries"].as_array().expect("entries").clone()
    }
}
