//! A Thread's rows in a file (`filed_rows`): they come back as they were under the same numbers, a read brings them back whole and a count does not, a file that cannot be written
//! leaves them where they are, and one that cannot be read gives a quiet note for each row it lacks. Every file is in a folder of the test's own.

use super::filed_rows::{FORGIVEN_AFTER, MIN_ROWS, MOST_BACKED_OFF, QUIET_LOOKS, UNREADABLE};
use super::{Answer, Ask, AskKind, Detail, How, Item, Rows, Step, StepStatus, Tool, ToolState};
use crate::testkit::scratch::Scratch;
use std::path::Path;

fn tool(at: usize) -> Item {
    Item::Tool(Tool {
        id: format!("call-{at}"),
        title: format!("Ran step {at}"),
        kind: "execute".into(),
        state: [ToolState::Running, ToolState::Done, ToolState::Failed, ToolState::Stopped][at % 4],
        details: vec![Detail::Output(format!("line {at}")), Detail::Exit(0), Detail::Cut { added: 2, removed: 1, files: 1 }],
        whole: if at.is_multiple_of(3) { vec![Detail::Added("let a = 1;".into()), Detail::Skip(4)] } else { Vec::new() },
        parent: at.is_multiple_of(5).then(|| "call-parent".to_string()),
        agent: at.is_multiple_of(7).then(|| "explorer".to_string()),
        args: at.is_multiple_of(2).then(|| "{\"path\":\"src\"}".to_string()),
        purpose: at.is_multiple_of(11).then(|| "list the folder".to_string()),
    })
}

/// A Thread of `count` rows of every kind that a file can say, with a card and a checkpoint (which only memory holds) among them.
fn rows_of(count: usize) -> Vec<Item> {
    (0..count)
        .map(|at| match at % 8 {
            0 => Item::User { text: format!("Question {at}"), queued: at.is_multiple_of(16), files: if at.is_multiple_of(24) { vec!["/w/a.rs".into()] } else { Vec::new() } },
            1 => Item::Thought(format!("Thinking about {at}")),
            2 => tool(at),
            3 => Item::Said(format!("# Answer {at}\n\nSome words and `code`.\n")),
            4 => Item::Footer { how: [How::Fine, How::Stopped, How::Failed][at % 3], words: format!("done {at}"), secs: at as u64 },
            5 => Item::Note { text: format!("Note {at}"), bad: at.is_multiple_of(13) },
            6 => Item::Plan(vec![Step { what: format!("Step {at}"), status: StepStatus::Doing }]),
            _ => Item::Checkpoint { turn: at as u32, scope: "s".into(), root: "/w".into(), files: 2 },
        })
        .collect()
}

fn ask(id: u64, answered: bool) -> Item {
    Item::Ask(Box::new(Ask {
        id,
        what: AskKind::Question,
        title: format!("Which {id}?"),
        details: Vec::new(),
        offers: Vec::new(),
        shape: Default::default(),
        answer: answered.then_some(Answer { label: None, ok: true }),
    }))
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

#[test]
fn rows_come_back_as_they_were_under_the_same_numbers() {
    let scratch = Scratch::new("filed-rows-round");
    let expected = rows_of(MIN_ROWS + 37);
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).expect("the rows are filed");
    assert!(rows.is_filed(), "they lie in the file now");
    assert_eq!(rows.len(), expected.len(), "a count is told without reading them");
    assert!(rows.is_filed(), "and the count did not bring them back");
    assert_eq!(files_in(scratch.path()).len(), 1, "one file holds a Thread");
    for at in [0, 1, 2, 3, 4, 5, 6, 7, 8, expected.len() - 1] {
        assert_eq!(rows[at], expected[at], "row {at}");
        assert!(!rows.is_filed(), "the first read brought all of them back");
    }
    assert_eq!(*rows, expected);
}

