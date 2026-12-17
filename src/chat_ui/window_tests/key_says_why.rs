//! A key of the field that finds nothing to do says why, in a quiet note of the Thread, and is not silent: Command-/ (Control-/ on a PC) where the chip of the model opens no menu, Shift-Command-/
//! where the agent has no level of how much it thinks, Command-. where it has no mode, and Shift-Command-I where no message can be taken back; so does a press on a link that opens nothing, and a picture or a file that is given to a Thread of another Computer. The
//! words are the ones that the typed command or the arrow under a message already says (`chat_offer::refused_by_key`, `reasons`), so that a key and its twin never disagree; pressed twice, a key
//! says it once (`quiet_once`). What the tests compare is the table's own sentence and never a wording of it.

use super::model_agent_tabs::press;
use super::*;
use crate::reasons::{Reason, Spot};
use gpui_kit::{ClipboardItem, Image, ImageFormat};
use std::path::PathBuf;

/// The keyboard in the field, as it is when a person presses a key in the Thread.
fn keyboard_in_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)))).unwrap();
}

/// What the Thread has said as quiet notes (the tone of a word of the window's own that is no failure), in order.
fn said(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Note { text, bad: false } => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// What the Thread said after `before` was read: the quiet notes that came since, with the ones that were there left as they were.
fn said_since(cx: &mut TestAppContext, terminal: &Entity<Terminal>, before: &[String]) -> Vec<String> {
    let after = said(cx, terminal);
    assert_eq!(&after[..before.len().min(after.len())], before, "what was said before the key stays as it was");
    after[before.len().min(after.len())..].to_vec()
}

/// The chord on a Mac, or its twin on a PC.
fn chord(mac: &'static str, pc: &'static str) -> &'static str {
    if crate::keymap::windows::windows_keys() { pc } else { mac }
}

#[gpui_kit::test]
fn the_key_of_the_models_says_why_where_the_chip_opens_no_menu(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    assert!(!view.read_with(cx, |view, cx| view.foot_opens_a_menu(cx)), "a Thread whose agent told no settings has no menu to open");
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("cmd-/", "ctrl-/"));
    assert_eq!(said_since(cx, &terminal, &before), [Reason::NoModelMenu.at(Spot::Note)], "the key was heard, and the Thread says why it did nothing");
}

#[gpui_kit::test]
fn the_key_of_the_levels_and_the_key_of_the_access_say_what_the_typed_commands_say_and_say_it_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let talk = view.read_with(cx, |view, cx| view.talk(cx)).expect("a Thread that is ready has something to talk with");
    let typed = |which| crate::chat_offer::refused_by_key(which, &talk).expect("the typed command refuses where the key is refused");
    let (levels, access) = (typed(crate::chat_offer::Builtin::Thinking), typed(crate::chat_offer::Builtin::Mode));
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("cmd-shift-/", "ctrl-shift-/"));
    assert_eq!(said_since(cx, &terminal, &before), std::slice::from_ref(&levels), "the key of the levels says what the typed command says");
    press(cx, handle, chord("cmd-shift-/", "ctrl-shift-/"));
    assert_eq!(said_since(cx, &terminal, &before), std::slice::from_ref(&levels), "pressed again it does not fill the Thread with the same line");
    press(cx, handle, chord("cmd-.", "ctrl-."));
    assert_eq!(said_since(cx, &terminal, &before), [levels, access], "the key of the access says what the typed command says");
}

#[gpui_kit::test]
fn the_key_that_edits_the_nearest_message_says_why_when_none_can_be_taken_back(cx: &mut TestAppContext) {
    // Nothing was said yet: there is no message of the person's to open.
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("cmd-shift-i", "ctrl-alt-m"));
    assert_eq!(said_since(cx, &terminal, &before), [Reason::NothingToEdit.at(Spot::Note)], "no message, and the key says so");
    assert!(cx.update(|cx| view.read(cx).editing.is_none()), "and no box was opened");
}

#[gpui_kit::test]
fn the_key_that_edits_the_nearest_message_says_to_wait_or_stop_while_the_agent_is_at_work(cx: &mut TestAppContext) {
    let said_so = vec![Event::User { text: "dock it".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("Editing".into()), secs: 2 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said_so);
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("cmd-shift-i", "ctrl-alt-m"));
    assert_eq!(said_since(cx, &terminal, &before), [Reason::EditNeedsIdleAgent.at(Spot::Note)], "the arrow back is not offered at work, and its key says why");
    assert!(cx.update(|cx| view.read(cx).editing.is_none()), "and no box was opened");
}

