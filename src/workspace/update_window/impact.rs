//! What the restart of the update would end, read from the panes of the window and its agent windows, and what a press does about what the person was shown of it (`restart_impact`).
//!
//! The press of a restart that keeps the panes asks first where something would still end (the quick terminal's program, or, in a window that holds its panes itself, every Thread and program that
//! runs); the press of a restart that ends the panes is the answer to the card's own sentence, which says what it ends. Either way the impact is read again at the press and again at the last look
//! before anything is moved (`update_boundary_holds`), and each is compared with what the person was shown item by item: a Thread that began since, a program or a login that took the place of the one that
//! was shown in the same pane or in the quick terminal's shell (told by the moment it came in front, by the lines that the shell said were over since, by the server's word that another program took the front
//! where the shell marks no lines, and for a Thread by its session where it says one),
//! an impact that can no longer be read, or one that can be read after the card said it could not, is asked about anew, with the count the same or not. The first list that can be read is shown once,
//! and a press after it is the answer.

use super::*;
use crate::restart_impact::{self, Impact, Item, Kind, QUICK_TERMINAL, Told};
use crate::session::{Condition, Holder};
use std::collections::BTreeSet;
use std::time::Instant;

/// What a press that begins the restart does, and what the card holds of the question after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Step {
    pub(super) leave: Leave,
    /// When the card asked, as the card keeps it (`Inside::asked`): none for a restart that ends the panes, whose card shows what ends in its sentence and has no second button.
    pub(super) asked: Option<Duration>,
    /// What the person is now shown of what ends (`Inside::shown`).
    pub(super) shown: Option<Impact>,
    /// The question as the press found it, once a new risk had taken the old answer away: what a restart that the comments hold back puts back.
    pub(super) kept: Option<Duration>,
}

/// What a press that begins the restart does, from how far the update has got (`phase`), which kind of restart it is (`end_panes`), what the person was shown of what ends (`shown`), when the card asked
/// (`asked`), the window's clock (`now`) and what would end now (`impact`). It is `leave_step` with the risk read by item: what was answered stands only for what was shown, and a restart that
/// ends something new asks again from its own press, whatever was answered before.
pub(super) fn press_step(phase: Option<&Phase>, end_panes: bool, shown: Option<&Impact>, asked: Option<Duration>, now: Duration, impact: Impact) -> Step {
    let told = restart_impact::told(shown, &impact);
    // What would end is not all of what was shown: the answer to the question before is no answer to this one.
    let asked = if told == Told::More { None } else { asked };
    let ask = match told {
        Told::Nothing => false,
        // The card of a restart that ends the panes says what it ends, so a press on it after it was shown is the answer; a restart that keeps them asks first.
        Told::All => !end_panes,
        Told::More => true,
    };
    let (leave, after) = leave_step(phase, asked, now, ask);
    let shown = if leave == Leave::Ask { Some(impact) } else { shown.cloned() };
    Step { leave, asked: if end_panes { None } else { after }, shown, kept: asked }
}

/// The card lists counts by kind. A redraw with the same counts cannot tell the person
/// that a different program would end. Keep the identities for the next press to check.
pub(super) fn refresh_shown(shown: &mut Option<Impact>, now: Impact) {
    if let (Some(previous @ Impact::Known(_)), Impact::Known(_)) = (shown.as_ref(), &now)
        && [Kind::Thread, Kind::Terminal, Kind::Remote].into_iter().all(|kind| previous.count(kind) == now.count(kind))
    {
        return;
    }
    *shown = Some(now);
}

/// What the card says while it asks about a restart that keeps the panes: the words that it has always had for a program of the quick terminal where that is all that ends, and what ends where it is more.
pub(super) fn held_words(shown: Option<&Impact>) -> String {
    match shown {
        Some(shown) if !shown.only_quick_terminal() => shown.words().unwrap_or_else(|| tr!(HELD_WORDS).to_string()),
        _ => tr!(HELD_WORDS).to_string(),
    }
}

