//! The guard behind the controller's door for a policy, over a fake window: what an agent asks is allowed or refused by the guard's own rules and by what only the host
//! knows, and a person's yes is a yes to the one thing they were asked.

use super::*;
use crate::screen::attended::fake::{Element, Fake};
use crate::screen::attended::{Asker, Caller, Grant, Scope};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

mod lease;
mod outcome;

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
    /// The controller's clock, which stands still until it is moved.
    now: Arc<AtomicU64>,
}

fn scene(fake: Fake) -> Scene {
    let fake = Arc::new(fake);
    let eyes = Arc::new(Eyes { thread: Mutex::new(Some(THREAD.to_string())), front: AtomicBool::new(true) });
    let policy = GuardPolicy::new(eyes.clone());
    let (now, counter) = (Arc::new(AtomicU64::new(1_000_000)), Arc::new(AtomicU32::new(0)));
    let controller = Arc::new(
        Controller::new(fake.clone())
            .with_guard(policy.clone())
            .with_clock({
                let now = now.clone();
                move || now.load(Ordering::SeqCst)
            })
            .with_ids(move |word| format!("{word}-{}", counter.fetch_add(1, Ordering::SeqCst) + 1)),
    );
    policy.attach(&controller);
    let events = Arc::new(Mutex::new(Vec::new()));
    controller.subscribe({
        let events = events.clone();
        move |event| events.locked().push(event.clone())
    });
    Scene { controller, policy, fake, eyes, events, now }
}

impl Scene {
    fn lend(&self, authority: Authority) -> Grant {
        self.lend_for(authority, 60_000)
    }

    fn lend_for(&self, authority: Authority, ttl_ms: u64) -> Grant {
        self.controller.thread_began(THREAD).expect("a Thread of the tests has a name");
        self.controller.grant(THREAD, "w1", Scope::Window, authority, ttl_ms).expect("the person's yes is taken")
    }

