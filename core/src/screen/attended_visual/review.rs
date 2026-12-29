use super::plan::*;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token(u64);

#[derive(PartialEq)]
enum State { Pending, Approved, Closed }

/// Kept by the host. A badge can copy the token but cannot change the approved plan.
pub struct VisualReview {
    token: Token,
    state: State,
    anchor: SurfaceAnchor,
    action: VisualAction,
    summary: String,
    target_point: Point,
    end_point: Option<Point>,
    crop: SurfaceRect,
    deadline_ms: u64,
}

impl VisualReview {
    pub fn prepare(anchor: SurfaceAnchor, action: VisualAction, summary: &str) -> Result<Self, SurfaceError> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let action = action.checked()?;
        let (target_point, end_point) = action.points(&anchor)?;
        let (x, y) = target_point;
        let (ex, ey) = end_point.unwrap_or(target_point);
        let bounds = anchor.bounds;
        let left = (x.min(ex) - 80.0).max(bounds.x);
        let top = (y.min(ey) - 60.0).max(bounds.y);
        let crop = SurfaceRect {
            x: left, y: top,
            width: (x.max(ex) + 80.0).min(bounds.right()) - left,
            height: (y.max(ey) + 60.0).min(bounds.bottom()) - top,
        };
        let (summary, crop) = match &action {
            VisualAction::TypeText { text } => (format!("{} · {}", tr!("Characters"), text.chars().count()), bounds),
            VisualAction::Hover { at } => (format!("{:.1}% × {:.1}%", at.u * 100.0, at.v * 100.0), crop),
            VisualAction::Key { key, modifiers } => {
                let chord = modifiers.iter().chain(std::iter::once(key)).cloned().collect::<Vec<_>>().join("+");
                (chord, bounds)
            }
            _ => (crate::graphemes::head(summary, 120).to_owned(), crop),
        };
        crop.check()?;
        Ok(Self {
            token: Token(NEXT.fetch_add(1, Ordering::Relaxed)), state: State::Pending, anchor, action,
            summary, target_point, end_point, crop,
            deadline_ms: now_ms() + 30_000,
        })
    }

    pub fn token(&self) -> Token { self.token }
    pub fn action(&self) -> VisualAction {
        match &self.action {
            VisualAction::TypeText { .. } => VisualAction::TypeText { text: String::new() },
            VisualAction::Batch(batch) => VisualAction::Batch(ActionBatch {
                actions: batch.actions.iter().map(|step| match step {
                    VisualAction::TypeText { .. } => VisualAction::TypeText { text: String::new() },
                    other => other.clone(),
                }).collect(),
                deadline_ms: batch.deadline_ms,
            }),
            action => action.clone(),
        }
    }
    pub(super) fn payload(&self) -> &VisualAction { &self.action }
    pub fn summary(&self) -> &str { &self.summary }
    pub fn target_point(&self) -> Point { self.target_point }
    pub fn end_point(&self) -> Option<Point> { self.end_point }
    pub fn crop(&self) -> SurfaceRect { self.crop }
    pub fn deadline_ms(&self) -> u64 { self.deadline_ms }
    pub fn is_expired(&self, now_ms: u64) -> bool { now_ms >= self.deadline_ms }
    pub fn pending(&self, now_ms: u64) -> bool { self.state == State::Pending && !self.is_expired(now_ms) }

    fn check(&self, token: Token) -> Result<(), SurfaceError> {
        if token != self.token { return Err(SurfaceError::ReviewMismatch); }
        if self.state == State::Closed { return Err(SurfaceError::ReviewClosed); }
        Ok(())
    }

    pub fn approve(&mut self, token: Token, now_ms: u64) -> Result<(), SurfaceError> {
        self.check(token)?;
        if self.is_expired(now_ms) {
            self.state = State::Closed;
            return Err(SurfaceError::ReviewExpired);
        }
        if self.state != State::Pending { return Err(SurfaceError::ReviewClosed); }
        self.state = State::Approved;
        Ok(())
    }

    pub fn reject(&mut self, token: Token) -> Result<(), SurfaceError> {
        self.check(token)?;
        self.state = State::Closed;
        Ok(())
    }

    pub(super) fn consume_approved(&mut self, token: Token, anchor: &SurfaceAnchor, action: &VisualAction, now_ms: u64)
        -> Result<(), SurfaceError>
    {
        self.check(token)?;
        if self.state != State::Approved { return Err(SurfaceError::ApprovalRequired); }
        self.state = State::Closed;
        if self.is_expired(now_ms) { return Err(SurfaceError::ReviewExpired); }
        if *anchor != self.anchor || action != &self.action { return Err(SurfaceError::ReviewMismatch); }
        Ok(())
    }
}
