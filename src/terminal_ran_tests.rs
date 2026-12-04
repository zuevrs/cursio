//! What the agent's word about the level that its last turn ran at does to the pane (`build203_claude_level_in_force`, item 1): the pane keeps it with the pick that the Thread had when it came,
//! a later word replaces it, and none takes it back. The pane alone: nothing is started, and the server says what the tests say it says, as in `terminal_info_tests`.

use super::*;
use crate::chat::Event;
use crate::chat_options::Ran;
use crate::testkit::chat_options::fixtures;
use crate::theme::{Appearance, Theme};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A terminal that is attached to nothing.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// The server's word on the level that the turn ran at.
fn told(cx: &mut TestAppContext, terminal: &Entity<Terminal>, level: Option<&str>) {
    let incoming = Incoming::Ran(level.map(str::to_string));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![incoming], cx)));
    cx.run_until_parked();
}

fn kept(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<Ran> {
    cx.update(|cx| terminal.read(cx).ran().cloned())
}

/// The Thread of Claude Code, with its pick of effort at `pick` (the stand-in's own words, as the fixture of the adapter has them). A pane has the log of a Thread only after a `Reset`.
fn thread(cx: &mut TestAppContext, terminal: &Entity<Terminal>, pick: &str) {
    let mut items = fixtures::learned(&fixtures::claude_code());
    items.iter_mut().find(|item| item.id == "effort").expect("the adapter has an option of effort").current = pick.into();
    let hello = Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, hello, Event::Settings { items }], cx)));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_pane_has_no_word_of_a_level_until_its_agent_says_one_and_none_takes_it_back(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7500, cx);
    assert_eq!(kept(cx, &terminal), None);
    told(cx, &terminal, Some("max"));
    // No Thread, so no pick to hold the word against: the pane keeps the word and says there was none.
    assert_eq!(kept(cx, &terminal), Some(Ran { level: "max".into(), pick: None }));
    told(cx, &terminal, Some("low"));
    assert_eq!(kept(cx, &terminal), Some(Ran { level: "low".into(), pick: None }), "a later turn's word replaces it");
    told(cx, &terminal, None);
    assert_eq!(kept(cx, &terminal), None, "a turn that said none takes the earlier word back");
}

#[gpui_kit::test]
fn the_word_is_kept_with_the_pick_the_thread_had_when_it_came_and_a_later_pick_does_not_change_that(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7501, cx);
    thread(cx, &terminal, "low");
    told(cx, &terminal, Some("max"));
    assert_eq!(kept(cx, &terminal), Some(Ran { level: "max".into(), pick: Some("low".into()) }), "the turn ran at max under a pick of low");
    // The person picks another level: the word still says what it was made under, which is how the chip knows that it is no verdict on the new pick.
    thread(cx, &terminal, "high");
    assert_eq!(kept(cx, &terminal), Some(Ran { level: "max".into(), pick: Some("low".into()) }));
    // Under a pick that is no level (`default`) the word is kept with none.
    thread(cx, &terminal, "default");
    told(cx, &terminal, Some("high"));
    assert_eq!(kept(cx, &terminal), Some(Ran { level: "high".into(), pick: None }));
}
