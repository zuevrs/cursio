//! What a person types into a Thread's field is in the draft and is drawn, after each state that a Thread goes through (his A998e, 2026-11-18: in a Thread that
//! stood open «ничего не появляется» when he typed, and no way to it was known). Each cell opens a Thread over a stand-in agent (no agent runs: what the program says
//! is told by hand), brings it to the state, and types as a hand does: every letter is a key of the window's own input path (`Window::input`: one key and one frame for
//! each letter), with the app's own keys bound, and nothing is put into the field by the test. A letter is TYPED when the draft holds it, and DRAWN when the frame after it
//! has the field's box inside the window and the caret laid out in a new place (the line was laid out again with the letters); the field must also take the keyboard
//! and not be disabled. A cell that fails is a finding; a cell that passes stays as the pin of its state.
//!
//! What these cells do not see is the window's own part: the pane menu, a Thread that goes to its Terminal and back through the panes of a real tab, a window that is not
//! in front and a Thread of another computer. The tab here is a stand-in (`Tab`): the Threads, and a Terminal's place that takes the keyboard and keeps the letters.

use super::effort_card::{FIVE, settings_with};
use super::omp_field_stays::{Begins, hello as omp_hello, omp_window};
use super::silent_start::{drawn, starting};
use super::*;
use crate::chat::How;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use crate::chat_ui::live_line::START_AFTER;
use crate::config::ThreadBackground;
use crate::running::{Left, StopState};
use crate::theme::{FAINT_LEAST, contrast, schemes};
use std::rc::Rc;
use std::time::Duration;

/// How readable what is typed must be on the ground of the field: the least that the faintest words of a look hold to.
const READABLE: f32 = FAINT_LEAST;

/// Time goes by on the executor's clock and on the window's own (its animations are pinned and move with it), and what was waiting for it runs.
fn pass(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    widgets::advance_clock(by);
    cx.run_until_parked();
}

/// The program of the pane says these things, and the Thread is told that it did.
fn hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: Vec<Event>) {
    terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

fn up(who: &str, session: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }
}

fn starting_up(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }
}

/// What a person sees of the field after a frame.
#[derive(Debug, Clone)]
struct Look {
    /// What the draft holds.
    draft: String,
    /// Whether the keyboard is in the field.
    keyboard: bool,
    /// Whether the field refuses what a person types.
    disabled: bool,
    /// The box that the field is drawn in (`chat-input`): none where it is not drawn.
    field: Option<(f32, f32, f32, f32)>,
    /// Where the caret was laid out, in points.
    caret: Option<(f32, f32)>,
    /// The size of the window.
    window: (f32, f32),
}

fn look(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> Look {
    let boxes = drawn_again(window, cx);
    let composer = view.read(cx).composer.clone();
    let field = composer.read(cx);
    let size = window.viewport_size();
    Look {
        draft: field.value().to_string(),
        keyboard: view.read(cx).focus.is_focused(window),
        // The field of a Thread is never read-only, so what is not editable is what is shut (`disabled`).
        disabled: !field.is_editable(),
        field: boxes.get("chat-input").copied(),
        caret: field.cursor_layout().map(|(caret, _)| (f32::from(caret.origin.x), f32::from(caret.origin.y))),
        window: (f32::from(size.width), f32::from(size.height)),
    }
}

/// `text` was typed after `before` was looked at: the letters are in the draft, the keyboard is still in the field, the field is drawn inside the window, and the caret
/// stands where the longer line puts it.
fn assert_typed(when: &str, text: &str, before: &Look, after: &Look) {
    assert!(!after.disabled, "{when}: the field refuses what is typed: {after:?}");
    assert_eq!(after.draft, format!("{}{text}", before.draft), "{when}: the letters are in the draft (before {before:?}, after {after:?})");
    assert!(after.keyboard, "{when}: the keyboard is in the field after the letters: {after:?}");
    let field = after.field.unwrap_or_else(|| panic!("{when}: the field is drawn: {after:?}"));
    assert!(field.2 > 40.0 && field.3 > 10.0, "{when}: the field has a size: {field:?}");
    assert!(
        field.0 >= -0.5 && field.1 >= -0.5 && field.0 + field.2 <= after.window.0 + 0.5 && field.1 + field.3 <= after.window.1 + 0.5,
        "{when}: the field is inside the window of {:?}: {field:?}",
        after.window
    );
    let now = after.caret.unwrap_or_else(|| panic!("{when}: the caret is laid out: {after:?}"));
    assert!(before.caret != Some(now), "{when}: the line is laid out again with the letters, and the caret stays at {now:?}");
}

/// A hand types `text` into the window of `view`, the window is looked at before and after, and what it looks like after is what is returned.
fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str, when: &str) -> Look {
    let before = cx.update_window(handle, |_, window, cx| look(view, window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| window.input(text, cx)).unwrap();
    cx.run_until_parked();
    let after = cx.update_window(handle, |_, window, cx| look(view, window, cx)).unwrap();
    assert_typed(when, text, &before, &after);
    after
}

/// The window gives the keyboard to the field of a Thread, as it does for the pane that is made the one in use (`Workspace::focus_pane`), and is drawn once.
fn give_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let _ = drawn(window, cx);
    })
    .unwrap();
}

