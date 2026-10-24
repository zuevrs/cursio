//! The plain rules of the strip at the side of a Thread (`history_rail.rs`): which items are messages, where the person is, when the
//! strip hides, and what a row says. No window is drawn here; the strip drawn is `window_tests/history_rail.rs`.

use super::*;
use crate::chat_ui::history_rail::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn waiting(text: &str) -> Item {
    Item::User { text: text.into(), queued: true, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

/// Four turns of a Thread, each his message, the answer and the end of the turn: his messages are the items 0, 3, 6 and 9.
fn four_turns() -> Vec<Item> {
    (0..4).flat_map(|n| [user(&format!("message {n}")), said(&format!("answer {n}")), footer()]).collect()
}

// ---- what counts -----------------------------------------------------------------------------------------------------------------

#[test]
fn his_messages_are_the_items_he_wrote_that_are_not_waiting_in_the_queue() {
    let items = vec![user("first"), said("answer"), Item::Thought("hm".into()), waiting("later"), footer(), user("second")];
    assert_eq!(marks_of(&items), vec![0, 5], "a queued message is not in the list yet: it is not a dash");
    assert_eq!(marks_of(&four_turns()), vec![0, 3, 6, 9]);
    assert!(marks_of(&[]).is_empty());
}

#[test]
fn the_answers_of_the_agent_are_what_it_said_with_words_in_it() {
    let items = vec![user("first"), said("an answer"), Item::Thought("thinking".into()), said("  \n "), said("another"), footer()];
    assert_eq!(answers_of(&items), vec![1, 4], "a thought, an empty answer and the end of the turn are not messages of the agent");
    assert_eq!(answers_of(&four_turns()), vec![1, 4, 7, 10]);
}

#[test]
fn retried_or_empty_user_prompts_and_empty_code_fences_have_no_dash_or_row() {
    let items = vec![
        user("try this"),
        Item::Footer { how: How::Failed, words: "failed".into(), secs: 1 },
        user("try this"),
        Item::Footer { how: How::Fine, words: "done".into(), secs: 1 },
        user("   \n  "),
        Item::User { text: "  ".into(), queued: false, files: vec!["/tmp/shot.png".into()] },
        said("```rust\n\n```"),
        said("~~~\n~~~"),
        said("```rust\nfn ok() {}\n```"),
    ];
    assert_eq!(
        marks_of(&items),
        vec![0, 5],
        "a retried prompt (Fold::Again at 2) has no row in the Thread and an empty prompt with no files (4) draws nothing"
    );
    assert_eq!(
        answers_of(&items),
        vec![8],
        "an empty code fence with no words (6, 7) has no words to list in Agent messages"
    );
}

#[test]
fn a_message_is_older_than_the_cut_when_it_is_before_the_first_item_that_was_built() {
    assert!(older_than_cut(4, 5));
    assert!(!older_than_cut(5, 5), "the first item that was built is not older than the cut");
    assert!(!older_than_cut(0, 0), "nothing is left out of a Thread that was built whole");
}

#[test]
fn thinning_keeps_the_first_the_last_and_the_active_one_and_never_more_than_asked() {
    for n in [21, 40, 100, 500] {
        for active in [0, 1, n / 3, n / 2, n - 2, n - 1] {
            let keep = thinned(n, active, MOST);
            assert!(keep.len() <= MOST, "{n} messages, at {active}: {} dashes", keep.len());
            assert_eq!(keep.first(), Some(&0), "{n} {active}");
            assert_eq!(keep.last(), Some(&(n - 1)), "{n} {active}");
            assert!(keep.contains(&active), "{n} {active}: the dash that the person is at is always there");
            assert!(keep.windows(2).all(|pair| pair[0] < pair[1]), "{n} {active}: in order, none twice");
        }
    }
}

#[test]
fn a_stack_of_twenty_or_less_is_not_thinned() {
    assert_eq!(thinned(12, 4, MOST), (0..12).collect::<Vec<_>>());
    assert_eq!(thinned(MOST, 7, MOST), (0..MOST).collect::<Vec<_>>());
    assert_eq!(thinned(3, 1, MOST), vec![0, 1, 2]);
    assert!(thinned(0, 0, MOST).is_empty());
}

// ---- where the person is ---------------------------------------------------------------------------------------------------------

/// The rows of the turns 1 and 2 of `four_turns` (the items 3 to 8) as a list drawn them, each 60 points tall, the first beginning at `top`.
fn rows_from(first: usize, top: f32) -> Vec<(usize, f32, f32)> {
    (0..6).map(|n| (first + n, top + 60.0 * n as f32, top + 60.0 * (n + 1) as f32)).collect()
}

#[test]
fn at_the_end_of_the_list_the_person_is_at_the_last_message_wherever_the_rows_are() {
    let marks = marks_of(&four_turns());
    // The rows in view are those of the turns 1 and 2, and a message of the turn 1 begins right at the line: it is the end that counts.
    assert_eq!(reading_at(&marks, 0, &rows_from(3, 20.0), 21.0, true), Some(3));
    assert_eq!(reading_at(&marks, 0, &[], 21.0, true), Some(3));
}

#[test]
fn the_person_is_at_the_end_of_the_list_when_it_is_not_scrolled_up_or_the_end_is_within_25_points() {
    assert!(at_end(false, None), "a list that follows the end, or that fits, is at its end");
    assert!(at_end(true, Some(0.0)));
    assert!(at_end(true, Some(25.0)), "25 points under the bottom is still the end");
    assert!(!at_end(true, Some(25.5)));
    assert!(!at_end(true, None), "scrolled up, with the last row not drawn: further away than the rows that are built reach");
}

#[test]
fn with_no_row_drawn_yet_the_person_is_at_the_last_message() {
    assert_eq!(reading_at(&marks_of(&four_turns()), 0, &[], 21.0, false), Some(3));
}

#[test]
fn in_the_middle_the_person_is_at_the_last_message_that_begins_at_or_above_the_line() {
    let marks = marks_of(&four_turns());
    // Items 3 to 8 are drawn from 20: the message of the turn 1 (item 3) begins at 20 and that of the turn 2 (item 6) at 200.
    let rows = rows_from(3, 20.0);
    assert_eq!(reading_at(&marks, 0, &rows, 21.0, false), Some(1), "the message of the turn 1 is at the line, the next is a turn away");
    assert_eq!(reading_at(&marks, 0, &rows, 199.0, false), Some(1), "just above the next message the person is still in the turn 1");
    assert_eq!(reading_at(&marks, 0, &rows, 200.0, false), Some(2), "a message that begins at the line is the one that is read");
    assert_eq!(reading_at(&marks, 0, &rows, 330.0, false), Some(2), "past the last row there is no later message that was drawn");
}

#[test]
fn a_message_that_has_just_landed_is_the_one_that_is_read_and_not_the_one_after_it() {
    let marks = marks_of(&four_turns());
    // `reveal` puts the row of a message at a height `landing`; the line is a `SLACK` under it. The message after it is two rows further.
    let landing = 16.0;
    let rows = vec![(2, landing - 30.0, landing), (3, landing, landing + 40.0), (4, landing + 40.0, landing + 70.0), (5, landing + 70.0, landing + 100.0), (6, landing + 100.0, landing + 140.0)];
    assert_eq!(reading_at(&marks, 0, &rows, landing + SLACK, false), Some(1), "the message that landed, not the one that ended the turn before it");
}

#[test]
fn at_the_top_the_person_is_at_the_first_message() {
    let marks = marks_of(&four_turns());
    assert_eq!(reading_at(&marks, 0, &rows_from(0, 16.0), 17.0, false), Some(0));
    // A line above the first message (a note stands over it): the first one, and not nothing.
    assert_eq!(reading_at(&marks, 0, &rows_from(0, 100.0), 17.0, false), Some(0));
}

#[test]
fn a_message_older_than_the_cut_is_above_every_row_that_is_drawn() {
    let marks = marks_of(&four_turns());
    // The Thread was built from item 5, so the messages 0 and 3 have no row; the first row drawn is item 5 and the line is above the
    // message of the turn 2 (item 6): the person is at the last of the messages that were left out.
    assert_eq!(reading_at(&marks, 5, &rows_from(5, 20.0), 21.0, false), Some(1));
    assert_eq!(reading_at(&marks, 5, &rows_from(5, 20.0), 100.0, false), Some(2), "and at the message that was built when the line reaches it");
}

#[test]
fn a_message_before_the_first_row_that_is_drawn_is_above_it() {
    let marks = vec![0, 5, 10, 15, 25];
    // The list is far down: the first row that was drawn is item 14, and the message at item 15 begins at the line.
    let rows: Vec<(usize, f32, f32)> = (14..24).map(|ix| (ix, 20.0 + 60.0 * (ix - 14) as f32, 80.0 + 60.0 * (ix - 14) as f32)).collect();
    assert_eq!(reading_at(&marks, 0, &rows, 100.0, false), Some(3));
}

#[test]
fn a_thread_with_no_messages_has_nobody_at_any_message() {
    assert_eq!(reading_at(&[], 0, &rows_from(0, 16.0), 17.0, false), None);
    assert_eq!(reading_at(&[], 0, &[], 17.0, true), None);
}

#[test]
fn a_thread_fits_on_one_screen_when_its_first_row_and_its_last_are_both_inside_the_list() {
    let inside = vec![(0, 16.0, 80.0), (1, 80.0, 150.0), (2, 150.0, 190.0)];
    assert!(fits_on_screen(0, Some(0), &inside, 0.0, Some(0.0)));
    assert!(!fits_on_screen(0, Some(0), &inside, 0.0, Some(30.0)), "the last row ends under the bottom of the list: there is more than is in view");
    assert!(!fits_on_screen(0, Some(0), &inside, 0.0, None), "the last row was not drawn: it is further away than the rows that are drawn reach");
    assert!(!fits_on_screen(8, Some(0), &inside, 0.0, Some(0.0)), "the earlier items were left out: the Thread is longer than what is drawn");
    assert!(!fits_on_screen(0, Some(0), &[], 0.0, Some(0.0)), "nothing drawn yet says nothing");
    let cut = vec![(0, -40.0, 30.0), (1, 30.0, 150.0)];
    assert!(!fits_on_screen(0, Some(0), &cut, 0.0, Some(0.0)), "a row that begins above the list is a Thread that is longer than the list");
}

#[test]
fn a_first_row_that_begins_under_the_top_of_the_list_is_no_sign_that_the_thread_fits_when_rows_before_it_exist() {
    // The list draws the rows in sight and no others: at the end of a long Thread the first row drawn is the message of the last turn, and
    // it begins a little under the top because the row before it ends above the top. That is not the first row of the Thread.
    let tail = vec![(30, 44.0, 103.0), (31, 103.0, 300.0), (35, 585.0, 593.0)];
    assert!(!fits_on_screen(0, Some(0), &tail, 34.0, Some(0.0)));
    assert!(fits_on_screen(0, Some(30), &tail, 34.0, Some(0.0)), "the same rows are a whole Thread when they are all there is");
    assert!(!fits_on_screen(0, None, &tail, 34.0, Some(0.0)), "a Thread with no row at all has nothing to fit");
}

// ---- when it hides ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_strip_is_not_drawn_in_a_pane_narrower_than_400() {
    // Mended for the owner's call of the third audit (T3-1): the strip used to go under 876, 780 for the column and 2 x (16 + 28 + 4) for its
    // room at both sides. It stands in a narrower pane now (the words give way, `strip_narrow`) and goes only where they would be crowded.
    assert_eq!(NARROWEST, 400.0);
    assert_eq!(hidden_for(12, Some(399.9), false), Some(Hidden::Narrow));
    assert_eq!(hidden_for(12, Some(400.0), false), None, "a pane of exactly 400 has it");
    assert_eq!(hidden_for(12, Some(875.9), false), None, "the pane that used to hide it has it");
    assert_eq!(hidden_for(12, Some(320.0), false), Some(Hidden::Narrow), "the least a pane can be");
    assert_eq!(hidden_for(12, Some(1280.0), false), None, "a wide pane shows it at the pane's edge");
}

#[test]
fn a_message_alone_has_no_strip_and_two_have_one() {
    // Two, as DSH Desktop draws it (the owner's reference): a message and the one to move to. A Thread of one has nowhere to go.
    assert_eq!(LEAST, 2);
    for messages in 0..LEAST {
        assert_eq!(hidden_for(messages, Some(1280.0), false), Some(Hidden::Few), "{messages} messages");
    }
    assert_eq!(hidden_for(2, Some(1280.0), false), None, "two is the first that is drawn");
    assert_eq!(hidden_for(2, Some(NARROWEST), false), None, "and in the narrowest pane that has a strip");
    assert_eq!(hidden_for(2, Some(NARROWEST - 0.1), false), Some(Hidden::Narrow), "and not in a pane that is narrower than that");
    assert_eq!(hidden_for(2, Some(1280.0), true), Some(Hidden::Fits), "two that are all in view have nothing to move through, as any others");
}

#[test]
fn a_pane_with_no_thread_in_it_has_no_strip() {
    // A Terminal pane has no conversation (`chat()` is none there): no items, so no messages, and `Few` says so.
    let none: Vec<Item> = Vec::new();
    assert_eq!(hidden_for(marks_of(&none).len(), Some(1280.0), false), Some(Hidden::Few));
}

#[test]
fn a_thread_that_fits_on_one_screen_has_no_strip() {
    assert_eq!(hidden_for(5, Some(1280.0), true), Some(Hidden::Fits));
    assert_eq!(hidden_for(5, Some(1280.0), false), None);
}

#[test]
fn a_pane_that_has_not_been_measured_yet_draws_nothing_so_that_a_narrow_one_never_flashes_it() {
    assert_eq!(hidden_for(12, None, false), Some(Hidden::Unmeasured));
    assert_eq!(hidden_for(1, None, false), Some(Hidden::Few), "too few messages is the first thing said");
    assert_eq!(hidden_for(2, None, false), Some(Hidden::Unmeasured), "and two are enough to wait for the measure");
}

// ---- what a row says ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_row_of_his_says_the_first_two_lines_of_his_message_with_a_dot_between_them() {
    // The end of the first line run into the start of the second read as one sentence (`...the chat_tools key It must read...`): the
    // pins said the two lines "run together" and now say where one ends and the other begins.
    assert_eq!(your_words("  fix the failing test\n\n  in src/lib.rs\nand then the third line", &[]), "fix the failing test \u{b7} in src/lib.rs");
    assert_eq!(your_words("one\n two   three", &[]), "one \u{b7} two three");
    assert_eq!(your_words("  one   line  ", &[]), "one line", "a message of one line has no dot");
}

