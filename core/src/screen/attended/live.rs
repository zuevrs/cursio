//! The host's one assembly of attended window control: the controller, the agent's door and the platform's backend, joined, and the flows that the Threads' lives
//! and the person's presses need of them.
//!
//! Nothing is open until the host opens it, and it opens only for what the person did and what was checked: their own switch (`Consent`), a policy that guards what
//! is done to a window, and the guard of Cursio's own window, which has to say that it knows Cursio's own window before anything else is built. A host that has none of
//! these gets a refusal and nothing is installed, so everything stays closed. The agent's adapter and the platform's adapter are reached through two small traits
//! (`AgentPort`, `Platform`), so that this holds no other module's types and is tested whole with stand-ins that touch no window.
//!
//! The order of things that the pieces cannot do for themselves is kept here, and nowhere else:
//! - a yes is a pick, then a lease, then the platform armed with the lease's id: the controller looks at the window before it lends it, and the platform looks only
//!   at a lease that is armed, which needs the controller's id (`share_chosen`); the agent that is at the Thread is seated at the Mac's link with the pick, and for no other
//!   Thread and no other agent (`Mac::seat`), and is let go of with it;
//! - a whole screen is lent only after the person was shown a picture of it and said yes to that picture, and the yes is made to the platform once the lease is armed, for that
//!   Thread, that lease and that agent and no other (`share_display`, `Platform::confirm_screen`); the picture is the station's (`Platform::peek_display`), made before anything is lent,
//!   and whatever takes the lease back takes the yes back with it (`Platform::withdraw_screen`);
//! - the platform's word that the person's hands or another window took the lease back goes into the controller as a signal (`poll`), and the controller's word
//!   that it holds back or lets go goes to the platform as a call, so that neither believes the lease is live when the other does not; a lease that the platform
//!   holds back for a pause that was asked of the lease it took the place of is held back by the controller too, as the person's own, when it is made (`share_chosen`) or when
//!   it is seen (`poll`); what the person does between the pick of a window and the arm of its lease is the platform's to keep (it arms the lease held back, or does not arm it if
//!   the person took the control back), and what was done before the pick, and the go on that was said to the lease before, are not carried to the one that takes its place;
//! - the person's go-on, by the strip's button (`go_on`) or by a word that the voice or the keyboard gave the controller, lets one resume through the platform as the controller
//!   asks for it (`open`), and a stop lets go of the platform at once, before the controller tells it (`take_back`);
//! - the platform's word that the window of a lease was seen elsewhere since a point was made goes to whoever asked to be told (`on_mark_left_behind`), for the Thread that holds that lease and for no other
//!   (`poll`): the controller is told nothing of a place, and the strip takes off the ring that it drew from the mark that was left behind;
//! - the place of the window of a lease that the tick finds other than it was last seen, whoever moved it, goes the same way (`on_window_moved`, `window_place_of`): the strip takes off what it drew for the place
//!   the window had and leaves what was drawn for the place it has, and the pause, the question and the lease are not touched;
//! - a Thread's tool is offered only where the Thread is bound and the lease's own facts are put into every call (`call`): the agent says what to do and never which
//!   Thread, lease, window or generation it is; a command that the person gave in words for one named button is pressed under the one yes that it was heard under and under no other
//!   (`press_named`), the same way an agent's named press is, and is refused where that yes is not the one that stands.
//!
//! Some of these wait for a request that is being served on the platform (`share_chosen`, `take_back`, `thread_ended`, `go_on`, and `poll` when it ends or holds a lease): a host calls
//! them off its interface thread.
//!
//! What a host still joins, so that nothing here runs until it does: the platform and the agent's adapter of the system it runs on; `open` once the setting is read and a policy
//! that was checked is at hand; `thread_began` and `thread_ended` as Threads come and go; `share_chosen`, `take_back` and `go_on` from the person's presses and `poll` from a tick; the
//! mark over the element that is meant, which the platform draws from its own word of where it is; and the tool, listed with `tool` for a Thread that is offered it (`offers`) and answered with `call`.
//! Once it is open, `live()` hands it to code that has no handle of its own.
//!
//! What the person's presses on the Thread's strip are here: a yes to a look is `share_chosen` with `Authority::View`; the right to work the same window is `share_chosen` again with
//! `Authority::Do` (a second yes of a Thread ends its first lease before another window is bound); Pause is `hold`, the person's own word, which only the person lets go
//! on from; Resume is `go_on`; Stop is `take_back`; an answer to a question that the controller put is `controller().approve` or
//! `decline`, with the id of the approval. A window is lent as the person chose it, by its number and its app, so that another window that has come to have the number is not lent in its
//! place; a window that is gone, has lost Accessibility, or whose number is another process's, is over at the next tick (`poll`), and is not lent again until the person chooses and says yes again. A whole
//! screen is lent by `share_display`, for the picture that the person was shown of it, to be looked at and never worked, and is over when the platform says it is not the one that was
//! picked (`poll`). What the strip shows comes from the controller's events (`subscribe`): `Lent`
//! begins a share, `Held` and `Resumed` hold it back and let it go on, `Pointed` and `Worked` mark an element, `Approval` asks and `Approved`, `Declined` or `Withdrawn`
//! closes the question, and `Ended` ends it (an end by `Replaced` is followed at once by the `Lent` that replaced it). `close` is the person's switch turned off again.

use super::{Adapter, Asker, Authority, Caller, Code, Controller, Door, Grant, Mac, Op, Picked, Rect, Refusal, Scope, Signal, install, uninstall};
use crate::screen::{Program, attended_ui as ui};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long after a step that was done the window is looked at again for what the step came to: a window takes a moment to show what a press did. It is long enough for a press
/// that opens a menu or closes a sheet and short enough to go unnoticed in a run of steps; it is a guess that was not tuned against a real window. Tests do not wait.
const LOOK_AFTER_MS: u64 = 350;

/// The person's own switch for window control. It exists only where they switched it on.
#[derive(Clone, Copy, Debug)]
pub struct Consent(());

impl Consent {
    /// A setting that is on gives consent; one that is off, or was never read, gives none.
    pub fn when(switched_on: bool) -> Option<Consent> {
        switched_on.then_some(Consent(()))
    }
}

/// Where the platform says the lease stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Idle,
    Running,
    Paused(PausedBy),
    Revoked,
    /// Taken back by the person pressing Escape twice, which the platform counted itself, and not by the stop button: the lease is just as gone, and it is told as what it was.
    Escaped,
}

/// Who held the platform's lease back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PausedBy {
    /// The agent or the host asked for it: a question for the person, for one.
    Asked,
    /// The person used the mouse or the keyboard.
    Manual,
    /// The window is no longer in front.
    Focus,
}

/// A picture of a whole screen that the person is shown before they are asked whether to show it, made for them alone: nothing of it goes to an agent, and the platform keeps nothing of it
/// but the word that names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peek {
    /// The word for this very picture: the person's yes names it, so that it is a yes to what they were shown and to nothing else.
    pub id: String,
    pub width: u32,
    pub height: u32,
    /// The bytes of a PNG.
    pub png: Vec<u8>,
}

/// The platform's adapter as the host drives it: its door, and the host's side of it that nothing in a request can reach.
pub trait Platform: Send + Sync {
    /// A Windows pattern action outside the outline relay's press dialect.
    fn windows_action(&self, _call: &Value) -> Option<Value> {
        None
    }

    /// The adapter's door: one request of boundary version 1 in, one answer out.
    fn call(&self, request: &Value) -> Value;

    /// Binds the window that the person picked, by the system's number for it, and says what it is.
    fn pick(&self, window: u32) -> Result<Picked, String>;

