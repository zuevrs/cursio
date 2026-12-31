//! V3 voice over a single Codex WebRTC host. Never forward a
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
pub enum Stage { Offer, Connecting, Listening, Failed, Ended, AccountChanged, VoiceUnavailable, DeviceUnavailable, WindowLost, Reconnecting }

pub mod assignment;
mod sequence;
mod meter;
mod connection;
use connection::Timing;

pub(super) fn belongs(frame: &Value, session: &str) -> bool {
    connection::check_session(frame, session).is_ok()
}
mod route;
mod dialogue;
mod hang_up;
pub use hang_up::spoken_hang_up;
use crate::voice_control as control;
mod intent;
mod drain;
#[cfg(test)]
mod voice_tests;
pub use super::live::lane::Invitation;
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
    /// Remote answer in progress, independent of the microphone meter.
    pub playing: bool,
}

impl Mic {
    pub fn levels(self) -> Vec<f32> {
        meter::levels(if self.requested || self.applied { 0 } else { self.peaks })
    }
}

#[derive(Default)]
struct Capture {
    requested: AtomicBool,
    playing: AtomicBool,
    fence: Arc<assignment::Fence>,
    stop_share: std::sync::Mutex<Option<(u64, u64)>>,
    changes: std::sync::Mutex<std::collections::VecDeque<bool>>,
    interrupted: AtomicBool,
    applied: AtomicBool,
    peaks: std::sync::atomic::AtomicU64,
}

impl Capture {
    fn invalidate(&self) {
        self.interrupted.store(true, Ordering::Release);
        self.fence.invalidate();
    }

    fn discarding(&self) -> bool {
        self.requested.load(Ordering::Acquire) || self.applied.load(Ordering::Acquire)
            || self.interrupted.load(Ordering::Acquire)
    }

    fn request(&self, muted: bool) -> bool {
        let mut changes = self.changes.lock().unwrap_or_else(|e| e.into_inner());
        if self.requested.swap(muted, Ordering::AcqRel) == muted { return true }
        if muted { self.invalidate(); }
        // Never skip an ordered privacy transition. Close on saturation,
        // as the native Codex controls channel does.
        if changes.len() >= 8 { return false }
        changes.push_back(muted);
        true
    }

    #[cfg(test)]
    fn controls(&self, mut write: impl FnMut(bool) -> Result<()>) -> Result<()> {
        loop {
            let Some(muted) = self.changes.lock().map_err(|_| DEVICE_CHANGED)?.pop_front() else { return Ok(()) };
            write(muted)?;
            self.applied.store(muted, Ordering::Release);
        }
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
        self.capture.invalidate();
    }
}

pub fn available() -> bool { installed() }

mod package;
pub use package::{installed, verification};

impl Preview {
    pub fn begin() -> Option<Self> {
        Self::begin_with_voice(&Choice::default())
    }

    pub fn begin_with_voice(saved: &Choice) -> Option<Self> {
        Self::launch(saved.clone(), None, None)
    }

    pub fn for_owner(saved: &Choice, invitation: Invitation) -> Option<Self> {
        Self::launch(saved.clone(), Some(invitation), None)
    }

    pub fn for_window(press: WindowPress) -> Option<Self> {
        Self::for_window_with_voice(&Choice::default(), press)
    }

    pub fn for_window_with_voice(saved: &Choice, press: WindowPress) -> Option<Self> {
        Self::launch(saved.clone(), None, Some(press))
    }

    pub fn attach(&self, press: WindowPress) -> bool {
        if self.stop.load(Ordering::Acquire) { return false }
        self.capture.invalidate();
        self.attach.send(Some(press)).is_ok()
    }

    pub fn detach_window(&self) {
        self.capture.invalidate();
        let _ = self.attach.send(None);
    }

    fn launch(saved: Choice, source: Option<Invitation>, press: Option<WindowPress>) -> Option<Self> {
        if crate::flavour::scripted() || !available() { return None }
        let stop = Arc::new(AtomicBool::new(false));
        let capture = Arc::new(Capture::default());
        let input = capture.clone();
        let flag = stop.clone();
        let timing = Timing::new(assignment::tracing());
        let (tx, events) = mpsc::channel();
        let (attach, grants) = mpsc::channel();
        std::thread::Builder::new().name("Codex voice preview".into()).spawn(move || {
            let stage = perform(timing, &saved, true, &flag, Some((&tx, &grants, &input)), source, press);
            if !flag.load(Ordering::Acquire) { let _ = tx.send(stage); }
        }).ok()?;
        Some(Self { stop, events, attach, capture })
    }

    pub fn mic(&self) -> Mic {
        Mic {
            requested: self.capture.requested.load(Ordering::Acquire),
            applied: self.capture.applied.load(Ordering::Acquire),
            peaks: self.capture.peaks.load(Ordering::Acquire),
            playing: self.capture.playing.load(Ordering::Acquire),
        }
    }

