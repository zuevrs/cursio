//! A whole screen of the Mac, lent through the app's own wiring with the Mac's own adapter at the bottom: the strip's model, the bridge, the assembly, the Mac's platform and the adapter over made-up
//! screens. The list is what the adapter reads of the screens, the pick and the lease are the adapter's own, and what ends the share when a screen is unplugged, swapped, set up another way or may not
//! be recorded any more is the adapter's own word, heard at the poll and handed to the strip as it was said. A screen is lent for the picture that the person was shown of it (`peek_display`) and said yes to
//! (`confirm_screen`), by the agent that the host seated at the Thread, and a look at it is served only so. No screen, window, key, permission or picture of this Mac is touched, and nothing is drawn.

use super::*;
use crate::screen::attended::{Adapter, Response, uninstall};
use crate::screen::attended_host::mac::Staged;
use crate::screen::attended_host::tests::{THREAD, initialize, opened_over, said};
use crate::screen::attended_mac::tests::{STAGE_WINDOW, Stage};
use crate::screen::attended_ui::Controller as _;
use serde_json::{Value, json};
use std::sync::MutexGuard;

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

fn recipient() -> ui::Recipient {
    ui::Recipient { agent: "Claude".to_string(), computer: None }
}

fn screen(id: u32) -> ui::Scope {
    ui::Scope::Display { id, name: String::new() }
}

/// The numbers of the screens that the list offers, in the order it offers them.
fn numbers(offered: &[ui::Scope]) -> Vec<u32> {
    offered.iter().filter_map(|scope| if let ui::Scope::Display { id, .. } = scope { Some(*id) } else { None }).collect()
}

struct Over {
    live: Arc<attended::Live>,
    stage: Arc<Stage>,
    strip: Arc<Own>,
    bridge: Arc<Bridge>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Over {
    fn drop(&mut self) {
        uninstall();
    }
}

fn over() -> Over {
    let stage = Arc::new(Stage::new());
    let policy: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let (live, alone) = opened_over(Arc::new(Staged(stage.clone())), policy);
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let bridge = Bridge::new(live.clone(), strip.clone(), inline());
    Over { live, stage, strip, bridge, _alone: alone }
}

impl Over {
    fn step(&self) -> ui::Step {
        self.strip.0.locked().step().clone()
    }