    /// Moves the clock.
    fn wait(&self, ms: u64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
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

/// How many keys were put to the window. The fake takes no keys until it is told to (`with_keys`), so a request that was let through ends as a failure there, and one that was
/// refused or asked about never got that far.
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

/// The same over a window that takes the keys put to it, as a real one does, and stays as it was seen, so that the frame that was read goes on being the one.
fn scene_of_one_lease_taking_keys() -> (Scene, Grant, Value) {
    let scene = scene(Fake::new("Fixture").with_keys().with_steady_frames());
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

// ---- from the open question to the answer, on the real guard and the real controller over a fake window ----------------------------------------------------------

/// The id of the question that the Thread's strip shows now, if there is one.
fn asking(scene: &Scene) -> Option<String> {
    scene.controller.state(THREAD).asking.map(|asking| asking.id)
}

/// The words that the person was last asked in.
fn asked_why(scene: &Scene) -> Option<String> {
    scene.events.locked().iter().rev().find_map(|event| match event {
        Event::Approval { why, .. } => Some(why.clone()),
        _ => None,
    })
}

fn questions(scene: &Scene) -> usize {
    scene.events.locked().iter().filter(|event| matches!(event, Event::Approval { .. })).count()
}

/// Text typed into a field, on a frame.
fn typed_into(scene: &Scene, grant: &Grant, frame: &Value, field: &str, text: &str) -> Value {
    scene.ask(json!({
        "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": { "role": "textfield", "name": field }, "action": { "kind": "type", "text": text },
    }))
}

#[test]
fn an_answer_that_is_not_to_the_question_asked_is_not_taken_and_the_right_one_is_taken_once() {
    let (scene, grant, frame) = scene_of_one_lease();
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let id = scene.question().expect("the person is asked");

    // Another number, none, and the number of this question said for another Thread: none of them is the person's yes or no to it.
    for (thread, said) in [(THREAD, "approval-9999"), (THREAD, ""), ("thread-2", id.as_str())] {
        assert!(scene.controller.approve(thread, said).is_err(), "a yes to `{said}` for {thread}");
        assert!(scene.controller.decline(thread, said).is_err(), "a no to `{said}` for {thread}");
    }
    assert_eq!(asking(&scene).as_deref(), Some(id.as_str()), "the question is still the person's to answer");
    let again = scene.click(&grant, &frame, "Delete");
    assert_eq!(code(&again), "needs_approval", "nothing was said yes to: {again}");
    assert_eq!(questions(&scene), 1, "the same question, not another");
    assert!(scene.fake.clicks().is_empty());

    // The one answer to it is taken, and it is for one doing.
    scene.controller.approve(THREAD, &id).expect("the answer to this question is taken");
    assert!(scene.controller.approve(THREAD, &id).is_err(), "a question is answered once");
    let done = scene.click(&grant, &frame, "Delete");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(scene.fake.clicks(), vec!["Delete".to_string()]);
    let frame = scene.frame(&grant);
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval", "that yes is spent");
    assert_eq!(scene.fake.clicks().len(), 1);
}

#[test]
fn an_answer_to_a_question_that_another_took_the_place_of_is_not_taken() {
    let (scene, grant, frame) = {
        let scene = scene(Fake::new("Fixture").with_element(Element::new("button", "Send")));
        let grant = scene.lend(Authority::Do);
        let frame = scene.frame(&grant);
        (scene, grant, frame)
    };
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let delete = scene.question().expect("asked about Delete");
    assert_eq!(code(&scene.click(&grant, &frame, "Send")), "needs_approval");
    let send = scene.question().expect("asked about Send");
    assert_ne!(delete, send);
    assert!(
        scene.events.locked().iter().any(|event| matches!(event, Event::Withdrawn { id, .. } if *id == delete)),
        "the person's strip is told that the first question is not asked any more"
    );

    // The yes that was meant for Delete is no yes to anything now: the question that it answered is gone.
    assert!(scene.controller.approve(THREAD, &delete).is_err());
    assert_eq!(asking(&scene).as_deref(), Some(send.as_str()));
    let again = scene.click(&grant, &frame, "Delete");
    assert_eq!(code(&again), "needs_approval", "{again}");
    assert!(scene.fake.clicks().is_empty(), "nothing was done on a yes to a question that was taken back");

    // Asking about Delete again took the place of the one about Send. The answer to that is not taken either, and the one to the newest is.
    let newest = scene.question().expect("asked about Delete again");
    assert!(scene.controller.approve(THREAD, &send).is_err());
    scene.controller.approve(THREAD, &newest).expect("the newest question is answered");
    assert_eq!(scene.click(&grant, &frame, "Delete")["ok"], true);
    assert_eq!(scene.fake.clicks(), vec!["Delete".to_string()], "Send was never said yes to");
}

#[test]
fn a_question_is_taken_back_by_stop_and_the_answer_that_comes_late_is_not_taken() {
    let (scene, grant, frame) = scene_of_one_lease();
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let id = scene.question().expect("the person is asked");

    let stopped = scene.controller.handle(&Asker::new("", Caller::Person), &json!({ "v": 1, "op": "stop" }));
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert!(scene.controller.approve(THREAD, &id).is_err(), "the lease is over: nothing waits for a yes");
    assert_eq!(asking(&scene), None);

    // A new lease is a new question, and the number of the old one answers nothing.
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let new = scene.question().expect("asked again");
    assert_ne!(new, id);
    assert!(scene.controller.approve(THREAD, &id).is_err());
    assert!(scene.fake.clicks().is_empty());
}

#[test]
fn a_no_that_comes_after_a_yes_that_was_not_yet_used_takes_the_yes_back() {
    let (scene, grant, frame) = scene_of_one_lease();
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");

    // They change their mind before the agent asks again: the last word is the one that stands.
    scene.controller.decline(THREAD, &id).expect("their no is taken");
    assert!(scene.controller.approve(THREAD, &id).is_err(), "a question that was said no to is not said yes to later");
    let late = scene.click(&grant, &frame, "Delete");
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), "denied"), "{late}");
    assert!(scene.fake.clicks().is_empty(), "nothing was done on a yes that was taken back");
    assert_eq!(questions(&scene), 1, "and the agent that asks again is not put to the person again on this screen");

    // Another sight of the screen is asked about anew, and a yes to that is for that.
    scene.fake.change();
    let frame = scene.frame(&grant);
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let new = scene.question().expect("asked again on another screen");
    scene.controller.approve(THREAD, &new).expect("their yes is taken");
    assert_eq!(scene.click(&grant, &frame, "Delete")["ok"], true);
    assert_eq!(scene.fake.clicks(), vec!["Delete".to_string()]);
}

