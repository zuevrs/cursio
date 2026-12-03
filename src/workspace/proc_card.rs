//! The window side of the rows of what runs in a pane (`proc_rows`): the one row that the card of the pane, and the hover card of its tab,
//! draw alike; the Stop that is a word on the row; what the window remembers between frames (what ended, what was told to stop); and
//! what Stop does: it tells the program (all that the row stands for) to end, the row says Asked to stop until it is gone, and when it is
//! still there after three seconds it says Still running and offers Stop anyway, the words of the tray of a Thread. An agent's own row asks once before it stops.
//!
//! A Thread's pane is not read that way (b2647): what runs in it is the list its engine keeps (`thread_programs`, the one the tray over its field draws), and a
//! Stop on one of its rows is told to the engine, which asks the program to end and says how far it got. The window signals nothing for a Thread.

use super::proc_rows::{ProcRow, RowKind, RowState, Roster, STOP_WAIT};
use super::*;
use crate::design;
use crate::proc_list::{self, Lead, Names, ROW_HEIGHT, Said, word_button};
use crate::running::{self, Left, StopState};
use crate::words_running::PROCESSES;
use std::cell::{Cell, RefCell};
use crate::design::{Form, Shaped};

/// How wide the card of a pane's programs is, at most.
pub(super) const CARD_WIDTH: f32 = 320.0;

/// What the head of the card says, as its name and, under it, in a few plain words, what it is and what Stop does: a card that only listed
/// programs left a person asking what it was for. The programs of a Thread are the ones its agent started and left running (the agent itself is the pane,
/// and the Thread has its Stop; a program it started and waited for, or that is its own machinery, is not among them: they are the list of its tray); a
/// Terminal's are the ones that were started in the pane.
pub(super) fn head_words(thread: bool) -> (&'static str, &'static str) {
    let line = if thread { tr!("Left running by the agent. Stop asks one to end.") } else { tr!("Started in this pane. Stop asks one to end.") };
    (tr!(PROCESSES.in_this_pane), line)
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
    probe::forget_named(&format!("pane-proc-retry-{id}-"));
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
/// the pane says the same words under the name (`proc_list`), and so does the tray of a Thread.
pub(super) fn state_word(row: &ProcRow, theme: Theme) -> gpui_kit::Div {
    div().flex_none().text_size(px(11.5)).text_color(state_ink(row.state, theme)).child(row.state.words())
}

/// What a row of the hover card of a tab says at its end where there is nothing to press: how long a program of a Thread has been there (its engine
/// reads no memory), what a program of the window's sample holds in memory, or how it stands when it is not simply running.
pub(super) fn tab_end(row: &ProcRow, theme: Theme) -> gpui_kit::Div {
    match (row.state, row.since) {
        (RowState::Running, Some(since)) => controls::card_kit::tail_word(&theme, crate::chat_ui::how_long(crate::chat_ui::now_secs(), since)),
        (RowState::Running, None) => controls::card_kit::tail_word(&theme, crate::project::format_rss(row.memory)),
        _ => state_word(row, theme),
    }
}

/// What a row holds in memory, quietly (`342 MB`).
pub(super) fn memory_text(row: &ProcRow, theme: Theme) -> gpui_kit::Div {
    div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(crate::project::format_rss(row.memory)))
}

