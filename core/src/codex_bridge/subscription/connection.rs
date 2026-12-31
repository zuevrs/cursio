//! One attempt owns both workers and the whole remote handshake. An RPC
//! acknowledgement alone says nothing about the remote audio transport.
use super::super::live::media;
use super::Result;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::time::{Duration, Instant};

// A saved name is a requirement, not an override. Check before history
// and again after the device and thread waits, before the final owner read.
pub(super) fn check_voice(server: &mut impl super::Requests, choice: &super::Choice, live: &[String], id: u64) -> Result<()> {
    if choice.voice.is_empty() { return Ok(()) }
    let reply = server.rpc(id, "account/voiceSettings/read", serde_json::json!({}))?;
    let catalog = super::account_catalog(live, &reply).ok_or(super::VOICE_MISSING)?;
    if !choice.accepts(&catalog) { return Err(super::VOICE_MISSING) }
    Ok(())
}

// Only the pending owner reads can revoke the call. A late reply from an
// expired refresh must neither end the next check nor restore old choices.
pub(super) fn catalog_reply(
    catalog: &mut super::presets::Connection,
    choice: &super::Choice,
    id: i64,
    frame: &Value,
    now: Instant,
) -> Result<bool> {
    if id >= 0 { return Ok(false) }
    if choice.has_access.is_some_and(|check| !check()) { return Err(super::DEVICE_CHANGED) }
    let revoked = std::cell::Cell::new(false);
    let valid = frame.get("error").is_none() && frame.get("method").is_none() && frame["id"] == id;
    let reply = &frame["result"];
    let handled = catalog.receive(id, now, || {
        let matches = valid && reply["account"]["type"] == "chatgpt"
            && super::identity(reply).is_ok_and(|fields| {
                choice.route.try_lock().is_ok_and(|mut route| route.account(fields).is_ok())
            });
        revoked.set(valid && !matches);
        matches
    }, |live| {
        if !valid { return None }
        super::account_catalog(live, reply)
    });
    if revoked.get() { return Err(super::ACCOUNT_CHANGED) }
    Ok(handled)
}

// The UI may already show Ended while the previous media host still owns
// the microphone. The host Pipe drops its writer only after child.wait().
// Wait on the setup worker, never on the UI or on the remote stop RPC.
struct MediaClaim;

#[cfg(test)]
pub(super) static HOST_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

static HOST: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
static RELEASED: std::sync::Condvar = std::sync::Condvar::new();

impl MediaClaim {
    fn acquire(timeout: Duration) -> Result<Self> {
        let held = HOST.lock().map_err(|_| super::DEVICE_CHANGED)?;
        let (mut held, _) = RELEASED.wait_timeout_while(held, timeout, |busy| *busy)
            .map_err(|_| super::DEVICE_CHANGED)?;
        if *held { return Err(super::DEVICE_CHANGED) }
        *held = true;
        Ok(Self)
    }
}

impl Drop for MediaClaim {
    fn drop(&mut self) {
        if let Ok(mut held) = HOST.lock() {
            *held = false;
            RELEASED.notify_one();
        }
    }
}

// A stalled child can fill its stdin with one history-bearing request.
// Keep the owner free to kill the child on cancellation. At most one normal
// write is outstanding. Teardown can enqueue mute and close without waiting.
pub(super) struct Writer {
    sender: SyncSender<(Vec<u8>, Sender<()>)>,
    media: std::sync::OnceLock<Result<MediaClaim>>,
}

impl Writer {
    pub(super) fn new(mut input: impl std::io::Write + Send + 'static) -> Result<Self> {
        let (sender, pending) = mpsc::sync_channel::<(Vec<u8>, Sender<()>)>(2);
        std::thread::Builder::new().name("Voice writer".into()).spawn(move || {
            for (bytes, done) in pending {
                if input.write_all(&bytes).and_then(|_| input.flush()).is_err() { break }
                let _ = done.send(());
            }
        }).map_err(|_| "Voice writer")?;
        Ok(Self { sender, media: Default::default() })
    }

