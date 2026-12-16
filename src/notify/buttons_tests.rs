//! The buttons of a banner: which a note of each kind has, how short an ask must be to be answered from a banner, what the system is told, and
//! what a press is taken for. Nothing here touches the system: a recorder takes the place of it (`Poster`).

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

fn waiting(pane: u32, body: &str) -> Note {
    Note { machine: None, pane, kind: Kind::Waiting, title: "Claude \u{b7} api".to_string(), body: body.to_string(), anchor: None }
}

/// The ids that the queue gives to the asks of this Mac's panes: `:PANE#SERIAL`.
fn id(pane: u32, serial: u64) -> String {
    format!(":{pane}#{serial}")
}

fn ids(actions: &[SystemNotificationAction]) -> Vec<&str> {
    actions.iter().map(|action| action.id.as_ref()).collect()
}

const EVERY_KIND: [Kind; 5] = [Kind::Bell, Kind::Message, Kind::Finished, Kind::Waiting, Kind::Failed];

#[test]
fn a_note_of_every_kind_has_the_buttons_it_should_and_only_an_agent_that_waits_has_any() {
    let ask = AskFacts { id: ":3#1", allows: None };
    for kind in EVERY_KIND {
        // Not about an ask of a pane (the bell, a program's words, a command that ended, an agent that stopped): no button, as it was.
        assert_eq!(Actions::for_note(kind, None, true), Actions::default(), "{kind:?} with no ask");
        let with_ask = Actions::for_note(kind, Some(ask), true);
        if kind == Kind::Waiting {
            // An ask that cannot be said whole, or has no yes to press: the way to the pane, and no more.
            assert_eq!(with_ask.list(), [Action::Open]);
        } else {
            assert_eq!(with_ask, Actions::default(), "{kind:?} is not an agent that waits, whatever it is given");
        }
        // The switch off: every banner is as it was.
        assert_eq!(Actions::for_note(kind, Some(ask), false), Actions::default(), "{kind:?} with the switch off");
        assert_eq!(Actions::for_note(kind, None, false), Actions::default());
    }
    // A short permission has the yes and the no first and the way to the pane after them.
    let short = AskFacts { id: ":3#1", allows: Some("Run `cargo test`") };
    assert_eq!(Actions::for_note(Kind::Waiting, Some(short), true).list(), [Action::Allow, Action::Deny, Action::Open]);
    assert_eq!(Actions::for_note(Kind::Waiting, Some(short), false), Actions::default());
    // And only an agent that waits: a bell that is given the same facts still has none.
    assert_eq!(Actions::for_note(Kind::Bell, Some(short), true), Actions::default());
}

#[test]
fn what_a_yes_is_for_must_fit_on_one_line_of_the_banner_and_the_bound_is_eighty_characters() {
    let line = |count: usize| "x".repeat(count);
    let buttons = |text: &str| Actions::for_note(Kind::Waiting, Some(AskFacts { id: ":1#1", allows: Some(text) }), true);
    assert!(fits_a_banner(&line(1)));
    assert!(fits_a_banner(&line(ALLOWS_MOST)));
    assert!(!fits_a_banner(&line(ALLOWS_MOST + 1)));
    assert_eq!(ALLOWS_MOST, 80);
    assert!(buttons(&line(80)).has(Action::Allow) && buttons(&line(80)).has(Action::Deny));
    // One more character and a yes is never offered: only the way to the pane is.
    assert_eq!(buttons(&line(81)).list(), [Action::Open]);
    // It is counted in characters, not bytes: eighty letters that take two bytes each are still eighty.
    assert!(buttons(&"\u{e9}".repeat(80)).has(Action::Allow));
    assert!(!buttons(&"\u{e9}".repeat(81)).has(Action::Allow));
    // More than a line is more than a banner says whole, whatever its length; and nothing is nothing to say yes to.
    for text in ["Run `echo a\necho b`", "Run `a`\rRun `b`", "", "   ", "\n"] {
        assert_eq!(buttons(text).list(), [Action::Open], "{text:?}");
    }
    // Blanks round it are not counted: it is cut to its words.
    assert!(buttons(&format!("  {}  ", line(80))).has(Action::Allow));
}

