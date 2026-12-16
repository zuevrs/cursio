//! Settings, Terminal: the page is five tabs under one sample. The strip and the sample stand over every tab and only the folds of the tab that is open are laid out; a press, the arrows of the
//! strip and a search that is opened go to a tab; what was typed in a field of a tab that is not shown is kept; and the sample's blink is awake only while the sample is on the screen and moves.

use super::super::terminal_tabs::Tab;
use super::keyboard_page::hit;
use super::*;

/// The Terminal page with one tab laid out at a time, as a person sees it (the window tests of the page's rows lay every tab out, `settings_window`).
fn open_tabs(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let guard = lock_window();
    let (handle, view) = open_tabs_held(cx, config);
    (guard, handle, view)
}

/// `open_tabs` for a test that holds the lock of the windows and opens one window after another, each one taken away before the next.
fn open_tabs_held(cx: &mut TestAppContext, config: &Config) -> (AnyWindowHandle, Entity<SettingsView>) {
    let (handle, view) = settings_window_held(cx, Page::Terminal, config);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.terminal_tabs.every = false;
            cx.notify();
        })
    });
    drawn(cx, handle);
    (handle, view)
}

fn tab_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Tab {
    cx.read(|cx| view.read(cx).terminal_tabs.active)
}

fn blink_on() -> Config {
    Config::parse("[terminal]\ncursor_blink = \"on\"\n").expect("a config the test wrote")
}

#[gpui_kit::test]
fn the_strip_and_the_sample_stand_over_every_tab_and_each_tab_lays_out_its_own_folds(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_tabs(cx, &Config::default());
    for tab in Tab::ALL {
        cx.update(|cx| view.update(cx, |view, cx| view.show_terminal_tab(tab, cx)));
        let boxes = drawn(cx, handle);
        assert!(boxes.has("terminal-tabs") && boxes.has("terminal-sample"), "{tab:?}: the strip and the sample stand over the tab");
        for other in Tab::ALL {
            assert!(boxes.has(&format!("terminal-tab-{}", other.info().word)), "{tab:?}: the strip has {other:?}");
            for fold in other.info().folds {
                assert_eq!(boxes.has(&format!("settings-advanced-{fold}")), other == tab, "{tab:?}: the fold {fold} is laid out only in the tab {other:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn a_press_on_a_tab_and_the_arrows_of_the_strip_open_tabs(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_tabs(cx, &Config::default());
    assert_eq!(tab_of(cx, &view), Tab::Text, "the first tab is open when the page is entered");
    super::keyboard_page::touch(cx, handle, &view, "terminal-tab-cursor");
    assert_eq!(tab_of(cx, &view), Tab::Cursor);
    assert!(said(cx, &view).contains("terminal tab: cursor"), "{}", said(cx, &view));
    // The press put the keyboard on the strip, and the arrows walk over the tabs.
    hit(cx, handle, "right");
    assert_eq!(tab_of(cx, &view), Tab::Input);
    hit(cx, handle, "end");
    assert_eq!(tab_of(cx, &view), Tab::Display);
    hit(cx, handle, "right");
    assert_eq!(tab_of(cx, &view), Tab::Text, "round the end");
    hit(cx, handle, "left");
    assert_eq!(tab_of(cx, &view), Tab::Display);
    hit(cx, handle, "home");
    assert_eq!(tab_of(cx, &view), Tab::Text);
}

#[gpui_kit::test]
fn a_search_result_opens_the_tab_and_the_fold_that_hold_its_row_and_lights_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_tabs(cx, &Config::default());
    for (query, row, tab, fold) in [
        ("cursor trail style", "Trail style", Tab::Cursor, "terminal-cursor"),
        ("history file", "History file", Tab::Display, "terminal-history"),
        ("copy on select", "Copy on select", Tab::Input, "terminal-pasting"),
    ] {
        // Away from the tab that the result is in, so that opening it has to change tabs.
        cx.update(|cx| view.update(cx, |view, cx| view.show_terminal_tab(if tab == Tab::Text { Tab::Display } else { Tab::Text }, cx)));
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let at = cx.read(|cx| view.read(cx).results_shown.iter().position(|(page, shown, _)| *page == Page::Terminal && shown.eq_ignore_ascii_case(row)));
        let Some(at) = at else { panic!("{query:?} finds {row}: {:?}", cx.read(|cx| view.read(cx).results_shown.clone())) };
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        assert_eq!(tab_of(cx, &view), tab, "{row}: the tab that holds the row is open");
        assert!(cx.read(|cx| view.read(cx).expanded_advanced.contains(fold)), "{row}: and so is its fold {fold}");
        assert!(boxes.has(&format!("settings-advanced-{fold}")), "{row}: the fold is laid out");
        assert!(cx.read(|cx| view.read(cx).flash.is_some()), "{row}: and the row is lit");
        assert!(cx.read(|cx| view.read(cx).search.read(cx).text().is_empty()), "the search is put away");
    }
}

#[gpui_kit::test]
fn the_open_tab_is_kept_while_the_window_lives_and_leaving_the_page_loses_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_tabs(cx, &Config::default());
    cx.update(|cx| view.update(cx, |view, cx| view.show_terminal_tab(Tab::Input, cx)));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Terminal, window, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert_eq!(tab_of(cx, &view), Tab::Input, "the page comes back to the tab it was left in");
    assert!(boxes.has("terminal-sample") && boxes.has("settings-advanced-terminal-pasting"), "with its sample and its own folds");
}

#[gpui_kit::test]
fn what_was_typed_in_a_field_of_a_tab_that_is_not_shown_is_kept_and_nothing_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_tabs(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    cx.update(|cx| view.update(cx, |view, cx| view.show_terminal_tab(Tab::Commands, cx)));
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.terminal_command.update(cx, |field, cx| field.type_text("fish --login", window, cx)))
    })
    .expect("the window is open");
    for tab in [Tab::Display, Tab::Text, Tab::Cursor] {
        cx.update(|cx| view.update(cx, |view, cx| view.show_terminal_tab(tab, cx)));
        drawn(cx, handle);
        assert_eq!(cx.read(|cx| view.read(cx).terminal_command.read(cx).text().to_string()), "fish --login", "{tab:?}: the words wait in their field while another tab is shown");
    }
    cx.update(|cx| view.update(cx, |view, cx| view.show_terminal_tab(Tab::Commands, cx)));
    drawn(cx, handle);
    assert_eq!(cx.read(|cx| view.read(cx).terminal_command.read(cx).text().to_string()), "fish --login", "and are there when the tab is shown again");
    assert!(picked.borrow().iter().all(|pick| !matches!(pick, Pick::TerminalCommand(_))), "a tab that is changed saves nothing: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_sample_keeps_its_box_whatever_the_tab_the_text_size_or_the_width(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let (handle, view) = open_tabs_held(cx, &Config::default());
    let before = drawn(cx, handle).at("terminal-sample");
    for tab in Tab::ALL {
        cx.update(|cx| view.update(cx, |view, cx| view.show_terminal_tab(tab, cx)));
        let now = drawn(cx, handle).at("terminal-sample");
        assert_eq!((now.x, now.h), (before.x, before.h), "{tab:?}: the sample does not move or change its height with the tab");
    }
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    // A larger text is more lines clipped inside the box, not a taller box: the rows under it stay where they were.
    let (handle, _view) = open_tabs_held(cx, &Config::parse("[font]\nsize = 28\n").expect("a config the test wrote"));
    let large = drawn(cx, handle).at("terminal-sample");
    assert_eq!(large.h, before.h, "a larger text does not make the box taller");
    // A narrow window wraps the strip, and the sample keeps its height.
    let narrow = super::welcome_settings::narrow(cx, handle, 480.0, 800.0).at("terminal-sample");
    assert_eq!(narrow.h, before.h, "a narrow window does not change the height of the sample either");
}

