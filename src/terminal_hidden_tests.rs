//! What a pane whose tab is out of sight tells its window while its program prints (`Terminal::set_in_front`, `Terminal::handle_events`). What it prints reaches the screen of the pane whole and in
//! order, whatever the pane is told; the window is told of the printing about once a second (what the window reads of a pane outside its own screen, how long it has been quiet and the order of a
//! list by that, is in whole seconds), and everything else that the pane hears is told at once as for a pane in front: a bell, a notice, a question, a command that is over, a title, a folder, a
//! progress and the end of the shell. The clock is the window's motion clock and the executor's, which a test moves by hand. No program is started: the bytes are what a program would print, put
//! into the pane's sink as its reader does, and the other news is what the server tells the pane (`Incoming`).

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, Subscription, TestAppContext};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

impl Terminal {
    /// What the program of the pane prints, as the reader of the pane's line gives it to the pane's emulator (`Sink::feed`): for the tests of the window, which cannot reach the sink.
    pub(crate) fn prints_in_test(&self, bytes: &[u8]) {
        self.sink.feed(bytes);
    }

    /// Where the window told the pane that it stands (`set_in_front`).
    pub(crate) fn is_in_front_in_test(&self) -> bool {
        self.in_front
    }

    /// Whether the window told the pane that it is in front of a window that has not the keyboard (`set_aside`).
    pub(crate) fn is_aside_in_test(&self) -> bool {
        self.aside
    }

    /// Whether what the program printed was held back from the window, to be asked for when the pane comes to the front (`output_withheld`).
    pub(crate) fn holds_output_back_in_test(&self) -> bool {
        self.output_withheld
    }

    /// What the reader and the server say to the pane in one look, as the pump hands it over (`handle_events`): for the tests of the window, which cannot reach the pump.
    pub(crate) fn hears_batch_in_test(&mut self, events: Vec<Incoming>, cx: &mut Context<Self>) {
        self.handle_events(events, cx);
    }
}

/// What a pane told its window: how often it asked to be drawn again (`cx.notify()`) and the events that it emitted, in the order that they came.
struct Told {
    notified: Rc<Cell<u32>>,
    events: Rc<RefCell<Vec<&'static str>>>,
    _held: Vec<Subscription>,
}

impl Told {
    fn events(&self) -> Vec<&'static str> {
        self.events.borrow().clone()
    }
}

fn name_of(event: &TerminalEvent) -> &'static str {
    match event {
        TerminalEvent::Title => "title",
        TerminalEvent::Bell => "bell",
        TerminalEvent::Notice(_) => "notice",
        TerminalEvent::Finished { .. } => "finished",
        TerminalEvent::Exited(_) => "exited",
        TerminalEvent::Status { .. } => "status",
        TerminalEvent::Subagents => "subagents",
        TerminalEvent::Chat => "chat",
        TerminalEvent::TurnEnded => "turn ended",
        TerminalEvent::CommandDone { .. } => "command done",
        TerminalEvent::Asked => "asked",
        TerminalEvent::Surface => "surface",
        TerminalEvent::Progress => "progress",
        TerminalEvent::Password => "password",
        TerminalEvent::CommandEnded => "command ended",
        TerminalEvent::Aside(_) => "aside",
    }
}

/// A terminal that is attached to nothing, told where it stands, and what it tells its window.
fn pane(id: u32, in_front: bool, cx: &mut TestAppContext) -> (Session, Entity<Terminal>, Told) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    let mut told = Told { notified: Rc::default(), events: Rc::default(), _held: Vec::new() };
    cx.update(|cx| {
        let notified = told.notified.clone();
        told._held.push(cx.observe(&terminal, move |_, _| notified.set(notified.get() + 1)));
        let events = told.events.clone();
        told._held.push(cx.subscribe(&terminal, move |_, event: &TerminalEvent, _| events.borrow_mut().push(name_of(event))));
        terminal.update(cx, |terminal, cx| {
            // The end of a command is news at once, as the setting `Notify when a command ends` makes it for a command of any length.
            terminal.notify_commands = true;
            terminal.told_after = Some(Duration::ZERO);
            terminal.set_in_front(in_front, cx)
        });
    });
    cx.run_until_parked();
    (session, terminal, told)
}

