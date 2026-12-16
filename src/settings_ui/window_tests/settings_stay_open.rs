//! Settings that stay until a person puts them away, and that are where they were left when they are opened again (his A1145d: a click that missed took the whole page away and
//! the way to it had to be found again). The settings are a window of their own (his A1148c, `Shell::settings_window`): a press anywhere in the first window closes nothing, and
//! Escape, the window's own close, `cmd-w` and the key that opens them (`cmd-,`) put it away. What a person keeps of the page (how far it was scrolled, the words of the search, the
//! folds that were open, the project that `This project` meant) comes back with the next opening in the same run. The door of the sheet of Customize to a page opens the settings
//! window there and puts the sheet away. The shell is GPUI's test platform over a session that is closed; nothing is started, written or asked.

use super::*;
use crate::config::State;
use crate::session::Session;
use crate::settings_ui::{CustomizeStand, Place, SettingsMemory};
use crate::shell::Shell;
use gpui_kit::VisualTestContext;
use std::path::PathBuf;
use std::time::Duration;

struct Shelled {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing, with the app's keys: the settings are opened and put away as a person does it.
fn shelled(cx: &mut TestAppContext) -> Shelled {
    let guard = lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    // The place that the last window of the run left is not this window's: the settings open on their first page.
    set_last_page_idx(0);
    tools_page::set_test_limits(Some(false));
    stand_in_computer();
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    let o = Shelled { _guard: guard, handle, shell };
    settle(cx, &o);
    o
}

/// The window of the settings, while it is open.
fn the_window(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.read(crate::shell::settings_window::open_handle).expect("the settings are open in a window of their own")
}

fn settle(cx: &mut TestAppContext, o: &Shelled) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    if let Some(settings) = cx.read(crate::shell::settings_window::open_handle) {
        let _ = cx.update_window(settings, |_, window, cx| window.render_frame(cx));
    }
}

/// A key through the real input path, to the window that is in front (the system sends it to the window that has the keyboard), and the windows left to settle.
fn key(cx: &mut TestAppContext, o: &Shelled, keys: &str) {
    let front = cx.read(|cx| cx.active_window()).unwrap_or(o.handle);
    cx.simulate_keystrokes(front, keys);
    settle(cx, o);
}

/// The red button of the settings window: the window is asked to close, and says so to the view.
fn close_by_the_button(cx: &mut TestAppContext, o: &Shelled) {
    let handle = the_window(cx);
    let vetoed = !VisualTestContext::from_window(handle, cx).simulate_close();
    assert!(vetoed, "the window is never closed from under its own state: the view is told and the shell puts it away");
    settle(cx, o);
}

fn the_settings(cx: &mut TestAppContext, o: &Shelled) -> Option<Entity<SettingsView>> {
    o.shell.read_with(cx, |shell, _| shell.settings_view())
}

fn is_open(cx: &mut TestAppContext, o: &Shelled) -> bool {
    the_settings(cx, o).is_some()
}

/// The open settings, which a test that opens them must have.
fn open_one(cx: &mut TestAppContext, o: &Shelled) -> Entity<SettingsView> {
    the_settings(cx, o).expect("the settings are open")
}

/// How far the body of the page is scrolled, in points (zero at the top, below it negative).
fn scrolled(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> f32 {
    cx.update(|cx| f32::from(view.read(cx).scroll.offset().y))
}

fn scroll_to(cx: &mut TestAppContext, view: &Entity<SettingsView>, down: f32) {
    let handle = the_window(cx);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-down)));
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

fn searched(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).search.read(cx).text().to_string())
}

/// The groups of advanced settings that are open, in order.
fn folds_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<&'static str> {
    let mut open: Vec<&'static str> = cx.update(|cx| view.read(cx).expanded_advanced.iter().copied().collect());
    open.sort_unstable();
    open
}

fn page_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Page {
    cx.update(|cx| view.read(cx).page)
}

