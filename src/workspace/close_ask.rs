//! The question that closing a tab or a pane asks while something runs in it (b3322, his A1065a; Rex Beta's popover over a tab that is closed on running programs). A small card opens under
//! the tab that is being closed and names each thing that runs and how it stands: an agent that waits for the person or works, a program in front of a shell, a command that an agent
//! left going, and, where the tab is not the one in front, what came since the person looked. The tab is dimmed while the card is up, so that what is asked about is seen.
//!
//! Where something runs the card has the answers of the table in `close_rule.rs`: `Cancel` (Esc), `Stop and close`, and, only where the session server can keep what runs for a while
//! (a whole tab), `Close and keep running` (Return), with a line `Don't ask again` that turns the question off for what runs. A row is a press that takes the person to its pane. Where only what was
//! not looked at is named, the answers are `Cancel`, `Go to pane` (Return) and `Close`.
//!
//! What did not change: a second press of the close, once the question could be read and in a few seconds (`confirm::Confirm`), is still the yes, and it takes the card away with it. A tab
//! that is only pinned or locked and the bulk closes (the tabs but one, a project's tabs, the chosen ones) ask with a line: the card is for a tab or a pane that has something to name
//! (`close_reasons.rs`, b4154). Only the card's rows are the pane's own words; the question and the answers are the window's.
//!
//! Over the Board (a middle click on the card of a tab raises it) the card is a form that has the keyboard by right, as the question of a task is (`overview_left`): the Board stays under it,
//! `Cancel` and the closing answers give the keyboard back to the Board, and a press on a row is the person leaving the Board for the pane.

use super::close_rule::{self, Plan, Reply, Way};
use super::tab_ops::Busy;
use super::*;
use crate::design::{Tone, card as anatomy};
use crate::keymap::modes;

/// How wide the card is, in points, and how near the window's edge it may come.
const CARD_WIDTH: f32 = 320.0;
const MARGIN: f32 = 8.0;
/// How tall the card may be, in points, at the most: the stacked answers, five rows of two lines each and the line `Don't ask again`. It hangs no lower than this from the window's foot.
const TALLEST: f32 = 440.0;
/// The dot at the start of a row, in points.
const ROW_DOT: f32 = 7.0;
/// How many programs the card names before it says how many more there are.
pub(super) const MOST: usize = 5;

/// Where the card that asks about a row of the LIST hangs, as its middle and its top in design points: beside the list, level with the row's top, as the card of a row stands
/// (`beside_card`: Rex Beta opens its cards at the list's edge with the other rows in view), so that the row that is dimmed and the rows under it are read while the question is up. Where there is no
/// room beside the list (a window about as wide as the list) it hangs just under the row. It is never over the row it asks about.
pub(super) fn beside_row(row: crate::layout::Rect, list: crate::layout::Rect, at_right: bool, wide: f32, window_width: f32) -> (f32, f32) {
    let gap = beside_card::GAP;
    let left = if at_right { list.x - gap - wide } else { list.right() + gap };
    let fits = if at_right { left >= MARGIN } else { left + wide + MARGIN <= window_width };
    if fits { (left + wide / 2.0, row.y) } else { (row.x + row.w / 2.0, row.bottom() + gap) }
}

/// How clear the tab is while the card asks about it: the tab is seen, and what is asked is not the tab's.
pub(super) const DIM: f32 = 0.45;

/// What closing asks about: the tab, or one pane of a tab that has others, or the tabs that `Close other tabs` closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Tab(u64),
    Pane(PaneId),
    /// The tabs but the one with this id (or only those after it) that `Close other tabs` and `Close tabs below` close (`tab_ops::close_tabs_but`): one card for the lot, as the cross of one
    /// tab has, and one answer for them all.
    Others { keep: u64, after_only: bool },
}

