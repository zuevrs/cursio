//! What the Voice screen is told of the share of one Thread: the picture the agent was handed, the ring over it, the step the platform confirmed, how far the agent reaches, and the commands that
//! the screen and a conversation share. None of it gives anything: the right to work is the person's press, and a picture, a ring and a result go with the lease they came under.

use super::*;
use std::sync::Mutex;

const THREAD: &str = "pane-1";

fn agent() -> Recipient {
    Recipient { agent: "Codex".to_string(), computer: None }
}

fn notes() -> Scope {
    Scope::Window { id: 102, app: "Notes".to_string(), title: "Shopping list".to_string() }
}

fn mail() -> Scope {
    Scope::Window { id: 205, app: "Mail".to_string(), title: "Inbox".to_string() }
}

fn screen() -> Scope {
    Scope::Display { id: 1, name: "Main display".to_string() }
}

/// A share of `scope` that goes on, for the Thread of these tests.
fn going(scope: Scope) -> Ui {
    let mut ui = Ui::new();
    ui.choose(THREAD, agent(), scope, Asked::Person).expect("the card comes");
    ui.intend(Intent::Share).expect("the yes is asked for");
    ui.apply(Event::Granted { frame: None });
    ui
}

/// The picture of a window that stood at 100,100 and was 400 by 200 points.
fn frame(id: &str, at: Option<Rect>) -> Frame {
    Frame { id: id.to_string(), width: 800, height: 400, png: Arc::new(vec![1, 2, 3]), at }
}

fn standing() -> Option<Rect> {
    Some(Rect::new(100.0, 100.0, 400.0, 200.0))
}

fn point(frame: &str, rect: Rect) -> Event {
    Event::Pointed { frame: Some(frame.to_string()), highlight: Highlight { rect, label: "Save".to_string(), says: String::new(), doing: false } }
}

fn saved() -> Done {
    Done { label: "Save".to_string(), action: "press".to_string(), came: None }
}

fn voice_of(ui: &Ui) -> Voice {
    ui.voice(THREAD).expect("the Thread holds a share")
}

#[test]
fn a_thread_that_holds_no_share_has_nothing_to_show_and_another_threads_share_is_not_its_own() {
    let mut ui = Ui::new();
    assert_eq!(ui.voice(THREAD), None, "nothing is shared");
    ui.choose(THREAD, agent(), notes(), Asked::Person).expect("the card comes");
    let card = voice_of(&ui);
    assert_eq!((card.phase, card.scope), (Phase::Choosing, Some(notes())), "the window that was chosen waits for the yes");
    assert!(card.frame.is_none() && card.ring.is_none() && card.done.is_none(), "nothing was seen yet");
    assert_eq!(ui.voice("pane-2"), None, "the share is the Thread's that holds it");
}

#[test]
fn what_the_agent_was_handed_is_shown_with_a_ring_placed_in_it_by_where_the_window_stood() {
    let mut ui = going(notes());
    ui.apply(Event::Seen(frame("f1", standing())));
    ui.apply(point("f1", Rect::new(200.0, 150.0, 100.0, 50.0)));
    let shown = voice_of(&ui);
    assert_eq!(shown.frame.as_ref().map(|picture| picture.id.as_str()), Some("f1"));
    assert_eq!(shown.ring.as_ref().map(|ring| ring.place), Some(Rect::new(0.25, 0.25, 0.25, 0.25)), "a quarter in, a quarter down, a quarter of the picture each way");
    assert_eq!(shown.ring.as_ref().map(|ring| (ring.label.as_str(), ring.doing)), Some(("Save", false)));

    // Only the part of it that is over the window is of the picture.
    ui.apply(point("f1", Rect::new(50.0, 150.0, 100.0, 50.0)));
    assert_eq!(voice_of(&ui).ring.map(|ring| ring.place), Some(Rect::new(0.0, 0.25, 0.125, 0.25)));
    ui.apply(point("f1", Rect::new(900.0, 900.0, 10.0, 10.0)));
    assert_eq!(voice_of(&ui).ring, None, "a place that is not over the window is not in its picture");
}

#[test]
fn a_ring_is_drawn_only_over_the_picture_of_the_frame_that_it_was_made_for() {
    let mut ui = going(notes());
    ui.apply(Event::Seen(frame("f1", standing())));
    ui.apply(point("f1", Rect::new(200.0, 150.0, 100.0, 50.0)));
    assert!(voice_of(&ui).ring.is_some());

    // The agent looked again and was handed another picture: the ring was of the earlier one.
    ui.apply(Event::Seen(frame("f2", standing())));
    let later = voice_of(&ui);
    assert_eq!((later.frame.as_ref().map(|picture| picture.id.as_str()), later.ring), (Some("f2"), None));
    ui.apply(point("f2", Rect::new(200.0, 150.0, 100.0, 50.0)));
    assert!(voice_of(&ui).ring.is_some(), "a point that names the picture that is shown rings it");

    // A point that names no frame, or one that is not shown, rings nothing; and a picture whose place was not said has no ring over it.
    ui.apply(Event::Pointed { frame: None, highlight: Highlight { rect: Rect::new(200.0, 150.0, 100.0, 50.0), label: "Save".to_string(), says: String::new(), doing: false } });
    assert_eq!(voice_of(&ui).ring, None, "no frame, no ring");
    ui.apply(Event::Seen(frame("f3", None)));
    ui.apply(point("f3", Rect::new(200.0, 150.0, 100.0, 50.0)));
    assert_eq!(voice_of(&ui).ring, None, "where the window stood is not known");
}