/// The app's own keys are bound, and the keyboard is in the field.
fn keyboard_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update(crate::app::bind_keys);
    give_the_keyboard(cx, handle, view);
}

/// A Thread of an agent that is up, in a window of the app's own keys, with the keyboard in the field.
fn open_thread(cx: &mut TestAppContext, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    keyboard_in_the_field(cx, handle, &view);
    (guard, handle, terminal, view)
}

/// A press and a let-go of the left button at a point of the window, by the real input path.
fn click_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
    let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
    window.render_frame(cx);
}

// ---- a Thread that has just begun, and one that starts slowly -----------------------------------------------------------------------

#[gpui_kit::test]
fn a_fresh_thread_takes_letters_in_its_first_frame_and_a_tenth_of_a_second_later(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = open_thread(cx, Vec::new());
    type_into(cx, handle, &view, "abc", "a fresh Thread, 0 ms");
    pass(cx, Duration::from_millis(100));
    type_into(cx, handle, &view, "def", "a fresh Thread, 100 ms");
    pass(cx, Duration::from_secs(2));
    type_into(cx, handle, &view, "ghi", "a fresh Thread, 2 s");
}

#[gpui_kit::test]
fn a_click_into_the_field_of_a_fresh_thread_gives_it_the_keyboard_and_the_letters(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx);
        click_on(window, cx, "chat-input");
        assert!(view.read(cx).focus.is_focused(window), "the click gave the field the keyboard");
    })
    .unwrap();
    type_into(cx, handle, &view, "abc", "a click into the field of a fresh Thread");
}

#[gpui_kit::test]
fn a_click_into_the_field_in_a_window_that_is_in_front_gives_it_a_caret_that_is_laid_out_and_the_keyboard(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx);
        click_on(window, cx, "chat-input");
        assert!(window.is_window_active(), "the window is the one in front");
        let seen = look(&view, window, cx);
        // The caret is painted when the field has the keyboard, takes letters, and the window is in front (the kit's `show_cursor`); each is read here.
        assert!(seen.keyboard && !seen.disabled && seen.caret.is_some(), "the field has the keyboard, takes letters and has laid its caret out: {seen:?}");
    })
    .unwrap();
    let after = type_into(cx, handle, &view, "abc", "a click into the field, window in front");
    assert!(after.caret.is_some());
    pass(cx, Duration::from_secs(1));
    type_into(cx, handle, &view, "def", "a second after the click, window in front");
}

#[gpui_kit::test]
fn a_thread_whose_agent_answers_after_eight_seconds_takes_letters_from_the_first_frame_through_the_wait_and_after_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = starting(cx, "omp");
    keyboard_in_the_field(cx, handle, &view);
    type_into(cx, handle, &view, "a", "a start, 0 ms");
    pass(cx, Duration::from_millis(100));
    type_into(cx, handle, &view, "b", "a start, 100 ms");
    pass(cx, START_AFTER);
    type_into(cx, handle, &view, "c", "a start, the line of the wait has come");
    pass(cx, Duration::from_secs(6));
    type_into(cx, handle, &view, "d", "a start, 6 s");
    // The stand-in answers `initialize` at 8 s: the agent is up.
    pass(cx, Duration::from_secs(2));
    hears(cx, &terminal, &view, vec![up("omp", "s1")]);
    let after = type_into(cx, handle, &view, "e", "a start that ended after 8 s");
    assert_eq!(after.draft, "abcde", "what was typed in the wait is there, and what is typed after it is added");
    pass(cx, Duration::from_millis(50));
    type_into(cx, handle, &view, "f", "50 ms after the end of the start");
}

