//! Settings: the small Reset beside a row whose value is not the default (b3476, after Rex Beta's `SettingsResetButton`). A number or a choice that has been moved has it, one that has not has none, a
//! switch never has one (it is its own way back), and a press takes the keys of that row, and only that row's, out of the file.

use super::cursor_rows::into_view;
use super::*;
use crate::config_edit::apply;

/// The names of the Reset buttons that a page draws with every fold of it open, in a window of the walk's own (the lock of the windows is the caller's).
fn resets(cx: &mut TestAppContext, page: Page, config: &Config) -> Vec<String> {
    let (handle, view) = settings_window_held(cx, page, config);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.extend(terminal_folds::ids());
            view.expanded_advanced.extend([ADVANCED_AGENTS, tools_page::ADVANCED_TOOLS]);
            cx.notify();
        })
    })
    .expect("the window is open");
    let names = drawn(cx, handle).0.keys().filter(|name| name.ends_with("-reset")).cloned().collect();
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    names
}

/// The controls whose own name ends in `-reset` and are not this one's: the buttons that put a thing of their own back (the selection colours, the fallback fonts, the browser's settings, and
/// the three text fields of the Projects page, the branch prefix and the two commands of a Worktree, each of which has its Reset beside its Use), and the switch of the notice that a limit has reset.
/// MENDED to the new fact (found by the lane's tests on 2026-11-24): the three fields were rows of other packs that this one's own tree did not have, so its list was three names short.
/// MENDED to the new fact again: the key row of the command that resumes when a limit resets is named after the command and so ends in `-reset`, and it is a row of keys, not a Reset.
fn is_old(name: &str) -> bool {
    matches!(
        name,
        "selection-colours-reset"
            | "font-fallback-reset"
            | "settings-browser-reset"
            | "told-limit-reset"
            | "branch-prefix-reset"
            | "worktree-made-reset"
            | "worktree-removed-reset"
            | "key-row-resume-at-reset"
    )
}

#[gpui_kit::test]
fn no_row_of_any_page_has_a_reset_while_every_value_is_the_default(cx: &mut TestAppContext) {
    let _lock = lock_window();
    let mut seen = Vec::new();
    for page in Page::ALL {
        for name in resets(cx, page, &Config::default()).into_iter().filter(|name| !is_old(name)) {
            seen.push(format!("{page:?}: {name}"));
        }
    }
    assert!(seen.is_empty(), "a Reset is drawn at the defaults: {seen:?}");
}

#[gpui_kit::test]
fn a_number_that_was_moved_has_a_reset_to_the_left_of_its_arrows_and_a_press_takes_its_key_out(cx: &mut TestAppContext) {
    let config = Config::parse("[font]\nline_height = 1.4\nsize = 17\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    let shown = || boxes.0.keys().filter(|key| key.contains("reset")).cloned().collect::<Vec<_>>();
    for name in ["font-line-height", "font-size"] {
        let (reset, down) = (format!("{name}-reset"), format!("{name}-down"));
        assert!(boxes.has(&reset), "{name} stands away from the default and has a Reset; what is drawn: {:?}", shown());
        assert!(boxes.at(&reset).x < boxes.at(&down).x && same(boxes.at(&reset).y, boxes.at(&down).y), "{name}: the Reset is on the line of the arrows, before them");
    }
    // A number that was not moved has none.
    assert!(!boxes.has("font-cell-width-reset"), "{:?}", shown());
    assert!(!boxes.has("terminal-padding-x-reset"), "{:?}", shown());
    into_view(cx, handle, &view, "font-line-height-reset");
    click(cx, handle, "font-line-height-reset");
    assert_eq!(*picked.borrow(), [Pick::ResetRow(vec![("font", "line_height")])]);
    // What the file comes to: the line is gone, the other line of the table stays, and what answers is the shipped value.
    let file = "# my fonts\n[font]\nline_height = 1.4\nsize = 17\n";
    let after = apply(file, &picked.borrow()[0].changes()).expect("the file is a config");
    assert!(!after.contains("line_height") && after.contains("size = 17") && after.contains("# my fonts"), "{after}");
    assert_eq!(Config::parse(&after).unwrap().font.line_height, Config::default().font.line_height);
}

#[gpui_kit::test]
fn a_track_has_a_reset_for_every_word_but_the_default_one(cx: &mut TestAppContext) {
    let _lock = lock_window();
    // MENDED (his A1163d): the row was `Thicker text`, whose words are words of `Stroke weight` now: Normal is the default, and a file that still has an older key off its usual value has the Reset too,
    // since the row shows what the older keys come to.
    for (text, moved) in [
        ("stroke_weight = \"normal\"", false),
        ("stroke_weight = \"thinner\"", true),
        ("stroke_weight = \"thicker\"", true),
        ("thicken = \"off\"", false),
        ("thicken = \"light\"", true),
        ("thin = \"strong\"", true),
        ("weight = \"medium\"", true),
        ("weight = \"medium\"\nthin = \"light\"", true),
        ("stroke_weight = \"normal\"\nthin = \"light\"", false),
    ] {
        let config = Config::parse(&format!("[font]\n{text}\n")).unwrap();
        let names = resets(cx, Page::Terminal, &config);
        assert_eq!(names.iter().any(|name| name == "font-stroke-weight-reset"), moved, "{text:?}: {names:?}");
    }
}

#[gpui_kit::test]
fn a_press_on_the_reset_of_a_track_names_its_key_and_only_its_key(cx: &mut TestAppContext) {
    // MENDED (his A1163d): the row is `Stroke weight`, and its Reset takes the word and the three older keys out, whichever the file has.
    let file = "[font]\nstroke_weight = \"thicker\"\nthicken = \"strong\"\nthin = \"light\"\nweight = \"medium\"\nsize = 17\n";
    let config = Config::parse(file).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "font-stroke-weight-reset");
    click(cx, handle, "font-stroke-weight-reset");
    assert_eq!(
        *picked.borrow(),
        [Pick::ResetRow(vec![("font", "stroke_weight"), ("font", "weight"), ("font", "thicken"), ("font", "thin")])],
        "the size that was moved too is left where it is"
    );
    let after = apply(file, &picked.borrow()[0].changes()).expect("the file is a config");
    let font = Config::parse(&after).unwrap().font;
    assert_eq!((font.stroke(), font.size), (crate::config::StrokeWeight::Normal, 17.0), "{after}");
    assert!(!after.contains("stroke_weight") && !after.contains("thicken") && !after.contains("thin =") && !after.contains("weight ="), "{after}");
}

