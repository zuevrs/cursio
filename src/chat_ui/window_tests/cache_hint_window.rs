//! The line that says a Claude Thread's prompt cache has expired, and the words that the tip of the context ring adds, in a window of GPUI's test context through the real frame loop: the line
//! comes when the clock that the window is TOLD has gone past the life of the cache, it goes at the send and when the agent answers, it takes no room from the field and has no button, and an agent
//! that is not Claude, a Thread that was never answered here and a small context have none. What the rules are is data and is tested with no window in `tests/cache_hint.rs`. No agent runs: the Thread is
//! told by hand, a turn in two parts as an agent's own words come, and the time is the window's motion clock.

use super::message_time::{Boxes, at, boxes, move_to, pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};

const MINUTE: u64 = 60_000;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn usage(used: u64) -> Event {
    Event::Usage { used, size: 200_000, cost: None }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

/// A Thread of `who` in a window 860 wide whose agent said its context holds `used` tokens, and in which one turn was lived: the person asked, the agent worked, and the turn ended. The turn is told
/// in two parts, its beginning and its end, as the agent's own words come; what is told whole in one go is a replay of a session, and is not a turn lived here.
fn after_a_turn(cx: &mut TestAppContext, who: &str, used: u64) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![hello(who), usage(used)]);
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), Event::Started]);
    pass(cx, handle, &view, 1_000);
    tell(cx, handle, &terminal, &view, vec![said("It is fixed."), done()]);
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}

fn line_in(found: &Boxes) -> Option<(f32, f32, f32, f32)> {
    found.get("chat-cache-notice").copied()
}

fn tip_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<crate::chat_ui::cache_hint::Tip> {
    cx.update(|cx| view.read(cx).setup(cx).cache)
}