impl Workspace {
    /// What the restart would end now. The program of the quick terminal's shell always ends (the app hangs it up as it quits). The Threads and the programs that run in the panes end with a restart that
    /// ends the panes (`end_panes`), and with any restart of a window that holds its panes itself, where no server outlives it. A shell at its prompt holds nothing and is not named. Where the panes are
    /// to end and the server that holds them cannot be reached, it may hold more than this window knows of, and the impact is unknown.
    pub(super) fn restart_impact(&self, end_panes: bool, cx: &gpui_kit::App) -> Impact {
        let mut items = BTreeSet::new();
        if self.update_ends_a_program(cx) {
            items.insert(
                Item::new(Kind::Terminal, QUICK_TERMINAL)
                    .begun(self.quick_program_began(cx))
                    .with_lines_over(self.quick_lines_over(cx))
                    .with_front_swaps(self.quick_front_swaps(cx)),
            );
        }
        // A window that holds its panes itself ends them with every restart (`update_holds_its_panes`).
        let ends_panes = end_panes || self.update_holds_its_panes();
        if ends_panes {
            if end_panes && self.session.persistent() && self.session.condition() != Condition::Up {
                return Impact::Unknown;
            }
            items.extend(self.live_items(cx));
            for window in self.agent_window_workspaces() {
                items.extend(window.read(cx).live_items(cx));
            }
        }
        Impact::known(items)
    }

    /// When the program that runs in the shell of the quick terminal came in front of it. The shell keeps its identity when that program ends and another takes its place, so the moment is what tells the
    /// program that the person was shown from the one that runs now (`Item::began`).
    fn quick_program_began(&self, cx: &gpui_kit::App) -> Option<Instant> {
        self.update.panel.as_ref().and_then(|panel| panel.upgrade()).and_then(|terminal| terminal.read(cx).program_started())
    }

    /// How many command lines the shell of the quick terminal has said were over. The same program that the next line began has the moment of the first (`quick_program_began`), and only this tells the two runs apart.
    fn quick_lines_over(&self, cx: &gpui_kit::App) -> u32 {
        self.update.panel.as_ref().and_then(|panel| panel.upgrade()).map_or(0, |terminal| terminal.read(cx).commands_ended())
    }

    /// How many times the server said that another program took the front of the quick terminal's shell. The same program that the next line began under a shell that marks none of its lines has the moment
    /// and the lines of the first, and only the server's record of which program is in front tells the two runs apart (`Item::front_swaps`).
    fn quick_front_swaps(&self, cx: &gpui_kit::App) -> u32 {
        self.update.panel.as_ref().and_then(|panel| panel.upgrade()).map_or(0, |terminal| terminal.read(cx).front_swaps())
    }

    /// Whether this window holds its panes itself: it is a person's own window, and no server outlives it, so every restart ends them. A test's window and a script's is no one's own (`own_run`), and its
    /// session is a stand-in that holds nothing for long: it is the server's panes that the card has always spoken of there, unless a test says it is a person's own (`OwnRun`).
    pub(super) fn update_holds_its_panes(&self) -> bool {
        (crate::update_check::own_run() || says_it_is_own()) && matches!(self.session.holder(), Holder::ThisWindow)
    }

    /// Whether a program runs in front of a Terminal that this restart ends because this window holds its panes itself, in this window or in a window that holds an agent taken out of it: a command,
    /// an editor, a build, or a login on another computer. A start that nobody pressed for waits for it as it waits for an agent at work, and the card says so (`Held::programs`); where a server holds the
    /// panes the same program stays with it and holds nothing back.
    pub(super) fn update_ends_a_terminal_program(&self, cx: &gpui_kit::App) -> bool {
        if !self.update_holds_its_panes() {
            return false;
        }
        let ends = |items: Vec<Item>| items.iter().any(|item| matches!(item.kind, Kind::Terminal | Kind::Remote));
        ends(self.live_items(cx)) || self.agent_window_workspaces().iter().any(|window| ends(window.read(cx).live_items(cx)))
    }

