//! The pick of an element for the agent, on the Windows page (row 28 of the plan): the script of the pick (`pick` of the model) runs in a world of its own in the page, which the page's own scripts cannot see or
//! answer, and what it says reaches the window through a function that only that world has.
//!
//! THE WORLD. The system's web view has no call for a world of its own: `ExecuteScript` and `AddScriptToExecuteOnDocumentCreated` run in the page's own world, and `WebMessageReceived` hears whatever the page's own
//! scripts post (`window.chrome.webview.postMessage`), so a page could say a pick that nobody made. What the web view has is the protocol that the browser's own tools speak, which a program may call
//! (`CallDevToolsProtocolMethod`) and listen to (`GetDevToolsProtocolEventReceiver`): `Page.createIsolatedWorld` makes a world for the document that the page shows, `Runtime.addBinding` with the number of that
//! world's context gives that context, and no other, a function that says one string (`Runtime.bindingCalled`), and `Runtime.evaluate` with the same number runs a script in it. The window hears a call of the
//! function only when it comes from the context of the world that was made last, and the model's `decode` still wants the session's own word in it (`nonce`), which only the script knows.
//!
//! NO `Runtime.enable`. That call (and `Page.enable`) lets the page's own scripts find out that a tool is looking at them, and nothing here needs it: the calls are answered and the events come without it. What
//! it changes is where a function goes: without it, a function that is added by the name of a world (`executionContextName`) reaches no world that is made after, and one that is added for no context reaches the
//! page's own world, so the function is added for the context of the world after the world is made (what the runtime of this system does, read from the answers of its own calls).
//!
//! ONE AT A TIME, IN ORDER. Every call of the protocol is answered later, from the message loop, so a script is a short chain of calls (the frame is asked for, the world is made, the function is added to it, the
//! script runs in it), and the next script waits for the end of the chain of the one before it: a pick that ends and a mark that is asked for after it must not pass each other. A chain that fails at any call (the
//! document was gone, the script threw) is dropped and the next one goes; the person is told nothing, as on the Mac, where a script is run with no one to hear how it ended.
//!
//! A WORLD FOR EACH DOCUMENT. A page that goes somewhere has a new document, and the world of the old one is gone with it. The number of the world's context is therefore never kept from one script to the next: each
//! script makes the world again (`Page.createIsolatedWorld` answers the same context for a document that has one, and a new one for a new document), adds the function to what it answers and runs in it.
//!
//! WHAT HAS NO WINDOW IN IT. The files that make handlers do not name the window (`wire`), and the page's web view is behind `Devtools`, so that the order of the calls, what is heard and what is left unsaid are
//! tests with a stand-in that writes what it is asked.

use super::super::model::TabId;
use super::super::pick::HANDLER;
use super::super::{Event, Events};
use super::runtime;
use super::wire;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, DevToolsProtocolEventReceivedEventHandler, take_pwstr};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// The name of the world (the Mac's world has the same one): what `Page.createIsolatedWorld` calls it.
const WORLD: &str = "cursio-pick";

/// The name of the function that the script says things with, which is the model's `HANDLER` (the script calls it as `W.cursioPick(...)`).
const BINDING: &str = HANDLER;

/// The event of the protocol that a call of the function is.
const CALLED: &str = "Runtime.bindingCalled";

/// How many scripts may wait for their turn. The pane asks for a handful in a whole pick; a page that does not answer for long is no reason to keep what is asked of it for ever.
const MOST_WAITING: usize = 16;

/// The most that one event of the protocol may weigh to be read at all: a message of the script that the model would take is a third of this, and the text of it is written once more (its quotes) in the event.
const MOST_EVENT_BYTES: usize = 512 * 1024;

/// What the pick asks of the page's web view, which is the protocol of the browser's own tools: a call is answered later, from the message loop of the thread that made it, and the events that are listened to come
/// the same way. The system's own is `Wv2`; a test's is a stand-in that writes what it is asked.
pub(super) trait Devtools {
    /// Calls `method` with `parameters` (JSON). `answer` is called once, later or inside the call, with what the call answered (its `result`, as JSON) or with the words of why it did not; it is never called when the
    /// page is let go of first. An error is a call that was refused at once, and `answer` is never called for it.
    fn call(&self, method: &str, parameters: &str, answer: Answer) -> Result<(), String>;
    /// Listens to `event`: `heard` is called with the parameters of it (JSON) each time it comes, and what it answers is what the window is told. The answer here is what stops the listening.
    fn listen(&self, event: &str, heard: Heard) -> Result<Stop, String>;
}

/// What a call of the protocol is answered to: its result as JSON, or the words of why there is none.
pub(super) type Answer = Box<dyn FnOnce(Result<String, String>)>;

/// What an event of the protocol is heard by: the parameters of it as JSON, and the answer is what the window is to hear of it, if anything.
pub(super) type Heard = Box<dyn FnMut(&str) -> Option<Event>>;

/// What stops a listening.
pub(super) type Stop = Box<dyn FnOnce()>;

/// The pick of one page: the scripts that it is asked to run, in the world that is made for them.
pub(super) struct Pick {
    shared: Rc<Shared>,
}

/// What the pick's callbacks share. A callback holds it weakly, so that a page that is let go of is freed whatever the system still holds of the handlers that it was given.
struct Shared {
    /// The tab whose page this is: what the world says is labelled with it.
    tab: TabId,
    devtools: Box<dyn Devtools>,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    /// The scripts that wait for their turn, in the order that they were asked.
    waiting: VecDeque<String>,
    /// Whether a script is on its way through its calls: the next waits until that has ended.
    busy: bool,
    /// The context of the world that was made last: what a call of the function is heard from.
    world: Option<u64>,
    /// What stops the listening, while there is one.
    stop: Option<Stop>,
    /// Whether the page was let go of: nothing is run, said or heard after it.
    closed: bool,
}