/// A frame of the settings window is drawn, and the controls it drew are read.
fn drawn_settings(cx: &mut TestAppContext) {
    let handle = the_window(cx);
    drawn(cx, handle);
}

/// The settings are on the Keyboard page, which is the longest list of rows that needs nothing from this Mac, and the page is longer than the window by this much.
fn on_the_long_page(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    let handle = the_window(cx);
    click(cx, handle, "page-shortcuts");
    drawn(cx, handle);
    assert_eq!(page_of(cx, view), Page::Shortcuts);
    let longest = cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y));
    assert!(longest > 500.0, "the page is long enough to be scrolled a good way: {longest}");
}

#[gpui_kit::test]
fn a_press_in_the_first_window_leaves_the_settings_open_and_escape_the_button_the_close_key_and_the_key_put_them_away(cx: &mut TestAppContext) {
    let o = shelled(cx);
    key(cx, &o, "cmd-,");
    assert!(is_open(cx, &o), "the key opens the settings");
    assert_eq!(cx.update(|cx| cx.windows().len()), 2, "in a window of their own");
    // A click that landed anywhere in the first window, on the pane, on a bar, on nothing. (The free part of the bar moves the window by a plain press, which the test window cannot do: it is pressed twice.)
    for (x, y, clicks) in [(20.0, 200.0, 1), (500.0, 300.0, 1), (900.0, 40.0, 2)] {
        press_counted(cx, o.handle, x, y, clicks);
        settle(cx, &o);
        assert!(is_open(cx, &o), "a press at {x}, {y} of the first window put the settings away");
    }
    // The ways out are the ones that name what they do.
    key(cx, &o, "escape");
    assert!(!is_open(cx, &o), "Escape puts them away");
    assert_eq!(cx.update(|cx| cx.windows().len()), 1, "and the window is gone");
    key(cx, &o, "cmd-,");
    assert!(is_open(cx, &o));
    close_by_the_button(cx, &o);
    assert!(!is_open(cx, &o), "the window's own button puts them away");
    key(cx, &o, "cmd-,");
    assert!(is_open(cx, &o));
    key(cx, &o, "cmd-w");
    assert!(!is_open(cx, &o), "the key that puts a window away puts them away");
    key(cx, &o, "cmd-,");
    assert!(is_open(cx, &o));
    key(cx, &o, "cmd-,");
    assert!(!is_open(cx, &o), "the key that opens them puts them away when the keyboard is in them");
}

#[gpui_kit::test]
fn a_second_request_to_close_the_settings_window_before_it_is_gone_puts_them_away_once(cx: &mut TestAppContext) {
    let o = shelled(cx);
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_settings(window, cx))).expect("the window is open");
    settle(cx, &o);
    assert!(is_open(cx, &o), "the settings are open in a window of their own");
    let handle = the_window(cx);
    // The red button pressed twice, or the red button and the taskbar's `Close window`: both requests reach the window before the first is taken up. Each is refused, and the view told.
    for press in 1..=2 {
        assert!(!VisualTestContext::from_window(handle, cx).simulate_close(), "request {press}: the window is never closed from under its own state");
    }
    settle(cx, &o);
    assert!(!is_open(cx, &o), "the settings are away");
    assert_eq!(cx.update(|cx| cx.windows().len()), 1, "and the first window is the one that is left");
    // The next opening is an ordinary one: the first window opens the settings again.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_settings(window, cx))).expect("the window is open");
    settle(cx, &o);
    assert!(is_open(cx, &o), "they open again");
    assert_eq!(cx.update(|cx| cx.windows().len()), 2);
}