#[gpui_kit::test]
fn a_list_under_a_chip_has_one_too(cx: &mut TestAppContext) {
    // MENDED (his A1163d, "the same thing twice"): `Blink speed` was the example, and its row is gone with the one fact it shared with the time. `Shape` is four words too, so a chip and a list; Block is not its default.
    for (word, moved) in [("auto", false), ("underline", true)] {
        let _lock = lock_window();
        let config = Config::parse(&format!("[terminal]\ncursor_shape = \"{word}\"\n")).unwrap();
        let names = resets(cx, Page::Terminal, &config);
        assert_eq!(names.iter().any(|name| name == "cursor-shape-reset"), moved, "cursor_shape = {word}: {names:?}");
    }
}

#[gpui_kit::test]
fn the_place_of_the_tabs_is_put_back_with_every_key_that_any_place_writes(cx: &mut TestAppContext) {
    // One choice that writes the layout and the edge: a strip at the bottom is two keys of the file, and the button takes out those and the third that the other places write.
    let file = "tabs = \"horizontal\"\nstrip_at = \"bottom\"\n";
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse(file).unwrap());
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "tabs-side-reset");
    click(cx, handle, "tabs-side-reset");
    let picks = picked.borrow().clone();
    assert!(
        matches!(picks.as_slice(), [Pick::ResetRow(keys)] if keys.contains(&("", "tabs")) && keys.contains(&("", "strip_at")) && keys.contains(&("", "tabs_side"))),
        "{picks:?}"
    );
    let after = apply(file, &picks[0].changes()).unwrap();
    assert_eq!(Config::parse(&after).unwrap(), Config::parse("").unwrap(), "{after}");
}

#[gpui_kit::test]
fn a_switch_has_none_though_it_is_not_at_its_default(cx: &mut TestAppContext) {
    let _lock = lock_window();
    // Switches that the default leaves off, turned on: the way back of a switch is the switch.
    let config = Config::parse("[terminal]\ncursor_trail = true\ncursor_glow = true\n").unwrap();
    let names = resets(cx, Page::Terminal, &config);
    assert!(!names.iter().any(|name| name.starts_with("cursor-trail") || name.starts_with("cursor-glow")), "{names:?}");
}

#[gpui_kit::test]
fn a_key_that_the_program_decides_has_a_reset_only_once_its_line_is_written(cx: &mut TestAppContext) {
    let _lock = lock_window();
    // `New tab` and the padding of the terminal are left to the program while the file says nothing, and a word that the row writes is then always a line that was not there: the row shows
    // what the program does, and there is nothing to take out until a line is written, even one that says what the program would have done.
    for (page, file, name, written) in [
        (Page::General, "", "settings-new-tab-reset", false),
        (Page::General, "new_tab = \"terminal\"\n", "settings-new-tab-reset", true),
        (Page::Terminal, "", "terminal-padding-x-reset", false),
        (Page::Terminal, "[terminal]\npadding_x = 12\n", "terminal-padding-x-reset", true),
    ] {
        let names = resets(cx, page, &Config::parse(file).unwrap());
        assert_eq!(names.iter().any(|shown| shown == name), written, "the file {file:?}: {names:?}");
    }
}
