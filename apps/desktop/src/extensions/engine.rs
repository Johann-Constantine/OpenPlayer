//! Capability broker. No file paths, raw player commands or bearer tokens in audit entries.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Request, Response,
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use rmcp::model::{ClientJsonRpcMessage, ClientRequest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, VecDeque},
    convert::Infallible,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use wasmi::{Config, Engine, ExternType, Linker, Module, Store, StoreLimitsBuilder, ValType};

pub type Error = &'static str;
const BAD: Error = "Invalid or incompatible extension";
const DENY: Error = "Permission denied. Review Extensions in OpenPlayer.";
pub const MAX: usize = 24576;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub api: u32,
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub license: String,
    pub version: String,
    pub category: Category,
    pub unit: String,
    module: String,
    sha256: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Timeline,
    VideoInfo,
    SubtitleTiming,
}

fn digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

impl Package {
    fn compile(&self) -> Result<(Engine, Module), Error> {
        if self.api != 1
            || self.id.is_empty()
            || self.id.len() > 48
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.".contains(&b))
            || self.version.split('.').count() != 3
            || self
                .version
                .split('.')
                .any(|p| !p.bytes().all(|b| b.is_ascii_digit()) || p.parse::<u16>().is_err())
            || self.module.len() > 16384
            || self.unit.len() > 16
            || [&self.name, &self.publisher, &self.license, &self.unit]
                .into_iter()
                .any(|s| {
                    s.trim().is_empty()
                        || s.len() > 72
                        || !s
                            .chars()
                            .all(|c| c.is_alphanumeric() || " .-/()%+".contains(c))
                })
        {
            return Err(BAD);
        }
        let bytes = STANDARD.decode(&self.module).map_err(|_| BAD)?;
        if self.sha256 != digest(&bytes) {
            return Err("Extension checksum mismatch");
        }
        let mut config = Config::default();
        config
            .consume_fuel(true)
            .set_max_recursion_depth(32)
            .set_max_stack_height(65536);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, &bytes[..]).map_err(|_| BAD)?;
        if module.imports().next().is_some() {
            return Err("Imports and system access are forbidden");
        }
        let Some(ExternType::Func(func)) = module.get_export("run") else {
            return Err(BAD);
        };
        if func.params() != [ValType::I32; 3] || func.results() != [ValType::I32] {
            return Err(BAD);
        }
        Ok((engine, module))
    }

    pub fn identity(&self) -> String {
        digest(&serde_json::to_vec(self).expect("serializable fields"))
    }
    pub fn inspect(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX {
            return Err("Package too large");
        }
        let p: Self = serde_json::from_slice(bytes).map_err(|_| BAD)?;
        p.compile()?;
        Ok(p)
    }
    pub fn run(&self, input: (i32, i32, i32)) -> Result<i32, Error> {
        let (engine, module) = self.compile()?;
        let mut store = Store::new(
            &engine,
            StoreLimitsBuilder::new()
                .memory_size(65536)
                .memories(1)
                .tables(0)
                .instances(1)
                .build(),
        );
        store.limiter(|s| s);
        store.set_fuel(50_000).map_err(|_| BAD)?;
        let link = Linker::new(&engine);
        link.instantiate_and_start(&mut store, &module)
            .and_then(|i| i.get_typed_func::<(i32, i32, i32), i32>(&store, "run"))
            .and_then(|f| f.call(&mut store, input))
            .map_err(|_| "Plugin stopped after a fault or resource limit")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grant {
    Once,
    Session,
}

#[derive(Default, Serialize)]
pub struct Policy {
    pub grants: BTreeMap<String, Grant>,
    pub audit: VecDeque<String>,
    pub requests: u64,
    #[serde(skip)]
    epoch: u64,
}

pub const TOOLS: [&str; 10] = [
    "playback_status",
    "video_info",
    "pause",
    "resume",
    "seek",
    "rewind",
    "next_chapter",
    "set_speed",
    "select_subtitle",
    "subtitle_delay",
];

impl Policy {
    pub fn record(&mut self, what: &str, action: &str) {
        if self.audit.len() >= 48 {
            self.audit.pop_back();
        }
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.audit.push_front(format!(
            "{:02}:{:02}:{:02} · {} · {}",
            t / 3600 % 24,
            t / 60 % 60,
            t % 60,
            what,
            action
        ));
    }
    pub fn reset(&mut self) -> u64 {
        self.epoch = self.epoch.wrapping_add(1);
        self.requests = 0;
        self.grants.retain(|k, _| k.starts_with("wasm:"));
        self.epoch
    }
    pub fn grant(&mut self, name: &str, mode: Option<Grant>) -> Result<(), Error> {
        if !TOOLS.contains(&name)
            && !name
                .strip_prefix("wasm:")
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(DENY);
        }
        if let Some(mode) = mode {
            if self.grants.len() >= 48 {
                return Err("Revoke unused permissions first");
            }
            self.grants.insert(name.into(), mode);
            self.record(
                if mode == Grant::Once {
                    "Allow once"
                } else {
                    "Session"
                },
                name,
            );
        } else {
            self.grants.remove(name);
            self.record("Revoked", name);
        }
        Ok(())
    }
    pub fn consume(&mut self, name: &str) -> Result<(), Error> {
        match self.grants.get(name) {
            None => {
                self.record("Denied", name);
                return Err(DENY);
            }
            Some(Grant::Once) => {
                self.grants.remove(name);
            }
            Some(Grant::Session) => {}
        }
        self.record("Authorized", name);
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
pub enum Operation {
    Status,
    Info,
    Pause(bool),
    Seek(f64),
    Rewind(f64),
    NextChapter,
    Speed(f64),
    Subtitle(String),
    Delay(f64),
}

fn list() -> Value {
    let tools: Vec<_> = TOOLS
        .iter()
        .map(|&name| {
            let (description, field) = match name {
                "playback_status" => ("Read playback time, length, speed and pause state", None),
                "video_info" => ("Read dimensions, frame rate and bit depth", None),
                "pause" => ("Pause playback", None),
                "resume" => ("Resume playback", None),
                "next_chapter" => ("Skip to the next chapter", None),
                "seek" => (
                    "Seek to an absolute time",
                    Some((
                        "seconds",
                        json!({"type":"number","minimum":0,"maximum":86400}),
                    )),
                ),
                "rewind" => (
                    "Rewind the current video",
                    Some((
                        "seconds",
                        json!({"type":"number","minimum":0,"maximum":600}),
                    )),
                ),
                "set_speed" => (
                    "Set pitch-preserving playback speed",
                    Some(("rate", json!({"type":"number","minimum":0.5,"maximum":2}))),
                ),
                "select_subtitle" => (
                    "Select an existing track by ISO language code, or off",
                    Some((
                        "language",
                        json!({"type":"string","pattern":"^[a-z]{2,3}$"}),
                    )),
                ),
                _ => (
                    "Adjust primary subtitles in milliseconds, positive is later",
                    Some((
                        "milliseconds",
                        json!({"type":"number","minimum":-30000,"maximum":30000}),
                    )),
                ),
            };
            let mut schema = json!({"type":"object","properties":{},"additionalProperties":false});
            if let Some((key, rule)) = field {
                schema["properties"][key] = rule;
                schema["required"] = json!([key]);
            }
            json!({"name":name,"description":description,"inputSchema":schema})
        })
        .collect();
    json!({"tools":tools})
}

fn parse(name: &str, args: &serde_json::Map<String, Value>) -> Result<Operation, Error> {
    let invalid = "Invalid tool or arguments";
    let number = |key: &str, lo: f64, hi: f64| {
        args.get(key)
            .and_then(Value::as_f64)
            .filter(|x| args.len() == 1 && (lo..=hi).contains(x))
            .ok_or(invalid)
    };
    Ok(match name {
        "playback_status" if args.is_empty() => Operation::Status,
        "video_info" if args.is_empty() => Operation::Info,
        "pause" | "resume" if args.is_empty() => Operation::Pause(name == "pause"),
        "next_chapter" if args.is_empty() => Operation::NextChapter,
        "seek" => Operation::Seek(number("seconds", 0., 86400.)?),
        "rewind" => Operation::Rewind(number("seconds", 0., 600.)?),
        "set_speed" => Operation::Speed(number("rate", 0.5, 2.)?),
        "subtitle_delay" => Operation::Delay(number("milliseconds", -30000., 30000.)? / 1000.),
        "select_subtitle" if args.len() == 1 => {
            let lang = args
                .get("language")
                .and_then(Value::as_str)
                .filter(|s| (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase()))
                .ok_or(invalid)?;
            Operation::Subtitle(lang.into())
        }
        _ => return Err(invalid),
    })
}

type Invoke = Arc<dyn Fn(Operation) -> Result<Value, Error> + Send + Sync>;
struct Endpoint {
    port: u16,
    bearer: String,
    epoch: u64,
    policy: Arc<Mutex<Policy>>,
    call: Invoke,
}
type Reply = Response<Full<Bytes>>;
fn reply(status: u16, value: Option<Value>) -> Reply {
    Response::builder()
        .status(status)
        .header("Cache-Control", "no-store")
        .header("Content-Type", "application/json")
        .body(Full::new(
            value.map(|v| v.to_string()).unwrap_or_default().into(),
        ))
        .expect("fixed headers")
}
impl Endpoint {
    async fn handle(&self, req: Request<Incoming>) -> Reply {
        let headers = req.headers();
        let unique = |name: &str| {
            let mut values = headers.get_all(name).iter();
            let v = values.next()?.to_str().ok()?;
            values.next().is_none().then_some(v.to_owned())
        };
        if req.uri() != "/mcp"
            || req.uri().authority().is_some()
            || headers.contains_key("origin")
            || unique("host") != Some(format!("127.0.0.1:{}", self.port))
        {
            return reply(403, None);
        }
        if unique("authorization").as_deref() != Some(&self.bearer) {
            return reply(401, None);
        }
        if req.method() != hyper::Method::POST {
            return reply(405, None);
        }
        if !unique("content-type").is_some_and(|v| {
            matches!(
                v.to_ascii_lowercase().as_str(),
                "application/json"
                    | "application/json; charset=utf-8"
                    | "application/json;charset=utf-8"
            )
        }) || headers.contains_key("content-encoding")
        {
            return reply(415, None);
        }
        if headers.contains_key("mcp-protocol-version")
            && !matches!(
                unique("mcp-protocol-version").as_deref(),
                Some("2025-03-26" | "2025-06-18" | "2025-11-25")
            )
        {
            return reply(400, None);
        }
        let Ok(payload) = Limited::new(req.into_body(), 8192).collect().await else {
            return reply(413, None);
        };
        self.rpc(&payload.to_bytes())
    }
    fn rpc(&self, bytes: &[u8]) -> Reply {
        let Ok(mut p) = self.policy.lock() else {
            return reply(503, None);
        };
        if p.epoch != self.epoch {
            return reply(401, None);
        }
        let Ok(message) = serde_json::from_slice::<ClientJsonRpcMessage>(bytes) else {
            return reply(400, None);
        };
        p.requests += 1;
        if matches!(message, ClientJsonRpcMessage::Notification(_)) {
            return reply(202, None);
        }
        let Some((req, id)) = message.into_request() else {
            return reply(400, None);
        };
        let result = match req {
            ClientRequest::InitializeRequest(init) => {
                let wanted = init.params.protocol_version.to_string();
                let version = match wanted.as_str() {
                    "2025-03-26" | "2025-06-18" => wanted.as_str(),
                    _ => "2025-11-25",
                };
                json!({"protocolVersion":version,"serverInfo":{"name":"OpenPlayer","version":env!("CARGO_PKG_VERSION")},"capabilities":{"tools":{}}})
            }
            ClientRequest::PingRequest(_) => json!({}),
            ClientRequest::ListToolsRequest(_) => list(),
            ClientRequest::CallToolRequest(req) => {
                let name = req.params.name.as_ref();
                let outcome =
                    parse(name, &req.params.arguments.unwrap_or_default()).and_then(|op| {
                        p.consume(name)?;
                        (self.call)(op)
                    });
                let failed = outcome.is_err();
                if failed && TOOLS.contains(&name) {
                    p.record("Rejected", name)
                }
                let text = match outcome {
                    Ok(v) => v.to_string(),
                    Err(msg) => msg.to_owned(),
                };
                json!({"content":[{"type":"text","text":text}],"isError":failed})
            }
            _ => {
                return reply(
                    200,
                    Some(
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unsupported MCP method"}}),
                    ),
                );
            }
        };
        reply(200, Some(json!({"jsonrpc":"2.0","id":id,"result":result})))
    }
}

/// One short-lived, stateless request per connection. No independent socket
/// tasks can survive cancellation, and a stale endpoint cannot consume grants.
pub struct Listener {
    pub port: u16,
    pub secret: String,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.task.abort()
    }
}
impl Listener {
    pub fn live(&self) -> bool {
        !self.task.is_finished()
    }
    pub fn start(policy: Arc<Mutex<Policy>>, call: Invoke) -> Result<Self, Error> {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|_| "Token generation failed")?;
        let secret = STANDARD.encode(key);
        // Inside a Tauri async command the Tokio reactor is already entered.
        let listener =
            std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "Loopback unavailable")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "Socket unavailable")?;
        let port = listener
            .local_addr()
            .map_err(|_| "Socket unavailable")?
            .port();
        let socket =
            tokio::net::TcpListener::from_std(listener).map_err(|_| "Socket unavailable")?;
        let epoch = policy
            .lock()
            .map_err(|_| "Permissions unavailable")?
            .reset();
        let ep = Arc::new(Endpoint {
            port,
            bearer: format!("Bearer {secret}"),
            epoch,
            policy,
            call,
        });
        let task = tokio::spawn(async move {
            let mut start = Instant::now();
            let mut count = 0;
            while let Ok((client, addr)) = socket.accept().await {
                if !addr.ip().is_loopback() {
                    continue;
                }
                if start.elapsed() >= Duration::from_secs(1) {
                    count = 0;
                    start = Instant::now()
                }
                count += 1;
                if count > 20 {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
                let service = service_fn(|req| async { Ok::<_, Infallible>(ep.handle(req).await) });
                let mut builder = http1::Builder::new();
                builder.keep_alive(false).max_buf_size(16384);
                let _ = tokio::time::timeout(
                    Duration::from_secs(3),
                    builder.serve_connection(TokioIo::new(client), service),
                )
                .await;
            }
        });
        Ok(Self { port, secret, task })
    }
}

