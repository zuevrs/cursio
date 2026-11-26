//! The field of an old Thread while it loads stays where it was and keeps what the person has in it (A1115: a person hovered the field of an old Thread and was thrown out of it for a couple of
//! seconds while the Thread loaded, and it was not known whether the caret, the box of the field or the keyboard moved). Each test is ONE thing that could do it, told to the window as the
//! program of the pane tells it (no agent runs: `chat::Event`s by hand, and the window is told of each as it is when the pane changes: `ChatView`'s own observer of the pane), with the pointer
//! over the field and what the person has written in it, and every frame of the load is written down: the box of the field and of its text, the caret, the keyboard, the draft, and the cards of
//! the room whose box crosses the field. What is owed while a Thread loads: the field stays where it was, keeps its caret and its keyboard, takes words (which are held for the agent and go in the
//! order they were said), and nothing stands over it unless a question must be answered.

use super::held_messages::{say as say_held, told_words};
use super::omp_field_stays::{Begins, hello, omp_window};
use super::*;
use crate::chat::PreviewRow;
use crate::widgets;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

/// The window the Thread is drawn in.
const WIDTH: f32 = 900.0;
const HEIGHT: f32 = 600.0;
const SESSION: &str = "old-session";

/// The cards of the room that may stand over the field and must not while a Thread loads: the card of a state that is not the load itself, the question before a cold resume, the line of a start,
/// the pill over the field and the card that a chip opens.
const COVERS: [&str; 6] = ["chat-state-card", "chat-state-retry", "chat-cold-ask", "chat-starting", "chat-edge", "chat-foot-card"];

/// What the room draws of its states, for a failure to say.
const ROOM: [&str; 4] = ["chat-state-", "chat-cold-ask", "chat-starting", "chat-edge"];

type Square = (f32, f32, f32, f32);

/// What a hand saw at each frame of a script: the moment, the words that waited for the agent, and the words that had been told to it.
type Heard = Vec<(u64, Vec<String>, Vec<String>)>;

/// What a press in the field did at each frame it was made in: the moment, whether the keyboard had been put away from the field, and whether the press took it back.
type Pressed = Vec<(u64, bool, bool)>;

/// What a person sees of the field after a frame.
#[derive(Clone, Debug)]
struct Stand {
    /// The milliseconds of the clock since the first frame.
    at: u64,
    /// The box of the card of the field, and of the text in it.
    field: Option<Square>,
    input: Option<Square>,
    /// Where the caret was laid out, in points.
    caret: Option<(f32, f32)>,
    /// Whether the keyboard is in the field, and whether the field refuses what is typed.
    keyboard: bool,
    disabled: bool,
    /// What the field holds, and what of it is selected (the caret is an empty range).
    draft: String,
    selected: Range<usize>,
    /// The cards of the room whose box crosses the field's.
    over: Vec<String>,
    /// What stood of the states of the room in this frame, for a failure to say.
    room: String,
}

impl Stand {
    fn line(&self) -> String {
        format!(
            "{:>5} ms | field {:?} input {:?} caret {:?} | keyboard {} disabled {} | draft {:?} selected {:?} | over {:?} | room [{}]",
            self.at, self.field, self.input, self.caret, self.keyboard, self.disabled, self.draft, self.selected, self.over, self.room
        )
    }
}

fn timeline(stands: &[Stand]) -> String {
    stands.iter().map(Stand::line).collect::<Vec<_>>().join("\n")
}

fn same_box(a: Option<Square>, b: Option<Square>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.5 && (a.2 - b.2).abs() <= 0.5 && (a.3 - b.3).abs() <= 0.5,
        (None, None) => true,
        _ => false,
    }
}

/// Whether two boxes start at the same place and are as high: the width is not compared. The text of the field is as wide as the controls at the right end of the field leave it (they come with the
/// agent: the text is 80 points narrower once it is up), which is no moving of the field or of the place where the words begin.
fn same_start(a: Option<Square>, b: Option<Square>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.5 && (a.3 - b.3).abs() <= 0.5,
        (None, None) => true,
        _ => false,
    }
}