#[test]
fn an_answer_to_a_screen_that_has_changed_or_to_a_question_that_ran_out_is_not_taken() {
    let scene = scene(Fake::new("Fixture"));
    let grant = scene.lend_for(Authority::Do, 600_000);
    let frame = scene.frame(&grant);

    // The window changed and the agent looked again: the person was asked about a screen that is not there now.
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let id = scene.question().expect("the person is asked");
    scene.fake.change();
    let frame = scene.frame(&grant);
    assert!(scene.controller.approve(THREAD, &id).is_err(), "the yes is for a screen that is gone");
    assert!(scene.events.locked().iter().any(|event| matches!(event, Event::Withdrawn { id: gone, .. } if *gone == id)));
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    assert!(scene.fake.clicks().is_empty());

    // A question that ran out is not answered.
    let id = scene.question().expect("asked about the screen that is there");
    scene.wait(61_000);
    assert!(scene.controller.approve(THREAD, &id).is_err(), "the question ran out");
    assert_eq!(asking(&scene), None);

    // A yes that ran out is not spent: the agent is put to the person again.
    let frame = scene.frame(&grant);
    assert_eq!(code(&scene.click(&grant, &frame, "Delete")), "needs_approval");
    let id = scene.question().expect("asked again");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    scene.wait(61_000);
    let late = scene.click(&grant, &frame, "Delete");
    assert_eq!(code(&late), "needs_approval", "{late}");
    assert!(scene.fake.clicks().is_empty(), "nothing was done on a yes that ran out");
}

#[test]
fn the_agents_own_words_cannot_carry_the_persons_yes_to_the_policy() {
    let (scene, grant, frame) = scene_of_one_lease();
    let asked = json!({
        "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": { "role": "button", "name": "Delete" }, "action": { "kind": "click" },
    });
    for (key, value) in [
        ("host", json!({ "approval": "approval-1", "thread": THREAD, "caller": "person" })),
        ("approval", json!("approval-1")),
        ("approved", json!(true)),
        ("yes", json!(true)),
    ] {
        let reply = scene.ask(with_key(&asked, key, value));
        assert_eq!(reply["ok"], false, "{key}: {reply}");
    }
    assert!(scene.fake.clicks().is_empty(), "nothing was done on the agent's word that the person said yes");
    assert_eq!(questions(&scene), 0, "a request that is not the door's is not even put to the person");

    // The same request, in the door's own words, is put to the person, and is done on their yes only.
    assert_eq!(code(&scene.ask(asked.clone())), "needs_approval");
    assert!(scene.fake.clicks().is_empty());
}

fn with_key(request: &Value, key: &str, value: Value) -> Value {
    let mut request = request.clone();
    request[key] = value;
    request
}

#[test]
fn a_yes_to_what_sends_is_not_spent_when_the_same_text_would_now_take_the_place_of_a_selection() {
    let (scene, grant, frame) = scene_of_one_lease();
    // A line that ends in a return is sent where a field sends on return: the person is told so, and says yes.
    let asked = typed_into(&scene, &grant, &frame, "Name", "hello\n");
    assert_eq!(code(&asked), "needs_approval", "{asked}");
    assert!(asked_why(&scene).is_some_and(|why| why.contains("sends")));
    let sends = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &sends).expect("their yes is taken");

    // Meanwhile everything in the window is selected, and the same text would take its place: it deletes what is there, and that is what the person was not asked.
    keys_in(&scene, &grant, &frame, "Name", &["cmd-a"]);
    assert_eq!(keys_that_reached(&scene), 1, "the select-all alone is let through");
    let again = typed_into(&scene, &grant, &frame, "Name", "hello\n");
    assert_eq!(code(&again), "needs_approval", "the yes was to a send, and this deletes: {again}");
    assert!(scene.fake.typed().is_empty(), "nothing was typed on a yes to another thing: {:?}", scene.fake.typed());
    assert!(asked_why(&scene).is_some_and(|why| why.contains("deletes")), "the person is asked in the words of what it does now");
    assert_eq!(questions(&scene), 2);

    // Their yes to that is for that, and once.
    let deletes = scene.question().expect("the person is asked about the deletion");
    assert_ne!(deletes, sends);
    scene.controller.approve(THREAD, &deletes).expect("their yes is taken");
    let done = typed_into(&scene, &grant, &frame, "Name", "hello\n");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(scene.fake.typed(), vec![("Name".to_string(), "hello\n".to_string())]);
}

