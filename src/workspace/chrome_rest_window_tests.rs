//! The buttons of the window's frame at rest, in a window of the workspace (`IconButton::chrome`; build128, b674): the buttons of the bar, of the
//! list of tabs at the side and of a pane's head wear `Theme::chrome_rest` while nobody points at them (and the quiet ink that they always had
//! once the pointer is on them), and no other icon button of the window does: not a card's, not the Files panel's or the Sessions panel's, not
//! a menu's, not a Thread's. A picked button of the frame is the text's colour as it was. The windows are GPUI's test platform; GPUI keeps the
//! ink that it paints to itself, so what is read is what each button told its picture to wear (`controls::pictures_drawn`), and the picture of
//! the pack is where the painted pixel is read.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabsLayout;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::time::Duration;

/// The buttons of the frame that a window of this size draws at rest: the bar's, the list's at the side and a head's. A name that ends in a
/// dash is the name of a pane's button (`pane-close-91`).
const OF_THE_FRAME: &[&str] = &[
    "sessions",
    // His A1018: the three-line button is the bar's alone, for the drawer of a list that hides itself (the drawer, which is the list's own column, has none of its own and wears the
    // panel sign `side-show` where a hand put the list away, below). The table says which buttons wear the rest ink, not where they stand, so the name stays.
    "tabs-list",
    "new-tab",
    "palette",
    // Mended to the new fact (b3344, rule 8): the eye of the strip is a bar button made by `controls::bar_button` like the search beside it, so it rests in the frame's ink; the card that it opens is a card.
    "bar-activity",
    "files",
    // The Board's door of the bar (b1711): no icon button, it says its picture through `controls::chrome_picture`, as they do.
    "bar-board",
    "bar-more",
    "side-eye",
    // Mended to the new fact (his A858, `research95`, rule 8): while the list stands in the layout its head holds the search and its foot the one menu, the same buttons of the frame
    // as the bar's `palette` and `bar-more` (a window with the tabs at the side draws these two and not the bar's).
    "side-search",
    "side-more",
    // The one list (build130_tab_list_one_list): the head's first button puts the list away and the bar's first button brings it back; both are of the frame.
    "side-hide",
    "side-show",
    // Mended to the new fact (his A1212c, rule 8): the bar has the first button that the list's head has (`bar-hide`; `bar-show` and `bar-keep` where the bar comes and goes by itself), and the pin of the
    // list's drawer (`side-keep`) is the same control: buttons of the frame, in its ink.
    "bar-hide",
    "bar-show",
    "bar-keep",
    "side-keep",
    // Mended to the new fact (his A1027i, rule 8): the first head of a window in one row has the door to Files and Changes, which has no bar to stand in; it rests in the frame's ink as the head's
    // other signs do (`files_door_one_row_tests` reads it in such a window).
    "pane-files-",
    "pane-find-",
    "pane-form-",
    "pane-zoom-",
    "pane-split-right-",
    "pane-split-down-",
    "pane-float-",
    "pane-move-",
    "pane-close-",
    "pane-plugin-",
    "float-return-button-",
    "float-close-button-",
];

/// The one name that two buttons of two places share: the funnel of the Sessions list stands in the sidebar's first row when the tabs are in the
/// list at the side (a button of the frame) and in the panel at the left when that is open (a card's, with the card's ink). The window tells its
/// pictures by name, so the one that was drawn last stands for both, and which that is depends on how far the panel's slide has come (found in the
/// whole group of window tests: alone it never showed). With the tabs along the top there is only the panel's, and it is read as a card's;
/// with the tabs at the side the painted pixel is what says (the pack's `pictures/numbers.md`: that funnel is 0.70 of what it was).
const TWIN: &str = "sessions-filter";

/// Whether the button of this name is of the frame.
fn of_the_frame(name: &str) -> bool {
    OF_THE_FRAME.iter().any(|known| if known.ends_with('-') { name.starts_with(known) } else { name == *known })
}

/// What a window `width` points wide, with `tabs` in the strip or in the list at the side, and two panes in its one tab, drew its icon
/// buttons in, by name: `(now, pointed_at)`.
fn pictures(cx: &mut TestAppContext, width: f32, layout: TabsLayout, panels: bool) -> (crate::controls::Drawn, Theme) {
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        tab_of(&mut ws, &[91, 92], "calm", window, cx);
        ws.focus_current(window, cx);
        ws.files.open = panels;
        // The Sessions are the card of the strip where there is no list (his A1089a: no panel at the left any more); this window opens it with the strip only, as it always did.
        if panels && layout == TabsLayout::Horizontal {
            ws.ask_for_the_sessions();
        }
        ws
    });
    let settle = |cx: &mut TestAppContext| {
        let time = Duration::from_millis(600);
        cx.executor().advance_clock(time);
        crate::widgets::advance_clock(time);
        cx.run_until_parked();
    };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
    // What is read is the last frames: the ones that came while the window was being made are not asked.
    controls::forget_pictures();
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        settle(cx);
    }
    let theme = cx.update(|cx| workspace.read(cx).theme);
    (controls::pictures_drawn(), theme)
}

