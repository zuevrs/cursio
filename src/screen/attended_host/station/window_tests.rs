//! A window that is chosen, lent, and then closed or replaced, through the Go: the card says yes to the window as the person chose it (its number and its app), a window whose number another
//! app has come to have is not lent, and a window that is lost while it is lent ends the share and the task as a window that was closed, with nothing lent in its place until the person
//! chooses a window and says Go again. Over stand-ins for the platform and the agent: no window or agent runs.

use super::tests::{Scene, scene};
use super::*;
use crate::screen::attended;
use crate::screen::attended_host::tests::THREAD;

/// A Thread of a person with Claude in it, in front of them.
fn thread_in_front() -> Scene {
    let scene = scene();
    scene.thread(THREAD);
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

/// How often the platform was asked for something, by the word that it was asked in.
fn times(scene: &Scene, word: &str) -> usize {
    scene.machine.said().iter().filter(|line| line.starts_with(word)).count()
}

#[test]
fn a_window_that_is_lost_while_it_is_lent_ends_the_share_and_the_task_as_a_window_that_was_closed_and_a_new_go_is_needed() {
    let scene = thread_in_front();
    scene.go(THREAD);
    assert!(matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());
    let (picks, arms) = (times(&scene, "pick "), times(&scene, "arm "));

    // Nothing is asked of the window: the platform says that it is gone, and the next tick of the poll ends the lease.
    *scene.machine.window_lost.locked() = Some("the window was closed".to_string());
    scene.station.poll();
    scene.settle();
    scene.station.poll();
    scene.settle();

    let ui::Step::Ended(ended) = scene.step() else { panic!("the share is over: {:?}", scene.step()) };
    assert_eq!(ended.why, ui::EndWhy::WindowGone, "a window that is lost is told as a window that was closed");
    assert!(!scene.is_open() && !scene.station.is_open(), "the task closed with it");
    assert!(lease().is_none());
    assert_eq!((times(&scene, "pick "), times(&scene, "arm ")), (picks, arms), "no window was bound or armed in its place");

    // The person chooses a window and says Go again: a new task opens over the window that is there now, and that lease is not lost.
    *scene.machine.window_lost.locked() = None;
    scene.go(THREAD);
    assert!(matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());
    assert!(lease().is_some());
    scene.station.poll();
    scene.settle();
    assert!(lease().is_some() && matches!(scene.step(), ui::Step::Live(_)), "a window that is not lost keeps its lease: {:?}", scene.step());
}

#[test]
fn a_card_for_a_window_of_an_app_that_no_longer_has_the_number_is_refused_in_words_and_nothing_is_lent_in_its_place() {
    let scene = thread_in_front();
    let card = scene.card_of(THREAD, "Claude", ui::Scope::Window { id: 7, app: "Safari".to_string(), title: "Notes".to_string() });
    scene.station.request(card);
    scene.settle();

    assert!(is_refused(&scene), "the strip says in words that nothing began: {:?}", scene.step());
    assert!(!scene.is_open() && lease().is_none(), "nothing is lent and the task is closed");
    let said = scene.machine.said();
    assert!(!said.iter().any(|line| line.starts_with("arm ")), "nothing was armed: {said:?}");
    assert_eq!(times(&scene, "pick "), 1, "the number was asked for once and no other window was tried: {said:?}");
}

#[test]
fn what_a_window_was_called_when_the_list_was_drawn_is_no_word_of_which_window_it_is() {
    let scene = thread_in_front();
    let card = scene.card_of(THREAD, "Claude", ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "A page that was open a minute ago".to_string() });
    scene.station.request(card);
    scene.settle();

    assert!(matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());
    assert!(lease().is_some());
}