/// Whether two boxes have more than a point in common.
fn crosses(a: Square, b: Square) -> bool {
    a.0 < b.0 + b.2 - 1.0 && a.0 + a.2 > b.0 + 1.0 && a.1 < b.1 + b.3 - 1.0 && a.1 + a.3 > b.1 + 1.0
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// What omp's start tells once it has answered `initialize`: about the agent, and no part of the conversation.
fn answers() -> Vec<Event> {
    vec![Event::Forkable { can: true }, Event::Takes { image: true }, Event::Rewindable { can: true }, Event::Steerable { can: true }]
}

/// What `cursio acp` reads from the agent's own file before the agent has started: one exchange.
fn the_file() -> Event {
    Event::Preview {
        rows: vec![
            PreviewRow { user: true, text: "Refactor the parser".into(), at: None },
            PreviewRow { user: false, text: "Done: the parser keeps going after an error.".into(), at: None },
        ],
    }
}

/// A window over the pane of an omp Thread that has just begun in the way `begins` says, with `first` told before the first frame, the keyboard in a field that holds `draft` with the caret
/// at `caret`, and the pointer over it.
fn old_thread(cx: &mut TestAppContext, begins: Begins, first: Vec<Event>, draft: &str, caret: usize) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = omp_window(cx, begins, first);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.resize(gpui_kit::size(px(WIDTH), px(HEIGHT)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        if !draft.is_empty() {
            window.input(draft, cx);
        }
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.set_selected_range(caret..caret, cx));
        window.render_frame(cx);
        point_at(window, cx, "chat-input");
    })
    .unwrap();
    cx.run_until_parked();
    (guard, handle, terminal, view)
}

/// The window drawn once, `ms` of the clock after the last frame, and what the field stood as in it.
fn draw(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, at: u64, ms: u64) -> Stand {
    widgets::advance_clock(Duration::from_millis(ms));
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    let boxes = boxes_drawn();
    let field = boxes.get("chat-field").copied();
    let covers = |name: &String| COVERS.iter().any(|cover| name.starts_with(cover));
    let over = field.map_or_else(Vec::new, |field| boxes.iter().filter(|(name, at)| covers(name) && crosses(**at, field)).map(|(name, _)| name.clone()).collect());
    let room = boxes.keys().filter(|name| ROOM.iter().any(|part| name.starts_with(part))).cloned().collect::<Vec<_>>().join(" ");
    let composer = view.read(cx).composer.clone();
    let input = composer.read(cx);
    Stand {
        at,
        field,
        input: boxes.get("chat-input").copied(),
        caret: input.cursor_layout().map(|(caret, _)| (f32::from(caret.origin.x), f32::from(caret.origin.y))),
        keyboard: view.read(cx).focus.is_focused(window),
        disabled: !input.is_editable(),
        draft: input.value().to_string(),
        selected: input.selected_range(),
        over,
        room,
    }
}

/// What is heard at one moment of a script (milliseconds after the first frame). An empty list is a frame and nothing else.
type Moment = (u64, Vec<Event>);

/// The frames of a script, one for each moment: what the program says at it is heard, and the pane tells the window that it changed as it does (the observer of the Thread's view runs between two
/// frames, with the window), `beat` does what a hand does at it (it is given the moment), and the window is drawn once.
fn play(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, script: Vec<Moment>, mut beat: impl FnMut(&mut Window, &mut App, u64)) -> Vec<Stand> {
    let mut now = 0;
    let mut stands = Vec::new();
    for (at, events) in script {
        if !events.is_empty() {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&events, cx);
                cx.notify();
            });
            cx.run_until_parked();
        }
        let stand = cx
            .update_window(handle, |_, window, cx| {
                beat(window, cx, at);
                draw(view, window, cx, at, at - now)
            })
            .unwrap();
        cx.run_until_parked();
        stands.push(stand);
        now = at;
    }
    stands
}

/// What else is heard at the moment `at` of a script, after what is there.
fn also(script: &mut [Moment], at: u64, events: Vec<Event>) {
    script.iter_mut().find(|(when, _)| *when == at).unwrap_or_else(|| panic!("no moment at {at} ms")).1.extend(events);
}

/// The moments of a session that is asked for and loads: the first frame, a quick start and a slow one (the wait of 250 ms), the answers of the agent and the count of what it will tell at 300,
/// the history behind the rows at 600, and the agent up with the session told at one second, and frames of all of it up to a long time after. The rows of the agent's own file are heard at
/// `rows_at` (none: they stood in the first frame, which is how a Thread that goes back to a session is made).
fn session_loads(rows_at: Option<u64>) -> Vec<Moment> {
    let mut script: Vec<Moment> = [0, 100, 250, 300, 400, 600, 700, 1000, 1030, 1100, 1300, 2000, 2030, 5000].into_iter().map(|at| (at, Vec::new())).collect();
    if let Some(at) = rows_at {
        also(&mut script, at, vec![the_file()]);
    }
    also(&mut script, 300, [answers(), vec![Event::Loading { total: 2 }]].concat());
    also(&mut script, 600, vec![user("Refactor the parser"), Event::Said { text: "Done: the parser keeps going after an error.".into(), fresh: true }]);
    also(&mut script, 1000, vec![hello(true, Some(SESSION)), Event::Resumed { loaded: true, told: 2 }]);
    script
}