    pub(super) fn queue(&self, bytes: Vec<u8>) -> Result<Receiver<()>> {
        let (done, sent) = mpsc::channel();
        // Pipe::encode length-prefixes media controls. App-server JSON
        // lines never claim a device, including during remote teardown.
        if bytes.len() > 4 && bytes[..4] == ((bytes.len() - 4) as u32).to_be_bytes() {
            self.media.get_or_init(|| MediaClaim::acquire(Duration::from_secs(2))).as_ref().map_err(|e| *e)?;
        }
        self.sender.try_send((bytes, done)).map_err(|_| "Voice pipe unavailable")?;
        Ok(sent)
    }
}

// A failed worker wakes its peer without turning a failure into user hangup.
// Join before returning so a later call never inherits a pending voice claim.
pub(super) fn parallel<A: Send, B>(
    failed: &AtomicBool,
    local: impl FnOnce() -> Result<A> + Send,
    server: impl FnOnce() -> Result<B>,
) -> Result<(A, B)> {
    fn run<T>(failed: &AtomicBool, work: impl FnOnce() -> Result<T>) -> Result<T> {
        work().inspect_err(|_| failed.store(true, Ordering::Release))
    }

    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new().name("Voice setup".into())
            .spawn_scoped(scope, || run(failed, local)).map_err(|_| "Voice worker")?;
        let remote = run(failed, server);
        let media = worker.join().map_err(|_| "Voice setup failed")?;
        match (media, remote) {
            (Ok(local), Ok(server)) => Ok((local, server)),
            (Err(error), Ok(_) | Err("Cancelled")) => Err(error),
            (_, Err(error)) => Err(error),
        }
    })
}

pub(super) struct Timing {
    origin: Instant,
    enabled: bool,
}

impl Timing {
    pub(super) fn new(enabled: bool) -> Self {
        Self { origin: Instant::now(), enabled }
    }

    pub(super) fn mark(&self, phase: &'static str) {
        if self.enabled { println!("Voice {phase} +{} ms", self.origin.elapsed().as_millis()); }
    }
}

pub(super) const START: u64 = 8;
pub(super) const STOP: u64 = 9;
const REMOTE: Duration = Duration::from_secs(45);
pub(super) const TRANSPORT: Duration = Duration::from_secs(20);

// Transcript notifications omit the session. If present, an invalid
// identity must fail just as it would during the initial handshake.
pub(super) fn check_session(frame: &Value, session: &str) -> Result<()> {
    let p = &frame["params"];
    if session.trim().is_empty() { return Err("Missing voice session") }
    for source in [frame, p, &p["item"]] {
        if source.get("realtimeSessionId").is_some() && source.get("realtime_session_id").is_some() {
            return Err("Ambiguous voice session")
        }
        for key in ["realtimeSessionId", "realtime_session_id"] {
            if source.get(key).is_some_and(|id| id != session) { return Err("Voice session changed") }
        }
    }
    Ok(())
}

// V3 transcript notifications can be untagged. On a shared Thread only a
// new speech boundary on this connection can authorize an untagged final.
// A disposable app-server has a private pipe for exactly one session.
#[derive(Default)]
pub(super) struct Hangup {
    speaking: bool,
    seen: std::collections::HashSet<String>,
}

impl Hangup {
    pub(super) fn reset(&mut self) { self.speaking = false; }

    pub(super) fn allows(&mut self, frame: &Value, session: &str, shared: bool, discarded: bool) -> bool {
        if check_session(frame, session).is_err() || frame.get("id").is_some() { return false }
        let p = &frame["params"];
        let item = &p["item"];
        let tagged = [p, item].iter().any(|v| v["realtimeSessionId"] == session || v["realtime_session_id"] == session);
        let method = frame["method"].as_str();
        let kind = item["type"].as_str();
        if discarded { self.reset(); }
        if method == Some("thread/realtime/itemAdded") && kind == Some("input_audio_buffer.speech_started") {
            if let Some(id) = item["item_id"].as_str().filter(|s| !s.is_empty() && s.len() <= 256)
                && self.remember("onset", id) && !discarded { self.speaking = true; }
            return false
        }
        if method == Some("thread/realtime/transcript/delta") && p["role"] == "user" {
            if !discarded && p["delta"].as_str().is_some_and(|s| !s.trim().is_empty()) { self.speaking = true; }
            return false
        }
        let text = match method {
            Some("thread/realtime/transcript/done") if p["role"] == "user" => &p["text"],
            Some("thread/realtime/item/completed") if kind == Some("transcriptSegment") && item["role"] == "user" => {
                if !tagged { return false }
                if let Some(id) = item["id"].as_str() && !self.remember("segment", id) { return false }
                &item["text"]
            }
            Some("thread/realtime/itemAdded") if kind == Some("handoff_request") => {
                let Some(id) = item["handoff_id"].as_str() else { return false };
                if item["item_id"] != id || !self.remember("handoff", id) { return false }
                &item["input_transcript"]
            }
            _ => return false,
        };
        let fresh = std::mem::take(&mut self.speaking);
        !discarded && (tagged || fresh || !shared) && (fresh || text.as_str().is_some_and(|s| !s.trim().is_empty()))
    }

