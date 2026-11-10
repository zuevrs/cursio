//! What a Thread holds of its reviews, and the doors into them: the window's way to list the agents that are ready, the button's menu, and what a pick starts.

use super::menu;
use super::offer::{Candidate, has_something, in_order};
use super::run::{Outcome, Run};
use super::*;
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
    /// How many reviews this window began for this Thread: the next one is the number after it.
    pub(super) next: u64,
    /// How the reviews that ended ended, in the order they did.
    pub(super) outcomes: Vec<(u64, Outcome)>,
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
        let list = in_order(source(cx));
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
                menu::fill(menu, list, pick, theme)
            },
            window,
            cx,
        );
    }

    /// An agent was picked for the turn whose last answer is the row `ix`.
    fn review_picked(&mut self, ix: usize, candidate: Candidate, _window: &mut Window, cx: &mut Context<Self>) {
        self.begin_review(ix, candidate, cx);
    }
}
