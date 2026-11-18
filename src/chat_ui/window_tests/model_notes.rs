//! The quiet line that a change of a setting from the chip's menu leaves in the Thread (`build142`, R21 of `research31d`), in a window: the
//! words are the words of the typed command (`/model opus`: `menus_and_slash` pins them), a slider that is moved five times in one turn leaves
//! ONE line with the last level, a refusal of the agent takes the line away (and the card still reads the agent's words), a press that goes back
//! to where the turn began leaves nothing, and what the window wrote stays when the Thread is drawn again. No agent runs: the link is up with
//! nothing at the other end (`said_so` keeps what the window asked), and what the engine would tell back (the settings frame that follows an
//! ask, the red note of a refusal) is told to the pane by hand, in the order the engine tells it. The engine takes a change at once, so the
//! settings that the Thread holds are what a press reads as the value before it (`engine_now`), never the ones a test began with.

use super::effort_card::without_motion;
use super::*;
use crate::chat::setting_notes::{Called, WHAT_MODEL};

/// The events of a Thread of Claude that has had one turn (a line of the window's own comes after a turn, as it does when a person changes the
/// model in the middle of the work: the empty Thread has a test of its own), and what it says it can change.
pub(super) fn used() -> Vec<Event> {
    let mut said = one_turn();
    said.push(claude_settings("default"));
    said
}

/// One more turn: a message, its answer and the end of it.
fn another_turn() -> Vec<Event> {
    vec![
        Event::User { text: "and now this".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done that too.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

pub(super) fn set(id: &str, value: &str) -> chat::Input {
    chat::Input::Set { id: id.into(), value: value.into() }
}

/// One step of a hand, in an update of the window of its own (what a menu does for a press is done after the update that pressed).
pub(super) fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

/// Presses what a script knows by `name`, in a step of its own.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    step(cx, handle, |window, cx| click_on(window, cx, name));
}

/// What the window draws now, in a step of its own.
pub(super) fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    step(cx, handle, drawn_again)
}

/// The quiet notes that the Thread holds.
pub(super) fn lines(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| quiet_notes(terminal, cx))
}

/// The red notes that the Thread holds.
pub(super) fn reds(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| notes(terminal, cx))
}

/// What the Thread holds of the agent's settings now: the last frame that the engine told, with every change that it took.
pub(super) fn engine_now(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<chat::Setting> {
    cx.update(|cx| terminal.read(cx).chat().map(|log| log.settings.clone()).unwrap_or_default())
}

/// `items` with `value` in use for the setting `id`.
pub(super) fn with_current(items: &[chat::Setting], id: &str, value: &str) -> Vec<chat::Setting> {
    let mut now = items.to_vec();
    now.iter_mut().find(|setting| setting.id == id).unwrap_or_else(|| panic!("no setting {id}")).current = value.into();
    now
}

/// What the engine does after it took a setting: the frame of its settings with `value` in use (an engine that takes a change at once says so
/// before anything else, and says nothing in words).
pub(super) fn engine_takes(cx: &mut TestAppContext, terminal: &Entity<Terminal>, id: &str, value: &str) {
    let now = with_current(&engine_now(cx, terminal), id, value);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: now }], cx)));
}

/// How many items the Thread holds.
pub(super) fn items_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

/// The rows of the list that are notes (`chat-note-N`), not the words they said besides or their `Details`.
pub(super) fn note_rows(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-note-").into_iter().filter(|name| name["chat-note-".len()..].chars().all(|ch| ch.is_ascii_digit())).collect()
}

/// The first menu of the model's chip with no list beside it, and the block of the levels under its rows. A menu that was open is shut first; what
/// the engine said is not told again (the settings are the Thread's own).
pub(super) fn first_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> Boxes {
    let items = engine_now(cx, terminal);
    step(cx, handle, |window, cx| {
        close_menu(window, cx);
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(&items, "model")), cx);
        window.render_frame(cx);
        drawn_again(window, cx)
    })
}

/// A press on the stop of `value` in the block of the first menu, which the engine takes (its frame comes at once, as an optimistic engine's does).
pub(super) fn slide_to(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, value: &str) {
    press(cx, handle, &format!("chat-setting-effort-{value}"));
    engine_takes(cx, terminal, "effort", value);
    seen(cx, handle);
}

