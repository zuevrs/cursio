use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceError {
    InvalidBatch, DeadlineExceeded, InvalidKeyboard, InvalidPoint, InvalidBounds, InvalidScale, InvalidFrame, InvalidScroll, InvalidAnnotation, TooManyShapes,
    CursioOwnWindow, PasswordFieldActive, OptInRequired, WindowGone, WindowMismatch, GenerationMismatch,
    FrameStale, DisplayChanged, ScaleChanged, BoundsMoved, NotForeground, TakeoverDetected, NotCalm,
    ReviewMismatch, ApprovalRequired, ReviewExpired, ReviewClosed, DriverUnavailable, TakeoverAfterDispatch, ViewChanged, DispatchUncertain,
}

use SurfaceError::*;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NormPoint {
    pub u: f64,
    pub v: f64,
}

impl NormPoint {
    pub fn check(self) -> Result<(), SurfaceError> {
        if (0.0..=1.0).contains(&self.u) && (0.0..=1.0).contains(&self.v) {
            Ok(())
        } else {
            Err(InvalidPoint)
        }
    }
}

/// Desktop points, top left origin. Secondary displays may have negative origins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl SurfaceRect {
    pub fn right(self) -> f64 { self.x + self.width }
    pub fn bottom(self) -> f64 { self.y + self.height }

    pub fn check(self) -> Result<(), SurfaceError> {
        if self.right().is_finite() && self.bottom().is_finite() && self.right() > self.x && self.bottom() > self.y {
            Ok(())
        } else {
            Err(InvalidBounds)
        }
    }

    pub fn point(self, pt: NormPoint) -> Result<Point, SurfaceError> {
        self.check()?;
        pt.check()?;
        Ok((self.x + pt.u * self.width, self.y + pt.v * self.height))
    }
}

pub type Point = (f64, f64);

#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceAnchor {
    pub window_id: u32,
    pub generation: String,
    pub frame_sha256: String,
    pub display_id: u32,
    pub scale_factor: f64,
    pub bounds: SurfaceRect,
}

pub fn valid_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

impl SurfaceAnchor {
    pub fn check(&self) -> Result<(), SurfaceError> {
        if self.window_id == 0 { return Err(WindowGone); }
        if self.generation.trim().is_empty() { return Err(GenerationMismatch); }
        if !valid_hash(&self.frame_sha256) { return Err(InvalidFrame); }
        if !self.scale_factor.is_finite() || self.scale_factor <= 0.0 { return Err(InvalidScale); }
        self.bounds.check()
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionBatch {
    pub actions: Vec<VisualAction>,
    pub deadline_ms: u64,
}

impl ActionBatch {
    pub const MAX_STEPS: usize = 20;
    pub const DEFAULT_MS: u64 = 30_000;

    pub fn checked(self) -> Result<Self, SurfaceError> {
        if !(1..=Self::MAX_STEPS).contains(&self.actions.len()) || !(100..=120_000).contains(&self.deadline_ms) {
            return Err(InvalidBatch);
        }
        let mut wait = 0;
        let mut actions = Vec::with_capacity(self.actions.len());
        for step in self.actions {
            if matches!(step, VisualAction::Batch(_)) { return Err(InvalidBatch); }
            let step = step.checked()?;
            if let VisualAction::Wait { ms } = step {
                wait += ms;
                if wait > 8000 { return Err(InvalidBatch); }
            }
            actions.push(step);
        }
        Ok(Self { actions, deadline_ms: self.deadline_ms })
    }

    /// The badge has room for 120 characters. Never let a caller hide a step behind free text.
    pub fn summary(&self) -> String {
        let mut counts = [0; 8];
        let mut wait = 0;
        let mut chars = 0;
        for action in &self.actions {
            let index = match action {
                VisualAction::Click { .. } => 0,
                VisualAction::DoubleClick { .. } => 1,
                VisualAction::Drag { .. } => 2,
                VisualAction::Scroll { .. } => 3,
                VisualAction::TypeText { text } => { chars += text.chars().count(); 4 }
                VisualAction::Key { .. } => 5,
                VisualAction::Wait { ms } => { wait += ms; 6 }
                VisualAction::Hover { .. } => 7,
                VisualAction::Batch(_) => unreachable!("checked batch"),
            };
            counts[index] += 1;
        }
        let labels = ["click", "double-click", "drag", "scroll", "type", "key", "wait", "hover"];
        let mut parts = Vec::new();
        for (i, count) in counts.into_iter().enumerate() {
            if count == 0 { continue; }
            let mut part = format!("{count}× {}", labels[i]);
            if i == 4 { part.push_str(&format!(" ({chars} chars)")); }
            if i == 6 { part.push_str(&format!(" ({wait} ms)")); }
            parts.push(part);
        }
        format!("{} steps · {}", self.actions.len(), parts.join(", "))
    }
}

#[derive(Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum VisualAction {
    Batch(ActionBatch),
    Wait { ms: u32 },
    Click { at: NormPoint },
    DoubleClick { at: NormPoint },
    Drag { from: NormPoint, to: NormPoint },
    Scroll { at: NormPoint, delta_y: i32 },
    TypeText { text: String },
    Key { key: String, #[serde(default)] modifiers: Vec<String> },
    Hover { at: NormPoint },
}

impl std::fmt::Debug for VisualAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Batch(_) => "Batch",
            Self::Wait { .. } => "Wait",
            Self::Click { .. } => "Click",
            Self::DoubleClick { .. } => "DoubleClick",
            Self::Drag { .. } => "Drag",
            Self::Scroll { .. } => "Scroll",
            Self::TypeText { .. } => "TypeText",
            Self::Key { .. } => "Key",
            Self::Hover { .. } => "Hover",
        })
    }
}

