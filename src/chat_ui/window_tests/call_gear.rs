//! The gear of the strip of a spoken conversation (`call_gear.rs`) in a window of GPUI's test context: it stands in the strip beside End while a conversation that has begun goes on and nowhere else, it
//! makes neither the strip nor the field taller, a press (or Enter on it) opens its menu over the Thread, a row that acts asks the window for what it says and puts the menu away, Escape puts it away
//! and asks nothing, and in both the unsent draft, its caret and the keyboard are where they were. A list of the menu is gone into by the arrow that points at it and a choice in it is made with the keys
//! alone, and the list of the voices has a field that has the keyboard once the list is gone into and finds the voices by the words that are typed there. The conversation is the window's
//! (`shell/call.rs`, with its own tests): here the Thread is given its model by hand, and no microphone is opened, nothing is said aloud and no agent runs.

use super::composer_axis::drawn_in;
use super::menus_and_slash::drawn_again;
use super::mentions_and_drafts::click_on;
use super::message_time::{Boxes, at, middle};
use super::*;
use crate::call_panel::{CallChoice, CallPanelEvent, Gear, Model, What};
use crate::chat_ui::call_gear::Row;
use crate::chat::Event;
use crate::config::SpeechRate;
use crate::voice::turns::{Agent, Binding, Call, CutIn, End, Mode, Phase, Snapshot};
use std::cell::RefCell;
use std::rc::Rc;

/// What a person has typed and has not sent, and the place of the caret in it.
const DRAFT: &str = "half of a thought that is not for the agent yet";
const BEFORE_CARET: &str = "half of a thought";
const MENU: &str = "chat-call-gear";

fn snapshot(phase: Phase) -> Snapshot {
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
        cut_in: CutIn::Off,
        kept_ways: Default::default(),
        message: None,
        message_caret: 0,
        message_blocked: None,
        last: None,
    }
}

fn model(snapshot: Snapshot) -> Model {
    Model { agent: "Codex".into(), thread: "fix-parser".into(), computer: String::new(), key: "\u{2303}\u{2325}V".into(), toggles: false, what: What::Call { snapshot: Box::new(snapshot) }, elapsed: None }
}

fn gear(can_hear: bool) -> Gear {
    Gear {
        language: "en-US".into(),
        languages: vec![("English".into(), "en-US".into()), ("Russian".into(), "ru-RU".into())],
        voice: String::new(),
        voices: vec![("System".into(), String::new()), ("Samantha".into(), "Samantha".into())],
        speed: SpeechRate::Normal,
        can_hear,
    }
}

fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, shown: Option<Model>, gear: Option<Gear>) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.set_call(shown, cx);
            view.set_call_gear(gear, cx);
        })
    })
    .unwrap();
}

/// What the Thread asks of the window by its strip, in the order of the presses.
fn asked_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<CallPanelEvent>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::Call(event) = event {
                heard.borrow_mut().push(event.clone());
            }
        })
        .detach()
    });
    asked
}

type Opened = (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Vec<CallPanelEvent>>>);

/// A Thread with a conversation in its strip, at this moment of it, that has the gear.
fn with_the_gear(cx: &mut TestAppContext, phase: Phase, can_hear: bool) -> Opened {
    let hello = Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("gear-Codex".into()) };
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![hello]);
    let asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model(snapshot(phase))), Some(gear(can_hear)));
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    (guard, handle, terminal, view, asked)
}

/// The field holds the draft with the caret inside it and has the keyboard, and nothing has been said to the agent yet.
fn with_a_draft(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(DRAFT.to_string(), window, cx);
                input.set_cursor_position(Position::new(0, BEFORE_CARET.len() as u32), window, cx);
                input.focus(window, cx);
            });
            view.empty = false;
        });
    })
    .unwrap();
    forget_told();
}

