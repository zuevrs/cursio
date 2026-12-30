//! The tool of a window that the person lent to a Thread (`screen_attended`), as a server of Cursio's tools gives it: listed only while a window is lent to the Thread that the server is the door
//! of, and refused, whole, at every other time.
//!
//! The server runs away from the window. The door that a Thread opens for its agent is in the Thread's own program, and `cursio mcp` is a program that an agent starts; the window is in the
//! window's process, which a program of a pane speaks to on a private socket (`attended_host::relay_system`) and which tells who calls from the connection and never from a word of the call.
//! So this is no new way in: it is `cursio screen attended` as a tool of the server, a call that goes the same way and meets the same questions (the Thread that the program is in, the Go
//! that the person pressed in it, the bound session of its agent, the lease of the window that was lent). What the server adds is to ask them again where it matters: when it lists the tool, before it
//! runs a call, and before it hands the answer to the agent, and then it asks which yes of the person the window is lent under, by the name that the window's process gives it, and hands nothing over
//! that was made under another (a stop, a new Go or a switched agent, even for the same window). It keeps no word of an answer, and a window's process that is not there, a program that no pane started,
//! a Thread that is not the one that was given the window and anything that is not understood all come to one thing: no tool, and a call that is refused with the words of why.
//!
//! A window that is lent again is lent, and is lent to the same Thread: what the agent was told of the first is not the second's, even where the window is the same. So the window's process names the
//! yes that it is lent under in its answer to the question (`Lent::lent_under`, a name that is made of the lease's id and is not the id), the name is asked for as the call is made, and the answer is
//! handed over only if it is the name of the yes that holds when the answer comes: the server believes nothing the agent says of it. A process that answers and names none (a build that gives no name)
//! is served as it always was, and one that cannot be asked, or whose answer cannot be trusted (`Under::Unknown`), is not: no call is made for a yes that is not known, and no answer is handed over that
//! was made under one that is not.
//!
//! A picture is handed over as the adapter made it and as nothing else: one `image` part after the words, with no path, no file and no second copy (`handed_over`).

use super::{Cancel, said};
use crate::screen::attended_agent::mcp as tool;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::screen::attended_host::relay_system::{self, Spoke};

mod held;
pub use held::{Tenure, held_until};

/// A window that a test lends and takes back, for the tests of what an endpoint may ask of it (`held`).
#[cfg(any(test, test_support))]
pub mod stand;
#[cfg(test)]
mod held_tests;

/// The name of the tool, as the adapter has it.
pub const NAME: &str = tool::TOOL;

/// How long a question about what is lent waits for the window's process: it answers from what it holds, so one that does not answer in a moment is not one that will.
const ASK_WITHIN: Duration = Duration::from_secs(2);

/// How often a call that waits looks whether it was taken back and whether the hold is over.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// What a call is told when no window is lent to the Thread, in the words that the window's own process uses for it.
const NOT_LENT: &str = "no window is lent to this Thread: ask the person to share one, and look when they have";

/// What a call is told when the window was taken back while its answer was on the way: the call was made, and what it came to is not given.
const TAKEN_BACK: &str = "the window was taken back before the answer could be given, so none of it was handed over. What was asked may have been done: look at the window when it is lent again \
     before you ask for it again";

/// Why a call got no answer from the window's process. What was done with it differs: a call that was never said did nothing, and one that was said and not answered may have been carried out.
#[derive(Debug, Clone, PartialEq)]
pub enum Lost {
    /// The call never reached the window's process whole: nothing was done.
    NotSent(String),
    /// The call was said and nothing came back (the process hung up, the time was over, or the wait was ended): it may have been carried out all the same.
    Unanswered(String),
}

/// The yes of the person that a window is lent under, as the window's process names it when it is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Under {
    /// The process gave the name of the yes (a name made of the lease's id, and not the id).
    Named(String),
    /// The process answered and names none: a build that gives no name. What it says is served as it was before names were given.
    Unnamed,
    /// The process could not be asked, or what it answered is no answer to the question, or names the yes by something that is no name: which yes the window is lent under is not known, and a call is
    /// not made for it, nor an answer handed over that was made under it.
    Unknown,
}

impl Under {
    /// What the line that the window's process gave to the question says of the yes that the window is lent under (`tool::lent_under`).
    pub fn of_the_answer(answer: &str) -> Under {
        match tool::lent_under(answer) {
            Some(Some(name)) => Under::Named(name),
            Some(None) => Under::Unnamed,
            None => Under::Unknown,
        }
    }
}

/// One snapshot drives both list construction and the two transport watches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Published {
    pub under: Under,
    pub visual: bool,
}

pub(super) fn published(lent: &dyn Lent) -> Option<Published> {
    let under = lent.visible_grant()?;
    let visual = lent.marks();
    Some(Published { under, visual })
}