/// Time passes for the window and for what waits in the executor: the pane's pump takes what its reader put in the inbox.
fn pass(cx: &mut TestAppContext, time: Duration) {
    crate::widgets::advance_clock(time);
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

/// The program of the pane prints `bytes`, and the pump has its turn.
fn print(cx: &mut TestAppContext, terminal: &Entity<Terminal>, bytes: &[u8]) {
    cx.update(|cx| terminal.read(cx).prints_in_test(bytes));
    pass(cx, Duration::from_millis(10));
}

/// The pane hears what the server or the window say, as a batch of its pump has them (`handle_events`).
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(events, cx)));
    cx.run_until_parked();
}

fn screen(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> String {
    cx.update(|cx| terminal.read(cx).screen_text())
}

/// The lines of the screen and of the history above it that the emulator holds.
fn rows_held(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).term.lock().grid().total_lines())
}

fn numbered(from: u32, count: u32) -> Vec<u8> {
    (from..from + count).flat_map(|n| format!("line {n:05} of what the program prints\r\n").into_bytes()).collect()
}

fn info(process: &str, cwd: &str) -> Incoming {
    Incoming::Info { process: process.to_string(), cwd: Some(cwd.to_string()), status: None, ports: Vec::new(), password: false }
}

/// What a program, or the shell under it, can say besides what it prints, as it is said to the pane.
#[derive(Clone, Copy, Debug)]
enum Says {
    Bell,
    Notice,
    Progress,
    Title,
    CommandOver,
    Question,
    Folder,
    Exit,
}

const SAYINGS: [Says; 8] = [Says::Bell, Says::Notice, Says::Progress, Says::Title, Says::CommandOver, Says::Question, Says::Folder, Says::Exit];

/// The sound of a saying, as the pane's own sink hears it where there is one: bytes of the program, or the server's word.
fn say(cx: &mut TestAppContext, terminal: &Entity<Terminal>, saying: Says) {
    match saying {
        Says::Bell => print(cx, terminal, b"\x07"),
        Says::Notice => print(cx, terminal, b"\x1b]9;the build is over\x07"),
        Says::Progress => print(cx, terminal, b"\x1b]9;4;1;42\x07"),
        Says::Title => print(cx, terminal, b"\x1b]0;a title that is new\x07"),
        Says::CommandOver => print(cx, terminal, b"\x1b]133;A\x07$ \x1b]133;B\x07make\r\n\x1b]133;C\x07output\r\n\x1b]133;D;1\x07"),
        // A question that a program asks through the Tern Surface Protocol: the task it belongs to, then the question.
        Says::Question => {
            print(cx, terminal, b"\x1b]7770;{\"type\":\"task_start\",\"id\":\"t1\",\"title\":\"Fix it\"}\x07");
            print(cx, terminal, b"\x1b]7770;{\"type\":\"ask\",\"id\":\"a1\",\"title\":\"Deploy now?\"}\x07");
        }
        Says::Folder => hear(cx, terminal, vec![info("zsh", "/work/the-new-folder")]),
        Says::Exit => hear(cx, terminal, vec![Incoming::Exited(3)]),
    }
}

#[gpui_kit::test]
fn a_pane_out_of_sight_asks_to_be_drawn_again_once_a_second_for_what_its_program_prints(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_front_session, front, told_front) = pane(91, true, cx);
    let (_away_session, away, told_away) = pane(92, false, cx);
    assert!(cx.update(|cx| front.read(cx).is_in_front_in_test() && !away.read(cx).is_in_front_in_test()), "the panes stand where they were told");

    // Ten seconds of a program that fills the line: a piece of five lines in each tenth of a second, a hundred times a second for each pane.
    for step in 0..500 {
        print(cx, &front, &numbered(step * 5, 5));
        print(cx, &away, &numbered(step * 5, 5));
    }
    let (in_front, out_of_sight) = (told_front.notified.get(), told_away.notified.get());
    assert!(in_front >= 400, "a pane in front asks to be drawn again for each look that its pump takes: {in_front}");
    assert!((9..=12).contains(&out_of_sight), "a pane out of sight asks once for each second of its printing, and at once for the first: {out_of_sight}");
    assert_eq!(told_front.events(), told_away.events(), "and printing is no event for either");
    assert_eq!(screen(cx, &front), screen(cx, &away), "what is on the screen is the same");
    assert_eq!(rows_held(cx, &front), rows_held(cx, &away), "and so is the history behind it");
}

