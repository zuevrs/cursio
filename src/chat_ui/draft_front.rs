//! A saved draft that no field can hold whole. A draft is kept as one text and one list of files (`ChatDraft`), but the Thread keeps up to three drafts in front of the field's own words: the one that was put
//! aside with Control-S (`draft_stash`), what waits for the agent (`held`) and the draft that stood in the field when a queued message was taken back to be changed (`edit_apart`). Read back, all of them come
//! into the field, as one (a window that closes finds the words of every one of them there). A message carries only so many files (`MOST_FILES`), and the files of two drafts can be more than that: the
//! ones past the most were let go of without a word, and they were the field's own, the last that were kept.
//!
//! So the draft is kept with a mark of what stood in front (`Front`: its words and its files, which `text` and `files` still hold whole, in front of the field's own), and where the files would not all find
//! room the draft is read back as the two places that it was: what stood in front aside again, whole, and the field with its own words and its own files. Nothing is let go of, nothing is sent, and a
//! message that is sent from the field carries none of the files of the draft that is aside. Where the mark is missing (a draft kept before it was made, or changed by anything else since) the files that find no
//! room go aside after the ones that did, so that none is let go of for want of room even then.
//!
//! The files of messages that come back from the queue (a Thread started again from an earlier message, a queue that the program dropped) can be more than the field takes as well, and are cut the same
//! way (`divide`): the ones past the most are put aside, in the order the messages were sent, and not let go of.
//!
//! This is plain data, tested with no window; the window's part is `ChatView::set_apart_what_crowds` and `ChatView::attach_what_fits` (`view_draft.rs`).

use std::collections::HashSet;

use crate::scrollsave::{ChatDraft, Front, SavedChip};

/// What is put aside when a draft is read back into a field that cannot hold it: the words, the files and the chips in the words, as the slot of `draft_stash` has them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Aside {
    pub(super) text: String,
    pub(super) files: Vec<String>,
    pub(super) chips: Vec<SavedChip>,
}

/// What an empty field takes of the files of a draft: how many of the project's own a message carries, which paths are elements picked in the browser (they have a most of their own), and which files are
/// still there (one that is gone is not put back and takes no room).
#[derive(Clone, Copy)]
pub(super) struct Rules<'a> {
    pub(super) most: usize,
    pub(super) is_pick: &'a dyn Fn(&str) -> bool,
    pub(super) room_for_pick: &'a dyn Fn(usize) -> bool,
    pub(super) here: &'a dyn Fn(&str) -> bool,
}

/// How many of each kind a field has taken so far.
#[derive(Default)]
struct Taken {
    plain: usize,
    picks: usize,
}

impl Rules<'_> {
    /// Whether the field takes `path` now, and if it does, it has it.
    fn take(&self, taken: &mut Taken, path: &str) -> bool {
        if (self.is_pick)(path) {
            let room = (self.room_for_pick)(taken.picks);
            taken.picks += usize::from(room);
            room
        } else {
            let room = taken.plain < self.most;
            taken.plain += usize::from(room);
            room
        }
    }

    /// Whether an empty field turns one of `files` away for want of room. A file that is there twice is one, and one that is gone takes none.
    fn crowds(&self, files: &[String]) -> bool {
        let mut taken = Taken::default();
        let mut seen = HashSet::new();
        files.iter().filter(|path| seen.insert(path.as_str())).filter(|path| (self.here)(path)).any(|path| !self.take(&mut taken, path))
    }
}

/// A draft cut at the mark that it was kept with: what stood in front, and the field's own words, files and chips (their places counted from the start of the field's own words).
struct Split {
    front: Aside,
    text: String,
    files: Vec<String>,
    chips: Vec<SavedChip>,
}