/// The window of the Thread that a server serves, as the server asks of it.
pub trait Lent: Send + Sync + std::fmt::Debug {
    /// Whether a window is lent to this Thread now. It is asked of the window each time and never remembered, so that what the person took back is not offered again from a memory of it.
    fn is_lent(&self) -> bool;
    /// Session wrappers forward calls and stop forwarding as soon as the
    /// endpoint closes. Probe through that same boundary for a named grant.
    fn marks(&self) -> bool {
        let Under::Named(mark) = self.lent_under() else { return false };
        if tool::listed_of(&json!({"v":1,"listed":mark})).is_none() { return false }
        self.call(&json!({"visual_available":true}), &AtomicBool::new(false))
            .is_ok_and(|answer| answer == true) && self.lent_under() == Under::Named(mark)
    }

    /// Which grant is visible to a client watching the tool list. A new grant needs its own list even when the tool name stays the same.
    fn visible_grant(&self) -> Option<Under> {
        self.is_lent().then(|| self.lent_under())
    }

    /// The yes of the person that the window is lent under now, by the name that the window's process gives it (a name made of the lease's id, and not the id), or that it names none, or that it is not
    /// known (`Under`). It is asked of the window each time. A server asks it before a call and again before it hands the answer over, and an answer that was made under one yes is not handed
    /// over when the window is lent under another, even to the same window: the person stopped and said yes again, or the agent of the Thread was switched, while the answer was on its way. A window
    /// that is stood in for by a test says nothing of it, and is served as a process that names none is.
    fn lent_under(&self) -> Under {
        Under::Unnamed
    }

    /// The server listed the tool for its client, as the answer to the client's own `tools/list`, while the window was lent under `under` (the name that the window's process gave the yes), and the answer
    /// was written to the client. The window's process is told, so that it can say that this client was offered the tool under THIS yes and no other: it is the client's own list that is told, and
    /// no timer and no guess from what the server could list makes it, and a list that could not be written is not told. It says nothing of what the client does with the list. Nothing is asked back
    /// and nothing is said again. A window that is stood in for by a test says nothing.
    fn client_listed(&self, _under: &str) {}

    /// One call of the tool, answered as the window answers it (a tool's result), or why there is no answer. It is made once: a call that did not answer is not asked again here, for what it did
    /// is not known. `give_up` is set when the server stops waiting (the hold of the door is over, or the client took the call back): the call then ends at once and lets go of the connection, so
    /// that a window that carries the call out finds nobody to tell and keeps what it came to for the Thread's next answer, as it does for a program that was stopped.
    fn call(&self, arguments: &Value, give_up: &AtomicBool) -> Result<Value, Lost>;
}

/// The tool, as `tools/list` shows it.
pub(super) fn listed() -> Value {
    tool::tool()
}

/// A call that went no further, in the form of the refusals that the tool itself gives: the words, and a code for a program.
fn refused(code: &str, reason: &str) -> Value {
    let answer = json!({ "ok": false, "reason": reason, "evidence": { "code": code } });
    json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": true })
}

/// Whether `data` is made of the letters of base64 and nothing else, which a path or an address is not.
fn is_base64(data: &str) -> bool {
    !data.is_empty() && data.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
}

/// What is given to the agent of the window's answer: its words and at most one picture, as the tool gave them, and nothing else: no other part, no key that is not a part's own, no second
/// picture, and no `structuredContent` (Codex reads a result that has one by that alone and leaves its pictures out). A picture whose data is not base64 is left out. None where the answer is
/// not a tool's result, or has no words.
fn handed_over(answer: &Value) -> Option<Value> {
    let failed = answer.get("isError")?.as_bool()?;
    let mut kept: Vec<Value> = Vec::new();
    let mut picture = false;
    for part in answer.get("content")?.as_array()? {
        match part.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(text) = part.get("text").and_then(Value::as_str) {
                    kept.push(json!({ "type": "text", "text": text }));
                }
            }
            Some("image") if !picture => {
                let data = part.get("data").and_then(Value::as_str).filter(|data| is_base64(data));
                let kind = part.get("mimeType").and_then(Value::as_str).filter(|kind| kind.starts_with("image/"));
                if let (Some(data), Some(kind)) = (data, kind) {
                    picture = true;
                    kept.push(json!({ "type": "image", "data": data, "mimeType": kind }));
                }
            }
            _ => {}
        }
    }
    kept.iter().any(|part| part["type"] == "text").then(|| json!({ "content": kept, "isError": failed }))
}

/// How the wait for a call's answer ended.
enum Waited {
    /// The window's process answered, or there is no answer and the words say why.
    Answer(Result<Value, Lost>),
    /// The hold of the door was over first.
    Held(Duration),
    /// The client took the call back.
    TakenBack,
}

