//! One living session of the tool, through the server that an agent's program holds (`mcp::Server`) and the command's own boundary (`Relay::answer`), over the real adapter of the agent, the station, the
//! strip, the guard and the controller, and a platform that has two windows of one program on it, each with a button of the same name. A call that an agent has made ready for the window it was shown is
//! held until the person has stopped, chosen the other window, said Go and said yes to work it; then it enters the server, which has no way to tell that the window is another (the tool is listed
//! before and after). What the agent found in the first window is nothing to do in the second, however often it is sent and whatever the person has allowed since, and nothing that the person allowed
//! for the first is carried to the second. The agent looks again and does one step in the same Thread, on the same session, without being started over.
//!
//! The other way round: an answer that the window has made and the server holds on its way to the agent. If the person stops and says Go and yes again before it is handed over, even to the same window,
//! the Thread holds another yes: the answer is not handed over, is not asked for again, and the agent's next look is of the window under the new yes, handed over once.
//!
//! What this does not reach: the Mac's own adapter and the system's input, the socket and the process of the command (`relay_system`), and a real agent.

use super::*;
use crate::mcp::window::{Lent, Lost, Under};
use crate::mcp::window_tests::Quiet;
use crate::mcp::{Cancel, Options, Server};
use crate::screen::attended_agent::mcp::{PROBE, TOOL, lent_under, listed_line, says_lent};
use std::sync::atomic::AtomicBool;

/// The first window of the program.
fn window_a() -> Build {
    Build { id: 7, window: "w-a", generation: "g-a", drawn: vec![("AXButton", "Save"), ("AXButton", "Export")] }
}

/// A second window of it, with buttons of the same names in another order.
fn window_b() -> Build {
    Build { id: 9, window: "w-b", generation: "g-b", drawn: vec![("AXButton", "Export"), ("AXButton", "Save")] }
}

/// The window of the Thread as the server of its agent's tools asks of it: through the command's own boundary, from the program of the agent's pane.
struct Door {
    relay: Arc<Relay>,
    /// Only actual previews count. Publication probes share this door.
    previews: Mutex<usize>,
    /// What is done once the next preview has its answer and before the server is given it.
    after_the_answer: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl std::fmt::Debug for Door {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Door")
    }
}

impl Door {
    fn of(fx: &Fixture) -> Arc<Door> {
        Arc::new(Door { relay: Arc::clone(&fx.relay), previews: Mutex::new(0), after_the_answer: Mutex::new(None) })
    }

    /// Run once after the next preview, even if a capability probe arrives first.
    fn arm(&self, then: impl FnOnce() + Send + 'static) {
        *self.after_the_answer.locked() = Some(Box::new(then));
    }
}

impl Lent for Door {
    fn is_lent(&self) -> bool {
        says_lent(&self.relay.answer(Some(IN_THREAD), PROBE))
    }

    fn lent_under(&self) -> Under {
        Under::of_the_answer(&self.relay.answer(Some(IN_THREAD), PROBE))
    }

    fn call(&self, arguments: &Value, _give_up: &AtomicBool) -> Result<Value, Lost> {
        let line = self.relay.answer(Some(IN_THREAD), &arguments.to_string());
        if arguments["op"] == "preview" {
            *self.previews.locked() += 1;
            let then = self.after_the_answer.locked().take();
            if let Some(then) = then {
                then();
            }
        }
        serde_json::from_str(&line).map_err(|_| Lost::Unanswered("what it answered is not a tool's answer".to_string()))
    }
}

/// The server of the agent's tools: one that stays up for the whole test, as the agent's program does.
fn server_over(door: &Arc<Door>) -> Server {
    let window: Arc<dyn Lent> = Arc::<Door>::clone(door);
    Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window))
}

/// The person's moves, for a closure that runs on another thread while a call of the agent is held: what `Fixture::press`, `go` and `work` do, over the parts of the fixture that are shared.
struct Person {
    station: Arc<Station>,
    strip: Arc<Own>,
    queue: Queue,
}

