//! What waits for the pointer or the keyboard instead of standing at rest, in ONE list (`WAITING`) that the drawing and its tests read alike. A control that is away at rest is brought
//! by the pointer anywhere on its whole row or by the keyboard in its area (`brought`), it comes and goes by the 120 ms fade of the list's own head (`reveal`), and a person who works with the
//! keys reaches it by a chord or a row of the palette (`Reach`). A control is added here when it is drawn away at rest, with the way to it: the test of this file fails for one that has none,
//! so nothing that is only found with a mouse can hide.

use super::*;
use crate::sidebar::reveal::Glide;

/// How a person who works with the keys does what a control that waits does. Only the test that walks the list reads it, so it is built for tests alone.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// A row of the keymap (`keymap::table::ROWS`) that has a chord.
    Key(&'static str),
    /// A command of the palette (`palette::Command::ALL`).
    Palette(Command),
}

/// A control that waits: its probe name (without the number of its row), and the way to what it does for a person who has no pointer.
#[derive(Clone, Copy, Debug)]
pub(super) struct Waits {
    pub(super) id: &'static str,
    #[cfg(test)]
    pub(super) reach: Reach,
}

/// Every control that is drawn away at rest by `reveal`. The heading of a project in the list has two, the arrow that folds the project and the plus that opens a tab in it, which come
/// with the pointer anywhere on the heading or the keyboard on a tab of the project; the head of the Files and Changes panel has the one that fills the window, which comes with the
/// pointer anywhere on the head or the keyboard on a stop of the head, and stays while the panel fills the window (it is the way back then).
pub(super) const WAITING: &[Waits] = &[
    Waits { id: "side-fold-chevron", #[cfg(test)] reach: Reach::Palette(Command::FoldProject) },
    Waits { id: "side-project-new", #[cfg(test)] reach: Reach::Key("new-tab") },
    Waits { id: "files-fill", #[cfg(test)] reach: Reach::Key("toggle-files-fill") },
];

/// Whether the control `id` waits: the drawing asks, so a control that is left out of `WAITING` is drawn at rest, and one that is in it has the way to it that the test looks for.
pub(super) fn waits(id: &str) -> bool {
    WAITING.iter().any(|waiting| waiting.id == id)
}

/// Whether what waits is brought: the pointer is on its row, or the keyboard is in its area, or it is held (a menu of it is open; the panel it is on fills the window). The keyboard
/// brings exactly what the pointer brings, so that a person with no pointer sees what a person with one sees.
pub(super) fn brought(pointer: bool, keyboard: bool, held: bool) -> bool {
    pointer || keyboard || held
}

/// Where a fade stands: the end it goes to (0 is away, 1 is all in) and the glide that is on its way to it, none once it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fade {
    goal: f32,
    glide: Option<Glide>,
}

/// The fade at `now`, asked for `target`: a new target begins a glide from where the fade is now, so that turning round on the way does not jump; the glide is dropped once its time is over.
/// Returns the fade to keep and how far in it is.
fn step(fade: Fade, target: f32, now: Instant) -> (Fade, f32) {
    let here = fade.glide.map_or(fade.goal, |glide| glide.at(now));
    let fade = if (fade.goal - target).abs() > f32::EPSILON { Fade { goal: target, glide: Some(Glide::new(here, target, now)) } } else { fade };
    let value = fade.glide.map_or(fade.goal, |glide| glide.at(now));
    let fade = if fade.glide.is_some_and(|glide| glide.over(now)) { Fade { goal: fade.goal, glide: None } } else { fade };
    (fade, value)
}

/// The stops of the Tab key in the head of the Files and Changes panel (`card_stop`): the two of the switch and the tools.
pub(super) const HEAD_STOPS: [&str; 7] = ["card-files", "card-changes", "files-search", "files-collapse", "files-fill", "files-more", "files-close"];

impl Workspace {
    /// Whether the keyboard is on a stop of the panel's head, which brings what waits there as the pointer on the head does. It asks the stops' own handles, which a frame can read
    /// (`Window::context_stack` cannot be read in one).
    pub(super) fn head_has_keys(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        HEAD_STOPS.iter().any(|stop| self.card_stop_handle(stop, cx).is_focused(window))
    }

    /// Whether the keyboard has picked a tab of the project at `root` in the list (`rail_pick`): its heading is brought as the pointer on it brings it. A key put the pick there (`last_input_was_keyboard`).
    pub(super) fn pick_is_in(&self, root: Option<&Path>, window: &Window, cx: &gpui_kit::App) -> bool {
        let Some(root) = root else { return false };
        if !window.last_input_was_keyboard() {
            return false;
        }
        let Some(pick) = self.rail_pick(window, cx) else { return false };
        self.tabs.iter().position(|tab| tab.id == pick).is_some_and(|ix| self.tab_root_at(ix).as_deref() == Some(root))
    }
}

/// How far in the control kept by `key` is, 0 to 1: it goes to all in when `wanted` and to away when not, over the time of the list's head (`sidebar::reveal::COME` and `GO`, Rex's 120 ms);
/// where motion is not wanted it is the end at once. It is asked for every frame the row is drawn in, with or without the pointer on it, and asks for the frames of its own glide.
pub(super) fn reveal(key: (&'static str, usize), wanted: bool, window: &mut Window, cx: &mut Context<Workspace>) -> f32 {
    let target = if wanted { 1.0 } else { 0.0 };
    if !widgets::moves() {
        return target;
    }
    let kept = window.use_keyed_state(key, cx, move |_, _| Fade { goal: target, glide: None });
    let (fade, value) = step(*kept.read(cx), target, widgets::now());
    if fade != *kept.read(cx) {
        kept.update(cx, |kept, _| *kept = fade);
    }
    if fade.glide.is_some() {
        window.request_animation_frame();
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_that_waits_has_a_chord_or_a_row_of_the_palette() {
        assert!(!WAITING.is_empty());
        for waiting in WAITING {
            match waiting.reach {
                Reach::Key(id) => {
                    let row = crate::keymap::table::row_of(id).unwrap_or_else(|| panic!("{}: no row of the keymap is called {id}", waiting.id));
                    assert!(!row.default_chords().is_empty(), "{}: the row {id} has no chord", waiting.id);
                }
                Reach::Palette(command) => {
                    assert!(Command::ALL.contains(&command), "{}: {command:?} is not a row of the palette", waiting.id);
                }
            }
        }
    }

    #[test]
    fn a_control_is_listed_once_and_a_thing_that_is_not_listed_does_not_wait() {
        for (at, waiting) in WAITING.iter().enumerate() {
            assert!(WAITING.iter().skip(at + 1).all(|other| other.id != waiting.id), "{} is listed twice", waiting.id);
            assert!(waits(waiting.id));
        }
        assert!(!waits("files-search"), "the search sign is always drawn: it is the way to the field for a person who has just come");
        assert!(!waits("new-tab"), "the way to a new Thread is what a new person must find, so it never waits");
    }

    #[test]
    fn what_the_pointer_brings_the_keyboard_brings_and_what_is_held_stays() {
        for pointer in [false, true] {
            for held in [false, true] {
                let by_pointer = brought(pointer, false, held);
                let by_keyboard = brought(false, pointer, held);
                assert_eq!(by_pointer, by_keyboard, "pointer {pointer}, held {held}: the two bring the same");
                assert_eq!(brought(pointer, pointer, held), pointer || held);
            }
        }
        assert!(!brought(false, false, false), "at rest nothing is brought");
        assert!(brought(false, false, true), "what is held stays where nothing else brings it");
    }

    #[test]
    fn a_fade_goes_to_where_it_is_asked_and_is_there_for_good_when_its_time_is_over() {
        let t0 = Instant::now();
        let (fade, value) = step(Fade { goal: 0.0, glide: None }, 0.0, t0);
        assert_eq!((value, fade.glide), (0.0, None), "asked for what it is at, it does not move");
        let (fade, value) = step(fade, 1.0, t0);
        assert_eq!(value, 0.0, "it begins where it was");
        assert!(fade.glide.is_some(), "and is on its way");
        let (_, middle) = step(fade, 1.0, t0 + Duration::from_millis(60));
        assert!(middle > 0.0 && middle < 1.0, "half way it is between: {middle}");
        let (fade, end) = step(fade, 1.0, t0 + Duration::from_secs(2));
        assert_eq!((end, fade.glide), (1.0, None), "when the time is over it is at its end and keeps no glide");
        let (fade, rest) = step(fade, 1.0, t0 + Duration::from_secs(3));
        assert_eq!((rest, fade.glide), (1.0, None), "and asked again for the same end it stays there");
    }

    #[test]
    fn turning_round_on_the_way_goes_on_from_where_the_fade_is_and_does_not_jump() {
        let t0 = Instant::now();
        let (fade, _) = step(Fade { goal: 0.0, glide: None }, 1.0, t0);
        let t1 = t0 + Duration::from_millis(50);
        let (_, before) = step(fade, 1.0, t1);
        let (turned, after) = step(fade, 0.0, t1);
        assert!((before - after).abs() < 1e-6, "the frame of the turn is where the frame before it was: {before} and {after}");
        assert_eq!(turned.goal, 0.0);
        let (_, later) = step(turned, 0.0, t1 + Duration::from_millis(30));
        assert!(later < after, "and it goes back from there: {later} under {after}");
    }
}