/// What the field holds, where its caret is, and whether it has the keyboard.
fn field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (String, Position, bool) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        let keyboard = gpui_kit::Focusable::focus_handle(&composer, cx).is_focused(window);
        let state = composer.read(cx);
        (state.value().to_string(), state.cursor_position(), keyboard)
    })
    .unwrap()
}

fn menu_is_open(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    view.read_with(cx, |view, _| view.small_menu.as_ref().is_some_and(|menu| menu.is(MENU)))
}

/// A press of the pointer on the gear, and the frames that draw the menu.
fn open_the_gear(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        click_on(window, cx, "call-settings");
        drawn_again(window, cx)
    })
    .unwrap()
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        drawn_again(window, cx)
    })
    .unwrap()
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap()
}

#[gpui_kit::test]
fn the_gear_stands_in_the_strip_while_a_conversation_that_has_begun_goes_on_and_nowhere_else(cx: &mut TestAppContext) {
    let hello = Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("gear-Codex".into()) };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello]);
    let rest = drawn(cx, handle);
    assert!(!rest.contains_key("call-settings") && !rest.contains_key("chat-call"), "no conversation, no strip, no gear");
    // The conversation is given and the gear is not: no button that has nothing to open.
    show(cx, handle, &view, Some(model(snapshot(Phase::Idle))), None);
    let bare = drawn(cx, handle);
    assert!(bare.contains_key("call-end") && !bare.contains_key("call-settings"), "a strip with nothing to open has no gear");
    show(cx, handle, &view, Some(model(snapshot(Phase::Idle))), Some(gear(true)));
    let open = drawn(cx, handle);
    let (strip, button) = (at(&open, "chat-call"), at(&open, "call-settings"));
    assert!(open.contains_key("call-end"), "End is still there");
    assert!(
        button.0 >= strip.0 && button.0 + button.2 <= strip.0 + strip.2 && button.1 >= strip.1 && button.1 + button.3 <= strip.1 + strip.3,
        "the gear is in the strip, not over it or under it: {button:?} in {strip:?}"
    );
    // A call that is over has none, and neither has a Thread that no longer has the call.
    show(cx, handle, &view, Some(model(snapshot(Phase::Ended(End::Person)))), Some(gear(true)));
    assert!(!drawn(cx, handle).contains_key("call-settings"), "a call that is over is not changed");
    show(cx, handle, &view, None, Some(gear(true)));
    assert!(!drawn(cx, handle).contains_key("call-settings"), "and a Thread that has no call has no gear, whatever it was given");
    // What the strip was given for the gear goes with the call that ends.
    show(cx, handle, &view, Some(model(snapshot(Phase::Idle))), Some(gear(true)));
    assert!(view.read_with(cx, |view, _| view.call_gear().is_some()));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_call(None, cx))).unwrap();
    assert!(view.read_with(cx, |view, _| view.call_gear().is_none()), "it goes with the call");
}

#[gpui_kit::test]
fn the_gear_makes_neither_the_strip_nor_the_field_taller_and_its_menu_moves_neither(cx: &mut TestAppContext) {
    let hello = Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("gear-Codex".into()) };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello]);
    show(cx, handle, &view, Some(model(snapshot(Phase::Idle))), None);
    let before = drawn(cx, handle);
    show(cx, handle, &view, Some(model(snapshot(Phase::Idle))), Some(gear(true)));
    let with = drawn(cx, handle);
    let same = |one: (f32, f32, f32, f32), other: (f32, f32, f32, f32), what: &str| {
        assert!(one.1 == other.1 && one.3 == other.3, "{what}: it stands where it stood and is as tall as it was: {one:?} against {other:?}");
    };
    same(at(&before, "chat-call"), at(&with, "chat-call"), "the strip");
    same(at(&before, "chat-field"), at(&with, "chat-field"), "the field");
    let menu = open_the_gear(cx, handle);
    assert!(menu_is_open(cx, &view), "the press opened the menu");
    let after = drawn_again_in(cx, handle);
    same(at(&with, "chat-call"), at(&after, "chat-call"), "the strip, with the menu over the Thread");
    same(at(&with, "chat-field"), at(&after, "chat-field"), "the field, with the menu over the Thread");
    assert!(menu.keys().any(|name| name.starts_with("chat-call-gear")), "the menu is drawn: {:?}", menu.keys().collect::<Vec<_>>());
}

