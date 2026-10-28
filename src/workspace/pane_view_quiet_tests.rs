//! The chip in the head of a pane of a computer that has not answered for a few seconds (`r1`, `link_chip`): its words, where it stands, that
//! it takes the place of the head's one state chip and gives way to the width as that does, and that it goes with the first word from the
//! computer; and the chip of the computer in the bar, which says the same and is as wide as what is in it. The window is GPUI's test
//! platform; the session is the test one, which is told by hand that the computer does not answer (`Session::set_no_answer_for_test`), as
//! the thread that watches it would tell it.
use crate::machines::{Chip, Status};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::pane_view::{NO_ANSWER, Stand, link_chip, state_chip};
use crate::workspace::popover_kit::{drawn, spots, window};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn quiet_window(cx: &mut TestAppContext, width: f32) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "quiet", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// The window is told that the computer does not answer (or does), and is drawn again.
fn say(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, quiet: bool) {
    cx.update(|cx| {
        workspace.read(cx).session.set_no_answer_for_test(quiet);
        workspace.update(cx, |_, cx| cx.notify());
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[test]
fn the_words_say_what_was_seen_and_promise_nothing_about_typing() {
    let chip = link_chip(true, false).expect("a computer that does not answer has a chip");
    assert_eq!(chip.stand, Some(Stand::Link));
    assert_eq!(chip.text.as_deref(), Some("No answer for a few seconds"));
    // The window never says a key is kept: one is written to the connection as it is typed and none is held to be sent after a cut, so
    // the words of the chip must not say what the banner of a link that is being mended says of typing, or the opposite of it.
    let words = NO_ANSWER.to_lowercase();
    for promise in ["kept", "keep", "saved", "queue", "will be sent", "later", "typing", "typed"] {
        assert!(!words.contains(promise), "{words:?} says {promise:?}");
    }
    assert_eq!(link_chip(false, false), None, "a computer that answers has none");
    assert_eq!(link_chip(true, true), None, "a pane that ended has the words of its own end");
    // It stands where the one chip of the head stands, and a state is told by that chip when the computer answers.
    assert_eq!(state_chip(Some("waiting"), "Needs you", false).map(|chip| chip.stand), Some(Some(Stand::Needs)));
    assert_eq!(link_chip(true, false).or_else(|| state_chip(Some("waiting"), "Needs you", false)).map(|chip| chip.stand), Some(Some(Stand::Link)));
}

#[gpui_kit::test]
fn a_pane_of_a_computer_that_does_not_answer_says_so_in_its_head_and_the_chip_goes_with_the_first_word(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx, 900.0);
    assert!(!drawn(cx, handle, "pane-quiet-").contains(&"pane-quiet-1".to_string()), "a computer that answers has no chip");
    say(cx, handle, &workspace, true);
    let seen = spots(cx, handle, "pane-quiet-");
    let [x, y, w, h] = *seen.get("pane-quiet-1").unwrap_or_else(|| panic!("the chip is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
    // It is a chip of the head: a pane's head high at most, with the words in full (11 pt words, 27 letters) and not an ellipsis.
    assert!((18.0..=24.0).contains(&h), "a chip high: {h}");
    assert!((150.0..=232.0).contains(&w), "wide enough for its words and no more than it may be: {w}");
    assert!(x > 0.0 && y >= 0.0 && x + w <= 900.0, "inside the pane: {x} {y} {w}");
    say(cx, handle, &workspace, false);
    assert!(!drawn(cx, handle, "pane-quiet-").contains(&"pane-quiet-1".to_string()), "gone with the first word");
}

#[gpui_kit::test]
fn a_head_with_no_room_for_the_chip_has_none_and_the_tile_says_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx, 230.0);
    say(cx, handle, &workspace, true);
    assert!(!drawn(cx, handle, "pane-quiet-").contains(&"pane-quiet-1".to_string()), "no room at 230 points");
    // The tile of the pane, which says what the head had no room for, is still there.
    assert!(drawn(cx, handle, "pane-head-tile-").contains(&"pane-head-tile-1".to_string()));
}

/// A computer's chip in the bar: a computer that is not the first stands there with its name, its words and its way out, and the strip of
/// tabs stands after it. The chip was once measured as its padding alone, because the way out's box of 24 with its margins of -4 told the
/// row it sat in that nothing was in it (r82 found it by the pictures: the name and the words were drawn under the first tab).
#[gpui_kit::test]
fn a_computers_chip_in_the_bar_is_as_wide_as_what_is_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx, 1000.0);
    cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.machines.update(cx, |machines, cx| {
                machines.chips.push(Chip { name: "box".into(), host: Some("box.example.org".into()), status: Status::Ready, attention: 0 });
                machines.set_quiet("box", true, cx);
                cx.notify();
            });
            cx.notify();
        });
    });
    cx.run_until_parked();
    for width in [1000.0, 700.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        let chips = spots(cx, handle, "bar-computer-");
        let [x, _, w, h] = *chips.get("bar-computer-1").unwrap_or_else(|| panic!("the chip is drawn at {width}: {:?}", chips.keys().collect::<Vec<_>>()));
        let name = chips["bar-computer-name-1"];
        let retry = spots(cx, handle, "machine-reconnect-")["machine-reconnect-1"];
        let strip = spots(cx, handle, "tab-strip")["tab-strip"];
        assert_eq!(h, 24.0, "a chip of the bar's height at {width}");
        assert!(name[2] >= 15.0, "the name has room ('box' is about 22 points) at {width}: {name:?}");
        // Its picture, name, words, button and way out lie in a row, so it is at least as wide as the words and the button alone.
        assert!(w >= 150.0, "the chip is as wide as what is in it at {width}: {w}");
        assert!(retry[0] >= x && retry[0] + retry[2] <= x + w + 0.5, "the button is inside the chip at {width}: {retry:?} in {x} {w}");
        assert!(x + w <= strip[0] + 0.5, "the strip of tabs stands after the chip and not over it at {width}: chip {x} {w}, strip {}", strip[0]);
        assert!(x + w <= width, "inside the window at {width}");
    }
}
