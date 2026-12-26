//! The screen's side of an attended share: what the person may be given, what only the person can say yes to, and that the boundary refuses
//! whatever is not for the share it serves.

use super::*;

fn agent() -> Recipient {
    Recipient { agent: "Codex".to_string(), computer: None }
}

fn window() -> Scope {
    Scope::Window { id: 102, app: "Notes".to_string(), title: "Shopping list".to_string() }
}

fn display() -> Scope {
    Scope::Display { id: 1, name: "Main display".to_string() }
}

fn trusted() -> Trusted {
    Trusted { thread: "thread-1".to_string(), lease: "lease-1".to_string() }
}

fn element(selector: &str, label: &str) -> Element {
    Element { selector: selector.to_string(), label: label.to_string(), rect: Rect::new(10.0, 20.0, 80.0, 24.0), protected: false, risk: None }
}

fn seen(frame: &str, elements: Vec<Element>) -> Observed {
    Observed { window: "w-102".to_string(), generation: "g-1".to_string(), frame: frame.to_string(), elements }
}

/// A share of `scope` that goes on, with the elements `Save`, `Send` (a risky step) and `Password` (a field that only the person fills) in frame `f1`.
fn going(scope: Scope) -> Ui {
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), scope, Asked::Person).expect("the preview comes");
    ui.intend(Intent::Share).expect("the grant is asked for");
    ui.apply(Event::Granted { frame: Some(Rect::new(40.0, 40.0, 800.0, 600.0)) });
    observe_controls(&mut ui);
    ui
}

fn observe_controls(ui: &mut Ui) {
    let mut send = element("send", "Send");
    send.risk = Some(Risk::Send);
    let mut password = element("password", "Password");
    password.protected = true;
    ui.observed(seen("f1", vec![element("save", "Save"), send, password]));
}

fn request(op: &str, selector: &str, action: &str, frame: &str) -> Value {
    json!({
        "v": 1, "op": op, "thread": "thread-1", "lease": "lease-1", "window": "w-102", "generation": "g-1",
        "frame": frame, "selector": selector, "action": action, "scope": "window",
    })
}

fn ok(answer: &Value) -> bool {
    answer["ok"].as_bool().expect("an answer says ok")
}

fn reason(answer: &Value) -> &str {
    answer["reason"].as_str().expect("an answer says why")
}

#[test]
fn a_display_never_reaches_further_than_a_look() {
    let preview = Preview::new(agent(), display(), Reach::Work, Asked::Person);
    assert_eq!(preview.reach, Reach::Look);
    assert!(preview.notes.contains(&Note::WholeDisplay) && preview.notes.contains(&Note::ViewOnly));
    assert!(!preview.notes.contains(&Note::WorksOneWindow));
    let mut ui = going(display());
    ui.apply(Event::Reach(Reach::Work));
    assert_eq!(ui.live().map(|live| live.reach), Some(Reach::Look), "the controller cannot give a display more");
}

#[test]
fn a_window_that_may_be_worked_says_so_and_leaves_passwords_to_the_person() {
    let preview = Preview::new(agent(), window(), Reach::Work, Asked::Agent);
    assert_eq!(preview.reach, Reach::Work);
    assert!(preview.notes.contains(&Note::WorksOneWindow) && preview.notes.contains(&Note::PasswordsManual));
    assert!(!preview.notes.contains(&Note::WholeDisplay));
    let look = Preview::new(agent(), window(), Reach::Look, Asked::Person);
    assert!(look.notes.contains(&Note::ViewOnly) && look.notes.contains(&Note::PicturesLeave));
}

#[test]
fn nothing_is_asked_of_the_controller_until_the_person_says_yes() {
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), window(), Asked::Person).unwrap();
    assert!(matches!(ui.step(), Step::Preview(_)));
    assert_eq!(ui.intend(Intent::Pause), None, "a preview has nothing to pause");
    assert_eq!(ui.intend(Intent::Stop), None);
    let request = ui.intend(Intent::Share).expect("a yes is a grant to ask for");
    // MENDED to the new fact: a yes carries the word of the picture that the person was shown, and a window is shown none.
    assert_eq!(request, Request::Grant { owner: "pane-1".to_string(), recipient: agent(), scope: window(), picture: None });
    assert!(matches!(ui.step(), Step::Starting(_)), "and it waits for the controller's word");
    assert_eq!(ui.live(), None);
}

#[test]
fn cancelling_the_preview_gives_nothing_and_forgets_the_thread() {
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), display(), Asked::Person).unwrap();
    assert_eq!(ui.intend(Intent::Cancel), None);
    assert_eq!((ui.step(), ui.owner()), (&Step::Idle, None));
}

#[test]
fn one_thread_holds_the_share_and_the_others_are_told_so() {
    let mut ui = going(window());
    assert_eq!(ui.choose("pane-2", agent(), window(), Asked::Person), Err(Cannot::Busy));
    assert_eq!(ui.choose("pane-1", agent(), window(), Asked::Person), Err(Cannot::Busy), "it is going on already, also for its own Thread");
    ui.intend(Intent::Stop);
    ui.dismiss();
    assert_eq!(ui.choose("pane-2", agent(), window(), Asked::Person), Ok(()));
    assert!(ui.is_of("pane-2") && !ui.is_of("pane-1"));
}