    /// The person pressed the window numbered `window` in the list of what to show, and nothing is lent yet: a platform that can tell who a window is (its number, the process behind it and when
    /// that process began) keeps who it is now, so that `pick` after the person's yes refuses a window that has the number and is not that one. `listed` is the program that the list showed behind
    /// the window, with when it began, as the list noted them when it was made, where the host has it: a window whose program is another by now, even one that has come to have the same number, is not
    /// the one that the list showed. It is called as the person presses, on the interface thread, so it never waits for a request that is being served. A platform that cannot tell leaves `pick` to what
    /// it checks itself.
    fn window_chosen(&self, _window: u32, _listed: Option<Program>) {}

    /// Revalidate a live ticket whose original picker list may have aged out.
    fn renew_choice(&self, _window: u32, _token: &str) {}

    /// The person's yes, for this lease and this window: nothing is served before it, and only a lease that was told it may act acts.
    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String>;

    /// The end of the lease, whatever is being served.
    fn disarm(&self);

    /// The lease is let go of because the yes that is to take its place is being made: `disarm`, except that a platform that listens for the person's hands may go on listening until the lease that
    /// the yes makes is armed, so that what the person does in between is heard and not lost with the listening. A yes that does not come to be ends the lease that stood and, with it, any listening
    /// that was kept, as `disarm` does; a platform that has nothing to keep lets go as it does there.
    fn disarm_to_replace(&self) {
        self.disarm();
    }

    /// The person takes the lease back for good. It never waits.
    fn revoke(&self);

    /// The person said go on after a pause, by the button or by a word: one resume goes through. It is called just before the resume that the controller asks for.
    fn allow_resume(&self);

    /// The person pressed for the app of the window that is lent to come in front, and no other app is asked for anything: the window can be worked only while its app has the keyboard, and a person who
    /// talks to the agent in Cursio has not given it. Nothing is pressed, typed or moved for it, the lease stands as it was (a pause is left only by `allow_resume`), and the platform's own check of who
    /// has the keyboard stays what it is. It waits for a request that is being served, so it is called off the interface thread. A platform that cannot refuses.
    fn bring_forward(&self) -> Result<(), String> {
        Err("this computer cannot bring a window in front".to_string())
    }

    /// Whether the app of the window that is lent has the keyboard now: false where another app has it (a third app, or Cursio itself), true where the lent app does, and none where there is no lease of a
    /// window to ask about or the platform cannot say, which is no answer and ends nothing. It is what ends a hand-over (`Live::poll`). It never waits for a request that is being served: it is asked
    /// again at the next tick. A platform that cannot say says none.
    fn lent_app_in_front(&self) -> Option<bool> {
        None
    }

    fn standing(&self) -> Standing;

    /// The screens that can be lent to be looked at, each by the system's number for it and a name for the person to tell them by, the main one first. A platform that lends none
    /// says none, and the person is offered no screen. It is asked when a list opens and never waits for a request that is being served.
    fn displays(&self) -> Vec<(u32, String)> {
        Vec::new()
    }

    /// Binds the screen that the person picked, by the system's number for it, and says what it is. A screen is lent to be looked at and nothing more: a platform that lends none refuses.
    fn pick_display(&self, _display: u32) -> Result<Picked, String> {
        Err("this computer does not lend a screen".to_string())
    }

    /// Why the screen that is lent is not the one that was picked any more (it was unplugged, the screens were set up another way, or the system no longer lets it be recorded), or none
    /// while it is, and for a lease that is not of a screen. It never waits for a request that is being served: it is asked again at the next tick.
    fn display_lost(&self) -> Option<String> {
        None
    }

    /// Why a window that is lent cannot be read or worked any more (the system took back the leave that every look and every press of another app's window goes through), or none while
    /// it can, and for a lease that is not of a window. It never waits for a request that is being served: it is asked again at the next tick.
    fn access_lost(&self) -> Option<String> {
        None
    }

    /// Why the window that is lent is not the window that was picked any more (its number is another process's now, or it has been off the screen for longer than a moment), or none while it is,
    /// and for a lease that is not of a window. What the window is titled now is no word of this: a title changes while a person works. It never waits for a request that is being served: it
    /// is asked again at the next tick.
    fn window_lost(&self) -> Option<String> {
        None
    }

    /// The lease whose mark of a point, drawn over its window, was left behind because the window was seen at another place or size than it stood at when the point was made, and where the mark
    /// was as the point told it: the element is not under it any more. It is told again until it is taken in (`mark_left_taken`), and it is none while no mark was left behind, for a platform that
    /// draws none, and for a lease that is not of a window. It never waits for a request that is being served: it is asked again at the next tick.
    fn mark_left_behind(&self) -> Option<(String, Rect)> {
        None
    }

    /// The word of `mark_left_behind` is taken in for `lease`, and is not told again; it says whether this call took it. A word that is another lease's is left as it is, and so is one that a
    /// point made since has taken away already or that could not be reached just now (a request is being served): the one that did not take it tells nothing, and is asked again at the next tick.
    fn mark_left_taken(&self, _lease: &str) -> bool {
        false
    }

    /// Where the window numbered `window` is on the screen now, in the points of the screens taken as one with y going down: what the person's screen places what the agent points at in the picture it was
    /// handed by, so that nothing is drawn over a picture that the platform cannot say is of that place. A platform that cannot say, and a window that is not on the screen, say none. It never waits for
    /// a request that is being served. It is asked of a window that is lent and not before: once the person's yes is taken and the platform is armed for it (`Live::lend`), never of one that is only picked.
    fn window_place(&self, _window: u32) -> Option<Rect> {
        None
    }

    /// A picture of the screen numbered `display`, for the person alone, once they have been warned that everything on the screen goes to the agent (`warned`): what they are shown before
    /// they are asked whether to show it. Nothing in a request does this and no agent is given the picture. A platform that lends no screen refuses. It waits for a request that is being
    /// served, so it is called off the interface thread.
    fn peek_display(&self, _display: u32, _warned: bool) -> Result<Peek, String> {
        Err("this computer does not lend a screen".to_string())
    }

    /// The person's yes to showing the screen that `peek` is the picture of to `recipient`, in `thread`, under the lease that was armed for it: a look at a screen is served only after it,
    /// and only for that lease, that Thread and that agent. `recipient` is the agent's key, as the Mac's link was told it. It waits for a request that is being served.
    fn confirm_screen(&self, _peek: &str, _thread: &str, _lease: &str, _recipient: &str) -> Result<(), String> {
        Err("this computer does not lend a screen".to_string())
    }

    /// The person takes the yes back, or closes the picture that they were shown: nothing that was shown or said yes to is good any more. It never waits for a request that is being served.
    fn withdraw_screen(&self) {}
}

/// The agent's adapter as the host drives it.
pub trait AgentPort: Send + Sync {
    /// From now on the adapter asks `door` for what the window does.
    fn connect(&self, door: Arc<Door>);

    /// Binds a Thread: the key of its agent's card, what that agent said when it started, and whether a person is at the Thread.
    fn bind(&self, thread: &str, agent: &str, initialize: &Value, a_person_is_at_it: bool) -> Result<(), String>;

    fn unbind(&self, thread: &str);

    /// The tool as an MCP server lists it.
    fn tool(&self) -> Value;

    /// One call of the tool, with what the host knows of the lease (the window is none for a display) and what the agent said.
    fn call(&self, thread: &str, lease: &str, window: Option<&str>, generation: &str, arguments: &Value) -> Value;

    /// The press of the one button that `title` names, for a person's command in words, asked as the tool's own named press is asked (`call` with the title alone) and answered as one answer of the
    /// boundary, with what the host knows of the lease, which both of its calls are made under. `go_on` is asked once, after the window was looked at and right before the press is asked for: where it
    /// says no, nothing is sent. An adapter that has no such press refuses, and so does a stand-in that was not given one.
    fn press_named(&self, _thread: &str, _lease: &str, _window: Option<&str>, _generation: &str, _title: &str, _go_on: &dyn Fn() -> bool) -> Value {
        denied(Code::NotConnected, "this agent's tool has no press for a spoken command")
    }
}

