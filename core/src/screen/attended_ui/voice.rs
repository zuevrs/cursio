//! What the Voice screen of one Thread shows of the share that the Thread holds, and the few things that its controls and a conversation ask of it, as plain data with no window in it.
//!
//! Nothing here decides who may see or work what: the share is the controller's (`attended`), and this reads the strip (`Ui`) that the controller's words reach. Three rules keep what is drawn
//! honest:
//! - the picture is the one that the agent was handed in its last look, taken in only after it was written to the agent (`Event::Seen`), so the person is shown what the agent saw and nothing newer;
//! - the ring is of the frame that the agent named when it pointed, and is drawn only while that frame is the picture shown, and only where the window was when the picture was handed over; where
//!   the step it rings was taken, it stays as the record of that step on the picture of that frame and on the first picture after it, and on none after that;
//! - the picture, the ring and the result of the last step go with the lease they came under: when the right to work is given or taken back, when another window is chosen and when the share ends,
//!   none of them is carried over, and a new look has to be made.

use super::*;

/// The picture of the shared window that the agent was handed in its last look, as it was handed: what is protected in it was left out before it was made, and nothing of it was kept back from the agent.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The word of the tree that the agent got with it (`tree.frame`): what a point and a step of the agent name, and what a ring is bound to.
    pub id: String,
    pub width: u32,
    pub height: u32,
    /// The bytes of a PNG.
    pub png: Arc<Vec<u8>>,
    /// Where the window was on the screen when the picture was handed over, in points, where the platform said so: a ring is placed in the picture by it. None: no ring is drawn over the picture.
    pub at: Option<Rect>,
}

/// A step of the agent that the platform confirmed it carried out: what it was done to and what was done, in the words that the controller has. A step that was refused or not taken is no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    /// What the element is called to the person: its name, or what kind of element it is where it has none.
    pub label: String,
    /// What was done to it (`press`, `type`, ...).
    pub action: String,
    /// What the look at the window after the step came to, where one was made: a step that was carried out is not yet a step that did something, and only this says which it was.
    pub came: Option<Came>,
}

/// What the window came to after a step, as the person is told (`attended::Came` is what the controller says).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    Changed,
    Unchanged,
    Gone,
    Unseen,
}

/// A ring over the picture shown: the element that the agent points at or is about to work.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    /// Where it is, as fractions (0 to 1) of the picture's width and height from its top-left corner, so that it is drawn at whatever size the picture is.
    pub place: Rect,
    pub label: String,
    /// The agent is about to do something to it, and does not only point at it.
    pub doing: bool,
}

/// How far the share of the Thread has come.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// The person has chosen what to show and has not said yes: the card that says who gets what.
    Choosing,
    /// The yes was said and the controller has not answered.
    Starting,
    /// The share goes on, or stands still (`Voice::paused`).
    Live,
    /// It is over, and how.
    Over(EndWhy),
}

/// The one state of the Voice screen for one Thread, read from the strip as a whole: the target with its title, how far the agent reaches, why it stands still, the picture the agent last
/// saw, the ring over it, what the platform confirmed of the last step, and the question that waits for the person. Nothing is in it for a Thread that holds no share.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub phase: Phase,
    /// Who is shown it, by the name the Thread gave when the share was begun.
    pub agent: String,
    /// The window or the display that was chosen, with the app and the title that the person read in the list.
    pub scope: Option<Scope>,
    /// How far the agent reaches in it now. Never more than the controller said (`Event::Reach`).
    pub access: Reach,
    pub paused: Option<PauseWhy>,
    pub frame: Option<Frame>,
    pub ring: Option<Ring>,
    pub done: Option<Done>,
    pub asking: Option<Ask>,
}

impl Voice {
    /// A share that is not going on: only what was chosen and how it stands.
    fn at_rest(phase: Phase, agent: &str, scope: Option<Scope>) -> Voice {
        Voice { phase, agent: agent.to_string(), scope, access: Reach::Look, paused: None, frame: None, ring: None, done: None, asking: None }
    }
}

/// Where `mark` is in the picture of `frame`, as fractions of it: none where the window's place is not known, where the mark lies outside the window, and where the window has no size.
fn ring_in(frame: &Frame, mark: &Highlight) -> Option<Ring> {
    let window = frame.at.filter(|window| window.w > 0.0 && window.h > 0.0)?;
    let inside = mark.rect.within(&window)?;
    let place = Rect::new((inside.x - window.x) / window.w, (inside.y - window.y) / window.h, inside.w / window.w, inside.h / window.h);
    Some(Ring { place, label: mark.label.clone(), doing: mark.doing })
}

