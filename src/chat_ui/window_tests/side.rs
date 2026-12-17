//! A side over a Thread, in a window (`build48_side_thread`): the card, its names and where it stands, the question that goes to the side and not
//! to the Thread, the answer that is drawn in the card, the ask of the side's agent that is refused, the end of the side on Escape and with its
//! Thread, and the sheet of a narrow pane. No agent runs: the Thread and the side are told by hand, and the pane of the side is a stand-in that
//! the test's own way of starting one makes. The card's places as data are in `tests/side.rs`.

use super::*;
use crate::chat::{AskKind, How, Input, Shape};
use crate::chat_ui::side::{Made, Maker};
use crate::testkit::chords;
use std::cell::RefCell;
use std::rc::Rc;

mod asking_states;
mod failing_states;
mod interactions_side;
mod failed_words;
mod omp_side;
mod held_question;
mod keyboard_back;
// Control and C in the card, as a PC reads it: the copy of what is selected, the stop of the answer where nothing is (b4310).
mod copy_key;
mod sheet_above_field;
mod hand;
// The panel of omp's side question takes the same hand as the card of a fork (b2428).
mod btw_hand;
mod node_words;
mod typed_btw;
mod hides_mid_answer;
mod add_to_thread;
// A conclusion selected in an answer of the card, offered to the Thread's draft with its question.
mod conclusion;
// The replies that the Thread completes while the side is open, picked for the next question.
mod fresh_replies;
// The card that is asked for again lists the newest five questions that were answered before (b2432).
mod earlier_exchanges;
mod fork_from_a_side;
mod link_in_a_side;
// The head of the card says that the side may not have the newest words while the Thread works (b2430).
mod stale_head;
// The card says what it waits for once, and its sheet stands on the edges of the Thread's field (b4647).
mod one_statement;
// The side of an agent that cannot fork its session is a session of its own, and its first question carries a brief of the Thread.
mod seeded;

pub(super) type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// What the stand-in way of starting a pane was asked, and the pane it made.
#[derive(Default)]
pub(super) struct Standing {
    pub(super) lines: Vec<String>,
    /// The folder that each start was asked to run its program in (`Start::cwd`), which is where the side works: none is the server's own.
    folders: Vec<Option<PathBuf>>,
    side: Option<Entity<Terminal>>,
}

pub(super) fn message(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// The folder that a Thread of these tests works in: one that is there, since a side that has none to start in is refused (b713), the test's own and the same all through it.
pub(super) fn work_folder() -> String {
    crate::testkit::scratch::dir("side-thread").to_string_lossy().into_owned()
}

pub(super) fn hello(session: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: work_folder(), ready: true, session: Some(session.into()) }]
}

/// A Thread whose agent can fork (or says it cannot, with `forkable` false) and has been asked something and answered, in a window that has a
/// way to start a side, which makes a stand-in pane and keeps what it was asked.
pub(super) fn thread(cx: &mut TestAppContext, forkable: bool) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    thread_in(cx, forkable, &work_folder())
}

/// `thread`, whose agent says that it works in `folder` as agents say it: a path, or `~` and what is under it (`ChatLog::cwd`).
pub(super) fn thread_in(cx: &mut TestAppContext, forkable: bool, folder: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    thread_as(cx, forkable, folder, "Claude", "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude-agent-acp")
}

/// `thread_in` for the agent `who`, whose Thread was started with `line`: its card is the one that the line and the name say.
pub(super) fn thread_as(cx: &mut TestAppContext, forkable: bool, folder: &str, who: &str, line: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let said = vec![
        Event::Hello { who: who.into(), cwd: folder.into(), ready: true, session: Some("s1".into()) },
        Event::Forkable { can: forkable },
        message("what does main do?"),
        Event::Started,
        Event::Said { text: "It starts the app.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ];
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    let standing = Rc::new(RefCell::new(Standing::default()));
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| terminal.started_as(line));
        let session = Session::connect(false).expect("a server inside the test");
        let theme = Theme::new(Appearance::Dark);
        let at = standing.clone();
        let maker: Maker = Rc::new(move |cx, start| {
            let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(4) };
            let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
            session.unregister(info.id);
            at.borrow_mut().lines.push(start.line);
            at.borrow_mut().folders.push(start.cwd);
            at.borrow_mut().side = Some(terminal.clone());
            Some(Made { terminal, mark: Rc::new(|| {}) })
        });
        view.update(cx, |view, _| view.set_side_source(maker));
    });
    (guard, handle, terminal, view, standing)
}