/// A model chosen in the list that the chip opens, which the engine takes.
pub(super) fn choose_model(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, value: &str) {
    let items = engine_now(cx, terminal);
    let boxes = menu_boxes(cx, handle, terminal, view, "Claude", &items, chip_of(&items, "model"));
    let name = format!("chat-setting-model-{value}");
    assert!(boxes.contains_key(&name), "the list has a row for {value}: {:?}", names_with(&boxes, "chat-setting-"));
    press(cx, handle, &name);
    engine_takes(cx, terminal, "model", value);
    seen(cx, handle);
}

#[gpui_kit::test]
fn a_model_chosen_in_the_menu_leaves_the_words_of_the_typed_command_and_the_typed_command_says_them_again_as_one_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    forget_told();
    choose_model(cx, handle, &terminal, &view, "opus");
    assert_eq!(said_so(), [set("model", "opus")], "the agent is asked, as it always was");
    assert_eq!(lines(cx, &terminal), ["Model set to Claude Opus 4.1."], "and the Thread says it in the words of `/model opus`");
    // The same words, typed: the agent is asked again and the Thread has the one line, not two.
    step(cx, handle, |window, cx| write_and_send(&view, "/model opus", window, cx));
    assert_eq!(said_so(), [set("model", "opus"), set("model", "opus")], "the typed command asks the agent too");
    assert_eq!(lines(cx, &terminal), ["Model set to Claude Opus 4.1."], "the same words are the same line");
    assert_eq!(reds(cx, &terminal), Vec::<String>::new(), "and nothing was refused");
}

#[gpui_kit::test]
fn a_press_on_the_model_that_is_in_use_asks_as_it_did_and_says_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    forget_told();
    let items = engine_now(cx, &terminal);
    let boxes = menu_boxes(cx, handle, &terminal, &view, "Claude", &items, chip_of(&items, "model"));
    assert!(boxes.contains_key("chat-setting-model-sonnet"), "the list is open: {:?}", names_with(&boxes, "chat-setting-"));
    press(cx, handle, "chat-setting-model-sonnet");
    seen(cx, handle);
    assert_eq!(said_so(), [set("model", "sonnet")], "the press is asked of the agent as it was");
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "but a model that was in use is no change: nothing is said of it");
}

#[gpui_kit::test]
fn a_slider_moved_five_times_in_one_turn_leaves_one_line_with_the_last_level(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    without_motion(cx, |cx| {
        let open = first_menu(cx, handle, &terminal, &view);
        let stops = names_with(&open, "chat-setting-effort-");
        assert_eq!(stops.len(), 3, "the block has a stop for each level: {:?}", names_with(&open, "chat-"));
        forget_told();
        let had = items_of(cx, &terminal);
        for (value, title) in [("low", "Low"), ("medium", "Medium"), ("low", "Low"), ("medium", "Medium"), ("low", "Low")] {
            slide_to(cx, handle, &terminal, value);
            assert_eq!(lines(cx, &terminal), [format!("Thinking set to {title}.")], "one line, with the level that was asked for last ({value})");
        }
        assert_eq!(said_so().len(), 5, "the agent was asked five times and is not spared one: {:?}", said_so());
        let after = seen(cx, handle);
        assert_eq!(note_rows(&after).len(), 1, "and the list draws one row for them: {:?}", names_with(&after, "chat-note-"));
        assert_eq!(items_of(cx, &terminal), had + 1, "the Thread grew by the one line, not by five");
    });
}

#[gpui_kit::test]
fn a_move_an_answer_and_a_move_leave_two_lines_and_a_model_between_two_moves_ends_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    without_motion(cx, |cx| {
        first_menu(cx, handle, &terminal, &view);
        slide_to(cx, handle, &terminal, "low");
        assert_eq!(lines(cx, &terminal), ["Thinking set to Low."]);
        // The agent answers another message; the next move is another line, and the one before it is not touched.
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&another_turn(), cx)));
        seen(cx, handle);
        slide_to(cx, handle, &terminal, "medium");
        assert_eq!(lines(cx, &terminal), ["Thinking set to Low.", "Thinking set to Medium."], "a move after an answer is a line of its own");
        // A model that is changed between two moves of the slider is the thing the Thread says last, so the next move is a third line.
        choose_model(cx, handle, &terminal, &view, "haiku");
        first_menu(cx, handle, &terminal, &view);
        slide_to(cx, handle, &terminal, "high");
        assert_eq!(
            lines(cx, &terminal),
            ["Thinking set to Low.", "Thinking set to Medium.", "Model set to Claude Haiku 4.5.", "Thinking set to High."],
            "the model's line stands between the two and each is its own"
        );
    });
}