#[gpui_kit::test]
fn what_a_pane_hears_besides_what_it_prints_is_told_at_once_whether_or_not_it_is_in_front(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut heard_in_front: Vec<&'static str> = Vec::new();
    for (n, saying) in SAYINGS.into_iter().enumerate() {
        let (_front_session, front, told_front) = pane(100 + n as u32 * 2, true, cx);
        let (_away_session, away, told_away) = pane(101 + n as u32 * 2, false, cx);
        // The pane has printed for a while, so that the last time it asked to be drawn is just now: a saying that waited for the second would be seen.
        for step in 0..3 {
            print(cx, &front, &numbered(step, 3));
            print(cx, &away, &numbered(step, 3));
        }
        let (before_front, before_away) = (told_front.notified.get(), told_away.notified.get());
        let (events_front, events_away) = (told_front.events().len(), told_away.events().len());
        say(cx, &front, saying);
        say(cx, &away, saying);
        let (news_front, news_away) = (told_front.events()[events_front..].to_vec(), told_away.events()[events_away..].to_vec());
        assert_eq!(news_away, news_front, "{saying:?} is the same events for a pane out of sight as for one in front");
        eprintln!("hidden_terminal: {saying:?} told {news_front:?}");
        if !news_front.is_empty() {
            assert_eq!(
                told_away.notified.get() - before_away,
                told_front.notified.get() - before_front,
                "{saying:?} asks the window to draw the pane as often for a pane out of sight as for one in front"
            );
            assert!(told_away.notified.get() > before_away, "{saying:?} asked the window to draw the pane that is out of sight");
        }
        heard_in_front.extend(news_front);
    }
    // The sayings that no one can doubt are heard: the rest are looked at in the lines above.
    for wanted in ["bell", "title", "exited"] {
        assert!(heard_in_front.contains(&wanted), "{wanted} came to the pane in front: {heard_in_front:?}");
    }
}

fn wake() -> Incoming {
    Incoming::Pty(PtyEvent::Wakeup)
}

/// What the server and the reader say to a pane, as the pump has them in a look (`handle_events`): each one comes with the wake that the printing of the program gives, as it does when the
/// program prints and speaks together. The events that each makes in a pane are those that the pane told its window: the same for a pane out of sight as for one in front, and at once.
#[gpui_kit::test]
fn a_notice_a_question_and_the_end_of_a_command_reach_a_pane_out_of_sight_at_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_front_session, front, told_front) = pane(161, true, cx);
    let (_away_session, away, told_away) = pane(162, false, cx);
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
    let sayings: [(&str, fn(u64) -> Vec<Incoming>, &[&str]); 6] = [
        ("a notice", |_| vec![wake(), Incoming::Notice(crate::osc::Notice { title: Some("Build".to_string()), body: "it is over".to_string() })], &["notice"]),
        ("a bell", |_| vec![wake(), Incoming::Pty(PtyEvent::Bell)], &["bell"]),
        (
            "a question",
            |_| {
                let task = crate::tsp::Event::TaskStart { id: "t1".to_string(), title: "Fix it".to_string() };
                let ask = crate::tsp::Event::Ask {
                    id: "a1".to_string(),
                    kind: crate::tsp::AskKind::Confirm,
                    title: "Deploy now?".to_string(),
                    body: None,
                    options: Vec::new(),
                    placeholder: None,
                    other: false,
                    multi: false,
                };
                vec![wake(), Incoming::TspEvent { line: 0, event: task }, Incoming::TspEvent { line: 0, event: ask }]
            },
            &["asked"],
        ),
        (
            "the end of a command",
            |now| vec![wake(), Incoming::CommandDone(crate::osc::Finished { exit: Some(1), started: Some(now.saturating_sub(5_000)), ended: now })],
            &["command ended", "command done"],
        ),
        ("a title", |_| vec![wake(), Incoming::Pty(PtyEvent::Title("a title that is new".to_string()))], &["title"]),
        ("the end of the shell", |_| vec![wake(), Incoming::Exited(2)], &["exited"]),
    ];
    for (name, make, expected) in sayings {
        // The pane has printed for a moment, so that it asked to be drawn again just now: what is said next must not wait for the second.
        for step in 0..3 {
            print(cx, &front, &numbered(step, 3));
            print(cx, &away, &numbered(step, 3));
        }
        let (before, events_front, events_away) = (told_away.notified.get(), told_front.events().len(), told_away.events().len());
        hear(cx, &front, make(ms));
        hear(cx, &away, make(ms));
        let (news_front, news_away) = (told_front.events()[events_front..].to_vec(), told_away.events()[events_away..].to_vec());
        assert_eq!(news_away, news_front, "{name} came to the pane out of sight as to the pane in front");
        for wanted in expected {
            assert!(news_away.contains(wanted), "{name} reached the pane out of sight as {wanted}: {news_away:?}");
        }
        assert!(told_away.notified.get() > before, "{name} asked for a drawing of the pane out of sight, at once");
    }
    assert_eq!(
        cx.update(|cx| (away.read(cx).ask.is_some(), away.read(cx).exited)),
        cx.update(|cx| (front.read(cx).ask.is_some(), front.read(cx).exited)),
        "and what the pane keeps of them is the same"
    );
}

