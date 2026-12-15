//! What the turns of a Thread are told as (`told`, `dated`) and what one turn changed (`read`, `Read::patcher`): the list is made from the
//! items and from the refs of a temporary git folder with four turns in it, the words of a message are cut whole whatever they are.

use super::*;
use crate::chat::How;
use crate::checkpoint::ChangeKind;
use crate::testkit::hostile;
use crate::testkit::scratch::Scratch;
use std::path::Path;

/// The turns of a Thread as `told` says them and `dated` confirms them, newest first.
fn kept(items: &[Item]) -> Vec<Kept> {
    dated(told(items))
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: vec![] }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 2 }
}

fn checkpoint_of(dir: &Path, scope: &str, n: u32, files: usize) -> Item {
    Item::Checkpoint { turn: n, scope: scope.into(), root: dir.to_string_lossy().into_owned(), files }
}

/// A project that was committed to nothing but has the files that the turns below change.
fn project(scratch: &Scratch) -> &Path {
    let dir = scratch.create();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(dir).status().unwrap().success());
    std::fs::write(dir.join("a.txt"), "1\n2\n3\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    std::fs::write(dir.join("gone.txt"), "bye\n").unwrap();
    std::fs::write(dir.join("old_name.txt"), "alpha\nbeta\ngamma\ndelta\nepsilon\n").unwrap();
    dir
}

/// One turn as the engine keeps it: a checkpoint, the work, a checkpoint.
fn turn(dir: &Path, scope: &str, work: impl FnOnce(&Path)) {
    crate::testkit::checkpoint::on_turn_start(scope, dir).unwrap();
    work(dir);
    crate::testkit::checkpoint::on_turn_end(scope, dir).unwrap();
}

const SCOPE: &str = "chat-pick";

/// Four turns: a.txt and b.txt are changed (the first), a.txt again and gone.txt is taken away (the second), old_name.txt is moved (the
/// third), and the fourth changes nothing. The items are what the Thread of those turns holds.
fn four_turns(scratch: &Scratch) -> Vec<Item> {
    let dir = project(scratch);
    turn(dir, SCOPE, |dir| {
        std::fs::write(dir.join("a.txt"), "1\nTWO\n3\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b\nb2\n").unwrap();
    });
    turn(dir, SCOPE, |dir| {
        std::fs::write(dir.join("a.txt"), "1\nTWO\n3\n4\n").unwrap();
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
    });
    turn(dir, SCOPE, |dir| {
        let said = std::fs::read(dir.join("old_name.txt")).unwrap();
        std::fs::remove_file(dir.join("old_name.txt")).unwrap();
        std::fs::write(dir.join("new_name.txt"), said).unwrap();
    });
    turn(dir, SCOPE, |_| {});
    vec![
        user("fix the parser"),
        footer(),
        checkpoint_of(dir, SCOPE, 1, 2),
        user("now the docs"),
        footer(),
        checkpoint_of(dir, SCOPE, 2, 2),
        user("rename the file"),
        footer(),
        checkpoint_of(dir, SCOPE, 3, 1),
        user("look again"),
        footer(),
        checkpoint_of(dir, SCOPE, 4, 0),
    ]
}

fn turn_of(dir: &Path, n: u32) -> Turn {
    Turn { root: dir.to_path_buf(), scope: SCOPE.into(), n }
}

fn paths(read: &Read) -> Vec<&str> {
    read.files.iter().map(|file| file.change.path.as_str()).collect()
}

#[test]
fn the_turns_that_were_kept_are_listed_newest_first_with_their_words_files_and_times() {
    let scratch = Scratch::new("turn-pick-list");
    let items = four_turns(&scratch);
    let listed = kept(&items);
    assert_eq!(listed.iter().map(|one| one.turn.n).collect::<Vec<_>>(), [4, 3, 2, 1]);
    assert_eq!(listed.iter().map(|one| one.files).collect::<Vec<_>>(), [0, 1, 2, 2], "the turn that changed nothing is listed, with none");
    assert_eq!(listed.iter().map(|one| one.words.as_str()).collect::<Vec<_>>(), ["look again", "rename the file", "now the docs", "fix the parser"]);
    assert!(listed.iter().all(|one| one.at > 1_600_000_000), "every turn says when it ended: {:?}", listed.iter().map(|one| one.at).collect::<Vec<_>>());
    assert!(listed.windows(2).all(|pair| pair[0].at >= pair[1].at), "a later turn did not end before an earlier one");
    // Told of the items alone, nothing is asked of git: the same turns, none of them dated yet.
    let told = told(&items);
    assert_eq!(told.iter().map(|one| one.turn.n).collect::<Vec<_>>(), [4, 3, 2, 1]);
    assert!(told.iter().all(|one| one.at == 0));
}

