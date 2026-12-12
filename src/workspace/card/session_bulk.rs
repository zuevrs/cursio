//! Putting a run of the Sessions list away, or marking it read, with one press: the line `Archive older sessions` in the menu of an earlier row, and `Archive all` and `Mark all as read`
//! in the funnel's menu. The pure part is first: which sessions each of them takes, by the order and the marks of the list as the person sees it (`arrange_noted`: the filter is at work, the
//! pinned ones stand above the others). What is done with them comes after: ONE write of the marks file, ONE line that says how many, and ONE Undo, which is also what Command-Z takes
//! back, for the whole run (`session_archive_history`).

use super::session_archive_history::Pressed;
use super::session_marks::{Archiving, Edit, Marks, Standing};
use super::session_rows::{Arranged, Item};
use super::*;

/// Whether a line that puts sessions away may take it: a pin says keep it, and one that is in the fold is away already.
fn may_go(item: &Item, marks: &Marks) -> bool {
    !marks.pinned(&item.key) && !marks.standing(&item.key, item.at).in_the_fold()
}

/// What `Archive older sessions` on the row `key` puts away: every row of the list under it, in the order of the list. The pinned ones stand above the others and are kept; the
/// ones that the filter leaves out are no rows; the ones behind `More sessions` are rows, for the list does not end where its first page does. Nothing for a row that is not among the
/// others: a pinned row has no age in the order, and a row that the filter left out is not there.
pub(super) fn older_than(items: &[Item], arranged: &Arranged, marks: &Marks, key: &str) -> Vec<String> {
    let Some(at) = arranged.rest.iter().position(|&ix| items[ix].key == key) else { return Vec::new() };
    arranged.rest[at + 1..].iter().map(|&ix| &items[ix]).filter(|item| may_go(item, marks)).map(|item| item.key.clone()).collect()
}

/// What `Archive these N` on the `More (N)` line of a project puts away: the rows of the list that its first rows leave out (`shown` are the places of the rows that are drawn, in `items`).
/// A pinned row is kept, and one that is in the fold is away already, so it can be fewer than the line counts; the line says what this has.
pub(super) fn left_out_by(items: &[Item], arranged: &Arranged, marks: &Marks, shown: &[usize]) -> Vec<String> {
    let shown: std::collections::HashSet<usize> = shown.iter().copied().collect();
    arranged.pinned.iter().chain(&arranged.rest).filter(|ix| !shown.contains(ix)).map(|&ix| &items[ix]).filter(|item| may_go(item, marks)).map(|item| item.key.clone()).collect()
}

/// What `Archive all` puts away: the rows of the list that are not pinned and are not away already.
pub(super) fn all_listed(items: &[Item], arranged: &Arranged, marks: &Marks) -> Vec<String> {
    arranged.rest.iter().map(|&ix| &items[ix]).filter(|item| may_go(item, marks)).map(|item| item.key.clone()).collect()
}

/// What `Mark all as read` takes the mark `Active again` from: the rows of the list, pinned or not, whose agent has worked on them since they were archived.
pub(super) fn all_news(items: &[Item], arranged: &Arranged, marks: &Marks) -> Vec<String> {
    arranged
        .pinned
        .iter()
        .chain(&arranged.rest)
        .map(|&ix| &items[ix])
        .filter(|item| marks.standing(&item.key, item.at) == Standing::Back)
        .map(|item| item.key.clone())
        .collect()
}

/// What the window and the banner say when a run of sessions was put away from the list: how many, that they are not gone, and where they are (as `ARCHIVED` says it for one). The
/// selection bar of the list says it with the same words.
pub(super) fn archived_words(count: usize) -> String {
    tr_n!(
        count,
        "Archived {n} session, not deleted: Show archived in the funnel lists it again.",
        "Archived {n} sessions, not deleted: Show archived in the funnel lists them again."
    )
}

