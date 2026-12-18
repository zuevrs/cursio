//! The chips of what an agent was given stand in the card of the field, and no strip hangs under it (his A1109: «не нравится что тулзы появляются почему то под строкой»).
//!
//! The chip of what was allowed for the session and the words of what the Thread has off (`No tools`) were a strip of their own under the card, then chips of a foot row under it. They are
//! chips of the card's own bar now (a card that has one of them is the stacked card, which has the planner and the `...`), in the order that `strip::strip_items` gives them; where the bar has
//! no room for one it is a row of the list that the overflow opens, and what is left of the strip is a far computer whose link is not up. These tests read where each chip stands. They pin
//! no look: no size, no colour, no word. No agent runs: the Thread is told by hand.
//!
//! Mended to the new fact (the owner's A1395: the line under the card is gone): the chips are inside the card where they were inside the foot line, and the two tests that held the field
//! and the list still when a chip came or went are gone with the line (a card that has a chip to say is a row taller, by design, and never for a Thread that has nothing to say).
//!
//! Mended to the new fact (the Cursio tools made an empty field of one line of words a card of two rows): the Cursio tools are no chip of the card and no row of the overflow's
//! list, they are rows of the list that the `+` opens, so the card of a Thread that has tools to say is the card that it is without them.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{Boxes, click_named};
use super::menus_and_slash::{names_with, slash_window};
use super::*;
use crate::chat::{How, Quiet, QuietKey};
use crate::chat_ui::branch_chip::WhereNow;
use std::rc::Rc;

type Made = (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>);
type Square = (f32, f32, f32, f32);

/// What the Thread says of the tools that it was given, in the words of its tip: not the plain ones of the Tools page, so that its tools are worth saying.
const TOOLS: &str = "panes and tabs (read only)";

/// Each of the two chips of what the Thread was given: the name that it is drawn under in the card's bar, and the name of what stands in the list of the overflow for it where the bar
/// has no room. (The tools of the Thread were the third: they are rows of the `+` list now, `tools_list::plus_rows`, and what they are drawn under is `PLUS_TOOLS`.)
const ALLOWED_CHIP: (&str, &str) = ("chat-footer-allow", "chat-allowed-execute-cargo-test");
const QUIET_CHIP: (&str, &str) = ("chat-footer-no-tools", "chat-footer-no-tools-reason");
/// What the rows of the tools in the `+` list are drawn under: what the Thread has, what a new Thread would have, and the way to the page that sets it; and the name that the chip of the
/// card's bar had, which is drawn no more.
const PLUS_TOOLS: [&str; 3] = ["chat-footer-tools-list", "chat-footer-tools-next", "chat-footer-tools-settings"];
const NO_CHIP: &str = "chat-footer-tools";

/// The widths of a pane from a wide one down to 240, which is below the 320 that the window leaves a pane at the least. At 200 a chip that was behind the overflow at 240 stands in the row again,
/// as `slots::plan_with_bare` plans a row that narrow, and no pane is that narrow: so a chip that stands in a narrow row stands in every wider one down to 240, and the widths stop there.
const WIDTHS: [f32; 8] = [900.0, 640.0, 520.0, 420.0, 360.0, 320.0, 280.0, 240.0];

/// What the engine says of a Thread whose agent takes none of Cursio's tools: the one word of it that stays in the footer.
fn no_tools() -> Quiet {
    Quiet {
        word: "No tools".into(),
        reason: "The address that this Thread gives the agent for Cursio's tools would not open, so it has none of them.".into(),
        what_to_do: "Open the Thread again.".into(),
        details: String::new(),
    }
}