#[test]
fn a_row_keeps_at_most_160_characters_of_a_message() {
    let long = "word ".repeat(200);
    let words = your_words(&long, &[]);
    assert_eq!(words.chars().count(), 160);
    assert!(your_words(&"x".repeat(5_000), &[]).chars().count() <= 160, "one long word is cut as well");
    let two = your_words(&format!("{}\n{}", "a".repeat(150), "b".repeat(50)), &[]);
    assert_eq!(two.chars().count(), 160, "the dot and the second line are cut with the rest: {two}");
    assert!(two.contains(" \u{b7} b"), "{two}");
    assert!(!your_words(&format!("{}\nsecond", "a".repeat(200)), &[]).contains('\u{b7}'), "a first line that fills the row leaves no room for a second");
}

#[test]
fn a_message_with_no_words_says_what_went_along_with_it() {
    let picture = vec!["/tmp/shot.png".to_string()];
    assert_eq!(your_words("", &picture), "Image");
    assert_eq!(your_words("  \n ", &picture), "Image", "blanks are no words");
    assert_eq!(your_words("", &["/tmp/a.PNG".to_string(), "/tmp/b.jpg".to_string()]), "2 images");
    assert_eq!(your_words("", &["/tmp/notes.txt".to_string()]), "1 attached file");
    assert_eq!(your_words("", &["/tmp/shot.png".to_string(), "/tmp/notes.txt".to_string()]), "2 attached files");
    assert_eq!(your_words("", &[]), "Empty message");
    assert_eq!(your_words("look at this", &picture), "look at this", "words are said first and a file's name never");
}

