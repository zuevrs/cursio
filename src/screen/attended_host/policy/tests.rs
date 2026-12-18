//! The guard behind the controller's door for a policy, over a fake window: what an agent asks is allowed or refused by the guard's own rules and by what only the host
//! knows, and a person's yes is a yes to the one thing they were asked.

use super::*;
use crate::screen::attended::fake::{Element, Fake};
use crate::screen::attended::{Asker, Caller, Grant, Scope};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

const THREAD: &str = "thread-1";

/// What the person has open and in front of them, as the tests turn it.
struct Eyes {
    thread: Mutex<Option<String>>,
    front: AtomicBool,
}

impl Sight for Eyes {
    fn selected(&self) -> Option<String> {
        self.thread.locked().clone()
    }

    fn foreground(&self) -> bool {
        self.front.load(Ordering::SeqCst)
    }
}

struct Scene {
    controller: Arc<Controller>,
    policy: Arc<GuardPolicy>,
    fake: Arc<Fake>,
    eyes: Arc<Eyes>,
    events: Arc<Mutex<Vec<Event>>>,
}

fn scene(fake: Fake) -> Scene {
    let fake = Arc::new(fake);
    let eyes = Arc::new(Eyes { thread: Mutex::new(Some(THREAD.to_string())), front: AtomicBool::new(true) });
    let policy = GuardPolicy::new(eyes.clone());
    let (now, counter) = (Arc::new(AtomicU64::new(1_000_000)), Arc::new(AtomicU32::new(0)));
    let controller = Arc::new(
        Controller::new(fake.clone())
            .with_guard(policy.clone())
            .with_clock(move || now.load(Ordering::SeqCst))
            .with_ids(move |word| format!("{word}-{}", counter.fetch_add(1, Ordering::SeqCst) + 1)),
    );
    policy.attach(&controller);
    let events = Arc::new(Mutex::new(Vec::new()));
    controller.subscribe({
        let events = events.clone();
        move |event| events.locked().push(event.clone())
    });
    Scene { controller, policy, fake, eyes, events }
}

impl Scene {
    fn lend(&self, authority: Authority) -> Grant {
        self.controller.thread_began(THREAD).expect("a Thread of the tests has a name");
        self.controller.grant(THREAD, "w1", Scope::Window, authority, 60_000).expect("the person's yes is taken")
    }

    fn ask(&self, request: Value) -> Value {
        self.controller.handle(&Asker::new(THREAD, Caller::Agent), &request)
    }

    /// The frame that the agent reads the window at.
    fn frame(&self, grant: &Grant) -> Value {
        let seen = self.ask(json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation }));
        assert_eq!(seen["ok"], true, "{seen}");
        seen["frame"].clone()
    }

    fn on(&self, op: &str, grant: &Grant, frame: &Value, name: &str) -> Value {
        let mut request = json!({
            "v": 1, "op": op, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
            "selector": { "role": "button", "name": name },
        });
        if op == "act" {
            request["action"] = json!({ "kind": "click" });
        }
        self.ask(request)
    }

    fn click(&self, grant: &Grant, frame: &Value, name: &str) -> Value {
        self.on("act", grant, frame, name)
    }

    fn question(&self) -> Option<String> {
        self.events.locked().iter().rev().find_map(|event| match event {
            Event::Approval { id, .. } => Some(id.clone()),
            _ => None,
        })
    }
}

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

#[test]
fn a_plain_press_is_done_for_the_thread_the_person_has_open_and_for_no_other() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    let done = scene.click(&grant, &frame, "Save");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(scene.fake.clicks(), vec!["Save".to_string()]);

    *scene.eyes.thread.locked() = Some("thread-2".to_string());
    let frame = scene.frame(&grant);
    let refused = scene.click(&grant, &frame, "Save");
    assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "denied"), "{refused}");
    assert_eq!(scene.fake.clicks().len(), 1, "nothing reached the window: {refused}");

    *scene.eyes.thread.locked() = None;
    let refused = scene.click(&grant, &frame, "Save");
    assert_eq!(refused["ok"], false, "no Thread in front is no Thread that is worked for: {refused}");
    assert_eq!(scene.fake.clicks().len(), 1);
}

#[test]
fn a_window_that_is_not_in_front_is_not_worked() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    scene.eyes.front.store(false, Ordering::SeqCst);
    let refused = scene.click(&grant, &frame, "Save");
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(scene.fake.clicks().is_empty());
}