/// An agent that is up in `/w` and has said nothing.
fn up() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// One turn that is over: the field stands at the foot of the pane.
fn a_turn() -> Vec<Event> {
    vec![
        up(),
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// The window tells the Thread that its folder is on a branch, as it does for every Thread that works in a repository.
fn on_main(view: &Entity<ChatView>, cx: &mut TestAppContext) {
    view.update(cx, |view, _| view.set_where_source(Rc::new(|_: &gpui_kit::App| Some(WhereNow { branch: Some("main".into()), worktree: false }))));
}

/// A Thread that has had a turn and works in a folder on a branch, with nothing given to it that the Tools page does not give.
fn thread(cx: &mut TestAppContext) -> Made {
    let (guard, handle, terminal, view) = slash_window(cx, a_turn());
    on_main(&view, cx);
    (guard, handle, terminal, view)
}

/// The view is told which tools the Thread has (`None`: it has none, and the Tools page's own are `None` too, so that nothing differs from the plain ones).
fn give_tools(view: &Entity<ChatView>, cx: &mut TestAppContext, tools: Option<&str>) {
    view.update(cx, |view, cx| {
        view.tools = tools.map(str::to_string);
        view.plain_tools = None;
        cx.notify();
    });
}

/// A tool of the Thread is allowed for the rest of the session.
fn allow(view: &Entity<ChatView>, cx: &mut TestAppContext) {
    view.update(cx, |view, cx| {
        view.session_allowed_tools.insert("execute:cargo test".to_string());
        cx.notify();
    });
}

/// The engine says that the agent takes none of the tools.
fn say_no_tools(terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Quiet { key: QuietKey::Tools, quiet: Some(no_tools()) }], cx));
}

/// The window `width` by `height` drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// `drawn` once the clock has gone past the glide of the field (200 ms), so that where the field stands is where it is laid out.
fn settled(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    let _ = drawn(window, cx, width, height);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn(window, cx, width, height)
}

/// The box of `name` among `boxes`; the test says what is not drawn.
fn must(boxes: &Boxes, name: &str) -> Square {
    boxes.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-")))
}

/// Whether `one` stands inside `other`, to a point.
fn inside(one: Square, other: Square) -> bool {
    one.0 >= other.0 - 1.0 && one.0 + one.2 <= other.0 + other.2 + 1.0 && one.1 >= other.1 - 1.0 && one.1 + one.3 <= other.1 + other.3 + 1.0
}

/// Whether two boxes are on one line: their middles are as high as each other, to a point.
fn on_one_line(one: Square, other: Square) -> bool {
    ((one.1 + one.3 / 2.0) - (other.1 + other.3 / 2.0)).abs() <= 1.0
}

/// How high the pane is under the card of the field: what is left under the card, whatever stands in the card.
fn under_the_field(boxes: &Boxes) -> f32 {
    let (pane, field) = (must(boxes, "chat"), must(boxes, "chat-field"));
    pane.1 + pane.3 - (field.1 + field.3)
}

