//! The chip in the head of a pane of a computer that has not answered for a few seconds (`r1`, `link_chip`): its words, where it stands, that
//! it takes the place of the head's one state chip and gives way to the width as that does, and that it goes with the first word from the
//! computer; and the chip of the computer in the bar, which says the same and is as wide as what is in it. The window is GPUI's test
//! platform; the session is the test one, which is told by hand that the computer does not answer (`Session::set_no_answer_for_test`), as
//! the thread that watches it would tell it.
use crate::machines::{Chip, Known, Status};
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

/// A computer's chip in the bar: a computer that is not the first stands there with its name and its way out, and the strip of tabs stands
/// after it. The chip was once measured as its padding alone, because the way out's box of 24 with its margins of -4 told the row it sat in
/// that nothing was in it (r82 found it by the pictures: the name and the words were drawn under the first tab). A computer that does not
/// answer has `No answer` and `Retry now` in it where the bar has room (`WORDS_FROM`), and under that width a dot, with the right side of
/// the bar still inside the window.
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
    // Once while it does not answer, and once while it is being reached again, whose words are the longest the chip has.
    // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the sample is the width from which the chip has its words, which moved by the 36 points of the clock
    // (940 before it: at 940 the words of a computer being reached again ended 7 points past the window's edge), not a number of its own.
    for (reconnecting, width) in [(false, 1000.0), (false, crate::machines::WORDS_FROM), (false, 700.0), (true, crate::machines::WORDS_FROM), (true, 700.0)] {
        cx.update(|cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.machines.update(cx, |machines, cx| {
                    machines.chips[1].status = if reconnecting { Status::Reconnecting(88) } else { Status::Ready };
                    machines.set_quiet("box", !reconnecting, cx);
                    cx.notify();
                });
                cx.notify();
            });
        });
        cx.run_until_parked();
        let words = width >= crate::machines::WORDS_FROM;
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        let chips = spots(cx, handle, "bar-computer-");
        let [x, _, w, h] = *chips.get("bar-computer-1").unwrap_or_else(|| panic!("the chip is drawn at {width}: {:?}", chips.keys().collect::<Vec<_>>()));
        let name = chips["bar-computer-name-1"];
        let strip = spots(cx, handle, "tab-strip")["tab-strip"];
        let more = spots(cx, handle, "bar-more")["bar-more"];
        assert_eq!(h, 24.0, "a chip of the bar's height at {width}");
        assert!(name[2] >= 15.0, "the name has room ('box' is about 22 points) at {width}: {name:?}");
        assert!(x + w <= strip[0] + 0.5, "the strip of tabs stands after the chip and not over it at {width}: chip {x} {w}, strip {}", strip[0]);
        assert!(more[0] + more[2] <= width, "the last button of the bar is inside the window at {width}: {more:?}");
        let retry = spots(cx, handle, "machine-reconnect-");
        if words {
            // Its picture, name, words, button and way out lie in a row, so it is at least as wide as the words and the button alone.
            assert!(w >= 150.0, "the chip is as wide as what is in it at {width}: {w}");
            let retry = retry["machine-reconnect-1"];
            assert!(retry[0] >= x && retry[0] + retry[2] <= x + w + 0.5, "the button is inside the chip at {width}: {retry:?} in {x} {w}");
        } else {
            // A picture, a name, a dot and the way out: 89 points, and no button.
            assert!((70.0..=110.0).contains(&w), "the chip keeps its name and a dot at {width}: {w}");
            assert!(retry.is_empty(), "no button at {width}: {retry:?}");
        }
    }
}

