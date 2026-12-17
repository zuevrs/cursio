//! The bar over the selected words of the field in windows of other sizes: a wide one, a narrow pane as the phone's, a low window. Wherever the words are (the first word of a line, the
//! last, in the middle, across the rows that a narrow field wraps them to), the bar is inside the window and covers none of the selected words. How the place is worked out is
//! `format_bar::place` (`tests/format_bar_tests.rs`); this is the bar as the window drew it.

use super::format_keys::say;
use super::new_room::drawn;
use super::*;
use std::ops::Range;

/// A line that a narrow field wraps to several rows.
const LONG: &str = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon";

/// Selections of `LONG`: the first word, one in the middle, the last, and a stretch that runs over several rows where the field is narrow.
fn picks() -> Vec<(&'static str, Range<usize>)> {
    let word = |needle: &str| {
        let at = LONG.find(needle).unwrap();
        at..at + needle.len()
    };
    vec![
        ("the first word", word("alpha")),
        ("a word in the middle", word("kappa")),
        ("the last word", word("upsilon")),
        ("a stretch of rows", LONG.find("beta").unwrap()..LONG.find("iota").unwrap() + "iota".len()),
    ]
}

/// The ranges of the words of `selected`, one for each.
fn words_of(selected: &Range<usize>) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = None;
    for (at, letter) in LONG[selected.clone()].char_indices().chain([(selected.len(), ' ')]) {
        match (letter.is_whitespace(), start) {
            (false, None) => start = Some(at),
            (true, Some(begin)) => {
                found.push(selected.start + begin..selected.start + at);
                start = None;
            }
            _ => {}
        }
    }
    found
}

/// A box as (x, y, width, height), with the sides that the kit may give a negative size to put right.
fn upright(bounds: gpui_kit::Bounds<gpui_kit::Pixels>) -> (f32, f32, f32, f32) {
    let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    (x.min(x + w), y.min(y + h), w.abs(), h.abs())
}

fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 - 0.5 && b.0 < a.0 + a.2 - 0.5 && a.1 < b.1 + b.3 - 0.5 && b.1 < a.1 + a.3 - 0.5
}

#[gpui_kit::test]
fn the_bar_is_inside_the_window_and_covers_none_of_the_selected_words_in_narrow_and_low_windows(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    for (width, height) in [(860.0f32, 700.0f32), (480.0, 700.0), (360.0, 700.0), (320.0, 620.0), (860.0, 320.0), (420.0, 320.0)] {
        cx.update_window(handle, |_, window, cx| {
            let field = view.read(cx).focus.clone();
            window.focus(&field, cx);
            let _ = drawn(window, cx, width, height);
            for (label, selected) in picks() {
                let here = format!("{width}x{height}, {label}");
                say(&view, LONG, selected.clone(), window, cx);
                let boxes = drawn(window, cx, width, height);
                let bar = *boxes.get("chat-format-bar").unwrap_or_else(|| panic!("{here}: the bar is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
                assert!(bar.0 >= -0.5 && bar.0 + bar.2 <= width + 0.5, "{here}: the bar is inside the window sideways: {bar:?}");
                assert!(bar.1 >= -0.5 && bar.1 + bar.3 <= height + 0.5, "{here}: and from the top to the foot: {bar:?}");
                for word in words_of(&selected) {
                    let seen = view.read(cx).composer.read(cx).range_to_bounds(&word).unwrap_or_else(|| panic!("{here}: the field has drawn {:?}", &LONG[word.clone()]));
                    assert!(!overlap(bar, upright(seen)), "{here}: the bar {bar:?} covers {:?} at {:?}", &LONG[word.clone()], upright(seen));
                }
            }
        })
        .unwrap();
    }
}
