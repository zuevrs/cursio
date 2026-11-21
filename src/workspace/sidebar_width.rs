//! The window that follows the tab list's width (`window_follows_list`, his A1046a; off unless the file says on). With the switch on, a list that is put away takes its width off the window, so that the panes
//! keep the width they had, and a list that comes back gives that width again. With it off, the default, the window is never resized for the list and the panes take the room it leaves.
//!
//! What counts as the list going: its width in the layout falls to nothing while a person has asked for that (`Workspace.sidebar.away`: its button, the palette, the View menu or a swipe put it away; or `tabs_hide`
//! is `auto` or `hidden`, so that it leaves the layout and comes over the panes as a drawer). A list that leaves because the tabs went to the strip, or because the window was made too narrow for it, takes
//! nothing, and a drawer that comes over the panes changes no width at all. What comes back is what went: the window as it is then plus what was taken.
//!
//! The numbers are 720 and 480 points (the least width of the window with the list shown and with it away), 64 points (a window that near the width of its screen is left as it is) and the list's own width. How much
//! the window narrows is the list's width, but never so far that the window would be under 480 points or under 720 points less the list's width (`taken_by`); a window that is full screen or maximised is never
//! resized, and growing never takes the window past the width of its screen. The window has no call for a least size after it is open (`window_min_size` of `app.rs` stays 560 by 360), so the two floors are what
//! this file asks for, not what the system enforces: a window that a hand makes narrower is the hand's.
//!
//! The one call is made in the frame, once for each frame, with the list's width in the layout (`Workspace::render`, after `follow_sidebar`): the frame is where every way of putting the list away meets. The state
//! it keeps between frames is the window's own (`Window::use_keyed_state`), so that `Workspace` has no field for it.

use super::*;

/// The least width of the window, in points, with the list shown.
pub(super) const FLOOR_SHOWN: f32 = 720.0;
/// The least width of the window, in points, with the list away.
pub(super) const FLOOR_AWAY: f32 = 480.0;
/// A window within this many points of the width of its screen is left as it is.
pub(super) const NEAR_SCREEN: f32 = 64.0;

/// What is kept between one frame and the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Kept {
    /// How wide the list was in the frame before, in design points: none before the first frame.
    laid: Option<f32>,
    /// What the window gave back when the list went, in points, and what it was wide before that. Nothing taken is 0.
    taken: f32,
    from: f32,
}

/// How many points a window `window` wide gives back when a list `list` wide goes: the list's width, but not so much that the window is left under 480 points or under 720 points less the list's width.
pub(super) fn taken_by(window: f32, list: f32) -> f32 {
    let least = FLOOR_AWAY.max(FLOOR_SHOWN - list);
    list.min(window - least).max(0.0)
}

/// How wide the window is made when the list comes back and `taken` points were taken: as wide as it is plus what was taken, and no wider than its screen (nothing when the screen is not known).
pub(super) fn grown_to(window: f32, taken: f32, screen: Option<f32>) -> f32 {
    let wide = window + taken;
    screen.map_or(wide, |screen| wide.min(screen.max(window)))
}

/// Whether the window is left as it is: full screen, maximised, or within 64 points of the width of its screen.
pub(super) fn left_alone(window: f32, screen: Option<f32>, full_screen: bool, maximised: bool) -> bool {
    full_screen || maximised || screen.is_some_and(|screen| window >= screen - NEAR_SCREEN)
}

impl Workspace {
    /// Looked at in each frame with the width the list has in the layout (in design points; nothing where there is no list): the window is asked for another width when the list went or came back and the switch is on.
    pub(super) fn keep_work_width(&mut self, list: f32, window: &mut Window, cx: &mut Context<Self>) {
        let held = window.use_keyed_state("window-follows-list", cx, |_, _| Kept::default());
        let mut kept = *held.read(cx);
        let was = kept.laid.replace(list);
        let height = window.bounds().size.height;
        let ask = self.width_asked(was, list, &mut kept, window, cx);
        if *held.read(cx) != kept {
            held.update(cx, |held, _| *held = kept);
        }
        if let Some(width) = ask {
            window.resize(gpui_kit::size(gpui_kit::px(width), height));
        }
    }