#[test]
fn a_preview_is_for_an_agent_on_this_computer() {
    let mut ui = Ui::new();
    let far = Recipient { agent: "Codex".to_string(), computer: Some("build-box".to_string()) };
    assert_eq!(ui.choose("pane-1", far, window(), Asked::Person), Err(Cannot::Remote));
    let nobody = Recipient { agent: "  ".to_string(), computer: None };
    assert_eq!(ui.choose("pane-1", nobody, window(), Asked::Person), Err(Cannot::NoAgent));
    assert_eq!(ui.step(), &Step::Idle);
}

#[test]
fn a_stop_takes_effect_here_before_the_controller_hears_it() {
    let mut ui = going(window());
    ui.apply(Event::Marked(Highlight { rect: Rect::new(1.0, 2.0, 3.0, 4.0), label: "Save".to_string(), says: "here".to_string(), doing: false }));
    let request = ui.intend(Intent::Stop);
    assert_eq!(request, Some(Request::Stop(EndWhy::Person)));
    let Step::Ended(ended) = ui.step() else { panic!("{:?}", ui.step()) };
    assert_eq!((&ended.why, ended.scope.as_ref()), (&EndWhy::Person, Some(&window())));
    // What the controller says late, of a share that is over, is nothing.
    ui.apply(Event::Marked(Highlight { rect: Rect::default(), label: String::new(), says: String::new(), doing: false }));
    ui.apply(Event::Granted { frame: None });
    ui.apply(Event::Resumed);
    assert!(matches!(ui.step(), Step::Ended(_)));
}

#[test]
fn two_presses_of_escape_end_it_and_say_how() {
    let mut ui = going(window());
    assert_eq!(ui.intend(Intent::DoubleEscape), Some(Request::Stop(EndWhy::DoubleEscape)));
    assert!(matches!(ui.step(), Step::Ended(Ended { why: EndWhy::DoubleEscape, .. })));
    ui.dismiss();
    assert_eq!(ui.step(), &Step::Idle);
    assert_eq!(ui.intend(Intent::DoubleEscape), None, "nothing is going on to end");
}

#[test]
fn a_share_that_is_stopped_while_it_starts_is_not_started_by_a_late_grant() {
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), window(), Asked::Person).unwrap();
    ui.intend(Intent::Share).unwrap();
    assert_eq!(ui.intend(Intent::Stop), Some(Request::Stop(EndWhy::Person)));
    ui.apply(Event::Granted { frame: None });
    assert!(ui.live().is_none());
}

#[test]
fn the_controller_ending_a_share_ends_it_whatever_step_it_was_at() {
    let mut ui = Ui::new();
    ui.choose("pane-1", agent(), window(), Asked::Person).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Ended(EndWhy::Refused("no permission".to_string())));
    assert!(matches!(ui.step(), Step::Ended(Ended { why: EndWhy::Refused(_), .. })));
    let mut live = going(window());
    live.apply(Event::Ended(EndWhy::WindowGone));
    assert!(matches!(live.step(), Step::Ended(Ended { why: EndWhy::WindowGone, .. })));
}

#[test]
fn a_paused_share_is_marked_by_nobody_and_asks_nothing_until_the_person_goes_on() {
    let mut ui = going(window());
    assert_eq!(ui.intend(Intent::Pause), Some(Request::Pause));
    ui.apply(Event::Marked(Highlight { rect: Rect::default(), label: "x".to_string(), says: String::new(), doing: false }));
    assert_eq!(ui.live().and_then(|live| live.marking.clone()), None);
    assert_eq!(ui.intend(Intent::Pause), None, "it stands still already");
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume));
    ui.apply(Event::Resumed);
    assert_eq!(ui.live().and_then(|live| live.paused), None);
}

#[test]
fn only_the_person_goes_on_after_a_pause() {
    let (mut ui, trusted) = (going(window()), trusted());
    ui.apply(Event::Paused(PauseWhy::Typing));
    let went = handle_with(&mut ui, &trusted, &request("resume", "", "", "f1"));
    assert!(!ok(&went), "an agent's request to go on is no yes: {went}");
    assert!(ui.live().is_some_and(|live| live.paused == Some(PauseWhy::Typing)));
    ui.intend(Intent::Resume).unwrap();
    assert!(ok(&handle_with(&mut ui, &trusted, &request("resume", "", "", "f1"))));
    assert_eq!(ui.live().and_then(|live| live.paused), None);
    // A pause that comes after the press takes the press back: the agent cannot go on from it either.
    ui.apply(Event::Paused(PauseWhy::Speaking));
    assert!(!ok(&handle_with(&mut ui, &trusted, &request("resume", "", "", "f1"))));
}