#[test]
fn the_picture_the_ring_and_the_result_go_with_the_lease_that_they_came_under() {
    let mut ui = going(notes());
    let shown_all = |ui: &Ui| {
        let shown = voice_of(ui);
        (shown.frame.is_some(), shown.ring.is_some(), shown.done.is_some())
    };
    let fill = |ui: &mut Ui| {
        ui.apply(Event::Seen(frame("f1", standing())));
        ui.apply(point("f1", Rect::new(200.0, 150.0, 100.0, 50.0)));
        ui.apply(Event::Worked(saved()));
        ui.apply(point("f1", Rect::new(200.0, 150.0, 100.0, 50.0)));
    };
    fill(&mut ui);
    assert_eq!(shown_all(&ui), (true, true, true));

    // The right to work is given: that is another lease, and the agent looks again.
    ui.apply(Event::Reach(Reach::Work));
    assert_eq!(shown_all(&ui), (false, false, false), "nothing of the old lease is carried to the new one");

    // The right is taken back to a look.
    fill(&mut ui);
    ui.apply(Event::Reach(Reach::Look));
    assert_eq!(shown_all(&ui), (false, false, false));

    // The person stops: a share that is over shows none of it, and the next one begins with none.
    fill(&mut ui);
    assert!(matches!(ui.intend(Intent::Stop), Some(Request::Stop(EndWhy::Person))));
    let over = voice_of(&ui);
    assert_eq!((over.phase, over.frame, over.ring, over.done), (Phase::Over(EndWhy::Person), None, None, None));
    ui.choose(THREAD, agent(), notes(), Asked::Person).expect("the card comes");
    ui.intend(Intent::Share).expect("the yes is asked for");
    ui.apply(Event::Granted { frame: None });
    assert_eq!(shown_all(&ui), (false, false, false), "a new yes begins with nothing seen");
}

#[test]
fn a_pause_keeps_what_was_seen_and_done_and_takes_the_ring_off() {
    let mut ui = going(notes());
    ui.apply(Event::Seen(frame("f1", standing())));
    ui.apply(Event::Worked(saved()));
    ui.apply(point("f1", Rect::new(200.0, 150.0, 100.0, 50.0)));
    ui.intend(Intent::Pause).expect("it is asked to wait");
    let held = voice_of(&ui);
    assert_eq!((held.paused, held.frame.is_some(), held.done, held.ring), (Some(PauseWhy::Person), true, Some(saved()), None));

    // Nothing is pointed at while it stands still.
    ui.apply(point("f1", Rect::new(200.0, 150.0, 100.0, 50.0)));
    assert_eq!(voice_of(&ui).ring, None);
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume));
    ui.apply(Event::Resumed);
    assert_eq!(voice_of(&ui).paused, None);
}

#[test]
fn the_ring_of_a_step_that_was_taken_stays_on_its_picture_and_on_the_first_one_after_it_and_on_no_other() {
    let mut ui = going(notes());
    ui.apply(Event::Seen(frame("f1", standing())));
    ui.apply(point("f1", Rect::new(200.0, 150.0, 100.0, 50.0)));
    ui.apply(Event::Worked(saved()));
    let taken = voice_of(&ui);
    assert_eq!(taken.done, Some(saved()));
    assert_eq!(taken.ring.map(|ring| (ring.place, ring.doing)), Some((Rect::new(0.25, 0.25, 0.25, 0.25), false)), "the step is on record over the element that was worked");
    assert!(ui.live().is_some_and(|live| live.marking.is_none()), "what the panels over the screen ring has nothing left to ring");

    // The step's own result is the first picture after it, and it keeps the ring; the one after that has not.
    ui.apply(Event::Seen(frame("f2", standing())));
    assert_eq!(voice_of(&ui).ring.map(|ring| ring.place), Some(Rect::new(0.25, 0.25, 0.25, 0.25)));
    ui.apply(Event::Seen(frame("f2", standing())));
    assert!(voice_of(&ui).ring.is_some(), "the same picture again is no later one");
    ui.apply(Event::Seen(frame("f3", standing())));
    assert_eq!(voice_of(&ui).ring, None, "nothing says that the element is still where it was");
}

#[test]
fn a_step_taken_where_nothing_was_pointed_at_has_no_ring_and_a_stale_word_takes_the_record_away() {
    let mut ui = going(notes());
    ui.apply(Event::Seen(frame("f1", standing())));
    ui.apply(Event::Worked(saved()));
    assert_eq!(voice_of(&ui).ring, None, "there was nothing to ring");

    ui.apply(point("f1", Rect::new(200.0, 150.0, 100.0, 50.0)));
    ui.apply(Event::Worked(saved()));
    assert!(voice_of(&ui).ring.is_some());
    ui.apply(Event::Unmarked);
    assert_eq!(voice_of(&ui).ring, None, "a word that the ring is left behind takes the record of it too");
}