#[test]
fn what_one_turn_changed_is_its_files_and_only_its_part_of_a_file_that_two_turns_changed() {
    let scratch = Scratch::new("turn-pick-read");
    let items = four_turns(&scratch);
    let dir = scratch.path();
    assert_eq!(items.len(), 12);

    let first = read(&turn_of(dir, 1)).unwrap();
    assert_eq!(paths(&first), ["a.txt", "b.txt"]);
    assert!(first.files.iter().all(|file| file.change.kind == ChangeKind::Modified));
    let counts: Vec<_> = first.files.iter().map(|file| file.count.map(|count| (count.added, count.removed))).collect();
    assert_eq!(counts, [Some((1, 1)), Some((1, 0))]);
    let patch = first.patcher(&first.files[0])().unwrap();
    assert!(patch.contains("-2\n+TWO\n"), "the first turn changed the line: {patch}");

    // The same file in the second turn is that turn's change only: a line put at the end, and the first turn's line is context.
    let second = read(&turn_of(dir, 2)).unwrap();
    assert_eq!(paths(&second), ["a.txt", "gone.txt"]);
    assert_eq!(second.files.iter().map(|file| file.change.kind).collect::<Vec<_>>(), [ChangeKind::Modified, ChangeKind::Deleted]);
    let counts: Vec<_> = second.files.iter().map(|file| file.count.map(|count| (count.added, count.removed))).collect();
    assert_eq!(counts, [Some((1, 0)), Some((0, 1))]);
    let patch = second.patcher(&second.files[0])().unwrap();
    assert!(patch.contains("+4\n"), "the second turn put a line at the end: {patch}");
    assert!(!patch.contains("+TWO") && !patch.contains("-2\n"), "the first turn's change is not the second's: {patch}");
    let gone = second.patcher(&second.files[1])().unwrap();
    assert!(gone.contains("-bye\n"), "a file taken away is its lines taken out: {gone}");
}

#[test]
fn a_file_that_a_turn_moved_is_one_row_with_its_old_name_and_no_counts() {
    let scratch = Scratch::new("turn-pick-moved");
    four_turns(&scratch);
    let moved = read(&turn_of(scratch.path(), 3)).unwrap();
    assert_eq!(paths(&moved), ["new_name.txt"]);
    let file = &moved.files[0];
    assert_eq!((file.change.kind, file.change.from.as_deref(), file.count), (ChangeKind::Renamed, Some("old_name.txt"), None));
    let patch = moved.patcher(file)().unwrap();
    assert!(patch.contains("rename from old_name.txt"), "{patch}");
    assert!(diff::parse(&patch).hunks.is_empty(), "a file that was only moved has no lines to show");
}

#[test]
fn a_turn_that_changed_nothing_reads_as_no_files() {
    let scratch = Scratch::new("turn-pick-idle");
    four_turns(&scratch);
    let idle = read(&turn_of(scratch.path(), 4)).unwrap();
    assert!(idle.files.is_empty());
}

#[test]
fn a_turn_whose_checkpoints_are_gone_is_left_out_of_the_list_and_says_so_when_it_is_read() {
    let scratch = Scratch::new("turn-pick-gone");
    let mut items = four_turns(&scratch);
    let dir = scratch.path();
    // A turn that the Thread remembers and the store does not.
    items.extend([user("a turn that is gone"), footer(), checkpoint_of(dir, SCOPE, 9, 3)]);
    let listed = kept(&items);
    assert_eq!(listed.iter().map(|one| one.turn.n).collect::<Vec<_>>(), [4, 3, 2, 1]);
    assert_eq!(read(&turn_of(dir, 9)).map(|read| read.files.len()), Err(GONE.to_string()));
    // A project that is not there any more has no turns to offer and none to read.
    let nowhere = scratch.path().join("not-a-folder");
    let lost = vec![user("lost"), footer(), checkpoint_of(&nowhere, SCOPE, 1, 1)];
    assert!(kept(&lost).is_empty());
    assert!(read(&Turn { root: nowhere, scope: SCOPE.into(), n: 1 }).is_err());
}