    /// The width the window is asked for in this frame, if any; `kept` is what is remembered for the next.
    fn width_asked(&self, was: Option<f32>, list: f32, kept: &mut Kept, window: &Window, cx: &gpui_kit::App) -> Option<f32> {
        // The switch is off, or the tabs are along the top: nothing is asked, and what an earlier list took is forgotten (the window is as it is).
        if !self.config.window_follows_list || !self.vertical() {
            kept.taken = 0.0;
            return None;
        }
        let was = was?;
        let width = f32::from(window.bounds().size.width);
        let screen = window.display(cx).map(|display| f32::from(display.visible_bounds().size.width));
        let alone = left_alone(width, screen, window.is_fullscreen(), window.is_maximized());
        if was > 0.0 && list <= 0.0 && kept.taken <= 0.0 && (self.sidebar.away || self.tabs_hide_on()) {
            let take = taken_by(width, crate::scale::lens(was));
            if alone || take < 0.5 {
                return None;
            }
            *kept = Kept { taken: take, from: width, ..*kept };
            return Some(width - take);
        }
        if was <= 0.0 && list > 0.0 && kept.taken > 0.0 {
            let (taken, from) = (kept.taken, kept.from);
            kept.taken = 0.0;
            if alone {
                return None;
            }
            // A list that comes back before the window has taken the narrower width that was asked (the system makes it a moment later) takes that ask back whole.
            if (width - from).abs() < 0.5 {
                return Some(from);
            }
            return Some(grown_to(width, taken, screen));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_takes_its_whole_width_off_a_wide_window() {
        assert_eq!(taken_by(1000.0, 240.0), 240.0);
        assert_eq!(taken_by(720.0, 240.0), 240.0, "720 less the list is 480: the window ends at the floor, not under it");
    }

    #[test]
    fn a_narrow_window_gives_back_only_what_keeps_it_at_the_floors() {
        assert_eq!(taken_by(600.0, 240.0), 120.0, "600 and 240: the window ends at 480");
        assert_eq!(taken_by(500.0, 240.0), 20.0);
        assert_eq!(taken_by(480.0, 240.0), 0.0, "at the floor already: nothing is taken");
        assert_eq!(taken_by(300.0, 240.0), 0.0, "under the floor: never narrower, never a negative number");
    }

    #[test]
    fn a_wide_list_leaves_the_window_at_480_and_not_at_720_less_the_list() {
        assert_eq!(taken_by(1000.0, 400.0), 400.0, "the window ends at 600");
        assert_eq!(taken_by(700.0, 400.0), 220.0, "480 is the floor: 720 less 400 is only 320");
        assert_eq!(taken_by(1000.0, 0.0), 0.0, "no list, nothing to take");
    }

    #[test]
    fn a_list_that_comes_back_gives_what_was_taken_and_no_more_than_the_screen_has() {
        assert_eq!(grown_to(760.0, 240.0, Some(1920.0)), 1000.0);
        assert_eq!(grown_to(1800.0, 240.0, Some(1920.0)), 1920.0, "no wider than the screen");
        assert_eq!(grown_to(2000.0, 240.0, Some(1920.0)), 2000.0, "a window already wider than the screen is not made narrower by it");
        assert_eq!(grown_to(760.0, 240.0, None), 1000.0, "a screen that is not known sets no limit");
    }

    #[test]
    fn a_window_that_is_full_screen_maximised_or_near_its_screen_is_left_as_it_is() {
        assert!(left_alone(800.0, Some(1920.0), true, false), "full screen");
        assert!(left_alone(800.0, Some(1920.0), false, true), "maximised");
        assert!(left_alone(1856.0, Some(1920.0), false, false), "64 points short of the screen is near it");
        assert!(!left_alone(1855.0, Some(1920.0), false, false));
        assert!(!left_alone(1900.0, None, false, false), "a screen that is not known is nothing to be near");
    }
}
