//! The show of fireworks as logic, with no window: the table is a second a burst and never more than two alive, a burst blooms as it should and goes, a burst that falls on the words is quiet, one show goes at
//! a time and ends, the word "merged" in what the agent said at the end of a turn and the merge of a pull request set one off only while the person has not turned that off, and a merge that no room saw waits for the
//! first room that is drawn.

use super::*;
use super::super::sound::{self, prefs};
use crate::chat::How;

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: String::new(), secs: 3 }
}

#[test]
fn the_bursts_go_off_a_second_apart_one_after_another_and_the_last_ends_with_the_show() {
    // Not more than one flash in a second, for the person who is sensitive to it (the table's own rule, held here for any table that replaces it).
    for pair in BURSTS.windows(2) {
        assert!(pair[1].delay - pair[0].delay >= 1.0, "{pair:?}");
    }
    assert_eq!(BURSTS[0].delay, 0.0);
    let last = BURSTS[BURSTS.len() - 1];
    assert!(last.delay + BLOOM_SECONDS <= SHOW_SECONDS, "the last burst is over by the end of the show");
    assert!(SHOW_SECONDS - (last.delay + BLOOM_SECONDS) < 1.0, "and the show does not go on empty for long");
    for burst in BURSTS {
        assert!(burst.x > 0.0 && burst.x < REF_WIDTH && burst.y > 0.0 && burst.y < REF_HEIGHT, "{burst:?} is in the room it is laid for");
        assert!((0.0..360.0).contains(&burst.hue) && burst.size > 0.0);
    }
    // Never more than two bursts alive together, at any moment of the show.
    let mut most = 0;
    for step in 0..=(SHOW_SECONDS * 100.0) as u32 {
        let alive = BURSTS.iter().filter(|burst| bloom(step as f32 / 100.0 - burst.delay).is_some()).count();
        most = most.max(alive);
    }
    assert_eq!(most, 2);
}

#[test]
fn a_burst_opens_fast_reaches_its_size_at_two_thirds_and_is_gone_with_its_colour_by_the_end() {
    assert_eq!(bloom(-0.001), None, "not begun");
    assert_eq!(bloom(BLOOM_SECONDS + 0.001), None, "over");
    assert_eq!(bloom(f32::NAN), None);
    assert_eq!(bloom(f32::INFINITY), None);
    let start = bloom(0.0).unwrap();
    assert_eq!((start.scale, start.opacity), (0.0, 0.0));
    let up = bloom(BLOOM_SECONDS * 0.12).unwrap();
    assert!((up.opacity - 1.0).abs() < 1e-5, "its colour is whole at an eighth of its life: {up:?}");
    let full = bloom(BLOOM_SECONDS * 0.65).unwrap();
    assert!((full.scale - 1.0).abs() < 1e-5, "its size is whole at 65% of its life: {full:?}");
    let end = bloom(BLOOM_SECONDS).unwrap();
    assert!((end.scale - 1.12).abs() < 1e-5 && end.opacity.abs() < 1e-5, "{end:?}");
    // It never shrinks and its colour never comes back once it has begun to go.
    let mut last = start;
    let mut going = false;
    for step in 1..=170 {
        let now = bloom(step as f32 / 100.0).unwrap();
        assert!(now.scale >= last.scale - 1e-6, "step {step}: {last:?} then {now:?}");
        assert!((0.0..=1.0).contains(&now.opacity));
        if now.opacity < last.opacity - 1e-6 {
            going = true;
        }
        assert!(!going || now.opacity <= last.opacity + 1e-6, "step {step}: the colour comes back");
        last = now;
    }
    assert!(going);
}

#[test]
fn a_burst_is_eighteen_spokes_alternately_long_and_short_that_start_from_the_core() {
    let all = spokes(100.0);
    assert_eq!(all.len(), 18);
    for (index, (angle, from, to)) in all.iter().enumerate() {
        assert!((from - 18.0).abs() < 1e-4, "every spoke begins at 0.18 of the size: {from}");
        let reach = if index % 2 == 0 { 100.0 } else { 72.0 };
        assert!((to - reach).abs() < 1e-3, "spoke {index} reaches {to}");
        let expected = index as f32 * std::f32::consts::TAU / 18.0 - std::f32::consts::FRAC_PI_2;
        assert!((angle - expected).abs() < 1e-5, "spoke {index} points to {angle}");
    }
    assert!((all[0].0 + std::f32::consts::FRAC_PI_2).abs() < 1e-5, "the first is straight up");
    const { assert!(CORE < SPOKE_FROM, "the core is inside where the spokes begin") };
    assert_eq!(spokes(0.0)[3], (all[3].0, 0.0, 0.0), "a burst of no size has spokes of none");
}

