//! Choosing several rows of the Sessions list at once (b3713; Cursor's sidebar chooses its rows with a click that holds Command or Shift, and the window already chooses tabs so, `tab_select`).
//! A click on a row with the secondary key held (Command on a Mac, Control on a PC) chooses it or lets it go, a click with Shift chooses every row from the one clicked last to this one, as
//! the list shows them, and a bar between the head and the list does one thing to all of the chosen rows together: Archive or Unarchive for the sessions that are over, Mark as read for the
//! agents that finished or asked while nobody was looking. Escape, or a click with no key held, lets them go.
//!
//! What is chosen is of the window and is not saved. A row that the list does not show now (put away, left out by the filter) is let go of at the next frame (`forget_gone_rows`), so that Escape is
//! not spent on it, and until then it is not counted and is not touched by the bar. The list has no groups, so there is nothing to move a row to, and what other lists call moving is not here.

use super::read_marks::Mark;
use super::session_marks::Edit;
use super::*;
use crate::design::{self, Tone};

/// A row of the list that can be chosen: an agent, told by its key, or a session that is over, told by the key it has in the marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ChosenRow {
    Agent(rail::Key),
    Session(String),
}

/// The rows that were chosen, in the order they were chosen in, and the row that the next click with Shift counts from.
#[derive(Default)]
pub(super) struct ChosenRows {
    rows: Vec<ChosenRow>,
    anchor: Option<ChosenRow>,
}

impl ChosenRows {
    pub(super) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub(super) fn has(&self, row: &ChosenRow) -> bool {
        self.rows.contains(row)
    }

    pub(super) fn clear(&mut self) {
        self.rows.clear();
        self.anchor = None;
    }

    /// A click with the secondary key on `row`: it is chosen, or let go of when it was. A range begins from it.
    pub(super) fn toggle(&mut self, row: ChosenRow) {
        match self.rows.iter().position(|chosen| *chosen == row) {
            Some(at) => {
                self.rows.remove(at);
            }
            None => self.rows.push(row.clone()),
        }
        self.anchor = Some(row);
    }

    /// A click with Shift on `row`: the rows of `order` (the rows as the list shows them) from the anchor to this one are the chosen, and no others. The anchor stays, so that the next click
    /// with Shift turns about the same row. With no anchor among `order` the row is chosen alone, and is the anchor. A row that is not in `order` changes nothing.
    pub(super) fn range(&mut self, row: ChosenRow, order: &[ChosenRow]) {
        let place = |wanted: &ChosenRow| order.iter().position(|shown| shown == wanted);
        let Some(to) = place(&row) else {
            return;
        };
        let (from, anchor) = match self.anchor.as_ref().and_then(place) {
            Some(from) => (from, self.anchor.clone()),
            None => (to, Some(row)),
        };
        self.rows = order[from.min(to)..=from.max(to)].to_vec();
        self.anchor = anchor;
    }

    /// The rows that are not among `shown` are let go of, and so is the anchor when it is not there.
    pub(super) fn keep_shown(&mut self, shown: &[ChosenRow]) {
        self.rows.retain(|row| shown.contains(row));
        if self.anchor.as_ref().is_some_and(|anchor| !shown.contains(anchor)) {
            self.anchor = None;
        }
    }
}

/// What the rows that are chosen and shown stand for.
#[derive(Default)]
struct Doing {
    /// The titles of the rows, in the order the list shows them.
    titles: Vec<String>,
    /// The sessions that the bar would archive (they are in the list) and bring back (they are in the fold), by their keys in the marks.
    archive: Vec<String>,
    unarchive: Vec<String>,
    /// The panes of the agents that were not looked at: the ones that Mark as read puts the ring out for.
    read: Vec<PaneId>,
}

/// What the bar says of how many rows are chosen.
fn chosen_words(count: usize) -> String {
    tr_f!("{count} chosen", count = count)
}

impl Workspace {
    /// Whether the row is one of the chosen: it wears the tone of the row in front, as a chosen tab does.
    pub(super) fn row_chosen(&self, row: &ChosenRow) -> bool {
        self.files.card.chosen_rows.has(row)
    }

    /// Whether any row of the list is chosen (`rows_let_go` lets them go).
    pub(in crate::workspace) fn rows_are_chosen(&self) -> bool {
        !self.files.card.chosen_rows.is_empty()
    }

    /// The rows that the list shows no more (put away, left out by the filter, ended, or the card that is the list shut) are let go of, so that Escape is the window's only while a row that is
    /// chosen can be seen. Where the list is not read yet there is nothing to look at, and the choice stays as it is.
    pub(in crate::workspace) fn forget_gone_rows(&mut self, cx: &gpui_kit::App) {
        if self.files.card.chosen_rows.is_empty() {
            return;
        }
        let card_is_down = !self.sessions_are_rows() && !self.sessions_card_open();
        let Some(root) = self.sessions_root().filter(|_| !card_is_down) else {
            self.files.card.chosen_rows.clear();
            return;
        };
        if self.cached_sessions(&root, cx).is_none() {
            return;
        }
        let shown = self.choosable_rows(&root, cx);
        self.files.card.chosen_rows.keep_shown(&shown);
    }