#[test]
fn nothing_is_seen_of_a_share_that_is_not_going_on() {
    let mut ui = Ui::new();
    ui.choose(THREAD, agent(), notes(), Asked::Person).expect("the card comes");
    ui.apply(Event::Seen(frame("f1", standing())));
    ui.apply(Event::Worked(saved()));
    assert!(voice_of(&ui).frame.is_none() && voice_of(&ui).done.is_none(), "a card that waits for the yes was not given anything to see");
    ui.intend(Intent::Share).expect("the yes is asked for");
    ui.apply(Event::Seen(frame("f1", standing())));
    assert!(voice_of(&ui).frame.is_none(), "a yes that the controller has not answered is not a share that goes on");
}

#[test]
fn the_right_to_work_is_a_press_and_shows_only_when_the_controller_says_it_is_so() {
    let mut ui = going(notes());
    assert_eq!(voice_of(&ui).access, Reach::Look);
    assert_eq!(ui.intend(Intent::Access(Reach::Look)), None, "it looks already");
    assert_eq!(ui.intend(Intent::Access(Reach::Work)), Some(Request::Work { scope: notes() }));
    assert_eq!(voice_of(&ui).access, Reach::Look, "asked for, not given");
    ui.apply(Event::Reach(Reach::Work));
    assert_eq!(voice_of(&ui).access, Reach::Work);
    assert_eq!(ui.intend(Intent::Access(Reach::Work)), None, "it may work already");

    assert_eq!(ui.intend(Intent::Access(Reach::Look)), Some(Request::Look { scope: notes() }));
    assert_eq!(voice_of(&ui).access, Reach::Work, "the screen says what is so until the controller says another");
    ui.apply(Event::Reach(Reach::Look));
    assert_eq!(voice_of(&ui).access, Reach::Look);
}

#[test]
fn a_display_is_never_given_the_right_to_work_and_a_card_has_no_right_to_change() {
    let mut display = going(screen());
    assert_eq!(display.intend(Intent::Access(Reach::Work)), None, "a display is looked at and nothing more");
    let mut card = Ui::new();
    card.choose(THREAD, agent(), notes(), Asked::Person).expect("the card comes");
    assert_eq!(card.intend(Intent::Access(Reach::Work)), None, "the yes comes first");
}

#[test]
fn the_press_that_gives_the_right_to_work_answers_the_question_that_waited_for_it() {
    let mut ui = going(notes());
    assert!(ui.needs(Needs { authority: true, approval: false }), "words that wait for the right ask the person");
    assert!(ui.live().is_some_and(|live| live.asking.is_some()));
    assert_eq!(ui.intend(Intent::Access(Reach::Work)), Some(Request::Work { scope: notes() }));
    assert!(ui.live().is_some_and(|live| live.asking.is_none()), "the press is the answer, and it is asked once");
}

#[test]
fn a_yes_to_a_step_given_under_one_lease_is_not_kept_for_the_next() {
    let mut ui = going(notes());
    ui.observed(Observed { window: "w".to_string(), generation: "g".to_string(), frame: "f1".to_string(), elements: Vec::new() });
    ui.apply(Event::Asks(Ask { id: 4, kind: AskKind::Target, target: Target { selector: "save".to_string(), label: "Save".to_string(), action: "press".to_string(), rect: Rect::default() } }));
    assert!(ui.intend(Intent::Allow(4)).is_some(), "the person said yes to that step");
    ui.apply(Event::Reach(Reach::Work));
    assert!(!ui.take_approval("save", "press"), "that yes was of the lease that was replaced");
}

#[test]
fn a_new_choice_while_a_share_goes_on_ends_it_and_brings_the_card_and_the_old_ends_word_does_not_end_the_card() {
    let mut ui = going(notes());
    ui.apply(Event::Seen(frame("f1", standing())));
    let asked = ui.command(THREAD, Command::Select { agent: "Codex".to_string(), scope: mail(), listed: None, call: None });
    assert_eq!(asked, Ok(Some(Request::Stop(EndWhy::Person))), "the lease that goes on is taken back first");
    let card = voice_of(&ui);
    assert_eq!((card.phase, card.scope, card.frame), (Phase::Choosing, Some(mail()), None), "the card of the new choice, with nothing of the old share");

    // The controller says that the old share is over after the card is shown: the card has no lease to end.
    ui.apply(Event::Ended(EndWhy::Person));
    assert_eq!(voice_of(&ui).phase, Phase::Choosing);
    // Any other end is still an end, and so is the person's own stop of a share that goes on.
    let mut live = going(notes());
    live.apply(Event::Ended(EndWhy::Person));
    assert_eq!(live.voice(THREAD).map(|shown| shown.phase), Some(Phase::Over(EndWhy::Person)));
    ui.apply(Event::Ended(EndWhy::Refused("no".to_string())));
    assert_eq!(voice_of(&ui).phase, Phase::Over(EndWhy::Refused("no".to_string())));
}

