//! Layout for the attended window's passive pointer. The controller supplies the
//! window and the element together. Never substitute the desktop for either.
use crate::screen::attended_ui::{self as share, Rect};

#[cfg(feature = "gui")]
mod panel;
#[cfg(feature = "gui")]
pub(crate) use panel::draw;

// Resolve against the live lease on every draw, including redraws of a
// previously opened display. Approval and work marks keep their own path.
pub(crate) fn panel_mark(ui: &share::Ui) -> Option<(&share::Highlight, Option<share::Rect>)> {
    let live = ui.live()?;
    let mark = live.marking.as_ref()?;
    match ui.point_area {
        share::PointArea::Standard => Some((mark, None)),
        share::PointArea::Window(area) if live.asking.is_none() && live.paused.is_none() => {
            target(area, mark.rect)?;
            Some((mark, Some(area)))
        }
        _ => None,
    }
}

pub(crate) struct Guide {
    pub ring: Rect,
    pub card: Option<Rect>,
}

fn valid(rect: Rect) -> bool {
    rect.w > 0.0 && rect.h > 0.0
        && [rect.x, rect.y, rect.w, rect.h, rect.right(), rect.bottom()].into_iter().all(f64::is_finite)
        && rect.right() > rect.x && rect.bottom() > rect.y
}

pub(crate) fn target(window: Rect, element: Rect) -> Option<Rect> {
    if !valid(window) || !valid(element) {
        return None;
    }
    element.within(&window).filter(|rect| valid(*rect))
}

/// Work in display-local points. Intersect before expanding the border so
/// even a control flush against the window edge has an inset stroke there.
pub(crate) fn layout(window: Rect, element: Rect, display: Rect, gap: f64) -> Option<Guide> {
    // Pixels are ultimately f32 in GPUI. Inset fractional edges before
    // conversion so a border cannot round out onto the neighbour.
    let visible = target(display, window)?;
    let x = visible.x.ceil();
    let y = visible.y.ceil();
    let area = Rect::new(x, y, visible.right().floor() - x, visible.bottom().floor() - y);
    let hit = target(area, element)?;
    let ring = target(area, Rect::new(hit.x - gap, hit.y - gap, hit.w + gap * 2.0, hit.h + gap * 2.0))?;
    let card = beside(area, ring);
    Some(Guide { ring, card })
}

/// Prefer a single line above or below the control. A tall control may
/// leave room only at its sides. Keep the ring alone if none is readable.
fn beside(area: Rect, ring: Rect) -> Option<Rect> {
    const HEIGHT: f64 = 40.0;
    const GAP: f64 = 6.0;
    let width = area.w.min(260.0);
    let x = ring.x.min(area.right() - width);
    let y = ring.y.min(area.bottom() - HEIGHT);
    let right = ring.right() + GAP;
    let left = ring.x - GAP;
    let left_width = width.min(left - area.x);
    [
        Rect::new(x, ring.bottom() + GAP, width, HEIGHT),
        Rect::new(x, ring.y - GAP - HEIGHT, width, HEIGHT),
        Rect::new(right, y, width.min(area.right() - right), HEIGHT),
        Rect::new(left - left_width, y, left_width, HEIGHT),
    ]
    .into_iter()
    .find(|card| {
        card.w >= 116.0 && card.x >= area.x && card.y >= area.y
            && card.right() <= area.right() && card.bottom() <= area.bottom()
            && card.within(&ring).is_none()
    })
}

/// Accessibility names are data, even when they contain line breaks or
/// direction overrides. Never show an agent-supplied action as an instruction.
pub(crate) fn hint(label: &str) -> String {
    let mut line = String::new();
    let mut space = false;
    for ch in label.chars() {
        if ch.is_control() || ch.is_whitespace() || matches!(ch, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            space = !line.is_empty();
        } else {
            if space {
                line.push(' ');
                space = false;
            }
            line.push(ch);
        }
    }
    line
}

#[cfg(test)]
mod tests;