/// What the window draws with the list of the overflow open, in a window `width` wide: the dots are pressed as a hand presses them. None where the row has no dots.
fn with_the_list_open(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Option<Boxes> {
    let shut = cx.update_window(handle, |_, window, cx| drawn(window, cx, width, 700.0)).unwrap();
    shut.get("chat-more")?;
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-more")).unwrap();
    cx.run_until_parked();
    Some(cx.update_window(handle, |_, window, cx| drawn(window, cx, width, 700.0)).unwrap())
}

/// A Thread as `made` makes it, drawn at each of `WIDTHS` in a window of its own (a list that was opened is kept by the library until it is dismissed, and a window that is made narrower
/// under it is not the case that is asked about). Of each of `chips` that does not stand in the card at that width, the list of the overflow has its row, and the dots stand in the card:
/// nothing that the Thread was given is lost where the room is short. A chip that stands in a narrow card stands in every wider one, and no width has a strip under the card.
fn every_chip_is_in_the_row_or_in_the_list(cx: &mut TestAppContext, made: fn(&mut TestAppContext) -> Made, chips: &[(&str, &str)]) {
    let mut stood: Vec<Vec<bool>> = Vec::new();
    for width in WIDTHS {
        let (_guard, handle, _terminal, _view) = made(cx);
        let shut = cx.update_window(handle, |_, window, cx| drawn(window, cx, width, 700.0)).unwrap();
        assert!(!shut.contains_key("chat-footer-bar"), "{width}: no strip stands under the card: {:?}", names_with(&shut, "chat-foot"));
        let line = must(&shut, "chat-field");
        stood.push(chips.iter().map(|(chip, _)| shut.get(*chip).is_some_and(|one| inside(*one, line))).collect());
        let behind: Vec<&(&str, &str)> = chips.iter().filter(|(chip, _)| !shut.contains_key(*chip)).collect();
        if behind.is_empty() {
            continue;
        }
        assert!(shut.get("chat-more").is_some_and(|dots| inside(*dots, line)), "{width}: the dots of the card stand where something is behind them: {:?}", names_with(&shut, "chat-"));
        let open = with_the_list_open(cx, handle, width).expect("the dots are there");
        for (chip, row) in behind {
            assert!(open.contains_key(*row), "{width}: {chip} is not in the row, so its row is in the list of the overflow: {:?}", names_with(&open, "chat-"));
            assert!(!open.contains_key(*chip), "{width}: the chip is not drawn where its row is in the list: {:?}", names_with(&open, "chat-footer"));
        }
    }
    for (place, (chip, _)) in chips.iter().enumerate() {
        assert!(stood.iter().any(|row| row[place]), "{chip} stands in the card of the widest pane: {stood:?}");
        assert!(stood.iter().any(|row| !row[place]), "{chip} has no room in the card of the narrowest pane, which is where this test asks for its row of the list: {stood:?}");
        for pair in stood.windows(2) {
            assert!(pair[0][place] || !pair[1][place], "{chip} stands at a width and not at a wider one: {stood:?}");
        }
    }
}

#[gpui_kit::test]
fn the_tools_are_rows_of_the_plus_list_with_this_threads_apart_from_the_next_ones_and_the_card_has_no_chip_for_them_and_no_strip_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx);
    give_tools(&view, cx, Some(TOOLS));
    let boxes = cx.update_window(handle, |_, window, cx| settled(window, cx, 900.0, 700.0)).unwrap();
    assert!(!boxes.contains_key(NO_CHIP), "the tools are no chip of the card: {:?}", names_with(&boxes, "chat-footer"));
    assert!(!boxes.contains_key("chat-footer-bar"), "no strip under the card: {:?}", names_with(&boxes, "chat-foot"));
    // What the `+` opens has them: the servers of this Thread, then what a new Thread would be given, then the way to the page that sets it, one under the other and never mixed.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-attach")).unwrap();
    cx.run_until_parked();
    let open = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    let [this, next, change] = PLUS_TOOLS.map(|name| must(&open, name));
    assert!(this.3 > 0.0 && next.3 > 0.0 && change.3 > 0.0, "each of the three has a row: {:?}", names_with(&open, "chat-footer-tools"));
    assert!(this.1 + this.3 <= next.1 + 0.5 && next.1 + next.3 <= change.1 + 0.5, "this Thread's tools, then the next Threads', then the way to change them: {this:?} {next:?} {change:?}");
}

#[gpui_kit::test]
fn a_thread_with_tools_to_say_has_the_card_that_it_has_without_them_at_every_width_and_the_overflow_does_not_list_them(cx: &mut TestAppContext) {
    fn with_tools(cx: &mut TestAppContext) -> Made {
        let made = thread(cx);
        give_tools(&made.3, cx, Some(TOOLS));
        made
    }
    // Nothing stands under the card and the card is the card of a Thread with nothing to say, in a wide pane and in a narrow one.
    for width in [900.0, 240.0] {
        let plain = {
            let (_guard, handle, _terminal, _view) = thread(cx);
            cx.update_window(handle, |_, window, cx| settled(window, cx, width, 700.0)).unwrap()
        };
        let (_guard, handle, _terminal, _view) = with_tools(cx);
        let given = cx.update_window(handle, |_, window, cx| settled(window, cx, width, 700.0)).unwrap();
        let (then, now) = (under_the_field(&plain), under_the_field(&given));
        assert!((then - now).abs() <= 0.5, "{width}: under the field there is {now} points with the tools given and {then} without them: {:?}", names_with(&given, "chat-foot"));
        let (card_then, card_now) = (must(&plain, "chat-field"), must(&given, "chat-field"));
        assert!((card_then.3 - card_now.3).abs() <= 0.5, "{width}: the card is {} points high with the tools given and {} without them", card_now.3, card_then.3);
        assert!(!given.contains_key("chat-footer-bar") && !given.contains_key(NO_CHIP), "{width}: no strip under the card and no chip in it: {:?}", names_with(&given, "chat-foot"));
        if let Some(open) = with_the_list_open(cx, handle, width) {
            assert!(!PLUS_TOOLS.iter().any(|name| open.contains_key(*name)), "{width}: the list of the overflow has no row for the tools: {:?}", names_with(&open, "chat-footer-tools"));
        }
    }
}