#[test]
fn what_cannot_be_taken_back_asks_the_person_and_is_done_once_for_each_yes() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    let asked = scene.click(&grant, &frame, "Delete");
    assert_eq!(code(&asked), "needs_approval", "{asked}");
    assert!(scene.fake.clicks().is_empty());
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");

    let done = scene.click(&grant, &frame, "Delete");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(scene.fake.clicks(), vec!["Delete".to_string()]);

    // The yes is spent: the same again is asked again, and nothing is done until the person says so once more.
    let frame = scene.frame(&grant);
    let again = scene.click(&grant, &frame, "Delete");
    assert_eq!(code(&again), "needs_approval", "{again}");
    assert_eq!(scene.fake.clicks().len(), 1);
}

#[test]
fn a_yes_to_one_thing_is_never_taken_for_a_yes_to_another() {
    let scene = scene(Fake::new("Fixture").with_element(Element::new("button", "Send")));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let delete = scene.question().expect("asked about Delete");
    scene.controller.approve(THREAD, &delete).expect("yes to Delete");

    // The agent asks about something else before it comes back to what was approved.
    assert_eq!(code(&scene.click(&grant, &frame, "Send")), "needs_approval");
    let again = scene.click(&grant, &frame, "Delete");
    assert!(again["ok"] == true || code(&again) == "needs_approval", "{again}");

    for _ in 0..3 {
        let frame = scene.frame(&grant);
        let sent = scene.click(&grant, &frame, "Send");
        assert_eq!(code(&sent), "needs_approval", "the person never said yes to Send: {sent}");
    }
    assert!(!scene.fake.clicks().contains(&"Send".to_string()), "{:?}", scene.fake.clicks());
}

#[test]
fn a_look_only_lease_gives_the_guard_no_right_to_work_and_pointing_is_still_allowed() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::View);
    assert!(scene.policy.inner.locked().held.is_none(), "the guard holds a lease only for work");
    let frame = scene.frame(&grant);

    let pointed = scene.on("show", &grant, &frame, "Save");
    assert_eq!(pointed["ok"], true, "{pointed}");
    let worked = scene.click(&grant, &frame, "Save");
    assert_eq!(worked["ok"], false, "{worked}");
    assert!(scene.fake.clicks().is_empty());
}

#[test]
fn the_guards_lease_ends_with_the_controllers_and_a_new_one_is_a_new_grant() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::Do);
    assert!(scene.policy.inner.locked().held.is_some());

    scene.controller.thread_ended(THREAD);
    assert!(scene.policy.inner.locked().held.is_none(), "the lease ended and the guard let it go");

    let grant_again = scene.lend(Authority::Do);
    assert_ne!(grant.lease, grant_again.lease);
    let frame = scene.frame(&grant_again);
    assert_eq!(scene.click(&grant_again, &frame, "Save")["ok"], true);
}

#[test]
fn a_request_that_the_controller_did_not_vouch_for_is_refused() {
    let scene = scene(Fake::new("Fixture"));
    let reply = scene.policy.handle(&json!({ "v": 1, "op": "act", "thread": THREAD, "lease": "l", "window": "w1", "generation": "g1", "frame": "f1",
        "selector": { "role": "button", "name": "Save" }, "action": { "kind": "click" } }));
    assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "not_connected"), "{reply}");
}

#[test]
fn a_backend_that_does_not_say_whether_a_field_is_secret_is_not_worked() {
    let scene = scene(Fake::new("Fixture").with_silent_facts());
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    let refused = scene.click(&grant, &frame, "Save");
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(scene.fake.clicks().is_empty());
}

#[test]
fn a_window_of_an_app_that_holds_secrets_is_not_worked_and_one_that_asks_to_allow_is_asked_about_each_time() {
    let secret = scene(Fake::new("1Password 7"));
    let grant = secret.lend(Authority::Do);
    let frame = secret.frame(&grant);
    let refused = secret.click(&grant, &frame, "Save");
    assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "protected"), "{refused}");
    assert!(secret.fake.clicks().is_empty());

    let settings = scene(Fake::new("System Settings"));
    let grant = settings.lend(Authority::Do);
    let frame = settings.frame(&grant);
    let asked = settings.click(&grant, &frame, "Save");
    assert_eq!(code(&asked), "needs_approval", "anything done in a prompt is a permission given: {asked}");
    assert!(settings.fake.clicks().is_empty());
}
