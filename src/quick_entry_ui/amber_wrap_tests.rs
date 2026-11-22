//! The amber line of the quick bar (what a waiting agent asks, and its choices as numbered buttons) keeps its choices inside the card (b3116). The card is as wide as `quick_entry::WIDTH` and no narrower, and a line
//! of choices that is longer than that wraps onto more lines, in the order of the numbers, where it used to run out of the card at its right edge and be cut off there. A choice that is longer than the card is wide
//! is cut by its own end and is not in two lines. Where the choices fit in one line, the line is the one it was: the ask on its left, the buttons at its right.

use super::*;
use crate::quick_entry::{Ask, Kind};
use crate::theme::Appearance;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::collections::BTreeSet;

/// The left, top, width and height of a box that was laid out.
type Spot = [f32; 4];

/// The inner side of the amber line: the card's own, as `SIDE` says it.
const SIDE_OF_LINE: f32 = SIDE;

fn spot(name: &str) -> Option<Spot> {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| [x, y, w, h])
}

/// The bar, open at its full size on an agent that waits and asks `question` with these choices: where the card, the head of the ask and each choice were laid out, and what of each choice is drawn (the card cuts what
/// stands out of it).
fn bar_asking(cx: &mut TestAppContext, question: &str, choices: &[String]) -> (Spot, Option<Spot>, Vec<(Spot, Spot)>) {
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    let ask = Ask { question: question.to_string(), choices: choices.to_vec(), words: true };
    let waiting = Agent { pane: (None, 1), name: "api".to_string(), place: Some("project".to_string()), kind: Kind::Terminal, look: Look::Waiting, secs: 30, ask: Some(ask) };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px((quick_entry::WIDTH + 2.0 * quick_entry::MARGIN) as f32), gpui_kit::px(quick_entry::window_height() as f32)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.set_agents(vec![waiting], Vec::new(), vec![(None, 1)], None, window, cx));
        crate::probe::forget_named("quick-entry-");
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
    let card = spot("quick-entry-card").expect("the card is drawn");
    let head = spot("quick-entry-ask");
    let made = (1..=choices.len().min(9))
        .map(|n| {
            let name = format!("quick-entry-choice-{n}");
            (spot(&name).unwrap_or_else(|| panic!("choice {n} is laid out")), crate::probe::visible_part(&name).unwrap_or_else(|| panic!("choice {n} is drawn")))
        })
        .collect();
    (card, head, made)
}

fn said(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// The most that an agent offers as choices of one ask is nine (`asking` takes nine): long ones, as the permission of a program words them.
fn nine_long_ones() -> Vec<String> {
    said(&[
        "Yes, run it this once",
        "Yes, and do not ask again for commands that start with cargo build in this folder",
        "Yes, and do not ask again for any command in this project until the agent is closed",
        "No, and tell the agent what to do instead of running it",
        "Yes, but only the first of the commands that it wrote",
        "Yes, and open the log of the command when it is done",
        "No, and stop the agent here",
        "Ask me again in five minutes",
        "Show me the whole command line first",
    ])
}

#[gpui_kit::test]
fn the_choices_of_the_amber_line_wrap_inside_the_card_at_the_narrowest_it_is(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // A choice of three hundred letters: no card is as wide, and it is still in it.
    let mut choices = nine_long_ones();
    choices[4] = "Yes, and ".to_string() + &"never ask again ".repeat(20);
    let (card, head, made) = bar_asking(cx, "Run the command that deletes the build folder?", &choices);
    assert!((card[2] - quick_entry::WIDTH as f32).abs() < 0.5, "the card is as wide as it is made: {card:?}");
    let (left, right, below) = (card[0], card[0] + card[2], card[1] + card[3]);
    for (ix, (laid, drawn)) in made.iter().enumerate() {
        let n = ix + 1;
        assert!(laid[0] >= left - 0.5 && laid[0] + laid[2] <= right + 0.5, "choice {n} stands from {:.1} to {:.1}, and the card from {left:.1} to {right:.1}", laid[0], laid[0] + laid[2]);
        assert!(laid[1] >= card[1] - 0.5 && laid[1] + laid[3] <= below + 0.5, "choice {n} stands from {:.1} to {:.1} down, and the card from {:.1} to {below:.1}", laid[1], laid[1] + laid[3], card[1]);
        assert!(drawn[2] >= laid[2] - 0.5 && drawn[3] >= laid[3] - 0.5, "choice {n} is laid out as {laid:?} and what is drawn of it is {drawn:?}: it is cut off");
    }
    let rows: BTreeSet<i32> = made.iter().map(|(laid, _)| laid[1].round() as i32).collect();
    assert!(rows.len() >= 3, "nine long choices do not fit in one or two lines: {rows:?}");
    // In the order of the numbers: a choice is after the one with the number before it, on its line or on a line below.
    let order = |laid: &Spot| (laid[1].round() as i32, laid[0].round() as i32);
    assert!(made.windows(2).all(|pair| order(&pair[0].0) < order(&pair[1].0)), "the choices are in the order of their numbers: {:?}", made.iter().map(|(laid, _)| order(laid)).collect::<Vec<_>>());
    // What the agent asks keeps room on the first line, and the choices do not take all of it.
    let head = head.expect("the ask is drawn");
    assert!(head[2] >= 100.0, "the ask has {:.1} points of the first line", head[2]);
    let first = made[0].0;
    assert!((head[1] + head[3] / 2.0 - (first[1] + first[3] / 2.0)).abs() <= 1.0, "the ask is on the first line, with the first choice, which is short: {head:?} {first:?}");
    // A choice that was wider than the card was cut at its own end: it fills the line it is on, and no more.
    let long = made[4].0;
    assert!(long[2] <= card[2] - 2.0 * SIDE_OF_LINE + 0.5, "the choice of three hundred letters is as wide as the card is inside: {long:?}");
}

#[gpui_kit::test]
fn the_choices_that_fit_stay_in_one_line_at_the_right_of_the_ask_as_they_were(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (card, head, made) = bar_asking(cx, "Run it?", &said(&["Yes", "No", "Always"]));
    let line: Vec<Spot> = made.iter().map(|(laid, _)| *laid).collect();
    assert!(line.iter().all(|laid| (laid[1] - line[0][1]).abs() < 0.5), "three short choices are one line: {line:?}");
    assert!(line.iter().all(|laid| (laid[3] - 22.0).abs() < 0.5), "each is 22 points tall: {line:?}");
    assert!(line.windows(2).all(|pair| pair[1][0] >= pair[0][0] + pair[0][2]), "side by side, in the order of the numbers: {line:?}");
    // The buttons end where the line's own side ends, and the ask is before them.
    let last = line[line.len() - 1];
    let gap = card[0] + card[2] - (last[0] + last[2]);
    assert!((gap - SIDE_OF_LINE).abs() <= 2.0, "the last choice ends {gap:.1} points from the card's side and the line's side is {SIDE_OF_LINE}");
    let head = head.expect("the ask is drawn");
    assert!(head[0] + head[2] <= line[0][0] + 0.5, "the ask ends before the first choice: {head:?} {:?}", line[0]);
    assert!((head[1] + head[3] / 2.0 - (line[0][1] + line[0][3] / 2.0)).abs() <= 1.0, "the ask and the buttons are on one line, at the middle of it: {head:?} {:?}", line[0]);
    // The line is as tall as it was: 22 points of button between two of 8 of padding.
    assert!((line[0][1] - card[1] - 8.0).abs() <= 2.0, "the line begins {:.1} points under the card's top", line[0][1] - card[1]);
}