/// The one assembly of the app, once the host has opened it: the code that carries a Thread's tool in and the window's buttons find it here, with no handle of their own.
static OPEN: Mutex<Option<Arc<Live>>> = Mutex::new(None);

/// The assembly that the host opened, if it has: none until then, and so nothing of what it does is there to be asked for.
pub fn live() -> Option<Arc<Live>> {
    OPEN.locked().clone()
}

/// Lets go of it (`uninstall` does it with the controller): nothing finds the assembly through `live()` any more.
pub(super) fn forget() {
    *OPEN.locked() = None;
}

/// Whoever is told that the mark of a point was left behind (`Live::on_mark_left_behind`): the Thread that holds the lease it was left behind for, and where the mark was.
type MarkLeft = Arc<dyn Fn(&str, Rect) + Send + Sync>;

/// Whoever is told that a hand-over ended (`Live::on_handed_back`): the Thread that holds the lease it was made for.
type HandedBack = Arc<dyn Fn(&str) + Send + Sync>;

/// Whoever is told that the window of a lease was seen elsewhere (`Live::on_window_moved`): the Thread that holds the lease, and where the window is now.
type WindowMoved = Arc<dyn Fn(&str, Rect) + Send + Sync>;

/// The window that the lease being held was given for, and where it was last seen standing: what the tick compares the platform's place for it with (`tell_window_moved`). It is first read once the
/// person's yes is taken and the platform is armed for the lease, and not before. None where the platform had no place for it yet.
struct Stood {
    lease: String,
    window: u32,
    at: Option<Rect>,
}

/// The assembly, open.
pub struct Live {
    controller: Arc<Controller>,
    door: Arc<Door>,
    mac: Arc<Mac>,
    platform: Arc<dyn Platform>,
    agent: Arc<dyn AgentPort>,
    /// The Threads that this bound, and so the ones that are offered the tool.
    bound: Mutex<HashSet<String>>,
    /// The agent of each Thread that this bound, by the key of its card: who the Mac's link is told is at a Thread with the pick, and who the yes to a screen is made for.
    agents: Mutex<HashMap<String, String>>,
    /// A yes in the making: the controller has the lease and the platform is not yet armed, which a look at the platform's word must not take for a lease that ended.
    making: Mutex<()>,
    /// The person's switch was turned off (`close`): nothing is lent or bound again by this assembly.
    closed: AtomicBool,
    /// Why the screen that was lent is gone, or why a window's leave was taken back, where `poll` found it so (`screen_lost`): what the person is told when that lease ends. The next yes clears it.
    lost: Mutex<Option<String>>,
    /// Why the yes that was being made did not come to be, where it took a lease away with it (`refused_yes`): what the person is told when the controller ends that lease, which it tells as a
    /// stop that the person did not press. The next yes clears it.
    refused_why: Mutex<Option<String>>,
    /// Who is told that the mark of a point was left behind by its window moving, where `poll` found it so (`on_mark_left_behind`).
    mark_left: Mutex<Vec<MarkLeft>>,
    /// The Thread whose person handed the screen to the app of its window (`hand_over`) and whose app has not lost the keyboard since: while it is set, a person's word to the agent may be heard from the strip, and
    /// nothing else is. It ends the moment the lent app has not the keyboard (a third app, or Cursio, in front), the lease ends or the strip's control is lost (`hand_back`), and nothing brings it back but the person's
    /// own press. The person's hands on the mouse or the keyboard hold the agent back (`Takeover`) and do not end it: a press of the strip's own microphone is one of them.
    handed: Mutex<Option<String>>,
    /// Who is told that a hand-over ended (`on_handed_back`).
    handed_back: Mutex<Vec<HandedBack>>,
    /// The window of the lease that was last lent, and where it was last seen (`tell_window_moved`): none for a screen, which has no place that moves.
    stood: Mutex<Option<Stood>>,
    /// Who is told that the window of a lease was seen elsewhere, where `poll` found it so (`on_window_moved`).
    window_moved: Mutex<Vec<WindowMoved>>,
}

/// What a yes is for, by the system's number for it: one window, which may be worked, or one whole screen, which is only looked at.
#[derive(Clone, Copy)]
enum Pick {
    Window(u32),
    Display(u32),
}

/// The bridge may already own the enclosing list. Only the caller that
/// started a counter can retire it, including on refusal or cancellation.
struct Steps(Option<u64>);

impl Steps {
    fn begin(thread: &str, count: usize) -> Self {
        Self(ui::with(|strip| strip.begin_steps(thread, count)))
    }

    fn advised(thread: &str, choice: &super::WindowChoice) -> Self {
        let count = match choice {
            super::WindowChoice::Block(steps) => steps.len(),
            super::WindowChoice::Finish => return Self(None),
            _ => 1,
        };
        Self::begin(thread, count)
    }
}

impl Drop for Steps {
    fn drop(&mut self) {
        if let Some(serial) = self.0 { ui::with(|strip| strip.end_steps(serial)); }
    }
}

/// Read the adapter's scoped receipt only. Never persist its tree or preview.
fn readback(thread: &str, run: impl FnOnce() -> Value) -> Value {
    let stamp = ui::with(|strip| strip.readback_stamp(thread));
    let reply = run();
    if let Some(stamp) = stamp {
        // A spoken press returns the boundary answer directly. The tool
        // puts that same answer in its first MCP text part.
        let parsed = reply.pointer("/content/0/text").and_then(Value::as_str)
            .and_then(|text| serde_json::from_str::<Value>(text).ok());
        let answer = parsed.as_ref().unwrap_or(&reply);
        let evidence = &answer["evidence"];
        if evidence["next"] == "stop_unverified" || evidence["next"] == "dispatch_only"
            || evidence["result"]["status"] == "unverified" || evidence["result"]["effect"] == "unverified"
            || evidence["sent"] == true && (answer["ok"] != true || evidence["verified"] == false) {
            ui::with(|strip| strip.warn_readback(thread, stamp));
        }
    }
    reply
}

impl Live {
    /// Opens it, or says why not. The one controller of the process is built, handed to `install`, and the agent's adapter is connected to its door; if any
    /// of what is needed is missing nothing is built.
    pub fn open(
        consent: Option<Consent>,
        policy: Option<Arc<dyn Adapter>>,
        platform: Arc<dyn Platform>,
        agent: Arc<dyn AgentPort>,
    ) -> Result<Arc<Live>, Refusal> {
        let closed = |why: &str| Err(Refusal::new(Code::NotConnected, why));
        if consent.is_none() {
            return closed("the person has not switched window control on");
        }
        let Some(policy) = policy else { return closed("there is no policy to guard what is done to a window") };
        if !crate::screen::is_cursio_name_or_bundle("Cursio", None) {
            return closed("the guard of Cursio's own window does not know it");
        }
        let mac = Arc::new(Mac::new({
            let platform = platform.clone();
            move |request: &Value| {
                // The controller asks the platform to resume only for the person's own go on, whether they pressed it or said or typed it (it refuses every other asker before it asks), and the
                // platform goes on only once the host has said so. The host says so here, where every way of going on passes, and not in one of them: a word that lets the controller's lease go on
                // would otherwise find the platform still holding it back, and the lease would be let go of by one and held by the other.
                if request["op"] == Op::Resume.word() {
                    platform.allow_resume();
                }
                platform.call(request)
            }
        }));
        let backend = {
            let platform = platform.clone();
            let relay = mac.clone();
            move |call: &Value| platform.windows_action(call).unwrap_or_else(|| relay.handle(call))
        };
        let controller = Controller::new(Arc::new(backend)).with_guard(policy);
        #[cfg(target_os = "macos")]
        let controller = {
            let mut controller = controller;
            controller.live_window = true;
            controller
        };
        let controller = Arc::new(controller);
        install(controller.clone()).map_err(|_| Refusal::new(Code::Busy, "window control is already open"))?;
        let door = Arc::new(Door::new(controller.clone()));
        agent.connect(door.clone());
        let live = Arc::new(Live {
            controller,
            door,
            mac,
            platform,
            agent,
            bound: Mutex::new(HashSet::new()),
            agents: Mutex::new(HashMap::new()),
            making: Mutex::new(()),
            closed: AtomicBool::new(false),
            lost: Mutex::new(None),
            refused_why: Mutex::new(None),
            mark_left: Mutex::new(Vec::new()),
            handed: Mutex::new(None),
            handed_back: Mutex::new(Vec::new()),
            stood: Mutex::new(None),
            window_moved: Mutex::new(Vec::new()),
        });
        *OPEN.locked() = Some(live.clone());
        Ok(live)
    }