fn drawn_again_in(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

#[gpui_kit::test]
fn a_press_on_the_gear_opens_its_menu_and_escape_puts_it_away_with_the_draft_the_caret_and_the_keyboard_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, asked) = with_the_gear(cx, Phase::Idle, true);
    with_a_draft(cx, handle, &view);
    let before = field(cx, handle, &view);
    assert_eq!(before.0, DRAFT);
    assert!(before.2, "the keyboard is in the field to begin with");
    open_the_gear(cx, handle);
    assert!(menu_is_open(cx, &view), "the menu is open");
    assert_eq!(field(cx, handle, &view).0, DRAFT, "the draft is what it was while the menu is open");
    press(cx, handle, "escape");
    assert!(!menu_is_open(cx, &view), "Escape put the menu away");
    assert_eq!(field(cx, handle, &view), before, "the draft, the caret and the keyboard are where they were");
    assert!(asked.borrow().is_empty(), "Escape asked the window for nothing: {:?}", asked.borrow());
    assert!(said_so().is_empty(), "nothing went to the agent");
    // The same again: the menu opens as often as it is asked, and goes as often.
    open_the_gear(cx, handle);
    assert!(menu_is_open(cx, &view));
    press(cx, handle, "escape");
    assert_eq!(field(cx, handle, &view), before);
}

#[gpui_kit::test]
fn a_row_that_acts_asks_the_window_once_and_puts_the_menu_away_with_the_draft_the_caret_and_the_keyboard_where_they_were(cx: &mut TestAppContext) {
    for (row, event) in [
        ("chat-call-gear-hear", CallPanelEvent::Choose(CallChoice::Hear)),
        ("chat-call-gear-sound", CallPanelEvent::Choose(CallChoice::SoundSettings)),
        ("chat-call-gear-access", CallPanelEvent::OpenAccess),
    ] {
        let (_guard, handle, _terminal, view, asked) = with_the_gear(cx, Phase::Idle, true);
        with_a_draft(cx, handle, &view);
        let before = field(cx, handle, &view);
        open_the_gear(cx, handle);
        assert!(menu_is_open(cx, &view), "{row}: the menu is open");
        cx.update_window(handle, |_, window, cx| click_on(window, cx, row)).unwrap();
        assert_eq!(*asked.borrow(), [event], "{row}: the window is asked what the row says, once");
        assert!(!menu_is_open(cx, &view), "{row}: the menu is put away");
        assert_eq!(field(cx, handle, &view), before, "{row}: the draft, the caret and the keyboard are where they were");
        assert!(said_so().is_empty(), "{row}: nothing went to the agent");
    }
}

#[gpui_kit::test]
fn a_row_that_cannot_be_pressed_asks_nothing_and_the_menu_is_still_put_away_by_escape(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, asked) = with_the_gear(cx, Phase::Listening, false);
    with_a_draft(cx, handle, &view);
    let before = field(cx, handle, &view);
    open_the_gear(cx, handle);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-call-gear-hear")).unwrap();
    assert!(asked.borrow().is_empty(), "the voice is not heard over words in the making: {:?}", asked.borrow());
    press(cx, handle, "escape");
    assert!(!menu_is_open(cx, &view));
    assert_eq!(field(cx, handle, &view), before, "and the draft and the keyboard are where they were");
}

/// The arrow that goes into a list of the menu that is drawn: the one that points at the list. The menu opens its lists on the side that has the room for them, so in a window with less room than they
/// need to the right of the gear they stand on its left, and the key that goes in is the arrow to the left, as it is in the menus of the system. MENDED: the test pressed the arrow to the right in a window
/// of 900 points, where the lists stand on the left of the menu, and the key went nowhere (a menu that is pressed on the arrow that does not point at its list leaves the keyboard on its own lines).
fn arrow_into(drawn: &Boxes, row: &str) -> &'static str {
    let (menu, row) = (middle(at(drawn, MENU)), middle(at(drawn, row)));
    if row.0 < menu.0 { "left" } else { "right" }
}

