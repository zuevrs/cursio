//! The turns of an omp session as the picker lists them: `/tree`, `/branch` and Escape twice on an empty field (omp's rewind) are one list in
//! two skins (`build72_omp_windows_2` q3). A row is a turn that the person wrote, stood further in at each fork; the turns that were dropped
//! (they are on a branch that the Thread does not show) are drawn quiet. A pick of a turn of the way takes the Thread back to just before the turn, as the
//! arrow under a message does (`begin_revert`), so the words come back into the field; a pick of a quiet one asks omp to stand at that turn (`navigate_tree`:
//! omp moves its place inside the session, and the Thread is told again as it is on that branch). Nothing here draws a window or asks omp: `thread_ix` is the
//! plain half of the pick, which says where the turn is, or why it cannot be gone to.

use super::picker::{Action, Badge, Column, Do, Group, Item, Layout, Mood, Props, Size};
use crate::assets;
use crate::chat::{self, TreeTurn};
use crate::elapsed;
use std::collections::HashMap;
use std::time::SystemTime;

/// What the list says when there is nothing in it, and when the words that were typed find nothing of it.
pub(super) const EMPTY: &str = tr_const!("No turns yet");
pub(super) const NO_MATCH: &str = tr_const!("No matching turns");

/// What a turn with no words says: a message that was only a picture.
const NO_WORDS: &str = tr_const!("(no words)");

/// The line under the head while nothing else is to be said: what a pick does.
pub(super) const WHAT_IT_DOES: &str = tr_const!("Go back to just before a turn: its words come back into the field.");
/// The line while the other branches are on their way, and when they could not come.
pub(super) const READING_OTHERS: &str = tr_const!("Reading the other branches\u{2026}");
pub(super) const OTHERS_LOST: &str = tr_const!("The other branches could not be read.");
/// What the window says when omp does not answer at all.
pub(super) const NO_ANSWER: &str = tr_const!("omp did not answer. The session may be too long for this window to read.");

/// Why a pick that cannot be done was not.
pub(super) const GONE: &str = tr_const!("That turn is no longer in the list. Open the window again.");
pub(super) const UNEVEN: &str = tr_const!("The Thread and omp do not agree on how many turns there have been, so nothing was changed.");
pub(super) const OTHER_WORDS: &str = tr_const!("The Thread says something else at that turn than omp does, so nothing was changed.");

/// How many letters of a turn its row shows: a row is one line. The search reads all of what was kept of it.
const LABEL_CHARS: usize = 200;

/// How many letters at the start of two turns' words are held against each other: a message that went with files or mentions says more to the
/// agent than the Thread shows of it, so the start is what is compared.
const SAME: usize = 40;

/// What the window knows when its rows are made.
#[derive(Default)]
pub(super) struct Facts<'a> {
    /// The turns, in the order of the tree.
    pub turns: &'a [TreeTurn],
    /// The whole tree is here, and not only the way to where the session is.
    pub complete: bool,
    /// Why the rest of the tree could not be read, in omp's own words.
    pub error: Option<&'a str>,
    /// The wait ended and the rest of the tree had not come: what there is of it is the way, and the line says that the other branches are lost.
    pub late: bool,
    /// Why the last pick was refused.
    pub said: Option<&'a str>,
    /// Escape twice opened it: the title says Rewind.
    pub rewind: bool,
}

/// What a window of the tree lists, by the clock `now`.
pub(super) fn props(facts: &Facts, now: SystemTime) -> Props {
    Props {
        title: if facts.rewind { tr!("Rewind") } else { tr!("Session tree") }.to_string(),
        subtitle: if facts.rewind { tr!("Go back to an earlier turn") } else { tr!("The turns of this session") }.to_string(),
        placeholder: tr!("Search turns\u{2026}").to_string(),
        icon: assets::GIT_BRANCH,
        noun: tr_const!("turns"),
        size: Size::Md,
        layout: Layout::Plain,
        columns: vec![Column { head: tr!("when"), width: 44.0 }],
        groups: vec![Group { label: String::new() }],
        items: rows(facts.turns, now),
        actions: actions(),
        empty: tr!(EMPTY).to_string(),
        no_match: tr!(NO_MATCH),
        note: note(facts),
        ..Props::default()
    }
}

