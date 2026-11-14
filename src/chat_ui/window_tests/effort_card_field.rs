//! The fill of the effort track as a field of characters (`chat_ui::effort_card::glyph_fill`, `design49_effort_ascii_track`, the owner's words of 2026-11-14): the
//! characters stand at every stop but the first, thicken towards the handle, never stand past it, and are still where nothing changes; a change of level plays a
//! wave of characters for `WAVE_DURATION` and the card asks for frames only until it ends, and only where the wave is seen (motion is wanted, the window is in
//! front). The test text system lays out no glyphs, so these read the lines of characters that the painter handed to the text system (`effort_card::field_drawn`),
//! and time goes by on the executor's clock a refresh of 8 ms at a time, as it does for `effort_card_frames`.

use super::effort_card_frames::{STEP, bring_to_front, card_open, confirm, key, pass};
use super::*;
use crate::chat_ui::effort_card::{GLYPH_PITCH, HANDLE, WAVE_DURATION, frames_asked, field_cols, field_drawn, x_of};
use crate::vendors::effort_look::Ramp;
use crate::widgets;
use std::time::Duration;

/// The width of the track inside the card (the card is 288 points wide and has 12 of padding on each side).
const TRACK: f32 = 264.0;
/// Claude's own ramp, the one that the card these tests open draws.
const RAMP: Ramp = Ramp::Blocks;
/// Claude's five levels, from the first stop to the top one.
const LEVELS: [&str; 5] = ["default", "low", "medium", "high", "max"];

/// The lines of characters that the last frame drew.
fn lines_now() -> Vec<String> {
    field_drawn().expect("the field is drawn")
}

/// How many cells of the lines have a character in them.
fn inked(lines: &[String]) -> usize {
    lines.iter().flat_map(|line| line.chars()).filter(|&ch| ch != ' ').count()
}

/// The right end of the characters, in points from the left end of the track: the end of the last cell that has one, in either row (the second row stands
/// half a column to the right of the first).
fn right_end(lines: &[String]) -> f32 {
    lines
        .iter()
        .enumerate()
        .flat_map(|(row, line)| line.chars().enumerate().filter(|&(_, ch)| ch != ' ').map(move |(col, _)| (col + 1) as f32 * GLYPH_PITCH + if row % 2 == 1 { GLYPH_PITCH / 2.0 } else { 0.0 }))
        .fold(0.0, f32::max)
}

/// Asks the card to go to `level` the way a key does, and has the agent say it took it.
fn go(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, key_name: &str, level: &str) {
    key(cx, handle, key_name);
    confirm(cx, terminal, level);
}

/// How many frames the card asked for while `span` went by.
fn frames_in(cx: &mut TestAppContext, handle: AnyWindowHandle, span: Duration) -> u32 {
    let before = frames_asked();
    pass(cx, handle, span);
    frames_asked() - before
}

/// The lines of characters at each of the next `steps` refreshes.
fn frames_of(cx: &mut TestAppContext, handle: AnyWindowHandle, steps: usize) -> Vec<Vec<String>> {
    (0..steps)
        .map(|_| {
            pass(cx, handle, STEP);
            lines_now()
        })
        .collect()
}

fn shut(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_fill_is_a_field_of_characters_at_every_stop_but_the_first_and_there_are_more_of_them_the_higher_the_handle_and_none_stands_past_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "default");
    pass(cx, handle, Duration::from_millis(700));
    let mut counts = Vec::new();
    for (stop, level) in LEVELS.iter().enumerate() {
        if stop > 0 {
            go(cx, handle, &terminal, "right", level);
            pass(cx, handle, Duration::from_millis(1400));
        }
        let lines = lines_now();
        assert_eq!(lines.len(), 2, "two rows of characters at {level}");
        assert!(lines.iter().all(|line| line.chars().count() == field_cols(TRACK)), "{} columns in each row at {level}: {lines:?}", field_cols(TRACK));
        let allowed = RAMP.chars();
        assert!(lines.iter().flat_map(|line| line.chars()).all(|ch| ch == ' ' || allowed.contains(&ch)), "only the characters of Claude's ramp stand in the field at {level}: {lines:?}");
        // Nothing stands under the handle or past it: the field ends before its body.
        let handle_x = x_of(stop as f32 / 4.0, TRACK);
        assert!(right_end(&lines) <= handle_x - HANDLE / 2.0 + 0.01, "{level}: the characters reach {} and the handle's body begins at {}", right_end(&lines), handle_x - HANDLE / 2.0);
        counts.push(inked(&lines));
    }
    assert_eq!(counts[0], 0, "at the first stop there is no fill, so no characters: {counts:?}");
    assert!(counts.windows(2).all(|pair| pair[1] > pair[0]), "the higher the handle, the more characters stand in the field: {counts:?}");
    // At the top stop the dark ground of the show took the place of the strip, and the characters stay: the show plays over them.
    assert!(crate::chat_ui::effort_card::drawn().is_some(), "the show of the top stop is drawn");
    assert!(counts[4] > counts[3], "the field stands under the show at the top stop: {counts:?}");
    shut(cx, handle);
}