impl Person {
    fn of(fx: &Fixture) -> Person {
        Person { station: Arc::clone(&fx.station), strip: Arc::clone(&fx.strip), queue: Arc::clone(&fx.queue) }
    }

    fn settle(&self) {
        loop {
            let jobs: Vec<_> = std::mem::take(&mut *self.queue.locked());
            if jobs.is_empty() {
                return;
            }
            for job in jobs {
                job();
            }
        }
    }

    /// The person presses Stop.
    fn stops(&self) {
        let request = self.strip.0.locked().intend(ui::Intent::Stop).expect("the press asks");
        self.station.request(request);
        self.settle();
    }

    /// The person chooses the window and presses Share in the Thread: a look, and nothing more.
    fn says_go(&self, scope: ui::Scope) {
        let request = {
            let mut strip = self.strip.0.locked();
            strip.choose(THREAD, ui::Recipient { agent: "Claude".to_string(), computer: None }, scope, ui::Asked::Person).expect("a window may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        self.station.request(request);
        self.settle();
    }

    /// The person's yes to work the window that is shared.
    fn says_yes(&self, scope: ui::Scope) {
        self.station.request(ui::Request::Work { scope });
        self.settle();
    }
}

fn rpc(server: &Server, method: &str, params: Value) -> Value {
    server.answer(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }), &Cancel::default()).expect("a request is answered")
}

fn is_listed(server: &Server) -> bool {
    rpc(server, "tools/list", json!({}))["result"]["tools"].as_array().is_some_and(|tools| tools.iter().any(|tool| tool["name"] == TOOL))
}

/// One call of the tool through the server: what the agent is told, and whether it was an error.
fn through(server: &Server, arguments: &Value) -> (Value, bool) {
    said(&rpc(server, "tools/call", json!({ "name": TOOL, "arguments": arguments }))["result"])
}

/// The press of the button called `Export` in the look whose frame is `frame`, as an agent writes it.
fn press_of(frame: &Value) -> Value {
    json!({ "op": "act", "frame": frame, "selector": { "role": "AXButton", "name": "Export" }, "action": { "kind": "press" } })
}

/// The yes that the window is lent under, as the command's boundary names it in its answer to the question that a server asks.
fn named(fx: &Fixture) -> Option<String> {
    lent_under(&fx.relay.answer(Some(IN_THREAD), PROBE)).flatten()
}