    /// The rows of the list that can be chosen, in the order it shows them: the agents at work, and under them the sessions that are over.
    fn choosable_rows(&self, root: &Path, cx: &gpui_kit::App) -> Vec<ChosenRow> {
        let agents = self.running_shown(root, cx).into_iter().map(|line| ChosenRow::Agent(line.agent.key));
        let sessions = self.shown_earlier_rows(root, cx).into_iter().map(|(item, _)| ChosenRow::Session(item.key));
        agents.chain(sessions).collect()
    }

    /// What the rows that are chosen, and that the list shows now, stand for.
    fn chosen_doing(&self, root: &Path, cx: &gpui_kit::App) -> Doing {
        let mut doing = Doing::default();
        let chosen = &self.files.card.chosen_rows;
        if chosen.is_empty() {
            return doing;
        }
        for line in self.running_shown(root, cx) {
            if !chosen.has(&ChosenRow::Agent(line.agent.key.clone())) {
                continue;
            }
            doing.titles.push(self.running_names(&line.agent).1);
            // The panes are of this computer: the ring of an agent on another one is not this window's to put out.
            if self.machine.is_none() && self.read_mark_of(line.agent.key.1, cx) == Some(Mark::Read) {
                doing.read.push(line.agent.key.1);
            }
        }
        for (item, _) in self.shown_earlier_rows(root, cx) {
            if !chosen.has(&ChosenRow::Session(item.key.clone())) {
                continue;
            }
            let given = self.session_given(&item.key);
            doing.titles.push(tabs::first_non_empty([given.as_deref(), Some(item.title.as_str())], &item.agent));
            if self.files.card.marks.standing(&item.key, item.at).in_the_fold() {
                doing.unarchive.push(item.key);
            } else {
                doing.archive.push(item.key);
            }
        }
        doing
    }

    /// A click on a row with `keys` held. With the secondary key the row is chosen or let go of, with Shift every row from the one clicked last to this one is chosen; both are answered with
    /// `true`, and the click goes no further. With no key a choice is let go of and the click goes on (`false`): to the agent, to the session, to naming it.
    pub(super) fn click_chooses(&mut self, row: ChosenRow, keys: gpui_kit::Modifiers, cx: &mut Context<Self>) -> bool {
        let secondary = crate::keymap::windows::secondary(&keys);
        if !secondary && !keys.shift {
            self.rows_let_go(cx);
            return false;
        }
        let shown = self.sessions_root().map(|root| self.choosable_rows(&root, cx)).unwrap_or_default();
        let chosen = &mut self.files.card.chosen_rows;
        chosen.keep_shown(&shown);
        if secondary {
            chosen.toggle(row);
        } else {
            chosen.range(row, &shown);
        }
        cx.notify();
        true
    }

    /// The rows that are chosen are let go of. Whether there were any.
    pub(in crate::workspace) fn rows_let_go(&mut self, cx: &mut Context<Self>) -> bool {
        if self.files.card.chosen_rows.is_empty() {
            return false;
        }
        self.files.card.chosen_rows.clear();
        cx.notify();
        true
    }

    /// Archive (`archive`) or Unarchive for the sessions among the chosen rows, all in one write of the marks file. What is chosen is let go of once it is done. Putting them away says so,
    /// once for all of them, as it does for one; bringing them back says nothing, for the rows coming back are the answer. There is no Undo on the line, which is for one session.
    fn chosen_archive(&mut self, archive: bool, cx: &mut Context<Self>) {
        let Some(root) = self.sessions_root() else {
            return;
        };
        let doing = self.chosen_doing(&root, cx);
        let keys = if archive { doing.archive } else { doing.unarchive };
        if keys.is_empty() {
            return;
        }
        self.mark_sessions(keys.iter().map(|key| (key.clone(), Edit::Archive(archive))).collect(), cx);
        self.files.card.chosen_rows.clear();
        if archive {
            // What the agents of the open Threads among them left going in the background ends with them, on purpose (`session_stop.rs`).
            let stopped = self.stop_background_of(&keys, cx);
            let said = super::session_stop::with_stopped(&super::session_bulk::archived_words(keys.len()), stopped);
            cx.emit(WorkspaceEvent::Tell(said));
        }
        cx.notify();
    }

    /// Mark as read for the agents among the chosen rows that were not looked at: the window does not ring for them any more (`mark_pane_read`). What is chosen is let go of.
    fn chosen_read(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.sessions_root() else {
            return;
        };
        for pane in self.chosen_doing(&root, cx).read {
            self.mark_pane_read(pane, cx);
        }
        self.files.card.chosen_rows.clear();
        cx.notify();
    }

