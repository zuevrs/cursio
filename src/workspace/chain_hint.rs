//! The chip that lists what the key after the prefix does (k5 of `build83_keys_layer`), and what goes on from the chords of a sequence (k1 of
//! `build184`). While a person has pressed the prefix (`keymap_prefix`), or the first chord of a sequence (`cmd-k>cmd-s`), and the next key is waited
//! for, a small card stands near the foot of the panes: the chords pressed so far, `then`, and each key with what it runs, and that Esc ends the
//! wait. It is told by `keymap::listen` (which knows the clock and the keys, and holds the wait), draws nothing when no wait is on, and takes
//! neither the keyboard nor the pointer.

use super::*;
use crate::design::{self, Surface as _};
use crate::keymap::listen::{self, Hint};

/// How far above the foot of the panes the chip stands: over the line that says what the window did (`notice`), which is 28 points high and 2
/// above the foot, and clear of the row under a composer.
const FOOT: f32 = 36.0;
/// The most the chip is wide, in a window that has the room: more choices wrap to another line.
const WIDTH_MOST: f32 = 560.0;
/// How the chip comes in once the prefix has been pressed: a fade over the move of the table that is nearest 150 ms and an ease-out (`design::motion::CHROME_IN`, 120 ms on `EASE_OUT`),
/// with no rise. It stands in its place from the first frame, and it is the move of the wait and not of the window, so a chord that goes on from the first one keeps it up as it is.
const CHIP_IN: design::motion::Move = design::motion::CHROME_IN;

impl Workspace {
    /// The chip, over the panes, or nothing. `area` is where the panes are. It fades in (`CHIP_IN`), where motion is wanted (`widgets::moves()`); where it is not, it is whole in
    /// the first frame of the wait.
    pub(super) fn render_chain_hint(&self, area: Rect, window: &Window) -> Option<gpui_kit::AnyElement> {
        // `chain_hints = false` leaves the wait as it is (`keymap::listen` holds it and the next key still runs its command): only the card is not drawn.
        let hint = self.config.chain_hints.then(|| listen::hint(window.window_handle())).flatten();
        let Some(hint) = hint else {
            probe::forget_named("chain-hint");
            return None;
        };
        let chip = chip(&hint, area, self.strip_foot(), self.theme);
        Some(widgets::eased(widgets::moves(), chip, "chain-hint-in", CHIP_IN.time, |chip, done| chip.opacity(CHIP_IN.curve.at(done))))
    }

    /// What a script reads of the chip: the prefix and what each key after it does (`prefix hint:`), or the chords of a sequence that were pressed
    /// and what each key after them does (`sequence hint:`), or nothing when no wait is on or the hints are switched off (`chain_hints`), as no card is drawn then.
    pub(super) fn chain_hint_report(&self) -> String {
        match listen::hint_anywhere().filter(|_| self.config.chain_hints) {
            Some(hint) => format!(
                "{} hint: {} then {}\n",
                if crate::keymap::live::armed().prefix.as_ref() == Some(&hint.prefix) { "prefix" } else { "sequence" },
                hint.typed.iter().map(|chord| chord.glyphs()).collect::<Vec<_>>().join(" "),
                hint.choices.iter().map(|choice| format!("{} {}", choice.keys, choice.words)).collect::<Vec<_>>().join(", ")
            ),
            None => String::new(),
        }
    }
}

/// What the chip is made of: a frame of step 1 (`design::POP`: a control's corner, `MD` across, `HALF` above and below, the one ring and the tight shadow), its choices in a
/// row that wraps, `design::MD` apart across and the step's `gap` apart down (build168, s8: it had 8 above and below).
fn frame(theme: &Theme) -> gpui_kit::Div {
    div()
        .elevated(theme, design::POP)
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(design::MD))
        .gap_y(px(design::POP.gap))
        .text_size(px(12.0))
        .text_color(theme.text)
}

/// The chip as it is drawn: a floating card of the theme's, as the line at the foot is, in the middle of `area`. The box that holds it, which fades.
fn chip(hint: &Hint, area: Rect, lift: f32, theme: Theme) -> gpui_kit::Div {
    let pair = |keys: String, words: String| {
        div().flex().flex_none().items_center().gap(px(design::XS)).child(controls::keys(&keys, &theme)).child(div().child(words))
    };
    let faint = |words: &'static str| div().flex_none().text_color(theme.text_faint).child(words);
    let body = frame(&theme)
        .id("chain-hint")
        .max_w(px(WIDTH_MOST.min((area.w - 2.0 * design::MD).max(0.0))))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(design::XS))
                .children(hint.typed.iter().map(|chord| controls::keys(&chord.glyphs(), &theme)))
                .child(faint("then")),
        )
        .children(hint.choices.iter().map(|choice| pair(choice.keys.clone(), choice.words.to_string())))
        .child(faint(tr!("Esc cancels")));
    let body = probe::named(body, || "chain-hint".to_string());
    div().absolute().left(px(area.x)).w(px(area.w)).bottom(px(FOOT + lift)).flex().justify_center().child(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// build168 s8: the chip is a frame of step 1 (`design::POP`: a control's corner, `MD` across, `HALF` above and below, the one ring and the tight shadow) whose choices stand
    /// `MD` apart across and the step's own gap apart where the row wraps, in every scheme; it had 8 above and below.
    #[test]
    fn the_chip_is_a_step_one_frame_in_every_scheme() {
        use crate::design::frame_check::{assert_frame, assert_room, room, themes, told};
        for (name, theme) in themes() {
            let style = told(&mut frame(&theme));
            assert_frame(&style, &theme, design::POP, name);
            assert_room(&style, (design::MD, design::MD, design::HALF, design::HALF), name);
            assert_eq!((style.gap.width, style.gap.height), (room(design::MD), room(design::POP.gap)), "{name}: the choices' gaps, across and down");
        }
    }
}