/// Single-line MCP stdio bridge for an already enabled player. No discovery,
/// redirects, remote hosts, implicit player launch or secret-bearing argv.
pub async fn forward(port: u16, token: &str, line: &[u8]) -> Result<Vec<u8>, Error> {
    let failed = "Local session unavailable";
    if port < 1024 || line.len() > 8192 || STANDARD.decode(token).map_or(true, |v| v.len() != 32) {
        return Err(failed);
    }
    let request = Request::post("/mcp")
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Host", format!("127.0.0.1:{port}"))
        .header("Authorization", format!("Bearer {token}"))
        .body(Full::new(Bytes::copy_from_slice(line)))
        .map_err(|_| failed)?;
    tokio::time::timeout(Duration::from_secs(4), async move {
        let socket = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .map_err(|_| failed)?;
        let (mut send, conn) = hyper::client::conn::http1::handshake(TokioIo::new(socket))
            .await
            .map_err(|_| failed)?;
        let task = tokio::spawn(conn);
        let result = async {
            let response = send.send_request(request).await.map_err(|_| failed)?;
            match response.status().as_u16() {
                202 => Ok(vec![]),
                200 => {
                    let body = Limited::new(response.into_body(), 16384)
                        .collect()
                        .await
                        .map_err(|_| failed)?
                        .to_bytes();
                    let parsed: Value = serde_json::from_slice(&body).map_err(|_| failed)?;
                    serde_json::to_vec(&parsed).map_err(|_| failed)
                }
                _ => Err(failed),
            }
        }
        .await;
        task.abort();
        result
    })
    .await
    .map_err(|_| failed)?
}
