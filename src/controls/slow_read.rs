//! A read that can stand still says so. What a window shows of a folder, of the sessions an agent keeps or of a picture's file is read off its thread, and the place shows the shared
//! loading block while it waits; a read that never ends (a mount that does not answer, a disk that has gone to sleep, a computer that does not reply) would show it for ever. This is
//! the wait ladder of the Thread (`wait_ladder`) for a place that is not a Thread: once the read has gone on for `SLOW_AFTER` the block says that it is taking longer than expected and
//! has `Try again`, which lets the old read go and asks once more.

use super::{Phase, Room, StateBlock, Way, state_block};
use crate::theme::Theme;
use crate::widgets;
use gpui_kit::{Context, SharedString, Task};
use std::time::{Duration, Instant};

/// How long a read may go on before its place says so: a read of a disk that answers is over in a blink, and one that has taken this long is not about to end.
pub const SLOW_AFTER: Duration = Duration::from_secs(15);

/// What a read that is slow says, in the line under the sentence of its block.
pub const TAKING_LONGER: &str = tr_const!("Taking longer than expected");

/// When a read began, and the timer that draws its place again when `SLOW_AFTER` is up: a window that asks for less motion has no spinner to ask for frames, and a place that is
/// not touched would go on saying that it reads until something else drew it.
pub struct SlowWatch {
    since: Instant,
    _nudge: Task<()>,
}

impl SlowWatch {
    /// A read that begins now, for the place that `cx` is of. Keep it with the read, and let both go together.
    pub fn begin<T: 'static>(cx: &mut Context<T>) -> Self {
        let nudge = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SLOW_AFTER).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        });
        SlowWatch { since: widgets::now(), _nudge: nudge }
    }

    /// Whether the read has gone on for `SLOW_AFTER` or more.
    pub fn is_slow(&self) -> bool {
        widgets::now().saturating_duration_since(self.since) >= SLOW_AFTER
    }
}

/// The block of a place that is being read: its sentence and its spinner, and, once `watch` says the read is slow, the line that says so and the button that asks again (`again` is only
/// called then). A place that has no `SlowWatch` yet is a read that has just begun.
pub fn waiting_block(watch: Option<&SlowWatch>, room: Room, title: impl Into<SharedString>, again: impl FnOnce() -> Way, theme: &Theme) -> StateBlock {
    let block = state_block(Phase::Loading, room, title, theme);
    match watch {
        Some(watch) if watch.is_slow() => block.slow(tr!(TAKING_LONGER), again()),
        _ => block,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Body, RETRY};
    use super::*;

    fn read_that_began_now() -> SlowWatch {
        SlowWatch { since: widgets::now(), _nudge: Task::ready(()) }
    }

    fn again() -> Way {
        Way::retry("again", |_, _, _| {})
    }

    #[test]
    fn a_read_is_slow_when_fifteen_seconds_are_up_and_not_before() {
        let reading = read_that_began_now();
        assert!(!reading.is_slow(), "a read that has just begun is not slow");
        widgets::advance_clock(SLOW_AFTER - Duration::from_secs(1));
        assert!(!reading.is_slow(), "one second short of the time it is still waited for");
        widgets::advance_clock(Duration::from_secs(1));
        assert!(reading.is_slow(), "it is slow when the time is up");
    }

    #[test]
    fn the_block_of_a_read_that_is_slow_says_so_and_has_try_again_and_one_that_is_not_has_neither() {
        let theme = Theme::new(crate::theme::Appearance::Dark);
        let reading = read_that_began_now();
        let quick = waiting_block(Some(&reading), Room::Panel, "Reading", || panic!("no button is made for a read that is not slow"), &theme);
        assert!(matches!(quick.body, Body::Loading), "a read that is not slow is the plain loading block");
        let unknown = waiting_block(None, Room::Panel, "Reading", || panic!("no button is made before a read has begun"), &theme);
        assert!(matches!(unknown.body, Body::Loading), "so is a place that has not begun to read");
        widgets::advance_clock(SLOW_AFTER);
        let slow = waiting_block(Some(&reading), Room::Panel, "Reading", again, &theme);
        let Body::Slow { hint, way } = &slow.body else { panic!("a slow read has its own body") };
        assert_eq!((&**hint, way.label()), (TAKING_LONGER, RETRY), "it says so, and the one button asks again");
    }

    #[test]
    fn only_a_block_that_is_being_read_can_be_slow() {
        let theme = Theme::new(crate::theme::Appearance::Dark);
        let empty = state_block(Phase::Empty, Room::Panel, "Nothing", &theme).slow("later", again());
        assert!(matches!(empty.body, Body::Empty { .. }), "a place that has nothing to list is not made a read");
    }
}
