//! A sign-in, or an install, that the first screen started comes back to it: the card is shown again when the program of that tab ends.
//!
//! Sign in on the card opens the agent's own sign-in in a tab of its own and the card goes away, as it covers the window. This is what
//! brings it back. So does `Install in a terminal` (b4741): the line is typed into a new tab and NOT run, the person runs it, and the tab is watched the same
//! way: a shell that is still at its prompt is not an end (`Course::Starting`), so a person who never presses Return brings nothing back, and one who runs
//! the line has the card back, with the agent looked for again, when its program gives the front back to the shell, or when the shell says that its command is
//! over (`Seen::Command`: the word of a line that ended between two looks of the server at the pane, about 0.7 s apart, and of a pipe such as `curl … | bash` whose
//! first program ends while the rest goes on, which no look sees in front). A shell that says nothing of its commands (not zsh, bash or fish, or the integration
//! switched off) brings such a line back by nothing, and the palette's `Set up agents` is what is left, which the card says. It listens to ONE pane, the tab that was opened, and to nothing else: no timer and no polling, and nothing that is kept
//! once the pane is gone, so a tab that the person closes before the program ends, or a window that is closed, ends the wait with it and
//! nothing is shown. The pane does not end when the program does (the shell stays, at its prompt), so "over" is the program that was in
//! front giving the front back to the shell, or the pane's own end.
//!
//! What it does then is as little as it can: the card is asked again about that agent (a fresh look, as Set Up Agents does) and shows how
//! the agent stands now, signed in or still signed out; a card that is already showing is not opened a second time and does not take the
//! keyboard; and each sign-in comes back once, however many are going on.

use super::*;
use crate::layout::PaneId;
use crate::terminal::{Terminal, TerminalEvent};
use crate::welcome::Agent;
use crate::welcome_ui::Left;

/// What is in front in the tab: its shell at the prompt, or a program that the shell started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Front {
    Shell,
    Program,
}

impl Front {
    /// What a pane says runs in it, by the name that the tab and the rail use (`procinfo`).
    pub(super) fn of(process: &str) -> Front {
        if crate::procinfo::is_shell(process) { Front::Shell } else { Front::Program }
    }
}

/// What was seen of the pane that the sign-in runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seen {
    /// What is in front now.
    Front(Front),
    /// The shell said that a command it ran is over (`OSC 133;D` after the command's start, `TerminalEvent::CommandEnded`; the shell integration is on in
    /// zsh, bash and fish unless the person switched it off). It is the one word of a line that ended between two looks of the server at the front, and of
    /// a pipe such as `curl … | bash`, whose first program (the one the pane names, the leader of its group) ends while the rest goes on: nothing is in front
    /// that has a name then. The tab is the one that was opened for this line, so the end of a command is the end of the line, unless the person ran
    /// another in it first, and then the card comes back early.
    Command,
    /// The pane's own program, the shell, ended.
    Ended,
}

/// How far a sign-in has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Course {
    /// Its line was typed (or is about to be) and only the shell has been seen in front: the tab's shell is still starting, and a shell at
    /// its prompt is not yet a program that has ended.
    Starting,
    /// The program has been seen in front.
    Running,
    /// The program has ended, or the pane has. Nothing takes a sign-in out of it: it comes back once.
    Over,
}

impl Course {
    pub(super) fn after(self, seen: Seen) -> Course {
        match (self, seen) {
            (Course::Over, _) | (_, Seen::Ended | Seen::Command) => Course::Over,
            (Course::Starting, Seen::Front(Front::Program)) => Course::Running,
            (Course::Running, Seen::Front(Front::Shell)) => Course::Over,
            (course, Seen::Front(_)) => course,
        }
    }
}

/// One sign-in that is waited for: the agent, the pane it runs in, what the card held when it was left, how far it has got, and the
/// listening to that pane (which ends with this value, or with the pane).
pub(super) struct Watch {
    agent: Agent,
    pane: PaneId,
    left: Left,
    course: Course,
    /// Whether the line that runs in the tab installs the agent (and not signs it in): the card that comes back says that the install did not finish where the agent is still not here (b5344).
    install: bool,
    _heard: Subscription,
}

impl Shell {
    /// Waits for the program of the tab that `pane` is the pane of (a sign-in that the card started, or its install where `install` is set) to end, and brings the card back then.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn watch_sign_in(
        &mut self,
        agent: Agent,
        left: Left,
        pane: PaneId,
        install: bool,
        terminal: &Entity<Terminal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A tab that was closed has nothing to wait for: its watch goes too (it would never hear of anything).
        let workspace = self.local();
        self.sign_ins.retain(|watch| workspace.read(cx).has_pane(watch.pane));
        let heard = cx.subscribe_in(terminal, window, move |shell, terminal, event: &TerminalEvent, window, cx| {
            let seen = match event {
                TerminalEvent::Title => terminal.read(cx).process.as_deref().map(|process| Seen::Front(Front::of(process))),
                TerminalEvent::CommandEnded => Some(Seen::Command),
                TerminalEvent::Exited(_) => Some(Seen::Ended),
                _ => None,
            };
            if let Some(seen) = seen {
                shell.sign_in_seen(pane, seen, window, cx);
            }
        });
        self.sign_ins.push(Watch { agent, pane, left, course: Course::Starting, install, _heard: heard });
    }

    /// Something was seen of the pane of a sign-in: when that is the end of it, the card comes back.
    fn sign_in_seen(&mut self, pane: PaneId, seen: Seen, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.sign_ins.iter().position(|watch| watch.pane == pane) else { return };
        // A tab that the person closed first has no end to wait for, even if its terminal is still being held by something (the pane's
        // own end is never this: the pane is closed by it before it is heard here).
        if seen != Seen::Ended && !self.local().read(cx).has_pane(pane) {
            self.sign_ins.remove(at);
            return;
        }
        let course = self.sign_ins[at].course.after(seen);
        self.sign_ins[at].course = course;
        if course == Course::Over {
            // Taken out first: this sign-in comes back once, and its listening ends with it.
            let watch = self.sign_ins.remove(at);
            self.sign_in_over(watch.agent, watch.left, watch.install.then_some(watch.pane), window, cx);
        }
    }

    /// The sign-in of `agent` is over, or its install where `installed_in` is the tab it ran in. What was known of the agent is forgotten, so that the card's look at the agents finds out how it
    /// stands now. The card that is showing (the person opened it meanwhile, or another sign-in has brought it) is asked again and
    /// otherwise left as it is; without one a new card is opened, with the switch as the person left it. After an install the card is told which one it was, and the tab, if it is still open: where
    /// the look then finds no program of the agent it says that the install did not finish and has the door to that tab (b5344).
    fn sign_in_over(&mut self, agent: Agent, left: Left, installed_in: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) {
        crate::firstrun::forget(agent);
        let tab = installed_in.filter(|pane| self.local().read(cx).has_pane(*pane));
        if let Some(card) = self.welcome.clone() {
            card.update(cx, |card, cx| {
                if installed_in.is_some() {
                    card.tried_install(agent, tab, cx);
                }
                card.ask_again(agent, cx)
            });
            return;
        }
        self.open_welcome(window, cx);
        if let Some(card) = self.welcome.clone() {
            card.update(cx, |card, cx| {
                card.back_from(left, cx);
                if installed_in.is_some() {
                    card.tried_install(agent, tab, cx);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests;

// These run in GPUI's test context, which the kit has only with its test support: the offscreen shape.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