    pub fn take_share_stop(&self) -> Option<(u64, u64)> {
        self.capture.stop_share.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    pub fn mute(&self, muted: bool) {
        if !self.stop.load(Ordering::Acquire) && !self.capture.request(muted) {
            self.capture.invalidate();
            self.stop.store(true, Ordering::Release);
        }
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
const MAX: usize = 131072;
const SECOND: Duration = Duration::from_secs(1);

struct Pipe {
    // Drop runs kill + wait before releasing this claim, including on
    // cancellation, failed open and transport timeout.
    audio: Option<Box<dyn Send>>,
    child: Option<Child>,
    owner: Option<crate::os_socket::Stream>,
    input: connection::Writer,
    output: Receiver<Value>,
    media: bool,
    start_queued: bool,
    failed: Arc<AtomicBool>,
    until: Instant,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        if let Some(socket) = &self.owner { let _ = socket.shutdown(std::net::Shutdown::Both); }
        let Some(child) = self.child.as_mut() else { return };
        let _ = child.kill();
        if child.wait().is_err() && let Some(audio) = self.audio.take() {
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
    fn linked(socket: crate::os_socket::Stream, failed: Arc<AtomicBool>) -> Result<Self> {
        let mut reader = BufReader::new(socket.try_clone().map_err(|_| "Voice owner")?);
        let input = connection::Writer::new(socket.try_clone().map_err(|_| "Voice owner")?)?;
        let (tx, output) = mpsc::sync_channel(connection::BACKLOG);
        std::thread::Builder::new().name("Voice owner".into()).spawn(move || {
            while let Some(message) = read_message(&mut reader, false) {
                if tx.send(message).is_err() { break }
            }
        }).map_err(|_| "Voice reader")?;
        Ok(Self { audio: None, child: None, owner: Some(socket), input, output, media: false,
            start_queued: false, failed, until: Instant::now() + SECOND * 40 })
    }


    fn open(package: &package::Package, media: bool, folder: &Path, home: &Path, failed: Arc<AtomicBool>) -> Result<Self> {
        let mut cmd = package.command(media, folder, home);
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "Codex could not start")?;
        let stdin = child.stdin.take().ok_or("stdin")?;
        let mut reader = BufReader::new(child.stdout.take().ok_or("stdout")?);
        let (tx, output) = mpsc::sync_channel(connection::BACKLOG);
        let input = connection::Writer::new(stdin).inspect_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
        })?;
        let pipe = Self { audio: None, child: Some(child), owner: None, input, output, media, start_queued: false, failed, until: Instant::now() + SECOND * 40 };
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

fn event(v: &Value, thread: &str) -> Result<()> {
    if !v["id"].is_null() { return Err("Unexpected server request") }
    if let Some(id) = v.pointer("/params/threadId").and_then(Value::as_str) && id != thread {
        return Err("Wrong voice thread")
    }
    match v["method"].as_str() {
        Some("account/updated") if v["params"]["reason"] == "workspaceRoutingReady" &&
            v["params"]["authMode"] == "chatgpt" && v["params"]["planType"].as_str().is_some_and(|s| !s.is_empty()) => Ok(()),
        Some("account/updated") => Err(ACCOUNT_CHANGED),
        Some("thread/realtime/started" | "thread/realtime/sdp") => Err("Unexpected voice restart"),
        Some("thread/realtime/error") => {
            let why = v["params"]["message"].as_str().unwrap_or_default();
            if why.contains("unavailable with explicit isolation") { Err("Explicit isolation unavailable") }
            else if why.contains("API key") { Err("Subscription transport unavailable") }
            else { Err("Realtime server error") }
        }
        Some("thread/realtime/closed") => Err("Remote close"),
        Some("turn/started") if v["params"]["threadId"] != thread => Err("Unknown voice turn"),
        Some("account/rateLimits/updated") if !within_snapshot(&v["params"]) => Err("Plan limit changed"),
        _ => Ok(()),
    }
}

// Never read project files, images, tool replies or reasoning into a call.
// The app server returns newest turns first, but items in each turn are chronological.
#[cfg(test)]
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

// Only the confirmed relay owns the selected Thread, its approvals and its
// server-side handoffs. The client never resubmits those requests to ACP.
const THREAD_CALL: &str = "Answer in the speaker's language. Delegate a task only when explicitly requested. Never delegate a discussion, quotation, pause, cancellation or call control. On hang-up stay silent. Yield when interrupted.";
const WINDOW_CALL: &str = "Reply briefly in the speaker's language. Only Cursio can act in the granted window. Delegate explicit actions to it once. Do not execute them or predict or repeat their result. Never delegate a quote or call control. Stay silent on hang-up.";

pub(super) fn owner_start(thread: &str, session: &str, sdp: &str) -> Value {
    json!({"threadId":thread,"version":"v3","outputModality":"audio","realtimeSessionId":session,
        "prompt":THREAD_CALL,"realtimeStartInstructions":THREAD_CALL,"includeStartupContext":false,
        "clientManagedHandoffs":false,"delegationAckFiller":false,"flushTranscriptTailOnSessionEnd":false,
        "transport":{"type":"webrtc","sdp":sdp}})
}

#[derive(Default)]
struct Interrupt {
    pending: std::collections::VecDeque<(String, bool)>,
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
                    Some(d) if self.words.len() + d.len() <= MAX => self.words.push_str(d),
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
                *self = Self::default();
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
    if stop.load(Ordering::Acquire) { return None }
    let answer = (action.apply)(&title, stop);
    if stop.load(Ordering::Acquire) { return None }
    if answer != Ok(Some(true)) { *press = None; }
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
        if !self.speaking && frame["method"] == "thread/realtime/itemAdded"
            && frame["params"]["item"]["type"] == "handoff_request" { self.waiting = false; }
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

type CallUi<'a> = (&'a mpsc::Sender<Stage>, &'a Receiver<Option<WindowPress>>, &'a Capture);

// Only a diagnostic call has a lifetime budget. The handshake and each
// transport exchange keep separate deadlines even when the call stays up.
fn call_deadline(start: Instant, diagnostic: bool, ui_probe: bool) -> Option<Instant> {
    diagnostic.then(|| start + SECOND * if ui_probe { 105 } else { 25 })
}

// Speaker peaks never control capture or handoff.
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

// The standard v3 server has no per-response cancel RPC. Never send
// realtime WebSocket events to its JSON-RPC pipe or stop the whole call.
// Only accept an explicit method list from the authenticated start event.
// The owned Thread relay has its own narrower allowlist.
#[derive(Default)]
struct RemoteCut {
    method: Option<&'static str>,
    last: u64,
}

impl RemoteCut {
    fn advertised(start: &Value) -> Self {
        let methods = start.pointer("/params/capabilities/methods").and_then(Value::as_array);
        let method = ["thread/realtime/cancelResponse", "thread/realtime/clearAudio"].into_iter()
            .find(|method| methods.is_some_and(|list| list.iter().any(|v| v == *method)));
        Self { method, last: 99 }
    }

    fn request(&mut self, thread: &str, session: &str) -> Option<Value> {
        let method = self.method?;
        // Speech uses even IDs, catalog refreshes use negative IDs.
        self.last = self.last.checked_add(2)?;
        Some(json!({"id":self.last,"method":method,"params":{"threadId":thread,"realtimeSessionId":session}}))
    }

    fn receipt(&mut self, frame: &Value) -> bool {
        if frame.get("method").is_some() || !frame["id"].as_u64().is_some_and(|id|
            id >= 101 && id % 2 == 1 && id <= self.last) { return false }
        if frame.get("error").is_some() || !frame["result"].is_object() { self.method = None; }
        true
    }
}

// Poll the bounded host writers without waiting behind a device or write.
#[derive(Default)]
struct Playout {
    inspecting: Option<Instant>,
    control: Option<(Instant, bool)>,
    inspected: Option<Instant>,
    suppressed: bool,
    cut: bool,
    resume: bool,
    finished: bool,
    answer: Option<Instant>,
    streaming: bool,
}

impl Playout {
    fn interrupt(&mut self, input: &Capture, cancel: impl FnOnce()) {
        self.cut = true;
        input.playing.store(false, Ordering::Release);
        // An onset, its delta and its final can all refer to one response.
        if self.answer.take().is_some() { cancel(); }
        self.streaming = false;
        self.finished = false;
        self.resume = false;
    }

    fn observe(&mut self, frame: &Value, now: Instant) {
        let p = &frame["params"];
        let item = &p["item"];
        let method = frame["method"].as_str();
        match method {
            Some("thread/realtime/transcript/done") if p["role"] == "user" => self.finished = true,
            Some("thread/realtime/item/completed") if p["item"]["role"] == "user" => self.finished = true,
            Some("thread/realtime/itemAdded") if p["item"]["type"] == "handoff_request"
                || p["item"]["type"] == "input_audio_buffer.speech_stopped" => self.finished = true,
            Some("thread/realtime/itemAdded") if item["type"] == "response.cancelled" => {
                self.answer = None;
                self.streaming = false;
            }
            _ if (self.finished || !self.suppressed && !self.cut) && (
                (matches!(method, Some("thread/realtime/transcript/delta" | "thread/realtime/transcript/done"))
                    && p["role"] == "assistant")
                || (method == Some("thread/realtime/item/completed") && item["type"] == "transcriptSegment" && item["role"] == "assistant")
                || method == Some("thread/realtime/outputAudio/delta")) => {
                self.resume = true;
                self.answer = Some(now);
                self.streaming = method == Some("thread/realtime/transcript/delta");
            }
            _ => {}
        }
    }

    // Only an assistant event opens the latch. A speaker sample can
    // extend that response through buffered playout, never start one.
    fn playing(&mut self, now: Instant, speaker: u64) -> bool {
        if self.suppressed || self.cut { return false }
        let Some(last) = self.answer else { return false };
        if speaker > 80 { self.answer = Some(now); }
        else if now.saturating_duration_since(last) >= if self.streaming { SECOND * 20 } else { SECOND * 2 } {
            self.answer = None;
            self.streaming = false;
        }
        self.answer.is_some()
    }

    fn poll(&mut self, host: &Pipe, input: &Capture) -> Result<Option<Value>> {
        let now = Instant::now();
        let mut sample = None;
        // A control may overtake a pending meter sample. Keep at most
        // one of each in flight and match the distinct host reply types.
        while self.inspecting.is_some() || self.control.is_some() {
            if self.inspecting.is_some_and(|end| now >= end) || self.control.is_some_and(|(end, _)| now >= end) {
                return Err(DEVICE_CHANGED)
            }
            match host.output.try_recv() {
                Ok(reply) if reply["type"] == "audioState" && self.inspecting.take().is_some() => {
                    sample = Some(reply);
                }
                Ok(reply) if reply["type"] == "audioControlsApplied" => {
                    let (_, muted) = self.control.take().ok_or(DEVICE_CHANGED)?;
                    input.applied.store(muted, Ordering::Release);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                _ => return Err(DEVICE_CHANGED),
            }
        }
        if self.control.is_some() { return Ok(sample) }
        let change = input.changes.lock().map_err(|_| DEVICE_CHANGED)?.pop_front();
        // Always issue the cut, even if a new answer arrived in the same
        // batch. Resume only after the host acknowledged suppression.
        let suppress = self.cut || self.suppressed && !self.resume;
        self.cut = false;
        let until = now + SECOND * 2;
        if change.is_some() || suppress != self.suppressed {
            let muted = change.unwrap_or_else(|| input.applied.load(Ordering::Acquire));
            host.queue(json!({"type":"setAudioControls","controls":{"microphoneMuted":muted,"speakerSuppressed":suppress}}))?;
            self.control = Some((until, muted));
            self.suppressed = suppress;
        } else if self.inspecting.is_none() && self.inspected.is_none_or(|last| now.duration_since(last) >= Duration::from_millis(50)) {
            host.queue(json!({"type":"inspectAudio"}))?;
            self.inspecting = Some(until);
            self.inspected = Some(now);
        }
        Ok(sample)
    }
}

fn written(pending: &mut Option<(Receiver<()>, Instant)>) -> Result<bool> {
    let Some((receipt, until)) = pending else { return Ok(true) };
    match receipt.try_recv() {
        Ok(()) => { *pending = None; Ok(true) }
        Err(mpsc::TryRecvError::Empty) if Instant::now() < *until => Ok(false),
        Err(_) => Err("Voice write failed"),
    }
}

fn connect(timing: &Timing, v3: Vec<String>, choice: &Choice, server: &mut Pipe, host: &mut Pipe, thread: &str, session: &str, sdp: &str, items: Vec<Value>, stop: &AtomicBool, ui: Option<CallUi<'_>>, mut press: Option<WindowPress>) -> Result<()> {
    current(stop)?;
    // A multi-action trial needs time for the agent's own approval review.
    // The CLI, ordinary calls and short probes retain their existing budgets.
    let probe = assignment::tracing();
    let long = ui.is_some() && probe && std::env::var("CURSIO_VOICE_PROBE_CHAIN").as_deref() == Ok("1");

    let owned = server.owner.is_some();
    let instruction = if press.as_ref().is_some_and(|w| w.task.is_some()) { WINDOW_CALL } else { CONVERSATION };
    // Permission can change during setup. Check before the paid request
    // and again before opening devices after the remote wait.
    if choice.has_access.is_some_and(|check| !check()) { return Err(DEVICE_CHANGED) }
    println!("Starting Codex Voice V3");
    timing.mark("sending start");
    server.send(json!({"id":connection::START,"method":"thread/realtime/start","params":if owned { owner_start(thread,session,sdp) } else { json!({
        "threadId":thread,"version":"v3","outputModality":"audio","realtimeSessionId":session,
        "initialItems":items,"prompt":instruction,"realtimeStartInstructions":instruction,
        "includeStartupContext":false,"clientManagedHandoffs":true,"delegationAckFiller":false,
        "flushTranscriptTailOnSessionEnd":false,"transport":{"type":"webrtc","sdp":sdp}
    }) }}), stop)?;
    timing.mark("start sent");
    let mut remote = RemoteCut::default();
    connection::negotiate(thread, session, timing, Instant::now, |end| {
        let frame = super::live::media::receive(&server.output, end, stop, "Voice connection lost")?;
        if !owned && frame["method"] == "thread/realtime/started" {
            // negotiate validates the session, version and thread before use.
            remote = RemoteCut::advertised(&frame);
        }
        Ok(frame)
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
    let probe_input = Capture::default();
    let input = ui.map_or(&probe_input, |(_, _, input)| input);
    host.until = Instant::now() + SECOND * 3;
    let muted = {
        let mut initial = input.changes.lock().map_err(|_| DEVICE_CHANGED)?;
        initial.clear();
        input.requested.load(Ordering::Acquire)
    };
    host.exchange(json!({"type":"setAudioControls","controls":{"microphoneMuted":muted,"speakerSuppressed":false}}),"audioControlsApplied", stop)?;
    input.applied.store(muted, Ordering::Release);
    current(stop)?;
    connection::check_pending(&server.output, &mut pending, thread, session)?;
    let mut catalog = ui.map(|_| presets::Connection::new(v3));
    if let Some((tx, _, _)) = ui { tx.send(Stage::Listening).map_err(|_| "Cancelled")?; }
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
    let mut next: Option<sequence::Next> = None;
    let mut dialogue = dialogue::Dialogue::default();
    let mut hangup = connection::Hangup::default();
    let mut reported_audio = false;
    let mut playout = Playout { inspected: Some(Instant::now()), ..Default::default() };
    let mut actions = sequence::Actions::new(input.fence.clone(), thread)?;
    let mut writing = None;
    let mut announcement = None;

    let mut tail = drain::Drain::default();
    while deadline.is_none_or(|limit| Instant::now() < limit ||
        (Instant::now() < limit + SECOND * 30 && (tail.pending(Instant::now()) || waiting))) {
        current(stop)?;
        let mut generation = input.fence.generation();
        dialogue.attached = press.is_some() || actions.restore;
        let mut drained = false;
        for _ in 0..64 {
            current(stop)?;
            match pending.pop_front().map_or_else(|| server.output.try_recv(), Ok) {
                Ok(v) => {
                    if let Err(why) = connection::check_session(&v, session) {
                        // A late notification from the last connection has no
                        // authority over this one, including closing it.
                        if v.get("id").is_none() && v["method"].as_str().is_some_and(|m| m.starts_with("thread/realtime/")) { continue }
                        return Err(why)
                    }
                    if remote.receipt(&v) { continue }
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
                    {
                        event(&v,thread)?;
                        // Retire muted handoff IDs before interpreting even an
                        // empty final that could complete a pre-mute goodbye.
                        let discarded = input.discarding();
                        let may_end = hangup.allows(&v, session, owned, discarded);
                        if discarded {
                            dialogue.discard(&v);
                            continue
                        }
                        if dialogue.ends_call(&v, thread, session) {
                            if !may_end || input.discarding() || input.fence.generation() != generation {
                                dialogue.discard(&v);
                                continue
                            }
                            input.invalidate();
                            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
                            stop.store(true, Ordering::Release);
                            return Ok(());
                        }
                        let playing = output_active(delivery.last, Instant::now());
                        let mut cancel = || {
                            // Never hold the local cut behind a blocked server writer.
                            if let Some(request) = remote.request(thread, session) && server.queue(request).is_err() {
                                remote.method = None;
                            }
                        };
                        if dialogue.interrupts(&v, thread, session, &mut delivery) {
                            input.fence.invalidate();
                            generation = input.fence.generation();
                            announcement = None;
                            if playout.answer.is_some() || playing && (signals.answer || signals.output)
                                || v["method"] != "thread/realtime/transcript/done" {
                                playout.interrupt(input, &mut cancel);
                            }
                            if probe.is_some() && dispatch.busy() {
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
                        playout.observe(&v, Instant::now());
                        signals.observe(&v);
                        if !handover.observe(&v) && !dialogue.stops(&v, session) { dialogue.discard(&v); }
                        else if let Some(line) = dialogue.observe(&v, thread, session, &mut dispatch, &mut next, &press) {
                            if probe.is_some() { println!("Window turn complete"); }
                            if interrupt.pending.len() < connection::BACKLOG { interrupt.pending.push_back(line); }
                        }
                        if std::mem::take(&mut dialogue.cut) {
                            input.fence.invalidate();
                            generation = input.fence.generation();
                            announcement = None;
                            playout.interrupt(input, cancel);
                            if std::mem::take(&mut dialogue.stop_share) {
                                let stamp = crate::screen::attended_ui::with(|ui| ui.live().map(|_| ui.control_stamp()));
                                *input.stop_share.lock().unwrap_or_else(|e| e.into_inner()) = stamp;
                                actions.restore = false;
                                press = None;
                            }
                            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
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
        let state = playout.poll(host, input)?;
        if input.discarding() {
            hangup.reset();
            announcement = None;
            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
            // Keep the fence through every queued privacy transition and
            // through all batches of a backlog that predates the unmute.
            if drained && playout.control.is_none()
                && input.changes.lock().map_err(|_| DEVICE_CHANGED)?.is_empty()
                && input.fence.generation() == generation {
                input.interrupted.store(false, Ordering::Release);
            }
        }
        if drained && let Some((_, grants, _)) = ui && let Some(grant) = grants.try_iter().last() {
            input.fence.invalidate();
            actions.restore = false;
            announcement = None;
            press = grant;
            handover.grant();
            dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
        }
        dispatch.expire_speech(&mut waiting, Instant::now());
        let writable = written(&mut writing)?;
        if writable && let Some(connection) = &mut catalog && let Some((id, step)) = connection.poll(Instant::now()) {
            let params = match step {
                presets::Read::Voices => json!({}),
                _ => json!({"refreshToken":false}),
            };
            let receipt = server.queue(json!({"id":id,"method":step.method(),"params":params}))?;
            writing = Some((receipt, Instant::now() + connection::TRANSPORT));
        }
        if drained && !input.discarding() && input.fence.generation() == generation
            && connection::still_drained(&server.output, &mut pending)? {
            if let Some(result) = actions.poll(&mut press, &mut next, &mut dispatch)? {
                announcement = Some((generation, result, false));
            }
            if !actions.busy && !waiting && announcement.is_none() {
                if let Some(result) = dispatch.result() {
                    announcement = Some((generation, result, true));
                } else if !dispatch.busy() && deadline.is_none_or(|end| Instant::now() < end) {
                    if next.as_ref().is_some_and(sequence::Next::ready) {
                        actions.submit(generation, None, &mut press, &mut next, &mut dispatch)?;
                    } else if next.is_none() && let Some(order) = interrupt.pending.pop_front() {
                        actions.submit(generation, Some(order), &mut press, &mut next, &mut dispatch)?;
                    }
                }
            }
            if !waiting && writing.is_none() && announcement.is_some()
                && connection::still_drained(&server.output, &mut pending)?
                && let Some((issued, result, status)) = announcement.take()
                && issued == input.fence.generation() && !input.discarding() {
                current(stop)?;
                speech_id += 2;
                let receipt = server.queue(json!({"id":speech_id,"method":"thread/realtime/appendSpeech",
                    "params":{"threadId":thread,"text":result}}))?;
                writing = Some((receipt, Instant::now() + connection::TRANSPORT));
                waiting = true;
                playout.resume = true;
                playout.answer = Some(Instant::now());
                tail.appended(Instant::now());
                if status { dispatch.sent(speech_id); } else { dispatch.await_speech(Instant::now()); }
                if probe.is_some() { println!("Window result sent"); }
            }
        }
        let Some(state) = state else {
            if drained { std::thread::sleep(Duration::from_millis(10)); }
            continue
        };
        let audio = &state["state"];
        let mic = audio["microphonePeak"].as_u64().ok_or("Missing microphone level")?;
        let speaker = audio["speakerPeak"].as_u64().ok_or("Missing speaker level")?;
        let muted = input.requested.load(Ordering::Acquire) || input.applied.load(Ordering::Acquire);
        input.playing.store(playout.playing(Instant::now(), speaker), Ordering::Release);
        input.peaks.store(meter.observe(Instant::now(), mic, muted), Ordering::Release);
        if !heard && !muted && mic > 80 { heard = true; }
        tail.sample(Instant::now(), speaker);
        delivery.inspect(Instant::now(), speaker);

        if probe.is_some() && reported_audio != output_active(delivery.last, Instant::now()) {
            reported_audio = !reported_audio;
            println!("{}", if reported_audio { "Output active" } else { "Output quiet" });
        }
        if ui.is_none() && drained && delivery.last.is_some() && !tail.pending(Instant::now())
            && !waiting && !actions.busy && announcement.is_none() && !dispatch.busy() && next.is_none() && interrupt.pending.is_empty() { break }

    }
    if tail.pending(Instant::now()) || waiting { return Err("Voice playback timed out") }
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

fn prepare_server(link: Option<crate::os_socket::Stream>, package: &package::Package, failed: Arc<AtomicBool>, saved: &Choice, folder: &Path, home: &Path, stop: &AtomicBool) -> Result<(Pipe, Vec<String>)> {
    current(stop)?;
    current(&failed)?;
    let mut pipe = match link {
        Some(socket) => Pipe::linked(socket, failed)?,
        None => Pipe::open(package, false, folder, home, failed)?,
    };
    let linked = pipe.owner.is_some();
    let mut server = Startup { pipe: &mut pipe, stop };
    if !linked {
        server.rpc(1,"initialize",json!({"clientInfo":{"name":"cursio","version":env!("CURSIO_VERSION")},"capabilities":{"experimentalApi":true}}))?;
        server.request(json!({"method":"initialized","params":{}}))?;
    }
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
fn prepare_media(package: &package::Package, folder: &Path, home: &Path, stop: &AtomicBool, failed: Arc<AtomicBool>) -> Result<(Pipe, String)> {
    current(stop)?;
    current(&failed)?;
    let mut host = Pipe::open(package, true, folder, home, failed)?;
    let end = host.until;
    let mut setup = |request: Value, expected: &'static str| {
        host.until = end.min(Instant::now() + SECOND * 12);
        host.exchange(request, expected, stop)
    };
    package.initialize(&mut setup)?;
    setup(json!({"type":"claimVoice","lockPath":package::lock_path(home)?}), "voiceClaimed")?;
    let offer = setup(json!({"type":"startTransport"}),"offer")?;
    host.until = end;
    let sdp = offer["sdp"].as_str().filter(|s| s.contains("m=audio") && s.len() <= 65536).ok_or("Missing voice offer")?.to_owned();
    println!("Local WebRTC audio offer ready");
    Ok((host, sdp))
}

fn start(timing: &Timing, saved: &Choice, folder: &Path, home: &Path, call: bool, stop: &AtomicBool, ui: Option<CallUi<'_>>, source: Option<Invitation>, press: Option<WindowPress>) -> Result<()> {
    current(stop)?;
    let failed = Arc::new(AtomicBool::new(false));
    let package = package::Package::find().ok_or("Missing Codex package")?;
    let (link, owner_id) = match source {
        Some(invitation) => {
            let (socket, id) = invitation.accept(stop).ok_or("Thread access unavailable")?;
            (Some(socket), Some(id))
        }
        None => (None, None),
    };
    let ((mut host, sdp), (mut server, v3)) = connection::parallel(&failed, || {
        let offer = prepare_media(&package, folder, home, stop, failed.clone())?;
        timing.mark("local offer");
        Ok(offer)
    }, || {
        let server = prepare_server(link, &package, failed.clone(), saved, folder, home, stop)?;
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
    // Enumerate before the paid request. Only an isolated call needs to
    // create a disposable Thread.
    let mut startup = Startup { pipe: &mut server, stop };
    let ((), id) = connection::parallel(&failed, || {
        endpoints(&mut host, stop, saved)?;
        timing.mark("devices checked");
        Ok(())
    }, || {
        if let Some(id) = owner_id { return Ok(id) }
        let thread = startup.rpc(5, "thread/start", voice_thread(folder, false))?;
        if thread["thread"]["ephemeral"] != true { return Err("Missing temporary thread") }
        if thread["modelProvider"] != "openai" { return Err("Wrong provider") }
        thread["thread"]["id"].as_str().filter(|s| !s.is_empty()).map(str::to_owned).ok_or("No voice thread")
    })?;
    let id = id.as_str();
    connection::check_voice(&mut startup, saved, &v3, 15)?;
    let owner = account(&mut startup, 6).map_err(|_| ACCOUNT_CHANGED)?;
    saved.route.lock().map_err(|_| ACCOUNT_CHANGED)?.account(identity(&owner)?).map_err(|_| ACCOUNT_CHANGED)?;
    allowance(startup.rpc(7, "account/rateLimits/read", json!({}))?)?;
    timing.mark("final checks complete");
    let session = session_id()?;
    let result = connect(timing, v3, saved, &mut server, &mut host, id, &session, &sdp, vec![], stop, ui, press);
    let ended = result.is_ok() || stop.load(Ordering::Acquire);
    finish(timing, host, server, id, &session, result, ui.filter(|_| ended).map(|(tx, _, _)| tx))
}

fn finish(timing: &Timing, host: Pipe, server: Pipe, thread: &str, session: &str, result: Result<()>, ended: Option<&mpsc::Sender<Stage>>) -> Result<()> {
    timing.mark("closing");
    if !server.start_queued { return result }
    match shutdown(host, &server, thread, session, ended) {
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

fn shutdown(host: Pipe, server: &Pipe, thread: &str, session: &str, ended: Option<&mpsc::Sender<Stage>>) -> Result<()> {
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
    if let Some(tx) = ended { let _ = tx.send(Stage::Ended); }
    // A blocked server writer can finish later. Its receipt and both
    // remote messages share one deadline, independent of Preview::drop.
    connection::stopped(stopping?, &server.output, thread, session, until)
}

pub(super) fn run(call: bool) -> i32 {
    i32::from(perform(Timing::new(assignment::tracing()), &Choice::default(), call, &AtomicBool::new(false), None, None, None) != Stage::Ended)
}

fn perform(timing: Timing, saved: &Choice, call: bool, stop: &AtomicBool, ui: Option<CallUi<'_>>, source: Option<Invitation>, press: Option<WindowPress>) -> Stage {
    let Ok(home) = package::home() else { return Stage::Failed };
    let Ok(folder) = package::Folder::new() else { return Stage::Failed };
    let result = start(&timing, saved, &folder.0, &home, call, stop, ui, source, press);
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
    fn spoken_stop_reaches_a_blocked_press_during_a_stalled_meter_read() {
        struct Wire(mpsc::Sender<Value>);
        impl std::io::Write for Wire {
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                let _ = self.0.send(serde_json::from_slice(data).unwrap());
                Ok(data.len())
            }
        }
        fn pair() -> (Pipe, Receiver<Value>, mpsc::Sender<Value>) {
            let (tx, rx) = mpsc::channel();
            let (reply, output) = mpsc::channel();
            let input = connection::Writer::new(Wire(tx)).unwrap();
            (Pipe { child: None, owner: None, audio: None, input, output, media: false,
                start_queued: false, failed: Arc::default(), until: Instant::now() + SECOND * 5 }, rx, reply)
        }
        let done = |text: &str| json!({"method":"thread/realtime/transcript/done",
            "params":{"threadId":"t","role":"user","text":text}});
        for cancel in ["Stop!", "Стоп!"] {
            let time = crate::testkit::slack_for(SECOND * 4);
            let (mut host, controls, media) = pair();
            let (mut server, commands, remote) = pair();
            let (tx, stages) = mpsc::channel();
            let (_grant, grants) = mpsc::channel();
            let (started, applying) = mpsc::channel();
            let (seen, cancelled) = mpsc::channel();
            let press = WindowPress { used: vec![], task: None,
                parse: |line| line.strip_prefix("press button ").map(str::to_owned),
                apply: Box::new(move |name, stop| {
                    started.send(name.to_owned()).unwrap();
                    let end = Instant::now() + time;
                    while !stop.load(Ordering::Acquire) && Instant::now() < end {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    seen.send(stop.load(Ordering::Acquire)).unwrap();
                    Ok(Some(true))
                }) };
            let input = Arc::new(Capture::default());
            let listening = input.clone();
            let call = std::thread::spawn(move || {
                let choice = Choice::default();
                choice.order.set(vec![]).unwrap();
                connect(&Timing::new(false), vec![], &choice, &mut server, &mut host, "t", "s", "m=audio",
                    vec![], &AtomicBool::new(false), Some((&tx, &grants, &listening)), Some(press))
            });
            assert_eq!(commands.recv_timeout(time).unwrap()["method"], "thread/realtime/start");
            let supported = cancel == "Stop!";
            let mut start = json!({"method":"thread/realtime/started","params":{"threadId":"t","version":"v3","realtimeSessionId":"s"}});
            if supported { start["params"]["capabilities"] = json!({"methods":["thread/realtime/cancelResponse"]}); }
            remote.send(start).unwrap();
            remote.send(json!({"method":"thread/realtime/sdp","params":{"threadId":"t","sdp":"v=0"}})).unwrap();
            remote.send(json!({"id":8,"result":{}})).unwrap();
            for reply in ["transportReady", "deviceList", "deviceList", "devicesOpened", "audioControlsApplied"] {
                controls.recv_timeout(time).unwrap();
                media.send(json!({"type":reply,"devices":[{"name":"test","isDefault":true}]})).unwrap();
            }
            assert_eq!(stages.recv_timeout(time).unwrap(), Stage::Listening);
            assert_eq!(controls.recv_timeout(time).unwrap()["type"], "inspectAudio");
            remote.send(json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","item":{
                "type":"handoff_request","item_id":"a","handoff_id":"a","input_transcript":"press button lime then button apple"}}})).unwrap();
            assert_eq!(applying.recv_timeout(time).unwrap(), "lime");
            remote.send(json!({"method":"thread/realtime/transcript/delta","params":{"threadId":"t","role":"assistant","delta":"Speaking"}})).unwrap();
            for _ in 0..80 { remote.send(json!({"method":"ping"})).unwrap(); }
            remote.send(done(cancel)).unwrap();
            assert!(cancelled.recv_timeout(time).unwrap());
            let cut = controls.recv_timeout(time).unwrap();
            assert_eq!(cut["controls"]["speakerSuppressed"], true);
            assert_eq!(cut["controls"]["microphoneMuted"], false);
            if supported {
                let request = commands.recv_timeout(time).unwrap();
                assert_eq!(request["method"], "thread/realtime/cancelResponse");
                assert_eq!(request["params"]["realtimeSessionId"], "s");
                remote.send(json!({"id":request["id"],"result":{}})).unwrap();
            }
            input.request(true);
            remote.send(done("hang up")).unwrap();
            input.request(false);
            media.send(json!({"type":"audioState","state":{"microphonePeak":80,"speakerPeak":900}})).unwrap();
            media.send(json!({"type":"audioControlsApplied"})).unwrap();
            for muted in [true, false] {
                let change = controls.recv_timeout(time).unwrap();
                assert_eq!(change["controls"]["microphoneMuted"], muted);
                media.send(json!({"type":"audioControlsApplied"})).unwrap();
            }
            let end = Instant::now() + time;
            while input.discarding() && Instant::now() < end { std::thread::sleep(Duration::from_millis(1)); }
            assert!(!input.discarding());
            let mut stale = done("hang up");
            stale["params"]["realtimeSessionId"] = json!("previous");
            remote.send(stale).unwrap();
            remote.send(done("next question")).unwrap();
            remote.send(json!({"method":"thread/realtime/transcript/delta","params":{"threadId":"t","role":"assistant","delta":"yes"}})).unwrap();
            loop {
                let frame = controls.recv_timeout(time).unwrap();
                if frame["type"] != "inspectAudio" {
                    assert_eq!(frame["controls"]["speakerSuppressed"], false);
                    break
                }
                media.send(json!({"type":"audioState","state":{"microphonePeak":100,"speakerPeak":0}})).unwrap();
            }
            remote.send(done("end call")).unwrap();
            assert_eq!(call.join().unwrap(), Ok(()));
            assert!(commands.try_recv().is_err() && applying.try_recv().is_err());
        }
    }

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
    fn cancel_only_uses_an_advertised_session_method_and_never_ends_the_call() {
        let start = json!({"method":"thread/realtime/started","params":{"threadId":"t","realtimeSessionId":"s"}});
        assert!(RemoteCut::advertised(&start).request("t", "s").is_none());
        for method in ["thread/realtime/cancelResponse", "thread/realtime/clearAudio"] {
            let mut start = start.clone();
            start["params"]["capabilities"] = json!({"methods":["thread/realtime/stop",method]});
            let mut cut = RemoteCut::advertised(&start);
            let request = cut.request("t", "s").unwrap();
            assert_eq!(request["method"], method);
            assert_eq!(request["params"], json!({"threadId":"t","realtimeSessionId":"s"}));
            assert!(!cut.receipt(&json!({"id":100,"result":{}})));
            assert!(cut.receipt(&json!({"id":request["id"],"error":{"code":-32601}})));
            assert!(cut.request("t", "s").is_none());
        }
    }

    #[test]
    fn only_a_remote_answer_latches_playback_until_drain_or_interruption() {
        let start = Instant::now();
        let mut output = Playout::default();
        assert!(!output.playing(start, 900));
        let answer = |kind| json!({"method":kind,"params":{"role":"assistant","threadId":"t","text":"answer","delta":"a"}});
        output.observe(&answer("thread/realtime/transcript/delta"), start);
        assert!(output.playing(start + SECOND * 4, 0));
        output.observe(&answer("thread/realtime/transcript/done"), start + SECOND * 5);
        assert!(output.playing(start + SECOND * 6, 500));
        assert!(output.playing(start + SECOND * 7, 0));
        assert!(!output.playing(start + SECOND * 8, 0));
        output.observe(&answer("thread/realtime/transcript/delta"), start + SECOND * 9);
        let mut cuts = 0;
        for _ in 0..2 { output.interrupt(&Capture::default(), || cuts += 1); }
        assert_eq!(cuts, 1);
        assert!(!output.playing(start + SECOND * 10, 800));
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
    fn the_server_owns_its_turn_and_its_response() {
        let start = owner_start("t", "s", "m=audio");
        assert_eq!(start["clientManagedHandoffs"], false);
        assert!(event(&json!({"method":"turn/started","params":{"threadId":"t","turn":{"id":"a"}}}),"t").is_ok());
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
