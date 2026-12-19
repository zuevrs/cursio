//! What a Thread keeps of the words that were said into a call once the book of messages has let go of them (`ChatLog::spoken_turn`, `sends_look`): that the turn it goes on in began from them, whatever
//! has become of the call since. The words are handed over by the road that a conversation uses (`say_by_voice_as`), the program of the pane is told by hand, and no agent runs and no call is on:
//! nothing here asks a call anything, for the answer is the Thread's own.

use super::send_recovery::{line_says, send_with};
use super::*;
use crate::chat::How;
use crate::session::{Attempt, Outcome};
use crate::voice::turns::{Delivery, Refusal};

fn hello(session: &str) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn queued(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

fn working() -> Event {
    Event::Working { doing: Some("reading".into()), secs: 2 }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

/// What the program of an agent tells while a turn of the person's typed words is at work.
fn at_work(session: &str) -> Vec<Event> {
    vec![hello(session), user("typed first"), Event::Started, working()]
}

fn said(cx: &mut TestAppContext, view: &Entity<ChatView>, words: &str, delivery: Delivery) -> Result<Attempt, Refusal> {
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_as(words, false, delivery, cx)))
}

/// The program of the pane tells `events`, and the window looks at its rows as it does when the Thread changes.
fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .expect("the window is open");
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, words, &[], window, cx))).expect("the window is open");
}

/// Whether the turn that the Thread goes on in began from words that were said into a call.
fn asked(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> bool {
    terminal.read_with(cx, |terminal, _| terminal.spoken_turn())
}

#[gpui_kit::test]
fn the_turn_that_began_from_words_said_into_a_call_stays_the_spoken_ones_when_a_tool_comes_after_everything_else_is_over(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("spoken-rows-end");
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello("spoken-end")]);
    assert!(!asked(cx, &terminal), "nothing was said into a call");
    said(cx, &view, "check the notes", Delivery::Turn).expect("the words went");
    tell(cx, handle, &terminal, &view, &[user("check the notes"), Event::Started]);
    assert!(asked(cx, &terminal), "the Thread shows the words, and the book lets go of them: the Thread keeps what they were said by");
    tell(cx, handle, &terminal, &view, &[working()]);
    assert!(asked(cx, &terminal));
    tell(cx, handle, &terminal, &view, &[done()]);
    assert!(asked(cx, &terminal), "the turn is over, and a tool that the agent asks for a little after it is the turn's all the same");
    // A message that the person types begins the next turn, and what it asks is asked in writing.
    type_in(cx, handle, &view, "now the lexer");
    tell(cx, handle, &terminal, &view, &[user("now the lexer"), Event::Started]);
    assert!(!asked(cx, &terminal), "a fresh typed turn is not the spoken one");
}

#[gpui_kit::test]
fn words_said_for_a_place_behind_a_turn_are_the_spoken_turn_only_when_the_agent_takes_them_up(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("spoken-rows-queued");
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work("spoken-queued"));
    said(cx, &view, "also check the logs", Delivery::Queue).expect("the words went behind the turn");
    tell(cx, handle, &terminal, &view, &[queued("also check the logs")]);
    assert!(!asked(cx, &terminal), "they wait: the turn that goes on is the typed message's");
    // A line that waits after them (written in another window of the same Thread) does not take their place or their name.
    tell(cx, handle, &terminal, &view, &[queued("and a typed one")]);
    assert!(!asked(cx, &terminal));
    tell(cx, handle, &terminal, &view, &[done(), Event::Started]);
    assert!(asked(cx, &terminal), "the agent took the spoken words up as the next turn");
    tell(cx, handle, &terminal, &view, &[done(), Event::Started]);
    assert!(!asked(cx, &terminal), "and the typed line after them as the one after it");
}

#[gpui_kit::test]
fn words_that_never_left_or_were_taken_back_are_not_the_turn_of_the_message_that_comes_in_their_place(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("spoken-rows-refused");
    {
        // The line says that they never left: nothing shows them, and the message that the person types stands at the first place.
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello("spoken-lost")]);
        let attempt = said(cx, &view, "check the notes", Delivery::Turn).expect("the words went");
        cx.update_window(handle, |_, _, cx| line_says(&terminal, attempt, Outcome::NotSent, cx)).expect("the window is open");
        type_in(cx, handle, &view, "typed instead");
        tell(cx, handle, &terminal, &view, &[user("typed instead"), Event::Started]);
        assert!(!asked(cx, &terminal), "the first row is the typed message's");
    }
    {
        // The person takes them back before their turn: the typed line that is put where they stood is its own.
        let (_guard, handle, terminal, view) = chat_window(cx, true, at_work("spoken-back"));
        said(cx, &view, "also check the logs", Delivery::Queue).expect("the words went behind the turn");
        tell(cx, handle, &terminal, &view, &[queued("also check the logs")]);
        tell(cx, handle, &terminal, &view, &[Event::Unqueued { at: 0 }, done()]);
        type_in(cx, handle, &view, "typed in its place");
        tell(cx, handle, &terminal, &view, &[user("typed in its place"), Event::Started]);
        assert!(!asked(cx, &terminal), "a name is of a row, and the row of the words that went is gone");
    }
}

#[gpui_kit::test]
fn a_session_that_is_told_again_keeps_the_spoken_turn_and_another_conversation_of_the_pane_is_not_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("spoken-rows-replay");
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello("spoken-first")]);
    said(cx, &view, "check the notes", Delivery::Turn).expect("the words went");
    tell(cx, handle, &terminal, &view, &[user("check the notes"), Event::Started]);
    assert!(asked(cx, &terminal));
    // Another window comes up over the same Thread and the agent tells the whole session again: the rows are made again, and the same messages are told in the same order.
    let replay = [Event::Reset, hello("spoken-first"), user("check the notes"), Event::Said { text: "ok".into(), fresh: true }, Event::Resumed { loaded: true, told: 2 }];
    tell(cx, handle, &terminal, &view, &replay);
    assert!(asked(cx, &terminal), "the turn that went on through the telling is the one that was said into a call, as it was");
    // A message that is typed after it begins the next turn.
    tell(cx, handle, &terminal, &view, &[done()]);
    type_in(cx, handle, &view, "typed after");
    tell(cx, handle, &terminal, &view, &[user("typed after"), Event::Started, done()]);
    assert!(!asked(cx, &terminal), "a message after the replay is its own turn");
    // The same pane goes on in another conversation: what was said in the first is not counted against the rows of this one, and its first message is the other conversation's.
    said(cx, &view, "and the logs", Delivery::Turn).expect("the words went");
    tell(cx, handle, &terminal, &view, &[Event::Reset, hello("spoken-second"), user("something else"), Event::Started]);
    assert!(!asked(cx, &terminal), "the book names no message of the first conversation among the rows of the second");
}
