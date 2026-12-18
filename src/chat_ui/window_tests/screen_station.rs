//! The screen button, the card and the strip joined to the real station as the app joins them (`workspace::attended_front::start`): the press of the button, the choice of a window and the Go on the
//! card reach the station; the station opens window control for that Thread alone and says so to the strip; Pause, Resume and Stop on the strip are the person's own presses and reach the lease; and a
//! Go in a Thread that the window says no person began is refused in words in the Thread and lends nothing. The station stands over stand-ins for the Mac and the agent (nothing is looked at, nothing is
//! pressed, no agent runs), what it is asked to run waits until the test lets it run, and the windows are those of a screen that is not there.

use super::composer_axis::drawn_in;
use super::menus_and_slash::names_with;
use super::mentions_and_drafts::click_on;
use super::screen_share::{hello, redraw, step};
use super::screen_strip::{clicked, draw_in, draw_thread, strip_of};
use super::*;
use crate::screen::attended::{self, thread_name};
use crate::screen::attended_host::bridge::{Desktop, Runner};
use crate::screen::attended_host::station::{Station, ThreadFacts};
use crate::screen::attended_ui as share;
use crate::testkit::screen::attended::{ALONE, Machine, Port, uninstall};
use crate::unpoisoned::Locked as _;
use std::sync::{Arc, Mutex, MutexGuard};

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + std::marker::Send>>>>;

/// The strip of the app joined to a real station over stand-ins, for as long as this is held: the desktop is as it was when it is dropped, whether the test ends well or not.
struct Joined {
    station: Arc<Station>,
    machine: Arc<Machine>,
    port: Arc<Port>,
    queue: Queue,
    _alone: MutexGuard<'static, ()>,
}

impl Joined {
    fn new() -> Joined {
        let alone = ALONE.locked();
        uninstall();
        crate::testkit::screen::attended_ui::reset();
        let (machine, port) = (Arc::new(Machine::new()), Arc::new(Port::new()));
        let queue: Queue = Arc::new(Mutex::new(Vec::new()));
        let run: Runner = {
            let queue = queue.clone();
            Arc::new(move |job| queue.locked().push(job))
        };
        let station = Station::new(machine.clone(), port.clone(), Arc::new(Desktop), run);
        station.plug();
        Joined { station, machine, port, queue, _alone: alone }
    }

    /// What the station was given to run is run, in the order it was given, until none is left, as the app's own thread does it.
    fn settle(&self, cx: &mut TestAppContext) {
        loop {
            let jobs: Vec<_> = std::mem::take(&mut *self.queue.locked());
            if jobs.is_empty() {
                break;
            }
            for job in jobs {
                job();
            }
        }
        redraw(cx);
        cx.run_until_parked();
    }

    /// What the window tells the station each frame: this Thread has its agent up, whether a person began it, and it is the one in front. The name that the Thread goes by.
    fn tell(&self, cx: &mut TestAppContext, view: &Entity<ChatView>, a_person_is_at_it: bool) -> String {
        let name = cx.update(|_| thread_name(view.entity_id().as_u64()));
        self.station.thread_began(&name, ThreadFacts { agent: "claude".to_string(), initialize: serde_json::json!({}), a_person_is_at_it, pane: Some(3) });
        self.station.select(Some(&name));
        name
    }

    fn asked_of_the_platform(&self) -> usize {
        self.machine.said().len() + self.port.said().len()
    }
}

impl Drop for Joined {
    fn drop(&mut self) {
        crate::testkit::screen::attended_ui::reset();
        uninstall();
    }
}

/// The Thread's own button pressed, the window behind Cursio chosen from its list: the card asks, and nothing is given yet.
fn choose_the_window_behind_cursio(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
        super::menus_and_slash::drawn_again(window, cx);
        click_on(window, cx, "chat-screen-window");
    })
    .unwrap();
    cx.run_until_parked();
    redraw(cx);
}

/// `Start showing` on the card.
fn press_go(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen-go");
    })
    .unwrap();
    cx.run_until_parked();
}

/// Whether the lease that the station holds for `thread` stands still.
fn lease_is_held(thread: &str) -> bool {
    attended::live().and_then(|live| live.controller().lease_facts(thread)).is_some_and(|facts| facts.paused)
}