#[test]
fn a_button_is_known_by_the_same_id_on_every_banner_and_an_id_that_no_list_has_is_nothing() {
    for action in [Action::Open, Action::Allow, Action::Deny] {
        assert_eq!(Action::of_id(action.id()), Some(action));
        assert_eq!(action.for_system().id.as_ref(), action.id());
        assert_eq!(action.for_system().label.as_ref(), action.label());
    }
    assert_eq!((Action::Open.label(), Action::Allow.label(), Action::Deny.label()), ("Open", "Allow", "Deny"));
    for stray in ["", "OPEN", "always", "allow ", "cursio:1:1#1"] {
        assert_eq!(Action::of_id(stray), None, "{stray:?}");
    }
}

#[test]
fn a_banner_of_an_ask_is_told_to_the_system_with_the_buttons_its_ask_has_and_the_same_list_for_the_same_facts() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    let line = "Run `cargo test`";
    let body = format!("Permission: {line}");
    assert!(notifier.ask(&id(3, 1), waiting(3, &body), true, Some(line), &mut recorder));
    let posted = &recorder.posted[0];
    assert_eq!(posted.tag.as_ref(), "cursio::3#1");
    assert_eq!(posted.body.as_ref(), body);
    assert_eq!(ids(&posted.actions), ["allow", "deny", "open"]);
    assert_eq!(posted.actions.iter().map(|action| action.label.as_ref()).collect::<Vec<_>>(), ["Allow", "Deny", "Open"]);
    // Told again, in other words, it is the same banner with the same list: the system keeps one category for it.
    assert!(notifier.ask(&id(3, 1), waiting(3, &body), false, Some(line), &mut recorder));
    assert_eq!(recorder.posted[1].tag, recorder.posted[0].tag);
    assert_eq!(recorder.posted[1].actions, recorder.posted[0].actions);
    // An ask with nothing to say yes to has the way to the pane.
    assert!(notifier.ask(&id(4, 1), waiting(4, "Question: Which mode?"), true, None, &mut recorder));
    assert_eq!(ids(&recorder.posted[2].actions), ["open"]);
    // What is not an ask is told without a button, as it always was: a command that ended, a bell, a message of Cursio's own.
    for kind in [Kind::Bell, Kind::Message, Kind::Finished, Kind::Failed, Kind::Waiting] {
        let mut note = waiting(9, "something");
        note.kind = kind;
        assert!(notifier.deliver(note, &mut recorder));
        assert!(recorder.posted.last().unwrap().actions.is_empty(), "{kind:?}");
        // The next one of the same pane is said a moment later than the pane's gap allows: let the gap pass.
        notifier.recent.clear();
    }
}

#[test]
fn with_the_switch_off_a_banner_is_told_as_it_was_and_cannot_be_pressed_for_a_yes() {
    let mut notifier = Notifier::new(true);
    notifier.set_buttons(false);
    let mut recorder = Recorder::default();
    let line = "Run `ls`";
    let body = format!("Permission: {line}");
    assert!(notifier.ask(&id(2, 1), waiting(2, &body), true, Some(line), &mut recorder));
    assert!(recorder.posted[0].actions.is_empty());
    assert_eq!(notifier.respond("cursio::2#1", Some("allow")), None);
    assert_eq!(notifier.respond("cursio::2#1", Some("open")).map(|response| response.action), Some(Action::Open));
    // The switch is read at each banner: on again, the next one has its buttons, and the one on show keeps what it was told with.
    notifier.set_buttons(true);
    assert!(notifier.ask(&id(2, 2), waiting(2, &body), true, Some(line), &mut recorder));
    assert_eq!(ids(&recorder.posted[1].actions), ["allow", "deny", "open"]);
    assert!(notifier.respond("cursio::2#2", Some("allow")).is_some());
}

#[test]
fn a_banner_whose_words_do_not_say_the_line_has_no_yes_to_press() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    // The line is what the person would be saying yes to: if the body does not say it, they would be saying yes to what they cannot see.
    assert!(notifier.ask(&id(5, 1), waiting(5, "Permission: Bash"), true, Some("Run `rm -rf build`"), &mut recorder));
    assert_eq!(ids(&recorder.posted[0].actions), ["open"]);
    assert_eq!(notifier.respond("cursio::5#1", Some("allow")), None);
    assert_eq!(notifier.respond("cursio::5#1", Some("deny")), None);
}