/// The first speed of the list of the speeds, chosen with the keys alone in a window of `width` points (the window of the other tests where none is said): the keyboard goes down the lines of the menu to the
/// speed, goes into its list by the arrow that points at it, and Enter takes the first of its rows; the window is asked for it once, the menu goes, and the draft, the caret and the keyboard are where they were.
fn a_speed_by_the_keys(cx: &mut TestAppContext, width: Option<f32>) {
    let (_guard, handle, _terminal, view, asked) = with_the_gear(cx, Phase::Idle, true);
    if let Some(width) = width {
        cx.update_window(handle, |_, window, cx| drawn_in(window, cx, width)).unwrap();
    }
    with_a_draft(cx, handle, &view);
    let before = field(cx, handle, &view);
    open_the_gear(cx, handle);
    // The lines that can be chosen, from the top: the way of listening, the language, the voice and the speed. The list of the speeds opens beside its line, and the first of its rows is lit by the key
    // that enters it.
    for _ in 0..3 {
        press(cx, handle, "down");
    }
    let lit = press(cx, handle, "down");
    let arrow = arrow_into(&lit, "chat-call-gear-speed-slow");
    let names = press(cx, handle, arrow);
    assert!(names.keys().any(|name| name.starts_with("chat-call-gear-speed-")), "the speeds are drawn beside their line: {:?}", names.keys().collect::<Vec<_>>());
    press(cx, handle, "enter");
    assert_eq!(*asked.borrow(), [CallPanelEvent::Choose(CallChoice::Speed(SpeechRate::Slow))], "Enter took the first speed of the list and asked for it, once (the arrow {arrow}, a window of {width:?})");
    assert!(!menu_is_open(cx, &view), "the menu is put away");
    assert_eq!(field(cx, handle, &view), before, "the draft, the caret and the keyboard are where they were");
}

#[gpui_kit::test]
fn a_choice_of_a_list_is_made_with_the_keys_and_asks_the_window_what_it_says_with_the_draft_where_it_was(cx: &mut TestAppContext) {
    a_speed_by_the_keys(cx, None);
}

#[gpui_kit::test]
fn a_choice_of_a_list_is_made_with_the_keys_in_a_window_that_has_the_room_for_its_lists_on_the_right_of_the_menu(cx: &mut TestAppContext) {
    a_speed_by_the_keys(cx, Some(1400.0));
}

/// Whether the keyboard is in the field that searches the voices: the field that the Thread was told of (`model_search`) has it.
fn search_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        view.read(cx).model_search.as_ref().and_then(|field| field.upgrade()).is_some_and(|field| field.read(cx).focus.is_focused(window))
    })
    .unwrap()
}

/// A conversation with the gear and a draft that is not sent, the menu open, and the keys that go into the list of the voices: down to the third line that can be chosen (the way of listening, the language,
/// the voice), and the arrow that points at its list. What it says of the keyboard is what each step of it must leave; `before` is the field as it was.
fn into_the_voices(cx: &mut TestAppContext) -> (Opened, (String, Position, bool)) {
    let opened = with_the_gear(cx, Phase::Idle, true);
    let (handle, view) = (opened.1, opened.3.clone());
    with_a_draft(cx, handle, &view);
    let before = field(cx, handle, &view);
    open_the_gear(cx, handle);
    for _ in 0..2 {
        press(cx, handle, "down");
    }
    let lit = press(cx, handle, "down");
    assert!(lit.contains_key("chat-model-search"), "the voices are drawn beside their line with a field to search them: {:?}", lit.keys().collect::<Vec<_>>());
    assert!(!search_has_the_keyboard(cx, handle, &view), "the keyboard stays on the menu while the line of the voices is only lit");
    let arrow = arrow_into(&lit, "chat-call-gear-voice-system");
    press(cx, handle, arrow);
    drawn_again_in(cx, handle);
    assert!(search_has_the_keyboard(cx, handle, &view), "the arrow into the list of the voices (the arrow {arrow}) gives the keyboard to its field");
    assert_eq!(field(cx, handle, &view).0, before.0, "and the draft is what it was");
    (opened, before)
}

