//! A whole screen through the Go: the list offers the screens that the platform lends, the Go on the card of one asks for a picture of it for the person alone, and the press that follows the picture is
//! a yes to a look at that screen to the agent the card named and no other, and nothing of it is ever worked. A picture that is not the one that was kept, or is of a Thread that changed, is no yes. A
//! screen that goes while it is lent ends the share and the task, in words that say so, and nothing is lent in its place. Over stand-ins for the platform and the agent: no screen, window or agent runs.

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

/// The person chooses the screen `id` and presses Start showing on the card that warned them: the picture is made and the card shows it. Nothing is lent.
fn pressed_for_the_picture(scene: &Scene, id: u32) {
    scene.station.request(scene.card_of(THREAD, "Claude", screen(id)));
    scene.settle();
}

/// The person presses Start showing again, on the card that shows the picture: the yes.
fn said_yes(scene: &Scene) {
    scene.press(ui::Intent::Share);
}

/// The same two presses, for a screen that is lent at the end of them.
fn shown_the_screen(scene: &Scene, id: u32) {
    pressed_for_the_picture(scene, id);
    said_yes(scene);
}

/// Where the platform was first asked `start`, in what it was asked, in order.
fn at(said: &[String], start: &str) -> usize {
    said.iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("{start:?} was not asked: {said:?}"))
}

/// The yes that a request of the person makes, for the screen `id` and the picture `picture`, as the card makes it for the agent it names.
fn yes_to(picture: &str, id: u32) -> ui::Request {
    ui::Request::Grant {
        owner: THREAD.to_string(),
        recipient: ui::Recipient { agent: "Claude".to_string(), computer: None },
        scope: screen(id),
        picture: Some(picture.to_string()),
    }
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
    // MENDED to the new fact: the Go on the card of a screen asks for the picture, and the yes is the press that follows it.
    shown_the_screen(&scene, 2);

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
    // MENDED to the new fact: the screen is asked for at the yes, after the picture, and not at the first press.
    shown_the_screen(&scene, 2);

    assert!(is_refused(&scene), "{:?}", scene.step());
    assert!(!scene.is_open() && lease().is_none(), "nothing is lent and the task is closed");
    let said = scene.machine.said();
    assert!(!said.iter().any(|line| line.starts_with("pick ") || line.starts_with("arm ") || line.starts_with("confirm_screen")), "no window was bound, nothing was armed and no yes was made: {said:?}");
    assert!(said.contains(&"pick_display 2".to_string()), "the screen that was chosen was asked for: {said:?}");
    assert_eq!(said.iter().filter(|line| line.starts_with("pick_display")).count(), 1, "and no other: {said:?}");
}

