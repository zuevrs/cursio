//! The head of an agent over a Thread's rows is ONE rule for every state of the Thread (`fix176_thread_across_agents`, t3): a Thread that one agent
//! said all of has none, however it was made, and a Thread that has had more than one agent has the head of each run's agent over the first turn
//! of that run, at rest, while an agent works, after its turn and in a window that is made over the whole of it (a reload, a restart). The rule is
//! `chat_ui::heads::of`; the name in a head is the author's of the row it stands over (`ChatLog::author_of`), whatever the Thread is with now.
//! The head is known by the place of the row it stands over and by its name (`chat-head-5-codex`): a name is the slug of what it says.

use super::*;
use crate::chat::{How, Item};
use crate::handoff::{self, Where};
use std::path::Path;

fn turn(ask: &str, answer: &str) -> Vec<Event> {
    vec![
        Event::User { text: ask.into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: answer.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("session-of-{who}")) }
}

/// What a program that starts says first: it is starting (the window takes what begins at the beginning), then it is ready.
fn comes_up(who: &str) -> Vec<Event> {
    vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }, hello(who)]
}

/// The heads that the list draws, in the order of the rows they stand over: `5-codex` is the head of Codex over the row of the item at 5.
fn heads(window: &mut Window, cx: &mut App) -> Vec<String> {
    let mut found: Vec<(usize, String)> = frames_of(window, cx)
        .keys()
        .filter_map(|name| name.strip_prefix("chat-head-"))
        .filter_map(|rest| rest.split_once('-').and_then(|(ix, who)| ix.parse().ok().map(|ix| (ix, who.to_string()))))
        .collect();
    found.sort();
    found.into_iter().map(|(ix, who)| format!("{ix}-{who}")).collect()
}

fn draw(window: &mut Window, cx: &mut App) {
    window.resize(gpui_kit::size(px(860.0), px(700.0)));
    window.render_frame(cx);
    window.render_frame(cx);
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

fn continued(who: &str) -> Item {
    Item::Note { text: format!("Continued with {who} \u{b7} Everything"), bad: false }
}

/// The first message that the agent after `from` is given, as the window words it.
fn pointer(from: &str) -> String {
    handoff::first_prompt(from, "/w", Where::File(Path::new("/w/.cursio/brief.md")))
}

/// A window over the pane of a Thread that the window seeded as `replace_chat_in_pane` does: the agent it is with, what the agents before it said
/// (each row with the agent that said it) and nothing from the new agent yet (it says hello later).
fn seeded_window(cx: &mut TestAppContext, seed: impl FnOnce(&mut Terminal, &mut Context<Terminal>)) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let guard = lock_window();
    let session = Session::connect(false).expect("a server inside the test");
    let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(3) };
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::init(cx);
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
        session.unregister(info.id);
        terminal.update(cx, |terminal, cx| seed(terminal, cx));
        let (handle, view) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                view.draft_task = None;
                view.mentions = Default::default();
                view
            })
        })
        .expect("a window");
        (guard, handle, terminal, view)
    })
}

/// What the window puts in the pane of the THIRD agent (omp) when the Thread went from Claude Code to Codex and on: each row with the agent that
/// said it, the quiet note of the first switch where Codex's run begins, the pointer that Codex was given, and the note of the second switch (the
/// window puts that one with no author: it is the Thread's own agent's).
fn seed_three(terminal: &mut Terminal, cx: &mut Context<Terminal>) {
    terminal.seed_chat_meta("omp".into(), "/w".into(), cx);
    terminal.chat_put_by(user("Refactor the parser"), "Claude Code", cx);
    terminal.chat_put_by(Item::Said("Claude Code did the refactor.".into()), "Claude Code", cx);
    terminal.chat_put_by(footer(), "Claude Code", cx);
    terminal.chat_put_by(continued("Codex"), "Codex", cx);
    terminal.chat_put_by(user(&pointer("Claude Code")), "Codex", cx);
    terminal.chat_put_by(Item::Said("Codex added the tests.".into()), "Codex", cx);
    terminal.chat_put_by(footer(), "Codex", cx);
    terminal.chat_put(continued("omp"), cx);
}

/// The rows that the third agent adds when it answers the pointer, as the engine tells them.
fn omp_answers() -> Vec<Event> {
    let mut said = comes_up("omp");
    said.extend(turn(&pointer("Codex"), "omp goes on."));
    said
}

