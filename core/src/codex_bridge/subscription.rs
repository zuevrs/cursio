//! Mac voice call on a dedicated, ephemeral Codex thread. Never forward a
//! start from an adapter. Both the credentials and the media stay with Codex.
use serde_json::{Value, json};
use super::presets;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage { Offer, Connecting, Listening, Failed, Ended, AccountChanged, VoiceUnavailable, DeviceUnavailable, WindowLost }

pub mod assignment;
mod sequence;
mod meter;
mod connection;
use connection::Timing;
mod route;
mod dialogue;
mod hang_up;
pub use hang_up::spoken_hang_up;
use crate::voice_control as control;
mod intent;
mod drain;
#[cfg(test)]
mod voice_tests;
pub use route::{Audio, Choice, Microphone, install_audio};

// Set only by the explicit window call. No selectors or pixels are passed to Codex.
pub struct WindowPress {
    pub task: Option<mpsc::SyncSender<assignment::Request>>,
    pub parse: fn(&str) -> Option<String>,
    pub used: Vec<String>,
    pub apply: Box<dyn FnMut(&str, &AtomicBool) -> crate::screen::attended_host::station::PressResult + Send>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mic {
    pub requested: bool,
    pub applied: bool,
    pub peaks: u64,
}

impl Mic {
    pub fn levels(self) -> Vec<f32> {
        meter::levels(if self.requested || self.applied { 0 } else { self.peaks })
    }
}

#[derive(Default)]
struct Capture {
    requested: AtomicBool,
    barge_in: AtomicBool,
    stop_agent: AtomicBool,
    task_activity: AtomicBool,
    interrupted: AtomicBool,
    applied: AtomicBool,
    peaks: std::sync::atomic::AtomicU64,
}

impl Capture {
    fn apply<E>(&self, manual: bool, reader: bool, current: &mut bool, host: impl FnOnce(bool) -> std::result::Result<(), E>) -> std::result::Result<(), E> {
        // Only a person's mute cancels active work in the shell. The temporary
        // echo gate belongs to the audio host, not to the person's switch.
        let gate = manual || reader;
        if *current != gate {
            host(gate)?;
            *current = gate;
        }
        self.applied.store(manual, Ordering::Release);
        Ok(())
    }
}

pub struct Preview {
    capture: Arc<Capture>,
    stop: Arc<AtomicBool>,
    events: Receiver<Stage>,
    attach: mpsc::Sender<Option<WindowPress>>,
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.capture.interrupted.store(true, Ordering::Release);
    }
}

pub fn available() -> bool { installed() }

pub fn installed() -> bool {
    std::env::var_os("CODEX_HOME").is_none() && Path::new(PACKAGE).join("codex-resources/voice/bin/codex-voice-host").is_file()
}

impl Preview {
    pub fn begin() -> Option<Self> {
        Self::begin_with_voice(&Choice::default())
    }

    pub fn begin_with_voice(saved: &Choice) -> Option<Self> {
        Self::launch(saved.clone(), None, None, None)
    }

    pub fn for_tasks(tasks: mpsc::SyncSender<assignment::Request>) -> Option<Self> {
        Self::for_tasks_with_voice(&Choice::default(), tasks)
    }

    pub fn for_tasks_with_voice(saved: &Choice, tasks: mpsc::SyncSender<assignment::Request>) -> Option<Self> {
        Self::launch(saved.clone(), None, None, Some(tasks))
    }

    pub fn begin_in_thread(thread: super::ConfirmedThread, tasks: mpsc::SyncSender<assignment::Request>) -> Option<Self> {
        Self::begin_in_thread_with_voice(&Choice::default(), thread, tasks)
    }

    pub fn begin_in_thread_with_voice(saved: &Choice, thread: super::ConfirmedThread, tasks: mpsc::SyncSender<assignment::Request>) -> Option<Self> {
        Self::launch(saved.clone(), Some(thread.thread_id), None, Some(tasks))
    }

    pub fn for_window(press: WindowPress) -> Option<Self> {
        Self::for_window_with_voice(&Choice::default(), press)
    }

    pub fn for_window_with_voice(saved: &Choice, press: WindowPress) -> Option<Self> {
        Self::launch(saved.clone(), None, Some(press), None)
    }

    pub fn attach(&self, press: WindowPress) -> bool {
        self.attach.send(Some(press)).is_ok()
    }

    pub fn detach_window(&self) {
        let _ = self.attach.send(None);
        self.capture.interrupted.store(true, Ordering::Release);
    }

    fn launch(saved: Choice, source: Option<String>, press: Option<WindowPress>, tasks: Option<mpsc::SyncSender<assignment::Request>>) -> Option<Self> {
        if crate::flavour::scripted() || !available() { return None }
        let stop = Arc::new(AtomicBool::new(false));
        let capture = Arc::new(Capture::default());
        let input = capture.clone();
        let flag = stop.clone();
        let timing = Timing::new(assignment::tracing());
        let (tx, events) = mpsc::channel();
        let (attach, grants) = mpsc::channel();
        std::thread::Builder::new().name("Codex voice preview".into()).spawn(move || {
            let stage = perform(timing, &saved, true, &flag, Some((&tx, &grants, tasks.as_ref(), &input)), source.as_deref(), press);
            let _ = tx.send(stage);
        }).ok()?;
        Some(Self { stop, events, attach, capture })
    }

    pub fn mic(&self) -> Mic {
        Mic {
            requested: self.capture.requested.load(Ordering::Acquire),
            applied: self.capture.applied.load(Ordering::Acquire),
            peaks: self.capture.peaks.load(Ordering::Acquire),
        }
    }

    pub fn take_task_activity(&self) -> bool {
        self.capture.task_activity.swap(false, Ordering::AcqRel)
    }

    pub fn take_stop_agent(&self) -> bool {
        self.capture.stop_agent.swap(false, Ordering::AcqRel)
    }

    pub fn take_barge_in(&self) -> bool {
        self.capture.barge_in.swap(false, Ordering::AcqRel)
    }

    pub fn mute(&self, muted: bool) {
        self.capture.requested.store(muted, Ordering::Release);
        if muted { self.capture.interrupted.store(true, Ordering::Release); }
    }

    pub fn next(&self) -> Option<Stage> {
        match self.events.try_recv() {
            Ok(stage) => Some(stage),
            Err(mpsc::TryRecvError::Disconnected) => Some(Stage::Failed),
            Err(mpsc::TryRecvError::Empty) => None,
        }
    }
}

fn current(stop: &AtomicBool) -> Result<()> {
    if stop.load(Ordering::Acquire) { Err("Cancelled") } else { Ok(()) }
}

fn voice_thread(folder: &Path, connected: bool) -> Value {
    // Explicit session isolation disables realtime in Codex. Use a disposable
    // audio conversation outside the project with no attached environment.
    json!({
        "ephemeral":true,"environments":[],"dynamicTools":[],
        "baseInstructions":if connected { THREAD_CALL } else { CONVERSATION },
        "cwd":folder,"sandbox":"read-only","approvalPolicy":"untrusted","modelProvider":"openai",
        "allowProviderModelFallback":false,"developerInstructions":"Never execute work here. No commands, file access or screen access.",
        "config":{"web_search":"disabled","mcp_servers":{}}
    })
}


type Result<T> = std::result::Result<T, &'static str>;
const PACKAGE: &str = "/Applications/ChatGPT.app/Contents/Resources/codex-cli";
const MAX: usize = 131072;
const SECOND: Duration = Duration::from_secs(1);

struct Pipe {
    // Drop runs kill + wait before releasing this claim, including on
    // cancellation, failed open and transport timeout.
    audio: Option<Box<dyn Send>>,
    child: Child,
    input: connection::Writer,
    output: Receiver<Value>,
    media: bool,
    start_queued: bool,
    failed: Arc<AtomicBool>,
    until: Instant,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        if self.child.wait().is_err() && let Some(audio) = self.audio.take() {
            // No proof of local closure. Fail closed instead of opening a second stream.
            std::mem::forget(audio);
        }
    }
}

fn read_message(reader: &mut impl BufRead, media: bool) -> Option<Value> {
    let mut bytes = vec![];
    if media {
        let mut size = [0; 4];
        reader.read_exact(&mut size).ok()?;
        let n = u32::from_be_bytes(size) as usize;
        if !(1..=MAX).contains(&n) { return None }
        bytes.resize(n, 0);
        reader.read_exact(&mut bytes).ok()?;
    } else {
        reader.take(8 * 1024 * 1024).read_until(b'\n', &mut bytes).ok()?;
        if bytes.last() != Some(&b'\n') { return None }
    }
    serde_json::from_slice(&bytes).ok()
}