/// Tells a call that is still waiting for the window to stop, whichever way the wait here ended.
struct Ends(Arc<AtomicBool>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// The call, made on a thread of its own: it waits for the person for as long as the person takes. The hold of the door or a client that took the call back ends the wait here, and the call is
/// told to let go of the window's process (`Lent::call`), which then keeps what the step came to for the Thread's next answer.
fn answered(lent: &Arc<dyn Lent>, arguments: Value, cancel: &Cancel, hold: Option<Duration>) -> Waited {
    // A call that was taken back before it was made is not made. The door of a Thread that was let go of is shut, and says so to each call that is still on its way (so does a client that
    // gives one up while the window is asked whether it is lent), and by the time such a call arrived the window may be lent to another Thread, or to another session of this one: what it asked
    // would be done for the one that it was not asked for, and what it came to would be kept for that one's next answer.
    if cancel.load(Ordering::SeqCst) {
        return Waited::TakenBack;
    }
    let (tell, wait) = mpsc::channel();
    let asking = Arc::clone(lent);
    let give_up = Arc::new(AtomicBool::new(false));
    let told = Arc::clone(&give_up);
    let started = std::thread::Builder::new().name("window-call".to_string()).spawn(move || {
        let _ = tell.send(asking.call(&arguments, &told));
    });
    if started.is_err() {
        return Waited::Answer(Err(Lost::NotSent("no thread could be made for the call".to_string())));
    }
    let _ends = Ends(give_up);
    let began = Instant::now();
    loop {
        let step = hold.map_or(LOOK_EVERY, |hold| hold.saturating_sub(began.elapsed()).clamp(Duration::from_millis(1), LOOK_EVERY));
        match wait.recv_timeout(step) {
            Ok(answer) => return Waited::Answer(answer),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Waited::Answer(Err(Lost::Unanswered("the call ended without an answer".to_string()))),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if cancel.load(Ordering::SeqCst) {
                    return Waited::TakenBack;
                }
                if let Some(hold) = hold.filter(|hold| began.elapsed() >= *hold) {
                    return Waited::Held(hold);
                }
            }
        }
    }
}

/// What a call is told when the hold of the door ended it before the window answered: not an error, for nothing went wrong, and what to do. The person may still be deciding on a step, so what it did
/// is not known and it is not asked again until the window is looked at; a step that is carried out after this is told with the next call.
fn held_words(hold: Duration) -> String {
    format!(
        "{NAME} has no answer yet after {}, so it was stopped waiting here to give you one before your client gives up the call: the person may still be deciding on a step. Nothing of the window \
         was handed over, and what the step did is not known: look at the window again (op preview) before you ask for it again. A step that is carried out is told with your next call.",
        super::hold::after(hold)
    )
}

/// One call of the tool. A window that is not lent is asked nothing, and neither is one for a call that was taken back first. The answer is given only if a window is still lent when it comes, under the
/// yes that it was lent under when the call was made, and it is given as `handed_over` has it; a call is never made twice, whatever came of it.
pub(super) fn call(lent: &Arc<dyn Lent>, arguments: &Value, cancel: &Cancel, hold: Option<Duration>) -> Value {
    if !lent.is_lent() {
        return refused("no_lease", NOT_LENT);
    }
    // Which yes the call is made under: the window's own word of it, and nothing that the agent said. An answer that is held for a while (the person is deciding, or the program is slow to read it) may
    // come back to a window that is lent to the same Thread under another yes, and then it is of no yes that the agent holds. A yes that is not known is none to make a call under: nothing is asked.
    let under = lent.lent_under();
    if under == Under::Unknown {
        return refused("not_connected", "window control could not say which yes of the person the window is lent under, so nothing was asked of it: look at the window again, and ask again");
    }
    let arguments = if arguments.is_null() { json!({}) } else { arguments.clone() };
    let answer = match answered(lent, arguments, cancel, hold) {
        Waited::Answer(answer) => answer,
        Waited::Held(hold) => return said(&held_words(hold), false),
        Waited::TakenBack => return said("the call was taken back", true),
    };
    let answer = match answer {
        Ok(answer) => answer,
        Err(Lost::NotSent(why)) => return refused("not_connected", &format!("window control could not be reached: {why}. Nothing was asked of the window")),
        Err(Lost::Unanswered(why)) => {
            let reason = format!(
                "window control gave no answer: {why}. What was asked may have been done: look at the window again before you ask for it again; a step that was carried out is told with your next call"
            );
            return refused("not_connected", &reason);
        }
    };
    // The person may have taken the window back while the answer was on its way: a picture of a window that is not lent any more is not handed over. Nor is one of a window that was lent again in the
    // meantime, to this Thread and even the same window: it is lent under another yes, and what was asked of the one is nothing that the other allowed. Nor is one when it cannot be told now which
    // yes the window is lent under (`Under::Unknown` is never the name that it was asked under). Nothing is asked again for it.
    if !lent.is_lent() || lent.lent_under() != under {
        return refused("stale_recipient", TAKEN_BACK);
    }
    handed_over(&answer).unwrap_or_else(|| refused("bad_answer", "window control answered with something that is not a tool's answer"))
}