/// The window drawn a few frames at `width` by `height`, and the boxes that the last of them named.
pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        for _ in 0..4 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// `Ask on the side`, as the doors do it: whether anything was done.
pub(super) fn open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_on_the_side(window, cx))).expect("the window is open")
}

pub(super) fn side_hears(cx: &mut TestAppContext, standing: &Rc<RefCell<Standing>>, told: Vec<Event>) {
    let side = standing.borrow().side.clone().expect("the side's pane was made");
    // The pane tells the window that it changed after what it read, as it does outside a test (`hears` only says what kind of thing it was).
    cx.update(|cx| {
        side.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        })
    });
}

fn phase(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<(&'static str, Option<String>)> {
    cx.update(|cx| view.read(cx).side_phase(cx))
}

fn what_the_thread_has(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe())
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn type_in_the_side(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).side_field(cx).expect("the card has a field");
        field.update(cx, |field, cx| field.set_value(words.to_string(), window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_side_opens_as_a_card_over_the_right_of_the_pane_and_the_thread_keeps_everything_it_had(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    let before = drawn(cx, handle, &view, 860.0, 700.0);
    let had = what_the_thread_has(cx, &terminal);
    assert!(!before.keys().any(|name| name.starts_with("chat-side")), "no card before it is asked for");
    assert!(open(cx, handle, &view), "the Thread may have a side: its agent forks, and its card names a mode that only reads");
    // The line that starts the side is the Thread's own, with what makes it a fork that only reads.
    let lines = standing.borrow().lines.clone();
    assert_eq!(lines.len(), 1);
    // fix176 (t6), the new fact: the side keeps the Thread's own `--name`, so that its card says the agent as the Thread does (it dropped the name before, and the
    // card said what the adapter says of itself, `claude-agent-acp 0.99.1`).
    assert_eq!(lines[0], "\"$CURSIO_BIN\" acp --name \"Claude Code\" --approve ask --tools none --fork s1 --side mode=plan -- claude-agent-acp");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    for name in ["chat-side", "chat-side-card", "chat-side-title", "chat-side-uses", "chat-side-close", "chat-side-field", "chat-side-starting"] {
        assert!(boxes.contains_key(name), "{name} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-side")).collect::<Vec<_>>());
    }
    assert!(!boxes.contains_key("chat-side-sheet") && !boxes.contains_key("chat-side-failed"));
    // At the right of the pane, inside its margin, and as wide as its share of 860.
    let card = boxes["chat-side-card"];
    assert!((card.2 - 860.0 * 0.46).abs() < 1.0, "{card:?}");
    assert!((card.0 + card.2 - (860.0 - 12.0)).abs() < 1.0, "the card stands at the right edge less the margin: {card:?}");
    assert!((card.1 - 12.0).abs() < 1.0, "and at the top margin: {card:?}");
    // The Thread under it did not move: its field is where it was, and it has the same rows and no new ones.
    assert_eq!(before["chat-field"], boxes["chat-field"], "the field of the Thread stays");
    assert_eq!(what_the_thread_has(cx, &terminal), had, "nothing was added to the Thread");
    assert_eq!(phase(cx, &view), Some(("starting", None)));
    // The keyboard is in the card's field and not in the Thread's.
    let (in_card, in_thread) = cx
        .update_window(handle, |_, window, cx| {
            let field = view.read(cx).side_field(cx).expect("a field");
            (gpui_kit::Focusable::focus_handle(&field, cx).is_focused(window), view.read(cx).focus.is_focused(window))
        })
        .unwrap();
    assert!(in_card && !in_thread, "the keyboard goes to the card: card {in_card}, Thread {in_thread}");
    // The side's program comes up: it is ready, and the line that said it was opening is gone.
    side_hears(cx, &standing, hello("s2"));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(phase(cx, &view), Some(("ready", None)));
    assert!(!boxes.contains_key("chat-side-starting") && boxes.contains_key("chat-side-field"));
    assert_eq!(what_the_thread_has(cx, &terminal), had);
}

/// b713 (`fix181` t1): an agent says the folder it works in as a person reads it, `~/proj` for a folder of the home (`tidy_home` of the engine), and the
/// side's pane was started with that text as a path. The server (`pty::spawn_shell`) keeps a folder that is not one and starts the pane in its own, `/`, so omp
/// answered `cancelled: true` to a switch of session whose header named `~/proj`. The side is started in the folder that the words name.
#[gpui_kit::test]
fn the_side_is_started_in_the_folder_the_thread_works_in_and_not_in_the_words_it_says_it_with(cx: &mut TestAppContext) {
    // The test's own home, taken before the window: the window keeps the home that is pinned already and does not pin another.
    let home = crate::testkit::home::ThrowawayHome::new("side-folder");
    let project = home.project("proj");
    let (_guard, handle, _terminal, view, standing) = thread_in(cx, true, "~/proj");
    assert!(open(cx, handle, &view), "the folder is there, so the Thread may have a side");
    assert_eq!(standing.borrow().folders, vec![Some(project)], "the side's pane is started in the Thread's folder, as a path of the disk: not in `~/proj`, which no folder is");
}

#[gpui_kit::test]
fn a_second_ask_goes_to_the_side_that_is_open_and_there_is_one_for_each_thread(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    assert!(open(cx, handle, &view), "asked again, it brings the keyboard to the card that is open");
    assert_eq!(standing.borrow().lines.len(), 1, "no second pane was started");
}

#[gpui_kit::test]
fn a_thread_that_cannot_be_asked_beside_has_no_card_and_no_pane_is_started_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, false);
    assert!(!open(cx, handle, &view), "its agent did not say that it can fork");
    assert!(standing.borrow().lines.is_empty() && !cx.update(|cx| view.read(cx).side_is_open()));
    assert_eq!(cx.update(|cx| view.read(cx).side_offer(cx).err()), Some(crate::chat_ui::side::Why::CannotFork));
}