#[test]
fn no_more_than_fifty_turns_are_listed_and_they_are_the_newest() {
    let mut items = Vec::new();
    for n in 1..=60 {
        items.extend([user(&format!("turn {n}")), footer(), checkpoint_of(Path::new("/p"), "chat-long", n, 1)]);
    }
    let listed = told(&items);
    assert_eq!(listed.len(), MOST_TURNS);
    assert_eq!((listed[0].turn.n, listed[0].words.as_str()), (60, "turn 60"));
    assert_eq!((listed[MOST_TURNS - 1].turn.n, listed[MOST_TURNS - 1].words.as_str()), (11, "turn 11"));
}

#[test]
fn the_words_of_a_turn_are_the_first_message_that_began_it_and_not_one_that_waits() {
    let queued = Item::User { text: "typed while it worked".into(), queued: true, files: vec![] };
    let at = |items: Vec<Item>| told(&items).into_iter().map(|one| (one.turn.n, one.words)).collect::<Vec<_>>();
    let cp = |n| checkpoint_of(Path::new("/p"), "chat-q", n, 1);
    // A message that waits at the end is nobody's turn yet, and it does not name the one that ended.
    assert_eq!(at(vec![user("first"), footer(), cp(1), queued.clone()]), [(1, "first".to_string())]);
    // The message that waited and then began its own turn is what that turn was asked, once it is no longer queued.
    assert_eq!(at(vec![user("a"), footer(), cp(1), user("b"), footer(), cp(2)]), [(2, "b".to_string()), (1, "a".to_string())]);
    // Where the first of two messages in a turn began it, it is the first that names it.
    assert_eq!(at(vec![user("one"), Item::Said("an answer".into()), user("two"), footer(), cp(1)]), [(1, "one".to_string())]);
    // A queued message inside the span is not the one that began the turn.
    assert_eq!(at(vec![queued, user("real"), footer(), cp(1)]), [(1, "real".to_string())]);
    // A turn that no message began (a hook, an automation) has no words, and is listed.
    assert_eq!(at(vec![Item::Said("by itself".into()), footer(), cp(1)]), [(1, String::new())]);
    // A footer with no checkpoint after it is a turn that was not kept: it is not listed, and it does not move the turn after it.
    assert_eq!(at(vec![user("not kept"), footer(), user("kept"), footer(), cp(2)]), [(2, "kept".to_string())]);
    assert!(at(vec![]).is_empty());
}

#[test]
fn the_words_of_a_turn_that_another_agent_asked_are_its_words_and_not_the_mark_in_front_of_them() {
    let at = |items: Vec<Item>| told(&items).into_iter().map(|one| (one.turn.n, one.words)).collect::<Vec<_>>();
    let cp = |n| checkpoint_of(Path::new("/p"), "chat-s", n, 1);
    assert_eq!(at(vec![user("[cursio: from pane 3 (lead)] fix\n  the parser"), footer(), cp(1)]), [(1, "fix the parser".to_string())]);
    // Words that only look like the mark are the person's own.
    assert_eq!(at(vec![user("[cursio: from nowhere] hi"), footer(), cp(1)]), [(1, "[cursio: from nowhere] hi".to_string())]);
}

#[test]
fn a_hostile_first_message_is_one_line_cut_whole() {
    for (name, text) in hostile::texts() {
        let words = words_of(&text);
        assert!(!words.chars().any(|ch| ch.is_control()), "{name}: {words:?} has a character that is not text");
        assert!(words.chars().count() <= WORDS_MOST, "{name}: {} letters", words.chars().count());
        // The checker compares letters with the text, so a text with characters that are left out is told by what is left.
        if !text.chars().any(|ch| ch.is_control()) {
            hostile::assert_cut_whole(&text, WORDS_MOST, &words);
        }
    }
    // A long message of the family of emoji is cut between families, with the ellipsis, and the family is never torn.
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    let long = format!("{family} {}", family.repeat(40));
    let words = words_of(&long);
    assert!(words.ends_with('\u{2026}'), "{words:?}");
    let kept = words.trim_end_matches('\u{2026}');
    assert!(kept.split(' ').all(|part| part.is_empty() || part.replace(family, "").is_empty()), "a family was torn: {kept:?}");
    // A line of its own: a new line and a tab are one space, and a message of blanks has no words.
    assert_eq!(words_of("fix\n\n  the\tparser \u{7} now"), "fix the parser now");
    assert_eq!(words_of(" \n\t "), "");
    // A message of 20 MB costs what a short one does, and says its first words.
    let huge = "word ".repeat(4_000_000);
    let said = words_of(&huge);
    assert!(said.ends_with('\u{2026}') && said.chars().count() <= WORDS_MOST && said.chars().count() + 5 > WORDS_MOST, "{said:?}");
    let one_word = "\u{44f}".repeat(20_000_000);
    assert_eq!(words_of(&one_word).chars().count(), WORDS_MOST);
}