/// The line under the head: why a pick was refused first, then how it goes with reading the rest of the tree, and else what a pick does.
fn note(facts: &Facts) -> String {
    if let Some(said) = facts.said {
        return said.to_string();
    }
    match (facts.complete, facts.error) {
        (true, Some(why)) => tr_f!("The other branches could not be read. omp said: {why}", why = why),
        (true, None) => tr!(WHAT_IT_DOES).to_string(),
        (false, _) if facts.late => tr!(OTHERS_LOST).to_string(),
        (false, _) => tr!(READING_OTHERS).to_string(),
    }
}

/// The buttons of the foot: Close, and the main one, last.
pub(super) fn actions() -> Vec<Action> {
    vec![
        Action { what: Do::Close, label: tr!("Close").to_string(), key: tr!("Esc"), primary: false, left: false, off: None },
        Action { what: Do::Pick, label: tr!("Go back to here").to_string(), key: "\u{21b5}", primary: true, left: false, off: None },
    ]
}

/// The rows: one for each turn, in the order of the tree. A turn stands one step further in than the turn it follows where that one is a fork
/// (more than one turn follows it), and a turn that follows a lone turn stands straight under it, so that a long session is a column, not a stair.
fn rows(turns: &[TreeTurn], now: SystemTime) -> Vec<Item> {
    let mut followers: HashMap<&str, usize> = HashMap::new();
    for turn in turns {
        if let Some(parent) = &turn.parent {
            *followers.entry(parent.as_str()).or_default() += 1;
        }
    }
    let mut depth: HashMap<&str, usize> = HashMap::with_capacity(turns.len());
    turns
        .iter()
        .map(|turn| {
            let own = match &turn.parent {
                Some(parent) => depth.get(parent.as_str()).map_or(0, |above| above + usize::from(followers.get(parent.as_str()).copied().unwrap_or(0) > 1)),
                None => 0,
            };
            depth.insert(turn.id.as_str(), own);
            row(turn, own, followers.get(turn.id.as_str()).copied().unwrap_or(0) > 1, now)
        })
        .collect()
}

fn row(turn: &TreeTurn, depth: usize, fork: bool, now: SystemTime) -> Item {
    let line = one_line(&turn.text);
    // A time that no clock or calendar holds is the row without its time (`asked::time_of_millis`): the sum with 1970 panics on Windows.
    let at = turn.at.and_then(crate::asked::time_of_millis);
    let mut badges = Vec::new();
    if fork {
        badges.push(Badge::new(tr!("fork"), Mood::Plain, tr!("The session went more than one way from here")));
    }
    if !turn.on_path {
        badges.push(Badge::new(tr!("dropped"), Mood::Plain, tr!("This turn is on another branch: picking it takes the Thread there")));
    }
    Item {
        id: turn.id.clone(),
        label: if line.is_empty() { tr!(NO_WORDS).to_string() } else { cut(&line) },
        facts: vec![at.map_or_else(String::new, |at| elapsed::span(now.duration_since(at).map_or(0, |gone| gone.as_secs())))],
        badges,
        tip: at.map_or_else(String::new, |at| elapsed::ago_at(now, at)),
        depth,
        faint: !turn.on_path,
        // What the row does not show of a long turn is still looked through.
        also: line,
        ..Item::default()
    }
}

/// The words of a turn on one line: lines and runs of blanks are one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line cut to what a row shows, at a whole letter, with a mark where it was cut.
fn cut(line: &str) -> String {
    let head = crate::graphemes::head(line, LABEL_CHARS);
    if head.len() < line.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// The words of a turn as they are held against each other: one line, and only the start.
fn start_of(text: &str) -> String {
    crate::graphemes::head(&one_line(text), SAME).to_string()
}

/// Whether two turns say the same: one starts as the other does, and neither is empty where the other is not.
fn same_words(a: &str, b: &str) -> bool {
    let (a, b) = (start_of(a), start_of(b));
    a == b || (!a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a)))
}