#[gpui_kit::test]
fn what_is_allowed_and_the_word_of_what_is_off_stand_in_the_card_in_the_order_of_the_strip_and_a_press_on_the_chip_is_what_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx);
    give_tools(&view, cx, Some(TOOLS));
    allow(&view, cx);
    say_no_tools(&terminal, cx);
    let boxes = cx.update_window(handle, |_, window, cx| settled(window, cx, 900.0, 700.0)).unwrap();
    let line = must(&boxes, "chat-field");
    let [allowed, quiet] = [ALLOWED_CHIP.0, QUIET_CHIP.0].map(|name| must(&boxes, name));
    for (name, one) in [("allowed", allowed), ("the word of what is off", quiet)] {
        assert!(inside(one, line), "{name} is a chip of the card: {one:?} in {line:?}");
        assert!(on_one_line(one, allowed), "{name} is on the line of the other: {one:?} {allowed:?}");
    }
    assert!(!boxes.contains_key(NO_CHIP), "the tools that the Thread was given are no chip of the card: {:?}", names_with(&boxes, "chat-footer"));
    // The order of `strip::strip_items`: what is allowed, the words of what is off.
    assert!(allowed.0 + allowed.2 <= quiet.0 + 0.5, "what is allowed, then the word: {allowed:?} {quiet:?}");
    assert!(!boxes.contains_key("chat-footer-bar"), "no strip under the card: {:?}", names_with(&boxes, "chat-foot"));
    // Mended to the new fact: the chip opens the list of what was allowed and asks nothing again by itself; the `Forget` of a kind's row asks about that kind again (it was one press on the chip and everything was asked again).
    cx.update_window(handle, |_, window, cx| click_named(window, cx, ALLOWED_CHIP.0)).unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(!view.read(cx).session_allowed_tools.is_empty(), "a press on the chip asks nothing again by itself"));
    let open = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    assert!(open.contains_key(ALLOWED_CHIP.1) && !open.contains_key("chat-allowed-reset"), "the list has a row for the kind that was allowed, and none that asks again for all where it is the only one: {:?}", names_with(&open, "chat-allowed"));
    cx.update_window(handle, |_, window, cx| click_named(window, cx, ALLOWED_CHIP.1)).unwrap();
    cx.update(|cx| assert!(view.read(cx).session_allowed_tools.is_empty(), "the row of the kind asks about it again"));
    let after = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    assert!(!after.contains_key(ALLOWED_CHIP.0) && after.contains_key(QUIET_CHIP.0), "the chip goes, the other stays: {:?}", names_with(&after, "chat-footer"));
}

/// The Thread was told to allow a second kind of call for the session (a read), besides the command that `allow` gave it.
fn allow_a_read_too(view: &Entity<ChatView>, cx: &mut TestAppContext) {
    view.update(cx, |view, cx| {
        view.session_allowed_tools.insert("read".to_string());
        cx.notify();
    });
}

/// The list of the chip of what was allowed, opened as a hand opens it and drawn.
fn with_the_allowed_list_open(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, ALLOWED_CHIP.0)).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap()
}

#[gpui_kit::test]
fn the_list_of_what_was_allowed_has_a_row_for_each_kind_and_forgetting_one_leaves_the_others_allowed(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx);
    allow(&view, cx);
    allow_a_read_too(&view, cx);
    let open = with_the_allowed_list_open(cx, handle);
    for row in ["chat-allowed-read", ALLOWED_CHIP.1, "chat-allowed-reset"] {
        assert!(open.contains_key(row), "{row} is in the list: {:?}", names_with(&open, "chat-allowed"));
    }
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-allowed-read")).unwrap();
    cx.update(|cx| {
        let left: Vec<String> = view.read(cx).allowed_for_session().into_iter().map(|(key, _)| key).collect();
        assert_eq!(left, ["execute:cargo test"], "the kind that was forgotten is asked about again and the other stays allowed");
    });
}