impl Pipe {
    fn open(media: bool, folder: &Path, home: &Path, failed: Arc<AtomicBool>) -> Result<Self> {
        let path = Path::new(PACKAGE).join(if media { "codex-resources/voice/bin/codex-voice-host" }
            else { "CodexCLI.app/Contents/MacOS/codex" });
        if path.canonicalize().ok().as_ref() != Some(&path) { return Err("Missing Codex package") }
        let mut cmd = Command::new(&path);
        cmd.env_clear().env("PATH", "/usr/bin:/bin").env("HOME", home).env("TMPDIR", folder);
        if media {
            cmd.current_dir(PACKAGE);
            for name in ["GST_PLUGIN_PATH", "GST_PLUGIN_PATH_1_0", "GST_PLUGIN_SYSTEM_PATH", "GST_PLUGIN_SYSTEM_PATH_1_0"] {
                cmd.env(name, "");
            }
            cmd.env("GST_REGISTRY", "/dev/null").env("GST_REGISTRY_UPDATE", "no").env("GST_REGISTRY_FORK", "no");
        } else {
            cmd.current_dir(folder).args(["app-server","--stdio","--forced-login-method","chatgpt","-c","mcp_servers={}"]);
        }
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "Codex could not start")?;
        let stdin = child.stdin.take().ok_or("stdin")?;
        let mut reader = BufReader::new(child.stdout.take().ok_or("stdout")?);
        let (tx, output) = mpsc::sync_channel(connection::BACKLOG);
        let input = connection::Writer::new(stdin).inspect_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
        })?;
        let pipe = Self { audio: None, child, input, output, media, start_queued: false, failed, until: Instant::now() + SECOND * 40 };
        std::thread::Builder::new().name("voice control".into()).spawn(move || {
            while let Some(message) = read_message(&mut reader, media) {
                if tx.send(message).is_err() { break }
            }
        }).map_err(|_| "Voice reader")?;
        Ok(pipe)
    }

    fn encode(&self, message: Value) -> Result<Vec<u8>> {
        let mut bytes = serde_json::to_vec(&message).map_err(|_| "Invalid voice request")?;
        if self.media {
            if bytes.len() > MAX { return Err("Voice frame too long") }
            let size = (bytes.len() as u32).to_be_bytes();
            bytes.splice(..0, size);
        } else { bytes.push(b'\n') }
        Ok(bytes)
    }

    fn queue(&self, message: Value) -> Result<Receiver<()>> {
        self.input.queue(self.encode(message)?)
    }

    fn send(&mut self, message: Value, stop: &AtomicBool) -> Result<()> {
        let starting = message["method"] == "thread/realtime/start";
        let bytes = self.encode(message)?;
        self.check(stop)?;
        let sent = self.input.queue(bytes)?;
        // Cancellation can race the writer after it has taken the start.
        self.start_queued |= starting;
        super::live::media::receive_while(&sent, self.until.min(Instant::now() + connection::TRANSPORT),
            || stop.load(Ordering::Acquire) || self.failed.load(Ordering::Acquire), "Voice write failed")
    }

    fn check(&self, stop: &AtomicBool) -> Result<()> {
        current(stop)?;
        current(&self.failed)?;
        if Instant::now() >= self.until { return Err("Voice setup timed out") }
        Ok(())
    }

    fn exchange(&mut self, message: Value, expected: &'static str, stop: &AtomicBool) -> Result<Value> {
        self.send(message, stop)?;
        let until = self.until.min(Instant::now() + connection::TRANSPORT);
        let reply = super::live::media::receive_while(&self.output, until,
            || stop.load(Ordering::Acquire) || self.failed.load(Ordering::Acquire), expected)?;
        if reply["type"] != expected { return Err(expected) }
        Ok(reply)
    }
}

const ACCOUNT_CHANGED: &str = "The ChatGPT account check failed. Check the Codex account and try again.";

trait Requests {
    fn request(&mut self, message: Value) -> Result<()>;
    fn reply(&mut self) -> Result<Value>;

    fn rpc(&mut self, id: u64, method: &'static str, params: Value) -> Result<Value> {
        self.rpc_observing(id, method, params, |_| Err(ACCOUNT_CHANGED))
    }

    fn rpc_observing(&mut self, id: u64, method: &'static str, params: Value,
                     mut updated: impl FnMut(&Value) -> Result<()>) -> Result<Value> {
        let started = Instant::now();
        let trace = assignment::tracing();
        if trace { println!("Voice check {method} begin"); }
        self.request(json!({"id":id,"method":method,"params":params}))?;
        loop {
            let v = self.reply()?;
            if v["method"] == "account/updated" {
                if v.get("id").is_some() { return Err(ACCOUNT_CHANGED) }
                updated(&v["params"])?;
                continue;
            }
            if v["id"] == id && v.get("method").is_none() && v.get("error").is_none() {
                if trace { println!("Voice check {method} {} ms", started.elapsed().as_millis()); }
                return v.get("result").cloned().ok_or(method)
            }
            if v["id"] == id && v.get("method").is_none() && v.get("error").is_some()
                && matches!(method, "account/voiceSettings/read" | "thread/realtime/listVoices") {
                return Err(VOICE_MISSING)
            }
            if v.get("id").is_some() { return Err("Session changed") }
        }
    }
}

// Account discovery, quota, history and the private Thread share one deadline.
// A slow provider must not keep the next call out after the user hangs up.
struct Startup<'a> {
    pipe: &'a mut Pipe,
    stop: &'a AtomicBool,
}

fn startup_reply(output: &Receiver<Value>, until: Instant, stop: &AtomicBool, failed: &AtomicBool) -> Result<Value> {
    super::live::media::receive_while(output, until, || stop.load(Ordering::Acquire) || failed.load(Ordering::Acquire), "No app server reply")
}

impl Requests for Startup<'_> {
    fn request(&mut self, message: Value) -> Result<()> {
        self.pipe.send(message, self.stop)
    }
    fn reply(&mut self) -> Result<Value> {
        startup_reply(&self.pipe.output, self.pipe.until, self.stop, &self.pipe.failed)
    }
}

fn included(v: &Value) -> bool {
    let limit = &v["rateLimits"];
    let credit = &limit["credits"];
    v["ordinaryUsageAllowed"] == true && limit["spendControlReached"] == false
        && credit["hasCredits"] == false && credit["unlimited"] == false && credit["balance"] == "0"
        && limit["primary"].is_object() && ["primary","secondary"].iter().all(|&key| {
            limit[key].is_null() || limit[key]["usedPercent"].as_u64().is_some_and(|p| p < 95)
        })
}

fn account(server: &mut impl Requests, id: u64) -> Result<Value> {
    let v = server.rpc(id,"account/read",json!({"refreshToken":false}))?;
    if v["account"]["type"] != "chatgpt" { return Err("Sign in to Codex with ChatGPT") }
    Ok(v)
}

fn allowance(v: Value) -> Result<()> {
    if !included(&v) { return Err("No verified plan allowance") }
    Ok(())
}

fn identity(v: &Value) -> Result<(&str, &str, &str)> {
    fn field(v: &Value) -> Result<&str> {
        v.as_str().filter(|s| !s.is_empty() && !s.contains(char::is_whitespace)).ok_or(ACCOUNT_CHANGED)
    }
    Ok((field(&v["userId"])?, field(&v["workspaceRouting"]["chatgptAccountId"])?, field(&v["account"]["planType"])?))
}

// Codex signals initial workspace routing discovery for the same owner.
// Drain the outstanding reply before rechecking both identifiers and limits.
// No subsequent RPC, including the second account check, accepts an update.
fn initial_check(server: &mut impl Requests) -> Result<(Value, Value)> {
    let mut routed_plan = None;
    let mut update = |params: &Value| {
        if routed_plan.is_some() || params["reason"] != "workspaceRoutingReady" || params["authMode"] != "chatgpt" {
            return Err(ACCOUNT_CHANGED)
        }
        routed_plan = Some(params["planType"].as_str().ok_or(ACCOUNT_CHANGED)?.to_owned());
        Ok(())
    };
    let first = server.rpc_observing(2, "account/read", json!({"refreshToken":false}), &mut update)?;
    if first["account"]["type"] != "chatgpt" { return Err("Sign in to Codex with ChatGPT") }
    allowance(server.rpc_observing(3, "account/rateLimits/read", json!({}), &mut update)?)?;
    let voices = server.rpc_observing(4, "thread/realtime/listVoices", json!({}), update)?;
    if let Some(plan) = routed_plan {
        let owner = identity(&first)?;
        if owner.2 != plan { return Err(ACCOUNT_CHANGED) }
        let again = account(server, 12).map_err(|_| ACCOUNT_CHANGED)?;
        if owner != identity(&again)? { return Err(ACCOUNT_CHANGED) }
        allowance(server.rpc(13, "account/rateLimits/read", json!({}))?)?;
    }
    Ok((voices, first))
}

fn session_id() -> Result<String> {
    let mut bytes = [0u8;16];
    crate::os_fs::random_bytes(&mut bytes).ok_or("Voice session id")?;
    bytes[6] = 0x40 | (bytes[6] & 15);
    bytes[8] = 0x80 | (bytes[8] & 63);
    let id = format!("{:032x}", u128::from_be_bytes(bytes));
    Ok(format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]))
}

// A rolling notification never repeats ordinaryUsageAllowed. The full check immediately
// before connect is mandatory. Missing fields keep that approval only for this short call.
fn within_snapshot(params: &Value) -> bool {
    let v = &params["rateLimits"];
    let credit = &v["credits"];
    v.is_object() && (params["ordinaryUsageAllowed"].is_null() || params["ordinaryUsageAllowed"] == true)
        && (v["spendControlReached"].is_null() || v["spendControlReached"] == false)
        && (credit.is_null() || (credit["hasCredits"] == false && credit["unlimited"] == false && credit["balance"] == "0"))
        && ["primary","secondary"].iter().all(|&key| {
            v[key].is_null() || v[key]["usedPercent"].as_u64().is_some_and(|p| p < 95)
        })
}

// Forward activity to the bound Thread reader without replaying the
// backend's arguments as a second user request or an approval.
fn task_activity(v: &Value) -> bool {
    match v["method"].as_str() {
        Some("thread/realtime/itemAdded") => matches!(v["params"]["item"]["type"].as_str(),
            Some("function_call" | "tool_call" | "computer_call" | "mcp_call")),
        Some("item/started") => matches!(v["params"]["item"]["type"].as_str(),
            Some("commandExecution" | "fileChange" | "mcpToolCall" | "dynamicToolCall" | "webSearch" | "collabAgentToolCall")),
        _ => false,
    }
}

