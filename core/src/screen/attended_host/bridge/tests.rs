//! The strip over a real assembly with a stand-in window: what a press of the person does to the controller, and what the strip shows of what the controller tells.

use super::*;
use crate::screen::attended::{Adapter, Code, Response};
use crate::screen::attended_ui::Controller as _;
use crate::screen::attended_host::tests::{Opened, THREAD, initialize, opened, opened_with, said};
use serde_json::{Value, json};

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

impl Own {
    fn step(&self) -> ui::Step {
        self.0.locked().step().clone()
    }

    fn live(&self) -> ui::Live {
        self.0.locked().live().cloned().expect("a share goes on")
    }

    fn press(&self, intent: ui::Intent) -> Option<ui::Request> {
        self.0.locked().intend(intent)
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

fn inline() -> Runner {
    Arc::new(|job| job())
}

/// A runner that keeps what it is given until the test says go: the person is quicker than the platform.
fn kept() -> (Runner, Queue) {
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let runner: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    (runner, queue)
}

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

fn window() -> ui::Scope {
    ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() }
}

struct Scene {
    open: Opened,
    strip: Arc<Own>,
    bridge: Arc<Bridge>,
}

fn scene_with(open: Opened, run: Runner) -> Scene {
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let bridge = Bridge::new(open.live.clone(), strip.clone(), run);
    Scene { open, strip, bridge }
}

fn scene() -> Scene {
    scene_with(opened(), inline())
}

impl Scene {
    /// The person chooses the window and presses Show: what the strip asks of the controller.
    fn show(&self, scope: ui::Scope) -> ui::Request {
        let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
        let mut strip = self.strip.0.locked();
        strip.choose(THREAD, recipient, scope, ui::Asked::Person).expect("a window may be chosen");
        strip.intend(ui::Intent::Share).expect("the share asks")
    }

    fn lent(&self) -> bool {
        self.open.live.controller().lease_of(THREAD).is_some()
    }

    fn armed(&self, acts: bool) -> bool {
        self.open.machine.said().iter().any(|line| line.starts_with(&format!("arm {THREAD} ")) && line.contains(&format!(" acts={acts} ")))
    }

    /// The agent looks at the window and acts on the button called `name`; what the tool says.
    fn press(&self, name: &str) -> (Value, bool) {
        let (looked, _) = said(&self.open.live.call(THREAD, &json!({ "op": "preview" })));
        let frame = looked["tree"]["frame"].clone();
        let button = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == name)).expect("the button is in the tree").clone();
        said(&self.open.live.call(THREAD, &json!({ "op": "act", "frame": frame, "selector": { "id": button["id"] }, "action": { "kind": "press" } })))
    }
}

/// A policy that asks for the person's own yes before the button called `Save` is pressed.
fn asks_for_save() -> Arc<dyn Adapter> {
    Arc::new(|request: &Value| {
        let named = request["host"]["target"]["name"].as_str() == Some("Save");
        if named && request["host"]["approval"].is_null() {
            Response::no(Code::NeedsApproval, "this is hard to undo").to_value()
        } else {
            Response::yes("allowed").to_value()
        }
    })
}

#[test]
fn a_yes_to_a_look_lends_the_window_and_the_strip_goes_live() {
    let scene = scene();
    let request = scene.show(window());
    assert!(matches!(request, ui::Request::Grant { .. }));
    scene.bridge.request(request);

    assert!(scene.lent(), "the controller holds the lease");
    assert!(scene.armed(false), "the platform was armed for a look: {:?}", scene.open.machine.said());
    let live = scene.strip.live();
    assert_eq!((live.reach, live.paused), (ui::Reach::Look, None));
}

#[test]
fn the_right_to_work_replaces_the_look_and_the_strip_reaches_for_work_without_ending() {
    let scene = scene();
    scene.bridge.request(scene.show(window()));
    scene.bridge.request(ui::Request::Work { scope: window() });

    assert!(scene.lent() && scene.armed(true), "{:?}", scene.open.machine.said());
    assert_eq!(scene.strip.live().reach, ui::Reach::Work);
    assert!(matches!(scene.strip.step(), ui::Step::Live(_)), "the end of the look by the new yes is not the end of the share");
}

