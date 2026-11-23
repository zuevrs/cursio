//! `Change keybinding...` (build104, t2): the list holds the commands whose keys the Keyboard page can change, each once; running the command
//! opens it; Return on a row asks the shell for the recorder of that command; and what the palette's rows say as titles of the state they go to.
//! The window is GPUI's test platform; the pane is a stand-in, as in the other window tests of the workspace.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::keymap::table::row_of;
use crate::palette::{Choice, Command, Show};
use gpui_kit::TestAppContext;
use std::{cell::RefCell, collections::HashSet, rc::Rc};

#[test]
fn the_list_holds_the_commands_that_have_a_key_the_page_can_change_each_once() {
    let listed = Workspace::rebindable_commands();
    assert!(listed.len() > 20, "the table is long: {}", listed.len());
    let mut rows = HashSet::new();
    for command in &listed {
        let id = command.bind_id().expect("a listed command has a row");
        assert!(row_of(id).is_some_and(|row| row.rebindable), "{command:?}: its keys can be changed");
        assert!(rows.insert(id), "{id} is listed twice");
    }
    // Mended to the new fact (b3549): every command that the palette lists has a row to give a key to, the one that is written or the one that is made for it
    // (`keymap/commands.rs`), `Change keybinding...` among them, so the list is as long as the palette is.
    assert!(listed.contains(&Command::ChangeKeybinding), "it can be given a key as any command can");
    assert!(listed.contains(&Command::NextTab) && listed.contains(&Command::ToggleAppearance) && listed.contains(&Command::ReleaseNotes));
    // Not one that has no row: a pick could not record anything for it.
    for command in Command::ALL.iter().filter(|command| command.bind_id().is_none()) {
        assert!(!listed.contains(command), "{command:?} has no row");
    }
    // `Pin tab` and `Unpin tab` are one row of the page: the first of them stands for it.
    assert!(listed.contains(&Command::PinTab) && !listed.contains(&Command::UnpinTab));
}

#[test]
fn every_row_of_the_list_says_the_command_by_its_title_and_has_the_words_of_the_command() {
    for command in Workspace::rebindable_commands() {
        let entry = crate::palette::Entry::rebind(command);
        assert_eq!(entry.title, command.title());
        assert_eq!(entry.choice, Choice::Rebind(command));
        assert_eq!(entry.keywords, command.keywords());
        assert_eq!(entry.choice.key(), None, "a pick of this list is not kept among what was picked lately");
    }
}

#[gpui_kit::test]
fn the_command_opens_the_list_and_return_on_a_row_asks_the_shell_for_the_recorder_of_that_command(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let heard = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let ears = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::ChangeKeybinding(id) = event {
                ears.borrow_mut().push(id);
            }
        })
    });
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ChangeKeybinding, window, cx))).unwrap();
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_some()), "the list is open");
    assert!(heard.borrow().is_empty(), "opening it asks for nothing yet");
    // The first row is the first command of the list; Return runs it, through the window's own dispatch of keys.
    let first = Workspace::rebindable_commands()[0];
    super::popover_kit::drawn(cx, handle, "palette-");
    handle
        .update(cx, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx))
        .expect("the window is open");
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [first.bind_id().unwrap()], "the first row was picked");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "the list is put away by the pick");
}

#[gpui_kit::test]
fn a_pick_of_a_command_that_has_no_row_asks_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let heard = Rc::new(RefCell::new(0usize));
    let ears = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::ChangeKeybinding(_)) {
                *ears.borrow_mut() += 1;
            }
        })
    });
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                // Mended to the new fact (b3549): the two that stood here have a row now. These are lines of the Mac's menu bar, which the palette does not list on a Mac.
                ws.rebind_picked(Command::ZoomWindow, cx);
                ws.rebind_picked(Command::About, cx);
            })
        })
        .unwrap();
    assert_eq!(*heard.borrow(), 0);
    handle.update(cx, |_, _, cx| workspace.update(cx, |ws, cx| ws.rebind_picked(Command::NextTab, cx))).unwrap();
    assert_eq!(*heard.borrow(), 1);
}

// ---- the titles that say the state a command goes to ------------------------------------------------------------------------------------

fn title_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, command: Command) -> (String, Show) {
    workspace.read_with(cx, |ws, _| {
        let entry = ws.command_entry(command, &[]);
        (entry.title, entry.show)
    })
}

#[gpui_kit::test]
fn the_rows_of_the_switches_say_what_a_press_goes_to_and_turn_over_with_the_state(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    // Translucent window: off, then on.
    assert_eq!(title_of(cx, &workspace, Command::ToggleGlass), ("Enable translucent window".to_string(), Show::Nothing));
    workspace.update(cx, |ws, _| ws.look.glass = true);
    assert_eq!(title_of(cx, &workspace, Command::ToggleGlass), ("Disable translucent window".to_string(), Show::On));
    // Secure Keyboard Entry: the file says.
    assert_eq!(title_of(cx, &workspace, Command::ToggleSecureKeyboardEntry).0, "Enable secure keyboard entry");
    workspace.update(cx, |ws, cx| ws.apply_config(&Config { secure_keyboard_entry: true, ..Config::default() }, cx));
    assert_eq!(title_of(cx, &workspace, Command::ToggleSecureKeyboardEntry), ("Disable secure keyboard entry".to_string(), Show::On));
    // The look: the title is the one it goes to, the other of the two.
    let now = workspace.read_with(cx, |ws, _| ws.theme.appearance);
    let (title, show) = title_of(cx, &workspace, Command::ToggleAppearance);
    let goes_to = if now == crate::theme::Appearance::Dark { "Switch to light" } else { "Switch to dark" };
    assert_eq!(title, goes_to);
    assert_eq!(show, Show::Value(now.name().to_string()), "what it is now stays at the right");
    // Compact rows: comfortable at first, so the row goes to compact.
    assert_eq!(title_of(cx, &workspace, Command::ToggleDensity).0, "Use compact rows");
}

#[gpui_kit::test]
fn the_prompt_bar_row_says_enable_while_no_pane_has_one_and_what_it_was_given_for_the_state_on_is_disable(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    // No pane has a bar: the row is the one that opens it.
    let found = workspace.read_with(cx, |ws, cx| ws.palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::TogglePromptBar)));
    assert_eq!(found.map(|entry| entry.title), Some("Enable prompt bar".to_string()), "in a window with no terminal pane the row is still listed");
    assert_eq!(Command::TogglePromptBar.title_while_on(), Some("Disable prompt bar"));
}
