//! How large code is drawn: the code of a Thread, its diffs and what a command printed (`font.code_size`).
//!
//! A row of a Thread is made by a function that has no window in its hand, so the share is one number of the window's thread (a window is one thread, as it is for the
//! width of a Thread's column, `chat_ui::column`): set when the window starts and again when the settings change (`Workspace::apply_config`). It is 1.0, which is what the code
//! was drawn at before there was a row for it, until it is told otherwise. The diffs and the previewed files of the side are not drawn from here: they read the config as the
//! frame is made (`Workspace::code_size`).

use std::cell::Cell;

thread_local! {
    /// How much larger code is drawn than it always was, as a multiple.
    static SHARE: Cell<f32> = const { Cell::new(1.0) };
}

/// The multiple that a number of per cent is: 100 is 1.0, and what is out of the range that `font.code_size` may be, or is not a number, is held to it.
pub fn share_of(percent: f32) -> f32 {
    if percent.is_finite() { percent.clamp(crate::config::CODE_SIZES.0, crate::config::CODE_SIZES.1) / 100.0 } else { 1.0 }
}

/// Sets how large code is drawn, in per cent of what it always was.
pub fn set(percent: f32) {
    SHARE.with(|share| share.set(share_of(percent)));
}

/// How much larger code is drawn than it always was, as a multiple: 1.0 until `font.code_size` says otherwise.
pub fn share() -> f32 {
    SHARE.with(Cell::get)
}

#[cfg(test)]
mod tests;