#[test]
fn the_boundary_refuses_what_is_not_a_request_of_its_version_for_its_share() {
    let (mut ui, trusted) = (going(window()), trusted());
    let mut refused = |request: Value| {
        let answer = handle_with(&mut ui, &trusted, &request);
        assert!(!ok(&answer), "{request} was not refused: {answer}");
        assert!(!reason(&answer).is_empty());
        answer
    };
    refused(json!("show"));
    refused(json!([1, 2]));
    refused(json!({ "op": "show", "thread": "thread-1", "lease": "lease-1" }));
    refused(json!({ "v": 2, "op": "show", "thread": "thread-1", "lease": "lease-1" }));
    refused(json!({ "v": "1", "op": "show", "thread": "thread-1", "lease": "lease-1" }));
    refused(json!({ "v": 1, "op": "show", "lease": "lease-1" }));
    refused(json!({ "v": 1, "op": "show", "thread": "", "lease": "" }));
    refused(json!({ "v": 1, "op": "show", "thread": "thread-2", "lease": "lease-1" }));
    refused(json!({ "v": 1, "op": "show", "thread": "thread-1", "lease": "lease-2" }));
    refused(json!({ "v": 1, "op": "format-disk", "thread": "thread-1", "lease": "lease-1" }));
    refused(json!({ "v": 1, "thread": "thread-1", "lease": "lease-1" }));
}

#[test]
fn nothing_is_served_until_a_host_is_installed_and_again_once_it_is_gone() {
    // The one test that uses the shared state: the others bring their own. A repeat is refused whatever is shared and changes nothing, so it can
    // tell a host that serves from one that is not there.
    uninstall();
    let asked = request("replay", "", "", "f1");
    assert_eq!(reason(&handle(&asked)), "not connected");
    install(trusted());
    assert_eq!(reason(&handle(&asked)), "a repeat is a new share", "served, and refused for what it is");
    uninstall();
    assert_eq!(reason(&handle(&asked)), "not connected");
}

/// A controller that only writes down what it is asked.
#[derive(Default)]
struct Noted(std::sync::Mutex<Vec<Request>>);

impl Controller for Noted {
    fn request(&self, request: Request) {
        self.0.lock().unwrap().push(request);
    }
}

#[test]
fn a_press_begins_nothing_where_no_controller_is_connected_and_says_so() {
    assert!(!connected());
    let grant = with(|ui| {
        ui.choose("pane-1", agent(), window(), Asked::Person).unwrap();
        ui.intend(Intent::Share).unwrap()
    });
    assert!(with(|ui| matches!(ui.step(), Step::Starting(_))));
    send(grant);
    with(|ui| {
        let Step::Ended(ended) = ui.step() else { panic!("{:?}", ui.step()) };
        assert!(matches!(&ended.why, EndWhy::Refused(why) if why == "not connected"), "{:?}", ended.why);
    });
    // Anything else has nothing to act on, and nothing goes wrong.
    send(Request::Pause);
    send(Request::Stop(EndWhy::Person));
}

#[test]
fn what_the_person_asks_reaches_the_controller_that_is_connected_and_it_alone_answers() {
    let noted = Arc::new(Noted::default());
    connect(noted.clone());
    assert!(connected());
    let grant = with(|ui| {
        ui.choose("pane-1", agent(), display(), Asked::Person).unwrap();
        ui.intend(Intent::Share).unwrap()
    });
    send(grant);
    assert!(with(|ui| matches!(ui.step(), Step::Starting(_))), "nobody has answered, so nothing is going on");
    assert!(matches!(noted.0.lock().unwrap().as_slice(), [Request::Grant { owner, scope, .. }] if owner == "pane-1" && scope.is_display()));
    with(|ui| ui.apply(Event::Granted { frame: Some(Rect::new(0.0, 0.0, 1440.0, 900.0)) }));
    assert!(with(|ui| ui.live().is_some()));
    // The controller going away ends what it held, and says so.
    disconnect();
    assert!(!connected());
    assert!(with(|ui| matches!(ui.step(), Step::Ended(Ended { why: EndWhy::Lost(_), .. }))));
}

/// A controller that says which monitors there are, and names a window among them by mistake.
struct Monitors;

impl Controller for Monitors {
    fn request(&self, _: Request) {}

    fn displays(&self) -> Vec<Scope> {
        vec![Scope::Display { id: 1, name: "Built-in display".to_string() }, window(), Scope::Display { id: 2, name: "Studio display".to_string() }]
    }
}

#[test]
fn the_monitors_are_what_the_controller_says_and_only_monitors() {
    assert!(displays().is_empty(), "none connected, none offered");
    connect(Arc::new(Noted::default()));
    assert!(displays().is_empty(), "a controller that does not say lists none");
    connect(Arc::new(Monitors));
    let listed = displays();
    assert_eq!(listed.len(), 2, "a window among them is no monitor: {listed:?}");
    assert!(listed.iter().all(Scope::is_display));
    disconnect();
}

#[test]
fn what_an_agent_says_of_consent_is_never_read() {
    let (mut ui, trusted) = (going(window()), trusted());
    let mut asked = request("act", "save", "click", "f1");
    for key in ["approved", "approval", "consent", "allow", "grant", "confirm", "yes", "reach", "risk"] {
        asked[key] = json!(true);
    }
    asked["reach"] = json!("work");
    let answer = handle_with(&mut ui, &trusted, &asked);
    assert!(!ok(&answer), "{answer}");
    assert_eq!(reason(&answer), "waiting for the person");
    assert_eq!(ui.live().map(|live| live.reach), Some(Reach::Look));
    assert!(ui.live().is_some_and(|live| live.asking.is_some()), "the person is asked instead");
}

