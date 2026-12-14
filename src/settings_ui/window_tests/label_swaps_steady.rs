//! What a button keeps when its own word changes: a `Copy` that says `Copied` for a while, a `Check again` that says `Looking…` while it looks. The button is in the box it was in, and so is what stands
//! beside it, whichever word it has: a hand that pressed it is still on it, and the words next to it do not slide. What is read is where each control was drawn, by its name; no size, colour, word or
//! gap is pinned. The windows are GPUI's test platform: nothing is read from the data folder.

use super::*;

/// How far a control may be from where it was and still be where it was: the layout rounds to half a point and the probe to a whole one.
const NEAR: f32 = 1.5;

fn same_box(a: Spot, b: Spot) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].into_iter().all(|(one, other)| (one - other).abs() <= NEAR)
}

/// Where each of `names` stands in a frame, for the one who reads a failure.
fn boxes(all: &Drawn, names: &[&str]) -> Vec<(String, Option<Spot>)> {
    names.iter().map(|name| (name.to_string(), all.0.get(*name).copied())).collect()
}

/// The names whose box is not the box they had at rest, with the two boxes.
fn moved(rest: &[(String, Option<Spot>)], later: &[(String, Option<Spot>)]) -> Vec<String> {
    rest.iter()
        .zip(later)
        .filter_map(|((name, was), (_, now))| match (was, now) {
            (Some(was), Some(now)) if same_box(*was, *now) => None,
            (Some(was), Some(now)) => Some(format!("{name} is [{:.0}, {:.0}, {:.0}, {:.0}] and was [{:.0}, {:.0}, {:.0}, {:.0}]", now.x, now.y, now.w, now.h, was.x, was.y, was.w, was.h)),
            _ => Some(format!("{name} is not drawn in both")),
        })
        .collect()
}

#[gpui_kit::test]
fn the_button_that_copies_the_version_stays_in_its_box_when_it_says_copied_and_so_do_the_version_and_the_build_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let names = ["about-copy-version", "about-version", "about-build"];
    let rest = boxes(&drawn(cx, handle), &names);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.version_copied = true;
            cx.notify();
        })
    });
    let copied = boxes(&drawn(cx, handle), &names);
    let moved = moved(&rest, &copied);
    assert!(moved.is_empty(), "the button keeps its box when its word changes, and what stands beside it keeps its own:\n{}", moved.join("\n"));
}