#[test]
fn a_stop_that_comes_while_a_yes_is_being_made_takes_back_what_was_made() {
    let (run, queue) = kept();
    let scene = scene_with(opened(), run);
    scene.bridge.request(scene.show(window()));
    let stop = scene.strip.press(ui::Intent::Stop).expect("a stop asks");
    scene.bridge.request(stop);
    run_all(&queue);

    assert!(!scene.lent(), "nothing is left lent after the person stopped it");
    assert!(matches!(scene.strip.step(), ui::Step::Ended(ref ended) if ended.why == ui::EndWhy::Person), "{:?}", scene.strip.step());
    assert!(scene.open.machine.said().iter().any(|line| line == "revoke"));
}

#[test]
fn a_yes_that_the_platform_cannot_be_armed_for_is_told_in_its_words_and_not_as_the_persons_stop() {
    let scene = scene();
    *scene.open.machine.arms.locked() = Err("macOS has not let Cursio read the window (Accessibility)".to_string());
    scene.bridge.request(scene.show(window()));
    assert!(
        matches!(scene.strip.step(), ui::Step::Ended(ref ended) if matches!(&ended.why, ui::EndWhy::Refused(why) if why.contains("Accessibility"))),
        "the person is told why it did not begin, and not that they stopped it: {:?}",
        scene.strip.step()
    );
    assert!(!scene.lent(), "nothing is left lent");

    // The person allows it and says yes again: a new yes, which picks the window afresh and is armed for it.
    *scene.open.machine.arms.locked() = Ok(());
    scene.strip.0.locked().dismiss();
    scene.bridge.request(scene.show(window()));
    assert!(matches!(scene.strip.step(), ui::Step::Live(_)), "{:?}", scene.strip.step());
    assert!(scene.lent() && scene.armed(false), "{:?}", scene.open.machine.said());
    let picks = scene.open.machine.said().iter().filter(|line| line.starts_with("pick ")).count();
    assert_eq!(picks, 2, "the window was picked again and not remembered: {:?}", scene.open.machine.said());
}

#[test]
fn a_look_that_is_refused_the_right_to_work_ends_with_the_words_of_the_refusal_and_nothing_is_left_lent() {
    let scene = scene();
    scene.bridge.request(scene.show(window()));
    assert!(matches!(scene.strip.step(), ui::Step::Live(_)), "{:?}", scene.strip.step());
    *scene.open.machine.arms.locked() = Err("the keyboard and the mouse cannot be watched".to_string());
    scene.bridge.request(ui::Request::Work { scope: window() });
    assert!(
        matches!(scene.strip.step(), ui::Step::Ended(ref ended) if matches!(&ended.why, ui::EndWhy::Refused(why) if why.contains("cannot be watched"))),
        "{:?}",
        scene.strip.step()
    );
    assert!(!scene.lent(), "the look went with the yes that was to take its place");
}

#[test]
fn pause_is_the_persons_and_only_the_person_goes_on() {
    let scene = scene();
    scene.bridge.request(scene.show(window()));
    let pause = scene.strip.press(ui::Intent::Pause).expect("a pause asks");
    scene.bridge.request(pause);
    let held = scene.open.live.controller().state(THREAD).lent.and_then(|lent| lent.held);
    assert_eq!(held, Some(attended::Pause::Person));
    assert_eq!(scene.strip.live().paused, Some(ui::PauseWhy::Person));

    let resume = scene.strip.press(ui::Intent::Resume).expect("a go-on asks");
    scene.bridge.request(resume);
    assert_eq!(scene.open.live.controller().state(THREAD).lent.and_then(|lent| lent.held), None);
    assert_eq!(scene.strip.live().paused, None);
    assert!(scene.open.machine.said().iter().any(|line| line == "allow_resume"));
}

