//! The banner of a Thread whose limit has reset (`Notifier::limit_reset`): the buttons it is told with, the conversation that a press carries
//! back, what the switch of the buttons gives, and what becomes of it when the person comes back or a button was used. Nothing here touches the
//! system: a recorder takes the place of it (`Poster`).

use super::*;

/// What the system would have been told, in order.
#[derive(Default)]
struct Recorder {
    posted: Vec<SystemNotification>,
    dismissed: Vec<String>,
}

impl Poster for Recorder {
    fn post(&mut self, notification: SystemNotification) {
        self.posted.push(notification);
    }

    fn dismiss(&mut self, name: &str) {
        self.dismissed.push(name.to_string());
    }
}

fn reset(pane: u32) -> Note {
    Note { machine: None, pane, kind: Kind::Reset, title: "Limit reset: api".to_string(), body: "It stopped at its limit and can go on".to_string(), anchor: None }
}

fn ids(actions: &[SystemNotificationAction]) -> Vec<&str> {
    actions.iter().map(|action| action.id.as_ref()).collect()
}

/// The name that the system was told the last banner under.
fn name_of(recorder: &Recorder) -> String {
    recorder.posted.last().expect("a banner was told").tag.to_string()
}

#[test]
fn a_limit_that_reset_has_continue_and_the_way_to_the_pane_and_no_other_kind_has_continue() {
    assert_eq!(Actions::for_limit_reset(true, 1).list(), [Action::Continue, Action::Open]);
    assert_eq!(Actions::for_limit_reset(false, 1), Actions::default(), "with the switch off the banner is plain words");
    // Nothing else is given it: an ask's facts do not make a reset a thing to allow, and the other kinds never have a Continue.
    let short = AskFacts { id: ":3#1", allows: Some("Run `cargo test`") };
    for kind in [Kind::Bell, Kind::Message, Kind::Finished, Kind::Waiting, Kind::Failed, Kind::Reset] {
        assert!(!Actions::for_note(kind, Some(short), true).has(Action::Continue), "{kind:?}");
        assert!(!Actions::for_note(kind, None, true).has(Action::Continue), "{kind:?}");
    }
    assert_eq!(Actions::for_note(Kind::Reset, Some(short), true), Actions::default(), "a reset is told by `limit_reset`, as its own");
}

#[test]
fn continue_is_a_button_with_its_own_id_and_word_and_the_other_three_are_as_they_were() {
    assert_eq!((Action::Continue.id(), Action::Continue.label()), ("continue", "Continue"));
    assert_eq!(Action::of_id("continue"), Some(Action::Continue));
    assert_eq!(Action::Continue.for_system().id.as_ref(), "continue");
    assert_eq!(Action::Continue.for_system().label.as_ref(), "Continue");
    for stray in ["Continue", "continue ", "go", "resume"] {
        assert_eq!(Action::of_id(stray), None, "{stray:?}");
    }
    assert_eq!((Action::Open.id(), Action::Allow.id(), Action::Deny.id()), ("open", "allow", "deny"));
    assert_eq!(Kind::Reset.word(), "limit-reset");
}

#[test]
fn a_limit_that_reset_never_bounces_the_dock() {
    // An agent that waits does, once; a limit that is over is no emergency.
    assert!(Notifier::new(true).bounce_if_needed(Kind::Waiting));
    assert!(!Notifier::new(true).bounce_if_needed(Kind::Reset));
}