#[test]
fn the_colour_is_dark_enough_over_a_pale_look_and_light_enough_over_a_dark_one() {
    let pale = ink(48.0, false, 1.0);
    let dark = ink(48.0, true, 1.0);
    assert!(pale.l < 0.5 && dark.l > 0.5, "{pale:?} {dark:?}");
    assert_eq!(pale.h, dark.h);
    assert!((ink(-30.0, false, 1.0).h - 330.0 / 360.0).abs() < 1e-5, "a hue below zero comes round");
    assert!((ink(390.0, false, 1.0).h - 30.0 / 360.0).abs() < 1e-5, "and one past a turn");
    assert_eq!(ink(10.0, true, 3.0).a, 1.0);
    assert_eq!(ink(10.0, true, -1.0).a, 0.0);
}

#[test]
fn a_burst_that_falls_on_the_words_is_quiet_and_one_in_the_margin_is_whole() {
    let (width, column) = (1600.0, 780.0);
    let (left, right) = ((width - column) / 2.0, (width + column) / 2.0);
    assert_eq!(under_words(10.0, 300.0, width, column, None), 1.0, "the far margin");
    assert_eq!(under_words(width - 10.0, 300.0, width, column, None), 1.0);
    assert!((under_words(width / 2.0, 300.0, width, column, None) - UNDER_WORDS).abs() < 1e-6, "the middle of the column");
    assert!((under_words(left, 300.0, width, column, None) - UNDER_WORDS).abs() < 1e-6 && (under_words(right, 300.0, width, column, None) - UNDER_WORDS).abs() < 1e-6, "the column's edge");
    // The way in is smooth: it only ever goes down toward the column, and never below the quiet level.
    let mut last = 1.0;
    for step in 0..=(left as i32) {
        let now = under_words(step as f32, 300.0, width, column, None);
        assert!(now <= last + 1e-6 && now >= UNDER_WORDS - 1e-6, "x {step}: {last} then {now}");
        last = now;
    }
    // A pane too narrow for margins is all column, and a number that is not one is quiet and not loud.
    assert!((under_words(100.0, 300.0, 600.0, 780.0, None) - UNDER_WORDS).abs() < 1e-6);
    assert!((under_words(f32::NAN, 300.0, width, column, None) - UNDER_WORDS).abs() < 1e-6);
    assert!((under_words(width / 2.0, f32::NAN, width, column, Some((300.0, 600.0))) - UNDER_WORDS).abs() < 1e-6);
}

#[test]
fn in_the_empty_room_only_the_block_of_the_field_is_quiet_and_above_and_under_it_a_burst_is_whole() {
    let (width, column) = (1600.0, 780.0);
    let band = Some((360.0, 540.0));
    let middle = width / 2.0;
    assert_eq!(under_words(middle, 40.0, width, column, band), 1.0, "the burst at the top of the table's room is whole over the empty room");
    assert_eq!(under_words(middle, 860.0, width, column, band), 1.0, "and one at the foot");
    assert!((under_words(middle, 450.0, width, column, band) - UNDER_WORDS).abs() < 1e-6, "the block itself is quiet");
    assert!((under_words(middle, 360.0, width, column, band) - UNDER_WORDS).abs() < 1e-6 && (under_words(middle, 540.0, width, column, band) - UNDER_WORDS).abs() < 1e-6, "to the block's edge");
    // The step to the block is smooth, from above and from under, and never louder than whole or quieter than the quiet level.
    let mut last = 1.0;
    for step in 0..=360 {
        let now = under_words(middle, step as f32, width, column, band);
        assert!(now <= last + 1e-6 && now >= UNDER_WORDS - 1e-6, "y {step}: {last} then {now}");
        last = now;
    }
    // Beside the block's column nothing is quiet at any height, and the whole-height column is the same at every height.
    assert_eq!(under_words(10.0, 450.0, width, column, band), 1.0);
    assert!((under_words(middle, 40.0, width, column, None) - UNDER_WORDS).abs() < 1e-6);
}