#[gpui_kit::test]
fn the_line_comes_when_the_clock_has_gone_past_the_cache_and_goes_at_the_send_and_when_the_agent_answers(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = after_a_turn(cx, "Claude Code", 84_000);
    assert!(line_in(&boxes(cx, handle)).is_none(), "a moment after the answer the cache is warm: {:?}", boxes(cx, handle).keys().collect::<Vec<_>>());
    pass(cx, handle, &view, 4 * MINUTE);
    assert!(line_in(&boxes(cx, handle)).is_none(), "four minutes on it is warm still");
    pass(cx, handle, &view, 2 * MINUTE);
    let found = boxes(cx, handle);
    let line = line_in(&found).unwrap_or_else(|| panic!("six minutes on it is gone: {:?}", found.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
    assert!(line.1 + line.3 <= at(&found, "chat-field").1 + 0.5, "over the field, not in it: {line:?} over {:?}", at(&found, "chat-field"));
    assert!(line.2 > 100.0, "and runs along it: {line:?}");
    // The card's own parts are `-head`, `-title` and `-strip` (`foot_card.rs`); a way to press would be a name of its own.
    let parts = ["chat-cache-notice-head", "chat-cache-notice-title", "chat-cache-notice-strip"];
    assert!(!found.keys().any(|name| name.starts_with("chat-cache-notice-") && !parts.contains(&name.as_str())), "told and never acted on: nothing in it to press");
    // The person writes: what is sent is read again, as the line said, and the line goes with the send and stays away while the agent works.
    tell(cx, handle, &terminal, &view, vec![user("go on"), Event::Started]);
    assert!(line_in(&boxes(cx, handle)).is_none(), "a message was sent: the line goes");
    pass(cx, handle, &view, 10 * MINUTE);
    assert!(line_in(&boxes(cx, handle)).is_none(), "and a turn that goes on has none, however long it takes");
    // The agent answers: the cache was used a moment ago.
    tell(cx, handle, &terminal, &view, vec![said("Done."), done()]);
    pass(cx, handle, &view, 1_000);
    assert!(line_in(&boxes(cx, handle)).is_none(), "the answer used the cache: warm again");
    // And it runs out again, from the answer that was last.
    pass(cx, handle, &view, 5 * MINUTE);
    assert!(line_in(&boxes(cx, handle)).is_some(), "five minutes after the last answer it is gone again");
}

#[gpui_kit::test]
fn the_line_takes_no_room_from_the_field_and_a_thread_that_is_over_has_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = after_a_turn(cx, "Claude Code", 84_000);
    let before = at(&boxes(cx, handle), "chat-field");
    pass(cx, handle, &view, 6 * MINUTE);
    let found = boxes(cx, handle);
    assert!(line_in(&found).is_some());
    let after = at(&found, "chat-field");
    assert!((before.0 - after.0).abs() < 0.5 && (before.1 - after.1).abs() < 0.5 && (before.2 - after.2).abs() < 0.5 && (before.3 - after.3).abs() < 0.5, "the field is where and as big as it was: {before:?} then {after:?}");
    tell(cx, handle, &terminal, &view, vec![Event::Over]);
    assert!(line_in(&boxes(cx, handle)).is_none(), "a Thread that is over has no line");
}

#[gpui_kit::test]
fn an_agent_that_is_not_claude_has_neither_the_line_nor_a_word_in_the_tip(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx, "Codex", 84_000);
    pass(cx, handle, &view, 30 * MINUTE);
    let found = boxes(cx, handle);
    assert!(line_in(&found).is_none(), "{:?}", found.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(found.contains_key("chat-context-ring"), "the ring is there for it as it always was");
    assert!(tip_of(cx, &view).is_none(), "and says nothing of a cache");
}

#[gpui_kit::test]
fn a_thread_that_was_never_answered_here_is_unknown_and_has_neither(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // A session that was gone back to: its past is told whole, and no turn was lived in it.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), usage(84_000)]);
    size_to(cx, handle, 860.0, 760.0);
    tell(cx, handle, &terminal, &view, vec![user("an old question"), said("An old answer."), done()]);
    pass(cx, handle, &view, 30 * MINUTE);
    let found = boxes(cx, handle);
    assert!(line_in(&found).is_none(), "{:?}", found.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(tip_of(cx, &view).is_none(), "nobody here knows when the cache was last used");
}

/// How many lines `words` take in a column `width` points wide, set at `size` in the window's own font and wrapped as the layout wraps them.
fn lines_of(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str, size: f32, width: f32) -> usize {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(words.len());
        let shaped = window.text_system().shape_text(SharedString::from(words.to_string()), px(size), &[run], Some(px(width.max(1.0))), None);
        shaped.map_or(1, |lines| lines.iter().map(|one| one.wrap_boundaries().len() + 1).sum::<usize>()).max(1)
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_tip_of_the_ring_stands_whole_in_a_window_700_wide_and_every_line_of_its_words_is_in_the_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), usage(84_000)]);
    size_to(cx, handle, 700.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), Event::Started]);
    pass(cx, handle, &view, 1_000);
    // The agent ends the turn and says what the turn used of the cache: the most that the tip has to say, and the card at its tallest.
    let cache = Event::Cache { read: Some(40_000), written: Some(1_534), input: Some(12), kept_secs: None };
    tell(cx, handle, &terminal, &view, vec![said("It is fixed."), cache, done()]);
    pass(cx, handle, &view, 7 * MINUTE);
    let tip = tip_of(cx, &view).expect("the tip speaks");
    assert_eq!(
        tip.sentences,
        ["The next message may re-read about 84k tokens.", "Last turn: 40k read from the cache, 1.5k written to it, 12 not cached.", "This is an estimate."],
        "what the engine told of the turn reached the tip"
    );
    // The pointer rests on the ring as a hand rests, and the card comes up.
    let ring = at(&boxes(cx, handle), "chat-context-ring");
    move_to(cx, handle, ring.0 + ring.2 / 2.0, ring.1 + ring.3 / 2.0);
    let time = std::time::Duration::from_millis(1_500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let found = boxes(cx, handle);
    move_to(cx, handle, 1.0, 1.0);
    let card = at(&found, "tooltip");
    let rows: Vec<(f32, f32, f32, f32)> = (0..).map_while(|row| found.get(&format!("tooltip-row-{row}")).copied()).collect();
    let note = format!("card {card:?}, ring {ring:?}, rows {rows:?}");
    assert_eq!(rows.len(), 3, "the context, how the cache stands and how long ago: {note}");
    // The card is whole inside the window, and clear of the ring that it is for.
    assert!(card.0 >= 0.0 && card.1 >= 0.0 && card.0 + card.2 <= 700.0 && card.1 + card.3 <= 760.0, "inside the window: {note}");
    let clear = card.0 + card.2 <= ring.0 || ring.0 + ring.2 <= card.0 || card.1 + card.3 <= ring.1 || ring.1 + ring.3 <= card.1;
    assert!(clear, "clear of the ring: {note}");
    // The words under the rows are a few lines, fewer than the six that a card shows before it cuts a line off, and the box that holds them is as high as the lines that they take: a box
    // that is lower than its lines is how the last of them is cut, and one that is higher leaves a gap under them.
    let (first, last) = (rows[0], rows[2]);
    let (pad_x, pad_y, gap) = (first.0 - card.0, first.1 - card.1, rows[2].1 - (rows[1].1 + rows[1].3));
    let held = card.1 + card.3 - pad_y - (last.1 + last.3 + gap);
    // The column is read to a point either way, so that a line that is on the edge of the column does not make the pin depend on the font's last hair.
    let inner = card.2 - 2.0 * pad_x;
    // What the card says under its rows is what the ring gives it: the sentences but the numbers of the turn, which are rows of the tray.
    let paragraph = crate::chat_ui::cursor::tray::tip_print(&tip, Some(&crate::chat_ui::cache_hint::Request { read: Some(40_000), written: Some(1_534), input: Some(12) }));
    let (fewest, most) = (lines_of(cx, handle, &paragraph, 11.0, inner + 2.0), lines_of(cx, handle, &paragraph, 11.0, inner - 2.0));
    eprintln!("tip at 700 by 760: {note}; the words are {fewest} to {most} lines in {held} points");
    // Measured at 700 by 760 with the font of the offscreen window: the words are five lines of 14 points, a card of 142 points that stands whole at the foot of the window, left of the ring, and
    // its box is as high as its lines. A sixth line would be the last that the card shows, and a seventh would be cut with an ellipsis, so five is the most that this pin lets the words take.
    assert!(most < 6, "fewer than the six lines that a card shows before it cuts one off: {most} lines, {note}");
    assert!(held + 1.5 >= 14.0 * fewest as f32, "the box of the words is as high as its {fewest} lines of 14 points at the least, and none is cut: {held} points, {note}");
    assert!(held <= 14.0 * most as f32 + 1.5, "and no higher than its {most} lines at the most, so there is no gap under them: {held} points, {note}");
}

#[gpui_kit::test]
fn a_small_context_has_no_line_but_the_tip_still_says_it_and_a_big_one_has_both(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx, "Claude Code", 19_000);
    let warm = tip_of(cx, &view).expect("the tip speaks as soon as there was an answer");
    assert_eq!(warm.rows, ["Prompt cache: likely warm", "Last response just now"]);
    pass(cx, handle, &view, 7 * MINUTE);
    assert!(line_in(&boxes(cx, handle)).is_none(), "under twenty thousand tokens the line is not drawn");
    let expired = tip_of(cx, &view).expect("the tip still speaks");
    assert_eq!(expired.rows, ["Prompt cache: likely expired", "Last response 7m ago"]);
    assert_eq!(expired.sentences, ["The next message may re-read about 19k tokens.", "This is an estimate."]);
    // The agent says its context has grown past the mark: the line comes.
    tell(cx, handle, &_terminal, &view, vec![usage(20_000)]);
    assert!(line_in(&boxes(cx, handle)).is_some(), "twenty thousand tokens have the line");
}
