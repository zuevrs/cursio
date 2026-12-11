//! The window's part of the clock of a start (fix105, `w1`; `crate::switch_timeline` is the clock itself and the file of its records).
//!
//! A Thread that is started (a new tab, a split, a key) and a pane that is switched to the other form (either way) are put on the clock the
//! moment their new pane is made. The window looks at the pane every `LOOK` and marks what it sees: the first row of the Thread, the
//! composer that can be used, the first screen of the agent's own form. One timer makes the looks for all the starts of the window, and each
//! of its ticks looks at the panes in front and at some of the others in turn (`Looks`). When the start ends it joins what the session server and
//! `cursio acp` noted for the pane (`switch_timeline::take`: the shell is up, the line is typed, the adapter answered) and keeps the record.
//! A start that does not end in `GIVE_UP` is kept as it is, with `done` false, and a pane that is closed first leaves nothing unless the
//! start had got somewhere. A start that ends without its last stage says why (`switch_timeline::Stopped`), from the last look at the pane.
//!
//! What the window cannot tell is told in the words of the stage: `first row` is the moment the window HAS the first row (the frame that
//! draws it follows in under 16 ms), and a Computer that is far away has no notes of the server and `cursio acp`, so its record has the
//! window's stages only.

use super::*;
use crate::switch_timeline::{self, Carried, Clock, GIVE_UP, Stage, Stopped, Way, Why};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::SystemTime;

/// How often the window looks at a pane whose start is on the clock: as often as the card that stands over a pane that is switched.
const LOOK: Duration = Duration::from_millis(33);

/// A start in a pane that is not in a tab in front is looked at on one tick of the timer in this many: the start of a pane that nobody pressed and nobody looks at does not need the times of a person's switch (about a quarter of a second
/// between two looks), and two hundred panes that are brought back after a restart were two hundred looks every 33 ms for a minute and a half, and then two hundred timers of their own.
const BEHIND_EVERY: usize = 8;
/// A start that the window began to put on the clock this long ago is the same start when the switch that made it says so a moment later
/// (`start_clock` for a pane that `spawn_pane` already put there).
const SAME_START: Duration = Duration::from_secs(5);

/// The moment of a press, on the two clocks that are used: the window's own and the computer's.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pressed {
    pub(super) at: Instant,
    pub(super) unix_ms: u64,
}

impl Pressed {
    pub(super) fn now() -> Pressed {
        Pressed { at: Instant::now(), unix_ms: switch_timeline::unix_ms() }
    }
}

/// What the window sees of a pane at one look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    /// The Thread has a row.
    pub(super) rows: bool,
    /// The agent of the Thread can be talked to.
    pub(super) ready: bool,
    /// The field of the Thread takes words: the agent is up, or it is starting and a message waits for it (build81, `b2`).
    pub(super) field: bool,
    /// The rows that stand are the preview read from the agent's file (`ChatLog::previewing`).
    pub(super) preview: bool,
    /// The replay took the place of the preview, or the preview was taken away (`ChatLog::swaps`).
    pub(super) swapped: bool,
    /// The agent's own screen is up (`switch_cover::screen_is_up`).
    pub(super) screen_up: bool,
    /// The program behind the pane is over, and the start did not come to its end before that: its card says how it ended (`Terminal::ended`).
    pub(super) over: bool,
    /// The Thread asks to be signed in before its agent starts (`ChatLog::login`): the start waits for the person.
    pub(super) login: bool,
}

/// A start on the clock.
struct Going {
    clock: Clock,
    pressed: Instant,
    /// The notes of the server and of `cursio acp` are on this computer's disk: the pane is local.
    local: bool,
    /// What the window has read of the shell that starts the agent (`ShellLook`).
    shell: ShellLook,
    /// What the window has read of the stage that the start waits at (`WaitLook`).
    waits: WaitLook,
    /// What the last look that found the pane saw of it: what the start was like when its pane went away (`Stopped`).
    last: Seen,
}