/// The window's process on this computer, as a program of a pane reaches it: the private socket that `cursio screen attended` speaks to. Who is asking is what the system says of the connection.
#[derive(Debug)]
pub struct Relayed {
    socket: std::path::PathBuf,
}

impl Relayed {
    /// The window's process of this user, where it listens.
    pub fn here() -> Relayed {
        Relayed { socket: relay_system::socket_path() }
    }

    /// A process of a test's own, which listens at `socket`.
    #[cfg(any(test, test_support))]
    pub(super) fn at(socket: &std::path::Path) -> Relayed {
        Relayed { socket: socket.to_path_buf() }
    }
}

impl Lent for Relayed {
    fn is_lent(&self) -> bool {
        // Where nothing listens there is no window to lend, and a program is not made to knock at a door that is not there.
        self.socket.exists() && relay_system::speak_until(&self.socket, tool::PROBE, ASK_WITHIN, &AtomicBool::new(false)).is_ok_and(|answer| tool::says_lent(&answer))
    }

    fn visible_grant(&self) -> Option<Under> {
        // Use the same probe for presence and identity on each watch tick.
        if !self.socket.exists() {
            return None;
        }
        let answer = relay_system::speak_until(&self.socket, tool::PROBE, ASK_WITHIN, &AtomicBool::new(false)).ok()?;
        tool::says_lent(&answer).then(|| Under::of_the_answer(&answer))
    }

    fn lent_under(&self) -> Under {
        if !self.socket.exists() {
            return Under::Unknown;
        }
        match relay_system::speak_until(&self.socket, tool::PROBE, ASK_WITHIN, &AtomicBool::new(false)) {
            Ok(answer) => Under::of_the_answer(&answer),
            Err(_) => Under::Unknown,
        }
    }

    fn marks(&self) -> bool {
        relay_system::speak_until(&self.socket, r#"{"visual_available":true}"#, ASK_WITHIN, &AtomicBool::new(false))
            .is_ok_and(|answer| answer.trim() == "true")
    }

    fn client_listed(&self, under: &str) {
        // Where nothing listens there is no window to tell. What the process answers is the answer to the question whether a window is lent, and is read by nobody here.
        if self.socket.exists() {
            let _ = relay_system::speak_until(&self.socket, &tool::listed_line(under), ASK_WITHIN, &AtomicBool::new(false));
        }
    }

    fn call(&self, arguments: &Value, give_up: &AtomicBool) -> Result<Value, Lost> {
        let line = arguments.to_string();
        if u64::try_from(line.len()).ok().is_none_or(|length| length > relay_system::MOST_CALL) {
            return Err(Lost::NotSent("the call is longer than window control takes".to_string()));
        }
        if give_up.load(Ordering::SeqCst) {
            return Err(Lost::NotSent("the call was given up before it was said".to_string()));
        }
        let wait = if arguments.get("visual_available").is_some() { ASK_WITHIN } else { relay_system::WAIT_FOR_THE_ANSWER };
        let answer = relay_system::speak_until(&self.socket, &line, wait, give_up).map_err(|spoke| match spoke {
            Spoke::NotSent(error) => Lost::NotSent(crate::io_words::why(&error)),
            Spoke::Unanswered(error) => Lost::Unanswered(crate::io_words::why(&error)),
        })?;
        serde_json::from_str(&answer).map_err(|_| Lost::Unanswered("what it answered is not a tool's answer".to_string()))
    }
}

fn relay() -> Option<Arc<dyn Lent>> {
    Some(Arc::new(Relayed::here()))
}

/// The window for the door that is opened for the Thread of `agent`: where this computer has a window to lend to that agent (`attended_agent::capabilities::offered_here`), and none for every
/// other, which is then not given the tool.
pub fn relayed_for(agent: crate::vendors::VendorId) -> Option<Arc<dyn Lent>> {
    crate::screen::attended_agent::capabilities::offered_here(agent).then(relay).flatten()
}

/// The window for a program that an agent started (`cursio mcp`). It does not know which agent started it, nor whether it is in a Thread's pane at all: the window's process says that, from the
/// connection, and where it says no the tool is not listed.
pub fn relayed_here() -> Option<Arc<dyn Lent>> {
    super::window_served(cfg!(windows)).then(relay).flatten()
}
