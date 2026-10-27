//! A Thread that went on with another agent keeps each answer under the name and mark of the agent that said it (`build80_thread_first_seams`, u1):
//! the head over a turn is the head of the agent of THAT turn, not of the one the Thread is with now. Two things make such a Thread: the window seeds
//! the pane of the new agent with what the first one said (`replace_chat_in_pane`), and an agent comes up under another name in a log that has things
//! in it. The head is known by the place of the row it stands over and by its name (`chat-head-4-codex`): a name is the slug of what it says.

use super::*;
use crate::chat::{How, Item};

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

/// The heads that the list draws, in the order of the rows they stand over: `4-codex` is the head of Codex over the row of the item at 4.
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

/// A window over the pane of a Thread that the window seeded as `replace_chat_in_pane` does: the agent it is with, what the agent before it said,
/// and nothing from the new agent yet (it says hello later).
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

#[gpui_kit::test]
fn each_head_names_the_agent_that_said_its_turn_when_the_agent_became_another_in_the_log(cx: &mut TestAppContext) {
    let mut said = turn("first question", "The first agent's answer.");
    said.push(hello("Codex"));
    said.extend(turn("second question", "The second agent's answer."));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), ["1-claude", "4-codex"], "the turn of the first agent is under the first's name, and the next under the second's");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_went_on_in_its_own_pane_has_the_old_answers_under_the_old_name_and_the_new_ones_under_the_new(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = seeded_window(cx, |terminal, cx| {
        terminal.seed_chat_meta("Beta".into(), "/w".into(), cx);
        let old = [
            Item::User { text: "Refactor the parser".into(), queued: false, files: Vec::new() },
            Item::Said("Alpha did the refactor.".into()),
            Item::Footer { how: How::Fine, words: "done".into(), secs: 3 },
        ];
        for item in old {
            terminal.chat_put_by(item, "Alpha", cx);
        }
        terminal.chat_put(Item::Note { text: "Continued with Beta \u{b7} Summary".into(), bad: false }, cx);
    });
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), ["1-alpha"], "what the first agent said is under its name at once, with nothing from the second yet");
    })
    .unwrap();
    // The new agent comes up, is given the pointer to the brief, and answers.
    cx.update_window(handle, |_, window, cx| {
        // What a program that starts says first: it is starting (the window takes what begins at the beginning), then it is ready.
        let starting = Event::Hello { who: "Beta".into(), cwd: "/w".into(), ready: false, session: None };
        let mut said = vec![starting, hello("Beta")];
        said.extend(turn("You are continuing work that was started in Alpha.", "Beta goes on."));
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        view.update(cx, |view, cx| view.sync(cx));
        draw(window, cx);

        assert_eq!(heads(window, cx), ["1-alpha", "5-beta"], "the answer of the new agent is under its own name, not under the first's");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_went_back_to_its_first_agent_has_three_voices_each_under_its_own_name(cx: &mut TestAppContext) {
    // Alpha, then Beta, then Alpha again, as the window seeds the pane of the third: the Thread is with Alpha, and what it is given is Alpha's first turn
    // and Beta's, then the note and the pointer to the brief; Alpha answers it.
    let (_guard, handle, terminal, view) = seeded_window(cx, |terminal, cx| {
        terminal.seed_chat_meta("Alpha".into(), "/w".into(), cx);
        let rows = [
            (Item::User { text: "Refactor the parser".into(), queued: false, files: Vec::new() }, "Alpha"),
            (Item::Said("Alpha did the refactor.".into()), "Alpha"),
            (Item::Footer { how: How::Fine, words: "done".into(), secs: 3 }, "Alpha"),
            (Item::User { text: "You are continuing work that was started in Alpha.".into(), queued: false, files: Vec::new() }, "Beta"),
            (Item::Said("Beta added the tests.".into()), "Beta"),
            (Item::Footer { how: How::Fine, words: "done".into(), secs: 3 }, "Beta"),
        ];
        for (item, by) in rows {
            terminal.chat_put_by(item, by, cx);
        }
        terminal.chat_put(Item::Note { text: "Continued with Alpha \u{b7} Summary".into(), bad: false }, cx);
    });
    cx.update_window(handle, |_, window, cx| {
        draw(window, cx);
        assert_eq!(heads(window, cx), ["1-alpha", "4-beta"], "Alpha's first turn and Beta's are under their names at once, with nothing from the third voice yet");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let starting = Event::Hello { who: "Alpha".into(), cwd: "/w".into(), ready: false, session: None };
        let mut said = vec![starting, hello("Alpha")];
        said.extend(turn("You are continuing work that was started in Beta.", "Alpha goes on."));
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        view.update(cx, |view, cx| view.sync(cx));
        draw(window, cx);
        assert_eq!(heads(window, cx), ["1-alpha", "4-beta", "8-alpha"], "the answer of the agent that came back is under its name, and Beta's stays Beta's");
    })
    .unwrap();
}