/// What the window knows of the shell that starts the agent of a pane: whether the notes of the server say it was slow (`Stage::ShellSlow`). The notes
/// are a small file that grows as a start goes on, so the window asks for their size at a look and reads them only when they have grown and until
/// they have said it, one way or the other. It asks for the size only when the folder of the notes has changed since it last did (`moved_under`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ShellLook {
    /// The server has said whether the shell was slow.
    said: bool,
    /// The size of the notes at the last look.
    size: u64,
    /// When the folder of the notes had last changed at the last time that the size was asked for: none before it was asked for at all, and `Some(None)` for a folder that was not there.
    under: Option<Option<SystemTime>>,
}

impl ShellLook {
    /// Whether the size of the notes is to be asked for, given when the folder of the notes last changed (`switch_timeline::notes_stamp`; `None` where nobody looked at the folder, and then it is asked for): not
    /// once the shell has been said, and not while the folder is as it was at the last time. A file of notes is written by putting a new one in the folder, so a folder that has not changed holds no new note.
    pub(super) fn moved_under(&mut self, folder: Option<Option<SystemTime>>) -> bool {
        let Some(now) = folder else { return true };
        if self.said || self.under == Some(now) {
            return false;
        }
        self.under = Some(now);
        true
    }

    /// Whether the notes are to be read now, given their size: not once the shell has been said, and not while nothing has been added to them.
    pub(super) fn is_to_read(&mut self, size: u64) -> bool {
        if self.said || size == self.size {
            return false;
        }
        self.size = size;
        true
    }

    /// What the notes said: `Some(true)` when the shell was slow, `Some(false)` when it was not, none while they say neither.
    pub(super) fn heard(&mut self, was_slow: Option<bool>) -> Option<bool> {
        self.said |= was_slow.is_some();
        was_slow
    }
}

/// What the window knows of the stage that the start waits at: the notes are read when they have grown (a stage came) and once at the first look, so that a start that has noted nothing yet is
/// known to wait for its shell. Like the shell's look it asks for the size of the notes only when the folder of the notes has changed since it last did (`moved_under`), and unlike it
/// it goes on for the whole start, since a stage can come after the shell has been said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct WaitLook {
    looked: bool,
    size: u64,
    /// When the folder of the notes had last changed at the last time that the size was asked for: none before it was asked for at all, and `Some(None)` for a folder that was not there.
    under: Option<Option<SystemTime>>,
}

impl WaitLook {
    /// Whether the size of the notes is to be asked for, given when the folder of the notes last changed (`switch_timeline::notes_stamp`; `None` where nobody looked at the folder, and then it is asked for): not
    /// while the folder is as it was at the last time, since a file of notes is written by putting a new one in the folder. It has no end, as `ShellLook::moved_under` has when the shell has been said.
    pub(super) fn moved_under(&mut self, folder: Option<Option<SystemTime>>) -> bool {
        let Some(now) = folder else { return true };
        if self.under == Some(now) {
            return false;
        }
        self.under = Some(now);
        true
    }

    /// Whether the notes are to be read now, given their size: at the first look, and whenever they have grown since the last.
    pub(super) fn is_to_read(&mut self, size: u64) -> bool {
        if self.looked && size == self.size {
            return false;
        }
        self.looked = true;
        self.size = size;
        true
    }
}

thread_local! {
    /// The starts that are on the clock, by the pane that is the new one. A window is one thread, and a start ends in one look that finds
    /// its end, so what is here is a few starts at most.
    static GOING: RefCell<HashMap<PaneId, Going>> = RefCell::new(HashMap::new());
}

