//! The Computers page when nothing was asked and at the size of a small window (the second audit's P2-11, P2-12 and P2-13): an idle
//! row is one line high, a computer that has no Cursio says its whole sentence, and the address box shows its whole hint. The rule
//! that an answer moves nothing is in `computers.rs` (`computer_rows_hold_still_...`); here is what comes before it.

use super::welcome_settings::narrow;
use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// How wide `text` is on one line at `size` in the window's own font, in points: what the box that holds it is measured against.
fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str, size: f32) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(text.len());
        f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width) / crate::scale::factor()
    })
    .expect("the window is open")
}

/// What a computer that has no Cursio answers with, as the window gets it: what the far end said and what to do about it (`explain`).
fn no_cursio_there(host: &str) -> String {
    remote::explain("sh: 1: exec: cursio: not found", host)
}

/// The most that a row of a computer that was never asked may take, with the line between it and the next: its own line (44; 37 when the
/// density is compact), and the line. A row that kept the room of an answer for nothing took 32 more.
const IDLE_ROW_MOST: f32 = 50.0;

#[gpui_kit::test]
fn an_idle_computer_row_is_one_line_high_and_the_press_that_asks_it_opens_room_for_the_answer_once(cx: &mut TestAppContext) {
    let cfg = Config { machines: vec![machine("one", "me@one"), machine("two", "me@two"), machine("three", "me@three")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &cfg);
    // The card rises for 120 ms when the page opens: wait it out, or the rows are measured in the middle of it.
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));

    let idle = drawn(cx, handle);
    let step = |boxes: &Drawn, a: &str, b: &str| boxes.at(b).y - boxes.at(a).y;
    let (first, second) = (step(&idle, "machine-row-0", "machine-row-1"), step(&idle, "machine-row-1", "machine-row-2"));
    assert!(first > 36.0 && first <= IDLE_ROW_MOST, "a row that was never asked is {first} points from the next one, not one line");
    assert!(same(first, second), "the idle rows are not all of a height: {first} and {second}");

    // The press on Check marks the computer at once (`reach` does it before it asks anything): the room for the answer opens there, and it
    // is the only time the rows below move.
    let ask = |cx: &mut TestAppContext, standing: Standing| {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.standing.insert("one".into(), standing);
                cx.notify();
            });
        })
        .expect("the window is open");
        drawn(cx, handle)
    };
    let asking = ask(cx, Standing::Trying);
    let room = asking.at("machine-row-1").y - idle.at("machine-row-1").y;
    assert!(same(room, crate::settings_ui::computers::ANSWER_ROOM), "the press moved the next row by {room}, not the room of an answer");
    assert!(same(asking.at("machine-row-2").y - idle.at("machine-row-2").y, room), "the third row did not move with the second");

    // And what answers then lands in that room: nothing under it moves.
    let answered = ask(cx, Standing::Failed(no_cursio_there("me@one")));
    for below in ["machine-row-1", "machine-row-2", "machine-add-open"] {
        assert_eq!(answered.at(below).y, asking.at(below).y, "{below} moved when the computer answered");
    }
}

#[gpui_kit::test]
fn a_computer_that_has_no_cursio_shows_its_whole_sentence_at_640(cx: &mut TestAppContext) {
    let cfg = Config { machines: vec![machine("bare", "me@bare.example")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &cfg);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert("bare".into(), Standing::Failed(no_cursio_there("me@bare.example")));
            cx.notify();
        });
    })
    .expect("the window is open");

    let boxes = narrow(cx, handle, 640.0, 900.0);
    let told = boxes.at("machine-told-0");
    let said = width_of(cx, handle, remote::NOT_ON_THE_COMPUTER, 12.0);
    // The words go on under themselves when the card is too narrow for them on one line: the lines that the box has are all the lines that
    // the sentence needs (a cut one has the height of one line and the width of two).
    let room = told.w;
    let needed = (said / room).ceil().max(1.0);
    assert!(needed <= 2.0, "the sentence needs {needed} lines in a box {room} wide");
    assert!(told.h + 0.5 >= needed * 17.0, "{said} points of words in a box {room} by {}: the sentence is cut", told.h);
    // It is the short sentence: the long one (`NOT_THERE` and what to do) was the one that was cut.
    assert!(remote::NOT_ON_THE_COMPUTER.len() < 80, "{}", remote::NOT_ON_THE_COMPUTER);
    // The press that mends it is on the row, and the row has not moved off the card.
    let (install, body) = (boxes.at("install-machine-0"), boxes.at("settings-body"));
    assert!(install.right() <= body.right() && told.right() <= body.right(), "{install:?} {told:?} {body:?}");
}

#[gpui_kit::test]
fn a_sentence_that_is_longer_than_the_card_goes_on_under_itself_and_is_not_cut(cx: &mut TestAppContext) {
    // A host that is long makes the sentence of the changed key long: it is the one the old row cut with an ellipsis.
    let host = "me@a-computer-with-a-very-long-name.in-a-network.example.com";
    let cfg = Config { machines: vec![machine("long", host)], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &cfg);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert(
                "long".into(),
                Standing::Failed(format!("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.\n\nThe host key of {host} has changed.")),
            );
            cx.notify();
        });
    })
    .expect("the window is open");

    let boxes = narrow(cx, handle, 640.0, 900.0);
    let told = boxes.at("machine-told-0");
    let (_, line, _) = remote::row_state(remote::needs_of("Host key verification failed. HOST IDENTIFICATION HAS CHANGED"), false, true, host);
    let said = width_of(cx, handle, &line.expect("a sentence"), 12.0);
    let room = told.w;
    assert!(said > room, "the sentence is not longer than its box ({said} and {room}): the test says nothing");
    let needed = (said / room).ceil();
    assert!(told.h + 0.5 >= needed * 17.0, "{said} points of words in a box {room} by {}: the sentence is cut", told.h);
}

#[gpui_kit::test]
fn the_hint_of_the_address_box_is_whole_at_640(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    // The box is in the form that the button under the list opens.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.machine_form_open(window, cx))).expect("the window is open");
    let boxes = narrow(cx, handle, 640.0, 900.0);
    let host = boxes.at("machine-host");
    let hint = width_of(cx, handle, page_words::MACHINE_HOST_HINT, 13.0);
    // MENDED to the new fact: `Cancel` and `Add` are words inside the box at its end, so the hint has the room from the padding of the box to the first of them. The words are the whole of the hint: its last word ends before it.
    let room = boxes.at("machine-cancel").x - host.x - controls::MD;
    assert!(hint <= room, "the hint is {hint} points wide and the address box has {room} for it at 640");
    assert!(page_words::MACHINE_HOST_HINT.ends_with("your ssh config"), "{}", page_words::MACHINE_HOST_HINT);
}
