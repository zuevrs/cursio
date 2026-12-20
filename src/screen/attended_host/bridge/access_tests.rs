//! A Mac that has let Cursio record the screen and has not let it read or work the windows of other apps (Accessibility), with the app's own wiring over the Mac's own adapter: the strip's model,
//! the bridge, the assembly, the Mac's platform, the guard that asks about what cannot be taken back, and the adapter over a made-up window and made-up screens.
//!
//! A window is read and worked through Accessibility, so a yes to one is refused in words that name it, and a whole screen, which is looked at by its picture and has no tree, is lent all the same.
//! What the person says once they have allowed it is a new yes: the window is picked afresh, nothing that was prepared or said yes to before is carried into it, and what an agent holds of an
//! earlier look is of no use in it. No window, key, screen, permission or picture of this Mac is touched, and nothing is drawn.

use super::*;
use crate::screen::attended::uninstall;
use crate::screen::attended_host::mac::Staged;
use crate::screen::attended_host::policy::{GuardPolicy, Sight};
use crate::screen::attended_host::tests::{THREAD, initialize, opened_over, said};
use crate::screen::attended_mac::tests::{STAGE_WINDOW, Stage};
use crate::screen::attended_ui::Controller as _;
use serde_json::{Value, json};
use std::sync::MutexGuard;

/// The person has the Thread open and the window in front.
struct Eyes;

impl Sight for Eyes {
    fn selected(&self) -> Option<String> {
        Some(THREAD.to_string())
    }

    fn foreground(&self) -> bool {
        true
    }
}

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

fn window() -> ui::Scope {
    ui::Scope::Window { id: STAGE_WINDOW, app: "Fixture App".to_string(), title: "Fixture Window".to_string() }
}

fn screen() -> ui::Scope {
    ui::Scope::Display { id: 1, name: String::new() }
}

/// The handle, in what the agent was given, of the element called `name` wherever it stands in the tree.
fn handle_of(node: &Value, name: &str) -> Option<Value> {
    if node["name"] == name {
        return Some(node["id"].clone());
    }
    node["children"].as_array()?.iter().find_map(|child| handle_of(child, name))
}

