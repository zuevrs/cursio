//! The bridge between Cursor Agent's two stores, as a pane that goes to its other form meets it (`cursor_store`, `sessions::cursor_live`).
//!
//! Cursor Agent files one conversation in two places that do not see each other: a Thread (`cursor-agent acp`) keeps it in
//! `acp-sessions/<id>`, its own screen (`cursor-agent --resume <id>`) in `chats/<hash of the folder>/<id>`, and an id that one form does not
//! know opens an EMPTY conversation without a word (the screen) or fails with `Session ... not found` (the Thread). So a pane of Cursor Agent
//! that goes to its other form is held (`Terminal::hold_for_switch_lookup`) until the program of the old form has ended, so that its store
//! is quiet, and the conversation has been copied to where the new form looks. Only then is the new form started.
//!
//! The order of a switch, in a window of this Mac: the window makes the new pane and holds its start; the old pane is ended (its program
//! gets the hang-up); the job waits for the old shell to be gone, copies (`cursor_store::carry_in`, under the same id), and the
//! window releases the new pane with the command it was made with, or with another one when the copy could not be made (`release_for`).
//! A Computer over ssh does nothing of this: its files are not these. Nor does a window in which Cursor Agent has filed nothing of the kind
//! that is to be taken over (`cursor_store::layout_there`: a stand-in, a custom server named after it, another version of the agent): what
//! cannot be seen is left alone, and the pane does what it did before there was a bridge.

use super::*;
use crate::cursor_store::{Outcome, Way as BridgeWay};
use crate::switch_timeline::{Carried, Why};
use crate::sessions::{Product, cursor_live::Job};

/// How long what a pane says of the bridge stays on it, when the switch's card is not there to say it.
const SAYS_FOR: Duration = Duration::from_secs(8);

/// What a switch of a Cursor Agent pane carries for the bridge: which way it goes, in what folder, which program of the old pane to wait
/// for, and what the new pane starts with where the conversation cannot be taken over.
#[derive(Clone, Debug)]
pub(super) struct Bridging {
    way: BridgeWay,
    /// The folder the conversation is of, where the pane knows it: the one it was told, else the one its agent said. A screen that comes back
    /// to a Thread has its chat found by the session's id, so it goes without.
    folder: Option<PathBuf>,
    old_pid: Option<u32>,
    /// What the pane types to begin a conversation of its own in the new form (`cursor-agent` or the Thread's command with its tools).
    fresh: Option<String>,
    /// The agent as the card names it, for the words a pane says.
    who: String,
    /// Whether anything was said in the form that is left, read from the old pane before it is taken away (it is gone when the bridge has run). Of a
    /// Thread that goes to its screen: whether anything was asked in it, since the words of a screen that begins anew say which of the two cases it
    /// is (`Workspace::begins_anew_words`). Of a screen that goes to a Thread: whether the screen was used (`Workspace::screen_is_untouched`), since a
    /// screen that sent no line has no earlier session for the Thread to say it could not find (A619).
    said: bool,
}

impl Bridging {
    /// The folder the conversation is of: the new pane is started in it, so that the screen and the Thread name the same one.
    pub(super) fn folder(&self) -> Option<&PathBuf> {
        self.folder.as_ref()
    }

    /// The work of taking the session `id` over, or none where this window has no store of Cursor Agent to look in.
    pub(super) fn job_for(&self, id: &str) -> Option<Job> {
        Job::new(self.way, self.folder.clone(), id.to_string(), self.old_pid)
    }
}

/// What a pane that was held for the bridge is released with, by what the bridge did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Release {
    /// The pane begins a conversation of its own, with the command it was given for that, and lets go of the session.
    pub(super) fresh: bool,
    /// The new Thread says that it began anew (`Terminal::begins_anew`).
    pub(super) begins_anew: bool,
    /// What the pane says, in plain words, once the new form is up.
    pub(super) says: Option<String>,
}

