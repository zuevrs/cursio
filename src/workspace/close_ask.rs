//! The question that closing a tab or a pane asks while an agent of it is busy (b3322, his A1065a; Rex Beta's popover over a tab that is closed on running programs). It was one quiet line
//! in the pane ("Claude Code is working. Close it again to confirm") and a second press of the close; now a small card opens under the tab that is being closed, names each program that
//! closing would end and how it stands (waits for the person, works, ended and was not looked at), and has three answers: `Cancel` (Esc), `Go to pane` (Return: the person goes to the pane
//! that wants them first) and `Close`, the one yes. The tab is dimmed while the card is up, so that what is asked about is seen.
//!
//! What did not change: a second press of the close, once the question could be read and in a few seconds (`confirm::Confirm`), is still the yes, and it takes the card away with it. A tab
//! that is only pinned or locked, a program that runs in front of a shell, and the bulk closes (the tabs but one, a project's tabs, the chosen ones) ask with the line as before: the card
//! is for a tab or a pane that has a program to name or, where the tab is not the one in front, something that came since the person looked (`close_reasons.rs`, b4154). Only the card's
//! rows are the pane's own words; the question and the answers are the window's.
//!
//! Over the Board (a middle click on the card of a tab raises it) the card is a form that has the keyboard by right, as the question of a task is (`overview_left`): the Board stays under it,
//! `Cancel` and `Close` give the keyboard back to the Board, and `Go to pane` is the person leaving the Board for the pane.

use super::tab_ops::Busy;
use super::*;
use crate::design::{Tone, card as anatomy};
use crate::keymap::modes;

/// How wide the card is, in points, and how near the window's edge it may come.
const CARD_WIDTH: f32 = 320.0;
const MARGIN: f32 = 8.0;
/// How many programs the card names before it says how many more there are.
pub(super) const MOST: usize = 5;
/// How clear the tab is while the card asks about it: the tab is seen, and what is asked is not the tab's.
pub(super) const DIM: f32 = 0.45;

/// What closing asks about: the tab, or one pane of a tab that has others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Tab(u64),
    Pane(PaneId),
}