#[test]
fn a_choice_is_refused_where_nobody_is_to_get_it_or_another_thread_holds_the_share() {
    let mut ui = going(notes());
    assert_eq!(ui.command(THREAD, Command::Select { agent: "  ".to_string(), scope: mail(), listed: None, call: None }), Err(Cannot::NoAgent));
    assert!(ui.live().is_some(), "a choice that was refused ends nothing");
    assert_eq!(ui.command("pane-2", Command::Select { agent: "Codex".to_string(), scope: mail(), listed: None, call: None }), Err(Cannot::Busy));
    assert!(ui.live().is_some(), "nor does one of another Thread");
    let mut idle = Ui::new();
    assert_eq!(idle.command(THREAD, Command::Select { agent: "Codex".to_string(), scope: mail(), listed: None, call: None }), Ok(None), "nothing goes on, so nothing is stopped");
    assert!(matches!(idle.step(), Step::Preview(_)));
}

#[test]
fn the_commands_of_a_share_are_the_presses_of_the_strip_and_ask_nothing_of_a_thread_that_holds_none() {
    let mut ui = going(notes());
    assert_eq!(ui.command("pane-2", Command::Pause), Ok(None), "another Thread's share is not paused by it");
    assert_eq!(ui.command(THREAD, Command::Pause), Ok(Some(Request::Pause)));
    assert_eq!(voice_of(&ui).paused, Some(PauseWhy::Person));
    assert_eq!(ui.command(THREAD, Command::Resume), Ok(Some(Request::Resume)));
    assert_eq!(ui.command(THREAD, Command::Access(Reach::Work)), Ok(None));
    ui.apply(Event::Resumed);
    assert_eq!(ui.command(THREAD, Command::Access(Reach::Work)), Ok(Some(Request::Work { scope: notes() })));
    assert_eq!(ui.command(THREAD, Command::Stop), Ok(Some(Request::Stop(EndWhy::Person))));
    assert_eq!(ui.command(THREAD, Command::Stop), Ok(None), "a share that is over is not stopped again");
}

/// A controller that writes down what it was asked and told was chosen.
#[derive(Default)]
struct Told {
    asked: Mutex<Vec<Request>>,
    chosen: Mutex<Vec<(String, Scope, Option<Program>)>>,
}

impl Controller for Told {
    fn request(&self, request: Request) {
        self.asked.lock().unwrap().push(request);
    }

    fn chosen(&self, owner: &str, scope: &Scope, listed: Option<Program>) {
        self.chosen.lock().unwrap().push((owner.to_string(), scope.clone(), listed));
    }
}

#[test]
fn a_command_goes_to_the_controller_that_is_connected_and_a_choice_is_told_as_it_was_made() {
    let told = Arc::new(Told::default());
    connect(told.clone());
    with(|ui| {
        ui.choose(THREAD, agent(), notes(), Asked::Person).expect("the card comes");
        ui.intend(Intent::Share).expect("the yes is asked for");
        ui.apply(Event::Granted { frame: None });
    });
    let behind = Some(Program { pid: 4101, started: Some(1_700_000_000_000_000) });
    command(THREAD, Command::Select { agent: "Codex".to_string(), scope: mail(), listed: behind, call: None }).expect("the choice is taken");
    assert_eq!(*told.asked.lock().unwrap(), vec![Request::Stop(EndWhy::Person)], "the share that went on is taken back");
    assert_eq!(*told.chosen.lock().unwrap(), vec![(THREAD.to_string(), mail(), behind)], "the window as it was chosen, with the program that the list showed behind it");
    assert_eq!(voice(THREAD).map(|shown| shown.phase), Some(Phase::Choosing));

    assert_eq!(command("pane-2", Command::Select { agent: "Codex".to_string(), scope: notes(), listed: None, call: None }), Err(Cannot::Busy));
    assert_eq!(told.asked.lock().unwrap().len(), 1, "a choice that was refused asks nothing");
    disconnect();
}

#[test]
fn a_call_takes_back_only_its_own_choice_even_when_the_window_has_changed_or_the_grant_is_late() {
    let mut ui = going(notes());
    let select = |call| Command::Select { agent: "Codex".to_string(), scope: mail(), listed: None, call };
    assert_eq!(ui.finish_call_share(THREAD, 3), None);
    assert!(matches!(ui.step(), Step::Live(_)));
    assert_eq!(ui.command(THREAD, select(Some(3))), Ok(Some(Request::Stop(EndWhy::Person))));
    assert_eq!(ui.finish_call_share("another", 3), None);
    assert_eq!(ui.finish_call_share(THREAD, 2), None);
    assert!(matches!(ui.step(), Step::Preview(_)));
    assert_eq!(ui.finish_call_share(THREAD, 3), None);
    assert_eq!(ui.step(), &Step::Idle);
    ui.command(THREAD, select(Some(4))).unwrap();
    ui.intend(Intent::Share).unwrap();
    assert_eq!(ui.finish_call_share(THREAD, 4), Some(Request::Stop(EndWhy::Person)));
    ui.apply(Event::Granted { frame: None });
    assert!(matches!(ui.step(), Step::Ended(_)));
    assert_eq!(ui.finish_call_share(THREAD, 4), None);
    ui.command(THREAD, select(Some(5))).unwrap();
    ui.command(THREAD, select(None)).unwrap();
    assert_eq!(ui.finish_call_share(THREAD, 5), None);
    assert!(matches!(ui.step(), Step::Preview(_)));
}