#[test]
fn a_thread_that_is_only_looked_at_is_written_once() {
    let scratch = Scratch::new("filed-rows-once");
    let expected = rows_of(MIN_ROWS);
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).unwrap();
    let first = files_in(scratch.path());
    assert_eq!(first.len(), 1);
    assert_eq!(rows[3], expected[3]);
    assert!(!rows.is_filed());
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.is_filed(), "filed again");
    assert_eq!(files_in(scratch.path()), first, "with the file that was true, and no other written");
    assert_eq!(*rows, expected);
}

#[test]
fn a_change_makes_the_file_that_was_written_untrue_and_the_next_filing_writes_a_new_one() {
    let scratch = Scratch::new("filed-rows-changed");
    let mut expected = rows_of(MIN_ROWS);
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).unwrap();
    let first = files_in(scratch.path());
    rows.push(Item::Said("a new answer".into()));
    expected.push(Item::Said("a new answer".into()));
    assert_eq!(rows.len(), expected.len());
    rows.file_away(scratch.path()).unwrap();
    let second = files_in(scratch.path());
    assert_eq!(second.len(), 1, "the old file was taken away");
    assert_ne!(second, first);
    assert_eq!(*rows, expected, "and the row that was added is in the new one");
}

#[test]
fn rows_that_are_filed_again_after_a_change_in_the_middle_keep_their_places() {
    let scratch = Scratch::new("filed-rows-middle");
    let mut expected = rows_of(MIN_ROWS + 20);
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).unwrap();
    rows[10] = Item::Said("changed".into());
    expected[10] = Item::Said("changed".into());
    rows.truncate(MIN_ROWS);
    expected.truncate(MIN_ROWS);
    rows.file_away(scratch.path()).unwrap();
    assert_eq!(rows.len(), MIN_ROWS);
    assert_eq!(*rows, expected);
}

#[test]
fn quiet_looks_file_the_rows_and_a_read_starts_the_count_again() {
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    for look in 1..QUIET_LOOKS {
        assert!(!rows.look(false, true), "look {look} is not enough");
    }
    assert!(rows.look(false, true), "the look after that many quiet ones files them");
    assert!(rows.is_filed());
    assert!(!rows.look(false, true), "and a look at rows that are filed has nothing to do");
    // A read is a touch: the count begins again at the look after it.
    assert_eq!(rows[0], rows_of(1)[0]);
    assert!(!rows.look(false, true));
    for look in 1..QUIET_LOOKS {
        assert!(!rows.look(false, true), "look {look} after the touch is not enough");
    }
    assert!(rows.look(false, true));
    // A count of the rows is no touch.
    assert_eq!(rows.len(), MIN_ROWS);
    assert!(rows.is_filed());
}

/// How many looks, from the next on, it takes until the rows are filed.
fn looks_until_filed(rows: &mut Rows) -> u32 {
    for looks in 1..=10_000_u32 {
        if rows.look(false, true) {
            return looks;
        }
    }
    panic!("the rows were never filed");
}

#[test]
fn a_look_that_may_not_write_leaves_the_rows_due_for_the_next_look_that_may() {
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    for _ in 0..QUIET_LOOKS - 1 {
        assert!(!rows.look(false, true));
    }
    assert!(!rows.look(false, false), "the rows are due, but this look may not write");
    assert!(!rows.is_filed());
    assert!(!rows.look(false, false));
    assert!(rows.look(false, true), "the next look that may write files them");
    let mut short_of_memory = Rows::new(rows_of(MIN_ROWS));
    assert!(!short_of_memory.look(true, false));
    assert!(short_of_memory.look(true, true));
}