pub(super) const NAMED_KEYS: &[&str] = &[
    "enter", "tab", "escape", "backspace", "delete", "space", "left", "right", "up", "down",
    "home", "end", "pageup", "pagedown", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12",
];
pub(super) const MODIFIERS: &[&str] = &["cmd", "ctrl", "alt", "shift"];

pub(super) fn check_text(text: &str) -> Result<(), SurfaceError> {
    if text.is_empty() || text.chars().count() > 500 || text.chars().any(char::is_control) {
        return Err(InvalidKeyboard);
    }
    Ok(())
}

pub(super) fn check_key(key: &str, modifiers: &[String]) -> Result<(), SurfaceError> {
    if !NAMED_KEYS.contains(&key) && !(key.len() == 1 && (key.as_bytes()[0].is_ascii_lowercase() || key.as_bytes()[0].is_ascii_digit())) {
        return Err(InvalidKeyboard);
    }
    if modifiers.len() > MODIFIERS.len() || modifiers.iter().enumerate().any(|(i, m)|
        !MODIFIERS.contains(&m.as_str()) || modifiers[..i].contains(m)) {
        return Err(InvalidKeyboard);
    }
    let has = |name: &str| modifiers.iter().any(|m| m == name);
    if (has("cmd") && matches!(key, "q" | "l" | "r" | "tab" | "space" | "escape" | "d" | "x"))
        || (has("alt") && matches!(key, "f4" | "tab" | "escape" | "space"))
        || (has("ctrl") && (key == "escape" || (has("alt") && matches!(key, "delete" | "backspace")))) {
        return Err(InvalidKeyboard);
    }
    Ok(())
}

impl VisualAction {
    /// Every mutation needs a scoped successor. Only hover explicitly asks
    /// to see new pixels. Other steps return the new tree ticket.
    pub(in crate::screen) fn needs_readback(&self) -> bool {
        !matches!(self, Self::Wait { .. })
    }

    pub fn checked(mut self) -> Result<Self, SurfaceError> {
        match self {
            Self::Batch(batch) => return batch.checked().map(Self::Batch),
            Self::Wait { ms } => return Ok(Self::Wait { ms: ms.clamp(50, 3000) }),
            Self::TypeText { ref text } => check_text(text)?,
            Self::Key { ref mut key, ref mut modifiers } => {
                key.make_ascii_lowercase();
                if matches!(key.as_str(), "arrowleft" | "arrowright" | "arrowup" | "arrowdown") {
                    key.replace_range(..5, "");
                }
                for m in modifiers.iter_mut() { m.make_ascii_lowercase(); }
                check_key(key, modifiers)?;
                modifiers.sort_by_key(|m| MODIFIERS.iter().position(|name| *name == m.as_str()));
            }
            Self::Drag { from, to } => {
                from.check()?;
                to.check()?;
            }
            Self::Click { at } | Self::DoubleClick { at } | Self::Hover { at } => at.check()?,
            Self::Scroll { at, delta_y } => {
                at.check()?;
                if delta_y == 0 { return Err(InvalidScroll); }
                return Ok(Self::Scroll { at, delta_y: delta_y.clamp(-200, 200) });
            }
        }
        Ok(self)
    }