/// The button that a Thread's row has left after a Stop: its label, its ink, the id of the element and the name that scripts press it by.
type StopButton = (&'static str, Hsla, &'static str, &'static str);

/// What a Thread's row says of a Stop that was pressed, from the engine's word, and the button that is left (`StopButton`): the words are the table's
/// (`PROCESSES`) and the colours the card's own (`state_ink`), the ones a Terminal's row says them in. Between the ask and the wait there is no button.
fn thread_stop_words(stop: &StopState, theme: Theme) -> (Option<String>, Hsla, Option<StopButton>) {
    let ink = |state| state_ink(state, theme);
    match stop {
        StopState::Running => (None, ink(RowState::Running), Some((tr!(PROCESSES.stop), theme.text, "pane-proc-stop-btn", "pane-proc-stop"))),
        StopState::Asked => (Some(tr!(PROCESSES.asked).to_string()), ink(RowState::Stopping), None),
        StopState::Stuck => (Some(tr!(PROCESSES.still_running).to_string()), ink(RowState::DidNotStop), Some((tr!(PROCESSES.stop_anyway), theme.danger, "pane-proc-force-btn", "pane-proc-force"))),
        StopState::Failed { why } => (Some(PROCESSES.did_not_stop(why)), ink(RowState::DidNotStop), Some((tr!(PROCESSES.try_again), theme.danger, "pane-proc-retry-btn", "pane-proc-retry"))),
    }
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
/// card of the pane and the tray of a Thread draw their rows in `proc_list::row`, which has the names of their parts and a Stop.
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
        .shaped(Form::Chip)
        .child(body.build(&theme))
        .when(row.helper, |el| el.tooltip(widgets::tip(tr!("Includes Cursio's helper"), None, None, theme)))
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
        .shaped(Form::Control)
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
    /// than one) is not said twice. A Thread's pane gives what its engine lists (`thread_programs`), the same programs its tray, its menu and the card of
    /// its pane say; any other pane gives the rows of the window's sample.
    #[cfg(test)]
    pub(super) fn tab_proc_rows(&self, ix: usize, listed: &[PaneId], cx: &gpui_kit::App) -> Vec<(PaneId, ProcRow)> {
        self.tab_proc_rows_of(ix, None, listed, cx)
    }

    /// The same for the card of one pane of the tab (`only`): what runs in that pane.
    pub(super) fn tab_proc_rows_of(&self, ix: usize, only: Option<PaneId>, listed: &[PaneId], cx: &gpui_kit::App) -> Vec<(PaneId, ProcRow)> {
        let Some(tab) = self.tabs.get(ix) else { return Vec::new() };
        let home = crate::procinfo::home().map(|home| home.display().to_string());
        only.map_or_else(|| self.float.panes(tab), |only| vec![only])
            .into_iter()
            .flat_map(|pane| match self.thread_programs(pane, cx) {
                Some(programs) => programs.iter().map(|left| (pane, ProcRow::of_left(left, home.as_deref()))).collect::<Vec<_>>(),
                None => self.settled_rows(pane, false, cx).into_iter().map(|row| (pane, row)).collect(),
            })
            .filter(|(pane, row)| !(row.is_agent() && listed.contains(pane)))
            .collect()
    }

    /// What a Thread's pane runs, as its engine tells it (`chat::Event::Running`, the list that the tray over its field draws), read as the tray reads it
    /// (`running::listed`): oldest first, each program once, none whose number is no program's. None for a pane that shows no Thread: a Terminal's rows are
    /// the window's sample of its processes (`settled_rows`). A Thread whose program has ended has nobody to take a Stop and lists nothing. The places that
    /// say what a Thread runs, the tray, the line `Processes` of its menu, the card of its pane and the card of its tab, read this list and no other, so that
    /// they count alike (b2647).
    pub(super) fn thread_programs(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Vec<Left>> {
        let pane = self.panes.get(&id).filter(|pane| pane.shows_chat())?;
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost {
            return Some(Vec::new());
        }
        let told = terminal.chat().map(|log| log.running.as_slice()).unwrap_or_default();
        Some(running::listed(told).into_iter().cloned().collect())
    }

    /// The rows of the card of a Thread's pane (`pane-proc-popover-{id}`): a row for each program that its engine lists, with the Stop that the engine takes. What
    /// a Stop has come to is the engine's word (`StopState`), said under the name, and the button that is left is the next press: Stop, Stop anyway, Try again.
    pub(super) fn thread_card_rows(&self, id: PaneId, programs: &[Left], cx: &Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let home = crate::procinfo::home().map(|home| home.display().to_string());
        let now = crate::chat_ui::now_secs();
        programs
            .iter()
            .map(|left| {
                let (pid, since) = (u32::try_from(left.pid).unwrap_or(0), left.since);
                let key = u64::from(id) << 32 | u64::from(pid);
                let (words, ink, button) = thread_stop_words(&running::stop_of(left), theme);
                let end = button.map(|(label, ink, element, name)| {
                    probe::named(
                        word_button((element, key), label, ink, theme).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.press_thread_stop(id, pid, since, cx);
                            }),
                        ),
                        move || format!("{name}-{id}-{pid}"),
                    )
                    .into_any_element()
                });
                let item = proc_list::Row {
                    pid,
                    name: running::label(left).unwrap_or_else(|| tr!(PROCESSES.unnamed).to_string()),
                    lead: Lead::Program,
                    folder: left.folder.as_deref().map(|folder| crate::chat_ui::folder_words(folder, home.as_deref())),
                    since: Some(crate::chat_ui::how_long(now, since)),
                    tail: Vec::new(),
                    said: words.map(|words| Said { words, ink }),
                    helper: false,
                };
                let names = Names { prefix: "pane-proc", scope: format!("{id}-") };
                proc_list::row(&item, theme.text_faint, theme, ("pane-proc-row", key), Some(&names), None, end).into_any_element()
            })
            .collect()
    }

    /// Stop was pressed on the row of a program that a Thread's engine lists, as the row was drawn (its number and the second it began in): the Thread is told
    /// which program, as a press in its tray tells it (`Input::StopRun`), and the engine decides what that means: the first press asks the program to end, the press
    /// after the wait ends it with no asking. The window signals nothing for a Thread. A program that is not in the list as it stands now (it ended, or its number
    /// was given to another program since the row was drawn) or that was asked a moment ago is nobody's to stop.
    fn press_thread_stop(&mut self, id: PaneId, pid: u32, since: u64, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone()) else { return };
        let Ok(number) = i32::try_from(pid) else { return };
        let offered = self.thread_programs(id, cx).is_some_and(|programs| {
            programs.iter().any(|left| left.pid == number && left.since == since && !matches!(left.stop, StopState::Asked))
        });
        if offered {
            chat.update(cx, |view, cx| view.running_stop(number, cx));
        }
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
                                word_button(("pane-proc-stop-btn", key), tr!(PROCESSES.stop), theme.text, theme).on_mouse_down(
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
                            word_button(("pane-proc-force-btn", key), tr!(PROCESSES.stop_anyway), theme.danger, theme).on_mouse_down(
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
            word_button(("pane-proc-cancel-btn", key), tr!("Cancel"), theme.text, theme).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.cancel_stop(cx);
                }),
            ),
            move || format!("pane-proc-cancel-{id}-{pid}"),
        );
        let stop = probe::named(
            confirm_button(("pane-proc-confirm-btn", key), tr!(PROCESSES.stop), theme).on_mouse_down(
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
                .shaped(Form::Chip)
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
                                .child(SharedString::from(tr_f!("Stop {}?", row.name))),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(14.0))
                                .text_color(theme.text_faint)
                                .child(tr!("It ends its work in this pane")),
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
        let outcome = if shell_pid > 0 { (REACH.get().stop)(shell_pid, &row.members, force) } else { Err(tr!("Pane shell PID is unknown").to_string()) };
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
