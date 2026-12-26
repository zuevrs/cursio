//! The messages that waited, put in front of the saved draft of the Thread that takes the place of the one that ended (`ChatView::carry_waiting_messages`). A saved draft is its words, the places of the
//! chips in them (`SavedChip`: bytes of the words, not letters) and its files. Putting words in front of it moves every place in it by as many bytes as were put there, and changes nothing else: the words
//! that were there are kept to the byte (no blank line, indent or letter is cut), a chip stays on the same letters, and a file that was there stays. This is plain data, tested with no window.

use crate::scrollsave::{ChatDraft, SavedChip};

/// A recovered attempt can be retried directly only with positive evidence
/// that it never left. Recheck the oldest owned record at click time.
pub(super) fn retry_allowed(not_sent: bool, first: Option<&str>, requested: &str) -> bool {
    not_sent && first == Some(requested)
}

/// `saved` with the messages that waited in front of it, or none where there is nothing to put in front. `words` are the messages as one text of paragraphs in the order they were sent (`merged_waiting`);
/// `chips` are the places of the pictures that stand in them, counted from the start of `words`; `files` are the files that came with the messages, in the order they were sent, which stand before the
/// files that the draft has, each once.
///
/// The draft's own words follow `words` after a blank line, as they were; a draft with nothing but blanks keeps them after `words` without one. A chip of the draft moves by the bytes that came in front of
/// its words, behind the chips of `words`.
/// Keep the queue boundary when it protects the reply's files on overflow.
pub(super) fn put_first(saved: ChatDraft, words: &str, chips: Vec<SavedChip>, files: &[String]) -> Option<ChatDraft> {
    let mut all: Vec<String> = Vec::new();
    for path in files.iter().chain(&saved.files) {
        if !all.contains(path) {
            all.push(path.clone());
        }
    }
    if words.is_empty() && all == saved.files {
        return None;
    }
    let mut draft = saved;
    // Check ownership before deduplication. A repeated attachment can
    // move into the new prefix and disappear from the old suffix.
    let previous = std::mem::replace(&mut draft.files, all);
    if words.is_empty() {
        // Keep a file-only retry with the stash when the combined files overflow.
        // Otherwise the active reply can take the queued files instead of its own.
        if let Some(front) = &mut draft.front {
            let older = std::mem::take(&mut front.files);
            for path in files.iter().chain(&older) {
                if !front.files.contains(path) {
                    front.files.push(path.clone());
                }
            }
        } else if !previous.is_empty() && draft.files.iter().any(|path| !files.contains(path)) {
            let paths = draft.files.iter().take_while(|path| files.contains(path)).cloned().collect();
            draft.front = Some(crate::scrollsave::Front { text: String::new(), files: paths });
        }
        return Some(draft);
    }
    let own = std::mem::take(&mut draft.text);
    let blank = own.trim().is_empty();
    let moved = words.len() + if blank { 0 } else { 2 };
    draft.text = if blank { format!("{words}{own}") } else { format!("{words}\n\n{own}") };
    let mut places = chips;
    places.extend(std::mem::take(&mut draft.chips).into_iter().map(|chip| SavedChip { start: chip.start + moved, end: chip.end + moved, ..chip }));
    draft.chips = places;
    // With attachments on both sides, an overflow must split before
    // the reply, even after several handovers. A stale boundary cannot
    // establish ownership of any part of the old draft.
    draft.front = if files.is_empty() || draft.files.iter().all(|path| files.contains(path)) {
        None
    } else {
        let mut front = crate::scrollsave::Front { text: words.to_owned(), files: Vec::new() };
        for path in files {
            if !front.files.contains(path) {
                front.files.push(path.clone());
            }
        }
        if let Some(old) = draft.front.take()
            && (old.text.is_empty() || own == old.text
                || own.strip_prefix(&old.text).is_some_and(|tail| tail.starts_with("\n\n")))
            && previous.starts_with(&old.files)
        {
            if !old.text.is_empty() {
                front.text.push_str("\n\n");
                front.text.push_str(&old.text);
            }
            for path in old.files {
                if !front.files.contains(&path) {
                    front.files.push(path);
                }
            }
        }
        Some(front)
    };
    Some(draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scrollsave::Front;

    fn chip(start: usize, end: usize, id: &str) -> SavedChip {
        SavedChip { start, end, id: id.into(), label: id.into() }
    }

    fn draft(text: &str, files: &[&str]) -> ChatDraft {
        ChatDraft { text: text.into(), files: files.iter().map(|file| file.to_string()).collect(), ..Default::default() }
    }

    fn names(files: &[&str]) -> Vec<String> {
        files.iter().map(|file| file.to_string()).collect()
    }

    #[test]
    fn file_only_retry_keeps_the_reply_with_its_attachment_after_a_switch() {
        let mut saved = draft("aside\n\nreply", &["a", "b"]);
        saved.front = Some(Front { text: "aside".into(), files: names(&["a"]) });
        let retry = names(&["q", "a", "q"]);
        let recovered = put_first(saved, "", vec![], &retry).unwrap();
        assert_eq!(put_first(recovered.clone(), "", vec![], &retry), None);
        let rules = super::super::draft_front::Rules {
            most: 1, is_pick: &|_| false, room_for_pick: &|_| false, here: &|_| true,
        };
        let (field, aside) = super::super::draft_front::place(recovered, &rules);
        assert_eq!(field, draft("reply", &["b"]));
        let aside = aside.unwrap();
        assert_eq!(aside.text, "aside");
        assert_eq!(aside.files, ["q", "a"]);
    }

    #[test]
    fn a_chip_of_the_draft_stays_on_its_letters_when_words_come_in_front() {
        let mut saved = draft("look at @src/lib.rs now", &[]);
        saved.chips = vec![chip(8, 19, "file:/p/src/lib.rs")];
        let after = put_first(saved, "first", Vec::new(), &[]).unwrap();
        assert_eq!(after.text, "first\n\nlook at @src/lib.rs now");
        assert_eq!(after.chips, vec![chip(15, 26, "file:/p/src/lib.rs")]);
        assert_eq!(&after.text[15..26], "@src/lib.rs");
    }

    #[test]
    fn the_words_of_the_draft_are_kept_to_the_byte() {
        let after = put_first(draft("  indented line\n  second\n\n", &[]), "first", Vec::new(), &[]).unwrap();
        assert_eq!(after.text, "first\n\n  indented line\n  second\n\n");
    }

    #[test]
    fn a_draft_of_blanks_keeps_them_after_the_words_and_takes_no_blank_line() {
        let after = put_first(draft("  \n", &[]), "first", Vec::new(), &[]).unwrap();
        assert_eq!(after.text, "first  \n");
        let nothing = put_first(draft("", &[]), "first", Vec::new(), &[]).unwrap();
        assert_eq!(nothing.text, "first");
    }

    #[test]
    fn places_are_bytes_and_not_letters() {
        let words = "h\u{e9}llo \u{2713} \u{65e5}\u{672c}\u{8a9e}";
        let mut saved = draft("caf\u{e9} \u{2615} @\u{fc}", &[]);
        let at = "caf\u{e9} \u{2615} ".len();
        saved.chips = vec![chip(at, at + "@\u{fc}".len(), "mention")];
        let after = put_first(saved, words, Vec::new(), &[]).unwrap();
        assert_eq!(&after.text[after.chips[0].start..after.chips[0].end], "@\u{fc}");
        assert_eq!(after.chips[0].start, at + words.len() + 2);
    }

    #[test]
    fn the_chips_of_the_messages_stand_before_the_chips_of_the_draft_each_where_it_was() {
        let mut saved = draft("typed [Attachment]", &["/w/own.png"]);
        saved.chips = vec![chip(6, 18, "attach:/w/own.png")];
        let words = "see [Attachment]";
        let after = put_first(saved, words, vec![chip(4, 16, "attach:/w/a.png")], &names(&["/w/a.png"])).unwrap();
        assert_eq!(after.text, "see [Attachment]\n\ntyped [Attachment]");
        assert_eq!(after.chips, vec![chip(4, 16, "attach:/w/a.png"), chip(24, 36, "attach:/w/own.png")]);
        assert!(after.chips.iter().all(|chip| &after.text[chip.start..chip.end] == "[Attachment]"));
        assert_eq!(after.files, ["/w/a.png", "/w/own.png"]);
    }

    #[test]
    fn a_file_is_there_once_the_files_of_the_messages_first_and_the_ones_of_the_draft_after_them() {
        let saved = draft("typed", &["/w/own1.txt", "/w/q3.txt", "/w/own2.txt"]);
        let waiting: Vec<String> = (1..=9).map(|n| format!("/w/q{n}.txt")).collect();
        let after = put_first(saved, "one", Vec::new(), &waiting).unwrap();
        let mut want = waiting.clone();
        want.extend(["/w/own1.txt".to_string(), "/w/own2.txt".to_string()]);
        assert_eq!(after.files, want, "none is let go of for the most that a message carries: that is the field's to say");
    }

    #[test]
    fn words_that_are_not_there_leave_the_draft_as_it_was_and_only_files_come_in_front_of_its_files() {
        let mut saved = draft("typed", &["/w/own.txt"]);
        saved.chips = vec![chip(0, 5, "mention")];
        saved.front = Some(Front { text: "typed".into(), files: names(&["/w/own.txt"]) });
        assert_eq!(put_first(saved.clone(), "", Vec::new(), &[]), None, "nothing to put in front: nothing to write");
        assert_eq!(put_first(saved.clone(), "", Vec::new(), &names(&["/w/own.txt"])), None, "a file that the draft has is not put in front of itself");
        let files_only = put_first(saved, "", Vec::new(), &names(&["/w/x.txt"])).unwrap();
        assert_eq!((files_only.text.as_str(), files_only.files), ("typed", names(&["/w/x.txt", "/w/own.txt"])), "the words are the draft's, the files stand in front");
        assert_eq!(files_only.chips, vec![chip(0, 5, "mention")], "and no place moved");
    }

    #[test]
    fn the_mark_of_what_stood_in_front_is_let_go_of_with_words_that_came_before_it() {
        let mut saved = draft("aside\n\nown", &["/w/a.txt", "/w/b.txt"]);
        saved.front = Some(Front { text: "aside".into(), files: names(&["/w/a.txt"]) });
        let after = put_first(saved, "first", Vec::new(), &[]).unwrap();
        assert_eq!(after.front, None);
        assert_eq!(after.text, "first\n\naside\n\nown");
        assert_eq!(after.files, ["/w/a.txt", "/w/b.txt"], "no file is let go of with it");
    }

    #[test]
    fn overlapping_retries_leave_the_reply_files_in_the_field() {
        let rules = super::super::draft_front::Rules {
            most: 2, is_pick: &|_| false, room_for_pick: &|_| false, here: &|_| true,
        };
        let reply = draft("reply", &["mine", "other"]);
        let once = put_first(reply.clone(), "β", vec![chip(0, 2, "b")], &names(&["b", "shared"])).unwrap();
        let twice = put_first(once, "a", vec![], &names(&["shared", "a"])).unwrap();
        let (field, aside) = super::super::draft_front::place(twice, &rules);
        assert_eq!(field, reply);
        let aside = aside.unwrap();
        assert_eq!(aside.files, ["shared", "a", "b"]);
        assert_eq!(aside.chips, [chip(3, 5, "b")]);

        let retry = names(&["x", "y"]);
        let restored = put_first(reply.clone(), "", vec![], &retry).unwrap();
        assert!(put_first(restored.clone(), "", vec![], &retry).is_none());
        let (field, aside) = super::super::draft_front::place(restored, &rules);
        assert_eq!(field, reply);
        assert_eq!(aside.unwrap().files, retry);
    }

    #[test]
    fn two_switches_keep_queue_order_and_reply_files_separate() {
        let saved = draft("reply", &["mine"]);
        let once = put_first(saved, "β", vec![chip(0, 2, "b")], &names(&["b"])).unwrap();
        let twice = put_first(once, "a", vec![], &names(&["a", "a"])).unwrap();
        let rules = super::super::draft_front::Rules {
            most: 1, is_pick: &|_| false, room_for_pick: &|_| false, here: &|_| true,
        };
        let (field, aside) = super::super::draft_front::place(twice, &rules);
        assert_eq!(field, draft("reply", &["mine"]));
        let aside = aside.unwrap();
        assert_eq!(aside.text, "a\n\nβ");
        assert_eq!(aside.files, ["a", "b"]);
        assert_eq!(aside.chips, [chip(3, 5, "b")]);
    }

    #[test]
    fn back_to_back_failures_then_a_lost_receipt_freeze_the_same_attempt() {
        let mut pending = [("one", true), ("two", true)];
        let mut sent = Vec::new();
        for (request, failed_before_write) in [("two", false), ("one", true), ("one", false), ("one", false), ("two", false)] {
            let Some(&(id, known)) = pending.first() else { break };
            if retry_allowed(known, Some(id), request) {
                sent.push(id);
                pending[0].1 = failed_before_write;
            }
        }
        assert_eq!(sent, ["one", "one"]);
        assert_eq!(pending, [("one", false), ("two", true)]);
    }

    #[test]
    fn only_the_first_definite_failure_can_go_again() {
        for first in [None, Some("other"), Some("one")] {
            assert!(!retry_allowed(false, first, "one"));
            assert!(!retry_allowed(true, first, "two"));
        }
        assert!(retry_allowed(true, Some("one"), "one"));
        assert!(!retry_allowed(true, Some("two"), "one"));
        assert!(retry_allowed(true, Some("two"), "two"));
    }

    #[test]
    fn what_the_draft_holds_besides_its_words_stays() {
        let mut saved = draft("typed", &[]);
        saved.edits = vec![crate::scrollsave::SavedEdit::default()];
        let after = put_first(saved.clone(), "first", Vec::new(), &[]).unwrap();
        assert_eq!(after.edits, saved.edits);
        assert_eq!(after.open_edit, saved.open_edit);
    }
}
