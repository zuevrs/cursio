//! The keys of the row of a file that the one search found by its name. Enter opens the file, as the quick open of an editor does; the key that the other rows take for a second act (`⌘↵`) adds the name
//! of the file to the prompt, under the one name that act has everywhere (`design::keys_line::ADD_TO_PROMPT`). The foot names both keys, in the language of the window, and a row that is run reaches the
//! window with the key it was run by, which is what the window tells the two acts apart by (`Workspace::run_choice`, `card::preview::found_file_tests`).

use super::*;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;
use std::{cell::RefCell, rc::Rc};

const FILE: &str = "/project/src/lib.rs";

/// A palette of the one row of a file: what its foot says, and what it asked the window to run when the row was run with `alternate` (`⌘↵`): the choice, and the keys it was run by.
fn run_once(cx: &mut TestAppContext, alternate: bool) -> (Vec<(&'static str, &'static str)>, Vec<(Choice, bool, bool)>) {
    let (handle, palette) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let row = Entry::file(Path::new(FILE), "src");
            cx.new(|cx| Palette::chat_agents(vec![row], "none".to_string(), Theme::new(Appearance::Dark), window, cx))
        })
        .expect("a window")
    });
    let heard = Rc::new(RefCell::new(Vec::new()));
    let ears = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&palette, move |_, event: &PaletteEvent, _| {
            if let PaletteEvent::Run { choice, alternate, other } = event {
                ears.borrow_mut().push((choice.clone(), *alternate, *other));
            }
        })
    });
    let foot = cx.update(|cx| palette.read(cx).footer_keys());
    handle.update(cx, |_, window, cx| palette.update(cx, |palette, cx| palette.run(0, alternate, false, window, cx))).expect("the window is open");
    let heard = heard.borrow().clone();
    (foot, heard)
}

#[gpui_kit::test]
fn the_foot_of_a_file_row_names_enter_first_then_the_key_of_a_second_act_and_then_the_copy(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (foot, _) = run_once(cx, false);
    let keys: Vec<&str> = foot.iter().map(|(keys, _)| *keys).collect();
    assert_eq!(keys, ["\u{21b5}", command_key::split(), command_key::copy()], "Enter first; the key that the other rows take for a second act; the copy of the path last");
    // The two acts are two: the one that Enter does is not the one the second key does, and the second has the one name that the act has wherever it is said.
    assert_ne!(foot[0].1, foot[1].1);
    assert_eq!(foot[1].1, crate::design::keys_line::ADD_TO_PROMPT.word);
}

#[gpui_kit::test]
fn every_act_that_the_foot_of_a_file_row_names_has_its_words_in_russian(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (foot, _) = run_once(cx, false);
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (_, what) in foot {
        let said = tr!(what);
        assert_ne!(said, what, "`{what}` has no row in the table of Russian");
        assert!(!said.chars().any(|letter| letter.is_ascii_alphabetic()), "`{what}` is said `{said}`: no English letter is left");
    }
}

#[gpui_kit::test]
fn a_file_row_is_run_by_the_key_that_it_was_pressed_with_and_the_window_is_told_which(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let file = Choice::File(PathBuf::from(FILE));
    let (_, by_enter) = run_once(cx, false);
    assert_eq!(by_enter, [(file.clone(), false, false)], "Enter asks for the file as it is: the window opens it");
    let (_, by_command) = run_once(cx, true);
    assert_eq!(by_command, [(file, true, false)], "the second key asks for the same row with the key that the window reads as the name for the prompt");
}