#[test]
fn a_row_of_an_answer_has_the_marks_of_its_words_taken_off() {
    assert_eq!(answer_words("## The plan\n\nRun **cargo test** first, then `cargo clippy`.\nLast line."), "The plan \u{b7} Run cargo test first, then cargo clippy.");
    assert_eq!(answer_words("This is *very* __important__, see > quoted"), "This is very important, see > quoted");
    assert_eq!(answer_words("> a quote\nand a line"), "a quote \u{b7} and a line");
}

#[test]
fn a_row_of_an_answer_that_begins_with_code_has_no_fence_and_no_language_word() {
    // The code is a block of its own: what is said under it is not run on to it.
    let words = answer_words("```rust\npub fn load() {}\n```\nThen call it.");
    assert_eq!(words, "pub fn load() {}");
    assert!(!words.contains("```") && !words.contains("rust"), "{words}");
    assert_eq!(answer_words("~~~python\nprint(1)\n~~~"), "print(1)");
}

#[test]
fn a_row_of_a_very_long_answer_reads_only_as_far_as_it_needs() {
    let long = format!("{}\n{}", "A first line. ".repeat(10_000), "x".repeat(100_000));
    // What it costs is the work of this thread, which is its CPU clock and not the wall's: a process that is not run for seconds moves the
    // wall clock for nothing.
    let began = crate::testkit::mutate::thread_cpu_time();
    let words = answer_words(&long);
    let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(began);
    assert!(words.chars().count() <= 160 && words.starts_with("A first line."), "{words}");
    assert!(took < std::time::Duration::from_millis(50), "a row of 140 KB took {took:?} of CPU time: the whole text was read");
}