    /// The person chooses what to show and presses Show: what the strip asks, handed to the bridge. A whole screen takes two presses, as the window makes them: the first asks for the picture of the
    /// screen, which the station makes for the person (here by the adapter's own `peek_display`, after the card warned them) and hands to the card, and the second is the yes that names that picture.
    fn show(&self, scope: ui::Scope) {
        let display = if let ui::Scope::Display { id, .. } = &scope { Some(*id) } else { None };
        let mut request = {
            let mut strip = self.strip.0.locked();
            strip.choose(THREAD, recipient(), scope, ui::Asked::Person).expect("something may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        if let Some(display) = display {
            assert!(matches!(request, ui::Request::Grant { picture: None, .. }), "the first press names no picture: {request:?}");
            request = self.shown(display);
        }
        self.bridge.request(request);
    }

    /// The picture of the screen `display` is made for the person, the card shows it, and the person presses again: the yes that names it.
    fn shown(&self, display: u32) -> ui::Request {
        let peek = self.stage.peek(display, true).expect("the person was warned and the screen is there");
        let mut strip = self.strip.0.locked();
        strip.apply(ui::Event::Pictured(ui::Picture { id: peek.id, width: peek.width, height: peek.height, png: Arc::new(peek.png) }));
        strip.intend(ui::Intent::Share).expect("the yes asks")
    }

    /// Why the share is over, in the strip's words, if it is.
    fn ended(&self) -> Option<ui::EndWhy> {
        match self.step() {
            ui::Step::Ended(over) => Some(over.why),
            _ => None,
        }
    }

    fn lent(&self) -> Option<String> {
        self.live.controller().lease_of(THREAD)
    }

    /// The share goes on until `change` is done to the made-up Mac, and is over at the next tick: told as what the adapter said of the screen, which is not that a window was closed, and
    /// with nothing lent any more, for a call of the agent after it is refused.
    fn is_over_when(&self, change: impl FnOnce(&Stage)) {
        assert!(matches!(self.step(), ui::Step::Live(_)), "{:?}", self.step());
        self.live.poll();
        assert!(matches!(self.step(), ui::Step::Live(_)), "a screen that is as it was is looked at on: {:?}", self.step());

        change(self.stage.as_ref());
        let why = self.stage.display_lost().expect("the adapter says that the screen is not the one that was picked");
        self.live.poll();
        assert_eq!(self.ended(), Some(ui::EndWhy::Lost(why)), "told as the adapter said it: {:?}", self.step());
        assert!(self.lent().is_none(), "nothing is lent any more");
        let (late, was_error) = said(&self.live.call(THREAD, &json!({ "op": "preview" })));
        assert!(was_error, "an agent that looks after the screen went is refused: {late}");
    }
}

/// The share of the main screen of a made-up Mac, going on.
fn looking_at_the_main_screen() -> Over {
    let over = over();
    over.show(screen(1));
    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());
    over
}

#[test]
fn the_screens_of_the_mac_are_offered_main_first_and_a_chosen_one_is_lent_for_a_look_and_never_for_work() {
    let over = over();
    assert_eq!(numbers(&over.bridge.displays()), [1], "the one screen that the made-up Mac has");
    // One to the left of the main one: the main one is still first.
    over.stage.plug_in_a_screen(7, -2560.0);
    assert_eq!(numbers(&over.bridge.displays()), [1, 7]);

    over.show(screen(7));
    let ui::Step::Live(live) = over.step() else { panic!("the share goes on: {:?}", over.step()) };
    assert_eq!((live.scope.is_display(), live.reach, live.paused), (true, ui::Reach::Look, None));
    let held = over.live.controller().state(THREAD).lent.expect("a screen is lent");
    assert_eq!((held.scope, held.authority), (attended::Scope::Display, Authority::View));

    // The right to work is asked of a screen as of a window, and a screen is never given it: the lease is the one that was made.
    let lease = over.lent();
    over.bridge.request(ui::Request::Work { scope: screen(7) });
    assert_eq!(over.lent(), lease, "no other lease took its place");
    assert_eq!(over.live.controller().state(THREAD).lent.map(|lent| lent.authority), Some(Authority::View));
}

#[test]
fn a_screen_that_is_unplugged_ends_the_share_at_the_next_tick_and_nothing_is_lent_in_its_place() {
    let over = looking_at_the_main_screen();
    // The one that was lent is the one that goes: another is there by then, and is not lent instead.
    over.is_over_when(|stage| {
        stage.plug_in_a_screen(2, 1440.0);
        stage.unplug_a_screen(1);
    });
    assert_eq!(numbers(&over.bridge.displays()), [2], "the screen that is there is offered, as it is to be chosen again, and is not lent");
}

#[test]
fn another_monitor_on_the_cable_of_the_screen_that_is_lent_ends_the_share() {
    let over = looking_at_the_main_screen();
    over.is_over_when(|stage| stage.swap_a_screen_for_another(1));
}

#[test]
fn a_screen_that_is_plugged_in_beside_the_one_that_is_lent_ends_the_share_for_the_screens_are_not_as_they_were() {
    let over = looking_at_the_main_screen();
    over.is_over_when(|stage| stage.plug_in_a_screen(2, 1440.0));
}

#[test]
fn the_permission_to_record_the_screen_taken_away_ends_the_share() {
    let over = looking_at_the_main_screen();
    over.is_over_when(Stage::take_recording_away);
}

#[test]
fn a_share_of_a_window_is_not_ended_by_the_screens_that_change_around_it() {
    let over = over();
    over.show(ui::Scope::Window { id: STAGE_WINDOW, app: "Fixture App".to_string(), title: "Fixture Window".to_string() });
    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());

