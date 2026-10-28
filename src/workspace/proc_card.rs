//! The window side of the rows of what runs in a pane (`proc_rows`): the one row that the card of the pane, and the hover card of its tab,
//! draw alike; the Stop that is a word on the row; what the window remembers between frames (what ended, what was told to stop); and
//! what Stop does: it tells the program (all that the row stands for) to end, the row says Stopping until it is gone, and when it is
//! still there after three seconds it says so and offers Force quit. An agent's own row asks once before it stops.

use super::proc_rows::{ProcRow, RowKind, RowState, Roster, STOP_WAIT};
use super::*;
use crate::design;
use std::cell::{Cell, RefCell};

/// How wide the card of a pane's programs is, at most.
pub(super) const CARD_WIDTH: f32 = 320.0;

/// What the head of the card says, as its name and, under it, in a few plain words, what it is and what Stop does: a card that only listed
/// programs left a person asking what it was for. The programs of a Thread are the ones its agent started (the agent itself is the pane,
/// and the Thread has its Stop); a Terminal's are the ones that were started in the pane.
pub(super) fn head_words(thread: bool) -> (&'static str, &'static str) {
    let line = if thread { "Started by the agent. Stop asks one to end." } else { "Started in this pane. Stop asks one to end." };
    ("Running in this pane", line)
}
/// How tall a row is: two lines, the name and the folder under it. It is the one other height a row of a list has.
const ROW_HEIGHT: f32 = controls::ROW_TWO;
/// How large the mark of a row is.
const MARK: f32 = 20.0;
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
    /// What the window remembers of the rows of each pane between one frame and the next.
    static ROSTERS: RefCell<HashMap<PaneId, Roster>> = RefCell::new(HashMap::new());
    /// The agent's row that asks "Stop omp?": its pane and its process.
    static ASKING: Cell<Option<(PaneId, u32)>> = const { Cell::new(None) };
    static REACH: Cell<Reach> = const { Cell::new(Reach::SYSTEM) };
}

/// Puts a way of reaching programs in that touches nothing (for the tests of the window).
#[cfg(test)]
pub(super) fn set_reach_for_test(reach: Reach) {
    REACH.set(reach);
}

/// The agent's row that is asking whether to stop, as (pane, process).
pub(super) fn asking() -> Option<(PaneId, u32)> {
    ASKING.get()
}

/// Nobody is being asked whether to stop.
pub(super) fn clear_asking() {
    ASKING.set(None);
}

/// The names that the scripts know the controls of a pane's card by are let go while the card is not open: a list that is not open is
/// not where it was.
pub(super) fn forget_names(id: PaneId) {
    probe::forget_named(&format!("pane-proc-row-{id}-"));
    probe::forget_named(&format!("pane-proc-ask-{id}-"));
    probe::forget_named(&format!("pane-proc-confirm-{id}-"));
    probe::forget_named(&format!("pane-proc-cancel-{id}-"));
    probe::forget_named(&format!("pane-proc-force-{id}-"));
    probe::forget_named(&format!("pane-proc-state-{id}-"));
}

/// What the window keeps of a pane's rows is let go with the pane.
pub(super) fn forget(id: PaneId) {
    ROSTERS.with(|rosters| rosters.borrow_mut().remove(&id));
    if ASKING.get().is_some_and(|(pane, _)| pane == id) {
        ASKING.set(None);
    }
    forget_names(id);
}

/// What a row of a card draws at its end when the card has nothing to press there: the words of how the program stands.
pub(super) fn state_word(row: &ProcRow, theme: Theme) -> gpui_kit::Div {
    let ink = match row.state {
        RowState::Running | RowState::Done => theme.text_faint,
        RowState::Stopping => theme.text_dim,
        RowState::DidNotStop => theme.danger,
    };
    div().flex_none().text_size(px(11.5)).text_color(ink).child(row.state.words())
}

/// The words of how a row stands, known to the scripts by the row they are on (`pane-proc-state-{pane}-{pid}`).
fn stated(row: &ProcRow, id: PaneId, theme: Theme) -> gpui_kit::Div {
    let pid = row.pid;
    probe::named(state_word(row, theme), move || format!("pane-proc-state-{id}-{pid}"))
}