#[test]
fn a_question_of_the_controller_is_asked_on_the_strip_and_the_persons_answer_goes_back() {
    let scene = scene_with(opened_with(asks_for_save()), inline());
    // A second Save needs an observed first step before it can request a new approval.
    scene.open.live.look_after_steps();
    let presses = || scene.open.machine.asked.locked().iter().filter(|request| request["op"] == "act").count();
    scene.bridge.request(scene.show(window()));
    scene.bridge.request(ui::Request::Work { scope: window() });

    let (waits, _) = scene.press("Save");
    assert_eq!(waits["ok"], false, "{waits}");
    let asked = scene.strip.live().asking.expect("the person is asked");
    assert_eq!((asked.target.label.as_str(), asked.target.action.as_str(), asked.kind), ("Save", "click", ui::AskKind::Target));
    assert!(asked.id >= FIRST_ASK, "its number is the bridge's own, which no question of the strip's has");

    let yes = scene.strip.press(ui::Intent::Allow(asked.id)).expect("an answer asks");
    scene.bridge.request(yes);
    let (done, was_error) = scene.press("Save");
    // An unchanged readback permits a goal check after exactly one approved press.
    assert!(!was_error, "{done}");
    assert_eq!(done["evidence"]["next"], "check_goal", "{done}");
    assert_eq!(done["effect"], "unchanged", "{done}");
    assert_eq!(presses(), 1);

    let (again, _) = scene.press("Save");
    assert_eq!(again["ok"], false, "a yes was for one press: {again}");
    let asked = scene.strip.live().asking.expect("it is asked again");
    let no = scene.strip.press(ui::Intent::Refuse(asked.id)).expect("an answer asks");
    scene.bridge.request(no);
    let (refused, _) = scene.press("Save");
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(refused.to_string().contains("said no"), "{refused}");
    assert_eq!(presses(), 1, "the second request and its refusal authorize no further press");
}

#[test]
fn an_agent_that_only_looks_and_tries_to_work_asks_the_person_once_for_the_right_to_work() {
    let scene = scene();
    scene.bridge.request(scene.show(window()));

    let (refused, _) = scene.press("Save");
    assert_eq!(refused["ok"], false, "{refused}");
    let asked = scene.strip.live().asking.expect("the person is asked whether it may work");
    assert_eq!(asked.kind, ui::AskKind::Work);

    let no = scene.strip.press(ui::Intent::Refuse(asked.id));
    assert!(no.is_none(), "a no to the right to work asks nothing of the controller");
    let _ = scene.press("Save");
    assert!(scene.strip.live().asking.is_none(), "it is not asked again for the same look");

    let (looking, _) = said(&scene.open.live.call(THREAD, &json!({ "op": "preview" })));
    assert!(looking["ok"] == true, "it goes on looking: {looking}");
}

#[test]
fn a_yes_to_the_right_to_work_that_an_agent_asked_for_gives_it() {
    let scene = scene();
    scene.bridge.request(scene.show(window()));
    let _ = scene.press("Save");
    let asked = scene.strip.live().asking.expect("asked");
    let yes = scene.strip.press(ui::Intent::Allow(asked.id)).expect("a yes to the right to work asks");
    assert!(matches!(yes, ui::Request::Work { .. }));
    scene.bridge.request(yes);

    let live = scene.strip.live();
    assert_eq!((live.reach, live.asking), (ui::Reach::Work, None));
    assert!(scene.armed(true));
}

#[test]
fn what_cannot_be_done_is_told_to_the_strip_as_it_is_and_not_as_if_it_were_done() {
    let scene = scene();
    // A whole screen that the platform does not lend is refused in words (this stand-in lends none until a test says so: a platform that does is in `station/screen_tests.rs`).
    scene.bridge.request(scene.show(ui::Scope::Display { id: 1, name: "Built-in".to_string() }));
    assert!(matches!(scene.strip.step(), ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_))), "{:?}", scene.strip.step());
    assert!(!scene.lent());

    // A window that the platform does not know.
    *scene.open.machine.picks.locked() = Err("no such window".to_string());
    scene.strip.0.locked().dismiss();
    scene.bridge.request(scene.show(window()));
    assert!(matches!(scene.strip.step(), ui::Step::Ended(ref ended) if matches!(&ended.why, ui::EndWhy::Refused(why) if why.contains("no such window"))), "{:?}", scene.strip.step());
    assert!(!scene.lent());

    // No dictation of a window is joined to this bridge (`mic_tests.rs` has one): a press of the microphone asks nothing and the strip stays dark, as it is told.
    *scene.open.machine.picks.locked() = Ok(crate::screen::attended::Picked { window: "w1".into(), generation: "g1".into(), app: "Notes".into(), title: "Notes".into() });
    scene.strip.0.locked().dismiss();
    scene.bridge.request(scene.show(window()));
    let listen = scene.strip.press(ui::Intent::Listen(true)).expect("the press asks");
    scene.bridge.request(listen);
    assert!(!scene.strip.live().listening);
    // A platform that lends no screen offers none.
    assert!(scene.bridge.displays().is_empty());
}

