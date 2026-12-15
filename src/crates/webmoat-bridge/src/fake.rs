//! Scripted fake bridge that speaks the spec 03 JSON line messages, for fake-first
//! tests of the line client and its runner adapter. It carries no
//! dependency on the real bridge loader: it binds a loopback
//! listener, writes a discovery file, and answers demand, release
//! and status lines from a small phase state machine, with
//! scripted replies in front of the defaults. Test support only.

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

pub const FAKE_VERSION: &str = "test-bridge-1";
pub const GENERATION: &str = "1234-5678";
pub const CONTAINER_ID: &str = "webmoat-container";

/// One scripted reply, consumed in front of the default answer
/// for the same action.
#[derive(Debug, Clone)]
pub enum Reply {
    /// Sent as `<generation> <json>`.
    Json(Value),
    /// Sent verbatim, plus a newline.
    Raw(String),
    /// The connection closes with no reply.
    Drop,
}

#[derive(Debug, Clone)]
struct State {
    demand_script: VecDeque<Reply>,
    release_script: VecDeque<Reply>,
    status_script: VecDeque<Reply>,
    phase: String,
    reason: Option<String>,
    owner: Option<String>,
    polls_to_ready: u32,
    polls_to_exited: u32,
    starting_polls: u32,
    stopping_polls: u32,
    exit_code: i64,
    forced: bool,
    wrong_generation_once: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            demand_script: VecDeque::new(),
            release_script: VecDeque::new(),
            status_script: VecDeque::new(),
            phase: "idle".to_string(),
            reason: None,
            owner: None,
            polls_to_ready: 0,
            polls_to_exited: 0,
            starting_polls: 0,
            stopping_polls: 0,
            exit_code: 0,
            forced: false,
            wrong_generation_once: false,
        }
    }
}

pub struct FakeBridge {
    discovery_path: PathBuf,
    requests: Arc<Mutex<Vec<String>>>,
    state: Arc<Mutex<State>>,
    handle: Option<JoinHandle<()>>,
}

impl FakeBridge {
    pub async fn start(dir: &Path) -> FakeBridge {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("fake bridge bind");
        let port = listener.local_addr().unwrap().port();
        let discovery_path = dir.join("endpoint");
        std::fs::write(
            &discovery_path,
            format!("{FAKE_VERSION} {port} {GENERATION}\n"),
        )
        .unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let state = Arc::new(Mutex::new(State::default()));
        let handle = tokio::spawn(serve(
            listener,
            state.clone(),
            requests.clone(),
        ));
        FakeBridge {
            discovery_path,
            requests,
            state,
            handle: Some(handle),
        }
    }

    /// Stop accepting. The discovery file stays, so later calls
    /// see a refused connection.
    pub fn close(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.abort();
        }
    }

    pub fn discovery_path(&self) -> PathBuf {
        self.discovery_path.clone()
    }

    pub fn generation(&self) -> &'static str {
        GENERATION
    }

    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }

    pub fn demand_count(&self) -> usize {
        self.requests()
            .iter()
            .filter(|r| r.split_whitespace().nth(2) == Some("demand"))
            .count()
    }

    pub fn release_count(&self) -> usize {
        self.requests()
            .iter()
            .filter(|r| r.split_whitespace().nth(2) == Some("release"))
            .count()
    }

    pub fn set_polls_to_ready(&mut self, polls: u32) {
        self.state.lock().unwrap().polls_to_ready = polls;
    }

    pub fn set_polls_to_exited(&mut self, polls: u32) {
        self.state.lock().unwrap().polls_to_exited = polls;
    }

    pub fn set_exit(&mut self, exit_code: i64, forced: bool) {
        let mut state = self.state.lock().unwrap();
        state.exit_code = exit_code;
        state.forced = forced;
    }

    pub fn set_wrong_generation_once(&mut self) {
        self.state.lock().unwrap().wrong_generation_once = true;
    }

    pub fn script_demand(&mut self, reply: Reply) {
        self.state.lock().unwrap().demand_script.push_back(reply);
    }

    pub fn script_release(&mut self, reply: Reply) {
        self.state.lock().unwrap().release_script.push_back(reply);
    }

    pub fn script_status(&mut self, reply: Reply) {
        self.state.lock().unwrap().status_script.push_back(reply);
    }
}

impl Drop for FakeBridge {
    fn drop(&mut self) {
        self.close();
    }
}

async fn serve(
    listener: TcpListener,
    state: Arc<Mutex<State>>,
    requests: Arc<Mutex<Vec<String>>>,
) {
    loop {
        let (stream, _) = match listener.accept().await {
            Ok(pair) => pair,
            Err(_) => return,
        };
        let state = state.clone();
        let requests = requests.clone();
        tokio::spawn(async move {
            handle_one(stream, state, requests).await;
        });
    }
}