impl Workspace {
    /// The sessions of the list as they stand now, and how they are arranged: what the line reads. None while the sessions are not read.
    fn bulk_view(&self, cx: &gpui_kit::App) -> Option<(std::rc::Rc<Vec<Item>>, std::rc::Rc<Arranged>)> {
        let cached = self.cached_sessions(&self.sessions_root()?, cx)?;
        Some((cached.items, cached.arranged))
    }

    /// How many sessions `Archive older sessions` on the row `key` would put away: the line is in the menu of the row when it is more than none.
    pub(super) fn older_count(&self, key: &str, cx: &gpui_kit::App) -> usize {
        self.bulk_view(cx).map_or(0, |(items, arranged)| older_than(&items, &arranged, &self.files.card.marks, key).len())
    }

    /// How many the funnel's `Archive all` would put away, and how many `Mark all as read` would take the mark from: a line is in the menu only where it has something to do.
    pub(super) fn bulk_counts(&self, cx: &gpui_kit::App) -> (usize, usize) {
        self.bulk_view(cx).map_or((0, 0), |(items, arranged)| {
            let marks = &self.files.card.marks;
            (all_listed(&items, &arranged, marks).len(), all_news(&items, &arranged, marks).len())
        })
    }

    /// `Archive older sessions`: every session under the row `key`, as the list stands when the line is pressed.
    pub(super) fn archive_older_than(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some((items, arranged)) = self.bulk_view(cx) else { return };
        let keys = older_than(&items, &arranged, &self.files.card.marks, key);
        self.archive_sessions(keys, cx);
    }

    /// `Archive all`: every row of the list that is not pinned.
    pub(super) fn archive_all_listed(&mut self, cx: &mut Context<Self>) {
        let Some((items, arranged)) = self.bulk_view(cx) else { return };
        let keys = all_listed(&items, &arranged, &self.files.card.marks);
        self.archive_sessions(keys, cx);
    }

    /// `Mark all as read`: the rows that came back are plain rows, as opening each of them would have made them (`session_taken_up`), in one write. It says how many; there is no Undo
    /// for it, for a mark that says a session was worked on is no work of the person's.
    pub(super) fn mark_all_read(&mut self, cx: &mut Context<Self>) {
        let Some((items, arranged)) = self.bulk_view(cx) else { return };
        let keys = all_news(&items, &arranged, &self.files.card.marks);
        if keys.is_empty() {
            return;
        }
        let said = tr_n!(keys.len(), "Marked {n} session as read", "Marked {n} sessions as read");
        self.mark_sessions(keys.into_iter().map(|key| (key, Edit::Archive(false))).collect(), cx);
        cx.emit(WorkspaceEvent::Tell(said));
    }

    /// Puts `keys` away from the list in ONE press: one write of the marks, one line with ONE Undo that puts them all back as they stood, and one entry in the history of the
    /// last seconds, which a Command-Z takes back whole. Nothing is done and nothing is said for none.
    pub(super) fn archive_sessions(&mut self, keys: Vec<String>, cx: &mut Context<Self>) {
        self.archive_press(keys, false, cx);
    }

    /// `archive_sessions`, for a press that a Shift-Command-Z makes again when `again` (`session_redo.rs`, b3604): the same write, line and entry of the history, but what is still to be redone
    /// is kept, for a redo is no new action and the one after it is still the step straight after an undo.
    pub(super) fn archive_press(&mut self, keys: Vec<String>, again: bool, cx: &mut Context<Self>) {
        if keys.is_empty() {
            return;
        }
        let entries: Vec<(String, Archiving)> = keys.iter().map(|key| (key.clone(), self.files.card.marks.archiving(key))).collect();
        // What the agents of the open Threads among them left going in the background ends with them, on purpose (`session_stop.rs`).
        let stopped = self.stop_background_of(&keys, cx);
        self.mark_sessions(keys.into_iter().map(|key| (key, Edit::Archive(true))).collect(), cx);
        let said = super::session_stop::with_stopped(&archived_words(entries.len()), stopped);
        let pressed: Vec<Pressed<'_>> = entries.iter().map(|(key, before)| Pressed { key, before: *before }).collect();
        if again {
            self.files.card.archived_lately.pressed_again(&pressed, widgets::now());
        } else {
            self.files.card.archived_lately.pressed_together(&pressed, widgets::now());
        }
        // One session is a press of Archive like any other, and its Undo is the one that a press of Archive has.
        let undo = if entries.len() == 1 {
            notice::Action::UndoArchive { key: entries[0].0.clone(), before: entries[0].1 }
        } else {
            notice::Action::UndoArchiveMany { entries }
        };
        self.notice_offering(&said, undo, cx);
        cx.emit(WorkspaceEvent::Tell(said));
    }