#[gpui_kit::test]
fn the_voices_are_searched_by_the_words_that_are_typed_into_their_field_and_enter_takes_the_first_one_left_with_the_draft_where_it_was(cx: &mut TestAppContext) {
    let ((_guard, handle, _terminal, view, asked), before) = into_the_voices(cx);
    // The words come as an input method delivers them, to what has the keyboard: the field of the voices.
    cx.update_window(handle, |_, window, cx| window.input("sam", cx)).unwrap();
    let found = drawn_again_in(cx, handle);
    assert!(found.contains_key("chat-call-gear-voice-samantha"), "the voice that says the word stands: {:?}", found.keys().collect::<Vec<_>>());
    assert!(!found.contains_key("chat-call-gear-voice-system"), "and the one that does not say it is gone: {:?}", found.keys().collect::<Vec<_>>());
    let draft = field(cx, handle, &view);
    assert_eq!(draft.0, before.0, "the words went into the search of the voices, and not into the draft");
    assert_eq!(draft.1, before.1, "and the caret of the draft did not move");
    press(cx, handle, "enter");
    assert_eq!(*asked.borrow(), [CallPanelEvent::Choose(CallChoice::Voice("Samantha".into()))], "Enter took the first voice that was left and asked for it, once");
    assert!(!menu_is_open(cx, &view), "the menu is put away");
    assert_eq!(field(cx, handle, &view), before, "the draft, the caret and the keyboard are where they were");
}

#[gpui_kit::test]
fn what_a_script_types_goes_to_the_search_of_the_voices_and_escape_puts_the_menu_away_with_nothing_asked(cx: &mut TestAppContext) {
    let ((_guard, handle, _terminal, view, asked), before) = into_the_voices(cx);
    // The `type` step of a script says its words to what has the keyboard (`type_text`), which is the field of the voices now and the draft again once the menu is away.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("sam", window, cx))).unwrap();
    let found = drawn_again_in(cx, handle);
    assert!(
        found.contains_key("chat-call-gear-voice-samantha") && !found.contains_key("chat-call-gear-voice-system"),
        "the words went into the search of the voices: {:?}",
        found.keys().collect::<Vec<_>>()
    );
    assert_eq!(field(cx, handle, &view).0, before.0, "and none of them into the draft");
    press(cx, handle, "escape");
    assert!(!menu_is_open(cx, &view), "Escape put the menu away");
    assert!(asked.borrow().is_empty(), "and chose nothing: {:?}", asked.borrow());
    assert_eq!(field(cx, handle, &view), before, "the draft, the caret and the keyboard are where they were");
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_gear_opens_it_with_enter_and_is_on_the_gear_again_after_a_choice_and_after_escape(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, asked) = with_the_gear(cx, Phase::Idle, true);
    with_a_draft(cx, handle, &view);
    let before = field(cx, handle, &view);
    let to_the_gear = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 900.0);
            let thread = view.read(cx).focus.clone();
            window.focus(&thread, cx);
            window.render_frame(cx);
            for _ in 0..60 {
                if crate::controls::stop_here(window).as_deref() == Some("call-settings") {
                    break;
                }
                window.press("tab", cx);
                window.render_frame(cx);
            }
            crate::controls::stop_here(window)
        })
        .unwrap()
    };
    assert_eq!(to_the_gear(cx).as_deref(), Some("call-settings"), "Tab reaches the gear");
    press(cx, handle, "enter");
    assert!(menu_is_open(cx, &view), "Enter on the gear opens its menu");
    press(cx, handle, "escape");
    assert!(!menu_is_open(cx, &view));
    let here = cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap();
    assert_eq!(here.as_deref(), Some("call-settings"), "the keyboard is on the gear again, where it was");
    assert_eq!(field(cx, handle, &view).0, before.0, "and what was typed is what it was");
    assert!(asked.borrow().is_empty());
    // A row pressed by a key puts the keyboard back on the gear as well.
    press(cx, handle, "enter");
    assert!(menu_is_open(cx, &view));
    for _ in 0..5 {
        press(cx, handle, "down");
    }
    press(cx, handle, "enter");
    assert_eq!(asked.borrow().len(), 1, "one row was pressed: {:?}", asked.borrow());
    assert!(!menu_is_open(cx, &view));
    let here = cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap();
    assert_eq!(here.as_deref(), Some("call-settings"), "after a choice the keyboard is on the gear too");
}

