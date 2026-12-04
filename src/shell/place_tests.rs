//! What the window keeps of its place on a PC (`place.rs`, `build300_win_long_tail_window_place`, items 1 and 2): the icon in the notification area, which is what the close
//! button leaves the program running for, and the keys that work from any program, which another program may already hold. The system is two stand-ins (`Place::make_icon` and
//! `Place::register`) that write down what they were asked, so the rules of the window are tried with no taskbar and no keys of the computer: what is kept, what the close button
//! does, and what is told in words when a key could not be had. The icon and a key are tried against the real system, for a few seconds and in the process of the test, by
//! `tray::native::system` and `hotkey::win32::system`.

use super::place::Held;
use super::*;
use crate::config::{Config, State};
use crate::keymap::windows::as_a_pc;
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::{Cell, RefCell};

thread_local! {
    /// What the stand-in system was asked and what it was told to let go of, in the order of it.
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Whether the stand-in taskbar refuses the icon.
    static NO_ICON: Cell<bool> = const { Cell::new(false) };
    /// The keys that another program holds, for the stand-in system to refuse.
    static HELD_BY_ANOTHER: RefCell<Vec<hotkey::Slot>> = const { RefCell::new(Vec::new()) };
}

fn log(text: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(text.into()));
}

fn logged() -> Vec<String> {
    LOG.with(|log| log.borrow().clone())
}

fn forget() {
    LOG.with(|log| log.borrow_mut().clear());
    NO_ICON.set(false);
    HELD_BY_ANOTHER.with(|held| held.borrow_mut().clear());
}

/// Something that the stand-in system gave, which says when it is let go of.
struct Mark(&'static str);

impl Drop for Mark {
    fn drop(&mut self) {
        log(format!("let go of {}", self.0));
    }
}

fn stand_in_icon() -> Result<Held, String> {
    log("the icon is put on the taskbar");
    if NO_ICON.get() { Err("the taskbar would not take the icon".to_string()) } else { Ok(Box::new(Mark("the icon"))) }
}

fn stand_in_key(slot: hotkey::Slot, key: Hotkey, _on_key: fn(bool)) -> Result<Held, String> {
    log(format!("key of {slot:?}: {}", key.describe()));
    if HELD_BY_ANOTHER.with(|held| held.borrow().contains(&slot)) {
        return Err("another program already uses that shortcut".to_string());
    }
    Ok(Box::new(Mark(match slot {
        hotkey::Slot::Window => "the key of the window",
        hotkey::Slot::Rail => "the key of the agents",
        hotkey::Slot::NextWaiting => "the key of the next agent that waits",
        hotkey::Slot::QuickEntry => "the key of the bar",
        _ => "a key",
    })))
}

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell, as a script has it (nothing outside the window is touched), with the stand-in system in the place of the taskbar and the keys.
fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    forget();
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

/// The config of the tests that ask for the keys: the three that work from any program are set as a Mac has them from the start, on whatever system the test runs. A PC has none
/// until the switch of the Shortcuts page says so (b1929), so a test that wants them says so itself.
fn with_the_keys_on(mut config: Config) -> Config {
    config.hotkey.enabled = true;
    config.rail.key = crate::config::ANSWER_KEY.to_string();
    config.quick_entry.key = crate::config::QUICK_KEY.to_string();
    config
}

/// The icon and the keys, put on the stand-in system as the config says (what `set_up_summoning` does on a PC for a window that is not a script's).
fn put_in_place(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, cx| {
        shell.place.make_icon = stand_in_icon;
        shell.place.register = stand_in_key;
        shell.set_up_place(cx);
    });
}

/// A setting of the icon or of a key changed, as `reset_shortcuts` takes it up.
fn change(cx: &mut TestAppContext, o: &Opened, how: impl FnOnce(&mut Config)) {
    o.shell.update(cx, |shell, cx| {
        how(&mut shell.config);
        shell.reset_place(cx);
    });
}

