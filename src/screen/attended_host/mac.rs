//! The Mac's adapter as the platform of an assembly: its door, and the host's side of it that no request can reach.

use crate::screen::attended_visual::{mac_driver::{MacSurfaceDriver, SurfaceFacts}, plan::{SurfaceAnchor, SurfaceError}};

pub(crate) fn surface_driver<'a>(
    anchor: &'a SurfaceAnchor, owner: Program, facts: &'a dyn Fn() -> Result<SurfaceFacts, SurfaceError>,
) -> MacSurfaceDriver<'a> {
    MacSurfaceDriver::new(anchor, owner, facts)
}

mod dispatch;
pub(super) use dispatch::batch;
use crate::screen::Program;
use crate::screen::attended::{PausedBy, Peek, Picked, Platform, Rect, Standing};
use crate::screen::attended_mac::{self, Grant, State, Target, Why};
use serde_json::Value;
#[cfg(test)]
use std::sync::Arc;

/// The adapter of this Mac. Its calls that wait for a request being served are the ones that `attended::Live` says a host makes off its interface thread.
pub struct MacPlatform;

impl Platform for MacPlatform {
    fn call(&self, request: &Value) -> Value {
        dispatch::call(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let bound = attended_mac::bind(window)?;
        Ok(Picked { window: bound.window, generation: bound.generation, app: bound.app, title: bound.title })
    }

    fn window_chosen(&self, window: u32, listed: Option<Program>) {
        attended_mac::choose_window(window, listed);
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        dispatch::MANUAL.store(false, std::sync::atomic::Ordering::SeqCst);
        attended_mac::arm(grant_of(thread, lease, picked, acts, seconds))
    }

    fn disarm(&self) {
        attended_mac::disarm();
    }

    fn disarm_to_replace(&self) {
        attended_mac::disarm_to_replace();
    }

    fn revoke(&self) {
        attended_mac::revoke();
    }

    fn allow_resume(&self) {
        attended_mac::allow_resume();
    }

    fn bring_forward(&self) -> Result<(), String> {
        attended_mac::bring_forward()
    }

    fn lent_app_in_front(&self) -> Option<bool> {
        attended_mac::lent_app_in_front()
    }

    fn standing(&self) -> Standing {
        let (state, escaped) = attended_mac::state_and_cause();
        if state == State::Paused(Why::Asked) && dispatch::MANUAL.load(std::sync::atomic::Ordering::SeqCst) {
            return Standing::Paused(PausedBy::Manual);
        }
        standing_of(state, escaped)
    }

    fn displays(&self) -> Vec<(u32, String)> {
        attended_mac::displays_to_lend()
    }

    fn pick_display(&self, display: u32) -> Result<Picked, String> {
        let bound = attended_mac::bind_display(display)?;
        Ok(Picked { window: bound.window, generation: bound.generation, app: bound.app, title: bound.title })
    }

    fn display_lost(&self) -> Option<String> {
        attended_mac::display_lost()
    }

    fn access_lost(&self) -> Option<String> {
        attended_mac::access_lost()
    }

    fn window_lost(&self) -> Option<String> {
        attended_mac::window_lost()
    }

    fn mark_left_behind(&self) -> Option<(String, Rect)> {
        attended_mac::mark_left_behind().map(|(lease, at)| (lease, place_of(at)))
    }

    fn mark_left_taken(&self, lease: &str) -> bool {
        attended_mac::mark_left_taken(lease)
    }

    /// The window as the system lists the windows on the screen now (the list `cursio screen windows` prints), where it is in it.
    fn window_place(&self, window: u32) -> Option<Rect> {
        let listed = crate::screen::windows_on_screen().ok()?;
        listed.iter().find(|each| each.id == window).map(|each| Rect { x: each.x, y: each.y, w: each.width, h: each.height })
    }

    fn peek_display(&self, display: u32, warned: bool) -> Result<Peek, String> {
        Ok(peek_of(attended_mac::peek_display(display, warned)?))
    }

    fn confirm_screen(&self, peek: &str, thread: &str, lease: &str, recipient: &str) -> Result<(), String> {
        attended_mac::confirm_screen(yes_of(peek, thread, lease, recipient))
    }

    fn withdraw_screen(&self) {
        attended_mac::withdraw_screen();
    }
}

/// Where the adapter drew a mark, as the host is given it: the place that the point told, in the points of the screens taken as one.
fn place_of(at: (f64, f64, f64, f64)) -> Rect {
    Rect { x: at.0, y: at.1, w: at.2, h: at.3 }
}

/// What the person is shown of a screen, as the host is given it: the word for the picture and the picture. Which screen it is of, and how the screens were set up, stay with the adapter, which
/// compares them with the lease at the yes.
fn peek_of(peek: attended_mac::Peek) -> Peek {
    Peek { id: peek.id, width: peek.width, height: peek.height, png: peek.png }
}

/// The person's yes to the picture they were shown, as the adapter is given it: for this Thread, this lease and this agent, and no other.
fn yes_of(peek: &str, thread: &str, lease: &str, recipient: &str) -> attended_mac::ScreenYes {
    attended_mac::ScreenYes { peek: peek.to_string(), thread: thread.to_string(), lease: lease.to_string(), recipient: recipient.to_string() }
}

/// What the person said yes to, as the adapter is given it: the lease the controller made, and the window or the screen and the generation that were picked. A screen is told from a window
/// by the word it is named with, and the adapter looks at it and never works it, whatever `acts` says.
fn grant_of(thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Grant {
    let (named, generation) = (picked.window.clone(), picked.generation.clone());
    let target = if attended_mac::is_display_token(&named) { Target::Display { display: named, generation } } else { Target::Window { window: named, generation } };
    Grant { thread: thread.to_string(), lease: lease.to_string(), target, acts, seconds }
}

/// Where the lease stands, as the host is told it. `escaped` says that it was Esc twice that took it back (`attended_mac::state_and_cause`): a lease that is not taken back has no
/// such cause, and the stop button is the cause of every other revoked one.
fn standing_of(state: State, escaped: bool) -> Standing {
    match state {
        State::Idle => Standing::Idle,
        State::Running => Standing::Running,
        State::Paused(Why::Asked) => Standing::Paused(PausedBy::Asked),
        State::Paused(Why::Manual) => Standing::Paused(PausedBy::Manual),
        State::Paused(Why::Focus) => Standing::Paused(PausedBy::Focus),
        State::Revoked if escaped => Standing::Escaped,
        State::Revoked => Standing::Revoked,
    }
}

/// The Mac's adapter over a made-up window, as the platform of an assembly in a test: it is asked, armed, taken back and read the way `MacPlatform` is, through the same `standing_of`,
/// and what is below it is the adapter with its interlock and its takeover, so that nothing of the real screen, the keys or the accessibility of this Mac is in it.
#[cfg(test)]
pub(super) struct Staged(pub(super) Arc<attended_mac::tests::Stage>);

#[cfg(test)]
impl Platform for Staged {
    fn call(&self, request: &Value) -> Value {
        self.0.call(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let bound = self.0.pick(window)?;
        Ok(Picked { window: bound.window, generation: bound.generation, app: bound.app, title: bound.title })
    }

    fn window_chosen(&self, window: u32, listed: Option<Program>) {
        self.0.choose(window, listed);
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        self.0.arm(grant_of(thread, lease, picked, acts, seconds))
    }

    fn disarm(&self) {
        self.0.disarm();
    }

    fn disarm_to_replace(&self) {
        self.0.disarm_to_replace();
    }

    fn revoke(&self) {
        self.0.revoke();
    }

    fn allow_resume(&self) {
        self.0.allow_resume();
    }

    fn standing(&self) -> Standing {
        let (state, escaped) = self.0.state_and_cause();
        standing_of(state, escaped)
    }

    fn displays(&self) -> Vec<(u32, String)> {
        self.0.displays()
    }

    fn pick_display(&self, display: u32) -> Result<Picked, String> {
        let bound = self.0.pick_display(display)?;
        Ok(Picked { window: bound.window, generation: bound.generation, app: bound.app, title: bound.title })
    }

    fn display_lost(&self) -> Option<String> {
        self.0.display_lost()
    }

    fn access_lost(&self) -> Option<String> {
        self.0.access_lost()
    }

    fn window_lost(&self) -> Option<String> {
        self.0.window_lost()
    }

    fn mark_left_behind(&self) -> Option<(String, Rect)> {
        self.0.mark_left_behind().map(|(lease, at)| (lease, place_of(at)))
    }

    fn mark_left_taken(&self, lease: &str) -> bool {
        self.0.mark_left_taken(lease)
    }

    fn peek_display(&self, display: u32, warned: bool) -> Result<Peek, String> {
        Ok(peek_of(self.0.peek(display, warned)?))
    }

    fn confirm_screen(&self, peek: &str, thread: &str, lease: &str, recipient: &str) -> Result<(), String> {
        self.0.confirm(yes_of(peek, thread, lease, recipient))
    }

    fn withdraw_screen(&self) {
        self.0.withdraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_adapter_says_of_the_lease_is_what_the_platform_says() {
        assert_eq!(standing_of(State::Idle, false), Standing::Idle);
        assert_eq!(standing_of(State::Running, false), Standing::Running);
        assert_eq!(standing_of(State::Paused(Why::Asked), false), Standing::Paused(PausedBy::Asked));
        assert_eq!(standing_of(State::Paused(Why::Manual), false), Standing::Paused(PausedBy::Manual));
        assert_eq!(standing_of(State::Paused(Why::Focus), false), Standing::Paused(PausedBy::Focus));
        assert_eq!(standing_of(State::Revoked, false), Standing::Revoked);
    }

    #[test]
    fn a_lease_that_escape_twice_took_back_is_told_apart_from_one_the_stop_button_took_back_and_nothing_else_has_that_cause() {
        assert_eq!(standing_of(State::Revoked, true), Standing::Escaped);
        assert_ne!(standing_of(State::Revoked, true), standing_of(State::Revoked, false));
        for state in [State::Idle, State::Running, State::Paused(Why::Asked), State::Paused(Why::Manual), State::Paused(Why::Focus)] {
            assert_eq!(standing_of(state, true), standing_of(state, false), "{state:?}: only a revoked lease says how it was taken back");
        }
    }

    #[test]
    fn the_grant_is_of_the_window_that_was_picked_and_the_lease_that_was_made() {
        let picked = Picked { window: "w1.7.1.2".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() };
        let grant = grant_of("thread-1", "lease-1", &picked, false, 90);
        assert_eq!((grant.thread.as_str(), grant.lease.as_str(), grant.acts, grant.seconds), ("thread-1", "lease-1", false, 90));
        assert!(matches!(&grant.target, Target::Window { window, generation } if window == "w1.7.1.2" && generation == "g1"));
    }

    #[test]
    fn a_screen_that_was_picked_is_granted_as_a_screen_and_a_window_as_a_window() {
        let screen = Picked { window: "d1.2".to_string(), generation: "c1.0123456789abcdef".to_string(), app: "Screen 2".to_string(), title: "2560 x 1440 points".to_string() };
        let grant = grant_of("thread-1", "lease-1", &screen, false, 90);
        assert!(matches!(&grant.target, Target::Display { display, generation } if display == "d1.2" && generation == "c1.0123456789abcdef"));
        let window = Picked { window: "w1.7.1.2".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() };
        assert!(matches!(grant_of("thread-1", "lease-1", &window, false, 90).target, Target::Window { .. }));
    }

    /// The made-up Mac, with a look at its main screen armed.
    fn looking_at_the_main_screen() -> (Arc<attended_mac::tests::Stage>, Staged) {
        let stage = Arc::new(attended_mac::tests::Stage::new());
        let platform = Staged(stage.clone());
        let picked = platform.pick_display(1).expect("the main screen is there");
        platform.arm("thread-1", "lease-1", &picked, false, 60).expect("a look at a screen is armed");
        (stage, platform)
    }

    #[test]
    fn the_screens_of_the_made_up_mac_are_listed_main_first_and_only_one_that_is_there_is_picked() {
        let stage = Arc::new(attended_mac::tests::Stage::new());
        let platform = Staged(stage.clone());
        let ids = |platform: &Staged| platform.displays().into_iter().map(|(id, _)| id).collect::<Vec<u32>>();
        assert_eq!(ids(&platform), [1], "the one screen that the made-up Mac has");

        // One to the left of the main one and one to its right: the main one is first, wherever it is numbered, and the others go from left to right.
        stage.plug_in_a_screen(7, -2560.0);
        stage.plug_in_a_screen(3, 1440.0);
        assert_eq!(ids(&platform), [1, 7, 3]);
        let mut names: Vec<String> = platform.displays().into_iter().map(|(_, name)| name).collect();
        assert!(names.iter().all(|name| !name.is_empty()), "each is named: {names:?}");
        let listed = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), listed, "and no two by the same name");

        let picked = platform.pick_display(7).expect("a screen that is there is picked");
        assert_eq!(picked.window, "d1.7", "by the number that the system gave it");
        assert!(platform.pick_display(9).is_err(), "a screen that is not there is not picked, and no other is picked in its place");
        assert_eq!(platform.display_lost(), None, "nothing is lent yet, so nothing is lost");
    }

    #[test]
    fn a_screen_is_looked_at_and_never_worked_and_each_way_of_losing_it_is_told_in_its_own_words() {
        let (stage, platform) = looking_at_the_main_screen();
        assert_eq!(platform.display_lost(), None, "a screen that is as it was is not lost");
        let picked = platform.pick_display(1).expect("the main screen is there");
        assert!(platform.arm("thread-1", "lease-2", &picked, true, 60).is_err(), "the adapter looks at a screen and never works it, whatever it is told");

        stage.plug_in_a_screen(2, 1440.0);
        let set_up_another_way = platform.display_lost().expect("a screen is lost when the screens are not set up as they were");

        let (stage, platform) = looking_at_the_main_screen();
        stage.swap_a_screen_for_another(1);
        let swapped = platform.display_lost().expect("a screen is lost when another monitor is on its cable");

        let (stage, platform) = looking_at_the_main_screen();
        stage.unplug_a_screen(1);
        let unplugged = platform.display_lost().expect("a screen is lost when it is unplugged");

        let (stage, platform) = looking_at_the_main_screen();
        stage.take_recording_away();
        let not_recorded = platform.display_lost().expect("a screen is lost when it may not be recorded");

        assert_eq!(swapped, set_up_another_way, "another monitor on the cable is a screen that is not set up as it was");
        assert!(unplugged != set_up_another_way && unplugged != not_recorded && set_up_another_way != not_recorded, "{unplugged:?}, {set_up_another_way:?}, {not_recorded:?}");
    }

    /// The made-up Mac, with a look at its window armed.
    fn looking_at_the_window() -> (Arc<attended_mac::tests::Stage>, Staged) {
        let stage = Arc::new(attended_mac::tests::Stage::new());
        let platform = Staged(stage.clone());
        let picked = platform.pick(attended_mac::tests::STAGE_WINDOW).expect("the window is there");
        platform.arm("thread-1", "lease-1", &picked, false, 60).expect("a look at a window is armed");
        (stage, platform)
    }

    #[test]
    fn a_window_that_is_gone_is_lost_once_it_has_been_missed_for_longer_than_a_moment_and_one_that_comes_back_is_not() {
        let (stage, platform) = looking_at_the_window();
        assert_eq!(platform.window_lost(), None, "a window that is there is not lost");

        // Off the screen for a moment, as when the person goes to another Space and back: the count begins when it is first missed and begins anew when it is seen again.
        stage.put_the_window_away(true);
        assert_eq!(platform.window_lost(), None, "the first time that it is missed");
        stage.wait(attended_mac::OFF_SCREEN_MS - 1);
        assert_eq!(platform.window_lost(), None, "and not yet for long enough");
        stage.put_the_window_away(false);
        assert_eq!(platform.window_lost(), None, "it is back");
        stage.wait(attended_mac::OFF_SCREEN_MS * 5);
        assert_eq!(platform.window_lost(), None, "a window that is on the screen is not lost however long ago it was missed");
        stage.put_the_window_away(true);
        assert_eq!(platform.window_lost(), None, "the count began anew");

        // Closed: it is not listed, and it stays so for longer than a moment.
        stage.close_the_window();
        stage.wait(attended_mac::OFF_SCREEN_MS);
        let closed = platform.window_lost().expect("a window that is missing for longer than a moment was closed");
        platform.disarm();
        assert_eq!(platform.window_lost(), None, "a lease that ended is not lost");

        // Another process has the number: told at once, and in other words, for it is another thing that has happened.
        let (stage, platform) = looking_at_the_window();
        stage.give_the_window_number_to_another_process();
        let taken = platform.window_lost().expect("a number that is another process's is a window that is not the one that was lent, and it is told at the first look");
        assert_ne!(taken, closed, "a window that was replaced is not told as one that was closed");
    }

    #[test]
    fn a_window_that_is_called_something_else_is_not_lost_and_a_number_that_is_another_apps_is() {
        let (stage, platform) = looking_at_the_window();
        stage.retitle_the_window("Another page, saved a moment ago");
        stage.wait(attended_mac::OFF_SCREEN_MS * 5);
        assert_eq!(platform.window_lost(), None, "its title is no word of which window it is");

        let (stage, platform) = looking_at_the_window();
        stage.give_the_window_number_to_another_app("Another App");
        assert!(platform.window_lost().is_some(), "and the app that has the number now is another one");
    }

    #[test]
    fn only_a_lease_of_a_window_is_lost_this_way_and_nothing_is_lost_when_nothing_is_lent() {
        let stage = Arc::new(attended_mac::tests::Stage::new());
        let platform = Staged(stage.clone());
        stage.close_the_window();
        stage.wait(attended_mac::OFF_SCREEN_MS * 5);
        assert_eq!(platform.window_lost(), None, "nothing is lent");

        let (stage, platform) = looking_at_the_main_screen();
        stage.close_the_window();
        stage.wait(attended_mac::OFF_SCREEN_MS * 5);
        assert_eq!(platform.window_lost(), None, "a lease for a screen has no window to lose");
        assert_eq!(platform.display_lost(), None, "and the screen is as it was");
    }
}