#[gpui_kit::test]
fn the_row_that_asks_again_for_all_forgets_every_kind_and_the_chip_goes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx);
    allow(&view, cx);
    allow_a_read_too(&view, cx);
    with_the_allowed_list_open(cx, handle);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-allowed-reset")).unwrap();
    cx.update(|cx| assert!(view.read(cx).session_allowed_tools.is_empty(), "every kind is asked about again"));
    let after = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    assert!(!after.contains_key(ALLOWED_CHIP.0), "a Thread that was allowed nothing says nothing of it: {:?}", names_with(&after, "chat-footer"));
}

#[gpui_kit::test]
fn where_the_card_has_no_room_what_is_allowed_and_the_word_of_what_is_off_are_rows_of_the_list_of_the_overflow(cx: &mut TestAppContext) {
    fn allowed_and_off(cx: &mut TestAppContext) -> Made {
        let made = thread(cx);
        allow(&made.3, cx);
        say_no_tools(&made.2, cx);
        made
    }
    every_chip_is_in_the_row_or_in_the_list(cx, allowed_and_off, &[ALLOWED_CHIP, QUIET_CHIP]);
    // The row of the list is the row of the chip's own list: a press on it asks about that kind again.
    let (_guard, handle, _terminal, view) = allowed_and_off(cx);
    let width = *WIDTHS.last().expect("a width");
    let open = with_the_list_open(cx, handle, width).expect("the dots are there at the narrowest width");
    assert!(open.contains_key(ALLOWED_CHIP.1), "the row of what is allowed is in the list: {:?}", names_with(&open, "chat-"));
    cx.update_window(handle, |_, window, cx| click_named(window, cx, ALLOWED_CHIP.1)).unwrap();
    cx.update(|cx| assert!(view.read(cx).session_allowed_tools.is_empty(), "a press on the row asks again"));
}

#[gpui_kit::test]
fn a_thread_on_a_computer_whose_link_is_not_up_keeps_the_strip_with_the_computer_and_one_whose_link_is_up_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx);
    view.update(cx, |view, cx| {
        view.local = false;
        view.set_machine(Some("devbox".to_string()), cx);
    });
    give_tools(&view, cx, Some(TOOLS));
    // The link is up: the head's words name the computer, and nothing hangs under the card.
    let up = cx.update_window(handle, |_, window, cx| settled(window, cx, 900.0, 700.0)).unwrap();
    assert!(!up.contains_key(NO_CHIP), "the card has no chip of the tools: {:?}", names_with(&up, "chat-"));
    cx.update(|cx| assert!(view.read(cx).tools_in_plus(cx).is_some(), "the tools are rows of the `+` list"));
    assert!(!up.contains_key("chat-footer-bar") && !up.contains_key("chat-footer-env"), "a link that is up has no strip: {:?}", names_with(&up, "chat-foot"));
    // The link is down, trying again and then given up: the strip is under the card, with the computer in it, and the tools stay in the `+` list.
    for (what, reconnecting, lost) in [("trying again", true, false), ("lost", false, true)] {
        terminal.update(cx, |terminal, _| {
            terminal.reconnecting = reconnecting;
            terminal.lost = lost;
        });
        let boxes = cx.update_window(handle, |_, window, cx| settled(window, cx, 900.0, 700.0)).unwrap();
        let (line, strip, computer) = (must(&boxes, "chat-field"), must(&boxes, "chat-footer-bar"), must(&boxes, "chat-footer-env"));
        assert!(inside(computer, strip), "{what}: the computer is in the strip: {computer:?} in {strip:?}");
        assert!(strip.1 >= line.1 + line.3 - 1.0, "{what}: the strip stands under the card: {strip:?} {line:?}");
        assert!(!boxes.contains_key(NO_CHIP), "{what}: the card has no chip of the tools: {:?}", names_with(&boxes, "chat-foot"));
        cx.update(|cx| assert!(view.read(cx).tools_in_plus(cx).is_some(), "{what}: the tools stay in the `+` list"));
    }
    // And the link is back: the strip goes with it.
    terminal.update(cx, |terminal, _| terminal.lost = false);
    let back = cx.update_window(handle, |_, window, cx| settled(window, cx, 900.0, 700.0)).unwrap();
    assert!(!back.contains_key("chat-footer-bar") && !back.contains_key("chat-footer-env"), "the link is up again, and the strip is gone: {:?}", names_with(&back, "chat-foot"));
}