    /// The Undo of the line that follows a run that was put away: each session stands as it did before the press (as `undo_session_archive` does for one), in one write, and
    /// the key has nothing more to take back for that press.
    pub(in crate::workspace) fn undo_sessions_archive(&mut self, entries: Vec<(String, Archiving)>, cx: &mut Context<Self>) {
        let pressed: Vec<Pressed<'_>> = entries.iter().map(|(key, before)| Pressed { key, before: *before }).collect();
        self.files.card.archived_lately.taken_together_by_the_button(&pressed, widgets::now());
        self.mark_sessions(entries.into_iter().map(|(key, before)| (key, Edit::Archiving(before))).collect(), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::super::session_rows::{arrange, Filter};
    use super::*;
    use std::time::UNIX_EPOCH;

    fn item(id: &str, title: &str, secs: u64) -> Item {
        Item {
            key: session_marks::key_of("Claude Code", id),
            agent: "Claude Code".to_string(),
            title: title.to_string(),
            cwd: PathBuf::from("/work/api"),
            at: Some(UNIX_EPOCH + Duration::from_secs(secs)),
            untitled: false,
            pr: None,
        }
    }

    /// `n` sessions, the first the newest: `s0`, `s1` ...
    fn many(n: usize) -> Vec<Item> {
        (0..n).map(|at| item(&format!("s{at}"), &format!("Task {at}"), 100_000 - at as u64 * 100)).collect()
    }

    fn keys(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| format!("claude:{id}")).collect()
    }

    /// Made at a time later than every session here, so that an archived one stays archived.
    const AFTER: u64 = 1_000_000_000_000;

    #[test]
    fn archive_older_takes_the_rows_under_the_one_in_the_order_of_the_list_and_keeps_the_pinned_and_the_archived() {
        let items = many(6);
        let mut marks = Marks::default();
        marks.apply("claude:s3", &Edit::Pin(true), 1);
        marks.apply("claude:s4", &Edit::Archive(true), AFTER);
        let arranged = arrange(&items, &marks, &Filter::default(), None);
        // The pinned s3 stands above the others and the archived s4 is in the fold: neither is a row under s1.
        assert_eq!(older_than(&items, &arranged, &marks, "claude:s1"), keys(&["s2", "s5"]));
        assert_eq!(older_than(&items, &arranged, &marks, "claude:s0"), keys(&["s1", "s2", "s5"]));
        // The last of the others has nothing under it, a pinned row has no age in the order, and a key that is no row is no row.
        assert!(older_than(&items, &arranged, &marks, "claude:s5").is_empty());
        assert!(older_than(&items, &arranged, &marks, "claude:s3").is_empty());
        assert!(older_than(&items, &arranged, &marks, "claude:nobody").is_empty());
    }

    #[test]
    fn archive_older_goes_by_what_the_list_shows_the_filter_and_the_rows_behind_more_sessions() {
        // Twenty rows: the list shows twelve and `More sessions` the rest, and the line takes all that are under the row.
        let items = many(20);
        let marks = Marks::default();
        let arranged = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(older_than(&items, &arranged, &marks, "claude:s0").len(), 19, "the rows behind `More sessions` are under it as well");
        assert_eq!(older_than(&items, &arranged, &marks, "claude:s17"), keys(&["s18", "s19"]));
        // A word in the filter leaves rows out of the list, and what is not a row is not put away.
        let filter = Filter { text: "task 1".to_string(), ..Filter::default() };
        let arranged = arrange(&items, &marks, &filter, None);
        let listed: Vec<&str> = arranged.rest.iter().map(|&at| items[at].title.as_str()).collect();
        assert_eq!(listed[0], "Task 1");
        assert_eq!(older_than(&items, &arranged, &marks, "claude:s1").len(), listed.len() - 1);
        assert!(older_than(&items, &arranged, &marks, "claude:s1").iter().all(|key| key != "claude:s2"), "Task 2 is not in the list that the word makes");
        assert!(older_than(&items, &arranged, &marks, "claude:s2").is_empty(), "and a row that is not in the list has nothing under it");
    }

    #[test]
    fn what_the_first_rows_leave_out_is_what_archive_these_puts_away_without_the_pinned_and_the_archived() {
        let items = many(8);
        let mut marks = Marks::default();
        marks.apply("claude:s6", &Edit::Pin(true), 1);
        marks.apply("claude:s4", &Edit::Archive(true), AFTER);
        let arranged = arrange(&items, &marks, &Filter::default(), None);
        // The list draws the pinned s6 and the first two of the others (s0 and s1); the rest is behind `More (N)`. The pinned s6 is kept, and the archived s4 is away already.
        let shown: Vec<usize> = arranged.pinned.iter().chain(arranged.rest.iter().take(2)).copied().collect();
        assert_eq!(left_out_by(&items, &arranged, &marks, &shown), keys(&["s2", "s3", "s5", "s7"]));
        // All of the rows drawn: nothing is left out, and the line has nothing to offer.
        let all: Vec<usize> = arranged.pinned.iter().chain(&arranged.rest).copied().collect();
        assert!(left_out_by(&items, &arranged, &marks, &all).is_empty());
        // A pinned row that the first rows left out stays where it is: three pinned rows are the first three, and the others are all behind the line.
        let mut pinned = Marks::default();
        for id in ["s0", "s1", "s2"] {
            pinned.apply(&format!("claude:{id}"), &Edit::Pin(true), 1);
        }
        let arranged = arrange(&items, &pinned, &Filter::default(), None);
        let first_three: Vec<usize> = arranged.pinned.clone();
        assert_eq!(left_out_by(&items, &arranged, &pinned, &first_three), keys(&["s3", "s4", "s5", "s6", "s7"]));
    }

    #[test]
    fn archive_all_leaves_the_pinned_and_the_archived_and_mark_all_takes_the_news_of_the_pinned_too() {
        let items = many(5);
        let mut marks = Marks::default();
        marks.apply("claude:s0", &Edit::Pin(true), 1);
        marks.apply("claude:s2", &Edit::Archive(true), AFTER);
        // s3 was archived long ago (second 1), and its agent worked on it since: it is back, in the list. So is the pinned s0.
        marks.apply("claude:s3", &Edit::Archive(true), 1_000);
        marks.apply("claude:s0", &Edit::Archive(true), 1_000);
        let arranged = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(all_listed(&items, &arranged, &marks), keys(&["s1", "s3", "s4"]), "the pinned s0 stays and the archived s2 is away already");
        assert_eq!(all_news(&items, &arranged, &marks), keys(&["s0", "s3"]), "the pinned ones first, as the list stands");
        // Nothing back and nothing to put away: both are empty, and no line is offered for them.
        let plain = Marks::default();
        let arranged = arrange(&items, &plain, &Filter::default(), None);
        assert!(all_news(&items, &arranged, &plain).is_empty());
        let mut pinned = Marks::default();
        for id in ["s0", "s1", "s2", "s3", "s4"] {
            pinned.apply(&format!("claude:{id}"), &Edit::Pin(true), 1);
        }
        let arranged = arrange(&items, &pinned, &Filter::default(), None);
        assert!(all_listed(&items, &arranged, &pinned).is_empty(), "a list of pinned rows has nothing to archive");
    }
}
