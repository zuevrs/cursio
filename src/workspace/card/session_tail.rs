//! The rows at the foot of the Sessions list that are controls and not sessions, and what a key does with them (the third audit's S3-2
//! and S3-4): `More sessions (N)`, the line of a search whose matches are all archived, an agent's `Load` or `Retry` line, and the
//! `No title (N)` fold of the sessions that their agent never named (`design26_sessions_door` s2). The arrow keys, Home and End walk them
//! after the last session in the order they are drawn, and Enter and Space
//! press them as a click does: one place for what each of them does (`press_tail`), for the mouse and for the keys.

use super::session_rows::{Arranged, Filter};
use super::*;

/// A row after the last session that a key can stop at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Tail {
    /// The line that lists the older days that were left out, `More sessions (N)`, and, once they are listed, folds them away again, `Show fewer`
    /// (build164 s4): one stop in the walk, which is where the row is, and a press that turns the one into the other.
    More,
    /// The line that says that what was searched for is among the archived sessions only: `Only in Archived (N)`.
    OnlyArchived,
    /// An agent's line that asks it for its sessions when it is pressed: `Load`, or `Retry` after it did not say. By the agent's name.
    Ask(String),
    /// The fold of the sessions with no title: `No title (N)`, or `Hide no title (N)` when it is open.
    Untitled,
    /// An agent's line that brings a page of the sessions that are in no Project's folder and were not begun here: `Show other sessions of ...`, then `Show more ...`. By the agent's key.
    Rest(String),
    /// The line that puts what `Rest` brought away again: `Hide other sessions of ...`. By the agent's key.
    RestHide(String),
}

/// The stops at the foot of the list, in the order the rows are drawn.
pub(super) fn tail_of(more: bool, only_archived: bool, asks: Vec<String>, rests: Vec<Tail>, untitled: bool) -> Vec<Tail> {
    let mut tail = Vec::new();
    if only_archived {
        tail.push(Tail::OnlyArchived);
    }
    if more {
        tail.push(Tail::More);
    }
    tail.extend(asks.into_iter().map(Tail::Ask));
    tail.extend(rests);
    if untitled {
        tail.push(Tail::Untitled);
    }
    tail
}

/// Whether what was searched for has matches among the archived sessions only, and the fold that lists them is shut. The list has no row
/// then, and the line that says "No session matches that" would say that a session that is only put away is gone.
pub(super) fn only_in_archived(filter: &Filter, arranged: &Arranged) -> bool {
    filter.narrows() && !filter.archived && arranged.pinned.is_empty() && arranged.rest.is_empty() && arranged.archived > 0
}

impl Workspace {
    /// The agents whose line in the list is pressed (`asked_notes`), in the order the lines are drawn: the one that did not say when it was
    /// asked by itself (its line offers to ask again), then each that is asked only when it is pressed and is not being asked now.
    pub(super) fn asked_stops(&self, root: &Path) -> Vec<String> {
        let card = &self.files.card;
        let askers = self.card_askers();
        let busy = |name: &str| card.asking.iter().any(|asking| asking.name == name && asking.root == root);
        let failed = askers
            .iter()
            .filter(|asker| !asker.on_click)
            .find(|asker| card.unsaid.contains_key(&(asker.name.clone(), root.to_path_buf())))
            .map(|asker| asker.name.clone());
        failed.into_iter().chain(askers.iter().filter(|asker| asker.on_click && !busy(&asker.name)).map(|asker| asker.name.clone())).collect()
    }

    /// The stops at the foot of the list of the project at `root`, as the list is drawn now.
    pub(super) fn sessions_tail(&self, root: &Path, cx: &mut Context<Self>) -> Vec<Tail> {
        let Some(cached) = self.cached_sessions(root, cx) else { return Vec::new() };
        // The line at the foot goes with the rows that were put away.
        if self.history_folded(root, &cached) {
            return Vec::new();
        }
        let (filter, arranged) = (&cached.filter, &cached.arranged);
        let hidden = self.hidden_rest(&cached);
        let folds = if self.sessions_are_rows() {
            session_rows::list_folds_back(self.sidebar.past_open.contains(root), filter, arranged.rest.len())
        } else {
            session_rows::folds_back(self.files.card.more, filter, arranged.rest.len())
        };
        if self.sessions_are_rows() {
            // The past rows of the list have `Show N more` at their foot and no other row to press: the archived and the untitled sessions, an agent's own line and what a search found
            // only among the archived ones are the card's (`past_rows.rs`).
            return tail_of(hidden > 0 || folds, false, Vec::new(), Vec::new(), false);
        }
        // The card has no fold of the archived ones at its foot either: the switch is in its funnel (`funnel_lines_in_list`), so no stop is there.
        tail_of(hidden > 0 || folds, only_in_archived(filter, arranged), self.asked_stops(root), self.rest_stops(root, filter), arranged.untitled > 0)
    }