#[gpui_kit::test]
fn a_question_goes_to_the_side_and_is_answered_in_the_card_and_the_thread_has_neither(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    let had = what_the_thread_has(cx, &terminal);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, "which file starts it?");
    press(cx, handle, "enter");
    assert_eq!(said_so(), [Input::Say { text: "which file starts it?".into(), files: Vec::new() }], "one thing was said, and it is the question");
    let field = cx.update(|cx| view.read(cx).side_field(cx).expect("a field").read(cx).value().to_string());
    assert_eq!(field, "", "the field is empty again");
    // The side's agent answers: the rows are in the card.
    side_hears(
        cx,
        &standing,
        vec![message("which file starts it?"), Event::Started, Event::Said { text: "src/main.rs starts it.".into(), fresh: true }],
    );
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let answer = boxes["chat-side-answer"];
    assert!(answer.3 > 40.0 && answer.2 > 200.0, "the rows have room in the card: {answer:?}");
    let card = boxes["chat-side-card"];
    assert!(answer.0 >= card.0 && answer.0 + answer.2 <= card.0 + card.2 + 0.5, "inside the card: {answer:?} in {card:?}");
    assert_eq!(phase(cx, &view).map(|(word, _)| word), Some("asking"), "the answer is being written");
    // The Thread has the same items as before: the question and the answer are not in it.
    assert_eq!(what_the_thread_has(cx, &terminal), had);
}

#[gpui_kit::test]
fn a_word_that_begins_with_a_slash_is_not_sent_and_the_card_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, "/init");
    press(cx, handle, "enter");
    assert!(said_so().is_empty(), "no command goes to the side's agent: {:?}", said_so());
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-side-note"), "the card says why nothing happened");
    let kept = cx.update(|cx| view.read(cx).side_field(cx).expect("a field").read(cx).value().to_string());
    assert_eq!(kept, "/init", "and what was written stays in the field");
}

#[gpui_kit::test]
fn nothing_is_sent_before_the_side_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    forget_told();
    type_in_the_side(cx, handle, &view, "early");
    press(cx, handle, "enter");
    assert!(said_so().is_empty(), "the side is still opening: {:?}", said_so());
}

#[gpui_kit::test]
fn every_question_that_the_side_s_agent_asks_is_answered_with_no_once_and_nobody_has_to_press_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    forget_told();
    let ask = Event::Ask {
        id: 7,
        what: AskKind::Permission,
        title: "Edit src/main.rs".into(),
        details: Vec::new(),
        offers: vec!["Allow once".into(), "Reject".into()],
        shape: Shape::default(),
    };
    side_hears(cx, &standing, vec![message("fix it"), Event::Started, ask]);
    assert_eq!(said_so(), [Input::Answer { ask: 7, choice: None }], "it was told no");
    // Whatever else the side says while the ask stands, it is not answered again.
    side_hears(cx, &standing, vec![Event::Said { text: "I will not edit.".into(), fresh: true }]);
    assert_eq!(said_so().len(), 1);
    drawn(cx, handle, &view, 860.0, 700.0);
}