#[test]
fn a_yes_through_the_guard_is_not_spent_on_a_twin_that_the_layout_put_in_another_place() {
    // Two buttons that are called Remove, one above the other.
    let fake = Fake::new("Fixture");
    for gone in ["Save", "Delete", "Name", "Password"] {
        fake.without(gone);
    }
    fake.add(Element::new("button", "Remove").at(10.0, 20.0));
    fake.add(Element::new("button", "Remove").at(10.0, 60.0));
    let scene = scene(fake);
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    // The person says yes to the one on top.
    assert_eq!(code(&click_ref(&scene, &grant, &frame, "e0")), "needs_approval");
    let top = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &top).expect("their yes is taken");

    // The window lays them out again, with the same frame and the same reference: e0 is the one that was below, and the same words tell both.
    scene.fake.reverse();
    let again = click_ref(&scene, &grant, &frame, "e0");
    assert_eq!(code(&again), "needs_approval", "the yes was to the one on top: {again}");
    assert!(scene.fake.clicks().is_empty(), "nothing was clicked: {:?}", scene.fake.clicks());
    assert_eq!(questions(&scene), 2, "the person is asked about the one that is there now");

    // The yes to the one on top is kept for it: when it is back where it was, it is done, once.
    scene.fake.reverse();
    let done = click_ref(&scene, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "the person's yes to the one on top is for the one on top, wherever e0 points: {done}");
    assert_eq!(scene.fake.clicks(), vec!["Remove".to_string()]);
    let frame = scene.frame(&grant);
    assert_eq!(code(&click_ref(&scene, &grant, &frame, "e0")), "needs_approval", "that yes is spent");
    assert_eq!(scene.fake.clicks().len(), 1);
}

#[test]
fn text_typed_over_a_selection_that_an_earlier_request_made_asks_the_person_and_is_typed_once_for_each_yes() {
    let (scene, grant, frame) = scene_of_one_lease();
    // Writing into a field where nothing is selected is writing: it is not asked about, as before.
    let fresh = typed_into(&scene, &grant, &frame, "Name", "first");
    assert_eq!(fresh["ok"], true, "{fresh}");
    assert!(scene.question().is_none());
    let frame = scene.frame(&grant);

    keys_in(&scene, &grant, &frame, "Name", &["cmd-a"]);
    assert_eq!(keys_that_reached(&scene), 1, "the select-all alone is let through");
    let asked = typed_into(&scene, &grant, &frame, "Name", "second");
    assert_eq!(code(&asked), "needs_approval", "{asked}");
    assert!(asked_why(&scene).is_some_and(|why| why.contains("deletes")), "the person is told what it does");
    assert_eq!(scene.fake.typed().len(), 1, "nothing went into the field before the yes");
    let id = scene.question().expect("the person is asked");

    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    let done = typed_into(&scene, &grant, &frame, "Name", "second");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(scene.fake.typed().len(), 2);

    // Mended to a deliberate change: the text took the place of what was selected, so more text is text again and is not asked about (it used to be asked about
    // again). The yes is used up all the same: what is selected anew is asked about anew.
    let frame = scene.frame(&grant);
    let more = typed_into(&scene, &grant, &frame, "Name", "third");
    assert_eq!(more["ok"], true, "{more}");
    assert_eq!(scene.fake.typed().len(), 3);
    assert_eq!(questions(&scene), 1, "the person was asked once, for the one deletion");
    let frame = scene.frame(&grant);
    keys_in(&scene, &grant, &frame, "Name", &["cmd-a"]);
    assert_eq!(code(&typed_into(&scene, &grant, &frame, "Name", "fourth")), "needs_approval");
    assert_eq!(scene.fake.typed().len(), 3);
}