    pub fn points(&self, anchor: &SurfaceAnchor) -> Result<(Point, Option<Point>), SurfaceError> {
        match *self {
            Self::Batch(_) => Ok((resolve_point(anchor, NormPoint { u: 0.0, v: 0.0 })?,
                                  Some(resolve_point(anchor, NormPoint { u: 1.0, v: 1.0 })?))),
            Self::Wait { .. } |
            Self::TypeText { .. } | Self::Key { .. } => Ok((resolve_point(anchor, NormPoint { u: 0.5, v: 0.5 })?, None)),
            Self::Drag { from, to } => Ok((resolve_point(anchor, from)?, Some(resolve_point(anchor, to)?))),
            Self::Click { at } | Self::DoubleClick { at } | Self::Scroll { at, .. }
            | Self::Hover { at } => Ok((resolve_point(anchor, at)?, None)),
        }
    }
}

pub fn resolve_point(anchor: &SurfaceAnchor, pt: NormPoint) -> Result<Point, SurfaceError> {
    anchor.check()?;
    anchor.bounds.point(pt)
}

pub struct LiveSurface {
    pub current: Option<SurfaceAnchor>,
    pub is_cursio_window: bool,
    pub secure_input: bool,
    pub has_password_field: bool,
    pub visual_opt_in: bool,
    pub foreground: bool,
    pub takeover: bool,
    pub calm_ms: u64,
}

pub fn validate_anchor(expected: &SurfaceAnchor, live: &LiveSurface) -> Result<(), SurfaceError> {
    if live.is_cursio_window { return Err(CursioOwnWindow); }
    if live.secure_input || live.has_password_field { return Err(PasswordFieldActive); }
    if !live.visual_opt_in { return Err(OptInRequired); }
    let now = live.current.as_ref().ok_or(WindowGone)?;
    expected.check()?;
    now.check()?;
    if now.window_id != expected.window_id { return Err(WindowMismatch); }
    if now.generation != expected.generation { return Err(GenerationMismatch); }
    if now.frame_sha256 != expected.frame_sha256 { return Err(FrameStale); }
    if now.display_id != expected.display_id { return Err(DisplayChanged); }
    if now.scale_factor != expected.scale_factor { return Err(ScaleChanged); }
    let (a, b) = (expected.bounds, now.bounds);
    if [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height].iter().any(|d| d.abs() > 0.5) {
        return Err(BoundsMoved);
    }
    if !live.foreground { return Err(NotForeground); }
    if live.takeover { return Err(TakeoverDetected); }
    if live.calm_ms < 300 { return Err(NotCalm); }
    Ok(())
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    use VisualAction::Wait;

    #[test]
    fn step_and_wait_budgets_apply_after_clamping() {
        let batch = |actions| ActionBatch { actions, deadline_ms: 30_000 }.checked();
        for n in 0..=21 {
            assert_eq!(batch(vec![Wait { ms: 1 }; n]).is_ok(), (1..=20).contains(&n));
        }
        let plan = batch(vec![Wait { ms: 0 }, Wait { ms: u32::MAX }, Wait { ms: 3000 }, Wait { ms: 1950 }]).unwrap();
        assert_eq!(plan.actions, [Wait { ms: 50 }, Wait { ms: 3000 }, Wait { ms: 3000 }, Wait { ms: 1950 }]);
        let mut too_long = plan.actions.clone();
        too_long[3] = Wait { ms: 1951 };
        assert_eq!(batch(too_long), Err(InvalidBatch));
        assert_eq!(batch(vec![VisualAction::Batch(plan)]), Err(InvalidBatch));
    }
}
