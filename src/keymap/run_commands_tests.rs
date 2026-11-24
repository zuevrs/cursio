//! The keys that run several commands (`run_commands.rs`, b3659): which entries of a file can be run and under what name, the bindings they make in the window's
//! keymap, what is told of the ones that are wrong, and that the commands go one after another, each to what has the keyboard when its turn comes. What the file's
//! reading says is `config/key_commands_tests.rs`, the window's answer to the action is `workspace/key_commands_tests.rs` and the page is
//! `settings_ui/window_tests/keyboard_commands.rs`.

use super::bindings::bindings;
use super::edit;
use super::run_commands::{self, Entries};
use super::table::row_of;
use crate::actions::RunKeyCommands;
use crate::config::{Config, KeysConfig};

fn keys_of(text: &str) -> KeysConfig {
    Config::parse(text).expect("a config").keys
}

/// An entry with two keys that runs two commands, and a named one with one key that runs one.
const TWO: &str = "[[key_commands]]\nkeys = [\"alt-cmd-r\", \"ctrl-cmd-y\"]\ncommands = [\"split-right\", \"focus-pane-right\"]\n\n[[key_commands]]\nname = \"Over\"\nkeys = \"alt-cmd-j\"\ncommands = \"next-tab\"\n";

fn words(id: &str) -> &'static str {
    row_of(id).unwrap_or_else(|| panic!("{id} is no command")).words
}

/// The bindings as `chord TAB action TAB context` lines, the action with its place when it is one of these.
fn lines(all: Vec<gpui_kit::KeyBinding>) -> Vec<String> {
    all.iter()
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            let action = match binding.action().as_any().downcast_ref::<RunKeyCommands>() {
                Some(run) => format!("{}({})", binding.action().name(), run.0),
                None => binding.action().name().to_string(),
            };
            format!("{chord}\t{action}\t{}", binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default())
        })
        .collect()
}

#[test]
fn an_entry_has_the_commands_the_table_knows_in_the_order_of_the_file_and_one_chord_for_each_key_that_may_run_something() {
    let keys = keys_of(
        "[[key_commands]]\nkeys = [\"alt-cmd-r\", \"cmd-alt-r\", \"shift-g\", \"ctrl-cmd-y\"]\ncommands = [\"split-right\", \"no-such-command\", \"focus-pane-right\"]\n",
    );
    let entries = Entries::of(&keys);
    let entry = entries.get(0).expect("an entry");
    assert_eq!(entry.ids, ["split-right", "focus-pane-right"], "the command that is none is left out, the others keep their order");
    let said: Vec<String> = entry.keys.iter().map(|chord| chord.unparse()).collect();
    assert_eq!(said, ["alt-cmd-r", "ctrl-cmd-y"], "the same key written twice is one, and a plain letter with Shift is what is typed and runs nothing");
    assert!(entries.get(1).is_none());
}

#[test]
fn an_entry_that_has_no_command_or_no_key_that_works_is_not_run_at_all() {
    let keys = keys_of(
        "[[key_commands]]\nkeys = \"alt-cmd-r\"\ncommands = \"no-such-command\"\n\n[[key_commands]]\nkeys = [\"g\", \"cmd-k>cmd-s\"]\ncommands = \"new-tab\"\n\n[[key_commands]]\nkeys = \"alt-cmd-j\"\ncommands = \"next-tab\"\n",
    );
    let entries = Entries::of(&keys);
    assert_eq!(entries.iter().count(), 1, "only the whole one is left");
    assert_eq!(entries.get(0).map(|entry| entry.ids.clone()), Some(vec!["next-tab"]));
    assert_eq!(entries.get(0).map(|entry| entry.at), Some(0), "its place is its place among the ones that run, which is what its keys carry");
}

