//! The field of the message that a spoken conversation puts together (`call_field.rs`), in a window of GPUI's test context: it stands under the head of the strip while the conversation holds a
//! message and goes with it, what the person does in it is told to the conversation at once and never twice, what the conversation puts into the message is written into it, the keyboard goes
//! into it on Edit and out of it with Escape, a composition of an input method is told as one, and the Thread's own field, its caret and its files are never touched by any of it. No microphone
//! is opened and no agent runs: the conversation is the window's (`shell/call.rs`, with its own tests) and here the Thread is given its model by hand.

use super::composer_axis::drawn_in;
use super::draft_stash::{field, in_the_field, key, thread_of, write};
use super::menus_and_slash::names_with;
use super::*;
use crate::call_panel::{CallPanelEvent, Model, What};
use crate::chat::{Event, Input};
use crate::voice::turns::{Agent, Binding, Call, Mode, Phase, Snapshot};
use std::cell::RefCell;
use std::rc::Rc;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "call-")))
}

/// Words that no byte count can fake: two letters that are two bytes, a word of Cyrillic, a picture that is four, and a break in the middle.
const ODD: &str = "na\u{ef}ve \u{43c}\u{44b}\u{441}\u{43b}\u{44c} \u{1f642}\nend  ";

fn snapshot(phase: Phase, message: Option<&str>) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase,
        mode: Mode::PushToTalk,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None,
        kept: None,
        ask_waits: false,
        reply_held: false,
        message: message.map(str::to_string),
        cut_in: crate::voice::turns::CutIn::Off,
        kept_ways: Default::default(),
        message_caret: message.map_or(0, str::len),
        message_blocked: None,
        last: None,
    }
}

fn model(snapshot: Snapshot) -> Model {
    Model { agent: "Codex".into(), thread: "fix-parser".into(), computer: String::new(), key: "\u{2303}\u{2325}V".into(), toggles: false, what: What::Call { snapshot: Box::new(snapshot) }, elapsed: None }
}

/// The Thread is given what the conversation says of itself, and a frame is drawn, which is where the field follows it.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, shown: Option<Model>) -> Boxes {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_call(shown, cx))).unwrap();
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    cx.run_until_parked();
    drawn
}

/// What the Thread asks of the window by its strip and its field, in order, with what the window does with the words of the field: the conversation holds them and gives the Thread the message as
/// it now stands, at once (`shell/call.rs`), so that a frame that is drawn after a stroke finds the message with the stroke in it.
fn asked_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<CallPanelEvent>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let heard = asked.clone();
    let mirror = view.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, cx| {
            if let ChatEvent::Call(event) = event {
                heard.borrow_mut().push(event.clone());
                if let CallPanelEvent::Edited { text, caret, .. } = event {
                    let mut now = snapshot(Phase::Editing, Some(text));
                    now.message_caret = *caret;
                    mirror.update(cx, |view, cx| view.set_call(Some(model(now)), cx));
                }
            }
        })
        .detach()
    });
    asked
}

fn call_field(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).call_field_text(cx))
}

/// The person writes in the field of the message as a stroke or a paste does: where the caret is.
fn write_in_call_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &'static str) {
    cx.update_window(handle, |_, window, cx| {
        let state = view.read(cx).call_field_state().expect("the field of the message is there");
        state.update(cx, |input, cx| input.replace(text, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

fn keyboard_in_call_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).call_field_has_the_keyboard(window, cx)).unwrap()
}

fn keyboard_in_the_composer(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).unwrap()
}

fn focus_call_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let state = view.read(cx).call_field_state().expect("the field of the message is there");
        state.update(cx, |input, cx| input.focus(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_field_stands_while_the_conversation_holds_a_message_and_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    let rest = show(cx, handle, &view, Some(model(snapshot(Phase::Idle, None))));
    assert!(!rest.contains_key("call-field"), "no field where nothing is put together: {:?}", names_with(&rest, "call-"));
    let asked = asked_of(cx, &view);
    let open = show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("fix /tmp/a.rs")))));
    assert!(open.contains_key("call-field"), "{:?}", names_with(&open, "call-"));
    assert_eq!(call_field(cx, &view).as_deref(), Some("fix /tmp/a.rs"), "the words of the message are in it");
    assert!(asked.borrow().is_empty(), "what the conversation put there is not told back to it: {:?}", asked.borrow());
    let gone = show(cx, handle, &view, Some(model(snapshot(Phase::Idle, None))));
    assert!(!gone.contains_key("call-field"), "{:?}", names_with(&gone, "call-"));
    assert_eq!(call_field(cx, &view), None, "the field went with the message");
}