    /// Only the adviser knows the block length before its first review.
    /// Keep the counter through the fresh observations between its actions.
    pub fn follow_window_goal(
        &self, thread: &str, mark: &str, words: &str, cancelled: Arc<AtomicBool>,
        adviser: Option<&mut super::Adviser<'_>>, call: impl FnMut(&Value) -> Value,
    ) -> Option<super::SpokenResult> {
        let Some(advise) = adviser else {
            return self.controller.follow_window_goal(thread, mark, words, cancelled, None, call);
        };
        let mut batch = None;
        let mut tracked = |used: &[Option<String>], names: &[String]| {
            drop(batch.take());
            let suggestion = advise(used, names)?;
            batch = Some(Steps::advised(thread, &suggestion.0));
            Some(suggestion)
        };
        self.controller.follow_window_goal(thread, mark, words, cancelled, Some(&mut tracked), call)
    }

    /// The controller, for what the window shows of the share and for the person's own answers to a question.
    pub fn controller(&self) -> &Arc<Controller> {
        &self.controller
    }

    /// A step that was done is looked at again a moment after it, and the answer to the agent says what the step came to (`Controller::look_after_steps`). The window's own process
    /// asks for it once it has opened this; what is opened without it answers that a step was sent and nothing of the window after it.
    pub fn look_after_steps(&self) {
        self.controller.look_after_steps(Duration::from_millis(if cfg!(any(test, test_support)) { 0 } else { LOOK_AFTER_MS }));
    }

    // ---- the Threads --------------------------------------------------------------------------------------------------------

    /// A Thread begins: it is open for a lease, its agent's adapter is bound to it, and a person is at it or nobody is (an Automation, or an agent that another
    /// agent started, which looks and prepares and never acts). A Thread whose agent cannot be bound is not open. A Thread that begins again is one whose agent was
    /// switched: what the person lent was lent to the agent that went, so the lease ends with it.
    pub fn thread_began(&self, thread: &str, agent: &str, initialize: &Value, a_person_is_at_it: bool) -> Result<(), Refusal> {
        if self.is_closed() {
            return Err(switched_off());
        }
        if self.offers(thread) {
            self.thread_ended(thread);
        }
        self.controller.thread_began(thread)?;
        if let Err(why) = self.agent.bind(thread, agent, initialize, a_person_is_at_it) {
            self.controller.thread_ended(thread);
            return Err(Refusal::new(Code::Failed, why));
        }
        self.door.bind(thread, a_person_is_at_it);
        self.agents.locked().insert(thread.to_string(), agent.to_string());
        self.bound.locked().insert(thread.to_string());
        Ok(())
    }

    /// A Thread ends, or its agent is switched: nothing is offered to it, its lease ends with it, and the platform is let go of.
    pub fn thread_ended(&self, thread: &str) {
        {
            let mut handed = self.handed.locked();
            if handed.as_deref() == Some(thread) {
                *handed = None;
            }
        }
        self.bound.locked().remove(thread);
        self.agents.locked().remove(thread);
        self.door.unbind(thread);
        self.agent.unbind(thread);
        if self.controller.lease_of(thread).is_some() {
            self.platform.disarm();
            self.platform.withdraw_screen();
            self.mac.forget();
        }
        self.controller.thread_ended(thread);
    }

    // ---- the person ---------------------------------------------------------------------------------------------------------

    /// The person's yes to the window as they chose it: `thread` may look at the window numbered `window`, and work it with `Authority::Do`, for `ttl_ms`; `app` is the app that the window
    /// belonged to in the list they chose from. The window that has that number when the yes comes has to be of that app too: a window that was closed after the list was drawn may have had
    /// its number taken by another, and that one is not lent. Nothing else of the choice decides it: the title of a window changes while a person works, so it is no word of which window it
    /// is, and no other window is lent in the place of the one that was chosen. A yes of a Thread that holds a lease takes its place: the platform lets go of the old window before it binds
    /// another, and the controller ends the old lease as replaced when it makes the new. If the new yes does not come to be, nothing is left lent.
    pub fn share_chosen(&self, thread: &str, window: u32, app: &str, authority: Authority, ttl_ms: u64) -> Result<Grant, Refusal> {
        self.share_of(thread, Pick::Window(window), Some(app), authority, ttl_ms, None)
    }

    /// The same yes for a window that was named by its number alone: nothing is said of its app, so none is held against it. A host's yes comes from a list that names the app
    /// (`share_chosen`); this is for a test that has no list.
    #[cfg(any(test, test_support))]
    pub fn share(&self, thread: &str, window: u32, authority: Authority, ttl_ms: u64) -> Result<Grant, Refusal> {
        self.share_of(thread, Pick::Window(window), None, authority, ttl_ms, None)
    }

    /// The person's yes to a whole screen, numbered `display` by the system, after the picture that they were shown of it (`picture`, the word that `Platform::peek_display` gave it): `thread`
    /// may look at the screen for `ttl_ms`, and never work it. It is the same yes as `share_chosen` in every step but one: a yes of a Thread that holds a lease does not take its place, for what the
    /// person was shown goes with the lease that it was shown beside, so they stop what is shown first and are shown the screen again. A yes that does not come to be leaves nothing lent, and a
    /// screen that is lent to another Thread is refused the same way. The platform is asked to bind that screen and no other: where it lends none, or the screen is not there, nothing is lent.
    /// Once the lease is armed the platform is told the person's yes, for this picture, this Thread, this lease and the agent of this Thread, and a look at the screen is served only after it.
    pub fn share_display(&self, thread: &str, display: u32, picture: &str, ttl_ms: u64) -> Result<Grant, Refusal> {
        self.share_of(thread, Pick::Display(display), None, Authority::View, ttl_ms, Some(picture))
    }

    /// `chosen` is the app of the window as the person chose it, where the yes says which it was (`share_chosen`); `picture` is the word of the picture of a screen that the person was shown,
    /// which the yes to a screen names and the yes to a window does not (`share_display`).
    fn share_of(&self, thread: &str, pick: Pick, chosen: Option<&str>, authority: Authority, ttl_ms: u64, picture: Option<&str>) -> Result<Grant, Refusal> {
        let _making = self.making.locked();
        self.share_locked(thread, pick, chosen, authority, ttl_ms, picture, None)
    }

    /// Renew only the currently running grant. Re-pick and compare the
    /// process and window generation before arming another bounded lease.
    pub(in crate::screen) fn extend_window(&self, thread: &str, lease: &str, window: u32, app: &str) -> bool {
        let _making = self.making.locked();
        let Some(view) = self.controller.lease_facts(thread) else { return false };
        if view.id != lease || view.scope != Scope::Window || view.paused || self.platform.standing() != Standing::Running
            || !self.stood.locked().as_ref().is_some_and(|s| s.lease == lease && s.window == window) { return false }
        self.platform.renew_choice(window, &view.window);
        self.share_locked(thread, Pick::Window(window), Some(app), view.authority,
            crate::screen::attended_guard::MOST_LEASE_MS, None, Some(&view)).is_ok()
    }