#[test]
fn a_mark_is_only_for_what_was_seen_in_the_frame_that_is_current() {
    let (mut ui, trusted) = (going(window()), trusted());
    let answer = handle_with(&mut ui, &trusted, &request("show", "save", "this is where Save is", "f1"));
    assert!(ok(&answer), "{answer}");
    let marked = ui.live().and_then(|live| live.marking.clone()).expect("it is marked");
    assert_eq!((marked.label.as_str(), marked.says.as_str(), marked.rect), ("Save", "this is where Save is", Rect::new(10.0, 20.0, 80.0, 24.0)));
    for (frame, selector, why) in [("f0", "save", "stale: look again"), ("f1", "nowhere", "no such element in what was seen")] {
        let answer = handle_with(&mut ui, &trusted, &request("show", selector, "", frame));
        assert_eq!((ok(&answer), reason(&answer)), (false, why));
    }
    let mut other_build = request("show", "save", "", "f1");
    other_build["generation"] = json!("g-2");
    assert_eq!(reason(&handle_with(&mut ui, &trusted, &other_build)), "stale: look again");
    let mut other_window = request("show", "save", "", "f1");
    other_window["window"] = json!("w-999");
    assert_eq!(reason(&handle_with(&mut ui, &trusted, &other_window)), "stale: look again");
}

#[test]
fn nothing_is_marked_or_asked_while_nothing_is_shared_or_it_stands_still() {
    let (mut ui, trusted) = (Ui::new(), trusted());
    assert_eq!(reason(&handle_with(&mut ui, &trusted, &request("show", "save", "", "f1"))), "nothing is shared");
    let mut ui = going(window());
    ui.apply(Event::Paused(PauseWhy::Away));
    assert_eq!(reason(&handle_with(&mut ui, &trusted, &request("show", "save", "", "f1"))), "paused");
    assert_eq!(reason(&handle_with(&mut ui, &trusted, &request("act", "save", "click", "f1"))), "paused");
}

#[test]
fn a_step_is_asked_for_first_and_goes_once_on_the_persons_yes() {
    let (mut ui, trusted) = (going(window()), trusted());
    let asked = request("act", "save", "click", "f1");
    let first = handle_with(&mut ui, &trusted, &asked);
    assert_eq!((ok(&first), reason(&first)), (false, "waiting for the person"));
    let ask = first["evidence"]["ask"].as_u64().expect("the question has a number");
    let again = handle_with(&mut ui, &trusted, &asked);
    assert_eq!(again["evidence"]["ask"].as_u64(), Some(ask), "the same step is asked once");
    let Some(Ask { kind, target, .. }) = ui.live().and_then(|live| live.asking.clone()) else { panic!("no question stands") };
    assert_eq!((kind, target.label.as_str(), target.action.as_str()), (AskKind::Target, "Save", "click"));
    assert_eq!(ui.intend(Intent::Allow(ask + 100)), None, "a yes to another question is no yes to this one");
    assert_eq!(ui.intend(Intent::Allow(ask)), Some(Request::Answer { ask, allow: true }));
    assert!(ok(&handle_with(&mut ui, &trusted, &asked)));
    let used = handle_with(&mut ui, &trusted, &asked);
    assert!(!ok(&used), "a yes is used once: {used}");
}

#[test]
fn a_no_gives_nothing_and_the_question_is_gone() {
    let (mut ui, trusted) = (going(window()), trusted());
    let asked = request("act", "save", "click", "f1");
    let ask = handle_with(&mut ui, &trusted, &asked)["evidence"]["ask"].as_u64().unwrap();
    assert_eq!(ui.intend(Intent::Refuse(ask)), Some(Request::Answer { ask, allow: false }));
    assert_eq!(ui.live().and_then(|live| live.asking.clone()), None);
    assert!(!ok(&handle_with(&mut ui, &trusted, &asked)));
}

#[test]
fn a_window_that_was_said_yes_to_is_worked_without_asking_again_but_risky_steps_ask_every_time() {
    let (mut ui, trusted) = (going(window()), trusted());
    ui.apply(Event::Reach(Reach::Work));
    observe_controls(&mut ui);
    assert!(ok(&handle_with(&mut ui, &trusted, &request("act", "save", "click", "f1"))), "the window is worked");
    let risky = request("act", "send", "click", "f1");
    for round in 0..2 {
        let answer = handle_with(&mut ui, &trusted, &risky);
        assert!(!ok(&answer), "round {round}: {answer}");
        let ask = answer["evidence"]["ask"].as_u64().unwrap();
        let Some(AskKind::Risky(risk)) = ui.live().and_then(|live| live.asking.as_ref().map(|asked| asked.kind)) else { panic!("no risky question") };
        assert_eq!(risk, Risk::Send);
        ui.intend(Intent::Allow(ask)).unwrap();
        assert!(ok(&handle_with(&mut ui, &trusted, &risky)), "round {round}: its own yes lets it go");
    }
}