/// The draft cut where its mark says, or none where the mark is not there or is not what the draft is now: the words in front must be the beginning of the draft's, the files in front the beginning of its
/// files, the field's own words must follow them as a paragraph does (a blank line, as `with_stash` joins them), and no chip may stand across the line between the two.
fn split(saved: &ChatDraft) -> Option<Split> {
    let Front { text: front_text, files: front_files } = saved.front.as_ref()?;
    // Nothing stood in front, or only blanks, which no draft is joined with: the mark is not one that the writer makes.
    if front_text.is_empty() && front_files.is_empty() || !front_text.is_empty() && front_text.trim().is_empty() {
        return None;
    }
    let own = if front_text.is_empty() {
        saved.text.as_str()
    } else {
        let after = saved.text.strip_prefix(front_text.as_str())?;
        if after.is_empty() { after } else { after.strip_prefix("\n\n")? }
    };
    let files = saved.files.strip_prefix(front_files.as_slice())?.to_vec();
    let from = saved.text.len() - own.len();
    let (mut in_front, mut in_field) = (Vec::new(), Vec::new());
    for chip in &saved.chips {
        // The stored offsets are UTF-8 bytes. Reject a broken boundary
        // before subtracting the prefix from either end of a chip.
        if saved.text.get(chip.start..chip.end).is_none() {
            return None;
        }
        if chip.end <= front_text.len() {
            in_front.push(chip.clone());
        } else if chip.start >= from {
            in_field.push(SavedChip { start: chip.start - from, end: chip.end - from, ..chip.clone() });
        } else {
            return None;
        }
    }
    Some(Split { front: Aside { text: front_text.clone(), files: front_files.clone(), chips: in_front }, text: own.to_string(), files, chips: in_field })
}

/// What a draft that is read back into an empty field becomes: the draft for the field, and what is to be put aside. The draft as it is where its files all find room; otherwise what stood in front is
/// aside and the field has its own (`split`), or, where the draft has no mark that fits, the files that found no room are aside, after the ones that did. The edits of the draft stay with the field.
pub(super) fn place(saved: ChatDraft, rules: &Rules) -> (ChatDraft, Option<Aside>) {
    if !rules.crowds(&saved.files) {
        return (saved, None);
    }
    let (mut field, mut aside) = match split(&saved) {
        Some(Split { front, text, files, chips }) => (ChatDraft { text, files, chips, front: None, ..saved }, front),
        None => (ChatDraft { front: None, ..saved }, Aside::default()),
    };
    // The field's own files can be more than it takes too (what waited for the agent is among them): the ones that find no room go aside after what stood there.
    let (mut taken, mut seen, mut kept) = (Taken::default(), HashSet::new(), Vec::new());
    for path in std::mem::take(&mut field.files) {
        if !seen.insert(path.clone()) {
            continue;
        }
        if !(rules.here)(&path) || rules.take(&mut taken, &path) {
            kept.push(path);
        } else if !aside.files.contains(&path) {
            aside.files.push(path);
        }
    }
    field.files = kept;
    (field, Some(aside))
}