    /// Keep the previous view, its replacement and the hand-over under one lock. A later grant cannot become the target of an earlier press.
    /// The controller announces a grant before the platform arms it. Only a successful arm may ask the caller to confirm the switch.
    pub fn work_and_front(
        &self, thread: &str, window: u32, app: &str, ttl_ms: u64,
        current: impl Fn(Authority) -> bool, finish: impl FnOnce(Result<(), Refusal>),
    ) {
        let _making = self.making.locked();
        let Some(view) = self.controller.lease_facts(thread) else { return };
        if view.scope != Scope::Window || view.authority != Authority::View || view.paused || self.platform.standing() != Standing::Running
            || !self.stood.locked().as_ref().is_some_and(|stood| stood.lease == view.id && stood.window == window)
            || !current(Authority::View)
        {
            return;
        }
        let Ok(grant) = self.share_locked(thread, Pick::Window(window), Some(app), Authority::Do, ttl_ms, None, Some(&view)) else { return };
        let running = || self.platform.standing() == Standing::Running && self.controller.lease_facts(thread).is_some_and(|work| {
            work.id == grant.lease && work.authority == Authority::Do && work.scope == Scope::Window && !work.paused
                && work.window == view.window && work.generation == view.generation
        });
        if running() && current(Authority::Do) {
            // Ordinary Switch to can also be used for recovery while paused. This combined action cannot.
            let result = if running() { self.hand_over(thread) } else { Err(Refusal::new(Code::Paused, "window control paused")) };
            if result.is_ok() && !running() {
                self.hand_back(thread);
            }
            finish(result);
        }
    }

    /// Resume the existing grant only. Selection and permission changes cannot race the switch,
    /// and a stop or another pause while the platform is bringing the app forward cancels it.
    pub fn front_and_resume(&self, thread: &str, window: u32, current: impl Fn() -> bool) -> Result<(), Refusal> {
        let _making = self.making.locked();
        let stale = || Refusal::new(Code::Paused, "window control paused");
        let facts = self.controller.lease_facts(thread).ok_or_else(stale)?;
        if !facts.paused || facts.scope != Scope::Window || facts.authority != Authority::Do
            || !self.stood.locked().as_ref().is_some_and(|s| s.lease == facts.id && s.window == window)
            || !current()
        {
            return Err(stale());
        }
        self.hand_over_if(thread, &current)?;
        let still_held = self.controller.lease_facts(thread).is_some_and(|now| now.id == facts.id && now.paused);
        let result = if still_held && self.is_handed(thread) && current() { self.go_on(thread) } else { Err(stale()) };
        if result.is_err() {
            self.hand_back(thread);
        }
        result
    }

    fn share_locked(
        &self, thread: &str, pick: Pick, chosen: Option<&str>, authority: Authority, ttl_ms: u64, picture: Option<&str>, view: Option<&super::LeaseFacts>,
    ) -> Result<Grant, Refusal> {
        if self.is_closed() {
            return Err(switched_off());
        }
        if self.controller.lent_to_another(thread) {
            return Err(Refusal::new(Code::Busy, "another Thread is using the screen: stop it first"));
        }
        *self.lost.locked() = None;
        *self.refused_why.locked() = None;
        let replacing = self.controller.lease_of(thread).is_some();
        // What the person was shown is forgotten when the lease that it was shown beside is let go of (`disarm`), so a yes to a picture cannot take the place of a lease: nothing is lent.
        if replacing && picture.is_some() {
            return Err(Refusal::new(Code::Busy, "stop what is shown first, then choose the screen again to be shown it"));
        }
        if replacing {
            self.platform.disarm_to_replace();
            self.platform.withdraw_screen();
            self.mac.forget();
        }
        let lent = self.lend(thread, pick, chosen, authority, ttl_ms, picture, view);
        if let Err(refusal) = &lent
            && replacing
        {
            // The lease that stood is taken away with the yes that was to take its place, and the controller tells that as a stop: the words of the refusal are kept first (see `refused_yes`).
            *self.refused_why.locked() = Some(refusal.reason.clone());
            self.controller.signal(Signal::Stop);
        }
        // What the person was shown of a screen goes with a yes that did not come to be: nothing that was kept is left for another yes to name.
        if lent.is_err() && picture.is_some() {
            self.platform.withdraw_screen();
        }
        lent
    }

    /// A yes, step by step: a pick, the agent seated with it, then a lease, then the platform armed with the lease's own id, for a screen the person's yes to the picture that they were shown, and last, for
    /// a window, where it stands (`Stood`): the place is read after the yes and the arm, and no step that refuses reads it.
    fn lend(&self, thread: &str, pick: Pick, chosen: Option<&str>, authority: Authority, ttl_ms: u64, picture: Option<&str>, view: Option<&super::LeaseFacts>) -> Result<Grant, Refusal> {
        // The agent that is at this Thread, by the key of its card: the one that the Mac's link is told is at it, and that a yes to a screen is made for. A Thread that this has not bound has none.
        let Some(agent) = self.agents.locked().get(thread).cloned() else {
            return Err(Refusal::new(Code::NotConnected, "no agent is bound to this Thread"));
        };
        // A whole screen is lent for the picture that the person was shown of it, and a window for none: a yes that is not made so is refused before anything is bound.
        if matches!(pick, Pick::Display(_)) != picture.is_some() {
            return Err(Refusal::new(Code::Failed, "a whole screen is lent for the picture that the person was shown of it, and a window for none"));
        }
        // From here to the lease, the person's words to the Thread, their Pause and their stop are for this yes: no lease stands to hear them (after a take-back none does at all), so the controller keeps
        // them and meets them when it makes the lease. What came before this was the lease before's, and what comes after the lease is made is told to it.
        let _beginning = self.controller.yes_begins(thread);
        let (picked, scope) = match pick {
            Pick::Window(window) => (self.platform.pick(window), Scope::Window),
            Pick::Display(display) => (self.platform.pick_display(display), Scope::Display),
        };
        let picked = picked.map_err(|why| Refusal::new(Code::Failed, why))?;
        // What has the number now is of another app than the one that was chosen: the chosen window is gone and another has come to have its number, so nothing is lent, and no step
        // after the pick is taken.
        if let Some(app) = chosen
            && !is_the_app(app, &picked.app)
        {
            return Err(Refusal::new(Code::WindowGone, "the window that you chose was replaced by another one: choose it again"));
        }
        if let Some(view) = view
            && (view.window != picked.window || view.generation != picked.generation
                || !self.controller.lease_facts(thread).is_some_and(|now| now.id == view.id && !now.paused))
        {
            return Err(Refusal::new(Code::WindowGone, "the shared window is no longer available"));
        }
        self.mac.pick(picked.clone());
        self.mac.seat(thread, &agent);
        let lent = self
            .controller
            .grant(thread, &picked.window, scope, authority, ttl_ms)
            .and_then(|grant| self.controller.lease_facts(thread).map(|facts| (grant, facts)).ok_or_else(|| Refusal::new(Code::NoLease, "the lease ended at once")));
        let (grant, facts) = match lent {
            Ok(lent) => lent,
            Err(refusal) => {
                self.mac.forget();
                return Err(refusal);
            }
        };
        let seconds = facts.left_ms.div_ceil(1000).max(1);
        if let Err(why) = self.platform.arm(thread, &grant.lease, &picked, authority == Authority::Do, seconds) {
            // The lease that was made never ran: it is taken back at once, and the controller tells that as a stop. The words are kept first, so that whoever hears of the end says why the yes
            // did not come to be and not that the person stopped it.
            *self.refused_why.locked() = Some(why.clone());
            self.controller.signal(Signal::Stop);
            self.mac.forget();
            return Err(Refusal::new(Code::Failed, why));
        }
        // The person's yes to the picture they were shown, made once there is a lease armed for it to be bound to. A yes that the platform does not take (the picture is old, the screens are not as they
        // were, the permission is gone) leaves nothing lent: the lease is ended and let go of, and what was shown is taken back.
        if let Some(picture) = picture
            && let Err(why) = self.platform.confirm_screen(picture, thread, &grant.lease, &agent)
        {
            // The words are kept first, as when the platform does not arm, so that whoever hears of the stop says why this yes did not come to be and not that the person stopped it.
            *self.refused_why.locked() = Some(why.clone());
            self.controller.signal(Signal::Stop);
            self.platform.disarm();
            self.platform.withdraw_screen();
            self.mac.forget();
            return Err(Refusal::new(Code::Failed, why));
        }
        // A stop that reached the controller while the platform was being armed (the person's word, a Thread that ended) took the lease that this armed away already, and told the platform
        // before it was armed, so it is armed for a lease that is over: it is let go of here, so that nothing is left armed that the controller does not hold and the next yes does not find it busy.
        if self.controller.lease_of(thread).as_deref() != Some(grant.lease.as_str()) {
            self.platform.disarm();
            self.platform.withdraw_screen();
            self.mac.forget();
            return Err(Refusal::new(Code::NoLease, "the lease ended at once"));
        }
        // Where the window stands as it is lent is what a place seen later is judged against: the tick that finds it elsewhere says so (`tell_window_moved`), and what is drawn for it is read from here. It is
        // read now, once the person's yes is taken and the platform is armed for it, and never before: a window that was only picked is not asked after, and no refusal above reads one. A platform that says
        // nothing of a window until it is armed for it has said where it stands by now, so that a move between this and the first tick is a move that the tick tells.
        *self.stood.locked() = match pick {
            Pick::Window(window) => Some(Stood { lease: grant.lease.clone(), window, at: self.platform.window_place(window) }),
            Pick::Display(_) => None,
        };
        self.hold_what_the_platform_holds(thread);
        self.hold_what_the_controller_holds(thread);
        Ok(grant)
    }