#[gpui_kit::test]
fn a_thread_whose_agent_never_answers_takes_letters_for_as_long_as_it_waits(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = starting(cx, "omp");
    keyboard_in_the_field(cx, handle, &view);
    for (at, letter) in [(1u64, "a"), (20, "b"), (60, "c"), (180, "d"), (600, "e")] {
        let mut left = at;
        // Time goes by in steps, so that what is due on the way runs in its order.
        while left > 0 {
            let step = left.min(30);
            pass(cx, Duration::from_secs(step));
            left -= step;
        }
        type_into(cx, handle, &view, letter, &format!("a start that is never answered, {at} s after the last letter"));
    }
}

#[gpui_kit::test]
fn a_slow_first_start_of_omp_followed_by_notes_of_a_model_and_a_thinking_change_takes_letters_before_during_and_after_the_glide(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, omp_hello(false, None)]);
    keyboard_in_the_field(cx, handle, &view);
    type_into(cx, handle, &view, "a", "omp, 0 ms of a start");
    // Twelve seconds to the composer, as the start of a Thread of his took.
    pass(cx, Duration::from_millis(12_200));
    hears(cx, &terminal, &view, vec![omp_hello(true, Some("01a1ee39"))]);
    type_into(cx, handle, &view, "b", "omp, the agent is up after 12.2 s");
    // The window's own notes of a change of thinking and of model stand before everything the Thread has (`after 0`).
    hears(
        cx,
        &terminal,
        &view,
        vec![Event::Note { text: "Thinking set to Xhigh.".into(), bad: false }, Event::Note { text: "Model set to GLM-5.3 (z.ai).".into(), bad: false }],
    );
    type_into(cx, handle, &view, "c", "omp, the notes have come and the field has not moved yet");
    pass(cx, Duration::from_millis(120));
    type_into(cx, handle, &view, "d", "omp, in the middle of the glide of the field");
    pass(cx, Duration::from_secs(3));
    type_into(cx, handle, &view, "e", "omp, after the glide");
    pass(cx, Duration::from_secs(60));
    let after = type_into(cx, handle, &view, "f", "omp, a minute after");
    assert_eq!(after.draft, "abcdef");
}

#[gpui_kit::test]
fn a_thread_that_stood_for_hours_with_a_live_agent_and_no_message_takes_letters(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = open_thread(cx, Vec::new());
    for (minutes, letter) in [(1u64, "a"), (60, "b"), (180, "c")] {
        let mut left = minutes;
        // Three minutes at a time: what the Thread does by the clock (a rest, a timer) runs in its order and none is skipped.
        while left > 0 {
            let step = left.min(3);
            pass(cx, Duration::from_secs(step * 60));
            left -= step;
        }
        type_into(cx, handle, &view, letter, &format!("a Thread with no message, {minutes} minutes after the last letter"));
    }
}

/// While the first message waits for a worktree the field takes no words (`isolation_busy`): that is the rule, and what a hand sees of it is pinned here. Where the pane has the room a
/// line says why, with its Cancel; the field takes words again as soon as the window says that the worktree is made.
#[gpui_kit::test]
fn the_field_of_a_thread_whose_first_message_waits_for_a_worktree_says_why_it_takes_no_words_and_takes_them_when_it_is_made(cx: &mut TestAppContext) {
    use super::isolation_chip::{a_project, making, thread_with};
    let (_guard, handle, _terminal, view, said) = thread_with(cx, Some(making("Making the worktree", false)));
    keyboard_in_the_field(cx, handle, &view);
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx)).unwrap();
    assert!(
        boxes.contains_key("chat-isolation-making") && boxes.contains_key("chat-isolation-cancel"),
        "a pane with the room says why the field is shut, with its Cancel: {:?}",
        names_with(&boxes, "chat-")
    );
    cx.update_window(handle, |_, window, cx| window.input("zz", cx)).unwrap();
    assert_eq!(draft_of(cx, &view), "", "the shut field takes no letters");
    // The window says that the worktree is made.
    *said.borrow_mut() = Some(a_project(true));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let after = type_into(cx, handle, &view, "abc", "the worktree is made");
    assert_eq!(after.draft, "abc");
}

// ---- what is opened over the field and put away ---------------------------------------------------------------------------------------

/// How what is open over the field is put away.
#[derive(Clone, Copy, Debug)]
enum Away {
    /// Escape, one press at a time while the thing is still drawn.
    Escape,
    /// A press on the words of the Thread, far from the field and from what is open.
    Click,
}

