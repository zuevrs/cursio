//! The numbers of the tabs while Cmd is held (`tab_numbers`, `build117` t6).
//!
//! With the switch on, Cmd held ALONE for `HOLD` shows a small number at the corner of the tile of the first nine tabs, in the strip and in the
//! list at the side: the number is the key that goes to the tab (`tabs::key_numbers`, the one rule that `Go to tab N` asks too: the keys count
//! down the list at the side, a tab folded away has none, and the ninth key is the last tab). It goes when Cmd is let go of, when another key
//! comes while it is held (Cmd 3 is the answer, and the numbers have done their work), when another modifier joins it (Cmd Shift is another
//! chord) and when the window loses the keyboard (Cmd Tab to another program ends with no key-up for this window). A press of Cmd that was
//! spoiled by one of those is not a hold: the next one begins when Cmd has been let go of and pressed again.
//!
//! The model of a press is `Numbers`, which is data and asks for nothing; the window's part is the handler of the modifiers, the timer that
//! says the hold has passed, and the chip that is drawn.

use super::*;
use gpui_kit::{Modifiers, ModifiersChangedEvent};
use std::collections::HashMap;
use crate::design::{Form, Shaped};

/// How long Cmd has to be held, alone, before the numbers come: Rex Beta's own wait (b3335: the reveal task of its tab shortcut hints sleeps 7e17 attoseconds, 0.7 s, before it shows them;
/// it was 0.4 s, a guess, until then).
pub(super) const HOLD: Duration = Duration::from_millis(700);
/// The chip: how big it is, and how far it hangs out of the corner of the tile it numbers (it covers no name and no close button).
const SIZE: f32 = 14.0;
const HANG: f32 = 4.0;

/// Whether the modifiers are Cmd and nothing else: the secondary modifier of the system, which is Control on a PC (`windows::secondary`, the key that goes to the tab with the
/// number there too).
pub(super) fn command_alone(modifiers: Modifiers) -> bool {
    crate::keymap::windows::secondary_alone(&modifiers) && !modifiers.function
}

/// What a change of the modifiers means for the hold that the window keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Nothing,
    /// Cmd went down alone: a hold of this press begins, and its timer is to say when `HOLD` has passed.
    Start(u64),
    /// What was running or showing is over.
    LetGo,
}

/// What the window knows of Cmd: in memory, never saved.
#[derive(Default)]
pub(super) struct Numbers {
    /// Cmd is down, with whatever else, as the last change of the modifiers said.
    down: bool,
    /// The hold that runs for this press of Cmd, which has been alone so far: the number of the press.
    held: Option<u64>,
    /// The hold has passed and the numbers are up (the window still has to be in front with Cmd alone down: `Workspace::tab_numbers_up`).
    shown: bool,
    /// How many times Cmd went down alone: it names a hold, so that the timer of one that is over does nothing.
    presses: u64,
    /// The window has been asked to say when it loses the keyboard (done once, at the first change of the modifiers).
    watching: bool,
}

impl Numbers {
    /// Everything that is running or showing is let go of (the switch was turned off, or the window lost the keyboard); the count of presses goes
    /// on, so that no old timer wakes a new hold. Whether the numbers were up.
    pub(super) fn clear(&mut self) -> bool {
        let was = self.shown;
        *self = Numbers { presses: self.presses, watching: self.watching, ..Numbers::default() };
        was
    }

    /// The modifiers are now these.
    pub(super) fn modifiers(&mut self, now: Modifiers) -> Step {
        let command = crate::keymap::windows::secondary(&now);
        let went_down = command && !self.down;
        self.down = command;
        if command_alone(now) && went_down {
            self.presses += 1;
            self.held = Some(self.presses);
            self.shown = false;
            return Step::Start(self.presses);
        }
        // Cmd let go of, or with another modifier beside it: a hold that runs or shows is over, and no new one begins until Cmd has been let go of.
        if !command_alone(now) && (self.held.is_some() || self.shown) {
            self.held = None;
            self.shown = false;
            return Step::LetGo;
        }
        Step::Nothing
    }

    /// A key that is not a modifier came: the numbers have done their work. Whether anything was running or showing.
    pub(super) fn key(&mut self) -> bool {
        let was = self.held.is_some() || self.shown;
        self.held = None;
        self.shown = false;
        was
    }

    /// The timer of press `press` says `HOLD` has passed. Whether the numbers come up with it: not when that hold was ended or another began.
    pub(super) fn passed(&mut self, press: u64) -> bool {
        if self.held == Some(press) {
            self.shown = true;
            true
        } else {
            false
        }
    }

    /// The press that the numbers on the screen belong to, which names their fade.
    pub(super) fn press(&self) -> u64 {
        self.presses
    }

    /// Whether the hold has passed and nothing has ended it.
    pub(super) fn is_up(&self) -> bool {
        self.shown
    }
}

/// The inks of the chip: the pane's own colour on the text's colour, the reverse of everything round it, so that it is read at a glance and
/// never taken for a tile or a dot (12 to 1 or better; a test holds 4.5 to 1 on every scheme).
pub(super) fn ink_and_fill(theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    (theme.raised, theme.text)
}

