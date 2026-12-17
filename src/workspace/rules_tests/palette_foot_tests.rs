//! The line at the foot of the one search in a window that is narrow (b209): its keys are given up in the order of their worth, the count of the
//! results first and `esc close` last, so that none is cut in the middle of its word at the right edge of the card, as the selection bar of a
//! Thread gives up its key caps before it is cut (`chat_ui::selection`). A window of GPUI's test platform holds the one search with a Thread
//! that says the word, whose row has the most keys.

use crate::palette::{Go, Palette, Sources};
use crate::session_index::{Index, Record, Said, Who};
use crate::sessions::Product;
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{arrived, spots, window};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, px, size};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// The keys of the foot of a row that is a Thread, from the one that is kept longest to the one that goes first.
const WORTH: [&str; 5] = ["palette-foot-close", "palette-foot-open-the-thread", "palette-foot-select", "palette-foot-split", "palette-foot-copy"];

/// The padding of the foot on each side, which the keys stay inside of.
const FOOT_PAD: f32 = 16.0;

/// The one search with the Thread that says the word, arrived: the keys are read against the card's edge, to the point, and the palette rises on its way in.
fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let record = Arc::new(Record {
            product: Product::Codex,
            id: "t1".to_string(),
            cwd: "/work/api".to_string(),
            title: "Release chores".to_string(),
            at: 1_800_000_000,
            // A hit is only shown while the file of its Thread is there.
            file: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")),
            len: 1,
            stamp: 1,
            messages: vec![Said { who: Who::You, at: None, text: "please regenerate the lockfile".into() }],
        });
        let sources = Sources { words: Some(Arc::new(Index::build(vec![record]))), ..Sources::default() };
        Palette::new(Go { entries: Vec::new(), sources, recent: Vec::new(), query: "lockfile".to_string(), mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    });
    arrived(cx, handle, "palette-");
    (guard, handle, view)
}

/// What the window draws of the palette when it is `width` points wide: the card, and each key of the foot.
fn drawn_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> BTreeMap<String, [f32; 4]> {
    cx.simulate_window_resize(handle, size(px(width), px(700.0)));
    cx.run_until_parked();
    spots(cx, handle, "palette-")
}

/// Which of the keys of `WORTH` the foot says.
fn kept(boxes: &BTreeMap<String, [f32; 4]>) -> Vec<bool> {
    WORTH.iter().map(|name| boxes.contains_key(*name)).collect()
}

#[gpui_kit::test]
fn a_wide_window_has_every_key_in_the_foot_of_a_thread_that_was_found(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx);
    let boxes = drawn_at(cx, handle, 1000.0);
    assert_eq!(kept(&boxes), vec![true; WORTH.len()], "every key is there where there is room: {boxes:?}");
}

#[gpui_kit::test]
fn a_narrow_window_gives_up_the_keys_of_the_foot_in_the_order_of_their_worth_and_cuts_none(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx);
    let mut before = vec![true; WORTH.len()];
    for width in [1000.0, 410.0, 360.0, 300.0] {
        let boxes = drawn_at(cx, handle, width);
        let card = boxes["palette-card"];
        let inner = card[0] + card[2] - FOOT_PAD;
        for name in WORTH.iter().filter(|name| boxes.contains_key(**name)) {
            let at = boxes[*name];
            assert!(at[0] >= card[0] && at[0] + at[2] <= inner + 0.5, "{name} is cut at {width} points: it lies from {} to {} and the card's inside ends at {inner}", at[0], at[0] + at[2]);
        }
        let now = kept(&boxes);
        assert!(now[0], "`esc close` is the last to go, and is there at {width} points: {boxes:?}");
        // What is kept is the first of the keys in the order of their worth, so that no key stays where one that is worth more is gone.
        assert!(now.windows(2).all(|pair| pair[0] || !pair[1]), "at {width} points the keys that are left are not the first of the order of their worth: {now:?}");
        assert!(now.iter().zip(&before).all(|(now, before)| *before || !*now), "a narrower window brings no key back: {now:?} after {before:?}");
        before = now;
    }
    assert!(before.iter().filter(|kept| **kept).count() < WORTH.len(), "at 300 points some key had to go: {before:?}");
}