#[test]
fn only_the_owner_gets_a_changed_button_for_an_early_confirmation() {
    let mut ui = going(notes());
    ui.apply(Event::Worked(saved()));
    assert_eq!(ui.changed_button(THREAD), (1, None));
    ui.apply(Event::Worked(Done { came: Some(Came::Changed), ..saved() }));
    assert_eq!(ui.changed_button(THREAD), (2, Some("Save".into())));
    assert_eq!(ui.changed_button("unrelated"), (2, None));
    // The host normalizes a press to Action::Click before it announces the result.
    let click = crate::screen::attended::Action::Click.kind().to_owned();
    ui.apply(Event::Worked(Done { action: click, came: Some(Came::Changed), ..saved() }));
    assert_eq!(ui.changed_button(THREAD), (3, Some("Save".into())));
    ui.apply(Event::Worked(Done { action: "type".into(), came: Some(Came::Changed), ..saved() }));
    assert_eq!(ui.changed_button(THREAD), (4, None));
}

#[test]
fn changing_windows_in_a_call_requires_a_new_grant_and_a_new_control_press() {
    let mut ui = going(notes());
    ui.strip_is(true);
    let work = ui.work_and_front(THREAD).unwrap();
    assert!(ui.bind_window_call(THREAD, &work, 17));
    assert_eq!(ui.command("pane-2", work.clone()), Ok(None));
    assert!(matches!(ui.command(THREAD, work.clone()), Ok(Some(Request::WorkAndFront { .. }))));
    ui.apply(Event::Reach(Reach::Work));
    ui.apply(Event::Paused(PauseWhy::Typing));
    let resume = ui.front_and_resume(THREAD).unwrap();
    let choose = |scope| Command::Select { agent: agent().agent, scope, listed: None, call: Some(17) };
    assert_eq!(ui.command("pane-2", choose(mail())), Err(Cannot::Busy));
    assert_eq!(ui.command(THREAD, choose(mail())), Ok(Some(Request::Stop(EndWhy::Person))));
    assert!(matches!(ui.step(), Step::Preview(card) if card.scope == mail() && card.reach == Reach::Look));
    assert!(matches!(ui.intend(Intent::Share), Some(Request::Grant { scope, .. }) if scope == mail()));
    ui.apply(Event::Granted { frame: None });
    assert_eq!(ui.command(THREAD, resume), Ok(None));
    assert_eq!(ui.command(THREAD, work.clone()), Ok(None));
    assert_eq!(ui.live().unwrap().reach, Reach::Look);
    assert_eq!(ui.finish_call_share(THREAD, 17), Some(Request::Stop(EndWhy::Person)));
    assert_eq!(ui.finish_call_share(THREAD, 17), None);
    ui.command(THREAD, choose(notes())).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: None });
    assert_eq!(ui.command(THREAD, work), Ok(None));
    assert!(ui.work_and_front(THREAD).is_some());
}

#[test]
fn taking_back_control_during_a_hold_cancels_the_return() {
    let mut ui = going(notes());
    ui.strip_is(true);
    ui.apply(Event::Reach(Reach::Work));
    ui.apply(Event::Paused(PauseWhy::Typing));
    let back = ui.front_and_resume(THREAD).unwrap();
    assert!(matches!(ui.command(THREAD, back.clone()), Ok(Some(Request::FrontAndResume { .. }))));
    assert_eq!(ui.intend(Intent::Access(Reach::Look)), Some(Request::Look { scope: notes() }));
    ui.apply(Event::Reach(Reach::Look));
    ui.apply(Event::Resumed);
    assert_eq!(ui.command(THREAD, back), Ok(None));
    assert_eq!(ui.live().unwrap().paused, Some(PauseWhy::Typing));
    assert_eq!(ui.live().unwrap().reach, Reach::Look);
    assert_eq!(ui.intend(Intent::Access(Reach::Work)), None);
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume));
    ui.apply(Event::Resumed);
    assert!(ui.work_and_front(THREAD).is_some());
}

#[test]
fn replacing_the_assistant_in_one_pane_requires_a_new_choice_even_before_grant() {
    let mut ui = Ui::new();
    let select = || Command::Select { agent: agent().agent, scope: notes(), listed: None, call: Some(19) };
    for started in [false, true] {
        ui.command(THREAD, select()).unwrap();
        if started {
            ui.intend(Intent::Share).unwrap();
        }
        assert_eq!(ui.check_recipient("pane-2", None), None);
        assert_eq!(ui.check_recipient(THREAD, Some(&agent().agent)), None);
        let stop = ui.check_recipient(THREAD, Some("another"));
        assert_eq!(stop, started.then_some(Request::Stop(EndWhy::ThreadClosed)));
        ui.apply(Event::Granted { frame: None });
        assert_eq!(ui.step(), &Step::Idle);
        assert_eq!(ui.call_of(THREAD), None);
    }
    ui.command(THREAD, select()).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: None });
    ui.apply(Event::Reach(Reach::Work));
    assert_eq!(ui.check_recipient(THREAD, None), Some(Request::Stop(EndWhy::ThreadClosed)));
    assert_eq!(ui.check_recipient(THREAD, None), None);
    assert_eq!(ui.voice(THREAD), None);
}