#[test]
fn an_entry_is_called_by_its_name_and_else_by_its_commands_and_says_what_it_does_in_their_words_in_order() {
    let entries = Entries::of(&keys_of(TWO));
    let first = entries.get(0).expect("the first");
    let (split, focus) = (words("split-right"), words("focus-pane-right"));
    // Neither the name nor the sentence is pinned word for word: each has the words of the commands, in the order that they run.
    for said in [first.name.as_str(), first.says().as_str()] {
        let (at_split, at_focus) = (said.find(split).unwrap_or_else(|| panic!("{said:?} has {split:?}")), said.find(focus).unwrap_or_else(|| panic!("{said:?} has {focus:?}")));
        assert!(at_split < at_focus, "{said:?}: the commands are said in the order they run");
    }
    let second = entries.get(1).expect("the second");
    assert_eq!(second.name, "Over", "a name that the file gives is the name");
    assert!(second.says().contains(words("next-tab")), "{}", second.says());
}

#[gpui_kit::test]
fn each_key_of_an_entry_is_bound_to_its_place_in_the_window_and_is_quiet_with_the_palette_open(cx: &mut gpui_kit::TestAppContext) {
    let keys = keys_of(TWO);
    let made = lines(cx.update(|cx| run_commands::bindings(&keys, cx)));
    assert_eq!(
        made,
        [
            "alt-cmd-r\tcursio::RunKeyCommands(0)\tWorkspace",
            "alt-cmd-r\tzed::NoAction\tPalette",
            "ctrl-cmd-y\tcursio::RunKeyCommands(0)\tWorkspace",
            "ctrl-cmd-y\tzed::NoAction\tPalette",
            "alt-cmd-j\tcursio::RunKeyCommands(1)\tWorkspace",
            "alt-cmd-j\tzed::NoAction\tPalette",
        ]
    );
}

#[gpui_kit::test]
fn the_keymap_of_the_window_has_the_keys_of_the_entries_after_the_tables_own(cx: &mut gpui_kit::TestAppContext) {
    let all = lines(cx.update(|cx| bindings(&keys_of(TWO), cx)));
    let table = all.iter().position(|line| line.starts_with("cmd-t\tcursio::NewTab\t")).expect("the table's own keys are bound");
    let entry = all.iter().position(|line| line == "alt-cmd-r\tcursio::RunKeyCommands(0)\tWorkspace").expect("the entry's key is bound in the window's keymap");
    assert!(table < entry, "after the table, as the keys that run programs are");
    let without = lines(cx.update(|cx| bindings(&KeysConfig::default(), cx)));
    assert!(!without.iter().any(|line| line.contains("RunKeyCommands")), "a file with none has none");
}

#[test]
fn what_is_wrong_with_an_entry_is_told_one_line_each_and_what_is_right_still_works() {
    let keys = keys_of(
        "[[key_commands]]\nname = \"Mine\"\nkeys = [\"alt-cmd-r\", \"g\", \"cmd-k>cmd-s\", \"nonsense-key\", \"cmd-alt-r\"]\ncommands = [\"split-right\", \"split-rihgt\", \"hide\"]\n",
    );
    let said = run_commands::problems(&keys);
    let has = |part: &str| said.iter().any(|line| line.starts_with("key_commands \"Mine\": ") && line.contains(part));
    assert!(has("split-rihgt is not a command"), "{said:#?}");
    assert!(has("g is a key that is typed with"), "{said:#?}");
    assert!(has("cmd-k>cmd-s is not one key"), "{said:#?}");
    assert!(has("nonsense-key is not a key"), "{said:#?}");
    assert!(has("cmd-alt-r is there twice"), "{said:#?}");
    assert!(!said.iter().any(|line| line.contains("hide is not")), "a command of the table is no problem: {said:#?}");
    let entries = Entries::of(&keys);
    assert_eq!(entries.get(0).map(|entry| entry.ids.clone()), Some(vec!["split-right", "hide"]), "and what is right still runs");
}

#[test]
fn an_entry_that_has_nothing_that_works_is_told_that_it_is_left_out() {
    let said = run_commands::problems(&keys_of("[[key_commands]]\nname = \"Lost\"\nkeys = \"alt-cmd-r\"\ncommands = \"no-such-command\"\n"));
    assert!(said.contains(&"key_commands \"Lost\" has no command that works: it is left out".to_string()), "{said:#?}");
    let said = run_commands::problems(&keys_of("[[key_commands]]\nname = \"Lost\"\nkeys = \"g\"\ncommands = \"new-tab\"\n"));
    assert!(said.contains(&"key_commands \"Lost\" has no key that works: it is left out".to_string()), "{said:#?}");
}