#[gpui_kit::test]
fn the_button_the_go_and_the_strips_pause_resume_and_stop_go_through_the_station_and_what_it_says_comes_back_to_the_strip(cx: &mut TestAppContext) {
    let joined = Joined::new();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude")]);
    let thread = joined.tell(cx, &view, true);

    choose_the_window_behind_cursio(cx, handle);
    assert!(matches!(step(), share::Step::Preview(_)), "the card asks: {:?}", step());
    assert!(!joined.station.is_open() && joined.asked_of_the_platform() == 0, "choosing a window lends nothing and asks nothing of the Mac");

    press_go(cx, handle);
    joined.settle(cx);
    assert!(matches!(step(), share::Step::Live(_)), "the station said yes, for this Thread: {:?}", step());
    assert!(joined.station.is_open(), "window control is open for the Thread that the Go was pressed in");
    assert!(joined.machine.said().iter().any(|line| line.starts_with(&format!("arm {thread} "))), "the window was armed for that Thread: {:?}", joined.machine.said());
    let strip = strip_of(cx).expect("a share that goes on has its strip");
    let drawn = draw_in(cx, strip, 440.0);
    for name in ["screen-strip-pause", "screen-strip-stop"] {
        assert!(drawn.contains_key(name), "{name} is on the strip: {:?}", names_with(&drawn, "screen-strip"));
    }
    assert!(!lease_is_held(&thread), "it goes on");

    clicked(cx, strip, "screen-strip-pause");
    joined.settle(cx);
    assert_eq!(share::with(|ui| ui.live().and_then(|live| live.paused)), Some(share::PauseWhy::Person), "the strip stands still and says that the person paused it");
    assert!(lease_is_held(&thread), "and the lease that the station holds stands still too");

    cx.update_window(strip, |_, window, cx| super::menus_and_slash::drawn_again(window, cx)).unwrap();
    clicked(cx, strip, "screen-strip-pause");
    joined.settle(cx);
    assert_eq!(share::with(|ui| ui.live().and_then(|live| live.paused)), None, "the same control goes on");
    assert!(!lease_is_held(&thread), "and the lease goes on with it");

    cx.update_window(strip, |_, window, cx| super::menus_and_slash::drawn_again(window, cx)).unwrap();
    clicked(cx, strip, "screen-strip-stop");
    joined.settle(cx);
    assert!(matches!(step(), share::Step::Ended(share::Ended { why: share::EndWhy::Person, .. })), "the person ended it: {:?}", step());
    assert!(!joined.station.is_open() && attended::live().is_none(), "everything is closed again: nothing is left that could be called");
    assert!(joined.machine.said().contains(&"disarm".to_string()), "the window is let go: {:?}", joined.machine.said());
    assert!(joined.port.said().contains(&format!("unbind {thread}")), "the agent is let go: {:?}", joined.port.said());
    assert_eq!(strip_of(cx), None, "the strip goes with the share");
}

#[gpui_kit::test]
fn a_go_in_a_thread_that_no_person_began_is_refused_in_words_in_the_thread_and_lends_nothing(cx: &mut TestAppContext) {
    let joined = Joined::new();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude")]);
    joined.tell(cx, &view, false);

    choose_the_window_behind_cursio(cx, handle);
    press_go(cx, handle);
    joined.settle(cx);
    assert!(matches!(step(), share::Step::Ended(share::Ended { why: share::EndWhy::Refused(_), .. })), "the Go is refused: {:?}", step());
    assert!(!joined.station.is_open() && attended::live().is_none(), "nothing was opened");
    assert_eq!(joined.asked_of_the_platform(), 0, "no window was armed and no agent was bound");
    assert_eq!(strip_of(cx), None, "no strip stands over the screen");
    let drawn = draw_thread(cx, handle);
    assert!(drawn.contains_key("chat-screen-dismiss"), "the Thread says so, until it is dismissed: {:?}", names_with(&drawn, "chat-screen"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-screen-dismiss")).unwrap();
    cx.run_until_parked();
    assert_eq!(step(), share::Step::Idle, "and the person may try again in another Thread");
}
