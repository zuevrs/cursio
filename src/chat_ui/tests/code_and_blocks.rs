use super::*;

    #[test]
    fn only_the_rows_that_come_fade_in_and_each_fade_is_told_from_the_others() {
        let start = Instant::now();
        let mut arrived = HashMap::new();
        // The rows that were there are not noted; those that come are, with what they were when they came.
        note_arrivals(&mut arrived, 2, &[10, 11, 12, 13], start);
        assert_eq!(arrived.keys().copied().collect::<std::collections::BTreeSet<_>>(), [2, 3].into());
        assert_eq!(arrived[&3].0, 13);
        // A look that brings nothing, or shows a row written further, notes no new row and keeps what is a moment old.
        note_arrivals(&mut arrived, 4, &[10, 11, 12, 99], start + ARRIVED / 3);
        assert_eq!(arrived.len(), 2);
        assert_eq!(arrived[&3].0, 13, "the row that went on being written is not one that came again");
        // What came longer ago than the fade takes is forgotten, so that a row that is scrolled back to does not fade again.
        note_arrivals(&mut arrived, 5, &[10, 11, 12, 99, 5], start + ARRIVED + widgets::ms(1));
        assert!(arrived.is_empty());
        // Rows are not told from one another by their place alone, nor by what they were alone.
        assert_ne!(fade_key(3, 7), fade_key(4, 7));
        assert_ne!(fade_key(3, 7), fade_key(3, 8));
        assert_eq!(fade_key(3, 7), fade_key(3, 7));
        assert!(ARRIVED > widgets::Tempo::COME.time && ARRIVED > widgets::Tempo::OPEN.time, "the moves are over before the row is looked at as an ordinary one");
    }

    /// Mended to the new fact (`build120_thread_calm`, t3): this pin said that a call's row and the line of a run came whole while every other row kept a
    /// 100 ms fade. No row fades now (`rows::fades` and `fade_in` are gone): a row comes whole in the frame in which it comes, and only what he said, the end
    /// of a turn and a question rise from a little below (`rises`).
    #[test]
    fn no_row_fades_in_and_only_his_message_the_end_of_a_turn_and_a_question_rise() {
        let tool = tool("t1", "Read a.rs", "read", ToolState::Done);
        let thought = Item::Thought("Mapping the loader".into());
        let said = Item::Said("Here is the answer.".into());
        let plan = Item::Plan(Vec::new());
        for (what, item) in [("a call", &tool), ("a thought", &thought), ("an answer", &said), ("a plan", &plan)] {
            assert!(!rises(item), "{what} comes whole");
        }
        assert!(rises(&user("hi")), "what he said comes up from a little below");
        assert!(rises(&footer()), "the end of a turn comes up from a little below");
    }

    #[test]
    fn a_streamed_thought_line_keeps_its_chunk_key_as_it_grows_mid_word_and_advances_on_a_new_line() {
        let (before, para_gap, last, prefix_a) = split_thought_tail("Checking the session load");
        assert_eq!((before, para_gap, last, prefix_a), ("", false, "Checking the session load", 0));
        // A chunk that extends the same line mid-word keeps the same prefix length, so the line does not blink.
        let (before, para_gap, last, prefix_b) = split_thought_tail("Checking the session loader and wire types");
        assert_eq!((before, para_gap, last, prefix_b), ("", false, "Checking the session loader and wire types", 0));
        assert_eq!(fade_key(1, prefix_a as u64), fade_key(1, prefix_b as u64));
        // A new paragraph advances the prefix length and notes the paragraph gap.
        let (before, para_gap, last, prefix_c) = split_thought_tail("**Mapping**\n\nSecond line cut mid-wo");
        assert_eq!((before, para_gap, last, prefix_c), ("**Mapping**", true, "Second line cut mid-wo", 13));
        let (_, _, last_grown, prefix_d) = split_thought_tail("**Mapping**\n\nSecond line cut mid-word and wrapped");
        assert_eq!((last_grown, prefix_d), ("Second line cut mid-word and wrapped", 13));
        assert_ne!(fade_key(1, prefix_a as u64), fade_key(1, prefix_c as u64));
    }

    pub(super) fn waiting(text: &str) -> Item {
        Item::User { text: text.into(), queued: true, files: Vec::new() }
    }

    #[test]
    fn the_line_of_a_message_that_waits_says_its_words_and_how_many_files_go_along_with_them() {
        assert_eq!((queued_summary("fix the build\nthen the docs", 0), queued_files("fix the build", 0)), ("fix the build".to_string(), None));
        assert_eq!((queued_summary("fix the build", 2), queued_files("fix the build", 2)), ("fix the build".to_string(), Some("2 files".to_string())));
        assert_eq!(queued_files("see this", 1).as_deref(), Some("1 file"));
        // Files alone are said once: in the summary, and not again beside it.
        assert_eq!((queued_summary("  ", 3), queued_files("  ", 3)), ("3 attached files".to_string(), None));
    }

    #[test]
    fn a_message_that_waits_for_its_turn_has_no_row_and_what_is_around_it_is_set_as_without_it() {
        let said = vec![user("a"), tool("1", "Read", "read", ToolState::Done), Item::Said("x".into()), footer()];
        let mut at_the_end = said.clone();
        at_the_end.extend([waiting("later"), waiting("and then")]);
        let (with, without) = (slots(&at_the_end, &[]), slots(&said, &[]));
        assert_eq!(&with[..said.len()], &without[..], "what was said is set as it was said");
        for slot in &with[said.len()..] {
            assert_eq!(*slot, Slot { shown: Shown::Hidden, turn: slot.turn, ..Slot::ALONE }, "no row, and no room above it");
        }
        // In the middle of what the agent does it is no row either, and the row after it has what it would have had.
        let in_the_middle = slots(&[user("a"), Item::Said("x".into()), waiting("later"), Item::Said("y".into())], &[]);
        let plain = slots(&[user("a"), Item::Said("x".into()), Item::Said("y".into())], &[]);
        assert_eq!((in_the_middle[0], in_the_middle[1], in_the_middle[3]), (plain[0], plain[1], plain[2]));
        assert_eq!(in_the_middle[2].shown, Shown::Hidden);
        assert_eq!(in_the_middle[2].turn, in_the_middle[1].turn, "a message that waits does not begin a turn");
    }

    #[test]
    fn the_slots_made_from_the_last_turn_on_leave_a_message_that_waits_without_a_row_as_the_slots_of_all_do() {
        let trees = |items: &[Item]| chat_tools::Tree::of(items);
        let first = vec![user("a"), Item::Said("x".into()), footer()];
        let base = slots_with_tree(&first, &[], &trees(&first));
        let mut items = first.clone();
        items.extend([user("b"), Item::Said("y".into()), waiting("later"), waiting("and then")]);
        let from_the_turn = slots_from(&items, &[], &trees(&items), first.len(), &base, None);
        assert_eq!(from_the_turn, slots_with_tree(&items, &[], &trees(&items)));
        assert!(matches!((from_the_turn[5].shown, from_the_turn[6].shown), (Shown::Hidden, Shown::Hidden)));
    }

    #[test]
    fn the_end_that_is_looked_at_is_the_last_row_that_is_drawn() {
        let items = vec![user("a"), Item::Said("x".into()), waiting("later"), waiting("and then")];
        assert_eq!(last_drawn(&slots(&items, &[])), Some(1), "the messages that wait at the end have no row to be the end");
        assert_eq!(last_drawn(&slots(&items[..2], &[])), Some(1));
        assert_eq!(last_drawn(&[]), None);
    }

    #[test]
    fn a_message_that_was_taken_from_the_queue_comes_as_a_row_that_came_and_nothing_else_does() {
        let (at, sigs): (Instant, Vec<u64>) = (Instant::now(), (100..110).collect());
        let queue = vec![user("a"), Item::Said("x".into()), footer(), waiting("later"), waiting("and then")];
        let was = slots(&queue, &[]);
        let mut taken = queue.clone();
        taken[3] = user("later");
        let now = slots(&taken, &[]);
        let mut arrived = HashMap::new();
        note_taken(&mut arrived, &taken, &was, &now, 0, &sigs, at);
        assert_eq!(arrived.keys().copied().collect::<Vec<_>>(), [3], "the message that was taken, and not the one that still waits");
        assert_eq!(arrived[&3].0, 103, "with what it is, as the others that came");
        // The rows that are built begin at `from`: its place is among them.
        let mut built = HashMap::new();
        note_taken(&mut built, &taken, &was, &now, 2, &sigs[2..], at);
        assert_eq!(built.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(built[&1].0, 103);
        // A row that had none for another reason (a question that waited and was answered) is not a message that was taken.
        let (asked, answered) = (vec![user("a"), permission("Edit", false)], vec![user("a"), permission("Edit", true)]);
        let mut none = HashMap::new();
        note_taken(&mut none, &answered, &slots(&asked, &[]), &slots(&answered, &[]), 0, &sigs, at);
        assert!(none.is_empty());
        // A message that goes on waiting comes to nothing.
        note_taken(&mut none, &queue, &was, &was, 0, &sigs, at);
        assert!(none.is_empty());
    }

    #[test]
    fn what_the_agent_said_is_cut_into_the_parts_that_are_set_one_way_each() {
        let text = "Intro line\n\n## A heading\nSome *words* here.\n\n- one\n- two\n  more of two\n    - nested\n3. third\n\n> quoted\n> again\n\n```rust\nfn main() {}\n\n    let x = 1;\n```\nAfter.";
        let parts = blocks(text);
        assert_eq!(parts[0], Block::Prose("Intro line".into()));
        assert_eq!(parts[1], Block::Heading(2, "A heading".into()));
        assert_eq!(parts[2], Block::Prose("Some *words* here.".into()));
        let Block::List(bullets) = &parts[3] else { panic!("{parts:?}") };
        assert_eq!(bullets.len(), 4);
        assert_eq!((bullets[0].depth, bullets[0].marker.as_str(), bullets[0].text.as_str()), (0, "\u{2022}", "one"));
        assert_eq!(bullets[1].text, "two\nmore of two", "a line in a little under an item is more of it");
        assert_eq!((bullets[2].depth, bullets[2].marker.as_str(), bullets[2].text.as_str()), (1, "\u{25e6}", "nested"));
        assert_eq!((bullets[3].depth, bullets[3].marker.as_str()), (0, "3."), "a number stands as it was written");
        assert_eq!(parts[4], Block::Quote("quoted\nagain".into()));
        assert_eq!(parts[5], Block::Code { lang: "rust".into(), code: "fn main() {}\n\n    let x = 1;".into() });
        assert_eq!(parts[6], Block::Prose("After.".into()));
        assert_eq!(parts.len(), 7);
        // Code that is still being said runs to the end, a fence of tildes is a fence, and a heading in code is code.
        assert_eq!(blocks("```\n# not a heading\nstill"), vec![Block::Code { lang: String::new(), code: "# not a heading\nstill".into() }]);
        assert_eq!(blocks("~~~sh\nls\n~~~"), vec![Block::Code { lang: "sh".into(), code: "ls".into() }]);
        // A line that only looks like the start of one of them is a paragraph's.
        assert_eq!(blocks("#hashtag and -dash and 1.5 and ```inline``` code"), vec![Block::Prose("#hashtag and -dash and 1.5 and ```inline``` code".into())]);
        assert!(blocks("").is_empty());
    }

    /// How many container marks (a quote's `>`, an item's `-` `*` `+`, `3.` or `3)`) the library would read in front of the words of
    /// this line, counted by taking them off one by one (which is not how `marks_capped` finds them).
    pub(super) fn marks_in(line: &str) -> usize {
        let mut rest = line.trim_start_matches([' ', '\t']);
        let mut marks = 0;
        loop {
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            let blank = |after: &str| after.is_empty() || after.starts_with([' ', '\t']);
            rest = if let Some(after) = rest.strip_prefix('>') {
                after
            } else if let Some(after) = rest.strip_prefix(['-', '*', '+']).filter(|after| blank(after)) {
                after
            } else if let Some(after) = rest[digits..].strip_prefix(['.', ')']).filter(|after| (1..=9).contains(&digits) && blank(after)) {
                after
            } else {
                return marks;
            };
            rest = rest.trim_start_matches([' ', '\t']);
            marks += 1;
        }
    }

    /// The most marks that the library is handed in front of the words of a line of any part of `parts`: a quotation's lines and the
    /// first line of an item have lost their first one, which counts.
    pub(super) fn most_marks_in(parts: &[Block]) -> usize {
        let mut most = 0;
        for part in parts {
            match part {
                Block::Prose(words) | Block::Heading(_, words) => most = most.max(words.lines().map(marks_in).max().unwrap_or(0)),
                Block::Quote(words) => most = most.max(words.lines().map(|line| 1 + marks_in(line)).max().unwrap_or(0)),
                Block::List(bullets) => {
                    for bullet in bullets {
                        let mut lines = bullet.text.lines();
                        most = most.max(lines.next().map_or(0, |line| 1 + marks_in(line))).max(lines.map(marks_in).max().unwrap_or(0));
                    }
                }
                Block::Fold { body, .. } => most = most.max(most_marks_in(body)),
                Block::Code { .. } | Block::Call(_) | Block::Rule => {}
            }
        }
        most
    }

    #[test]
    fn a_line_that_nests_marks_deeper_than_eight_is_handed_to_the_library_with_the_rest_set_as_plain_text() {
        // The worst inputs of the review (each is one line that a page the model quotes can hold, and ends in a word so that it is
        // not a rule): a list in a list, numbers, a quotation in a quotation, and all of them mixed, in the places a line is set.
        let inputs = [
            "- ".repeat(2000) + "x",
            "- ".repeat(8000) + "x",
            "1. ".repeat(4000) + "x",
            "* ".repeat(2000) + "x",
            "+ ".repeat(2000) + "x",
            "2) ".repeat(4000) + "x",
            ">".repeat(32_000) + "x",
            "> ".repeat(8000) + "x",
            "- > 1. ".repeat(3000) + "x",
            "> - 1) ".repeat(3000) + "x",
            "-\t".repeat(4000) + "x",
            format!("# {}x", "- ".repeat(3000)),
            format!("some words\n{}x\nmore words", "> ".repeat(4000)),
            format!("- an item\n  {}x\n- {}x", "> ".repeat(3000), "- ".repeat(3000)),
            format!("> {}x\n>{}x", "- ".repeat(3000), ">".repeat(3000)),
        ];
        for text in &inputs {
            let (started, head) = (Instant::now(), text.chars().take(24).collect::<String>());
            let parts = blocks(text);
            let took = started.elapsed();
            assert!(most_marks_in(&parts) <= MOST_MARKS, "{} marks stay in {head:?} ...", most_marks_in(&parts));
            assert!(took < crate::testkit::slack_for(Duration::from_secs(5)), "{took:?} for {head:?} ...: the part of the words that Cursio does is linear");
        }
        // What is past the eighth is plain text: the same words, the one mark written with a backslash, and nothing else changed.
        let Block::List(bullets) = &blocks(&("- ".repeat(40) + "x"))[0] else { panic!("a list") };
        assert_eq!(bullets[0].text, "- ".repeat(7) + "\\" + &"- ".repeat(32) + "x", "the item's own mark is the first of eight");
        assert_eq!(blocks(&("> ".repeat(10) + "x")), vec![Block::Quote("> ".repeat(7) + "\\> > x")], "a quotation's own mark is the first of eight");
        assert_eq!(
            blocks(&format!("{}x", "1. ".repeat(10))),
            vec![Block::List(vec![Bullet { depth: 0, marker: "1.".into(), text: "1. ".repeat(7) + "1\\. 1. x" }])],
            "a number is written with the backslash before its dot",
        );
        assert_eq!(blocks(&format!("# {}x", "- ".repeat(10))), vec![Block::Heading(1, "- ".repeat(8) + "\\- - x")]);
        assert_eq!(blocks("a\n1\\. 2) 3) 4) 5) 6) 7) 8) 9) x"), vec![Block::Prose("a\n1\\. 2) 3) 4) 5) 6) 7) 8) 9) x".into())]);
        // Up to eight is left to the library as it was: a quotation of five levels, a list of seven in one line, a line of prose.
        assert_eq!(blocks("> > > > > x"), vec![Block::Quote("> > > > x".into())]);
        assert_eq!(blocks("a - b > c 1. d"), vec![Block::Prose("a - b > c 1. d".into())]);
        assert_eq!(blocks("- - - - - - - x"), vec![Block::List(vec![Bullet { depth: 0, marker: "\u{2022}".into(), text: "- - - - - - x".into() }])]);
    }

    #[test]
    fn a_text_for_the_library_is_cut_in_pieces_of_at_most_16_kib_at_the_end_of_a_line() {
        assert_eq!(pieces(""), vec![""]);
        assert_eq!(pieces("a\nb"), vec!["a\nb"]);
        let whole = "x".repeat(MOST_PIECE);
        assert_eq!(pieces(&whole), vec![whole.as_str()], "as long as a piece is one");
        // Lines of 100 bytes: every piece ends where a line does, and nothing is lost.
        let lines = ("l".repeat(99) + "\n").repeat(1000);
        let parts = pieces(&lines);
        assert!(parts.len() >= 7 && parts.iter().all(|piece| piece.len() <= MOST_PIECE && piece.ends_with('\n')), "{:?}", parts.iter().map(|p| p.len()).collect::<Vec<_>>());
        assert_eq!(parts.concat(), lines);
        // Paragraphs: the cut falls between two of them, when there is a place for it in the second half of a piece.
        let paragraphs = ("p".repeat(1500) + "\nq\n\n").repeat(30);
        let parts = pieces(&paragraphs);
        assert!(parts.len() >= 3 && parts.iter().all(|piece| piece.len() <= MOST_PIECE && piece.ends_with("\n\n")));
        assert_eq!(parts.concat(), paragraphs);
        // One line longer than a piece goes at a space, and a word longer than one, or a text of two-byte letters, at a letter.
        let line = "word ".repeat(10_000);
        let parts = pieces(&line);
        assert!(parts.len() >= 3 && parts.iter().all(|piece| piece.len() <= MOST_PIECE && piece.ends_with(' ')));
        assert_eq!(parts.concat(), line);
        let blob = "\u{e9}".repeat(40_000);
        let parts = pieces(&blob);
        assert!(parts.len() >= 5 && parts.iter().all(|piece| piece.len() <= MOST_PIECE));
        assert_eq!(parts.concat(), blob);
        // It takes no time at the size that a conversation's message can have (the engine keeps a megabyte of them).
        let big = "a line of words\n".repeat(70_000);
        let started = Instant::now();
        let parts = pieces(&big);
        assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)), "{:?}", started.elapsed());
        assert_eq!(parts.concat().len(), big.len());
        assert!(parts.len() >= 68);
    }

    #[test]
    fn what_the_agent_thought_is_capped_as_what_it_said_is() {
        let thought = format!("Planning\n\n{}x\n- fine", "> ".repeat(500));
        let capped = capped_lines(&thought);
        assert!(capped.lines().all(|line| marks_in(line) <= MOST_MARKS), "{capped:.80}");
        assert!(capped.starts_with(&format!("Planning\n\n{}\\> ", "> ".repeat(8))), "{capped:.80}");
        assert!(capped.ends_with("x\n- fine"));
        assert_eq!(capped_lines("one\ntwo"), "one\ntwo");
    }

    #[test]
    fn a_long_prose_is_one_part_and_is_cut_into_pieces_when_its_words_are_handed_over() {
        let text = ("a sentence of some length. ".repeat(40) + "\n\n").repeat(40);
        let parts = blocks(&text);
        assert_eq!(parts.len(), 1, "the parts are by what they are; the pieces are cut when the words are handed over");
        let Block::Prose(words) = &parts[0] else { panic!("prose") };
        assert!(words.len() > MOST_PIECE && pieces(words).len() >= 2);
    }

    /// A call of the edit tool that changed `path` by these many lines.
    pub(super) fn edit_of(id: &str, path: &str, added: usize, removed: usize) -> Item {
        let Item::Tool(mut edit) = tool(id, &format!("Edit {path}"), "edit", ToolState::Done) else { unreachable!() };
        edit.details.push(Detail::File(path.into()));
        edit.details.extend((0..added).map(|n| Detail::Added(format!("new {n}"))));
        edit.details.extend((0..removed).map(|n| Detail::Removed(format!("old {n}"))));
        Item::Tool(edit)
    }

    #[test]
    fn a_run_is_said_in_the_words_that_the_rail_says_of_the_same_turn() {
        // One turn of one run, the way a tool-heavy agent has it: the chat's line over the run and the card that the rail, the Board and
        // a tab's hover give the finished agent come to the same words, because one function says them.
        let items = vec![
            user("fix the lexer"),
            Item::Thought("where is it".into()),
            tool("1", "Read src/lexer.rs", "read", ToolState::Done),
            tool("2", "Read src/token.rs", "read", ToolState::Done),
            tool("3", "grep TODO", "search", ToolState::Done),
            edit_of("4", "src/lexer.rs", 15, 2),
            edit_of("5", "src/token.rs", 3, 1),
            tool("6", "cargo test", "execute", ToolState::Done),
            Item::Said("Fixed.".into()),
            footer(),
        ];
        let tally = run_tally(&items[1..8], 1, |_| false);
        let fold = crate::testkit::activity::fold_line(Some(worked_words(45)), &tally);
        // Mended to the new fact (b2488, Cursor's words): the edit leads and its size is the stat at the end, with no `in 2 files`.
        assert_eq!(fold, "Worked for 45s \u{b7} edited 2 files, explored 2 files, 1 search, ran 1 command +18 -3");
        let doing = activity::of_items(&items, false);
        let done = activity::View { state: Some(crate::wire::AgentState::Done), doing: Some(&doing), message: Some("Fixed."), quiet: Duration::ZERO };
        assert_eq!(done.card().head, "Done \u{b7} edited 2 files, explored 2 files, 1 search, ran 1 command +18 -3");
        assert_eq!(done.line(), "Done \u{b7} edited 2 files +18 -3");
        // Said without the time and the state they are the same sentence.
        assert_eq!(crate::testkit::activity::fold_line(None, &tally), "Edited 2 files, explored 2 files, 1 search, ran 1 command +18 -3");
        assert_eq!(doing.tally.words(), crate::testkit::activity::fold_line(None, &tally));
        // What a child agent did is not counted in the run of its parent.
        let child = |at: usize| at == 2;
        assert_eq!(run_tally(&items[1..5], 1, child).words(), "Explored 1 file, 1 search");
        // A run that only thought says nothing but its time.
        assert_eq!(crate::testkit::activity::fold_line(Some(worked_words(12)), &run_tally(&items[1..2], 1, |_| false)), "Worked for 12s");
    }

    #[test]
    fn what_the_agent_said_in_a_turn_is_copied_from_the_end_of_it() {
        let items = vec![user("a"), Item::Said("one".into()), footer(), user("b"), Item::Said("two".into()), tool("1", "Read", "read", ToolState::Done), Item::Said("three".into()), footer()];
        assert_eq!(turn_answer(&items, 2), Some((1, "one".to_string())));
        assert_eq!(turn_answer(&items, 7), Some((6, "two\n\nthree".to_string())), "the button is named by the last of the messages");
        assert_eq!(turn_answer(&[user("a"), footer()], 1), None, "a turn that said nothing has nothing to copy");
    }

    #[test]
    fn what_a_tool_took_is_noted_when_it_is_seen_and_kept() {
        let mut took = HashMap::new();
        let running = [user("a"), tool("1", "Run", "execute", ToolState::Running)];
        note_times(&mut took, &running);
        assert!(took.get(&1).is_some_and(|took| took.took.is_none()), "it is at work");
        let done = [user("a"), tool("1", "Run", "execute", ToolState::Done)];
        note_times(&mut took, &done);
        let fixed = took[&1].took.expect("it stopped");
        note_times(&mut took, &done);
        assert_eq!(took[&1].took, Some(fixed), "a time that was taken stays");
        // A tool that was never seen at work has none, and neither has another that comes to its place.
        let mut other = HashMap::new();
        note_times(&mut other, &done);
        assert!(other.is_empty());
        note_times(&mut took, &[user("a"), tool("2", "Run", "execute", ToolState::Done)]);
        assert!(took.is_empty(), "the times of a conversation that went are not lent to the next");
    }

    #[test]
    fn contrast_is_counted_as_the_web_counts_it() {
        let (black, white) = (gpui_kit::black(), gpui_kit::white());
        assert!((contrast(black, white) - 21.0).abs() < 0.01);
        assert!((contrast(white, white) - 1.0).abs() < 0.001);
        assert!((contrast(white, black) - contrast(black, white)).abs() < 0.001, "it does not matter which is the ink");
        // Ink that lets the ground through is read on what it comes to.
        assert!(contrast(black.opacity(0.5), white) < contrast(black, white));
    }

    #[test]
    fn the_words_of_the_conversation_can_be_read_on_its_pane_in_both_themes() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            assert!(contrast(theme.text, pane(theme)) >= READABLE, "{appearance:?}: text");
            assert!(contrast(dim(theme), pane(theme)) >= READABLE, "{appearance:?}: the quiet words");
            assert!(contrast(legible(theme.accent, theme), pane(theme)) >= READABLE, "{appearance:?}: a word in the accent");
        }
        // What does not pass is not used for words: the text is taken where the dim one would not do.
        let theme = Theme::new(Appearance::Light);
        assert_eq!(legible(gpui_kit::rgb(0xd0d0d0).into(), theme), theme.text);
    }

    #[test]
    fn a_colour_that_carries_words_is_deepened_only_as_far_as_its_ground_asks() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            // What stands behind the field, and the pane.
            for ink in [theme.danger, theme.ok, theme.warn] {
                let field = field_ground(theme);
                assert!(contrast(legible_on(ink, field, theme), field) >= READABLE, "{appearance:?}: on the field");
            }
            assert!(contrast(red(theme), pane(theme)) >= READABLE, "{appearance:?}: the red of a failure");
            assert!(contrast(green(theme), pane(theme)) >= READABLE, "{appearance:?}: the green of a change");
        }
        // What can be read already is left as it is; what cannot is moved off its own colour, and then can.
        let dark = Theme::new(Appearance::Dark);
        assert_eq!(legible_on(dark.accent, pane(dark), dark), dark.accent);
        let light = Theme::new(Appearance::Light);
        // A tag that is the accent a little, over a card that is the accent a little, over the pane: as the cards of a question once were.
        let tag = over(light.accent.opacity(0.16), over(light.chip, over(light.accent.opacity(CARD_TINT), pane(light))));
        assert!(contrast(light.accent, tag) < READABLE, "the accent on a tinted tag is what the light theme gets wrong");
        let moved = legible_on(light.accent, tag, light);
        assert_ne!(moved, light.accent);
        assert!(contrast(moved, tag) >= READABLE);
    }

    #[test]
    fn the_head_of_a_table_is_in_the_quiet_words_of_the_look_and_is_read_on_the_pane_in_all_sixteen_looks() {
        let schemes = crate::theme::schemes::all();
        assert_eq!(schemes.len(), 33, "every look of the window is walked (build118 t2 made them 25, b3359 made them 33)");
        for scheme in schemes {
            let theme = Theme::from_scheme(scheme);
            let ink = prose_style(theme).table_head.text.color.unwrap_or_else(|| panic!("{}: the head of a table has an ink of the look's own", scheme.name));
            assert_eq!(ink, dim(theme), "{}: it is the quiet words of the look", scheme.name);
            let ratio = contrast(ink, pane(theme));
            assert!(ratio >= READABLE, "{}: the head of a table is {ratio:.2} : 1 on the pane, under {READABLE}", scheme.name);
        }
    }

    #[test]
    fn a_fill_that_lets_some_of_the_ground_through_comes_to_a_colour_between_them() {
        let (ground, top): (gpui_kit::Hsla, gpui_kit::Hsla) = (gpui_kit::rgb(0x202020).into(), gpui_kit::rgb(0xe0e0e0).into());
        let red = |colour: gpui_kit::Hsla| colour.to_rgb().r;
        assert!((red(over(top, ground)) - red(top)).abs() < 0.001, "nothing lets through: it is the fill");
        assert!((red(over(top.opacity(0.0), ground)) - red(ground)).abs() < 0.001, "all lets through: it is the ground");
        let half = red(over(top.opacity(0.5), ground));
        assert!(red(ground) < half && half < red(top));
    }

    // ---- the colours of a block of code ----

    #[test]
    fn what_a_read_tool_printed_is_read_in_the_language_of_the_file_in_its_title() {
        let tool = |title: &str, kind: &str| Tool { id: "t".into(), title: title.into(), kind: kind.into(), state: ToolState::Done, details: vec![], whole: vec![], parent: None, agent: None, args: None, purpose: None };
        assert_eq!(read_lang(&tool("Read src/main.rs", "read")), Some(highlight::Lang::Rust));
        assert_eq!(read_lang(&tool("Read `Cargo.toml`", "read")), Some(highlight::Lang::Toml));
        assert_eq!(read_lang(&tool("Reading \"web/app.tsx\":", "read")), Some(highlight::Lang::TypeScript));
        assert_eq!(read_lang(&tool("Read File", "read")), None);
        assert_eq!(read_lang(&tool("Read notes.unheard", "read")), None);
        assert_eq!(read_lang(&tool("Run cat src/main.rs", "execute")), None, "only a reading is a file's text");
    }

    #[test]
    fn the_number_a_tool_put_before_a_line_of_a_file_is_not_read_as_code() {
        assert_eq!(number_width("fn main() {}"), 0);
        assert_eq!(number_width("     1\tfn main() {}"), 7);
        assert_eq!(number_width("12\u{2192}let x = 1;"), 2 + '\u{2192}'.len_utf8());
        assert_eq!(number_width("  \tindented"), 0);
        assert_eq!(number_width("2026 was a year"), 0, "digits that no tab or arrow follows are the text's own");
        let theme = Theme::new(Appearance::Dark);
        let mut reading = Reading::new(highlight::Lang::Rust, theme);
        let _ = reading.line("     1\tlet x = \"a\";");
        let _ = reading.line("");
    }

    #[test]
    fn a_block_is_filled_with_the_ground_that_its_colours_are_fitted_to() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let ground = block_ground(theme);
            let palette = code_palette(theme);
            assert_eq!(palette.ground, ground, "{}", scheme.id);
            for (what, ink) in [("text", palette.text), ("keyword", palette.keyword), ("string", palette.string), ("number", palette.number)] {
                assert!(contrast(ink, ground) >= READABLE, "{}: {what} in a block is {:.2}", scheme.id, contrast(ink, ground));
            }
        }
    }

    #[test]
    fn a_long_block_shows_its_first_lines_and_a_step_of_more_at_a_time() {
        assert_eq!(code_shown(0, 0), 0);
        assert_eq!(code_shown(120, 0), 120);
        assert_eq!(code_shown(250, 0), CODE_FIRST);
        assert_eq!(code_shown(250, 1), 250);
        assert_eq!(code_shown(50_000, 0), CODE_FIRST);
        assert_eq!(code_shown(50_000, 3), CODE_FIRST + 3 * CODE_STEP);
        assert_eq!(code_more_words(1), "Show 1 more line");
        assert_eq!(code_more_words(30), "Show 30 more lines");
        // MENDED to the new fact: a counted noun says its count as every count of the window is said, with its thousands told apart (`Show 1,000 more lines`).
        assert_eq!(code_more_words(49_800), format!("Show {} more lines", crate::diff::thousands(CODE_STEP)));
    }

    #[test]
    fn a_line_of_code_is_made_ready_with_the_colours_of_its_words_and_its_tabs_spread() {
        let theme = Theme::new(Appearance::Dark);
        let palette = code_palette(theme);
        let make = |lang, text: &str| code_line(text, &highlight::spans(lang, text), &palette);
        let words = |line: &CodeLine| -> Vec<String> { line.runs.iter().map(|(range, _)| line.text[range.clone()].to_string()).collect() };
        let line = make(highlight::Lang::Rust, "\tlet x = \"a\";");
        assert_eq!(&*line.text, "    let x = \"a\";");
        // b3195: the `=` is a sign, and a sign has a hue of its own now, so it is a run between the two words (mended to the new fact; it was `["let", "\"a\""]`).
        assert_eq!(words(&line), ["let", "=", "\"a\""]);
        assert_eq!(line.runs[0].1.color, Some(palette.keyword));
        assert_eq!(line.runs[2].1.color, Some(palette.string));
        assert!(line.tint.is_none());
        // Characters of more than a byte, and a tab before them, keep the words in their places.
        let line = make(highlight::Lang::Rust, "\t// \u{65e5}\u{672c} \"\u{e9}\"");
        assert_eq!(words(&line), ["// \u{65e5}\u{672c} \"\u{e9}\""]);
        // An empty line is a space, so that it has something to draw, and has no colours.
        let line = make(highlight::Lang::Rust, "");
        assert_eq!(&*line.text, " ");
        assert!(line.runs.is_empty());
        // A line of a diff that was added or taken away is tinted, and one that was not is not.
        let added = make(highlight::Lang::Diff, "+new");
        assert!(added.tint.is_some() && added.runs.len() == 1 && added.runs[0].1.color == Some(palette.added));
        let removed = make(highlight::Lang::Diff, "-old");
        assert!(removed.tint.is_some() && removed.runs[0].1.color == Some(palette.removed));
        let context = make(highlight::Lang::Diff, " same");
        assert!(context.tint.is_none() && context.runs.is_empty());
    }

    #[test]
    fn the_words_of_a_line_with_many_tabs_are_where_they_were_once_the_tabs_are_spread() {
        let theme = Theme::new(Appearance::Dark);
        let palette = code_palette(theme);
        let text = "\tlet\tx = \"\u{e9}\\t\";\t\t// \u{65e5}\u{672c}\t";
        let spans = highlight::spans(highlight::Lang::Rust, text);
        let line = code_line(text, &spans, &palette);
        assert_eq!(&*line.text, text.replace('\t', "    "));
        let coloured: Vec<_> = spans.iter().filter(|span| !palette.is_text(span.kind)).collect();
        assert!(coloured.len() >= 3, "{coloured:?}");
        assert_eq!(line.runs.len(), coloured.len());
        for (run, span) in line.runs.iter().zip(coloured) {
            assert_eq!(&line.text[run.0.clone()], text[span.range.clone()].replace('\t', "    "), "{span:?}");
        }
    }

    #[test]
    fn a_block_that_names_no_language_is_not_coloured_and_is_cut_into_lines_like_the_rest() {
        let plan = code_plan("mermaid", "graph TD\n  A --> B\n", 10_001, Theme::new(Appearance::Dark), 0);
        assert_eq!(plan.total, 2);
        assert!(plan.lines.iter().all(|line| line.runs.is_empty()));
        assert_eq!(&*plan.lines[1].text, "  A --> B");
        // Said again with more in it, it is still plain.
        let plan = code_plan("mermaid", "graph TD\n  A --> B\n  B --> C\n", 10_001, Theme::new(Appearance::Dark), 0);
        assert_eq!(plan.total, 3);
        assert!(plan.lines.iter().all(|line| line.runs.is_empty()));
    }

    #[test]
    fn a_block_in_a_language_is_coloured_and_follows_the_theme_both_ways() {
        let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
        let code = "fn main() { let n = 1; }\n";
        let colour = |plan: &CodePlan| plan.lines[0].runs[0].1.color;
        let in_dark = code_plan("rust", code, 20_001, dark, 0);
        assert_eq!(in_dark.total, 1);
        assert_eq!(colour(&in_dark), Some(code_palette(dark).keyword));
        let in_light = code_plan("rust", code, 20_001, light, 0);
        assert_eq!(colour(&in_light), Some(code_palette(light).keyword));
        assert_ne!(colour(&in_dark), colour(&in_light));
        assert_eq!(colour(&code_plan("rust", code, 20_001, dark, 0)), colour(&in_dark));
    }

    #[test]
    fn a_block_that_arrives_in_pieces_is_coloured_as_it_would_have_been_whole_and_costs_little() {
        let theme = Theme::new(Appearance::Dark);
        let line = "    let value = compute(\"text\", 0x1F, &items[i]); // note\n";
        let text = line.repeat(2000);
        let (mut so_far, mut at, mut sizes) = (String::new(), 0, [37usize, 113, 5, 211].iter().cycle());
        let (started, mut pieces) = (Instant::now(), 0);
        let mut plan = None;
        while at < text.len() {
            let end = (at + sizes.next().unwrap()).min(text.len());
            so_far.push_str(&text[at..end]);
            at = end;
            pieces += 1;
            // Every line is shown here (two steps of more are open), so each is made as it arrives.
            plan = Some(code_plan("rust", &so_far, 30_001, theme, 2));
        }
        let took = started.elapsed();
        let plan = plan.unwrap();
        let whole = code_plan("rust", &text, 30_002, theme, 2);
        assert_eq!((plan.total, plan.lines.len()), (2000, 2000));
        for (ix, (said, fresh)) in plan.lines.iter().zip(&whole.lines).enumerate() {
            let runs = |line: &CodeLine| line.runs.iter().map(|(range, style)| (range.clone(), style.color)).collect::<Vec<_>>();
            assert_eq!((&said.text, runs(said)), (&fresh.text, runs(fresh)), "line {ix}");
        }
        eprintln!("2,000 lines in {pieces} pieces, every line made as it came: {took:?}");
        assert!(took < crate::testkit::slack_for(Duration::from_secs(10)), "{took:?}");
    }

    #[test]
    fn a_block_of_fifty_thousand_lines_costs_no_more_to_draw_than_its_first_screens() {
        let theme = Theme::new(Appearance::Dark);
        let text = "2026-10-13 04:44:30 INFO request served in 12 ms path=/api/items?id=7\n".repeat(50_000);
        fn least<T>(mut work: impl FnMut() -> T) -> (T, Duration) {
            let mut best: Option<(T, Duration)> = None;
            for _ in 0..5 {
                let started = Instant::now();
                let out = work();
                let took = started.elapsed();
                if best.as_ref().is_none_or(|(_, prev)| took < *prev) {
                    best = Some((out, took));
                }
            }
            best.unwrap()
        }
        let started = Instant::now();
        let plan = code_plan("rust", &text, 40_001, theme, 0);
        let first = started.elapsed();
        assert_eq!((plan.total, plan.lines.len()), (50_000, CODE_FIRST));
        let (again, second) = least(|| code_plan("rust", &text, 40_001, theme, 0));
        let (elements, built) = least(|| code_lines(&again));
        assert_eq!(elements.len(), CODE_FIRST);
        // One step of more is a thousand lines more, and the rest are still behind the way to more.
        let (more, step) = least(|| code_plan("rust", &text, 40_001, theme, 1));
        assert_eq!(more.lines.len(), CODE_FIRST + CODE_STEP);
        eprintln!("50,000 lines: first plan {first:?}, the same again {second:?}, {} elements built in {built:?}, one step of more {step:?}", elements.len());
        assert!(first < crate::testkit::slack_for(Duration::from_secs(10)) && second < crate::testkit::slack_for(Duration::from_secs(2)) && built < crate::testkit::slack_for(Duration::from_secs(2)) && step < crate::testkit::slack_for(Duration::from_secs(5)));
    }

    #[test]
    fn the_blocks_that_are_kept_are_bounded_and_the_newest_stays() {
        let theme = Theme::new(Appearance::Dark);
        for id in 0..LIT_BLOCKS * 2 {
            code_plan("rust", &format!("let n = {id};\n"), 50_000 + id, theme, 0);
        }
        assert!(LIT.with(|lit| lit.borrow().len()) <= LIT_BLOCKS);
        // The last one is still there, and said again it is the same block.
        let plan = code_plan("rust", &format!("let n = {};\n", LIT_BLOCKS * 2 - 1), 50_000 + LIT_BLOCKS * 2 - 1, theme, 0);
        assert_eq!(plan.total, 1);
        // Two blocks that are one row of two panes, with the same beginning, do not take each other's lines.
        let one = code_plan("rust", "let a = 1;\nlet b = 2;\n", 60_001, theme, 0);
        let other = code_plan("rust", "let a = 1;\nlet c = 3;\nlet d = 4;\n", 60_001, theme, 0);
        let one_again = code_plan("rust", "let a = 1;\nlet b = 2;\n", 60_001, theme, 0);
        assert_eq!((one.total, other.total, one_again.total), (2, 3, 2));
        assert_eq!(&*one_again.lines[1].text, "let b = 2;");
        assert_eq!(&*other.lines[1].text, "let c = 3;");
    }

    // ---- a long conversation: only its last rows are built ----

    /// A conversation of `turns` turns of four items each: what the user said, a tool, an answer of about `size` bytes, the end.
    pub(super) fn long_log(turns: usize, size: usize) -> chat::ChatLog {
        let mut items = Vec::new();
        for turn in 0..turns {
            items.push(user(&format!("question {turn}")));
            items.push(tool(&format!("t{turn}"), "Read src/main.rs", "read", ToolState::Done));
            items.push(Item::Said(format!("answer {turn}: {}", "words, `code` and more words. ".repeat(size / 30 + 1))));
            items.push(footer());
        }
        chat::ChatLog { items: items.into(), ..Default::default() }
    }

    #[test]
    fn the_signatures_of_the_built_rows_are_the_end_of_those_of_all_the_items() {
        let log = long_log(30, 200);
        let slots = slots(&log.items, &[]);
        let all = signatures(&log, &slots);
        for from in [0, 1, 7, 60, 119, 120, 500] {
            assert_eq!(signatures_from(&log, &slots, from), all.get(from..).unwrap_or_default(), "from {from}");
        }
    }

    #[test]
    fn a_look_at_a_conversation_of_five_thousand_items_costs_what_its_built_part_costs() {
        let log = long_log(1_250, 1_200);
        assert_eq!(log.items.len(), 5_000);
        // The least of nine, so that a machine that is busy does not say that the work is more than it is.
        fn least(mut work: impl FnMut()) -> Duration {
            (0..9).map(|_| {
                let started = Instant::now();
                work();
                started.elapsed()
            })
            .min()
            .unwrap()
        }
        let slots_all = slots(&log.items, &[]);
        let from = chat_msgs::first_from(&log.items);
        let slots_took = least(|| drop(slots(&log.items, &[])));
        let (mut whole, mut built) = (Duration::MAX, Duration::MAX);
        for _ in 0..3 {
            whole = whole.min(least(|| drop(signatures_from(&log, &slots_all, 0))));
            built = built.min(least(|| drop(signatures_from(&log, &slots_all, from))));
            if built * 4 < whole {
                break;
            }
        }
        let times = least(|| note_times(&mut HashMap::new(), &log.items));
        let text: usize = log.items.iter().map(|item| if let Item::Said(text) = item { text.len() } else { 0 }).sum();
        eprintln!(
            "5,000 items ({} KB of answers): slots {slots_took:?}, signatures of all {whole:?}, of the {} built from item {from} {built:?}, \
             times of tools {times:?}; the rows are {} bytes of signatures against {}",
            text / 1024,
            log.items.len() - from,
            (log.items.len() - from) * 8,
            log.items.len() * 8,
        );
        assert!(log.items.len() - from <= chat_msgs::FIRST + chat_msgs::STEP);
        assert!(built * 4 < whole, "the built part ({built:?}) is a fraction of all ({whole:?})");
    }

    // ---- the chat's words and grounds, in every scheme ----

    #[test]
    fn what_the_conversation_writes_is_read_on_what_it_is_written_on_in_every_scheme() {
        // Every scheme is looked at, and all that is wrong in all of them is said at once.
        let mut wrong: Vec<String> = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let ground = pane(theme);
            let on = |ink: gpui_kit::Hsla, ground: gpui_kit::Hsla| contrast(over(ink, ground), ground);
            let mut check = |what: &str, ink: gpui_kit::Hsla, ground: gpui_kit::Hsla, least: f32| {
                let got = on(ink, ground);
                if got < least {
                    wrong.push(format!("{}: {what} is {got:.2}, less than {least}", scheme.name));
                }
            };
            // Body text, the quiet words (what is said under and beside the rows), and the words in colour.
            for (what, ink) in [("text", theme.text), ("quiet words", dim(theme)), ("words in the accent", legible(theme.accent, theme)), ("red", red(theme)), ("green", green(theme))] {
                check(&format!("{what} on the pane"), ink, ground, READABLE);
            }
            // What is only a mark or a rule (the chevrons, the line of a quote, a step that is not yet done).
            check("a mark in the faint colour on the pane", theme.text_faint, ground, 3.0);
            // The field: its words and its quiet words on its fill.
            let field = field_ground(theme);
            check("text on the field", theme.text, field, READABLE);
            check("quiet words on the field", dim(theme), field, READABLE);
            // The ring of the keyboard that Tab puts round a control (`Theme::focus`): drawn, so only seen, and the token is held to that. The writing field of the Thread does not
            // draw it any more (his A1037a, 2026-11-20): its keyboard edge is the outline one step firmer (`design::keyed_edge`), and only Increase Contrast takes that to 3 : 1.
            check("the ring of the keyboard (`Theme::focus`) on the field's fill", theme.focus, field, 3.0);
            // What is written on the card of a question, on a row of it that is picked, and on the key that is its letter; and on the
            // chips under the field.
            let card = over(ask_card::ground(theme), ground);
            let picked = over(ask_card::lit(theme, crate::theme::selected_step(theme.appearance)), ground);
            check("text on the card that asks", theme.text, card, READABLE);
            check("quiet words on the card that asks", dim(theme), card, READABLE);
            check("text on a picked row of the card", theme.text, picked, READABLE);
            check("quiet words on a picked row of the card", dim(theme), picked, READABLE);
            check("the letter of a row", theme.text_faint, over(ask_card::lit(theme, crate::theme::HOVER_STEP), ground), 3.0);
            let chip = over(mix(theme.chip, theme.text, 0.07), ground);
            check("quiet words on a chip", dim(theme), chip, READABLE);
            // The send button: what is drawn on the accent, a picture and so only 3 to 1.
            check("the arrow on the send button", theme.on_fill, theme.accent, 3.0);
            // The buttons under a message are dim on the pane; the one that is lit has the fill of a pressed pill under it.
            check("a lit button under a message", dim(theme), over(theme.pill_active, ground), 3.0);
            check("text on a user card", theme.text, over(theme.pill_active, ground), READABLE);
            check("quiet words on a user card", dim(theme), over(theme.pill_active, ground), READABLE);
        }
        assert!(wrong.is_empty(), "{} things are not read:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn what_a_thought_took_is_noted_while_it_runs_and_kept_when_it_ends_and_said_in_words() {
        let mut took = HashMap::new();
        let active = [user("a"), Item::Thought("hmm".to_string())];
        note_times(&mut took, &active);
        assert!(took.get(&1).is_some_and(|seen| seen.took.is_none()), "an active thought at the end of the items is timed");
        let finished = [user("a"), Item::Thought("hmm".to_string()), Item::Said("done".to_string())];
        note_times(&mut took, &finished);
        let fixed = took[&1].took.expect("the thought stopped when the next item arrived");
        note_times(&mut took, &finished);
        assert_eq!(took[&1].took, Some(fixed), "a completed thought keeps its recorded duration");
    }

    /// Mended to the new fact (Cursor's thinking line): the title that a thought gave itself comes FIRST and the time after it (`Mapping the loader 3s`), and a thought is brief
    /// when it took under half a second, not under two.
    #[test]
    fn a_thought_says_thinking_while_it_thinks_and_its_title_then_how_long_it_took_after_in_cursors_words() {
        let ms = widgets::ms;
        let secs = Duration::from_secs;
        // While it thinks: no seconds that run, no dots (study E4: "Thinking" in the frames, and "Thought 10s" the frame after).
        assert_eq!(thought_words(true, None, None), "Thinking");
        assert_eq!(thought_words(true, Some(Duration::ZERO), None), "Thinking");
        assert_eq!(thought_words(true, Some(secs(3)), None), "Thinking", "the seconds that run are not said");
        // MENDED to the new fact (b4864, Cursor's live row is the action alone): the title that a thought gives itself is not said while it thinks, the line that it leaves says it.
        assert_eq!(thought_words(true, Some(secs(3)), Some("Mapping the loader")), "Thinking");
        // After it: briefly under half a second, then the time as every time of the chat is said, with no "for".
        assert_eq!(thought_words(false, Some(ms(120)), None), "Thought briefly");
        assert_eq!(thought_words(false, Some(ms(499)), None), "Thought briefly");
        assert_eq!(thought_words(false, Some(ms(500)), None), "Thought 1s", "half a second is no longer brief, and a second is the least that is said");
        assert_eq!(thought_words(false, Some(ms(940)), None), "Thought 1s");
        assert_eq!(thought_words(false, Some(ms(1999)), None), "Thought 1s");
        assert_eq!(thought_words(false, Some(secs(2)), None), "Thought 2s");
        assert_eq!(thought_words(false, Some(secs(10)), None), "Thought 10s");
        assert_eq!(thought_words(false, Some(secs(54)), None), "Thought 54s");
        assert_eq!(thought_words(false, Some(secs(394)), None), "Thought 6m 34s", "a long one is said as the line of work says it");
        // A thought that gave itself a title says it first and the time after it; under half a second, or when the time is not known, it is the title alone: the title says what it was.
        assert_eq!(thought_words(false, Some(secs(3)), Some("Mapping the loader")), "Mapping the loader 3s");
        assert_eq!(thought_words(false, Some(secs(394)), Some("Mapping the loader")), "Mapping the loader 6m 34s");
        assert_eq!(thought_words(false, Some(ms(120)), Some("Mapping the loader")), "Mapping the loader");
        assert_eq!(thought_words(false, None, Some("Mapping the loader")), "Mapping the loader");
        assert_eq!(thought_words(false, None, None), "Thought");
        let said = [thought_words(true, Some(secs(3)), None), thought_words(false, Some(secs(3)), None)].join(" ");
        assert!(!said.contains("for") && !said.contains('\u{2026}'), "no \"for\" and no dots: {said}");
    }

    /// Mended to the new fact (`build120_thread_calm`, t1): a thought is one line while it is thought and one line after it, nothing of it
    /// folds, so it is NOT measured again when it stops being the active thought (it was, when it auto-collapsed).
    #[test]
    fn a_thought_row_is_not_measured_again_when_it_stops_being_the_active_thought() {
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::User { text: "a".into(), queued: false, files: Vec::new() });
        log.apply(chat::Event::Thought { text: "plan first".into() });
        log.apply(chat::Event::Working { doing: Some("thinking".into()), secs: 1 });
        assert!(log.working.is_some(), "the thought is the last thing of a turn at work");
        let active_slots = slots(&log.items, &[]);
        let active_sigs = signatures(&log, &active_slots);
        log.working = None;
        let rest_slots = slots(&log.items, &[]);
        let rest_sigs = signatures(&log, &rest_slots);
        assert_eq!(active_slots, rest_slots, "the rows are set the same way");
        assert_eq!(active_sigs[1], rest_sigs[1], "the thought row is not measured again when it is no longer the active one: it has the height it had");
    }

    #[test]
    fn only_a_fence_that_names_something_has_a_row_for_the_name() {
        use super::super::code_blocks::fence_name;
        // A language, the address of a text that came with an answer, a path and a place in a file are each the one word that the row says; what follows the first word is not said.
        for (info, said) in [("rust", "rust"), (" sh ", "sh"), ("file:///work/project/README.md", "file:///work/project/README.md"), ("src/main.rs", "src/main.rs"), ("12:20:src/main.rs", "12:20:src/main.rs"), ("  src/lib.rs  extra", "src/lib.rs")] {
            assert_eq!(fence_name(info), Some(said), "{info:?}");
        }
        // A bare fence names nothing and has no row: the block is its lines.
        for bare in ["", "  ", "\t"] {
            assert_eq!(fence_name(bare), None, "{bare:?} names nothing");
        }
    }