/// What a button that is of the frame wears at rest.
fn at_rest(theme: &Theme) -> (Hsla, Option<Hsla>) {
    (theme.chrome_rest, Some(theme.text_dim))
}

#[gpui_kit::test]
fn the_bar_and_a_head_wear_the_rest_ink_and_no_other_button_of_the_window_does(cx: &mut TestAppContext) {
    for (width, layout) in [(1100.0, TabsLayout::Horizontal), (700.0, TabsLayout::Horizontal), (1100.0, TabsLayout::Vertical)] {
        let (told, theme) = pictures(cx, width, layout, true);
        let what = format!("{width} points, {layout:?}");
        let twin_unread = |name: &String| layout == TabsLayout::Vertical && name.as_str() == TWIN;
        let (frame, others): (Vec<_>, Vec<_>) = told.iter().filter(|(name, _)| !twin_unread(name)).partition(|(name, _)| of_the_frame(name));
        eprintln!("{what}: of the frame {:?}", frame.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>());
        eprintln!("{what}: the others {:?}", others.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>());
        for (name, inks) in &frame {
            // A picked one wears the text's colour as it did; the rest wear the ink at rest.
            let picked = **inks == (theme.text, None);
            assert!(picked || **inks == at_rest(&theme), "{what}: {name} is of the frame and wears {inks:?}, not {:?}", at_rest(&theme));
        }
        for (name, (_, pointed)) in &others {
            assert!(pointed.is_none(), "{what}: {name} is not of the frame and has a picture that rests in another ink than the one it always had");
        }
        assert!(frame.len() >= 6, "{what}: the buttons of the frame that were told: {:?}", frame.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>());
    }
}

/// The names that a window of 1100 points with the tabs in the strip must have told, each at rest: the bar's (the sessions, the new tab, the search, Files and the `...`; the clock was
/// no button of a strip's bar from `build311_horizontal_project_chip`, his A912a, to `build_horizontal_sessions_door`, his A983c, which draws it again) and a head's (the `...` and the
/// close button, which a head always draws).
#[gpui_kit::test]
fn the_buttons_that_every_window_draws_are_among_them(cx: &mut TestAppContext) {
    let (told, theme) = pictures(cx, 1100.0, TabsLayout::Horizontal, false);
    for name in ["sessions", "new-tab", "palette", "files", "bar-more", "pane-move-91", "pane-close-91"] {
        assert_eq!(told.get(name).copied(), Some(at_rest(&theme)), "{name}: {:?}", told.keys().collect::<Vec<_>>());
    }
}

/// A button that stays lit while what it opens is open is drawn as it was: the text's colour, with no ink to go back to.
#[gpui_kit::test]
fn a_picked_button_of_the_bar_is_the_text_colour_as_it_was(cx: &mut TestAppContext) {
    let (told, theme) = pictures(cx, 1100.0, TabsLayout::Horizontal, true);
    // Mended to the new fact by `build311_horizontal_project_chip` (his A912a, rule 8): the Sessions panel had no button in the bar to stay lit, its doors were lines of menus. MENDED
    // again to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is the strip's button again and is lit while its panel is open, as Files is.
    for name in ["files", "sessions"] {
        assert_eq!(told.get(name).copied(), Some((theme.text, None)), "{name}: its panel is open: {:?}", told.get(name));
    }
}

/// The Board's door is a button of the frame like the ones beside it (b1711, the backlog lines of build127 and build128): it rests in `Theme::chrome_rest` and wears the quiet ink once the
/// pointer is on it. It is no `IconButton` (it grows by the width of its number), so it says its picture through `controls::chrome_picture`, which draws it as `IconButton::chrome` does.
#[gpui_kit::test]
fn the_boards_door_rests_in_the_ink_of_the_frame_like_the_buttons_beside_it(cx: &mut TestAppContext) {
    let (told, theme) = pictures(cx, 1100.0, TabsLayout::Horizontal, false);
    for name in ["bar-board", "files", "palette"] {
        assert_eq!(told.get(name).copied(), Some(at_rest(&theme)), "{name}: {:?}", told.keys().collect::<Vec<_>>());
    }
}