/// Puts away what is open over the field, which is drawn under the names `open`, as a hand does, and says that it is gone. What a press sets going (a menu's `DismissEvent`, which the Thread hears
/// when the update that sent it has ended, and the card that is shut after the press has done what it was for) is let to run before the next look: the window takes its next turn,
/// `run_until_parked` outside the closure, as every other test of a press that shuts something does it (`foot_ask_opens`).
fn put_away(cx: &mut TestAppContext, handle: AnyWindowHandle, how: Away, open: &[&str]) {
    let looked = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    match how {
        Away::Escape => {
            for _ in 0..4 {
                let boxes = looked(cx);
                if !open.iter().any(|name| boxes.contains_key(*name)) {
                    break;
                }
                cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
                cx.run_until_parked();
            }
        }
        Away::Click => {
            // On the Thread's own list, away from the field and from what is open.
            let list = looked(cx)["chat-transcript"];
            cx.update_window(handle, |_, window, cx| click_at(window, cx, list.0 + 20.0, list.1 + 12.0)).unwrap();
            cx.run_until_parked();
        }
    }
    let boxes = looked(cx);
    for name in open {
        assert!(!boxes.contains_key(*name), "{how:?}: {name} is put away: {:?}", names_with(&boxes, "chat-"));
    }
}