// ---- the strip's geometry --------------------------------------------------------------------------------------------------------

#[test]
fn a_press_on_the_frame_is_nearest_to_the_dash_whose_cell_it_is_in_and_never_off_the_ends() {
    // The first dash's cell begins under the room above it (6 points) and each cell is 11 high.
    assert_eq!(nearest(0.0, 5), 0, "above the first dash is the first");
    assert_eq!(nearest(6.0 + 10.9, 5), 0);
    assert_eq!(nearest(6.0 + 11.0, 5), 1, "the next cell begins 11 points on");
    assert_eq!(nearest(6.0 + 11.0 * 3.0 + 5.5, 5), 3);
    assert_eq!(nearest(1000.0, 5), 4, "under the last is the last");
    assert_eq!(nearest(-8.0, 5), 0);
    assert_eq!(nearest(30.0, 0), 0, "no dash at all is not an index out of range");
}

#[test]
fn a_press_on_a_stack_of_two_goes_to_the_first_above_the_middle_of_the_frame_and_to_the_second_under_it() {
    // The frame of two is 34 points: 6 over the first dash, a cell of 11 for each, 6 under the second.
    assert_eq!(nearest(0.0, 2), 0);
    assert_eq!(nearest(6.0 + 10.9, 2), 0, "the lower edge of the first cell is the first");
    assert_eq!(nearest(6.0 + 11.0, 2), 1, "and the next point is the second");
    assert_eq!(nearest(frame_height(2), 2), 1, "the foot of the frame is the second, never a third that is not there");
    assert_eq!(nearest(1000.0, 2), 1);
}

