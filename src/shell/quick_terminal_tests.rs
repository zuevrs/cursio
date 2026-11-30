//! The Quick Terminal in the window's shell, as the shell holds it (`shell/quick_terminal.rs`): off until the person turns it on, one panel that comes up with the key and goes away with the same
//! key while the shell in it lives on, the keyboard leaving it, the edge and the percents that the settings change, a drag that is kept, and a shell that ends. No program is started: the panel's
//! shell is made on a session that is already closed, as the window's own tests make theirs, so what a test sees is the shell's own doing and nothing that a terminal printed.

use super::*;
use crate::config::{Config, QuickEdge, State};
use crate::quick_terminal::host::QuickEvent;
use crate::quick_terminal::{self, Grip, Kept, SETTLE};
use crate::session::Session;
use crate::terminal::TerminalEvent;
use crate::testkit::steps;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

impl Drop for Opened {
    /// What a test said about the keyboard and the pointer is for its own thread, and is taken back when it ends.
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
        crate::panel::pretend_pointer(None);
        // And a drag that it kept is the test's own, not what the next test of the process finds.
        let _ = std::fs::remove_file(Kept::place());
    }
}

fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    // What a drag kept is a file of the whole test process, and every test that writes it holds this lock: it is emptied with the lock held. Emptied before it, a test that waits for its turn finds in the
    // file what the test before it left, and the panel comes up where that one put it.
    let _ = std::fs::remove_file(Kept::place());
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The settings with the panel turned on, as a person's file has it.
fn on() -> Config {
    let mut config = Config::default();
    config.quick_terminal.enabled = true;
    config
}