#[test]
fn text_typed_over_a_part_that_a_motion_with_shift_selected_asks_the_person_and_text_after_the_yes_is_text_again() {
    let (scene, grant, frame) = scene_of_one_lease();
    // Moving the cursor asks nothing, and writing after it is writing.
    keys_in(&scene, &grant, &frame, "Name", &["left"]);
    keys_in(&scene, &grant, &frame, "Name", &["home"]);
    assert_eq!(keys_that_reached(&scene), 2, "plain moves are let through");
    let fresh = typed_into(&scene, &grant, &frame, "Name", "first");
    assert_eq!(fresh["ok"], true, "{fresh}");
    assert_eq!(questions(&scene), 0);
    let frame = scene.frame(&grant);

    // A part is selected by a motion held with shift: that is let through as well, and text over it is asked about as a deletion.
    keys_in(&scene, &grant, &frame, "Name", &["alt-shift-left"]);
    assert_eq!(keys_that_reached(&scene), 3, "a motion held with shift alone is let through");
    let asked = typed_into(&scene, &grant, &frame, "Name", "second");
    assert_eq!(code(&asked), "needs_approval", "{asked}");
    assert!(asked_why(&scene).is_some_and(|why| why.contains("deletes")), "the person is told what it does");
    assert_eq!(scene.fake.typed().len(), 1, "nothing went into the field before the yes");
    let id = scene.question().expect("the person is asked");

    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    let done = typed_into(&scene, &grant, &frame, "Name", "second");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(scene.fake.typed().len(), 2);

    // The text took the place of what was selected: more text and a delete are text again, and the person is not asked.
    let frame = scene.frame(&grant);
    let more = typed_into(&scene, &grant, &frame, "Name", "third");
    assert_eq!(more["ok"], true, "{more}");
    let frame = scene.frame(&grant);
    keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
    assert_eq!(keys_that_reached(&scene), 4, "a bare delete is let through");
    assert_eq!(scene.fake.typed().len(), 3);
    assert_eq!(questions(&scene), 1, "the person was asked once, for the one deletion");

    // A part that is selected anew is a new question: the yes of the first is spent.
    keys_in(&scene, &grant, &frame, "Name", &["shift-right"]);
    assert_eq!(code(&typed_into(&scene, &grant, &frame, "Name", "fourth")), "needs_approval");
    assert_eq!(scene.fake.typed().len(), 3);
    assert_eq!(questions(&scene), 2);
}

#[test]
fn keys_that_write_over_a_part_that_a_motion_with_shift_selected_ask_the_person_and_a_secret_field_is_never_written_over() {
    // Mended to a deliberate change: the keys that the yes let through end the selection only when the window took them (a window that refuses them ends nothing, which
    // `outcome` holds), so this one takes them, and every line below holds as it was.
    let (scene, grant, frame) = scene_of_one_lease_taking_keys();
    keys_in(&scene, &grant, &frame, "Name", &["shift-up"]);
    assert_eq!(keys_that_reached(&scene), 1, "the selection alone is let through");
    for keys in [&["backspace"][..], &["cmd-x"], &["cmd-v"], &["shift-left", "space"], &["h"]] {
        let asked = keys_in(&scene, &grant, &frame, "Name", keys);
        assert_eq!(code(&asked), "needs_approval", "{keys:?}: {asked}");
    }
    assert_eq!(keys_that_reached(&scene), 1, "no key reached the window unasked");
    assert!(asked_why(&scene).is_some_and(|why| why.contains("deletes")), "the person is told what it does");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    keys_in(&scene, &grant, &frame, "Name", &["h"]);
    assert_eq!(keys_that_reached(&scene), 2, "the yes let the keys that were asked about through");

    // They took the place of what was selected: what is written next is writing, and a bare delete is not asked about.
    let questions_before = questions(&scene);
    keys_in(&scene, &grant, &frame, "Name", &["i"]);
    keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
    assert_eq!(keys_that_reached(&scene), 4);
    assert_eq!(questions(&scene), questions_before);

    // A secret field is refused whatever it is selected or written with, and the person is not asked.
    for refused in [
        keys_in(&scene, &grant, &frame, "Password", &["shift-left"]),
        keys_in(&scene, &grant, &frame, "Password", &["shift-left", "backspace"]),
        keys_in(&scene, &grant, &frame, "Password", &["backspace"]),
        typed_into(&scene, &grant, &frame, "Password", "hunter2"),
    ] {
        assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "protected"), "{refused}");
    }
    assert_eq!(questions(&scene), questions_before);
    assert_eq!(keys_that_reached(&scene), 4);
}