#[gpui_kit::test]
fn the_characters_thicken_towards_the_handle_the_heavy_ones_stand_next_to_it_and_the_far_end_is_thin(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "high");
    pass(cx, handle, Duration::from_millis(700));
    let lines = lines_now();
    let weight = |range: std::ops::Range<usize>| -> f32 {
        let cells: Vec<char> = lines.iter().flat_map(|line| line.chars().skip(range.start).take(range.len())).collect();
        cells.iter().map(|&ch| crate::chat_ui::effort_card::weight_of(RAMP, ch)).sum::<f32>() / cells.len() as f32
    };
    let ends = (right_end(&lines) / GLYPH_PITCH) as usize;
    assert!(ends >= 15, "the field of the fourth stop is some columns long: {ends}");
    let (far, middle, near) = (weight(0..ends / 3), weight(ends / 3..2 * ends / 3), weight(2 * ends / 3..ends));
    assert!(far < middle && middle < near, "the weight rises towards the handle: {far} {middle} {near}");
    assert!(far < 0.3 && near > 0.6, "thin at the far end and heavy at the handle: {far} {near}");
    shut(cx, handle);
}

#[gpui_kit::test]
fn a_change_of_level_plays_a_wave_of_characters_that_settles_and_the_card_asks_for_frames_only_until_it_ends(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "low");
    pass(cx, handle, Duration::from_millis(900));
    let at_rest = lines_now();
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "a field that is not changing is one still grid and asks for no frame");
    assert_eq!(lines_now(), at_rest, "and it does not change");

    go(cx, handle, &terminal, "right", "medium");
    let before = frames_asked();
    let wave = frames_of(cx, handle, 100);
    let asked = frames_asked() - before;
    let settled = wave.last().cloned().expect("frames");
    let distinct = wave.iter().enumerate().filter(|&(at, frame)| at == 0 || *frame != wave[at - 1]).count();
    assert!(distinct >= 10, "a wave is many different grids, not a jump from the old field to the new: {distinct}");
    assert_ne!(wave[0], settled, "it begins away from where it ends");
    assert_ne!(settled, at_rest, "a field of another level is another field");
    // Settled by the end of the wave and not at once: the first frame that is the settled field comes after a quarter of a second of characters on the move and
    // no later than the 650 ms.
    let done = wave.iter().position(|frame| *frame == settled).expect("settled") as f32 * STEP.as_secs_f32();
    assert!((0.25..=WAVE_DURATION + 0.04).contains(&done), "the field is settled at {done} s, the wave lasts {WAVE_DURATION} s");
    assert!(wave[wave.len() - 10..].iter().all(|frame| *frame == settled), "and it stays as it is");
    assert!((20..=62).contains(&asked), "frames are asked for at the pace of the display while the wave plays and a little after the handle: {asked}");
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "after the wave no frame is asked for");
    assert_eq!(lines_now(), settled);
    shut(cx, handle);
}

#[gpui_kit::test]
fn a_click_on_a_stop_plays_the_wave_as_a_key_does_and_so_does_a_level_the_agent_changes_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "low");
    pass(cx, handle, Duration::from_millis(900));
    let at_rest = lines_now();

    // A press puts the handle under the pointer at once, so it is not a glide that starts the wave: the new level is.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-effort-stop-3")).unwrap();
    confirm(cx, &terminal, "high");
    let before = frames_asked();
    let wave = frames_of(cx, handle, 100);
    let asked = frames_asked() - before;
    let settled = wave.last().cloned().expect("frames");
    let distinct = wave.iter().enumerate().filter(|&(at, frame)| at == 0 || *frame != wave[at - 1]).count();
    assert!(distinct >= 10, "a click is a wave of many different grids as a key is, not a jump: {distinct}");
    assert_ne!(settled, at_rest, "the field of another level is another field");
    assert!(asked >= 20, "frames are asked for while the wave plays: {asked}");
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "after the wave no frame is asked for");
    assert_eq!(lines_now(), settled);

    // The agent changes the level on its own (a command typed in its own screen): the settings say it and the handle goes there, and the characters play too.
    confirm(cx, &terminal, "medium");
    let before = frames_asked();
    let wave = frames_of(cx, handle, 100);
    let distinct = wave.iter().enumerate().filter(|&(at, frame)| at == 0 || *frame != wave[at - 1]).count();
    assert!(distinct >= 10, "the agent's own change is a wave too: {distinct}");
    assert!(frames_asked() - before >= 20, "and the card asks for its frames");
    assert_ne!(wave.last().cloned().expect("frames"), settled);
    shut(cx, handle);
}

