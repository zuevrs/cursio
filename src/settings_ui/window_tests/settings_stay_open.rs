//! Settings that stay until a person puts them away, and that are where they were left when they are opened again (his A1145d: a click that missed took the whole page away and
//! the way to it had to be found again). A press on the margin round the card closes nothing; Escape, the button at the head and the key that opens them (`cmd-,`) still do. What a
//! person keeps of the page (how far it was scrolled, the words of the search, the folds that were open, the project that `This project` meant) comes back with the next opening in
//! the same run. The door of the sheet of Customize to a page turns the sheet that is open into the settings there, and does not put it away to make others. The shell is GPUI's test
//! platform over a session that is closed; nothing is started, written or asked.

use super::*;
use crate::config::State;
use crate::session::Session;
use crate::shell::Shell;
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

fn settle(cx: &mut TestAppContext, o: &Shelled) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A key through the real input path, and the window left to settle.
fn key(cx: &mut TestAppContext, o: &Shelled, keys: &str) {
    cx.simulate_keystrokes(o.handle, keys);
    settle(cx, o);
}

fn the_settings(cx: &mut TestAppContext, o: &Shelled) -> Option<Entity<SettingsView>> {
    o.shell.read_with(cx, |shell, _| shell.settings_view())
}

fn is_open(cx: &mut TestAppContext, o: &Shelled) -> bool {
    the_settings(cx, o).is_some()
}

#[gpui_kit::test]
fn a_press_on_the_margin_leaves_the_settings_open_and_escape_the_button_and_the_key_put_them_away(cx: &mut TestAppContext) {
    let o = shelled(cx);
    key(cx, &o, "cmd-,");
    assert!(is_open(cx, &o), "the key opens the settings");
    let card = drawn(cx, o.handle).at("settings-card");
    assert!(card.x > 8.0, "the card has margin of the window beside it to press on: {card:?}");
    // A click that missed the card, at the middle of its height, on its left.
    press(cx, o.handle, card.x / 2.0, card.middle());
    settle(cx, &o);
    assert!(is_open(cx, &o), "a press on the margin beside the card put the settings away");
    press(cx, o.handle, card.x / 2.0, card.middle());
    settle(cx, &o);
    assert!(is_open(cx, &o), "and a second one");
    // The ways out are the ones that name what they do.
    key(cx, &o, "escape");
    assert!(!is_open(cx, &o), "Escape puts them away");
    key(cx, &o, "cmd-,");
    assert!(is_open(cx, &o));
    drawn(cx, o.handle);
    click(cx, o.handle, "settings-close");
    settle(cx, &o);
    assert!(!is_open(cx, &o), "the button at the head puts them away");
    key(cx, &o, "cmd-,");
    assert!(is_open(cx, &o));
    key(cx, &o, "cmd-,");
    assert!(!is_open(cx, &o), "the key that opens them puts them away when the keyboard is in them");
}