#[test]
fn a_press_of_a_button_that_acts_is_taken_for_the_ask_that_was_told_and_what_the_banner_said_of_it() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    let line = "Edit src/main.rs";
    let body = format!("Permission: {line}");
    notifier.ask(&id(3, 7), waiting(3, &body), true, Some(line), &mut recorder);
    for (word, action) in [("allow", Action::Allow), ("deny", Action::Deny), ("open", Action::Open)] {
        let response = notifier.respond("cursio::3#7", Some(word)).unwrap_or_else(|| panic!("{word}"));
        assert_eq!(response.action, action);
        assert_eq!(response.tag, "cursio::3#7");
        if action == Action::Open {
            // The way to the pane is no answer: it carries no ask.
            assert_eq!((response.ask_id, response.said), (None, None));
        } else {
            assert_eq!(response.ask_id.as_deref(), Some(":3#7"));
            assert_eq!(response.said.as_deref(), Some(line));
        }
    }
    // A click on the banner itself is the way to the pane too.
    let click = notifier.respond("cursio::3#7", None).unwrap();
    assert_eq!((click.action, click.ask_id, click.said), (Action::Open, None, None));
}

#[test]
fn an_ask_that_changed_after_the_banner_was_told_has_the_words_it_was_last_told_with_and_a_yes_for_the_old_ones_is_not_taken() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    let (before, after) = ("Run `cargo test`", "Run `cargo test --release`");
    notifier.ask(&id(3, 7), waiting(3, &format!("Permission: {before}")), true, Some(before), &mut recorder);
    assert_eq!(notifier.respond("cursio::3#7", Some("allow")).unwrap().said.as_deref(), Some(before));
    // The same ask in other words: the banner is told again under its name, and what a press carries is what it says now. The window
    // compares it with what the Thread asks, so that a yes is never given to what it was not said for.
    notifier.ask(&id(3, 7), waiting(3, &format!("Permission: {after}")), false, Some(after), &mut recorder);
    assert_eq!(notifier.respond("cursio::3#7", Some("allow")).unwrap().said.as_deref(), Some(after));
    // Changed to something that cannot be said whole: the banner has no yes any more, and a press that was on its way to the old one
    // asks nothing of the window.
    let long = format!("Run `{}`", "x".repeat(100));
    notifier.ask(&id(3, 7), waiting(3, &format!("Permission: {long}")), false, Some(&long), &mut recorder);
    assert_eq!(ids(&recorder.posted.last().unwrap().actions), ["open"]);
    assert_eq!(notifier.respond("cursio::3#7", Some("allow")), None);
    assert_eq!(notifier.respond("cursio::3#7", Some("deny")), None);
    // The way to the pane is still there.
    assert_eq!(notifier.respond("cursio::3#7", Some("open")).map(|response| response.action), Some(Action::Open));
}

#[test]
fn a_press_for_a_banner_that_is_not_on_show_any_more_is_ignored_and_one_that_never_was_too() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    let line = "Run `ls`";
    let body = format!("Permission: {line}");
    notifier.ask(&id(1, 1), waiting(1, &body), true, Some(line), &mut recorder);
    assert!(notifier.respond("cursio::1#1", Some("allow")).is_some());
    // The ask was answered or given up: its banner is taken away, and a press that comes late asks nothing.
    notifier.withdraw_ask(&id(1, 1), &mut recorder);
    assert_eq!(recorder.dismissed, ["cursio::1#1"]);
    assert_eq!(notifier.respond("cursio::1#1", Some("allow")), None);
    assert_eq!(notifier.respond("cursio::1#1", Some("deny")), None);
    // A name that was never told, a name of another run, a name of no pane.
    assert_eq!(notifier.respond("cursio::1#99", Some("allow")), None);
    assert_eq!(notifier.respond("cursio::8#1", Some("allow")), None);
    assert_eq!(notifier.respond("nothing", Some("allow")), None);
    // The next ask of the pane takes the place of the one before it: a press on the banner that was replaced is not taken for the new ask.
    notifier.ask(&id(1, 2), waiting(1, &body), true, Some(line), &mut recorder);
    notifier.ask(&id(1, 3), waiting(1, &body), true, Some(line), &mut recorder);
    assert_eq!(recorder.dismissed.last().map(String::as_str), Some("cursio::1#2"));
    assert_eq!(notifier.respond("cursio::1#2", Some("allow")), None);
    assert_eq!(notifier.respond("cursio::1#3", Some("allow")).unwrap().ask_id.as_deref(), Some(":1#3"));
    // The person coming back takes every banner away, and with them what a press could have been.
    notifier.retract(&mut recorder);
    assert_eq!(notifier.respond("cursio::1#3", Some("allow")), None);
}

