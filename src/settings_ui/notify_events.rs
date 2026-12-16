//! What the events card of the Notifications page says of each way an event is told, and what its Play button does. This file holds the rules and no drawing (`notify_grid.rs` draws),
//! so that a test can put every case in a function: a way that is switched on and still says nothing, because the switch over the card is off or a Focus of the Mac is on, and the
//! press on Play, which plays one tone and only when nothing keeps it quiet.
//!
//! The rules are the notifier's own, said once more for a person to read (`config::grid::fires_in` is the one the program asks): a banner needs Banners, the number on the Dock needs
//! Dock badge, and a tone is kept quiet while a Focus is on when `Mute in Focus` says so. Nothing is asked of the system to know it: the Focus is read without the question that
//! the first tone of a run asks (`System::focus`), and where the Mac does not say, nothing is claimed.

use crate::config::grid::{State, Way};
use crate::notify::tone::LONGEST_MS;
use std::time::{Duration, Instant};

/// Why a way of being told says nothing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// `Banners` over the card is off: no banner of any event is shown.
    BannersOff,
    /// `Dock badge` over the card is off: no number on the Dock counts.
    BadgeOff,
    /// The Sound of this event is off: no tone is played for it.
    SoundOff,
    /// `Mute in Focus` is on and a Focus of the Mac is on now: the tone is kept quiet.
    FocusOn,
}

impl Why {
    /// What is said of it, in the window's language.
    pub(super) fn words(self) -> &'static str {
        match self {
            Why::BannersOff => tr!("Banners are off"),
            Why::BadgeOff => tr!("Dock badge is off"),
            Why::SoundOff => tr!("Sound is off for this event"),
            Why::FocusOn => tr!("Muted while Focus is on"),
        }
    }

    /// The same as one word with no blank in it, for the dump that scripts read: never translated.
    pub(super) const fn word(self) -> &'static str {
        match self {
            Why::BannersOff => "banners-off",
            Why::BadgeOff => "badge-off",
            Why::SoundOff => "sound-off",
            Why::FocusOn => "focus-on",
        }
    }
}

/// What the switches over the events card say, and what the Mac says of a Focus: the facts every way is asked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Masters {
    /// `Banners` (`notifications.enabled`), as the page shows it.
    pub(super) banners: bool,
    /// `Dock badge` (`dock_badge`).
    pub(super) badge: bool,
    /// `Mute in Focus` (`notifications.focus_mute`).
    pub(super) focus_mutes: bool,
    /// Whether a Focus is on now, as the Mac says it to a program that was allowed to ask; none where it does not say.
    pub(super) focus_on: Option<bool>,
}

impl Masters {
    /// Whether a Focus keeps the tones quiet now: the switch says so and the Mac says a Focus is on. A Focus that is not known keeps nothing quiet here.
    pub(super) fn focus_holds(self) -> bool {
        self.focus_mutes && self.focus_on == Some(true)
    }
}

/// How one way of one event stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    /// The cell is off: it says nothing, because the person said so.
    Off,
    /// The cell is on and nothing keeps it quiet.
    Speaks,
    /// The cell is on and it says nothing now, for this reason: what the person asked for is held back by a switch over the card.
    Held(Why),
}

/// How the way `way` of an event stands, its cell being `cell`.
pub(super) fn standing(way: Way, cell: bool, masters: Masters) -> Standing {
    if !cell {
        return Standing::Off;
    }
    match way {
        Way::Banner if !masters.banners => Standing::Held(Why::BannersOff),
        Way::Badge if !masters.badge => Standing::Held(Why::BadgeOff),
        Way::Sound if masters.focus_holds() => Standing::Held(Why::FocusOn),
        Way::Mark | Way::Banner | Way::Badge | Way::Sound => Standing::Speaks,
    }
}

/// What keeps the tone of an event quiet now, where something does: its own Sound switch is off, or a Focus is on and `Mute in Focus` says it holds the tones. None where the tone would be heard.
/// The first reason that is true is the one told: a tone that is off is not made quiet by a Focus as well.
pub(super) fn sound_mute(cell: bool, masters: Masters) -> Option<Why> {
    if !cell {
        Some(Why::SoundOff)
    } else if masters.focus_holds() {
        Some(Why::FocusOn)
    } else {
        None
    }
}

/// The reasons of an event's held ways, in the order of the ways, one for each way that is on and says nothing: what the line under the name of the event tells. A way that is off has none
/// (nobody asked it to speak), and neither has one whose switch over the card is on.
pub(super) fn held(cells: [(Way, bool); 4], masters: Masters) -> Vec<Why> {
    let mut reasons = Vec::new();
    for (way, cell) in cells {
        if let Standing::Held(why) = standing(way, cell, masters)
            && !reasons.contains(&why)
        {
            reasons.push(why);
        }
    }
    reasons
}

/// One line under the name of an event: why a way of it says nothing now, and whether it is also the answer to a press on Play (told in the colour of a warning) and not only how the event stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) why: Why,
    pub(super) pressed: bool,
}

