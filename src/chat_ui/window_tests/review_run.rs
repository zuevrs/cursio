//! A review that goes on, in a window (item 3 of `build235_review_with_another_agent`): the pick starts the reviewer's pane as a side of the Thread, in the line that holds its
//! agent to reading and in the Thread's own folder; nothing is started until a person picks, and never for an agent that has no way that only reads; the brief goes once, when the
//! reviewer is up; every question it asks is answered no; and the Thread, which is told nothing, has the same rows after it as before. No agent runs: the reviewer is a stand-in
//! pane that the test's own way of starting one makes, and what it says is told by hand.

use super::composer_and_bar::frames_of;
use super::review_action::press_named;
use super::side::{hello, message, work_folder};
use super::*;
use crate::chat::{AskKind, Detail, Event, How, Input, Shape};
use crate::chat_ui::reviewer::{Candidate, Outcome};
use crate::chat_ui::side::{Made, Maker};
use std::cell::RefCell;
use std::rc::Rc;

/// What the stand-in way of starting a pane was asked, and the pane it made.
#[derive(Default)]
pub(super) struct Standing {
    pub(super) starts: Vec<(String, Option<PathBuf>)>,
    pub(super) pane: Option<Entity<Terminal>>,
}

/// The line the stand-in Codex is started with: the way a reviewer's line is made, with no fork.
const CODEX_LINE: &str = "\"$CURSIO_BIN\" acp --name \"Codex\" --approve ask --tools none --side mode=read-only -- codex-acp";

/// A Thread whose agent has done a turn that changed a file (rows: 0 his message, 1 the edit, 2 the answer, 3 the footer), in a window that has a way to start a pane and a list of
/// two agents that can review and one that cannot.
pub(super) fn thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let said = vec![
        Event::Hello { who: "Claude".into(), cwd: work_folder(), ready: true, session: Some("s1".into()) },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "e1".into(), title: "Edit src/app.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "e1".into(),
            title: "Edit src/app.rs".into(),
            ok: true,
            details: vec![Detail::File("src/app.rs".into()), Detail::Removed("a".into()), Detail::Added("b".into())],
            stopped: false,
        },
        Event::Said { text: "Fixed the build.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    let standing = Rc::new(RefCell::new(Standing::default()));
    cx.update(|cx| {
        let session = Session::connect(false).expect("a server inside the test");
        let theme = Theme::new(Appearance::Dark);
        let at = standing.clone();
        let maker: Maker = Rc::new(move |cx, start| {
            let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(4) };
            let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
            session.unregister(info.id);
            at.borrow_mut().starts.push((start.line, start.cwd));
            at.borrow_mut().pane = Some(terminal.clone());
            Some(Made { terminal, mark: Rc::new(|| {}) })
        });
        let agents: crate::chat_ui::reviewer::Source = Rc::new(|_: &App| {
            vec![
                Candidate { id: "codex".into(), name: "Codex".into(), same: false, refused: None, line: Some(CODEX_LINE.into()) },
                Candidate {
                    id: "pi".into(),
                    name: "pi".into(),
                    same: false,
                    refused: Some("pi has no way that only reads, so it is not asked to review".into()),
                    line: None,
                },
                Candidate { id: "claude-code".into(), name: "Claude Code".into(), same: true, refused: None, line: Some("claude line".into()) },
            ]
        });
        view.update(cx, |view, _| {
            view.set_side_source(maker);
            view.set_review_source(agents);
        });
    });
    (guard, handle, terminal, view, standing)
}

pub(super) fn resized(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .unwrap();
}

/// What a person does: presses `Review with…` under the answer, and then the agent's row.
pub(super) fn review_with(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, agent: &str) {
    resized(cx, handle, view);
    press_named(cx, handle, "msg-review-2");
    press_named(cx, handle, &format!("chat-review-agent-{agent}"));
}

/// What the reviewer's pane says, as the pane tells the window.
pub(super) fn reviewer_hears(cx: &mut TestAppContext, standing: &Rc<RefCell<Standing>>, told: Vec<Event>) {
    let pane = standing.borrow().pane.clone().expect("the reviewer's pane was made");
    cx.update(|cx| {
        pane.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

pub(super) fn rows_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe())
}

pub(super) fn runs(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(u64, &'static str)> {
    cx.update(|cx| view.read(cx).review_runs())
}

#[gpui_kit::test]
fn a_pick_starts_the_reviewer_in_the_line_that_holds_it_to_reading_and_in_the_threads_folder_and_nothing_starts_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx);
    let had = rows_of(cx, &terminal);
    forget_told();
    resized(cx, handle, &view);
    // The turn is over and the button stands under its answer: nothing is started by that, for the reviewer is never started by itself.
    assert!(frames_of_has(cx, handle, "msg-review-2"));
    assert!(standing.borrow().starts.is_empty() && runs(cx, &view).is_empty());
    review_with(cx, handle, &view, "codex");
    let starts = standing.borrow().starts.clone();
    assert_eq!(starts.len(), 1, "one pane for one pick: {starts:?}");
    assert_eq!(starts[0].0, CODEX_LINE, "the line of the card's way that only reads, with no fork");
    assert_eq!(starts[0].1, Some(PathBuf::from(work_folder())), "in the Thread's own folder, where the files it reads are");
    assert_eq!(runs(cx, &view), [(1, "starting")]);
    // The Thread was told nothing and has no new row.
    assert!(said_so().is_empty(), "nothing is said before the reviewer is up: {:?}", said_so());
    assert_eq!(rows_of(cx, &terminal), had);
}

