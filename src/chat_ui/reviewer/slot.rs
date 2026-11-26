//! What a Thread holds of its reviews, and the doors into them: the window's way to list the agents that are ready, the button's menu, what a pick starts, the cards of the
//! reviews that were done and what the buttons of a card do.

use super::card::{Act, Going, Shown};
use super::offer::{Candidate, has_something, in_order};
use super::run::Run;
use super::verdicts::{Asked, State, TurnKey, Verdicts, end_row};
use super::{kept, menu};
use super::*;
use crate::chat_ui::side::Phase;
use std::collections::HashSet;
use std::rc::Rc;

/// Where the window gets the agents that are ready, when a person presses `Review with…`: the first screen's own list (`welcome::plan::readiness`), each with
/// whether it is the Thread's own and, where it cannot be offered, why. Not given to a Thread that the window gave no way (a Computer's, or a Manager's).
pub(crate) type Source = Rc<dyn Fn(&App) -> Vec<Candidate>>;

/// What a Thread has of its reviews.
#[derive(Default)]
pub(in crate::chat_ui) struct Slot {
    /// How the window lists the agents; none for a Thread that has no review.
    source: Option<Source>,
    /// The reviews that go on in this window, each with the reviewer's pane (`run`).
    pub(super) runs: Vec<Run>,
    /// The cards of the reviews, the ones that go on and the ones that ended (`verdicts`).
    pub(super) verdicts: Verdicts,
    /// The cards that show all of the answer and not its first paragraph.
    open: HashSet<u64>,
    /// Whether the end of the Thread is already asked to close the reviewers' panes.
    pub(super) hooked: bool,
}

impl ChatView {
    /// The window's way to list the agents that can review (see `Source`).
    pub(crate) fn set_review_source(&mut self, source: Source) {
        self.reviewer.source = Some(source);
    }

    /// Whether the strip under the answer at `ix`, which ends the turn that ends at `end` (`cards::turn_end`), has `Review with…`: this Thread was given a way
    /// to list the agents, it is on this computer, and the turn changed a file or said code. Nothing here reads the disk or the agents: it is asked for every row of
    /// every frame, and the list is made only when the button is pressed.
    pub(in crate::chat_ui) fn review_is_offered(&self, log: &crate::chat::ChatLog, end: usize) -> bool {
        self.reviewer.source.is_some() && self.local && has_something(&log.items, end, &crate::chat_ui::govern::folder_of(&log.cwd))
    }

    /// Opens the list of `Review with…` at `at`, for the turn whose last answer is the row `ix`.
    pub(in crate::chat_ui) fn open_review_menu(&mut self, ix: usize, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.reviewer.source.clone() else { return };
        // What has been asked of this turn already is read when the list opens, and the list says it: one review at a time for a turn, and `Reviewed already` once one has answered.
        let asked = self.terminal.read(cx).chat().and_then(|log| TurnKey::of(&log.items, ix)).map_or(Asked::Not, |turn| self.reviewer.verdicts.asked(turn));
        let plan = menu::plan(in_order(source(cx)), &asked);
        self.open_popup(
            "chat-review-popup",
            at,
            move |menu, view, theme| {
                let pick: menu::Pick = Rc::new(move |candidate, window, cx| {
                    view.update(cx, |this, cx| {
                        this.close_small_menu(window, cx);
                        this.review_picked(ix, candidate, window, cx);
                    })
                    .ok();
                });
                menu::fill(menu, plan.clone(), pick, theme)
            },
            window,
            cx,
        );
    }

    /// An agent was picked for the turn whose last answer is the row `ix`.
    fn review_picked(&mut self, ix: usize, candidate: Candidate, _window: &mut Window, cx: &mut Context<Self>) {
        self.begin_review(ix, candidate, cx);
    }

    /// The cards under the row `ix`, for the row to draw: the row must be the last answer of a turn that is over, and the turn must have a card. Nothing is read when no review
    /// was ever asked in this Thread, which is the case of every row of nearly every Thread.
    pub(super) fn review_cards_at(&self, ix: usize, cx: &App) -> Option<Shown> {
        if self.reviewer.verdicts.is_empty() {
            return None;
        }
        let log = self.terminal.read(cx).chat()?;
        let idle = !chat_msgs::Now::of(log).busy;
        cards::turn_end(&log.items, log.history, idle, ix)?;
        let key = TurnKey::of(&log.items, ix)?;
        // A card that reads is told how long it has gone on (the card reads no clock: the window's own, which the tests move, says it) and whether the reviewer's pane is up.
        let now = crate::widgets::now();
        let cards: Vec<_> = self
            .reviewer
            .verdicts
            .under(key)
            .map(|card| {
                let going = (card.state == State::Reading).then(|| match self.reviewer.runs.iter().find(|run| run.id == card.id) {
                    Some(run) => Going { secs: now.saturating_duration_since(run.since).as_secs(), up: !matches!(run.phase, Phase::Starting) },
                    None => Going { secs: 0, up: false },
                });
                (card.clone(), self.reviewer.open.contains(&card.id), going)
            })
            .collect();
        (!cards.is_empty()).then(|| Shown { main: log.who.clone(), cards })
    }