    /// One button of the bar: words, and what a press does to all of the chosen rows.
    fn chosen_button(&self, id: &'static str, label: &'static str, what: fn(&mut Self, &mut Context<Self>), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        probe::named(
            super::small_button(id, label, false, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| what(this, cx))),
            move || id.to_string(),
        )
        .into_any_element()
    }

    /// The bar between the head and the list while rows are chosen: how many, one button for each thing that can be done to all of them, and the cross that lets them go. It floats over
    /// the list as the bar of the files does.
    pub(super) fn sessions_chosen_bar(&self, root: &Path, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let doing = self.chosen_doing(root, cx);
        if doing.titles.is_empty() {
            return None;
        }
        let theme = self.theme;
        let mut bar = div()
            .id("sessions-chosen")
            .flex_none()
            .mx(px(8.0))
            .mb(px(6.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .elevated(&theme, design::POP)
            .child(probe::named(
                div().flex_1().min_w_0().truncate().px(px(4.0)).text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(chosen_words(doing.titles.len()))),
                || "sessions-chosen-count".to_string(),
            ));
        if !doing.read.is_empty() {
            bar = bar.child(self.chosen_button("sessions-chosen-read", tr!("Mark as read"), |this, cx| this.chosen_read(cx), cx));
        }
        if !doing.archive.is_empty() {
            bar = bar.child(self.chosen_button("sessions-chosen-archive", tr!(crate::row_verbs::ARCHIVE), |this, cx| this.chosen_archive(true, cx), cx));
        }
        if !doing.unarchive.is_empty() {
            bar = bar.child(self.chosen_button("sessions-chosen-unarchive", tr!(crate::row_verbs::UNARCHIVE), |this, cx| this.chosen_archive(false, cx), cx));
        }
        Some(
            bar.child(probe::named(
                controls::icon_button("sessions-chosen-clear", assets::CLOSE, theme)
                    .on(Tone::Floating)
                    .tip(tr!("Let go of them"), None)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.rows_let_go(cx);
                    })),
                || "sessions-chosen-clear".to_string(),
            ))
            .into_any_element(),
        )
    }

    /// What the harness is told of the rows that are chosen, said only while some are, so that every other report is what it was: how many, and their titles in the order the list shows them.
    pub(super) fn chosen_describe(&self, root: &Path, out: &mut String, cx: &gpui_kit::App) {
        let doing = self.chosen_doing(root, cx);
        if !doing.titles.is_empty() {
            out.push_str(&format!("sessions chosen: {}: {}\n", doing.titles.len(), doing.titles.join(", ")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(name: &str) -> ChosenRow {
        ChosenRow::Session(name.to_string())
    }

    fn order() -> Vec<ChosenRow> {
        ["a", "b", "c", "d", "e", "f"].map(session).to_vec()
    }

    #[test]
    fn the_secondary_key_chooses_a_row_and_lets_it_go_and_the_rows_stay_in_the_order_they_were_chosen_in() {
        let mut chosen = ChosenRows::default();
        chosen.toggle(session("b"));
        chosen.toggle(session("a"));
        chosen.toggle(session("c"));
        assert_eq!(chosen.rows, [session("b"), session("a"), session("c")]);
        chosen.toggle(session("a"));
        assert_eq!(chosen.rows, [session("b"), session("c")]);
        assert!(chosen.has(&session("b")) && !chosen.has(&session("a")));
        chosen.toggle(session("b"));
        chosen.toggle(session("c"));
        assert!(chosen.is_empty(), "one row is a choice, and none is none");
    }

    #[test]
    fn a_range_goes_from_the_anchor_to_the_row_clicked_whichever_way_and_turns_about_the_anchor() {
        let mut chosen = ChosenRows::default();
        chosen.toggle(session("c"));
        chosen.range(session("e"), &order());
        assert_eq!(chosen.rows, ["c", "d", "e"].map(session));
        // The anchor stays at c: the next range is from c, and the rows of the last one are not kept.
        chosen.range(session("a"), &order());
        assert_eq!(chosen.rows, ["a", "b", "c"].map(session));
        chosen.range(session("c"), &order());
        assert_eq!(chosen.rows, [session("c")]);
    }

    #[test]
    fn a_range_with_no_anchor_in_the_list_is_the_row_clicked_and_a_row_that_is_not_listed_changes_nothing() {
        let mut chosen = ChosenRows::default();
        chosen.range(session("d"), &order());
        assert_eq!(chosen.rows, [session("d")], "nothing was clicked before");
        chosen.range(session("f"), &order());
        assert_eq!(chosen.rows, ["d", "e", "f"].map(session), "and the row it chose is where the next one begins");
        chosen.range(session("zz"), &order());
        assert_eq!(chosen.rows, ["d", "e", "f"].map(session), "a row that is not in the list is no end of a range");
        // What was clicked last is not in the list now (put away, left out by a filter): the range is the row alone.
        let mut gone = ChosenRows::default();
        gone.toggle(session("gone"));
        gone.range(session("b"), &order());
        assert_eq!(gone.rows, [session("b")]);
    }

    #[test]
    fn the_rows_that_the_list_does_not_show_are_let_go_of_and_the_anchor_with_them() {
        let mut chosen = ChosenRows::default();
        chosen.toggle(session("a"));
        chosen.toggle(session("x"));
        chosen.keep_shown(&order());
        assert_eq!(chosen.rows, [session("a")]);
        assert_eq!(chosen.anchor, None, "the anchor was x, which is not shown");
        chosen.clear();
        assert!(chosen.is_empty() && chosen.anchor.is_none());
    }
}
