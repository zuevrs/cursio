//! A cut of the pointer is no title (`fix181_agents_by_hand`, t3, b715).
//!
//! The owner found it in a trial window: after a quiet switch (the Thread went on with another agent and the pointer waits for his first words) the
//! tab, the list of tabs, the window's title and the head of the Thread said `You are continuing work that was started in omp, in /Users/ann Read the
//! h…`. An agent that names a session after its first message takes the first words of it, and the first message of such a Thread is the pointer. The
//! rule that kept the pointer's name from being the Thread's title knew one form of it (`Continue Claude Code handoff`: a word of going on and the word
//! handoff) and let a cut of the message through as soon as the person had said a word of their own. What is a pointer is what `handoff::carried_from`
//! reads, in the messages that this Thread's switch made, and a title that is a cut of one of them is no title. A message of the person's own that
//! merely begins with the same words is none of those, and is still a title.

use super::*;
use crate::handoff::quiet_prelude;

/// What an agent that names a session after its first message makes of it: its first `chars` letters and an ellipsis.
fn cut_of(message: &str, chars: usize) -> String {
    let first: String = message.chars().take(chars).collect();
    format!("{}\u{2026}", first.trim_end())
}

/// A Thread of Alpha that went on with Beta and has not been spoken to yet (the quiet switch): the pointer waits for the person's first words, the Thread
/// has no title, and Beta is up with the session `session`. The words that go in front of the person's first message.
fn gone_on_quietly(cx: &mut TestAppContext, id: u32, session: &str) -> (Session, Entity<Terminal>, String) {
    let (connection, terminal) = switched(cx, id, None);
    let prelude = quiet_prelude(&pointer());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.waits_with_pointer(&prelude, cx)));
    hear(cx, &terminal, &up("Beta", session));
    (connection, terminal, prelude)
}

fn heading_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> String {
    cx.update(|cx| terminal.read(cx).heading())
}

#[gpui_kit::test]
fn a_cut_of_the_pointer_is_no_title_before_the_person_spoke_or_after(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("pointer-title-quiet");
    let (_session, terminal, prelude) = gone_on_quietly(cx, 7600, "p3-quiet");
    let cut = cut_of(&pointer(), 77);
    assert!(pointer().starts_with(cut.trim_end_matches('\u{2026}')), "the stand-in cuts the message where an agent does");
    // The person's first words go with the pointer in ONE message, and the agent names the session after the whole of it.
    hear(cx, &terminal, &[user(&format!("{prelude}\n\nfix the lexer")), Event::Started]);
    titled(cx, &terminal, &cut);
    assert_eq!(title_of(cx, &terminal), None, "before the person said a word of their own it was never taken");
    hear(cx, &terminal, &[said("Done."), done()]);
    // The person's second message is a plain one, and the agent names the session again, still after the first message.
    hear(cx, &terminal, &[user("and the parser?"), Event::Started]);
    titled(cx, &terminal, &cut);
    assert_eq!(title_of(cx, &terminal), None, "a cut of the pointer is no title, whatever the person said since");
    for chars in [24, 40, 60, 90, 120, 160, 400] {
        titled(cx, &terminal, &cut_of(&pointer(), chars));
        assert_eq!(title_of(cx, &terminal), None, "a cut at {chars} letters");
    }
    assert_eq!(heading_of(cx, &terminal), "Beta", "the head, the tab and the rail call the Thread by its agent while it has no title");
    // A title that is one is taken after it, as it always was.
    titled(cx, &terminal, "Lexer fixes");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Lexer fixes"));
    assert_eq!(heading_of(cx, &terminal), "Lexer fixes");
}

#[gpui_kit::test]
fn a_cut_of_the_pointer_is_not_kept_for_the_session_and_a_title_is(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("pointer-title-kept");
    let (_session, terminal, prelude) = gone_on_quietly(cx, 7601, "p3-kept");
    hear(cx, &terminal, &[user(&format!("{prelude}\n\nfix the lexer")), Event::Started]);
    hear(cx, &terminal, &[Event::Titled { title: Some(cut_of(&pointer(), 77)) }]);
    assert_eq!(crate::thread_titles::recall("Beta", "p3-kept"), None, "what the agent made of the pointer is the name of the session for nobody");
    hear(cx, &terminal, &[Event::Titled { title: Some("Lexer fixes".into()) }]);
    assert_eq!(crate::thread_titles::recall("Beta", "p3-kept").as_deref(), Some("Lexer fixes"), "a title is kept, as it was");
}