    fn remember(&mut self, kind: &str, id: &str) -> bool {
        !id.is_empty() && id.len() <= 256 && self.seen.len() < 4096 && self.seen.insert(format!("{kind}:{id}"))
    }
}

// Codex submits the operation before returning the empty RPC response.
// The matching session and thread must both be established before applying
// the SDP. Progress never resets the remote budget.
pub(super) fn negotiate(
    thread: &str,
    session: &str,
    timing: &Timing,
    now: impl Fn() -> Instant,
    mut next: impl FnMut(Instant) -> Result<Value>,
    apply: impl FnOnce(String, Instant) -> Result<()>,
) -> Result<()> {
    let end = now() + REMOTE;
    let (mut accepted, mut started, mut answer) = (false, false, None);
    loop {
        let v = next(end)?;
        let p = &v["params"];
        check_session(&v, session)?;
        if v["id"] == START {
            if accepted || v.get("params").is_some() || v.get("method").is_some() || v.get("error").is_some() || !v["result"].is_object() {
                return Err("Realtime start declined")
            }
            accepted = true;
            timing.mark("start acknowledged");
        } else {
            match v["method"].as_str() {
                Some("thread/realtime/started") if !started && v.get("id").is_none() => {
                    if v.get("result").is_some() || v.get("error").is_some()
                        || p["threadId"] != thread || p["version"] != "v3" || p["realtimeSessionId"] != session {
                        return Err("Voice identity mismatch")
                    }
                    started = true;
                    timing.mark("remote started");
                }
                Some("thread/realtime/sdp") if answer.is_none() && v.get("id").is_none() => {
                    if p["threadId"] != thread { return Err("Unexpected voice answer") }
                    let sdp = p["sdp"].as_str().filter(|s| !s.trim().is_empty() && s.len() <= 65536).ok_or("Voice answer")?;
                    answer = Some(sdp.to_owned());
                    timing.mark("remote answer");
                }
                _ => super::event(&v, thread)?,
            }
        }
        if accepted && started && let Some(sdp) = answer.take() {
            timing.mark("applying answer");
            return apply(sdp, now() + TRANSPORT)
        }
    }
}

pub(super) const BACKLOG: usize = 64;

// The server may revoke the session while the local host is attaching.
// Preserve normal frames for the live loop, in order, within the pipe bound.
pub(super) fn check_pending(
    output: &Receiver<Value>,
    pending: &mut VecDeque<Value>,
    thread: &str,
    session: &str,
) -> Result<()> {
    loop {
        match output.try_recv() {
            Ok(frame) => {
                if pending.len() >= BACKLOG { return Err("Voice setup overflow") }
                check_session(&frame, session)?;
                super::event(&frame, thread)?;
                pending.push_back(frame);
            }
            Err(mpsc::TryRecvError::Empty) => return Ok(()),
            Err(mpsc::TryRecvError::Disconnected) => return Err("Voice connection lost"),
        }
    }
}

// Audio inspection is a blocking host exchange. Recheck the transport
// before taking a queued receipt. Leave any new frame for the normal
// loop, including RPC responses which are not notifications.
pub(super) fn still_drained(output: &Receiver<Value>, pending: &mut VecDeque<Value>) -> Result<bool> {
    if !pending.is_empty() { return Ok(false) }
    match output.try_recv() {
        Ok(frame) => {
            pending.push_back(frame);
            Ok(false)
        }
        Err(mpsc::TryRecvError::Empty) => Ok(true),
        Err(mpsc::TryRecvError::Disconnected) => Err("Voice connection lost"),
    }
}