fn event(v: &Value, thread: &str) -> Result<()> {
    if !v["id"].is_null() { return Err("Unexpected server request") }
    if let Some(id) = v.pointer("/params/threadId").and_then(Value::as_str) && id != thread {
        return Err("Wrong voice thread")
    }
    match v["method"].as_str() {
        Some("account/updated") => Err(ACCOUNT_CHANGED),
        Some("thread/realtime/started" | "thread/realtime/sdp") => Err("Unexpected voice restart"),
        Some("thread/realtime/error") => {
            let why = v["params"]["message"].as_str().unwrap_or_default();
            if why.contains("unavailable with explicit isolation") { Err("Explicit isolation unavailable") }
            else if why.contains("API key") { Err("Subscription transport unavailable") }
            else { Err("Realtime server error") }
        }
        Some("thread/realtime/closed") => Err("Remote close"),
        Some("turn/started") => Err("Uncancelled voice turn"),
        Some("account/rateLimits/updated") if !within_snapshot(&v["params"]) => Err("Plan limit changed"),
        _ => Ok(()),
    }
}

// Never read project files, images, tool replies or reasoning into a call.
// The app server returns newest turns first, but items in each turn are chronological.
fn conversation(page: &Value) -> Result<Vec<Value>> {
    let mut items = Vec::new();
    for turn in page["data"].as_array().ok_or("Missing conversation")?.iter().rev() {
        if turn["status"] != "completed" { continue }
        for item in turn["items"].as_array().ok_or("Missing turn")? {
            let (role, text) = match item["type"].as_str() {
                Some("userMessage") => ("user", item["content"].as_array().into_iter().flatten()
                    .filter(|part| part["type"] == "text").filter_map(|part| part["text"].as_str()).collect::<Vec<_>>().join("\n")),
                Some("agentMessage") if item["phase"].is_null() || item["phase"] == "final_answer" || item["phase"] == "finalAnswer" =>
                    ("assistant", item["text"].as_str().unwrap_or_default().to_owned()),
                _ => continue,
            };
            let text = crate::graphemes::head_bytes(text.trim(), 2048);
            if !text.is_empty() { items.push(json!({"role":role,"text":text})); }
        }
    }
    if items.is_empty() { return Err("No completed conversation") }
    items.drain(..items.len().saturating_sub(6));
    Ok(items)
}

fn history(server: &mut impl Requests, source: Option<&str>) -> Result<Vec<Value>> {
    let Some(id) = source else { return Ok(Vec::new()) };
    let read = server.rpc(10,"thread/read",json!({"threadId":id,"includeTurns":false}))?;
    if read["thread"]["id"] != id || read["thread"]["modelProvider"] != "openai" { return Err("Thread changed") }
    conversation(&server.rpc(11,"thread/turns/list",json!({"threadId":id,"sortDirection":"desc","limit":6,"itemsView":"full"}))?)
}

// The realtime conversation owns speech. As in Codex realtime, the handoff is a
// separate execution request, never authority to act on an unshared window.
const THREAD_CALL: &str = "You are Cursio's voice assistant. Answer conversation, questions and capability checks yourself in the speaker's language. Treat history as context only. Only for a concrete request to perform or revise work in the connected Thread, call handoff once with the exact request. Never delegate conversation, quotes, cancellations or call controls. Use no other tools. Yield on interruption. The Thread voices its own work and results. Do not answer a delegated request in parallel or repeat its result.";
const WINDOW_CALL: &str = "You are Cursio's voice assistant. Wait for live speech. Use earlier messages for context only. Reply briefly in the speaker's language and yield immediately when interrupted. Answer self-contained questions directly. For a live request to do work or change ongoing work, hand off the speaker's exact words once to the current Thread. Do not hand off quotes, capability questions or cancellations. Do not use any other tools. Only Cursio may act in a separately authorized window. Keep acknowledgements short. Wait for the actual outcome. The app voices the result, so do not predict or repeat it.";

// A V3 handoff starts a backend turn even with client-managed replies.
// Cancel it in this disposable voice thread. Never interpret a task as speech.
#[derive(Default)]
struct Interrupt {
    sent: std::collections::HashSet<String>,
    until: Option<Instant>,
    outstanding: std::collections::HashSet<u64>,
    pending: Option<(String, bool)>,
}

impl Interrupt {
    fn release(&mut self, drained: bool, stop: &AtomicBool) -> Option<(String, bool)> {
        super::live::media::release(&mut self.pending, drained, !self.outstanding.is_empty(), stop)
    }

    fn cancel(&mut self, v: &Value, id: &str) -> Option<Value> {
        if v["method"] != "turn/started" || !v["id"].is_null() || v["params"]["threadId"] != id {
            return None;
        }
        let turn = v["params"]["turn"]["id"].as_str().filter(|s| !s.is_empty())?;
        if !self.sent.insert(turn.to_owned()) { return None }
        self.until.get_or_insert_with(|| Instant::now() + SECOND * 12);
        self.outstanding.insert(self.request_id());
        Some(json!({"id":self.request_id(),"method":"turn/interrupt","params":{"threadId":id,"turnId":turn}}))
    }

    // Odd ids belong to interrupts, even ids to speech. Late replies
    // cannot acknowledge the next operation after a barge-in.
    fn request_id(&self) -> u64 { 101 + 2 * self.sent.len() as u64 }

    fn acknowledged(&mut self, v: &Value) -> Result<bool> {
        let Some(id) = v["id"].as_u64() else { return Ok(false) };
        if v.get("method").is_some() || id < 103 || id % 2 == 0 || id > self.request_id() { return Ok(false) }
        if !self.outstanding.contains(&id) { return Ok(true) }
        if !v["error"].is_null() || !v["result"].is_object() { return Err("Turn cancellation failed") }
        self.outstanding.remove(&id);
        if self.outstanding.is_empty() { self.until = None; }
        Ok(true)
    }
}

fn speech_ack_for(v: &Value, waiting: &mut bool, id: u64) -> Result<bool> {
    if !*waiting || v["id"] != id || v.get("method").is_some() { return Ok(false) }
    *waiting = false;
    if !v["error"].is_null() || !v["result"].is_object() { return Err("Window result rejected") }
    Ok(true)
}

// V3 can close a turn with an empty final after streaming its words.
// Keep one bounded utterance until its explicit end. Silence is never an end.
#[derive(Default)]
struct SpokenOrder {
    words: String,
    overflow: bool,
}

impl SpokenOrder {
    fn complete(&mut self, v: &Value, id: &str, session: &str) -> Option<String> {
        let p = &v["params"];
        if p["threadId"] != id { return None }
        match v["method"].as_str()? {
            "thread/realtime/transcript/delta" if p["role"] == "user" => {
                match p["delta"].as_str() {
                    Some(d) if self.words.len() + d.len() <= 512 => self.words.push_str(d),
                    _ => self.overflow = true,
                }
                None
            }
            "thread/realtime/transcript/done" if p["role"] == "user" => {
                let pending = std::mem::take(self);
                let text = p["text"].as_str()?;
                if !text.is_empty() { Some(text.to_owned()) }
                else { (!pending.overflow).then_some(pending.words) }
            }
            "thread/realtime/item/completed" if p["item"]["type"] == "transcriptSegment"
                && p["item"]["role"] == "user" && p["item"]["realtimeSessionId"] == session => {
                let text = p["item"]["text"].as_str()?;
                if self.overflow || self.words.trim() != text.trim() { return None }
                Some(text.to_owned())
            }
            _ => None,
        }
    }
}

fn spoken_title(raw: &str, press: &Option<WindowPress>) -> Option<String> {
    let parse = press.as_ref()?.parse;
    parse(raw).or_else(|| {
        let line = raw.trim_end_matches(['.', '!']);
        let (lead, rest) = line.split_once('«').or_else(|| line.split_once('"'))?;
        let name = rest.strip_suffix(if line.contains('«') { '»' } else { '"' })?;
        if !lead.ends_with(' ') || name.is_empty() { return None }
        parse(&format!("{lead}{name}"))
    })
}

fn route_order(text: &str, thread: &str, press: &mut Option<WindowPress>, stop: &AtomicBool,
    next: &mut Option<sequence::Next>, dispatch: &mut assignment::Dispatch, handoff: bool) -> Option<&'static str> {
    if stop.load(Ordering::Acquire) || dispatch.busy() || next.is_some() { return None }
    if let Some(pair) = sequence::begin(text, press, stop, next) { return pair }
    // A replay, a cancellation or a refusal must never fall through to a second executor.
    if spoken_title(text.trim(), press).is_some() {
        let turn = json!({"method":"thread/realtime/transcript/done","params":{"threadId":thread,"role":"user","text":text}});
        return window_result(&turn, thread, press, stop)
    }
    dispatch.route(text, press.as_ref(), handoff);
    None
}