/// What the Voice screen and a conversation may ask of the share of a Thread. Nothing here gives anything the person did not say yes to: a choice only brings the card, and the yes is the
/// press of Start showing on it.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// What to show. A share of this Thread that goes on is ended first, as the person's own stop, and the card of the new choice comes in its place: the old lease is taken back and nothing of it
    /// is lent to the new one.
    Select { agent: String, scope: Scope, listed: Option<Program>, call: Option<u64> },
    /// How far the agent reaches in the window that is shown: the person's own press on the screen's permission control. Words never send it to give the right to work: words that ask for it are
    /// asked on the screen (`Ui::needs`), where the person answers by hand. Taking the right back to a look is the person's, by hand or by words.
    Access(Reach),
    Pause,
    Resume,
    Stop,
    /// The app of the window that is shown is asked to come in front: the person's own press of "Switch to", which leaves the share as it stands. Added at the end.
    Front,
    /// Bound to the share that was shown when the person opened the access menu.
    WorkAndFront { owner: String, scope: Scope, epoch: u64 },
    /// The person returns to the same paused window with its existing rights.
    FrontAndResume { owner: String, scope: Scope, epoch: u64 },
    FrontForCall { owner: String, scope: Scope, epoch: u64 },
}

impl Ui {
    #[allow(dead_code)]
    pub fn bind_window_call(&mut self, thread: &str, command: &Command, id: u64) -> bool {
        if self.window_call_offer(thread).as_ref() != Some(command) { return false }
        self.call = Some(id);
        true
    }

    /// A paused or starting share still scopes spoken work to this window.
    pub fn scopes_voice_work(&self, thread: &str) -> bool {
        self.is_of(thread) && matches!(self.step(), Step::Preview(_) | Step::Starting(_) | Step::Live(_))
    }

    /// An input event can pause a window between choosing it and opening
    /// the call picker. Only an explicit combined press can resume it.
    pub fn window_call_offer(&self, thread: &str) -> Option<Command> {
        if self.call.is_some() { return None }
        self.call_offer(thread)
    }

    /// The picker recorded an existing conversation. Picking a window still
    /// leaves the voice route closed until the person accepts this offer.
    pub fn during_call_offer(&self, thread: &str, call: u64) -> Option<Command> {
        self.call_window(thread, call)?;
        self.call_offer(thread)
    }

    fn call_offer(&self, thread: &str) -> Option<Command> {
        self.work_and_front(thread).or_else(|| self.front_and_resume(thread)).or_else(|| {
            let live = self.live()?;
            (live.asking.is_none() && self.access_matches(thread, &live.scope, self.access_epoch, Reach::Work))
                .then(|| Command::FrontForCall { owner: thread.to_owned(), scope: live.scope.clone(), epoch: self.access_epoch })
        })
    }

    /// A delayed click cannot switch a new window or another conversation.
    pub fn accept_call_offer(&mut self, thread: &str, call: u64, command: Command) -> Option<(u64, Request)> {
        let generation = self.call_window(thread, call)?;
        if self.during_call_offer(thread, call)? != command { return None }
        Some((generation, self.command(thread, command).ok()??))
    }

    /// A mute revokes the voice epoch synchronously, including between beats.
    pub fn call_listening(&mut self, thread: &str, call: u64, generation: u64, on: bool) {
        if self.call_window(thread, call) == Some(generation) && self.live().is_some_and(|live|
            live.listening != on && (!on || live.handed && live.turned.is_none() && live.paused.is_none() && self.strip_up())) {
            self.apply(Event::Listening(on));
        }
    }

    /// One explicit action for the Thread's own unpaused window. The ordinary access action never switches apps.
    pub fn work_and_front(&self, thread: &str) -> Option<Command> {
        let scope = &self.live()?.scope;
        self.access_matches(thread, scope, self.access_epoch, Reach::Look).then(|| Command::WorkAndFront {
            owner: thread.to_string(), scope: scope.clone(), epoch: self.access_epoch,
        })
    }

    /// Only the original recipient can reopen the picker from a failed share.
    /// The new choice still needs its own preview and grant.
    pub fn can_reselect(&self, thread: &str, agent: &str) -> bool {
        self.is_of(thread) && matches!(&self.step, Step::Ended(ended)
            if ended.agent == agent && matches!(ended.why, EndWhy::WindowGone | EndWhy::Lost(_) | EndWhy::Refused(_)))
    }

    /// The Thread has the keyboard. Resuming control there needs to return it to the shared window.
    pub fn front_and_resume(&self, thread: &str) -> Option<Command> {
        if self.resume.is_some() {
            return None;
        }
        self.return_to_window(thread)
    }