/// What the program tells first in a Thread that goes back to a session: it has begun, and the agent is not up.
fn first_of_a_session(with_rows: bool) -> Vec<Event> {
    let mut first = vec![Event::Reset, hello(false, Some(SESSION))];
    if with_rows {
        first.push(the_file());
    }
    first
}

/// The moments of the start of a Thread that began anew: the answers of the agent, and the agent up with a session of its own.
fn starts_anew() -> Vec<Moment> {
    let mut script: Vec<Moment> = [0, 100, 250, 300, 400, 600, 700, 1000, 1030, 1100, 1300, 2000, 2030, 5000].into_iter().map(|at| (at, Vec::new())).collect();
    also(&mut script, 300, answers());
    also(&mut script, 1000, vec![hello(true, Some("omp-1"))]);
    script
}

/// The box of the field is what it was in the first frame in every frame, its text begins where it began and is as high, and nothing stands over the field.
fn stands_as_it_stood(stands: &[Stand], what: &str) {
    let first = &stands[0];
    assert!(first.field.is_some() && first.input.is_some(), "{what}: the field is drawn in the first frame:\n{}", timeline(stands));
    for stand in stands {
        assert!(
            same_box(stand.field, first.field) && same_start(stand.input, first.input),
            "{what}: the box of the field, or the place where its text begins, changed at {} ms (it stood at {:?}, its text at {:?} in the first frame):\n{}",
            stand.at,
            first.field,
            first.input,
            timeline(stands)
        );
        assert!(stand.over.is_empty(), "{what}: {:?} stands over the field at {} ms:\n{}", stand.over, stand.at, timeline(stands));
    }
}

// ---- (a) the box of the field ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_box_of_the_field_of_an_asked_for_session_is_the_same_in_every_frame_of_its_load(cx: &mut TestAppContext) {
    // The rows of the agent's own file stand in the first frame, as for a Thread that a card or a list made to go back to a session.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Asked(SESSION), first_of_a_session(true), "", 0);
    let stands = play(cx, handle, &terminal, &view, session_loads(None), |_, _, _| {});
    stands_as_it_stood(&stands, "a session that was asked for");
}

#[gpui_kit::test]
fn the_box_of_the_field_of_an_asked_for_session_whose_rows_come_after_the_first_frame_is_the_same_in_every_frame_of_its_load(cx: &mut TestAppContext) {
    // The file of the session is read a moment after the window drew: the first frame has no rows, and they come at 100 ms.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Asked(SESSION), first_of_a_session(false), "", 0);
    let stands = play(cx, handle, &terminal, &view, session_loads(Some(100)), |_, _, _| {});
    stands_as_it_stood(&stands, "a session that was asked for, whose rows come a moment later");
}

#[gpui_kit::test]
fn the_box_of_the_field_of_a_thread_started_with_a_line_of_resume_is_the_same_in_every_frame_of_its_load(cx: &mut TestAppContext) {
    // What a tab that a window restored and a line that a person typed are: the line says `--resume`, and nothing told the pane that it resumes.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Line(SESSION), first_of_a_session(false), "", 0);
    let stands = play(cx, handle, &terminal, &view, session_loads(Some(100)), |_, _, _| {});
    stands_as_it_stood(&stands, "a Thread started with a line of --resume");
}

#[gpui_kit::test]
fn the_box_of_the_field_of_a_thread_that_began_anew_is_the_same_in_every_frame_of_its_start(cx: &mut TestAppContext) {
    // The pane was a Terminal with another agent and was switched to this one, which found no session to go back to.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Anew, vec![Event::Reset, hello(false, None)], "", 0);
    let stands = play(cx, handle, &terminal, &view, starts_anew(), |_, _, _| {});
    stands_as_it_stood(&stands, "a Thread that began anew");
}

