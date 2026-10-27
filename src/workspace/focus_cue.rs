//! The strip that comes to the pane that has the keyboard (t5, `build65_tabs_park_splits_dnd`; Tern's tnFocusIn, .26 s `--out`). When the keyboard
//! goes from one pane of a tab to another, a line in the colour of the keyboard's focus (`Theme::focus`) grows along the inside of the top edge of
//! the new pane, from the end that the old pane lies at (from the middle when it lies above or below), in `glide::FOCUS_STRIPE`, and then lets go: it
//! fades out over `FADE`, since the pane's own line, which is the one that stays, is as faint as it is meant to be. It is drawn over the panes as a
//! sibling of theirs, so the element of a pane is not touched. Tern's strip also shrinks away on the old pane; the old pane has no strip at rest
//! here, so there is nothing to shrink. Nothing is drawn where motion is not wanted, and in the stepped pictures (`CURSIO_MOTION=step`).

use super::*;
use crate::layout::Rect;
use std::time::{Duration, Instant};

/// How tall the strip is, in points, and how far apart two centres have to be (in points) for one pane to lie "to the side" of the other.
const HEIGHT: f32 = 2.0;
const SIDE: f32 = 4.0;
/// How long the strip takes to fade out once it has grown. Not a number of Tern's: its strip stays.
pub(super) const FADE: Duration = Duration::from_millis(240);

/// How long the whole cue lasts: the growing and the fading.
pub(super) fn run() -> Duration {
    glide::FOCUS_STRIPE.time + FADE
}

/// The end of the new pane's top edge that the strip starts at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// The old pane lies to the left: the strip grows from the left end (Tern's `go-r`).
    Left,
    /// The old pane lies to the right: it grows from the right end (`go-l`).
    Right,
    /// The old pane lies above or below it: it grows from the middle (`go-c`).
    Middle,
}

/// Where the strip starts, from where the old pane and the new one are.
pub(super) fn entry_of(old: Rect, new: Rect) -> Entry {
    let across = (new.x + new.w / 2.0) - (old.x + old.w / 2.0);
    if across > SIDE {
        Entry::Left
    } else if across < -SIDE {
        Entry::Right
    } else {
        Entry::Middle
    }
}

/// How far the strip has grown (0 to 1, eased) and how clear it is (1, then falling to 0 during `FADE`) `elapsed` after the keyboard moved.
pub(super) fn phases(elapsed: Duration) -> (f32, f32) {
    let grow = glide::FOCUS_STRIPE.time;
    let grown = glide::along(glide::FOCUS_STRIPE, elapsed.min(grow));
    let clear = if elapsed <= grow { 1.0 } else { (1.0 - (elapsed - grow).as_secs_f32() / FADE.as_secs_f32()).clamp(0.0, 1.0) };
    (grown, clear)
}

/// A strip that is on its way: which pane it comes to, from where, which run it is (it names the animation, so each handoff starts from its
/// beginning) and when it began, on the motion clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cue {
    pub(super) to: PaneId,
    pub(super) entry: Entry,
    run: u64,
    at: Instant,
}

/// What the window remembers between frames to tell that the keyboard moved: the pane that had it last, in which tab, and the strip that is on its way.
#[derive(Default)]
pub(super) struct FocusMemory {
    seen: Option<(u64, PaneId)>,
    runs: u64,
    cue: Option<Cue>,
}

impl FocusMemory {
    /// Looks at the tab in front once a frame: `focused` is the pane with the keyboard, `panes` are where the tab's panes are. The strip that is on
    /// its way, if there is one: one begins only when the keyboard goes from a pane to another of the SAME tab, both of which are drawn.
    pub(super) fn look(&mut self, tab: u64, focused: PaneId, panes: &[(PaneId, Rect)], now: Instant) -> Option<Cue> {
        let rect_of = |id: PaneId| panes.iter().find(|(pane, _)| *pane == id).map(|(_, rect)| *rect);
        let before = self.seen.replace((tab, focused));
        if before != Some((tab, focused)) {
            self.cue = None;
            if let Some((was_tab, was)) = before
                && was_tab == tab
                && let (Some(old), Some(new)) = (rect_of(was), rect_of(focused))
            {
                self.runs += 1;
                self.cue = Some(Cue { to: focused, entry: entry_of(old, new), run: self.runs, at: now });
            }
        }
        self.cue.filter(|cue| now.saturating_duration_since(cue.at) < run())
    }
}