#[test]
fn a_thread_that_is_not_open_is_refused_by_the_controller_and_the_strip_says_why() {
    let scene = scene();
    scene.open.live.thread_ended(THREAD);
    scene.bridge.request(scene.show(window()));
    assert!(matches!(scene.strip.step(), ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_))), "{:?}", scene.strip.step());
    assert!(!scene.lent());
}

#[test]
fn what_is_told_of_another_thread_changes_nothing_on_the_strip() {
    let scene = scene();
    scene.bridge.request(scene.show(window()));
    let mut strip = ui::Ui::new();
    let mut asks = Asks::default();
    strip.choose("mine", ui::Recipient { agent: "Claude".into(), computer: None }, window(), ui::Asked::Person).expect("chosen");
    strip.intend(ui::Intent::Share);
    strip.apply(ui::Event::Granted { frame: None });
    tell(&mut strip, &mut asks, &attended::Event::Held { thread: "another".to_string(), why: attended::Pause::Manual });
    assert_eq!(strip.live().map(|live| live.paused), Some(None));
    tell(&mut strip, &mut asks, &attended::Event::Ended { thread: "another".to_string(), why: attended::Ended::Stopped });
    assert!(strip.live().is_some());
}

#[test]
fn a_question_that_ran_out_is_taken_off_the_strip_and_a_risky_one_is_asked_as_what_it_is() {
    let mut strip = ui::Ui::new();
    strip.choose("t", ui::Recipient { agent: "Claude".into(), computer: None }, window(), ui::Asked::Person).expect("chosen");
    strip.intend(ui::Intent::Share);
    strip.apply(ui::Event::Granted { frame: None });
    let mut asks = Asks::default();
    let target = attended::Target { role: "AXButton".to_string(), name: "Send".to_string(), secure: false, rect: None };
    let ask = |id: &str| attended::Event::Approval { thread: "t".to_string(), id: id.to_string(), target: target.clone(), kind: "click", why: "it sends".to_string() };

    tell(&mut strip, &mut asks, &ask("approval-1"));
    let asked = strip.live().and_then(|live| live.asking.clone()).expect("asked");
    assert_eq!((asked.kind, asked.target.label.as_str()), (ui::AskKind::Risky(ui::Risk::Send), "Send"));

    // The same question told twice is one question; a withdrawn one is gone from the strip.
    tell(&mut strip, &mut asks, &ask("approval-1"));
    assert_eq!(strip.live().and_then(|live| live.asking.as_ref().map(|asked| asked.id)), Some(asked.id));
    tell(&mut strip, &mut asks, &attended::Event::Withdrawn { thread: "t".to_string(), id: "approval-1".to_string() });
    assert!(strip.live().is_some_and(|live| live.asking.is_none()));

    // A number that is no question's answers nothing.
    assert!(asks.take(asked.id).is_none());
}

#[test]
fn how_a_lease_ended_and_why_it_was_held_back_are_told_to_the_strip_in_its_own_words() {
    use attended::Ended as Over;
    assert_eq!(end_of(Over::Stopped), Some(ui::EndWhy::Person));
    assert_eq!(end_of(Over::Escape), Some(ui::EndWhy::DoubleEscape));
    assert_eq!(end_of(Over::WindowGone), Some(ui::EndWhy::WindowGone));
    assert_eq!(end_of(Over::ThreadEnded), Some(ui::EndWhy::ThreadClosed));
    assert_eq!(end_of(Over::Agent), Some(ui::EndWhy::Agent));
    assert!(matches!(end_of(Over::Expired), Some(ui::EndWhy::Lost(_))));
    assert_eq!(end_of(Over::Replaced), None, "a lease that was replaced is followed at once by the one that replaced it");

    use attended::Pause as Held;
    assert_eq!(pause_of(Held::Manual), ui::PauseWhy::Typing);
    assert_eq!(pause_of(Held::Question), ui::PauseWhy::Speaking);
    assert_eq!(pause_of(Held::Focus), ui::PauseWhy::Away);
    assert_eq!(pause_of(Held::Agent), ui::PauseWhy::Agent);
    assert_eq!(pause_of(Held::Person), ui::PauseWhy::Person);
}