#[test]
fn the_picker_is_for_a_thread_with_two_turns_that_were_kept_and_says_where_the_person_is() {
    let one = |n| Kept { turn: Turn { root: "/p".into(), scope: "chat-s".into(), n }, at: 1, words: String::new(), files: 1 };
    assert!(!shown(&[]), "a Thread that keeps no checkpoints has today's group and nothing else");
    assert!(!shown(&[one(1)]), "one turn has nothing to pick between");
    assert!(shown(&[one(2), one(1)]));
    assert_eq!(label(3, 7), "Turn 3 of 7");
}

fn listed(numbers: &[u32]) -> Vec<Kept> {
    numbers.iter().map(|&n| Kept { turn: Turn { root: "/p".into(), scope: "chat-s".into(), n }, at: 1, words: String::new(), files: 1 }).collect()
}

#[test]
fn the_newest_turn_of_a_thread_is_the_last_mark_whether_or_not_it_changed_a_file() {
    let items = [
        user("one"),
        footer(),
        checkpoint_of(Path::new("/p"), "chat-s", 1, 2),
        user("two"),
        footer(),
        checkpoint_of(Path::new("/p"), "chat-s", 2, 0),
        user("three, still running"),
    ];
    let (at, turn) = latest(&items).unwrap();
    assert_eq!((at, turn.n, turn.scope.as_str()), (5, 2, "chat-s"), "a turn that changed nothing is the newest turn all the same");
    assert!(latest(&items[..2]).is_none(), "a Thread that kept nothing has no newest turn");
    assert!(latest(&[]).is_none());
}

#[test]
fn the_picker_is_on_an_older_turn_only_when_it_was_picked_and_is_still_listed() {
    let turns = listed(&[7, 6, 5, 3]);
    assert!(looking(&turns, None).is_none(), "nothing picked is the newest turn");
    assert!(looking(&turns, Some(7)).is_none(), "the newest turn picked is no older turn: the group of the last turn stays as it was");
    assert_eq!(looking(&turns, Some(5)).map(|one| one.turn.n), Some(5));
    assert!(looking(&turns, Some(4)).is_none(), "a turn whose checkpoints are gone is no pick");
    assert!(looking(&turns, Some(9)).is_none());
    assert!(looking(&[], Some(1)).is_none());
}

#[test]
fn the_arrows_go_to_the_turn_before_and_after_in_the_list_and_stop_at_its_ends() {
    let turns = listed(&[7, 6, 5, 3]);
    assert_eq!(step(&turns, None, true), Some(6), "from the newest the older arrow goes to the one before it");
    assert_eq!(step(&turns, None, false), None, "and nothing is newer");
    assert_eq!(step(&turns, Some(5), true), Some(3), "a turn that was cleared away is skipped over, as it is not listed");
    assert_eq!(step(&turns, Some(5), false), Some(6));
    assert_eq!(step(&turns, Some(3), true), None, "the oldest has nothing before it");
    assert_eq!(step(&turns, Some(4), true), None, "a turn that is not listed has no neighbours");
    assert_eq!(step(&[], None, true), None);
}

#[test]
fn what_a_turn_that_has_no_line_to_show_says_and_how_its_files_are_counted() {
    assert!(nothing_to_show(ChangeKind::Renamed).contains("moved"));
    assert!(nothing_to_show(ChangeKind::TypeChanged).contains("not in a line"));
    // Mended to the new fact: a count of a thousand or more is written with its thousands told apart, as every count of the window is (`i18n::counted`).
    assert_eq!([0, 1, 2, 1200].map(files_words), ["no files", "1 file", "2 files", "1,200 files"]);
}