#[test]
fn returning_after_a_failed_switch_needs_a_fresh_local_press() {
    let mut ui = going(notes());
    ui.strip_is(true);
    ui.apply(Event::Reach(Reach::Work));
    ui.apply(Event::Paused(PauseWhy::Typing));
    let old = ui.front_and_resume(THREAD).unwrap();
    ui.command(THREAD, old.clone()).unwrap().unwrap();
    ui.apply(Event::Turned(Turned::Resume(String::new())));
    ui.apply(Event::Resumed);
    assert_eq!(ui.live().unwrap().paused, Some(PauseWhy::Typing));
    assert_eq!(ui.command(THREAD, old), Ok(None));
    let retry = ui.front_and_resume(THREAD).unwrap();
    assert!(matches!(ui.command(THREAD, retry), Ok(Some(Request::FrontAndResume { .. }))));
    ui.apply(Event::Resumed);
    ui.apply(Event::Handed(true));
    assert!(ui.handed_to(THREAD));
    assert_eq!(ui.intend(Intent::Back), Some(Request::Back));
    ui.apply(Event::Resumed);
    assert_eq!(ui.live().unwrap().paused, Some(PauseWhy::Person));
    assert!(!ui.handed_to(THREAD));
}

#[test]
fn one_return_in_flight_across_the_strip_and_the_thread() {
    let mut ui = going(notes());
    ui.strip_is(true);
    ui.apply(Event::Reach(Reach::Work));
    ui.apply(Event::Paused(PauseWhy::Away));
    let switch = ui.front_and_resume(THREAD).unwrap();
    let Some(Request::FrontAndResume { owner, scope, epoch }) = ui.command(THREAD, switch.clone()).unwrap() else { panic!() };
    assert!(ui.front_and_resume(THREAD).is_none());
    assert_eq!(ui.intend(Intent::Resume), None);
    assert_eq!(ui.command(THREAD, switch), Ok(None));
    assert!(ui.resuming(&owner, &scope, epoch));
    assert!(!ui.resuming("another", &scope, epoch));
    assert!(!ui.resuming(&owner, &mail(), epoch));

    ui.apply(Event::Turned(Turned::Resume("unavailable".into())));
    assert!(ui.live().unwrap().turned.is_some());
    ui.apply(Event::Paused(PauseWhy::Typing));
    assert!(ui.live().unwrap().turned.is_none());
    assert!(!ui.resuming(&owner, &scope, epoch));
    ui.apply(Event::Resumed);
    assert_eq!(voice_of(&ui).paused, Some(PauseWhy::Typing));
    let interrupted = ui.front_and_resume(THREAD).unwrap();
    ui.command(THREAD, interrupted).unwrap().unwrap();
    ui.apply(Event::Handed(false));
    ui.apply(Event::Resumed);
    assert_eq!(voice_of(&ui).paused, Some(PauseWhy::Typing));
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume));
    assert_eq!(ui.command(THREAD, Command::Resume), Ok(None));
    assert!(ui.front_and_resume(THREAD).is_none());
    ui.apply(Event::Turned(Turned::Resume(String::new())));
    let retry = ui.front_and_resume(THREAD).unwrap();
    assert!(ui.command(THREAD, retry).unwrap().is_some());
    assert!(ui.live().unwrap().turned.is_none());
    ui.apply(Event::Resumed);
    assert_eq!(voice_of(&ui).paused, None);
}

#[test]
fn lost_control_returns_to_preview_and_requires_a_new_grant() {
    let mut ui = going(notes());
    ui.strip_is(true);
    ui.apply(Event::Reach(Reach::Work));
    ui.apply(Event::Paused(PauseWhy::Away));
    let stale = ui.front_and_resume(THREAD).unwrap();
    let select = || Command::Select { agent: "Reviewer".into(), scope: mail(), listed: None, call: Some(81) };
    for why in [EndWhy::WindowGone, EndWhy::Refused("permission".into()), EndWhy::Lost("hidden".into())] {
        ui.apply(Event::Ended(why.clone()));
        ui.apply(Event::Resumed);
        assert_eq!(voice_of(&ui).phase, Phase::Over(why));
        let recipient = voice_of(&ui).agent;
        assert!(ui.can_reselect(THREAD, &recipient));
        assert!(!ui.can_reselect("other", &recipient));
        assert!(!ui.can_reselect(THREAD, "different recipient"));
        assert_eq!(ui.command(THREAD, select()), Ok(None));
        assert!(!ui.can_reselect(THREAD, &recipient));
        assert_eq!(ui.command(THREAD, stale.clone()), Ok(None));
        assert_eq!(ui.command("other", Command::Resume), Ok(None));
        assert_eq!(voice_of(&ui).phase, Phase::Choosing);
        assert_eq!(voice_of(&ui).access, Reach::Look);
        assert!(matches!(ui.intend(Intent::Share), Some(Request::Grant { scope, .. }) if scope == mail()));
        assert_eq!(ui.intend(Intent::Share), None);
    }
    ui.apply(Event::Granted { frame: None });
    assert_eq!(voice_of(&ui).access, Reach::Look);
    assert_eq!(ui.command(THREAD, Command::Stop), Ok(Some(Request::Stop(EndWhy::Person))));
    assert!(!ui.can_reselect(THREAD, &voice_of(&ui).agent));
    assert_eq!(ui.finish_call_share(THREAD, 81), None);
}

