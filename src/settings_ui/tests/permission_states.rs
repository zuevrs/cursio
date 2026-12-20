//! What macOS can say of each leave that Cursio asks it for, and what the page makes of it (b2608), without a window: the microphone and the speech recognition are two leaves, a leave that a
//! profile keeps off has its own word, a leave that this window saw allowed and finds off was switched off, and a copy of Cursio that macOS does not let ask has nothing to ask for. macOS is never
//! asked: `Standings` is made by hand.

use crate::screen::Access;
use crate::settings_ui::permissions_page::{Permission, Standing, Standings, button_of};
use crate::settings_ui::screen_behind::Behind;
use crate::speech::{self, Grant};
use crate::widgets::Kind;

fn voice(microphone: Grant, speech: Grant) -> speech::Standing {
    speech::Standing { microphone, speech, can_ask: true }
}

/// A look at the Mac, as the page makes it: what is allowed in it is kept.
fn looked(screen: Access, voice: speech::Standing, banners: Option<isize>) -> Standings {
    let mut look = Standings { screen, behind: Behind::Looking, voice, banners, was: Vec::new() };
    look.remember();
    look
}

#[test]
fn the_microphone_and_the_recognizer_are_two_leaves_and_each_stands_as_its_own_grant_says() {
    for (grant, want) in [
        (Grant::Given, Standing::Allowed),
        (Grant::NotAsked, Standing::NotAsked),
        (Grant::Refused, Standing::NotAllowed),
        (Grant::Restricted, Standing::Restricted),
    ] {
        let microphone = looked(Access::ALL, voice(grant, Grant::Given), Some(2));
        assert_eq!((microphone.of(Permission::Microphone), microphone.of(Permission::SpeechRecognition)), (want, Standing::Allowed), "{grant:?} of the microphone");
        let recognizer = looked(Access::ALL, voice(Grant::Given, grant), Some(2));
        assert_eq!((recognizer.of(Permission::Microphone), recognizer.of(Permission::SpeechRecognition)), (Standing::Allowed, want), "{grant:?} of the recognizer");
    }
}

#[test]
fn where_macos_lets_only_an_app_ask_a_copy_that_is_none_has_nothing_to_ask_for_but_the_screen_and_the_mouse_are_what_they_are() {
    let loose = looked(
        Access { recording: true, accessibility: false },
        speech::Standing { can_ask: false, ..voice(Grant::NotAsked, Grant::NotAsked) },
        Some(2),
    );
    for which in [Permission::Microphone, Permission::SpeechRecognition, Permission::Notifications] {
        assert_eq!(loose.of(which), Standing::Unsupported, "{which:?}");
        assert_eq!(button_of(which, loose.of(which)), None, "{which:?}: there is nothing in a pane to switch");
    }
    assert_eq!((loose.of(Permission::ScreenRecording), loose.of(Permission::Accessibility)), (Standing::Allowed, Standing::NotAllowed), "any program may ask for these two");
}

#[test]
fn a_leave_that_was_seen_allowed_and_is_off_at_the_next_look_was_switched_off_and_one_that_never_was_allowed_was_not() {
    let first = looked(Access::ALL, voice(Grant::Given, Grant::Refused), Some(2));
    let then = looked(Access { recording: false, accessibility: true }, voice(Grant::Refused, Grant::Refused), Some(1)).after(&first);
    assert_eq!(then.of(Permission::ScreenRecording), Standing::Revoked, "it was allowed and the screen is off now");
    assert_eq!(then.of(Permission::Accessibility), Standing::Allowed);
    assert_eq!(then.of(Permission::Microphone), Standing::Revoked);
    assert_eq!(then.of(Permission::SpeechRecognition), Standing::NotAllowed, "it was never allowed in this window: a refusal, not a leave that was switched off");
    assert_eq!(then.of(Permission::Notifications), Standing::Revoked);
    // It is on again, and then off again: the window still knows that it was on.
    let on = looked(Access::ALL, voice(Grant::Given, Grant::Given), Some(2)).after(&then);
    assert!(Permission::ALL.iter().all(|which| on.of(*which) == Standing::Allowed), "{on:?}");
    let off = looked(Access::default(), voice(Grant::Refused, Grant::Refused), Some(1)).after(&on);
    assert!(Permission::ALL.iter().all(|which| off.of(*which) == Standing::Revoked), "{off:?}");
}

#[test]
fn a_profile_that_keeps_a_leave_off_is_never_called_a_leave_that_was_switched_off() {
    let first = looked(Access::ALL, voice(Grant::Given, Grant::Given), Some(2));
    let then = looked(Access::ALL, voice(Grant::Restricted, Grant::Given), Some(2)).after(&first);
    assert_eq!(then.of(Permission::Microphone), Standing::Restricted, "nothing in System Settings changes it, and the page does not say that something was switched off");
}

#[test]
fn what_each_standing_has_for_a_button_and_where_the_system_would_not_say_the_button_only_looks() {
    for which in [Permission::Microphone, Permission::SpeechRecognition] {
        assert_eq!(button_of(which, Standing::NotAsked), Some(("Allow\u{2026}", Kind::Secondary)), "{which:?}: the system's own question");
    }
    for which in Permission::ALL {
        assert_eq!(button_of(which, Standing::Unsupported), None, "{which:?}");
        assert_eq!(button_of(which, Standing::Restricted).map(|(_, kind)| kind), Some(Kind::Quiet), "{which:?}: a profile decides, so the pane is only for looking");
        assert_eq!(button_of(which, Standing::Revoked).map(|(_, kind)| kind), Some(Kind::Secondary), "{which:?}: it is switched on again in the pane");
    }
}

#[test]
fn every_standing_has_a_word_to_read_and_a_word_for_a_script_of_its_own() {
    let all = [
        Standing::Allowed,
        Standing::NotAllowed,
        Standing::NotAsked,
        Standing::Unknown,
        Standing::Restricted,
        Standing::Revoked,
        Standing::Unsupported,
        Standing::Reopen,
    ];
    let (mut shown, mut words): (Vec<&str>, Vec<&str>) = (all.iter().map(|standing| standing.shown()).collect(), all.iter().map(|standing| standing.word()).collect());
    for word in &words {
        assert!(!word.is_empty() && !word.contains(' '), "{word:?} is one word that no language changes");
    }
    shown.sort_unstable();
    shown.dedup();
    words.sort_unstable();
    words.dedup();
    assert_eq!((shown.len(), words.len()), (all.len(), all.len()), "no two standings say the same");
}