    /// The controller holds the lease back from the start (the person spoke to the Thread or pressed Pause while the yes was being made, which no lease stood to hear), and the platform that was
    /// armed for it began to work: the platform is told to hold too, as the person's own pause, so that the strip, the controller and the platform say one thing and only the person's go on
    /// lets it work. A platform that heard of the hold before it was armed began held, and is left as it is.
    fn hold_what_the_controller_holds(&self, thread: &str) {
        let held = self.controller.state(thread).lent.is_some_and(|lent| lent.held.is_some());
        if held && self.platform.standing() == Standing::Running {
            self.hold(thread);
        }
    }

    /// The platform holds the lease back for a pause that was asked of it, and the controller lets the lease of `thread` run. The pause was asked of the lease that this one took the
    /// place of, and it came to the platform after the window was picked, or after this lease was made, so the platform held the new lease for it. The controller holds it back too, as
    /// the person's own pause (the strictest), so that the strip, the controller and the platform say one thing and only the person's go on lets it go. A lease that the platform
    /// lets run, and one that the controller holds back already, are left as they are: nothing is let go of here, and nothing that the lease that went was given is given to this one.
    /// It says whether the lease was held back.
    fn hold_what_the_platform_holds(&self, thread: &str) -> bool {
        // The controller is looked at first: a go on lets the platform go before the controller, so a lease that the controller
        // lets run is not taken for one that the platform holds.
        let runs = self.controller.state(thread).lent.is_some_and(|lent| lent.held.is_none());
        let held = runs && self.platform.standing() == Standing::Paused(PausedBy::Asked);
        if held {
            self.hold(thread);
        }
        held
    }

    /// Fence native dispatch synchronously, before waiting for a worker or
    /// dropping the panel that owns the Stop control.
    pub(in crate::screen) fn interrupt_input(&self) {
        self.platform.revoke();
    }

    /// The person's stop: the platform lets go at once and takes back what was shown and said yes to, then the controller ends the lease and the platform is told, and the Mac's link lets go
    /// of the pick and of the agent that was seated with it.
    pub fn take_back(&self) {
        self.interrupt_input();
        self.finish_take_back();
    }

    pub(in crate::screen) fn finish_take_back(&self) {
        *self.handed.locked() = None;
        self.platform.withdraw_screen();
        self.controller.signal(Signal::Stop);
        self.mac.forget();
    }

    /// The person's Pause: the lease of `thread` is held back as the person's own word, and only the person lets it go on (`go_on`). It is the controller's own `pause`, asked as
    /// the person: an agent's would hold the lease back as its own and say so (`Pause::Agent`).
    pub fn hold(&self, thread: &str) {
        // A driver abort caused only by a local edit retires the action.
        // Explicit presses arrive outside the delivery and always hold.
        if crate::screen::attended_guard::controls::stale_delivery() && self.platform.standing() == Standing::Running { return }
        let _ = self.controller.handle(&Asker::new(thread, Caller::Person), &json!({ "v": 1, "op": "pause" }));
    }

    /// The person's switch is turned off, or the app ends: what was lent is taken back, every Thread is let go of, the platform lets go, and the controller is taken out of the
    /// process, so that every door of window control is closed as it was before the switch. The same call again is nothing, and another `open` makes a new assembly.
    pub fn close(&self) {
        let _making = self.making.locked();
        self.closed.store(true, Ordering::SeqCst);
        self.take_back();
        let bound: Vec<String> = self.bound.locked().iter().cloned().collect();
        for thread in bound {
            self.thread_ended(&thread);
        }
        self.platform.disarm();
        self.mac.forget();
        // Only the assembly that is the process's own is let go of: a second one that was refused never stood in it.
        let ours = OPEN.locked().as_ref().is_some_and(|open| std::ptr::eq(Arc::as_ptr(open), self));
        if ours {
            uninstall();
        }
    }

    /// The person's go on by the strip's button, after the lease was held back: the controller asks the platform to resume, and the platform is let go on as it is asked (`open`), as it is
    /// for the person's word. A lease that is not held back has nothing to go on from: the platform is asked nothing and allows nothing for it, and the controller says what it says.
    pub fn go_on(&self, thread: &str) -> Result<(), Refusal> {
        if self.is_closed() {
            return Err(switched_off());
        }
        self.controller.resume(thread)
    }

    /// Recheck a queued press after any grant in progress. Keep replacement out
    /// until the platform has answered. Stop still revokes without waiting.
    pub fn switch_if(
        &self, thread: &str, resume: bool, current: impl Fn() -> bool, finish: impl FnOnce(Result<(), Refusal>),
    ) {
        let _making = self.making.locked();
        if !current() { return }
        let result = if resume { self.go_on(thread) } else { self.hand_over_if(thread, &current) };
        if current() {
            finish(result);
        }
    }

    /// The person's press of "Switch to" for the window that `thread` holds the lease of: the app of that window, and no other, is asked to come in front (`Platform::bring_forward`), so that the person who
    /// talks to the agent in Cursio can hand the screen to it. Only the Thread that holds the lease of a window asks for it, and only while the assembly is open. It goes on for nothing and gives nothing:
    /// the lease stands as it was, a pause is left only by the person's `go_on` (which the platform lets through only for a window whose app has the keyboard), and what the agent may do is what it was.
    /// No word of an agent reaches it: the tool has none, and only a press of the person calls it.
    pub fn hand_over(&self, thread: &str) -> Result<(), Refusal> {
        self.hand_over_if(thread, || !crate::screen::attended_guard::controls::input_blocked())
    }

    fn hand_over_if(&self, thread: &str, current: impl Fn() -> bool) -> Result<(), Refusal> {
        if self.is_closed() {
            return Err(switched_off());
        }
        let facts = self.controller.lease_facts(thread).ok_or_else(|| Refusal::new(Code::NoLease, "nothing is lent to that Thread"))?;
        if facts.scope != Scope::Window {
            return Err(Refusal::new(Code::WrongWindow, "only a window is brought in front, and a screen is only looked at"));
        }
        if !current() { return Err(Refusal::new(Code::Paused, "window control paused")) }
        self.platform.bring_forward().map_err(|why| Refusal::new(Code::Failed, why))?;
        // A superseded switch must never publish a hand-over. Publishing it
        // and then calling hand_back would cancel the person's newer press.
        if !current() || self.controller.lease_of(thread).as_ref() != Some(&facts.id) {
            return Err(Refusal::new(Code::Paused, "window control paused"));
        }
        // The platform said the app has the keyboard (it checked before it did): the screen is handed to it, until it has not (`check_handed`) or the person's hands, the strip or the end of the lease take it back (`hand_back`).
        *self.handed.locked() = Some(thread.to_string());
        Ok(())
    }

