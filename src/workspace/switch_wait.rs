//! What the head of a pane says while the pane's other form is on its way (design45, the owner's A795: the look of the wait when a Thread goes to the agent's own screen).
//!
//! The wait used to be a card: the Thread dimmed under a spinner and `Opening omp in Terminal...`, laid over a pane that was already there, with the Thread's own words running
//! through the card. Nothing covers anything now. The Thread stays as it was, in its own ink, and is read and scrolled with the wheel, and the HEAD of the pane says that the other
//! form is on its way: the agent's mark breathes, a line of two points along the foot of the head sweeps from end to end in the `waiting` colour, and the words stand in the
//! place of the folder in the head's dim ink (`Opening omp in Terminal`). From the third second a faint `Esc to go back` follows them, where there is a way back. When the screen
//! has drawn, the pane changes over `switch_cover::GOES_OUT` (the screen comes in while the Thread goes out) and the head is as it always is.
//!
//! The breath and the sweep share one period, `SWEEP`, and are told from the time since the press on the motion clock (`widgets::now`), so that the line begins at the left of the
//! head with the press and a run that steps the clock by hand sees them where the clock says. Where motion is not wanted (`widgets::moves`) the mark stays whole, the line is one
//! steady faint bar under the whole head and nothing asks for a frame.

use super::*;
use gpui_kit::{AnyElement, linear_color_stop, linear_gradient, relative};

/// How long the line takes to sweep the head once, and the mark to breathe once.
pub(super) const SWEEP: Duration = Duration::from_millis(1200);
/// How much of the head's width the lit part of the line is.
const SPAN: f32 = 0.3;
/// How much of its strength the mark keeps at the dimmest of its breath: it is never gone, and it is not a blink.
const BREATH_LOW: f32 = 0.5;
/// How strong the line is where it does not move: a bar that says that something is going on, quieter than the lit part of a sweep.
const STEADY: f32 = 0.45;
/// What follows the words once the wait has stood for a while, where the press of the switch or Escape goes back to the form that was left.
pub(super) const HINT: &str = tr_const!("Esc to go back");

/// What the head says of a switch that is on its way, at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Wait {
    /// What the head says in the place of the folder: the words the card used to say (`Switching::words`).
    pub(super) words: String,
    /// The faint words after them, once the wait has stood long enough and there is a way back.
    pub(super) hint: Option<&'static str>,
    /// How long ago the press was that began the switch, on the motion clock.
    pub(super) at: Duration,
}

impl Wait {
    /// How much of its strength the mark of the agent has: `None` where it does not breathe (motion is not wanted), and it stays whole.
    pub(super) fn mark(&self) -> Option<f32> {
        widgets::moves().then(|| breath(self.at))
    }
}

/// How far along its period the sweep and the breath are at `at` after the press: `0.0` at the press, and back to it once each `SWEEP`.
pub(super) fn phase(at: Duration) -> f32 {
    (at.as_secs_f32() / SWEEP.as_secs_f32()).fract()
}

/// How much of its strength the mark has `at` after the press: whole at the press, the dimmest half a sweep later, whole again at the end of it, on a smooth wave
/// (the same rhythm as the line's, so that the head moves as one thing).
pub(super) fn breath(at: Duration) -> f32 {
    let wave = 0.5 + 0.5 * (std::f32::consts::TAU * phase(at)).cos();
    BREATH_LOW + (1.0 - BREATH_LOW) * wave
}

/// Where the lit part of the line stands `at` after the press, as the left edge and the width of it in parts of the head's width: it comes in at the left edge, crosses the
/// head at an even pace, and has left at the right edge when the sweep is over (so there is a moment in each sweep when none of it is in the head).
pub(super) fn segment(at: Duration) -> (f32, f32) {
    (-SPAN + (1.0 + SPAN) * phase(at), SPAN)
}

/// The line along the foot of the head: over its last two points, as the bar of a program's progress is (`progress_bar`), and taking no room. A lit part with soft ends crosses it
/// where motion is wanted; where it is not, it is one steady bar under the whole head.
pub(super) fn line(wait: &Wait, theme: &Theme) -> AnyElement {
    let ink = theme.waiting;
    let height = px(crate::progress::THICK);
    if !widgets::moves() {
        return probe::named(div().absolute().bottom_0().left_0().w_full().h(height).bg(ink.opacity(STEADY)), || "switch-cover-sweep".to_string()).into_any_element();
    }
    let (left, width) = segment(wait.at);
    let clear = ink.opacity(0.0);
    let rise = div().h_full().w(relative(0.5)).bg(linear_gradient(90.0, linear_color_stop(clear, 0.0), linear_color_stop(ink, 1.0)));
    let fall = div().h_full().flex_1().bg(linear_gradient(90.0, linear_color_stop(ink, 0.0), linear_color_stop(clear, 1.0)));
    let lit = probe::named(div().absolute().bottom_0().left(relative(left)).w(relative(width)).h(height).flex().child(rise).child(fall), || "switch-cover-sweep".to_string());
    lit.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn the_line_begins_at_the_left_of_the_head_with_the_press_and_has_left_at_the_right_after_one_sweep() {
        let (left, width) = segment(ms(0));
        assert!((left + width).abs() < 1e-6, "none of it is in the head at the press: {left} + {width}");
        // Half way, the lit part is in the middle of its way, and just before the end it is at the right edge.
        let (left, width) = segment(SWEEP / 2);
        assert!((left - (-SPAN + (1.0 + SPAN) / 2.0)).abs() < 1e-5 && left > 0.0 && left + width < 1.0, "{left}");
        let (left, _) = segment(SWEEP - ms(1));
        assert!(left > 0.99, "the next sweep begins when this one has left: {left}");
        // And it goes round again each period, to the same place.
        assert_eq!(segment(ms(300)), segment(ms(300) + SWEEP));
        assert_eq!(segment(ms(300)), segment(ms(300) + SWEEP * 5));
    }

    #[test]
    fn the_line_moves_at_an_even_pace_the_same_in_every_sweep() {
        let mut last = segment(ms(0)).0;
        let mut steps = Vec::new();
        for at in (30..=1170).step_by(30) {
            let now = segment(ms(at)).0;
            assert!(now > last, "it only goes one way: {last} then {now} at {at} ms");
            steps.push(now - last);
            last = now;
        }
        let (least, most) = steps.iter().fold((f32::MAX, f32::MIN), |(least, most), step| (least.min(*step), most.max(*step)));
        assert!(most - least < 1e-4, "even steps: from {least} to {most}");
    }

    #[test]
    fn the_mark_is_whole_at_the_press_dimmest_half_a_sweep_later_and_never_gone() {
        assert!((breath(ms(0)) - 1.0).abs() < 1e-6);
        assert!((breath(SWEEP / 2) - BREATH_LOW).abs() < 1e-5, "{}", breath(SWEEP / 2));
        assert!((breath(SWEEP) - 1.0).abs() < 1e-5);
        for at in (0..4800).step_by(40) {
            let strength = breath(ms(at));
            assert!((BREATH_LOW - 1e-5..=1.0 + 1e-5).contains(&strength), "{strength} at {at} ms");
        }
        // It rises and falls on the same wave as the line: the dimmest of it is where the lit part is in the middle of the head.
        assert!(breath(ms(300)) < breath(ms(100)) && breath(ms(900)) > breath(ms(600)));
    }

    #[test]
    fn the_hint_is_a_key_that_goes_back_and_not_a_sentence() {
        assert_eq!(HINT, "Esc to go back");
        assert!(HINT.chars().count() <= 20, "it stands after the words in a head that has little room");
    }
}