/// Where a pick of a turn goes.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The turn is on the way that the Thread shows: its message is the item at this index.
    Message(usize),
    /// The turn is on a branch that the Thread does not show: omp is asked to stand there, and the Thread is told again as it is on that branch.
    Branch,
}

/// Where the turn `id` is: the index of its message among the items for a turn of the way, another branch of the session for any other, or why it cannot be gone to. The turns of the way (those on the
/// path to where the session is) are what the Thread shows, in order: the k-th of them is the k-th message of the person that the agent has taken.
/// That is what `get_branch_messages` counts by, which a rewind is done with, so the two lists must be as long as each other, and the words must be
/// the same at the place; where they are not, nothing is gone back to, because a wrong turn would take files and words away from the person.
pub(super) fn thread_ix(turns: &[TreeTurn], id: &str, items: &[chat::Item]) -> Result<Place, &'static str> {
    let turn = turns.iter().find(|turn| turn.id == id).ok_or(tr!(GONE))?;
    if !turn.on_path {
        return Ok(Place::Branch);
    }
    let way: Vec<&TreeTurn> = turns.iter().filter(|turn| turn.on_path).collect();
    let asked: Vec<(usize, &str)> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            chat::Item::User { text, queued: false, .. } => Some((at, text.as_str())),
            _ => None,
        })
        .collect();
    if way.len() != asked.len() {
        return Err(tr!(UNEVEN));
    }
    let k = way.iter().position(|turn| turn.id == id).ok_or(tr!(GONE))?;
    let (at, said) = asked[k];
    if same_words(&turn.text, said) { Ok(Place::Message(at)) } else { Err(tr!(OTHER_WORDS)) }
}