fn code(reply: &Value) -> &str {
    reply["evidence"]["code"].as_str().unwrap_or("")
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

/// A made-up Mac that lets the screen be recorded and the keys be listened to, and whose Accessibility a test gives or takes. The button `Save` of its one window is called `button`, so that a
/// press of it is, or is not, one that the guard asks the person about.
fn over(button: &str) -> Over {
    let stage = Arc::new(Stage::new());
    stage.rename("Save", button);
    let policy = GuardPolicy::new(Arc::new(Eyes));
    let (live, alone) = opened_over(Arc::new(Staged(stage.clone())), policy.clone());
    policy.attach(live.controller());
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let bridge = Bridge::new(live.clone(), strip.clone(), inline());
    Over { live, stage, strip, bridge, _alone: alone }
}

impl Over {
    fn step(&self) -> ui::Step {
        self.strip.0.locked().step().clone()
    }

    /// The person chooses what to show and presses Show, once they have seen how the last share ended: what the strip asks, handed to the bridge.
    fn show(&self, scope: ui::Scope) {
        let display = match &scope { ui::Scope::Display { id, .. } => Some(*id), _ => None };
        let mut request = {
            let mut strip = self.strip.0.locked();
            strip.dismiss();
            strip.choose(THREAD, recipient(), scope, ui::Asked::Person).expect("something may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        // A display now needs a second press after the person sees its picture, even without Accessibility.
        if let Some(id) = display {
            assert!(matches!(request, ui::Request::Grant { picture: None, .. }));
            assert!(self.lent().is_none());
            let peek = self.stage.peek(id, true).expect("the warning was shown");
            let mut strip = self.strip.0.locked();
            strip.apply(ui::Event::Pictured(ui::Picture { id: peek.id, width: peek.width, height: peek.height, png: Arc::new(peek.png) }));
            request = strip.intend(ui::Intent::Share).expect("confirm the picture");
        }
        self.bridge.request(request);
    }

    /// The person gives the right to work the window that is shown.
    fn work(&self) {
        self.bridge.request(ui::Request::Work { scope: window() });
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

    fn call(&self, arguments: Value) -> (Value, bool) {
        said(&self.live.call(THREAD, &arguments))
    }

    /// The agent looks: the frame it was given, and the handle of the element called `name`.
    fn look(&self, name: &str) -> (Value, Value) {
        let (looked, was_error) = self.call(json!({ "op": "preview" }));
        assert!(!was_error, "{looked}");
        let id = handle_of(&looked["tree"]["root"], name).unwrap_or_else(|| panic!("{name} is in the tree: {looked}"));
        (looked["tree"]["frame"].clone(), id)
    }

    /// The agent presses the element `id` of the look `frame`.
    fn press(&self, frame: &Value, id: &Value) -> (Value, bool) {
        self.call(json!({ "op": "act", "frame": frame, "selector": { "id": id }, "action": { "kind": "press" } }))
    }
}

#[test]
fn without_accessibility_a_window_is_refused_in_words_that_name_it_and_a_screen_is_lent_all_the_same() {
    let over = over("Save");
    over.stage.take_accessibility_away();

    over.show(window());
    let Some(ui::EndWhy::Refused(why)) = over.ended() else { panic!("the person is told why it did not begin, and not that they stopped it: {:?}", over.step()) };
    assert!(why.contains("Accessibility"), "{why}");
    assert!(over.lent().is_none(), "nothing is lent");
    assert!(over.stage.pressed().is_empty());
    let (late, was_error) = over.call(json!({ "op": "preview" }));
    assert!(was_error, "an agent that looks anyway is refused: {late}");

    // The whole screen needs the recording alone: it is lent, to be looked at and never worked, and nothing of it is read through Accessibility, so the poll ends none of it.
    over.show(screen());
    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());
    assert!(over.lent().is_some());
    over.live.poll();
    assert!(matches!(over.step(), ui::Step::Live(_)), "a screen goes on without Accessibility: {:?}", over.step());
    assert_eq!(over.stage.access_lost(), None);
}

#[test]
fn the_right_to_work_is_refused_without_accessibility_and_what_was_shown_does_not_outlive_the_refused_yes() {
    let over = over("Save");
    over.show(window());
    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());

    over.stage.take_accessibility_away();
    over.work();
    let Some(ui::EndWhy::Refused(why)) = over.ended() else { panic!("the person is told why it was not given, and not that they stopped it: {:?}", over.step()) };
    assert!(why.contains("Accessibility"), "{why}");
    assert!(over.lent().is_none(), "nothing is left lent: the look went with the yes that was to take its place");
    assert!(over.stage.pressed().is_empty());
}

#[test]
fn without_input_monitoring_a_look_is_lent_and_the_right_to_work_is_refused_in_the_words_of_the_adapter() {
    let over = over("Save");
    over.stage.take_input_monitoring_away();
    over.show(window());
    assert!(matches!(over.step(), ui::Step::Live(_)), "a look does not listen for the person's hands: {:?}", over.step());

    over.work();
    assert!(matches!(over.ended(), Some(ui::EndWhy::Refused(_))), "not told as the person's own stop: {:?}", over.step());
    assert!(over.lent().is_none());
}

#[test]
fn a_window_whose_leave_is_taken_back_ends_at_the_next_tick_and_what_comes_after_is_a_new_yes() {
    let over = over("Save");
    over.show(window());
    over.work();
    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());
    let first = over.lent().expect("lent");
    over.live.poll();
    assert!(matches!(over.step(), ui::Step::Live(_)), "a window that can be read goes on: {:?}", over.step());

    over.stage.take_accessibility_away();
    let why = over.stage.access_lost().expect("the adapter says that the window cannot be read any more");
    assert!(why.contains("Accessibility"), "{why}");
    over.live.poll();
    assert_eq!(over.ended(), Some(ui::EndWhy::Lost(why)), "told as the adapter said it, and not as a stop or a window that was closed: {:?}", over.step());
    assert!(over.lent().is_none(), "nothing is lent any more");
    let (late, was_error) = over.call(json!({ "op": "preview" }));
    assert!(was_error, "an agent that looks after it is refused: {late}");

    // The leave comes back: nothing comes back by itself, and what is asked is refused as it was.
    over.stage.give_accessibility_back();
    over.live.poll();
    assert!(over.lent().is_none());
    let (still, was_error) = over.call(json!({ "op": "preview" }));
    assert!(was_error, "{still}");

    // What the person says now is a new yes: another lease.
    over.show(window());
    over.work();
    let second = over.lent().expect("lent again");
    assert_ne!(second, first, "the lease is a new one");
    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());
}

#[test]
fn what_was_prepared_and_said_yes_to_before_the_leave_was_taken_back_is_not_carried_into_the_next_yes() {
    let over = over("Send");
    over.show(window());
    over.work();
    let (frame, send) = over.look("Send");
    let (asked, _) = over.press(&frame, &send);
    assert_eq!(code(&asked), "needs_approval", "{asked}");
    // The person says yes, on the strip, to the press that waits.
    let question = over.strip.0.locked().live().and_then(|live| live.asking.clone()).expect("the person is asked");
    let yes = over.strip.0.locked().intend(ui::Intent::Allow(question.id)).expect("an answer asks");
    over.bridge.request(yes);

    // The leave is taken back before the agent asks again: the share ends, and the yes with it.
    over.stage.take_accessibility_away();
    over.live.poll();
    assert!(matches!(over.ended(), Some(ui::EndWhy::Lost(_))), "{:?}", over.step());
    let (refused, was_error) = over.press(&frame, &send);
    assert!(was_error, "{refused}");
    assert!(over.stage.pressed().is_empty(), "a press was made after the leave was taken back");

    // The leave comes back, and nothing is pressed for a yes that was said before, however the agent asks.
    over.stage.give_accessibility_back();
    let (refused, was_error) = over.press(&frame, &send);
    assert!(was_error, "{refused}");
    assert!(over.stage.pressed().is_empty(), "a press was made for a yes that was said before the leave was taken back");

    // The person says yes again: a new lease, in which the look that the agent holds is of no use.
    over.show(window());
    over.work();
    let (old, was_error) = over.press(&frame, &send);
    assert!(was_error, "{old}");
    assert!(over.stage.pressed().is_empty(), "a press that was prepared for the lease that ended was made in the new one");

    // A new look and a new press are asked about once more, as if nothing was said before.
    let (frame, send) = over.look("Send");
    let (again, _) = over.press(&frame, &send);
    assert_eq!(code(&again), "needs_approval", "{again}");
    assert!(over.stage.pressed().is_empty(), "the press was made with the yes that was said before");
}