#[gpui_kit::test]
fn the_field_is_drawn_inside_the_strip_at_every_width(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    let long = "fix the failing test in /Users/me/app/src/lib.rs and the one that follows it, then run the whole suite once more and tell me what is left";
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some(long)))));
    for width in [900.0, 520.0, 360.0] {
        let found = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, width)).unwrap();
        let (strip, field) = (at(&found, "chat-call"), at(&found, "call-field"));
        assert!(field.0 >= strip.0 - 0.5 && field.0 + field.2 <= strip.0 + strip.2 + 0.5, "{width}: the field is inside the strip's width: {strip:?} {field:?}");
        assert!(field.1 >= strip.1 - 0.5 && field.1 + field.3 <= strip.1 + strip.3 + 0.5, "{width}: and inside its height: {strip:?} {field:?}");
        assert!(found.contains_key("call-send") && found.contains_key("call-discard") && found.contains_key("call-end"), "{width}: the ways are all there: {:?}", names_with(&found, "call-"));
    }
}

#[gpui_kit::test]
fn what_is_written_in_the_field_is_told_once_where_it_ends_and_what_the_conversation_adds_is_written_in(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    let asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("fix /tmp/a.rs")))));
    focus_call_field(cx, handle, &view);
    write_in_call_field(cx, handle, &view, " and more");
    let told = asked.borrow().clone();
    assert_eq!(told.len(), 1, "one stroke is told once: {told:?}");
    assert!(matches!(&told[0], CallPanelEvent::Edited { text, caret, composing: false } if text == "fix /tmp/a.rs and more" && *caret == text.len()), "{told:?}");
    // The last words of a talk come into the message: they are in the field, with the caret where the conversation says, and nothing is told back.
    let merged = "fix /tmp/a.rs and more, then run it";
    let mut speaking = snapshot(Phase::Editing, Some(merged));
    speaking.message_caret = merged.len();
    show(cx, handle, &view, Some(model(speaking)));
    assert_eq!(call_field(cx, &view).as_deref(), Some(merged));
    assert_eq!(asked.borrow().len(), 1, "what was written into the field is not told again: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn return_asks_to_send_once_and_tells_what_the_field_holds_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    let asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("check the logs")))));
    focus_call_field(cx, handle, &view);
    write_in_call_field(cx, handle, &view, " now");
    asked.borrow_mut().clear();
    key(cx, handle, "enter");
    let told = asked.borrow().clone();
    assert!(matches!(told.as_slice(), [CallPanelEvent::Send]), "what the field holds was told already, and Return asks to send: {told:?}");
    assert_eq!(call_field(cx, &view).as_deref(), Some("check the logs now"), "Return begins no line of the message");
    assert!(keyboard_in_call_field(cx, handle, &view), "the keyboard stays until the conversation has answered");
}

#[gpui_kit::test]
fn shift_and_return_begin_a_line_of_the_message_and_ask_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    let asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("error:")))));
    focus_call_field(cx, handle, &view);
    key(cx, handle, "shift-enter");
    write_in_call_field(cx, handle, &view, "  expected a value");
    assert_eq!(call_field(cx, &view).as_deref(), Some("error:\n  expected a value"), "a multi-line error is one message, its lines as they were");
    assert!(asked.borrow().iter().all(|event| !matches!(event, CallPanelEvent::Send)), "{:?}", asked.borrow());
}

#[gpui_kit::test]
fn a_composition_of_an_input_method_is_told_as_one_and_its_end_as_the_end_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    let asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("see ")))));
    focus_call_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        let state = view.read(cx).call_field_state().expect("the field of the message is there");
        state.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, "\u{4f60}", None, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(matches!(asked.borrow().last(), Some(CallPanelEvent::Edited { composing: true, .. })), "{:?}", asked.borrow());
    cx.update_window(handle, |_, window, cx| {
        let state = view.read(cx).call_field_state().expect("the field of the message is there");
        state.update(cx, |input, cx| input.unmark_text(window, cx));
    })
    .unwrap();
    // Letters that are let go of say nothing of it: the field is read again with the next frame (`call_field_follow`), and where the cursor blinks, with the next blink.
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(matches!(asked.borrow().last(), Some(CallPanelEvent::Edited { text, composing: false, .. }) if text.ends_with('\u{4f60}')), "{:?}", asked.borrow());
}

#[gpui_kit::test]
fn the_press_on_edit_brings_the_keyboard_into_the_field_and_escape_takes_it_back_to_the_thread_without_stopping_the_agent(cx: &mut TestAppContext) {
    let events = vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s-call".into()) },
        Event::Started,
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ];
    let (_guard, handle, _terminal, view) = thread_of(cx, events, true);
    forget_told();
    let _asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(Phase::Pending, None))));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.call_pressed(CallPanelEvent::Edit, window, cx))).unwrap();
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("")))));
    assert!(keyboard_in_call_field(cx, handle, &view), "the press asked for the keyboard, and it is in the field");
    write_in_call_field(cx, handle, &view, "words");
    key(cx, handle, "escape");
    assert!(keyboard_in_the_composer(cx, handle, &view), "Escape leaves the field for the Thread's own");
    assert_eq!(call_field(cx, &view).as_deref(), Some("words"), "and the message stays as it is");
    assert!(said_so().iter().all(|input| !matches!(input, Input::Cancel)), "Escape here is not the stop of the agent: {:?}", said_so());
}