#[test]
fn a_call_made_ready_for_one_window_is_no_call_in_another_window_of_the_program_on_the_session_that_lives_through_both() {
    let fx = fixture_over(Builds::of(vec![window_a(), window_b()]));
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    let server = server_over(&Door::of(&fx));
    assert!(!is_listed(&server), "nothing is shared before the Go");

    // The person says Go on the first window and yes to work it. The agent finds the tool, looks, and has the press of an ordinary button ready: it is held, not yet sent.
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    assert!(is_listed(&server), "the Thread was lent the first window: the tool is there");
    let (looked, was_error) = through(&server, &preview());
    assert!(!was_error, "{looked}");
    assert_eq!(looked["tree"]["window"], "w-a", "{looked}");
    let held = press_of(&looked["tree"]["frame"]);

    // The person stops, chooses the other window, whose button has the same name, and says Go: a look at it, which is all that is lent. The session of the agent has gone on all the while, and is
    // listed the tool again: nothing that the server can see says that the window is another.
    fx.press(ui::Intent::Stop);
    assert!(!is_listed(&server), "stopped: the tool is gone");
    fx.go(THREAD, window_of(9));
    assert!(is_listed(&server), "the same session is lent a window again, and the server cannot tell which");

    // The held call enters the server now, with no new look. It is refused before the window is asked, and the person is asked nothing in its place.
    let asked = fx.screen.asked.locked().len();
    let (late, was_error) = through(&server, &held);
    assert!(was_error && code(&late) == "look_first", "{late}");
    assert!(fx.screen.pressed().is_empty(), "the button of the second window was pressed for what was found in the first");
    assert_eq!(fx.screen.asked.locked().len(), asked, "the window was asked nothing for it");
    assert!(fx.question().is_none(), "no question was put to the person for a call of the first window");

    // The person says yes to work the second window, on purpose. What was held is not made good by it.
    fx.work(window_of(9));
    let (late, was_error) = through(&server, &held);
    assert!(was_error && code(&late) == "look_first", "{late}");
    assert!(fx.screen.pressed().is_empty(), "a yes to work the second window is no yes to what was found in the first");
    assert!(fx.screen.asked.locked().iter().all(|request| request["op"] != "act"), "no press reached the window");
    assert!(fx.question().is_none());

    // The agent looks again, at the window that is lent now, and does one step: the same Thread, the same session, and no new start.
    let (tree, was_error) = through(&server, &preview());
    assert!(!was_error, "{tree}");
    assert_eq!((tree["tree"]["window"].as_str(), tree["tree"]["generation"].as_str()), (Some("w-b"), Some("g-b")), "{tree}");
    let (done, was_error) = through(&server, &press_of(&tree["tree"]["frame"]));
    assert!(!was_error, "{done}");
    assert_eq!(fx.screen.pressed(), ["w-b Export"], "one step, in the window that is lent");

    // What was held is still of the first window, however often it is sent.
    let (again, was_error) = through(&server, &held);
    assert!(was_error && code(&again) == "look_first", "{again}");
    assert_eq!(fx.screen.pressed(), ["w-b Export"], "and it did nothing more");
}

#[test]
fn the_command_names_the_yes_that_the_window_is_lent_under_and_a_go_to_the_same_window_again_has_another_name() {
    let fx = fixture_over(Builds::of(vec![window_a(), window_b()]));
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    assert_eq!(named(&fx), None, "nothing is lent: there is no yes to name");

    fx.go(THREAD, window_of(7));
    let first = named(&fx).expect("the window is lent: its yes is named");
    assert_eq!(named(&fx), Some(first.clone()), "one yes is named the same way at every asking");
    let id = crate::screen::attended::live().and_then(|open| open.controller().lease_of(THREAD)).expect("the Thread holds a lease");
    let line = fx.relay.answer(Some(IN_THREAD), PROBE);
    assert!(says_lent(&line) && !line.contains(&id), "the question says that a window is lent, and not under which lease: {line}");
    assert!(!fx.relay.answer(Some(IN_THREAD), &preview().to_string()).contains("lent_under"), "an ordinary call is not named");

    // The person stops and says Go to the same window again: it is lent again, and under another yes.
    fx.press(ui::Intent::Stop);
    assert_eq!(named(&fx), None, "stopped: there is no yes to name");
    fx.go(THREAD, window_of(7));
    let second = named(&fx).expect("the window is lent again");
    assert_ne!(second, first, "a Go to the same window again is a yes of its own");
}