#[gpui_kit::test]
fn a_notice_a_question_and_the_end_of_a_command_are_told_in_the_middle_of_a_flood(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_front_session, front, told_front) = pane(121, true, cx);
    let (_away_session, away, told_away) = pane(122, false, cx);
    let mut step = 0;
    for saying in [Says::Notice, Says::Bell, Says::Question, Says::CommandOver, Says::Title, Says::Folder, Says::Progress] {
        // Half a second of printing between one saying and the next.
        for _ in 0..25 {
            print(cx, &front, &numbered(step * 5, 5));
            print(cx, &away, &numbered(step * 5, 5));
            step += 1;
        }
        say(cx, &front, saying);
        say(cx, &away, saying);
    }
    let events = told_away.events();
    eprintln!("hidden_terminal: told in the middle of a flood: {events:?}");
    assert_eq!(events, told_front.events(), "each of them came, in its order, to the pane out of sight as to the pane in front");
    for wanted in ["bell", "title"] {
        assert!(events.contains(&wanted), "the pane out of sight told {wanted}: {events:?}");
    }
    assert_eq!(
        cx.update(|cx| (away.read(cx).cwd.clone(), away.read(cx).ask.clone())),
        cx.update(|cx| (front.read(cx).cwd.clone(), front.read(cx).ask.clone())),
        "its folder and its question are the same too"
    );
    assert_eq!(screen(cx, &front), screen(cx, &away), "and the screen");
}

#[gpui_kit::test]
fn what_was_printed_out_of_sight_is_on_the_screen_when_the_pane_comes_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_front_session, front, _) = pane(131, true, cx);
    let (_away_session, away, told) = pane(132, false, cx);
    let began = crate::widgets::now();
    for step in 0..300 {
        print(cx, &front, &numbered(step * 7, 7));
        print(cx, &away, &numbered(step * 7, 7));
    }
    let asked = told.notified.get();
    assert!(asked <= 8, "six seconds of printing out of sight asked for a few looks, not for each: {asked}");

    assert!(cx.update(|cx| away.read(cx).printed_since(began)), "the pane knows that its program printed, as the window's looks ask it");
    assert!(cx.update(|cx| away.read(cx).silent_for()) < Duration::from_secs(1), "and that it is not quiet");

    // The window brings the pane back: its screen is what a pane in front would show, to the row, and the views that read it are told at once.
    cx.update(|cx| away.update(cx, |terminal, cx| terminal.set_in_front(true, cx)));
    cx.run_until_parked();
    assert_eq!(told.notified.get(), asked + 1, "the pane that comes back asks to be drawn again once, at once");
    let last = format!("line {:05} of what the program prints", 300 * 7 - 1);
    let (shown, reference) = (screen(cx, &away), screen(cx, &front));
    assert!(shown.contains(&last), "the last line that was printed is on the screen: {last:?} in {shown:?}");
    assert_eq!(shown, reference, "the screen is the one of a pane that was in front all the time");
    assert_eq!(rows_held(cx, &away), rows_held(cx, &front), "and so is the history above it");

    // Back in front it is told for each look again.
    let before = told.notified.get();
    for step in 0..50 {
        print(cx, &away, &numbered(step, 2));
    }
    assert!(told.notified.get() - before >= 40, "a pane in front asks to be drawn again for each look: {}", told.notified.get() - before);
}