const THREE: [&str; 3] = ["1-claude-code", "5-codex", "9-omp"];

#[gpui_kit::test]
fn three_agents_have_each_their_head_at_rest_while_the_third_works_and_after_its_turn(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = seeded_window(cx, seed_three);
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), ["1-claude-code", "5-codex"], "what the first two said is under their names at once, with nothing from the third yet");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let mut working = comes_up("omp");
        working.extend([
            Event::User { text: pointer("Codex"), queued: false, files: Vec::new() },
            Event::Started,
            Event::Said { text: "omp goes on.".into(), fresh: true },
        ]);
        terminal.update(cx, |terminal, cx| terminal.hears(&working, cx));
        view.update(cx, |view, cx| view.sync(cx));
        draw(window, cx);
        assert_eq!(heads(window, cx), THREE, "while the third works: its answer is under its own name, and the other two are as they were");
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        draw(window, cx);
        assert_eq!(heads(window, cx), THREE, "after its turn: the same three");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_window_made_over_the_whole_of_three_agents_has_the_heads_of_the_one_that_watched_them_come(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = seeded_window(cx, |terminal, cx| {
        seed_three(terminal, cx);
        terminal.chat_put_by(user(&pointer("Codex")), "omp", cx);
        terminal.chat_put_by(Item::Said("omp goes on.".into()), "omp", cx);
        terminal.chat_put_by(footer(), "omp", cx);
    });
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), THREE, "a restart or a reload gives the log whole, and the heads are the same three");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_of_one_agent_has_no_head_however_it_was_made(cx: &mut TestAppContext) {
    // Begun here: the person asked, the agent answered.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn("first question", "The first agent's answer."));
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), Vec::<String>::new(), "one agent said all of it: nothing to tell apart");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_fork_that_carries_the_rows_of_one_agent_has_no_head_over_them(cx: &mut TestAppContext) {
    // The rows are given to a Thread with the agent that said them, and nothing else is in it: the first view of such a conversation used to put
    // the agent's head over its first turn (a conversation that was taken up again), whoever said it.
    let (_guard, handle, _terminal, _view) = seeded_window(cx, |terminal, cx| {
        terminal.seed_chat_meta("Claude Code".into(), "/w".into(), cx);
        terminal.chat_put_by(user("Refactor the parser"), "Claude Code", cx);
        terminal.chat_put_by(Item::Said("Claude Code did the refactor.".into()), "Claude Code", cx);
        terminal.chat_put_by(footer(), "Claude Code", cx);
    });
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), Vec::<String>::new(), "a fork is one agent's: it has no head, as a Thread begun here has none");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_that_says_its_name_with_a_version_after_a_restart_is_the_agent_it_was(cx: &mut TestAppContext) {
    // The first agent is `Claude`, and the same agent comes up again under the name that its adapter gives itself: one agent, so no head at all.
    let mut said = turn("first question", "The first answer.");
    said.push(hello("Claude Agent 0.99.0"));
    said.extend(turn("second question", "The second answer."));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), Vec::<String>::new(), "two spellings of one agent's name are one agent");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_head_of_the_second_agent_follows_the_first_row_of_its_turn_when_the_thoughts_go(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // A turn of Claude, then Codex, whose turn is a thought, a call and words: the head of Codex stands over the thought, and over the call when
    // the thoughts have no rows (this was pinned over one agent in `thoughts_off`, where a Thread of one agent has no head now).
    let mut said = turn("first question", "The first agent's answer.");
    said.push(hello("Codex"));
    said.extend([
        Event::User { text: "second question".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Thought { text: "**Reading**\n\nSome thinking.".into() },
        Event::ToolBegan { id: "t1".into(), title: "Read src/parser.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t1".into(), title: "Read src/parser.rs".into(), ok: true, details: Vec::new(), stopped: false },
        Event::Said { text: "It stops at a blank line.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), ["1-claude", "4-codex"], "the head of the second agent is over the thought that begins its turn");
        view.update(cx, |view, cx| view.set_thoughts_shown(false, cx));
        draw(window, cx);
        assert_eq!(heads(window, cx), ["1-claude", "5-codex"], "and over the call when there is no row for the thought");
    })
    .unwrap();
}