/// The close button of the window: whether the window closes (and the program goes with it) and not only goes away.
fn close_button(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.closing(window, cx))).expect("the window is open")
}

fn state_of(cx: &mut TestAppContext, o: &Opened) -> (bool, bool) {
    o.shell.read_with(cx, |shell, _| (shell.resident, shell.visible))
}

#[gpui_kit::test]
fn the_close_button_sends_the_window_away_only_while_the_icon_that_brings_it_back_is_up(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    put_in_place(cx, &o);
    assert!(logged().contains(&"the icon is put on the taskbar".to_string()), "the icon is asked for where the setting is on (it is, by default): {:?}", logged());
    assert!(state_of(cx, &o).0, "with the icon up the window is the kind that outlives its close button");
    assert!(!close_button(cx, &o), "the window is sent away and not closed, so the programs in its panes go on");
    assert!(!state_of(cx, &o).1, "and it is not shown");

    // A click on the icon asks the window to show itself (`summon::send`), which is what the icon is for.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.command(Command::Show, window, cx))).expect("the window is open");
    assert!(state_of(cx, &o).1, "the click on the icon brings the window back");
    assert!(!close_button(cx, &o), "and it can be sent away again");

    // The icon is turned off in the settings: it is taken off the taskbar, and there is no way back for a window that is sent away, so the button ends it as it did.
    change(cx, &o, |config| config.menubar.icon = false);
    assert!(logged().contains(&"let go of the icon".to_string()), "the icon is taken off the taskbar at once: {:?}", logged());
    assert!(!state_of(cx, &o).0);
    assert!(close_button(cx, &o), "with the icon off the close button closes the window, and the program ends with it");

    // The icon is wanted and the taskbar refuses it: the same, since nothing could bring the window back.
    NO_ICON.set(true);
    change(cx, &o, |config| config.menubar.icon = true);
    assert!(!state_of(cx, &o).0, "an icon that is not there is no way back");
    assert!(close_button(cx, &o));

    // The taskbar takes it at the next try (it is back from a restart of the shell), and the window is the kind that stays again.
    NO_ICON.set(false);
    change(cx, &o, |config| config.menubar.icon = true);
    assert!(state_of(cx, &o).0);
    assert!(!close_button(cx, &o));
}

#[gpui_kit::test]
fn a_key_that_another_program_holds_is_told_in_words_and_the_keys_that_are_free_are_had_all_the_same(cx: &mut TestAppContext) {
    let config = with_the_keys_on(Config { next_waiting: "ctrl-alt-n".to_string(), ..Config::default() });
    let o = opened(cx, config);
    HELD_BY_ANOTHER.with(|held| held.borrow_mut().push(hotkey::Slot::Window));
    as_a_pc(|| put_in_place(cx, &o));
    let said = o.shell.read_with(cx, |shell, _| shell.problems());
    assert_eq!(
        said,
        ["Show Cursio: Ctrl+Alt+C is not available: another program already uses that shortcut"],
        "the key that is held is told with its name, the key as the page of the keys writes it, and why; nothing is silent"
    );
    let asked = logged();
    for key in ["key of Window: Ctrl+Alt+C", "key of Rail: Ctrl+Alt+I", "key of NextWaiting: Ctrl+Alt+N"] {
        assert!(asked.contains(&key.to_string()), "{key} is asked for, whether or not another is refused: {asked:?}");
    }
    assert!(!asked.iter().any(|line| line.starts_with("let go of the key of the window")), "a key that was refused is nothing to let go of");

    // The other program lets go of its key and the person changes a setting: the key is had, and nothing is told any more.
    HELD_BY_ANOTHER.with(|held| held.borrow_mut().clear());
    as_a_pc(|| change(cx, &o, |config| config.next_waiting = "ctrl-alt-m".to_string()));
    assert!(o.shell.read_with(cx, |shell, _| shell.problems()).is_empty(), "a key that is free is had, and no word is left of the one that was not");
    assert!(logged().contains(&"key of NextWaiting: Ctrl+Alt+M".to_string()), "the key that the setting now says is the one asked for: {:?}", logged());
}