#[test]
fn one_show_goes_at_a_time_for_seven_seconds_and_then_another_may_begin() {
    forget_show();
    assert_eq!(going(5.0), None, "none is going");
    assert!(start(10.0));
    assert_eq!(going(10.0), Some(0.0));
    assert!(!start(11.0), "one goes already: the second is not made");
    assert_eq!(going(11.0), Some(1.0), "and the first goes on as it was");
    let near_end = going(16.99).unwrap();
    assert!((near_end - 6.99).abs() < 1e-3);
    assert_eq!(going(17.0), None, "seven seconds are over");
    assert!(start(17.0), "and another may begin");
    assert_eq!(going(17.5), Some(0.5));
    // A clock that went back (it never does) is no show.
    assert_eq!(going(3.0), None);
    forget_show();
}

#[test]
fn a_merge_sets_one_off_by_itself_only_while_the_person_has_not_turned_that_off() {
    forget_show();
    prefs::use_folder(None);
    assert!(prefs::get().fireworks_auto, "on until it is turned off");
    assert!(on_merge(), "the first merge sets one off");
    assert!(!on_merge(), "one goes already");
    forget_show();
    prefs::change(|choice| choice.fireworks_auto = false);
    assert!(!on_merge(), "turned off: none, however many are merged");
    assert_eq!(going(super::super::sound::now()), None);
    // The command still starts one by hand.
    assert!(start(super::super::sound::now()));
    forget_show();
    prefs::change(|choice| choice.fireworks_auto = true);
    assert!(on_merge());
    forget_show();
    prefs::use_folder(None);
}

#[test]
fn the_word_is_merged_whole_and_in_any_case_and_no_other_word_that_has_it_inside() {
    for text in ["merged", "Merged.", "The branch was merged into main", "(merged)", "MERGED!", "it is merged\nnow", "pull request #12 merged-in", "\u{fc}ber merged"] {
        assert!(has_the_word(text), "{text:?} has the word");
    }
    for text in ["", "unmerged", "emerged", "merged_branch", "premerged", "mergedx", "merge", "mer ged", "submerged water", "merge d", "m\u{e9}rged", "merged1", "1merged"] {
        assert!(!has_the_word(text), "{text:?} has not the word");
    }
}

#[test]
fn a_turn_that_ends_with_the_word_in_what_the_agent_said_sets_a_show_off_once() {
    let mut word = Word::default();
    // A Thread that was loaded with a history that has the word says nothing: the first look is the history.
    let history = vec![user(), said("it was merged yesterday"), footer(How::Fine)];
    assert!(!word.look(&history, true), "the first look has nothing new");
    // A turn that comes: the message, the words, and the footer that ends it.
    let mut rows = history.clone();
    rows.push(user());
    assert!(!word.look(&rows, true), "a message sent is no ending");
    rows.push(said("Done, the pull request is merged."));
    assert!(!word.look(&rows, true), "the words came and the turn has not ended: the original looks at each block, this looks at a turn when it ends");
    rows.push(footer(How::Fine));
    assert!(word.look(&rows, true), "the turn ended with the word in it");
    assert!(!word.look(&rows, true), "the same rows are not read again");
    // A turn that failed counts as well: what was said is what was said.
    rows.extend([user(), said("merged"), footer(How::Failed)]);
    assert!(word.look(&rows, true));
}

#[test]
fn only_what_the_agent_said_in_the_turn_that_ended_is_read() {
    let mut word = Word::default();
    let mut rows = vec![user(), said("one"), footer(How::Fine)];
    assert!(!word.look(&rows, true));
    // The word in what the person said, in a thought, or in an earlier turn is no word of this turn.
    rows.extend([Item::User { text: "has it been merged?".into(), queued: false, files: Vec::new() }, Item::Thought("merged, perhaps".into()), said("not yet"), footer(How::Fine)]);
    assert!(!word.look(&rows, true), "the person's word and a thought are not what the agent said");
    rows.extend([user(), said("fine"), footer(How::Fine)]);
    assert!(!word.look(&rows, true));
    // Two turns that ended between two looks tell once, and the one that has the word is enough.
    rows.extend([user(), said("a"), footer(How::Fine), user(), said("it merged"), footer(How::Stopped)]);
    assert!(word.look(&rows, true));
}