impl Pick {
    /// The pick of the page of `tab`, whose web view is `devtools`. Nothing is asked of the page until the first script is.
    pub(super) fn new(tab: TabId, devtools: Box<dyn Devtools>) -> Pick {
        Pick { shared: Rc::new(Shared { tab, devtools, state: RefCell::new(State::default()) }) }
    }

    /// `source` is run in the world of the pick, after every script that was asked before it. A script that finds the page let go of is dropped, as is one that finds too many waiting.
    pub(super) fn run(&self, source: &str) {
        {
            let mut state = self.shared.state.borrow_mut();
            if state.closed {
                return;
            }
            if state.waiting.len() >= MOST_WAITING {
                log::warn!("a script of the pick was dropped: {MOST_WAITING} wait for the page already");
                return;
            }
            state.waiting.push_back(source.to_string());
        }
        self.shared.pump();
    }

    /// The page is let go of: what waits is dropped, the answers that come are nobody's, and the listening stops. Said twice, it is done once.
    pub(super) fn close(&self) {
        let stop = {
            let mut state = self.shared.state.borrow_mut();
            state.closed = true;
            state.waiting.clear();
            state.stop.take()
        };
        if let Some(stop) = stop {
            stop();
        }
    }
}

impl Shared {
    /// The next script goes, if none is on its way.
    fn pump(self: &Rc<Self>) {
        let source = {
            let mut state = self.state.borrow_mut();
            if state.closed || state.busy {
                return;
            }
            let Some(source) = state.waiting.pop_front() else { return };
            state.busy = true;
            source
        };
        self.begin(source);
    }

    /// The chain of the script that was on its way has ended, whichever way: the next goes.
    fn finish(self: &Rc<Self>) {
        self.state.borrow_mut().busy = false;
        self.pump();
    }

    /// The chain of the script is ended by a call that did not do what it was asked: it is told in the log, the script is dropped and the next goes.
    fn fail(self: &Rc<Self>, call: &str, why: &str) {
        log::warn!("a script of the pick was not run: {call}: {why}");
        self.finish();
    }

    fn closed(&self) -> bool {
        self.state.borrow().closed
    }

    /// Calls `method` and goes on with `next` when it is answered; a call that fails ends the chain (`fail`), and an answer that comes to a page that was let go of ends nothing and says nothing.
    fn step(self: &Rc<Self>, method: &'static str, parameters: String, next: impl FnOnce(&Rc<Shared>, String) + 'static) {
        let weak: Weak<Shared> = Rc::downgrade(self);
        let asked = self.devtools.call(
            method,
            &parameters,
            Box::new(move |answer| {
                let Some(me) = weak.upgrade() else { return };
                if me.closed() {
                    return;
                }
                match answer {
                    Ok(result) => next(&me, result),
                    Err(why) => me.fail(method, &why),
                }
            }),
        );
        if let Err(why) = asked {
            self.fail(method, &why);
        }
    }

    /// The first of a chain: the events of the function's calls are listened to if they are not yet (a script that cannot be heard from is not run), then the frame is asked for.
    fn begin(self: &Rc<Self>, source: String) {
        if let Err(why) = self.listen() {
            return self.fail(CALLED, &why);
        }
        self.frame(source);
    }

    /// The events of the function's calls are listened to, once for the page.
    fn listen(self: &Rc<Self>) -> Result<(), String> {
        if self.state.borrow().stop.is_some() {
            return Ok(());
        }
        let weak: Weak<Shared> = Rc::downgrade(self);
        let stop = self.devtools.listen(CALLED, Box::new(move |parameters| weak.upgrade()?.heard(parameters)))?;
        self.state.borrow_mut().stop = Some(stop);
        Ok(())
    }

    /// The page's main frame is asked for: a world is made for a frame.
    fn frame(self: &Rc<Self>, source: String) {
        self.step("Page.getFrameTree", "{}".to_string(), move |me, result| match frame_of(&result) {
            Some(frame) => me.world(frame, source),
            None => me.fail("Page.getFrameTree", "it named no frame"),
        });
    }

    /// The world is made for the frame's document now, and what its context is becomes what a call of the function is heard from.
    fn world(self: &Rc<Self>, frame: String, source: String) {
        self.step("Page.createIsolatedWorld", json!({"frameId": frame, "worldName": WORLD}).to_string(), move |me, result| match context_of(&result) {
            Some(context) => {
                log::debug!("the pick's world is context {context}");
                me.state.borrow_mut().world = Some(context);
                me.bind(context, source);
            }
            None => me.fail("Page.createIsolatedWorld", "it named no context"),
        });
    }

    /// The function is added to the context of the world, and to no other (a context that has it already is given it again, which is no harm).
    fn bind(self: &Rc<Self>, context: u64, source: String) {
        self.step("Runtime.addBinding", json!({"name": BINDING, "executionContextId": context}).to_string(), move |me, _| me.evaluate(context, source));
    }

    /// The script runs in the context of the world, and what it comes to is not kept (`returnByValue`: a script that ends in an object leaves no handle to it in the web view). A script that throws is a failure of this
    /// script and of nothing else.
    fn evaluate(self: &Rc<Self>, context: u64, source: String) {
        self.step("Runtime.evaluate", json!({"expression": source, "contextId": context, "returnByValue": true, "silent": true}).to_string(), |me, result| {
            match thrown_by(&result) {
                Some(words) => me.fail("Runtime.evaluate", &words),
                None => me.finish(),
            }
        });
    }

