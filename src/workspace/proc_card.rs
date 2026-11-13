//! The window side of the rows of what runs in a pane (`proc_rows`): the one row that the card of the pane, and the hover card of its tab,
//! draw alike; the Stop that is a word on the row; what the window remembers between frames (what ended, what was told to stop); and
//! what Stop does: it tells the program (all that the row stands for) to end, the row says Asked to stop until it is gone, and when it is
//! still there after three seconds it says Still running and offers Stop anyway, the words of the foot of a Thread. An agent's own row asks once before it stops.

use super::proc_rows::{ProcRow, RowKind, RowState, Roster, STOP_WAIT};
use super::*;
use crate::design;
use crate::proc_list::{self, Lead, Names, ROW_HEIGHT, Said, word_button};
use crate::words_running::PROCESSES;
use std::cell::{Cell, RefCell};

/// How wide the card of a pane's programs is, at most.
pub(super) const CARD_WIDTH: f32 = 320.0;

/// What the head of the card says, as its name and, under it, in a few plain words, what it is and what Stop does: a card that only listed
/// programs left a person asking what it was for. The programs of a Thread are the ones its agent started (the agent itself is the pane,
/// and the Thread has its Stop); a Terminal's are the ones that were started in the pane.
pub(super) fn head_words(thread: bool) -> (&'static str, &'static str) {
    let line = if thread { "Started by the agent. Stop asks one to end." } else { "Started in this pane. Stop asks one to end." };
    (PROCESSES.in_this_pane, line)
}
/// How often a program that was told to stop is looked at, to see whether it is gone.
const STOP_POLL: Duration = Duration::from_millis(200);
/// How long a program that was told to stop is watched: a minute is long enough for anything that is going to go.
const STOP_WATCHED: Duration = Duration::from_secs(60);

/// How the window reaches the programs of a pane: it tells them to end (with `SIGTERM`, or with `SIGKILL` when forced) and asks whether
/// one is still there. The window's own is the system's. A test puts its own in (`set_reach_for_test`), so that no test of the window
/// sends a signal to a process.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    pub stop: fn(shell_pid: u32, pids: &[u32], force: bool) -> Result<(), String>,
    pub alive: fn(pid: u32) -> bool,
}

impl Reach {
    const SYSTEM: Reach = Reach { stop: crate::project::stop_processes, alive: crate::project::is_running };
}

thread_local! {
    /// What the window remembers of the rows of each pane between one frame and the next, under the computer the pane is on and its number (`Workspace::hud_key`, b1003):
    /// the server of each computer counts its own panes from 1, and the windows of all of them share this thread, so this Mac's pane 7 and devbox's pane 7 have a roster each.
    static ROSTERS: RefCell<HashMap<rail::Key, Roster>> = RefCell::new(HashMap::new());
    /// The agent's row that asks "Stop omp?": its pane (of one computer, as `ROSTERS` has it) and its process.
    static ASKING: RefCell<Option<(rail::Key, u32)>> = const { RefCell::new(None) };
    static REACH: Cell<Reach> = const { Cell::new(Reach::SYSTEM) };
}

/// Puts a way of reaching programs in that touches nothing (for the tests of the window).
#[cfg(test)]
pub(super) fn set_reach_for_test(reach: Reach) {
    REACH.set(reach);
}

/// The agent's row that is asking whether to stop, as (pane of its computer, process).
pub(super) fn asking() -> Option<(rail::Key, u32)> {
    ASKING.with_borrow(Clone::clone)
}

/// Nobody is being asked whether to stop.
pub(super) fn clear_asking() {
    ASKING.with_borrow_mut(|asking| *asking = None);
}

/// The names that the scripts know the controls of a pane's card by are let go while the card is not open: a list that is not open is
/// not where it was.
pub(super) fn forget_names(id: PaneId) {
    probe::forget_named(&format!("pane-proc-row-{id}-"));
    probe::forget_named(&format!("pane-proc-name-{id}-"));
    probe::forget_named(&format!("pane-proc-facts-{id}-"));
    probe::forget_named(&format!("pane-proc-ask-{id}-"));
    probe::forget_named(&format!("pane-proc-confirm-{id}-"));
    probe::forget_named(&format!("pane-proc-cancel-{id}-"));
    probe::forget_named(&format!("pane-proc-force-{id}-"));
    probe::forget_named(&format!("pane-proc-state-{id}-"));
}

