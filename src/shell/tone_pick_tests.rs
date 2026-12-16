//! The tone of each state in the window (b3507). What the window asks the notifier to play for a state is the tone that the file picked for it (`notifications.done_tone` and the three like it), the
//! one that the state always had where the file says none; and a press on Play of Settings, Notifications, which comes to the window as a `SettingsEvent::PlayTone`, plays that tone at once and is
//! no tone that a state asked for. The notifier of a test plays no sound: it keeps the record of the tone that it handed to its player.

use super::*;
use crate::config::grid;
use crate::config::{Config, SoundTone, SoundVolume, State};
use crate::notify::{Kind, Note};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;

/// The window's shell over a workspace that starts nothing, with this config.
fn opened(cx: &mut TestAppContext, config: Config) -> (crate::probe::WindowGuard, Entity<Shell>) {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (_handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    (guard, shell)
}

fn note(kind: Kind) -> Note {
    Note { machine: None, pane: 1, kind, title: "Claude Code".to_string(), body: "all the tests pass".to_string(), anchor: None }
}

#[gpui_kit::test]
fn a_state_is_toned_with_the_tone_that_the_file_picked_for_it_and_a_press_on_play_plays_the_one_it_is_given(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.done_tone = SoundTone::Chime;
    config.notifications.needs_tone = SoundTone::Knock;
    config.notifications.sound_volume = SoundVolume::Loud;
    let (_guard, shell) = opened(cx, config);
    let played = |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.notifier.played());
    assert_eq!(played(cx), (None, 0), "nothing has been played");
    // The four are played in the order in which each wants the person more than the one before it, which is the order that the gaps of the tones let through at once.
    for (state, kind, tone) in [
        (grid::State::Working, Kind::Working, SoundTone::Tick),
        (grid::State::Done, Kind::Finished, SoundTone::Chime),
        (grid::State::Error, Kind::Failed, SoundTone::Fall),
        (grid::State::Needs, Kind::Waiting, SoundTone::Knock),
    ] {
        assert!(shell.update(cx, |shell, _| shell.play_tone(state, &note(kind))), "{state:?} is played");
        assert_eq!(played(cx), (Some(tone), 0), "{state:?} has the tone that the file gave it, and the one it always had where the file says none");
    }
    // A press on Play: the tone it is given, at once, and the record of the states that asked is as it was.
    let toned = shell.read_with(cx, |shell, _| shell.notifier.tones());
    assert_eq!(toned, (4, Some(grid::State::Needs)));
    shell.update(cx, |shell, _| shell.preview_tone(SoundTone::Drop));
    assert_eq!(played(cx), (Some(SoundTone::Drop), 1));
    assert_eq!(shell.read_with(cx, |shell, _| shell.notifier.tones()), toned, "a press on Play is no tone that a state asked for");
}