#[gpui_kit::test]
fn the_blink_wakes_only_while_the_sample_is_on_the_screen_and_the_cursor_blinks_and_motion_is_wanted(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_tabs(cx, &blink_on());
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("terminal sample: this run does not show motion; nothing is read");
        return;
    }
    let waking = |cx: &mut TestAppContext| cx.read(|cx| view.read(cx).trail_demo.waking());
    drawn(cx, handle);
    assert!(waking(cx), "a blinking cursor in a sample that is shown has a timer");
    // The sample is not on the screen on another page: the timer ends by itself.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!waking(cx), "no timer runs for a sample that is not shown");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Terminal, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(waking(cx), "and it is set again when the sample is shown");
    // A search over the page hides the sample.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_search("cursor", window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!waking(cx), "the results of a search stand in place of the page");
}

#[gpui_kit::test]
fn a_steady_cursor_and_a_wish_for_less_motion_set_no_timer(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_tabs(cx, &Config::parse("[terminal]\ncursor_blink = \"off\"\n").expect("a config the test wrote"));
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("terminal sample: this run does not show motion; nothing is read");
        return;
    }
    let waking = |cx: &mut TestAppContext| cx.read(|cx| view.read(cx).trail_demo.waking());
    drawn(cx, handle);
    assert!(!waking(cx), "a cursor that does not blink needs no timer");
    // Blink on, then less motion asked for: the sample stands as it ends.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            let config = Config::parse("[terminal]\ncursor_blink = \"on\"\n").expect("a config the test wrote");
            let chosen = view.chosen;
            view.show(&config, chosen, cx);
        })
    });
    drawn(cx, handle);
    assert!(waking(cx), "control: with the blink on, the timer runs");
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        crate::widgets::follow_the_system(cx);
    });
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    drawn(cx, handle);
    let asked_for_less = !waking(cx);
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
    assert!(asked_for_less, "with less motion asked for, the timer is gone and the cursor stands solid");
}
