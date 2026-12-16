//! A banner that carries the picture of the agent it is about (b3508): the caller says whose tile the next banner of a pane wears (`Notifier::dress`), and the notifier hands it to the poster with the dot of the banner's kind. Nothing here touches the
//! system: a recorder takes the place of it (`Poster`), and what the system does with the picture is seen only in a real window.

use super::*;
use crate::mark::Status;
use crate::theme::{Appearance, Theme};
use crate::widgets::{Face, Tint};

/// What the system would have been told, in order: the banners told plain, and the ones told with a picture.
#[derive(Default)]
struct Recorder {
    plain: Vec<SystemNotification>,
    pictured: Vec<(SystemNotification, picture::Look, Option<Status>)>,
}

impl Poster for Recorder {
    fn post(&mut self, notification: SystemNotification) {
        self.plain.push(notification);
    }

    fn post_pictured(&mut self, notification: SystemNotification, look: &picture::Look, dot: Option<Status>) {
        self.pictured.push((notification, look.clone(), dot));
    }

    fn dismiss(&mut self, _: &str) {}
}

fn look() -> picture::Look {
    picture::Look { face: Face::Logo(crate::vendors::VendorId::Claude.spec().logo), tint: Tint::from(0xd97757), theme: Theme::new(Appearance::Dark) }
}

fn note(kind: Kind, pane: u32) -> Note {
    Note { machine: None, pane, kind, title: "Claude \u{b7} api".to_string(), body: "words".to_string(), anchor: None }
}

#[test]
fn a_banner_that_was_dressed_is_told_with_the_picture_and_the_dot_of_its_kind() {
    for (kind, dot) in [(Kind::Failed, Some(Status::Failed)), (Kind::Finished, Some(Status::Unseen)), (Kind::Working, Some(Status::Working)), (Kind::Bell, None), (Kind::Message, None), (Kind::Told, None)] {
        let (mut recorder, mut notifier) = (Recorder::default(), Notifier::new(true));
        let note = note(kind, 3);
        notifier.dress(note.tag(), Some(look()));
        assert!(notifier.deliver(note, &mut recorder), "{kind:?}");
        assert!(recorder.plain.is_empty(), "{kind:?} is told with its picture and not twice");
        let [(told, with, said)] = &recorder.pictured[..] else { panic!("{kind:?}: one banner with a picture") };
        assert_eq!((told.title.to_string(), told.body.to_string()), ("Claude \u{b7} api".to_string(), "words".to_string()), "{kind:?}: the words are the banner's own");
        assert_eq!(untag(&told.tag), Some((None, 3)), "{kind:?}: the name is the pane's, so that a press brings the pane back");
        assert_eq!((with, *said), (&look(), dot), "{kind:?}");
    }
}

#[test]
fn a_banner_that_was_not_dressed_is_told_plain_as_every_banner_was() {
    let (mut recorder, mut notifier) = (Recorder::default(), Notifier::new(true));
    assert!(notifier.deliver(note(Kind::Failed, 3), &mut recorder));
    assert_eq!((recorder.plain.len(), recorder.pictured.len()), (1, 0));
    // Saying that a pane has no picture takes back one that was said before.
    let (mut recorder, mut notifier) = (Recorder::default(), Notifier::new(true));
    notifier.dress(tag(None, 4), Some(look()));
    notifier.dress(tag(None, 4), None);
    assert!(notifier.deliver(note(Kind::Failed, 4), &mut recorder));
    assert_eq!((recorder.plain.len(), recorder.pictured.len()), (1, 0));
}

#[test]
fn a_picture_is_for_the_one_banner_it_was_said_for() {
    let (mut recorder, mut notifier) = (Recorder::default(), Notifier::new(true));
    // Said for pane 3, and a banner of pane 4 comes: it is not dressed in pane 3's tile, and the look is not kept for the next banner of pane 3 either.
    notifier.dress(tag(None, 3), Some(look()));
    assert!(notifier.deliver(note(Kind::Told, 4), &mut recorder));
    assert!(notifier.deliver(note(Kind::Told, 3), &mut recorder));
    assert_eq!((recorder.plain.len(), recorder.pictured.len()), (2, 0));
    // Said and used: the next banner of the same pane is plain until it is said again.
    notifier.dress(tag(None, 3), Some(look()));
    assert!(notifier.deliver(note(Kind::Told, 3), &mut recorder));
    assert!(notifier.deliver(note(Kind::Told, 3), &mut recorder));
    assert_eq!((recorder.plain.len(), recorder.pictured.len()), (3, 1));
}

#[test]
fn a_picture_that_a_held_back_banner_did_not_use_is_not_kept_for_a_later_one() {
    let (mut recorder, mut notifier) = (Recorder::default(), Notifier::new(true));
    assert!(notifier.deliver(note(Kind::Failed, 3), &mut recorder));
    notifier.dress(tag(None, 3), Some(look()));
    assert!(!notifier.deliver(note(Kind::Failed, 3), &mut recorder), "the second within the gap is dropped, and with it the picture");
    assert!(notifier.deliver(note(Kind::Told, 3), &mut recorder));
    assert_eq!((recorder.plain.len(), recorder.pictured.len()), (2, 0));
}

#[test]
fn an_ask_is_told_with_the_picture_and_the_dot_of_waiting_and_so_is_a_limit_that_has_reset() {
    let (mut recorder, mut notifier) = (Recorder::default(), Notifier::new(true));
    let asked = note(Kind::Waiting, 5);
    notifier.dress(asked.tag(), Some(look()));
    assert!(notifier.ask("ask-1", asked, true, None, &mut recorder));
    let [(told, _, dot)] = &recorder.pictured[..] else { panic!("one banner with a picture") };
    assert_eq!((told.tag.to_string(), *dot), ("cursio:ask-1".to_string(), Some(Status::Needs)), "it is under the ask's own name, and the dot is the one of an ask");

    let (mut recorder, mut notifier) = (Recorder::default(), Notifier::new(true));
    let reset = note(Kind::Reset, 6);
    notifier.dress(reset.tag(), Some(look()));
    assert!(notifier.limit_reset(reset, "thread-1", 1, &mut recorder));
    let [(_, _, dot)] = &recorder.pictured[..] else { panic!("one banner with a picture") };
    assert_eq!(*dot, Some(Status::Limit));
}

#[test]
fn a_notifier_that_tells_no_system_keeps_the_record_of_the_picture_for_a_script_and_posts_nothing() {
    let (mut recorder, mut notifier) = (Recorder::default(), Notifier::new(false));
    assert_eq!(notifier.last_picture(), None);
    let asked = note(Kind::Waiting, 5);
    notifier.dress(asked.tag(), Some(look()));
    assert!(notifier.ask("ask-2", asked, true, None, &mut recorder));
    assert_eq!(notifier.last_picture(), Some((&look(), Some(Status::Needs))));
    assert_eq!((recorder.plain.len(), recorder.pictured.len()), (0, 0), "a script has no banner of the system");
    assert!(notifier.deliver(note(Kind::Told, 7), &mut recorder));
    assert_eq!(notifier.last_picture(), None, "a banner with no picture says so, so the record is of the last banner and not of an older one");
}