/// What is done for each of the four things the bridge says (`Outcome`), for the way the pane goes.
///
/// A conversation that is there in the new form's store (`Copied`, `AlreadyThere`) is gone back to. Where the old form had nothing to bring
/// (`NothingToCopy`) the new one begins anew: a Thread says it has begun anew, and a screen says so in words, since it would open as empty
/// as one that was asked for a session it does not know, in the words that a switch says for a Thread with nothing written (`Workspace::begins_anew_words`,
/// for what was `said`): one fact has one voice (b707). A Thread that comes from a screen that nobody used says nothing of a beginning (`said` is false:
/// a plain new Thread, A619), as a switch does not either. Where the copy was refused (`Refused`), a Thread is not started on a session it
/// cannot load (which would end in the agent's own `Session ... not found`): a Thread of its own begins and says why, and the conversation
/// stays in the agent's screen, which the card's way back still opens. A screen that cannot be given the conversation is still started on the
/// session (the agent may know something of it) and says that it may open empty and that the Thread has the conversation.
pub(super) fn release_for(way: BridgeWay, outcome: &Outcome, who: &str, said: bool) -> Release {
    match (way, outcome) {
        (_, Outcome::Copied | Outcome::AlreadyThere) => Release { fresh: false, begins_anew: false, says: None },
        (BridgeWay::ToThread, Outcome::NothingToCopy) => Release { fresh: true, begins_anew: said, says: None },
        (BridgeWay::ToScreen, Outcome::NothingToCopy) => Release {
            fresh: true,
            begins_anew: false,
            says: Some(Workspace::begins_anew_words(who, said)),
        },
        (BridgeWay::ToThread, Outcome::Refused(words)) => Release {
            fresh: true,
            begins_anew: true,
            says: Some(tr_f!("{words} A new Thread began; the earlier messages are still in its screen.", words = words)),
        },
        (BridgeWay::ToScreen, Outcome::Refused(words)) => Release {
            fresh: false,
            begins_anew: false,
            says: Some(tr_f!("{words} The screen may open empty; the Thread still has its messages.", words = words)),
        },
    }
}

/// The bridge's words go after the words that the switch already holds for the pane, and a sentence that is there already is not said again: where the
/// switch and the bridge both find out that the Thread had nothing written, the person reads it once (b707).
pub(super) fn join_says(held: &mut Option<String>, words: String) {
    match held {
        Some(said) if said.contains(&words) => {}
        Some(said) => {
            said.push(' ');
            said.push_str(&words);
        }
        None => *held = Some(words),
    }
}

/// What the file of starts says of a switch that the bridge carried out (`switch_carry`): the conversation was copied or was there already, there was none to copy (nothing was said in the form
/// that is left, or something was and neither store holds it), or the copy was refused.
pub(super) fn carried_by(outcome: &Outcome, said: bool) -> (Carried, Why) {
    match outcome {
        Outcome::Copied | Outcome::AlreadyThere => (Carried::Yes, Why::Found),
        Outcome::NothingToCopy if said => (Carried::No, Why::FileMissing),
        Outcome::NothingToCopy => (Carried::Nothing, Why::NothingAsked),
        Outcome::Refused(_) => (Carried::No, Why::Other),
    }
}