#[cfg(test)]
thread_local! {
    /// How many timers the looks at the starts have made on a test's thread: what a window test counts to tell how many timers a window with many starts holds.
    pub(super) static TIMERS_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether the start that stands `place`th among the starts of the window is looked at on this tick of the timer: every tick for a pane in front, and for the others one tick in `BEHIND_EVERY`, which one being
/// the start's own, so that panes that were put on the clock together are not all looked at in the same frame.
fn is_looked_at(tick: usize, place: usize, in_front: bool) -> bool {
    in_front || (tick + place).is_multiple_of(BEHIND_EVERY)
}

/// What a window keeps of its looks at the starts that are on the clock: the starts of its own panes, and the one timer that looks at them.
#[derive(Default)]
pub(super) struct Looks {
    /// The panes of this window whose start is on the clock, in the order they were put there. The clock itself (`GOING`) is the thread's, and holds the starts of every window.
    panes: Vec<PaneId>,
    /// The timer's task, while it runs: it ends with the last start.
    timer: Option<Task<()>>,
    running: bool,
    /// How many times the timer has ticked: which of the panes that are not in front are looked at this time.
    ticks: usize,
}

/// Puts a start on the clock. It is a new start unless the pane is on it already from a moment ago (a Thread that `spawn_pane` began to count
/// and a switch that then says it began at the press): the press of the switch is the earlier and is the one that stays, and the pane is
/// looked at already. Whether the window must begin to look at the pane, which is when it was not looked at already.
fn register(going: &mut HashMap<PaneId, Going>, id: PaneId, new: Going, now: Instant) -> bool {
    match going.get(&id) {
        Some(old) if now.saturating_duration_since(old.pressed) < SAME_START => {
            if new.pressed <= old.pressed {
                going.insert(id, new);
            }
            false
        }
        _ => {
            going.insert(id, new);
            true
        }
    }
}

/// One look at a start, given what was seen of the pane (`None`: the pane is gone). Whether it goes on: a start that has ended is written.
fn advance(going: &mut HashMap<PaneId, Going>, id: PaneId, seen: Option<Seen>, now: Instant) -> Option<switch_timeline::Record> {
    let ended = {
        let this = going.get_mut(&id)?;
        let ms = now.saturating_duration_since(this.pressed).as_millis() as u64;
        let way = this.clock.way();
        let mut ended = seen.is_none() || ms >= GIVE_UP.as_millis() as u64;
        if let Some(seen) = seen {
            this.last = seen;
            if seen.field && way != Way::ToTerminal {
                this.clock.mark(Stage::FieldReady, ms);
            }
            if seen.rows && way != Way::ToTerminal {
                this.clock.mark(Stage::FirstRow, ms);
            }
            if (seen.preview || seen.swapped) && way != Way::ToTerminal {
                // A look that comes after the swap and never saw the rows stand says the preview was there at least that long.
                this.clock.mark(Stage::PreviewShown, ms);
            }
            if seen.swapped && way != Way::ToTerminal {
                this.clock.mark(Stage::SwapDone, ms);
            }
            if seen.ready && way != Way::ToTerminal {
                this.clock.mark(Stage::ComposerReady, ms);
            }
            if seen.screen_up && way == Way::ToTerminal {
                this.clock.mark(Stage::TuiFirstScreen, ms);
            }
            // The program behind the pane is over: nothing more comes of this start, and it is not looked at for the minute and a half that is left.
            ended |= seen.over || this.clock.has(Stage::last_for(way));
        }
        // A start that ends says how long it went on: the last mark only says how far it got (the clock lets it go when the start did come to its last stage).
        if ended {
            this.clock.lived(ms);
        }
        ended
    };
    if !ended {
        return None;
    }
    let mut finished = going.remove(&id)?;
    let taken = if finished.local { switch_timeline::take(id) } else { switch_timeline::Taken::default() };
    let silent = finished.local && taken.stages.is_empty() && taken.how.is_none();
    finished.clock.stopped_by(stopped_by(finished.last, seen.is_none(), silent));
    for (stage, at) in taken.stages {
        finished.clock.external(stage, at);
    }
    if let Some(how) = taken.how {
        finished.clock.started_as(&how);
    }
    Some(finished.clock.finish())
}

/// Why a start that has ended did not come to its last stage, from the last look that found its pane (`last`) and whether the pane was gone at the look that ended it (`gone`). A program that
/// ended before the Thread was up, or a Thread that asked to be signed in, is what the pane showed, whichever of the two ended the clock; else a pane that went away was closed, and one that was
/// still there when the time ran out was silent (`silent`: it is of this computer and no program of it noted anything) or did not come in time. What the program said of how it ended is the
/// card's and the Thread's, never the record's: the record gets a word of a closed list. A start that did come to its last stage has no cause, and the clock lets this one go (`Clock::finish`).
fn stopped_by(last: Seen, gone: bool, silent: bool) -> Stopped {
    if last.over {
        Stopped::AgentEnded
    } else if last.login {
        Stopped::SignIn
    } else if gone {
        Stopped::PaneClosed
    } else if silent {
        Stopped::Silent
    } else {
        Stopped::GaveUp
    }
}

/// Whether the start of `way` is done when the agent's own screen is up, which is what the look at the pane's screen is for.
fn looks_at_screen(way: Way) -> bool {
    way == Way::ToTerminal
}

/// Whether a pane closed at once says anything: it got as far as being asked for something.
fn worth_keeping(record: &switch_timeline::Record) -> bool {
    record.done || record.marks.len() > 3
}

impl Workspace {
    /// Puts the start of the pane `id` on the clock: a Thread that begins, or the other form of an agent that was asked for with a press at
    /// `pressed`. `early` is what was marked before the pane was there (the line chosen, the old pane let go), and the window looks at the
    /// pane from here on.
    pub(super) fn start_clock(&mut self, id: PaneId, way: Way, agent: &str, pressed: Pressed, early: &[(Stage, Instant)], cx: &mut Context<Self>) {
        let mut clock = Clock::press(way, agent, pressed.unix_ms);
        for &(stage, at) in early {
            clock.mark(stage, at.saturating_duration_since(pressed.at).as_millis() as u64);
        }
        // A Thread that goes back to a session has the agent's replay in its start: its record says so, and is read apart from a new Thread's.
        if self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).thread_goes_back_to().is_some()) {
            clock.goes_back_to_a_session();
        }
        let going = Going { clock, pressed: pressed.at, local: self.machine.is_none(), shell: ShellLook::default(), waits: WaitLook::default(), last: Seen::default() };
        if GOING.with(|all| register(&mut all.borrow_mut(), id, going, Instant::now())) {
            if !self.start_looks.panes.contains(&id) {
                self.start_looks.panes.push(id);
            }
            self.watch_start(cx);
        }
    }

    /// The word of the agent that a line typed into a new pane starts as a Thread, when it does: `cursio acp ... -- AGENT`.
    pub(super) fn thread_agent_of(input: &str) -> Option<String> {
        let command = crate::agents::acp_command_of(input)?;
        let words: Vec<String> = command.split_whitespace().map(str::to_string).collect();
        let product = crate::accounts::product_for_command(&words, "");
        Some(product.map_or("agent", |product| product.spec().key).to_string())
    }

    /// Marks `stage` on the start of the pane `id` as of now, when the pane is on the clock: for what only the window can say as it happens and that no look at the pane
    /// tells (the rows that were read from the agent's own record have just been put on the Thread, `thread_at_once`). The first time of a stage is its time.
    pub(super) fn mark_start(id: PaneId, stage: Stage) {
        GOING.with(|all| {
            if let Some(going) = all.borrow_mut().get_mut(&id) {
                going.clock.mark(stage, Instant::now().saturating_duration_since(going.pressed).as_millis() as u64);
            }
        });
    }

    /// Says what the press that began the start of the pane `id` carried of the earlier messages, and why (`switch_carry`): the row that the start ends in has it as `carried` and `why`. The last
    /// word said stays, so that a press that is found, after the agent was asked, to have lost them says it after the press that thought it had not. A pane that is not on the clock keeps nothing.
    pub(super) fn note_carry(id: PaneId, carried: Carried, why: Why) {
        GOING.with(|all| {
            if let Some(going) = all.borrow_mut().get_mut(&id) {
                going.clock.carried(carried, why);
            }
        });
    }

    /// What the start of the pane `id` says it carried, when it is on the clock and has said: a press that goes back from a start that has not ended inherits it (`switch_back`).
    pub(super) fn carry_of(id: PaneId) -> Option<(Carried, Why)> {
        GOING.with(|all| all.borrow().get(&id).and_then(|going| going.clock.carry()))
    }

    /// Makes the one timer that looks at the starts of this window, when it is not running: it ticks every `LOOK` for as long as a start is on the clock, and ends with the last. Two hundred starts, as a
    /// restart brings back, are two hundred looks to make and not two hundred timers to wake the window.
    fn watch_start(&mut self, cx: &mut Context<Self>) {
        if self.start_looks.running {
            return;
        }
        self.start_looks.running = true;
        self.start_looks.timer = Some(cx.spawn(async move |this, cx| {
            loop {
                #[cfg(test)]
                TIMERS_MADE.with(|made| made.set(made.get() + 1));
                cx.background_executor().timer(LOOK).await;
                if !this.update(cx, |this, cx| this.look_at_starts(cx)).unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// One tick of the timer: looks at the start of each pane that is in a tab in front, and at the starts of the other panes in turn, one tick in `BEHIND_EVERY` for each, each from another tick than the next so that the
    /// panes that were brought back together are not all looked at in one frame. Whether a start is left to look at; the timer ends when none is.
    fn look_at_starts(&mut self, cx: &mut Context<Self>) -> bool {
        self.start_looks.ticks = self.start_looks.ticks.wrapping_add(1);
        let tick = self.start_looks.ticks;
        let front = self.tabs.get(self.active).map(|tab| self.float.panes(tab)).unwrap_or_default();
        // The notes of the panes are in one folder, and what changed in it is asked once for all of them.
        let notes = Some(switch_timeline::notes_stamp());
        for (place, id) in self.start_looks.panes.clone().into_iter().enumerate() {
            if !is_looked_at(tick, place, front.contains(&id)) {
                continue;
            }
            if !self.look_at_start_under(id, notes, cx) {
                self.start_looks.panes.retain(|known| *known != id);
            }
        }
        self.start_looks.running = !self.start_looks.panes.is_empty();
        self.start_looks.running
    }

    /// A look at the notes of the pane `id` that a test asks for by hand, where the folder of the notes was not looked at: the size of the notes is asked for.
    #[cfg(test)]
    fn look_at_notes(&mut self, id: PaneId, cx: &mut Context<Self>) {
        self.look_at_notes_under(id, None, cx);
    }

    /// What the notes of the pane `id` say of the start, read when they have grown: whether the shell that starts the agent was slow (the server notes it once the line is typed,
    /// `Stage::ShellSlow`, and the card of the start says why the agent takes long, `Terminal::set_slow_shell`), and the stage that the start waits at (`Terminal::set_awaiting`, which
    /// the line under `Starting` names once its count begins). Only a pane of this computer has notes here. `notes` is when the folder of the notes last changed (`switch_timeline::notes_stamp`) where a round
    /// of looks asked for it once for all the panes: a pane whose notes were asked for since the folder last changed is not asked again.
    fn look_at_notes_under(&mut self, id: PaneId, notes: Option<Option<SystemTime>>, cx: &mut Context<Self>) {
        let Some(len) = GOING.with(|all| {
            let mut all = all.borrow_mut();
            let going = all.get_mut(&id).filter(|going| going.local)?;
            // Both looks are given the time of the folder at each look, so that the shell's, which ends once the shell has been said, does not hold back the stage's, which does not.
            let (shell, waits) = (going.shell.moved_under(notes), going.waits.moved_under(notes));
            (shell || waits).then(|| switch_timeline::notes_len(id))
        }) else {
            return;
        };
        let (shell, waits) = GOING.with(|all| all.borrow_mut().get_mut(&id).map_or((false, false), |going| (going.shell.is_to_read(len), going.waits.is_to_read(len))));
        if shell {
            let heard = switch_timeline::shell_was_slow(id);
            let slow = GOING.with(|all| all.borrow_mut().get_mut(&id).and_then(|going| going.shell.heard(heard)));
            if slow == Some(true)
                && let Some(pane) = self.panes.get(&id)
            {
                pane.terminal.update(cx, |terminal, cx| terminal.set_slow_shell(cx));
            }
        }
        if waits && let Some(pane) = self.panes.get(&id) {
            let awaiting = switch_timeline::awaiting(id);
            pane.terminal.update(cx, |terminal, cx| terminal.set_awaiting(awaiting, cx));
        }
    }

    /// One look that a test asks for by hand, where the folder of the notes was not looked at (`look_at_start_under`).
    #[cfg(test)]
    fn look_at_start(&mut self, id: PaneId, cx: &mut Context<Self>) -> bool {
        self.look_at_start_under(id, None, cx)
    }

    /// One look, and whether the pane is still to be looked at; `notes` is when the folder of the notes last changed, where the round of looks has asked for it (`look_at_notes_under`).
    fn look_at_start_under(&mut self, id: PaneId, notes: Option<Option<SystemTime>>, cx: &mut Context<Self>) -> bool {
        self.look_at_notes_under(id, notes, cx);
        let seen = self.panes.get(&id).map(|pane| {
            let terminal = pane.terminal.read(cx);
            let (rows, ready, field, preview, swapped, login) = terminal.chat().map_or((false, false, false, false, false, false), |log| {
                (!log.items.is_empty(), log.ready, log.ready || crate::chat_states::takes_words_while_starting(log), log.previewing(), log.swaps > 0, log.login)
            });
            // The same look as the card's (`switch_seen`): a program that is over is no screen that came up. Only the start of a Terminal is a screen that comes up: the text of the screen of a Thread's pane
            // is not read for nothing.
            let screen_up = GOING.with(|all| all.borrow().get(&id).is_some_and(|going| looks_at_screen(going.clock.way()))) && switch_cover::terminal_screen_is_up(terminal);
            let over = terminal.exited.is_some() || terminal.ended().is_some();
            Seen { rows, ready, field, preview, swapped, screen_up, over, login }
        });
        let gone = seen.is_none();
        let kept = GOING.with(|all| advance(&mut all.borrow_mut(), id, seen, Instant::now()));
        match kept {
            Some(record) => {
                if worth_keeping(&record) || !gone {
                    let _ = switch_timeline::keep(&record);
                }
                false
            }
            None => GOING.with(|all| all.borrow().contains_key(&id)),
        }
    }
}

/// Whether the start of the pane `id` is on the clock and has `stage` marked: what the window tests of a start read.
#[cfg(test)]
pub(super) fn clock_has(id: PaneId, stage: Stage) -> bool {
    GOING.with(|all| all.borrow().get(&id).is_some_and(|going| going.clock.has(stage)))
}

/// The row that the start of the pane `id` would be written as if it ended at this look, given what the window `seen` of the pane: what the window tests of a row read, so that the keys they
/// check are the ones that the file gets. None where the start is not on the clock or has not ended.
#[cfg(test)]
pub(super) fn record_now(id: PaneId, seen: Seen) -> Option<switch_timeline::Record> {
    GOING.with(|all| advance(&mut all.borrow_mut(), id, Some(seen), Instant::now()))
}

#[cfg(test)]
#[path = "switch_timeline_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "switch_tail_tests.rs"]
mod tail_tests;

#[cfg(test)]
#[path = "switch_preview_tests.rs"]
mod preview_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_shell_tests.rs"]
mod shell_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_stopped_tests.rs"]
mod stopped_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_looks_tests.rs"]
mod looks_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_lived_tests.rs"]
mod lived_tests;
