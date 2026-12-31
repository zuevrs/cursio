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

/// A visual approval can outlive the review. Carry only the real pointer,
/// never a batch, typed value, key, crop or review summary across that wait.
#[derive(Clone, Copy)]
pub struct Pointer {
    kind: super::hud::Action,
    rect: super::Rect,
    window: super::Rect,
}

impl Badge<'_> {
    pub fn pointer(&self, window: super::Rect) -> Option<Pointer> {
        use super::hud::Action;
        let action = match &self.action {
            VisualAction::Batch(batch) => batch.actions.iter().find(|step| matches!(step, VisualAction::Click { .. }
                | VisualAction::DoubleClick { .. } | VisualAction::Scroll { .. } | VisualAction::Drag { .. } | VisualAction::Hover { .. }))?,
            single => single,
        };
        let kind = match action {
            VisualAction::Click { .. } | VisualAction::DoubleClick { .. } => Action::Click,
            VisualAction::Scroll { .. } => Action::Scroll,
            VisualAction::Drag { .. } | VisualAction::Hover { .. } => Action::Point,
            _ => return None,
        };
        let (x, y) = self.crosshair;
        if !window.holds(x, y) { return None }
        Some(Pointer { kind, rect: super::Rect::new(x - 1.0, y - 1.0, 2.0, 2.0), window })
    }
}

impl super::Ui {
    pub fn note_visual_target(&mut self, stamp: (u64, u64), pointer: Pointer) {
        if self.control_stamp() == stamp && self.live().is_some_and(|live| live.frame == Some(pointer.window)) {
            self.note_target(pointer.kind, "", Some(pointer.rect), Some(pointer.window));
            self.touch();
        }
    }
}