/// What the window keeps of a pane's rows is let go with the pane: that pane's, and not the one of another computer that has its number (b1003).
pub(super) fn forget(key: &rail::Key) {
    ROSTERS.with(|rosters| rosters.borrow_mut().remove(key));
    ASKING.with_borrow_mut(|asking| {
        if asking.as_ref().is_some_and(|(pane, _)| pane == key) {
            *asking = None;
        }
    });
    forget_names(key.1);
}

/// The colour that the words of how a program stands are said in.
fn state_ink(state: RowState, theme: Theme) -> Hsla {
    match state {
        RowState::Running | RowState::Done => theme.text_faint,
        RowState::Stopping => theme.text_dim,
        RowState::DidNotStop => theme.danger,
    }
}

/// What a row of the hover card of a tab draws at its end, where there is nothing to press: the words of how the program stands. The card of
/// the pane says the same words under the name, in the row that the foot of a Thread has too (`proc_list`).
pub(super) fn state_word(row: &ProcRow, theme: Theme) -> gpui_kit::Div {
    div().flex_none().text_size(px(11.5)).text_color(state_ink(row.state, theme)).child(row.state.words())
}

/// What a row holds in memory, quietly (`342 MB`).
pub(super) fn memory_text(row: &ProcRow, theme: Theme) -> gpui_kit::Div {
    div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(crate::project::format_rss(row.memory)))
}

/// A process of the window's own sample as the one row of a list (`proc_list`) knows it. The sample has no time that the process began, so the
/// row has none to say; `said` is how a Stop that was pressed stands, where the place says it under the name.
pub(super) fn listed(row: &ProcRow, said: Option<Said>) -> proc_list::Row {
    proc_list::Row {
        pid: row.pid,
        name: row.name.clone(),
        lead: match row.kind {
            RowKind::Agent(vendor) => Lead::Agent(vendor),
            RowKind::Program => Lead::Program,
        },
        folder: row.folder.clone(),
        since: None,
        tail: Vec::new(),
        said,
        helper: row.helper,
    }
}

/// One row of what runs in a pane for a place that names none of its parts (the hover card of a tab), a row of the kit of cards (`controls::card_kit`): the mark of the program
/// or of the agent as a tile, the name with the folder quietly under it, and what the place puts at the end (`end`: the memory, or the words of how the program stands). The
/// card of the pane and the foot of a Thread draw their rows in `proc_list::row`, which has the names of their parts and a Stop.
pub(super) fn row_element(row: &ProcRow, theme: Theme, id: impl Into<ElementId>, end: impl IntoElement) -> Stateful<gpui_kit::Div> {
    let id = id.into();
    let item = listed(row, None);
    let mark = proc_list::mark_at(&item, controls::card_kit::TILE, theme, ElementId::from((id.clone(), "mark")));
    let mut body = controls::card_kit::Row::new(controls::card_kit::Lead::Mark(mark.into_any_element()), row.name.clone()).tail(end);
    if let Some(folder) = &row.folder {
        body = body.note(folder.clone());
    }
    div()
        .id(id)
        .w_full()
        .px(px(design::SM))
        .rounded(px(design::R_SMALL))
        .child(body.build(&theme))
        .when(row.helper, |el| el.tooltip(widgets::tip("Includes Cursio's helper", None, None, theme)))
}

/// The same, for the press that does what the question asked: filled with the colour of danger (the second press of what is hard to take back).
fn confirm_button(id: impl Into<ElementId>, label: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    let ink = widgets::on_tint(theme.danger);
    let (hover, pressed) = design::pressable(theme.danger, ink);
    div()
        .id(id)
        .h(px(controls::HIT))
        .px(px(design::SM))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(design::R_CONTROL))
        .bg(theme.danger)
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(pressed))
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(ink)
        .child(label)
}

impl Workspace {
    /// The rows of what runs in a pane as a person sees them now: what the last sample has, each as it stands (Running, Asked to stop, Still
    /// running), and after them what ended by itself a moment ago, saying Done. `force` asks for a new sample.
    pub(super) fn settled_rows(&self, id: PaneId, force: bool, cx: &gpui_kit::App) -> Vec<ProcRow> {
        let rows = self.pane_rows(id, force, cx);
        let now = widgets::now();
        ROSTERS.with(|rosters| rosters.borrow_mut().entry(self.hud_key(id)).or_default().settle(rows, now))
    }

