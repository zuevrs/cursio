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

/// The kind of element that the person was last asked about, as the question names it.
fn asked_about(scene: &Scene) -> Option<(String, String)> {
    scene.events.locked().iter().rev().find_map(|event| match event {
        Event::Approval { target, .. } => Some((target.role.clone(), target.name.clone())),
        _ => None,
    })
}

/// A click on the element that the reference of the frame points at.
fn click_ref(scene: &Scene, grant: &Grant, frame: &Value, reference: &str) -> Value {
    scene.ask(json!({
        "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": { "ref": reference }, "action": { "kind": "click" },
    }))
}

/// Keys pressed in the Name field, which is an ordinary one.
fn keys_in(scene: &Scene, grant: &Grant, frame: &Value, field: &str, keys: &[&str]) -> Value {
    scene.ask(json!({
        "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": { "role": "textfield", "name": field }, "action": { "kind": "key", "keys": keys },
    }))
}

/// How many keys were put to the window. The fake takes no keys, so a request that was let through ends as a failure there, and one that was refused or asked
/// about never got that far.
fn keys_that_reached(scene: &Scene) -> usize {
    scene.fake.seen().iter().filter(|request| request["op"] == "act" && request["action"]["kind"] == "key").count()
}

#[test]
fn a_yes_to_delete_is_not_spent_on_send_when_a_new_layout_puts_send_where_delete_was() {
    let fake = Fake::new("Fixture").with_element(Element::new("button", "Send"));
    fake.without("Save");
    let scene = scene(fake);
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    // e0 is Delete: the person is asked and says yes.
    assert_eq!(code(&click_ref(&scene, &grant, &frame, "e0")), "needs_approval");
    assert_eq!(asked_about(&scene), Some(("button".to_string(), "Delete".to_string())));
    let delete = scene.question().expect("the person is asked about Delete");
    scene.controller.approve(THREAD, &delete).expect("their yes to Delete is taken");

    // The elements are laid out again with the same frame, and e0 is now Send.
    scene.fake.reverse();
    let again = click_ref(&scene, &grant, &frame, "e0");
    assert_eq!(code(&again), "needs_approval", "the yes was to Delete: {again}");
    assert!(scene.fake.clicks().is_empty(), "nothing was clicked: {:?}", scene.fake.clicks());
    assert_eq!(asked_about(&scene), Some(("button".to_string(), "Send".to_string())), "the person is asked about what is there now");
    let send = scene.question().expect("the person is asked about Send");
    assert_ne!(send, delete);

    // Their yes to Send is for Send, and once.
    scene.controller.approve(THREAD, &send).expect("their yes to Send is taken");
    let done = click_ref(&scene, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(scene.fake.clicks(), vec!["Send".to_string()]);
    let frame = scene.frame(&grant);
    assert_eq!(code(&click_ref(&scene, &grant, &frame, "e0")), "needs_approval", "that yes is spent");
    assert_eq!(scene.fake.clicks().len(), 1);
}

#[test]
fn a_yes_to_one_delete_is_not_spent_on_another_that_takes_its_place() {
    let fake = Fake::new("Fixture").with_element(Element::new("button", "Remove"));
    for gone in ["Save", "Name", "Password"] {
        fake.without(gone);
    }
    let scene = scene(fake);
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    assert_eq!(code(&click_ref(&scene, &grant, &frame, "e0")), "needs_approval");
    let delete = scene.question().expect("the person is asked about Delete");
    scene.controller.approve(THREAD, &delete).expect("their yes to Delete is taken");

    // Both are a delete of the same weight, and the person said yes to one of them.
    scene.fake.reverse();
    let again = click_ref(&scene, &grant, &frame, "e0");
    assert_eq!(code(&again), "needs_approval", "{again}");
    assert_eq!(asked_about(&scene), Some(("button".to_string(), "Remove".to_string())));
    assert!(scene.fake.clicks().is_empty(), "{:?}", scene.fake.clicks());
}

#[test]
fn a_yes_is_no_use_when_the_same_place_now_holds_a_secret_field() {
    let fake = Fake::new("Fixture");
    fake.without("Save");
    let scene = scene(fake);
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    assert_eq!(code(&click_ref(&scene, &grant, &frame, "e0")), "needs_approval");
    let delete = scene.question().expect("the person is asked about Delete");
    scene.controller.approve(THREAD, &delete).expect("their yes to Delete is taken");

    // [Delete, Name, Password] laid out again: e0 is the password.
    scene.fake.reverse();
    let again = click_ref(&scene, &grant, &frame, "e0");
    assert_eq!((again["ok"].clone(), code(&again)), (json!(false), "protected"), "{again}");
    assert!(scene.fake.clicks().is_empty());
}

#[test]
fn everything_selected_and_deleted_asks_the_person_and_no_key_reaches_the_window_unasked() {
    for select in ["cmd-a", "ctrl-a"] {
        // In the keys of one action.
        let (scene, grant, frame) = scene_of_one_lease();
        let asked = keys_in(&scene, &grant, &frame, "Name", &[select, "backspace"]);
        assert_eq!(code(&asked), "needs_approval", "{select}: {asked}");
        assert_eq!(keys_that_reached(&scene), 0, "{select}: the window was not touched");
        let id = scene.question().expect("the person is asked");
        let why = scene.events.locked().iter().rev().find_map(|event| match event {
            Event::Approval { why, .. } => Some(why.clone()),
            _ => None,
        });
        assert!(why.is_some_and(|why| why.contains("deletes")), "{select}: the person is told what it does");

        // Their yes is for that, once.
        scene.controller.approve(THREAD, &id).expect("their yes is taken");
        keys_in(&scene, &grant, &frame, "Name", &[select, "backspace"]);
        assert_eq!(keys_that_reached(&scene), 1, "{select}: the yes let it through");
        let again = keys_in(&scene, &grant, &frame, "Name", &[select, "backspace"]);
        assert_eq!(code(&again), "needs_approval", "{select}: {again}");
        assert_eq!(keys_that_reached(&scene), 1, "{select}: the yes is spent");

        // In two requests: the select-all only selects, and the delete after it is asked about.
        let (scene, grant, frame) = scene_of_one_lease();
        keys_in(&scene, &grant, &frame, "Name", &[select]);
        assert_eq!(keys_that_reached(&scene), 1, "{select}: the select-all alone is let through");
        let asked = keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
        assert_eq!(code(&asked), "needs_approval", "{select} and then backspace: {asked}");
        assert_eq!(keys_that_reached(&scene), 1, "{select} and then backspace: the delete did not reach the window");
    }
}

/// A scene with the Do lease lent, and the frame that the agent read.
fn scene_of_one_lease() -> (Scene, Grant, Value) {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    (scene, grant, frame)
}

#[test]
fn a_secret_field_is_never_emptied_with_a_yes_or_without() {
    let (scene, grant, frame) = scene_of_one_lease();
    for keys in [&["cmd-a", "backspace"][..], &["ctrl-a", "delete"], &["cmd-a"], &["backspace"]] {
        let refused = keys_in(&scene, &grant, &frame, "Password", keys);
        assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "protected"), "{keys:?}: {refused}");
    }
    assert!(scene.question().is_none(), "the person is never asked: it is theirs to type");
    assert_eq!(keys_that_reached(&scene), 0);

    // A yes to the keys in an ordinary field is no yes to them in a secret one.
    assert_eq!(code(&keys_in(&scene, &grant, &frame, "Name", &["cmd-a", "backspace"])), "needs_approval");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    let refused = keys_in(&scene, &grant, &frame, "Password", &["cmd-a", "backspace"]);
    assert_eq!(code(&refused), "protected", "{refused}");
    assert_eq!(keys_that_reached(&scene), 0);
}

#[test]
fn stop_takes_back_the_yes_to_empty_a_field() {
    let (scene, grant, frame) = scene_of_one_lease();
    assert_eq!(code(&keys_in(&scene, &grant, &frame, "Name", &["cmd-a", "backspace"])), "needs_approval");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");

    // The person stops it.
    let stopped = scene.controller.handle(&Asker::new("", Caller::Person), &json!({ "v": 1, "op": "stop" }));
    assert_eq!(stopped["ok"], true, "{stopped}");
    let late = keys_in(&scene, &grant, &frame, "Name", &["cmd-a", "backspace"]);
    assert_eq!(late["ok"], false, "{late}");
    assert_eq!(keys_that_reached(&scene), 0, "nothing was put to the window after Stop");

    // A new lease is a new question: the old yes is gone.
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    assert_eq!(code(&keys_in(&scene, &grant, &frame, "Name", &["cmd-a", "backspace"])), "needs_approval");
    assert_eq!(keys_that_reached(&scene), 0);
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
