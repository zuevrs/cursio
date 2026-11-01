//! A picture of a scripted run has no scroll thumb in it unless its scene is about the thumb (fix158, t5; the first half of b548).
//!
//! The library's scrollbar draws its thumb whenever the list under it moved within the last `idle` (2 s, `theme::scrollbar_motion`) and then fades it out
//! for 800 ms more, on the real clock of the wall. A list moves by itself in many scenes (the Thread follows the end of an answer, a panel opens at its
//! top, a menu brings its lit row into view), so a picture that is taken 2 to 3 s after such a move came out with a thumb in one draw and without in the
//! next: sixteen pictures of the r140 check (`golden_chat_docks_stack_860`, `crew`, `carry_summary`, the `bar_queue` family ...) and three old ones that
//! were left unapproved for no other difference. A wait cannot mend that for all of them, because the move is not in the scene's own steps.
//!
//! The library has a clean switch for it: the idle hold is the only reason a thumb is shown after a move, so a hold of nothing leaves the thumb for what
//! the person does with it (a drag, the pointer on a bar that is set to show on hover, a bar set to be always there, such as the terminal's when
//! `terminal.scrollbar = "always"`). This module sets that hold to nothing before every frame that the harness draws, in a run that draws its pictures on
//! a clock that stands still (`widgets::deterministic_clock()`: a golden check, a ui-kit shot, `CURSIO_MOTION=step`), and it does so again before each
//! frame because a change of scheme or of motion puts the 2 s back (`theme::sync_scrollbar_motion`).
//!
//! A scene that is ABOUT the thumb says so in its header, `# env: CURSIO_THUMB=1` (`ui-kit/shot` gives the line to the app as it gives every `# env:`), and
//! keeps the library's own hold: it draws the thumb as a person sees it and waits for it as it did before. Nothing of the product changes: this is
//! compiled only into the offscreen build, and a person's window never reads the variable.
use std::time::Duration;

/// The variable whose value `1` in a scene's header says that the scene's pictures are about the scroll thumb.
#[cfg(feature = "offscreen")]
const ABOUT_THE_THUMB: &str = "CURSIO_THUMB";

/// Whether the harness keeps the thumb away from the pictures of this run: in a run that draws its pictures on a clock that stands still, unless the
/// scene said that it is about the thumb (`CURSIO_THUMB` is anything but empty or `0`).
fn keeps_away(deterministic: bool, about_the_thumb: Option<&str>) -> bool {
    deterministic && !about_the_thumb.is_some_and(|value| !value.trim().is_empty() && value.trim() != "0")
}

/// The same motion as the library was given, with nothing held after a move: its fades and its entrances are as `theme::scrollbar_motion` made them.
fn without_hold(motion: gpui_kit::base::ScrollbarMotion) -> gpui_kit::base::ScrollbarMotion {
    motion.with_idle(Duration::ZERO)
}

/// Whether this run keeps the thumb away, read once: the variable is the scene's, and it does not change while the app runs.
#[cfg(feature = "offscreen")]
fn wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| keeps_away(crate::widgets::deterministic_clock(), std::env::var(ABOUT_THE_THUMB).ok().as_deref()))
}

/// Puts the hold at nothing (when this run keeps the thumb away) in the library's theme: called before each frame that the harness draws.
#[cfg(feature = "offscreen")]
pub(super) fn keep_away(cx: &mut gpui_kit::App) {
    if wanted() {
        hold_nothing(cx);
    }
}

/// The change itself, without the question of whether this run wants it: the theme's scrollbar motion with no hold, set only when it still has one.
#[cfg(feature = "offscreen")]
fn hold_nothing(cx: &mut gpui_kit::App) {
    if !cx.has_global::<gpui_kit::base::Theme>() {
        return;
    }
    let theme = gpui_kit::base::Theme::global_mut(cx);
    let motion = theme.scrollbar.motion();
    if !motion.idle().is_zero() {
        theme.scrollbar = theme.scrollbar.clone().with_motion(without_hold(motion));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_on_a_still_clock_keeps_the_thumb_away_unless_its_scene_is_about_it() {
        assert!(keeps_away(true, None), "a golden check draws no thumb that a wait did not mean");
        assert!(keeps_away(true, Some("")), "an empty variable is not a word of the scene");
        assert!(keeps_away(true, Some("0")), "0 is a no");
        assert!(keeps_away(true, Some(" 0 ")), "and so is 0 with spaces round it");
        assert!(!keeps_away(true, Some("1")), "a scene that is about the thumb has it as the library draws it");
        assert!(!keeps_away(true, Some("yes")), "any word that is not a no is a yes, as CURSIO_GOLDEN is read");
        assert!(!keeps_away(false, None), "a run that is not for pictures of a still clock (an e2e script) is not touched");
        assert!(!keeps_away(false, Some("1")));
    }

    #[test]
    fn with_no_hold_the_fades_and_the_entrances_stay_as_the_theme_made_them() {
        use gpui_kit::base::ScrollbarMode;
        for mode in [ScrollbarMode::Scrolling, ScrollbarMode::Hover, ScrollbarMode::Always] {
            for reduce in [false, true] {
                let made = crate::theme::scrollbar_motion(mode, reduce);
                let held = without_hold(made);
                assert_eq!(held.idle(), Duration::ZERO, "{mode:?}, reduced {reduce}");
                assert_eq!((held.enter(), held.exit(), held.expand()), (made.enter(), made.exit(), made.expand()), "{mode:?}, reduced {reduce}");
                assert_eq!((held.entrance(), held.thumb_hover_entrance()), (made.entrance(), made.thumb_hover_entrance()), "{mode:?}, reduced {reduce}");
            }
        }
    }

    // The kit's test application is in its test support, which the offscreen build brings in: the window-only build has none.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_change_of_scheme_puts_the_hold_back_and_the_next_frame_takes_it_away_again(cx: &mut gpui_kit::TestAppContext) {
        let scheme = |id| crate::theme::Theme::from_scheme(crate::theme::schemes::find(id).expect("the scheme is in the list"));
        let (dark, light) = (scheme(crate::theme::schemes::CURSIO_DARK), scheme(crate::theme::schemes::CURSIO_LIGHT));
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(false);
            crate::theme::apply_component_theme(&dark, cx);
            crate::theme::sync_scrollbar_motion(cx);
            let theme_hold = || gpui_kit::base::Theme::global(cx).scrollbar.motion().idle();
            assert_eq!(theme_hold(), Duration::from_secs(2), "the theme starts with the library's 2 s");

            let mode = gpui_kit::base::Theme::global(cx).scrollbar.mode();
            hold_nothing(cx);
            let motion = gpui_kit::base::Theme::global(cx).scrollbar.motion();
            assert_eq!(motion.idle(), Duration::ZERO, "the hook takes the hold away");
            assert_eq!(motion.exit(), Duration::from_millis(800), "and leaves the 800 ms fade as it was");
            assert_eq!(gpui_kit::base::Theme::global(cx).scrollbar.mode(), mode, "and the mode");

            // A scheme change runs `sync_scrollbar_motion`, which writes the 2 s again: that is why the hook is called before every frame.
            crate::theme::apply_component_theme(&light, cx);
            assert_eq!(gpui_kit::base::Theme::global(cx).scrollbar.motion().idle(), Duration::from_secs(2), "a change of scheme puts the hold back");
            hold_nothing(cx);
            assert_eq!(gpui_kit::base::Theme::global(cx).scrollbar.motion().idle(), Duration::ZERO, "and the next frame takes it away again");
        });
    }
}
