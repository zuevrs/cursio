//! The person's press of "Switch to" and the go on that the platform turns away, at the line between the strip, the bridge, the controller and the platform: the app of the lent window is asked
//! to come in front once for a press, away from the interface thread, and the lease and what the strip shows are left as they were (but that the screen is handed to the app); a go on that is turned away
//! because the window's app does not have the keyboard is told on the strip as the person being in another window, and the lease stays held back; every other press that is turned away is told in the
//! platform's own words; and a screen that is handed to an app is handed back, with the strip's microphone shut and nothing else touched, when another app comes in front or the strip is lost, and not when
//! the person's hands come. The platform is a stand-in: no window, key or permission of a computer is touched.

use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::{Machine, Port, the_mac};
use crate::screen::attended::{Adapter, AgentPort, Consent, Pause, Response, Signal, uninstall};
use crate::screen::attended_ui::Controller as _;
use serde_json::{Value, json};
use std::sync::MutexGuard;

const THREAD: &str = "thread-1";

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// Runs what was kept, and what that keeps in its turn.
fn run_all(queue: &Queue) {
    loop {
        let jobs: Vec<_> = std::mem::take(&mut *queue.locked());
        if jobs.is_empty() {
            return;
        }
        for job in jobs {
            job();
        }
    }
}

struct Scene {
    live: Arc<Live>,
    strip: Arc<Own>,
    bridge: Arc<Bridge>,
    machine: Arc<Machine>,
    queue: Queue,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Scene {
    fn drop(&mut self) {
        uninstall();
    }
}

/// An assembly over a stand-in platform, and a strip of its own that the person presses: what waits on the platform is kept until the test runs it, as when the platform is slow. With `turns_away`
/// the Mac's adapter turns a go on away as held back, as it does while another app has the keyboard.
fn scene(turns_away: bool) -> Scene {
    let paused = "paused: the window is no longer in front; waiting for the person to say go on";
    scene_refusing(turns_away.then_some(("paused", paused)))
}

/// The same, where the Mac's adapter turns a go on away with `(code, reason)`.
fn scene_refusing(refuses: Option<(&'static str, &'static str)>) -> Scene {
    let alone = ALONE.locked();
    uninstall();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let standard = the_mac(asked.clone());
    let machine = Arc::new(Machine::over(asked, move |request: &Value| {
        if let Some((code, reason)) = refuses
            && request["op"] == "resume"
        {
            return json!({ "ok": false, "reason": reason, "evidence": { "code": code } });
        }
        standard(request)
    }));
    let policy: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let agent: Arc<dyn AgentPort> = Arc::new(Port::new());
    let live = Live::open(Consent::when(true), Some(policy), machine.clone(), agent).expect("it opens");
    live.thread_began(THREAD, "claude", &json!({}), true).expect("the Thread is bound");
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let run: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let bridge = Bridge::new(live.clone(), strip.clone(), run);
    Scene { live, strip, bridge, machine, queue, _alone: alone }
}

fn window() -> ui::Scope {
    ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() }
}