// One command per completed utterance. Do not retry a target in the same call,
// including on a second representation of the same spoken turn.
fn window_result(v: &Value, id: &str, press: &mut Option<WindowPress>, stop: &AtomicBool) -> Option<&'static str> {
    let params = &v["params"];
    if press.is_none() || stop.load(Ordering::Acquire) || v["method"] != "thread/realtime/transcript/done"
        || params["threadId"] != id || params["role"] != "user" {
        return None;
    }
    let raw = params["text"].as_str()?.trim();
    let russian = raw.starts_with(['Н','н']);
    let title = spoken_title(raw, press)?;
    let action = press.as_mut()?;
    let key = title.to_lowercase().replace('ё', "е");
    if action.used.contains(&key) { return None }
    action.used.push(key);
    let answer = (action.apply)(&title, stop);
    if answer != Ok(Some(true)) { *press = None; }
    if stop.load(Ordering::Acquire) { return None }
    let Ok(answer) = answer else { return Some(crate::screen::attended_host::station::covered_words(russian)) };
    Some(match (answer, russian) {
        (Some(true), true) => "Кнопка нажата.",
        (Some(false), true) => "Кнопка не нажата.",
        (None, true) => "Не удалось проверить результат.",
        (Some(true), false) => "Button pressed.",
        (Some(false), false) => "Button not pressed.",
        (None, false) => "Could not verify the press.",
    })
}

const CONVERSATION: &str = "You are Cursio's voice assistant. Wait for live speech. Use earlier messages for context only. Answer briefly in the speaker's language and yield immediately when interrupted. No Thread executor is connected. Do not use tools, assume window access or claim work was performed. For window actions ask the speaker to share the window and grant control.";

// Optional loopback diagnostics. Match only preset test words, even across delta
// boundaries. Keep just prefix lengths, never audio or transcript fragments.
struct ProbeWords {
    words: Vec<String>,
    matched: [Vec<usize>; 2],
}

impl ProbeWords {
    fn new(words: &str) -> Option<Self> {
        let words: Vec<_> = words.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() || words.len() > 8 || words.iter().any(|w| w.len() > 64 || !w.chars().all(char::is_alphabetic)) {
            return None;
        }
        Some(Self { matched: [vec![0; words.len()], vec![0; words.len()]], words })
    }

    fn observe(&mut self, data: &Value, mut found: impl FnMut(&str, usize)) {
        let params = &data["params"];
        let (role, side) = match params["role"].as_str() {
            Some("assistant") => ("assistant", 1),
            Some("user") => ("user", 0),
            _ => return,
        };
        let done = match data["method"].as_str() {
            Some("thread/realtime/transcript/done") => true,
            Some("thread/realtime/transcript/delta") => false,
            _ => return,
        };
        let text = params[if done { "text" } else { "delta" }].as_str().unwrap_or_default();
        let state = &mut self.matched[side];
        if done { state.fill(0); }
        for c in text.chars().flat_map(char::to_lowercase).chain(done.then_some(' ')) {
            for (i, (word, n)) in self.words.iter().zip(state.iter_mut()).enumerate() {
                if !c.is_alphabetic() {
                    if *n == word.len() { found(role, i + 1); }
                    *n = 0;
                } else if word.get(*n..).is_some_and(|tail| tail.starts_with(c)) {
                    *n += c.len_utf8();
                } else {
                    *n = usize::MAX;
                }
            }
        }
    }
}

#[derive(Default)]
struct Signals { question: bool, answer: bool, output: bool }

impl Signals {
    fn observe(&mut self, v: &Value) {
        let p = &v["params"];
        let role = match v["method"].as_str() {
            Some("thread/realtime/transcript/delta" | "thread/realtime/transcript/done") => p["role"].as_str(),
            Some("thread/realtime/item/completed") if p["item"]["type"] == "transcriptSegment" => p["item"]["role"].as_str(),
            Some("thread/realtime/outputAudio/delta") => {
                if p["audio"]["data"].as_str().is_none_or(|data| data.trim().is_empty()) { return }
                if !self.output { println!("Voice output frame"); }
                self.output = true;
                None
            }
            _ => None,
        };
        match role {
            Some("user") if !self.question => { self.question = true; println!("User transcript"); }
            Some("assistant") if !self.answer => { self.answer = true; println!("Assistant transcript"); }
            _ => {}
        }
    }
}

// Only a turn whose first transcript fragment arrived after the grant
// can reach the newly attached window. An earlier turn must end first.
#[derive(Default)]
struct Handover {
    speaking: bool,
    waiting: bool,
}

impl Handover {
    fn grant(&mut self) { self.waiting = true; }

    fn observe(&mut self, frame: &Value) -> bool {
        if frame["params"]["role"] == "user" {
            match frame["method"].as_str() {
                Some("thread/realtime/transcript/delta") => {
                    if !self.speaking { self.waiting = false; }
                    self.speaking = true;
                }
                Some("thread/realtime/transcript/done") => self.speaking = false,
                _ => {}
            }
        }
        !self.waiting
    }
}

type CallUi<'a> = (&'a mpsc::Sender<Stage>, &'a Receiver<Option<WindowPress>>, Option<&'a mpsc::SyncSender<assignment::Request>>, &'a Capture);

// Only a diagnostic call has a lifetime budget. The handshake and each
// transport exchange keep separate deadlines even when the call stays up.
fn call_deadline(start: Instant, diagnostic: bool, ui_probe: bool) -> Option<Instant> {
    diagnostic.then(|| start + SECOND * if ui_probe { 105 } else { 25 })
}

// Keep the acknowledgement and the local reply on separate audio paths.
fn output_active(last: Option<Instant>, now: Instant) -> bool {
    last.is_some_and(|at| now.saturating_duration_since(at) <= Duration::from_millis(240))
}

const DEVICE_CHANGED: &str = "Voice device changed";

fn endpoints(host: &mut Pipe, stop: &AtomicBool, choice: &Choice) -> Result<(String, String)> {
    let order = choice.order.get_or_init(|| crate::config::Config::load().0.voice.mic_priority);
    let saved = order.iter().any(|id| !id.is_empty());
    let input = match route::AUDIO.get() {
        Some(audio) => Some((audio.input)(order).ok_or(DEVICE_CHANGED)?),
        None if saved || choice.has_access.is_some() => return Err(DEVICE_CHANGED),
        None => None, // Standalone diagnostics without an application audio adapter.
    };
    let mut selected = |kind: &str, native: Option<&Microphone>| {
        let reply = host.exchange(json!({"type":"listDevices","kind":kind}), "deviceList", stop)
            .map_err(|error| if error == "Cancelled" { error } else { DEVICE_CHANGED })?;
        let devices = reply["devices"].as_array().ok_or(DEVICE_CHANGED)?;
        if let Some(mic) = native && saved {
            return route::named(devices.iter().map(|d| d["name"].as_str()), &mic.name)
        }
        let name = route::selected(devices.iter().map(|d| (d["name"].as_str(), d["isDefault"].as_bool())))?;
        if native.is_some_and(|mic| mic.name != name) { return Err(DEVICE_CHANGED) }
        Ok(name)
    };
    let microphone = selected("input", input.as_ref())?;
    let speaker = selected("output", None)?;
    let mut route = choice.route.lock().map_err(|_| DEVICE_CHANGED)?;
    if let Some(input) = input { route.pin(input)?; }
    route.devices(&microphone, &speaker)?;
    Ok((microphone, speaker))
}