/// How a program that closing would end, or a pane that was not looked at, stands, in the order the card reads them: what waits for the person first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stand {
    Waiting,
    Working,
    /// A program runs in front of the shell of a Terminal (a build, a server, an editor).
    Program,
    /// A command that the agent of a Thread left running.
    Left,
    /// An agent stopped with an error that the person has not looked at: it reads before what finished well.
    Failed,
    /// An agent stopped at the limit of its plan and the person has not looked: nothing is broken (`mark::Status::Limit`).
    Limit,
    Unseen,
    /// The person marked the pane as unread (`unread_marks.rs`).
    Marked,
    /// A pane that is no agent's rang, or a program in it ended, since the person looked.
    Output,
}

impl Stand {
    pub(super) fn of(busy: Busy) -> Stand {
        match busy {
            Busy::Waiting => Stand::Waiting,
            Busy::Working => Stand::Working,
        }
    }

    /// What a row says of the program, after its name.
    pub(super) fn words(self) -> &'static str {
        match self {
            Stand::Waiting => tr!("is waiting for your answer"),
            Stand::Working => tr!("is still working"),
            Stand::Program => tr!("is running"),
            Stand::Left => tr!("was left running"),
            Stand::Failed => tr!("has failed, and you have not looked yet"),
            Stand::Limit => tr!("has reached its limit, and you have not looked yet"),
            Stand::Unseen => tr!("has finished, and you have not looked yet"),
            Stand::Marked => tr!("is marked as unread"),
            Stand::Output => tr!("has new output you have not seen"),
        }
    }

    /// Whether closing would end something that runs: what waits for the person, what works, a program and a command that was left. The others are what was not looked at.
    pub(super) fn runs(self) -> bool {
        matches!(self, Stand::Waiting | Stand::Working | Stand::Program | Stand::Left)
    }

    /// The dot of a row, in the colour that the tab's own mark has for the same state.
    pub(super) fn status(self) -> mark::Status {
        match self {
            Stand::Waiting => mark::Status::Needs,
            Stand::Working | Stand::Program | Stand::Left => mark::Status::Working,
            Stand::Failed => mark::Status::Failed,
            Stand::Limit => mark::Status::Limit,
            Stand::Unseen | Stand::Marked | Stand::Output => mark::Status::Unseen,
        }
    }
}

/// One program that closing would end: its pane, what it is called and how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub pane: PaneId,
    pub who: String,
    pub stand: Stand,
}

/// The rows the card names, in the order they are read (what waits first, then what works, then what ended unseen; the panes in the order they came in within each), at most `MOST`,
/// and how many more there were.
pub(super) fn rows(mut lines: Vec<Line>) -> (Vec<Line>, usize) {
    lines.sort_by_key(|line| line.stand);
    let more = lines.len().saturating_sub(MOST);
    lines.truncate(MOST);
    (lines, more)
}

/// The answers. `Close` is the yes that closes the way that loses the least (the server keeps what runs where it can, and ends it where it cannot), `Stop` is the yes that ends what runs
/// now, and `Row` takes the person to the pane of that row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Cancel,
    Go,
    Close,
    Stop,
    Row(usize),
}

impl Answer {
    /// What a button of `close_rule` is in the card's own terms.
    fn of(reply: Reply) -> Answer {
        match reply {
            Reply::Cancel => Answer::Cancel,
            #[cfg(test)]
            Reply::Stop => Answer::Stop,
            Reply::Keep(_) => Answer::Close,
        }
    }
}

/// The question that is open.
struct Ask {
    target: Target,
    /// The tab it is about, which is dimmed: the tab, or the tab that holds the pane. For `Target::Others` the tab that is kept, where the card hangs from.
    tab: u64,
    /// The tabs that the answer closes where the question is about several (`Target::Others`); none where it is about one tab or one pane.
    tabs: Vec<u64>,
    rows: Vec<Line>,
    /// How many more programs there are than the rows name.
    more: usize,
    /// Whether it names agents that stand in other panes than the ones closed: ones that these started, which closing ends with them.
    workers: bool,
    /// Whether something runs in what is closed (and not only something that was not looked at): the card then asks what to do with it.
    runs: bool,
    /// For how long the session server can keep what runs when the tab is closed, where it can (a whole tab); none where it cannot.
    keep: Option<u32>,
    /// Whether `Don't ask again` is ticked.
    never: bool,
    /// Where the card hangs from, in the window's points: under the chip of the tab in the strip, beside the list level with its row where the tabs are a list (`beside_row`), and at the
    /// pointer only where the row is not known.
    at: (f32, f32),
    /// What has the keyboard while the question is open, so that a key that comes is not typed into the pane under it.
    focus: FocusHandle,
}