    /// A call of the function was heard: what the window is told is its string, labelled with the tab, if it came from the world that was made last and is what the model's script says (a string, not too heavy).
    fn heard(&self, parameters: &str) -> Option<Event> {
        if parameters.len() > MOST_EVENT_BYTES {
            log::warn!("an event of the pick was dropped: it weighs {} bytes", parameters.len());
            return None;
        }
        let said: Value = serde_json::from_str(parameters).ok()?;
        let state = self.state.borrow();
        if state.closed || said.get("name").and_then(Value::as_str) != Some(BINDING) {
            return None;
        }
        let from = said.get("executionContextId").and_then(Value::as_u64);
        if from.is_none() || from != state.world {
            log::debug!("a call of the pick's function was dropped: it came from context {from:?}, and the world is {:?}", state.world);
            return None;
        }
        let json = said.get("payload").and_then(Value::as_str)?;
        Some(Event::Script { tab: self.tab, json: json.to_string() })
    }
}

/// The id of the main frame, from the answer of `Page.getFrameTree`.
fn frame_of(result: &str) -> Option<String> {
    let result: Value = serde_json::from_str(result).ok()?;
    let id = result.pointer("/frameTree/frame/id")?.as_str()?;
    (!id.is_empty()).then(|| id.to_string())
}

/// The context of the world, from the answer of `Page.createIsolatedWorld`.
fn context_of(result: &str) -> Option<u64> {
    serde_json::from_str::<Value>(result).ok()?.get("executionContextId")?.as_u64()
}

/// What a script threw, in words, from the answer of `Runtime.evaluate`: none for a script that ran to its end.
fn thrown_by(result: &str) -> Option<String> {
    let result: Value = serde_json::from_str(result).ok()?;
    let details = result.get("exceptionDetails")?;
    let words = details.pointer("/exception/description").and_then(Value::as_str).or_else(|| details.get("text").and_then(Value::as_str)).unwrap_or("it threw something that has no words");
    Some(words.lines().next().unwrap_or(words).to_string())
}

/// The page's web view as `Devtools`: its own calls of the protocol, and the receiver of its events. A handler that the system calls back only hands what it was told to the pick (`wire::tell`).
pub(super) struct Wv2 {
    view: ICoreWebView2,
    /// Where what a callback of this page has to say is put (`wire::tell`).
    events: Arc<Events>,
}

impl Wv2 {
    pub(super) fn new(view: ICoreWebView2, events: Arc<Events>) -> Wv2 {
        Wv2 { view, events }
    }
}