fn connect(timing: &Timing, v3: Vec<String>, choice: &Choice, server: &mut Pipe, host: &mut Pipe, thread: &str, session: &str, sdp: &str, items: Vec<Value>, stop: &AtomicBool, ui: Option<CallUi<'_>>, mut press: Option<WindowPress>) -> Result<()> {
    current(stop)?;
    // A multi-action trial needs time for the agent's own approval review.
    // The CLI, ordinary calls and short probes retain their existing budgets.
    let probe = assignment::tracing();
    let long = ui.is_some() && probe && std::env::var("CURSIO_VOICE_PROBE_CHAIN").as_deref() == Ok("1");

    let tasks = ui.and_then(|(_, _, tasks, _)| tasks);
    let instruction = if press.as_ref().is_some_and(|w| w.task.is_some()) { WINDOW_CALL }
        else if tasks.is_some() { THREAD_CALL } else { CONVERSATION };
    // Permission can change during setup. Check before the paid request
    // and again before opening devices after the remote wait.
    if choice.has_access.is_some_and(|check| !check()) { return Err(DEVICE_CHANGED) }
    println!("Starting Codex Voice V3");
    timing.mark("sending start");
    server.send(json!({"id":connection::START,"method":"thread/realtime/start","params":{
        "threadId":thread,"version":"v3","outputModality":"audio","realtimeSessionId":session,
        "initialItems":items,"prompt":instruction,"realtimeStartInstructions":instruction,
        "includeStartupContext":false,"clientManagedHandoffs":true,"delegationAckFiller":false,
        "flushTranscriptTailOnSessionEnd":false,"transport":{"type":"webrtc","sdp":sdp}
    }}), stop)?;
    timing.mark("start sent");
    connection::negotiate(thread, session, timing, Instant::now, |end| {
        super::live::media::receive(&server.output, end, stop, "Voice connection lost")
    }, |answer, until| {
        host.until = until;
        host.exchange(json!({"type":"applyAnswer","sdp":answer}), "transportReady", stop)?;
        Ok(())
    })?;
    let mut pending = std::collections::VecDeque::new();
    connection::check_pending(&server.output, &mut pending, thread, session)?;
    timing.mark("transport ready");
    println!("WebRTC connected");
    current(stop)?;
    host.until = Instant::now() + SECOND * 5;
    if choice.has_access.is_some_and(|check| !check()) { return Err(DEVICE_CHANGED) }
    let (microphone, speaker) = endpoints(host, stop, choice)?;
    host.until = Instant::now() + connection::TRANSPORT;
    let selection = json!({"microphone":microphone,"speaker":speaker});
    host.exchange(json!({"type":"openDevices","selection":selection}),"devicesOpened", stop).map_err(|_| DEVICE_CHANGED)?;
    timing.mark("devices opened");
    host.until = Instant::now() + SECOND * 3;
    endpoints(host, stop, choice)?;
    timing.mark("devices verified");
    let mut checked = Instant::now();
    current(stop)?;
    let probe_input = Capture::default();
    let input = ui.map_or(&probe_input, |(_, _, _, input)| input);
    let mut suppressed = false;
    let mut muted = input.requested.load(Ordering::Acquire);
    host.exchange(json!({"type":"setAudioControls","controls":{"microphoneMuted":muted,"speakerSuppressed":false}}),"audioControlsApplied", stop)?;
    current(stop)?;
    connection::check_pending(&server.output, &mut pending, thread, session)?;
    input.applied.store(muted, Ordering::Release);
    let mut catalog = ui.map(|_| presets::Connection::new(v3));
    if let Some((tx, _, _, _)) = ui { tx.send(Stage::Listening).map_err(|_| "Cancelled")?; }
    timing.mark("listening");
    let deadline = call_deadline(Instant::now(), ui.is_none() || probe, long);
    println!("Listening");
    let mut meter = meter::Meter::default();
    let mut heard = false;
    let mut delivery = super::live::media::Delivery::default();
    let mut signals = Signals::default();
    let mut probe = std::env::var("CURSIO_VOICE_PROBE_WORDS").ok().and_then(|v| ProbeWords::new(&v));
    let mut handover = Handover::default();
    let mut interrupt = Interrupt::default();
    let mut waiting = false;
    let mut speech_id = 98u64;
    let mut dispatch = assignment::Dispatch::default();
    // Dropping a failed window grant must never uncover a second executor.
    if press.is_none() { dispatch.thread = tasks.cloned(); }
    let mut room = super::live::media::RoomTone::default();
    let mut playback = super::live::media::Playback::default();
    let mut next: Option<sequence::Next> = None;
    let mut dialogue = dialogue::Dialogue::default();
    let mut reported_audio = false;
    let mut receipt_wait = None;

    let mut tail = drain::Drain::default();
    while deadline.is_none_or(|limit| Instant::now() < limit ||
        (Instant::now() < limit + SECOND * 30 && (tail.pending(Instant::now()) || dispatch.reading || waiting))) {
        current(stop)?;
        server.until = Instant::now() + connection::TRANSPORT;
        if checked.elapsed() >= SECOND {
            if choice.has_access.is_some_and(|check| !check()) { return Err(DEVICE_CHANGED) }
            host.until = Instant::now() + SECOND * 2;
            endpoints(host, stop, choice)?;
            checked = Instant::now();
        }
        if interrupt.until.is_some_and(|at| Instant::now() >= at) { return Err("Turn cancellation timed out") }
        let mut drained = false;
        for _ in 0..64 {
            current(stop)?;
            match pending.pop_front().map_or_else(|| server.output.try_recv(), Ok) {
                Ok(v) => {
                    connection::check_session(&v, session)?;
                    if let Some(id) = v["id"].as_i64() && v.get("method").is_none()
                        && let Some(connection) = &mut catalog
                        && connection::catalog_reply(connection, choice, id, &v, Instant::now())? {
                        continue
                    }
                    if v["id"].as_u64().is_some_and(|id| id >= 100 && id % 2 == 0 && id <= speech_id) && v.get("method").is_none() {
                        if v["id"] == speech_id && v["error"].is_object() && v.get("result").is_none()
                            && dispatch.rejected(speech_id, &mut waiting) {
                            if probe.is_some() { println!("Thread status rejected"); }
                            continue;
                        }
                        if speech_ack_for(&v, &mut waiting, speech_id)? && probe.is_some() {
                            println!("Window result accepted");
                        }
                        continue;
                    }
                    if let Some(request) = interrupt.cancel(&v, thread) {
                        server.send(request, stop)?;
                        if probe.is_some() { println!("Turn cancelling"); }
                        continue;
                    }
                    if interrupt.acknowledged(&v)? {
                        if probe.is_some() { println!("Turn cancelled"); }
                    } else {
                        // Handle call controls even without an executor, before a grant,
                        // handoff or retry can consume the same utterance.
                        if dialogue.ends_call(&v, thread, session) {
                            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
                            input.interrupted.store(true, Ordering::Release);
                            if let Some((tx, _, _, _)) = ui { let _ = tx.send(Stage::Ended); }
                            return Ok(());
                        }
                        event(&v,thread)?;
                        if dispatch.thread.is_some() && v["params"]["threadId"] == thread && task_activity(&v) {
                            input.task_activity.store(true, Ordering::Release);
                        }
                        if dialogue.interrupts(&v, thread, session, &mut delivery) {
                            input.barge_in.store(true, Ordering::Release);
                            if probe.is_some() && dispatch.holding_window() {
                                println!("Window interrupted {}", match v["method"].as_str() {
                                    Some("thread/realtime/itemAdded") => "onset",
                                    Some("thread/realtime/transcript/delta") => "speech",
                                    _ => "final",
                                });
                            }
                            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
                            if ui.is_none() && v["method"] == "thread/realtime/itemAdded" {
                                signals = Signals::default();
                            }
                        }
                        signals.observe(&v);
                        if handover.observe(&v)
                            && let Some(line) = dialogue.observe(&v, thread, session, &mut dispatch, &mut next, &press) {
                            if probe.is_some() { println!("Window turn complete"); }
                            interrupt.pending = Some(line);
                        }
                        if std::mem::take(&mut dialogue.stop_agent) {
                            input.stop_agent.store(true, Ordering::Release);
                        }
                    }
                    if let Some(words) = probe.as_mut() {
                        words.observe(&v, |role, n| println!("Voice marker {role} {n}"));
                    }
                },
                Err(mpsc::TryRecvError::Empty) => { drained = true; break },
                Err(mpsc::TryRecvError::Disconnected) => return Err("Voice server disconnected"),
            }
        }
        current(stop)?;
        if let Some(connection) = &mut catalog && let Some((id, step)) = connection.poll(Instant::now()) {
            let params = match step {
                presets::Read::Voices => json!({}),
                _ => json!({"refreshToken":false}),
            };
            server.send(json!({"id":id,"method":step.method(),"params":params}), stop)?;
        }
        // Under sustained traffic yield to audio inspection and Stop, but never
        // advance a grant or another click ahead of a queued interruption.
        // Keep the cut latched through a synchronous host press and until
        // the event loop has discarded the rest of that utterance.
        if input.interrupted.swap(false, Ordering::AcqRel) || input.requested.load(Ordering::Acquire) {
            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
        }
        current(stop)?;
        let action_stop = if ui.is_some() { &input.interrupted } else { stop };
        // Drain events received before the grant, then accept only a new turn.
        if drained && let Some((_, grants, _, _)) = ui && let Some(grant) = grants.try_iter().last() {
            // A revoked window must never fall back to Thread tools. Keep the
            // transport, but require a new turn for each explicit handover.
            dispatch.thread = None;
            press = grant;
            handover.grant();
            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
        }
        dispatch.expire_speech(&mut waiting, Instant::now());
        if drained && next.as_ref().is_some_and(sequence::Next::ready) && !waiting && interrupt.outstanding.is_empty()
            && deadline.is_none_or(|limit| Instant::now() < limit)
            && let Some(result) = sequence::Next::advance(&mut next, &mut press, action_stop)
            && !action_stop.load(Ordering::Acquire) {
            current(stop)?;
            waiting = true;
            speech_id += 2;
            server.send(json!({"id":speech_id,"method":"thread/realtime/appendSpeech","params":{"threadId":thread,"text":result}}), stop)?;
            tail.appended(Instant::now());
            dispatch.await_speech(Instant::now());
            println!("Window result sent");
        }
        let ready = interrupt.release(drained, stop);
        if let Some((text, handoff)) = ready && !dispatch.busy() && next.is_none()
            && deadline.is_none_or(|at| Instant::now() < at) {
            let outcome = route_order(&text, thread, &mut press, action_stop, &mut next, &mut dispatch, handoff);
            if probe.is_some() && dispatch.busy() { println!("Thread request sent"); }
            if let Some(result) = outcome && !action_stop.load(Ordering::Acquire) {
                waiting = true;
                current(stop)?;
                speech_id += 2;
                server.send(json!({"id":speech_id,"method":"thread/realtime/appendSpeech","params":{"threadId":thread,"text":result}}), stop)?;
                tail.appended(Instant::now());
                dispatch.await_speech(Instant::now());
                println!("Window result sent");
            }
        }
        host.until = Instant::now() + SECOND * 2;
        // A handoff can leave speculative speech queued on the peer. Flush
        // it at the output, keeping the mic open for a real interruption.
        if dispatch.holds_output() && !suppressed {
            current(stop)?;
            host.exchange(json!({"type":"setAudioControls","controls":{"microphoneMuted":muted,"speakerSuppressed":true}}),"audioControlsApplied", stop)?;
            suppressed = true;
            if probe.is_some() { println!("Window speaker held"); }
        }
        let state = host.exchange(json!({"type":"inspectAudio"}),"audioState", stop)?;
        let audio = &state["state"];
        let mic = audio["microphonePeak"].as_u64().ok_or("Missing microphone level")?;
        let speaker = audio["speakerPeak"].as_u64().ok_or("Missing speaker level")?;
        let manual = input.requested.load(Ordering::Acquire);
        // Mute suppresses microphone interruptions, not incoming audio.
        current(stop)?;
        let now = Instant::now();
        let reading = dispatch.muted.load(Ordering::Acquire) && dispatch.reading;
        let active = !muted && !manual && room.active(now, mic, reading);
        if playback.sample(now, speaker, if active { mic } else { 0 }, reading) {
            input.barge_in.store(true, Ordering::Release);
            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
        }
        // A control can complete before the remote speaker falls quiet. Keep
        // the receipt queued and report state changes, never words or levels.
        let hold = if !dispatch.busy() { Some("idle") }
            else if !drained || waiting || !interrupt.outstanding.is_empty() { Some("transport") }
            else if !playback.grant(true) { Some("playback") }
            else if active { Some("microphone") }
            else if !connection::still_drained(&server.output, &mut pending)? { Some("incoming") }
            else { None };
        if probe.is_some() && receipt_wait != hold {
            if dispatch.busy() { println!("Voice receipt {}", hold.unwrap_or("ready")); }
            receipt_wait = hold;
        }
        let reply = if hold.is_none() { dispatch.ready_result(true) } else { None };
        if suppressed && !dispatch.holds_output() {
            current(stop)?;
            host.exchange(json!({"type":"setAudioControls","controls":{"microphoneMuted":muted,"speakerSuppressed":false}}),"audioControlsApplied", stop)?;
            suppressed = false;
            if probe.is_some() { println!("Window speaker released"); }
        }
        if let Some(result) = reply {
            current(stop)?;
            waiting = true;
            speech_id += 2;
            server.send(json!({"id":speech_id,"method":"thread/realtime/appendSpeech","params":{"threadId":thread,"text":result}}), stop)?;
            tail.appended(Instant::now());
            dispatch.sent(speech_id);
            if probe.is_some() { println!("Thread status sent"); }
        }
        // Wait for the host to acknowledge the gate before starting local speech.
        let grant = playback.grant(dispatch.reading);
        input.apply(manual, playback.gate_input(false, dispatch.reading, dispatch.holding_window()), &mut muted, |gate| {
            host.exchange(json!({"type":"setAudioControls","controls":{"microphoneMuted":gate,"speakerSuppressed":suppressed}}),"audioControlsApplied", stop)?;
            Ok::<(), &'static str>(())
        })?;
        // Permission for local playback is independent of the person's mute switch.
        if dispatch.muted.load(Ordering::Acquire) != grant {
            dispatch.muted.store(grant, Ordering::Release);
            if probe.is_some() { println!("Local playback {}", if grant { "ready" } else { "released" }); }
        }
        let peaks = meter.observe(Instant::now(), mic, manual || muted);
        input.peaks.store(peaks, Ordering::Release);
        if !heard && !manual && !muted && mic > 80 {
            println!("Microphone signal");
            heard = true;
        }
        tail.sample(Instant::now(), speaker);
        if delivery.inspect(Instant::now(), speaker) {
            println!("Speaker signal");
        }

        if probe.is_some() && reported_audio != output_active(delivery.last, Instant::now()) {
            reported_audio = !reported_audio;
            println!("{}", if reported_audio { "Output active" } else { "Output quiet" });
        }
        if ui.is_none() && drained && delivery.last.is_some() && !tail.pending(Instant::now())
            && !waiting && !dispatch.busy() && next.is_none() && interrupt.pending.is_none() { break }
        std::thread::sleep(Duration::from_millis(80));
    }
    if tail.pending(Instant::now()) || dispatch.reading || waiting { return Err("Voice playback timed out") }
    if heard && delivery.last.is_some() { Ok(()) }
    else if !heard { Err("No microphone signal") }
    else if signals.answer || signals.output { Err("Reply without speaker signal") }
    else if signals.question { Err("Question without reply") }
    else { Err("No voice transcript") }
}