async fn handle_one(
    mut stream: tokio::net::TcpStream,
    state: Arc<Mutex<State>>,
    requests: Arc<Mutex<Vec<String>>>,
) {
    let mut reader = BufReader::new(&mut stream);
    let mut line = String::new();
    if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
        return;
    }
    let trimmed = line.trim_end().to_string();
    requests.lock().unwrap().push(trimmed.clone());
    let reply = next_reply(&trimmed, &state);
    match reply {
        ReplyAction::Send(text) => {
            let _ = stream.write_all(text.as_bytes()).await;
            let _ = stream.flush().await;
        }
        ReplyAction::DropConnection => {}
    }
}

enum ReplyAction {
    Send(String),
    DropConnection,
}

fn next_reply(line: &str, state: &Arc<Mutex<State>>) -> ReplyAction {
    let mut fields = line.split_whitespace();
    let _version = fields.next().unwrap_or_default();
    let _generation = fields.next().unwrap_or_default();
    let action = fields.next().unwrap_or_default().to_string();
    let service = fields.next().unwrap_or_default().to_string();
    let instance = fields.next().unwrap_or_default().to_string();

    let mut st = state.lock().unwrap();
    let generation = if st.wrong_generation_once {
        st.wrong_generation_once = false;
        "9999-stale".to_string()
    } else {
        GENERATION.to_string()
    };
    let scripted = match action.as_str() {
        "demand" => st.demand_script.pop_front(),
        "release" => st.release_script.pop_front(),
        "status" => st.status_script.pop_front(),
        _ => None,
    };
    if let Some(scripted) = scripted {
        match (action.as_str(), &scripted) {
            ("demand", Reply::Json(v)) if v.get("ok").and_then(Value::as_bool) == Some(true) => {
                st.phase = "starting".to_string();
                st.reason = Some("demand".to_string());
                st.owner = Some(instance.clone());
                st.starting_polls = 0;
            }
            ("release", Reply::Json(v)) if v.get("ok").and_then(Value::as_bool) == Some(true) => {
                st.phase = "stopping".to_string();
                st.reason = Some("release".to_string());
                st.stopping_polls = 0;
            }
            _ => {}
        }
        return send_reply(scripted, &generation);
    }
    match action.as_str() {
        "demand" => {
            st.phase = "starting".to_string();
            st.reason = Some("demand".to_string());
            st.owner = Some(instance);
            st.starting_polls = 0;
            send_reply(
                Reply::Json(json!({
                    "v":1,"ok":true,"service":service,"phase":"starting",
                    "expiresAt":null,"retries":0
                })),
                &generation,
            )
        }
        "release" => {
            st.phase = "stopping".to_string();
            st.reason = Some("release".to_string());
            st.stopping_polls = 0;
            send_reply(
                Reply::Json(json!({
                    "v":1,"ok":true,"service":service,"phase":"stopping",
                    "reason":"release","retries":0
                })),
                &generation,
            )
        }
        "status" => {
            let services = status_services(&mut st);
            send_reply(
                Reply::Json(json!({
                    "v":1,"pid":4242,"generation":GENERATION,"services":services
                })),
                &generation,
            )
        }
        _ => send_reply(
            Reply::Json(json!({"v":1,"ok":false,"error":"unknown-action"})),
            &generation,
        ),
    }
}

fn send_reply(reply: Reply, generation: &str) -> ReplyAction {
    match reply {
        Reply::Json(v) => ReplyAction::Send(format!("{generation} {v}\n")),
        Reply::Raw(s) => ReplyAction::Send(format!("{s}\n")),
        Reply::Drop => ReplyAction::DropConnection,
    }
}

fn status_services(st: &mut State) -> Vec<Value> {
    match st.phase.as_str() {
        "starting" => {
            st.starting_polls += 1;
            if st.starting_polls > st.polls_to_ready {
                st.phase = "ready".to_string();
                vec![entry(st, "ready", "healthy", "running", None)]
            } else {
                vec![entry(st, "starting", "starting", "running", None)]
            }
        }
        "ready" => vec![entry(st, "ready", "healthy", "running", None)],
        "stopping" => {
            st.stopping_polls += 1;
            if st.stopping_polls > st.polls_to_exited {
                st.phase = "exited".to_string();
                vec![entry(st, "exited", "absent", "exited", Some(st.exit_code))]
            } else {
                vec![entry(st, "stopping", "healthy", "running", None)]
            }
        }
        "exited" => vec![entry(st, "exited", "absent", "exited", Some(st.exit_code))],
        _ => Vec::new(),
    }
}

fn entry(
    st: &State,
    phase: &str,
    probe: &str,
    observed_state: &str,
    exit_code: Option<i64>,
) -> Value {
    let reason = if phase == "exited" && st.forced {
        "forced"
    } else {
        st.reason.as_deref().unwrap_or("demand")
    };
    let mut observed = json!({"probe": probe, "state": observed_state});
    if let Some(code) = exit_code {
        observed["exitCode"] = json!(code);
    }
    if st.forced && phase == "exited" {
        observed["forced"] = json!(true);
    }
    json!({
        "id": CONTAINER_ID,
        "phase": phase,
        "pid": null,
        "runtime": 8,
        "retries": 0,
        "instance": st.owner.clone(),
        "expiresAt": null,
        "reason": reason,
        "observed": observed
    })
}