#[gpui_kit::test]
fn the_chip_and_the_typed_command_share_one_line_while_nothing_else_is_said_between_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    choose_model(cx, handle, &terminal, &view, "opus");
    step(cx, handle, |window, cx| write_and_send(&view, "/model haiku", window, cx));
    assert_eq!(lines(cx, &terminal), ["Model set to Claude Haiku 4.5."], "the typed command changes the line that the chip wrote: one line, the last words");
    step(cx, handle, |window, cx| write_and_send(&view, "/model haiku", window, cx));
    assert_eq!(lines(cx, &terminal), ["Model set to Claude Haiku 4.5."], "the same command typed twice is one line");
    let after = seen(cx, handle);
    assert_eq!(note_rows(&after).len(), 1, "and one row: {:?}", names_with(&after, "chat-note-"));
}

#[gpui_kit::test]
fn a_move_that_comes_back_to_where_the_turn_began_takes_the_line_away_and_shuts_nothing_that_was_open(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    without_motion(cx, |cx| {
        first_menu(cx, handle, &terminal, &view);
        // A group of work that the person opened stays open: the line that goes is taken off the end, nothing began again.
        view.update(cx, |view, _| {
            view.folds.insert(0, true);
        });
        slide_to(cx, handle, &terminal, "low");
        assert_eq!(lines(cx, &terminal), ["Thinking set to Low."]);
        slide_to(cx, handle, &terminal, "high");
        assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "high is where the turn began: no line says that the level changed");
        let after = seen(cx, handle);
        assert_eq!(note_rows(&after), Vec::<String>::new(), "and none is drawn: {:?}", names_with(&after, "chat-note-"));
        assert_eq!(cx.update(|cx| view.read(cx).folds.get(&0).copied()), Some(true), "what was open is open: the Thread was not read as one that began again");
        // A move after that is a line again: the run that came back to its beginning is over.
        slide_to(cx, handle, &terminal, "low");
        assert_eq!(lines(cx, &terminal), ["Thinking set to Low."], "the next move is a line again");
    });
}

#[gpui_kit::test]
fn a_level_the_agent_refuses_takes_the_line_back_and_the_card_still_shows_the_agents_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    without_motion(cx, |cx| {
        first_menu(cx, handle, &terminal, &view);
        slide_to(cx, handle, &terminal, "medium");
        // The second press of the run asks again: the line is in its place and says the level that was asked for last.
        press(cx, handle, "chat-setting-effort-low");
        engine_takes(cx, &terminal, "effort", "low");
        assert_eq!(lines(cx, &terminal), ["Thinking set to Low."]);
        // The agent says no: its settings go back and its red note comes after them. A line that says the level was set would lie.
        let refusal = Event::Note { text: "effort did not change to low: no such level".into(), bad: true };
        let back = Event::Settings { items: with_current(&engine_now(cx, &terminal), "effort", "medium") };
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[back, refusal], cx)));
        let now = seen(cx, handle);
        assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "the line that said the level was set is gone");
        assert_eq!(reds(cx, &terminal), ["effort did not change to low: no such level"], "and the agent's own words are the one note");
        assert!(now.contains_key("chat-effort-refusal"), "the card finds the refusal where the line stood and says it under the track: {:?}", names_with(&now, "chat-effort-"));
    });
}

