//! Who the tab's card says said the last sentence (`build80_thread_first_seams`, u1): the agent of that sentence, also when the Thread went on
//! with another agent after it and the new one has said nothing yet. The card's name over a sentence is one a person reads as "this is what
//! Alpha said", so it must not turn into Beta's the moment the pane is given to Beta.

use super::*;
use crate::chat::{Event, How};
use crate::session::Session;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::TestAppContext;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: None }
}

fn turn(ask: &str, answer: &str) -> Vec<Event> {
    vec![
        Event::User { text: ask.into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: answer.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn the_last_sentence_is_told_by_the_agent_that_said_it_and_not_by_the_one_the_thread_is_with_now(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let session = Session::connect(false).expect("a server inside the test");
    let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(3) };
    let theme = Theme::new(crate::theme::Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::init(cx);
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
        session.unregister(info.id);
        let mut events = vec![Event::Reset, hello("Alpha")];
        events.extend(turn("go", "Alpha wrote the first part."));
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        let (sentence, who) = last_text(terminal.read(cx)).expect("a sentence was said");
        assert!(sentence.contains("first part"), "the sentence: {sentence}");
        assert_eq!(who, "Alpha", "an agent that is the Thread's own is the one that said it");
        // Another agent comes up in the same log and has said nothing: the sentence is still Alpha's.
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Beta")], cx));
        let (sentence, who) = last_text(terminal.read(cx)).expect("the sentence stays");
        assert!(sentence.contains("first part"), "the sentence: {sentence}");
        assert_eq!(who, "Alpha", "the new agent has not said it");
        // It says something of its own: the last sentence is its.
        terminal.update(cx, |terminal, cx| terminal.hears(&turn("and now", "Beta wrote the second part."), cx));
        let (sentence, who) = last_text(terminal.read(cx)).expect("a newer sentence");
        assert!(sentence.contains("second part"), "the sentence: {sentence}");
        assert_eq!(who, "Beta");
    });
}