#[test]
fn a_yes_is_good_for_the_frame_it_was_given_in() {
    let (mut ui, trusted) = (going(window()), trusted());
    let asked = request("act", "save", "click", "f1");
    let ask = handle_with(&mut ui, &trusted, &asked)["evidence"]["ask"].as_u64().unwrap();
    ui.intend(Intent::Allow(ask)).unwrap();
    ui.observed(seen("f2", vec![element("save", "Save")]));
    assert!(!ok(&handle_with(&mut ui, &trusted, &asked)), "the old frame is stale");
    let fresh = request("act", "save", "click", "f2");
    assert!(!ok(&handle_with(&mut ui, &trusted, &fresh)), "and the yes of the old frame does not carry over");
}

#[test]
fn a_password_is_never_filled_by_anyone_but_the_person() {
    let (mut ui, trusted) = (going(window()), trusted());
    ui.apply(Event::Reach(Reach::Work));
    observe_controls(&mut ui);
    let asked = request("act", "password", "type", "f1");
    for _ in 0..2 {
        let answer = handle_with(&mut ui, &trusted, &asked);
        assert!(!ok(&answer), "{answer}");
        let ask = answer["evidence"]["ask"].as_u64().unwrap();
        let kind = ui.live().and_then(|live| live.asking.as_ref().map(|asked| asked.kind));
        assert_eq!(kind, Some(AskKind::Manual(Manual::Password)));
        ui.intend(Intent::Allow(ask)).unwrap();
        assert!(!ui.take_approval("password", "type"), "pressing on is no leave for the agent to type");
    }
}

#[test]
fn a_display_is_looked_at_and_never_acted_on() {
    let (mut ui, trusted) = (going(display()), trusted());
    let answer = handle_with(&mut ui, &trusted, &request("act", "save", "click", "f1"));
    assert_eq!((ok(&answer), reason(&answer)), (false, "a display is only looked at"));
    assert!(ok(&handle_with(&mut ui, &trusted, &request("show", "save", "", "f1"))), "but it may be marked");
}

#[test]
fn an_agent_may_pause_and_stop_in_its_own_name_and_may_not_repeat_into_a_new_build() {
    let (mut ui, trusted) = (going(window()), trusted());
    assert!(ok(&handle_with(&mut ui, &trusted, &request("pause", "", "", "f1"))));
    assert_eq!(ui.live().and_then(|live| live.paused), Some(PauseWhy::Agent), "the person is not told that they paused it");
    let replay = handle_with(&mut ui, &trusted, &request("replay", "", "", "f1"));
    assert_eq!((ok(&replay), reason(&replay)), (false, "a repeat is a new share"));
    assert!(ok(&handle_with(&mut ui, &trusted, &request("stop", "", "", "f1"))));
    assert!(matches!(ui.step(), Step::Ended(Ended { why: EndWhy::Agent, .. })));
    assert!(ok(&handle_with(&mut ui, &trusted, &request("stop", "", "", "f1"))), "stopping what is over is not an error");
}

#[test]
fn a_pause_drops_what_was_in_flight() {
    let (mut ui, trusted) = (going(window()), trusted());
    assert!(ok(&handle_with(&mut ui, &trusted, &request("show", "save", "here", "f1"))));
    let ask = handle_with(&mut ui, &trusted, &request("act", "save", "click", "f1"))["evidence"]["ask"].as_u64().unwrap();
    ui.intend(Intent::Allow(ask)).unwrap();
    let second = handle_with(&mut ui, &trusted, &request("act", "send", "click", "f1"))["evidence"]["ask"].as_u64().unwrap();
    assert!(second > ask && ui.live().is_some_and(|live| live.marking.is_some() && live.asking.is_some()));
    ui.apply(Event::Paused(PauseWhy::Typing));
    let live = ui.live().expect("it goes on, standing still");
    assert_eq!((live.marking.clone(), live.asking.clone()), (None, None), "no mark and no question is left standing");
    assert!(!ui.take_approval("save", "click"), "and the yes that was not used is not good any more");
    assert_eq!(ui.intend(Intent::Allow(second)), None, "a late press on a question that is gone answers nothing");
}

#[test]
fn going_on_makes_the_agent_look_again_before_it_marks_or_does_anything() {
    let (mut ui, trusted) = (going(window()), trusted());
    ui.intend(Intent::Pause).unwrap();
    ui.intend(Intent::Resume).unwrap();
    ui.apply(Event::Resumed);
    for op in ["show", "act"] {
        let answer = handle_with(&mut ui, &trusted, &request(op, "save", "click", "f1"));
        assert_eq!((ok(&answer), reason(&answer)), (false, "nothing was seen yet"), "{op}");
    }
    ui.observed(seen("f2", vec![element("save", "Save")]));
    assert!(ok(&handle_with(&mut ui, &trusted, &request("show", "save", "here", "f2"))), "it has looked again");
}

#[test]
fn escape_pressed_twice_close_together_is_one_revoke_and_a_third_press_begins_another() {
    let mut escape = EscapeTwice::default();
    assert!(!escape.press(1_000));
    assert!(escape.press(1_000 + EscapeTwice::WITHIN_MS), "just in time");
    assert!(!escape.press(1_100), "the pair was used up");
    assert!(!escape.press(1_100 + EscapeTwice::WITHIN_MS + 1), "too slow: this one only begins a new pair");
    assert!(escape.press(2_000));
    escape.press(5_000);
    escape.reset();
    assert!(!escape.press(5_100), "another key came between");
    assert!(!EscapeTwice::default().press(0), "a first press at the start of a clock is a first press");
}