#[gpui_kit::test]
fn a_change_that_could_not_be_sent_leaves_no_line_and_the_agent_is_not_told_it_was_set(cx: &mut TestAppContext) {
    // The link is down, as a far computer's is while it comes back: what is said to the agent goes nowhere and the Thread says why.
    let (_guard, handle, terminal, view) = chat_window(cx, false, used());
    let called = Called { what: WHAT_MODEL, title: "Claude Opus 4.1".into() };
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| view.set("model".into(), "opus".into(), Some(called), cx)));
    assert_eq!(said_so(), [set("model", "opus")], "the window tried");
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "a line that says the model was set would be false: none is written");
    let said = reds(cx, &terminal);
    assert_eq!(said.len(), 1, "the one note is the one that says why it was not sent: {said:?}");
    // Typed, the same: the field keeps the words.
    step(cx, handle, |window, cx| write_and_send(&view, "/model opus", window, cx));
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "typed, no line either");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "/model opus", "and the field keeps what the person wrote");
}

#[gpui_kit::test]
fn a_model_chosen_in_a_thread_with_nothing_in_it_leaves_the_room_where_it_was(cx: &mut TestAppContext) {
    // MENDED to the new fact by fix474 (the owner's A998c): a Thread that nobody has written to says nothing of the model that was chosen, because the chip under the field
    // says it, so no row is written and the room is the room it was. This pinned the quiet line that the choice used to write there (a row that nobody asked for and that
    // ends nothing, `chat_states::untouched`); the field still stands in the middle of the room as it did.
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    // The window at the size that the menus are read at, drawn until it settles and then once more after the glide of the field (200 ms).
    let room = |cx: &mut TestAppContext| {
        step(cx, handle, |window, cx| {
            close_menu(window, cx);
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            drawn_again(window, cx);
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            drawn_again(window, cx)
        })
    };
    let before = room(cx);
    assert!(before.contains_key("chat-state-room"), "the room is drawn: {:?}", names_with(&before, "chat-"));
    let had = items_of(cx, &terminal);
    choose_model(cx, handle, &terminal, &view, "opus");
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "no line is written on the first screen");
    assert_eq!(items_of(cx, &terminal), had, "and the Thread holds no row more");
    let after = room(cx);
    assert!(after.contains_key("chat-state-room"), "the room is still the room: {:?}", names_with(&after, "chat-"));
    assert_eq!(after["chat-field"], before["chat-field"], "and the field has not moved");
}