#[test]
fn a_thread_that_is_written_to_soon_after_it_was_filed_waits_twice_as_long_for_the_next_filing_and_so_on_up_to_a_cap() {
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    assert_eq!(looks_until_filed(&mut rows), QUIET_LOOKS);
    let mut waits = Vec::new();
    for _ in 0..MOST_BACKED_OFF + 3 {
        rows.push(Item::Said("it woke".into()));
        waits.push(looks_until_filed(&mut rows));
    }
    // The first look after a write only sees the touch, and the quiet looks are counted from the next.
    for (written, wait) in waits.iter().enumerate() {
        let doublings = (written as u32 + 1).min(MOST_BACKED_OFF);
        assert_eq!(*wait, 1 + (QUIET_LOOKS << doublings), "after write {}", written + 1);
    }
    assert_eq!(rows.len(), MIN_ROWS + MOST_BACKED_OFF as usize + 3);
}

#[test]
fn a_thread_that_lay_filed_for_a_long_while_before_a_write_begins_its_wait_again() {
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    assert_eq!(looks_until_filed(&mut rows), QUIET_LOOKS);
    rows.push(Item::Said("it woke soon".into()));
    assert_eq!(looks_until_filed(&mut rows), 1 + 2 * QUIET_LOOKS);
    for _ in 0..FORGIVEN_AFTER {
        assert!(!rows.look(false, true), "a look at rows that are filed has nothing to do");
    }
    rows.push(Item::Said("it woke after a long while".into()));
    assert_eq!(looks_until_filed(&mut rows), 1 + QUIET_LOOKS, "the wait is the first one again");
}

#[test]
fn a_thread_that_is_only_read_after_it_was_filed_is_not_made_to_wait_longer() {
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    assert_eq!(looks_until_filed(&mut rows), QUIET_LOOKS);
    for _ in 0..4 {
        assert_eq!(rows[0], rows_of(1)[0]);
        assert_eq!(looks_until_filed(&mut rows), 1 + QUIET_LOOKS);
    }
}

#[test]
fn a_thread_of_few_rows_is_not_filed() {
    let mut rows = Rows::new(rows_of(MIN_ROWS - 1));
    for _ in 0..QUIET_LOOKS * 2 {
        assert!(!rows.look(false, true));
    }
    assert!(!rows.is_filed());
    assert!(!rows.look(true, true), "not even for a system that is short of memory");
}

#[test]
fn a_system_that_is_short_of_memory_has_the_rows_filed_at_once() {
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    assert!(rows.look(true, true));
    assert!(rows.is_filed());
    assert_eq!(rows.len(), MIN_ROWS);
}

#[test]
fn a_file_that_cannot_be_written_leaves_the_rows_where_they_are() {
    let scratch = Scratch::new("filed-rows-unwritable");
    // A scratch is only a place until it is made: the file that stands where the folder should be needs the folder it stands in.
    let in_the_way = scratch.create().join("in-the-way");
    std::fs::write(&in_the_way, "a file where the folder should be").unwrap();
    let expected = rows_of(MIN_ROWS);
    let mut rows = Rows::new(expected.clone());
    assert!(rows.file_away(&in_the_way.join("rows")).is_err());
    assert!(!rows.is_filed());
    assert_eq!(*rows, expected, "nothing was lost");
}

#[test]
fn a_file_that_is_gone_gives_a_quiet_note_for_each_row_it_cannot_give() {
    let scratch = Scratch::new("filed-rows-gone");
    let expected = rows_of(MIN_ROWS);
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).unwrap();
    for name in files_in(scratch.path()) {
        std::fs::remove_file(scratch.path().join(name)).unwrap();
    }
    assert_eq!(rows.len(), expected.len());
    for (at, row) in expected.iter().enumerate() {
        match row {
            Item::Plan(_) | Item::Checkpoint { .. } => assert_eq!(&rows[at], row, "a row that memory held is still there"),
            _ => assert_eq!(rows[at], Item::Note { text: UNREADABLE.into(), bad: true }, "row {at} could not be read back"),
        }
    }
    assert_eq!(rows.len(), expected.len(), "every row kept its number");
}