/// How a program that closing would end, or a pane that was not looked at, stands, in the order the card reads them: what waits for the person first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stand {
    Waiting,
    Working,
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
            Stand::Unseen => tr!("has finished, and you have not looked yet"),
            Stand::Marked => tr!("is marked as unread"),
            Stand::Output => tr!("has new output you have not seen"),
        }
    }

    /// Whether closing would end something that runs: what waits for the person and what works. The others are what was not looked at.
    pub(super) fn runs(self) -> bool {
        matches!(self, Stand::Waiting | Stand::Working)
    }

    /// The dot of a row, in the colour that the tab's own mark has for the same state.
    pub(super) fn status(self) -> mark::Status {
        match self {
            Stand::Waiting => mark::Status::Needs,
            Stand::Working => mark::Status::Working,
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

/// The three answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Cancel,
    Go,
    Close,
}

/// The question that is open.
struct Ask {
    target: Target,
    /// The tab it is about, which is dimmed: the tab, or the tab that holds the pane.
    tab: u64,
    rows: Vec<Line>,
    /// How many more programs there are than the rows name.
    more: usize,
    /// Whether it names agents that stand in other panes than the ones closed: ones that these started, which closing ends with them.
    workers: bool,
    /// Where the card hangs from, in the window's points: under the chip of the tab in the strip, at the pointer where the tabs are a list.
    at: (f32, f32),
    /// What has the keyboard while the question is open, so that a key that comes is not typed into the pane under it.
    focus: FocusHandle,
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
        self.open.as_ref().is_some_and(|ask| ask.tab == tab)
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

    /// Whether the tab that the question is about is still there, and the pane too where it is about a pane.
    fn close_ask_is_about_something(&self, ask: &Ask) -> bool {
        self.tabs.iter().any(|tab| tab.id == ask.tab)
            && match ask.target {
                Target::Pane(id) => self.panes.contains_key(&id),
                Target::Tab(_) => true,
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
        };
        let Some(ix) = ix else { return false };
        let lines = self.close_card_lines(ix, leaves, cx);
        if lines.is_empty() {
            return false;
        }
        let workers = lines.iter().any(|line| !leaves.contains(&line.pane));
        let (rows, more) = rows(lines);
        let at = match self.chip_box(ix) {
            Some(chip) => (chip.x + chip.w / 2.0, chip.y + chip.h + 6.0),
            None => {
                let pointer = window.mouse_position();
                (crate::scale::design(f32::from(pointer.x)), crate::scale::design(f32::from(pointer.y)))
            }
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.close_ask.open = Some(Ask { target, tab: self.tabs[ix].id, rows, more, workers, at, focus });
        cx.notify();
        true
    }

    /// The question was answered. `Cancel` leaves everything as it was, `Go` takes the person to the pane that wants them first (the first row's), and `Close` is the yes. Over the Board (a middle click
    /// on a card raised the question) `Cancel` and `Close` leave the Board standing with the keyboard back in it, as the answer to the question of a task does; `Go` is the person leaving the Board for
    /// the pane, which the Board reads at the next frame.
    pub(super) fn answer_close_ask(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.close_ask.open.take() else { return };
        probe::forget_named("close-ask");
        self.closing_pinned.forget();
        match answer {
            Answer::Cancel => {
                if !self.focus_overview(window, cx) {
                    self.focus_current(window, cx);
                }
            }
            // The first row may be an agent that the closed pane started, in a tab of its own: the person is taken to where it stands.
            Answer::Go => match ask.rows.first().and_then(|line| {
                let tab = self.tabs.iter().position(|tab| self.float.holds(tab, line.pane)).or_else(|| self.tabs.iter().position(|tab| tab.id == ask.tab));
                tab.map(|ix| (ix, line.pane))
            }) {
                Some((ix, pane)) => {
                    self.select_tab_at(ix, window, cx);
                    self.focus_pane(pane, window, cx);
                }
                None => self.focus_current(window, cx),
            },
            Answer::Close => match ask.target {
                Target::Tab(id) => {
                    if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                        self.close_tab_at(ix, window, cx);
                        self.board_after_tab_closed(ix, window, cx);
                    }
                }
                Target::Pane(id) => {
                    if let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) {
                        // The only pane of a tab is the tab, as `request_close_pane` has it.
                        if self.float.panes(&self.tabs[ix]).len() == 1 {
                            self.close_tab_at(ix, window, cx);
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
        let top = ask.at.1.clamp(MARGIN, (height - 220.0).max(MARGIN));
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
        let mut actions = vec![answer("close-ask-cancel", tr!("Cancel"), widgets::Kind::Quiet, Answer::Cancel)];
        if !ask.rows.is_empty() {
            actions.push(answer("close-ask-go", tr!("Go to pane"), widgets::Kind::Quiet, Answer::Go));
        }
        actions.push(answer("close-ask-close", tr!("Close"), widgets::Kind::Primary, Answer::Close));
        let rows = ask.rows.iter().enumerate().map(|(ix, line)| {
            probe::named(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(anatomy::GAP))
                    .child(widgets::dot(line.stand.status().colour(theme), 7.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_size(px(anatomy::SUB))
                            .line_height(px(anatomy::SUB_LINE))
                            .text_color(theme.text)
                            .child(SharedString::from(line.who.clone())),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(anatomy::SUB))
                            .line_height(px(anatomy::SUB_LINE))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(line.stand.words())),
                    ),
                move || format!("close-ask-row-{ix}"),
            )
        });
        let more = (ask.more > 0).then(|| {
            anatomy::sub(theme.text_dim).child(SharedString::from(tr_n!(ask.more, "and {n} more", "and {n} more")))
        });
        let title = match ask.target {
            Target::Tab(_) => tr!("Close this tab?"),
            Target::Pane(_) => tr!("Close this pane?"),
        };
        // What closing ends is said where something runs in what is closed; where only what was not looked at is named, that is said instead.
        let note = match (ask.rows.iter().any(|line| line.stand.runs()), ask.workers) {
            (true, true) => tr!("Closing it ends what is running in it and the agents it started."),
            (true, false) => tr!("Closing it ends what is running in it."),
            (false, _) => tr!("There is something in it that you have not looked at."),
        };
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
            .child(anatomy::foot(actions));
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
                // Esc and a click away are `Cancel`; Return goes to the pane that wants the person, which closes nothing.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                    "escape" => {
                        cx.stop_propagation();
                        this.answer_close_ask(Answer::Cancel, window, cx);
                    }
                    "enter" => {
                        cx.stop_propagation();
                        this.answer_close_ask(Answer::Go, window, cx);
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