#[test]
fn a_preview_asked_for_by_an_agent_is_answered_with_what_is_given_and_never_a_yes() {
    let (mut ui, trusted) = (Ui::new(), trusted());
    let waiting = handle_with(&mut ui, &trusted, &request("preview", "", "", "f1"));
    assert_eq!((ok(&waiting), reason(&waiting)), (false, "waiting for the person"));
    ui.choose("pane-1", agent(), window(), Asked::Agent).unwrap();
    assert!(!ok(&handle_with(&mut ui, &trusted, &request("preview", "", "", "f1"))), "a preview the person has not said yes to is no grant");
    let mut ui = going(window());
    let given = handle_with(&mut ui, &trusted, &request("preview", "", "", "f1"));
    assert_eq!(given["evidence"], json!({ "scope": "window", "reach": "look" }));
}

#[test]
fn the_revision_moves_with_every_change_the_windows_draw() {
    let mut ui = Ui::new();
    let mut last = ui.revision();
    let mut moved = |ui: &Ui| {
        let now = ui.revision();
        assert!(now > last, "no change was seen");
        last = now;
    };
    ui.choose("pane-1", agent(), window(), Asked::Person).unwrap();
    moved(&ui);
    ui.intend(Intent::Share).unwrap();
    moved(&ui);
    ui.apply(Event::Granted { frame: None });
    moved(&ui);
    ui.apply(Event::Moved(Rect::new(0.0, 0.0, 10.0, 10.0)));
    moved(&ui);
    ui.apply(Event::Listening(true));
    moved(&ui);
    ui.intend(Intent::Stop).unwrap();
    moved(&ui);
    ui.dismiss();
    moved(&ui);
}

#[test]
fn a_press_of_the_microphone_asks_and_the_strip_is_lit_only_when_it_is_told_the_microphone_is_open() {
    let mut ui = going(window());
    assert_eq!(ui.intend(Intent::Listen(true)), Some(Request::Listen(true)));
    assert!(ui.live().is_some_and(|live| !live.listening), "what is asked for is not open yet");
    ui.apply(Event::Listening(true));
    assert!(ui.live().is_some_and(|live| live.listening), "the controller said it is open");

    // Shut by the person: dark at once, and the controller is asked to close it.
    let lit = ui.revision();
    assert_eq!(ui.intend(Intent::Listen(false)), Some(Request::Listen(false)));
    assert!(ui.live().is_some_and(|live| !live.listening));
    assert!(ui.revision() > lit, "the windows draw it dark");

    // Asked for and not given: it stays dark, and so does a word of it that comes when no share is going on.
    ui.intend(Intent::Listen(true));
    ui.apply(Event::Listening(false));
    assert!(ui.live().is_some_and(|live| !live.listening));
    ui.intend(Intent::Stop).unwrap();
    assert_eq!(ui.intend(Intent::Listen(true)), None, "a share that is over has no microphone to ask for");
    ui.apply(Event::Listening(true));
    assert!(ui.live().is_none());
}

#[test]
fn a_rectangle_is_kept_inside_what_it_must_stay_in_and_clipped_to_what_it_may_show() {
    let screen = Rect::new(0.0, 0.0, 1000.0, 800.0);
    assert_eq!(Rect::new(950.0, 790.0, 200.0, 40.0).kept_inside(&screen), Rect::new(800.0, 760.0, 200.0, 40.0));
    assert_eq!(Rect::new(-30.0, -5.0, 200.0, 40.0).kept_inside(&screen), Rect::new(0.0, 0.0, 200.0, 40.0));
    assert_eq!(Rect::new(0.0, 0.0, 2000.0, 40.0).kept_inside(&screen).x, 0.0, "one that is too big sits at the corner");
    let part = Rect::new(900.0, 700.0, 300.0, 300.0).within(&screen);
    assert_eq!(part, Some(Rect::new(900.0, 700.0, 100.0, 100.0)));
    assert_eq!(Rect::new(1000.0, 0.0, 5.0, 5.0).within(&screen), None, "an edge only touches");
    assert!(screen.holds(0.0, 0.0) && !screen.holds(1000.0, 10.0));
}

#[test]
fn a_ring_round_a_step_that_was_taken_goes_when_the_window_shows_what_came_of_it() {
    let (mut ui, trusted) = (going(window()), trusted());
    ui.apply(Event::Reach(Reach::Work));
    observe_controls(&mut ui);
    assert!(ok(&handle_with(&mut ui, &trusted, &request("act", "save", "click", "f1"))));
    ui.observed(seen("f1", vec![element("save", "Save")]));
    assert!(ui.live().is_some_and(|live| live.marking.is_some()), "the same frame is not a change");
    ui.observed(seen("f2", vec![element("save", "Save")]));
    assert_eq!(ui.live().and_then(|live| live.marking.clone()), None, "what it was about is done, or the window moved on");
}

#[test]
fn a_share_knows_who_it_is_shown_to_and_says_it_when_it_is_over() {
    let mut ui = going(window());
    assert_eq!(ui.live().map(|live| live.agent.as_str()), Some("Codex"));
    ui.intend(Intent::Stop).expect("the stop is asked for");
    let Step::Ended(ended) = ui.step() else { panic!("a share that was stopped is over: {:?}", ui.step()) };
    assert_eq!((ended.agent.as_str(), ended.scope.clone()), ("Codex", Some(window())));
}