#[test]
fn keys_that_write_over_a_selection_ask_the_person_and_a_secret_field_is_never_written_over() {
    let (scene, grant, frame) = scene_of_one_lease();
    for keys in [&["cmd-a", "h"][..], &["ctrl-a", "cmd-v"], &["cmd-a", "space"]] {
        let asked = keys_in(&scene, &grant, &frame, "Name", keys);
        assert_eq!(code(&asked), "needs_approval", "{keys:?}: {asked}");
    }
    assert_eq!(keys_that_reached(&scene), 0, "no key reached the window unasked");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    keys_in(&scene, &grant, &frame, "Name", &["cmd-a", "space"]);
    assert_eq!(keys_that_reached(&scene), 1, "the yes let the keys that were asked about through");

    // A secret field is refused whatever it is written with, and the person is not asked.
    let questions_before = questions(&scene);
    for refused in [
        keys_in(&scene, &grant, &frame, "Password", &["cmd-a", "h"]),
        keys_in(&scene, &grant, &frame, "Password", &["cmd-v"]),
        typed_into(&scene, &grant, &frame, "Password", "hunter2"),
    ] {
        assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "protected"), "{refused}");
    }
    assert_eq!(questions(&scene), questions_before);
    assert_eq!(keys_that_reached(&scene), 1);
}

// ---- the keys that a text field of a Mac has beside Backspace, Delete, cut and paste, through the controller and the guard over a fake window --------------------

/// The keys that delete by control and the one that pastes, in the spellings that the boundary takes.
const BY_CONTROL: [&str; 10] = ["ctrl-h", "ctrl-d", "ctrl-k", "ctrl-y", "CTRL-H", "Control+D", "control-k", "ctrl-shift-k", "alt-ctrl-h", "cmd-ctrl-d"];

#[test]
fn control_keys_that_delete_ask_the_person_after_a_selection_in_every_spelling_and_none_reaches_the_window_unasked() {
    // Mended to a deliberate change, as the test above is: the window takes the keys that the yes let through, so that they end the selection.
    let (scene, grant, frame) = scene_of_one_lease_taking_keys();
    // Nothing is known to be selected: the keys are let through to the window, as the bare delete keys are.
    for key in ["ctrl-h", "ctrl-d", "ctrl-k", "ctrl-y"] {
        keys_in(&scene, &grant, &frame, "Name", &[key]);
    }
    assert_eq!(keys_that_reached(&scene), 4);
    assert_eq!(questions(&scene), 0);

    // The select-all alone is let through, and from then on the keys ask: nothing reaches the window before the person has said yes.
    keys_in(&scene, &grant, &frame, "Name", &["cmd-a"]);
    assert_eq!(keys_that_reached(&scene), 5, "the select-all alone is let through");
    for key in BY_CONTROL {
        let asked = keys_in(&scene, &grant, &frame, "Name", &[key]);
        assert_eq!(code(&asked), "needs_approval", "{key}: {asked}");
        assert!(asked_why(&scene).is_some_and(|why| why.contains("deletes")), "{key}: the person is told what it does");
    }
    assert_eq!(keys_that_reached(&scene), 5, "no key reached the window unasked");

    // Their yes is for the one that was asked about last: it is put to the window once, and what was selected is taken away by it.
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    keys_in(&scene, &grant, &frame, "Name", &["cmd-ctrl-d"]);
    assert_eq!(keys_that_reached(&scene), 6, "the yes let the key that was asked about through");
    let questions_before = questions(&scene);
    keys_in(&scene, &grant, &frame, "Name", &["ctrl-k"]);
    keys_in(&scene, &grant, &frame, "Name", &["backspace"]);
    assert_eq!(keys_that_reached(&scene), 8, "nothing is selected now: the keys that follow are keys again");
    assert_eq!(questions(&scene), questions_before);
}