#[test]
fn a_file_that_was_cut_short_gives_the_rows_before_the_cut_and_notes_after() {
    let scratch = Scratch::new("filed-rows-cut");
    let expected = rows_of(MIN_ROWS);
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).unwrap();
    let path = scratch.path().join(&files_in(scratch.path())[0]);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
    assert_eq!(rows.len(), expected.len());
    assert_eq!(rows[0], expected[0]);
    assert_eq!(rows[1], expected[1]);
    assert_eq!(rows.len(), expected.len(), "every row kept its number");
    let unreadable = Item::Note { text: UNREADABLE.into(), bad: true };
    assert_eq!(rows[expected.len() - 1], unreadable, "the last row was in the half that is gone");
    assert!(rows.iter().filter(|row| **row == unreadable).count() > expected.len() / 3, "about half of the rows are notes");
    assert!(rows.iter().zip(&expected).take(40).all(|(read, was)| read == was), "the rows before the cut are as they were");
}

#[test]
fn hostile_words_come_back_exactly() {
    let scratch = Scratch::new("filed-rows-hostile");
    let words = [
        String::new(),
        "line one\nline two\r\nline three\r".to_string(),
        "quotes \" ' and backslashes \\ \\n and a slash /".to_string(),
        "nul \u{0} bell \u{7} escape \u{1b}[31m red \u{1b}[0m".to_string(),
        "line separator \u{2028} paragraph separator \u{2029} next line \u{85}".to_string(),
        "family \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} flag \u{1f1f3}\u{1f1f4} accents e\u{301}a\u{308} \u{5d0}\u{5d1}\u{5d2} \u{4e2d}\u{6587}".to_string(),
        "x".repeat(1 << 20),
        "{\"r\":\"said\",\"text\":\"a line that looks like a row\"}".to_string(),
    ];
    let mut expected: Vec<Item> = Vec::new();
    for text in &words {
        expected.push(Item::User { text: text.clone(), queued: true, files: vec![text.clone()] });
        expected.push(Item::Said(text.clone()));
        expected.push(Item::Thought(text.clone()));
        expected.push(Item::Note { text: text.clone(), bad: true });
        expected.push(Item::Footer { how: How::Failed, words: text.clone(), secs: u64::MAX });
        expected.push(Item::Tool(Tool {
            id: text.clone(),
            title: text.clone(),
            kind: text.clone(),
            state: ToolState::Failed,
            details: vec![Detail::Output(text.clone()), Detail::File(text.clone()), Detail::Same(text.clone())],
            whole: vec![Detail::Removed(text.clone()), Detail::At(usize::MAX)],
            parent: Some(text.clone()),
            agent: Some(text.clone()),
            args: Some(text.clone()),
            purpose: Some(text.clone()),
        }));
    }
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).unwrap();
    let file = scratch.path().join(&files_in(scratch.path())[0]);
    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(bytes.iter().filter(|byte| **byte == b'\n').count(), expected.len(), "a row is one line, whatever it says");
    assert_eq!(*rows, expected);
}

#[cfg(unix)]
#[test]
fn the_file_and_its_folder_are_for_the_person_alone() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("filed-rows-private");
    let folder = scratch.path().join("thread-rows").join("1");
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    rows.file_away(&folder).unwrap();
    let file = folder.join(&files_in(&folder)[0]);
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700);
}

#[test]
fn a_file_goes_with_its_rows() {
    let scratch = Scratch::new("filed-rows-drop");
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    rows.file_away(scratch.path()).unwrap();
    assert_eq!(files_in(scratch.path()).len(), 1);
    drop(rows);
    assert!(files_in(scratch.path()).is_empty());
    // And one that was read back and kept for another filing goes as well.
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    rows.file_away(scratch.path()).unwrap();
    assert!(!rows.is_empty());
    let _ = rows[0].clone();
    drop(rows);
    assert!(files_in(scratch.path()).is_empty());
}