#[test]
fn the_frame_is_as_high_as_its_dashes_and_the_room_over_the_first_and_under_the_last() {
    assert_eq!(frame_height(12), 12.0 * 11.0 + 12.0);
    assert_eq!(frame_height(3), 45.0);
    assert_eq!(frame_height(LEAST), 34.0, "the smallest frame is the one of two dashes, and it is still more than the 24 points of a control");
}

#[test]
fn a_low_room_holds_fewer_dashes_but_never_fewer_than_three_or_more_than_twenty() {
    assert_eq!(fit_most(900.0), 20);
    assert_eq!(fit_most(284.0), 20, "twenty dashes and the air above and under them");
    assert_eq!(fit_most(200.0), 14);
    assert_eq!(fit_most(60.0), 3, "a room that is hardly there still gets the least that a stack that is cut is drawn with");
    assert_eq!(fit_most(0.0), 3);
}

#[test]
fn a_stack_of_two_is_drawn_whole_at_any_height_and_a_longer_one_is_never_cut_to_fewer_than_it_can_keep() {
    // A Thread of `LEAST` messages is never thinned: both dashes, whether the room holds a hundred or none.
    for height in [0.0, 30.0, 60.0, 200.0, 900.0] {
        for active in 0..LEAST {
            assert_eq!(thinned(LEAST, active, fit_most(height)), vec![0, 1], "{height} points, at {active}");
        }
    }
    // A longer one in a room that hardly holds one keeps the first, the last and the one that is read. `thinned` gives every dash back when it
    // is asked for fewer than it can keep, so a `fit_most` that fell to `LEAST` would draw all ten dashes into a room that holds none.
    let keep = thinned(10, 4, fit_most(0.0));
    assert_eq!(keep.len(), 3, "{keep:?}");
    assert!(keep.contains(&0) && keep.contains(&9) && keep.contains(&4), "{keep:?}");
}

