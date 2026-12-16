//! The banner that a program asked for with `cursio notify` (`Kind::Told`, `build109`, t5). The session server already counted it (five a minute for
//! a pane) and told the command that it was shown, so the one-second gap that spaces the other kinds of a pane must not drop it here: a command
//! that was told "shown" and a banner that never came is the silent success the verb is not to have. The other kinds are spaced as they were.
//! Nothing here touches the system: a recorder takes the place of it (`Poster`).

use super::*;

/// What the system would have been told, in order.
#[derive(Default)]
struct Recorder {
    posted: Vec<SystemNotification>,
}

impl Poster for Recorder {
    fn post(&mut self, notification: SystemNotification) {
        self.posted.push(notification);
    }

    fn dismiss(&mut self, _: &str) {}
}

fn note(kind: Kind, pane: u32, body: &str) -> Note {
    Note { machine: None, pane, kind, title: "api".to_string(), body: body.to_string(), anchor: None }
}

#[test]
fn a_told_banner_is_not_dropped_by_the_gap_that_spaces_the_other_kinds_of_a_pane() {
    let mut recorder = Recorder::default();
    let mut notifier = Notifier::new(true);
    assert!(notifier.deliver(note(Kind::Told, 3, "one"), &mut recorder));
    assert!(notifier.deliver(note(Kind::Told, 3, "two"), &mut recorder), "a banner that the command was told of is not dropped without a word");
    assert_eq!(recorder.posted.iter().map(|posted| posted.body.to_string()).collect::<Vec<_>>(), ["one", "two"]);

    // Every other kind of the same pane is spaced as it was: the second of two within the gap is dropped.
    for kind in [Kind::Message, Kind::Bell, Kind::Finished, Kind::Waiting, Kind::Failed] {
        let mut recorder = Recorder::default();
        let mut notifier = Notifier::new(true);
        assert!(notifier.deliver(note(kind, 3, "one"), &mut recorder), "{kind:?}");
        assert!(!notifier.deliver(note(kind, 3, "two"), &mut recorder), "{kind:?} is held back by the gap");
        assert_eq!(recorder.posted.len(), 1, "{kind:?}");
    }
}

#[test]
fn a_told_banner_has_its_own_word_in_the_log_and_no_buttons_and_never_bounces_the_dock() {
    assert_eq!(Kind::Told.word(), "told");
    assert_eq!(Actions::for_note(Kind::Told, None, true), Actions::default(), "it is words and nothing to press");
    assert!(!Notifier::new(true).bounce_if_needed(Kind::Told), "a word from a script is no emergency");
}

#[test]
fn a_told_banner_of_no_pane_and_one_of_a_pane_are_each_told_under_their_own_name() {
    let mut recorder = Recorder::default();
    let mut notifier = Notifier::new(true);
    assert!(notifier.deliver(note(Kind::Told, 0, "from a script"), &mut recorder));
    assert!(notifier.deliver(note(Kind::Told, 5, "from a pane"), &mut recorder));
    let names: Vec<String> = recorder.posted.iter().map(|posted| posted.tag.to_string()).collect();
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1], "two banners are two names: the system shows both");
    assert_eq!(untag(&names[1]), Some((None, 5)), "a click on the one of a pane goes to that pane");
}
