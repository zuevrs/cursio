//! What the palette says in its rows and in its foot: its keys are plain faint words in a row, as a menu writes them, and caps only in the
//! foot where a key is the thing being told (S2-11); with nothing found the foot has the one key of use, and the prefixes are chips and
//! not a sentence (S2-13).

use crate::palette::{Command, Entry, Go, Palette, Sources};
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{arrived, drawn, spots, window};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

/// A palette that is the one search, with six commands that have keys and three tabs (whose rows say a number), with `query` typed. It has arrived: the first test reads
/// the boxes of its list and foot against the quads that were painted in them, and the palette rises on its way in.
fn open(cx: &mut TestAppContext, query: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut entries: Vec<Entry> = Command::ALL.iter().copied().filter(|command| command.shortcut().is_some()).take(6).map(Entry::command).collect();
        entries.extend((0..3).map(|n| Entry::tab(n, &format!("tab {n}"), None)));
        Palette::new(Go { entries, sources: Sources::default(), recent: Vec::new(), query: query.to_string(), mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    });
    arrived(cx, handle, "palette-");
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_palettes_keys_are_plain_words_in_its_rows_and_caps_only_in_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, "");
    let boxes = spots(cx, handle, "palette-");
    let (list, foot) = (boxes["palette-list"], boxes["palette-foot-close"]);
    assert!(list[3] > 200.0, "the rows are drawn: {boxes:?}");
    let (scale, quads) = cx.update_window(handle, |_, window, _| (window.scale_factor(), window.painted_quads())).expect("the window is open");
    // A cap is a rounded quad of one height; the foot has some (`esc`), so that is the height to look for in the rows.
    let rounded: Vec<([f32; 4], f32)> = quads
        .iter()
        .map(|quad| {
            let at = [f64::from(quad.bounds.origin.x) as f32 / scale, f64::from(quad.bounds.origin.y) as f32 / scale, f64::from(quad.bounds.size.width) as f32 / scale, f64::from(quad.bounds.size.height) as f32 / scale];
            (at, f64::from(quad.corner_radii.top_left) as f32 / scale)
        })
        .filter(|(_, radius)| *radius > 0.0)
        .collect();
    let inside = |at: &[f32; 4], region: [f32; 4]| at[0] >= region[0] - 0.5 && at[1] >= region[1] - 0.5 && at[0] + at[2] <= region[0] + region[2] + 0.5 && at[1] + at[3] <= region[1] + region[3] + 0.5;
    let in_foot: Vec<[f32; 4]> = rounded.iter().map(|(at, _)| *at).filter(|at| inside(at, foot)).collect();
    assert!(!in_foot.is_empty(), "the foot keeps its caps: {foot:?}");
    let cap = in_foot.iter().map(|at| at[3]).fold(f32::MAX, f32::min);
    let caps_in_rows: Vec<[f32; 4]> = rounded.iter().map(|(at, _)| *at).filter(|at| inside(at, list) && (at[3] - cap).abs() < 0.75 && at[2] <= cap * 3.5).collect();
    assert!(caps_in_rows.is_empty(), "a row of the palette has a key cap ({cap} high) where a menu has plain words: {caps_in_rows:?}");
}

#[gpui_kit::test]
fn an_empty_search_has_no_select_and_run_and_says_its_prefixes_as_chips(cx: &mut TestAppContext) {
    {
        let (_guard, handle, _view) = open(cx, "");
        let names = drawn(cx, handle, "palette-");
        for wanted in ["palette-foot-select", "palette-foot-close", "palette-prefix-files"] {
            assert!(names.iter().any(|name| name == wanted), "with rows the foot and the chips say {wanted}: {names:?}");
        }
    }
    let (_guard, handle, _view) = open(cx, "zzzqqq");
    let names: Vec<String> = drawn(cx, handle, "palette-").into_iter().chain(drawn(cx, handle, "state-")).collect();
    let foot: Vec<&String> = names.iter().filter(|name| name.starts_with("palette-foot-")).collect();
    assert_eq!(foot, ["palette-foot-close"], "with nothing found the foot is `esc close` and no select or run: {names:?}");
    assert!(names.iter().any(|name| name == "state-palette-empty"), "it says nothing matches: {names:?}");
    let chips = names.iter().filter(|name| name.starts_with("palette-prefix-")).count();
    assert!(chips >= 4, "the prefixes are chips under the field, as before anything is typed: {names:?}");
}
