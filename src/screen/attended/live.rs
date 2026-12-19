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
//!   at a lease that is armed, which needs the controller's id (`share`);
//! - the platform's word that the person's hands or another window took the lease back goes into the controller as a signal (`poll`), and the controller's word
//!   that it holds back or lets go goes to the platform as a call, so that neither believes the lease is live when the other does not; a lease that the platform
//!   holds back for a pause that was asked of the lease it took the place of is held back by the controller too, as the person's own, when it is made (`share`) or when
//!   it is seen (`poll`);
//! - the person's go-on, by the strip's button (`go_on`) or by a word that the voice or the keyboard gave the controller, lets one resume through the platform as the controller
//!   asks for it (`open`), and a stop lets go of the platform at once, before the controller tells it (`take_back`);
//! - a Thread's tool is offered only where the Thread is bound and the lease's own facts are put into every call (`call`): the agent says what to do and never which
//!   Thread, lease, window or generation it is.
//!
//! Some of these wait for a request that is being served on the platform (`share`, `take_back`, `thread_ended`, `go_on`, and `poll` when it ends or holds a lease): a host calls
//! them off its interface thread.
//!
//! What a host still joins, so that nothing here runs until it does: the platform and the agent's adapter of the system it runs on; `open` once the setting is read and a policy
//! that was checked is at hand; `thread_began` and `thread_ended` as Threads come and go; `share`, `take_back` and `go_on` from the person's presses and `poll` from a tick; the
//! mark over the element that is meant, which the platform draws from its own word of where it is; and the tool, listed with `tool` for a Thread that is offered it (`offers`) and answered with `call`.
//! Once it is open, `live()` hands it to code that has no handle of its own.
//!
//! What the person's presses on the Thread's strip are here: a yes to a look is `share` with `Authority::View`; the right to work the same window is `share` again with
//! `Authority::Do` (a second yes of a Thread ends its first lease before another window is bound); Pause is `hold`, the person's own word, which only the person lets go
//! on from; Resume is `go_on`; Stop is `take_back`; an answer to a question that the controller put is `controller().approve` or
//! `decline`, with the id of the approval. A whole screen is lent by `share_display`, to be looked at and never worked, and is over when the platform says it is not the one that was
//! picked (`poll`); a window is over as well when the platform says the leave that reads it was taken back, and what the person says after they allow it again is a new yes. What the strip
//! shows comes from the controller's events (`subscribe`): `Lent`
//! begins a share, `Held` and `Resumed` hold it back and let it go on, `Pointed` and `Worked` mark an element, `Approval` asks and `Approved`, `Declined` or `Withdrawn`
//! closes the question, and `Ended` ends it (an end by `Replaced` is followed at once by the `Lent` that replaced it). `close` is the person's switch turned off again.