#[test]
fn a_new_look_retires_the_live_hint_even_when_the_old_picture_returns() {
    let mut ui = going(notes());
    let first = Rect::new(120.0, 130.0, 42.0, 28.0);
    let revealed = Rect::new(280.0, 205.0, 64.0, 32.0);
    ui.apply(Event::Seen(frame("initial", standing())));
    ui.apply(point("initial", first));
    ui.apply(Event::Listening(true));
    ui.apply(Event::Seen(frame("expanded", standing())));
    assert!(ui.live().unwrap().marking.is_none());
    ui.apply(Event::Seen(frame("initial", standing())));
    assert!(voice_of(&ui).ring.is_none());

    // A point can also arrive before the picture it names.
    ui.apply(point("expanded", revealed));
    ui.apply(Event::Seen(frame("expanded", standing())));
    assert_eq!(ui.live().unwrap().marking.as_ref().unwrap().rect, revealed);
    assert!(voice_of(&ui).ring.is_some());
    assert!(ui.voice("another-thread").is_none());
    assert!(ui.live().unwrap().listening);
    assert_eq!(voice_of(&ui).access, Reach::Look);
    assert!(voice_of(&ui).done.is_none() && ui.live().unwrap().asking.is_none());
}

#[test]
fn invalid_geometry_replaces_the_hint_and_a_fresh_visible_edge_recovers() {
    let mut ui = going(notes());
    let window = Rect::new(-320.0, -40.0, 320.0, 180.0);
    let edge = Rect::new(-12.0, 0.0, 32.0, 24.0);
    ui.apply(Event::Seen(frame("menu", Some(window))));
    for bad in [
        Rect::new(f64::NAN, 0.0, 20.0, 30.0),
        Rect::new(-50.0, 0.0, f64::INFINITY, 22.0),
        Rect::new(-10.0, 0.0, 0.0, 4.0),
    ] {
        ui.apply_at(point("menu", edge), Some(window));
        assert_eq!(voice_of(&ui).ring.unwrap().place.w, 12.0 / window.w);
        ui.apply_at(point("menu", bad), Some(window));
        assert!(voice_of(&ui).ring.is_none() && ui.live().unwrap().marking.is_none());
    }
    ui.apply_at(point("menu", edge), Some(window));
    ui.apply(Event::Moved(Rect::new(0.0, 0.0, 320.0, 180.0)));
    assert!(voice_of(&ui).ring.is_none() && ui.live().unwrap().marking.is_none());
}

#[test]
fn returning_to_audio_retires_window_commands_even_between_call_ticks() {
    let mut ui = Ui::new();
    let call = 64;
    let select = |scope| Command::Select { agent: agent().agent, scope, listed: None, call: Some(call) };
    ui.strip_is(true);
    ui.command(THREAD, select(notes())).unwrap();
    assert_eq!(ui.call_window(THREAD, call), None);
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: None });
    ui.apply(Event::Listening(true));
    ui.apply(Event::Handed(true));
    assert_eq!(ui.voice_grant(THREAD, call), None);
    ui.apply(Event::Reach(Reach::Work));
    let first = ui.voice_grant(THREAD, call).unwrap();
    assert_eq!(ui.voice_grant("other", call), None);
    assert_eq!(ui.voice_grant(THREAD, call + 1), None);
    ui.apply(Event::Seen(frame("fresh", standing())));
    assert_eq!(ui.voice_grant(THREAD, call), Some(first));

    ui.intend(Intent::Listen(false));
    assert!(ui.voice_grant(THREAD, call).is_none());
    assert_eq!(ui.live().unwrap().reach, Reach::Work);
    ui.apply(Event::Listening(true));
    let second = ui.voice_grant(THREAD, call).unwrap();
    assert_ne!(first, second);
    ui.intend(Intent::Pause).unwrap();
    assert_eq!(ui.voice_grant(THREAD, call), None);
    ui.apply(Event::Resumed);
    assert_eq!(ui.voice_grant(THREAD, call), None);
    ui.intend(Intent::Resume).unwrap();
    ui.apply(Event::Resumed);
    let resumed = ui.voice_grant(THREAD, call).unwrap();
    assert_ne!(resumed, second);
    ui.strip_is(false);
    assert_eq!(ui.voice_grant(THREAD, call), None);
    assert_eq!(ui.intend(Intent::Back), Some(Request::Back));
    ui.strip_is(true);
    assert_eq!(ui.voice_grant(THREAD, call), None);
    let back = ui.front_and_resume(THREAD).unwrap();
    assert!(matches!(ui.command(THREAD, back).unwrap(), Some(Request::FrontAndResume { .. })));
    ui.apply(Event::Resumed);
    ui.apply(Event::Handed(true));
    assert_eq!(ui.voice_grant(THREAD, call), None);
    ui.intend(Intent::Listen(true)).unwrap();
    ui.apply(Event::Listening(true));
    let reopened = ui.voice_grant(THREAD, call).unwrap();
    assert_ne!(reopened, resumed);
    ui.apply(Event::Turned(Turned::Front("focus".into())));
    assert_eq!(ui.voice_grant(THREAD, call), None);
    ui.apply(Event::Handed(true));
    assert_ne!(ui.voice_grant(THREAD, call).unwrap(), reopened);

    ui.apply(Event::Ended(EndWhy::WindowGone));
    assert!(ui.voice_grant(THREAD, call).is_none());
    for scope in [mail(), notes()] {
        ui.command(THREAD, select(scope)).unwrap();
        assert_eq!(ui.release_window(THREAD, call, first.0), None);
        ui.intend(Intent::Share).unwrap();
        ui.apply(Event::Granted { frame: None });
        assert_eq!(ui.release_window(THREAD, call, first.0), None);
        assert_eq!(ui.live().unwrap().reach, Reach::Look);
        assert_eq!(ui.voice_grant(THREAD, call), None);
        let consent = ui.work_and_front(THREAD).unwrap();
        assert!(matches!(ui.command(THREAD, consent).unwrap(), Some(Request::WorkAndFront { .. })));
        assert_eq!(ui.voice_grant(THREAD, call), None);
        ui.apply(Event::Reach(Reach::Work));
        assert!(ui.intend(Intent::Front).is_some());
        ui.apply(Event::Handed(true));
        ui.apply(Event::Listening(true));
        let current = ui.voice_grant(THREAD, call).unwrap();
        assert_ne!(current.0, first.0);
        assert_eq!(ui.release_window(THREAD, call, current.0), Some(Request::Stop(EndWhy::Person)));
        assert_eq!(ui.voice_grant(THREAD, call), None);
    }
}