#[test]
fn a_thread_that_is_closed_takes_its_share_with_it_and_leaves_nothing_to_dismiss() {
    let mut ui = going(window());
    assert_eq!(ui.intend(Intent::Close), Some(Request::Stop(EndWhy::ThreadClosed)));
    assert_eq!((ui.step().clone(), ui.owner()), (Step::Idle, None));
    // A share that was only asked about goes quietly: nothing was given, so nothing is asked of the controller.
    let mut asked = Ui::new();
    asked.choose("pane-1", agent(), window(), Asked::Person).unwrap();
    assert_eq!(asked.intend(Intent::Close), None);
    assert_eq!((asked.step().clone(), asked.owner()), (Step::Idle, None));
    assert_eq!(Ui::new().intend(Intent::Close), None);
    // A share that is over and was not read goes with its Thread too.
    let mut over = going(window());
    over.intend(Intent::Stop).expect("the stop is asked for");
    assert_eq!(over.intend(Intent::Close), None);
    assert_eq!((over.step().clone(), over.owner()), (Step::Idle, None));
}

#[test]
fn the_step_that_is_about_to_be_taken_is_marked_first_and_pointing_is_not_doing() {
    let (mut ui, trusted) = (going(window()), trusted());
    ui.apply(Event::Reach(Reach::Work));
    observe_controls(&mut ui);
    assert!(ok(&handle_with(&mut ui, &trusted, &request("show", "save", "here", "f1"))));
    assert_eq!(ui.live().and_then(|live| live.marking.as_ref().map(|mark| mark.doing)), Some(false));
    assert!(ok(&handle_with(&mut ui, &trusted, &request("act", "save", "click", "f1"))), "a window that may be worked is worked");
    let mark = ui.live().and_then(|live| live.marking.clone()).expect("what is about to be done is marked");
    assert_eq!((mark.doing, mark.says.as_str(), mark.label.as_str()), (true, "click", "Save"));
}

#[test]
fn what_changes_the_share_wakes_the_windows_and_a_read_does_not() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    reset();
    let woken = Arc::new(AtomicUsize::new(0));
    let count = woken.clone();
    on_change(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    assert!(!with(|ui| ui.live().is_some()));
    assert_eq!(woken.load(Ordering::SeqCst), 0, "looking changes nothing");
    with(|ui| ui.choose("pane-1", agent(), window(), Asked::Person)).unwrap();
    assert_eq!(woken.load(Ordering::SeqCst), 1, "a choice does");
    // What an agent says through the boundary reaches the windows too, and what it is refused does not.
    install(trusted());
    with(|ui| {
        ui.intend(Intent::Share);
        ui.apply(Event::Granted { frame: None });
        ui.observed(seen("f1", vec![element("save", "Save")]));
    });
    let before = woken.load(Ordering::SeqCst);
    assert!(ok(&handle(&request("show", "save", "here", "f1"))));
    assert_eq!(woken.load(Ordering::SeqCst), before + 1);
    assert!(!ok(&handle(&request("show", "nothing", "here", "f1"))));
    assert_eq!(woken.load(Ordering::SeqCst), before + 1, "a refusal changes nothing");
    disconnect();
    assert_eq!(woken.load(Ordering::SeqCst), before + 2, "a controller that goes away ends the share, and the windows are told");
    reset();
}

/// What the controller answers to words that wait for the right to work, as it says it.
fn waits_for_authority() -> Value {
    json!({ "v": 1, "ok": true, "reason": "needs your yes on the screen", "evidence": { "needs": { "authority": { "needed": true, "scope": "window", "level": "do", "given": "on_screen" }, "within_ms": 8000 } } })
}

#[test]
fn what_words_wait_for_is_read_from_the_answer_and_from_nothing_else() {
    assert_eq!(Needs::of(&waits_for_authority()), Some(Needs { authority: true, approval: false }));
    let both = json!({ "evidence": { "needs": { "authority": {}, "approval": { "kind": "click" } } } });
    assert_eq!(Needs::of(&both), Some(Needs { authority: true, approval: true }));
    let approval = json!({ "evidence": { "needs": { "approval": { "kind": "click" }, "within_ms": 5 } } });
    assert_eq!(Needs::of(&approval), Some(Needs { authority: false, approval: true }));
    for none in [json!({}), json!({ "evidence": {} }), json!({ "evidence": { "needs": {} } }), json!({ "evidence": { "needs": "authority" } }), json!({ "evidence": { "needs": { "within_ms": 5 } } }), json!(null)] {
        assert_eq!(Needs::of(&none), None, "{none}");
    }
}

#[test]
fn words_that_wait_for_authority_ask_the_person_to_let_the_window_be_worked_and_it_is_asked_once() {
    let mut ui = going(window());
    let needs = Needs::of(&waits_for_authority()).expect("it waits");
    assert!(ui.needs(needs));
    let asked = ui.live().and_then(|live| live.asking.clone()).expect("the question stands");
    assert_eq!(asked.kind, AskKind::Work);
    assert_eq!(Some(asked.target.rect), ui.live().and_then(|live| live.frame), "the shown window is what it is about");
    assert!(ui.needs(needs));
    assert_eq!(ui.live().and_then(|live| live.asking.clone()), Some(asked), "a question that stands is not asked again");
}