#[gpui_kit::test]
fn a_key_that_is_turned_off_or_not_a_key_asks_nothing_of_the_system_and_the_settings_that_record_a_key_let_go_of_them_all(cx: &mut TestAppContext) {
    let config = with_the_keys_on(Config { next_waiting: String::new(), ..Config::default() });
    let o = opened(cx, config);
    put_in_place(cx, &o);
    let asked = logged().iter().filter(|line| line.starts_with("key of ")).count();
    assert_eq!(asked, 3, "the window's key, the agents' key and the small bar's key are the three that the config has: {:?}", logged());

    change(cx, &o, |config| config.hotkey.enabled = false);
    assert!(logged().iter().any(|line| line == "let go of the key of the window"), "a key that is turned off is let go of: {:?}", logged());

    // A key that is not a key is told, and asks nothing.
    change(cx, &o, |config| {
        config.hotkey.enabled = true;
        config.hotkey.key = "ctrl-alt-nonsense".to_string();
    });
    let said = o.shell.read_with(cx, |shell, _| shell.problems());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Show Cursio: the shortcut in the settings is not valid"), "{said:?}");

    // While the page of the keys records one, no key is held: what is pressed is a key to be named, and not a command.
    change(cx, &o, |config| config.hotkey.key = "ctrl-alt-c".to_string());
    let held = o.shell.read_with(cx, |shell, _| shell.place.keys.len());
    assert_eq!(held, 3);
    o.shell.update(cx, |shell, _| {
        shell.shortcuts_paused = true;
        shell.register_place_keys();
    });
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 0, "every key is let go of while a key is recorded");
}

// Item 5: the small bar over every window (`quick.rs`) is opened by a key of its own, as the window and the agents are.
#[gpui_kit::test]
fn the_key_of_the_quick_entry_bar_is_asked_for_with_the_others_and_a_key_that_another_program_holds_is_told_in_words(cx: &mut TestAppContext) {
    let o = opened(cx, with_the_keys_on(Config::default()));
    HELD_BY_ANOTHER.with(|held| held.borrow_mut().push(hotkey::Slot::QuickEntry));
    as_a_pc(|| put_in_place(cx, &o));
    assert!(logged().contains(&"key of QuickEntry: Ctrl+Alt+Q".to_string()), "the key of the bar is asked of the system with the others: {:?}", logged());
    let said = o.shell.read_with(cx, |shell, _| shell.problems());
    assert_eq!(said, ["Quick entry: Ctrl+Alt+Q is not available: another program already uses that shortcut"], "the key that is held is told with its name and why; nothing is silent");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 2, "the window's key and the agents' key are had all the same");

    // The other program lets go of its key: the next time the keys are put, the bar's key is had, and nothing is told any more.
    HELD_BY_ANOTHER.with(|held| held.borrow_mut().clear());
    as_a_pc(|| change(cx, &o, |_| {}));
    assert!(o.shell.read_with(cx, |shell, _| shell.problems()).is_empty(), "a key that is free is had, and no word is left of the one that was not");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 3);

    // The person turns the key off (an empty key): it is let go of, and not asked for again.
    let before = logged().len();
    as_a_pc(|| change(cx, &o, |config| config.quick_entry.key = String::new()));
    let after = logged().split_off(before);
    assert!(after.contains(&"let go of the key of the bar".to_string()), "the key that is turned off is let go of: {after:?}");
    assert!(!after.iter().any(|line| line.starts_with("key of QuickEntry")), "and it is not asked for again: {after:?}");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 2);
}

// A key that replaces another is asked of the system while the old one is held, and a refusal leaves the old one (b3117).
mod keep_tests;