use super::{Adapter, Asker, Authority, Caller, Code, Controller, Door, Grant, Mac, Op, Picked, Refusal, Scope, Signal, install, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::collections::HashSet;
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

/// The platform's adapter as the host drives it: its door, and the host's side of it that nothing in a request can reach.
pub trait Platform: Send + Sync {
    /// The adapter's door: one request of boundary version 1 in, one answer out.
    fn call(&self, request: &Value) -> Value;

    /// Binds the window that the person picked, by the system's number for it, and says what it is.
    fn pick(&self, window: u32) -> Result<Picked, String>;

    /// The person's yes, for this lease and this window: nothing is served before it, and only a lease that was told it may act acts.
    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String>;

    /// The end of the lease, whatever is being served.
    fn disarm(&self);

    /// The person takes the lease back for good. It never waits.
    fn revoke(&self);

    /// The person said go on after a pause, by the button or by a word: one resume goes through. It is called just before the resume that the controller asks for.
    fn allow_resume(&self);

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

/// The assembly, open.
pub struct Live {
    controller: Arc<Controller>,
    door: Arc<Door>,
    mac: Arc<Mac>,
    platform: Arc<dyn Platform>,
    agent: Arc<dyn AgentPort>,
    /// The Threads that this bound, and so the ones that are offered the tool.
    bound: Mutex<HashSet<String>>,
    /// A yes in the making: the controller has the lease and the platform is not yet armed, which a look at the platform's word must not take for a lease that ended.
    making: Mutex<()>,
    /// The person's switch was turned off (`close`): nothing is lent or bound again by this assembly.
    closed: AtomicBool,
    /// Why the screen that was lent is gone, or why a window's leave was taken back, where `poll` found it so (`screen_lost`): what the person is told when that lease ends. The next yes clears it.
    lost: Mutex<Option<String>>,
    /// Why the yes that was being made did not come to be, where it took a lease away with it (`refused_yes`): what the person is told when the controller ends that lease, which it tells as a
    /// stop that the person did not press. The next yes clears it.
    refused_why: Mutex<Option<String>>,
}

/// What a yes is for, by the system's number for it: one window, which may be worked, or one whole screen, which is only looked at.
#[derive(Clone, Copy)]
enum Pick {
    Window(u32),
    Display(u32),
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
        let controller = Arc::new(Controller::new(mac.clone()).with_guard(policy));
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
            making: Mutex::new(()),
            closed: AtomicBool::new(false),
            lost: Mutex::new(None),
            refused_why: Mutex::new(None),
        });
        *OPEN.locked() = Some(live.clone());
        Ok(live)
    }

    /// The controller, for what the window shows of the share and for the person's own answers to a question.
    pub fn controller(&self) -> &Arc<Controller> {
        &self.controller
    }

    /// A step that was done is looked at again a moment after it, and the answer to the agent says what the step came to (`Controller::look_after_steps`). The window's own process
    /// asks for it once it has opened this; what is opened without it answers that a step was sent and nothing of the window after it.
    pub fn look_after_steps(&self) {
        self.controller.look_after_steps(Duration::from_millis(if cfg!(test) { 0 } else { LOOK_AFTER_MS }));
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
        self.bound.locked().insert(thread.to_string());
        Ok(())
    }

    /// A Thread ends, or its agent is switched: nothing is offered to it, its lease ends with it, and the platform is let go of.
    pub fn thread_ended(&self, thread: &str) {
        self.bound.locked().remove(thread);
        self.door.unbind(thread);
        self.agent.unbind(thread);
        if self.controller.lease_of(thread).is_some() {
            self.platform.disarm();
            self.mac.forget();
        }
        self.controller.thread_ended(thread);
    }

    // ---- the person ---------------------------------------------------------------------------------------------------------

    /// The person's yes: `thread` may look at the window numbered `window`, and work it with `Authority::Do`, for `ttl_ms`. A yes of a Thread that holds a lease takes
    /// its place: the platform lets go of the old window before it binds another, and the controller ends the old lease as replaced when it makes the new. If the new yes
    /// does not come to be, nothing is left lent.
    pub fn share(&self, thread: &str, window: u32, authority: Authority, ttl_ms: u64) -> Result<Grant, Refusal> {
        self.share_of(thread, Pick::Window(window), authority, ttl_ms)
    }

    /// The person's yes to a whole screen, numbered `display` by the system: `thread` may look at it for `ttl_ms`, and never work it. It is the same yes as `share` in every step (a yes of
    /// a Thread that holds a lease takes its place, a yes that does not come to be leaves nothing lent), and a screen that is lent to another Thread is refused the same way. The platform is
    /// asked to bind that screen and no other: where it lends none, or the screen is not there, nothing is lent.
    pub fn share_display(&self, thread: &str, display: u32, ttl_ms: u64) -> Result<Grant, Refusal> {
        self.share_of(thread, Pick::Display(display), Authority::View, ttl_ms)
    }

    fn share_of(&self, thread: &str, pick: Pick, authority: Authority, ttl_ms: u64) -> Result<Grant, Refusal> {
        let _making = self.making.locked();
        if self.is_closed() {
            return Err(switched_off());
        }
        if self.controller.lent_to_another(thread) {
            return Err(Refusal::new(Code::Busy, "another Thread is using the screen: stop it first"));
        }
        *self.lost.locked() = None;
        *self.refused_why.locked() = None;
        let replacing = self.controller.lease_of(thread).is_some();
        if replacing {
            self.platform.disarm();
            self.mac.forget();
        }
        let lent = self.lend(thread, pick, authority, ttl_ms);
        if let Err(refusal) = &lent
            && replacing
        {
            // The lease that stood is taken away with the yes that was to take its place, and the controller tells that as a stop: the words of the refusal are kept first (see `refused_yes`).
            *self.refused_why.locked() = Some(refusal.reason.clone());
            self.controller.signal(Signal::Stop);
        }
        lent
    }

    /// A yes, step by step: a pick, then a lease, then the platform armed with the lease's own id.
    fn lend(&self, thread: &str, pick: Pick, authority: Authority, ttl_ms: u64) -> Result<Grant, Refusal> {
        let (picked, scope) = match pick {
            Pick::Window(window) => (self.platform.pick(window), Scope::Window),
            Pick::Display(display) => (self.platform.pick_display(display), Scope::Display),
        };
        let picked = picked.map_err(|why| Refusal::new(Code::Failed, why))?;
        self.mac.pick(picked.clone());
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
        self.hold_what_the_platform_holds(thread);
        Ok(grant)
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

    /// The person's stop: the platform lets go at once, then the controller ends the lease and the platform is told.
    pub fn take_back(&self) {
        self.platform.revoke();
        self.controller.signal(Signal::Stop);
    }

    /// The person's Pause: the lease of `thread` is held back as the person's own word, and only the person lets it go on (`go_on`). It is the controller's own `pause`, asked as
    /// the person: an agent's would hold the lease back as its own and say so (`Pause::Agent`).
    pub fn hold(&self, thread: &str) {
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
        }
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
        self.agent.call(thread, &facts.id, window, &facts.generation, arguments)
    }
}

/// What a call of an assembly that was closed is told.
fn switched_off() -> Refusal {
    Refusal::new(Code::NotConnected, "window control was switched off")
}

/// A call of the tool that was not made: the answer is the one a refused call has.
fn refused(code: Code, reason: &str) -> Value {
    let answer = json!({ "ok": false, "reason": reason, "evidence": { "code": code.word() } });
    json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": true })
}