    /// What the eye under the answer at `ix` says while a review of its turn goes (`Reviewing with Codex`, the words of the card's own head): the strip puts them in the eye's tip and
    /// the mark that tells work on the eye. None where no review of the turn goes.
    pub(in crate::chat_ui) fn review_going_at(&self, ix: usize, cx: &App) -> Option<String> {
        if self.reviewer.verdicts.is_empty() {
            return None;
        }
        let key = self.terminal.read(cx).chat().and_then(|log| TurnKey::of(&log.items, ix))?;
        match self.reviewer.verdicts.asked(key) {
            Asked::Reading(names) => Some(super::card::eye_tip_of(&names.join(", "))),
            Asked::Not | Asked::Done(_) => None,
        }
    }

    /// The cards of the reviews under the row `ix`, and whether the card `id` shows all of its answer, for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn review_cards_for_tests(&self, ix: usize, cx: &App) -> Option<(String, Vec<super::verdicts::Verdict>)> {
        self.review_cards_at(ix, cx).map(|shown| (shown.main, shown.cards.into_iter().map(|(card, ..)| card).collect()))
    }

    /// Whether the card `id` shows all of its answer.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn review_is_open(&self, id: u64) -> bool {
        self.reviewer.open.contains(&id)
    }

    /// What the eye under the answer at `ix` says while a review of its turn goes, for the tests: the words of its tip, none where no review of the turn goes.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn review_tip_for_tests(&self, ix: usize, cx: &App) -> Option<String> {
        self.review_going_at(ix, cx)
    }

    /// The cards of the Thread's session that an earlier window kept are read, once, as soon as the session is known (`kept`): the rows of their turns are measured again, for
    /// each has a card under it that the first measure did not know.
    pub(in crate::chat_ui) fn verdicts_load(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.terminal.read(cx).chat().and_then(|log| log.session.clone()).filter(|session| !session.is_empty()) else { return };
        if self.reviewer.verdicts.was_read(&session) {
            return;
        }
        let cards = kept::load(&session);
        if self.reviewer.verdicts.read_from(&session, cards) {
            for turn in self.reviewer.verdicts.turns() {
                self.remeasure_turn(turn, cx);
            }
            cx.notify();
        }
    }

    /// The row that ends the turn `turn` is measured again: a card came to it, changed or went.
    fn remeasure_turn(&mut self, turn: TurnKey, cx: &mut Context<Self>) {
        let row = self.terminal.read(cx).chat().and_then(|log| end_row(&log.items, turn));
        if let Some(row) = row {
            self.remeasure_message(row, cx);
        }
    }

    /// The cards under `turn` changed: the row they stand under is measured again, the cards that have ended are filed with the session, and the window is drawn.
    pub(super) fn cards_changed(&mut self, turn: TurnKey, cx: &mut Context<Self>) {
        self.remeasure_turn(turn, cx);
        if let Some(session) = self.terminal.read(cx).chat().and_then(|log| log.session.clone()).filter(|session| !session.is_empty())
            && let Err(error) = kept::save(&session, &self.reviewer.verdicts.kept())
        {
            eprintln!("cursio: the cards of the reviews of a Thread could not be kept: {}", crate::io_words::why(&error));
        }
        cx.notify();
    }

    /// A button of the card `id` was pressed.
    pub(in crate::chat_ui) fn review_card_act(&mut self, id: u64, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.reviewer.verdicts.get(id).cloned() else { return };
        match act {
            Act::Open => {
                if !self.reviewer.open.remove(&id) {
                    self.reviewer.open.insert(id);
                }
                self.remeasure_turn(card.turn, cx);
                cx.notify();
            }
            Act::Send => {
                // The findings are quoted in the field, behind the words of who found them, and nothing is sent: the person reads them, writes on and sends.
                let Some(answer) = card.answer() else { return };
                self.add_text(&super::card::quote_of(&card.who, answer), window, cx);
                window.focus(&self.focus, cx);
            }
            Act::Dismiss | Act::Stop => {
                // A review that is still reading is stopped (`Stop` is the button of a card that reads, and does what `Dismiss` did on it): its pane is closed and its answer, if one
                // comes, is not wanted.
                if let Some(at) = self.reviewer.runs.iter().position(|run| run.id == id) {
                    self.reviewer.runs.remove(at).close(cx);
                }
                self.reviewer.verdicts.dismiss(id);
                self.reviewer.open.remove(&id);
                self.cards_changed(card.turn, cx);
            }
        }
    }
}
