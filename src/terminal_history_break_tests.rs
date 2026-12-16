//! A Thread of another Computer whose link breaks while the agent's own session is being told to the window, rows and all (`Hearing::reconnected`, `Incoming::Reconnected`): when the link is
//! back the pane asks once for the whole telling, and the conversation is that telling and nothing of the half that was here, of what was still on the line when it broke, or of what came
//! before the program began again. The pane is made as the window makes it and nothing is started: every test says what the server would say.

use super::*;
use crate::chat::Event;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// What the window writes to the program to have it say its conversation again.
fn resend() -> Vec<u8> {
    chat::input_command(&chat::Input::Resend).into_bytes()
}

fn said(event: &Event) -> Incoming {
    Incoming::Chat(serde_json::to_string(event).expect("an event is words"))
}

fn hello() -> Event {
    Event::Hello { who: "Stand-in".into(), cwd: "/work/app".into(), ready: true, session: Some("sess-history".into()) }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn reply(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

/// The first `upto` words of the session as the agent tells it from its own file, from its beginning: the session has four rows, and seven words tell it.
fn telling(upto: usize) -> Vec<Incoming> {
    let words = [Event::Reset, hello(), Event::Loading { total: 4 }, user("first"), reply("one"), user("second"), reply("two")];
    words.iter().take(upto).map(said).collect()
}

/// The pane of a Computer's Thread, as the window makes it.
fn made(cx: &mut TestAppContext, id: u32) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    session.set_machine_for_test("far-box");
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, id, Some(PathBuf::from("/work/app")), None, 100, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, said: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(said, cx)));
    cx.run_until_parked();
}

/// How many times the window asked the program to tell its conversation again.
fn asked(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).written_bytes().iter().filter(|bytes| **bytes == resend()).count())
}

/// The messages and the answers of the conversation, in order, as the log describes them: what a person reads is these, whatever else the window says in between. A message that says
/// again what an earlier one said is described as `again` (`Fold`), and it is a row too: a telling that came twice would show in it.
fn rows(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    let all = cx.update(|cx| terminal.read(cx).chat().map(|log| log.describe()).unwrap_or_default());
    all.into_iter().filter(|row| row.starts_with("user") || row.starts_with("again") || row.starts_with("said")).collect()
}

fn reconnecting(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> bool {
    cx.update(|cx| terminal.read(cx).reconnecting)
}

const FOUR: [&str; 4] = ["user: first", "said: one", "user: second", "said: two"];

#[gpui_kit::test]
fn a_break_in_the_middle_of_the_history_is_mended_by_the_telling_from_the_start_and_no_row_is_twice(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7450);
    // The session is being told: its first two rows are here and the rest is on its way.
    hear(cx, &terminal, telling(5));
    assert_eq!(rows(cx, &terminal), ["user: first", "said: one"]);
    // The link breaks with a row of the old telling still on the line.
    hear(cx, &terminal, vec![Incoming::Reconnecting, said(&user("second"))]);
    assert!(reconnecting(cx, &terminal), "the pane knows that its link is being mended");
    assert_eq!(asked(cx, &terminal), 0, "nothing is asked of a program that cannot be reached");
    // The link is back, and one more word of the old telling comes after it.
    hear(cx, &terminal, vec![Incoming::Reconnected, said(&reply("late word of the old link"))]);
    assert!(!reconnecting(cx, &terminal));
    assert_eq!(asked(cx, &terminal), 1, "the program is asked once, when it can be");
    assert_eq!(rows(cx, &terminal), ["user: first", "said: one", "user: second"], "what is here stays until the program begins again, and what came after the ask is not taken");
    // The program tells the session again from its first row.
    hear(cx, &terminal, telling(7));
    assert_eq!(rows(cx, &terminal), FOUR, "the conversation is the session, each row once");
    assert_eq!(asked(cx, &terminal), 1, "and it is not asked again for what it told");
}

#[gpui_kit::test]
fn a_second_break_before_the_program_has_answered_asks_again_and_the_rows_are_still_the_session_once(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7451);
    hear(cx, &terminal, telling(4));
    hear(cx, &terminal, vec![Incoming::Reconnecting, Incoming::Reconnected]);
    assert_eq!(asked(cx, &terminal), 1);
    // The link breaks again before the program began: the first ask may have gone nowhere, so it is asked again.
    hear(cx, &terminal, vec![Incoming::Reconnecting, Incoming::Reconnected]);
    assert_eq!(asked(cx, &terminal), 2, "each mend asks");
    // The program answers both asks, one telling after the other.
    hear(cx, &terminal, telling(7));
    hear(cx, &terminal, telling(7));
    assert_eq!(rows(cx, &terminal), FOUR, "the second telling is the conversation and the first is not kept beside it");
}

#[gpui_kit::test]
fn a_pane_whose_program_has_said_nothing_is_not_asked_when_the_link_is_mended_and_hears_it_from_its_first_word(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7452);
    hear(cx, &terminal, vec![Incoming::Reconnecting, Incoming::Reconnected]);
    assert_eq!(asked(cx, &terminal), 0, "what is written to a program that never spoke is typed into whatever reads");
    hear(cx, &terminal, telling(5));
    assert_eq!(rows(cx, &terminal), ["user: first", "said: one"], "the program that begins at its beginning is heard from it");
}

#[gpui_kit::test]
fn a_pane_that_went_with_its_server_is_not_asked_and_keeps_what_it_showed_until_the_window_makes_it_again(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7453);
    hear(cx, &terminal, telling(7));
    hear(cx, &terminal, vec![Incoming::Reconnecting, Incoming::Lost]);
    assert!(!reconnecting(cx, &terminal), "a pane of a server that is gone is no longer being mended");
    assert!(cx.update(|cx| terminal.read(cx).lost), "it knows it is gone");
    assert_eq!(asked(cx, &terminal), 0, "the other server has nothing to tell of it");
    assert_eq!(rows(cx, &terminal), FOUR, "what the person was reading is still there to be read");
}