#[gpui_kit::test]
fn a_side_that_fails_says_why_in_its_card_and_the_thread_is_untouched(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    let had = what_the_thread_has(cx, &terminal);
    assert!(open(cx, handle, &view));
    let why = "Claude Code did not take `plan` for its `mode`: it cannot be asked on the side, which only reads";
    side_hears(cx, &standing, vec![Event::Reset, Event::Note { text: why.into(), bad: true }, Event::Over]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(phase(cx, &view), Some(("failed", Some(why.to_string()))));
    assert!(boxes.contains_key("chat-side-failed") && !boxes.contains_key("chat-side-field"), "the reason stands where the field was");
    assert!(boxes.contains_key("chat-side-close"), "and the card can be closed");
    assert_eq!(what_the_thread_has(cx, &terminal), had, "the Thread did not hear of it");
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| !log.over)), "and it goes on");
    press(cx, handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "Escape ends a side that failed too");
}

#[gpui_kit::test]
fn a_side_that_does_not_open_within_a_minute_has_failed(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    // The clock of the card is the real one, so the minute is said to it: the side's program is told something after it, as a late one is.
    cx.update(|cx| view.update(cx, |view, cx| view.side_hear_after(crate::chat_ui::side::STARTS_WITHIN, cx)));
    assert_eq!(phase(cx, &view), Some(("failed", Some("it did not open within a minute".to_string()))));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-side-failed"));
    assert!(standing.borrow().side.is_some());
}

#[gpui_kit::test]
fn escape_ends_the_side_and_is_not_the_stop_of_the_thread_that_works_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    // The Thread is at work: Escape would stop it, if it reached it.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and now?"), Event::Started, Event::Working { doing: None, secs: 0 }], cx);
            cx.notify();
        })
    });
    let had = what_the_thread_has(cx, &terminal);
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    press(cx, handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "the side ended");
    assert!(said_so().is_empty(), "the Thread was not told to stop: {:?}", said_so());
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.working.is_some())), "it works on");
    assert_eq!(what_the_thread_has(cx, &terminal), had, "and nothing of the side is in it");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.keys().any(|name| name.starts_with("chat-side")), "no name of the card is left: {:?}", boxes.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn control_c_in_the_card_stops_the_side_and_not_the_thread(cx: &mut TestAppContext) {
    // Control and C is the stop here where it is not the copy. Where it is the copy (Windows, Linux) the field takes the key before the card hears it, and
    // the card has no other chord that stops the side: there is nothing to press, and the test says so.
    let Some(stop) = chords::stop_of_a_side() else {
        eprintln!("SKIPPED: Control and C is the copy here; the card of a side has no other chord that stops it");
        return;
    };
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }]);
    side_hears(cx, &standing, vec![message("q"), Event::Started, Event::Working { doing: None, secs: 0 }]);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and now?"), Event::Started, Event::Working { doing: None, secs: 0 }], cx);
            cx.notify();
        })
    });
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    // Where Control and C is the kit's copy (Windows) the card hears it as the stop through the copy, which it asks of a window that reads its keys as a PC's: the press is made as that system's.
    chords::as_the_system(|| press(cx, handle, stop));
    assert_eq!(said_so(), [Input::Cancel], "one stop, and it is the side's: the Thread's own would be a second");
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "the card stays");
}

#[gpui_kit::test]
fn tab_walks_the_field_and_the_close_button_and_stays_in_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = thread(cx, true);
    cx.update(crate::app::bind_keys);
    assert!(open(cx, handle, &view));
    drawn(cx, handle, &view, 860.0, 700.0);
    let at = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            let field = view.read(cx).side_field(cx).expect("a field");
            (gpui_kit::Focusable::focus_handle(&field, cx).is_focused(window), view.read(cx).focus.is_focused(window))
        })
        .unwrap()
    };
    assert_eq!(at(cx), (true, false));
    press(cx, handle, "tab");
    assert_eq!(at(cx), (false, false), "the keyboard is on the close button now, and not on the Thread's field");
    press(cx, handle, "tab");
    assert_eq!(at(cx), (true, false), "and the next Tab is the field again");
    press(cx, handle, "shift-tab");
    press(cx, handle, "enter");
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "Return on the close button closes the card");
}