#[test]
fn only_the_current_pause_can_join_an_independent_window_to_voice() {
    let mut ui = going(notes());
    ui.strip_is(true);
    ui.apply(Event::Reach(Reach::Work));
    ui.apply(Event::Paused(PauseWhy::Typing));
    assert!(ui.scopes_voice_work(THREAD));
    assert!(!ui.scopes_voice_work("another"));
    let prior = ui.window_call_offer(THREAD).unwrap();
    assert!(matches!(prior, Command::FrontAndResume { .. }));
    assert!(!ui.bind_window_call("elsewhere", &prior, 76));
    let ready = ui.window_call_offer(THREAD).unwrap();
    assert!(matches!(ready, Command::FrontForCall { .. }));
    assert!(ui.window_call_offer("another").is_none());
    // A resume event alone cannot release a typing hold. Exercise the
    // person's actual return command before the controller acknowledges it.
    assert!(matches!(ui.command(THREAD, prior.clone()).unwrap(), Some(Request::FrontAndResume { .. })));
    ui.apply(Event::Resumed);
    assert!(!ui.bind_window_call(THREAD, &prior, 76));
    assert!(ui.scopes_voice_work(THREAD));
    // A resume can offer fresh control. Hiding the strip removes that offer, never the scope.
    ui.strip_is(false);
    assert!(ui.scopes_voice_work(THREAD));
    assert!(ui.window_call_offer(THREAD).is_none());
    ui.strip_is(true);
    ui.apply(Event::Paused(PauseWhy::Typing));
    let current = ui.window_call_offer(THREAD).unwrap();
    assert!(!ui.bind_window_call(THREAD, &prior, 76));
    assert!(ui.bind_window_call(THREAD, &current, 76));
    assert!(ui.voice_grant(THREAD, 76).is_none());
    assert!(matches!(ui.command(THREAD, current).unwrap(), Some(Request::FrontAndResume { .. })));
    assert!(ui.window_call_offer(THREAD).is_none());
}

#[test]
fn an_independent_share_only_joins_via_the_current_window_offer() {
    let mut ui = going(notes());
    ui.strip_is(true);
    let expired = ui.work_and_front(THREAD).unwrap();
    ui.intend(Intent::Pause).unwrap();
    ui.intend(Intent::Resume).unwrap();
    ui.apply(Event::Resumed);
    assert!(!ui.bind_window_call(THREAD, &expired, 73));
    let offer = ui.work_and_front(THREAD).unwrap();
    assert!(!ui.bind_window_call("elsewhere", &offer, 73));
    assert_eq!(ui.finish_call_share(THREAD, 73), None);
    assert!(ui.bind_window_call(THREAD, &offer, 74));
    assert!(!ui.bind_window_call(THREAD, &offer, 75));
    assert_eq!(ui.voice_grant(THREAD, 74), None);
    let original = ui.call_window(THREAD, 74).unwrap();
    assert_eq!(ui.check_recipient(THREAD, Some("another")), Some(Request::Stop(EndWhy::ThreadClosed)));
    assert_eq!(ui.release_window(THREAD, 74, original), None);

    let choose = Command::Select { agent: "another".into(), scope: screen(), listed: None, call: Some(74) };
    ui.command(THREAD, choose).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Pictured(Picture { id: "p".into(), width: 1, height: 1, png: Arc::default() }));
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: None });
    ui.apply(Event::Reach(Reach::Work));
    ui.apply(Event::Handed(true));
    ui.apply(Event::Listening(true));
    assert_eq!(ui.call_window(THREAD, 74), None);
    assert_eq!(ui.voice_grant(THREAD, 74), None);
    assert_eq!(ui.finish_call_share(THREAD, 74), Some(Request::Stop(EndWhy::Person)));
}