    /// The rows of what runs in the panes of the tab at `ix`, each with its pane, for the card the tab has when it is rested on. An agent
    /// that has a line of its own in the card already (its pane is one of `listed`: the card lists the panes of a tab that has more
    /// than one) is not said twice.
    pub(super) fn tab_proc_rows(&self, ix: usize, listed: &[PaneId], cx: &gpui_kit::App) -> Vec<(PaneId, ProcRow)> {
        let Some(tab) = self.tabs.get(ix) else { return Vec::new() };
        self.float
            .panes(tab)
            .into_iter()
            .flat_map(|pane| self.settled_rows(pane, false, cx).into_iter().map(move |row| (pane, row)))
            .filter(|(pane, row)| !(row.is_agent() && listed.contains(pane)))
            .collect()
    }

    /// A row that says Done goes after a few seconds, and nothing else changes then: the window is asked to draw again when it does.
    pub(super) fn wake_rows(&self, id: PaneId, cx: &Context<Self>) {
        let now = widgets::now();
        let after = ROSTERS.with(|rosters| rosters.borrow_mut().get_mut(&self.hud_key(id)).and_then(|roster| roster.wake_in(now)));
        if let Some(after) = after {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(after).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }

    /// The rows of the card of a pane (`pane-proc-popover-{id}`), a row each, with what is pressed on each: Stop, which an agent's row
    /// asks about first; Asked to stop while it goes; Stop anyway when it did not.
    pub(super) fn proc_card_rows(&self, id: PaneId, rows: Vec<ProcRow>, cx: &Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let (asking, here) = (asking(), self.hud_key(id));
        rows.into_iter()
            .map(|row| {
                let pid = row.pid;
                let key = u64::from(id) << 32 | u64::from(pid);
                if asking.as_ref().is_some_and(|(pane, asked)| *pane == here && *asked == pid) && row.state == RowState::Running && row.is_agent() {
                    return self.confirm_row(id, &row, key, cx);
                }
                let end = match row.state {
                    RowState::Running => Some(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(design::SM))
                            .child(memory_text(&row, theme))
                            .child(probe::named(
                                word_button(("pane-proc-stop-btn", key), PROCESSES.stop, theme.text, theme).on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.press_stop(id, pid, cx);
                                    }),
                                ),
                                move || format!("pane-proc-stop-{id}-{pid}"),
                            ))
                            .into_any_element(),
                    ),
                    RowState::DidNotStop => Some(
                        probe::named(
                            word_button(("pane-proc-force-btn", key), PROCESSES.stop_anyway, theme.danger, theme).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.press_force(id, pid, cx);
                                }),
                            ),
                            move || format!("pane-proc-force-{id}-{pid}"),
                        )
                        .into_any_element(),
                    ),
                    RowState::Stopping | RowState::Done => None,
                };
                // How the program stands, when it is not simply running, goes under its name, where the foot of a Thread says it too.
                let said = (row.state != RowState::Running).then(|| Said { words: row.state.words().to_string(), ink: state_ink(row.state, theme) });
                let names = Names { prefix: "pane-proc", scope: format!("{id}-") };
                proc_list::row(&listed(&row, said), theme.text_faint, theme, ("pane-proc-row", key), Some(&names), None, end).into_any_element()
            })
            .collect()
    }

    /// The agent's row that asks before it stops: "Stop omp?", what it does in a quiet line, and Cancel and Stop.
    fn confirm_row(&self, id: PaneId, row: &ProcRow, key: u64, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let (theme, pid) = (self.theme, row.pid);
        let cancel = probe::named(
            word_button(("pane-proc-cancel-btn", key), "Cancel", theme.text, theme).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.cancel_stop(cx);
                }),
            ),
            move || format!("pane-proc-cancel-{id}-{pid}"),
        );
        let stop = probe::named(
            confirm_button(("pane-proc-confirm-btn", key), PROCESSES.stop, theme).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.confirm_stop(id, pid, cx);
                }),
            ),
            move || format!("pane-proc-confirm-{id}-{pid}"),
        );
        probe::named(
            div()
                .id(("pane-proc-ask", key))
                .w_full()
                .min_h(px(ROW_HEIGHT))
                .px(px(design::SM))
                .py(px(design::XS))
                .rounded(px(design::R_SMALL))
                .flex()
                .items_center()
                .gap(px(design::SM))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.5))
                                .line_height(px(16.0))
                                .text_color(theme.text)
                                .child(SharedString::from(format!("Stop {}?", row.name))),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(14.0))
                                .text_color(theme.text_faint)
                                .child("It ends its work in this pane"),
                        ),
                )
                .child(cancel)
                .child(stop),
            move || format!("pane-proc-ask-{id}-{pid}"),
        )
        .into_any_element()
    }

    /// Stop was pressed on the row of the program with this pid: a program that is not an agent is told to end, and an agent's row asks first.
    fn press_stop(&mut self, id: PaneId, pid: u32, cx: &mut Context<Self>) {
        let Some(row) = self.settled_rows(id, false, cx).into_iter().find(|row| row.pid == pid && row.state == RowState::Running) else {
            return;
        };
        if row.is_agent() {
            ASKING.with_borrow_mut(|asking| *asking = Some((self.hud_key(id), pid)));
            cx.notify();
        } else {
            self.stop_row(id, &row, false, cx);
        }
    }

    /// The press that answers the question of an agent's row: yes, stop it.
    fn confirm_stop(&mut self, id: PaneId, pid: u32, cx: &mut Context<Self>) {
        clear_asking();
        if let Some(row) = self.settled_rows(id, false, cx).into_iter().find(|row| row.pid == pid && row.state == RowState::Running) {
            self.stop_row(id, &row, false, cx);
        }
        cx.notify();
    }

    /// The press that answers it the other way: nothing changes.
    fn cancel_stop(&mut self, cx: &mut Context<Self>) {
        clear_asking();
        cx.notify();
    }

    /// Stop anyway was pressed on the row of a program that did not stop.
    fn press_force(&mut self, id: PaneId, pid: u32, cx: &mut Context<Self>) {
        if let Some(row) = self.settled_rows(id, false, cx).into_iter().find(|row| row.pid == pid && row.state == RowState::DidNotStop) {
            self.stop_row(id, &row, true, cx);
        }
    }

    /// Tells everything that the row stands for to end: with `SIGTERM`, and with `SIGKILL` for Stop anyway, which a program cannot ignore. The
    /// row says Asked to stop from then on and is watched until the program is gone; if the system refuses, the pane says why and the row stays as it was.
    pub(super) fn stop_row(&mut self, id: PaneId, row: &ProcRow, force: bool, cx: &mut Context<Self>) {
        clear_asking();
        let shell_pid = panes::pane_shell_pid(&self.hud_key(id));
        let outcome = if shell_pid > 0 { (REACH.get().stop)(shell_pid, &row.members, force) } else { Err("Pane shell PID is unknown".to_string()) };
        match outcome {
            Ok(()) => {
                let told = widgets::now();
                ROSTERS.with(|rosters| rosters.borrow_mut().entry(self.hud_key(id)).or_default().told_to_stop(row.pid, told));
                self.watch_stop(id, row.pid, told, cx);
            }
            Err(err) => self.say_for(id, err, true, SETTLED, cx),
        }
        cx.notify();
    }

    /// Looks at a program that was told to stop until it is gone (the row goes then, and not at the next sample of the processes, which
    /// may be ten seconds away) and draws again when the time given it is up, for the row to say that it did not stop.
    fn watch_stop(&self, id: PaneId, pid: u32, told: Instant, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut said = false;
            loop {
                cx.background_executor().timer(STOP_POLL).await;
                let Ok((over, now_said)) = this.update(cx, |this, cx| this.stop_watched(id, pid, told, said, cx)) else { break };
                said = now_said;
                if over {
                    break;
                }
            }
        })
        .detach();
    }

    /// One look of the watch, which says whether there is nothing more to watch (the program is gone, another press took the watch over, or a
    /// minute is up) and whether the row has been drawn again for the time that is up.
    fn stop_watched(&mut self, id: PaneId, pid: u32, told: Instant, said: bool, cx: &mut Context<Self>) -> (bool, bool) {
        let current = ROSTERS.with(|rosters| rosters.borrow().get(&self.hud_key(id)).and_then(|roster| roster.told_at(pid)));
        if current != Some(told) {
            return (true, said);
        }
        let waited = widgets::now().saturating_duration_since(told);
        if !(REACH.get().alive)(pid) {
            let members = ROSTERS.with(|rosters| rosters.borrow().get(&self.hud_key(id)).and_then(|roster| roster.members_of(pid))).unwrap_or_else(|| vec![pid]);
            panes::drop_cached_procs(&self.hud_key(id), &members);
            cx.notify();
            return (true, said);
        }
        // The first look after the time given: the row says that it did not stop.
        if waited >= STOP_WAIT && !said {
            cx.notify();
            return (false, true);
        }
        (waited >= STOP_WATCHED, said)
    }
}

#[cfg(test)]
mod calm_tests;