    /// The panes of this window that hold something that ending them would stop, each by its identity (`alive_in` counts the same ones): a Thread that is up, a program that runs in front of the shell,
    /// an agent that works or waits. The pane number is only the server's, so the Computer is part of the identity, and so is the moment that a program came in front of its shell.
    fn live_items(&self, cx: &gpui_kit::App) -> Vec<Item> {
        let agents = self.agents(cx);
        let machine = self.machine.as_deref().unwrap_or("");
        let mut out = Vec::new();
        for (id, pane) in &self.panes {
            let terminal = pane.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost || terminal.chat().is_some_and(|log| log.over) {
                continue;
            }
            let thread = terminal.chat().is_some();
            if !(thread || terminal.running_for().is_some() || !self.busy_among(&agents, &[*id], cx).is_empty()) {
                continue;
            }
            let kind = if thread {
                Kind::Thread
            } else if terminal.process.as_deref().is_some_and(restart_impact::is_remote_login) {
                Kind::Remote
            } else {
                Kind::Terminal
            };
            // A pane keeps its number when the program in front of its shell ends and another takes its place, and so does the Thread of a program that ended and was begun again in the same shell: what runs there
            // is told by when it came in front of the shell as well, and stays the same for as long as it runs.
            // The same running agent may open a different conversation without leaving its pane. Bind the confirmation to the session we saw, including a first identification after the card opened.
            let key = match terminal.session().filter(|name| !name.is_empty()) {
                Some(session) => format!("{machine}/{id}/session/{session}"),
                None => format!("{machine}/{id}"),
            };
            // A program of the same name that the next command line began tells nothing by its pane, its moment or a session that was never said: the lines that the shell said were over do, and nothing that the
            // program prints, titles or says of its state changes them. Where the shell marks none, and the command is the same too, the server's word that another program took the front does
            // (`Terminal::front_swaps`): it tells them by the group each leads and not by what they are called or were started with, and it stands still for as long as one program runs.
            out.push(
                Item::new(kind, key)
                    .begun(terminal.program_started())
                    .with_lines_over(terminal.commands_ended())
                    .with_front_swaps(terminal.front_swaps()),
            );
        }
        out
    }

    /// A start that nobody pressed for (`update_auto`) is not the person's press, and what the card asked a while ago was asked of the person: a look that comes later (a window that goes out of sight
    /// again, or a wait for a quiet moment that the person began with `Update when idle` after the card had asked) must never take the clock of that question for a yes, because a question that nobody
    /// answers is not answered by the next look. The clock is put aside here, so that `press_step` asks again where something would still end, and goes on at once where nothing would.
    pub(super) fn update_start_unasked(&mut self) {
        if let Some(inside) = self.update.inside.as_mut() {
            inside.asked = None;
        }
    }

    /// The last look before the restart ends or starts anything (`update_inside_go`): whether what would end now is all that the person was shown, item by item: a program, a login or a Thread that took the
    /// place of the one that was shown in the same pane (or in the quick terminal's shell) is not it, whatever the count (`Item::began`). Where it is not, what is shown is made what ends now, so
    /// that the card says it when it asks again (`update_asks_again`). The words that only the windows hold (text that was changed and not saved, review comments, the words of a call that were not sent,
    /// the words that a dictation kept) go with a quit that asks nothing, and the person's yes was for those that stood when it was said (`Inside::confirmed`): what stands now is compared with them
    /// draft by draft and not by count (`restart_drafts`), in this window and in the windows of the agents that were taken out of it. A draft that came since, words that were written over at the same
    /// count and a draft of another window are not covered by the yes, and the restart is stopped for the press that asks about them; a comment that was confirmed and stands as it was is no reason to
    /// stop (the yes leaves it in the window until it quits: `comments_given_up` takes only its files), and neither is a draft that went away.
    pub(super) fn update_boundary_holds(&mut self, end_panes: bool, cx: &gpui_kit::App) -> bool {
        let drafts_are_news = self.update_drafts_new(cx);
        let impact = self.restart_impact(end_panes, cx);
        let Some(inside) = self.update.inside.as_mut() else { return false };
        let more_ends = restart_impact::told(inside.shown.as_ref(), &impact) == Told::More;
        if more_ends {
            inside.shown = Some(impact);
        }
        !(drafts_are_news || more_ends)
    }

