//! The window's part of the clock of a start (fix105, `w1`; `crate::switch_timeline` is the clock itself and the file of its records).
//!
//! A Thread that is started (a new tab, a split, a key) and a pane that is switched to the other form (either way) are put on the clock the
//! moment their new pane is made. The window looks at the pane every `LOOK` and marks what it sees: the first row of the Thread, the
//! composer that can be used, the first screen of the agent's own form. When the start ends it joins what the session server and
//! `cursio acp` noted for the pane (`switch_timeline::take`: the shell is up, the line is typed, the adapter answered) and keeps the record.
//! A start that does not end in `GIVE_UP` is kept as it is, with `done` false, and a pane that is closed first leaves nothing unless the
//! start had got somewhere.
//!
//! What the window cannot tell is told in the words of the stage: `first row` is the moment the window HAS the first row (the frame that
//! draws it follows in under 16 ms), and a Computer that is far away has no notes of the server and `cursio acp`, so its record has the
//! window's stages only.

use super::*;
use crate::switch_timeline::{self, Clock, GIVE_UP, Stage, Way};
use alacritty_terminal::term::TermMode;
use std::cell::RefCell;
use std::collections::HashMap;

/// How often the window looks at a pane whose start is on the clock: as often as the card that stands over a pane that is switched.
const LOOK: Duration = Duration::from_millis(33);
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
}

/// A start on the clock.
struct Going {
    clock: Clock,
    pressed: Instant,
    /// The notes of the server and of `cursio acp` are on this computer's disk: the pane is local.
    local: bool,
}

thread_local! {
    /// The starts that are on the clock, by the pane that is the new one. A window is one thread, and a start ends in one look that finds
    /// its end, so what is here is a few starts at most.
    static GOING: RefCell<HashMap<PaneId, Going>> = RefCell::new(HashMap::new());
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
            ended |= this.clock.has(Stage::last_for(way));
        }
        ended
    };
    if !ended {
        return None;
    }
    let mut finished = going.remove(&id)?;
    let taken = if finished.local { switch_timeline::take(id) } else { switch_timeline::Taken::default() };
    for (stage, at) in taken.stages {
        finished.clock.external(stage, at);
    }
    if let Some(how) = taken.how {
        finished.clock.started_as(&how);
    }
    Some(finished.clock.finish())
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
        let going = Going { clock, pressed: pressed.at, local: self.machine.is_none() };
        if GOING.with(|all| register(&mut all.borrow_mut(), id, going, Instant::now())) {
            self.watch_start(id, cx);
        }
    }

    /// The word of the agent that a line typed into a new pane starts as a Thread, when it does: `cursio acp ... -- AGENT`.
    pub(super) fn thread_agent_of(input: &str) -> Option<String> {
        let command = crate::agents::acp_command_of(input)?;
        let words: Vec<String> = command.split_whitespace().map(str::to_string).collect();
        let product = crate::accounts::product_for_command(&words, "");
        Some(product.map_or("agent", |product| product.spec().key).to_string())
    }

    fn watch_start(&mut self, id: PaneId, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK).await;
                if !this.update(cx, |this, cx| this.look_at_start(id, cx)).unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// One look, and whether the pane is still to be looked at.
    fn look_at_start(&mut self, id: PaneId, cx: &mut Context<Self>) -> bool {
        let seen = self.panes.get(&id).map(|pane| {
            let terminal = pane.terminal.read(cx);
            let (rows, ready, field, preview, swapped) = terminal.chat().map_or((false, false, false, false, false), |log| {
                (!log.items.is_empty(), log.ready, log.ready || crate::chat_states::takes_words_while_starting(log), log.previewing(), log.swaps > 0)
            });
            let mode = terminal.mode();
            let screen_up = switch_cover::screen_is_up(
                mode.contains(TermMode::ALT_SCREEN),
                !mode.contains(TermMode::SHOW_CURSOR),
                terminal.process.as_deref(),
                terminal.drew_since_program_began(),
            );
            Seen { rows, ready, field, preview, swapped, screen_up }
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

#[cfg(test)]
#[path = "switch_timeline_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "switch_preview_tests.rs"]
mod preview_tests;