#[gpui_kit::test]
fn the_card_goes_when_the_thread_it_is_beside_ends(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Over], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "the Thread's program ended, and the side with it");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.keys().any(|name| name.starts_with("chat-side")));
}

#[gpui_kit::test]
fn a_narrow_pane_has_a_sheet_over_its_lower_half_and_the_card_follows_a_resize(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = thread(cx, true);
    let had = what_the_thread_has(cx, &terminal);
    assert!(open(cx, handle, &view));
    let wide = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!wide.contains_key("chat-side-sheet"));
    for (width, height) in [(410.0, 700.0), (300.0, 600.0)] {
        let boxes = drawn(cx, handle, &view, width, height);
        let sheet = boxes.get("chat-side-sheet").copied().unwrap_or_else(|| panic!("a sheet at {width}: {:?}", boxes.keys().filter(|name| name.starts_with("chat-side")).collect::<Vec<_>>()));
        assert!((sheet.2 - width).abs() < 1.0, "the root is the pane's whole width: {sheet:?}");
        let card = boxes["chat-side-card"];
        // MENDED to the new fact (b4647, `pack_heads_cards_and_overlays_1201`): the sheet is no longer the pane less a margin of 12 of its own, it stands on the left and the right edge of the Thread's
        // field, which are the column's own margin (16, and 8 in a Small pane): a sheet 4 points wider than the field under it read as a second, loose thing.
        let field = boxes.get("chat-field").copied().unwrap_or_else(|| panic!("the Thread's field at {width}: {:?}", boxes.keys().collect::<Vec<_>>()));
        assert!((card.0 - field.0).abs() < 1.0 && (card.2 - field.2).abs() < 1.0, "the card is over the edges of the Thread's field at {width}: {card:?} over {field:?}");
        assert!((card.3 - height * 0.5).abs() < 1.0, "over the lower half at {width}: {card:?}");
        // The new fact: its foot stands above the 140 points that the Thread's own field and its send button keep (it stood on the pane's foot less the
        // margin, 12, and covered them).
        assert!((card.1 + card.3 - (height - 140.0)).abs() < 1.0, "to the foot less the room of the Thread's field: {card:?}");
        assert!(boxes.contains_key("chat-side-field") && boxes.contains_key("chat-side-close"));
    }
    // And back to a card when the pane is wide again.
    let again = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!again.contains_key("chat-side-sheet") && again.contains_key("chat-side-card"));
    assert_eq!(what_the_thread_has(cx, &terminal), had);
}

#[gpui_kit::test]
fn what_is_typed_goes_to_the_field_of_the_card_when_the_keyboard_is_in_it_and_to_the_threads_field_when_it_is_not(cx: &mut TestAppContext) {
    // The `type` step of a script reaches the card through `ChatView::type_text` (the first real run of `side_thread_gui.sh` found its words in the
    // Thread's own field, which a card that has the keyboard must not leave them in).
    let (_guard, handle, _terminal, view, _standing) = thread(cx, true);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.update(cx, |view, cx| view.ask_on_the_side(window, cx)));
        view.update(cx, |view, cx| view.type_text("which file starts it?", window, cx));
    })
    .unwrap();
    let words = |cx: &mut TestAppContext| -> (String, String) {
        cx.update(|cx| {
            let field = view.read(cx).side_field(cx).expect("the card has a field").read(cx).value().to_string();
            (view.read(cx).draft(cx), field)
        })
    };
    let (draft, field) = words(cx);
    assert_eq!(field, "which file starts it?", "the card's field has the words");
    assert_eq!(draft, "", "and the Thread's field has none");
    // The keyboard goes back to the Thread's field (a click there): the words are the Thread's again.
    cx.update_window(handle, |_, window, cx| {
        let focus = gpui_kit::Focusable::focus_handle(&view.read(cx).composer, cx);
        window.focus(&focus, cx);
        view.update(cx, |view, cx| view.type_text("and this", window, cx));
    })
    .unwrap();
    let (draft, field) = words(cx);
    assert_eq!(draft, "and this");
    assert_eq!(field, "which file starts it?", "the card's field is as it was");
}