#[test]
fn two_threads_never_share_a_file() {
    let scratch = Scratch::new("filed-rows-two");
    let mut one = Rows::new(rows_of(MIN_ROWS));
    let mut other = Rows::new(rows_of(MIN_ROWS + 1));
    one.file_away(scratch.path()).unwrap();
    other.file_away(scratch.path()).unwrap();
    assert_eq!(files_in(scratch.path()).len(), 2);
    assert_eq!(one.len(), MIN_ROWS);
    assert_eq!(other.len(), MIN_ROWS + 1);
    assert_eq!(*one, rows_of(MIN_ROWS));
    assert_eq!(*other, rows_of(MIN_ROWS + 1));
}

#[test]
fn rows_are_collected_and_iterated_like_a_vector() {
    let collected: Rows = rows_of(10).into_iter().collect();
    assert_eq!(collected.len(), 10);
    let mut seen = 0;
    for row in &collected {
        assert!(matches!(row, Item::User { .. } | Item::Thought(_) | Item::Tool(_) | Item::Said(_) | Item::Footer { .. } | Item::Note { .. } | Item::Plan(_) | Item::Checkpoint { .. }));
        seen += 1;
    }
    assert_eq!(seen, 10);
    let mut changed: Rows = rows_of(3).into();
    for row in &mut changed {
        *row = Item::Said("x".into());
    }
    assert_eq!(changed, vec![Item::Said("x".into()); 3]);
    assert!(Rows::default().is_empty());
}

#[test]
fn the_facts_that_the_looks_ask_and_the_question_that_waits_are_told_with_the_rows_in_the_file() {
    let scratch = Scratch::new("filed-rows-facts");
    let mut items = rows_of(MIN_ROWS);
    items.push(tool(4));
    items.push(ask(7, true));
    items.push(ask(9, false));
    let expected = Rows::new(items.clone()).facts();
    assert!(expected.running_tool && expected.footer && expected.queued_users > 0, "{expected:?}");
    assert!(expected.has_user && expected.has_talked, "{expected:?}");
    let said = Rows::new(items.clone()).last_said();
    assert_eq!(said.as_deref(), Some("# Answer 499\n\nSome words and `code`.\n"));
    let mut rows = Rows::new(items.clone());
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.is_filed());
    assert_eq!(rows.facts(), expected, "told from what was known when the rows were written");
    assert_eq!((rows.has_user(), rows.has_talked(), rows.last_said()), (true, true, said.clone()));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(9), "the last question with no answer, from the cards that stay in memory");
    assert!(rows.is_filed(), "neither read the rows back");
    assert_eq!(rows[0], items[0]);
    assert!(!rows.is_filed());
    assert_eq!(rows.facts(), expected);
    assert_eq!(rows.asked().map(|ask| ask.id), Some(9));
    // Filed again with the file that was true, the same is told.
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.is_filed());
    assert_eq!(rows.facts(), expected);
    assert_eq!(rows.asked().map(|ask| ask.id), Some(9));
}

#[test]
fn a_question_that_was_answered_is_not_the_one_that_waits_in_a_file_or_out_of_it() {
    let scratch = Scratch::new("filed-rows-answered");
    let mut items = rows_of(MIN_ROWS);
    items.push(ask(7, true));
    let mut rows = Rows::new(items);
    assert!(rows.asked().is_none());
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.asked().is_none());
    rows.push(ask(8, false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(8));
    rows.file_away(scratch.path()).unwrap();
    assert_eq!(rows.asked().map(|ask| ask.id), Some(8));
    assert!(rows.is_filed());
}

