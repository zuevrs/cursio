//! A window that is chosen, lent, and then closed or replaced, at the strip: the strip's yes is for the window as the person chose it (its number and its app), the strip is told when the window
//! is lost, and nothing is lent again until the person chooses a window and says yes again. Over a real assembly with a stand-in window: no window, screen, key or permission of a computer is
//! touched.

use super::*;
use crate::screen::attended_host::tests::{Opened, THREAD, initialize, opened};
use crate::screen::attended_ui::Controller as _;

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

fn inline() -> Runner {
    Arc::new(|job| job())
}

/// The window that the stand-in has at number 7, as a list drew it.
fn window() -> ui::Scope {
    ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() }
}

struct Scene {
    open: Opened,
    strip: Arc<Own>,
    bridge: Arc<Bridge>,
}

fn scene() -> Scene {
    let open = opened();
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let bridge = Bridge::new(open.live.clone(), strip.clone(), inline());
    Scene { open, strip, bridge }
}

impl Scene {
    /// The person chooses the window and presses Show: what the strip asks of the controller.
    fn show(&self, scope: ui::Scope) -> ui::Request {
        let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
        let mut strip = self.strip.0.locked();
        strip.choose(THREAD, recipient, scope, ui::Asked::Person).expect("a window may be chosen");
        strip.intend(ui::Intent::Share).expect("the share asks")
    }

    fn step(&self) -> ui::Step {
        self.strip.0.locked().step().clone()
    }

    fn lent(&self) -> bool {
        self.open.live.controller().lease_of(THREAD).is_some()
    }

    fn armed(&self) -> bool {
        self.open.machine.said().iter().any(|line| line.starts_with("arm "))
    }
}

#[test]
fn a_yes_for_a_window_of_an_app_that_no_longer_has_the_number_is_told_to_the_strip_in_words_and_nothing_is_lent() {
    let scene = scene();
    // The list showed a window of Safari at that number; what has the number now is the stand-in's window, of Notes.
    scene.bridge.request(scene.show(ui::Scope::Window { id: 7, app: "Safari".to_string(), title: "Notes".to_string() }));

    assert!(matches!(scene.step(), ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_))), "{:?}", scene.step());
    assert!(!scene.lent(), "nothing is lent");
    assert!(!scene.armed(), "and the platform was not armed: {:?}", scene.open.machine.said());
}

#[test]
fn what_a_window_was_called_when_the_list_was_drawn_is_no_word_of_which_window_it_is() {
    let scene = scene();
    scene.bridge.request(scene.show(ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "A page that was open a minute ago".to_string() }));

    assert!(matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());
    assert!(scene.lent() && scene.armed());
}

#[test]
fn the_right_to_work_is_asked_of_the_window_as_it_was_chosen_too() {
    let scene = scene();
    scene.bridge.request(scene.show(window()));
    assert!(scene.lent());

    // The window that has the number is another app's by the time that the person says that it may be worked: the look that was lent is not turned into work for it, and is not left lent.
    *scene.open.machine.picks.locked() =
        Ok(crate::screen::attended::Picked { window: "w2".to_string(), generation: "g2".to_string(), app: "Safari".to_string(), title: "Notes".to_string() });
    scene.bridge.request(ui::Request::Work { scope: window() });

    assert!(!scene.lent(), "the look was not left lent for a yes that did not come to be");
    assert!(!scene.open.machine.said().iter().any(|line| line.contains(" acts=true ")), "nothing was armed to act: {:?}", scene.open.machine.said());
}

#[test]
fn a_window_that_is_lost_ends_the_share_on_the_strip_as_a_window_that_was_closed_and_nothing_is_lent_until_the_person_says_yes_again() {
    let scene = scene();
    scene.bridge.request(scene.show(window()));
    assert!(matches!(scene.step(), ui::Step::Live(_)) && scene.lent(), "{:?}", scene.step());
    let arms = scene.open.machine.said().iter().filter(|line| line.starts_with("arm ")).count();

    // Nothing is asked of the window: the platform says that it is gone, and the lease ends at the tick.
    *scene.open.machine.window_lost.locked() = Some("the window was closed".to_string());
    scene.open.live.poll();
    assert!(matches!(scene.step(), ui::Step::Ended(ref ended) if ended.why == ui::EndWhy::WindowGone), "{:?}", scene.step());
    assert!(!scene.lent());
    scene.open.live.poll();
    assert!(!scene.lent(), "nothing is lent in its place");
    assert_eq!(scene.open.machine.said().iter().filter(|line| line.starts_with("arm ")).count(), arms, "and nothing was armed");

    // The person chooses a window and says yes again: the platform is on the window that is there now.
    *scene.open.machine.window_lost.locked() = None;
    scene.bridge.request(scene.show(window()));
    assert!(matches!(scene.step(), ui::Step::Live(_)) && scene.lent(), "{:?}", scene.step());
}