impl Ask {
    /// What Return does: where something runs, the answer that loses nothing (keeping where the card offers it, else `Cancel`); where only what was not looked at is named, the person goes
    /// to the pane that wants them.
    fn return_answer(&self) -> Answer {
        if self.runs { Answer::of(close_rule::safe(self.keep)) } else { Answer::Go }
    }
}

/// What the window keeps of the question.
#[derive(Default)]
pub(super) struct State {
    open: Option<Ask>,
}

impl State {
    /// The question is put away without an answer (the close it asked about was made another way).
    pub(super) fn dismiss(&mut self) {
        self.open = None;
        probe::forget_named("close-ask");
    }

    /// Whether a question is open for this target.
    fn asks_about(&self, target: Target) -> bool {
        self.open.as_ref().is_some_and(|ask| ask.target == target)
    }

    /// Whether the open question is about this tab, whether or not what it asks about is still there: a tab that is closed puts its question away with it (`close_tab_at`).
    pub(super) fn is_about_tab(&self, tab: u64) -> bool {
        self.open.as_ref().is_some_and(|ask| ask.tab == tab || ask.tabs.contains(&tab))
    }

    /// Whether a question is open, for the tests.
    #[cfg(test)]
    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The programs the open question names, for the tests.
    #[cfg(test)]
    pub(super) fn named(&self) -> Vec<Line> {
        self.open.as_ref().map(|ask| ask.rows.clone()).unwrap_or_default()
    }

    /// What the open question is about, for the tests.
    #[cfg(test)]
    pub(super) fn target(&self) -> Option<Target> {
        self.open.as_ref().map(|ask| ask.target)
    }
}

impl Workspace {
    /// The tab that the open question is about, while the question is drawn: its chip or row is dimmed. Not once the tab or the pane that it asks about has gone another way (the program of the
    /// pane ended, the pane was closed from its own menu): no card is drawn then, and a tab that stood back for it would stay faint under none.
    pub(super) fn close_ask_tab(&self) -> Option<u64> {
        self.close_ask.open.as_ref().filter(|ask| self.close_ask_is_about_something(ask)).map(|ask| ask.tab)
    }

    /// The tab that stands back while the question is drawn: the tab that is asked about. A question about several tabs dims none, for the tab it hangs from is the one that stays.
    pub(super) fn close_ask_dims(&self) -> Option<u64> {
        self.close_ask.open.as_ref().filter(|ask| ask.tabs.is_empty()).and_then(|_| self.close_ask_tab())
    }

    /// Whether the tab that the question is about is still there, and the pane too where it is about a pane.
    fn close_ask_is_about_something(&self, ask: &Ask) -> bool {
        self.tabs.iter().any(|tab| tab.id == ask.tab)
            && match ask.target {
                Target::Pane(id) => self.panes.contains_key(&id),
                Target::Tab(_) | Target::Others { .. } => true,
            }
    }