#[cfg(test)]
#[path = "tree_hostile_tests.rs"]
mod hostile_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::omp_sheets::picker::shown;
    use std::time::{Duration, UNIX_EPOCH};

    const NOON: u64 = 1_790_000_000 - 1_790_000_000 % 86_400 + 43_200;

    fn now() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(NOON)
    }

    fn turn(id: &str, parent: Option<&str>, text: &str, on_path: bool) -> TreeTurn {
        TreeTurn { id: id.to_string(), parent: parent.map(str::to_string), text: text.to_string(), at: Some((NOON - 600) * 1000), on_path }
    }

    /// Seven turns, two branches: the way is u1, u2, u3, u7; u4, u5 and u6 were dropped (u4 follows u2 as u3 does, and u5 and u6 follow u4).
    fn seven() -> Vec<TreeTurn> {
        vec![
            turn("u1", None, "first", true),
            turn("u2", Some("u1"), "second", true),
            turn("u3", Some("u2"), "third, kept", true),
            turn("u7", Some("u3"), "seventh", true),
            turn("u4", Some("u2"), "fourth, dropped", false),
            turn("u5", Some("u4"), "fifth, dropped", false),
            turn("u6", Some("u4"), "sixth, dropped", false),
        ]
    }

    fn user(text: &str) -> chat::Item {
        chat::Item::User { text: text.to_string(), queued: false, files: Vec::new() }
    }

    #[test]
    fn a_fork_stands_one_step_in_and_a_lone_turn_stands_straight_under_the_one_before() {
        let p = props(&Facts { turns: &seven(), complete: true, ..Facts::default() }, now());
        let depths: Vec<(&str, usize)> = p.items.iter().map(|item| (item.id.as_str(), item.depth)).collect();
        // u2 is a fork (u3 and u4 follow it), so both of them are one step in; u7 follows u3 alone and stands under it; u4 is a fork too (u5, u6).
        assert_eq!(depths, [("u1", 0), ("u2", 0), ("u3", 1), ("u7", 1), ("u4", 1), ("u5", 2), ("u6", 2)]);
    }

    #[test]
    fn a_time_that_no_clock_holds_is_no_time_for_the_row_and_not_a_panic() {
        // Microseconds that were counted as milliseconds, and the largest number there is, in the answer of omp: `UNIX_EPOCH` plus either is more
        // than the clock of Windows holds, and the sum panicked there when the sheet was drawn.
        for at in [u64::MAX, 920_000_000_000_000, 1_700_000_000_000_000] {
            let mut turns = seven();
            turns[0].at = Some(at);
            let listed = rows(&turns, now());
            assert_eq!(listed[0].facts, [String::new()], "{at}");
            assert_eq!(listed[0].tip, "", "{at}");
            assert_eq!(listed.iter().filter(|item| !item.facts[0].is_empty()).count(), 6, "the other six turns keep their times: {at}");
        }
    }

    #[test]
    fn a_dropped_turn_is_quiet_and_says_so_and_a_fork_is_marked() {
        let p = props(&Facts { turns: &seven(), complete: true, ..Facts::default() }, now());
        let badges = |id: &str| p.items.iter().find(|item| item.id == id).map(|item| item.badges.iter().map(|badge| badge.text.clone()).collect::<Vec<_>>()).unwrap_or_default();
        assert_eq!(badges("u1"), Vec::<String>::new());
        assert_eq!(badges("u2"), ["fork"]);
        assert_eq!(badges("u4"), ["fork", "dropped"]);
        assert_eq!(badges("u5"), ["dropped"]);
        assert_eq!(p.items.iter().filter(|item| item.faint).map(|item| item.id.as_str()).collect::<Vec<_>>(), ["u4", "u5", "u6"]);
    }

    #[test]
    fn the_rows_say_how_long_ago_and_the_search_finds_by_the_words_and_says_so_when_it_finds_none() {
        let p = props(&Facts { turns: &seven(), complete: true, ..Facts::default() }, now());
        assert_eq!((p.title.as_str(), p.noun, p.placeholder.as_str()), ("Session tree", "turns", "Search turns\u{2026}"));
        assert_eq!((p.size, p.layout), (Size::Md, Layout::Plain));
        assert!(p.items.iter().all(|item| item.facts == ["10m"]));
        let found = |query: &str| {
            let mut ids: Vec<String> = shown(&p, query).items().map(|at| p.items[at].id.clone()).collect();
            ids.sort();
            ids
        };
        assert_eq!(found("dropped"), ["u4", "u5", "u6"]);
        assert!(found("zebra").is_empty());
        assert_eq!((p.empty.as_str(), p.no_match), ("No turns yet", "No matching turns"));
        let empty = props(&Facts::default(), now());
        assert!(empty.items.is_empty() && empty.empty == EMPTY);
    }

    #[test]
    fn escape_twice_calls_the_window_a_rewind_and_the_rest_is_the_same() {
        let tree = props(&Facts { turns: &seven(), complete: true, ..Facts::default() }, now());
        let rewind = props(&Facts { turns: &seven(), complete: true, rewind: true, ..Facts::default() }, now());
        assert_eq!((rewind.title.as_str(), rewind.subtitle.as_str()), ("Rewind", "Go back to an earlier turn"));
        assert_eq!(rewind.items, tree.items, "one list in two skins");
    }

    #[test]
    fn the_line_under_the_head_says_what_is_going_on_and_a_refusal_comes_first() {
        let turns = seven();
        let line = |complete: bool, error: Option<&str>, late: bool, said: Option<&str>| {
            props(&Facts { turns: &turns, complete, error, late, said, rewind: false }, now()).note
        };
        assert_eq!(line(false, None, false, None), READING_OTHERS);
        assert_eq!(line(true, None, false, None), WHAT_IT_DOES);
        assert_eq!(line(false, None, true, None), OTHERS_LOST, "the way is shown and the rest did not come in time: omp said nothing, so the line does not say it did");
        assert_eq!(line(true, Some("session is closed"), false, None), format!("{OTHERS_LOST} omp said: session is closed"));
        // Mended to the new fact: a turn of another branch is gone to now, so the refusal that these lines held the rule with (`DROPPED`) is gone; another refusal holds it.
        assert_eq!(line(true, None, false, Some(UNEVEN)), UNEVEN);
        assert_eq!(line(false, None, true, Some(UNEVEN)), UNEVEN, "a refusal comes before the rest");
    }

    #[test]
    fn a_turn_with_no_words_has_a_row_of_its_own_and_a_long_one_is_cut_whole() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let long = format!("{}{family}", "a".repeat(LABEL_CHARS - 2));
        let p = props(&Facts { turns: &[turn("u1", None, "", true), turn("u2", Some("u1"), &long, true)], complete: true, ..Facts::default() }, now());
        assert_eq!(p.items[0].label, NO_WORDS);
        assert!(p.items[1].label.ends_with('\u{2026}') && !p.items[1].label.contains('\u{200d}'), "cut before the family, with a mark: {}", p.items[1].label);
        assert!(p.items[1].also.contains(family), "but the search reads all of it");
    }

    #[test]
    fn a_turn_of_the_way_is_found_in_the_thread_by_its_place_and_checked_by_its_words() {
        let items = vec![user("first"), chat::Item::Said("ok".to_string()), user("second"), chat::Item::Said("ok".to_string()), user("third, kept"), user("seventh")];
        let turns = seven();
        assert_eq!(thread_ix(&turns, "u1", &items), Ok(Place::Message(0)));
        assert_eq!(thread_ix(&turns, "u3", &items), Ok(Place::Message(4)));
        assert_eq!(thread_ix(&turns, "u7", &items), Ok(Place::Message(5)));
    }

    #[test]
    fn a_missing_turn_and_a_mismatch_are_each_told_in_words_and_change_nothing_and_a_dropped_turn_is_another_branch() {
        let items = vec![user("first"), user("second"), user("third, kept"), user("seventh")];
        let turns = seven();
        // Mended to the new fact: a turn of a dropped branch was refused in words (`DROPPED`) and is gone to now, whatever the Thread says at its place.
        assert_eq!(thread_ix(&turns, "u5", &items), Ok(Place::Branch));
        assert_eq!(thread_ix(&turns, "u5", &[]), Ok(Place::Branch));
        assert_eq!(thread_ix(&turns, "nope", &items), Err(GONE));
        // One turn fewer in the Thread than on the way: the places would not line up.
        assert_eq!(thread_ix(&turns, "u2", &items[..3]), Err(UNEVEN));
        // The same count with other words at the place.
        let mut other = items.clone();
        other[1] = user("something else entirely");
        assert_eq!(thread_ix(&turns, "u2", &other), Err(OTHER_WORDS));
        assert_eq!(thread_ix(&turns, "u1", &other), Ok(Place::Message(0)), "the turns that do agree can still be gone to");
    }

    #[test]
    fn a_message_that_waits_in_the_queue_is_no_turn_of_the_way_yet() {
        let mut items = vec![user("first"), user("second"), user("third, kept"), user("seventh")];
        items.push(chat::Item::User { text: "queued".to_string(), queued: true, files: Vec::new() });
        assert_eq!(thread_ix(&seven(), "u7", &items), Ok(Place::Message(3)), "the queued message is not counted");
    }

    #[test]
    fn the_words_are_held_against_each_other_by_their_start_and_never_by_an_empty_one() {
        assert!(same_words("fix the build", "fix  the\nbuild"));
        assert!(same_words("fix the build", "fix the build\n\nattached: src/main.rs and more words after"), "a message that carried more");
        assert!(!same_words("fix the build", "write the docs"));
        assert!(same_words("", ""), "two messages that were only pictures");
        assert!(!same_words("", "fix the build") && !same_words("fix the build", ""));
    }

    #[test]
    fn the_buttons_are_close_and_go_back_and_go_back_is_last() {
        let p = props(&Facts::default(), now());
        assert_eq!(
            p.actions.iter().map(|action| (action.label.as_str(), action.key, action.primary)).collect::<Vec<_>>(),
            [("Close", "Esc", false), ("Go back to here", "\u{21b5}", true)]
        );
    }
}