/// The first menu of the model's chip, open over a Thread of Claude, with three models and five levels of effort.
fn open_model_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) {
    let items = settings_with(&FIVE, "medium");
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&[up("Claude", "s1"), Event::Settings { items: items.clone() }], cx));
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(&items, "model")), cx);
        window.render_frame(cx);
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-model-menu") && boxes.contains_key("chat-effort-card"), "the first menu is open: {:?}", names_with(&boxes, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_the_menu_of_the_model_is_shut_by_escape_and_by_a_click_outside(cx: &mut TestAppContext) {
    for how in [Away::Escape, Away::Click] {
        let (_guard, handle, terminal, view) = open_thread(cx, Vec::new());
        type_into(cx, handle, &view, "one", &format!("{how:?}: before the menu"));
        open_model_menu(cx, handle, &terminal, &view);
        put_away(cx, handle, how, &["chat-model-menu", "chat-effort-card"]);
        type_into(cx, handle, &view, "two", &format!("{how:?}: after the menu of the model"));
    }
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_a_level_of_effort_is_chosen_in_the_card_and_the_menu_is_shut(cx: &mut TestAppContext) {
    for how in [Away::Escape, Away::Click] {
        let (_guard, handle, terminal, view) = open_thread(cx, Vec::new());
        open_model_menu(cx, handle, &terminal, &view);
        cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-effort-stop-1")).unwrap();
        put_away(cx, handle, how, &["chat-model-menu", "chat-effort-card"]);
        type_into(cx, handle, &view, "one", &format!("{how:?}: after a level of effort was chosen"));
    }
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_a_model_is_chosen_from_the_list_of_the_menu(cx: &mut TestAppContext) {
    for how in [Away::Escape, Away::Click] {
        let (_guard, handle, terminal, view) = open_thread(cx, Vec::new());
        open_model_menu(cx, handle, &terminal, &view);
        cx.update_window(handle, |_, window, cx| {
            let _ = open_part(window, cx, "model");
            click_on(window, cx, "chat-setting-model-b");
        })
        .unwrap();
        put_away(cx, handle, how, &["chat-model-menu", "chat-effort-card", "chat-model-side"]);
        type_into(cx, handle, &view, "one", &format!("{how:?}: after a model was chosen"));
    }
}

/// What a stand-in agent runs and leaves running, as the engine tells it.
fn two_left() -> Vec<Left> {
    let left = |pid, name: &str, folder: &str, tail: &[&str]| Left {
        pid,
        name: name.into(),
        folder: Some(folder.into()),
        since: 1_700_000_000,
        tail: tail.iter().map(|line| line.to_string()).collect(),
        stop: StopState::Running,
    };
    vec![left(4101, "npm run dev", "/w/web", &["ready on http://localhost:3000"]), left(4102, "tail -f", "/w", &[])]
}

fn a_turn_that_left_two_running() -> Vec<Event> {
    vec![
        Event::User { text: "start the dev server".into(), queued: false, files: Vec::new() },
        Event::Said { text: "It is running on port 3000.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::Running { items: two_left() },
    ]
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_the_card_of_the_processes_is_shut_by_escape_and_by_a_click_outside(cx: &mut TestAppContext) {
    for how in [Away::Escape, Away::Click] {
        let _chip = crate::chat_ui::ChipBack::put();
        let (_guard, handle, _terminal, view) = open_thread(cx, a_turn_that_left_two_running());
        cx.update_window(handle, |_, window, cx| {
            let open = drawn_with_card(window, cx, &view, "chat-foot-chip-running", 700.0);
            assert!(open.contains_key("chat-running-card"), "the card of the processes is open: {:?}", names_with(&open, "chat-"));
        })
        .unwrap();
        put_away(cx, handle, how, &["chat-foot-card", "chat-running-card"]);
        type_into(cx, handle, &view, "one", &format!("{how:?}: after the card of the processes"));
    }
}

#[gpui_kit::test]
fn letters_go_to_the_field_while_the_tray_of_the_programs_left_running_stands_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = open_thread(cx, a_turn_that_left_two_running());
    type_into(cx, handle, &view, "one", "the tray of two programs stands over the field");
}

fn agent(name: &str, word: &str, in_use: bool, open: usize) -> AgentRow {
    AgentRow {
        id: name.to_lowercase().replace(' ', "-"),
        name: name.into(),
        word: word.into(),
        command: name.to_lowercase(),
        note: String::new(),
        lacks: String::new(),
        in_use,
        open,
    }
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_the_list_of_agents_is_shut_by_escape_and_by_a_click_outside(cx: &mut TestAppContext) {
    for how in [Away::Escape, Away::Click] {
        let (_guard, handle, terminal, view) = open_thread(cx, Vec::new());
        let list = AgentList {
            rows: vec![agent("Claude Code", "", true, 1), agent("Codex", "Sign in", false, 0), agent("omp", "Sign in", false, 0)],
            current: "Claude Code".into(),
            ..AgentList::default()
        };
        view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
        let items = super::model_menu_narrow_lists::every_row();
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            terminal.update(cx, |terminal, cx| terminal.hears(&[up("Claude", "s1"), Event::Settings { items: items.clone() }], cx));
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            window.click(("setting", chip_of(&items, "model")), cx);
            window.render_frame(cx);
            let _ = drawn_again(window, cx);
            click_on(window, cx, "chat-model-row-agent");
            let open = drawn_again(window, cx);
            assert!(open.contains_key("chat-model-side"), "the list of agents is open beside the row: {:?}", names_with(&open, "chat-"));
        })
        .unwrap();
        put_away(cx, handle, how, &["chat-model-menu", "chat-model-side"]);
        type_into(cx, handle, &view, "one", &format!("{how:?}: after the list of agents"));
    }
}

// ---- the agent that is let go of and the one that takes its place --------------------------------------------------------------------

#[gpui_kit::test]
fn letters_go_to_the_field_in_a_thread_that_slept_woke_and_is_up_again(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = open_thread(cx, Vec::new());
    type_into(cx, handle, &view, "a", "awake");
    hears(cx, &terminal, &view, vec![Event::Asleep { on: true }]);
    type_into(cx, handle, &view, "b", "asleep");
    // A wake begins: the window is told `Asleep` off and a `Hello` that is not ready, and keeps every row it has.
    hears(cx, &terminal, &view, vec![Event::Asleep { on: false }, starting_up("Claude")]);
    type_into(cx, handle, &view, "c", "waking");
    pass(cx, Duration::from_secs(3));
    hears(cx, &terminal, &view, vec![up("Claude", "s1")]);
    let after = type_into(cx, handle, &view, "d", "woken");
    assert_eq!(after.draft, "abcd");
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_the_agent_of_the_thread_is_switched_to_another(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = open_thread(cx, Vec::new());
    type_into(cx, handle, &view, "abc", "before the switch");
    hears(cx, &terminal, &view, vec![starting_up("Codex")]);
    type_into(cx, handle, &view, "d", "the other agent is starting");
    pass(cx, Duration::from_secs(4));
    hears(cx, &terminal, &view, vec![up("Codex", "c1")]);
    let after = type_into(cx, handle, &view, "e", "the other agent is up");
    assert_eq!(after.draft, "abcde", "the words that were written stay through the switch");
}

// ---- the setting of the background -----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn letters_go_to_the_field_of_an_empty_thread_with_the_glyphs_moving_and_with_the_background_off(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    for (label, background) in [("glyphs", ThreadBackground::Glyphs), ("off", ThreadBackground::Off)] {
        crate::chat_ui::set_thread_background(background);
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        // The field of letters moves only while the window is in front and the pane has the keyboard.
        cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
        cx.run_until_parked();
        keyboard_in_the_field(cx, handle, &view);
        type_into(cx, handle, &view, "ab", &format!("{label}: 0 s"));
        pass(cx, Duration::from_secs(1));
        type_into(cx, handle, &view, "cd", &format!("{label}: 1 s, the letters are moving"));
        pass(cx, Duration::from_secs(25));
        type_into(cx, handle, &view, "ef", &format!("{label}: 25 s, the field of letters is at rest"));
        pass(cx, Duration::from_secs(120));
        type_into(cx, handle, &view, "gh", &format!("{label}: two minutes on"));
    }
}