#[gpui_kit::test]
fn an_agent_that_cannot_only_read_is_a_row_that_cannot_be_chosen_and_nothing_is_started_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "pi");
    assert!(standing.borrow().starts.is_empty() && runs(cx, &view).is_empty(), "pi has no way that only reads: it is never started in a weaker one");
    // The list is still open: the press did nothing.
    assert!(frames_of_has(cx, handle, "chat-review-agent-pi"));
}

#[gpui_kit::test]
fn the_brief_goes_once_when_the_reviewer_is_up_and_each_question_it_asks_is_answered_no(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx);
    let had = rows_of(cx, &terminal);
    review_with(cx, handle, &view, "codex");
    forget_told();
    // The reviewer comes up: the brief goes, the one text, once.
    reviewer_hears(cx, &standing, hello("rev-1"));
    let told = said_so();
    assert_eq!(told.len(), 1, "{told:?}");
    let Input::Say { text, files } = &told[0] else { panic!("the brief is a message: {told:?}") };
    assert!(files.is_empty());
    assert!(text.starts_with("What the person asked:\nfix the build\n"), "{text}");
    assert!(text.contains("src/app.rs") && text.contains("Fixed the build."), "{text}");
    assert_eq!(runs(cx, &view), [(1, "ready")]);
    // It is told again of nothing: a second noise of the pane sends no second brief.
    reviewer_hears(cx, &standing, vec![message("What the person asked:\nfix the build"), Event::Started]);
    assert_eq!(said_so().len(), 1, "the brief went once: {:?}", said_so());
    // It asks to edit: the answer is no, once, and nobody pressed anything.
    let ask = Event::Ask {
        id: 7,
        what: AskKind::Permission,
        title: "Edit src/app.rs".into(),
        details: Vec::new(),
        offers: vec!["Allow once".into(), "Reject".into()],
        shape: Shape::default(),
    };
    reviewer_hears(cx, &standing, vec![ask]);
    assert_eq!(said_so().last(), Some(&Input::Answer { ask: 7, choice: None }), "it was told no");
    reviewer_hears(cx, &standing, vec![Event::Said { text: "I will not edit.".into(), fresh: true }]);
    assert_eq!(said_so().len(), 2, "not answered again: {:?}", said_so());
    // Nothing was said to the Thread, and the Thread has no new row.
    assert_eq!(rows_of(cx, &terminal), had);
}

#[gpui_kit::test]
fn the_review_ends_with_the_answer_when_the_reviewers_turn_does_and_with_the_reason_when_it_fails(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx);
    let had = rows_of(cx, &terminal);
    review_with(cx, handle, &view, "codex");
    reviewer_hears(cx, &standing, hello("rev-1"));
    reviewer_hears(
        cx,
        &standing,
        vec![
            message("What the person asked:\nfix the build"),
            Event::Started,
            Event::Said { text: "The change drops a check in src/app.rs.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 4 },
        ],
    );
    assert_eq!(runs(cx, &view), Vec::<(u64, &str)>::new(), "its pane is closed and the run is over");
    assert_eq!(cx.update(|cx| view.read(cx).review_outcomes()), [(1, Outcome::Answered("The change drops a check in src/app.rs.".into()))]);
    assert_eq!(rows_of(cx, &terminal), had, "no row of the Thread says it, and nothing of it is in the Thread's own session");
    // A second review whose agent cannot be started in the way: it ends with its own words. Since item 5 a turn that Codex
    // has reviewed is not asked of Codex again (`Reviewed already`, its row cannot be chosen), so the second review is the
    // choice of ANOTHER agent: this line was `codex` twice before, mended to the new fact and not loosened.
    standing.borrow_mut().pane = None;
    review_with(cx, handle, &view, "claude-code");
    let why = "Claude Code did not take `plan` for its `mode`: it cannot be asked on the side, which only reads";
    reviewer_hears(cx, &standing, vec![Event::Reset, Event::Note { text: why.into(), bad: true }, Event::Over]);
    assert_eq!(runs(cx, &view), Vec::<(u64, &str)>::new());
    assert_eq!(cx.update(|cx| view.read(cx).review_outcomes()).last(), Some(&(2, Outcome::Failed(why.to_string()))));
}

pub(super) fn frames_of_has(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx).contains_key(name)).unwrap()
}
