//! `Send a test` of the Notifications page (`Notifier::test`): one notification of Cursio's own that is told whatever the gaps say, as a banner where banners are on and as the
//! tone of Done at the volume that is set, and that a Focus keeps quiet as it keeps any tone. A recorder stands where the system would be, and a fake player and a fake answer about
//! the Focus where the Mac's would be: nothing here touches the system.

use super::*;
use crate::config::{SoundTone, SoundVolume};
use std::cell::{Cell, RefCell};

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

thread_local! {
    /// Whether a Focus is on for this test (each test has a thread of its own), and the tones the player was asked for, with the volume of each.
    static FOCUS: Cell<bool> = const { Cell::new(false) };
    static HEARD: RefCell<Vec<(SoundTone, SoundVolume)>> = const { RefCell::new(Vec::new()) };
}

fn hear(tone: SoundTone, volume: SoundVolume) {
    HEARD.with(|heard| heard.borrow_mut().push((tone, volume)));
}

fn heard() -> Vec<(SoundTone, SoundVolume)> {
    HEARD.with(|heard| heard.borrow().clone())
}

fn focus_now() -> bool {
    FOCUS.with(Cell::get)
}

fn notifier() -> Notifier {
    let mut notifier = Notifier::new(true);
    notifier.tone_seam = hear;
    notifier.focus_seam = focus_now;
    notifier
}

#[test]
fn a_test_is_a_banner_and_a_tone_and_a_second_press_is_a_second_one() {
    let (mut recorder, mut notifier) = (Recorder::default(), notifier());
    assert!(notifier.test(true, &mut recorder));
    assert_eq!(recorder.posted.len(), 1, "one banner");
    assert_eq!(heard(), [(SoundTone::Bell, SoundVolume::Normal)], "and the tone of Done");
    assert_eq!(notifier.count(), 1);
    assert!(
        notifier.last().is_some_and(|note| note.kind == Kind::Told && !note.title.is_empty() && !note.body.is_empty()),
        "it says something, and is a banner of no pane's"
    );
    // The gaps that space what a pane says do not hold a test back: the person pressed again to see it again.
    assert!(notifier.test(true, &mut recorder));
    assert_eq!(recorder.posted.len(), 2);
    assert_eq!(heard().len(), 2);
    assert_ne!(recorder.posted[0].tag.to_string(), recorder.posted[1].tag.to_string(), "two banners are two names: the system shows both");
}

#[test]
fn with_the_banners_off_only_the_tone_plays() {
    let (mut recorder, mut notifier) = (Recorder::default(), notifier());
    assert!(notifier.test(false, &mut recorder), "the tone was played");
    assert!(recorder.posted.is_empty(), "no banner");
    assert!(notifier.last().is_none(), "and nothing was told");
    assert_eq!(heard(), [(SoundTone::Bell, SoundVolume::Normal)]);
}

#[test]
fn the_tone_has_the_volume_that_was_told() {
    let (mut recorder, mut notifier) = (Recorder::default(), notifier());
    for volume in [SoundVolume::Quiet, SoundVolume::Loud, SoundVolume::Normal] {
        notifier.set_volume(volume);
        assert!(notifier.test(false, &mut recorder));
    }
    assert_eq!(heard().iter().map(|(_, volume)| *volume).collect::<Vec<_>>(), [SoundVolume::Quiet, SoundVolume::Loud, SoundVolume::Normal]);
}

#[test]
fn a_focus_keeps_the_tone_quiet_when_the_person_said_so_and_the_banner_is_the_systems_to_keep() {
    let (mut recorder, mut notifier) = (Recorder::default(), notifier());
    FOCUS.with(|focus| focus.set(true));
    assert!(notifier.test(true, &mut recorder), "the banner was told");
    assert_eq!(recorder.posted.len(), 1);
    assert!(heard().is_empty(), "the tone was not played in a Focus");
    assert_eq!((notifier.tones().0, notifier.muted()), (0, 1), "and it is counted as kept quiet, not as played");
    assert!(!notifier.test(false, &mut recorder), "banners off and a Focus on: nothing was told or played");
    // Where the person said a Focus is to be played through, the tone is played.
    notifier.set_focus_mute(false);
    assert!(notifier.test(false, &mut recorder));
    assert_eq!(heard(), [(SoundTone::Bell, SoundVolume::Normal)]);
}