#[gpui_kit::test]
fn the_words_of_a_line_that_was_changed_in_place_are_drawn_cut_with_details_in_a_narrow_pane_and_found_by_the_find(cx: &mut TestAppContext) {
    // Three models whose names are as long as each other (the old and the new words are as long as each other: a row that was told by its
    // length alone would not be drawn again, and a find that was told by its length alone would keep the old match), and one whose name no
    // narrow pane holds in a line.
    let long = "Delta with a name that is a good deal longer than a narrow pane has room for in one line";
    let items = vec![models_of(&[("", "a", "Alpha", ""), ("", "g", "Gamma", ""), ("", "z", "Zetta", ""), ("", "d", long, "")], "z")];
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx)));
    // A model is chosen in the wide window (a menu is read there), and the pane is made narrow when what it left is looked at.
    let choose = |cx: &mut TestAppContext, value: &str| {
        let items = engine_now(cx, &terminal);
        step(cx, handle, |window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
        });
        let boxes = step(cx, handle, |window, cx| open_menu(window, cx, &terminal, &view, "Claude", &items, chip_of(&items, "model")));
        let name = format!("chat-setting-model-{value}");
        assert!(boxes.contains_key(&name), "the list has {value}: {:?}", names_with(&boxes, "chat-setting-"));
        // The long name runs out of the list at the right (its row is as wide as its words, 690 points in a list of 300), so the middle of that row
        // is not on the panel: a hand presses its left end.
        let (x, y, _, height) = boxes[&name];
        step(cx, handle, |window, cx| {
            let position = gpui_kit::point(px(x + 24.0), px(y + height / 2.0));
            let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
            window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
            let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
            window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
        });
        engine_takes(cx, &terminal, "model", value);
        seen(cx, handle);
    };
    let narrow = |cx: &mut TestAppContext| {
        step(cx, handle, |window, cx| {
            close_menu(window, cx);
            window.resize(gpui_kit::size(px(360.0), px(760.0)));
            window.bounds_changed(cx);
            for _ in 0..3 {
                window.render_frame(cx);
            }
            drawn_again(window, cx)
        })
    };
    choose(cx, "a");
    assert_eq!(lines(cx, &terminal), ["Model set to Alpha."]);
    // The find holds "Alpha" and finds the line that says it.
    step(cx, handle, |window, cx| {
        view.update(cx, |view, cx| {
            view.open_find(window, cx);
            view.find_update(false, cx, |find, items| find.ask(items, "Alpha"));
        })
    });
    assert_eq!(cx.update(|cx| view.read(cx).find.count()), 1, "the find has the one line that says Alpha");
    // The model is changed again: the same line, in the same place, with other words of the same length.
    choose(cx, "g");
    assert_eq!(lines(cx, &terminal), ["Model set to Gamma."], "one line, the last words");
    assert_eq!(cx.update(|cx| view.read(cx).find.count()), 0, "the find does not keep a match for words that are not there any more");
    step(cx, handle, |_, cx| view.update(cx, |view, cx| view.find_update(false, cx, |find, items| find.ask(items, "Gamma"))));
    assert_eq!(cx.update(|cx| view.read(cx).find.count()), 1, "and finds the words that are");
    // A pane too narrow for the long name draws the change as an event of the Thread, whose words the pane wraps (the owner's A933b: a hairline, the words, a hairline; the line that is
    // kept, found and saved is the whole one, and `Details` is for the notes that are no setting's).
    let short = narrow(cx);
    assert!(names_with(&short, "chat-note-more-").is_empty(), "the words of the short line fit in a narrow pane: {:?}", names_with(&short, "chat-note-"));
    choose(cx, "d");
    assert_eq!(lines(cx, &terminal), [format!("Model set to {long}.")], "still one line");
    let cut = narrow(cx);
    let at = items_of(cx, &terminal) - 1;
    assert!(cut.contains_key(&format!("chat-note-rule-{at}")), "the change is drawn as an event of the Thread: {:?}", names_with(&cut, "chat-note-"));
    assert!(!cut.contains_key(&format!("chat-note-more-{at}")), "and its long words are wrapped, not cut with Details: {:?}", names_with(&cut, "chat-note-"));
    let (rule, words) = (cut[&format!("chat-note-rule-{at}")], cut[&format!("chat-note-{at}")]);
    assert!(words.0 >= rule.0 - 0.5 && words.0 + words.2 <= rule.0 + rule.2 + 0.5, "the words stay inside the line of the pane: {rule:?} {words:?}");
}

#[gpui_kit::test]
fn the_lines_stay_when_the_agent_is_ready_again_and_when_a_window_is_made_over_the_same_pane_and_when_the_session_is_told_again_from_the_start(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    choose_model(cx, handle, &terminal, &view, "opus");
    first_menu(cx, handle, &terminal, &view);
    without_motion(cx, |cx| slide_to(cx, handle, &terminal, "low"));
    let wanted = ["Model set to Claude Opus 4.1.", "Thinking set to Low."];
    assert_eq!(lines(cx, &terminal), wanted);
    // The link came back and the agent says that it is ready and what it can change, as it does when a window finds it again: the lines that the
    // window wrote are kept (`put` records them), and the notes of a start that nobody asked for are not.
    let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    let frame = Event::Settings { items: engine_now(cx, &terminal) };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[hello, frame], cx)));
    let again = seen(cx, handle);
    assert_eq!(lines(cx, &terminal), wanted, "the lines are there when the agent is ready again");
    assert_eq!(note_rows(&again).len(), 2, "and are drawn: {:?}", names_with(&again, "chat-note-"));
    // A Thread that is read again by a window that is made new over the same pane draws them: they are the pane's.
    let theme = Theme::new(Appearance::Dark);
    let first_rows = cx.update(|cx| view.read(cx).rows.len());
    let second = step(cx, handle, |window, cx| {
        let view = cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx));
        view.update(cx, |view, cx| view.sync(cx));
        let rows = view.read(cx).rows.len();
        (view, rows)
    });
    assert_eq!(second.1, first_rows, "the window that was made over the same pane has the rows of the Thread, the two lines among them");
    // A replay from the start (`Event::Reset`: what the agent tells again after a link that was lost) is the history of the AGENT; no line of the
    // window's own is part of it (`/model`'s are not either). MENDED to the new fact by b968: this said that they are gone, a gap that the typed command's
    // line had too, and that a mend would have to change this test. They stay now (`chat::carried_notes`: each is kept with the number of the person's
    // messages that stood before it and put back where the replay has said as many). The replay begins with the rows gone and the agent not up yet, so
    // nothing is told at the `Reset`, and the engine says the agent is up BEFORE the rows (`Engine::window_resend`): the two lines stood after the
    // turn, so they wait for the replay to tell it, and come back after its end.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset], cx)));
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "the replay has not said that the agent is up: the lines are on their way back");
    let up_again = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    let frame_again = Event::Settings { items: engine_now(cx, &terminal) };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[up_again, frame_again], cx)));
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "the agent is up, but the turn that the lines stood after has not been told yet");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&one_turn(), cx)));
    assert_eq!(lines(cx, &terminal), wanted, "a replay from the start gives the window's lines back, in their order, after the turn that they stood after");
    let replayed = seen(cx, handle);
    assert_eq!(note_rows(&replayed).len(), 2, "and they are drawn: {:?}", names_with(&replayed, "chat-note-"));
}