#[gpui_kit::test]
fn a_lowered_level_thins_the_old_characters_out_behind_the_handle_and_none_is_left_when_the_wave_is_over(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "high");
    pass(cx, handle, Duration::from_millis(900));
    let was = lines_now();
    go(cx, handle, &terminal, "left", "medium");
    // The handle is at the lower stop within 140 ms, and the characters it left are still there, thinning out (a quarter of a second in, some thirty refreshes: by
    // then the cells nearest the new handle have begun to step down and the farthest have not begun).
    let frames = frames_of(cx, handle, 100);
    let settled = frames.last().cloned().expect("frames");
    let at_the_new_stop = right_end(&settled);
    assert!(right_end(&was) > at_the_new_stop + 20.0, "the old field was longer: {} against {at_the_new_stop}", right_end(&was));
    let behind = &frames[30];
    assert!(right_end(behind) > at_the_new_stop + GLYPH_PITCH, "the old characters stand behind the new handle for a while: {} against {at_the_new_stop}", right_end(behind));
    assert!(inked(behind) > inked(&settled), "and the field is not yet the small one");
    // They thin out a character at a time: some cell behind the handle is lighter than it was and not yet blank.
    let lighter = (0..field_cols(TRACK)).filter(|&col| {
        let (old, now) = (was[0].chars().nth(col).unwrap_or(' '), behind[0].chars().nth(col).unwrap_or(' '));
        let level = |ch: char| if ch == ' ' { 0 } else { RAMP.chars().iter().position(|&c| c == ch).map_or(0, |at| at + 1) };
        col as f32 * GLYPH_PITCH > at_the_new_stop && level(now) > 0 && level(now) < level(old)
    });
    assert!(lighter.count() >= 3, "the characters behind the handle are on their way down the ramp");
    assert!(right_end(&frames[90]) <= at_the_new_stop + 0.01, "none is left once the wave is over");
    shut(cx, handle);
}

#[gpui_kit::test]
fn a_raised_level_never_draws_a_character_ahead_of_the_handle_while_the_wave_plays(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "low");
    pass(cx, handle, Duration::from_millis(900));
    go(cx, handle, &terminal, "end", "max");
    let handle_x = x_of(1.0, TRACK);
    for step in 0..100 {
        pass(cx, handle, STEP);
        assert!(right_end(&lines_now()) <= handle_x - HANDLE / 2.0 + 0.01, "step {step}: a character stands ahead of the handle's body");
    }
    shut(cx, handle);
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_gets_the_settled_field_at_once_and_asks_for_no_frame(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    card_open(cx, handle, &terminal, &view, "low");
    pass(cx, handle, Duration::from_millis(900));
    go(cx, handle, &terminal, "right", "medium");
    // The handle's glide (140 ms) and the name's change are the card's own and run in a window that is not in front too (motion is wanted), and the characters
    // follow the handle while it glides. Once it has arrived the field is the settled one, where a wave would still be rolling its characters (it lasts 650 ms),
    // and nothing changes it after, and once the name is in place no frame is asked for.
    pass(cx, handle, Duration::from_millis(200));
    let early = lines_now();
    pass(cx, handle, Duration::from_millis(900));
    assert_eq!(lines_now(), early, "the field was the settled one as soon as the handle was in place");
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "nobody is looking at the window: no frame is asked for once the handle and the name are in place");
    shut(cx, handle);
}

#[gpui_kit::test]
fn where_motion_is_off_a_change_of_level_is_the_settled_field_at_once_and_no_frame_is_asked_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        card_open(cx, handle, &terminal, &view, "low");
        pass(cx, handle, Duration::from_millis(500));
        let before = lines_now();
        go(cx, handle, &terminal, "right", "high");
        pass(cx, handle, STEP * 3);
        let early = lines_now();
        assert_ne!(early, before, "the field is the one of the new level at once");
        assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "motion is off: no frame is asked for");
        assert_eq!(lines_now(), early, "and the field does not change after the first frame");
    }));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}