    /// What a press does on a stop (the click of its row, and Enter and Space on it).
    pub(super) fn press_tail(&mut self, stop: &Tail, cx: &mut Context<Self>) {
        match stop {
            Tail::More => self.press_more(cx),
            Tail::OnlyArchived => self.files.card.show_archived = true,
            Tail::Untitled => self.files.card.show_untitled = !self.files.card.show_untitled,
            Tail::Ask(name) => self.press_ask(name, cx),
            Tail::Rest(key) => self.press_rest(key, true, cx),
            Tail::RestHide(key) => self.press_rest(key, false, cx),
        }
        cx.notify();
    }

    /// A press on `More sessions` lists another batch of the rows that are left out (`MORE_STEP`); a press on `Show fewer`, the line that stands where all of them are
    /// listed, folds the list back to its first rows. Which of the two it is, is what the list is now: the one stop is both lines.
    fn press_more(&mut self, cx: &mut Context<Self>) {
        // In the list of tabs the line is `More (N)` of the project in front, which lists all of what its first rows leave out, and `Show fewer`, which puts it back (`toggle_past_open`).
        if self.sessions_are_rows() {
            if let Some(root) = self.sessions_root() {
                self.toggle_past_open(&root, cx);
            }
            return;
        }
        let hidden = self.sessions_root().and_then(|root| self.cached_sessions(&root, cx)).map_or(0, |cached| self.hidden_rest(&cached));
        let card = &mut self.files.card;
        card.more = if hidden > 0 { card.more.saturating_add(session_rows::MORE_STEP) } else { 0 };
    }

    /// Whether the line at the foot of the list of `root` is the one that lists more, and not `Show fewer`: no press has listed the rest of what the first rows leave out.
    pub(super) fn more_is_shut(&self, root: &Path) -> bool {
        if self.sessions_are_rows() { !self.sidebar.past_open.contains(root) } else { self.files.card.more == 0 }
    }

    /// The ring stays on the row that a key pressed after the press changed the list: `Show fewer` takes the rows it folds away from under the ring; the place that the key was on is
    /// not the row's any more.
    pub(super) fn ring_follows(&mut self, root: &Path, running: usize, stop: &Tail, cx: &mut Context<Self>) {
        let earlier = self.shown_earlier_rows(root, cx).len();
        if let Some(at) = self.sessions_tail(root, cx).iter().position(|one| one == stop) {
            self.files.card.session_pick = running + earlier + at;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stops_come_in_the_order_the_rows_are_drawn_and_only_those_that_are_there() {
        let asks = || vec!["Claude Code".to_string(), "Codex".to_string()];
        assert_eq!(tail_of(true, false, asks(), Vec::new(), false), [Tail::More, Tail::Ask("Claude Code".into()), Tail::Ask("Codex".into())]);
        assert_eq!(tail_of(false, true, Vec::new(), Vec::new(), false), [Tail::OnlyArchived], "the line of a search that only the archived ones answer is a stop");
        assert_eq!(tail_of(true, true, Vec::new(), Vec::new(), false), [Tail::OnlyArchived, Tail::More], "and it comes first");
        assert!(tail_of(false, false, Vec::new(), Vec::new(), false).is_empty(), "a list with nothing under its last session has no stop under it");
        // `design26_sessions_door` s2: the fold of the sessions with no title is the last stop (it is drawn there).
        assert_eq!(tail_of(true, false, asks(), Vec::new(), true), [Tail::More, Tail::Ask("Claude Code".into()), Tail::Ask("Codex".into()), Tail::Untitled]);
        assert_eq!(tail_of(false, false, Vec::new(), Vec::new(), true), [Tail::Untitled]);
        // The lines that bring the rest of an agent stand after the agents' own lines and before the fold of the untitled ones, as they are drawn.
        let rests = || vec![Tail::Rest("claude".into()), Tail::RestHide("claude".into())];
        assert_eq!(
            tail_of(true, false, asks(), rests(), true),
            [Tail::More, Tail::Ask("Claude Code".into()), Tail::Ask("Codex".into()), Tail::Rest("claude".into()), Tail::RestHide("claude".into()), Tail::Untitled]
        );
    }

    #[test]
    fn a_search_that_only_the_archived_answer_is_told_from_one_that_nothing_answers() {
        let search = Filter { text: "rename".to_string(), ..Filter::default() };
        let none = Arranged::default();
        let some = Arranged { archived: 2, ..Arranged::default() };
        assert!(only_in_archived(&search, &some));
        assert!(!only_in_archived(&search, &none), "no archived session answers: nothing goes with that");
        assert!(!only_in_archived(&Filter { archived: true, ..search.clone() }, &some), "the fold is open: the rows are in the list");
        assert!(!only_in_archived(&Filter::default(), &some), "no search: every session here is archived, which the list says as it does");
        assert!(!only_in_archived(&search, &Arranged { rest: vec![0], archived: 2, ..Arranged::default() }), "a live match is a row");
    }
}
