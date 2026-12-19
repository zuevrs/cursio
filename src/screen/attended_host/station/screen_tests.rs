//! A whole screen through the Go: the list offers the screens that the platform lends, a card for one is a yes to a look at that screen to the agent the card named and no other, and nothing of
//! it is ever worked. A screen that goes while it is lent ends the share and the task, in words that say so, and nothing is lent in its place. Over stand-ins for the platform and the agent: no
//! screen, window or agent runs.

use super::tests::{Scene, scene};
use super::*;
use crate::screen::attended::{self, Authority};
use crate::screen::attended_host::tests::{THREAD, initialize};
use crate::unpoisoned::Locked as _;

fn facts(agent: &str) -> ThreadFacts {
    ThreadFacts { agent: agent.to_string(), initialize: initialize(), a_person_is_at_it: true, pane: Some(11) }
}

fn screen(id: u32) -> ui::Scope {
    ui::Scope::Display { id, name: format!("Screen {id}") }
}

/// A Thread of a person with Claude in it, in front of them, over a platform that lends two screens.
fn lending() -> Scene {
    let scene = scene();
    scene.machine.lends(&[(1, "Main, 1440 x 900"), (2, "Screen 2, 2560 x 1440")]);
    scene.station.thread_began(THREAD, facts("claude"));
    scene.station.select(Some(THREAD));
    scene
}

/// The lease of the Thread that the controller holds, while the task is open.
fn lease() -> Option<String> {
    attended::live().and_then(|open| open.controller().lease_of(THREAD))
}

fn is_refused(scene: &Scene) -> bool {
    matches!(scene.step(), ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_)))
}

#[test]
fn the_list_offers_the_screens_that_the_platform_lends_in_its_order_and_none_where_it_lends_none() {
    let scene = scene();
    assert_eq!(scene.station.displays(), Vec::<ui::Scope>::new(), "a platform that lends no screen offers none");

    scene.machine.lends(&[(1, "Main, 1440 x 900"), (2, "Screen 2, 2560 x 1440")]);
    let offered = vec![ui::Scope::Display { id: 1, name: "Main, 1440 x 900".to_string() }, ui::Scope::Display { id: 2, name: "Screen 2, 2560 x 1440".to_string() }];
    assert_eq!(scene.station.displays(), offered);
    assert!(!scene.station.is_open() && scene.asked_of_the_platform() == 0, "a list of screens opens nothing and binds nothing");
}

#[test]
fn a_go_for_a_screen_lends_that_screen_for_a_look_to_the_agent_the_card_named_and_never_for_work() {
    let scene = lending();
    scene.station.request(scene.card_of(THREAD, "Claude", screen(2)));
    scene.settle();

    let ui::Step::Live(live) = scene.step() else { panic!("the share goes on: {:?}", scene.step()) };
    assert_eq!((live.scope, live.reach), (screen(2), ui::Reach::Look));
    let said = scene.machine.said();
    assert!(said.contains(&"pick_display 2".to_string()), "the screen that the person picked is the one that was bound: {said:?}");
    assert!(!said.iter().any(|line| line.starts_with("pick ")), "no window was picked in its place: {said:?}");
    assert!(said.iter().any(|line| line.starts_with(&format!("arm {THREAD} ")) && line.contains(" acts=false ")), "it was armed for a look: {said:?}");
    let held = attended::live().expect("window control is open").controller().state(THREAD).lent.expect("a screen is lent");
    assert_eq!((held.scope, held.authority), (attended::Scope::Display, Authority::View));

    // The right to work is asked of a screen as of a window, and a screen is never given it: the lease is the one that was made, and nothing is armed to act.
    let before = lease();
    scene.station.request(ui::Request::Work { scope: screen(2) });
    scene.settle();
    assert_eq!(lease(), before, "no other lease took its place");
    assert!(!scene.machine.said().iter().any(|line| line.contains(" acts=true ")), "nothing was armed to act: {:?}", scene.machine.said());
    assert!(matches!(scene.step(), ui::Step::Live(ref live) if live.reach == ui::Reach::Look), "{:?}", scene.step());
}

#[test]
fn a_card_for_a_screen_that_named_one_agent_is_no_yes_for_the_agent_that_the_thread_has_become() {
    let scene = lending();
    let card = scene.card_of(THREAD, "Claude Code", screen(1));
    scene.station.thread_began(THREAD, facts("codex"));
    scene.station.request(card);
    scene.settle();

    assert!(!scene.is_open() && !scene.station.is_open(), "the yes was for the agent that the card named");
    assert!(is_refused(&scene), "the strip says in words that nothing began: {:?}", scene.step());
    assert_eq!(scene.asked_of_the_platform(), 0, "no screen was bound or armed and no agent was bound");
}

#[test]
fn a_screen_that_is_not_there_when_the_person_says_yes_is_refused_in_words_and_no_other_screen_or_window_is_lent() {
    let scene = lending();
    *scene.machine.screen_picks.locked() = Err("the platform says that screen is not there".to_string());
    scene.station.request(scene.card_of(THREAD, "Claude", screen(2)));
    scene.settle();

    assert!(is_refused(&scene), "{:?}", scene.step());
    assert!(!scene.is_open() && lease().is_none(), "nothing is lent and the task is closed");
    let said = scene.machine.said();
    assert!(!said.iter().any(|line| line.starts_with("pick ") || line.starts_with("arm ")), "no window was bound and nothing was armed in its place: {said:?}");
    assert!(said.contains(&"pick_display 2".to_string()), "the screen that was chosen was asked for: {said:?}");
    assert_eq!(said.iter().filter(|line| line.starts_with("pick_display")).count(), 1, "and no other: {said:?}");
}

#[test]
fn a_screen_that_goes_while_it_is_lent_ends_the_share_and_the_task_in_words_that_say_so_and_nothing_takes_its_place() {
    let scene = lending();
    scene.station.request(scene.card_of(THREAD, "Claude", screen(2)));
    scene.settle();
    assert!(matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());

    // The platform says that the screen is gone, and the next tick of the poll ends the lease: nothing is asked of the agent for it, and the person is not told that a window was closed.
    *scene.machine.screen_lost.locked() = Some("the platform says that screen is gone".to_string());
    scene.station.poll();
    scene.settle();

    let ui::Step::Ended(ended) = scene.step() else { panic!("the share is over: {:?}", scene.step()) };
    assert_eq!(ended.why, ui::EndWhy::Lost("the platform says that screen is gone".to_string()), "a screen is told as the platform said it, and not as a window that was closed");
    assert!(!scene.is_open() && !scene.station.is_open(), "the task closed with it");
    assert!(lease().is_none());
    assert_eq!(scene.machine.said().iter().filter(|line| line.starts_with("pick_display")).count(), 1, "no screen was bound after it: {:?}", scene.machine.said());
}

#[test]
fn a_window_that_ends_as_gone_is_still_told_as_a_window_that_was_closed() {
    let scene = scene();
    scene.station.thread_began(THREAD, facts("claude"));
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    assert!(matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());

    // A lease of a window that ends as gone is told as a window that was closed, as it was before any screen was lent.
    attended::live().expect("window control is open").controller().signal(attended::Signal::WindowGone);
    scene.settle();
    let ui::Step::Ended(ended) = scene.step() else { panic!("the share is over: {:?}", scene.step()) };
    assert_eq!(ended.why, ui::EndWhy::WindowGone);
}