// ---- (b) the keyboard and the caret ---------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_keyboard_the_caret_and_the_words_stay_in_the_field_in_every_frame_of_the_load_of_an_asked_for_session(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Asked(SESSION), first_of_a_session(true), "alpha beta", 5);
    // At 600 ms, with the history in the Thread and the agent not up yet, a hand types a word at the caret.
    let stands = play(cx, handle, &terminal, &view, session_loads(None), |window, cx, at| {
        if at == 600 {
            window.input(" more", cx);
        }
    });
    let first = &stands[0];
    assert!(first.keyboard && !first.disabled && first.draft == "alpha beta" && first.selected == (5..5), "the field has the keyboard and what was written, with the caret in it:\n{}", timeline(&stands));
    stands_as_it_stood(&stands, "a session that was asked for, with words in the field");
    for stand in &stands {
        assert!(stand.keyboard && !stand.disabled, "the keyboard stays in the field and the field takes words at {} ms:\n{}", stand.at, timeline(&stands));
        let (draft, selected) = if stand.at < 600 { ("alpha beta", 5..5) } else { ("alpha more beta", 10..10) };
        assert!(stand.draft == draft && stand.selected == selected, "the words and the caret are where the hand left them at {} ms:\n{}", stand.at, timeline(&stands));
        if stand.at < 600 {
            assert!(stand.caret == first.caret, "the caret is laid out where it was at {} ms:\n{}", stand.at, timeline(&stands));
        }
    }
}

#[gpui_kit::test]
fn the_keyboard_and_the_caret_stay_in_an_empty_field_in_every_frame_of_the_load_of_an_asked_for_session(cx: &mut TestAppContext) {
    // Only the pointer was over the field and the keyboard in it: nothing was written.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Asked(SESSION), first_of_a_session(false), "", 0);
    let stands = play(cx, handle, &terminal, &view, session_loads(Some(100)), |_, _, _| {});
    let first = &stands[0];
    assert!(first.keyboard && !first.disabled && first.draft.is_empty(), "the field has the keyboard and nothing in it:\n{}", timeline(&stands));
    stands_as_it_stood(&stands, "a session that was asked for, with an empty field");
    for stand in &stands {
        assert!(
            stand.keyboard && !stand.disabled && stand.draft.is_empty() && stand.selected == (0..0) && stand.caret == first.caret,
            "the field keeps the keyboard and its caret, and nothing came into it, at {} ms:\n{}",
            stand.at,
            timeline(&stands)
        );
    }
}

#[gpui_kit::test]
fn the_keyboard_the_caret_and_the_words_stay_in_the_field_in_every_frame_of_the_start_of_a_thread_that_began_anew(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Anew, vec![Event::Reset, hello(false, None)], "alpha beta", 5);
    let stands = play(cx, handle, &terminal, &view, starts_anew(), |_, _, _| {});
    let first = &stands[0];
    assert!(first.keyboard && first.draft == "alpha beta" && first.selected == (5..5), "the field has the keyboard and what was written:\n{}", timeline(&stands));
    for stand in &stands {
        assert!(
            stand.keyboard && !stand.disabled && stand.draft == first.draft && stand.selected == first.selected && stand.caret == first.caret,
            "the field is what it was at {} ms:\n{}",
            stand.at,
            timeline(&stands)
        );
    }
}

#[gpui_kit::test]
fn words_said_while_a_session_loads_are_held_and_go_in_order_when_the_agent_is_up_and_the_keyboard_stays_in_the_field(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Asked(SESSION), first_of_a_session(true), "", 0);
    forget_told();
    let held: Rc<RefCell<Heard>> = Rc::default();
    let seen = held.clone();
    let watched = view.clone();
    // Said before the history is in the Thread, after it, and a moment after that.
    let stands = play(cx, handle, &terminal, &view, session_loads(None), move |window, cx, at| {
        let words = match at {
            100 => Some("first words"),
            600 => Some("second words"),
            700 => Some("third words"),
            _ => None,
        };
        if let Some(words) = words {
            say_held(&watched, words, window, cx);
        }
        seen.borrow_mut().push((at, watched.read(cx).held_words(), told_words()));
    });
    let held = held.borrow();
    let at = |moment: u64| held.iter().find(|(at, ..)| *at == moment).unwrap_or_else(|| panic!("a frame at {moment} ms"));
    assert_eq!(at(100).1, vec!["first words"], "what is said while the session loads waits for the agent:\n{}", timeline(&stands));
    assert_eq!(at(700).1, vec!["first words", "second words", "third words"], "in the order it was said:\n{}", timeline(&stands));
    assert!(held.iter().filter(|(at, ..)| *at < 1000).all(|(_, _, told)| told.is_empty()), "none of it goes to the agent before it is up: {held:?}");
    // The beat is before the frame of a moment, so what the agent was told at its coming is read at the frame after it.
    let up = at(1030);
    assert_eq!(
        (up.1.clone(), up.2.clone()),
        (Vec::<String>::new(), vec!["first words".to_string(), "second words".to_string(), "third words".to_string()]),
        "when the agent is up it is told in order, and nothing is left waiting"
    );
    for stand in stands.iter().filter(|stand| stand.at >= 100) {
        assert!(stand.keyboard && !stand.disabled, "the keyboard stays in the field and the field takes words at {} ms:\n{}", stand.at, timeline(&stands));
    }
    stands_as_it_stood(&stands, "a session that was asked for, with words said while it loads");
}