#[gpui_kit::test]
fn the_scroll_and_the_open_fold_come_back_with_the_next_opening_and_a_first_opening_has_none(cx: &mut TestAppContext) {
    let o = shelled(cx);
    key(cx, &o, "cmd-,");
    let first = open_one(cx, &o);
    drawn_settings(cx);
    assert_eq!((page_of(cx, &first), scrolled(cx, &first), searched(cx, &first), folds_open(cx, &first)), (Page::General, 0.0, String::new(), Vec::new()), "a first opening has nothing kept");
    on_the_long_page(cx, &first);
    scroll_to(cx, &first, 420.0);
    let at = scrolled(cx, &first);
    assert!(at <= -400.0, "the page is scrolled: {at}");
    // A fold that a person opened, as the press on its line does it.
    let handle = the_window(cx);
    cx.update_window(handle, |_, window, cx| first.update(cx, |view, cx| view.toggle_advanced("terminal", window, cx))).expect("the window is open");
    assert_eq!(folds_open(cx, &first), ["terminal"]);
    key(cx, &o, "cmd-,");
    assert!(!is_open(cx, &o), "the key put them away");

    key(cx, &o, "cmd-,");
    let again = open_one(cx, &o);
    drawn_settings(cx);
    assert_ne!(again.entity_id(), first.entity_id(), "the settings were made again: what is the same comes from the window");
    assert_eq!(page_of(cx, &again), Page::Shortcuts, "the page is where it was left");
    assert_eq!(scrolled(cx, &again), at, "and it is scrolled as far as it was");
    assert_eq!(folds_open(cx, &again), ["terminal"], "and the fold that was open is open");
    assert_eq!(searched(cx, &again), "", "nothing was searched for");
}

#[gpui_kit::test]
fn the_words_of_the_search_come_back_with_the_next_opening(cx: &mut TestAppContext) {
    let o = shelled(cx);
    key(cx, &o, "cmd-,");
    let first = open_one(cx, &o);
    let handle = the_window(cx);
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| first.update(cx, |view, cx| view.type_search("font", window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(searched(cx, &first), "font");
    // Escape would take the words away first; the button puts the settings away with them.
    close_by_the_button(cx, &o);
    assert!(!is_open(cx, &o));
    key(cx, &o, "cmd-,");
    let again = open_one(cx, &o);
    drawn_settings(cx);
    assert_eq!(searched(cx, &again), "font", "the words are in the search");
    assert!(said(cx, &again).contains("search: \"font\""), "and the list is what they find: {}", said(cx, &again));
}

#[gpui_kit::test]
fn the_place_of_one_page_is_not_put_on_another_that_the_settings_open_on_and_the_folds_are_kept(cx: &mut TestAppContext) {
    let o = shelled(cx);
    key(cx, &o, "cmd-,");
    let first = open_one(cx, &o);
    on_the_long_page(cx, &first);
    scroll_to(cx, &first, 420.0);
    let handle = the_window(cx);
    cx.update_window(handle, |_, window, cx| first.update(cx, |view, cx| view.toggle_advanced("terminal", window, cx))).expect("the window is open");
    key(cx, &o, "cmd-,");
    assert!(!is_open(cx, &o));
    // The palette's About Cursio: the settings open on another page than the one that was left.
    crate::settings_ui::open_on_about();
    key(cx, &o, "cmd-,");
    let about = open_one(cx, &o);
    drawn_settings(cx);
    assert_eq!(page_of(cx, &about), Page::About);
    assert_eq!(scrolled(cx, &about), 0.0, "how far another page was scrolled is not put on this one");
    assert_eq!(folds_open(cx, &about), ["terminal"], "a fold that was open is open on whatever page: it is the window's");
}

#[gpui_kit::test]
fn this_project_comes_back_for_the_project_it_meant_and_for_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let project = |name: &str| Some((PathBuf::from(format!("/work/{name}")), name.to_string()));
    let scope = |cx: &mut TestAppContext| cx.update(|cx| (view.read(cx).scope, view.read(cx).front.as_ref().map(|front| front.name.clone())));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.set_project(project("a"), cx);
            view.choose_scope(project_scope::Scope::This, cx);
        })
    })
    .expect("the window is open");
    assert_eq!(scope(cx), (project_scope::Scope::This, Some("a".to_string())));
    let kept = cx.update(|cx| SettingsMemory::of(view.read(cx), cx)).expect("the settings keep what was chosen");
    // Opened again with another project in front, `This project` would write into a project that was not the one chosen: it is the general settings.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.choose_scope(project_scope::Scope::All, cx);
            view.set_project(project("b"), cx);
            view.restore(&kept, window, cx);
        })
    })
    .expect("the window is open");
    assert_eq!(scope(cx), (project_scope::Scope::All, Some("b".to_string())), "another project is in front: nothing is chosen for it");
    // The same project in front: the choice is back.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.set_project(project("a"), cx);
            view.restore(&kept, window, cx);
        })
    })
    .expect("the window is open");
    assert_eq!(scope(cx), (project_scope::Scope::This, Some("a".to_string())), "the project that was meant is in front: the choice is back");
}

