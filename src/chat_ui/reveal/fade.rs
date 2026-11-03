//! The words of the answer that is being written come in faint and clear over `Tempo::WORD_IN` (150 ms): each step that the pace lets into view
//! (`governor`) fades in from the moment it came, so the tail of the answer is an even trail of words, the newest the faintest, and none jumps.
//!
//! The way is the library's: its text view fades the words that an update adds (`TextViewMotion`: the rendered words that the new text has more
//! than the old start transparent, as `HighlightStyle::fade_out`, and reach full colour over the time they are given). That is paint and never
//! layout, so the rows, the selection, Find, Copy and the heights of the list know nothing of it, and the view asks for one repaint every 33 ms while
//! a word fades and for none when none does. What is ours is which views are given it, and the curve:
//! - only the views of the item that is paced (`SaidStore::cut` names it). A finished answer, one that came with the session, the words of the user,
//!   a thought and a note are never given it, and where motion is not wanted nothing is paced. A view keeps the motion that it was given (the
//!   library's rule), so the end of the pace takes none away and the last words finish their fade;
//! - an update is one chunk (no stagger): the words of a step come in together, from the moment the pace let them in;
//! - the curve is the table's (`WORD_IN`), given to the library as its own easing.
//!
//! The clock is the library's and ours cannot reach it: it reads `Instant::now()` when a parse is committed and at each frame of the view, so
//! `widgets::now` and a `tick` do not move it, and it turns itself off where `cx.reduce_motion()` is on, which `CURSIO_MOTION=step` makes it for
//! every motion of the library (GPUI's own animations too). A stepped run shows the words at once; `CURSIO_MOTION=1` shows the fade.
//! What shows at once: the words that a view is made with (the first of the answer, and of each new block: a paragraph, an item, a heading), and
//! what the window draws itself (fenced code, diagrams).

use super::*;
use gpui_kit::base::Easing;
use gpui_kit::component::text::TextViewMotion;
use std::rc::Rc;
use widgets::Tempo;

/// How clear a word is `progress` of the way through `Tempo::WORD_IN` (nothing at its moment, all of it from the end of the time on, never
/// less than before): the table's curve, which is also the easing that the library is given.
fn alpha_of(progress: f32) -> f32 {
    Tempo::WORD_IN.curve.at(progress)
}

/// The same by the word's age, which is how the table and the tests say it.
#[cfg(test)]
pub(super) fn alpha_at(age: Duration) -> f32 {
    alpha_of(age.as_secs_f32() / Tempo::WORD_IN.time.as_secs_f32())
}

std::thread_local! {
    /// What every view of the window is given, made once: the library's own copy holds the curve behind an `Rc`, so a clone is a count.
    static MOTION: TextViewMotion = TextViewMotion::default()
        .with_stream_fade(Tempo::WORD_IN.time)
        .with_stream_fade_easing(Easing::Custom(Rc::new(alpha_of)));
}

/// What a text view is given to bring in the words that an update adds, in the way of the table.
pub(super) fn motion() -> TextViewMotion {
    MOTION.with(Clone::clone)
}

/// The motion that the views of the item `ix` are given: one when `cut` (`SaidStore::cut`) says that item is the one that is paced, and
/// none for any other.
pub(in crate::chat_ui) fn motion_for(cut: Option<(usize, usize)>, ix: usize) -> Option<TextViewMotion> {
    #[cfg(test)]
    if OFF_IN_TEST.with(std::cell::Cell::get) {
        return None;
    }
    cut.is_some_and(|(paced, _)| paced == ix).then(motion)
}

/// The name that the row of the answer `ix` carries (a probe, for scripts and tests) in a frame in which its views were given the fade.
pub(in crate::chat_ui) fn mark(ix: usize) -> String {
    format!("chat-said-fade-{ix}")
}

/// `view` with the fade given to it, when there is one. `id` is the name and place of the view, for the test that says which views were given it.
pub(in crate::chat_ui) fn given_to(view: TextView, id: (&'static str, usize), motion: Option<&TextViewMotion>) -> TextView {
    let Some(motion) = motion else { return view };
    #[cfg(test)]
    GIVEN.with(|given| {
        given.borrow_mut().insert(id);
    });
    #[cfg(not(test))]
    let _ = id;
    view.motion(motion.clone())
}

#[cfg(test)]
std::thread_local! {
    static OFF_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static GIVEN: std::cell::RefCell<std::collections::BTreeSet<(&'static str, usize)>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// Puts the fade off for a test that wants the same paced answer with and without it, to say that it changes nothing that is laid out,
/// selected, found or copied; back on when the guard drops, also when the test fails.
#[cfg(test)]
pub(super) fn off_in_test() -> impl Drop {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            OFF_IN_TEST.with(|off| off.set(false));
        }
    }
    OFF_IN_TEST.with(|off| off.set(true));
    Guard
}

/// The views (name and id) that were given the fade since `forget_given_in_test`.
#[cfg(test)]
pub(super) fn given_in_test() -> std::collections::BTreeSet<(&'static str, usize)> {
    GIVEN.with(|given| given.borrow().clone())
}

#[cfg(test)]
pub(super) fn forget_given_in_test() {
    GIVEN.with(|given| given.borrow_mut().clear());
}