#[test]
fn the_banner_of_a_reset_is_told_with_continue_and_open_and_a_press_carries_the_conversation_it_was_told_for() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    assert!(notifier.limit_reset(reset(3), "session-9", 1, &mut recorder));
    let posted = &recorder.posted[0];
    assert_eq!((posted.title.as_ref(), posted.body.as_ref()), ("Limit reset: api", "It stopped at its limit and can go on"));
    assert_eq!(ids(&posted.actions), ["continue", "open"]);
    assert_eq!(posted.actions.iter().map(|action| action.label.as_ref()).collect::<Vec<_>>(), ["Continue", "Open"]);
    let name = name_of(&recorder);
    let go = notifier.respond(&name, Some("continue")).expect("the banner is on show with a Continue");
    assert_eq!((go.action, go.thread.as_deref(), go.ask_id, go.said), (Action::Continue, Some("session-9"), None, None));
    // The way to the pane carries no conversation: it is no answer, and a pane is brought up whatever the Thread holds by then.
    let open = notifier.respond(&name, Some("open")).unwrap();
    assert_eq!((open.action, open.thread), (Action::Open, None));
    assert_eq!(notifier.respond(&name, None).map(|response| response.action), Some(Action::Open));
    // And a button of no list of ours does nothing.
    assert_eq!(notifier.respond(&name, Some("allow")), None, "a reset has nothing to allow");
    assert_eq!(notifier.respond(&name, Some("deny")), None);
}

#[test]
fn a_reset_that_has_company_is_told_with_continue_all_between_the_two_and_the_number_in_its_label_and_one_that_stands_alone_is_not() {
    assert_eq!(Actions::for_limit_reset(true, 0).list(), [Action::Continue, Action::Open], "a Thread that was not counted stands alone");
    assert_eq!(Actions::for_limit_reset(true, 1).list(), [Action::Continue, Action::Open], "so does one that was counted alone");
    assert_eq!(Actions::for_limit_reset(true, 2).list(), [Action::Continue, Action::ContinueAll, Action::Open]);
    assert_eq!(Actions::for_limit_reset(false, 3), Actions::default(), "with the switch off the banner is plain words, whoever stands stopped with it");
    assert_eq!((Action::ContinueAll.id(), Action::ContinueAll.label()), ("continue_all", "Continue all"));
    assert_eq!(Action::of_id("continue_all"), Some(Action::ContinueAll));
    for stray in ["continue-all", "continueall", "all", "Continue all", "continue_all "] {
        assert_eq!(Action::of_id(stray), None, "{stray:?}");
    }

    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    assert!(notifier.limit_reset(reset(3), "session-9", 3, &mut recorder));
    let posted = &recorder.posted[0];
    assert_eq!(ids(&posted.actions), ["continue", "continue_all", "open"]);
    assert_eq!(posted.actions.iter().map(|action| action.label.as_ref()).collect::<Vec<_>>(), ["Continue", "Continue all 3", "Open"], "the system is told the number");
    assert_eq!(notifier.last_banner_offer().map(|(labels, _)| labels), Some(vec!["Continue", "Continue all", "Open"]), "and a script reads the button's own word");
    let name = name_of(&recorder);
    let all = notifier.respond(&name, Some("continue_all")).expect("the banner is on show with a Continue all");
    assert_eq!((all.action, all.thread.as_deref(), all.ask_id, all.said), (Action::ContinueAll, Some("session-9"), None, None));
    // A banner that was told alone has no such button, and a press on its name asks nothing.
    notifier.limit_reset(reset(4), "session-10", 1, &mut recorder);
    assert_eq!(ids(&recorder.posted[1].actions), ["continue", "open"]);
    assert_eq!(notifier.respond(&name_of(&recorder), Some("continue_all")), None, "a button the banner was not told with is never pressed");
    // It is used up with the press, as Continue is.
    notifier.spend(&name);
    assert_eq!(notifier.respond(&name, Some("continue_all")), None);
}

#[test]
fn a_press_on_an_ask_never_carries_a_conversation() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    let line = "Run `ls`";
    let waiting = Note { machine: None, pane: 2, kind: Kind::Waiting, title: "Claude \u{b7} api".into(), body: format!("Permission: {line}"), anchor: None };
    assert!(notifier.ask(":2#1", waiting, true, Some(line), &mut recorder));
    let response = notifier.respond("cursio::2#1", Some("allow")).unwrap();
    assert_eq!(response.thread, None);
    assert_eq!(notifier.respond("cursio::2#1", Some("continue")), None, "an ask has no Continue to press");
}