#[test]
fn a_click_and_the_button_open_bring_the_pane_whatever_became_of_the_banner_and_a_button_of_no_list_of_ours_does_nothing() {
    let notifier = Notifier::new(true);
    // Nothing was ever told: the click is still the way to the pane that the name says (a banner of an earlier run is still clicked).
    assert_eq!(notifier.respond("cursio::4#1790000000123", None).map(|response| response.action), Some(Action::Open));
    assert_eq!(notifier.respond("cursio::4#1790000000123", Some("open")).map(|response| response.action), Some(Action::Open));
    assert_eq!(notifier.respond("cursio::4#1790000000123", Some("always")), None);
    assert_eq!(notifier.respond("cursio::4#1790000000123", Some("")), None);
}

#[test]
fn the_response_is_given_back_whole_a_press_does_not_depend_on_what_was_told_after_it() {
    let mut notifier = Notifier::new(true);
    let mut recorder = Recorder::default();
    let line = "Run `ls`";
    let body = format!("Permission: {line}");
    notifier.ask(&id(1, 1), waiting(1, &body), true, Some(line), &mut recorder);
    let response = notifier.respond("cursio::1#1", Some("allow")).unwrap();
    notifier.withdraw_ask(&id(1, 1), &mut recorder);
    // What was given is its own: it says what the banner said, though the banner is gone now.
    assert_eq!((response.action, response.ask_id.as_deref(), response.said.as_deref()), (Action::Allow, Some(":1#1"), Some(line)));
}

#[test]
fn the_last_banner_of_an_ask_is_kept_by_name_with_what_it_offered_for_a_script_that_cannot_press_a_banner_of_the_system() {
    // A script's notifier tells the system nothing (`Notifier::new(false)`), and still keeps what a banner would have offered.
    let mut notifier = Notifier::new(false);
    let mut recorder = Recorder::default();
    assert_eq!((notifier.last_banner_name(), notifier.last_banner_offer()), (None, None));
    let line = "Run `ls`";
    let body = format!("Permission: {line}");
    assert!(notifier.ask(&id(6, 1), waiting(6, &body), true, Some(line), &mut recorder));
    assert!(recorder.posted.is_empty(), "nothing went to the system");
    assert_eq!(notifier.last_banner_name(), Some("cursio::6#1"));
    assert_eq!(notifier.last_banner_offer(), Some((vec!["Allow", "Deny", "Open"], Some(line))));
    // The name is kept when the banner is taken away: the script presses it late on purpose, and a late press is refused.
    notifier.withdraw_ask(&id(6, 1), &mut recorder);
    assert_eq!(notifier.last_banner_name(), Some("cursio::6#1"));
    assert_eq!(notifier.respond("cursio::6#1", Some("allow")), None);
    // An ask that has the way to the pane only offers that; with the switch off it offers nothing, and says so.
    assert!(notifier.ask(&id(7, 1), waiting(7, "Question: Which mode?"), true, None, &mut recorder));
    assert_eq!(notifier.last_banner_offer(), Some((vec!["Open"], None)));
    notifier.set_buttons(false);
    assert!(notifier.ask(&id(8, 1), waiting(8, &body), true, Some(line), &mut recorder));
    assert_eq!(notifier.last_banner_offer(), Some((Vec::new(), None)));
    assert_eq!(notifier.last_banner_name(), Some("cursio::8#1"));
}