#[gpui_kit::test]
fn a_cut_that_an_older_cursio_kept_for_the_session_is_not_put_back(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("pointer-title-older");
    // The file of the titles that an older Cursio wrote holds the cut under the session.
    crate::thread_titles::remember("Beta", "p3-older", &cut_of(&pointer(), 77));
    let (_session, terminal, prelude) = gone_on_quietly(cx, 7602, "p3-older");
    assert_eq!(title_of(cx, &terminal), None, "the person has not spoken yet");
    hear(cx, &terminal, &[user(&format!("{prelude}\n\nfix the lexer")), Event::Started, said("Done."), done(), user("and the parser?"), Event::Started]);
    // The session is loaded again (a window that is opened again, the head's `>_` and back): the title that was kept for it is asked for once more.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.title_tried = None;
            terminal.keep_thread_title(None, cx);
        })
    });
    assert_eq!(title_of(cx, &terminal), None, "the person has spoken since, and the cut is still no title");
    assert_eq!(heading_of(cx, &terminal), "Beta");
    // The Thread's log is where a kept title is put (`keep_thread_title`), and the sheets and the rows above read it from there.
    let logged = cx.update(|cx| terminal.read(cx).chat().and_then(|log| log.title.clone()));
    assert_eq!(logged, None, "the cut that was kept is not put back as the title of the Thread's log either");
}

#[gpui_kit::test]
fn a_thread_that_was_filed_with_a_cut_of_the_pointer_for_its_title_is_called_by_its_agent_again(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("pointer-title-filed");
    // What an older Cursio filed under the session: the card of the pointer above it and the cut for the Thread's title.
    let card = Item::User { text: pointer(), queued: false, files: Vec::new() };
    let kept = crate::chat_kept::Kept { title: Some(cut_of(&pointer(), 77)), pointer: None, stale: None, carried: Vec::new(), rows: vec![(card, String::new())] };
    crate::testkit::chat_kept::save("p3-filed", &kept).expect("the rows above are filed");
    let (_connection, terminal) = pane(7603, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.resumes("p3-filed".to_string())));
    hear(cx, &terminal, &[Event::Reset]);
    hear(cx, &terminal, &up("Beta", "p3-filed"));
    assert_eq!(title_of(cx, &terminal), None, "a cut of the pointer is not the title that the Thread had");
    assert_eq!(heading_of(cx, &terminal), "Beta");
}

#[gpui_kit::test]
fn a_persons_own_message_that_begins_with_the_same_words_still_gives_the_thread_a_title(cx: &mut TestAppContext) {
    let _titles = crate::testkit::thread_usage::use_test_dir("pointer-title-own");
    let own = "You are continuing work that was started in a new job, and I need a CV that says so. Please begin with the skills.";
    assert!(crate::handoff::carried_from(own).is_none(), "words of the person's: no message of a switch");
    // A Thread that never went on.
    let (_first, terminal) = pane(7604, cx);
    hear(cx, &terminal, &up("Beta", "p3-own"));
    hear(cx, &terminal, &[user(own), Event::Started]);
    let cut = cut_of(own, 77);
    titled(cx, &terminal, &cut);
    assert_eq!(title_of(cx, &terminal).as_deref(), Some(cut.as_str()), "a title that is made of the person's own words is a title");
    // And one that went on: the pointer's cut is none, the person's own words are.
    let (_second, quiet, prelude) = gone_on_quietly(cx, 7605, "p3-own-quiet");
    hear(cx, &quiet, &[user(&format!("{prelude}\n\nfix the lexer")), Event::Started, said("Done."), done(), user(own), Event::Started]);
    titled(cx, &quiet, &cut_of(&pointer(), 77));
    assert_eq!(title_of(cx, &quiet), None);
    titled(cx, &quiet, &cut);
    assert_eq!(title_of(cx, &quiet).as_deref(), Some(cut.as_str()));
}