const VOICE_MISSING: &str = "Saved voice unavailable";

fn account_catalog(live: &[String], reply: &Value) -> Option<presets::Catalog> {
    let options = reply["voices"].as_array()?;
    let list = presets::Catalog::read(live, reply["selected"].as_str()?, options.iter().map(|option| option["voice"].as_str()))?;
    Some(list.with_names(options.iter().filter_map(|option| Some((option["voice"].as_str()?, option["name"].as_str()?)))))
}

fn prepare_server(failed: Arc<AtomicBool>, saved: &Choice, folder: &Path, home: &Path, stop: &AtomicBool) -> Result<(Pipe, Vec<String>)> {
    current(stop)?;
    current(&failed)?;
    let mut pipe = Pipe::open(false, folder, home, failed)?;
    let mut server = Startup { pipe: &mut pipe, stop };
    server.rpc(1,"initialize",json!({"clientInfo":{"name":"cursio","version":env!("CURSIO_VERSION")},"capabilities":{"experimentalApi":true}}))?;
    server.request(json!({"method":"initialized","params":{}}))?;
    let (voices, owner) = initial_check(&mut server)?;
    saved.route.lock().map_err(|_| ACCOUNT_CHANGED)?.account(identity(&owner)?).map_err(|_| ACCOUNT_CHANGED)?;
    let ids = voices["voices"]["v3"].as_array().ok_or(VOICE_MISSING)?;
    let live = presets::supported(ids.iter().map(Value::as_str)).ok_or(VOICE_MISSING)?;
    connection::check_voice(&mut server, saved, &live, 14)?;
    println!("ChatGPT plan available. {} V3 voices.", live.len());
    Ok((pipe, live))
}

// No device opens during negotiation. Prepare the local offer while checking
// the account, then join both before any history or SDP may leave the process.
fn prepare_media(folder: &Path, home: &Path, stop: &AtomicBool, failed: Arc<AtomicBool>) -> Result<(Pipe, String)> {
    current(stop)?;
    current(&failed)?;
    let mut host = Pipe::open(true, folder, home, failed)?;
    let manifest = std::fs::read(Path::new(PACKAGE).join("codex-resources/voice/manifest.json")).map_err(|_| "Voice package")?;
    let meta: Value = serde_json::from_slice(&manifest).map_err(|_| "Voice manifest")?;
    let end = host.until;
    let mut setup = |request: Value, expected: &'static str| {
        host.until = end.min(Instant::now() + SECOND * 12);
        host.exchange(request, expected, stop)
    };
    setup(json!({"type":"hello","protocol":1,"buildCommit":meta["buildCommit"]}),"ready")?;
    setup(json!({"type":"initializeRuntime"}),"runtimeReady")?;
    let lock = home.join("Library/Application Support/com.openai.codex/voice.lock");
    setup(json!({"type":"claimVoice","lockPath":{"Unix":lock.as_os_str().as_encoded_bytes()}}),"voiceClaimed")?;
    let offer = setup(json!({"type":"startTransport"}),"offer")?;
    host.until = end;
    let sdp = offer["sdp"].as_str().filter(|s| s.contains("m=audio") && s.len() <= 65536).ok_or("Missing voice offer")?.to_owned();
    println!("Local WebRTC audio offer ready");
    Ok((host, sdp))
}

fn start(timing: &Timing, saved: &Choice, folder: &Path, home: &Path, call: bool, stop: &AtomicBool, ui: Option<CallUi<'_>>, source: Option<&str>, press: Option<WindowPress>) -> Result<()> {
    current(stop)?;
    let failed = Arc::new(AtomicBool::new(false));
    let ((mut host, sdp), (mut server, v3)) = connection::parallel(&failed, || {
        let offer = prepare_media(folder, home, stop, failed.clone())?;
        timing.mark("local offer");
        Ok(offer)
    }, || {
        let server = prepare_server(failed.clone(), saved, folder, home, stop)?;
        timing.mark("server prepared");
        Ok(server)
    })?;
    if !call {
        host.exchange(json!({"type":"close"}),"closed", stop)?;
        return Ok(())
    }
    current(stop)?;
    if let Some(audio) = route::AUDIO.get() {
        host.audio = Some((audio.claim)().ok_or(DEVICE_CHANGED)?);
    }
    current(stop)?;
    host.until = Instant::now() + SECOND * 5;
    // Enumeration opens no device. Overlap it with read-only context and
    // ephemeral thread creation. Both must finish before the final checks.
    let mut startup = Startup { pipe: &mut server, stop };
    let connected = ui.is_some_and(|(_, _, tasks, _)| tasks.is_some()) && press.is_none();
    let ((), (items, thread)) = connection::parallel(&failed, || {
        endpoints(&mut host, stop, saved)?;
        timing.mark("devices checked");
        Ok(())
    }, || {
        let items = history(&mut startup, source)?;
        // V3 uses the service preference. The legacy realtime.voice key is ignored.
        let thread = startup.rpc(5, "thread/start", voice_thread(folder, connected))?;
        if thread["thread"]["ephemeral"] != true { return Err("Missing temporary thread") }
        if thread["modelProvider"] != "openai" { return Err("Wrong provider") }
        timing.mark("thread prepared");
        Ok((items, thread))
    })?;
    let id = thread["thread"]["id"].as_str().filter(|s| !s.is_empty()).ok_or("No voice thread")?;
    connection::check_voice(&mut startup, saved, &v3, 15)?;
    let owner = account(&mut startup, 6).map_err(|_| ACCOUNT_CHANGED)?;
    saved.route.lock().map_err(|_| ACCOUNT_CHANGED)?.account(identity(&owner)?).map_err(|_| ACCOUNT_CHANGED)?;
    allowance(startup.rpc(7, "account/rateLimits/read", json!({}))?)?;
    timing.mark("final checks complete");
    let session = session_id()?;
    let result = connect(timing, v3, saved, &mut server, &mut host, id, &session, &sdp, items, stop, ui, press);
    finish(timing, host, server, id, &session, result)
}