/// The chip's fade (`CHIP_IN`), in a window of GPUI's test platform: a chord that is the first of a sequence has been pressed, and what is read is what the window drew, how clear the
/// chip was in the frame. The clock is stepped by hand.
#[cfg(all(test, feature = "offscreen"))]
mod fade_tests {
    use super::*;
    use crate::workspace::door_tests::{quiet_workspace, tab_of};
    use crate::workspace::popover_kit::{spots, window};
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    /// The keys of a file with one sequence: `ctrl-a`, and then `r` for Split right.
    fn sequence() -> crate::config::KeysConfig {
        let rows: &[(&str, &[&str])] = &[("split-right", &["ctrl-a>r"])];
        crate::config::KeysConfig {
            rows: rows.iter().map(|(id, list)| (id.to_string(), list.iter().map(|word| word.to_string()).collect())).collect(),
            ..crate::config::KeysConfig::default()
        }
    }

    /// A window of one pane (a stand-in: nothing runs in it) with the sequence bound as the app binds keys. No wait is on.
    fn opened(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle) {
        let (guard, handle, _workspace) = opened_with(cx, true);
        (guard, handle)
    }

    /// The same window, with the hints (`chain_hints`) on or off, and the window's model for what a script would read of it.
    fn opened_with(cx: &mut TestAppContext, hints: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, gpui_kit::Entity<Workspace>) {
        listen::reset();
        let (guard, handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.chain_hints = hints;
            tab_of(&mut ws, &[1], "chain-hint", window, cx);
            ws
        });
        cx.update(|cx| crate::app::bind_keys_with(cx, &sequence()));
        (guard, handle, workspace)
    }

    /// A frame is drawn, and how clear the chip was in it: none where no chip stood in the frame.
    fn clear(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<f32> {
        spots(cx, handle, "chain-hint");
        crate::probe::drawn_of("chain-hint").map(|(_, _, _, _, clear, _, _)| clear)
    }

    /// Motion is turned back on when the test ends, well or not (the flag is the process's).
    struct Quiet;

    impl Drop for Quiet {
        fn drop(&mut self) {
            widgets::forget_the_ask_for_less_in_test();
        }
    }

    #[gpui_kit::test]
    fn the_chip_comes_in_clear_and_is_whole_when_its_move_is_over(cx: &mut TestAppContext) {
        let _clock = widgets::step_clock_in_test();
        let (_guard, handle) = opened(cx);
        assert_eq!(clear(cx, handle), None, "no wait is on: no chip");
        cx.simulate_keystrokes(handle, "ctrl-a");
        let first = clear(cx, handle).expect("the chip is up while the next chord is waited for");
        assert!(first < 0.05, "the first frame of the wait: the chip has its place and is not seen yet ({first})");
        widgets::advance_clock(CHIP_IN.time / 2);
        let half = clear(cx, handle).expect("it is still up");
        assert!(half > first && half < 1.0, "half way through its move it is coming ({first} then {half})");
        widgets::advance_clock(CHIP_IN.time);
        assert_eq!(clear(cx, handle), Some(1.0), "its move is over: it is whole");
    }

    #[gpui_kit::test]
    fn where_motion_is_not_wanted_the_chip_is_whole_in_the_first_frame_of_the_wait(cx: &mut TestAppContext) {
        let _clock = widgets::step_clock_in_test();
        let (_guard, handle) = opened(cx);
        let _quiet = Quiet;
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            widgets::follow_the_system(cx);
        });
        cx.simulate_keystrokes(handle, "ctrl-a");
        assert_eq!(clear(cx, handle), Some(1.0), "no motion is wanted: the chip is plain from the first frame");
        cx.update(|cx| {
            cx.set_reduce_motion(false);
            widgets::follow_the_system(cx);
        });
    }

    /// `chain_hints = false` (b3178): the first chord of the sequence is pressed and the wait for the next one is on as ever, but no card is drawn and a script
    /// reads no hint.
    #[gpui_kit::test]
    fn with_the_hints_off_the_wait_is_on_and_no_card_is_drawn(cx: &mut TestAppContext) {
        let _clock = widgets::step_clock_in_test();
        let (_guard, handle, workspace) = opened_with(cx, false);
        cx.simulate_keystrokes(handle, "ctrl-a");
        assert!(listen::hint_anywhere().is_some(), "the wait for the next chord is on, whatever the card does");
        assert_eq!(clear(cx, handle), None, "the hints are off: no card in the frame");
        assert_eq!(workspace.read_with(cx, |ws, _| ws.chain_hint_report()), "", "and a script reads none");
        cx.simulate_keystrokes(handle, "escape");
        assert!(listen::hint_anywhere().is_none(), "Esc ends the wait, card or none");
    }

    /// The same window with the hints on (the default) draws the card for the wait and a script reads it.
    #[gpui_kit::test]
    fn with_the_hints_on_the_card_stands_and_a_script_reads_it(cx: &mut TestAppContext) {
        let _clock = widgets::step_clock_in_test();
        let (_guard, handle, workspace) = opened_with(cx, true);
        cx.simulate_keystrokes(handle, "ctrl-a");
        assert!(clear(cx, handle).is_some(), "the card stands while the next chord is waited for");
        assert!(workspace.read_with(cx, |ws, _| ws.chain_hint_report()).starts_with("sequence hint:"), "and a script reads it");
    }
}