    over.stage.plug_in_a_screen(2, 1440.0);
    over.stage.unplug_a_screen(1);
    over.stage.take_recording_away();
    over.live.poll();
    assert!(matches!(over.step(), ui::Step::Live(_)), "only a screen that was lent is watched for: {:?}", over.step());
    assert!(over.lent().is_some());
}

/// What the agent asks to look at the screen that is lent, as it asks: the first look of a screen, which names no picture.
fn looks_at_the_screen(over: &Over) -> (Value, bool) {
    said(&over.live.call(THREAD, &json!({ "op": "preview", "scope": "display" })))
}

#[test]
fn the_agent_that_the_card_named_looks_at_the_screen_that_was_shown_and_the_look_stops_when_the_yes_is_taken_back() {
    let over = looking_at_the_main_screen();
    let (seen, was_error) = looks_at_the_screen(&over);
    assert!(!was_error, "the agent that the host seated at the Thread is the one that the person said yes for, so the look is served: {seen}");

    // The person takes the yes back, and the lease is still there: nothing more is served.
    over.stage.withdraw();
    let (after, was_error) = looks_at_the_screen(&over);
    assert!(was_error, "a look is served only while the person's yes holds: {after}");
}

#[test]
fn a_screen_is_lent_for_no_press_that_names_no_picture_and_for_none_that_was_not_shown() {
    // A press that names no picture, in place of the yes.
    {
        let over = over();
        let request = {
            let mut strip = over.strip.0.locked();
            strip.choose(THREAD, recipient(), screen(1), ui::Asked::Person).expect("something may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        over.bridge.request(request);
        assert!(matches!(over.ended(), Some(ui::EndWhy::Refused(_))), "told in words: {:?}", over.step());
        assert!(over.lent().is_none(), "nothing is lent");
    }

    // A press that names a picture that the platform never made: the adapter has none to match, and nothing is lent.
    {
        let over = over();
        let request = {
            let mut strip = over.strip.0.locked();
            strip.choose(THREAD, recipient(), screen(1), ui::Asked::Person).expect("something may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks");
            strip.apply(ui::Event::Pictured(ui::Picture { id: "p9.never".to_string(), width: 2, height: 1, png: Arc::new(vec![0x89, b'P', b'N', b'G']) }));
            strip.intend(ui::Intent::Share).expect("the yes asks")
        };
        over.bridge.request(request);
        assert!(matches!(over.ended(), Some(ui::EndWhy::Refused(_))), "told in words: {:?}", over.step());
        assert!(over.lent().is_none(), "nothing is lent");
        let (late, was_error) = looks_at_the_screen(&over);
        assert!(was_error, "and nothing of the screen is served: {late}");
    }
}

#[test]
fn a_stop_takes_the_screen_and_the_yes_to_it_back_and_the_person_is_asked_again_for_the_next() {
    let over = looking_at_the_main_screen();
    let stop = over.strip.0.locked().intend(ui::Intent::Stop).expect("the stop asks");
    over.bridge.request(stop);
    assert!(over.lent().is_none(), "the lease is over");
    let (late, was_error) = looks_at_the_screen(&over);
    assert!(was_error, "nothing of the screen is served: {late}");

    // A yes that names the picture that was shown before is no yes to another share: the adapter kept nothing of it.
    let strip = over.strip.clone();
    strip.0.locked().dismiss();
    let again = {
        let mut strip = strip.0.locked();
        strip.choose(THREAD, recipient(), screen(1), ui::Asked::Person).expect("something may be chosen");
        strip.intend(ui::Intent::Share).expect("the share asks");
        strip.apply(ui::Event::Pictured(ui::Picture { id: "p1.0000".to_string(), width: 2, height: 1, png: Arc::new(vec![0x89, b'P', b'N', b'G']) }));
        strip.intend(ui::Intent::Share).expect("the yes asks")
    };
    over.bridge.request(again);
    assert!(over.lent().is_none(), "what was shown is not good for a yes that comes after it was taken back");
}