#[test]
fn a_screen_that_goes_while_it_is_lent_ends_the_share_and_the_task_in_words_that_say_so_and_nothing_takes_its_place() {
    let scene = lending();
    shown_the_screen(&scene, 2);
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
    assert_eq!(*scene.machine.yes.locked(), None, "the person's yes went with the lease that it was made for");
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

#[test]
fn the_first_press_on_a_screen_makes_a_picture_for_the_person_after_the_warning_and_opens_and_lends_nothing() {
    let scene = lending();
    pressed_for_the_picture(&scene, 2);

    assert_eq!(scene.machine.said(), ["peek_display 2 warned=true"], "the picture was asked for once, of that screen, as one who was warned, and nothing else was done");
    assert!(!scene.is_open() && !scene.station.is_open() && lease().is_none(), "no assembly was opened and nothing is lent");
    assert!(scene.port.said().is_empty(), "no agent was bound");
    let ui::Step::Preview(card) = scene.step() else { panic!("the card is back, with the picture: {:?}", scene.step()) };
    assert!(card.notes.contains(&ui::Note::WholeDisplay), "and it is the card that warned them");
    let shown = card.picture.expect("the card shows the picture");
    assert_eq!((shown.id.as_str(), shown.width, shown.height, shown.png.as_slice()), ("p1.0000", 2, 1, &crate::screen::attended::stand_in::PEEK_PNG[..]));
}

#[test]
fn the_yes_to_a_screen_is_made_after_the_lease_is_armed_for_that_thread_that_lease_and_the_agent_of_the_thread_by_its_key() {
    let scene = lending();
    shown_the_screen(&scene, 2);

    let lease = lease().expect("the screen is lent");
    let said = scene.machine.said();
    let (peek, pick, arm, confirm) = (at(&said, "peek_display"), at(&said, "pick_display"), at(&said, "arm "), at(&said, "confirm_screen"));
    assert!(peek < pick && pick < arm && arm < confirm, "the picture, then the pick, then the lease armed, then the yes: {said:?}");
    assert_eq!(said[confirm], format!("confirm_screen p1.0000 {THREAD} {lease} claude"), "the yes names the picture, the Thread, the lease and the agent by the key of its card, not by the name that the card showed");
    assert_eq!(*scene.machine.yes.locked(), Some(("p1.0000".to_string(), THREAD.to_string(), lease, "claude".to_string())));
    assert_eq!(*scene.machine.shown.locked(), None, "one picture is one yes");
}

#[test]
fn a_picture_that_cannot_be_made_is_told_in_words_and_nothing_is_opened_or_asked() {
    let scene = lending();
    *scene.machine.peeks.locked() = Err("macOS has not let Cursio record the screen".to_string());
    pressed_for_the_picture(&scene, 2);

    let ui::Step::Ended(ended) = scene.step() else { panic!("the person is told: {:?}", scene.step()) };
    assert_eq!(ended.why, ui::EndWhy::Refused("macOS has not let Cursio record the screen".to_string()));
    assert_eq!(scene.machine.said(), ["peek_display 2 warned=true"], "nothing was bound, armed or said yes to");
    assert!(!scene.is_open() && lease().is_none());
}

#[test]
fn a_stop_before_the_picture_is_made_makes_none() {
    let scene = lending();
    scene.station.request(scene.card_of(THREAD, "Claude", screen(2)));
    scene.press(ui::Intent::Stop);

    assert!(scene.machine.said().iter().all(|line| !line.starts_with("peek_display")), "the person took the press back: {:?}", scene.machine.said());
    assert!(!scene.is_open() && lease().is_none());
}

#[test]
fn cancelling_the_card_that_shows_the_picture_takes_the_picture_back_and_a_late_yes_to_it_is_no_yes() {
    let scene = lending();
    pressed_for_the_picture(&scene, 2);
    assert!(scene.machine.shown.locked().is_some(), "the picture is kept for the yes");

    scene.press(ui::Intent::Cancel);
    assert_eq!(scene.step(), ui::Step::Idle, "the card is gone");
    assert_eq!(*scene.machine.shown.locked(), None, "and what was shown is taken back");
    assert!(scene.machine.said().iter().any(|line| line == "withdraw_screen"), "{:?}", scene.machine.said());

    // A press that still names that picture, from a card that was not drawn again, is not a yes: there is no card left for it to speak to.
    scene.station.request(yes_to("p1.0000", 2));
    scene.settle();
    assert_eq!(scene.step(), ui::Step::Idle, "{:?}", scene.step());
    assert!(scene.machine.said().iter().all(|line| !line.starts_with("pick_display") && !line.starts_with("arm ") && !line.starts_with("confirm_screen")), "{:?}", scene.machine.said());
    assert!(!scene.is_open() && lease().is_none());
}

#[test]
fn a_yes_that_names_another_picture_or_another_screen_is_no_yes_and_uses_up_the_picture_that_was_kept() {
    for (picture, id) in [("p9.other", 2), ("p1.0000", 1)] {
        let scene = lending();
        pressed_for_the_picture(&scene, 2);
        scene.station.request(yes_to(picture, id));
        scene.settle();

        assert!(is_refused(&scene), "{picture} of screen {id}: {:?}", scene.step());
        let said = scene.machine.said();
        assert!(said.iter().all(|line| !line.starts_with("pick_display") && !line.starts_with("arm ") && !line.starts_with("confirm_screen")), "{picture} of screen {id}: {said:?}");
        assert_eq!(*scene.machine.shown.locked(), None, "{picture} of screen {id}: what was kept is not good for another press");
        assert!(!scene.is_open() && lease().is_none());
    }
}

#[test]
fn an_agent_that_was_switched_after_the_picture_was_shown_is_given_no_screen_and_the_picture_is_taken_back() {
    let scene = lending();
    pressed_for_the_picture(&scene, 2);
    scene.station.thread_began(THREAD, facts("codex"));

    assert_eq!(*scene.machine.shown.locked(), None, "the picture was of what the Thread was before");
    scene.press(ui::Intent::Share);
    assert!(is_refused(&scene), "the card named the agent that went: {:?}", scene.step());
    assert!(scene.machine.said().iter().all(|line| !line.starts_with("pick_display") && !line.starts_with("confirm_screen")), "{:?}", scene.machine.said());
    assert!(!scene.is_open() && lease().is_none());
}

#[test]
fn a_thread_that_closes_after_the_picture_was_shown_takes_the_picture_back() {
    let scene = lending();
    pressed_for_the_picture(&scene, 2);
    scene.station.thread_ended(THREAD);

    assert_eq!(*scene.machine.shown.locked(), None);
    assert!(scene.machine.said().iter().any(|line| line == "withdraw_screen"), "{:?}", scene.machine.said());
}

#[test]
fn a_stop_takes_the_yes_to_a_screen_back_at_once_and_nothing_of_it_is_left() {
    let scene = lending();
    shown_the_screen(&scene, 2);
    assert!(scene.machine.yes.locked().is_some(), "the screen is looked at");

    scene.press(ui::Intent::Stop);
    scene.settle();
    let said = scene.machine.said();
    assert!(at(&said, "revoke") < said.iter().rposition(|line| line == "withdraw_screen").expect("the yes was taken back"), "the platform let go, then the yes went: {said:?}");
    assert_eq!(*scene.machine.yes.locked(), None);
    assert!(lease().is_none() && !scene.station.is_open(), "and the share and the task are over");
}

#[test]
fn a_go_for_a_window_asks_for_no_picture_and_makes_no_yes_to_a_screen() {
    let scene = scene();
    scene.station.thread_began(THREAD, facts("claude"));
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    assert!(matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());
    assert!(scene.machine.said().iter().all(|line| !line.starts_with("peek_display") && !line.starts_with("confirm_screen")), "{:?}", scene.machine.said());
}