#[test]
fn the_question_that_waits_is_found_again_after_every_kind_of_change_of_the_rows_in_memory() {
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    assert!(rows.asked().is_none());
    assert!(rows.asked().is_none(), "told again with nothing changed");
    rows.push(ask(3, false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(3), "a card that came");
    assert_eq!(rows.asked().map(|ask| ask.id), Some(3), "told again with nothing changed");
    for item in rows.iter_mut() {
        if let Item::Ask(card) = item {
            card.answer = Some(Answer { label: None, ok: true });
        }
    }
    assert!(rows.asked().is_none(), "a card that was answered where it stands");
    rows.push(ask(4, false));
    rows.push(ask(5, false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(5), "the last of two that wait");
    rows.pop();
    assert_eq!(rows.asked().map(|ask| ask.id), Some(4), "the one before it when the last was taken away");
    rows.insert(0, ask(6, false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(4), "a card put in front moves every place and is not the one that waits last");
    rows.retain(|item| !matches!(item, Item::Ask(card) if card.id == 4));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(6), "the card that waits when the later one is gone");
    rows.clear();
    assert!(rows.asked().is_none(), "no rows");
}

#[test]
fn the_question_that_waits_is_told_the_same_before_and_after_the_rows_go_to_their_file_and_come_back() {
    let scratch = Scratch::new("filed-rows-asked-kept");
    let mut items = rows_of(MIN_ROWS);
    items.push(ask(9, false));
    let mut rows = Rows::new(items);
    assert_eq!(rows.asked().map(|ask| ask.id), Some(9), "looked at in memory");
    rows.file_away(scratch.path()).unwrap();
    assert_eq!(rows.asked().map(|ask| ask.id), Some(9), "told from the cards that stay in memory");
    assert!(rows.is_filed(), "and the rows were not read back for it");
    let _ = rows[0].clone();
    assert!(!rows.is_filed());
    assert_eq!(rows.asked().map(|ask| ask.id), Some(9), "in memory again");
    if let Some(Item::Ask(card)) = rows.last_mut() {
        card.answer = Some(Answer { label: None, ok: true });
    }
    assert!(rows.asked().is_none(), "answered, in memory");
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.asked().is_none(), "answered, in the file");
    assert!(rows.is_filed());
}

#[test]
fn asking_for_the_facts_is_no_read_of_the_rows_so_a_thread_that_is_only_asked_after_still_goes_quiet() {
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    for _ in 0..QUIET_LOOKS - 1 {
        let _ = (rows.facts(), rows.asked().is_some());
        assert!(!rows.look(false, true));
    }
    let _ = (rows.facts(), rows.asked().is_some());
    assert!(rows.look(false, true));
    let _ = (rows.facts(), rows.asked().is_some());
    assert!(rows.is_filed());
}

#[test]
fn what_the_person_and_the_agent_said_is_told_from_the_file_too() {
    let scratch = Scratch::new("filed-rows-said");
    let mut items: Vec<Item> = (0..MIN_ROWS).map(|at| Item::Thought(format!("Thinking {at}"))).collect();
    let mut rows = Rows::new(items.clone());
    assert!(!rows.has_user() && !rows.has_talked() && rows.last_said().is_none());
    rows.file_away(scratch.path()).unwrap();
    assert!(!rows.has_user() && !rows.has_talked() && rows.last_said().is_none());
    assert!(rows.is_filed(), "none of these read the rows back");
    // A message that waits is a message of the person that has not had its turn; words that are blank are not what was said last.
    items.push(Item::Said("First".into()));
    items.push(Item::User { text: "Wait".into(), queued: true, files: Vec::new() });
    items.push(Item::Said("  \n".into()));
    let mut rows = Rows::new(items);
    assert!(rows.has_user() && !rows.has_talked());
    assert_eq!(rows.last_said().as_deref(), Some("First"));
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.has_user() && !rows.has_talked());
    assert_eq!(rows.last_said().as_deref(), Some("First"));
    assert!(rows.is_filed(), "none of these read the rows back");
}