/// What a row holds in memory, quietly (`342 MB`).
pub(super) fn memory_text(row: &ProcRow, theme: Theme) -> gpui_kit::Div {
    div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(crate::project::format_rss(row.memory)))
}

/// The mark at the start of a row: an agent's own, and for any other program the picture of what it runs on (Node's hexagon, the prompt).
fn row_mark(row: &ProcRow, theme: Theme, id: ElementId) -> gpui_kit::Div {
    let (tint, face) = match row.kind {
        RowKind::Agent(vendor) => {
            let spec = vendor.spec();
            (widgets::Tint { rgb: mark::auto_rgb(spec.key), chosen: false }, widgets::Face::Logo(spec.logo))
        }
        RowKind::Program => {
            let program = row.name.split_whitespace().next();
            (widgets::Tint { rgb: SHELL_GREY, chosen: false }, widgets::Face::Glyph(mark::program_glyph(program).path()))
        }
    };
    mark::tile(MARK, tint, face, None, theme, id)
}

/// One row of what runs in a pane, the same in every place that shows it: the mark, the name with the folder quietly under it, and what
/// the place puts at the end (`end`: the memory and the Stop of the card, the memory and the words of how it stands in the hover card of
/// a tab). A row that stands for Cursio's helper too says so when it is rested on.
pub(super) fn row_element(row: &ProcRow, theme: Theme, id: impl Into<ElementId>, end: impl IntoElement) -> Stateful<gpui_kit::Div> {
    let id = id.into();
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .justify_center()
        .child(div().truncate().text_size(px(12.5)).line_height(px(16.0)).text_color(theme.text).child(SharedString::from(row.name.clone())))
        .children(row.folder.clone().map(|folder| {
            div().truncate().text_size(px(11.0)).line_height(px(14.0)).text_color(theme.text_faint).child(SharedString::from(folder))
        }));
    div()
        .id(id.clone())
        .w_full()
        .min_h(px(ROW_HEIGHT))
        .px(px(design::SM))
        .rounded(px(design::R_SMALL))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .child(row_mark(row, theme, ElementId::from((id, "mark"))))
        .child(words)
        .child(end)
        .when(row.helper, |el| el.tooltip(widgets::tip("Includes Cursio's helper", None, None, theme)))
}

