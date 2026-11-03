//! A Thread keeps its title across a switch (`thread_titles`, `fix175` t5).
//!
//! An agent names a session once, after the first answer, and an agent that is asked to load that session again does not always say the name
//! again: a Thread that went to the agent's own screen and came back showed `Cursor Agent` (the agent's name) where it had shown `Code Word
//! Remembered`, and Claude Code's `AMBER-7 code word` became `Claude Code`. The pane writes the title down when the agent says it, under the
//! agent's name and the session's id, and puts it back when that session opens in a Thread and the agent has said none yet; a title that the
//! agent says again wins. Panes here are attached to nothing (a closed session): no program is started.

use super::*;
use crate::chat::Event;
use crate::theme::{Appearance, Theme};
use crate::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
    cx.run_until_parked();
}

/// The agent begins, or loads, its session: the conversation is told again from its start, and the agent says who it is and which session.
fn opens(cx: &mut TestAppContext, terminal: &Entity<Terminal>, who: &str, session: &str) {
    hear(cx, terminal, &[Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }]);
}

fn titled(cx: &mut TestAppContext, terminal: &Entity<Terminal>, title: &str) {
    hear(cx, terminal, &[Event::Titled { title: Some(title.into()) }]);
}

/// What the Thread is called in the pane's head and in what the conversation says of itself.
fn named(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> (String, Option<String>) {
    cx.update(|cx| {
        let terminal = terminal.read(cx);
        (terminal.heading(), terminal.chat().and_then(|chat| chat.title.clone()))
    })
}

#[gpui_kit::test]
fn a_session_that_opens_again_in_a_thread_has_its_title_until_the_agent_says_another(cx: &mut TestAppContext) {
    let _titles = crate::thread_usage::use_test_dir("thread-titles-again");
    // The first Thread: the agent names the session once, as Cursor Agent does at `session/new`.
    let (_first_session, first) = pane(91, cx);
    opens(cx, &first, "Cursor Agent", "s-1");
    assert_eq!(named(cx, &first).1, None, "nothing has been said yet");
    titled(cx, &first, "Code Word Remembered");
    assert_eq!(named(cx, &first).1.as_deref(), Some("Code Word Remembered"));

    // The same session opens in another pane (a Thread that went to the screen and came back, or a window opened again): `session/load` says no title.
    let (_second_session, second) = pane(92, cx);
    opens(cx, &second, "Cursor Agent", "s-1");
    let (heading, told) = named(cx, &second);
    assert_eq!(told.as_deref(), Some("Code Word Remembered"), "the title that was kept is put back");
    assert_eq!(heading, "Code Word Remembered", "and the head of the pane is called by it, not by the agent's name");

    // The agent says a title again: it is the agent's, and it is what the next opening finds.
    titled(cx, &second, "Renamed Thread");
    assert_eq!(named(cx, &second).1.as_deref(), Some("Renamed Thread"));
    let (_third_session, third) = pane(93, cx);
    opens(cx, &third, "Cursor Agent", "s-1");
    assert_eq!(named(cx, &third).1.as_deref(), Some("Renamed Thread"));
}

#[gpui_kit::test]
fn a_title_is_for_the_agent_and_the_session_that_said_it_and_for_no_other(cx: &mut TestAppContext) {
    let _titles = crate::thread_usage::use_test_dir("thread-titles-others");
    let (_session, first) = pane(94, cx);
    opens(cx, &first, "Claude Code", "s-1");
    titled(cx, &first, "AMBER-7 code word");

    // Another session of the same agent, and the same id of another agent: each is its own conversation.
    let (_other_session, other) = pane(95, cx);
    opens(cx, &other, "Claude Code", "s-2");
    assert_eq!(named(cx, &other), ("Claude Code".to_string(), None));
    let (_another_session, another) = pane(96, cx);
    opens(cx, &another, "Codex", "s-1");
    assert_eq!(named(cx, &another), ("Codex".to_string(), None));
    // A Thread with no session known (the agent has not begun one) is called by the agent.
    let (_bare_session, bare) = pane(97, cx);
    hear(cx, &bare, &[Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }]);
    assert_eq!(named(cx, &bare), ("Claude Code".to_string(), None));
}

#[gpui_kit::test]
fn a_title_that_the_agent_says_while_a_session_loads_is_not_replaced_by_the_one_that_was_kept(cx: &mut TestAppContext) {
    let _titles = crate::thread_usage::use_test_dir("thread-titles-wins");
    let (_first_session, first) = pane(98, cx);
    opens(cx, &first, "Codex", "s-1");
    titled(cx, &first, "Old name");

    // Codex says its title again when it loads: what it says is what shows, and what it says is what is kept.
    let (_second_session, second) = pane(99, cx);
    hear(
        cx,
        &second,
        &[
            Event::Reset,
            Event::Titled { title: Some("New name".into()) },
            Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) },
        ],
    );
    assert_eq!(named(cx, &second).1.as_deref(), Some("New name"));
    let (_third_session, third) = pane(100, cx);
    opens(cx, &third, "Codex", "s-1");
    assert_eq!(named(cx, &third).1.as_deref(), Some("New name"));
}

#[gpui_kit::test]
fn a_window_that_names_no_folder_to_keep_titles_in_keeps_none(cx: &mut TestAppContext) {
    // No guard: a test that names no folder keeps nothing and finds nothing, so a title said in one test is never read by another.
    let (_first_session, first) = pane(101, cx);
    opens(cx, &first, "Cursor Agent", "s-1");
    titled(cx, &first, "A title that nobody keeps");
    let (_second_session, second) = pane(102, cx);
    opens(cx, &second, "Cursor Agent", "s-1");
    assert_eq!(named(cx, &second), ("Cursor Agent".to_string(), None));
}

#[gpui_kit::test]
fn a_thread_that_went_on_with_another_agent_keeps_its_own_title_and_not_the_one_kept_for_the_new_agents_session(cx: &mut TestAppContext) {
    // Mended at the merge of r164 (`thread_titles` of fix175 met `across` of fix176): each was right alone, and together a trip to the agent's own
    // screen and back, or a window that is opened again, put the name that the new agent gave its session after the pointer over the Thread's title.
    let _titles = crate::thread_usage::use_test_dir("thread-titles-carried");
    // The third agent named its session after the pointer, and the window wrote that down under the agent and the session.
    let (_first_session, first) = pane(103, cx);
    opens(cx, &first, "OpenCode", "s-3");
    titled(cx, &first, "Continue Codex handoff");

    // The same session opens in the Thread that went on with it, which carries the title that it had.
    let (_second_session, second) = pane(104, cx);
    cx.update(|cx| second.update(cx, |terminal, _| terminal.carries_title(Some("Arithmetic".into()))));
    opens(cx, &second, "OpenCode", "s-3");
    let (heading, told) = named(cx, &second);
    assert_eq!(heading, "Arithmetic", "the Thread is called by its own title");
    // Mended again at the merge of r168 to the NEW fact (`fix179` t2, b700): a Thread that carries a title neither writes down nor puts back what the
    // new agent called its session (`keep_thread_title` stands aside), so nothing is put over the carried title; the name stays in the agent's own files.
    assert_eq!(told, None, "a Thread that carries its own title has nothing put back over it: the agent's name for its session stays the agent's");

    // A Thread that never went on takes what was kept, as before.
    let (_third_session, third) = pane(105, cx);
    opens(cx, &third, "OpenCode", "s-3");
    assert_eq!(named(cx, &third).0, "Continue Codex handoff");
}