/// A pane that comes to the front asks to be drawn again only for what it held back from its window. One that told all there was (it printed once, or nothing, or what it printed was asked for)
/// has nothing to add, and a Thread that was a shell in a tab behind, which the window then tells that it stands in front, is not made to draw by it.
#[gpui_kit::test]
fn a_pane_that_held_nothing_back_asks_for_nothing_when_it_comes_to_the_front(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, away, told) = pane(133, false, cx);
    let comes_to_the_front = |cx: &mut TestAppContext| {
        cx.update(|cx| away.update(cx, |terminal, cx| terminal.set_in_front(true, cx)));
        cx.run_until_parked();
    };
    let goes_behind = |cx: &mut TestAppContext| cx.update(|cx| away.update(cx, |terminal, cx| terminal.set_in_front(false, cx)));

    // It printed once: that was asked for at once, as the first printing after a quiet is.
    let before = told.notified.get();
    print(cx, &away, &numbered(0, 3));
    assert_eq!(told.notified.get(), before + 1, "the first printing out of sight asks at once");
    comes_to_the_front(cx);
    assert_eq!(told.notified.get(), before + 1, "it told all there was, so it asks for nothing on its way to the front");

    // Away again and back with nothing printed between: nothing either.
    goes_behind(cx);
    comes_to_the_front(cx);
    assert_eq!(told.notified.get(), before + 1, "a pane that printed nothing while it was away asks for nothing");

    // Two printings within a second: the second is held back, and the pane asks for it once, on its way to the front, and for what it has told not again.
    goes_behind(cx);
    print(cx, &away, &numbered(10, 3));
    print(cx, &away, &numbered(13, 3));
    assert_eq!(told.notified.get(), before + 2, "of two printings within a second only the first asks");
    comes_to_the_front(cx);
    assert_eq!(told.notified.get(), before + 3, "what was held back is asked for once when the pane comes to the front");
    goes_behind(cx);
    comes_to_the_front(cx);
    assert_eq!(told.notified.get(), before + 3, "and not again");
}

#[gpui_kit::test]
fn the_folder_of_a_pane_out_of_sight_is_the_folder_that_the_server_said(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, away, told) = pane(141, false, cx);
    hear(cx, &away, vec![info("zsh", "/work/first")]);
    for step in 0..40 {
        print(cx, &away, &numbered(step, 3));
    }
    assert_eq!(cx.update(|cx| away.read(cx).cwd.clone()), Some("/work/first".into()), "the folder the server said is the pane's while it is out of sight");
    let first = told.events().iter().filter(|name| **name == "title").count();
    assert!(first >= 1, "and the window was told that it changed: {:?}", told.events());
    hear(cx, &away, vec![info("zsh", "/work/second")]);
    for step in 0..40 {
        print(cx, &away, &numbered(step, 3));
    }
    cx.update(|cx| away.update(cx, |terminal, cx| terminal.set_in_front(true, cx)));
    assert_eq!(cx.update(|cx| away.read(cx).cwd.clone()), Some("/work/second".into()), "the next folder is the pane's, and it is still there when the pane comes back");
    assert!(told.events().iter().filter(|name| **name == "title").count() > first, "told again for the second: {:?}", told.events());
}

#[gpui_kit::test]
fn a_pane_that_was_never_told_where_it_stands_is_told_for_each_look(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(151), palette, cx)));
    session.unregister(151);
    let told = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let told = told.clone();
        cx.observe(&terminal, move |_, _| told.set(told.get() + 1)).detach();
    });
    assert!(cx.update(|cx| terminal.read(cx).is_in_front_in_test()), "a pane that the window has not told is in front: a quick terminal, a pane of the Board, a test");
    for step in 0..100 {
        print(cx, &terminal, &numbered(step, 2));
    }
    assert!(told.get() >= 90, "and it asks to be drawn again for each look at what it printed: {}", told.get());
}

/// What a pane in front of a window that can be seen but has not the keyboard tells that window while its program prints (`Terminal::set_aside`).
#[path = "terminal_aside_tests.rs"]
mod aside_tests;

/// What a pane out of sight tells its window and its program when the console of Windows paints its screen again in the middle of a command (`os_pty::advance`).
#[path = "terminal_console_tests.rs"]
mod console_tests;