// The live cancellation flag is already set on hangup. Only the deadline
// and this attempt's pipes govern teardown. Codex can seal the conversation
// before replying to the stop RPC, or accept the operation and then fail.
pub(super) fn stopped(sent: Receiver<()>, output: &Receiver<Value>, thread: &str, session: &str, until: Instant) -> Result<()> {
    sent.recv_timeout(until.saturating_duration_since(Instant::now())).map_err(|_| "Voice stop write failed")?;
    let mut accepted = false;
    let mut closed = false;
    while let Ok(line) = media::receive_while(output, until, || false, "Stop not confirmed") {
        if line["params"]["threadId"] == thread && matches!(line["method"].as_str(),
            Some("thread/realtime/started" | "thread/realtime/sdp")) { return Err("Unexpected voice restart") }
        if line["id"] == STOP {
            check_session(&line, session)?;
            if accepted || line.get("method").is_some() || line.get("params").is_some() || line.get("error").is_some()
                || !line["result"].as_object().is_some_and(|fields| fields.is_empty()) {
                return Err("Voice stop rejected")
            }
            accepted = true;
        } else if line["params"]["threadId"] == thread
            && matches!(line["method"].as_str(), Some("thread/realtime/closed" | "thread/realtime/error")) {
            check_session(&line, session)?;
            // The transport can finish as Codex processes the request.
            // Both terminal reasons occur in Codex's realtime stop tests.
            if closed || line.get("id").is_some() || line.get("error").is_some() || line.get("result").is_some()
                || line["method"] != "thread/realtime/closed"
                || !matches!(line["params"]["reason"].as_str(), Some("requested" | "transport_closed")) {
                return Err("Unexpected voice termination")
            }
            closed = true;
        }
        if accepted && closed { return Ok(()) }
    }
    Err("Stop not confirmed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;

    #[test]
    fn a_late_or_replayed_goodbye_cannot_end_a_shared_call() {
        let mut guard = Hangup::default();
        let done = json!({"method":"thread/realtime/transcript/done","params":{"threadId":"t","role":"user","text":"Hang up"}});
        let delta = json!({"method":"thread/realtime/transcript/delta","params":{"threadId":"t","role":"user","delta":"Hang"}});
        assert!(!guard.allows(&done, "s", true, false));
        guard.allows(&delta, "s", true, false);
        guard.reset();
        assert!(!guard.allows(&done, "s", true, false));
        guard.allows(&delta, "s", true, false);
        assert!(guard.allows(&done, "s", true, false));
        assert!(!guard.allows(&done, "s", true, false));
        let mut item = json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","realtimeSessionId":"s",
            "item":{"type":"handoff_request","item_id":"x","handoff_id":"x","input_transcript":"Hang up"}}});
        assert!(!guard.allows(&item, "s", true, true));
        assert!(!guard.allows(&item, "s", true, false));
        assert!(!guard.allows(&item, "new", true, false));
        item["params"]["realtime_session_id"] = json!("s");
        assert!(check_session(&item, "s").is_err());
    }

    #[test]
    fn interruption_during_audio_inspection_precedes_a_queued_result() {
        let (send, output) = mpsc::channel();
        let mut pending = VecDeque::new();
        assert_eq!(still_drained(&output, &mut pending), Ok(true));
        let onset = json!({"method":"thread/realtime/transcript/delta",
            "params":{"threadId":"ridge","role":"user","delta":"Hold on"}});
        let receipt = json!({"id":103,"result":{}});
        send.send(onset.clone()).unwrap();
        send.send(receipt.clone()).unwrap();
        assert_eq!(still_drained(&output, &mut pending), Ok(false));
        assert_eq!(still_drained(&output, &mut pending), Ok(false));
        assert_eq!(pending.pop_front(), Some(onset));
        assert_eq!(output.try_recv(), Ok(receipt));
        assert_eq!(still_drained(&output, &mut pending), Ok(true));
        drop(send);
        assert!(still_drained(&output, &mut pending).is_err());
    }

    #[test]
    fn resumed_voice_requires_a_fresh_joint_choice() {
        use super::super::{Choice, Requests, VOICE_MISSING};
        struct Server(std::collections::VecDeque<Value>);
        impl Requests for Server {
            fn request(&mut self, _: Value) -> Result<()> { Ok(()) }
            fn reply(&mut self) -> Result<Value> { self.0.pop_front().ok_or("Missing response") }
        }
        let choice = Choice::from(String::from("mistral_7"));
        let run = |selected: &str, live: &[String]| {
            let mut server = Server(std::collections::VecDeque::from([
                json!({"id":14,"result":{"selected":selected,"voices":[{"voice":"mistral_7"},{"voice":"delta"}]}}),
            ]));
            check_voice(&mut server, &choice, live, 14)
        };
        let both = ["delta".to_owned(), "mistral_7".to_owned()];
        assert_eq!(run("mistral_7", &both), Ok(()));
        assert_eq!(run("delta", &both), Err(VOICE_MISSING));
        assert_eq!(run("mistral_7", &both[..1]), Err(VOICE_MISSING));
        assert_eq!(run("mistral_7", &both), Ok(()));
        assert!(check_voice(&mut Server(std::collections::VecDeque::new()), &Choice::default(), &both, 14).is_ok());
    }

    fn signals(thread: &str, session: &str) -> [Value; 3] {
        [
            json!({"id":START,"result":{}}),
            json!({"method":"thread/realtime/started","params":{
                "threadId":thread,"version":"v3","realtimeSessionId":session}}),
            json!({"method":"thread/realtime/sdp","params":{"threadId":thread,"sdp":"v=0"}}),
        ]
    }

    #[test]
    fn slow_remote_progress_does_not_consume_transport_time_or_renew_the_rpc() {
        let start = Instant::now();
        let now = Cell::new(start);
        let mut frames = signals("alpha", "north").into_iter();
        let mut delay = [REMOTE / 4, REMOTE / 2, REMOTE / 5].into_iter();
        negotiate("alpha", "north", &Timing::new(false), || now.get(), |end| {
            assert_eq!(end, start + REMOTE);
            now.set(now.get() + delay.next().unwrap());
            frames.next().ok_or("EOF")
        }, |_, until| {
            assert_eq!(until, now.get() + TRANSPORT);
            now.set(now.get() + TRANSPORT / 2);
            assert!(now.get() > start + REMOTE && now.get() < until);
            Ok(())
        }).unwrap();
    }

    #[test]
    fn interrupted_attempts_never_supply_missing_signals_to_the_next_call() {
        let [ack, started, answer] = signals("east", "first");
        let run = |session: &str, frames: Vec<Value>| {
            let mut queue = frames.into_iter();
            negotiate("east", session, &Timing::new(false), Instant::now,
                |_| queue.next().ok_or("Expired"), |_, _| Ok(()))
        };
        assert_eq!(run("first", vec![ack.clone(), answer.clone()]), Err("Expired"));
        assert!(run("second", vec![started]).is_err());
        let [accepted, fresh, sdp] = signals("east", "second");
        assert_eq!(run("second", vec![fresh.clone()]), Err("Expired"));
        for bad in [
            ack.clone(), json!({"id":START,"result":null}), json!({"id":START,"error":{}}),
            signals("west", "second")[2].clone(), json!({"method":"account/updated"}),
            json!({"method":"thread/realtime/closed","params":{"threadId":"east"}}),
        ] {
            assert!(run("second", vec![ack.clone(), bad, fresh.clone(), sdp.clone()]).is_err());
        }
        assert!(run("second", vec![answer.clone(), answer, fresh.clone(), accepted.clone()]).is_err());
        assert_eq!(run("second", vec![fresh, sdp, accepted]), Ok(()));
    }

    #[test]
    fn worker_failure_interrupts_a_silent_peer_and_does_not_poison_a_new_call() {
        let failed = AtomicBool::new(false);
        let (_tx, rx) = mpsc::channel::<()>();
        let (ready, waiting) = mpsc::sync_channel(0);
        let result = parallel(&failed, move || {
            waiting.recv().unwrap();
            Err::<(), _>("Offer unavailable")
        }, || {
            ready.send(()).unwrap();
            media::receive_while(&rx, Instant::now() + crate::testkit::slack_for(Duration::from_secs(2)),
                || failed.load(Ordering::Acquire), "Expired")
        });
        assert_eq!(result, Err("Offer unavailable"));
        let fresh = AtomicBool::new(false);
        assert_eq!(parallel(&fresh, || Ok(()), || Ok(())), Ok(((), ())));
        assert!(!fresh.load(Ordering::Acquire));
    }

    #[test]
    fn immediate_redial_waits_for_the_local_host_only() {
        let _guard = HOST_TEST.lock().unwrap();
        let server = Writer::new(std::io::sink()).unwrap();
        server.queue(b"{}\n".to_vec()).unwrap();
        let host = Writer::new(std::io::sink()).unwrap();
        let frame = [0, 0, 0, 2, b'{', b'}'];
        host.queue(frame.to_vec()).unwrap();
        host.queue(frame.to_vec()).unwrap();
        assert!(MediaClaim::acquire(Duration::ZERO).is_err());
        drop(host);
        let fresh = Writer::new(std::io::sink()).unwrap();
        fresh.queue(frame.to_vec()).unwrap();
        assert!(MediaClaim::acquire(Duration::ZERO).is_err());
        drop(fresh);
        assert!(MediaClaim::acquire(Duration::ZERO).is_ok());
        drop(server);
    }

    #[test]
    fn shutdown_requires_both_signals_on_the_same_attempt_in_either_order() {
        let ack = json!({"id":STOP,"result":{}});
        let closed = json!({"method":"thread/realtime/closed","params":{"threadId":"birch","reason":"requested"}});
        let written = || {
            let (send, receipt) = mpsc::channel();
            send.send(()).unwrap();
            receipt
        };
        let run = |frames: Vec<Value>| {
            let (send, input) = mpsc::channel();
            for frame in frames { send.send(frame).unwrap(); }
            drop(send);
            stopped(written(), &input, "birch", "winter", Instant::now() + crate::testkit::slack_for(Duration::from_secs(2)))
        };
        assert!(run(vec![ack.clone()]).is_err());
        assert!(run(vec![closed.clone()]).is_err());
        let mut transport = closed.clone();
        transport["params"]["reason"] = json!("transport_closed");
        assert!(run(vec![ack.clone(), transport]).is_ok());
        let mut failed = closed.clone();
        failed["params"]["reason"] = json!("error");
        assert!(run(vec![ack.clone(), failed, closed.clone()]).is_err());
        assert!(run(vec![closed.clone(), json!({"id":STOP,"error":{"code":-32000}})]).is_err());
        assert!(run(vec![ack.clone(), ack.clone(), closed.clone()]).is_err());
        assert!(run(vec![closed.clone(), closed.clone(), ack.clone()]).is_err());
        let mut other = closed.clone();
        other["params"]["threadId"] = json!("cedar");
        assert!(run(vec![other.clone(), ack.clone()]).is_err());
        assert!(run(vec![closed.clone(), other, ack.clone()]).is_ok());
        for failure in [
            json!({"id":STOP,"error":{},"result":{}}), json!({"id":STOP,"result":{"accepted":false}}),
            json!({"id":STOP,"result":{},"params":{"threadId":"cedar"}}),
            json!({"method":"thread/realtime/closed","params":{"threadId":"birch"}}),
            json!({"method":"thread/realtime/error","params":{"threadId":"birch"}}),
            json!({"method":"thread/realtime/closed","params":{"threadId":"birch","reason":"error"}}),
            json!({"method":"thread/realtime/closed","params":{"threadId":"birch","reason":"requested","realtimeSessionId":"summer"}}),
        ] {
            assert!(run(vec![failure, ack.clone(), closed.clone()]).is_err());
        }
        let (send, input) = mpsc::channel();
        send.send(ack.clone()).unwrap();
        send.send(closed.clone()).unwrap();
        let (writer, lost) = mpsc::channel();
        drop(writer);
        assert!(stopped(lost, &input, "birch", "winter", Instant::now() + crate::testkit::slack_for(Duration::from_secs(2))).is_err());
        assert!(stopped(written(), &input, "birch", "winter", Instant::now()).is_err());
        assert_eq!(input.try_recv(), Ok(ack.clone()));
        assert!(run(vec![ack, closed]).is_ok());
    }

    #[test]
    fn blocked_writer_can_be_abandoned_without_replaying_the_request() {
        struct Blocked(Sender<Vec<u8>>, Receiver<()>);
        impl std::io::Write for Blocked {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                self.0.send(data.to_vec()).unwrap();
                self.1.recv().unwrap();
                Ok(data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }

        let (sent, writes) = mpsc::channel();
        let (release, stalled) = mpsc::channel();
        let writer = Writer::new(Blocked(sent, stalled)).unwrap();
        let receipt = writer.queue(vec![7, 3]).unwrap();
        let limit = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
        assert_eq!(writes.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).unwrap(), vec![7, 3]);
        let stop = AtomicBool::new(true);
        assert_eq!(media::receive(&receipt, limit, &stop, "Expired"), Err("Cancelled"));
        drop(writer);
        release.send(()).unwrap();
        assert!(receipt.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).is_ok());
        assert_eq!(writes.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))), Err(mpsc::RecvTimeoutError::Disconnected));
    }

    #[test]
    fn setup_and_live_frames_reject_ambiguous_session_ownership_before_delivery() {
        let (send, input) = mpsc::channel();
        let mut pending = VecDeque::new();
        let mut frame = json!({"method":"thread/realtime/transcript/delta",
            "params":{"threadId":"lake","role":"user","delta":"Continue"}});
        for id in [json!("previous"), json!(false), json!({"id":"current"}), json!(["current"])] {
            frame["params"]["realtimeSessionId"] = id;
            assert!(check_session(&frame, "current").is_err());
            send.send(frame.clone()).unwrap();
            assert!(check_pending(&input, &mut pending, "lake", "current").is_err());
            assert!(pending.is_empty());
        }
        frame["params"]["realtimeSessionId"] = json!("current");
        send.send(frame.clone()).unwrap();
        check_pending(&input, &mut pending, "lake", "current").unwrap();
        assert_eq!(pending.pop_front(), Some(frame));
    }

    #[test]
    fn queued_remote_close_prevents_partial_readiness_during_device_setup() {
        let (tx, rx) = mpsc::channel();
        let mut pending = VecDeque::new();
        let frame = json!({"method":"thread/realtime/itemAdded","params":{"threadId":"oak","item":{"type":"message"}}});
        tx.send(frame.clone()).unwrap();
        check_pending(&rx, &mut pending, "oak", "sun").unwrap();
        assert_eq!(pending.front(), Some(&frame));
        tx.send(json!({"method":"thread/realtime/closed","params":{"threadId":"oak"}})).unwrap();
        assert!(check_pending(&rx, &mut pending, "oak", "sun").is_err());
        drop(tx);
        assert!(check_pending(&rx, &mut pending, "oak", "sun").is_err());
    }

    #[test]
    fn expired_local_answer_is_terminal_and_a_fresh_attempt_can_open() {
        let clock = Cell::new(Instant::now());
        let stop = AtomicBool::new(false);
        let (old_tx, old_rx) = mpsc::channel();
        let mut frames = signals("maple", "earlier").into_iter();
        let outcome = negotiate("maple", "earlier", &Timing::new(false), || clock.get(),
            |_| frames.next().ok_or("EOF"), |_, until| {
                clock.set(until);
                let remaining = until.saturating_duration_since(clock.get());
                media::receive(&old_rx, Instant::now() + remaining, &stop, "Expired")
            });
        assert_eq!(outcome, Err("Expired"));
        old_tx.send(()).unwrap();

        let (tx, fresh) = mpsc::channel();
        let mut frames = signals("maple", "later").into_iter();
        negotiate("maple", "later", &Timing::new(false), || clock.get(),
            |_| frames.next().ok_or("EOF"), |_, until| {
                tx.send(()).unwrap();
                media::receive(&fresh, until, &stop, "Expired")
            }).unwrap();
        assert_eq!(old_rx.try_recv(), Ok(()));
    }
}