/// The key of the whole system, which the palette's line and the harness's `qterm open` come to as well.
fn press(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.command(Command::ToggleQuickTerminal, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What the panel's own view says to the shell: the keyboard left it, Command and W, a side dragged.
fn hears(cx: &mut TestAppContext, o: &Opened, event: QuickEvent) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.quick_terminal_hears(&event, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The key and, in the same breath, what the panel's view says the moment it is up. Between two calls of a test a window may do what takes longer than `SETTLE` on a slow computer (its first frame, a
/// font loaded for the first time), and the panel would be older than `SETTLE` when the second is heard; here nothing runs between the two.
fn press_and_hear(cx: &mut TestAppContext, o: &Opened, event: QuickEvent) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.command(Command::ToggleQuickTerminal, window, cx);
                shell.quick_terminal_hears(&event, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The file says something else of the panel than it did: the shell follows, as it does when the file is taken up.
fn changes(cx: &mut TestAppContext, o: &Opened, change: impl FnOnce(&mut Config)) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                let old = shell.config.clone();
                change(&mut shell.config);
                shell.quick_terminal_follows(&old, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

fn report(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.quick_terminal_report(cx))
}

fn is_up(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.quick_terminal_window().is_some())
}

/// Which shell the panel has, as the number of its entity: none when there is none.
fn lives(cx: &mut TestAppContext, o: &Opened) -> Option<u64> {
    o.shell.read_with(cx, |shell, _| shell.quick_terminal_shell().map(|terminal| terminal.entity_id().as_u64()))
}

#[gpui_kit::test]
fn while_it_is_off_the_key_brings_nothing_and_starts_no_shell_and_that_is_how_the_config_starts(cx: &mut TestAppContext) {
    let config = Config::default();
    assert!(!config.quick_terminal.enabled, "off until a person turns it on");
    let o = opened(cx, config);
    press(cx, &o);
    assert!(!is_up(cx, &o), "no panel came up");
    assert_eq!(lives(cx, &o), None, "and no shell was started for a panel that nobody asked for");
    assert!(report(cx, &o).starts_with("panel: away\nshell: none\non: false\n"), "{}", report(cx, &o));
}

#[gpui_kit::test]
fn the_key_brings_the_panel_and_its_shell_and_the_same_key_puts_it_away_while_the_shell_lives_on_and_comes_back(cx: &mut TestAppContext) {
    let o = opened(cx, on());
    press(cx, &o);
    assert!(is_up(cx, &o), "the key brought the panel");
    let first = lives(cx, &o).expect("a shell was started for it");
    assert!(report(cx, &o).starts_with("panel: up\n"), "{}", report(cx, &o));
    // The panel has the keyboard: the same key puts it away at once, and what ran in it is not touched.
    crate::notify::pretend_active(Some(true));
    press(cx, &o);
    assert!(!is_up(cx, &o), "the same key put it away");
    assert_eq!(lives(cx, &o), Some(first), "the shell of the panel lives on");
    assert!(report(cx, &o).starts_with("panel: away\nshell: alive"), "{}", report(cx, &o));
    // The next key brings the same shell back, with what was on its screen.
    press(cx, &o);
    assert!(is_up(cx, &o), "the key brought it again");
    assert_eq!(lives(cx, &o), Some(first), "the same shell, not a new one");
    // Command and W in the panel is the panel's own way of the same, as the view says it.
    hears(cx, &o, QuickEvent::Hide);
    assert!(!is_up(cx, &o), "Command and W put it away");
    assert_eq!(lives(cx, &o), Some(first));
}

#[gpui_kit::test]
fn a_key_while_the_panel_is_up_and_something_else_has_the_keyboard_gives_it_the_keyboard_and_does_not_put_it_away(cx: &mut TestAppContext) {
    let o = opened(cx, on());
    press(cx, &o);
    crate::notify::pretend_active(Some(false));
    press(cx, &o);
    assert!(is_up(cx, &o), "it takes the keyboard, it does not go");
}

#[gpui_kit::test]
fn the_keyboard_leaving_puts_the_panel_away_once_it_has_settled_and_its_shell_lives_on(cx: &mut TestAppContext) {
    let o = opened(cx, on());
    assert!(o.shell.read_with(cx, |shell, _| shell.config.quick_terminal.hide_on_blur), "it goes when the keyboard goes, until the person says otherwise");
    // The system moves the keyboard about while a window comes up: that is not a person who turned away.
    press_and_hear(cx, &o, QuickEvent::KeyboardLeft);
    assert!(is_up(cx, &o), "still settling");
    std::thread::sleep(SETTLE + Duration::from_millis(80));
    hears(cx, &o, QuickEvent::KeyboardLeft);
    assert!(!is_up(cx, &o), "a click on something else put it away");
    assert!(lives(cx, &o).is_some(), "and its shell lives on");
}

#[gpui_kit::test]
fn with_hide_when_focus_is_lost_off_the_keyboard_leaving_changes_nothing(cx: &mut TestAppContext) {
    let mut config = on();
    config.quick_terminal.hide_on_blur = false;
    let o = opened(cx, config);
    press(cx, &o);
    std::thread::sleep(SETTLE + Duration::from_millis(80));
    hears(cx, &o, QuickEvent::KeyboardLeft);
    assert!(is_up(cx, &o), "it stays on top");
}

#[gpui_kit::test]
fn a_shell_that_exits_takes_the_panel_with_it_and_the_next_key_makes_a_new_one(cx: &mut TestAppContext) {
    let o = opened(cx, on());
    press(cx, &o);
    let first = lives(cx, &o).expect("a shell");
    let terminal = o.shell.read_with(cx, |shell, _| shell.quick_terminal_shell()).expect("a shell");
    terminal.update(cx, |_, cx| cx.emit(TerminalEvent::Exited(0)));
    cx.run_until_parked();
    assert!(!is_up(cx, &o), "`exit` ended the panel");
    assert_eq!(lives(cx, &o), None, "and its shell");
    press(cx, &o);
    assert!(is_up(cx, &o), "the next key brings a panel again");
    assert_ne!(lives(cx, &o), Some(first), "with a new shell");
}

#[gpui_kit::test]
fn turning_it_off_in_the_settings_puts_the_panel_away_and_ends_its_shell(cx: &mut TestAppContext) {
    let o = opened(cx, on());
    press(cx, &o);
    assert!(is_up(cx, &o));
    changes(cx, &o, |config| config.quick_terminal.enabled = false);
    assert!(!is_up(cx, &o), "the panel went with the switch");
    assert_eq!(lives(cx, &o), None, "and so did its shell: nothing of it is left running for a feature that is off");
    press(cx, &o);
    assert!(!is_up(cx, &o), "and the key does nothing now");
}

#[gpui_kit::test]
fn a_drag_is_kept_for_the_display_and_the_edge_and_an_edge_or_a_percent_changed_in_the_settings_forgets_it(cx: &mut TestAppContext) {
    let o = opened(cx, on());
    press(cx, &o);
    assert!(report(cx, &o).contains("shares: 50 50\n"), "in the middle it is half the display each way: {}", report(cx, &o));
    // The right side is taken to three quarters of the width from the middle (the panel grows to both sides).
    crate::panel::pretend_pointer(Some(((1260.0, 400.0), false)));
    hears(cx, &o, QuickEvent::Drag { grip: Grip::Right, done: true });
    assert!(report(cx, &o).contains("shares: 75 50\n"), "{}", report(cx, &o));
    let display = quick_terminal::displays(true).remove(0);
    assert_eq!(Kept::read(&Kept::place()).shares_for(&display, QuickEdge::Off), Some((75, 50)), "written down when the button came up");
    // The person says another edge: what the drag left was for the middle, and is gone, with its file.
    changes(cx, &o, |config| config.quick_terminal.edge = QuickEdge::Top);
    let after = report(cx, &o);
    assert!(after.contains("edge: top\n") && after.contains("shares: 100 20\n"), "the edge's own shares are the panel's again: {after}");
    assert!(!Kept::place().exists(), "nothing is kept of the old drag");
}

/// The panel's own window, drawn once, and the size of what it draws in points.
fn panel_of(cx: &mut TestAppContext, o: &Opened) -> (AnyWindowHandle, f32, f32) {
    let panel = o.shell.read_with(cx, |shell, _| shell.quick_terminal_window()).expect("the panel is up");
    steps::settle(cx, panel);
    let size = cx.update_window(panel, |_, window, _| window.viewport_size()).expect("the panel is open");
    (panel, f32::from(size.width), f32::from(size.height))
}

#[gpui_kit::test]
fn a_side_taken_hold_of_goes_on_following_the_pointer_outside_the_panel_and_is_let_go_where_the_button_comes_up(cx: &mut TestAppContext) {
    let o = opened(cx, on());
    press(cx, &o);
    let (panel, across, down) = panel_of(cx, &o);
    // The right side is taken hold of in its strip, with the pointer where the side is: nothing changes yet.
    crate::panel::pretend_pointer(Some(((1080.0, 400.0), true)));
    steps::press_at(cx, panel, (across - 3.0, down / 2.0));
    assert!(report(cx, &o).contains("shares: 50 50\n"), "{}", report(cx, &o));
    // The system lays the panel out a little behind the pointer, so a pull that goes on soon has the pointer beyond the panel's own window: it is heard all the same.
    crate::panel::pretend_pointer(Some(((1260.0, 400.0), true)));
    steps::drag_to(cx, panel, (across + 300.0, down / 2.0));
    assert!(report(cx, &o).contains("shares: 75 50\n"), "a move outside the panel was lost: {}", report(cx, &o));
    // And the button coming up out there lets the side go: what the drag left is written down.
    crate::panel::pretend_pointer(Some(((1332.0, 400.0), false)));
    steps::release_at(cx, panel, (across + 400.0, down / 2.0));
    assert!(report(cx, &o).contains("shares: 85 50\n"), "{}", report(cx, &o));
    let display = quick_terminal::displays(true).remove(0);
    assert_eq!(Kept::read(&Kept::place()).shares_for(&display, QuickEdge::Off), Some((85, 50)), "a release outside the panel was lost");
    // A pointer that moves with the button down after that is not a pull of the panel.
    crate::panel::pretend_pointer(Some(((1080.0, 400.0), true)));
    steps::drag_to(cx, panel, (across + 10.0, down / 2.0));
    assert!(report(cx, &o).contains("shares: 85 50\n"), "the side was not let go: {}", report(cx, &o));
}

#[gpui_kit::test]
fn a_pull_whose_release_was_not_heard_ends_with_the_next_move_of_a_pointer_with_no_button_down(cx: &mut TestAppContext) {
    let o = opened(cx, on());
    press(cx, &o);
    let (panel, across, down) = panel_of(cx, &o);
    crate::panel::pretend_pointer(Some(((1080.0, 400.0), true)));
    steps::press_at(cx, panel, (across - 3.0, down / 2.0));
    // The button came up where nothing was listening (the app was not in front): the pointer is next seen moving with no button down.
    crate::panel::pretend_pointer(Some(((1260.0, 400.0), false)));
    steps::point_at(cx, panel, (across + 200.0, down / 2.0));
    assert!(report(cx, &o).contains("shares: 75 50\n"), "{}", report(cx, &o));
    let display = quick_terminal::displays(true).remove(0);
    assert_eq!(Kept::read(&Kept::place()).shares_for(&display, QuickEdge::Off), Some((75, 50)), "the end of the pull was written down");
    crate::panel::pretend_pointer(Some(((1080.0, 400.0), true)));
    steps::drag_to(cx, panel, (across + 10.0, down / 2.0));
    assert!(report(cx, &o).contains("shares: 75 50\n"), "it is let go for good: {}", report(cx, &o));
}