// ---- the words ---------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn cyrillic_words_typed_into_the_field_are_in_the_draft_and_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = open_thread(cx, Vec::new());
    let after = type_into(cx, handle, &view, "привет мир, это тред", "a line of Cyrillic");
    assert_eq!(after.draft, "привет мир, это тред");
    let more = type_into(cx, handle, &view, " Ёж", "a capital Cyrillic letter, and a letter with a mark");
    assert!(more.draft.ends_with("Ёж"));
}

#[gpui_kit::test]
fn a_composition_of_an_input_method_is_in_the_draft_marked_and_drawn_and_its_word_takes_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = open_thread(cx, Vec::new());
    type_into(cx, handle, &view, "ab", "letters before the composition");
    let marked = |cx: &mut TestAppContext, view: &Entity<ChatView>, text: &str, selected: std::ops::Range<usize>| {
        cx.update_window(handle, |_, window, cx| {
            let composer = view.read(cx).composer.clone();
            composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, text, Some(selected), window, cx));
            let seen = look(view, window, cx);
            let still_marked = composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some();
            (seen, still_marked)
        })
        .unwrap()
    };
    let before = cx.update_window(handle, |_, window, cx| look(&view, window, cx)).unwrap();
    let (first, is_marked) = marked(cx, &view, "п", 0..1);
    assert!(is_marked, "the letter is marked");
    assert_eq!(first.draft, "abп", "the marked letter is in the draft");
    assert!(first.caret.is_some() && first.caret != before.caret, "the marked letter is laid out: {first:?} {before:?}");
    let (second, is_marked) = marked(cx, &view, "пр", 0..2);
    assert!(is_marked, "the two letters are marked");
    assert_eq!(second.draft, "abпр");
    assert!(second.caret != first.caret, "the longer mark moves the caret: {first:?} {second:?}");
    // The word that was picked takes the place of what was marked, and is marked no more.
    let committed = cx
        .update_window(handle, |_, window, cx| {
            let composer = view.read(cx).composer.clone();
            composer.update(cx, |input, cx| input.replace_text_in_range(None, "привет", window, cx));
            (look(&view, window, cx), composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some())
        })
        .unwrap();
    assert_eq!(committed.0.draft, "abпривет");
    assert!(!committed.1, "the word is not marked");
    assert!(committed.0.caret != second.caret, "the word is laid out: {:?} {:?}", second.caret, committed.0.caret);
    type_into(cx, handle, &view, "!", "a letter after the composition");
}

// ---- the ink of what is typed --------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn what_is_typed_reads_on_the_field_in_every_look_and_the_library_draws_it_in_the_text_ink(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        assert!(schemes::all().len() >= 16, "the looks are there: {}", schemes::all().len());
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let ink = gpui_kit::Hsla { a: 1.0, ..theme.text };
            for (what, ground) in [
                ("at rest", theme.field_ground()),
                ("while the agent works", crate::chat_ui::field::working::fill_of(theme, true)),
                ("at rest, as the card of a look is filled", crate::chat_ui::field::working::fill_of(theme, false)),
            ] {
                let reads = contrast(ink, gpui_kit::Hsla { a: 1.0, ..ground });
                assert!(reads >= READABLE, "{}: what is typed reads {reads:.2} on the field {what}, least {READABLE}", scheme.name);
            }
            // What the library draws the typed words in is the text ink of the look, whatever else the kit's theme says.
            crate::theme::apply_component_theme(&theme, cx);
            let drawn_in = gpui_kit::component::Theme::global(cx).colors.foreground;
            assert_eq!(drawn_in, theme.text, "{}: the library draws the typed words in the text ink", scheme.name);
        }
    });
}

// ---- a tab of panes -------------------------------------------------------------------------------------------------------------------------

/// A place that a Terminal pane has in a tab: it takes the keyboard, and keeps the letters that reach it, as a program in the pane does.
struct Stand {
    focus: gpui_kit::FocusHandle,
    got: String,
}

impl Render for Stand {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().id("stand-in-terminal").size_full().track_focus(&self.focus).on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
            if let Some(letters) = event.keystroke.key_char.clone() {
                this.got.push_str(&letters);
                cx.notify();
            }
        }))
    }
}