#[gpui_kit::test]
fn the_menu_is_made_of_what_the_call_is_when_it_opens(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _asked) = with_the_gear(cx, Phase::Idle, true);
    let rows = view.read_with(cx, |view, _| view.call_gear_rows()).expect("a menu to plan");
    assert!(rows.iter().any(|row| matches!(row, Row::List { name: "mode", choices, .. } if choices.iter().all(|choice| choice.enabled))));
    show(cx, handle, &view, Some(model(snapshot(Phase::Speaking))), Some(gear(true)));
    let rows = view.read_with(cx, |view, _| view.call_gear_rows()).expect("a menu to plan");
    assert!(
        rows.iter().any(|row| matches!(row, Row::List { name: "mode", choices, .. } if choices.iter().all(|choice| !choice.enabled))),
        "while a reply is read the way of listening waits"
    );
}

#[gpui_kit::test]
fn the_transcript_of_the_conversation_stands_between_the_gear_and_the_end_and_a_press_on_it_opens_it_under_the_head_and_asks_nothing_and_leaves_the_draft_the_caret_and_the_keyboard_where_they_were(
    cx: &mut TestAppContext,
) {
    let (_guard, handle, _terminal, view, asked) = with_the_gear(cx, Phase::Idle, true);
    with_a_draft(cx, handle, &view);
    let before = field(cx, handle, &view);
    let open = drawn(cx, handle);
    for name in ["call-main", "call-settings", "call-text", "call-end"] {
        assert!(open.contains_key(name), "{name} is drawn: {:?}", open.keys().collect::<Vec<_>>());
    }
    assert!(!open.contains_key("call-pause") && !open.contains_key("chat-call-empty"), "the strip is one row at rest, with the four pictures and no transcript");
    let (gear, text, end) = (at(&open, "call-settings"), at(&open, "call-text"), at(&open, "call-end"));
    assert!(gear.0 < text.0 && text.0 < end.0, "the transcript stands between the gear and the end: {gear:?} {text:?} {end:?}");
    // MENDED TO THE NEW FACT: the picture of lines took the Thread to the call's first row; it opens the transcript under the head now (one quiet line where nothing has been said), and a second press
    // shuts it. The press asks the window nothing and the draft, the caret and the keyboard stay, as they did.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "call-text")).unwrap();
    assert!(asked.borrow().is_empty(), "the transcript opens in the strip and asks the window nothing: {:?}", asked.borrow());
    assert_eq!(field(cx, handle, &view), before, "the draft, the caret and the keyboard are where they were");
    assert!(drawn(cx, handle).contains_key("chat-call-empty"), "the transcript is open and says that nothing was said");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "call-text")).unwrap();
    assert!(!drawn(cx, handle).contains_key("chat-call-empty"), "a second press shuts it");
    assert_eq!(field(cx, handle, &view), before, "and the field is still as it was");
    show(cx, handle, &view, None, None);
    assert!(!drawn(cx, handle).contains_key("call-text"), "no conversation, no transcript of it");
}