/// `files` cut where a field that holds `held` of them already (the project's own, and the elements picked in the browser) has no more room: the ones that it takes, and the ones that it turns away, each in the
/// order they were given and each once. A file that is gone takes no room and is with the ones that it takes: the field tells of it as it does of any file that is gone, and none is let go of for it.
pub(super) fn divide(files: &[String], held: (usize, usize), rules: &Rules) -> (Vec<String>, Vec<String>) {
    let mut taken = Taken { plain: held.0, picks: held.1 };
    let (mut fit, mut over, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
    for path in files {
        if !seen.insert(path.as_str()) {
            continue;
        }
        if !(rules.here)(path) || rules.take(&mut taken, path) {
            fit.push(path.clone());
        } else {
            over.push(path.clone());
        }
    }
    (fit, over)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scrollsave::SavedEdit;

    fn names(files: &[&str]) -> Vec<String> {
        files.iter().map(|file| file.to_string()).collect()
    }

    /// The saved draft of a field with `front` in front of its own words, as `ChatView::draft_now` makes it: the words joined by a blank line (a part with nothing in it is left out), the files once each in
    /// the order they stand, and the mark of what stood in front.
    fn kept(front: (&str, &[&str]), own: (&str, &[&str])) -> ChatDraft {
        let words: Vec<&str> = [front.0, own.0].into_iter().filter(|text| !text.trim().is_empty()).collect();
        let mut files = names(front.1);
        for file in names(own.1) {
            if !files.contains(&file) {
                files.push(file);
            }
        }
        let front = (!front.0.trim().is_empty() || !front.1.is_empty()).then(|| Front { text: front.0.to_string(), files: names(front.1) });
        ChatDraft { text: words.join("\n\n"), files, front, ..Default::default() }
    }

    /// A message that carries `most` files of the project and two elements (a path under `/ctx/`), with the files in `gone` not there any more.
    fn placed(saved: &ChatDraft, most: usize, gone: &[&str]) -> (ChatDraft, Option<Aside>) {
        let is_pick = |path: &str| path.starts_with("/ctx/");
        let room_for_pick = |held: usize| held < 2;
        let here = |path: &str| !gone.contains(&path);
        place(saved.clone(), &Rules { most, is_pick: &is_pick, room_for_pick: &room_for_pick, here: &here })
    }

    const EIGHT: [&str; 8] = ["/w/a1.txt", "/w/a2.txt", "/w/a3.txt", "/w/a4.txt", "/w/a5.txt", "/w/a6.txt", "/w/a7.txt", "/w/a8.txt"];

    /// What the field and what is aside hold together, files first in the field's order: for a check that no file was let go of.
    fn all_files(field: &ChatDraft, aside: &Option<Aside>) -> Vec<String> {
        let mut all = aside.as_ref().map(|aside| aside.files.clone()).unwrap_or_default();
        all.extend(field.files.iter().cloned());
        all
    }

    #[test]
    fn invalid_byte_ranges_cannot_move_a_token_across_the_reply_boundary() {
        let mut saved = kept(("β", &["first"]), ("own", &["second"]));
        for (start, end) in [(1, 2), (5, 3), (4, usize::MAX)] {
            saved.chips = vec![SavedChip { start, end, id: "x".into(), label: "x".into() }];
            assert!(split(&saved).is_none());
        }
    }

    #[test]
    fn a_draft_whose_files_all_find_room_is_read_back_as_it_was_kept() {
        // Seven files in front and one of the reply's own are eight, which a message carries: the draft comes back into the field whole, as it always did.
        let saved = kept(("the draft", &EIGHT[..7]), ("the reply", &["/w/b.txt"]));
        assert_eq!(saved.files.len(), 8);
        let (field, aside) = placed(&saved, 8, &[]);
        assert_eq!(field, saved, "the draft is the field's, the mark and all");
        assert_eq!(aside, None, "and nothing is put aside");
    }

    #[test]
    fn a_draft_aside_with_as_many_files_as_a_message_carries_stays_aside_and_the_reply_keeps_its_own_file() {
        let saved = kept(("the draft", &EIGHT), ("the reply", &["/w/b.txt"]));
        assert_eq!(saved.files.len(), 9, "the two are more files than a message carries");
        let (field, aside) = placed(&saved, 8, &[]);
        let aside = aside.expect("the draft is put aside");
        assert_eq!((field.text.as_str(), field.files.clone()), ("the reply", names(&["/w/b.txt"])), "the field has the reply and its file");
        assert_eq!((aside.text.as_str(), aside.files.clone()), ("the draft", names(&EIGHT)), "the draft is aside, whole, with its files");
        assert!(field.files.iter().all(|file| !aside.files.contains(file)), "the reply carries none of the files of the draft");
        assert_eq!(field.front, None, "what the field reads has no mark of its own: the draft is the field's");
        assert_eq!(all_files(&field, &Some(aside)), saved.files, "and no file was let go of");
    }

    #[test]
    fn what_stood_in_front_may_be_files_alone_and_the_field_may_be_without_words() {
        // A draft of files with no words aside, and a reply of one file with words.
        let saved = kept(("", &EIGHT), ("the reply", &["/w/b.txt"]));
        let (field, aside) = placed(&saved, 8, &[]);
        let aside = aside.expect("the files are put aside");
        assert_eq!((field.text.as_str(), field.files.clone()), ("the reply", names(&["/w/b.txt"])));
        assert_eq!((aside.text.as_str(), aside.files.clone()), ("", names(&EIGHT)));
        // A draft aside with words and a field with a file and no words.
        let saved = kept(("the draft", &EIGHT), ("", &["/w/b.txt"]));
        let (field, aside) = placed(&saved, 8, &[]);
        let aside = aside.expect("the draft is put aside");
        assert_eq!((field.text.as_str(), field.files.clone()), ("", names(&["/w/b.txt"])), "the field has a file and no words");
        assert_eq!((aside.text.as_str(), aside.files.clone()), ("the draft", names(&EIGHT)));
    }

    #[test]
    fn the_words_of_the_field_that_begin_with_a_line_break_come_back_as_they_were_written() {
        let saved = kept(("the draft", &EIGHT), ("\nthe reply", &["/w/b.txt"]));
        assert_eq!(saved.text, "the draft\n\n\nthe reply");
        let (field, aside) = placed(&saved, 8, &[]);
        assert_eq!((field.text.as_str(), aside.expect("aside").text.as_str()), ("\nthe reply", "the draft"));
    }

    #[test]
    fn a_draft_kept_without_the_mark_loses_no_file_for_want_of_room() {
        let mut files = names(&EIGHT);
        files.push("/w/b.txt".to_string());
        let saved = ChatDraft { text: "the draft\n\nthe reply".into(), files: files.clone(), ..Default::default() };
        let (field, aside) = placed(&saved, 8, &[]);
        let aside = aside.expect("what has no room is aside");
        assert_eq!(field.text, "the draft\n\nthe reply", "the words stay whole in the field");
        assert_eq!(field.files, names(&EIGHT), "the field has what a message carries");
        assert_eq!((aside.text.as_str(), aside.files.clone()), ("", names(&["/w/b.txt"])), "and the file that had no room is aside, alone");
        assert_eq!(all_files(&field, &Some(aside)), [names(&["/w/b.txt"]), names(&EIGHT)].concat(), "all nine are kept");
    }

    #[test]
    fn a_mark_that_is_not_what_the_draft_is_now_is_taken_for_nothing_and_no_file_is_let_go_of() {
        let saved = kept(("the draft", &EIGHT), ("the reply", &["/w/b.txt"]));
        // Words that were put in front of the draft by something else: what the mark says stood in front is not the beginning of the words.
        let mut moved = saved.clone();
        moved.text = format!("a message that waited\n\n{}", saved.text);
        // The files in another order.
        let mut shuffled = saved.clone();
        shuffled.files.reverse();
        // A chip across the line between the two.
        let mut across = saved.clone();
        across.chips = vec![SavedChip { start: 5, end: 14, id: "f".into(), label: "chip".into() }];
        for (what, draft) in [("words in front", moved), ("files in another order", shuffled), ("a chip across the line", across)] {
            assert!(split(&draft).is_none(), "{what}: the mark does not fit");
            let (field, aside) = placed(&draft, 8, &[]);
            let aside = aside.unwrap_or_else(|| panic!("{what}: what has no room is aside"));
            assert_eq!(field.text, draft.text, "{what}: the words stay whole in the field");
            assert_eq!(field.files.len(), 8, "{what}: the field has what a message carries");
            assert_eq!(aside.files.len(), 1, "{what}: and the one file that had no room is aside");
            let mut all = all_files(&field, &Some(aside));
            let mut kept_all = draft.files.clone();
            all.sort();
            kept_all.sort();
            assert_eq!(all, kept_all, "{what}: all nine are kept");
        }
        // No mark, a mark of nothing, and a mark of blanks are no marks.
        let mut bare = saved.clone();
        bare.front = None;
        assert!(split(&bare).is_none());
        let mut empty = saved.clone();
        empty.front = Some(Front::default());
        assert!(split(&empty).is_none());
        let mut blank = saved;
        blank.front = Some(Front { text: "  ".into(), files: names(&EIGHT) });
        assert!(split(&blank).is_none());
    }

    #[test]
    fn a_file_that_is_gone_takes_no_room_and_a_file_that_is_there_twice_takes_it_once() {
        let saved = kept(("the draft", &EIGHT), ("the reply", &["/w/gone.txt"]));
        let (field, aside) = placed(&saved, 8, &["/w/gone.txt"]);
        assert_eq!((field, aside), (saved.clone(), None), "eight that are there and one that is gone fit a message");
        let mut twice = saved;
        twice.files = names(&EIGHT);
        twice.files.push(EIGHT[0].to_string());
        twice.front = None;
        let (field, aside) = placed(&twice, 8, &[]);
        assert_eq!((field.files.len(), aside), (9, None), "the same file again is the one file: nothing is turned away");
    }

    #[test]
    fn elements_picked_in_the_browser_have_the_room_of_their_own() {
        // Eight files of the project and two elements: each kind is at its most, and all are taken.
        let mut files = names(&EIGHT);
        files.extend(names(&["/ctx/pick-1.json", "/ctx/pick-2.json"]));
        let saved = ChatDraft { text: "words".into(), files, ..Default::default() };
        assert_eq!(placed(&saved, 8, &[]), (saved.clone(), None));
        // A third element has no room, and is aside.
        let mut more = saved;
        more.files.push("/ctx/pick-3.json".to_string());
        let (field, aside) = placed(&more, 8, &[]);
        assert_eq!(field.files.len(), 10);
        assert_eq!(aside.expect("aside").files, names(&["/ctx/pick-3.json"]));
    }

    #[test]
    fn chips_stay_with_their_words_and_the_edits_with_the_field() {
        let mut saved = kept(("see @REA", &EIGHT), ("and @src", &["/w/b.txt"]));
        assert_eq!(saved.text, "see @REA\n\nand @src");
        saved.chips = vec![SavedChip { start: 4, end: 8, id: "f1".into(), label: "REA".into() }, SavedChip { start: 14, end: 18, id: "f2".into(), label: "src".into() }];
        saved.edits = vec![SavedEdit { ix: 2, text: "an edit".into(), files: names(&["/w/e.txt"]) }];
        saved.open_edit = Some(2);
        let (field, aside) = placed(&saved, 8, &[]);
        let aside = aside.expect("aside");
        assert_eq!(aside.chips, vec![SavedChip { start: 4, end: 8, id: "f1".into(), label: "REA".into() }], "the chip of the draft stands where it stood in its words");
        assert_eq!(field.chips, vec![SavedChip { start: 4, end: 8, id: "f2".into(), label: "src".into() }], "the chip of the reply stands where it stands in the reply's words");
        assert_eq!(&field.text[4..8], "@src");
        assert_eq!((field.edits.clone(), field.open_edit), (saved.edits.clone(), Some(2)), "the edits of the messages stay with the field");
    }

    #[test]
    fn files_of_the_field_that_are_more_than_it_takes_go_aside_after_what_stood_in_front() {
        // What waited for the agent is in front with two files, and the field's own files are nine: one has no room and goes aside after the two.
        let own: Vec<&str> = EIGHT.iter().copied().chain(["/w/ninth.txt"]).collect();
        let saved = kept(("what waited", &["/w/h1.txt", "/w/h2.txt"]), ("the reply", &own));
        let (field, aside) = placed(&saved, 8, &[]);
        let aside = aside.expect("aside");
        assert_eq!(field.files, names(&EIGHT));
        assert_eq!(aside.files, names(&["/w/h1.txt", "/w/h2.txt", "/w/ninth.txt"]));
        assert_eq!(all_files(&field, &Some(aside)).len(), 11, "all eleven are kept");
    }

    /// `files` cut for a field that holds `held` of them (the project's own, the elements) and takes `most`, with the files in `gone` not there any more.
    fn divided(files: &[String], held: (usize, usize), most: usize, gone: &[&str]) -> (Vec<String>, Vec<String>) {
        let is_pick = |path: &str| path.starts_with("/ctx/");
        let room_for_pick = |held: usize| held < 2;
        let here = |path: &str| !gone.contains(&path);
        divide(files, held, &Rules { most, is_pick: &is_pick, room_for_pick: &room_for_pick, here: &here })
    }

    #[test]
    fn files_that_all_find_room_are_all_taken_and_none_is_turned_away() {
        let files = names(&EIGHT[..5]);
        assert_eq!(divided(&files, (0, 0), 8, &[]), (files.clone(), Vec::new()));
        let eight = names(&EIGHT);
        assert_eq!(divided(&eight, (0, 0), 8, &[]), (eight, Vec::new()), "a message carries eight, and eight are taken");
    }

    #[test]
    fn the_files_past_the_most_are_turned_away_in_the_order_they_were_given_and_the_ones_before_them_are_taken() {
        let mut files = names(&EIGHT);
        files.extend(names(&["/w/b1.txt", "/w/b2.txt", "/w/b3.txt"]));
        let (fit, over) = divided(&files, (0, 0), 8, &[]);
        assert_eq!(fit, names(&EIGHT), "the first eight are taken, in order");
        assert_eq!(over, names(&["/w/b1.txt", "/w/b2.txt", "/w/b3.txt"]), "the ninth and those after it are turned away, in order");
        assert_eq!([fit, over].concat(), files, "and none is let go of");
    }

    #[test]
    fn the_files_that_the_field_holds_already_leave_the_room_that_they_leave() {
        let files = names(&EIGHT[..4]);
        let (fit, over) = divided(&files, (6, 0), 8, &[]);
        assert_eq!((fit, over), (names(&EIGHT[..2]), names(&EIGHT[2..4])), "a field with six has room for two");
        let (fit, over) = divided(&files, (8, 0), 8, &[]);
        assert_eq!((fit, over), (Vec::new(), files), "a field with eight has room for none");
    }

    #[test]
    fn a_file_that_is_there_twice_is_one_and_a_file_that_is_gone_takes_no_room_and_is_not_turned_away() {
        let mut files = names(&EIGHT);
        files.insert(1, EIGHT[0].to_string());
        files.insert(3, "/w/gone.txt".to_string());
        files.push("/w/ninth.txt".to_string());
        let (fit, over) = divided(&files, (0, 0), 8, &["/w/gone.txt"]);
        let mut expected = names(&EIGHT);
        expected.insert(2, "/w/gone.txt".to_string());
        assert_eq!(fit, expected, "eight that are there fit, the one that is gone goes along to be told of, and the same file again is not a second");
        assert_eq!(over, names(&["/w/ninth.txt"]));
    }

    #[test]
    fn elements_picked_in_the_browser_are_cut_by_the_room_of_their_own_and_take_none_of_the_files() {
        let mut files = names(&EIGHT);
        files.extend(names(&["/ctx/pick-1.json", "/ctx/pick-2.json", "/ctx/pick-3.json", "/w/ninth.txt"]));
        let (fit, over) = divided(&files, (0, 0), 8, &[]);
        let mut expected = names(&EIGHT);
        expected.extend(names(&["/ctx/pick-1.json", "/ctx/pick-2.json"]));
        assert_eq!(fit, expected, "eight files and two elements are taken");
        assert_eq!(over, names(&["/ctx/pick-3.json", "/w/ninth.txt"]), "the third element and the ninth file have no room, each in its kind");
        let (fit, over) = divided(&names(&["/ctx/pick-1.json", "/w/a.txt"]), (0, 2), 8, &[]);
        assert_eq!((fit, over), (names(&["/w/a.txt"]), names(&["/ctx/pick-1.json"])), "a field that holds two elements has no room for a third, and its files are no hindrance to a file");
    }
}