#[test]
fn with_the_switch_off_the_reset_is_told_as_plain_words_and_only_a_click_can_press_it() {
    let mut notifier = Notifier::new(true);
    notifier.set_buttons(false);
    let mut recorder = Recorder::default();
    assert!(notifier.limit_reset(reset(3), "session-9", 1, &mut recorder));
    assert!(recorder.posted[0].actions.is_empty());
    let name = name_of(&recorder);
    assert_eq!(notifier.respond(&name, Some("continue")), None, "a button the banner was not told with is never pressed");
    assert_eq!(notifier.respond(&name, None).map(|response| response.action), Some(Action::Open), "the click brings the pane up");
    assert_eq!(notifier.last_banner_offer(), Some((Vec::new(), None)), "a script reads that it had none");
}

#[test]
fn the_person_coming_back_takes_the_banner_away_and_what_a_late_press_could_have_been_with_it() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    notifier.limit_reset(reset(3), "session-9", 1, &mut recorder);
    let name = name_of(&recorder);
    notifier.retract(&mut recorder);
    assert_eq!(recorder.dismissed, std::slice::from_ref(&name));
    assert_eq!(notifier.respond(&name, Some("continue")), None);
    assert_eq!(notifier.respond(&name, None).map(|response| response.action), Some(Action::Open), "the click still brings the pane up");
}

#[test]
fn a_script_s_notifier_tells_the_system_nothing_dismisses_nothing_and_still_keeps_the_banner_of_a_reset() {
    let mut notifier = Notifier::new(false);
    let mut recorder = Recorder::default();
    assert!(notifier.limit_reset(reset(6), "session-9", 1, &mut recorder));
    assert!(recorder.posted.is_empty(), "nothing went to the system");
    let name = notifier.last_banner_name().expect("kept for a script").to_string();
    assert_eq!(notifier.last_banner_offer(), Some((vec!["Continue", "Open"], None)));
    assert_eq!(notifier.respond(&name, Some("continue")).and_then(|response| response.thread), Some("session-9".to_string()));
    assert_eq!((notifier.count(), notifier.last().map(|note| note.kind)), (1, Some(Kind::Reset)));
    // Taking it away dismisses nothing where nothing was shown.
    notifier.retract(&mut recorder);
    assert!(recorder.dismissed.is_empty());
    assert_eq!(notifier.respond(&name, Some("continue")), None);
}

#[test]
fn a_second_reset_of_a_pane_takes_the_place_of_the_first_and_the_first_one_s_continue_is_dead() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    notifier.limit_reset(reset(3), "session-9", 1, &mut recorder);
    let first = name_of(&recorder);
    // Not within the gap a pane keeps between two banners: let it pass.
    notifier.recent.clear();
    assert!(notifier.limit_reset(reset(3), "session-10", 1, &mut recorder));
    let second = name_of(&recorder);
    assert_ne!(first, second);
    assert_eq!(recorder.dismissed, std::slice::from_ref(&first), "the first banner was taken away");
    assert_eq!(notifier.respond(&first, Some("continue")), None);
    assert_eq!(notifier.respond(&second, Some("continue")).and_then(|response| response.thread), Some("session-10".to_string()));
}

#[test]
fn a_pane_does_not_say_two_banners_within_its_gap_and_a_reset_is_one_of_them() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    assert!(notifier.limit_reset(reset(3), "session-9", 1, &mut recorder));
    assert!(!notifier.limit_reset(reset(3), "session-9", 1, &mut recorder), "told a moment ago");
    assert_eq!((recorder.posted.len(), notifier.count()), (1, 1));
}

#[test]
fn a_used_up_banner_has_no_continue_to_press_any_more_but_is_still_clicked() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    notifier.limit_reset(reset(3), "session-9", 1, &mut recorder);
    let name = name_of(&recorder);
    assert!(notifier.respond(&name, Some("continue")).is_some());
    notifier.spend(&name);
    assert_eq!(notifier.respond(&name, Some("continue")), None, "it was said once");
    assert_eq!(notifier.respond(&name, Some("open")).map(|response| response.action), Some(Action::Open));
    assert_eq!(notifier.respond(&name, None).map(|response| response.action), Some(Action::Open));
}