/// The lines under the name of an event: the reasons of its held ways (`held`) and, where Play was pressed and the tone is still quiet, the reason of that, put on the line that says it
/// already where there is one and else as a line of its own. The answer to a press that has been dealt with (the tone was switched on since) is no more told.
pub(super) fn lines(cells: [(Way, bool); 4], masters: Masters, pressed: bool) -> Vec<Line> {
    let mut lines: Vec<Line> = held(cells, masters).into_iter().map(|why| Line { why, pressed: false }).collect();
    let sound = cells.iter().any(|(way, cell)| *way == Way::Sound && *cell);
    if pressed && let Some(why) = sound_mute(sound, masters) {
        match lines.iter_mut().find(|line| line.why == why) {
            Some(line) => line.pressed = true,
            None => lines.push(Line { why, pressed: true }),
        }
    }
    lines
}

/// What the events card keeps while the page is open.
#[derive(Default)]
pub(super) struct Live {
    /// What the Mac said of a Focus when the page last looked (`System::focus`), none where it does not say.
    pub(super) focus: Option<bool>,
    /// When the tone that this page played last is over.
    pub(super) hold: Hold,
    /// The event whose Play was pressed while its tone was quiet: its line says why until the reason is gone or the page is looked at again.
    pub(super) told: Option<State>,
}

/// How long the page holds a press on Play back after a tone began: the longest tone is `LONGEST_MS`, and a little more, so that the tail of one is over when the next begins. A second press
/// inside it is let go of, which is what keeps two tones from sounding over one another when a button is pressed twice.
pub(super) const TONE_HOLD: Duration = Duration::from_millis(LONGEST_MS as u64 + 60);

/// What a press on Play does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    /// The tone is played, once.
    Plays,
    /// Nothing is played, and this is why: the press says it.
    Muted(Why),
    /// A tone of this page is still sounding: the press is let go of and says nothing.
    Sounding,
}

/// When the tone of this page that was played last is over. The page has one of these, for the buttons that play a tone and for the test notification, which plays one: its tones never sound
/// over one another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Hold {
    until: Option<Instant>,
}