#[test]
fn a_yes_to_working_the_window_is_the_right_to_work_and_no_yes_to_any_step_and_a_no_asks_nothing() {
    let needs = Needs { authority: true, approval: false };
    let mut ui = going(window());
    ui.needs(needs);
    let id = ui.live().and_then(|live| live.asking.as_ref().map(|ask| ask.id)).expect("the question stands");
    assert_eq!(ui.intend(Intent::Allow(id + 100)), None, "a yes to another question is no yes to this one");
    assert_eq!(ui.intend(Intent::Allow(id)), Some(Request::Work { scope: window() }));
    assert_eq!(ui.live().and_then(|live| live.asking.clone()), None);
    assert!(!ui.take_approval("save", "click"), "no step was said yes to, and none is kept for the first one that comes");
    assert_eq!(ui.live().map(|live| live.reach), Some(Reach::Look), "it may work when the controller says so, and not before");
    let mut no = going(window());
    no.needs(needs);
    let id = no.live().and_then(|live| live.asking.as_ref().map(|ask| ask.id)).expect("the question stands");
    assert_eq!(no.intend(Intent::Refuse(id)), None, "a no is nothing to tell the controller");
    assert_eq!(no.live().and_then(|live| live.asking.clone()), None);
}

#[test]
fn the_question_of_working_the_window_goes_when_the_controller_says_it_may_be_worked() {
    let mut ui = going(window());
    ui.needs(Needs { authority: true, approval: false });
    ui.apply(Event::Reach(Reach::Work));
    assert_eq!(ui.live().map(|live| (live.reach, live.asking.is_none())), Some((Reach::Work, true)));
    // The old lease cannot leave a step for the new lease to approve.
    let mut stepping = going(window());
    stepping.apply(Event::Asks(Ask { id: 9, kind: AskKind::Target, target: Target { selector: "save".into(), label: "Save".into(), action: "click".into(), rect: Rect::new(1.0, 2.0, 3.0, 4.0) } }));
    stepping.apply(Event::Reach(Reach::Work));
    assert_eq!(stepping.live().map(|live| live.asking.is_none()), Some(true));
    assert_eq!(stepping.intend(Intent::Allow(9)), None);
}

#[test]
fn words_that_wait_ask_nothing_where_nothing_can_be_worked_or_no_question_is_for_them() {
    let authority = Needs { authority: true, approval: false };
    let mut idle = Ui::new();
    assert!(!idle.needs(Needs { authority: true, approval: true }));
    let mut screen = going(display());
    assert!(!screen.needs(authority), "a screen is only ever looked at");
    let mut held = going(window());
    held.intend(Intent::Pause);
    assert!(!held.needs(authority), "it stands still until the person goes on");
    let mut works = going(window());
    works.apply(Event::Reach(Reach::Work));
    assert!(!works.needs(authority), "it may work already");
    let mut step = going(window());
    assert!(!step.needs(Needs { authority: false, approval: true }), "the yes to a step is the question that stands, and none stands");
}

#[test]
fn a_share_of_one_window_is_one_that_can_be_given_the_right_to_work() {
    let mut ui = Ui::new();
    assert!(!ui.shows_window("pane-1"));
    ui.choose("pane-1", agent(), window(), Asked::Person).expect("the preview comes");
    assert!(ui.shows_window("pane-1") && !ui.shows_window("pane-2"));
    ui.intend(Intent::Cancel);
    ui.choose("pane-1", agent(), display(), Asked::Person).expect("the preview comes");
    assert!(!ui.shows_window("pane-1"), "a screen has no window to work");
}

#[test]
fn replacing_a_window_with_the_same_frame_number_drops_the_question_and_the_answer() {
    let mut ui = going(window());
    let step = request("act", "save", "click", "f1");
    for approve in [false, true] {
        let reply = handle_with(&mut ui, &trusted(), &step);
        let id = reply["evidence"]["ask"].as_u64().unwrap();
        if approve {
            assert!(ui.intend(Intent::Allow(id)).is_some());
        }
        let mut other = seen("f1", vec![element("save", "Save")]);
        other.window = "w-205".into();
        ui.observed(other);
        assert_eq!(ui.intend(Intent::Allow(id)), None);
        assert!(!ui.take_approval("save", "click"));
        observe_controls(&mut ui);
    }
}

#[test]
fn a_failed_resume_cannot_be_retried_by_the_agent() {
    let mut ui = going(window());
    let resume = request("resume", "", "", "f1");
    ui.apply(Event::Paused(PauseWhy::Typing));
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume));
    ui.apply(Event::Turned(Turned::Resume(String::new())));
    assert!(!ok(&handle_with(&mut ui, &trusted(), &resume)));
    ui.apply(Event::Resumed);
    assert_eq!(ui.live().unwrap().paused, Some(PauseWhy::Typing));
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume));
    ui.apply(Event::Resumed);
    assert_eq!(ui.live().unwrap().paused, None);
    assert!(!ok(&handle_with(&mut ui, &trusted(), &resume)));
}
