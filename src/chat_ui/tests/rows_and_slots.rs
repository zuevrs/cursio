use super::*;
use crate::testkit::mutate::thread_cpu_time;

    #[test]
    fn a_row_that_is_different_is_not_the_same_row() {
        let said = Item::Said("one".to_string());
        assert_eq!(signature(&said), signature(&Item::Said("one".to_string())));
        assert_ne!(signature(&said), signature(&Item::Said("one two".to_string())));
        let tool = |state, details: Vec<Detail>| Item::Tool(Tool { id: "t".into(), title: "Read".into(), kind: "read".into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None });
        assert_ne!(signature(&tool(ToolState::Running, vec![])), signature(&tool(ToolState::Done, vec![])));
        assert_ne!(
            signature(&tool(ToolState::Done, vec![])),
            signature(&tool(ToolState::Done, vec![Detail::Output("x".into())]))
        );
        // The same words of another kind are not the same.
        assert_ne!(signature(&Item::Said("x".into())), signature(&Item::Thought("x".into())));
    }

    #[test]
    fn a_row_that_has_more_to_open_to_is_not_the_same_row_and_the_way_to_it_says_how_much_there_is() {
        let tool = |whole: Vec<Detail>| {
            Item::Tool(Tool { id: "t".into(), title: "Run".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole, parent: None, agent: None, args: None, purpose: None })
        };
        assert_ne!(signature(&tool(vec![])), signature(&tool(vec![Detail::Output("x".into())])));
        assert_eq!(all_words(60, 0), "Show all 60 lines");
        // Mended for fix95 p4 (b215): 5000 is written 5,000, with the comma every count of the window has from a thousand up.
        assert_eq!(all_words(240, 4760), "Show 240 of 5,000 lines");
    }

    #[test]
    fn opens_to_more_is_only_true_when_the_full_view_has_a_line_not_in_the_card_at_rest() {
        let out = |n: usize| (0..n).map(|i| Detail::Output(format!("line {i}"))).collect::<Vec<_>>();
        let add = |n: usize| (0..n).map(|i| Detail::Added(format!("line {i}"))).collect::<Vec<_>>();
        let capped = |head: usize, left: usize, tail: usize| {
            let mut lines = out(head);
            lines.push(Detail::Left(left));
            lines.extend(out(tail));
            lines
        };
        let cases = [
            // 1. Empty.
            ("empty", vec![], vec![], MOST_DETAIL, false),
            // 2. No whole: shorter and longer than the cut.
            ("no whole shorter than cut", out(7), vec![], MOST_DETAIL, false),
            ("no whole at cut", out(MOST_DETAIL), vec![], MOST_DETAIL, false),
            ("no whole longer than cut", out(60), vec![], MOST_DETAIL, true),
            // 3. Whole equal to the card (e.g. 7-line command where whole has the same 7 lines).
            ("whole equal to card", out(7), out(7), MOST_DETAIL, false),
            // 4. Whole longer than the card (capped at 16 lines with 4 left out, whole has 20 lines).
            ("whole longer than card", capped(6, 4, 10), out(20), MOST_DETAIL, true),
            // 5. Whole longer than the cut.
            ("whole longer than cut", capped(6, 44, 10), out(60), MOST_DETAIL, true),
            // 6. Change shorter and longer than CUT_DIFF (12).
            ("change shorter than CUT_DIFF with equal whole", add(8), add(8), CUT_DIFF, false),
            ("change at CUT_DIFF with no whole", add(CUT_DIFF), vec![], CUT_DIFF, false),
            ("change longer than CUT_DIFF with no whole", add(30), vec![], CUT_DIFF, true),
            ("change longer than CUT_DIFF with whole", add(CUT_DIFF), add(30), CUT_DIFF, true),
            // 7. Left markers with no extra lines in whole (cannot reveal the omitted lines).
            ("Left marker with empty whole", capped(6, 50, 10), vec![], MOST_DETAIL, false),
            ("Left marker with identical whole", capped(6, 50, 10), capped(6, 50, 10), MOST_DETAIL, false),
        ];
        for (name, shown, whole, cut, expected) in &cases {
            assert_eq!(opens_to_more(shown, whole, *cut), *expected, "{name}");
        }
    }

    #[test]
    fn a_thought_with_no_words_does_not_open_while_a_thought_with_words_does() {
        assert!(!thought_has_words(""));
        assert!(!thought_has_words("   \n\t\n  "));
        assert!(thought_has_words("Checking the call sites of opens_to_more."));
        assert!(thought_has_words("**Planning**\nChecking the call sites."));
        // MENDED to the new fact (Cursor's `isHeaderOnly`): a thought of its title alone has nothing under its line that the line does not say, so it has no chevron and does not open.
        assert!(!thought_has_words("# Heading\n"));
        assert!(!thought_has_words("**Checking the tests**"));
        assert!(thought_has_words("# Heading\nand the words under it"));
    }

    // Cursor's way (fix7_thread_look): a failure is not drawn red, and the code is no line of the card: the row says it at its end in the quiet
    // word `exit 2` (`rich::exit_words`, tests/command_exit.rs), so that it is not said twice.
    #[test]
    fn the_code_a_command_ended_with_is_the_last_thing_a_tool_told_and_no_line_of_its_card() {
        let printed = vec![Detail::Output("boom".into()), Detail::Left(3), Detail::Output("end".into())];
        let ended = [printed.clone(), vec![Detail::Exit(2)]].concat();
        assert_eq!(lines_of(&ended), &printed[..]);
        // A command that ended with no code to tell has all that it printed in its card.
        assert_eq!(lines_of(&printed), &printed[..]);
        let nothing: [Detail; 0] = [];
        assert_eq!(lines_of(&nothing), &nothing[..]);
        // A code alone is a card with nothing to open.
        assert_eq!(lines_of(&[Detail::Exit(1)]).len(), 0);
        // A row that has a code is not the row that has none.
        let tool = |details| Item::Tool(Tool { id: "t".into(), title: "Run".into(), kind: "execute".into(), state: ToolState::Done, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None });
        assert_ne!(signature(&tool(printed)), signature(&tool(ended)));
    }

    #[test]
    fn the_arrow_up_brings_back_what_was_sent_and_the_arrow_down_goes_forward_again() {
        let mut recall = Recall::default();
        assert_eq!(recall.older("", 0), None, "nothing was sent: the arrow is the editor's");
        recall.push("first", &[]);
        recall.push("second", &[]);
        recall.push("second", &[]);
        assert_eq!(recall.said, ["first", "second"], "the same twice in a row is kept once");
        // In an empty field the last message comes back, and from there the one before it; at the oldest it stays.
        assert_eq!(recall.older("", 0).as_deref(), Some("second"));
        assert_eq!(recall.older("second", 6).as_deref(), Some("first"));
        assert_eq!(recall.older("first", 5).as_deref(), Some("first"));
        // Down goes forward again, and past the last the field is empty as it was.
        assert_eq!(recall.newer("first", 5).as_deref(), Some("second"));
        assert_eq!(recall.newer("second", 6).as_deref(), Some(""));
        assert_eq!(recall.newer("", 0), None, "it is the editor's again");
        // A field with words in it is not replaced, and what was brought back and then changed is written, not brought back.
        assert_eq!(recall.older("typing", 6), None);
        assert_eq!(recall.older("   ", 3).as_deref(), Some("second"), "blank is empty");
        assert_eq!(recall.older("second and more", 15), None);
        assert_eq!(recall.newer("second and more", 15), None);
        // What was sent after goes first again.
        recall.push("third", &[]);
        assert_eq!(recall.older("", 0).as_deref(), Some("third"));
    }

    #[test]
    fn escape_leaves_what_was_brought_back_as_it_is() {
        let mut recall = Recall::default();
        recall.push("one", &[]);
        recall.push("two", &[]);
        assert!(!recall.leave(""), "nothing was brought back: Escape is not the history's");
        assert_eq!(recall.older("", 0).as_deref(), Some("two"));
        assert!(recall.leave("two"));
        assert_eq!(recall.newer("two", 3), None, "it is written now, and the arrows are the editor's");
        assert_eq!(recall.older("two", 0), None);
        assert!(!recall.leave("two"), "it was left once");
    }

    #[test]
    fn a_message_of_several_lines_is_moved_in_by_the_arrows_until_the_caret_is_at_its_edge() {
        let mut recall = Recall::default();
        recall.push("old", &[]);
        recall.push("two\nlines", &[]);
        assert_eq!(recall.older("", 0).as_deref(), Some("two\nlines"));
        // The caret is at the end, on the second line: up moves it up a line, which is the editor's.
        assert_eq!(recall.older("two\nlines", 9), None);
        // On the first line it goes on to the message before; and down from the last line goes forward.
        assert_eq!(recall.older("two\nlines", 3).as_deref(), Some("old"));
        assert_eq!(recall.newer("old", 3).as_deref(), Some("two\nlines"));
        assert_eq!(recall.newer("two\nlines", 1), None, "down from the first line moves down a line");
        assert_eq!(recall.newer("two\nlines", 9).as_deref(), Some(""));
    }

    #[test]
    fn only_a_few_dozen_messages_are_kept() {
        let mut recall = Recall::default();
        for n in 0..MOST_RECALLED + 10 {
            recall.push(&format!("message {n}"), &[]);
        }
        recall.push("  \n ", &[]);
        assert_eq!(recall.said.len(), MOST_RECALLED);
        let last = format!("message {}", MOST_RECALLED + 9);
        // `said` holds messages (words and files) since b220: the words are what these lines read, as they did.
        assert_eq!(recall.said.last().map(|said| said.text.as_str()), Some(last.as_str()));
        assert_eq!(recall.said.first().map(|said| said.text.as_str()), Some("message 10"));
        assert_eq!(recall.older("", 0), Some(last));
    }

    #[test]
    fn the_caret_goes_to_the_end_of_what_was_brought_back() {
        assert_eq!(end_of(""), Position::new(0, 0));
        assert_eq!(end_of("ab"), Position::new(0, 2));
        assert_eq!(end_of("ab\ncd \u{e9}\u{1f600}"), Position::new(1, 5), "characters, not bytes");
        assert_eq!(end_of("a\n"), Position::new(1, 0));
    }

    #[test]
    fn text_that_is_added_to_a_draft_stands_apart_from_it_by_one_blank_line() {
        // Nothing is written: the text is all there is.
        assert_eq!(added("", "Review:\n"), "Review:\n");
        assert_eq!(added("  \n", "@src/a.rs "), "@src/a.rs ");
        // Words are written: a blank line, whatever the draft ends with of one.
        assert_eq!(added("why is it slow", "```\nx\n```\n"), "\n\n```\nx\n```\n");
        assert_eq!(added("why is it slow\n", "x"), "\nx");
        assert_eq!(added("why is it slow\n\n", "x"), "x");
        assert_eq!(added("why is it slow\n\n\n", "x"), "x");
        // What is written is what it is: a blank that ends it is not taken for a break, and nothing of it is touched.
        assert_eq!(added("why is it slow ", "x"), "\n\nx");
        let draft = "a\n\nb";
        assert_eq!(format!("{draft}{}", added(draft, "c")), "a\n\nb\n\nc");
    }

    #[test]
    fn a_picture_on_the_clipboard_is_found_and_words_are_left_to_the_field() {
        let bytes = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
        let png = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes.clone());
        assert_eq!(picture_on(&ClipboardItem::new_image(&png)), Some(Picture { bytes, extension: "png" }));
        assert_eq!(picture_on(&ClipboardItem::new_string("words".to_string())), None, "words are pasted as words");
        // What a page copies has the words and a picture of them: the words are what was meant.
        let both = ClipboardItem { entries: vec![ClipboardEntry::from("a caption".to_string()), ClipboardEntry::Image(png.clone())] };
        assert_eq!(picture_on(&both), None);
        let empty = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, Vec::new());
        assert_eq!(picture_on(&ClipboardItem::new_image(&empty)), None, "a picture of no bytes is nothing");
        let jpeg = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Jpeg, vec![1]);
        assert_eq!(picture_on(&ClipboardItem::new_image(&jpeg)).map(|picture| picture.extension), Some("jpg"));
        assert_eq!(picture_on(&ClipboardItem { entries: vec![] }), None);
    }

    #[test]
    fn files_copied_in_the_finder_paste_as_their_paths_and_not_as_their_names() {
        let copied = ClipboardItem {
            entries: vec![
                ClipboardEntry::ExternalPaths(ExternalPaths(vec![PathBuf::from("/Users/me/notes.txt"), PathBuf::from("/Users/me/My Folder")].into())),
                // The Finder puts the names beside them as words, which are not what the person means.
                ClipboardEntry::from("notes.txt".to_string()),
            ],
        };
        let paths = paths_on(&copied).expect("the paths");
        assert_eq!(path_words(&paths), "/Users/me/notes.txt \"/Users/me/My Folder\"", "a path with a space is in quotes");
        assert_eq!(paths_on(&ClipboardItem::new_string("words".to_string())), None, "words are pasted as words");
        assert_eq!(paths_on(&ClipboardItem { entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths::default())] }), None);
        // A picture copied in the Finder is a file there and has no bytes on the clipboard, so `picture_on` finds none. It was pasted as its path, as any file is; since
        // fix205 the field attaches it as a dropped one is (`paste_files::sort`, `window_tests/paste_picture_file.rs`), and only a file that is no picture is its path.
        assert_eq!(picture_on(&copied), None);
    }

    #[test]
    fn a_file_that_cannot_go_along_says_why_and_a_picture_is_what_an_agent_that_takes_none_refuses() {
        assert_eq!(refusal_words("a.txt", 10, false, "Pi"), None);
        assert_eq!(refusal_words("a.png", 10, true, "Pi").as_deref(), Some("Pi takes no pictures, so a.png was not attached"));
        assert_eq!(refusal_words("a.png", 10, true, "").as_deref(), Some("The agent takes no pictures, so a.png was not attached"));
        assert_eq!(refusal_words("big.mov", chat::MOST_FILE + 1, false, "Pi").as_deref(), Some("big.mov is larger than 50 MB, so it was not attached"));
        assert_eq!(refusal_words("big.mov", chat::MOST_FILE, false, "Pi"), None, "the most is allowed");
        for name in ["a.PNG", "b.jpg", "c.jpeg", "d.gif", "e.webp"] {
            assert!(is_picture(Path::new(name)), "{name}");
        }
        assert!(!is_picture(Path::new("notes.md")) && !is_picture(Path::new("png")));
    }

    #[test]
    fn every_row_of_the_offers_has_the_picture_of_its_kind() {
        use chat_offer::{Context, Hint};
        let hint = |word| Offer::Hint(Hint { word, about: "" });
        assert_eq!(offer_icon(&Offer::File("a".into())), assets::FILE);
        assert_eq!(offer_icon(&Offer::Folder("a".into())), assets::FOLDER);
        assert_eq!(offer_icon(&Offer::Context(Context::Terminal)), assets::PROMPT);
        assert_eq!(offer_icon(&Offer::Context(Context::Diff)), assets::GIT_BRANCH);
        assert_eq!(offer_icon(&Offer::Url("u".into())), assets::GLOBE);
        assert_eq!(offer_icon(&hint("folder:")), assets::FOLDER);
        assert_eq!(offer_icon(&hint("symbol:")), assets::FILE_CODE);
        assert_eq!(offer_icon(&hint("url:")), assets::GLOBE);
        assert_eq!(offer_icon(&Offer::Settings("omp")), assets::SETTINGS);
    }

    #[cfg(unix)]
    #[test]
    fn a_pasted_picture_is_kept_as_a_file_that_goes_along_like_a_dropped_one() {
        // The folder is made by the code under test, as it makes the real one; the guard takes it away, also when an assert fails.
        let scratch = crate::testkit::scratch::Scratch::new("pasted-test");
        let dir = scratch.path().to_path_buf();
        let picture = Picture { bytes: vec![0x89, b'P', b'N', b'G', 9], extension: "png" };
        let path = keep_picture(&picture, &dir).unwrap();
        assert!(path.starts_with(&dir) && path.extension().is_some_and(|extension| extension == "png"), "{path:?}");
        assert_eq!(std::fs::read(&path).unwrap(), picture.bytes);
        // The same picture is the one file, and another picture is another.
        assert_eq!(keep_picture(&picture, &dir).unwrap(), path);
        let other = Picture { bytes: vec![1, 2, 3], extension: "png" };
        assert_ne!(keep_picture(&other, &dir).unwrap(), path);
        // A file that a write that was cut short left is written again.
        std::fs::write(&path, [0x89]).unwrap();
        keep_picture(&picture, &dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), picture.bytes);
        // The folder and the file are the user's alone.
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o077, 0);
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    }

    #[test]
    fn the_files_that_go_along_with_messages_among_the_temporary_files_stay_within_a_cap() {
        // A Windows does not clear the temporary folder by itself: three hundred pasted texts of a kilobyte come here in a blink, far faster than a week of use brings
        // them, to a folder that may hold ten.
        let scratch = crate::testkit::scratch::Scratch::new("context-cap");
        let dir = scratch.path().join("cursio-context");
        let mut last = PathBuf::new();
        for at in 0..300 {
            last = keep_context_file_within(format!("{at:0>1000}").as_bytes(), "paste", "txt", &dir, 10_000).unwrap();
        }
        let sizes: Vec<u64> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().metadata().unwrap().len()).collect();
        assert!(sizes.iter().sum::<u64>() <= 10_000, "{} files of {} bytes are in a folder that may hold 10000", sizes.len(), sizes.iter().sum::<u64>());
        assert!(last.is_file(), "the file that was kept last is the one that stays");
        // The same words again are the same file, kept again as the newest.
        assert_eq!(keep_context_file_within(format!("{:0>1000}", 299).as_bytes(), "paste", "txt", &dir, 10_000).unwrap(), last);
    }

    #[test]
    fn the_parts_of_what_the_agent_said_are_told_apart_however_many_a_message_has() {
        // A message of 1,200 paragraphs, a list of 1,200 items in it, and the rows around: no two share an id, as the views keep
        // their selection by it.
        let mut parts = std::collections::HashSet::new();
        let mut items = std::collections::HashSet::new();
        for row in [0usize, 1, 2, 999, 1000, 4_000] {
            for at in 0..1_200 {
                assert!(parts.insert(part_id(row, at)), "part {at} of row {row} has the id of another");
            }
        }
        for row in [3usize, 4] {
            let list = part_id(row, 5);
            for at in 0..1_200 {
                assert!(items.insert(item_id(list, at)), "item {at} of the list at row {row} has the id of another");
            }
        }
    }

    #[test]
    fn the_row_that_a_part_was_made_in_is_read_back_from_its_id() {
        // A block of code keeps what is open of it under its row: the ids are not `row * 1000 + place` any more, and a row that is read
        // as that is another row (or none).
        for row in [0usize, 1, 2, 999, 1000, 4_000, 123_456] {
            for at in [0usize, 1, 5, 999, 1_000, 1_199, 70_000] {
                assert_eq!(row_of_part(part_id(row, at)), row, "part {at} of row {row}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_for_pictures_that_others_can_write_in_is_no_place_to_keep_one() {
        use std::os::unix::fs::PermissionsExt as _;
        // Among the temporary files, where everyone can write, another user can make the folder before the window does: a folder that
        // is not the user's alone is refused, and nothing is written in it.
        let dir = crate::testkit::scratch::fresh("pasted-open");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        let picture = Picture { bytes: vec![0x89, b'P', b'N', b'G', 7], extension: "png" };
        let kept = keep_picture(&picture, &dir);
        assert!(kept.is_err(), "kept in a folder that anyone can write in: {kept:?}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing was written there");
        // The same folder, shut to others, is a place for it.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let written = keep_picture(&picture, &dir).unwrap();
        // A symlink in place of the picture is removed and replaced with a real file rather than followed.
        let target = crate::testkit::scratch::fresh("pasted-target").join("target");
        std::fs::write(&target, b"do not clobber").unwrap();
        std::fs::remove_file(&written).unwrap();
        std::os::unix::fs::symlink(&target, &written).unwrap();
        assert_eq!(keep_picture(&picture, &dir).unwrap(), written);
        assert_eq!(std::fs::read(&target).unwrap(), b"do not clobber");
        assert!(std::fs::symlink_metadata(&written).unwrap().is_file());
    }

    #[test]
    fn the_end_of_a_turn_that_can_be_tried_again_is_measured_again_when_it_cannot_any_more() {
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
        log.apply(chat::Event::User { text: "go".into(), queued: false, files: vec![] });
        log.apply(chat::Event::Started);
        log.apply(chat::Event::Done { how: How::Failed, words: "failed".into(), secs: 1 });
        let row = log.retry().expect("it failed").row;
        let failed = signatures(&log, &slots(&log.items, &[]));
        // Said again, it is the turn that is at work, and what failed has no button: it is not the same row.
        log.apply(chat::Event::User { text: "go".into(), queued: false, files: vec![] });
        log.apply(chat::Event::Started);
        let after = signatures(&log, &slots(&log.items, &[]));
        assert_ne!(after[row], failed[row], "the button is gone from it");
        // Only the rows at the end that wait can be taken back.
        assert_eq!(waiting_at_end(&log), 0);
        log.apply(chat::Event::User { text: "one".into(), queued: true, files: vec![] });
        log.apply(chat::Event::User { text: "two".into(), queued: true, files: vec![] });
        assert_eq!(waiting_at_end(&log), 2);
        log.apply(chat::Event::Unqueued { at: 0 });
        assert_eq!(waiting_at_end(&log), 1);
    }

    #[test]
    fn what_is_asked_of_probes_is_named_by_what_it_is() {
        // The names that scripted runs click by are made of the ask and the offer.
        assert_eq!(format!("chat-ask-{}-{}", 3, 1), "chat-ask-3-1");
        assert_eq!(crate::probe::slug("Allow once", || "x".to_string()), "allow-once");
    }

    pub(super) fn tool(id: &str, title: &str, kind: &str, state: ToolState) -> Item {
        Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
    }

    pub(super) fn user(text: &str) -> Item {
        Item::User { text: text.into(), queued: false, files: Vec::new() }
    }

    pub(super) fn footer() -> Item {
        Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
    }

    pub(super) fn permission(title: &str, answered: bool) -> Item {
        Item::Ask(Box::new(Ask {
            id: 1,
            what: AskKind::Permission,
            title: title.into(),
            details: Vec::new(),
            offers: vec!["Allow".into()],
            shape: Default::default(),
            answer: answered.then(|| chat::Answer { label: Some("Allowed".into()), ok: true }),
        }))
    }

    #[test]
    fn a_turn_of_the_agent_has_a_head_only_where_one_is_wanted_and_is_set_apart_from_the_turn_before() {
        let items = vec![user("a"), tool("1", "Read", "read", ToolState::Done), Item::Said("x".into()), Item::Said("y".into()), footer(), user("b"), Item::Said("z".into()), footer()];
        let slots_of = |heads: &[usize]| slots(&items, heads);
        let heads_in = |slots: &[Slot]| (0..items.len()).filter(|&at| slots[at].head).collect::<Vec<usize>>();
        assert_eq!(heads_in(&slots_of(&[])), Vec::<usize>::new(), "the agent of a conversation that began here has no head: it is in the field");
        assert_eq!(heads_in(&slots_of(&[0])), vec![1], "a conversation that was taken up again has one on its first turn, and no other");
        assert_eq!(heads_in(&slots_of(&[5])), vec![6], "an agent that became another has one on its first turn after that");
        let slots = slots_of(&[]);
        assert_eq!(slots[0].gap, 0.0, "the first row has nothing above it");
        // Cursor's numbers (fix7_thread_look): a step is the same 14 wherever it is, and the end of a turn has nothing above it (the strip of
        // the answer is the room between).
        assert_eq!(slots[1].gap, STEP, "the first row of the agent is a step from what was said to it");
        assert_eq!(slots[2].gap, STEP, "what it says after its work is a step of its own");
        assert_eq!(slots[4].gap, 0.0, "the end of a turn is close to what it ends");
        // DELETED (rule 8, a pin of look, b4720): `slots[5].gap == STRIP_GAP`, the room of a copy line above the user's message that begins a new turn; the line of an older answer hangs
        // over the step now and asks for no room, so the message is a step from the row before it like every row (`strip_over.rs` holds which answers hang their line).
        assert_eq!(slots[1].turn, 1);
        assert_eq!(slots[6].turn, 6, "the rows of a turn have the row that began it in common");
    }

    // Cursor's way (fix7_thread_look): every step is 14 points, calls are 4 apart (a row of a call is 22 high, so 26 from top to top), a note
    // is 6 from what is round it, and the end of a turn has nothing above it.
    #[test]
    fn the_room_between_rows_is_cursors_numbers() {
        use Kind::*;
        assert_eq!(gap_above(None, User, false), 0.0, "nothing is above the first row");
        assert_eq!(gap_above(Some(Voice), User, false), 14.0, "the user's message has 14 over it (it was 24)");
        assert_eq!(gap_above(Some(End), User, false), 14.0);
        assert_eq!(gap_above(Some(User), Work, true), 14.0, "and 14 under it (it was 16)");
        assert_eq!(gap_above(Some(User), Voice, true), 14.0);
        assert_eq!(gap_above(Some(End), Work, true), 14.0, "the first row of a turn after another is a step");
        assert_eq!(gap_above(Some(Work), Work, false), 4.0, "calls are 4 apart");
        assert_eq!(gap_above(Some(Work), Voice, false), 14.0, "the answer is 14 under the last call (it was 12)");
        assert_eq!(gap_above(Some(Voice), Work, false), 14.0);
        assert_eq!(gap_above(Some(Voice), Card, false), 14.0);
        assert_eq!(gap_above(Some(Voice), End, false), 0.0, "the end of a turn has nothing above it");
        assert_eq!(gap_above(Some(Work), End, false), 0.0);
        assert_eq!(gap_above(Some(Voice), Note, false), 6.0, "a note is near what is round it");
        assert_eq!(gap_above(Some(Note), Voice, false), 6.0);
        assert_eq!((STEP, NOTE), (14.0, 6.0));
    }

    #[test]
    fn the_work_of_a_turn_is_one_line_that_is_shut_when_the_turn_is_over_and_the_agent_said_something_after_it() {
        let done = |at: usize| tool(&at.to_string(), "Read", "read", ToolState::Done);
        // Thoughts and tools are the work, as many as there are in a row, and what the agent says is not.
        let items = vec![user("a"), Item::Thought("hm".into()), done(1), done(2), Item::Said("x".into()), footer()];
        let slots = slots(&items, &[]);
        assert_eq!(slots[1].shown, Shown::Run(3));
        assert!(slots[2..=3].iter().all(|slot| slot.shown == Shown::Inside(1)));
        assert_eq!(slots[3].gap, S1, "the rows in a run are a tight list");
        assert!(slots[1..=3].iter().all(|slot| slot.shut), "the turn is over and there is an answer");
        assert_eq!(slots[1].worked, Some(1), "the only work of the turn is told by how long the turn took");
        assert_eq!(slots[4].shown, Shown::Plain);
        assert_eq!(slots[4].gap, STEP, "what is said after a run is as far from it as from any work");
        assert!(slots[1].gap > 0.0 && slots[1].turn == 1);
        // Cursor's way (fix7_thread_look): a single tool is its row and no line (`Ran 1 command` over the one row that says it was a fold of one).
        let one = super::slots(&[user("a"), done(1), Item::Said("x".into()), footer()], &[]);
        assert_eq!((one[1].shown, one[1].shut, one[1].worked), (Shown::Plain, false, None));
        // While the turn goes on it is open, and says what it did.
        let going = super::slots(&[user("a"), done(1), done(2), Item::Said("x".into())], &[]);
        assert!(going[1..=2].iter().all(|slot| !slot.shut) && going[1].worked.is_none(), "{going:?}");
        // When the work is all there is of the turn, it is open: there is nothing under it to read instead.
        let bare = super::slots(&[user("a"), done(1), done(2), footer()], &[]);
        assert!(bare[1..=2].iter().all(|slot| !slot.shut), "{bare:?}");
        assert_eq!(bare[1].worked, Some(1));
        // What the agent said while it worked goes into the line once the turn is over, and only the answer, the last it said, stays out.
        let split = super::slots(&[user("a"), done(1), Item::Said("one".into()), done(2), Item::Said("two".into()), footer()], &[]);
        assert_eq!((split[1].shown, split[2].shown, split[3].shown, split[4].shown), (Shown::Run(3), Shown::Inside(1), Shown::Inside(1), Shown::Plain));
        assert!(split[1..=3].iter().all(|slot| slot.shut), "the turn is over and there is an answer");
        assert_eq!(split[1].worked, Some(1), "the work is one line, so it says how long the turn took");
        // While the turn goes on, what is said between the work is read where it is: a line of work for each stretch, none of them says
        // how long the turn was, and none is shut.
        let live = super::slots(&[user("a"), done(1), Item::Said("one".into()), done(2), Item::Said("two".into())], &[]);
        // (each stretch is one call here, so each is a row of its own: Cursor's way, fix7_thread_look)
        assert_eq!((live[1].shown, live[2].shown, live[3].shown), (Shown::Plain, Shown::Plain, Shown::Plain));
        assert!(live.iter().all(|slot| !slot.shut && slot.worked.is_none()));
        // A note, a plan or a question between the words and the work keeps them apart: the words are read where they are.
        let apart = super::slots(&[user("a"), done(1), Item::Said("one".into()), Item::Note { text: "n".into(), bad: false }, done(2), Item::Said("two".into()), footer()], &[]);
        assert_eq!((apart[1].shown, apart[2].shown, apart[4].shown), (Shown::Plain, Shown::Plain, Shown::Plain));
        // A turn is the user's message to the next one: the work of another turn is not of this.
        let two = super::slots(&[user("a"), done(1), done(2), Item::Said("x".into()), footer(), user("b"), done(3), done(4)], &[]);
        assert!(two[1].shut && !two[6].shut);
    }

    #[test]
    fn a_tool_that_a_question_stands_for_is_not_in_a_run() {
        let done = |at: usize| tool(&at.to_string(), "Read", "read", ToolState::Done);
        // While a permission is unanswered, the docked card stands for its empty tool; once allowed, the tool row stands in its place inside
        // the one run of work and the permission row is hidden.
        let waiting = vec![user("a"), done(1), done(2), tool("w", "Edit a.rs", "edit", ToolState::Done), permission("Edit a.rs", false), done(3)];
        let slots = super::slots(&waiting, &[]);
        assert_eq!(slots[3].shown, Shown::Hidden);
        assert_eq!(slots[1].shown, Shown::Run(2), "the run is what comes before the waiting permission");
        // Cursor's way (fix7_thread_look): what comes after it is another stretch of work, and being one call it is a row and no fold.
        assert_eq!(slots[5].shown, Shown::Plain, "and what comes after it is another");

        let allowed = vec![user("a"), done(1), done(2), tool("w", "Edit a.rs", "edit", ToolState::Done), permission("Edit a.rs", true), done(3)];
        let slots = super::slots(&allowed, &[]);
        assert_eq!(slots[1].shown, Shown::Run(5), "an allowed permission does not split the run");
        assert_eq!(slots[3].shown, Shown::Inside(1), "the tool row stays inside the run");
        assert_eq!(slots[4].shown, Shown::Hidden, "the allowed permission has no row of its own");
        assert_eq!(slots[5].shown, Shown::Inside(1), "what follows stays in the same run");

        // A tool that printed something keeps its row beside the question.
        let mut printed = tool("w", "Edit a.rs", "edit", ToolState::Done);
        if let Item::Tool(tool) = &mut printed {
            tool.details.push(Detail::Output("ok".into()));
        }
        // (a call that is the one of its stretch is a row of its own: Cursor's way, fix7_thread_look)
        assert_eq!(super::slots(&[printed, permission("Edit a.rs", true)], &[])[0].shown, Shown::Plain);
        // The question of another tool is not for it.
        let slots = super::slots(&[tool("w", "Edit a.rs", "edit", ToolState::Done), permission("Edit b.rs", false)], &[]);
        assert_eq!(slots[0].shown, Shown::Plain);
    }

    #[test]
    fn a_row_that_is_set_otherwise_is_not_the_same_row() {
        let (a, b) = (vec![user("a"), Item::Said("x".into())], vec![Item::Said("x".into())]);
        let signature_of = |items: Vec<Item>, heads: &[usize]| {
            let log = chat::ChatLog { items: items.into(), ..Default::default() };
            let slots = slots(&log.items, heads);
            *signatures(&log, &slots).last().unwrap()
        };
        assert_ne!(signature_of(a.clone(), &[]), signature_of(b, &[]), "the same words after something said are measured again");
        assert_ne!(signature_of(a.clone(), &[]), signature_of(a, &[0]), "the same words with a head over them are measured again");
    }

    #[test]
    fn how_freely_the_agent_acts_is_told_by_the_words_of_its_mode() {
        for (value, name, risk) in [
            ("bypassPermissions", "Bypass Permissions", Risk::Free),
            ("full-access", "Full Access", Risk::Free),
            ("dangerously-skip-permissions", "", Risk::Free),
            ("acceptEdits", "Accept Edits", Risk::Edits),
            ("workspace-write", "Workspace Write", Risk::Edits),
            ("auto", "Auto", Risk::Edits),
            ("plan", "Plan Mode", Risk::Careful),
            ("default", "Default", Risk::Careful),
            ("read-only", "Read Only", Risk::Careful),
            ("something-new", "Something new", Risk::Careful),
            ("", "", Risk::Careful),
        ] {
            assert_eq!(risk_of(value, name), risk, "{value} / {name}");
        }
        // Words that merely contain the letters of one are not it.
        assert_eq!(risk_of("author", "Author"), Risk::Careful);
    }

    /// b190: Claude's own mode `dontAsk` is worded by the agent itself as "Don't prompt for permissions, deny if not pre-approved" (the fixture
    /// `claude_code` of `chat_options.rs`): it never asks and DENIES what no rule allowed, so it is the careful end of the ladder (the one that
    /// `vendors/power.rs` reads as Safe) and not the mode that does what it likes. Its own name had put it among the Free words (`dont ask`),
    /// with the warning colour and the shield on the chip of the mode that can do the least. A mode that does run everything is still Free by
    /// the words that say that (`bypass`, `full access`, `yolo`), and no mode that an agent words as denying is ever Free.
    #[test]
    fn claudes_dont_ask_mode_denies_what_is_not_pre_approved_so_it_is_the_careful_end_and_the_modes_that_run_everything_stay_free() {
        use crate::testkit::chat_options::fixtures;
        let modes_of = |said: &serde_json::Value| {
            fixtures::learned(said).into_iter().find(|setting| setting.category == "mode" || setting.id == "mode").map(|setting| setting.choices).unwrap_or_default()
        };
        let claude = modes_of(&fixtures::claude_code());
        let dont_ask = claude.iter().find(|choice| choice.value == "dontAsk").expect("Claude Code has a mode `dontAsk`");
        assert_eq!((dont_ask.name.as_str(), dont_ask.note.as_str()), ("Don't Ask", "Don't prompt for permissions, deny if not pre-approved"));
        assert_eq!(risk_of(&dont_ask.value, &dont_ask.name), Risk::Careful, "it denies what is not pre-approved");
        assert_eq!(risk_of(&dont_ask.value, ""), Risk::Careful, "by its value alone as well");
        assert_eq!(mode_lead(&dont_ask.value, &dont_ask.name), ModeLead::Nothing, "no shield on the chip of the mode that can do the least");
        assert_ne!(mode_tone_of(&dont_ask.value, &dont_ask.name), ModeTone::Free, "and no colour of a warning");
        assert_eq!(mode_dot(&dont_ask.value, &dont_ask.name, Theme::new(Appearance::Dark)).a, 0.0, "nor a warning dot before it in the menu");
        // Its neighbours in the same menu are as they were.
        let risk_in_menu = |value: &str| {
            let choice = claude.iter().find(|choice| choice.value == value).unwrap_or_else(|| panic!("Claude Code has a mode `{value}`"));
            risk_of(&choice.value, &choice.name)
        };
        assert_eq!(
            ["default", "acceptEdits", "plan", "dontAsk", "bypassPermissions"].map(risk_in_menu),
            [Risk::Careful, Risk::Edits, Risk::Careful, Risk::Careful, Risk::Free]
        );
        // The modes that do run everything are Free by the words that say that, whichever agent has them.
        for (who, said, value) in [
            ("Claude Code", fixtures::claude_code(), "bypassPermissions"),
            ("Codex", fixtures::codex(), "full-access"),
            ("Codex", fixtures::codex_new(), "agent-full-access"),
            ("Gemini", fixtures::gemini(), "yolo"),
        ] {
            let modes = modes_of(&said);
            let choice = modes.iter().find(|choice| choice.value == value).unwrap_or_else(|| panic!("{who} has a mode `{value}`"));
            assert_eq!(risk_of(&choice.value, &choice.name), Risk::Free, "{who} / {value}: {}", choice.note);
        }
        // And no mode that an agent words as one that denies is ever the one that does what it likes.
        let mut denying = 0;
        for (who, said) in [
            ("omp", fixtures::omp_reasoning()),
            ("Claude Code", fixtures::claude_code()),
            ("Codex", fixtures::codex()),
            ("Codex", fixtures::codex_new()),
            ("Cursor", fixtures::cursor_select()),
            ("OpenCode", fixtures::opencode()),
            ("dsh", fixtures::dsh()),
            ("Gemini", fixtures::gemini()),
        ] {
            for choice in modes_of(&said) {
                if choice.note.to_lowercase().contains("deny") {
                    denying += 1;
                    assert_ne!(risk_of(&choice.value, &choice.name), Risk::Free, "{who} / {}: {}", choice.value, choice.note);
                }
            }
        }
        assert_eq!(denying, 1, "the one mode of the fixtures that is worded as denying is Claude's `dontAsk`: a new one is a row to look at");
    }

    pub(super) fn model_setting(current: &str, name: &str) -> chat::Setting {
        let choice = |value: &str, name: &str| chat::Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() };
        chat::Setting {
            id: "model".to_string(),
            name: "Model".to_string(),
            category: "model".to_string(),
            current: current.to_string(),
            choices: vec![choice("other", "Another one"), choice(current, name)],
            note: String::new(),
        }
    }

    /// Whose mark the chip of the model wears, as `chat_options::footer` says it.
    pub(super) fn model_mark(who: &str, model: &chat::Setting) -> String {
        chat_options::footer(who, std::slice::from_ref(model)).model.expect("a model").mark
    }

    #[test]
    fn the_chip_of_the_model_wears_the_mark_of_the_model_and_the_agents_where_the_model_has_none() {
        // The model has a mark of its own, whichever agent runs it, whether it is its name or its value that says so.
        assert_eq!(model_mark("Claude Code", &model_setting("deepseek-official", "deepseek-official")), "deepseek-official");
        assert_eq!(model_mark("OpenCode", &model_setting("anthropic/claude-sonnet-4", "Claude Sonnet 4")), "Claude Sonnet 4");
        assert_eq!(model_mark("omp", &model_setting("deepseek-chat", "Chat")), "deepseek-chat");
        assert_eq!(model_mark("Claude Code", &model_setting("m1", "Gemini 2.5 Pro")), "Gemini 2.5 Pro");
        // A model that has none is the agent's: the name that Claude Code gives its own, or one that nothing knows.
        for (value, name) in [("default", "Default (recommended)"), ("opus", "Opus"), ("m1", "Model One"), ("", "")] {
            assert_eq!(model_mark("Claude Code", &model_setting(value, name)), "Claude Code", "{value} / {name}");
        }
        // So the face of the chip is the model's logo for a model that has one, and for the others the agent's.
        assert_eq!(crate::mark::auto_logo(&model_mark("Claude Code", &model_setting("deepseek-official", "deepseek-official"))), Some("cursio/logo-deepseek.svg"));
        assert_eq!(crate::mark::auto_logo(&model_mark("Claude Code", &model_setting("opus", "Opus"))), Some("cursio/logo-claude.svg"));
    }

    #[test]
    fn the_chip_of_the_model_says_how_much_it_thinks_in_the_words_of_the_agent_and_nothing_where_there_is_no_level_to_choose() {
        use crate::testkit::chat_options::fixtures;
        let level = |who: &str, said: &serde_json::Value| level_words(&chat_options::footer(who, &fixtures::learned(said)).model.expect("a chip of the model"));
        // The agent's own word for the level, with a capital.
        assert_eq!(level("omp", &fixtures::omp_reasoning()).as_deref(), Some("High"));
        assert_eq!(level("Codex", &fixtures::codex()).as_deref(), Some("Medium"));
        assert_eq!(level("Cursor", &fixtures::cursor_select()).as_deref(), Some("High"));
        assert_eq!(level("Pi", &fixtures::pi()).as_deref(), Some("Medium"));
        // Where what the agent does is its default, there is nothing to say.
        for (who, said) in [("Claude", fixtures::claude_code()), ("OpenCode", fixtures::opencode()), ("dsh", fixtures::dsh())] {
            assert_eq!(level(who, &said), None, "{who}");
        }
        // A level that was chosen is said: Claude's `Low` is one.
        let mut low = fixtures::learned(&fixtures::claude_code());
        low.iter_mut().find(|setting| setting.id == "effort").expect("Claude Code has an effort").current = "low".into();
        assert_eq!(level_words(&chat_options::footer("Claude", &low).model.expect("a chip of the model")).as_deref(), Some("Low"));
        // omp's model that is marked as one that does not reason has an Off and an Auto, and its chip does not say `Thinking off` of it.
        assert_eq!(level("omp", &fixtures::omp_non_reasoning()), None);
        // A switch is on or it is off, and says so.
        assert_eq!(level("Cursor", &fixtures::cursor_boolean()).as_deref(), Some("Thinking on"));
    }

    #[test]
    fn the_field_says_what_can_be_asked_for_in_it_and_nothing_that_cannot() {
        // A `Wide` Thread (420 points and over) says what it always said; the narrow ones say less (`narrow_rules`, build158).
        let wide = crate::chat_ui::narrow::Class::Wide;
        assert_eq!(hint_words(true, true, wide), "Ask anything, @ for files, / for commands");
        assert_eq!(hint_words(false, true, wide), "Ask anything, @ for files");
        assert_eq!(hint_words(true, false, wide), "Ask anything, / for commands");
        assert_eq!(hint_words(false, false, wide), "Ask anything");
        assert_eq!(short("a long name of a model", 10), "a long na\u{2026}");
        assert_eq!(short("short", 10), "short");
    }

    pub(super) fn edit(id: &str, lines: Vec<Detail>) -> Item {
        Item::Tool(Tool { id: id.into(), title: "Edit".into(), kind: "edit".into(), state: ToolState::Done, details: lines, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
    }

    #[test]
    fn what_a_turn_changed_is_the_files_of_its_tools_with_the_lines_of_all_the_changes_to_each() {
        let a = vec![Detail::File("src/a.rs".into()), Detail::Same("x".into()), Detail::Removed("old".into()), Detail::Added("new".into()), Detail::Added("newer".into())];
        let b = vec![Detail::File("b.rs".into()), Detail::Added("1".into()), Detail::More(40)];
        let again = vec![Detail::File("src/a.rs".into()), Detail::Removed("newer".into())];
        let items = vec![
            user("before"),
            edit("0", vec![Detail::File("old.rs".into()), Detail::Added("not of this turn".into())]),
            footer(),
            user("a"),
            edit("1", a),
            tool("2", "Read", "read", ToolState::Done),
            edit("3", b),
            edit("4", again),
            Item::Said("done".into()),
            footer(),
        ];
        let files = turn_edits(&items, 9, "");
        assert_eq!(files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["src/a.rs", "b.rs"], "in the order they were first changed, once each");
        assert_eq!((files[0].added, files[0].removed), (2, 2), "the lines of both changes of the file");
        assert_eq!((files[1].added, files[1].removed), (1, 0));
        assert!(files[0].lines.contains(&Detail::Removed("newer".into())) && files[1].lines.contains(&Detail::More(40)));
        let (added, removed) = files.iter().fold((0, 0), |(added, removed), file| (added + file.added, removed + file.removed));
        assert_eq!((added, removed), (3, 2), "the card says the sum");
        assert_eq!(turn_edits(&items, 2, "").len(), 1, "the turn before is its own");
        assert!(turn_edits(&[user("a"), tool("1", "Run", "execute", ToolState::Done), footer()], 2, "").is_empty(), "a turn that changed nothing has no card");
    }

    #[test]
    fn the_signature_of_the_end_of_a_turn_has_what_the_turn_changed_in_it() {
        let ends = |items: Vec<Item>| {
            let log = chat::ChatLog { items: items.into(), ..Default::default() };
            let slots = slots(&log.items, &[]);
            *signatures(&log, &slots).last().unwrap()
        };
        let plain = ends(vec![user("a"), footer()]);
        let edited = ends(vec![user("a"), edit("1", vec![Detail::File("a.rs".into()), Detail::Added("x".into())]), footer()]);
        assert_ne!(plain, edited, "the row that ends a turn that changed files has a card, and is measured again");
    }

    /// `slots` as it was made before it was linear: for each run, a look over the rest of the turn for what follows it, and a count
    /// of the runs of its turn. It is the oracle of the test of the one that is.
    pub(super) fn slots_the_old_way(items: &[Item], heads: &[usize]) -> Vec<Slot> {
        let count = items.len();
        let mut shown = vec![Shown::Plain; count];
        let mut shut = vec![false; count];
        let mut worked = vec![None; count];
        let mut turns = vec![0usize; count];
        let mut began = 0;
        for (at, item) in items.iter().enumerate() {
            turns[at] = began;
            if matches!(item, Item::User { queued: false, .. }) {
                began = at + 1;
            }
        }
        // What the agent said while it worked in a turn that is over, which the fold takes in (`turn::folded_narration`), found with a
        // look over the rest of the turn from each thing it said: the turn ends in a footer, and the first thing after it that is not
        // more of its words is work.
        let pairs = govern::PermissionPairs::of_told(items, 0);
        let narration: Vec<bool> = (0..count)
            .map(|at| {
                if !matches!(items[at], Item::Said(_)) {
                    return false;
                }
                let next = items[at + 1..]
                    .iter()
                    .enumerate()
                    .position(|(off, item)| !matches!(item, Item::Said(_)) && !pairs.permission_hidden(items, at + 1 + off))
                    .map(|place| at + 1 + place);
                let over = items[at + 1..].iter().find_map(|item| match item {
                    Item::Footer { .. } => Some(true),
                    Item::User { queued: false, .. } => Some(false),
                    _ => None,
                });
                over == Some(true) && next.is_some_and(|next| works_with(items, next, &pairs))
            })
            .collect();
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut at = 0;
        while at < count {
            if pairs.tool_hidden(items, at) || pairs.permission_hidden(items, at) || waits(items, at) || parked(items, at) {
                shown[at] = Shown::Hidden;
            }
            let mut end = at;
            while works_with(items, end, &pairs)
                || narration.get(end).copied().unwrap_or(false)
                || (end > at && pairs.permission_hidden(items, end))
            {
                if pairs.permission_hidden(items, end) {
                    shown[end] = Shown::Hidden;
                }
                end += 1;
            }
            let mut run_end = end;
            while run_end > at && pairs.permission_hidden(items, run_end - 1) {
                run_end -= 1;
            }
            if run_end > at {
                runs.push((at, run_end));
            }
            at = end.max(at + 1);
        }
        for &(first, end) in &runs {
            let (mut said, mut over) = (false, None);
            for item in &items[end..] {
                match item {
                    Item::Said(_) => said = true,
                    Item::Footer { secs, .. } => {
                        over = Some(*secs);
                        break;
                    }
                    Item::User { queued: false, .. } => break,
                    _ => {}
                }
            }
            let alone = runs.iter().filter(|(other, _)| turns[*other] == turns[first]).count() == 1;
            // A run of one call alone is no fold: its row stands as it is (Cursor's way, fix7_thread_look). MENDED to the new fact (b2494, his A987a): a thought beside the
            // call used to be let through too, and left two rows for one; a thought with ONE call is a group line (`Ran 1 command`) now, and only a lone call is a row.
            let rows: Vec<&Item> = (first..end).filter(|&at| shown[at] != Shown::Hidden).map(|at| &items[at]).collect();
            let calls = rows.iter().filter(|item| matches!(item, Item::Tool(_))).count();
            if calls == 1 && rows.len() == 1 {
                continue;
            }
            shown[first] = Shown::Run(end - first);
            for item in &mut shown[first + 1..end] {
                if *item != Shown::Hidden {
                    *item = Shown::Inside(first);
                }
            }
            shut[first..end].fill(over.is_some() && said);
            worked[first] = over.filter(|_| alone);
        }
        let mut before: Option<Kind> = None;
        let mut wanted = heads.iter().copied().peekable();
        let mut slots = Vec::with_capacity(count);
        for (at, (item, shown)) in items.iter().zip(shown).enumerate() {
            slots.push(match shown {
                Shown::Hidden => Slot { shown, turn: turns[at], ..Slot::ALONE },
                Shown::Inside(_) => Slot { gap: S1, shown, shut: shut[at], turn: turns[at], ..Slot::ALONE },
                _ => {
                    let kind = kind_of(item);
                    let starts = matches!(kind, Kind::Voice | Kind::Work | Kind::Card) && matches!(before, None | Some(Kind::User | Kind::End));
                    let mut head = false;
                    while starts && wanted.next_if(|from| *from <= at).is_some() {
                        head = true;
                    }
                    let gap = gap_above(before, kind, starts);
                    before = Some(kind);
                    Slot { gap, head, shown, shut: shut[at], worked: worked[at], turn: turns[at], fresh: false, fold: chat::Fold::Plain, over: false }
                }
            });
        }
        // Which answers have their copy line over their edge is a fact that came after this way of setting the rows: it is made by the
        // one function there is for it, so that these tests go on holding the rest of the slots to what they were.
        mark_strips_over(items, 0, &mut slots, 0);
        slots
    }

    /// `signatures` as it was made before the card of a turn was counted without copying its lines: through `turn_edits`.
    /// A thought's signature has no bit for the active thought any more (`build120_thread_calm`, t1: a thought is one line before and after it
    /// ends, nothing of it folds, so a row that stops being the active one has the height it had): this way never had to make one.
    pub(super) fn signatures_the_old_way(log: &chat::ChatLog, slots: &[Slot]) -> Vec<u64> {
        let again = log.retry().map(|retry| retry.row);
        let tree = chat_tools::Tree::of(&log.items);
        let last_plan = log.plan_at_work();
        log.items
            .iter()
            .enumerate()
            .map(|(at, item)| {
                let mut hasher = DefaultHasher::new();
                signature(item).hash(&mut hasher);
                slots.get(at).map(|slot| (slot.head, slot.gap.to_bits(), slot.shown, slot.shut, slot.worked, slot.fresh, slot.fold, slot.over)).hash(&mut hasher);
                if matches!(item, Item::Footer { .. }) {
                    turn_edits(&log.items, at, &log.cwd).iter().map(|file| (&file.path, file.added, file.removed)).collect::<Vec<_>>().hash(&mut hasher);
                    // The background tasks that the turn saw through, counted back from its end to the message that began it.
                    let mut finished = 0usize;
                    for earlier in log.items[..at].iter().rev() {
                        match earlier {
                            Item::User { queued: false, .. } => break,
                            Item::Tool(tool) if chat_tools::starts_child(tool) && tool.state == ToolState::Done => finished += 1,
                            _ => {}
                        }
                    }
                    finished.hash(&mut hasher);
                    // Mended to a NEW fact (fix193 t5, b820): the one line of a turn that the agent ended with nothing said is part of the row that ends
                    // the turn, so `signature_at` hashes its words and this way does too (a turn that said something has no line, and hashes none).
                    crate::chat_ui::turn::empty_turn_words(log, at).hash(&mut hasher);
                }
                (again == Some(at)).hash(&mut hasher);
                if matches!(item, Item::Plan(_)) {
                    (last_plan == Some(at)).hash(&mut hasher);
                }
                if let Item::Tool(tool) = item {
                    if chat_tools::starts_child(tool) {
                        tree.signature(&log.items, at).hash(&mut hasher);
                    }
                    (tree.state(&log.items, at) as u8).hash(&mut hasher);
                }
                hasher.finish()
            })
            .collect()
    }

    /// A day of an agent's work as one conversation: a turn for each number of `units`, each unit a run of work (an edit and a
    /// thought) and the words that follow it, a note now and then, a message that waits for its turn in the second turn; every turn but
    /// the last has its end.
    pub(super) fn a_day_of_work(units: &[usize]) -> Vec<Item> {
        let mut items = Vec::new();
        let mut id = 0;
        for (turn, &count) in units.iter().enumerate() {
            items.push(user("a task"));
            for unit in 0..count {
                id += 1;
                let lines = vec![
                    Detail::File(format!("src/file{}.rs", id % 40)),
                    Detail::Same("x".into()),
                    Detail::Removed("old".into()),
                    Detail::Added("new".into()),
                    Detail::Added("newer".into()),
                    Detail::Skip(3),
                    Detail::Added("more".into()),
                    Detail::More(2),
                ];
                items.push(edit(&id.to_string(), lines));
                items.push(Item::Thought("thinking".into()));
                items.push(Item::Said(format!("step {unit}")));
                if unit % 3 == 0 {
                    items.push(Item::Note { text: "a note".into(), bad: false });
                }
                if turn == 1 && unit == count / 2 {
                    items.push(Item::User { text: "and then".into(), queued: true, files: Vec::new() });
                }
            }
            if turn + 1 < units.len() {
                items.push(Item::Footer { how: How::Fine, words: "done".into(), secs: 10 + turn as u64 });
            }
        }
        items
    }

    #[test]
    fn the_slots_and_the_signatures_of_a_long_conversation_are_what_the_slow_way_made_and_take_no_time() {
        // A day of work, 3,000 runs in five turns (one of them is over and has a single run, the last is going on): the same slots
        // as before.
        let day = a_day_of_work(&[2000, 700, 300, 1, 1]);
        assert!(day.len() > 10_000, "{} rows", day.len());
        for heads in [vec![], vec![0], vec![0, 7, 9000]] {
            assert_eq!(slots(&day, &heads), slots_the_old_way(&day, &heads), "heads {heads:?}");
        }
        // What the card of a turn is told by is what `turn_edits` makes of the turn, less its lines.
        let counted_as_copied = |items: &[Item]| {
            let mut ends = 0;
            for (at, item) in items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Footer { .. })) {
                let copied = turn_edits(items, at, "");
                let copied: Vec<_> = copied.iter().map(|file| (file.path.as_str(), file.added, file.removed)).collect();
                assert_eq!(turn_counts(items, at, ""), copied, "the card of the turn that ends at row {at} ({item:?})");
                ends += 1;
            }
            assert!(ends > 0);
        };
        counted_as_copied(&day);
        let log = chat::ChatLog { items: day.into(), ..Default::default() };
        let all = slots(&log.items, &[0]);
        // (a turn of one run of one call has no line to say how long it took: Cursor's way, fix7_thread_look; the zoo below has such a run)
        assert!(all.iter().any(|slot| slot.shut), "the log has what the test is of");
        assert_eq!(signatures(&log, &all), signatures_the_old_way(&log, &all), "a row is measured again when it was, and not else");
        // The little ones that have all the kinds of rows: a question that stands for a tool, a message that waits, a plan, a note, a
        // turn that is one run, and one that is going on; the first rows of it, all the way to its end.
        let zoo = vec![
            user("first"),
            Item::Thought("hmm".into()),
            tool("1", "Read", "read", ToolState::Done),
            tool("2", "Edit", "edit", ToolState::Done),
            permission("Edit", false),
            Item::Said("words".into()),
            edit("3", vec![Detail::File("a.rs".into()), Detail::Added("x".into())]),
            edit(
                "7",
                vec![
                    Detail::Added("before any file".into()),
                    Detail::File("b.rs".into()),
                    Detail::Added("y".into()),
                    Detail::Removed("z".into()),
                    Detail::File("a.rs".into()),
                    Detail::Added("w".into()),
                    Detail::Same("s".into()),
                    Detail::File("b.rs".into()),
                    Detail::Removed("v".into()),
                    Detail::More(4),
                ],
            ),
            Item::User { text: "queued".into(), queued: true, files: Vec::new() },
            Item::Plan(Vec::new()),
            Item::Note { text: "n".into(), bad: true },
            footer(),
            user("second"),
            tool("4", "Run", "execute", ToolState::Running),
            Item::Said("again".into()),
            tool("5", "Run", "execute", ToolState::Done),
            footer(),
            user("third"),
            Item::Thought("alone in its turn".into()),
            footer(),
            user("fourth"),
            tool("6", "Run", "execute", ToolState::Running),
        ];
        counted_as_copied(&zoo);
        assert!(slots(&zoo, &[]).iter().any(|slot| slot.worked.is_some()), "the zoo has a run that says how long its turn took");
        for end in 0..=zoo.len() {
            for heads in [vec![], vec![0, 11]] {
                assert_eq!(slots(&zoo[..end], &heads), slots_the_old_way(&zoo[..end], &heads), "the first {end} rows, heads {heads:?}");
            }
        }
        // Ten times as much, in one turn, as a long day of an agent's streaming is: what `sync` does at each piece of it is bounded.
        let huge = chat::ChatLog { items: a_day_of_work(&[30_000, 1]).into(), ..Default::default() };
        assert!(huge.items.len() > 100_000);
        // Compare the linear `slots` + `signatures` pass over all 100,000+ items against the same pass over a 5,000-item prefix
        // (1/20th of the items) across three paired runs. A linear pass scales by ~20x regardless of opt-level, whereas the old
        // quadratic rescan of 30,000 runs scales by ~400x. Both are read on the thread's own CPU clock and not on the wall's: with
        // more to run than cores the short pass fits in one slice of the scheduler and the long one is cut into many, and the wall
        // times read 147x for the linear pass (546 ms for 100,008 rows, at a load of 20 on ten cores).
        let prefix_len = huge.items.len() / 20;
        let small = chat::ChatLog { items: huge.items[..prefix_len].to_vec().into(), ..Default::default() };
        let mut best_ratio = f64::INFINITY;
        let mut last_took = Duration::ZERO;
        let mut told = Vec::new();
        for _ in 0..3 {
            let small_began = thread_cpu_time();
            let small_slotted = slots(&small.items, &[0]);
            let small_told = signatures(&small, &small_slotted);
            let small_took = thread_cpu_time().saturating_sub(small_began).max(Duration::from_nanos(1));
            assert_eq!(small_told.len(), small.items.len());

            let began = thread_cpu_time();
            let slotted = slots(&huge.items, &[0]);
            told = signatures(&huge, &slotted);
            last_took = thread_cpu_time().saturating_sub(began);
            best_ratio = best_ratio.min(last_took.as_secs_f64() / small_took.as_secs_f64());
        }
        eprintln!(
            "slots and signatures of {} rows with 30,000 runs: {last_took:?} (best 20x scaling ratio: {best_ratio:.1}x)",
            huge.items.len()
        );
        assert_eq!(told.len(), huge.items.len());
        assert!(
            best_ratio < 90.0,
            "20x more rows scaled by {best_ratio:.1}x ({last_took:?} for {} rows): expected linear (~20x), not quadratic (~400x)",
            huge.items.len()
        );
    }

    #[test]
    fn how_long_the_agent_worked_and_when_it_said_so_are_told_in_few_words() {
        assert_eq!(worked_words(0), "Worked for 1s");
        assert_eq!(worked_words(45), "Worked for 45s");
        assert_eq!(worked_words(394), "Worked for 6m 34s");
        assert_eq!(worked_words(600), "Worked for 10m");
        assert_eq!(worked_words(3_600), "Worked for 1h");
        assert_eq!(worked_words(3_725), "Worked for 1h 2m");
        let at = UNIX_EPOCH + Duration::from_secs(14 * 3600 + 53 * 60 + 12);
        // Mended to the new fact (fix320): `clock_words` is also told what moment it is now, and a moment of today is still the clock alone, so
        // each of these is said at the very moment it is said of; the days of an earlier moment are pinned in `when/tests.rs`.
        assert_eq!(clock_words(at, at, &|_| 0), "14:53");
        assert_eq!(clock_words(at, at, &|_| 3600), "15:53");
        assert_eq!(clock_words(at, at, &|_| -15 * 3600), "23:53", "the day before, on the clock");
        assert_eq!(clock_words(UNIX_EPOCH, UNIX_EPOCH, &|_| 0), "00:00");
    }

    /// Mended to the new fact (Cursor's thinking line): the last title comes first and the seconds after it, and a run of only thoughts is never the bare word `Thought`.
    #[test]
    fn a_run_of_thoughts_only_has_its_last_title_and_its_seconds_after_it_and_is_never_a_bare_thought() {
        let titled = vec![
            Item::Thought("**First pass**\nLooking around.".into()),
            Item::Thought("**Mapping the loader**\nTracing imports.".into()),
        ];
        assert_eq!(
            fold_words_of_run(&titled, 0, 2, Some(4), None, |_| false),
            ("Mapping the loader 4s".into(), 0)
        );
        assert_eq!(
            fold_words_of_run(&titled, 0, 2, None, None, |_| false),
            ("Mapping the loader".into(), 0)
        );
        assert_eq!(
            fold_words_of_run(&titled, 0, 2, Some(0), None, |_| false),
            ("Mapping the loader".into(), 0)
        );
        assert_eq!(
            fold_words_of_run(&titled, 0, 2, None, Some(6), |_| false),
            ("Mapping the loader 6s".into(), 0)
        );

        let untitled = vec![
            Item::Thought("Checking one thing.".into()),
            Item::Thought("Checking another.".into()),
        ];
        assert_eq!(
            fold_words_of_run(&untitled, 0, 2, Some(4), None, |_| false),
            ("Thought 4s".into(), 0)
        );
        // No title and no time: the count of the thoughts, as the line of any run says what was done, and not the bare word that says nothing.
        assert_eq!(
            fold_words_of_run(&untitled, 0, 2, None, None, |_| false),
            ("Thought 2 times".into(), 0)
        );
        // b4871: thoughts that the window saw end in under a second say that they were brief, as Cursor's thinking line does; a time that is not known is not said to be short.
        assert_eq!(
            fold_words_of_run(&untitled, 0, 2, None, Some(0), |_| false),
            ("Thought briefly".into(), 0)
        );

        let with_tools = vec![
            Item::Thought("**Mapping the loader**\nTracing imports.".into()),
            tool("1", "Read a.rs", "read", ToolState::Done),
            tool("2", "Read b.rs", "read", ToolState::Done),
        ];
        assert_eq!(
            fold_words_of_run(&with_tools, 0, 3, None, None, |_| false),
            ("Explored 2 files".into(), 0)
        );
    }
