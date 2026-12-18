//! The microphone on the strip over a shared screen while a conversation has the microphone (`shell/strip_voice.rs`): the press is told so on the pill, the strip is not lit, no dictation begins
//! beside the conversation, and nothing of the conversation changes, whatever the press asks of it afterwards.

use super::*;
use crate::screen::attended::thread_name;
use crate::screen::attended_host::bridge::{Desktop, Ending, Press, Stage};
use crate::screen::attended_ui as share;
use crate::shell::strip_voice::Ask;
use std::sync::Arc;

#[gpui_kit::test]
fn a_press_of_the_strips_microphone_does_not_take_the_microphone_from_a_conversation_and_leaves_it_as_it_was(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    let thread = s.o.shell.read_with(cx, |shell, cx| thread_name(shell.local().read(cx).voice_chat_to_stop(PANE).expect("a Thread").entity_id().as_u64()));
    crate::testkit::screen::attended_ui::reset();
    share::with(|strip| {
        let recipient = share::Recipient { agent: "Claude".to_string(), computer: None };
        let window = share::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() };
        strip.choose(&thread, recipient, window, share::Asked::Person).expect("a window may be chosen");
        strip.intend(share::Intent::Share).expect("the share asks");
        strip.apply(share::Event::Granted { frame: None });
    });
    let seat = s.seat_is(cx);

    let press = Press::new(&thread, Arc::new(Desktop));
    let begun = press.clone();
    ask(cx, &s.o, move |shell, window, cx| shell.strip_voice(Ask::Begin(begun), window, cx));
    assert_eq!(press.stage(), Stage::Over, "the press is over: it began nothing");
    assert!(!share::with(|strip| strip.live().is_some_and(|live| live.listening)), "and the strip is not lit");
    assert!(s.o.shell.read_with(cx, |shell, _| !shell.voice.has_the_microphone() && !shell.voice.listening()), "dictation was not begun beside the conversation");
    assert!(s.mic.borrow().opened.is_empty(), "no microphone was opened");
    assert_eq!(s.o.shell.read_with(cx, |shell, _| shell.voice.describe()).as_deref(), Some("notice: A call has the microphone. Use its button, or end it"));

    // The end that the share's Stop asks for a press that began nothing ends nothing.
    ask(cx, &s.o, move |shell, window, cx| shell.strip_voice(Ask::End(press, Ending::Cancel), window, cx));
    assert!(s.o.shell.read_with(cx, |shell, _| shell.call_snapshot().is_some()), "the conversation goes on");
    assert_eq!((s.phase(cx), s.seat_is(cx)), (Phase::Idle, seat), "and is where it was");
}