#[test]
fn a_key_that_a_command_another_entry_a_program_or_a_mode_has_too_is_told_with_both_names() {
    let keys = keys_of(
        "[[key_commands]]\nname = \"One\"\nkeys = [\"cmd-t\", \"alt-cmd-j\", \"alt-cmd-u\", \"alt-cmd-k\"]\ncommands = \"next-tab\"\n\n\
         [[key_commands]]\nname = \"Two\"\nkeys = \"alt-cmd-j\"\ncommands = \"previous-tab\"\n\n\
         [[key_run]]\nname = \"Notes\"\nkeys = [\"alt-cmd-u\"]\nrun = \"~/bin/notes\"\n\n\
         [keys]\n\"key-mode:panes\" = \"alt-cmd-k\"\n\n[[key_mode]]\nname = \"panes\"\n[key_mode.keys]\nh = \"focus-pane-left\"\n",
    );
    let said = run_commands::problems(&keys);
    let new_tab = words("new-tab");
    assert!(said.iter().any(|line| line.starts_with(&format!("key_commands \"One\" and {new_tab} both have ")) && line.ends_with(": only one of them runs")), "{said:#?}");
    assert!(said.iter().any(|line| line.starts_with("key_commands \"One\" and \"Two\" both have ")), "{said:#?}");
    assert!(said.iter().any(|line| line.starts_with("key_commands \"One\" and key_run \"Notes\" both have ")), "{said:#?}");
    assert!(said.iter().any(|line| line.starts_with("key_commands \"One\" and keys.") && line.contains(" both have ")), "{said:#?}");
}

#[test]
fn the_pages_list_of_what_is_wrong_with_the_keys_has_the_lines_of_the_entries() {
    let keys = keys_of("[[key_commands]]\nname = \"Mine\"\nkeys = \"alt-cmd-r\"\ncommands = [\"new-tab\", \"split-rihgt\"]\n");
    let said = edit::problems(&keys);
    assert!(said.iter().any(|line| line.contains("key_commands \"Mine\": split-rihgt is not a command")), "{said:#?}");
    assert!(edit::problems(&KeysConfig::default()).iter().all(|line| !line.contains("key_commands")), "a file with none says nothing of them");
}

mod one_after_another {
    use super::super::run_commands::{Ready, send};
    use gpui_kit::{AnyWindowHandle, AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, actions, div, px};
    use std::cell::RefCell;
    use std::rc::Rc;

    actions!(run_commands_tests, [Hand, Mark, Nobody]);

    /// A place that is ready at every frame: what is sent here goes as soon as the frames that it needs to be drawn have been (the places that say they are not ready are in `run_commands_late_pane_tests`).
    fn ready() -> Ready {
        Rc::new(|_, _| true)
    }

    /// Two places that can hold the keyboard, side by side, and a list of which of them heard `Mark`. The first gives the keyboard to the second when it hears
    /// `Hand`, as the next pane's key does, and makes it first if it was not there: a split makes a pane in the same way.
    struct Pair {
        first: FocusHandle,
        second: FocusHandle,
        /// Whether the second place is drawn.
        shown: bool,
        heard: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Render for Pair {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let second = self.shown.then(|| {
                div()
                    .id("second")
                    .track_focus(&self.second)
                    .size(px(40.0))
                    .on_action(cx.listener(|this: &mut Pair, _: &Mark, _, _| this.heard.borrow_mut().push("second")))
            });
            div()
                .size_full()
                .child(
                    div()
                        .id("first")
                        .track_focus(&self.first)
                        .size(px(40.0))
                        .on_action(cx.listener(|this: &mut Pair, _: &Hand, window, cx| {
                            this.shown = true;
                            this.second.focus(window, cx);
                            cx.notify();
                        }))
                        .on_action(cx.listener(|this: &mut Pair, _: &Mark, _, _| this.heard.borrow_mut().push("first"))),
                )
                .children(second)
        }
    }