#[test]
fn a_dash_is_lighter_for_the_message_that_is_read_and_all_of_them_are_while_the_pointer_is_in_the_column() {
    // Mended for T3-7: the levels are a function of the scheme now (`levels`), and the rest level is no longer 0.14 (`rest < 0.2` said that the
    // strip was out of the way: it was out of sight, 1.4 to 1). The order is what is left to say here; `strip_levels` has the contrast.
    let theme = Theme::new(Appearance::Dark);
    let (rest, read, pointed, pointed_read) = (levels(theme).of(false, false), levels(theme).of(false, true), levels(theme).of(true, false), levels(theme).of(true, true));
    assert!(rest < pointed && pointed < read && read < pointed_read, "{rest} {pointed} {read} {pointed_read}");
}

// ---- the panel ---------------------------------------------------------------------------------------------------------------------

#[test]
fn the_panels_list_is_as_tall_as_its_rows_up_to_what_the_room_leaves_air_for_and_never_less_than_one_row() {
    assert_eq!(body_height(3, 700.0), 3.0 * ROW_H, "a few messages are as many rows, and the panel is no taller");
    assert_eq!(body_height(0, 700.0), ROW_H, "nothing to list still leaves a row's height, so that the panel is not a sliver");
    let long = body_height(500, 700.0);
    assert!(long < 700.0 - 112.0 && long > 6.0 * ROW_H, "500 messages fill what the room leaves and no more: {long}");
    assert!(HEAD + long + 2.0 * S1 + 112.0 <= 700.0 + 0.5, "the panel with its head leaves 112 points of air in the room: {long}");
    assert!(body_height(500, 300.0) >= 200.0 - HEAD - 2.0 * S1, "a low room still gets a list of a few rows, and the panel then goes past its edges");
    assert!(body_height(500, 900.0) > body_height(500, 700.0), "a taller room gives more of the list");
}

#[test]
fn the_words_of_a_row_can_be_read_on_the_panels_ground_in_every_colour_scheme() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ground = design::fill(&theme, Tone::Floating);
        let ratio = contrast(words_on(theme), ground);
        assert!(ratio >= READABLE, "{}: the words of a row are {ratio:.2} to 1 on the panel (least {READABLE})", scheme.name);
    }
}

#[test]
fn the_agents_tab_is_shown_only_where_the_agent_has_an_answer_to_list_and_otherwise_the_persons_own() {
    assert_eq!(tab_shown(Tab::Agent, 3), Tab::Agent);
    assert_eq!(tab_shown(Tab::You, 3), Tab::You);
    assert_eq!(tab_shown(Tab::Agent, 0), Tab::You, "no answer to list: the list is his own, whatever was asked for");
    assert_eq!(Tab::default(), Tab::You, "the panel opens on his own messages");
}

