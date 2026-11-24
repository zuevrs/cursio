//! A ring round the dot of a running row that says how far the agent has come (b3717, his A1065a-b; Cursor's `progressColorId` on the status dot of the leading icon
//! of an agent's row).
//!
//! What a row knows of how far an agent has come is one of two things. The first is the plan of the turn that goes on (`rail::Agent::plan`: the steps that are done of the steps
//! in all, where the agent has a Thread); it is what the agent itself means by its progress, so it is read first. The second is the number that the program of the pane writes
//! (`OSC 9;4`, `rail::progress_of`), for an agent that runs in a terminal. A row whose agent works or waits for the person wears the ring; one that is done or failed has the dot
//! alone, since the dot says how it ended, and a row that has neither a plan nor a number has the dot alone as it always had it.
//!
//! The ring begins at the top and goes clockwise, in the colour of the dot, over a fainter whole circle. It reaches round the dot beyond the dot's own box, so a row with a ring and
//! a row without take the same room and a number that comes does not move the words beside it. It is painted by hand, and says where it stood (`running-ring-N`).

use super::*;
use gpui_kit::{Bounds, Hsla, PathBuilder, Pixels, canvas, point};

/// The width of the dot that the ring goes round: the one of the row's second line.
pub(super) const DOT: f32 = 5.0;
/// The width of the box of the ring, the dot at its middle.
const RING: f32 = 11.0;
/// How thick the line of the ring is, in points.
const STROKE: f32 = 1.5;
/// How many straight pieces a whole turn of the ring is cut into.
const PIECES: usize = 48;

/// How far this agent has come, from 0 to 1, where its row is to say it: the plan if it has one, else the number of the program, and none for an agent that is done or failed.
pub(super) fn fraction(agent: &rail::Agent) -> Option<f32> {
    matches!(agent.look, rail::Look::Working | rail::Look::Waiting).then(|| fraction_of(agent.plan, rail::progress_of(&agent.key))).flatten()
}

/// The fraction of a plan (steps done, steps in all) or else of a program's number in percent. A plan with no steps says nothing; one that has gone past its end is the end, and so is
/// a number past a hundred.
pub(super) fn fraction_of(plan: Option<(usize, usize)>, percent: Option<u8>) -> Option<f32> {
    match (plan, percent) {
        (Some((done, total)), _) if total > 0 => Some(done.min(total) as f32 / total as f32),
        (_, Some(percent)) => Some(f32::from(percent.min(100)) / 100.0),
        _ => None,
    }
}

/// The points of the ring that has gone `fraction` of its turn, on a circle of radius one round the origin (y grows downward): from the top, clockwise. A whole turn ends where it began.
pub(super) fn arc(fraction: f32) -> Vec<(f32, f32)> {
    let fraction = fraction.clamp(0.0, 1.0);
    let pieces = ((PIECES as f32 * fraction).ceil() as usize).max(1);
    (0..=pieces)
        .map(|piece| {
            let angle = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * fraction * piece as f32 / pieces as f32;
            (angle.cos(), angle.sin())
        })
        .collect()
}

/// The dot of a row, with the ring round it where `fraction` says how far the agent has come. `ix` names the ring for the scripts.
pub(super) fn dot(colour: Hsla, fraction: Option<f32>, ix: usize) -> gpui_kit::AnyElement {
    let dot = widgets::dot(colour, DOT);
    let Some(fraction) = fraction else {
        return dot.into_any_element();
    };
    let out = -(RING - DOT) / 2.0;
    div()
        .relative()
        .flex_none()
        .child(dot)
        .child(
            canvas(|_, _, _| {}, move |bounds, (), window, _| {
                crate::probe::note(&format!("running-ring-{ix}"), bounds);
                paint(bounds, fraction, colour, window);
            })
            .absolute()
            .top(px(out))
            .left(px(out))
            .w(px(RING))
            .h(px(RING)),
        )
        .into_any_element()
}

/// Paints the whole circle faintly and, over it, the part that has been gone.
fn paint(bounds: Bounds<Pixels>, fraction: f32, colour: Hsla, window: &mut Window) {
    let radius = (f32::from(bounds.size.width.min(bounds.size.height)) - STROKE) / 2.0;
    let (cx, cy) = (f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0, f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0);
    for (part, ink) in [(1.0, colour.opacity(0.28)), (fraction, colour)] {
        if part <= 0.0 {
            continue;
        }
        let mut points = arc(part);
        let whole = part >= 1.0;
        if whole {
            points.pop();
        }
        if points.len() < 2 {
            continue;
        }
        let mut path = PathBuilder::stroke(px(STROKE));
        for (ix, (x, y)) in points.iter().enumerate() {
            let at = point(px(cx + radius * x), px(cy + radius * y));
            if ix == 0 {
                path.move_to(at);
            } else {
                path.line_to(at);
            }
        }
        if whole {
            path.close();
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
    }
}