#[test]
fn a_yes_to_a_control_key_is_no_yes_to_another_key_that_deletes_and_is_used_once() {
    let (scene, grant, frame) = scene_of_one_lease();
    keys_in(&scene, &grant, &frame, "Name", &["shift-left"]);
    assert_eq!(code(&keys_in(&scene, &grant, &frame, "Name", &["ctrl-h"])), "needs_approval");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");

    // The agent asks for other keys that delete or write over what is selected, before it comes back to the one that was asked about: none of them is let through.
    for other in ["ctrl-d", "ctrl-k", "backspace", "cmd-x", "cmd-v", "ctrl-y", "h"] {
        let asked = keys_in(&scene, &grant, &frame, "Name", &[other]);
        assert_eq!(code(&asked), "needs_approval", "a yes to ctrl-h is no yes to {other}: {asked}");
    }
    assert_eq!(keys_that_reached(&scene), 1, "only the motion with shift reached the window");

    // Asked about afresh and answered, a key is put to the window once, and what is selected anew is asked about anew.
    let id = scene.question().expect("the person is asked about the latest");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    keys_in(&scene, &grant, &frame, "Name", &["h"]);
    assert_eq!(keys_that_reached(&scene), 2);
    keys_in(&scene, &grant, &frame, "Name", &["shift-right"]);
    assert_eq!(code(&keys_in(&scene, &grant, &frame, "Name", &["ctrl-k"])), "needs_approval");
    assert_eq!(keys_that_reached(&scene), 3);
}

#[test]
fn a_press_neither_makes_a_selection_nor_ends_one_and_a_button_that_says_select_all_selects_nothing_for_the_guard() {
    let scene = scene(Fake::new("Fixture").with_element(Element::new("button", "Select All")));
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);

    // Nothing was seen to be selected, and pressing a button that is called Select All is a press: no selection is taken from what it says.
    let pressed = scene.click(&grant, &frame, "Select All");
    assert_eq!(pressed["ok"], true, "{pressed}");
    let frame = scene.frame(&grant);
    keys_in(&scene, &grant, &frame, "Name", &["ctrl-h"]);
    assert_eq!(keys_that_reached(&scene), 1, "nothing is known to be selected: the key is let through");
    assert_eq!(questions(&scene), 0);

    // Something selected by keys: the presses that follow do not take it away, whatever they press, and the key asks.
    keys_in(&scene, &grant, &frame, "Name", &["cmd-a"]);
    for name in ["Save", "Select All", "Name"] {
        let frame = scene.frame(&grant);
        let pressed = if name == "Name" { click_ref(&scene, &grant, &frame, "e2") } else { scene.click(&grant, &frame, name) };
        assert_eq!(pressed["ok"], true, "{name}: {pressed}");
    }
    let frame = scene.frame(&grant);
    for key in ["ctrl-h", "ctrl-d", "ctrl-k"] {
        let asked = keys_in(&scene, &grant, &frame, "Name", &[key]);
        assert_eq!(code(&asked), "needs_approval", "{key} after the presses: {asked}");
    }
    assert_eq!(keys_that_reached(&scene), 2, "the select-all and the first key are all that reached the window");
}

#[test]
fn what_keys_selected_in_one_window_is_still_selected_when_the_person_lends_it_again_after_another() {
    let (scene, grant, frame) = scene_of_one_lease();
    keys_in(&scene, &grant, &frame, "Name", &["cmd-a"]);
    assert_eq!(keys_that_reached(&scene), 1);

    // The person lends another window and the agent works in it: nothing was seen to be selected there, so the key is let through.
    scene.fake.move_to("w2");
    let second = scene.controller.grant(THREAD, "w2", Scope::Window, Authority::Do, 60_000).expect("the person's yes is taken");
    let frame = scene.frame(&second);
    keys_in(&scene, &second, &frame, "Name", &["ctrl-h"]);
    assert_eq!(keys_that_reached(&scene), 2, "nothing was selected in the other window");
    assert_eq!(questions(&scene), 0);

    // A selection of its own, and a delete of it that the person says yes to, says nothing of the first window.
    keys_in(&scene, &second, &frame, "Name", &["shift-end"]);
    assert_eq!(code(&keys_in(&scene, &second, &frame, "Name", &["ctrl-k"])), "needs_approval");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    keys_in(&scene, &second, &frame, "Name", &["ctrl-k"]);
    assert_eq!(keys_that_reached(&scene), 4);

    // The first window is lent again: what was selected there is still selected, and the key asks.
    scene.fake.move_to("w1");
    let again = scene.controller.grant(THREAD, "w1", Scope::Window, Authority::Do, 60_000).expect("the person's yes is taken");
    let frame = scene.frame(&again);
    for key in ["ctrl-h", "ctrl-d", "ctrl-k", "ctrl-y"] {
        let asked = keys_in(&scene, &again, &frame, "Name", &[key]);
        assert_eq!(code(&asked), "needs_approval", "{key} in the window that was selected in: {asked}");
    }
    assert_eq!(keys_that_reached(&scene), 4, "none of them reached the window");
}

