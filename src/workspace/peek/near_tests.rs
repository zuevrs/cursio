//! A change of thousands of lines over the panes, in a window of GPUI's test platform: only the rows near what is seen are built (a gap of their height stands for the rest), the
//! body is as long as the change is, and the rows that come into view are built where the body is scrolled to. A folder of the test's own with real git.

use super::more_tests::{Scene, frame, open, press, project, scene};
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::TestAppContext;

/// A row that a frame built: its number in the piece, and where it stands (its top and bottom, in the window).
type Built = (usize, f32, f32);
/// Where the body shows its rows: its top and bottom, in the window.
type View = (f32, f32);

/// The rows of the first piece that a frame built, and where the body shows them.
fn standing(cx: &mut TestAppContext, scene: &Scene) -> (Vec<Built>, View) {
    let mut rows: Vec<Built> = spots(cx, scene.handle, "peek-line-0-")
        .into_iter()
        .filter_map(|(name, [_, top, _, height])| Some((name.rsplit('-').next()?.parse().ok()?, top, top + height)))
        .collect();
    rows.sort_by_key(|row| row.0);
    let view = cx.update(|cx| {
        let bounds = scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at").scroll.bounds();
        (f32::from(bounds.top()), f32::from(bounds.bottom()))
    });
    (rows, view)
}

/// What a frame built is a short run of rows that is whole, that reaches over what the body shows, and that is no more than a few screens of it. `drawn` is how many rows the change draws.
fn assert_near(cx: &mut TestAppContext, scene: &Scene, at: &str, drawn: usize) -> Vec<usize> {
    let (rows, view) = standing(cx, scene);
    assert!(!rows.is_empty(), "{at}: no row is built");
    assert!(rows.len() < drawn / 5, "{at}: {} rows are built of the {drawn} that the change draws", rows.len());
    assert!(rows.windows(2).all(|pair| pair[1].0 == pair[0].0 + 1), "{at}: the rows that are built are not one run: {:?}", rows.iter().map(|row| row.0).collect::<Vec<_>>());
    let (first, last) = (rows[0], rows[rows.len() - 1]);
    assert!(first.0 == 0 || first.1 <= view.0, "{at}: the first row built, {}, stands at {} and the body shows from {}", first.0, first.1, view.0);
    assert!(last.0 == drawn - 1 || last.2 >= view.1, "{at}: the last row built, {}, ends at {} and the body shows to {}", last.0, last.2, view.1);
    rows.iter().map(|row| row.0).collect()
}

fn long_change(cx: &mut TestAppContext, split: bool, name: &str) {
    // Every one of three thousand lines written over: a piece of six thousand lines in the unified view, of which the first fifteen hundred are drawn. MENDED to the new fact (b5170, rule 8):
    // the budget of `MOST_DRAWN` is a count of lines in both views, and a pair of the split view holds two of them here (the line that went and the one that came), so the split view
    // draws seven hundred and fifty rows and the usual one fifteen hundred.
    let drawn = if split { MOST_DRAWN / 2 } else { MOST_DRAWN };
    let every: Vec<usize> = (1..=3000).collect();
    let project = project(name, 3000, &every);
    let scene = scene(cx, project.path(), split);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    frame(cx, &scene);
    frame(cx, &scene);
    let top = assert_near(cx, &scene, "at the top", drawn);
    assert_eq!(top[0], 0, "the first row is built at the top");
    let (rows, view) = standing(cx, &scene);
    let row = rows[0].2 - rows[0].1;
    let most = cx.update(|cx| f32::from(scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at").scroll.max_offset().y));
    assert!(most + (view.1 - view.0) >= drawn as f32 * row, "the body is as long as the rows that are drawn even where few are built: it scrolls {most}, a row is {row}, {drawn} are drawn");

    press(cx, &scene, "end");
    let end = assert_near(cx, &scene, "at the end", drawn);
    assert_eq!(end.last(), Some(&(drawn - 1)), "the last row is built at the end");
    assert!(!end.contains(&0), "the rows of the top are not built at the end");

    press(cx, &scene, "home");
    let again = assert_near(cx, &scene, "back at the top", drawn);
    assert_eq!(again[0], 0);
    assert!(!again.contains(&(drawn - 1)), "the rows of the end are not built at the top");

    // A page at a time into the middle: the rows that were built follow what is seen.
    for _ in 0..20 * drawn / MOST_DRAWN {
        press(cx, &scene, "pagedown");
    }
    let middle = assert_near(cx, &scene, "in the middle", drawn);
    assert!(middle[0] > 100 && middle[middle.len() - 1] < drawn - 100, "pages down to the middle of the change: rows {}..{}", middle[0], middle[middle.len() - 1]);
}

#[gpui_kit::test]
fn a_long_change_builds_the_rows_near_what_is_seen_and_they_follow_the_scroll(cx: &mut TestAppContext) {
    long_change(cx, false, "near_unified");
}

#[gpui_kit::test]
fn a_long_change_side_by_side_builds_the_rows_near_what_is_seen_and_they_follow_the_scroll(cx: &mut TestAppContext) {
    long_change(cx, true, "near_split");
}