    /// A window with the pair in it, drawn once, the keyboard in the first place; the second is drawn at once, or only once the first has made it.
    fn open(cx: &mut TestAppContext, shown: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Rc<RefCell<Vec<&'static str>>>) {
        let guard = crate::probe::lock_window();
        cx.update(gpui_kit::init);
        let heard: Rc<RefCell<Vec<&'static str>>> = Default::default();
        let log = heard.clone();
        let (handle, _pair) = cx.update(|cx| {
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
                cx.new(|cx| {
                    let (first, second) = (cx.focus_handle(), cx.focus_handle());
                    first.focus(window, cx);
                    Pair { first, second, shown, heard: log }
                })
            })
            .expect("a window")
        });
        cx.update_window(handle, |_, window, cx| {
            let _ = window.draw(cx);
        })
        .expect("the window is open");
        (guard, handle, heard)
    }

    /// One frame of the window, as the platform's loop makes it: what was asked for the next frame is done first, and then the window is drawn.
    fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
        cx.update_window(handle, |_, window, cx| {
            window.simulate_next_frame(cx);
        })
        .expect("the window is open");
        cx.update_window(handle, |_, window, cx| {
            let _ = window.draw(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn the_second_command_goes_to_what_has_the_keyboard_once_the_first_has_been_handled(cx: &mut TestAppContext) {
        let (_guard, handle, heard) = open(cx, true);
        cx.update_window(handle, |_, window, cx| send(vec![Box::new(Hand), Box::new(Mark)], ready(), window, cx)).expect("the window is open");
        cx.run_until_parked();
        assert!(heard.borrow().is_empty(), "the first command went and the second waits for the frames after it");
        frame(cx, handle);
        assert!(heard.borrow().is_empty(), "it waits for a second frame, which is the first that starts after the window drew what the first command changed");
        frame(cx, handle);
        assert_eq!(*heard.borrow(), ["second"], "the first command moved the keyboard, and the second asked where it was after that");
    }

    #[gpui_kit::test]
    fn a_place_that_the_first_command_makes_is_drawn_before_the_second_asks_for_the_keyboard(cx: &mut TestAppContext) {
        let (_guard, handle, heard) = open(cx, false);
        cx.update_window(handle, |_, window, cx| send(vec![Box::new(Hand), Box::new(Mark)], ready(), window, cx)).expect("the window is open");
        cx.run_until_parked();
        frame(cx, handle);
        frame(cx, handle);
        assert_eq!(*heard.borrow(), ["second"], "the keyboard is in a place that the first command made, and the second found it: an action for a place that was not drawn yet would have been lost");
    }

    #[gpui_kit::test]
    fn a_command_that_nothing_hears_does_nothing_and_the_next_still_goes_and_one_alone_is_sent_as_it_is(cx: &mut TestAppContext) {
        let (_guard, handle, heard) = open(cx, true);
        cx.update_window(handle, |_, window, cx| send(vec![Box::new(Nobody), Box::new(Mark), Box::new(Nobody), Box::new(Mark)], ready(), window, cx)).expect("the window is open");
        cx.run_until_parked();
        for _ in 0..6 {
            frame(cx, handle);
        }
        assert_eq!(*heard.borrow(), ["first", "first"], "a command with nothing to do where it is does nothing, as its key would, and the rest still run");
        heard.borrow_mut().clear();
        cx.update_window(handle, |_, window, cx| send(vec![Box::new(Mark)], ready(), window, cx)).expect("the window is open");
        cx.run_until_parked();
        assert_eq!(*heard.borrow(), ["first"], "one alone goes at once, with no frame");
        cx.update_window(handle, |_, window, cx| send(Vec::new(), ready(), window, cx)).expect("the window is open");
        cx.run_until_parked();
        frame(cx, handle);
        assert_eq!(heard.borrow().len(), 1, "no command is no press");
    }
}