/// A tab as its panes make it: Threads, and the place of a Terminal where there is one. A Thread that is not `shown` is a pane that is switched to its Terminal or a tab that is
/// not in front, and its field is not drawn.
struct Tab {
    threads: Vec<Entity<ChatView>>,
    shown: Vec<bool>,
    stand: Option<Entity<Stand>>,
    stand_shown: bool,
    stacked: bool,
}

impl Render for Tab {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut panes = if self.stacked { div().flex().flex_col().size_full() } else { div().flex().flex_row().size_full() };
        for (thread, shown) in self.threads.iter().zip(&self.shown) {
            if *shown {
                panes = panes.child(div().flex_1().size_full().child(thread.clone()));
            }
        }
        if let (Some(stand), true) = (&self.stand, self.stand_shown) {
            panes = panes.child(div().flex_1().size_full().child(stand.clone()));
        }
        panes
    }
}

/// The window of a tab: `count` Threads of agents that are up, each over a pane of its own (with one session for all of them where `one_session`), and the place of a Terminal
/// beside them where `with_terminal`. Every Thread is shown.
fn tab_window(cx: &mut TestAppContext, count: usize, with_terminal: bool, stacked: bool, one_session: bool) -> (WindowGuard, AnyWindowHandle, Entity<Tab>, Vec<Entity<Terminal>>) {
    let guard = lock_window();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ctx_dir = crate::chat::context_dir();
        let _ = std::fs::create_dir_all(&ctx_dir);
        let _ = std::fs::set_permissions(&ctx_dir, std::fs::Permissions::from_mode(0o700));
    }
    let session = Session::connect(false).expect("a server inside the test");
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::init(cx);
        let terminals: Vec<Entity<Terminal>> = (0..count)
            .map(|at| {
                let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(3 + at as u32) };
                let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
                // The stand-in session has no such pane on its server (see `chat_window`).
                session.unregister(info.id);
                let id = if one_session { "s-one".to_string() } else { format!("s{at}") };
                terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, up("omp", &id)], cx));
                terminal
            })
            .collect();
        let (handle, tab) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let threads: Vec<Entity<ChatView>> = terminals
                .iter()
                .map(|terminal| {
                    cx.new(|cx| {
                        let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                        view.draft_task = None;
                        if !view.draft(cx).is_empty() {
                            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                        }
                        view.mentions = Default::default();
                        view
                    })
                })
                .collect();
            let stand = with_terminal.then(|| cx.new(|cx| Stand { focus: cx.focus_handle(), got: String::new() }));
            cx.new(|_| Tab { shown: vec![true; count], threads, stand_shown: stand.is_some(), stand, stacked })
        })
        .expect("a window");
        (guard, handle, tab, terminals)
    })
}

fn thread_of(cx: &mut TestAppContext, tab: &Entity<Tab>, at: usize) -> Entity<ChatView> {
    cx.update(|app| tab.read(app).threads[at].clone())
}

fn stand_of(cx: &mut TestAppContext, tab: &Entity<Tab>) -> Entity<Stand> {
    cx.update(|app| tab.read(app).stand.clone().expect("the tab has the place of a Terminal"))
}

/// What the Terminal's place has been typed.
fn got(cx: &mut TestAppContext, stand: &Entity<Stand>) -> String {
    cx.update(|app| stand.read(app).got.clone())
}

/// The words of a Thread's draft.
fn draft_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|app| view.read(app).draft(app))
}

#[gpui_kit::test]
fn a_click_on_the_field_of_a_thread_in_a_tab_that_also_holds_a_terminal_gives_the_field_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, tab, _terminals) = tab_window(cx, 1, true, false, false);
    cx.update(crate::app::bind_keys);
    let (thread, stand) = (thread_of(cx, &tab, 0), stand_of(cx, &tab));
    // The person has been typing in the Terminal: the keyboard is there.
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx);
        let focus = stand.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.input("ls", cx);
    })
    .unwrap();
    assert_eq!(got(cx, &stand), "ls", "the stand-in takes what is typed while it has the keyboard");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-input")).unwrap();
    type_into(cx, handle, &thread, "hello", "after a click on the field, with a Terminal in the tab");
    assert_eq!(got(cx, &stand), "ls", "and none of it went to the Terminal");
}