// ---- (c) a card over the field and the press it takes ---------------------------------------------------------------------------

#[gpui_kit::test]
fn nothing_covers_the_field_while_a_session_loads_and_a_press_in_it_takes_the_keyboard_in_every_frame(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = old_thread(cx, Begins::Asked(SESSION), first_of_a_session(true), "alpha beta", 5);
    let pressed: Rc<RefCell<Pressed>> = Rc::default();
    let seen = pressed.clone();
    let watched = view.clone();
    // At the moments of the young load (no card yet), of the card of the wait, of the history and of the agent up, the keyboard is put somewhere else and the field is pressed.
    let stands = play(cx, handle, &terminal, &view, session_loads(None), move |window, cx, at| {
        if [100, 400, 700, 1030].contains(&at) {
            let elsewhere = cx.focus_handle();
            window.focus(&elsewhere, cx);
            window.render_frame(cx);
            let left = !watched.read(cx).focus.is_focused(window);
            click_on(window, cx, "chat-input");
            let took = watched.read(cx).focus.is_focused(window);
            seen.borrow_mut().push((at, left, took));
        }
    });
    let pressed = pressed.borrow();
    assert_eq!(pressed.len(), 4, "the field was pressed at four moments");
    for (at, left, took) in pressed.iter() {
        assert!(*left, "the keyboard was put away from the field at {at} ms");
        assert!(*took, "a press in the field at {at} ms took the keyboard:\n{}", timeline(&stands));
    }
    stands_as_it_stood(&stands, "a session that was asked for, with the field pressed in it");
}

// ---- (b) the question before a cold resume --------------------------------------------------------------------------------------

/// A conversation that went back to its session and has said what it said before.
fn resumed() -> Vec<Event> {
    vec![user("fix the build"), Event::Said { text: "Fixed.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]
}

#[gpui_kit::test]
fn the_question_before_a_cold_resume_comes_over_the_field_and_leaves_its_keyboard_its_caret_and_its_words(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, resumed());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.resize(gpui_kit::size(px(WIDTH), px(HEIGHT)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        window.input("go on with", cx);
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.set_selected_range(2..2, cx));
        window.render_frame(cx);
        point_at(window, cx, "chat-input");
    })
    .unwrap();
    let before = cx.update_window(handle, |_, window, cx| draw(&view, window, cx, 0, 0)).unwrap();
    assert!(before.keyboard && before.draft == "go on with" && before.selected == (2..2) && !before.room.contains("chat-cold-ask"), "before the question the field has the keyboard, its words and its caret:\n{}", before.line());
    // Three hours of quiet, as the Sessions list says it, and the switch on: the question comes in the next frame.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.set_age_source(Rc::new(move |_: &gpui_kit::App, _: &str| Some(Duration::from_secs(3 * 3600))), cx);
            view.set_cold_source(Rc::new(move |_: &gpui_kit::App| true));
        })
    });
    let asked = cx.update_window(handle, |_, window, cx| [draw(&view, window, cx, 0, 0), draw(&view, window, cx, 0, 0)]).unwrap();
    for stand in &asked {
        assert!(stand.room.contains("chat-cold-ask"), "the question stands over the field:\n{}", stand.line());
        assert!(
            same_box(stand.field, before.field) && same_box(stand.input, before.input) && stand.caret == before.caret,
            "the field is where it was when the question comes:\n{}\n{}",
            before.line(),
            stand.line()
        );
        assert!(stand.keyboard && !stand.disabled && stand.draft == before.draft && stand.selected == before.selected, "the keyboard, the words and the caret stay:\n{}\n{}", before.line(), stand.line());
        assert!(stand.over.is_empty(), "the question stands over the field and not on it:\n{}", stand.line());
    }
    // Words typed while the question stands go in at the caret and nothing is sent.
    forget_told();
    cx.update_window(handle, |_, window, cx| window.input(" the tests", cx)).unwrap();
    let typed = cx.update_window(handle, |_, window, cx| draw(&view, window, cx, 0, 0)).unwrap();
    assert!(typed.keyboard && typed.draft == "go the tests on with" && typed.selected == (12..12), "what is typed goes in at the caret while the question stands:\n{}", typed.line());
    assert!(said_so().is_empty(), "and nothing was said to the agent: {:?}", said_so());
}