impl Scene {
    /// The person shows the window for a look, and the yes is made.
    fn look(&self) {
        let asked = {
            let mut strip = self.strip.0.locked();
            let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
            strip.choose(THREAD, recipient, window(), ui::Asked::Person).expect("a window may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        self.bridge.request(asked);
        run_all(&self.queue);
    }

    /// One press on the strip, as the strip makes it a request.
    fn press(&self, intent: ui::Intent) -> bool {
        let asked = self.strip.0.locked().intend(intent);
        let offered = asked.is_some();
        if let Some(asked) = asked {
            self.bridge.request(asked);
        }
        offered
    }

    fn held(&self) -> Option<Pause> {
        self.live.controller().state(THREAD).lent.and_then(|lent| lent.held)
    }

    fn shown(&self) -> Option<ui::PauseWhy> {
        self.strip.0.locked().live().and_then(|live| live.paused)
    }

    /// What the platform was told from the `mark` on, in order.
    fn told_since(&self, mark: usize) -> Vec<String> {
        self.machine.said()[mark..].to_vec()
    }
}

#[test]
fn the_press_asks_the_platform_for_the_app_once_and_changes_nothing_that_the_strip_shows() {
    let scene = scene(false);
    scene.look();
    let before = scene.strip.0.locked().live().cloned().expect("the share goes on");
    let mark = scene.machine.said().len();

    assert!(scene.press(ui::Intent::Front), "the strip offers it for a window");
    assert!(scene.told_since(mark).is_empty(), "the platform is asked when the job runs, away from the interface thread, and not in the press");
    run_all(&scene.queue);
    assert_eq!(scene.told_since(mark), ["bring_forward"], "the app was asked for once, and nothing else was asked of the platform");
    // The screen is handed to the app now (the strip says so), and nothing else that the strip shows moved: it is no pause, no go on and no more that the agent may do.
    assert_eq!(scene.strip.0.locked().live().cloned(), Some(ui::Live { handed: true, ..before }), "the share is shown as it was, but handed over");
    assert_eq!(scene.held(), None, "and the lease was not held back or gone on with");
}

#[test]
fn the_press_does_not_let_a_pause_go_and_the_pause_stays_the_persons() {
    let scene = scene(false);
    scene.look();
    assert!(scene.press(ui::Intent::Pause));
    run_all(&scene.queue);
    assert_eq!((scene.held(), scene.shown()), (Some(Pause::Person), Some(ui::PauseWhy::Person)));
    let mark = scene.machine.said().len();

    assert!(scene.press(ui::Intent::Front));
    run_all(&scene.queue);
    assert_eq!(scene.told_since(mark), ["bring_forward"], "no go on was asked of the platform, and none was let through");
    assert_eq!((scene.held(), scene.shown()), (Some(Pause::Person), Some(ui::PauseWhy::Person)), "a window in front is not a go on: that is a press of its own");
}

#[test]
fn a_press_with_nothing_shared_asks_the_platform_for_nothing() {
    let scene = scene(false);
    let mark = scene.machine.said().len();
    scene.bridge.request(ui::Request::Front);
    run_all(&scene.queue);
    assert!(scene.told_since(mark).is_empty(), "{:?}", scene.told_since(mark));

    // A strip that shows no share does not offer the press either.
    assert!(!scene.press(ui::Intent::Front));
}

#[test]
fn a_go_on_that_the_platform_turns_away_says_that_the_person_is_in_another_window_and_the_lease_stays_held_back() {
    let scene = scene(true);
    scene.look();
    assert!(scene.press(ui::Intent::Pause));
    run_all(&scene.queue);
    assert_eq!(scene.held(), Some(Pause::Person));

    assert!(scene.press(ui::Intent::Resume), "a pause can be gone on from");
    run_all(&scene.queue);
    assert_eq!(scene.shown(), Some(ui::PauseWhy::Away), "the strip says why it stands still: the window's app does not have the keyboard");
    assert_eq!(scene.held(), Some(Pause::Person), "the lease was not let go on: the platform turned the go on away");

    // The press is not lost: the way to the app, and then the go on, are each one press away.
    assert!(scene.press(ui::Intent::Front));
    assert!(scene.press(ui::Intent::Resume));
}

/// The window's own dictation, as the test stands it in: a press that is wanted gets its microphone at once, and every end is kept.
#[derive(Default)]
struct Mouth {
    ended: Mutex<Vec<Ending>>,
}

impl Talks for Mouth {
    fn begin(&self, press: Arc<Press>) {
        if press.wanted() {
            press.opened();
        } else {
            press.closed();
        }
    }

    fn end(&self, press: Arc<Press>, how: Ending) {
        self.ended.locked().push(how);
        press.closed();
    }
}

impl Scene {
    fn turned(&self) -> Option<ui::Turned> {
        self.strip.0.locked().live().and_then(|live| live.turned.clone())
    }

    fn handed(&self) -> bool {
        self.strip.0.locked().live().is_some_and(|live| live.handed)
    }

    fn lit(&self) -> bool {
        self.strip.0.locked().live().is_some_and(|live| live.listening)
    }

    /// The person shows the window, hands the screen to its app, and turns the strip's microphone on, which the window's dictation answers at once.
    fn handed_and_speaking(&self) -> Arc<Mouth> {
        self.look();
        let mouth = Arc::new(Mouth::default());
        self.bridge.join_talks(mouth.clone());
        assert!(self.press(ui::Intent::Front));
        run_all(&self.queue);
        assert!(self.handed(), "the platform brought the app, and the strip says so");
        assert!(self.press(ui::Intent::Listen(true)));
        assert!(self.lit(), "the strip's microphone is lit by the window's answer");
        mouth
    }
}

#[test]
fn a_press_that_the_platform_turns_away_is_told_on_the_strip_in_its_words_and_hands_nothing_over() {
    let scene = scene(false);
    scene.look();
    *scene.machine.forwards.lock().expect("the stand-in") = Err("Notes would not come to the front".to_string());
    assert!(scene.press(ui::Intent::Front));
    run_all(&scene.queue);
    assert_eq!(scene.turned(), Some(ui::Turned::Front("Notes would not come to the front".to_string())));
    assert!(!scene.handed(), "an app that did not come in front is not handed the screen");
    assert!(!scene.live.is_handed(THREAD));

    // The next press is the person's again, and what it came to replaces what the last was told.
    *scene.machine.forwards.lock().expect("the stand-in") = Ok(());
    assert!(scene.press(ui::Intent::Front));
    assert_eq!(scene.turned(), None, "a press clears what the last was turned away for");
    run_all(&scene.queue);
    assert!(scene.handed() && scene.live.is_handed(THREAD));
    assert_eq!(scene.turned(), None);
}

#[test]
fn a_go_on_that_is_turned_away_for_anything_but_the_keyboard_is_told_in_the_controllers_words() {
    let scene = scene_refusing(Some(("failed", "the adapter could not let it go on")));
    scene.look();
    assert!(scene.press(ui::Intent::Pause));
    run_all(&scene.queue);
    assert!(scene.press(ui::Intent::Resume));
    run_all(&scene.queue);
    assert_eq!(scene.turned(), Some(ui::Turned::Resume("the adapter could not let it go on".to_string())));
    assert_eq!(scene.shown(), Some(ui::PauseWhy::Person), "the pause that stood is not said to be the person being away: it was another thing that turned the press away");
    assert_eq!(scene.held(), Some(Pause::Person));
}

#[test]
fn another_app_in_front_hands_the_screen_back_at_the_tick_and_shuts_the_microphone_that_the_strip_opened() {
    let scene = scene(false);
    let mouth = scene.handed_and_speaking();
    let before = scene.live.controller().state(THREAD);

    // The app has the keyboard still, or nobody can say who has it: nothing is handed back.
    scene.live.poll();
    *scene.machine.in_front.lock().expect("the stand-in") = None;
    scene.live.poll();
    assert!(scene.handed() && scene.lit() && mouth.ended.locked().is_empty());

    // A third app is in front: handed back at the tick, the microphone is shut without anything it heard being written, the strip is dark and says no more that the screen is handed.
    *scene.machine.in_front.lock().expect("the stand-in") = Some(false);
    scene.live.poll();
    assert!(!scene.handed() && !scene.lit());
    assert_eq!(*mouth.ended.locked(), vec![Ending::Cancel]);
    assert!(!scene.live.is_handed(THREAD));
    assert_eq!(scene.live.controller().state(THREAD), before, "and the lease was neither held back nor gone on with by it: the platform and the controller do that themselves");
    run_all(&scene.queue);
    assert_eq!(scene.held(), None);

    // The app is in front again by itself: nothing is handed over again, and the microphone is not opened again. A new hand-over is a press.
    *scene.machine.in_front.lock().expect("the stand-in") = Some(true);
    scene.live.poll();
    assert!(!scene.handed() && !scene.lit());
}

#[test]
fn the_persons_hands_hold_the_agent_back_and_are_no_end_of_what_they_chose_to_say_from_the_strip() {
    let scene = scene(false);
    let mouth = scene.handed_and_speaking();

    // The person's mouse or keyboard (pressing the strip's own microphone is one) holds the lease back, which stops what the agent does, and is no end of what the person chose to say from the strip.
    scene.live.controller().signal(Signal::ManualInput);
    run_all(&scene.queue);
    assert_eq!(scene.held(), Some(Pause::Manual));
    assert!(scene.handed() && scene.lit() && mouth.ended.locked().is_empty(), "the hands pause the agent and nothing else");
}

#[test]
fn the_controllers_word_that_the_window_lost_the_keyboard_hands_the_screen_back() {
    let scene = scene(false);
    let mouth = scene.handed_and_speaking();

    scene.live.controller().signal(Signal::FocusLost);
    run_all(&scene.queue);
    assert!(!scene.handed() && !scene.lit());
    assert_eq!(*mouth.ended.locked(), vec![Ending::Cancel]);
    assert!(!scene.live.is_handed(THREAD));
}

#[test]
fn a_strip_that_is_lost_hands_the_screen_back_at_once_and_holds_the_lease_and_nothing_goes_on_by_itself() {
    let scene = scene(false);
    let mouth = scene.handed_and_speaking();

    assert!(scene.press(ui::Intent::Back), "the app that draws the strip says that it is gone");
    // The microphone is shut in the press, before the platform is waited for: nothing is heard once it is asked.
    assert_eq!(*mouth.ended.locked(), vec![Ending::Cancel]);
    assert!(!scene.handed() && !scene.lit());
    assert_eq!(scene.shown(), Some(ui::PauseWhy::Person));
    run_all(&scene.queue);
    assert_eq!(scene.held(), Some(Pause::Person), "the lease is held back as the person's own pause");
    assert!(!scene.live.is_handed(THREAD));
    assert!(scene.machine.said().iter().all(|line| line != "allow_resume"), "no go on was let through: that is the person's press, when they have a strip to press it on");

    // Nothing hands it back twice, and nothing asks the app to come in front.
    assert!(!scene.press(ui::Intent::Back));
    assert_eq!(scene.machine.said().iter().filter(|line| line.as_str() == "bring_forward").count(), 1);
}

#[test]
fn the_end_of_the_share_ends_the_hand_over_with_its_microphone() {
    let scene = scene(false);
    let mouth = scene.handed_and_speaking();
    assert!(scene.press(ui::Intent::Stop));
    run_all(&scene.queue);
    assert_eq!(*mouth.ended.locked(), vec![Ending::Cancel]);
    assert!(!scene.live.is_handed(THREAD), "a stop takes the hand-over with the lease");
}

fn call_view(scene: &Scene) -> ui::Command {
    let ask = {
        let mut strip = scene.strip.0.locked();
        let select = ui::Command::Select { agent: "Claude".into(), scope: window(), listed: None, call: Some(23) };
        assert_eq!(strip.command(THREAD, select), Ok(None));
        strip.intend(ui::Intent::Share).unwrap()
    };
    scene.bridge.request(ask);
    run_all(&scene.queue);
    let mut strip = scene.strip.0.locked();
    strip.strip_is(true);
    strip.work_and_front(THREAD).unwrap()
}

fn queue_work_and_front(scene: &Scene) {
    let command = call_view(scene);
    let request = scene.strip.0.locked().command(THREAD, command).unwrap().unwrap();
    scene.bridge.request(request);
}

#[test]
fn work_and_front_without_a_call_still_waits_for_resume_after_manual_input() {
    let scene = scene(false);
    scene.look();
    let request = {
        let mut strip = scene.strip.0.locked();
        strip.strip_is(true);
        assert!(strip.call_of(THREAD).is_none());
        assert!(strip.work_and_front("another").is_none());
        let command = strip.work_and_front(THREAD).unwrap();
        strip.command(THREAD, command).unwrap().unwrap()
    };
    scene.bridge.request(request);
    run_all(&scene.queue);
    assert!(scene.handed());
    assert_eq!(scene.strip.0.locked().live().unwrap().reach, ui::Reach::Work);
    scene.live.controller().signal(Signal::ManualInput);
    run_all(&scene.queue);
    assert_eq!(scene.held(), Some(Pause::Manual));
    // Typing pauses control. Returning to the Thread also moves the keyboard away from the target.
    assert!(scene.handed());
    *scene.machine.in_front.lock().unwrap() = Some(false);
    scene.live.poll();
    assert!(!scene.handed());
    assert!(scene.press(ui::Intent::Front));
    run_all(&scene.queue);
    assert_eq!(scene.held(), Some(Pause::Manual));
    assert!(!scene.machine.said().iter().any(|line| line.contains("resume")));
    assert!(scene.press(ui::Intent::Resume));
    run_all(&scene.queue);
    assert_eq!((scene.held(), scene.shown()), (None, None));
}

#[test]
fn work_and_front_waits_for_the_platform_to_arm_the_same_window() {
    let scene = scene(false);
    queue_work_and_front(&scene);
    let strip = scene.strip.clone();
    *scene.machine.during_arm.locked() = Some(Arc::new(move || {
        let strip = strip.0.locked();
        assert_eq!(strip.live().unwrap().reach, ui::Reach::Work);
        assert_eq!(strip.fronts(), 0, "the controller's Reach alone cannot hand over the window");
    }));
    run_all(&scene.queue);
    let log = scene.machine.said();
    let arm = log.iter().position(|line| line.contains("acts=true")).unwrap();
    assert_eq!(log.iter().filter(|line| *line == "bring_forward").count(), 1);
    assert_eq!(log.last().unwrap(), "bring_forward");
    assert!(arm + 1 < log.len());
    assert!(scene.handed());
    assert!(!log.iter().any(|line| line.contains("resume")));
}

#[test]
fn work_and_front_is_never_implied_by_ordinary_work_or_a_late_event() {
    let scene = scene(false);
    let stale = call_view(&scene);
    assert_eq!(scene.strip.0.locked().command("another", stale.clone()), Ok(None));
    assert!(scene.press(ui::Intent::Access(ui::Reach::Work)));
    run_all(&scene.queue);
    assert!(scene.press(ui::Intent::Access(ui::Reach::Look)));
    run_all(&scene.queue);
    assert_eq!(scene.strip.0.locked().command(THREAD, stale), Ok(None));
    scene.strip.0.locked().apply(ui::Event::Reach(ui::Reach::Work));
    assert!(!scene.machine.said().iter().any(|line| line == "bring_forward"));
    assert!(!scene.handed());
}

#[test]
fn work_and_front_never_follows_a_refusal_pause_or_replacement() {
    for case in ["rejected", "paused", "stopped", "changed", "late", "closed", "lost strip"] {
        let scene = scene(false);
        queue_work_and_front(&scene);
        let strip = scene.strip.clone();
        match case {
            "rejected" => *scene.machine.arms.locked() = Err("denied".into()),
            "changed" => scene.machine.picks.locked().as_mut().unwrap().generation = "other".into(),
            "stopped" => assert!(scene.press(ui::Intent::Stop)),
            "paused" => *scene.machine.during_arm.locked() = Some(Arc::new(move || {
                strip.0.locked().intend(ui::Intent::Pause);
            })),
            "closed" => *scene.machine.during_arm.locked() = Some(Arc::new(move || {
                strip.0.locked().finish_call_share(THREAD, 23);
            })),
            "lost strip" => strip.0.locked().strip_is(false),
            "late" => strip.0.locked().apply(ui::Event::Reach(ui::Reach::Work)),
            _ => unreachable!(),
        }
        run_all(&scene.queue);
        let log = scene.machine.said();
        assert!(!log.iter().any(|line| line == "bring_forward" || line.contains("resume")), "{case}: {log:?}");
        if matches!(case, "stopped" | "changed" | "lost strip" | "late") {
            assert!(!log.iter().any(|line| line.contains("acts=true")), "{case}: {log:?}");
        }
        assert!(!scene.live.is_handed(THREAD), "{case}");
    }
}

#[test]
fn returning_from_the_thread_resumes_only_the_same_held_grant() {
    for case in ["go", "stopped", "lost strip", "other pause", "view only", "refused"] {
        let scene = scene(case == "refused");
        queue_work_and_front(&scene);
        run_all(&scene.queue);
        scene.live.controller().signal(Signal::ManualInput);
        *scene.machine.in_front.locked() = Some(false);
        scene.live.poll();
        run_all(&scene.queue);
        let mark = scene.machine.said().len();
        let request = {
            let mut strip = scene.strip.0.locked();
            assert!(strip.front_and_resume("another").is_none());
            let command = strip.front_and_resume(THREAD).unwrap();
            let request = strip.command(THREAD, command.clone()).unwrap().unwrap();
            assert_eq!(strip.command(THREAD, command), Ok(None));
            request
        };
        scene.bridge.request(request);
        match case {
            "stopped" => assert!(scene.press(ui::Intent::Stop)),
            "lost strip" => scene.strip.0.locked().strip_is(false),
            "other pause" => scene.strip.0.locked().apply(ui::Event::Paused(ui::PauseWhy::Changed)),
            "view only" => scene.strip.0.locked().apply(ui::Event::Reach(ui::Reach::Look)),
            _ => {}
        }
        run_all(&scene.queue);
        let log = scene.told_since(mark);
        assert!(!log.iter().any(|line| line.contains("acts=true")), "{case}: {log:?}");
        if case == "go" {
            let switch = log.iter().position(|line| line == "bring_forward").unwrap();
            assert!(log.iter().skip(switch + 1).any(|line| line.contains("resume")));
            assert!(scene.handed());
            assert_eq!((scene.held(), scene.shown()), (None, None));
        } else {
            assert!(!scene.live.is_handed(THREAD), "{case}");
            if case == "refused" {
                assert!(scene.held().is_some() && scene.shown().is_some());
            } else {
                assert!(!log.iter().any(|line| line == "bring_forward" || line.contains("resume")), "{case}: {log:?}");
            }
        }
    }
}

#[test]
fn queued_switch_and_resume_cannot_follow_a_replacement_in_the_same_thread() {
    for resume in [false, true] {
        let scene = scene(false);
        scene.look();
        if resume {
            assert!(scene.press(ui::Intent::Pause));
            run_all(&scene.queue);
        }
        assert!(scene.press(if resume { ui::Intent::Resume } else { ui::Intent::Front }));
        let delayed = scene.queue.locked().pop().unwrap();
        if resume {
            let stop = {
                let mut strip = scene.strip.0.locked();
                assert!(strip.check_recipient("unrelated", None).is_none());
                strip.check_recipient(THREAD, Some("replacement")).unwrap()
            };
            scene.bridge.request(stop);
        } else {
            assert!(scene.press(ui::Intent::Stop));
        }
        run_all(&scene.queue);
        scene.look();
        assert!(scene.press(ui::Intent::Pause));
        run_all(&scene.queue);
        let mark = scene.machine.said().len();
        delayed();
        run_all(&scene.queue);
        assert!(scene.told_since(mark).is_empty());
        assert_eq!(scene.held(), Some(Pause::Person));
        assert!(!scene.handed());
        assert!(scene.press(ui::Intent::Front));
        run_all(&scene.queue);
        assert!(scene.handed());
        assert_eq!(scene.held(), Some(Pause::Person));
        assert!(scene.press(ui::Intent::Resume));
        run_all(&scene.queue);
        assert_eq!(scene.held(), None);
    }
}

#[test]
fn only_the_latest_switch_can_take_focus_and_stop_cancels_the_waiter() {
    let scene = scene(false);
    scene.look();
    let mark = scene.machine.said().len();
    assert!(scene.press(ui::Intent::Front));
    assert!(scene.press(ui::Intent::Front));
    run_all(&scene.queue);
    assert_eq!(scene.told_since(mark), ["bring_forward"]);
    assert!(scene.handed());
    assert!(scene.press(ui::Intent::Front));
    assert!(scene.press(ui::Intent::Stop));
    run_all(&scene.queue);
    assert!(!scene.live.is_handed(THREAD));
    assert_eq!(scene.told_since(mark).iter().filter(|line| *line == "bring_forward").count(), 1);
}

#[test]
fn a_change_of_keyboard_while_resume_waits_requires_a_new_press_and_accepts_it() {
    let scene = scene(false);
    scene.look();
    assert!(scene.press(ui::Intent::Pause));
    run_all(&scene.queue);
    assert!(scene.press(ui::Intent::Front));
    assert!(scene.press(ui::Intent::Resume));
    let mark = scene.machine.said().len();
    run_all(&scene.queue);
    assert_eq!(scene.told_since(mark), ["bring_forward"]);
    assert_eq!(scene.held(), Some(Pause::Person));
    assert!(scene.press(ui::Intent::Resume));
    run_all(&scene.queue);
    assert_eq!(scene.held(), None);
}

#[test]
fn replacing_view_permission_retires_the_waiting_switch_and_allows_a_fresh_one() {
    let scene = scene(false);
    scene.look();
    assert!(scene.press(ui::Intent::Front));
    let delayed = scene.queue.locked().pop().unwrap();
    assert!(scene.press(ui::Intent::Access(ui::Reach::Work)));
    run_all(&scene.queue);
    assert!(!scene.strip.0.locked().fronting());
    let mark = scene.machine.said().len();
    delayed();
    run_all(&scene.queue);
    assert!(scene.told_since(mark).is_empty());
    assert!(scene.press(ui::Intent::Front));
    run_all(&scene.queue);
    assert!(scene.handed());
    assert_eq!(scene.told_since(mark), ["bring_forward"]);
}

#[test]
fn closing_the_strip_before_the_switch_cannot_reopen_it_over_another_app() {
    let scene = scene(false);
    scene.look();
    scene.strip.0.locked().strip_is(true);
    let mark = scene.machine.said().len();
    assert!(scene.press(ui::Intent::Front));
    scene.strip.0.locked().strip_is(false);
    run_all(&scene.queue);
    assert!(scene.told_since(mark).is_empty());
    assert!(!scene.live.is_handed(THREAD));
    scene.strip.0.locked().strip_is(true);
    assert!(scene.press(ui::Intent::Front));
    run_all(&scene.queue);
    assert!(scene.handed());
}

#[test]
fn a_paused_window_alone_is_not_a_resume_press() {
    let scene = scene(false);
    scene.look();
    assert!(scene.press(ui::Intent::Pause));
    run_all(&scene.queue);
    let mark = scene.machine.said().len();
    scene.bridge.request(ui::Request::Resume);
    run_all(&scene.queue);
    assert!(scene.told_since(mark).is_empty());
    assert_eq!(scene.held(), Some(Pause::Person));
    assert!(scene.press(ui::Intent::Resume));
    run_all(&scene.queue);
    assert_eq!(scene.held(), None);
}

#[test]
fn a_new_hold_cancels_the_queued_switch_but_a_fresh_switch_can_recover_while_held() {
    let scene = scene(false);
    scene.look();
    let mark = scene.machine.said().len();
    assert!(scene.press(ui::Intent::Front));
    scene.live.controller().signal(Signal::ManualInput);
    run_all(&scene.queue);
    assert!(!scene.told_since(mark).iter().any(|entry| entry == "bring_forward"));
    assert_eq!(scene.held(), Some(Pause::Manual));
    assert!(scene.press(ui::Intent::Front));
    run_all(&scene.queue);
    assert!(scene.handed());
    assert_eq!(scene.held(), Some(Pause::Manual));
}