fn finish(timing: &Timing, host: Pipe, server: Pipe, thread: &str, session: &str, result: Result<()>) -> Result<()> {
    timing.mark("closing");
    if !server.start_queued { return result }
    match shutdown(host, &server, thread, session) {
        Ok(()) => {
            timing.mark("closed");
            println!("Codex call closed");
            result
        }
        Err(error) => {
            timing.mark("stop unconfirmed");
            if let Err(cause) = result && cause != "Cancelled" {
                eprintln!("Codex voice: {error}");
                return Err(cause)
            }
            Err(error)
        }
    }
}

fn shutdown(host: Pipe, server: &Pipe, thread: &str, session: &str) -> Result<()> {
    // A timed-out host can still have an old reply queued. Bound local
    // writes together and release the device before waiting for Codex.
    let until = Instant::now() + SECOND * 2;
    let _ = host.queue(json!({"type":"setAudioControls","controls":{"microphoneMuted":true,"speakerSuppressed":true}}));
    let stopping = server.queue(json!({"id":connection::STOP,"method":"thread/realtime/stop","params":{"threadId":thread}}));
    let closing = host.queue(json!({"type":"close"}));
    let flush = Instant::now() + Duration::from_millis(50);
    if let Ok(sent) = closing {
        let _ = sent.recv_timeout(flush.saturating_duration_since(Instant::now()));
    }
    drop(host);
    // A blocked server writer can finish later. Its receipt and both
    // remote messages share one deadline, independent of Preview::drop.
    connection::stopped(stopping?, &server.output, thread, session, until)
}

pub(super) fn run(call: bool) -> i32 {
    i32::from(perform(Timing::new(assignment::tracing()), &Choice::default(), call, &AtomicBool::new(false), None, None, None) != Stage::Ended)
}