#[test]
fn the_panel_is_made_tall_for_the_longer_of_its_two_lists_so_that_a_press_on_a_tab_does_not_move_it() {
    assert_eq!(panel_rows(12, 24), 24);
    assert_eq!(panel_rows(24, 12), 24);
    assert_eq!(panel_rows(5, 0), 5, "no answers: the person's own list alone");
}

#[test]
fn the_dash_that_is_read_is_three_to_one_against_the_pane_in_every_scheme_and_plain_with_the_pointer_on_the_strip() {
    // Mended for T3-7: this said, too, that the others are at most 1.7 to 1 at rest ("out of the way"); they are 3 to 1 now (`strip_levels`).
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ground = pane(theme);
        let read = contrast(ink(theme, levels(theme).of(false, true)), ground);
        assert!(read >= 3.0, "{}: the dash that is read is {read:.2} to 1 on the pane (least 3)", scheme.name);
        assert!(contrast(ink(theme, levels(theme).of(true, true)), ground) >= 7.0, "{}: and the one that is read, with the pointer on the strip, is plain", scheme.name);
    }
}

#[test]
fn a_row_of_an_answer_says_the_words_and_not_the_marks_of_a_list_or_a_quote() {
    // A row stops at the end of the first paragraph (a blank line): the list that follows is not run on to the sentence before it.
    assert_eq!(answer_words("Here is what I found.\n\n- The build runs the tests twice.\n- The cache key ignores the lock file."), "Here is what I found.");
    assert_eq!(answer_words("- The build runs the tests twice.\n- The cache key ignores the lock file.\n- A third."), "The build runs the tests twice. \u{b7} The cache key ignores the lock file.");
    assert_eq!(answer_words("1. First, read it.\n2. Then run it."), "First, read it. \u{b7} Then run it.");
    assert_eq!(answer_words("> A quoted line\n\nand the reply"), "A quoted line");
    assert_eq!(answer_words("3.14 is pi, and -5 is cold."), "3.14 is pi, and -5 is cold.", "a number that is no mark stays");
    assert_eq!(answer_words("-\n\nA line after a lone mark"), "A line after a lone mark");
}

#[test]
fn a_block_of_code_never_joins_the_sentence_before_it() {
    // The audit's row: `...only there. pub fn load() -> Config {`.
    let sentence = "Loads it once, then keeps it only there.";
    assert_eq!(answer_words(&format!("{sentence}\n\n```rust\npub fn load() -> Config {{\n    todo!()\n}}\n```")), sentence);
    assert_eq!(answer_words(&format!("{sentence}\n```rust\npub fn load() -> Config {{\n```")), sentence, "a fence right under the sentence ends it too");
    assert_eq!(answer_words(&format!("{sentence}\n~~~\nprint(1)\n~~~")), sentence);
    // What the code says is said when nothing is said before it, two lines of it at the most.
    assert_eq!(answer_words("```rust\nfn a() {}\nfn b() {}\nfn c() {}\n```"), "fn a() {} \u{b7} fn b() {}");
    // An unshut fence (the text is cut where it is read) is code to its end.
    assert_eq!(answer_words("```rust\nfn a() {}"), "fn a() {}");
}

#[test]
fn a_heading_is_said_with_the_paragraph_under_it_and_never_with_a_block_of_code() {
    assert_eq!(answer_words("## Result\n\nThe tests pass."), "Result \u{b7} The tests pass.");
    assert_eq!(answer_words("## Result\nThe tests pass.\n\nAnd more."), "Result \u{b7} The tests pass.");
    assert_eq!(answer_words("## Steps\n\n1. Read it.\n2. Run it."), "Steps \u{b7} Read it.");
    assert_eq!(answer_words("## Code\n\n```rust\nfn main() {}\n```"), "Code", "the code under a heading is not its words");
    assert_eq!(answer_words("## Only a title"), "Only a title");
}

#[test]
fn an_answer_with_nothing_but_a_fence_or_marks_has_no_row() {
    assert_eq!(answer_words("```\n```"), "");
    assert_eq!(answer_words("```rust\n\n```"), "");
    assert_eq!(answer_words("-\n\n*\n\n>"), "");
    assert_eq!(answer_words("  \n\n "), "");
}