/// The chip that says the number of the tab at place `ix`: it hangs out of the lower right corner of the tile, so it covers neither the name nor the
/// close, and it fades in where motion is wanted (`press` makes each showing its own fade).
pub(super) fn chip(ix: usize, number: u8, press: u64, theme: Theme) -> gpui_kit::AnyElement {
    chip_named(format!("tab-number-{ix}"), ix as u64, number, press, theme)
}

/// The same chip for a row that has no place among this window's tabs, a row of another computer (b900): `name` is what a script knows it by and
/// `id` is what makes its fade its own.
pub(super) fn chip_named(name: String, id: u64, number: u8, press: u64, theme: Theme) -> gpui_kit::AnyElement {
    let (ink, fill) = ink_and_fill(theme);
    let chip = div()
        .absolute()
        .right(px(-HANG))
        .bottom(px(-HANG))
        .min_w(px(SIZE))
        .h(px(SIZE))
        .px(px(3.0))
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        .bg(fill)
        .text_color(ink)
        .text_size(px(10.0))
        .font_weight(gpui_kit::FontWeight::BOLD)
        .child(SharedString::from(number.to_string()));
    let chip = probe::named(chip, move || name.clone());
    widgets::eased(widgets::moves(), chip, ("tab-number", id + (press << 16)), widgets::FADE, |chip, done| {
        chip.opacity(widgets::settle(done))
    })
}