#[gpui_kit::test]
fn a_thread_that_comes_back_from_its_terminal_takes_letters_by_a_click_and_by_being_given_the_keyboard(cx: &mut TestAppContext) {
    for given in [true, false] {
        let (_guard, handle, tab, _terminals) = tab_window(cx, 1, true, false, false);
        cx.update(crate::app::bind_keys);
        let (thread, stand) = (thread_of(cx, &tab, 0), stand_of(cx, &tab));
        // The Thread has the place, and a word is typed in it.
        tab.update(cx, |tab, cx| {
            tab.stand_shown = false;
            cx.notify();
        });
        keyboard_in_the_field(cx, handle, &thread);
        type_into(cx, handle, &thread, "one", &format!("given {given}: before the Terminal"));
        // The pane goes to its Terminal: the Thread is not drawn, and the keyboard is there.
        tab.update(cx, |tab, cx| {
            tab.shown[0] = false;
            tab.stand_shown = true;
            cx.notify();
        });
        cx.update_window(handle, |_, window, cx| {
            let _ = drawn(window, cx);
            let focus = stand.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.render_frame(cx);
            window.input("ls", cx);
        })
        .unwrap();
        assert_eq!(got(cx, &stand), "ls");
        // And back: the Terminal is gone from the place and the Thread is drawn again.
        tab.update(cx, |tab, cx| {
            tab.shown[0] = true;
            tab.stand_shown = false;
            cx.notify();
        });
        cx.update_window(handle, |_, window, cx| {
            let _ = drawn(window, cx);
            if given {
                let field = thread.read(cx).focus.clone();
                window.focus(&field, cx);
                window.render_frame(cx);
            } else {
                click_on(window, cx, "chat-input");
            }
        })
        .unwrap();
        let after = type_into(cx, handle, &thread, "two", &format!("given {given}: back from the Terminal"));
        assert_eq!(after.draft, "onetwo", "what was written before the Terminal is still there");
    }
}

#[gpui_kit::test]
fn two_threads_of_one_tab_in_rows_take_the_letters_of_the_one_that_has_the_keyboard_and_keep_the_words_of_each(cx: &mut TestAppContext) {
    for one_session in [false, true] {
        let (_guard, handle, tab, _terminals) = tab_window(cx, 2, false, true, one_session);
        cx.update(crate::app::bind_keys);
        let (upper, lower) = (thread_of(cx, &tab, 0), thread_of(cx, &tab, 1));
        let note = |what: &str| format!("same session {one_session}: {what}");
        give_the_keyboard(cx, handle, &upper);
        type_into(cx, handle, &upper, "aaa", &note("the upper Thread"));
        // The field of the lower Thread is given the keyboard that the upper one had.
        give_the_keyboard(cx, handle, &lower);
        type_into(cx, handle, &lower, "bbb", &note("the lower Thread, given the keyboard"));
        give_the_keyboard(cx, handle, &upper);
        let after = type_into(cx, handle, &upper, "AAA", &note("the upper Thread, given the keyboard back"));
        assert_eq!(after.draft, "aaaAAA");
        assert_eq!(draft_of(cx, &lower), "bbb", "the lower Thread kept its own words");
    }
}

#[gpui_kit::test]
fn a_session_claimed_by_a_thread_that_never_became_ready_and_was_closed_leaves_the_other_thread_its_letters(cx: &mut TestAppContext) {
    // Two Threads of one tab hear of ONE session. The upper never becomes ready and is closed (its pane is not drawn any more) but is not let go of: a closed tab is kept to
    // be opened again, so the program of its pane has not ended and the claim of the session's key (`claim_session_draft_key`) stands.
    let (_guard, handle, tab, terminals) = tab_window(cx, 2, false, true, true);
    cx.update(crate::app::bind_keys);
    let (upper, lower) = (thread_of(cx, &tab, 0), thread_of(cx, &tab, 1));
    let never_ready = Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: Some("s-one".into()) };
    hears(cx, &terminals[0], &upper, vec![never_ready]);
    let (first, second) = cx.update(|app| (upper.read(app).current_draft_keys(app), lower.read(app).current_draft_keys(app)));
    let holders = [&first, &second].iter().filter(|keys| keys.iter().any(|key| key.contains("s-one"))).count();
    assert_eq!(holders, 1, "one of the two Threads holds the key of the session and the other is refused it: {first:?} {second:?}");
    assert!(!first.is_empty() && !second.is_empty(), "and each has a key of its own: {first:?} {second:?}");
    tab.update(cx, |tab, cx| {
        tab.shown[0] = false;
        cx.notify();
    });
    give_the_keyboard(cx, handle, &lower);
    type_into(cx, handle, &lower, "one", "the Thread that is left, while the session is claimed by the one that was closed");
    type_into(cx, handle, &lower, "two", "and once more");
}
