//! The launch reveal (`b3308`, his A1065a-b, Rex Beta's way): a short film that the first window of a run plays over itself as it opens. The creature of the app's icon drops in, settles, blinks, draws
//! back as if to jump, and then opens until the window shows through it. It is a veil in the window's own ground, so a window that is already drawn under it loses nothing: the film is the last thing
//! drawn over it and is gone when it ends.
//!
//! What it does not do: it does not play in a test, in a scripted run (`CURSIO_SCRIPT`), in one that takes deterministic pictures or in one with a stepped clock, so no picture of a script or of the golden check ever has it in it; it plays once for a
//! run of the program, in the first window that draws, not again in a second window or a new tab; a click anywhere on it ends it; and with the system's reduced motion the creature does not move, it stands
//! for a moment and the veil fades. The film's clock is `timeline`, its lines are `scene`, and `paint` puts them on the screen.

mod paint;
mod scene;
mod timeline;

#[cfg(test)]
mod tests;

use crate::theme::Theme;
use crate::widgets;
use gpui_kit::{AnyElement, Hsla, InteractiveElement as _, IntoElement as _, MouseButton, ParentElement as _, Styled as _, Window, canvas, div};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Where the film is, for the whole run of the program.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Play {
    /// No window has drawn yet.
    Waiting,
    /// It plays, in the window of this id, since this moment; `still` is whether the system asked for less motion when it began.
    On { window: u64, since: Instant, still: bool },
    /// It has played, or it was ended by a click: it is not played again.
    Over,
}

/// The one film of this run.
static PLAY: Mutex<Play> = Mutex::new(Play::Waiting);

/// A moment of the film: how many units of its time have gone, and whether it is the film that stands still.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    t: f32,
    still: bool,
}

/// Moves the film on to `now` for the window `window` that is drawing, and says where it is: `None` where there is nothing to draw (it is over, or it plays in another window). The first window to
/// ask starts it and keeps it; the clock of a film is fixed when it begins.
fn step(play: &mut Play, window: u64, now: Instant, still: bool) -> Option<Moment> {
    if *play == Play::Waiting {
        *play = Play::On { window, since: now, still };
    }
    let Play::On { window: owner, since, still } = *play else { return None };
    if owner != window {
        return None;
    }
    let gone = now.saturating_duration_since(since);
    if gone >= timeline::length(still) {
        *play = Play::Over;
        return None;
    }
    Some(Moment { t: gone.as_secs_f32() / timeline::unit(still), still })
}

/// Whether this run is one that plays the film at all: not a test, not a scripted run and not one that takes deterministic pictures or steps the clock by hand (see the head of the file). Only a build that
/// can be scripted has such a run (`offscreen`). It does not change within a run.
fn wanted() -> bool {
    // It asks with the imported `var`: the words test reads the argument of that as the name of a variable, and the argument of `env::var_os` as an English text of the window.
    use std::env::var;
    static WANTED: OnceLock<bool> = OnceLock::new();
    *WANTED.get_or_init(|| {
        #[cfg(feature = "offscreen")]
        let deterministic = widgets::deterministic_clock();
        #[cfg(not(feature = "offscreen"))]
        let deterministic = false;
        !cfg!(test) && var("CURSIO_SCRIPT").is_err() && !widgets::step_mode() && !deterministic
    })
}

/// A click on the film ends it.
fn skip() {
    if let Ok(mut play) = PLAY.lock() {
        *play = Play::Over;
    }
}

/// The film for the window that is drawing, to be put over all of it (the last child of its root), or `None` when there is none to show. While it plays it asks for the next frame itself.
pub(crate) fn frame(theme: &Theme, window: &mut Window) -> Option<AnyElement> {
    if !wanted() {
        return None;
    }
    let (now, here) = (widgets::now(), window.window_handle().window_id().as_u64());
    let moment = {
        let mut play = PLAY.lock().ok()?;
        step(&mut play, here, now, !widgets::moves())?
    };
    window.request_animation_frame();
    let (ground, ink) = (Hsla { a: 1.0, ..theme.ground }, theme.text);
    Some(
        div()
            .id("launch-reveal")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                skip();
                window.refresh();
            })
            .child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint::film(bounds, moment, ground, ink, window)).absolute().size_full())
            .into_any_element(),
    )
}