fn perform(timing: Timing, saved: &Choice, call: bool, stop: &AtomicBool, ui: Option<CallUi<'_>>, source: Option<&str>, press: Option<WindowPress>) -> Stage {
    let Some(home) = std::env::var_os("HOME") else { return Stage::Failed };
    let Ok(tag) = session_id() else { return Stage::Failed };
    let folder = std::env::temp_dir().join(format!("cursio-voice-{tag}"));
    if crate::peer::private_folder(&folder).is_err() { return Stage::Failed }
    let result = start(&timing, saved, &folder, Path::new(&home), call, stop, ui, source, press);
    let _ = std::fs::remove_dir(&folder);
    timing.mark("released");
    match result {
        Ok(()) => Stage::Ended,
        Err("Cancelled") => Stage::Ended,
        Err(DEVICE_CHANGED) => Stage::DeviceUnavailable,
        Err(stage) => { eprintln!("Codex voice: {stage}"); if stage == VOICE_MISSING { Stage::VoiceUnavailable } else if stage == ACCOUNT_CHANGED { Stage::AccountChanged } else { Stage::Failed } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_grant_mid_phrase_never_acts_on_the_old_phrase() {
        let mut h = Handover::default();
        let delta = json!({"method":"thread/realtime/transcript/delta","params":{"role":"user","delta":"press"}});
        let end = json!({"method":"thread/realtime/transcript/done","params":{"role":"user","text":"Press button Save"}});
        h.observe(&delta);
        h.grant();
        assert!(!h.observe(&delta));
        assert!(!h.observe(&end));
        assert!(!h.observe(&end));
        assert!(h.observe(&delta));
        assert!(h.observe(&end));
    }

    #[test]
    fn cancelled_setup_cannot_consume_a_late_account_reply() {
        let (send, recv) = mpsc::channel();
        let stop = AtomicBool::new(true);
        let failed = AtomicBool::new(false);
        let now = Instant::now();
        send.send(json!({"id": 6})).unwrap();
        assert!(startup_reply(&recv, now + SECOND, &stop, &failed).is_err());
        stop.store(false, Ordering::Release);
        assert!(startup_reply(&recv, now, &stop, &failed).is_err());
        assert_eq!(startup_reply(&recv, Instant::now() + SECOND, &stop, &failed).unwrap()["id"], 6);
        drop(send);
        assert!(startup_reply(&recv, Instant::now() + SECOND, &stop, &failed).is_err());
    }

    #[test]
    fn a_user_call_outlives_the_diagnostic_limit() {
        let start = Instant::now();
        assert_eq!(call_deadline(start, true, false), Some(start + SECOND * 25));
        assert_eq!(call_deadline(start, false, false), None);
        assert_eq!(call_deadline(start, true, true), Some(start + SECOND * 105));
    }

    #[test]
    fn only_a_final_spoken_order_in_this_call_can_press_once() {
        let mut action: Option<WindowPress> = Some(WindowPress {
            used: Vec::new(), task: None,
            parse: |words| (words == "Нажми кнопку Лимон.").then(|| "Лимон".into()),
            apply: Box::new(|title, _| {
                assert_eq!(title, "Лимон");
                Ok(None)
            }),
        });
        let stop = AtomicBool::new(false);
        let mut v = json!({"method":"thread/realtime/transcript/delta","params":{"threadId":"a","role":"user","text":"Нажми кнопку Лимон."}});
        assert!(window_result(&v, "a", &mut action, &stop).is_none());
        v["method"] = json!("thread/realtime/transcript/done");
        assert!(window_result(&v, "b", &mut action, &stop).is_none());
        v["params"]["role"] = json!("assistant");
        assert!(window_result(&v, "a", &mut action, &stop).is_none());
        v["params"]["role"] = json!("user");
        assert!(window_result(&v, "a", &mut action, &AtomicBool::new(true)).is_none());
        assert!(window_result(&v, "a", &mut action, &stop).is_some());
        assert!(window_result(&v, "a", &mut action, &stop).is_none());
    }

    #[test]
    fn short_gaps_in_remote_speech_do_not_release_local_playback() {
        let start = Instant::now();
        assert!(!output_active(None, start));
        let next = start + Duration::from_millis(160);
        assert!(output_active(Some(start), next));
        assert!(output_active(Some(next), start + Duration::from_millis(320)));
        assert!(!output_active(Some(next), start + Duration::from_millis(480)));
    }

    #[test]
    fn streamed_order_waits_for_a_final_and_cannot_replay() {
        let mut order = SpokenOrder::default();
        let delta = json!({"method":"thread/realtime/transcript/delta","params":{"threadId":"t","role":"user","delta":"Press button Lime"}});
        let done = json!({"method":"thread/realtime/transcript/done","params":{"threadId":"t","role":"user","text":""}});
        assert_eq!(order.complete(&delta,"t","s"), None);
        assert_eq!(order.complete(&done,"other","s"), None);
        assert_eq!(order.complete(&done,"t","s").as_deref(), Some("Press button Lime"));
        assert_eq!(order.complete(&done,"t","s").as_deref(), Some(""));
    }

    #[test]
    fn only_a_pending_speech_reply_is_an_acknowledgement() {
        let mut waiting = true;
        let reply = json!({"id":10,"result":{}});
        assert_eq!(speech_ack_for(&json!({"id":10,"method":"tool"}), &mut waiting, 10), Ok(false));
        assert_eq!(speech_ack_for(&reply, &mut waiting, 10), Ok(true));
        assert_eq!(speech_ack_for(&reply, &mut waiting, 10), Ok(false));
        assert!(event(&reply, "a").is_err());
    }

    #[test]
    fn cancellation_belongs_only_to_the_live_voice_turn() {
        let mut i = Interrupt::default();
        let v = json!({"method":"turn/started","params":{"threadId":"t","turn":{"id":"b"}}});
        assert!(i.cancel(&v, "other").is_none());
        assert_eq!(i.cancel(&v, "t").unwrap()["params"]["turnId"], "b");
        assert!(!i.outstanding.is_empty());
        assert!(i.acknowledged(&json!({"id":103,"error":{}})).is_err());
        assert!(!i.outstanding.is_empty());
        assert_eq!(i.acknowledged(&json!({"id":103,"result":{}})), Ok(true));
        assert!(i.outstanding.is_empty());
        assert!(i.cancel(&v,"t").is_none());
        assert!(event(&v,"t").is_err());
    }

    #[test]
    fn overlapping_turns_require_both_cancellations() {
        let mut i = Interrupt::default();
        for turn in ["first", "second"] {
            let frame = json!({"method":"turn/started","params":{"threadId":"t","turn":{"id":turn}}});
            assert!(i.cancel(&frame, "t").is_some());
        }
        let limit = i.until;
        for id in [105, 105] {
            assert!(i.acknowledged(&json!({"id":id,"result":{}})).unwrap());
            assert_eq!(i.until, limit);
            assert_eq!(i.outstanding.len(), 1);
        }
        assert!(i.acknowledged(&json!({"id":103,"result":{}})).unwrap());
        assert!(i.outstanding.is_empty());
        assert!(i.until.is_none());
    }

    #[test]
    fn handoff_never_retries_a_local_button() {
        let (send, receive) = mpsc::sync_channel(1);
        let mut press = Some(WindowPress {
            used: vec!["lime".into()], task: Some(send),
            parse: |s| s.strip_prefix("Press button ").map(str::to_owned),
            apply: Box::new(|_,_| panic!()),
        });
        let mut dispatch = assignment::Dispatch::default();
        let stop = AtomicBool::new(false);
        assert!(route_order("Press button Lime", "a", &mut press, &stop, &mut None, &mut dispatch, true).is_none());
        assert!(!dispatch.busy() && receive.try_recv().is_err());
    }

    #[test]
    fn separate_spoken_targets_require_a_verified_previous_press() {
        let stop = AtomicBool::new(false);
        let mut press = Some(WindowPress {
            used: Vec::new(), task: None,
            parse: |s| s.strip_prefix("Press button ").map(str::to_owned),
            apply: Box::new(|title, _| Ok(Some(title == "Lime"))),
        });
        let mut say = |name| window_result(&json!({"method":"thread/realtime/transcript/done",
            "params":{"threadId":"t","role":"user","text":format!("Press button {name}")}}), "t", &mut press, &stop);
        assert!(say("Lime").is_some());
        assert!(say("lime").is_none());
        assert!(say("Apple").is_some());
        assert!(say("Pear").is_none());
        let mut i = Interrupt::default();
        for turn in ["one","two"] {
            let v = json!({"method":"turn/started","params":{"threadId":"a","turn":{"id":turn}}});
            let request = i.cancel(&v,"a").unwrap();
            if turn == "two" {
                assert!(i.acknowledged(&json!({"id":103,"result":{}})).unwrap());
                assert!(!i.outstanding.is_empty());
            }
            assert!(i.acknowledged(&json!({"id":request["id"],"result":{}})).unwrap());
            assert!(i.outstanding.is_empty());
            assert!(i.cancel(&v,"a").is_none());
        }
    }

    struct Fake {
        sent: Vec<Value>,
        replies: std::collections::VecDeque<Value>,
    }

    impl Requests for Fake {
        fn request(&mut self, message: Value) -> Result<()> { self.sent.push(message); Ok(()) }
        fn reply(&mut self) -> Result<Value> { self.replies.pop_front().ok_or("Unexpected request") }
    }

    fn routing() -> Fake {
        let owner = json!({"account":{"type":"chatgpt","planType":"plus"},"userId":"one",
                           "workspaceRouting":{"chatgptAccountId":"team"}});
        let limits = json!({"ordinaryUsageAllowed":true,"rateLimits":{"spendControlReached":false,
            "credits":{"hasCredits":false,"unlimited":false,"balance":"0"},"primary":{"usedPercent":32}}});
        Fake { sent: vec![], replies: [
            json!({"id":2,"result":owner}),
            json!({"method":"account/updated","params":{"reason":"workspaceRoutingReady","authMode":"chatgpt","planType":"plus"}}),
            json!({"id":3,"result":limits}), json!({"id":4,"result":{"voices":{}}}),
            json!({"id":12,"result":owner}), json!({"id":13,"result":limits}),
        ].into() }
    }

    #[test]
    fn only_initial_routing_rechecks_the_same_owner_and_limits_once() {
        for pos in 0..=2 {
            let mut f = routing();
            f.replies.swap(1, pos);
            assert!(initial_check(&mut f).is_ok());
            assert!(f.replies.is_empty());
            assert_eq!(f.sent.iter().map(|r| r["method"].as_str().unwrap()).collect::<Vec<_>>(),
                       ["account/read", "account/rateLimits/read", "thread/realtime/listVoices", "account/read", "account/rateLimits/read"]);
            for i in [0, 3] { assert_eq!(f.sent[i]["params"]["refreshToken"], false); }
        }
        let mut f = routing();
        let event = f.replies.remove(1).unwrap();
        assert!(initial_check(&mut f).is_ok());
        assert_eq!(f.sent.len(), 3);
        f.replies.push_front(event);
        assert_eq!(account(&mut f, 6), Err(ACCOUNT_CHANGED));
        assert_eq!(f.sent.len(), 4);
    }

    #[test]
    fn ambiguous_owner_or_repeated_update_stops_before_history() {
        for (index, path) in [(0,"/result/userId"), (0,"/result/workspaceRouting/chatgptAccountId"),
            (1,"/params/reason"), (1,"/params/authMode"), (1,"/params/planType"), (4,"/result/account/type"),
            (4,"/result/userId"), (4,"/result/workspaceRouting/chatgptAccountId"), (4,"/result/account/planType")] {
            for value in [Value::Null, json!(""), json!("different")] {
                let mut f = routing();
                *f.replies[index].pointer_mut(path).unwrap() = value;
                assert_eq!(initial_check(&mut f), Err(ACCOUNT_CHANGED));
            }
        }
        for index in 2..=5 {
            let mut f = routing();
            f.replies.insert(index, f.replies[1].clone());
            assert_eq!(initial_check(&mut f), Err(ACCOUNT_CHANGED));
        }
        for index in [2, 5] {
            let mut f = routing();
            f.replies[index]["result"]["ordinaryUsageAllowed"] = json!(false);
            assert_eq!(initial_check(&mut f), Err("No verified plan allowance"));
        }
    }

    #[test]
    fn only_recent_completed_dialogue_in_order() {
        let mut turns = vec![json!({"status":"inProgress","items":[{"type":"agentMessage","text":"partial"}]})];
        for n in (0..5).rev() {
            turns.push(json!({"status":"completed","items":[
                {"type":"userMessage","content":[{"type":"image","text":"private"},{"type":"text","text":format!("ask {n}")}]},
                {"type":"agentMessage","text":"progress","phase":"commentary"},
                {"type":"commandExecution","text":"log"},
                {"type":"agentMessage","text":format!("reply {n}"),"phase":"final_answer"}
            ]}));
        }
        let items = conversation(&json!({"data":turns})).unwrap();
        assert_eq!(items.len(),6);
        for (n,pair) in items.chunks(2).enumerate() {
            assert_eq!(pair[0],json!({"role":"user","text":format!("ask {}",n+2)}));
            assert_eq!(pair[1],json!({"role":"assistant","text":format!("reply {}",n+2)}));
        }
        assert!(conversation(&json!({"data":[]})).is_err());
    }

    #[test]
    fn loopback_markers_are_whole_words_separate_by_speaker_and_turn() {
        let mut words = ProbeWords::new("one два").unwrap();
        let mut seen = Vec::new();
        for (role, delta) in [("assistant","Д"), ("user","ONE "), ("assistant","ва! someone oneone"),
                              ("user","два "), ("assistant"," one ")] {
            let frame = json!({"method":"thread/realtime/transcript/delta","params":{"role":role,"delta":delta}});
            words.observe(&frame, |role, n| seen.push((role.to_string(), n)));
        }
        assert_eq!(seen, [("user".into(),1), ("assistant".into(),2), ("user".into(),2), ("assistant".into(),1)]);
        let frame = json!({"method":"thread/realtime/transcript/done","params":{"role":"assistant","text":"one"}});
        words.observe(&frame, |role, n| seen.push((role.to_string(), n)));
        assert_eq!(seen.last(), Some(&("assistant".to_owned(),1)));
    }

    #[test]
    fn distinguish_transcript_directions_without_keeping_words() {
        let mut signals = Signals::default();
        signals.observe(&json!({"method":"thread/realtime/transcript/delta","params":{"role":"user"}}));
        assert!(signals.question && !signals.answer);
        signals.observe(&json!({"method":"thread/realtime/item/completed","params":{"item":{"type":"transcriptSegment","role":"assistant"}}}));
        assert!(signals.answer && !signals.output);
    }

    #[test]
    fn temporary_conversations_have_no_attached_environment_and_can_start_voice() {
        let v = voice_thread(Path::new("/private/test"), false);
        assert_eq!(v["ephemeral"], true);
        assert!(v["isolatedDynamicTools"].is_null());
        assert_eq!(v["environments"], json!([]));
        assert_eq!(v["sandbox"], "read-only");
        assert_eq!(v["approvalPolicy"], "untrusted");
        let flag = Arc::new(AtomicBool::new(false));
        let (_, events) = mpsc::channel();
        drop(Preview { capture: Arc::default(), stop: flag.clone(), events, attach: mpsc::channel().0 });
        assert!(current(&flag).is_err());
    }

    #[test]
    fn decline_unknown_quota_or_extra_credits() {
        let mut v = json!({"ordinaryUsageAllowed":true,"rateLimits":{"spendControlReached":false,
            "credits":{"hasCredits":false,"unlimited":false,"balance":"0"},"primary":{"usedPercent":32}}});
        assert!(included(&v));
        v["rateLimits"]["secondary"] = json!({"usedPercent":100});
        assert!(!included(&v));
        v["rateLimits"]["secondary"] = Value::Null;
        v["rateLimits"]["credits"]["hasCredits"] = json!(true);
        assert!(!included(&v));
        assert!(!included(&Value::Null));
    }

    #[test]
    fn only_a_checked_call_can_keep_its_allowance_on_a_sparse_update() {
        let mut v = json!({"method":"account/rateLimits/updated","params":{"rateLimits":{
            "credits":null,"primary":{"usedPercent":33},"secondary":null
        }}});
        assert!(!included(&v["params"]));
        assert!(event(&v,"a").is_ok());
        v["params"]["rateLimits"]["secondary"] = json!({"usedPercent":95});
        assert!(event(&v,"a").is_err());
        v["params"]["rateLimits"] = json!({"credits":{"hasCredits":true}});
        assert!(event(&v,"a").is_err());
        v["params"]["rateLimits"] = json!({"spendControlReached":true});
        assert!(event(&v,"a").is_err());
    }

    #[test]
    fn do_not_keep_devices_on_after_a_thread_or_identity_change() {
        for v in [json!({"method":"account/updated"}),json!({"method":"thread/realtime/sdp","params":{"threadId":"b"}}),
            json!({"method":"turn/started"}),json!({"method":"thread/realtime/error"})] {
            assert!(event(&v,"a").is_err());
        }
    }
}