    /// The restart that was about to begin is stopped at its last look because more would end than the person was shown, or because words that only the windows hold were not part of the yes: the card is at
    /// its button again, with what ends now in its words where something does, and the next press is the answer to them (or asks about those words afresh). Nothing was ended and no program was started.
    /// A start that began by itself for a wait that the person asked for (`Update when idle`) does not end that wait where the stop was for words that only the windows hold, which such a start never asks about
    /// but waits for (`update_auto`): it goes on, and the card says what it waits for now. Where the card asks about what ends, the wait is over, as it is where the card asks at the press (`Leave::Ask`).
    /// A start that the switch began, with the window out of sight, is looked at again soon whatever stopped it, so that a stop that nobody saw is not where the update ends.
    pub(super) fn update_asks_again(&mut self, end_panes: bool, cx: &mut Context<Self>) {
        let now = crate::widgets::clock_elapsed();
        let waited = self.update.inside.as_mut().and_then(|inside| inside.waited.take());
        if let Some(inside) = self.update.inside.as_mut()
            && let Some(language) = inside.readied
        {
            inside.phase = Phase::Ready(language);
            // The card asks about what the restart ends (a program of the quick terminal, a Thread) only where something would: a restart that was stopped for the words that only the windows hold has no
            // such question, and the next press asks about those words in the window's own words, as any press does.
            inside.asked = (!end_panes && inside.shown.as_ref().is_some_and(|shown| !shown.is_nothing())).then_some(now);
        }
        self.update.when_idle = None;
        let asks = self.update.inside.as_ref().is_some_and(|inside| inside.asked.is_some());
        if let Some(quiet) = waited.filter(|_| !end_panes && !asks) {
            self.update.idle_for = quiet;
            self.update_idle_watch(cx);
        } else if waited.is_none() && !end_panes && !self.update.in_sight && self.update_goes_by_itself() {
            // A start that the switch began, with the window out of sight, was stopped at its last look. Nothing else looks again for it (the look that begins it is called by what changes, and the window
            // stays out of sight), so it looks soon: it waits for what stopped it as it waits for an agent at work, and goes on when that is gone, with no press. A question that stands on the card is
            // never taken for a yes by that look (`update_start_unasked`), and where something would still end it asks again and begins nothing.
            self.update_auto_look_again(cx);
        }
        self.update_inside_show();
        cx.notify();
    }
}

#[cfg(test)]
thread_local! {
    /// Whether a test says that its window is a person's own, for the one decision that a window of that kind takes differently: it holds its panes itself (`update_holds_its_panes`).
    static OWN_RUN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A test says that its window is a person's own for as long as this value lives. Nothing else of `own_run` changes, so no file, account or network of a person is reached: only what a restart ends.
#[cfg(test)]
pub(super) struct OwnRun;

#[cfg(test)]
impl OwnRun {
    pub(super) fn begins() -> OwnRun {
        OWN_RUN.with(|own| own.set(true));
        OwnRun
    }
}

#[cfg(test)]
impl Drop for OwnRun {
    fn drop(&mut self) {
        OWN_RUN.with(|own| own.set(false));
    }
}

#[cfg(test)]
fn says_it_is_own() -> bool {
    OWN_RUN.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn says_it_is_own() -> bool {
    false
}