#[test]
fn the_client_was_offered_the_tool_only_where_the_server_told_the_window_the_yes_that_the_thread_holds_now_and_a_stop_or_a_new_go_ends_it() {
    let fx = fixture_over(Builds::of(vec![window_a(), window_b()]));
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    let lease = || crate::screen::attended::live().and_then(|open| open.controller().lease_of(THREAD));
    let tell = |name: &str| fx.relay.answer(Some(IN_THREAD), &listed_line(name));

    // Nothing is lent: whatever the server says, there is no yes that a client was offered the tool under.
    let answered = tell("0123456789abcdef");
    assert!(!says_lent(&answered), "{answered}");
    assert!(!fx.station.offered_under(THREAD, "any"), "nothing is lent, nothing is noted");

    fx.go(THREAD, window_of(7));
    let first = lease().expect("the Thread holds a lease");
    let yes = named(&fx).expect("the window is lent under a yes");
    assert!(!fx.station.offered_under(THREAD, &first), "the window was lent and the client was not told to have the tool: it is not offered");

    // A name that is no yes of this Thread's is nothing, and so is a word that is not the report.
    tell("0123456789abcdef");
    fx.relay.answer(Some(IN_THREAD), &serde_json::json!({ "v": 1, "listed": yes, "more": 1 }).to_string());
    fx.relay.answer(Some(IN_THREAD), &serde_json::json!({ "v": 1, "listed": yes.to_uppercase().repeat(2) }).to_string());
    assert!(!fx.station.offered_under(THREAD, &first), "a name that is not this yes is not noted");

    // The yes by its own name is noted once, and the report is answered as the question whether a window is lent is: it reaches no adapter and no core.
    let pressed = fx.screen.pressed().len();
    let answered = tell(&yes);
    assert!(says_lent(&answered), "{answered}");
    assert!(fx.station.offered_under(THREAD, &first), "the client was offered the tool under the yes that the Thread holds");
    assert_eq!(fx.screen.pressed().len(), pressed, "the report is no call of the agent's");

    // The person stops: the Thread holds no yes, and then another yes is held. The first is of the first yes alone, and a report of it that comes late is nothing for the new one.
    fx.press(ui::Intent::Stop);
    fx.go(THREAD, window_of(7));
    let second = lease().expect("the Thread holds another lease");
    assert_ne!(second, first);
    assert!(!fx.station.offered_under(THREAD, &second), "what was noted of the first yes says nothing of the second");
    tell(&yes);
    assert!(!fx.station.offered_under(THREAD, &second), "the first yes's name, told late, is not the second yes's");
    let next = named(&fx).expect("the window is lent under a yes again");
    assert_ne!(next, yes);
    tell(&next);
    assert!(fx.station.offered_under(THREAD, &second), "the second yes by its own name is noted");
    assert!(!fx.station.offered_under(OTHER, &second), "and it is noted for this Thread alone");
}

#[test]
fn a_look_that_the_window_answered_for_one_go_is_not_handed_over_when_the_person_said_go_and_yes_again_to_the_same_window_while_it_was_held() {
    let fx = fixture_over(Builds::of(vec![window_a(), window_b()]));
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    let door = Door::of(&fx);
    let server = server_over(&door);

    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    assert!(is_listed(&server));
    let (looked, was_error) = through(&server, &preview());
    assert!(!was_error && looked["tree"]["window"] == "w-a", "{looked}");
    let first = named(&fx).expect("the window is lent under a yes");

    // The agent's next look is answered by the window under that yes, and is held on its way to the server's last question while the person stops, says Go to the same window and says yes to work it.
    let person = Person::of(&fx);
    door.arm(move || {
        person.stops();
        person.says_go(window_of(7));
        person.says_yes(window_of(7));
    });
    let (late, was_error) = through(&server, &preview());
    assert!(was_error && code(&late) == "stale_recipient", "{late}");
    assert!(late["ok"] == false && late.get("tree").is_none(), "none of the look that the first yes was given went on: {late}");
    assert!(is_listed(&server), "the window is lent as it was: the tool is listed, and the server cannot tell that the yes is another");
    assert!(named(&fx).is_some_and(|now| now != first), "the person's new yes is another yes, and it is the Thread's now");
    // Listing the tool probes availability without consuming a preview or the handoff callback.
    assert_eq!(*door.previews.locked(), 2, "the held look was made once, and is not made again to get what was lost");

    // The agent looks again, on the same session, and is given the look under the new yes, once; and one step in that window is made.
    let (tree, was_error) = through(&server, &preview());
    assert!(!was_error && tree["tree"]["window"] == "w-a", "{tree}");
    // The new grant adds exactly one preview after the held answer was discarded.
    assert_eq!(*door.previews.locked(), 3, "the new look is one more call");
    let (done, was_error) = through(&server, &press_of(&tree["tree"]["frame"]));
    assert!(!was_error, "{done}");
    assert_eq!(fx.screen.pressed(), ["w-a Export"], "one step, in the window that is lent now");
}
