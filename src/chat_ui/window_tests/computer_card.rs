//! The card of the windows that the agent looks at, in a window (his A1105): what a Thread hands it of the conversation as the conversation is told, and what it draws of it. A stand-in session; no
//! agent runs and the screen is never looked at: the pictures are files that a test writes, the ones that a call of computer use would have brought. The model alone is `tests::computer_card`.

use super::live_line::{drawn, hear};
use super::*;
use crate::acp::Detail;
use crate::chat::Event;

const SHOT: &str = "mcp__cursio__screen_screenshot";

/// The address of a real picture in a folder of this test's own, as the engine writes it into the card of a call.
fn picture(name: &str) -> String {
    let path = crate::testkit::scratch::dir("computer-card-window").join(format!("{name}.png"));
    std::fs::write(&path, crate::region::placeholder()).unwrap();
    crate::testkit::file_address(&path)
}

/// A person's message and the turn that begins on it: the Thread is at work, as the card wants it.
fn at_work() -> Vec<Event> {
    vec![Event::User { text: "look at the screen".into(), queued: false, files: Vec::new() }, Event::Started]
}

/// A call of `title` given `args` that has begun and has ended with these lines, a picture of each address told.
fn call(id: &str, title: &str, args: &str, pictures: &[String]) -> Vec<Event> {
    let mut details = vec![Detail::Output("the screen is 640x400".into())];
    details.extend(pictures.iter().map(|address| Detail::Output(format!("![image]({address})"))));
    vec![
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "other".into(), parent: None, agent: None, args: Some(args.into()) },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false },
    ]
}

/// The keys of the frames that the Thread's card holds, the one in front first.
fn frames(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).computer_card.frames().iter().map(|frame| frame.of.key.clone()).collect())
}

#[gpui_kit::test]
fn a_picture_that_a_call_of_computer_use_brings_reaches_the_card_as_the_conversation_is_told(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    drawn(cx, handle, &view, 860.0, 900.0);
    assert!(frames(cx, &view).is_empty(), "no call, no frame");
    // The Thread is told by its terminal, as an agent's news is, and then reads the conversation as it does when the terminal changes (`hear` says `sync`, which the observer of the terminal
    // calls): nothing here hands the card a picture.
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("feed-a")]));
    assert_eq!(frames(cx, &view), ["w:12"], "the picture of a window the call named is a frame");
    let held = cx.update(|cx| view.read(cx).computer_card.frames().first().map(|frame| frame.picture.clone()));
    assert_eq!(held.and_then(|path| path.file_stem().map(|name| name.to_string_lossy().into_owned())).as_deref(), Some("feed-a"), "and it holds the very file that the row of the call shows");
    // A second window is a second frame, in front of the first.
    hear(cx, handle, &terminal, &view, call("b", SHOT, "app: Notes", &[picture("feed-b")]));
    assert_eq!(frames(cx, &view), ["a:notes", "w:12"]);
}

#[gpui_kit::test]
fn a_call_that_brings_no_picture_or_is_no_computer_use_hands_the_card_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", "mcp__cursio__screen_click", "x: 5, y: 6, window: 12", &[]));
    hear(cx, handle, &terminal, &view, call("b", "mcp__cursio__pane_list", "limit: 3", &[picture("feed-other")]));
    hear(cx, handle, &terminal, &view, call("c", SHOT, "window: 12", &["file:///no/such/folder/gone.png".into()]));
    assert!(frames(cx, &view).is_empty(), "a click that printed words, another tool's picture and a picture whose file is not there make no frame: {:?}", frames(cx, &view));
    // The same Thread does take a picture of a window that a call brought, so the three above were left out and not missed.
    hear(cx, handle, &terminal, &view, call("d", SHOT, "window: 15", &[picture("feed-ok")]));
    assert_eq!(frames(cx, &view), ["w:15"]);
}