    /// Whether the person's press of "Switch to" handed the screen to the app of the window that `thread` holds, and nothing has taken it back since.
    pub fn is_handed(&self, thread: &str) -> bool {
        self.handed.locked().as_deref() == Some(thread)
    }

    /// The hand-over of `thread` is over, and whoever asked is told once (`on_handed_back`): the app of its window has not the keyboard any more (a third app came in front, or the person went back to Cursio), or the strip
    /// that is to say it is gone. It says whether there was one to end. The lease is not touched here: the platform and the controller hold it back as they do, a lease that the person held back stays so, and the hand-over
    /// does not come back by itself when the app does: the next one is the person's own press.
    pub fn hand_back(&self, thread: &str) -> bool {
        let was = {
            let mut handed = self.handed.locked();
            if handed.as_deref() == Some(thread) { handed.take().is_some() } else { false }
        };
        if !was {
            return false;
        }
        let told: Vec<HandedBack> = self.handed_back.locked().clone();
        for tell in told {
            tell(thread);
        }
        true
    }

    /// `told` is called, from the call that ended a hand-over, with the Thread whose hand-over it was: the strip's microphone that was opened for it is shut. Every one that asked is told, in the order it asked.
    pub fn on_handed_back(&self, told: impl Fn(&str) + Send + Sync + 'static) {
        self.handed_back.locked().push(Arc::new(told));
    }

    /// A screen that was handed over to the app of a window whose lease is over, or whose app has not the keyboard now, is handed back at the tick that finds it, and never again for that press. A platform that cannot say
    /// which app has the keyboard (`lent_app_in_front` none) ends nothing: that is not a no.
    fn check_handed(&self) {
        let Some(thread) = self.handed.locked().clone() else { return };
        if self.controller.lease_of(&thread).is_none() {
            *self.handed.locked() = None;
            return;
        }
        if self.platform.lent_app_in_front() == Some(false) {
            self.hand_back(&thread);
        }
    }

    /// Takes the platform's word of the lease into the controller's. It is called often, from wherever the host ticks: what changes nothing costs nothing. A pause that was asked is
    /// the controller's own (it held its lease back before it asked) and is no news; one that the controller does not hold came late, to a lease that took the place of the one it
    /// was asked of, and is held here.
    pub fn poll(&self) {
        let Ok(_making) = self.making.try_lock() else { return };
        match self.platform.standing() {
            Standing::Paused(PausedBy::Manual) => self.controller.signal(Signal::ManualInput),
            Standing::Paused(PausedBy::Focus) => self.controller.signal(Signal::FocusLost),
            Standing::Revoked | Standing::Idle => self.controller.signal(Signal::Stop),
            Standing::Escaped => self.controller.signal(Signal::EscapeTwice),
            Standing::Paused(PausedBy::Asked) => {
                let bound: Vec<String> = self.bound.locked().iter().cloned().collect();
                bound.iter().any(|thread| self.hold_what_the_platform_holds(thread))
            }
            Standing::Running => false,
        };
        // A screen that was lent and is not the one the person picked any more (it was unplugged, set up another way, or may not be recorded now) ends the lease as a window that went does,
        // and nothing is lent in its place: the person picks again, and the platform is asked for the screens as they are then. So does a window whose leave was taken back: what was said yes to
        // while it was there is not carried on when it comes back, and the person's next yes is a new one that the platform is armed for afresh.
        if let Some(why) = self.platform.display_lost().or_else(|| self.platform.access_lost()) {
            *self.lost.locked() = Some(why);
            self.controller.signal(Signal::WindowGone);
            self.let_go_of_what_was_shown();
        }
        // A window that was lent and is not the one the person picked any more (its number is another process's, or it has been off the screen for longer than a moment) is over as a window that
        // went is, at the tick and not when the agent next asks or an action that was queued is made; nothing is lent in its place, and the person chooses and says yes again.
        if self.platform.window_lost().is_some() {
            self.controller.signal(Signal::WindowGone);
            self.let_go_of_what_was_shown();
        }
        // A screen that was handed to the app of the window and whose app has not the keyboard now is handed back here, at the tick, and not when the agent next asks: what the person said to the agent from the strip is
        // heard no more, and the strip's microphone is shut (`on_handed_back`).
        self.check_handed();
        // A window that is the one that was lent and was seen elsewhere since a point was made has left the element from under the mark that was drawn for it: whoever drew a ring from that mark is told, once,
        // so that it does not point at what is not there.
        self.tell_marks_left_behind();
        // The same for a window that anything moved, the agent or not, and for what is drawn that no mark of the platform stands behind: the place is read here, at the tick, and asked of no one.
        self.tell_window_moved();
    }

    /// `told` is called, from the poll that finds it, with the Thread that holds a lease whose window was seen elsewhere than where it was last seen, and where it is now: the strip takes off what it drew for the
    /// place the window had. Every one that asked is told, in the order it asked.
    pub fn on_window_moved(&self, told: impl Fn(&str, Rect) + Send + Sync + 'static) {
        self.window_moved.locked().push(Arc::new(told));
    }

    /// Where the window of the lease that `thread` holds stands now, as the platform says it: what is drawn for the window is stamped with it, so that a move is told against what it was drawn for. None for a Thread
    /// that holds no lease of a window, and where the platform cannot say.
    pub fn window_place_of(&self, thread: &str) -> Option<Rect> {
        let (lease, window) = self.stood.locked().as_ref().map(|stood| (stood.lease.clone(), stood.window))?;
        if self.controller.lease_of(thread).as_deref() != Some(lease.as_str()) {
            return None;
        }
        self.platform.window_place(window)
    }

    /// The window of the lease that is held was seen at another place than it was last seen at: it is told to the Thread that holds the lease, and to it alone, once for each move. The place that was read when
    /// the platform was armed (`lend`) is where the window is taken to have been, or the first place seen where the platform could not say it then, and a place that the platform cannot say (a window off the
    /// screen for a moment) is no move and changes nothing. A lease that no Thread holds any more is over, and what
    /// was kept of its window goes with it. Nothing is asked of the controller, the agent or the platform's backend but the place, and no pause, mark or question is touched here.
    fn tell_window_moved(&self) {
        let Some((lease, window)) = self.stood.locked().as_ref().map(|stood| (stood.lease.clone(), stood.window)) else { return };
        let bound: Vec<String> = self.bound.locked().iter().cloned().collect();
        let Some(thread) = bound.into_iter().find(|thread| self.controller.lease_of(thread).as_deref() == Some(lease.as_str())) else {
            let mut stood = self.stood.locked();
            if stood.as_ref().is_some_and(|stood| stood.lease == lease) {
                *stood = None;
            }
            return;
        };
        let Some(now) = self.platform.window_place(window).filter(|now| [now.x, now.y, now.w, now.h].iter().all(|each| each.is_finite())) else { return };
        let was = match self.stood.locked().as_mut() {
            Some(stood) if stood.lease == lease => stood.at.replace(now),
            _ => return,
        };
        if was.is_some_and(|was| !was.is_same_place(&now)) {
            let told: Vec<WindowMoved> = self.window_moved.locked().clone();
            for tell in told {
                tell(thread.as_str(), now);
            }
        }
    }

    /// `told` is called, from the poll that finds it, with the Thread that holds a lease whose mark of a point was left behind by its window moving, and where the mark was: the strip takes the ring that it drew
    /// from that mark off. Every one that asked is told, in the order it asked.
    pub fn on_mark_left_behind(&self, told: impl Fn(&str, Rect) + Send + Sync + 'static) {
        self.mark_left.locked().push(Arc::new(told));
    }