#[test]
fn a_question_that_was_asked_before_the_rows_were_filed_is_answered_again_without_reading_them_back() {
    let scratch = Scratch::new("filed-rows-memo");
    let mut rows = Rows::new(rows_of(MIN_ROWS + 9));
    let before = rows.memo("users", |rows| rows.iter().filter(|item| matches!(item, Item::User { .. })).count());
    assert!(before > 0);
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.is_filed());
    let again: usize = rows.memo("users", |_| panic!("the rows are not read for a question that was answered"));
    assert_eq!(again, before);
    assert!(rows.is_filed(), "and the answer did not bring them back");
}

#[test]
fn a_question_that_was_not_asked_before_reads_the_filed_rows_back_once_and_is_remembered() {
    let scratch = Scratch::new("filed-rows-memo-new");
    let mut rows = Rows::new(rows_of(MIN_ROWS + 9));
    rows.file_away(scratch.path()).unwrap();
    let first = rows.memo("count", |rows| rows.len());
    assert_eq!(first, MIN_ROWS + 9);
    assert!(!rows.is_filed(), "a question that nobody had asked is a read of the rows");
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.is_filed(), "the file that was still true is used again");
    let again: usize = rows.memo("count", |_| panic!("the rows are not read twice for one question"));
    assert_eq!(again, first);
    assert!(rows.is_filed());
}

#[test]
fn a_change_of_the_rows_makes_a_remembered_answer_stale() {
    let scratch = Scratch::new("filed-rows-memo-change");
    let mut rows = Rows::new(rows_of(MIN_ROWS));
    assert_eq!(rows.memo("count", |rows| rows.len()), MIN_ROWS);
    rows.file_away(scratch.path()).unwrap();
    rows.push(Item::Note { text: "More".into(), bad: false });
    assert_eq!(rows.memo("count", |rows| rows.len()), MIN_ROWS + 1, "a row was added, so the rows are asked again");
    // An answer of another kind under the same name is not taken for the one that was kept.
    assert_eq!(rows.memo("count", |rows| rows.len().to_string()), (MIN_ROWS + 1).to_string());
}

#[test]
fn a_question_about_many_things_is_answered_once_for_each_until_the_rows_change_and_keeps_the_last_few() {
    let mut rows = Rows::new(rows_of(20));
    let asked = std::cell::Cell::new(0);
    let count_from = |from: usize, rows: &Rows| {
        *rows.memo_for("rows_from", from, |items| {
            asked.set(asked.get() + 1);
            items.len() - from
        })
    };
    assert_eq!((count_from(3, &rows), count_from(5, &rows), count_from(3, &rows), count_from(5, &rows)), (17, 15, 17, 15));
    assert_eq!(asked.get(), 2, "each thing is asked of the rows once");
    // Another question under another name, and the same name with another kind of answer, do not meet it.
    assert_eq!(*rows.memo_for("rows_before", 3usize, |items| items.len() + 1), 21);
    assert_eq!(rows.memo_for("rows_from", 3usize, |_| "kept".to_string()).as_str(), "kept");
    // The answer is shared, not copied, and a change of the rows lets all of them go.
    let one = rows.memo_for("whole", (), |items| items.len());
    assert!(std::sync::Arc::ptr_eq(&one, &rows.memo_for("whole", (), |_| panic!("asked again"))));
    rows.push(Item::Note { text: "More".into(), bad: false });
    assert_eq!(count_from(3, &rows), 18);
    assert_eq!(asked.get(), 3, "the answer was let go with the change");
    // Only the last twelve answers of one question are kept: the oldest goes when a thirteenth comes.
    let few = |at: usize| {
        *rows.memo_for("kept_few", at, |_| {
            asked.set(asked.get() + 1);
            at
        })
    };
    asked.set(0);
    (0..13).for_each(|at| {
        few(at);
    });
    assert_eq!(asked.get(), 13);
    few(12);
    few(1);
    assert_eq!(asked.get(), 13, "the newest and the second of the oldest are kept");
    few(0);
    assert_eq!(asked.get(), 14, "the oldest was let go for the thirteenth");
}
