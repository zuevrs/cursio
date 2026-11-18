//! The door of `/settings` in a Thread that has no sheet of its agent's settings (`open_settings_by_command`: a Thread of an agent that runs on another computer, whose sheet would
//! read the files of this one) says where the command is in the words that every other command of the agent's screen says it in, and names the way to that screen as the window names
//! it now (`ChatView::screen_way`): the head's button where the head draws it, the key of the switch where the person hid the button, the palette's line where the key is gone as well.
//! It named the button whatever the window had told the Thread, so that a person who had hidden the button was sent to a button that was not there. No agent runs.

use super::*;
use crate::chat_offer::ScreenWay;

/// The quiet notes of a Thread of Claude Code on another computer, told how the window names the way to the agent's own screen, after `/settings now` was typed and sent (which goes
/// by the words of the screen's commands) and after the door of `/settings` was pressed (`open_settings_by_command`): the two notes, in that order.
fn notes_after_both_doors(cx: &mut TestAppContext, way: ScreenWay) -> Vec<String> {
    let mut events = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-claude".into()) }];
    events.extend(one_turn());
    let (_guard, handle, terminal, view) = slash_window(cx, events);
    view.update(cx, |view, _| {
        view.local = false;
        view.set_screen_way_source(std::rc::Rc::new(move |_| way));
    });
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/settings now", window, cx)).unwrap();
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_settings_by_command(window, cx))).unwrap();
    cx.update(|cx| quiet_notes(&terminal, cx))
}

#[gpui_kit::test]
fn where_the_head_draws_the_button_the_door_of_settings_names_it_as_the_typed_word_does(cx: &mut TestAppContext) {
    let notes = notes_after_both_doors(cx, ScreenWay::Button);
    assert_eq!(notes.len(), 2, "the typed word and the door each say where the command is: {notes:?}");
    assert!(notes[1].ends_with("or use Show Terminal."), "the button: {:?}", notes[1]);
    assert_eq!(notes[0], notes[1], "one word for the way, whichever door the person came by");
}

#[gpui_kit::test]
fn where_the_person_hid_the_button_the_door_of_settings_names_the_key(cx: &mut TestAppContext) {
    let notes = notes_after_both_doors(cx, ScreenWay::Key("\u{2303}\u{2318}T"));
    assert_eq!(notes.len(), 2, "the typed word and the door each say where the command is: {notes:?}");
    assert!(notes[1].ends_with("or use \u{2303}\u{2318}T."), "the key of the switch, not a button that is not there: {:?}", notes[1]);
    assert!(!notes[1].contains("Show Terminal"), "no button: {:?}", notes[1]);
    assert_eq!(notes[0], notes[1], "one word for the way, whichever door the person came by");
}

#[gpui_kit::test]
fn where_the_key_is_gone_as_well_the_door_of_settings_names_the_palettes_line(cx: &mut TestAppContext) {
    let notes = notes_after_both_doors(cx, ScreenWay::Palette);
    assert_eq!(notes.len(), 2, "the typed word and the door each say where the command is: {notes:?}");
    assert!(notes[1].ends_with("or use Switch Claude Code to Terminal, in the palette."), "the palette's line: {:?}", notes[1]);
    assert_eq!(notes[0], notes[1], "one word for the way, whichever door the person came by");
}