/// A mode chosen in the list of the mode's row of the first menu, which the engine takes: the rows keep the names that the mode's own chip gave them.
fn choose_mode(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, value: &str, row: &str) {
    let items = engine_now(cx, terminal);
    let boxes = mode_boxes(cx, handle, terminal, view, "Claude", &items);
    assert!(boxes.contains_key(row), "the list of modes has {row}: {:?}", names_with(&boxes, "chat-setting-mode-"));
    press(cx, handle, row);
    engine_takes(cx, terminal, "mode", value);
    seen(cx, handle);
}

#[gpui_kit::test]
fn a_mode_chosen_in_its_list_says_its_words_and_goes_the_way_of_every_run_of_changes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, used());
    forget_told();
    choose_mode(cx, handle, &terminal, &view, "plan", "chat-setting-mode-plan");
    assert_eq!(said_so(), [set("mode", "plan")], "the agent is asked, as it always was");
    assert_eq!(lines(cx, &terminal), ["Mode set to Plan."], "and the Thread says it in the words of `/mode plan`");
    // A second mode while that line ends the Thread says its words in the place of the first: one line, with the mode that was asked for last.
    choose_mode(cx, handle, &terminal, &view, "acceptEdits", "chat-setting-mode-acceptedits");
    assert_eq!(lines(cx, &terminal), ["Mode set to Accept Edits."], "one line");
    // The mode that the agent had when the run began (`default`) is where a press comes back to: there is nothing to say, and the line goes.
    choose_mode(cx, handle, &terminal, &view, "default", "chat-setting-mode-default");
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "back where it began, the Thread is as it was before the first press");
    assert_eq!(said_so(), [set("mode", "plan"), set("mode", "acceptEdits"), set("mode", "default")], "and the agent was asked each time");
    // The typed command is an answer to the person and says its words.
    step(cx, handle, |window, cx| write_and_send(&view, "/mode plan", window, cx));
    assert_eq!(lines(cx, &terminal), ["Mode set to Plan."], "typed, it says what it did");
}

#[gpui_kit::test]
fn a_size_of_the_window_chosen_in_its_list_says_it_with_the_word_that_its_row_has(cx: &mut TestAppContext) {
    let mut said = one_turn();
    said.push(Event::Settings {
        items: vec![
            slash_setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1")]),
            slash_setting("context", "Context", "other", "200k", &[("200k", "200K"), ("1m", "1M")]),
        ],
    });
    let (_guard, handle, terminal, view) = slash_window(cx, said);
    forget_told();
    let items = engine_now(cx, &terminal);
    menu_boxes(cx, handle, &terminal, &view, "Claude", &items, chip_of(&items, "model"));
    let boxes = step(cx, handle, |window, cx| open_part(window, cx, "context"));
    assert!(boxes.contains_key("chat-setting-context-1m"), "the list of the sizes has a row for 1M: {:?}", names_with(&boxes, "chat-setting-"));
    press(cx, handle, "chat-setting-context-1m");
    engine_takes(cx, &terminal, "context", "1m");
    seen(cx, handle);
    assert_eq!(said_so(), [set("context", "1m")], "the agent is asked");
    assert_eq!(lines(cx, &terminal), ["Context set to 1M."], "and the Thread says the size in the word of the row, `Context`");
}