/// The strip over the pane at `rect` (its place in the window), as it is at this moment of the cue. It stays between the corners of the card, a
/// point inside its top edge. A script knows it as `focus-stripe`.
pub(super) fn stripe(cue: Cue, rect: Rect, theme: Theme) -> gpui_kit::AnyElement {
    let (from, full) = (rect.x + CARD_RADIUS, (rect.w - 2.0 * CARD_RADIUS).max(0.0));
    let bar = probe::named(div().absolute().top(px(rect.y + 1.0)).h(px(HEIGHT)), || "focus-stripe".into());
    widgets::eased(widgets::moves(), bar, ("focus-stripe", cue.run), run(), move |bar: gpui_kit::Div, done| {
        let (grown, clear) = phases(run().mul_f32(done));
        let wide = full * grown;
        let left = match cue.entry {
            Entry::Left => from,
            Entry::Right => from + full - wide,
            Entry::Middle => from + (full - wide) / 2.0,
        };
        bar.left(px(left)).w(px(wide)).bg(theme.focus).opacity(clear)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn two_side_by_side() -> [(PaneId, Rect); 2] {
        [(1, Rect::new(0.0, 0.0, 400.0, 300.0)), (2, Rect::new(408.0, 0.0, 400.0, 300.0))]
    }

    #[test]
    fn the_strip_starts_at_the_end_that_the_old_pane_lies_at() {
        let [one, two] = two_side_by_side().map(|(_, rect)| rect);
        assert_eq!(entry_of(one, two), Entry::Left, "the keyboard came from the pane on the left");
        assert_eq!(entry_of(two, one), Entry::Right);
        // Above and below: the same middle, or nearly.
        let (top, bottom) = (Rect::new(0.0, 0.0, 800.0, 140.0), Rect::new(0.0, 148.0, 800.0, 140.0));
        assert_eq!(entry_of(top, bottom), Entry::Middle);
        assert_eq!(entry_of(Rect::new(0.0, 0.0, 400.0, 300.0), Rect::new(0.0, 0.0, 403.0, 300.0)), Entry::Middle, "a hair apart is the same middle");
    }

    #[test]
    fn it_grows_in_the_time_of_tern_and_then_fades_out() {
        assert_eq!(glide::FOCUS_STRIPE.time, ms(260));
        assert_eq!(phases(ms(0)), (0.0, 1.0));
        let (grown, clear) = phases(ms(260));
        assert_eq!((grown, clear), (1.0, 1.0), "it has grown the whole way when the .26 s are over, and is still clear");
        let (grown, clear) = phases(ms(260) + FADE / 2);
        assert_eq!(grown, 1.0);
        assert!((clear - 0.5).abs() < 1e-3, "half way through the fade: {clear}");
        assert_eq!(phases(run()), (1.0, 0.0));
        // It never goes back: each moment grows at least as far as the one before.
        let mut last = 0.0;
        for at in (0..=260).step_by(5) {
            let (grown, _) = phases(ms(at));
            assert!(grown >= last, "{at} ms: {grown} < {last}");
            last = grown;
        }
        // And most of the way is done early: the curve is Tern's `--out`.
        assert!(phases(ms(65)).0 > 0.5, "a quarter of the time is more than half the way: {}", phases(ms(65)).0);
    }

    #[test]
    fn a_strip_begins_when_the_keyboard_goes_to_another_pane_of_the_same_tab_and_is_over_in_its_time() {
        let (mut memory, start) = (FocusMemory::default(), Instant::now());
        let panes = two_side_by_side();
        assert_eq!(memory.look(7, 1, &panes, start), None, "the first look only sees where the keyboard is");
        assert_eq!(memory.look(7, 1, &panes, start + ms(50)), None, "nothing moved");
        let cue = memory.look(7, 2, &panes, start + ms(100)).expect("the keyboard went to the pane on the right");
        assert_eq!((cue.to, cue.entry), (2, Entry::Left));
        assert_eq!(memory.look(7, 2, &panes, start + ms(300)), Some(cue), "it is on its way");
        assert_eq!(memory.look(7, 2, &panes, start + ms(100) + run()), None, "and over");
        // The run is a new number each time, so that each handoff is an animation of its own.
        let back = memory.look(7, 1, &panes, start + ms(2000)).expect("and back again");
        assert_eq!((back.to, back.entry), (1, Entry::Right));
        assert_ne!(back.run, cue.run);
    }

    #[test]
    fn another_tab_a_pane_that_is_gone_and_a_pane_alone_have_no_strip() {
        let (mut memory, start) = (FocusMemory::default(), Instant::now());
        let panes = two_side_by_side();
        memory.look(7, 1, &panes, start);
        assert_eq!(memory.look(8, 2, &panes, start + ms(10)), None, "the tab in front is another: that is a tab changing, not the keyboard moving");
        assert_eq!(memory.look(8, 1, &panes, start + ms(20)).map(|cue| cue.to), Some(1), "within the tab, from the pane on the right to the one on the left");
        // A pane that was closed: the keyboard goes to the one that is left, and there is no old pane to come from.
        memory.look(9, 5, &panes, start + ms(30));
        assert_eq!(memory.look(9, 1, &panes[..1], start + ms(40)), None, "pane 5 is not drawn any more: the keyboard did not come from a pane that is there");
        // A pane alone is the only pane: the keyboard has nowhere to come from.
        assert_eq!(memory.look(9, 1, &panes[..1], start + ms(50)), None);
    }
}