#[test]
fn what_keys_selected_stays_selected_when_the_person_stops_and_lends_the_same_window_again() {
    let (scene, grant, frame) = scene_of_one_lease();
    keys_in(&scene, &grant, &frame, "Name", &["shift-up"]);
    let stopped = scene.controller.handle(&Asker::new("", Caller::Person), &json!({ "v": 1, "op": "stop" }));
    assert_eq!(stopped["ok"], true, "{stopped}");

    // A look-only lease in between does not change it, and neither does a new Do lease.
    let looking = scene.lend(Authority::View);
    scene.frame(&looking);
    let grant = scene.lend(Authority::Do);
    let frame = scene.frame(&grant);
    for key in ["ctrl-h", "ctrl-d", "ctrl-k"] {
        let asked = keys_in(&scene, &grant, &frame, "Name", &[key]);
        assert_eq!(code(&asked), "needs_approval", "{key} after the person lent the window again: {asked}");
    }
    assert_eq!(keys_that_reached(&scene), 1);
}

#[test]
fn a_replay_of_a_control_key_asks_the_person_as_a_request_does_and_a_replay_in_another_window_has_nothing_selected() {
    let (scene, grant, frame) = scene_of_one_lease();
    keys_in(&scene, &grant, &frame, "Name", &["shift-end"]);
    let steps = json!([{ "selector": { "role": "textfield", "name": "Name" }, "action": { "kind": "key", "keys": ["ctrl-k"] } }]);
    let replay = |grant: &Grant| {
        scene.ask(json!({ "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "recipe": steps }))
    };

    // A step is asked as any act is: it does not reach the window before the person has said yes, and the replay stops where it is.
    let asked = replay(&grant);
    assert_eq!(code(&asked), "needs_approval", "{asked}");
    assert_eq!(asked["evidence"]["replayed"], 0, "{asked}");
    assert_eq!(keys_that_reached(&scene), 1, "the step did not reach the window unasked");
    assert!(asked_why(&scene).is_some_and(|why| why.contains("deletes")), "the person is told what it does");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");
    replay(&grant);
    assert_eq!(keys_that_reached(&scene), 2, "after the yes the step was put to the window");

    // The person lends another window: what a replay does there is judged by what has been seen of that one, which is nothing.
    scene.fake.move_to("w2");
    let second = scene.controller.grant(THREAD, "w2", Scope::Window, Authority::Do, 60_000).expect("the person's yes is taken");
    let questions_before = questions(&scene);
    replay(&second);
    assert_eq!(keys_that_reached(&scene), 3, "the step was put to the other window, which has nothing selected");
    assert_eq!(questions(&scene), questions_before);
}

#[test]
fn control_keys_never_reach_a_secret_field_after_a_selection_with_a_yes_or_without() {
    let (scene, grant, frame) = scene_of_one_lease();
    keys_in(&scene, &grant, &frame, "Name", &["cmd-a"]);
    assert_eq!(code(&keys_in(&scene, &grant, &frame, "Name", &["ctrl-k"])), "needs_approval");
    let id = scene.question().expect("the person is asked");
    scene.controller.approve(THREAD, &id).expect("their yes is taken");

    // A yes to the keys in an ordinary field is no yes to them in a secret one, and the person is not asked: it is theirs to type.
    let questions_before = questions(&scene);
    for key in ["ctrl-h", "ctrl-d", "ctrl-k", "ctrl-y"] {
        let refused = keys_in(&scene, &grant, &frame, "Password", &[key]);
        assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "protected"), "{key}: {refused}");
    }
    assert_eq!(questions(&scene), questions_before);
    assert_eq!(keys_that_reached(&scene), 1, "only the select-all reached the window");
}