    /// The platform's word that a mark was left behind goes to the Thread that holds the lease it was found for, and is taken in for that lease alone: a word of a lease that no Thread of this assembly holds (it
    /// ended, or is another assembly's) is not told and is left as it is, so that what one lease found is never acted on for another. It is told only by the call that took it in, so that a point
    /// that was made after it was read, which takes the word away itself, is not followed by a word of the mark before it.
    fn tell_marks_left_behind(&self) {
        let Some((lease, place)) = self.platform.mark_left_behind() else { return };
        let bound: Vec<String> = self.bound.locked().iter().cloned().collect();
        let Some(thread) = bound.into_iter().find(|thread| self.controller.lease_of(thread).as_deref() == Some(lease.as_str())) else { return };
        if !self.platform.mark_left_taken(&lease) {
            return;
        }
        let told: Vec<MarkLeft> = self.mark_left.locked().clone();
        for tell in told {
            tell(thread.as_str(), place);
        }
    }

    /// A lease that the platform found over is over for what went with it too: the picture that the person was shown and said yes to is taken back, and the Mac's link lets go of the pick and
    /// of the agent that was seated with it, as it does at a stop, so that nothing of the window or the screen that went is left to be asked about.
    fn let_go_of_what_was_shown(&self) {
        self.platform.withdraw_screen();
        self.mac.forget();
    }

    /// The screens that the platform lends to be looked at, for the list the person chooses from: each by the system's number and a name, the main one first, and none where it lends none.
    pub fn displays(&self) -> Vec<(u32, String)> {
        self.platform.displays()
    }

    /// Why the screen that was lent is gone, or why a window's leave was taken back, where `poll` found it so: what the person is told when that lease ends. None for a lease that ended any other
    /// way, and after the next yes.
    pub fn screen_lost(&self) -> Option<String> {
        self.lost.locked().clone()
    }

    /// Why the last yes did not come to be, where it took a lease away with it (the platform could not be armed for it, or what stood was taken away in its place): the words of its refusal. What the
    /// person is told when the controller ends that lease, which it tells as a stop that the person did not press. None for a yes that came to be, and until there is one that did not.
    pub fn refused_yes(&self) -> Option<String> {
        self.refused_why.locked().clone()
    }

    // ---- the agent ----------------------------------------------------------------------------------------------------------

    /// Whether the tool is offered to this Thread: it is bound, and the assembly is open.
    pub fn offers(&self, thread: &str) -> bool {
        !self.is_closed() && self.bound.locked().contains(thread)
    }

    /// Whether the person's switch was turned off after this assembly was opened.
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// The tool, as an MCP server lists it for `thread`: none for a Thread that is not offered it, so that a host that lists what this gives never lists it by mistake.
    pub fn tool(&self, thread: &str) -> Option<Value> {
        self.offers(thread).then(|| self.agent.tool())
    }

    /// One call of the tool by the agent of `thread`, answered as the tool is: the host's own words for the lease are put in, and an agent that has none is told so.
    pub fn call(&self, thread: &str, arguments: &Value) -> Value {
        if !self.offers(thread) {
            return refused(Code::NotConnected, "window control is not offered to this Thread");
        }
        let Some(facts) = self.controller.lease_facts(thread) else {
            return refused(Code::NoLease, "no window is lent to this Thread: ask the person to share one, and look when they have");
        };
        let window = (facts.scope == Scope::Window).then_some(facts.window.as_str());
        if let Some(list) = arguments.get("buttons") {
            if facts.paused {
                return refused(Code::Paused, "the lease is held back: the person lets it go on");
            }
            if facts.scope != Scope::Window {
                return refused(Code::Denied, "this window is not ready for control");
            }
            let Some(items) = list.as_array().filter(|items| (2..=8).contains(&items.len())
                && arguments["op"] == "act" && arguments.as_object().is_some_and(|o| o.len() == 2)) else {
                return refused(Code::BadRequest, "give only act and a list of distinct button titles");
            };
            let Some(labels) = items.iter().map(|name| name.as_str()
                .filter(|s| s.chars().count() < crate::screen::tree::MOST_ELEMENT_TEXT).map(str::to_owned))
                .collect::<Option<Vec<_>>>() else {
                return refused(Code::BadRequest, "expected short button titles");
            };
            if facts.authority != Authority::Do {
                // A list cannot acquire authority. Resolve only its first
                // requested button under the original read-only lease so the
                // same access question names a real, enabled control.
                return self.agent.call(thread, &facts.id, window, &facts.generation, &json!({"op":"act","button":labels[0]}));
            }
            let _batch = Steps::begin(thread, labels.len());
            return self.controller.press_list(thread, &facts.id, &labels, |step| {
                readback(thread, || self.agent.call(thread, &facts.id, window, &facts.generation, step))
            }).unwrap_or_else(|| refused(Code::Denied, "the spoken list is unavailable or has changed; stop and check the window"));
        }
        if facts.paused && arguments["op"] == "act" {
            return refused(Code::Paused, "the lease is held back: the person lets it go on");
        }
        let run = || self.controller.delegated_call(thread, arguments, || {
            self.agent.call(thread, &facts.id, window, &facts.generation, arguments)
        });
        if arguments["op"] != "act" { return run() }
        let _step = Steps::begin(thread, 1);
        readback(thread, run)
    }

    /// One press of the button that `title` names, for a command that the person gave in words, under the yes `lease` and under no other: the yes that the Thread holds now is read once, and where it is
    /// not that one, is held back, is not of a window or is not for work, nothing is asked. What is read is what both calls of the press are made under, so a yes that is another by the time the press is
    /// asked for is refused by the controller and not followed to the new one. It is no call of an agent: nothing it says is in it but the title, and the checks are those of the agent's named press.
    pub fn press_named(&self, thread: &str, lease: &str, title: &str, go_on: &dyn Fn() -> bool) -> Value {
        if !self.offers(thread) {
            return denied(Code::NotConnected, "window control is not offered to this Thread");
        }
        let Some(facts) = self.controller.lease_facts(thread) else {
            return denied(Code::NoLease, "no window is lent to this Thread");
        };
        if facts.id != lease {
            return denied(Code::WrongLease, "that is not the yes that this Thread is lent under now");
        }
        if facts.scope != Scope::Window || facts.authority != Authority::Do {
            return denied(Code::ViewOnly, "what is lent to this Thread is for looking at, and a window is the only thing that is worked");
        }
        if facts.paused {
            return denied(Code::Paused, "the window is held back");
        }
        let Some(press) = self.controller.begin_voice_press(thread, lease) else {
            return denied(Code::Stale, "the press is no longer current");
        };
        let _step = Steps::begin(thread, 1);
        readback(thread, || self.agent.press_named(thread, &facts.id, Some(facts.window.as_str()),
            &facts.generation, title, &|| press.current() && go_on()))
    }
}

/// What a call of an assembly that was closed is told.
fn switched_off() -> Refusal {
    Refusal::new(Code::NotConnected, "window control was switched off")
}

/// A call of the tool that was not made: the answer is the one a refused call has.
fn refused(code: Code, reason: &str) -> Value {
    let answer = denied(code, reason);
    json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": true })
}

/// The answer of the boundary to a request that was not made, before it is the text of a tool's result: what a press for a command in words is answered with where it was not asked of the window.
fn denied(code: Code, reason: &str) -> Value {
    json!({ "ok": false, "reason": reason, "evidence": { "code": code.word() } })
}

/// Whether the app that a window belongs to now is the one that the person saw it belong to: the names are read as a person reads them (its blanks single, any case). A list that gave no app
/// says nothing against any, and a window that has none now is not the one that had one.
fn is_the_app(chosen: &str, now: &str) -> bool {
    let words = |name: &str| name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let chosen = words(chosen);
    chosen.is_empty() || chosen == words(now)
}

#[cfg(test)]
mod hud_tests;