#[gpui_kit::test]
fn a_press_on_a_link_that_opens_nothing_says_why_once_and_a_file_that_is_not_there_says_it_in_its_own_words(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, Vec::new());
    let before = said(cx, &terminal);
    let press_link = |cx: &mut TestAppContext, url: &str| cx.update(|cx| view.update(cx, |view, cx| view.open_link(url, cx)));
    press_link(cx, "shortcuts://run-shortcut?name=x");
    press_link(cx, "shortcuts://run-shortcut?name=x");
    assert_eq!(said_since(cx, &terminal, &before), [Reason::LinkNotOpened.at(Spot::Note)], "a scheme that is not started says so, once");
    press_link(cx, "file:///no/such/folder/anywhere.rs");
    assert_eq!(said_since(cx, &terminal, &before), [Reason::LinkNotOpened.at(Spot::Note), Reason::FileNotThere.at(Spot::Note)], "a file that is not there says that");
}

#[gpui_kit::test]
fn a_picture_pasted_or_a_file_dropped_on_a_thread_of_another_computer_says_why_it_goes_nowhere_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(|cx| view.update(cx, |view, _| view.local = false));
    let before = said(cx, &terminal);
    let screenshot = Image::from_bytes(ImageFormat::Png, vec![0x89, b'P', b'N', b'G', 1, 2, 3]);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_image(&screenshot)));
    let heard = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.paste_picture(window, cx))).unwrap();
    assert!(heard, "a picture and no words is the picture's paste, and it is heard where it can go nowhere");
    assert_eq!(said_since(cx, &terminal, &before), [Reason::NoFilesToAnotherComputer.at(Spot::Note)], "the paste says why");
    // A file that is dropped on the field is told the same, and the line is not said twice in a row.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(&[PathBuf::from("/tmp/one.png")], window, cx))).unwrap();
    assert_eq!(said_since(cx, &terminal, &before), [Reason::NoFilesToAnotherComputer.at(Spot::Note)], "the drop says the same once");
}

#[gpui_kit::test]
fn a_thread_says_whether_it_takes_files_let_go_on_its_tab_and_what_it_took_and_one_of_another_computer_takes_none(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = std::env::temp_dir().join(format!("cursio-take-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files: Vec<PathBuf> = ["one.txt", "two.txt"]
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, name).unwrap();
            path
        })
        .collect();
    assert_eq!(cx.update(|cx| view.read(cx).takes_dropped_files()), Ok(()), "a Thread of this computer is asked");
    let taken = |cx: &mut TestAppContext, files: &[PathBuf]| cx.update(|cx| view.update(cx, |view, cx| view.attach_counted(files, cx)));
    assert_eq!(taken(cx, &files[..1]), crate::chat_ui::Taken { now: 1, later: 0, already: 0 }, "a file that goes along is counted");
    assert_eq!(
        taken(cx, &files),
        crate::chat_ui::Taken { now: 1, later: 0, already: 1 },
        "one that was along already is counted as that and is not put twice"
    );
    assert_eq!(view.read_with(cx, |view, _| view.attached()).len(), 2);

    cx.update(|cx| view.update(cx, |view, _| view.local = false));
    assert_eq!(cx.update(|cx| view.read(cx).takes_dropped_files()), Err(Reason::NoFilesToAnotherComputer), "a Thread of another computer says why it takes none");
    let more = vec![dir.join("one.txt"), dir.join("two.txt")];
    assert_eq!(taken(cx, &more), crate::chat_ui::Taken::default(), "and it is given nothing, even when it is asked");
    assert_eq!(view.read_with(cx, |view, _| view.attached()).len(), 2, "what was along stays");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_key_of_the_plan_says_why_where_the_thread_has_no_plan_or_goal_and_leaves_no_card_open(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("alt-cmd-l", "ctrl-alt-l"));
    assert_eq!(said_since(cx, &terminal, &before), [Reason::NoPlanToShow.at(Spot::Note)], "the key was heard, and the Thread says why it opened nothing");
    assert!(!view.read_with(cx, |view, _| view.strip_open()), "and it left no card open for a plan that comes later");
    press(cx, handle, chord("alt-cmd-l", "ctrl-alt-l"));
    assert_eq!(said_since(cx, &terminal, &before).len(), 1, "pressed again it says it once");
}