impl Workspace {
    /// What the switch of pane `id` to `input` carries for the bridge, when the pane is a Cursor Agent of this Mac that goes to its other
    /// form and Cursor Agent has filed what that form is to be given (`cursor_live::can_bridge`: where it has not, the pane does what it did
    /// before). It is read before the old pane is taken away, as it is read from it.
    pub(super) fn bridging_for(&self, id: PaneId, input: &str, cwd: Option<&PathBuf>, cx: &gpui_kit::App) -> Option<Bridging> {
        if self.machine.is_some() {
            return None;
        }
        let switch = self.switch_of(id, cx).or_else(|| self.switch_on_its_way(id, cx)).filter(|switch| switch.product == Product::Cursor)?;
        let to = agents::form_of(input.trim());
        if to == switch.from {
            return None;
        }
        // The folder the screen runs in is the folder of its chat: the pane's own, else the one the Thread's agent said it works in (a pane
        // that was started with no folder, or whose program could not be looked at, does not know its own).
        let folder = cwd.cloned().or_else(|| switch.cwd.clone()).or_else(|| {
            let terminal = self.panes.get(&id)?.terminal.read(cx);
            terminal.chat().and_then(crate::chat::ChatLog::folder)
        });
        let (way, fresh) = match to {
            agents::Form::Chat => {
                let recorded = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat_command().map(str::to_string));
                let fresh = self
                    .chat_command_for(switch.product, recorded.as_deref(), None)
                    .map(|command| format!("{}\r", agents::with_chat_tools(&command, self.tools_for_line(folder.as_deref(), &command))));
                (BridgeWay::ToThread, fresh)
            }
            _ => (BridgeWay::ToScreen, switch.product.terminal(None).map(|command| format!("{command}\r"))),
        };
        // A Thread that goes to the screen names the screen's folder, so it needs the folder; no bridge is made where it is not known.
        if (way == BridgeWay::ToScreen && folder.is_none()) || !crate::sessions::cursor_live::can_bridge(way) {
            return None;
        }
        // Read here, from the old pane, because the pane is gone when the bridge has run: the words of a screen that begins anew name which case it is,
        // and a screen that nobody used goes to a Thread that says nothing of a beginning (`Bridging::said`).
        let said = match way {
            BridgeWay::ToScreen => self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).is_some_and(crate::chat_states::something_was_asked),
            BridgeWay::ToThread => !self.screen_is_untouched(id, cx),
        };
        Some(Bridging { way, folder, old_pid: self.session.shell_pid(id), fresh, who: switch.product.name().to_string(), said })
    }

    /// What a pane is while its switch is on its way and the window has not yet learned what runs in it: the screen's program is named a little later
    /// than the screen draws, and on a loaded machine that is seconds, in which a line can be typed on the screen and the person can press back. The
    /// card knows the agent and the form that is being opened, which is the form the pane is in, so a press that goes back from there carries the
    /// conversation as one from a pane that is known does; without it the Thread came back WITHOUT the line that was typed on the screen. A pane that
    /// is not switched has no card to say it.
    pub(super) fn switch_on_its_way(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Switch> {
        let pane = self.panes.get(&id)?;
        let held = pane.switching.as_ref()?;
        let terminal = pane.terminal.read(cx);
        Some(Switch {
            product: Product::named(&held.agent)?,
            from: held.to,
            session: terminal.session().map(str::to_string),
            working: false,
            cwd: terminal.cwd.clone(),
        })
    }

    /// Runs the bridge for the held pane `new` where the session is known, and releases the pane when it has run. The work is done off the
    /// window's thread: it waits for the old program to end, which is up to a few seconds.
    pub(super) fn bridge_switched_pane(&mut self, new: PaneId, bridging: Bridging, job: Job, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let outcome = cx.background_executor().spawn(async move { job.run() }).await;
            let _ = this.update(cx, |this, cx| this.release_after_bridge(new, &outcome, &bridging, None, None, cx));
        })
        .detach();
    }

    /// Releases the pane `id`, which was held for the bridge, by what the bridge did (`release_for`). `resume` and `session` are what the
    /// pane goes back to where the bridge let that stand: the command with the session in it, and the session (a pane that was given both
    /// when it was made passes none).
    pub(super) fn release_after_bridge(
        &mut self,
        id: PaneId,
        outcome: &Outcome,
        bridging: &Bridging,
        resume: Option<String>,
        session: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if !self.panes.contains_key(&id) {
            return;
        }
        let release = release_for(bridging.way, outcome, &bridging.who, bridging.said);
        let (carried, why) = carried_by(outcome, bridging.said);
        Self::note_carry(id, carried, why);
        let (input, session) = if release.fresh { (bridging.fresh.clone(), None) } else { (resume, session) };
        if let Some(words) = release.says.clone() {
            // The card of a switch says it once, when it goes out; a pane that has none says it as a note, with no mark as the card has none: these words tell what
            // happened to the earlier messages, which is neither a success (a tick) nor a fault (a triangle).
            match self.panes.get_mut(&id).and_then(|pane| pane.switching.as_mut()) {
                Some(switching) => join_says(&mut switching.then_says, words),
                None => self.say_plain_for(id, words, SAYS_FOR, cx),
            }
        }
        #[cfg(test)]
        {
            if tests::keeps_the_release(id, &release, input.as_deref(), session.as_deref()) {
                return;
            }
        }
        let Some(pane) = self.panes.get(&id) else {
            return;
        };
        pane.terminal.update(cx, |terminal, cx| {
            if release.fresh {
                terminal.lets_go_of_session();
            }
            if release.begins_anew {
                terminal.begins_anew();
                terminal.says_why_anew(why);
            }
            terminal.finish_switch_lookup(input, session, cx);
        });
        cx.notify();
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "cursor_bridge_window_tests.rs"]
mod window_tests;

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::cell::RefCell;

    /// What a test that does not want a program started in a pane (a real shell on a pseudo-terminal, which a test of this Mac does not
    /// start) is told of each release instead: the pane, what it was released with, the command it would type and the session it keeps.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Kept {
        pub pane: PaneId,
        pub release: Release,
        pub input: Option<String>,
        pub session: Option<String>,
    }

    thread_local! {
        static KEPT: RefCell<Option<Vec<Kept>>> = const { RefCell::new(None) };
    }

    /// Holds the releases of this thread back, for as long as the guard lives: they are written down and nothing is started.
    pub(crate) struct KeepGuard;

    pub(crate) fn keep_releases() -> KeepGuard {
        KEPT.with(|kept| *kept.borrow_mut() = Some(Vec::new()));
        KeepGuard
    }

    impl KeepGuard {
        pub(crate) fn releases(&self) -> Vec<Kept> {
            KEPT.with(|kept| kept.borrow().clone().unwrap_or_default())
        }
    }

    impl Drop for KeepGuard {
        fn drop(&mut self) {
            KEPT.with(|kept| *kept.borrow_mut() = None);
        }
    }

    pub(super) fn keeps_the_release(pane: PaneId, release: &Release, input: Option<&str>, session: Option<&str>) -> bool {
        KEPT.with(|kept| match kept.borrow_mut().as_mut() {
            Some(list) => {
                list.push(Kept { pane, release: release.clone(), input: input.map(str::to_string), session: session.map(str::to_string) });
                true
            }
            None => false,
        })
    }

    fn refused(words: &str) -> Outcome {
        Outcome::Refused(words.to_string())
    }

    #[test]
    fn a_conversation_that_is_there_in_the_new_form_is_gone_back_to_whichever_way_it_got_there() {
        for way in [BridgeWay::ToScreen, BridgeWay::ToThread] {
            for outcome in [Outcome::Copied, Outcome::AlreadyThere] {
                let release = release_for(way, &outcome, "Cursor Agent", false);
                assert_eq!(release, Release { fresh: false, begins_anew: false, says: None }, "{way:?} {outcome:?}");
            }
        }
    }

    #[test]
    fn a_thread_with_nothing_to_go_back_to_begins_anew_and_a_screen_says_it_in_the_words_of_the_switch() {
        // Mended to the new fact (A619, `fix231`): the Thread says that it began anew only for a screen that was used (`said`). This pinned the line for a
        // screen that nobody typed into, which has no earlier session to lose: that Thread is a plain new one.
        let thread = release_for(BridgeWay::ToThread, &Outcome::NothingToCopy, "Cursor Agent", true);
        assert_eq!(thread, Release { fresh: true, begins_anew: true, says: None }, "the Thread's own line says that it began anew");
        let plain = release_for(BridgeWay::ToThread, &Outcome::NothingToCopy, "Cursor Agent", false);
        assert_eq!(plain, Release { fresh: true, begins_anew: false, says: None }, "a screen that nobody used goes to a Thread that says nothing");
        // Mended to the new fact (b707): these were "Cursor Agent began a new session: the Thread had nothing written yet to go back to.", a second voice for
        // what a switch already says (fix174 t3) when it finds the same out; the pin of the two being one is `switch_unwritten_tests`.
        for said in [false, true] {
            let screen = release_for(BridgeWay::ToScreen, &Outcome::NothingToCopy, "Cursor Agent", said);
            assert!(screen.fresh && !screen.begins_anew, "{screen:?}");
            let words = screen.says.expect("a screen that begins anew says so: it looks the same as one that lost the conversation");
            assert_eq!(words, Workspace::begins_anew_words("Cursor Agent", said));
        }
    }

    #[test]
    fn a_refused_copy_is_told_in_plain_words_and_never_ends_in_the_agents_own_session_not_found() {
        let cause = refused("Cursor Agent cannot open its earlier messages in a Thread: its folder is a link, which is left alone.");
        let thread = release_for(BridgeWay::ToThread, &cause, "Cursor Agent", false);
        assert!(thread.fresh && thread.begins_anew, "a Thread on a session that it cannot load is not started: {thread:?}");
        let words = thread.says.expect("the cause is said");
        assert!(words.contains("its folder is a link"), "{words}");
        assert!(words.contains("still in its screen"), "the way to the screen is told: {words}");
        assert!(!words.contains("not found") && !words.contains("Invalid params"), "{words}");

        let cause = refused("Cursor Agent's screen cannot be given the earlier messages of this Thread: Cursor Agent is still writing to it.");
        let screen = release_for(BridgeWay::ToScreen, &cause, "Cursor Agent", false);
        assert!(!screen.fresh, "the screen is still started on the session, which the agent may know something of: {screen:?}");
        let words = screen.says.expect("the cause is said");
        assert!(words.contains("still writing to it") && words.contains("the Thread still has its messages"), "{words}");
    }
}