    /// The controller rechecks the consumed press both before and after switching focus.
    fn return_to_window(&self, thread: &str) -> Option<Command> {
        let live = self.live()?;
        (self.is_of(thread) && self.strip_up() && !self.fronting() && !live.handed && live.asking.is_none()
            && live.reach == Reach::Work && !live.scope.is_display()
            && matches!(live.paused, Some(PauseWhy::Person | PauseWhy::Typing | PauseWhy::Away)))
            .then(|| Command::FrontAndResume { owner: thread.to_owned(), scope: live.scope.clone(), epoch: self.access_epoch })
    }

    pub fn resuming(&self, thread: &str, scope: &Scope, epoch: u64) -> bool {
        matches!(self.return_to_window(thread), Some(Command::FrontAndResume { scope: now, epoch: stamp, .. })
            if stamp == epoch && now == *scope)
    }

    pub fn access_matches(&self, thread: &str, scope: &Scope, epoch: u64, reach: Reach) -> bool {
        self.access_stamp() == epoch && self.is_of(thread) && self.strip_up() && !scope.is_display() && !self.fronting()
            && self.live().is_some_and(|live| &live.scope == scope && live.reach == reach && live.paused.is_none() && !live.handed
                && live.asking.as_ref().is_none_or(|ask| ask.kind == AskKind::Work))
    }

    /// One reach confirmation and one explicit Front must be the only changes to control since the request.
    pub fn finish_work_front(&mut self, thread: &str, epoch: u64, event: Event) -> bool {
        if self.is_of(thread) && self.fronting && self.access_epoch == epoch + 2 {
            self.apply(event);
            return true;
        }
        false
    }

    /// What the Voice screen shows for `thread`: none where the Thread holds no share. A picture, a ring and a result are only of a share that goes on, and a share that is over shows none.
    pub fn voice(&self, thread: &str) -> Option<Voice> {
        if !self.is_of(thread) {
            return None;
        }
        Some(match &self.step {
            Step::Idle => return None,
            Step::Preview(card) => Voice::at_rest(Phase::Choosing, &card.recipient.agent, Some(card.scope.clone())),
            Step::Starting(card) => Voice::at_rest(Phase::Starting, &card.recipient.agent, Some(card.scope.clone())),
            Step::Ended(ended) => Voice::at_rest(Phase::Over(ended.why.clone()), &ended.agent, ended.scope.clone()),
            Step::Live(live) => {
                let overlay = self.hud()?;
                // A ring counts only over the picture that it was drawn for: a newer look has another word.
                let ring = self.ring.as_ref().zip(self.seen.as_ref()).filter(|(pinned, frame)| pinned.frame == frame.id).and_then(|(pinned, frame)| ring_in(frame, &pinned.mark));
                Voice {
                    phase: Phase::Live,
                    agent: live.agent.clone(),
                    scope: Some(overlay.scope),
                    access: live.reach,
                    paused: match overlay.badge {
                        hud::Badge::Paused(why) => Some(why),
                        hud::Badge::Takeover => Some(PauseWhy::Typing),
                        _ => None,
                    },
                    frame: self.seen.clone(),
                    ring,
                    done: self.done.clone(),
                    asking: live.asking.clone(),
                }
            }
        })
    }

    /// What a command of `thread` means now, as a request for the controller, or none where it needs none. A command of a Thread that holds no share asks for nothing.
    pub fn command(&mut self, thread: &str, command: Command) -> Result<Option<Request>, Cannot> {
        let intent = match command {
            Command::Select { agent, scope, call, .. } => return self.select(thread, agent, scope, call),
            Command::Access(reach) => Intent::Access(reach),
            Command::Pause => Intent::Pause,
            Command::Resume => Intent::Resume,
            Command::Stop => Intent::Stop,
            Command::Front => Intent::Front,
            Command::FrontForCall { owner, scope, epoch } => {
                if owner != thread || !self.access_matches(thread, &scope, epoch, Reach::Work)
                    || self.live().is_none_or(|live| live.asking.is_some()) { return Ok(None) }
                Intent::Front
            }
            Command::FrontAndResume { owner, scope, epoch } => {
                if self.resume.is_some() || owner != thread || !self.resuming(thread, &scope, epoch) {
                    return Ok(None);
                }
                // Consume this exact press without authorising an agent's own resume request.
                self.access_epoch += 1;
                self.resume = Some(ResumePress::Switch);
                self.with_live(|live| live.turned = None);
                return Ok(Some(Request::FrontAndResume { owner, scope, epoch: self.access_epoch }));
            }
            Command::WorkAndFront { owner, scope, epoch } => {
                if owner != thread || !self.access_matches(thread, &scope, epoch, Reach::Look) {
                    return Ok(None);
                }
                let Some(Request::Work { .. }) = self.intend(Intent::Access(Reach::Work)) else { return Ok(None) };
                return Ok(Some(Request::WorkAndFront { owner, scope, epoch: self.access_epoch }));
            }
        };
        if !self.is_of(thread) {
            return Ok(None);
        }
        Ok(self.intend(intent))
    }