#[test]
fn a_history_that_came_at_once_a_shorter_list_and_a_list_with_no_end_say_nothing() {
    let mut word = Word::default();
    let turn = |said_words: &str| vec![user(), said(said_words), footer(How::Fine)];
    assert!(!word.look(&turn("one"), true));
    // A flood of rows (a session read again) is a history, however much of it has the word.
    let mut flood: Vec<Item> = Vec::new();
    for _ in 0..12 {
        flood.extend(turn("merged"));
    }
    assert!(flood.len() > MOST_NEW);
    assert!(!word.look(&flood, true), "a history that came all at once");
    // A list that is shorter than it was (a history cut, `/new`) says nothing, and what comes after it is read from there.
    assert!(!word.look(&turn("short"), true));
    let mut rows = turn("short");
    rows.extend([user(), said("merged")]);
    assert!(!word.look(&rows, true), "no footer yet");
    rows.push(footer(How::Fine));
    assert!(word.look(&rows, true));
}

#[test]
fn a_merge_that_no_room_saw_waits_for_the_first_room_that_is_drawn_and_is_let_go_after_ten_minutes() {
    forget_show();
    prefs::use_folder(None);
    let before = sound::now();
    assert!(on_merge_unseen());
    assert_eq!(going(before + 1.0), None, "nothing is drawn while no room is");
    begin_waiting(before + 5.0);
    assert_eq!(going(before + 5.0), Some(0.0), "the first room that is drawn has it");
    begin_waiting(before + 8.0);
    assert_eq!(going(before + 8.0), Some(3.0), "what waited is let go: the show is not begun again, it goes on as it was");
    forget_show();
    // One that waited too long is no news.
    assert!(on_merge_unseen());
    begin_waiting(sound::now() + WAITS_AT_MOST + 5.0);
    assert_eq!(going(sound::now() + WAITS_AT_MOST + 5.0), None);
    forget_show();
    // Turned off: nothing waits.
    prefs::change(|choice| choice.fireworks_auto = false);
    assert!(!on_merge_unseen());
    begin_waiting(sound::now() + 1.0);
    assert_eq!(going(sound::now() + 1.0), None);
    prefs::use_folder(None);
    forget_show();
}

#[test]
fn rows_that_come_while_the_agent_is_not_up_are_a_history_and_say_nothing_when_it_comes_up() {
    let mut word = Word::default();
    assert!(!word.look(&[], false));
    let mut rows = Vec::new();
    // A session that loads in pieces, each of a turn: a few rows at a time, the word in every turn of it.
    for _ in 0..3 {
        rows.extend([user(), said("it was merged"), footer(How::Fine)]);
        assert!(!word.look(&rows, false), "a history that loads says nothing");
    }
    assert!(!word.look(&rows, true), "the agent is up and nothing is new");
    rows.extend([user(), said("done, merged"), footer(How::Fine)]);
    assert!(word.look(&rows, true), "the first turn after it is read as any other");
}

#[test]
fn a_merge_that_the_agent_announced_a_moment_ago_is_not_shown_a_second_time() {
    forget_show();
    prefs::use_folder(None);
    let before = sound::now();
    assert!(on_merge(), "the word began a show");
    assert!(!on_merge_unseen(), "the Board reads the same merge: nothing waits for it");
    begin_waiting(before + 9.0);
    assert_eq!(going(before + 9.0), None, "and when that show is over no second one begins");
    // A merge that is read long after is another merge.
    assert!(wait_at(before + SAME_MERGE + 1.0));
    begin_waiting(before + SAME_MERGE + 2.0);
    assert_eq!(going(before + SAME_MERGE + 2.0), Some(0.0));
    // A show that began by itself while one waited is the one that waited: nothing is left to begin after it.
    forget_show();
    assert!(on_merge_unseen());
    assert!(start(sound::now() + 1.0));
    assert!(WAITING.with(Cell::get).is_none(), "a show that began took what waited");
    prefs::use_folder(None);
    forget_show();
}