/// A word that is a button, in the calm way's recipe for one (`widgets::Kind::Quiet`): nothing round it at rest, the wash of the design when
/// it is pointed at and the deeper one when it is pressed. It is `HIT` tall, so that it is found and pressed without aim, and it is a word and
/// not a picture that has to be guessed.
fn word_button(id: impl Into<ElementId>, label: &'static str, ink: Hsla, theme: Theme) -> Stateful<gpui_kit::Div> {
    let (wash, press) = (design::wash(&theme), design::press(&theme));
    div()
        .id(id)
        .h(px(controls::HIT))
        .px(px(design::SM))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(design::R_CONTROL))
        .hover(move |style| style.bg(wash))
        .active(move |style| style.bg(press))
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(ink)
        .child(label)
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
    /// The rows of what runs in a pane as a person sees them now: what the last sample has, each as it stands (Running, Stopping, Did not
    /// stop), and after them what ended by itself a moment ago, saying Done. `force` asks for a new sample.
    pub(super) fn settled_rows(&self, id: PaneId, force: bool, cx: &gpui_kit::App) -> Vec<ProcRow> {
        let rows = self.pane_rows(id, force, cx);
        let now = widgets::now();
        ROSTERS.with(|rosters| rosters.borrow_mut().entry(id).or_default().settle(rows, now))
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
        let after = ROSTERS.with(|rosters| rosters.borrow_mut().get_mut(&id).and_then(|roster| roster.wake_in(now)));
        if let Some(after) = after {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(after).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }

    /// The rows of the card of a pane (`pane-proc-popover-{id}`), a row each, with what is pressed on each: Stop, which an agent's row
    /// asks about first; Stopping while it goes; Force quit when it did not.
    pub(super) fn proc_card_rows(&self, id: PaneId, rows: Vec<ProcRow>, cx: &Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let asking = asking();
        rows.into_iter()
            .map(|row| {
                let pid = row.pid;
                let key = u64::from(id) << 32 | u64::from(pid);
                if asking == Some((id, pid)) && row.state == RowState::Running && row.is_agent() {
                    return self.confirm_row(id, &row, key, cx);
                }
                let end = match row.state {
                    RowState::Running => div()
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .child(memory_text(&row, theme))
                        .child(probe::named(
                            word_button(("pane-proc-stop-btn", key), "Stop", theme.text, theme).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.press_stop(id, pid, cx);
                                }),
                            ),
                            move || format!("pane-proc-stop-{id}-{pid}"),
                        )),
                    RowState::DidNotStop => div().flex().items_center().gap(px(design::SM)).child(stated(&row, id, theme)).child(probe::named(
                        word_button(("pane-proc-force-btn", key), "Force quit", theme.danger, theme).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.press_force(id, pid, cx);
                            }),
                        ),
                        move || format!("pane-proc-force-{id}-{pid}"),
                    )),
                    RowState::Stopping | RowState::Done => div().flex().items_center().child(stated(&row, id, theme)),
                };
                probe::named(row_element(&row, theme, ("pane-proc-row", key), end), move || format!("pane-proc-row-{id}-{pid}")).into_any_element()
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
            confirm_button(("pane-proc-confirm-btn", key), "Stop", theme).on_mouse_down(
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
            ASKING.set(Some((id, pid)));
            cx.notify();
        } else {
            self.stop_row(id, &row, false, cx);
        }
    }

    /// The press that answers the question of an agent's row: yes, stop it.
    fn confirm_stop(&mut self, id: PaneId, pid: u32, cx: &mut Context<Self>) {
        ASKING.set(None);
        if let Some(row) = self.settled_rows(id, false, cx).into_iter().find(|row| row.pid == pid && row.state == RowState::Running) {
            self.stop_row(id, &row, false, cx);
        }
        cx.notify();
    }

    /// The press that answers it the other way: nothing changes.
    fn cancel_stop(&mut self, cx: &mut Context<Self>) {
        ASKING.set(None);
        cx.notify();
    }

    /// Force quit was pressed on the row of a program that did not stop.
    fn press_force(&mut self, id: PaneId, pid: u32, cx: &mut Context<Self>) {
        if let Some(row) = self.settled_rows(id, false, cx).into_iter().find(|row| row.pid == pid && row.state == RowState::DidNotStop) {
            self.stop_row(id, &row, true, cx);
        }
    }

    /// Tells everything that the row stands for to end: with `SIGTERM`, and with `SIGKILL` for Force quit, which a program cannot ignore. The
    /// row says Stopping from then on and is watched until the program is gone; if the system refuses, the pane says why and the row stays as it was.
    pub(super) fn stop_row(&mut self, id: PaneId, row: &ProcRow, force: bool, cx: &mut Context<Self>) {
        ASKING.set(None);
        let shell_pid = panes::pane_shell_pid(id);
        let outcome = if shell_pid > 0 { (REACH.get().stop)(shell_pid, &row.members, force) } else { Err("Pane shell PID is unknown".to_string()) };
        match outcome {
            Ok(()) => {
                let told = widgets::now();
                ROSTERS.with(|rosters| rosters.borrow_mut().entry(id).or_default().told_to_stop(row.pid, told));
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
        let current = ROSTERS.with(|rosters| rosters.borrow().get(&id).and_then(|roster| roster.told_at(pid)));
        if current != Some(told) {
            return (true, said);
        }
        let waited = widgets::now().saturating_duration_since(told);
        if !(REACH.get().alive)(pid) {
            let members = ROSTERS.with(|rosters| rosters.borrow().get(&id).and_then(|roster| roster.members_of(pid))).unwrap_or_else(|| vec![pid]);
            panes::drop_cached_procs(id, &members);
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