    /// The choice of what to show, for a Thread whose share goes on or not. The card of the choice comes at once; what goes on is ended first (the request that comes back is that stop), so that nothing
    /// of the old lease is lent to the new one, and a word of the controller that the old share is over, which arrives after the card is shown, does not end the card (`apply`).
    fn select(&mut self, thread: &str, agent: String, scope: Scope, call: Option<u64>) -> Result<Option<Request>, Cannot> {
        let recipient = Recipient { agent, computer: None };
        if recipient.agent.trim().is_empty() {
            return Err(Cannot::NoAgent);
        }
        let ours = self.is_of(thread);
        if !ours && !matches!(self.step, Step::Idle | Step::Ended(_)) {
            return Err(Cannot::Busy);
        }
        let stop = (ours && matches!(self.step, Step::Live(_) | Step::Starting(_))).then(|| self.end(EndWhy::Person));
        match self.choose(thread, recipient, scope, Asked::Person) {
            Ok(()) => {
                self.call = call;
                Ok(stop)
            }
            // Not reached for what was checked above; a stop that was made is still asked for.
            Err(_) if stop.is_some() => Ok(stop),
            Err(why) => Err(why),
        }
    }

    /// Forgets what the last lease showed: the picture, the ring that was bound to it and the result of the last step.
    pub(super) fn forget_seen(&mut self) {
        self.clear_progress();
        self.seen = None;
        self.ring = None;
        self.done = None;
    }
}

/// Asks `command` of the share of `thread` and hands the request that comes of it to the controller, with no state held while it is called. What a choice is of is told to the controller as it is
/// (`chosen`), so that the yes that follows is to that window.
pub fn command(thread: &str, command: Command) -> Result<(), Cannot> {
    let chose = match &command {
        Command::Select { scope, listed, .. } => Some((scope.clone(), *listed)),
        _ => None,
    };
    let request = with(|ui| ui.command(thread, command))?;
    if let Some(request) = request {
        send(request);
    }
    if let Some((scope, listed)) = chose {
        chosen(thread, &scope, listed);
    }
    Ok(())
}

/// What the Voice screen shows for `thread`, read from the one strip that the windows draw from.
pub fn voice(thread: &str) -> Option<Voice> {
    with(|ui| ui.voice(thread))
}

#[cfg(test)]
#[test]
fn both_start_orders_need_the_original_call_and_an_explicit_handover() {
    for call_first in [true, false] {
        let mut ui = Ui::new();
        let owner = "owner";
        let call = 21;
        let scope = Scope::Window { id: 8, app: "Paint".into(), title: "Sheet".into() };
        ui.command(owner, Command::Select { agent: "Codex".into(), scope, listed: None, call: call_first.then_some(call) }).unwrap();
        ui.intend(Intent::Share).unwrap();
        ui.apply(Event::Granted { frame: None });
        ui.strip_is(true);
        ui.apply(Event::Reach(Reach::Work));
        let generation = ui.control_stamp().0;
        if call_first {
            let cmd = ui.during_call_offer(owner, call).unwrap();
            assert!(ui.accept_call_offer("else", call, cmd.clone()).is_none());
            assert!(ui.accept_call_offer(owner, call + 1, cmd.clone()).is_none());
            assert_eq!(ui.accept_call_offer(owner, call, cmd.clone()), Some((generation, Request::Front)));
            assert!(ui.accept_call_offer(owner, call, cmd).is_none());
        } else {
            let cmd = ui.window_call_offer(owner).unwrap();
            assert!(ui.bind_window_call(owner, &cmd, call));
            assert_eq!(ui.command(owner, cmd).unwrap(), Some(Request::Front));
        }
        assert!(ui.voice_grant(owner, call).is_none());
        ui.apply(Event::Handed(true));
        ui.call_listening(owner, call, generation, true);
        let first = ui.voice_grant(owner, call).unwrap();
        ui.call_listening(owner, call + 1, generation, false);
        assert_eq!(ui.voice_grant(owner, call), Some(first));
        ui.call_listening(owner, call, generation, false);
        assert!(ui.voice_grant(owner, call).is_none());
        ui.call_listening(owner, call, generation, true);
        assert_ne!(ui.voice_grant(owner, call).unwrap(), first);
        ui.intend(Intent::Stop);
        ui.call_listening(owner, call, generation, true);
        assert!(ui.voice_grant(owner, call).is_none());
    }
}
