//! Where things are, when the monitors differ.
//!
//! Everything here is in physical pixels of the virtual screen, which is what UI Automation and the window calls say when the program counts per monitor. The origin is
//! the corner of the main monitor, so a monitor to the left or above has negative numbers, and two monitors may have different scales: a window that is 800 points wide is
//! 1200 pixels on a monitor at 150 percent and 800 on one at 100. The agent is told places in the window's own points (the pixels divided by the window's scale, from
//! its top left corner), so that what it reads does not depend on the monitor; the host is told pixels and the monitor, which is what it draws a frame with.
//!
//! The geometry of a tree is kept with it. A window that moved, was resized, went to a monitor of another scale, or a monitor that came or went, changes every number in
//! the tree, so a tree that was read before is not used after.

use super::backend::{Backend, Monitor, Rect, WindowFacts};
use super::wire::Refusal;

/// The dots per inch of a scale of 100 percent.
const BASE_DPI: f64 = 96.0;

/// The dots per inch that are believed: 50 percent to 1000 percent. Anything else is a call that failed.
const DPI_RANGE: std::ops::RangeInclusive<u32> = 48..=960;

/// The most monitors that are believed to be there.
const MOST_MONITORS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Geometry {
    pub window: Rect,
    pub dpi: u32,
    pub layout: Vec<Monitor>,
}

impl Geometry {
    /// The window's place among the monitors, or why it has none that can be used.
    pub(super) fn of(window: &WindowFacts, layout: Vec<Monitor>) -> Result<Geometry, Refusal> {
        if !believed_dpi(window.dpi) {
            return Err(Refusal::new("dpi_unknown", "Windows could not read the window scale. Wait for the display change to finish and resume"));
        }
        if !sane(&layout) {
            return Err(Refusal::new("screen_layout", "The display layout is ambiguous. Check the monitors and their scales, then resume"));
        }
        // Enumeration order is not part of the virtual desktop.
        let mut layout = layout;
        layout.sort_by_key(|monitor| monitor.id);
        let geometry = Geometry { window: window.rect, dpi: window.dpi, layout };
        if !addressable(window.rect) || geometry.monitor().is_none() {
            return Err(Refusal::new("off_screen", "Move the window onto a connected display and resume"));
        }
        Ok(geometry)
    }

    /// The monitor that holds most of the window. When two hold the same, the one with the lower number.
    pub(super) fn monitor(&self) -> Option<&Monitor> {
        self.layout
            .iter()
            .filter_map(|monitor| monitor.rect.intersect(&self.window).map(|part| (part.area(), monitor)))
            .max_by(|(a, one), (b, other)| a.cmp(b).then(other.id.cmp(&one.id)))
            .map(|(_, monitor)| monitor)
    }

    /// How many pixels are a point in this window.
    pub(super) fn scale(&self) -> f64 {
        f64::from(self.dpi) / BASE_DPI
    }

    /// A rectangle of pixels as the window's own points from its top left corner, to a tenth.
    pub(super) fn points(&self, rect: Rect) -> [f64; 4] {
        let scale = self.scale();
        self.window.relative_points(rect, scale)
    }

    /// What a person sees of `rect`, when they see most of it: at least half of it is inside the window's frame and on a monitor. A person who is asked to approve an
    /// element has to see it, and an element that is mostly cut off by the frame, or lies in the gap between two monitors, is not seen.
    pub(super) fn visible(&self, rect: Rect) -> Option<Seen> {
        if !addressable(rect) { return None }
        let frame = rect.intersect(&self.window)?;
        let parts: Vec<Rect> = self.layout.iter().filter_map(|monitor| monitor.rect.intersect(&frame)).collect();
        let seen: i128 = parts.iter().map(|part| i128::from(part.area())).sum();
        let seen = seen.min(i128::from(frame.area()));
        (seen * 2 >= i128::from(rect.area())).then_some(Seen { frame, parts })
    }
}

/// Whether a number of dots per inch is one to believe.
pub(super) fn believed_dpi(dpi: u32) -> bool {
    DPI_RANGE.contains(&dpi)
}

/// Cursio counts in the real pixels of every monitor: otherwise no place that Windows tells is the place that it is.
pub(super) fn counted(backend: &impl Backend) -> Result<(), Refusal> {
    if backend.dpi_aware() {
        return Ok(());
    }
    Err(Refusal::new("dpi_unaware", "Cursio does not count in the real pixels of every monitor, so places on the screen are not true"))
}

// A hit test takes signed coordinates. A saturated far edge would sample
// a different pixel, even if the area calculation itself fits in i64.
fn addressable(rect: Rect) -> bool {
    !rect.is_empty() && rect.right() <= i64::from(i32::MAX) && rect.bottom() <= i64::from(i32::MAX)
}

/// Monitors that can be: each has a size and a number of its own, and none lies over another. Where they would, one place could be counted twice, or be on two monitors
/// at once, and a person could be shown less than the half that they are told they see.
pub(super) fn sane(layout: &[Monitor]) -> bool {
    layout.len() <= MOST_MONITORS
        && layout.iter().enumerate().all(|(at, monitor)| {
            monitor.id != 0
                && believed_dpi(monitor.dpi)
                && addressable(monitor.rect)
                && layout[..at].iter().all(|before| before.id != monitor.id && before.rect.intersect(&monitor.rect).is_none())
        })
}

/// What is seen of an element: the part of it that is inside its window's frame (what the person is shown a frame around), and the pieces of that part that are on a
/// monitor (what is checked to be the window's, not another's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    pub frame: Rect,
    pub parts: Vec<Rect>,
}

#[cfg(test)]
#[path = "../attended_proof/windows_surface_tests.rs"]
mod surface_tests;