impl Workspace {
    /// The modifiers of the keyboard changed (the root of the window hears it wherever the keyboard is).
    pub(super) fn on_tab_numbers_modifiers(&mut self, event: &ModifiersChangedEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.config.tab_numbers {
            return;
        }
        // A Cmd that is let go of while another program has the keyboard is never heard of here, so the window is told to forget what it held when it
        // loses the keyboard; and a key that runs an action (Cmd 2 itself) never reaches the capture of the root's keys, so every key of the window is
        // heard by the observer of keystrokes, which is told after the action ran. The first change of the modifiers asks for both, once.
        if !self.sidebar.numbers.watching {
            self.sidebar.numbers.watching = true;
            cx.observe_window_activation(window, |this, window, cx| this.on_tab_numbers_activation(window, cx)).detach();
            cx.observe_keystrokes(|this, _, _, cx| this.tab_numbers_key(cx)).detach();
        }
        match self.sidebar.numbers.modifiers(event.modifiers) {
            Step::Nothing => {}
            Step::LetGo => cx.notify(),
            Step::Start(press) => {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(HOLD).await;
                    let _ = this.update(cx, |this, cx| {
                        if this.sidebar.numbers.passed(press) {
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
    }

    /// The window gained or lost the keyboard: with it lost, a Cmd that was held is forgotten (its key-up goes to the program that has the keyboard).
    pub(super) fn on_tab_numbers_activation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if notify::window_active(window) {
            return;
        }
        if self.sidebar.numbers.clear() {
            cx.notify();
        }
    }

    /// A key was typed, or run as a chord (the observer of keystrokes hears both, a chord after its action ran): the numbers, and a hold that was
    /// running, are over.
    pub(super) fn tab_numbers_key(&mut self, cx: &mut Context<Self>) {
        if self.sidebar.numbers.key() {
            cx.notify();
        }
    }

    /// Whether the numbers are on the screen in this frame: the switch is on, the hold has passed, the window is the one the person works in and
    /// Cmd is still down alone. What the window does not know of (a Cmd that was let go of while it was away) it sees here.
    pub(super) fn tab_numbers_up(&self, window: &Window) -> bool {
        self.config.tab_numbers && self.sidebar.numbers.is_up() && notify::window_active(window) && command_alone(window.modifiers())
    }

    /// The number of each tab that has one, by its place among the tabs, when the numbers are up; none otherwise. `order` is the tabs in the order
    /// the keys count them (it is asked only when the numbers are up).
    pub(super) fn tab_numbers_for(&self, order: impl FnOnce() -> Vec<usize>, window: &Window) -> HashMap<usize, u8> {
        if !self.tab_numbers_up(window) {
            return HashMap::new();
        }
        tabs::key_numbers(&order()).into_iter().collect()
    }

    /// The same for a list that has another computer beside this one: the number of each place of the keys (`sidebar::Stop`), counted down the whole
    /// list as it is drawn, the other computers' rows too (b900).
    pub(super) fn stop_numbers_for(&self, order: impl FnOnce() -> Vec<crate::sidebar::Stop>, window: &Window) -> HashMap<crate::sidebar::Stop, u8> {
        if !self.tab_numbers_up(window) {
            return HashMap::new();
        }
        tabs::key_numbers(&order()).into_iter().collect()
    }

    /// The tabs of the strip in the order the keys count them: the ones that are not folded away.
    pub(super) fn strip_key_order(&self) -> Vec<usize> {
        (0..self.tabs.len()).filter(|ix| !self.tab_folded(*ix)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd() -> Modifiers {
        Modifiers { platform: true, ..Modifiers::default() }
    }

    fn with(more: impl FnOnce(&mut Modifiers)) -> Modifiers {
        let mut modifiers = cmd();
        more(&mut modifiers);
        modifiers
    }

    #[test]
    fn cmd_down_alone_begins_a_hold_and_the_timer_of_that_press_brings_the_numbers() {
        let mut numbers = Numbers::default();
        assert_eq!(numbers.modifiers(Modifiers::default()), Step::Nothing, "nothing is held");
        assert_eq!(numbers.modifiers(cmd()), Step::Start(1));
        assert!(!numbers.is_up(), "not before the hold has passed");
        assert!(numbers.passed(1));
        assert!(numbers.is_up());
        assert_eq!(numbers.modifiers(cmd()), Step::Nothing, "the same press said again changes nothing");
        assert_eq!(numbers.modifiers(Modifiers::default()), Step::LetGo, "Cmd let go of takes them away");
        assert!(!numbers.is_up());
        assert_eq!(numbers.modifiers(Modifiers::default()), Step::Nothing);
    }

    #[test]
    fn the_timer_of_a_press_that_was_ended_or_followed_by_another_does_nothing() {
        let mut numbers = Numbers::default();
        assert_eq!(numbers.modifiers(cmd()), Step::Start(1));
        assert_eq!(numbers.modifiers(Modifiers::default()), Step::LetGo);
        assert!(!numbers.passed(1), "the hold of press 1 was let go of before its timer");
        assert_eq!(numbers.modifiers(cmd()), Step::Start(2));
        assert!(!numbers.passed(1), "the old timer wakes in the middle of the new hold and does nothing");
        assert!(!numbers.is_up());
        assert!(numbers.passed(2));
        assert!(numbers.is_up());
    }

    #[test]
    fn another_modifier_with_cmd_is_another_chord_and_what_was_shown_goes_and_does_not_come_back_with_the_other_let_go() {
        let mut numbers = Numbers::default();
        numbers.modifiers(cmd());
        numbers.passed(1);
        assert_eq!(numbers.modifiers(with(|m| m.shift = true)), Step::LetGo, "Cmd Shift");
        assert!(!numbers.is_up());
        assert_eq!(numbers.modifiers(cmd()), Step::Nothing, "Shift let go of: Cmd is held, but this press was spoiled and is no hold");
        assert!(!numbers.passed(1));
        assert_eq!(numbers.modifiers(Modifiers::default()), Step::Nothing);
        assert_eq!(numbers.modifiers(cmd()), Step::Start(2), "Cmd let go of and pressed again is a new press");
        for other in [|m: &mut Modifiers| m.alt = true, |m: &mut Modifiers| m.control = true, |m: &mut Modifiers| m.function = true] {
            let mut numbers = Numbers::default();
            numbers.modifiers(cmd());
            assert_eq!(numbers.modifiers(with(other)), Step::LetGo);
        }
        // Another modifier first and Cmd after it is no hold either: it begins when Cmd goes down and is not alone then.
        let mut numbers = Numbers::default();
        assert_eq!(numbers.modifiers(Modifiers { shift: true, ..Modifiers::default() }), Step::Nothing);
        assert_eq!(numbers.modifiers(with(|m| m.shift = true)), Step::Nothing);
    }

    #[test]
    fn a_key_ends_what_runs_or_shows_and_says_whether_it_did() {
        let mut numbers = Numbers::default();
        assert!(!numbers.key(), "nothing was going");
        numbers.modifiers(cmd());
        assert!(numbers.key(), "a hold was running");
        assert!(!numbers.passed(1), "and its timer finds it ended");
        numbers.modifiers(Modifiers::default());
        numbers.modifiers(cmd());
        numbers.passed(2);
        assert!(numbers.key(), "the numbers were up");
        assert!(!numbers.is_up());
        assert_eq!(numbers.modifiers(cmd()), Step::Nothing, "Cmd is still down after Cmd 3: no new hold");
    }

    #[test]
    fn clearing_lets_go_of_everything_and_keeps_the_count_so_that_no_old_timer_wakes_a_new_hold() {
        let mut numbers = Numbers::default();
        numbers.modifiers(cmd());
        numbers.passed(1);
        numbers.clear();
        assert!(!numbers.is_up());
        assert!(!numbers.passed(1));
        assert_eq!(numbers.modifiers(cmd()), Step::Start(2), "the count went on");
    }

    #[test]
    fn the_chip_is_read_at_four_and_a_half_to_one_on_every_scheme() {
        use crate::theme::{Theme, contrast, schemes};
        for scheme in schemes::all() {
            for theme in [Theme::from_scheme(scheme), Theme::from_scheme(scheme).glassy()] {
                let (ink, fill) = ink_and_fill(theme);
                assert!(contrast(ink, fill) >= 4.5, "{}: the digit is {:.2} to 1 on its chip", scheme.name, contrast(ink, fill));
            }
        }
    }
}