#[gpui_kit::test]
fn the_sheet_of_customize_keeps_nothing_for_the_settings(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("stay-open-sheet-keeps");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    assert!(cx.update(|cx| SettingsMemory::of(view.read(cx), cx)).is_some(), "the settings keep their place");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_customize(None, None, window, cx))).expect("the window is open");
    assert!(cx.update(|cx| SettingsMemory::of(view.read(cx), cx)).is_none(), "the sheet has no pages, no search of its own here and no folds: it keeps nothing");
}

// Changed with A1148c: the sheet of Customize is over the first window and the settings are a window of their own, so the door of the sheet no longer "turns the sheet into the settings"
// (one view that changed what it was): the sheet is put away and the settings window opens, or comes forward, on the page that the door leads to, with the keyboard in it.
#[gpui_kit::test]
fn the_door_of_the_sheet_to_a_page_puts_the_sheet_away_and_opens_the_settings_window_there(cx: &mut TestAppContext) {
    let _stand = CustomizeStand::new("stay-open-show");
    let o = shelled(cx);
    let open_the_sheet = |cx: &mut TestAppContext| {
        o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_customize(None, None, window, cx))).expect("the window is open");
        settle(cx, &o);
        let sheet = o.shell.read_with(cx, |shell, _| shell.customize_view()).expect("the sheet is open");
        assert!(cx.update(|cx| sheet.read(cx).is_sheet()), "the sheet is open");
        sheet
    };
    let tell = |cx: &mut TestAppContext, sheet: &Entity<SettingsView>, place: Place| {
        sheet.update(cx, |_, cx| cx.emit(SettingsEvent::Show(place)));
        settle(cx, &o);
    };
    for (place, page) in [(Place::Tools, Page::Tools), (Place::Teach, Page::Agents), (Place::Plugins, Page::Plugins)] {
        let sheet = open_the_sheet(cx);
        tell(cx, &sheet, place);
        assert!(o.shell.read_with(cx, |shell, _| shell.customize_view()).is_none(), "{place:?}: the sheet is put away");
        let now = open_one(cx, &o);
        assert!(!cx.update(|cx| now.read(cx).is_sheet()), "{place:?}: the settings window, with the pages beside the page");
        assert_eq!(page_of(cx, &now), page, "{place:?}: on the page that the door leads to");
        let handle = the_window(cx);
        let in_them = cx.update_window(handle, |_, window, cx| now.read(cx).has_keyboard(window, cx)).expect("the window is open");
        assert!(in_them, "{place:?}: the keyboard is in the settings");
        // The next opening is where the door led.
        key(cx, &o, "cmd-,");
        assert!(!is_open(cx, &o), "{place:?}: the key puts them away");
        key(cx, &o, "cmd-,");
        let again = open_one(cx, &o);
        assert_eq!(page_of(cx, &again), page, "{place:?}: and opens them there");
        key(cx, &o, "cmd-,");
    }
}