impl Devtools for Wv2 {
    fn call(&self, method: &str, parameters: &str, answer: Answer) -> Result<(), String> {
        let (method, parameters) = (HSTRING::from(method), HSTRING::from(parameters));
        let waiting = Rc::new(RefCell::new(Some(answer)));
        let events = self.events.clone();
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |outcome, result| {
            wire::tell(&events, || {
                let answer = waiting.borrow_mut().take()?;
                answer(outcome.map(|()| result).map_err(|why| runtime::words(&why)));
                None
            })
        }));
        // SAFETY: a call on an interface that is alive, from the thread that made it; the texts are NUL-ended and outlive the call, which copies them, and the handler is a live object that the call takes its own reference to.
        unsafe { self.view.CallDevToolsProtocolMethod(PCWSTR(method.as_ptr()), PCWSTR(parameters.as_ptr()), &handler) }.map_err(|why| format!("CallDevToolsProtocolMethod: {}", runtime::words(&why)))
    }

    fn listen(&self, event: &str, mut heard: Heard) -> Result<Stop, String> {
        let name = HSTRING::from(event);
        // SAFETY: as above; the name is NUL-ended and outlives the call, which copies it.
        let receiver = unsafe { self.view.GetDevToolsProtocolEventReceiver(PCWSTR(name.as_ptr())) }.map_err(|why| format!("GetDevToolsProtocolEventReceiver: {}", runtime::words(&why)))?;
        let events = self.events.clone();
        let handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_sender, arguments| {
            wire::tell(&events, || {
                let mut text = PWSTR::null();
                // SAFETY: the arguments are a live object of this event, and the call writes a text that is the caller's to free, which `take_pwstr` does.
                unsafe { arguments?.ParameterObjectAsJson(&mut text) }.ok()?;
                heard(&take_pwstr(text))
            })
        }));
        let mut token = 0_i64;
        // SAFETY: as above; the registration is written to a place that is this function's.
        unsafe { receiver.add_DevToolsProtocolEventReceived(&handler, &mut token) }.map_err(|why| format!("add_DevToolsProtocolEventReceived: {}", runtime::words(&why)))?;
        Ok(Box::new(move || {
            // SAFETY: a call on an interface that is alive, from the thread that made it; the registration is a number.
            if let Err(why) = unsafe { receiver.remove_DevToolsProtocolEventReceived(token) } {
                log::warn!("the pick's listening could not be let go of: {}", runtime::words(&why));
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::stand_in;
    use super::*;
    use futures::channel::mpsc::UnboundedReceiver;
    use std::cell::Cell;
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2CallDevToolsProtocolMethodCompletedHandler, ICoreWebView2DevToolsProtocolEventReceivedEventArgs};
    use windows::Win32::Foundation::{E_INVALIDARG, S_OK};
    use windows::core::w;

    /// What `Page.getFrameTree` answers (the parts that the pick reads).
    const FRAMES: &str = r#"{"frameTree":{"frame":{"id":"F1","loaderId":"L1","url":"data:text/html,x","mimeType":"text/html"},"childFrames":[{"frame":{"id":"F2","parentId":"F1"}}]}}"#;

    /// What `Runtime.evaluate` answers for a script that ran to its end.
    const RAN: &str = r#"{"result":{"type":"undefined"}}"#;

    /// What it answers for a script that threw.
    const THREW: &str = r#"{"result":{"type":"object","subtype":"error"},"exceptionDetails":{"exceptionId":1,"text":"Uncaught","exception":{"description":"ReferenceError: x is not defined\n    at <anonymous>:1:1"}}}"#;

    /// The page's web view as a test makes it: it writes every call that it is asked, keeps the answers for the test to give (the oldest call is answered first), and keeps what listens to the events.
    #[derive(Default)]
    struct Fake {
        calls: RefCell<Vec<(String, Value)>>,
        /// The calls that wait for their answer, the oldest first: the method of each, and where its answer goes.
        pending: RefCell<VecDeque<(String, Answer)>>,
        listening: RefCell<Vec<(String, Heard)>>,
        stopped: Cell<u32>,
        /// A method that is refused at once, and the words of the refusal.
        refusing: RefCell<Option<(String, String)>>,
        /// Whether the listening is refused.
        deaf: Cell<bool>,
        /// Whether the calls are answered inside the call (the system may do so), with this for the result of a method.
        inside: RefCell<Option<Inside>>,
    }

    /// What the result of a method is, for a web view that answers inside the call.
    type Inside = fn(&str) -> String;

    impl Devtools for Rc<Fake> {
        fn call(&self, method: &str, parameters: &str, answer: Answer) -> Result<(), String> {
            self.calls.borrow_mut().push((method.to_string(), serde_json::from_str(parameters).expect("the parameters of a call are JSON")));
            if let Some((_, why)) = self.refusing.borrow().clone().filter(|(refused, _)| refused == method) {
                return Err(why);
            }
            let inside = *self.inside.borrow();
            match inside {
                Some(result) => answer(Ok(result(method))),
                None => self.pending.borrow_mut().push_back((method.to_string(), answer)),
            }
            Ok(())
        }

        fn listen(&self, event: &str, heard: Heard) -> Result<Stop, String> {
            if self.deaf.get() {
                return Err("the web view has no receiver for it".to_string());
            }
            self.listening.borrow_mut().push((event.to_string(), heard));
            let me = self.clone();
            Ok(Box::new(move || me.stopped.set(me.stopped.get() + 1)))
        }
    }

    impl Fake {
        fn methods(&self) -> Vec<String> {
            self.calls.borrow().iter().map(|(method, _)| method.clone()).collect()
        }

        fn parameters(&self, n: usize) -> Value {
            self.calls.borrow()[n].1.clone()
        }

        /// The method of the call that is answered next, if one waits.
        fn next(&self) -> Option<String> {
            self.pending.borrow().front().map(|(method, _)| method.clone())
        }

        /// The oldest call that waits is answered with `result`.
        fn answer(&self, result: &str) {
            let (_, answer) = self.pending.borrow_mut().pop_front().expect("a call waits for its answer");
            answer(Ok(result.to_string()));
        }

        /// The oldest call that waits is answered with a failure.
        fn fail(&self, why: &str) {
            let (_, answer) = self.pending.borrow_mut().pop_front().expect("a call waits for its answer");
            answer(Err(why.to_string()));
        }

        fn waiting(&self) -> usize {
            self.pending.borrow().len()
        }

        /// A call of the function is heard, as the system tells it to the one who listens.
        fn hear(&self, parameters: &str) -> Option<Event> {
            let mut listening = self.listening.borrow_mut();
            let (_, heard) = listening.first_mut().expect("someone listens");
            heard(parameters)
        }
    }

    fn inside_answers(method: &str) -> String {
        match method {
            "Page.getFrameTree" => FRAMES.to_string(),
            "Page.createIsolatedWorld" => r#"{"executionContextId":7}"#.to_string(),
            "Runtime.evaluate" => RAN.to_string(),
            _ => "{}".to_string(),
        }
    }

    /// A pick of the page of tab 3 over a web view that a test holds.
    fn picking() -> (Rc<Fake>, Pick) {
        let fake = Rc::new(Fake::default());
        let pick = Pick::new(3, Box::new(fake.clone()));
        (fake, pick)
    }

    /// The calls that make the world and run the script in it are answered, one after the other, until nothing waits: the world's context is `context`.
    fn answer_the_chain(fake: &Fake, context: u64) {
        while let Some(method) = fake.next() {
            fake.answer(&match method.as_str() {
                "Page.createIsolatedWorld" => format!(r#"{{"executionContextId":{context}}}"#),
                other => inside_answers(other),
            });
        }
    }

    /// What the function of the world says, as the event of the protocol carries it.
    fn called(payload: &str, context: u64) -> String {
        json!({"name": "cursioPick", "payload": payload, "executionContextId": context}).to_string()
    }

    fn script(tab: TabId, json: &str) -> Option<Event> {
        Some(Event::Script { tab, json: json.to_string() })
    }

    /// The calls of the protocol that a script is run by, in the order that they are made.
    const CHAIN: [&str; 4] = ["Page.getFrameTree", "Page.createIsolatedWorld", "Runtime.addBinding", "Runtime.evaluate"];

    /// The parameters of the call that runs `expression` in the world whose context is `context`.
    fn evaluating(expression: &str, context: u64) -> Value {
        json!({"expression": expression, "contextId": context, "returnByValue": true, "silent": true})
    }

    /// The scripts that were run in a world, in the order that they were run.
    fn evaluated(fake: &Fake) -> Vec<Value> {
        fake.calls.borrow().iter().filter(|(method, _)| method == "Runtime.evaluate").map(|(_, parameters)| parameters["expression"].clone()).collect()
    }

    #[test]
    fn a_script_runs_in_a_world_of_its_own_by_these_calls_in_this_order_and_by_no_others() {
        let (fake, pick) = picking();
        pick.run("SCRIPT");
        assert_eq!(fake.methods(), [CHAIN[0]], "the frame is asked for first, and nothing else is asked until that is answered");
        fake.answer(FRAMES);
        assert_eq!(fake.methods(), CHAIN[..2]);
        fake.answer(r#"{"executionContextId":7}"#);
        assert_eq!(fake.methods(), CHAIN[..3]);
        fake.answer("{}");
        assert_eq!(fake.methods(), CHAIN);
        assert_eq!(fake.parameters(1), json!({"frameId": "F1", "worldName": "cursio-pick"}), "the world is made for the main frame, not the child's");
        assert_eq!(fake.parameters(2), json!({"name": "cursioPick", "executionContextId": 7}), "the function is for the context of the world and for no other: not by a world's name, which reaches no world that is made after");
        assert_eq!(fake.parameters(3), evaluating("SCRIPT", 7), "the script runs in the context of the world, never in the page's own, and what it comes to is not kept");
        fake.answer(RAN);
        assert_eq!(fake.waiting(), 0);
        assert_eq!(fake.methods().len(), 4, "nothing more is asked once the script has run");
        let protocol_for_the_page_itself = ["Runtime.enable", "Page.enable", "Page.addScriptToEvaluateOnNewDocument"];
        assert!(fake.methods().iter().all(|method| !protocol_for_the_page_itself.contains(&method.as_str())), "the page is not told that a tool is looking at it");
    }

    #[test]
    fn the_world_is_made_and_given_the_function_again_for_each_script_so_that_a_new_document_has_its_own() {
        let (fake, pick) = picking();
        pick.run("FIRST");
        answer_the_chain(&fake, 7);
        pick.run("SECOND");
        assert_eq!(fake.methods()[4..], [CHAIN[0]], "the world is asked for again, whatever it was");
        answer_the_chain(&fake, 9);
        assert_eq!(fake.methods()[4..], CHAIN, "and made, and given the function, and the script run in it, as for the first");
        assert_eq!(fake.parameters(6), json!({"name": "cursioPick", "executionContextId": 9}), "the function goes to the context of the new world, not the old one's");
        assert_eq!(fake.parameters(7), evaluating("SECOND", 9), "the second script runs in the world that was made for it, not in the first one's");
        assert_eq!(fake.listening.borrow().len(), 1, "the events are listened to once for the page");
        assert_eq!(fake.listening.borrow()[0].0, "Runtime.bindingCalled");
    }

    #[test]
    fn scripts_that_are_asked_while_one_is_on_its_way_wait_for_it_and_run_in_the_order_that_they_were_asked() {
        let (fake, pick) = picking();
        for name in ["A", "B", "C"] {
            pick.run(name);
        }
        assert_eq!(fake.waiting(), 1, "one chain is on its way, and the others wait for its end");
        answer_the_chain(&fake, 7);
        assert_eq!(evaluated(&fake), [json!("A"), json!("B"), json!("C")]);
        let methods = fake.methods();
        let first_evaluate = methods.iter().position(|method| method == "Runtime.evaluate").expect("a script ran");
        assert_eq!(methods[first_evaluate + 1], "Page.getFrameTree", "the second script's chain begins after the first one's script has run");
    }

    #[test]
    fn what_the_world_says_is_heard_with_the_tab_it_came_from_and_only_from_the_world_that_was_made_last() {
        let (fake, pick) = picking();
        pick.run("FIRST");
        assert_eq!(fake.hear(&called("{\"k\":\"pick\"}", 7)), None, "no world is made yet, and nothing can be heard from one");
        answer_the_chain(&fake, 7);
        assert_eq!(fake.hear(&called("{\"k\":\"pick\"}", 7)), script(3, "{\"k\":\"pick\"}"), "the string of the call, as it was said, and the tab");
        assert_eq!(fake.hear(&called("{\"k\":\"pick\"}", 6)), None, "the page's own world, or another one, is not the world of the pick");
        assert_eq!(fake.hear(&called("{\"k\":\"pick\"}", 8)), None);
        pick.run("SECOND");
        answer_the_chain(&fake, 9);
        assert_eq!(fake.hear(&called("{\"k\":\"end\"}", 9)), script(3, "{\"k\":\"end\"}"), "the world of the new document is the one that is heard");
        assert_eq!(fake.hear(&called("{\"k\":\"end\"}", 7)), None, "and the world of the old document is gone");
    }

    #[test]
    fn a_call_that_is_not_the_function_s_own_or_not_a_string_or_too_heavy_is_nothing() {
        let (fake, pick) = picking();
        pick.run("S");
        answer_the_chain(&fake, 7);
        for (words, parameters) in [
            ("another function", json!({"name": "somethingElse", "payload": "x", "executionContextId": 7}).to_string()),
            ("no name", json!({"payload": "x", "executionContextId": 7}).to_string()),
            ("no context", json!({"name": "cursioPick", "payload": "x"}).to_string()),
            ("a context that is no number", json!({"name": "cursioPick", "payload": "x", "executionContextId": "7"}).to_string()),
            ("no payload", json!({"name": "cursioPick", "executionContextId": 7}).to_string()),
            ("a payload that is a number", json!({"name": "cursioPick", "payload": 5, "executionContextId": 7}).to_string()),
            ("a payload that is an object", json!({"name": "cursioPick", "payload": {"k": "pick"}, "executionContextId": 7}).to_string()),
            ("no JSON", "not json".to_string()),
            ("a list", "[]".to_string()),
            ("more than any event may weigh", called(&"a".repeat(MOST_EVENT_BYTES), 7)),
        ] {
            assert_eq!(fake.hear(&parameters), None, "{words}");
        }
        assert_eq!(fake.hear(&called("fine", 7)), script(3, "fine"), "and what is the function's own is heard still");
    }

    #[test]
    fn the_listening_stops_when_the_page_is_let_go_of_once_and_nothing_is_run_or_heard_after_it() {
        let (fake, pick) = picking();
        pick.run("S");
        answer_the_chain(&fake, 7);
        pick.run("QUEUED");
        pick.run("QUEUED TOO");
        assert_eq!(fake.stopped.get(), 0);
        pick.close();
        assert_eq!(fake.stopped.get(), 1);
        pick.close();
        assert_eq!(fake.stopped.get(), 1, "said twice, it is done once");
        assert!(pick.shared.state.borrow().waiting.is_empty(), "what waited for its turn is let go of with the page");
        let asked = fake.methods().len();
        // The answer that comes is one that the chain would go on with (a frame is named): it goes no further.
        fake.answer(FRAMES);
        pick.run("AFTER");
        assert_eq!(fake.methods().len(), asked, "the answer that comes is nobody's, and nothing is asked of a page that is gone");
        assert!(pick.shared.state.borrow().waiting.is_empty(), "and nothing is kept for it");
        assert_eq!(fake.hear(&called("late", 7)), None, "a call of the function that comes after is not heard");
    }

    #[test]
    fn an_answer_that_comes_to_a_page_that_is_dropped_is_no_trouble_and_what_the_page_held_is_let_go_of() {
        let (fake, pick) = picking();
        pick.run("S");
        assert!(Rc::strong_count(&fake) > 1, "the pick holds the web view");
        let (_, kept) = fake.pending.borrow_mut().pop_front().expect("the first call waits");
        drop(pick);
        assert_eq!(Rc::strong_count(&fake), 1, "a callback holds the pick weakly, so that it is freed with its page whatever the system still holds");
        kept(Ok(FRAMES.to_string()));
        assert_eq!(fake.methods(), [CHAIN[0]], "and the answer that comes after asks for nothing");
    }

    #[test]
    fn a_script_whose_call_fails_or_answers_nothing_usable_is_dropped_and_the_next_goes() {
        // How the chain of the first script is spoiled: how many of its calls are answered well, and how the next one is answered.
        type Spoil = fn(&Fake);
        let ways: [(&str, usize, Spoil); 6] = [
            ("the frame call fails", 0, |fake| fake.fail("no such page")),
            ("no frame is named", 0, |fake| fake.answer(r#"{"frameTree":{}}"#)),
            ("the world cannot be made", 1, |fake| fake.fail("No frame for given id found")),
            ("no context is named", 1, |fake| fake.answer("{}")),
            ("the function is refused", 2, |fake| fake.fail("Cannot find context with specified id")),
            ("the script throws", 3, |fake| fake.answer(THREW)),
        ];
        for (words, answered_well, spoil) in ways {
            let (fake, pick) = picking();
            pick.run("BAD");
            pick.run("GOOD");
            for _ in 0..answered_well {
                let method = fake.next().expect("a call waits");
                fake.answer(&inside_answers(&method));
            }
            let before = fake.methods().len();
            spoil(&fake);
            assert_eq!(fake.methods()[before..], [CHAIN[0]], "{words}: the second script begins at once, with its own first call");
            answer_the_chain(&fake, 7);
            assert_eq!(evaluated(&fake).last(), Some(&json!("GOOD")), "{words}: the second script runs");
            assert_eq!(fake.waiting(), 0, "{words}");
        }
    }

    #[test]
    fn a_call_that_the_web_view_refuses_at_once_is_the_end_of_that_chain_and_the_next_goes() {
        for (at, refused) in CHAIN.into_iter().enumerate() {
            let (fake, pick) = picking();
            *fake.refusing.borrow_mut() = Some((refused.to_string(), "refused at once".to_string()));
            pick.run("A");
            pick.run("B");
            answer_the_chain(&fake, 7);
            let expected: Vec<&str> = CHAIN[..=at].iter().chain(CHAIN[..=at].iter()).copied().collect();
            assert_eq!(fake.methods(), expected, "{refused}: A was dropped where it was refused, B began again from the start, and nobody waits for an answer that no call will bring");
            assert_eq!(fake.waiting(), 0, "{refused}");
            *fake.refusing.borrow_mut() = None;
            pick.run("C");
            answer_the_chain(&fake, 7);
            assert_eq!(evaluated(&fake).last(), Some(&json!("C")), "{refused}: a page that refused once is not given up on");
        }
    }

    #[test]
    fn a_listening_that_the_web_view_refuses_drops_the_script_and_is_asked_for_again_by_the_next() {
        let (fake, pick) = picking();
        fake.deaf.set(true);
        pick.run("A");
        assert!(fake.methods().is_empty(), "no call is made for a script that could not be heard from");
        fake.deaf.set(false);
        pick.run("B");
        answer_the_chain(&fake, 7);
        assert_eq!(fake.listening.borrow().len(), 1);
        assert_eq!(fake.parameters(fake.methods().len() - 1), evaluating("B", 7));
    }

    #[test]
    fn answers_that_come_inside_the_calls_are_no_trouble_and_every_script_runs_in_order() {
        let (fake, pick) = picking();
        *fake.inside.borrow_mut() = Some(inside_answers);
        for name in ["A", "B", "C"] {
            pick.run(name);
        }
        assert_eq!(evaluated(&fake), [json!("A"), json!("B"), json!("C")]);
        assert_eq!(fake.hear(&called("{}", 7)), script(3, "{}"), "and the world is heard");
    }

    #[test]
    fn no_more_than_the_most_waits_for_a_page_that_does_not_answer() {
        let (fake, pick) = picking();
        for n in 0..(MOST_WAITING + 6) {
            pick.run(&format!("S{n}"));
        }
        answer_the_chain(&fake, 7);
        let ran = evaluated(&fake);
        assert_eq!(ran.len(), MOST_WAITING + 1, "the one that was on its way and the most that may wait");
        assert_eq!(ran.first(), Some(&json!("S0")));
        assert_eq!(ran.last(), Some(&json!(format!("S{MOST_WAITING}"))), "the ones that came after are the ones that are dropped");
    }

    #[test]
    fn what_the_protocol_answers_is_read_where_it_says_so_and_nowhere_else() {
        assert_eq!(frame_of(FRAMES), Some("F1".to_string()));
        assert_eq!(frame_of(r#"{"frameTree":{"frame":{"id":""}}}"#), None);
        assert_eq!(frame_of(r#"{"frameTree":{"frame":{"id":5}}}"#), None);
        assert_eq!(frame_of("{}"), None);
        assert_eq!(frame_of("nonsense"), None);
        assert_eq!(context_of(r#"{"executionContextId":12}"#), Some(12));
        assert_eq!(context_of(r#"{"executionContextId":"12"}"#), None);
        assert_eq!(context_of(r#"{"executionContextId":-1}"#), None);
        assert_eq!(context_of("{}"), None);
        assert_eq!(thrown_by(RAN), None);
        assert_eq!(thrown_by("nonsense"), None, "an answer that is no JSON is no news of a throw");
        let thrown = r#"{"result":{"type":"object"},"exceptionDetails":{"text":"Uncaught","exception":{"description":"TypeError: a is not a function\n    at <anonymous>:1:5"}}}"#;
        assert_eq!(thrown_by(thrown), Some("TypeError: a is not a function".to_string()), "the first line of what it threw");
        assert_eq!(thrown_by(r#"{"exceptionDetails":{"text":"Uncaught"}}"#), Some("Uncaught".to_string()));
        assert_eq!(thrown_by(r#"{"exceptionDetails":{}}"#), Some("it threw something that has no words".to_string()));
    }

    #[test]
    fn the_function_is_named_as_the_script_calls_it() {
        assert_eq!(BINDING, "cursioPick");
        assert_eq!(WORLD, "cursio-pick");
    }

    // What `Wv2` does with the web view's own objects, which are stand-ins that are made by hand (`stand_in`): the calls that it makes, the handlers that it gives, and how it reads what they are told.

    /// The adapter on a web view that is a stand-in, what that was asked, and the queue that the adapter's handlers put what they say in (with the wakes of it, which are kept so that the queue stays open).
    struct Rig {
        wv2: Wv2,
        seen: Rc<stand_in::Traced>,
        events: Arc<Events>,
        _woken: UnboundedReceiver<()>,
    }

    fn rig() -> Rig {
        let (view, seen) = stand_in::devtools();
        let (events, woken) = stand_in::listening();
        Rig { wv2: Wv2::new(view, events.clone()), seen, events, _woken: woken }
    }

    /// What a call was answered with, in order.
    type Told = Rc<RefCell<Vec<Result<String, String>>>>;

    fn telling(told: &Told) -> Answer {
        let put = told.clone();
        Box::new(move |outcome| put.borrow_mut().push(outcome))
    }

    /// The handler that the web view was given for the call that it took `n`th: what it is told is how the web view answers.
    fn handler_of(rig: &Rig, n: usize) -> ICoreWebView2CallDevToolsProtocolMethodCompletedHandler {
        rig.seen.calls.borrow()[n].2.clone()
    }

    #[test]
    fn a_call_reaches_the_web_view_with_its_method_and_parameters_and_what_the_web_view_answers_is_told_once() {
        let rig = rig();
        let told = Told::default();
        rig.wv2.call("Page.getFrameTree", r#"{"a":1}"#, telling(&told)).expect("the web view took the call");
        let (method, parameters) = {
            let calls = rig.seen.calls.borrow();
            assert_eq!(calls.len(), 1);
            (calls[0].0.clone(), calls[0].1.clone())
        };
        assert_eq!((method.as_str(), parameters.as_str()), ("Page.getFrameTree", r#"{"a":1}"#));
        assert!(told.borrow().is_empty(), "the answer is for later");
        let handler = handler_of(&rig, 0);
        // SAFETY: a call on a handler that is alive, with a text that is NUL-ended.
        unsafe { handler.Invoke(S_OK, w!(r#"{"frameTree":{}}"#)) }.expect("the handler took the answer");
        assert_eq!(*told.borrow(), [Ok(r#"{"frameTree":{}}"#.to_string())]);
        // SAFETY: as above.
        unsafe { handler.Invoke(S_OK, w!("{}")) }.expect("a second answer is taken, and goes nowhere");
        assert_eq!(told.borrow().len(), 1, "an answer is told once");
        assert!(rig.events.take().is_empty(), "an answer is no event of the window");
    }

    #[test]
    fn a_call_that_ends_in_a_failure_is_told_as_its_words_and_one_that_the_web_view_refuses_is_refused_at_once() {
        let rig = rig();
        let told = Told::default();
        rig.wv2.call("Runtime.evaluate", "{}", telling(&told)).expect("the web view took the call");
        // SAFETY: a call on a handler that is alive, with a text that is NUL-ended.
        unsafe { handler_of(&rig, 0).Invoke(E_INVALIDARG, w!("")) }.expect("the handler took the answer");
        let told_now = told.borrow().clone();
        assert!(matches!(told_now.as_slice(), [Err(words)] if words.contains("0x80070057")), "the words of a failure carry its number: {told_now:?}");
        rig.seen.refuses_calls.set(true);
        let refused = rig.wv2.call("Page.getFrameTree", "{}", Box::new(|_| panic!("a call that was refused is not answered")));
        assert!(matches!(&refused, Err(why) if why.starts_with("CallDevToolsProtocolMethod: ")), "{refused:?}");
        assert_eq!(rig.seen.calls.borrow().len(), 1, "the web view kept nothing of it");
    }

    #[test]
    fn what_is_listened_to_is_asked_of_the_web_view_by_its_name_and_each_event_is_heard_by_its_parameters_until_the_listening_is_stopped() {
        let rig = rig();
        let heard: Rc<RefCell<Vec<String>>> = Rc::default();
        let put = heard.clone();
        let listened = rig.wv2.listen(
            "Runtime.bindingCalled",
            Box::new(move |parameters| {
                put.borrow_mut().push(parameters.to_string());
                script(5, parameters)
            }),
        );
        let Ok(stop) = listened else { panic!("the web view gave a receiver and took the handler") };
        assert_eq!(*rig.seen.receivers.borrow(), ["Runtime.bindingCalled"]);
        let (registration, handler) = rig.seen.added.borrow()[0].clone();
        assert_eq!(registration, stand_in::FIRST_REGISTRATION);
        let event = r#"{"name":"cursioPick","payload":"x"}"#;
        let arguments = stand_in::event_arguments(event);
        // SAFETY: a call on a handler and on arguments that are alive, as the system makes it.
        unsafe { handler.Invoke(None::<&ICoreWebView2>, &arguments) }.expect("the handler took the event");
        assert_eq!(*heard.borrow(), [event]);
        assert_eq!(rig.events.take(), [Event::Script { tab: 5, json: event.to_string() }], "what the one that listens answers is what the window is told");
        // SAFETY: as above; an event that carries nothing.
        unsafe { handler.Invoke(None::<&ICoreWebView2>, None::<&ICoreWebView2DevToolsProtocolEventReceivedEventArgs>) }.expect("an event with no arguments is no trouble");
        assert_eq!(heard.borrow().len(), 1, "an event that carries nothing is no event");
        assert!(rig.events.take().is_empty());
        assert!(rig.seen.taken_back.borrow().is_empty(), "the listening goes on until it is stopped");
        stop();
        assert_eq!(*rig.seen.taken_back.borrow(), [registration]);
        assert!(rig.seen.added.borrow().is_empty(), "the web view let the handler go");
    }

    #[test]
    fn a_web_view_that_refuses_the_receiver_or_the_handler_is_a_listening_that_failed_in_the_words_of_what_it_refused() {
        let rig = rig();
        rig.seen.refuses_receivers.set(true);
        let Err(why) = rig.wv2.listen("Runtime.bindingCalled", Box::new(|_| None)) else { panic!("the web view refused the receiver") };
        assert!(why.starts_with("GetDevToolsProtocolEventReceiver: "), "{why}");
        rig.seen.refuses_receivers.set(false);
        rig.seen.refuses_handlers.set(true);
        let Err(why) = rig.wv2.listen("Runtime.bindingCalled", Box::new(|_| None)) else { panic!("the web view refused the handler") };
        assert!(why.starts_with("add_DevToolsProtocolEventReceived: "), "{why}");
        assert!(rig.seen.added.borrow().is_empty());
    }

    #[test]
    fn the_pick_over_the_web_views_own_objects_runs_a_script_in_its_world_and_hears_that_world_only_until_it_is_closed() {
        let rig = rig();
        let pick = Pick::new(3, Box::new(rig.wv2));
        let methods = || -> Vec<String> { rig.seen.calls.borrow().iter().map(|(method, _, _)| method.clone()).collect() };
        let answer = |n: usize, result: &str| {
            let handler = rig.seen.calls.borrow()[n].2.clone();
            let result = HSTRING::from(result);
            // SAFETY: a call on a handler that is alive, with a text that is NUL-ended and that outlives the call.
            unsafe { handler.Invoke(S_OK, PCWSTR(result.as_ptr())) }.expect("the handler took the answer");
        };
        pick.run("SCRIPT");
        assert_eq!(methods(), [CHAIN[0]]);
        answer(0, FRAMES);
        assert_eq!(methods(), CHAIN[..2]);
        answer(1, r#"{"executionContextId":7}"#);
        assert_eq!(methods(), CHAIN[..3]);
        answer(2, "{}");
        assert_eq!(methods(), CHAIN);
        let run = serde_json::from_str::<Value>(&rig.seen.calls.borrow()[3].1).expect("the parameters of a call are JSON");
        assert_eq!(run, evaluating("SCRIPT", 7), "the script runs in the context of the world, as the web view was told");
        answer(3, RAN);
        assert_eq!(methods().len(), 4, "nothing more is asked once the script has run");
        assert_eq!(*rig.seen.receivers.borrow(), [CALLED], "the function's calls are listened to, once");
        let handler = rig.seen.added.borrow()[0].1.clone();
        let say = |parameters: &str| {
            let arguments = stand_in::event_arguments(parameters);
            // SAFETY: a call on a handler and on arguments that are alive, as the system makes it.
            unsafe { handler.Invoke(None::<&ICoreWebView2>, &arguments) }.expect("the handler took the event");
        };
        say(&called(r#"{"k":"pick"}"#, 9));
        assert!(rig.events.take().is_empty(), "a call from a context that is not the world's is nothing");
        say(&called(r#"{"k":"pick"}"#, 7));
        assert_eq!(rig.events.take(), [Event::Script { tab: 3, json: r#"{"k":"pick"}"#.to_string() }], "a call from the world is said to the window with the tab of the page");
        pick.close();
        assert_eq!(*rig.seen.taken_back.borrow(), [stand_in::FIRST_REGISTRATION], "the listening is let go of with the page");
        say(&called(r#"{"k":"pick"}"#, 7));
        assert!(rig.events.take().is_empty(), "nothing is heard after the close, even by a handler that the system still holds");
    }
}