/// The room that the bar keeps for the chips of the computers (`Workspace::computers_room`) is the room they take, with their dots in a window too narrow for their words and with their
/// words in one that has the room for those: the right side is judged in what is left after them, and a chip that is wider than what was kept pushes the last button past the window's edge
/// (the test above). A computer that is quiet, one that is being reached again and one that is lost say it in words; one that rang has its dot; one over ssh has its way out; and the machines
/// that could be opened have the button that adds one.
#[gpui_kit::test]
fn the_room_the_bar_keeps_for_the_computers_is_the_room_their_chips_take(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx, 900.0);
    cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.machines.update(cx, |machines, cx| {
                machines.chips.push(Chip { name: "box".into(), host: Some("box.example.org".into()), status: Status::Ready, attention: 0 });
                machines.chips.push(Chip { name: "builder".into(), host: Some("builder.example.org".into()), status: Status::Reconnecting(2), attention: 0 });
                machines.chips.push(Chip { name: "gate".into(), host: Some("gate.example.org".into()), status: Status::Ready, attention: 3 });
                machines.chips.push(Chip { name: "lost".into(), host: Some("lost.example.org".into()), status: Status::Stuck("Needs a login"), attention: 0 });
                machines.set_quiet("box", true, cx);
                cx.notify();
            });
            cx.notify();
        });
    });
    cx.run_until_parked();
    let mut wrong = Vec::new();
    for (spare, width) in [(false, 900.0), (true, 900.0), (true, crate::machines::WORDS_FROM - 1.0), (false, 1500.0), (true, 1500.0)] {
        cx.update(|cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.machines.update(cx, |machines, cx| {
                    machines.known.clear();
                    if spare {
                        machines.known.push(Known { name: "spare".into(), host: "spare.example.org".into() });
                    }
                    cx.notify();
                });
                cx.notify();
            });
        });
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        let chips = spots(cx, handle, "bar-computer-");
        let first = *chips.get("bar-computer-0").unwrap_or_else(|| panic!("the chips are drawn at {width}: {:?}", chips.keys().collect::<Vec<_>>()));
        let last = chips["bar-computer-4"];
        let words = width >= crate::machines::WORDS_FROM;
        let room = cx.update_window(handle, |_, window, cx| workspace.read(cx).computers_room(window, cx, words)).expect("the window is open");
        // What they take is the row from the first chip's left to where the last of them ends, and, where there is a computer to open, the button that adds one after it, with the same gap
        // that the chips have between them.
        let gap = chips["bar-computer-1"][0] - (first[0] + first[2]);
        let add = if spare { gap + crate::controls::ICON_BUTTON } else { 0.0 };
        let taken = last[0] + last[2] + add - first[0];
        let wide: Vec<f32> = (0..5).map(|ix| chips[&format!("bar-computer-{ix}")][2]).collect();
        if (room - taken).abs() > 1.0 {
            wrong.push(format!("at {width} (words: {words}, a computer to open: {spare}): kept {room}, taken {taken}, the chips are {wide:?} wide"));
        }
    }
    assert!(wrong.is_empty(), "the room kept for the computers is what their chips take: {wrong:#?}");
}

/// b902: the chip of this Mac in the bar wears the word that the list of tabs wears for it (`this_mac_label`: `This Mac`, or the name that
/// `this_mac_name` gives) and not the name that the system gives the machine, which is what the network says that day.
#[gpui_kit::test]
fn the_chip_of_this_mac_in_the_bar_wears_the_name_the_settings_give_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx, 1000.0);
    cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.machines.update(cx, |machines, _| {
                machines.chips.push(Chip { name: "box".into(), host: Some("box.example.org".into()), status: Status::Ready, attention: 0 });
            });
            cx.notify();
        });
    });
    let width_of_the_name = |cx: &mut TestAppContext, named: &str| {
        cx.update(|cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.config.this_mac_name = named.to_string();
                cx.notify();
            });
        });
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        spots(cx, handle, "bar-computer-")["bar-computer-name-0"][2]
    };
    let plain = width_of_the_name(cx, "");
    assert_eq!(width_of_the_name(cx, "This Mac"), plain, "no name given is the word This Mac");
    let named = width_of_the_name(cx, "Studio upstairs in the corner");
    assert!(named > plain + 40.0, "the chip says the name that was given: {named} wide, against {plain} for This Mac");
}