impl Hold {
    /// What a press on Play at `now` does, `mute` being what keeps the event's tone quiet (`sound_mute`). A tone that plays holds the next press back for `TONE_HOLD`; a press that is muted
    /// or let go of holds nothing back, so a tone that is switched on at once is heard on the next press.
    pub(super) fn press(&mut self, now: Instant, mute: Option<Why>) -> Press {
        if let Some(why) = mute {
            return Press::Muted(why);
        }
        if self.until.is_some_and(|until| now < until) {
            return Press::Sounding;
        }
        self.until = Some(now + TONE_HOLD);
        Press::Plays
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::grid::WAYS;

    const OPEN: Masters = Masters { banners: true, badge: true, focus_mutes: true, focus_on: Some(false) };

    fn cells(on: bool) -> [(Way, bool); 4] {
        WAYS.map(|way| (way, on))
    }

    #[test]
    fn a_way_that_is_off_is_off_whatever_the_switches_over_the_card_say() {
        let shut = Masters { banners: false, badge: false, focus_mutes: true, focus_on: Some(true) };
        for way in WAYS {
            assert_eq!(standing(way, false, OPEN), Standing::Off, "{way:?}");
            assert_eq!(standing(way, false, shut), Standing::Off, "{way:?}: nothing was asked of it, so nothing holds it back");
        }
    }

    #[test]
    fn a_way_that_is_on_speaks_unless_a_switch_over_the_card_holds_it_back() {
        for way in WAYS {
            assert_eq!(standing(way, true, OPEN), Standing::Speaks, "{way:?}");
        }
        let banners_off = Masters { banners: false, ..OPEN };
        assert_eq!(standing(Way::Banner, true, banners_off), Standing::Held(Why::BannersOff));
        assert_eq!(standing(Way::Badge, true, banners_off), Standing::Speaks, "the number on the Dock has its own master");
        let badge_off = Masters { badge: false, ..OPEN };
        assert_eq!(standing(Way::Badge, true, badge_off), Standing::Held(Why::BadgeOff));
        assert_eq!(standing(Way::Banner, true, badge_off), Standing::Speaks);
        assert_eq!(standing(Way::Mark, true, Masters { banners: false, badge: false, ..OPEN }), Standing::Speaks, "the dot on a tab has no master");
    }

    #[test]
    fn a_focus_holds_the_tone_only_when_the_switch_says_so_and_the_mac_says_a_focus_is_on() {
        let on = Masters { focus_on: Some(true), ..OPEN };
        assert_eq!(standing(Way::Sound, true, on), Standing::Held(Why::FocusOn));
        assert_eq!(standing(Way::Banner, true, on), Standing::Speaks, "a Focus holds the tones of this page and the banners are the system's");
        assert_eq!(standing(Way::Sound, true, Masters { focus_mutes: false, ..on }), Standing::Speaks, "the switch is off: the tone plays in a Focus");
        assert_eq!(standing(Way::Sound, true, Masters { focus_on: None, ..on }), Standing::Speaks, "a Focus that the Mac did not say is not claimed");
        assert_eq!(standing(Way::Sound, true, Masters { focus_on: Some(false), ..on }), Standing::Speaks);
    }

    #[test]
    fn the_tone_of_an_event_is_quiet_for_its_own_switch_first_and_then_for_a_focus() {
        assert_eq!(sound_mute(true, OPEN), None);
        assert_eq!(sound_mute(false, OPEN), Some(Why::SoundOff));
        let focus = Masters { focus_on: Some(true), ..OPEN };
        assert_eq!(sound_mute(true, focus), Some(Why::FocusOn));
        assert_eq!(sound_mute(false, focus), Some(Why::SoundOff), "a tone that is off is told as off, and not as a Focus's");
    }

    #[test]
    fn the_line_under_an_event_names_each_held_way_once_in_the_order_of_the_ways() {
        assert!(held(cells(true), OPEN).is_empty(), "nothing is held back while the switches over the card are on");
        assert!(held(cells(false), Masters { banners: false, badge: false, ..OPEN }).is_empty(), "ways that are off hold nothing");
        let all = Masters { banners: false, badge: false, focus_mutes: true, focus_on: Some(true) };
        assert_eq!(held(cells(true), all), [Why::BannersOff, Why::BadgeOff, Why::FocusOn]);
        let only_banner = cells(false).map(|(way, _)| (way, way == Way::Banner));
        assert_eq!(held(only_banner, all), [Why::BannersOff]);
    }

    #[test]
    fn a_press_plays_one_tone_and_a_second_inside_the_hold_is_let_go_of() {
        let mut hold = Hold::default();
        let start = Instant::now();
        assert_eq!(hold.press(start, None), Press::Plays);
        assert_eq!(hold.press(start + TONE_HOLD / 2, None), Press::Sounding, "the first is still sounding");
        assert_eq!(hold.press(start + TONE_HOLD - Duration::from_millis(1), None), Press::Sounding);
        assert_eq!(hold.press(start + TONE_HOLD, None), Press::Plays, "when it is over the next is played");
        assert_eq!(hold.press(start + TONE_HOLD + Duration::from_millis(5), None), Press::Sounding, "and holds the one after it back in its turn");
    }

    #[test]
    fn a_press_that_is_muted_plays_nothing_and_holds_nothing_back() {
        let mut hold = Hold::default();
        let start = Instant::now();
        assert_eq!(hold.press(start, Some(Why::SoundOff)), Press::Muted(Why::SoundOff));
        assert_eq!(hold.press(start, Some(Why::FocusOn)), Press::Muted(Why::FocusOn));
        assert_eq!(hold.press(start, None), Press::Plays, "the tone that was switched on a moment later is heard at once");
        assert_eq!(hold.press(start, Some(Why::FocusOn)), Press::Muted(Why::FocusOn), "a mute is told even while a tone sounds: it is the answer that matters");
    }

    #[test]
    fn the_hold_is_longer_than_the_longest_tone() {
        assert!(TONE_HOLD > Duration::from_millis(u64::from(LONGEST_MS)), "the tail of a tone is over before the next begins");
    }

    #[test]
    fn a_press_that_was_muted_is_told_on_the_line_of_its_reason_or_on_a_line_of_its_own() {
        let focus = Masters { focus_on: Some(true), ..OPEN };
        // The Focus is a line of the event already: the answer is that line, told as an answer.
        assert_eq!(lines(cells(true), focus, true), [Line { why: Why::FocusOn, pressed: true }]);
        assert_eq!(lines(cells(true), focus, false), [Line { why: Why::FocusOn, pressed: false }]);
        // The Sound of the event is off and nothing holds it: the answer is a line of its own, and without a press there is none, for a switch that is off needs no line to say it is.
        let no_sound = cells(true).map(|(way, cell)| (way, cell && way != Way::Sound));
        assert_eq!(lines(no_sound, OPEN, true), [Line { why: Why::SoundOff, pressed: true }]);
        assert!(lines(no_sound, OPEN, false).is_empty());
        // The reason is gone (the Sound was switched on since): the answer goes with it.
        assert!(lines(cells(true), OPEN, true).is_empty());
        // The held ways keep their lines in the order of the ways, with the answer told on its own.
        let shut = Masters { banners: false, focus_on: Some(true), ..OPEN };
        assert_eq!(
            lines(no_sound, shut, true),
            [Line { why: Why::BannersOff, pressed: false }, Line { why: Why::SoundOff, pressed: true }]
        );
    }

    #[test]
    fn every_reason_has_words_and_a_word_for_the_dump() {
        for why in [Why::BannersOff, Why::BadgeOff, Why::SoundOff, Why::FocusOn] {
            assert!(!why.words().is_empty() && !why.word().contains(' '), "{why:?}");
        }
    }
}