#[gpui_kit::test]
fn words_typed_by_a_script_go_to_the_field_that_has_the_keyboard_and_to_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    let _asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("see")))));
    focus_call_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(" /tmp/a.rs", window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(call_field(cx, &view).as_deref(), Some("see /tmp/a.rs"));
    assert_eq!(field(cx, &view), "", "the Thread's field has none of it");
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).focus.clone();
        window.focus(&composer, cx);
        view.update(cx, |view, cx| view.type_text("for the Thread", window, cx))
    })
    .unwrap();
    assert_eq!(field(cx, &view), "for the Thread", "with the keyboard there, they are the Thread's");
    assert_eq!(call_field(cx, &view).as_deref(), Some("see /tmp/a.rs"));
}

#[gpui_kit::test]
fn the_thread_s_own_draft_and_files_are_the_same_bytes_after_a_message_was_written_pasted_and_sent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    write(cx, handle, &view, ODD);
    let dir = crate::testkit::scratch::dir("call-message-files");
    let files: Vec<PathBuf> = ["one.txt", "two.txt"]
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, name).unwrap();
            path
        })
        .collect();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&files, cx))).unwrap();
    let draft = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let view = view.read(cx);
            (view.draft(cx), view.attached(), view.composer.read(cx).selected_range())
        })
    };
    let before = draft(cx);
    assert_eq!(before.0, ODD);
    assert_eq!(before.1.len(), 2, "two files wait with the draft");
    let _asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("see")))));
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("Traceback (most recent call last):\n  File \"a.py\", line 3\n    boom()\n".to_string())));
    focus_call_field(cx, handle, &view);
    key(cx, handle, "secondary-v");
    write_in_call_field(cx, handle, &view, " too");
    key(cx, handle, "enter");
    key(cx, handle, "escape");
    show(cx, handle, &view, None);
    assert_eq!(draft(cx), before, "the draft, its caret and its files are the same bytes: nothing of the message went into them");
    assert!(said_so().iter().all(|input| !matches!(input, Input::Say { .. })), "and the window sent nothing of its own: {:?}", said_so());
}

#[gpui_kit::test]
fn a_paste_of_files_is_their_paths_in_the_words_and_hidden_characters_stay_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    let _asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("open")))));
    focus_call_field(cx, handle, &view);
    let copied = ClipboardItem { entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(vec![PathBuf::from("/Users/me/my app/lib.rs"), PathBuf::from("/tmp/b.rs")].into()))] };
    cx.update(|cx| cx.write_to_clipboard(copied));
    key(cx, handle, "secondary-v");
    assert_eq!(call_field(cx, &view).as_deref(), Some("open\"/Users/me/my app/lib.rs\" /tmp/b.rs"), "the paths, as a paste of them is in the Thread's field");
    assert!(cx.update(|cx| view.read(cx).attached()).is_empty(), "no file was attached to anything");
    let hidden = "x\u{e0041}\u{e0042}y";
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(hidden.to_string())));
    key(cx, handle, "secondary-v");
    let text = call_field(cx, &view).expect("the field is there");
    assert!(text.ends_with("xy") && !text.contains('\u{e0041}'), "words that carry characters that nobody sees go in without them: {text:?}");
}

#[gpui_kit::test]
fn a_message_of_a_conversation_that_stands_still_is_shown_and_takes_no_change(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    show(cx, handle, &view, Some(model(snapshot(Phase::Editing, Some("fix the parser")))));
    let mut paused = snapshot(Phase::Editing, Some("fix the parser"));
    paused.phase = Phase::Paused(crate::voice::turns::Pause::Target);
    show(cx, handle, &view, Some(model(paused)));
    assert_eq!(call_field(cx, &view).as_deref(), Some("fix the parser"), "the words are still shown");
    let asked = asked_of(cx, &view);
    focus_call_field(cx, handle, &view);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("!!".to_string())));
    key(cx, handle, "secondary-v");
    key(cx, handle, "a");
    assert_eq!(call_field(cx, &view).as_deref(), Some("fix the parser"), "it takes no change from the keys or from a paste");
    assert!(asked.borrow().iter().all(|event| !matches!(event, CallPanelEvent::Edited { .. })), "{:?}", asked.borrow());
}