    /// Opens the question for `target`, over the panes `leaves` that closing would end. Whether it opened: nothing opens where nothing is a reason to ask (`close_reasons.rs`; the caller says its line), and a question
    /// that is open for the same target stays as it is.
    pub(super) fn ask_to_close(&mut self, target: Target, leaves: &[PaneId], window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.close_ask.asks_about(target) {
            return true;
        }
        let ix = match target {
            Target::Tab(id) => self.tabs.iter().position(|tab| tab.id == id),
            Target::Pane(id) => self.tabs.iter().position(|tab| self.float.holds(tab, id)),
            Target::Others { keep, .. } => self.tabs.iter().position(|tab| tab.id == keep),
        };
        let Some(ix) = ix else { return false };
        // The tabs that an `Others` closes are the ones that hold the panes asked about. Each is looked at as a tab of its own is, and only what runs in it is named: the card says what the
        // answers end, and what was not looked at in the other tabs is not what `Close other tabs` has ever asked.
        let doomed: Vec<usize> = match target {
            Target::Others { .. } => (0..self.tabs.len()).filter(|&at| self.float.panes(&self.tabs[at]).iter().any(|pane| leaves.contains(pane))).collect(),
            Target::Tab(_) | Target::Pane(_) => Vec::new(),
        };
        let mut lines = if doomed.is_empty() {
            self.close_card_lines(ix, leaves, cx)
        } else {
            let mut lines = Vec::new();
            for &at in &doomed {
                let own = self.float.panes(&self.tabs[at]);
                lines.extend(self.close_card_lines(at, &own, cx).into_iter().filter(|line| line.stand.runs()));
            }
            lines
        };
        // A person who said not to ask about what runs is not asked about it by a card that stands for another reason (a pin, what was not looked at): that names its own reason only.
        if !self.config.ask_before_close_running {
            lines.retain(|line| !line.stand.runs());
        }
        if lines.is_empty() {
            return false;
        }
        let workers = lines.iter().any(|line| !leaves.contains(&line.pane));
        let runs = lines.iter().any(|line| line.stand.runs());
        // Whether the card can offer to keep what runs is the table's to say: a whole tab that the server can keep.
        let keep = if runs {
            let secs = if doomed.is_empty() { self.keep_secs_of(ix, cx) } else { self.keep_secs_of_running(&doomed, cx) };
            let way = Way { whole_tab: !matches!(target, Target::Pane(_)), keep_secs: secs, asks: true };
            match close_rule::plan(&self.work_of(&self.agents(cx), leaves, cx), way) {
                Plan::Ask { keep } => keep,
                Plan::Plain | Plan::Quiet(_) => None,
            }
        } else {
            None
        };
        let (rows, more) = rows(lines);
        let at = match (self.chip_box(ix), self.sidebar.beside.row_box(self.tabs[ix].id)) {
            (Some(chip), _) => (chip.x + chip.w / 2.0, chip.y + chip.h + 6.0),
            // A row of the list that the pointer is on: beside the list, level with the row.
            (None, Some(spot)) => {
                let design = |real: gpui_kit::Pixels| crate::scale::design(f32::from(real));
                let row = crate::layout::Rect::new(design(spot.origin.x), design(spot.origin.y), design(spot.size.width), design(spot.size.height));
                let view = crate::scale::viewport(window);
                let (width, height) = (f32::from(view.width), f32::from(view.height));
                let (list, at_right) = (self.list_width(width), self.list_at_right());
                let edge = crate::layout::Rect::new(if at_right { width - list } else { 0.0 }, 0.0, list, height);
                beside_row(row, edge, at_right, CARD_WIDTH.min((width - 2.0 * MARGIN).max(0.0)), width)
            }
            (None, None) => {
                let pointer = window.mouse_position();
                (crate::scale::design(f32::from(pointer.x)), crate::scale::design(f32::from(pointer.y)))
            }
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let tabs = doomed.iter().map(|&at| self.tabs[at].id).collect();
        self.close_ask.open = Some(Ask { target, tab: self.tabs[ix].id, tabs, rows, more, workers, runs, keep, never: false, at, focus });
        cx.notify();
        true
    }

    /// For how long closing keeps what runs in the tabs at `ixs` that have something running: the least of what each can, and none where one of them cannot, for the card would promise it
    /// for the lot.
    fn keep_secs_of_running(&self, ixs: &[usize], cx: &gpui_kit::App) -> Option<u32> {
        let roster = self.agents(cx);
        ixs.iter()
            .filter(|&&at| self.work_of(&roster, &self.float.panes(&self.tabs[at]), cx).any())
            .try_fold(u32::MAX, |least, &at| self.keep_secs_of(at, cx).map(|secs| least.min(secs)))
            .filter(|&secs| secs != u32::MAX)
    }

    /// The question was answered. `Cancel` leaves everything as it was, `Go` and a press on a row take the person to the pane of the first row or of that row, `Close` is the yes that closes
    /// the way that loses the least (what runs is kept where the server can keep it) and `Stop` the yes that ends what runs. Over the Board (a middle click on a card raised the question)
    /// `Cancel`, `Close` and `Stop` leave the Board standing with the keyboard back in it, as the answer to the question of a task does; going to a pane is the person leaving the Board
    /// for the pane, which the Board reads at the next frame. A closing answer with `Don't ask again` ticked turns the question off for what runs (`Ask before closing`).
    pub(super) fn answer_close_ask(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.close_ask.open.take() else { return };
        probe::forget_named("close-ask");
        self.question_over(cx);
        if ask.never && matches!(answer, Answer::Close | Answer::Stop) {
            self.stop_asking_to_close(cx);
        }
        // The row's pane may be an agent that the closed pane started, in a tab of its own: the person is taken to where it stands.
        let go_to = |this: &mut Self, row: usize, window: &mut Window, cx: &mut Context<Self>| match ask.rows.get(row).and_then(|line| {
            let tab = this.tabs.iter().position(|tab| this.float.holds(tab, line.pane)).or_else(|| this.tabs.iter().position(|tab| tab.id == ask.tab));
            tab.map(|ix| (ix, line.pane))
        }) {
            Some((ix, pane)) => {
                this.select_tab_at(ix, window, cx);
                this.focus_pane(pane, window, cx);
            }
            None => this.focus_current(window, cx),
        };
        match answer {
            Answer::Cancel => {
                if !self.focus_overview(window, cx) {
                    self.focus_current(window, cx);
                }
            }
            Answer::Go => go_to(self, 0, window, cx),
            Answer::Row(row) => go_to(self, row, window, cx),
            Answer::Close | Answer::Stop => match ask.target {
                Target::Tab(id) => {
                    if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                        if answer == Answer::Stop {
                            self.close_tab_for_good(ix, window, cx);
                        } else {
                            self.close_tab_at(ix, window, cx);
                        }
                        self.board_after_tab_closed(ix, window, cx);
                    }
                }
                Target::Others { keep, .. } => self.close_these_tabs(&ask.tabs, keep, answer == Answer::Stop, window, cx),
                Target::Pane(id) => {
                    if let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) {
                        // The only pane of a tab is the tab, as `request_close_pane` has it.
                        if self.float.panes(&self.tabs[ix]).len() == 1 {
                            if answer == Answer::Stop {
                                self.close_tab_for_good(ix, window, cx);
                            } else {
                                self.close_tab_at(ix, window, cx);
                            }
                            self.board_after_tab_closed(ix, window, cx);
                        } else {
                            // The tab stays, so the Board's front and keys are as they were: only the keyboard, which closing a pane gave to the pane in front, goes back.
                            self.close_pane_by_id(id, window, cx);
                            self.focus_overview(window, cx);
                        }
                    }
                }
            },
        }
        cx.notify();
    }

    /// `Don't ask again` was ticked on an answer that closed: closing stops asking about what runs, in this window now and in the settings file for every window.
    fn stop_asking_to_close(&mut self, cx: &mut Context<Self>) {
        self.config.ask_before_close_running = false;
        cx.emit(WorkspaceEvent::Setting(Pick::AskBeforeCloseRunning(false)));
    }

    /// The question, or nothing while none is open (or its tab, or its pane, has gone).
    pub(super) fn render_close_ask(&self, size: (f32, f32), cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(ask) = self.close_ask.open.as_ref().filter(|ask| self.close_ask_is_about_something(ask)) else {
            probe::forget_named("close-ask");
            return None;
        };
        let theme = self.theme;
        let (width, height) = size;
        let wide = CARD_WIDTH.min((width - 2.0 * MARGIN).max(0.0));
        let left = (ask.at.0 - wide / 2.0).clamp(MARGIN, (width - wide - MARGIN).max(MARGIN));
        let top = ask.at.1.clamp(MARGIN, (height - TALLEST).max(MARGIN));
        let answer = |name: &'static str, label: &'static str, kind: widgets::Kind, answer: Answer| {
            probe::named(
                widgets::button(name, label, kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.answer_close_ask(answer, window, cx);
                })),
                move || name.to_string(),
            )
            .into_any_element()
        };
        // The strong button is the one that Return presses (`Ask::return_answer`), so that what looks like the default is the default; the other yes is a tone, and `Cancel` is a word.
        let returned = ask.return_answer();
        let kind = |what: Answer| match (returned == what, what) {
            (true, _) => widgets::Kind::Primary,
            (false, Answer::Cancel) => widgets::Kind::Quiet,
            (false, _) => widgets::Kind::Secondary,
        };
        let mut actions = vec![answer("close-ask-cancel", tr!("Cancel"), kind(Answer::Cancel), Answer::Cancel)];
        if ask.runs {
            // Something runs: it is stopped, or, where the server can keep it, let go on. Where nothing can be kept, stopping is the only yes.
            let kept = ask.keep.is_some();
            actions.push(answer(if kept { "close-ask-stop" } else { "close-ask-close" }, tr!("Stop and close"), kind(Answer::Stop), Answer::Stop));
            if kept {
                actions.push(answer("close-ask-close", tr!("Close and keep running"), kind(Answer::Close), Answer::Close));
            }
        } else {
            if !ask.rows.is_empty() {
                actions.push(answer("close-ask-go", tr!("Go to pane"), kind(Answer::Go), Answer::Go));
            }
            actions.push(answer("close-ask-close", tr!("Close"), kind(Answer::Close), Answer::Close));
        }
        let rows = ask.rows.iter().enumerate().map(|(ix, line)| {
            probe::named(
                div()
                    .id(("close-ask-row-press", ix))
                    .w_full()
                    .flex()
                    // The dot stays by the first line: where the words do not fit beside the name they go under it.
                    .items_start()
                    .gap(px(anatomy::GAP))
                    .cursor_pointer()
                    .tooltip(widgets::tip(tr!("Go to pane"), None, None, theme))
                    // A row is a way to its pane.
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.answer_close_ask(Answer::Row(ix), window, cx);
                    }))
                    .child(div().flex_none().mt(px((anatomy::SUB_LINE - ROW_DOT) / 2.0)).child(widgets::dot(line.stand.status().colour(theme), ROW_DOT)))
                    // The name and how it stands: on one line, the words at the end, where they fit; else the words go whole under the name, and
                    // the name is not cut to a few letters by a long sentence.
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_wrap()
                            .justify_between()
                            .gap_x(px(anatomy::GAP))
                            .text_size(px(anatomy::SUB))
                            .line_height(px(anatomy::SUB_LINE))
                            .child(div().flex_none().max_w_full().truncate().text_color(theme.text).child(SharedString::from(line.who.clone())))
                            .child(div().flex_none().max_w_full().truncate().text_color(theme.text_dim).child(SharedString::from(line.stand.words()))),
                    ),
                move || format!("close-ask-row-{ix}"),
            )
        });
        let more = (ask.more > 0).then(|| {
            anatomy::sub(theme.text_dim).child(SharedString::from(tr_n!(ask.more, "and {n} more", "and {n} more")))
        });
        let title = match ask.target {
            Target::Tab(_) => tr!("Close this tab?").to_string(),
            Target::Pane(_) => tr!("Close this pane?").to_string(),
            Target::Others { .. } => tr_n!(ask.tabs.len(), "Close {n} tab?", "Close {n} tabs?"),
        };
        // What closing does is said where something runs in what is closed; where only what was not looked at is named, that is said instead.
        let note = close_words::card_note(ask.runs, ask.workers, ask.keep, ask.tabs.len());
        // The line that turns the question off for what runs: not where nothing runs, for the question that stays then is another.
        let never = ask.runs.then(|| {
            probe::named(
                div()
                    .id("close-ask-never-press")
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(anatomy::GAP))
                    .cursor_pointer()
                    .child(crate::workspace::card::branch_cleanup::tick_box(("close-ask-tick", 0_usize), ask.never, theme))
                    .child(anatomy::sub(theme.text_dim).child(SharedString::from(tr!("Don\u{2019}t ask again"))))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(ask) = this.close_ask.open.as_mut() {
                            ask.never = !ask.never;
                        }
                        cx.notify();
                    })),
                || "close-ask-never".to_string(),
            )
        });
        // Three answers stand one over the other, the main one lowest; two sit in a row.
        let foot = if actions.len() > 2 { anatomy::foot_column(actions) } else { anatomy::foot(actions) };
        let card = anatomy::frame(&theme, Tone::Floating)
            .absolute()
            .top(px(top))
            .left(px(left))
            .w(px(wide))
            .p(px(anatomy::PAD))
            .gap(px(anatomy::GAP))
            // A press on the card is not a press on the pane under it, nor the click away that says `Cancel`.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(anatomy::head(&theme, title, [anatomy::sub(theme.text_dim).child(SharedString::from(note))]))
            .child(div().w_full().flex().flex_col().gap(px(anatomy::ROW_GAP)).children(rows).children(more))
            .children(never)
            .child(foot);
        Some(
            div()
                .id("close-ask-layer")
                // Where the keyboard is, a mode's keys are never heard (`keymap::modes::TEXT_PLACES`).
                .key_context(modes::CLOSE_ASK)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&ask.focus)
                // Esc and a click away are `Cancel`; Return is the answer that loses nothing: keeping where the card offers it, else the card goes and nothing is closed (`close_rule::safe`).
                // Where only what was not looked at is named, Return goes to the pane that wants the person, which closes nothing.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                    "escape" => {
                        cx.stop_propagation();
                        this.answer_close_ask(Answer::Cancel, window, cx);
                    }
                    "enter" => {
                        cx.stop_propagation();
                        let answer = this.close_ask.open.as_ref().map_or(Answer::Cancel, Ask::return_answer);
                        this.answer_close_ask(answer, window, cx);
                    }
                    _ => {}
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        // The second press of a double click on the close is not the answer to a question that nobody has read.
                        if event.click_count < 2 {
                            this.answer_close_ask(Answer::Cancel, window, cx);
                        }
                    }),
                )
                .child(controls::mount(probe::named(card, || "close-ask".to_string()), "close-ask"))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(pane: PaneId, stand: Stand) -> Line {
        Line { pane, who: format!("agent {pane}"), stand }
    }

    #[test]
    fn what_waits_for_the_person_is_read_first_then_what_works_then_what_ended_unseen() {
        let (rows, more) = rows(vec![line(1, Stand::Unseen), line(2, Stand::Working), line(3, Stand::Waiting), line(4, Stand::Working), line(5, Stand::Waiting)]);
        assert_eq!(rows.iter().map(|line| line.pane).collect::<Vec<_>>(), vec![3, 5, 2, 4, 1], "waits, then works, then ended; the panes in the order they came in within each");
        assert_eq!(more, 0);
    }

    #[test]
    fn the_card_names_a_few_programs_and_counts_the_rest() {
        let lines: Vec<Line> = (0..(MOST as u32 + 3)).map(|pane| line(pane, Stand::Working)).collect();
        let (rows, more) = rows(lines);
        assert_eq!(rows.len(), MOST);
        assert_eq!(more, 3, "the programs that are not named are counted");
        assert_eq!(rows[0].pane, 0, "the first that came in is named first");
        let (rows, more) = super::rows(vec![line(9, Stand::Waiting)]);
        assert_eq!((rows.len(), more), (1, 0));
    }

    #[test]
    fn a_busy_agent_is_a_row_of_the_state_it_is_busy_in() {
        assert_eq!(Stand::of(Busy::Waiting), Stand::Waiting);
        assert_eq!(Stand::of(Busy::Working), Stand::Working);
    }

    #[test]
    fn every_state_has_the_dot_that_the_tab_has_for_it_and_words_of_its_own() {
        assert_eq!(Stand::Waiting.status(), mark::Status::Needs);
        assert_eq!(Stand::Working.status(), mark::Status::Working);
        assert_eq!(Stand::Unseen.status(), mark::Status::Unseen);
        let words: std::collections::HashSet<&str> = [Stand::Waiting, Stand::Working, Stand::Unseen].into_iter().map(Stand::words).collect();
        assert_eq!(words.len(), 3, "three states, three sentences");
    }
}
