use crate::screen::attended_visual::plan::{Point, SurfaceRect, VisualAction};
use crate::screen::attended_visual::review::{Token, VisualReview};

pub struct Badge<'a> {
    pub token: Token,
    pub mode: &'static str,
    pub title: &'static str,
    pub approve: &'static str,
    pub reject: &'static str,
    pub summary: &'a str,
    pub action: VisualAction,
    pub crosshair: Point,
    pub end: Option<Point>,
    pub crop: SurfaceRect,
}

pub fn badge(review: &VisualReview, now_ms: u64) -> Option<Badge<'_>> {
    if !review.pending(now_ms) { return None; }
    Some(Badge {
        token: review.token(),
        mode: tr!("Non-AX surface mode"),
        title: match review.action() {
            VisualAction::Click { .. } => tr!("Visual click review"),
            VisualAction::DoubleClick { .. } => tr!("Visual double-click review"),
            VisualAction::Drag { .. } => tr!("Visual drag review"),
            VisualAction::TypeText { .. } => tr!("Insert text"),
            VisualAction::Key { .. } => tr!("Keys"),
            VisualAction::Scroll { .. } => tr!("Visual scroll review"),
            VisualAction::Hover { .. } => tr!("Hover"),
            VisualAction::Wait { .. } | VisualAction::Batch(_) => tr!("Approve visual action"),
        },
        approve: tr!("Approve visual action"),
        reject: tr!("Reject"),
        summary: review.summary(),
        action: review.action(),
        crosshair: review.target_point(),
        end: review.end_point(),
        crop: review.crop(),
    })
}
