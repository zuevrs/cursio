//! One name and what follows it, on one line in one size (b42, the half-point baseline fault of `fix18_row_look`). The strip's tab, the
//! sidebar's row, the tab in front that the bar names, and the heads of a change and of a file said a name in one size and its folder in a
//! smaller one on `items_baseline()`: a text has no baseline for a flex row, so the two boxes were lined up by their bottoms and the smaller
//! one rode 0.4 to 0.6 points off the larger (`look_rules/baseline_tests.rs` keeps the call from coming back). Each says the two with
//! `name_and_rest` now, and here they are read where they are drawn: the name and its rest have one top and one height.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabsLayout;
use crate::disk::Change;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The two pieces of a line are drawn, on one top and as high as each other: one size is one box and one baseline.
fn on_one_line(name: &str, rest: &str) {
    let (Some(first), Some(second)) = (probe::drawn_of(name), probe::drawn_of(rest)) else {
        panic!("{name} and {rest} are both drawn; seen:\n{}", probe::all());
    };
    assert!((first.1 - second.1).abs() < 0.01, "{name} stands at {} and {rest} at {}: {} points off", first.1, second.1, (first.1 - second.1).abs());
    assert!((first.3 - second.3).abs() < 0.01, "{name} is {} high and {rest} is {}", first.3, second.3);
    assert!(second.2 > 0.0 && first.2 > 0.0, "both have a width: {} and {}", first.2, second.2);
}

/// Two tabs that run the same thing (`work`, the title its program gave) in two folders, so that each says its folder after its name: a tab
/// that a person named says that name and no folder (`tabs::title_of`), so these have no name of their own. `eye` is the sidebar's eye: on,
/// its list holds only the tabs with an agent in them, and a pair of shells has no row there.
fn twin_tabs(cx: &mut TestAppContext, vertical: bool, eye: bool, size: (f32, f32)) -> Opened {
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if vertical {
            ws.config.tabs = TabsLayout::Vertical;
        }
        ws.sidebar.activity = eye;
        tab_of(&mut ws, &[1], "work", window, cx);
        tab_of(&mut ws, &[2], "work", window, cx);
        for tab in &mut ws.tabs {
            tab.name = None;
        }
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        for (id, folder) in [(1, "/tmp/name-line/alpha"), (2, "/tmp/name-line/beta")] {
            let terminal = view.read(cx).panes[&id].terminal.clone();
            terminal.update(cx, |terminal, _| {
                terminal.title = Some("work".to_string());
                terminal.cwd = Some(PathBuf::from(folder));
            });
        }
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view)
}

#[gpui_kit::test]
fn a_tab_of_the_strip_says_its_name_and_its_folder_on_one_top(cx: &mut TestAppContext) {
    let _opened = twin_tabs(cx, false, false, (1100.0, 700.0));
    for ix in 0..2 {
        on_one_line(&format!("tabs-title-name-{ix}"), &format!("tabs-title-rest-{ix}"));
    }
}

#[gpui_kit::test]
fn a_row_of_the_sidebar_says_its_title_and_its_place_on_one_top(cx: &mut TestAppContext) {
    let _opened = twin_tabs(cx, true, false, (1100.0, 700.0));
    for ix in 0..2 {
        on_one_line(&format!("side-title-name-{ix}"), &format!("side-title-rest-{ix}"));
    }
}

#[gpui_kit::test]
fn the_tab_in_front_that_the_bar_names_says_its_name_and_its_folder_on_one_top(cx: &mut TestAppContext) {
    // With the eye on the list has no row for a shell, and the bar names the tab in front instead (`sidebar::top`). Since design22_one_row_chrome the head of a pane stands in the
    // bar's row while the list is on the screen and says the name there (`head_row_tests`), so the bar names the tab only where the list is not drawn: here a list that hides
    // itself (`tabs_hide`), where the name and its folder are read on one top now (they were read with the list drawn). Mended to the new fact (his A1156a, then his A1163a, rule 8): a list that
    // hides is one row on a Mac at either edge and has no bar to name a tab, so the bar that names it is the one a window of Windows keeps (`one_row_allowed`).
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, view) = twin_tabs(cx, true, true, (1100.0, 700.0));
    view.update(cx, |ws, cx| {
        ws.config.tabs_hide = crate::config::TabsHide::Auto;
        cx.notify();
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(probe::drawn_of("side-tab-0").is_none(), "no list is drawn, so no row of it:\n{}", probe::all());
    on_one_line("side-front-name-0", "side-front-rest-0");
}

#[gpui_kit::test]
fn the_head_of_a_change_says_its_file_and_its_folders_on_one_top(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        ws.files.tree = Some(crate::files::Tree::far(PathBuf::from("/tmp/name-line-peek")));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(800.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.card_peek(Change { path: "notes/deep/a.md".to_string(), mark: crate::files::Mark::Untracked, from: None }, None, window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    on_one_line("peek-title-name-0", "peek-title-rest-0");
}

#[gpui_kit::test]
fn the_head_of_a_file_says_its_name_and_its_folders_on_one_top(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        ws.files.tree = Some(crate::files::Tree::far(PathBuf::from("/tmp/name-line-files")));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(800.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| {
            let root = ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf()).expect("the stand-in tree");
            ws.preview_open(&root.join("deep/a.rs"), window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    // The file is read in the panel, which grows to its width over a moment of the motion clock: the clock goes past the end of it and the head is read where it stands.
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    on_one_line("preview-title-name-0", "preview-title-rest-0");
}

/// The fault itself, measured once where it was: a name of 13 points and a folder of 11.5 on `items_baseline()` have baselines that stand off
/// each other by more than a fifth of a point (this is why the call is gone from the rows), and the same two in one size have one. Only
/// where the text system is the Mac's: that is where the fault was seen and pictured.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn two_sizes_on_a_baseline_row_stand_off_each_other_and_one_size_does_not(cx: &mut TestAppContext) {
    use gpui_kit::{Context, IntoElement, Render, Window};

    struct Rows;
    impl Render for Rows {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let theme = crate::theme::Theme::new(crate::theme::Appearance::Dark);
            let crooked = div()
                .flex()
                .items_baseline()
                .gap(px(6.0))
                .child(probe::named(div().text_size(px(13.0)).child("work"), || "crooked-name".to_string()))
                .child(probe::named(div().text_size(px(11.5)).child("alpha"), || "crooked-rest".to_string()));
            let straight = name_and_rest::name_and_rest(
                13.0,
                6.0,
                ("work".into(), theme.text, gpui_kit::FontWeight::NORMAL),
                Some(("alpha".into(), theme.text_faint)),
                ("straight", 0),
            );
            div().w(px(300.0)).flex().flex_col().gap(px(8.0)).child(crooked).child(straight)
        }
    }

    let (_guard, handle, _view) = window(cx, |_, _| Rows);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        // Where the baseline of a line of text stands: the top of its box and what GPUI puts above the baseline in a box of that height.
        let font = window.text_style().font();
        let font_id = window.text_system().resolve_font(&font);
        let baseline = |name: &str, size: f32| {
            let (_, top, _, high, ..) = probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
            top + f32::from(window.text_system().baseline_offset(font_id, px(size), px(high)))
        };
        let off = (baseline("crooked-name", 13.0) - baseline("crooked-rest", 11.5)).abs();
        assert!(off > 0.2 && off < 1.0, "the two baselines stand {off} points apart");
    })
    .expect("the window is open");
    on_one_line("straight-name-0", "straight-rest-0");
}
