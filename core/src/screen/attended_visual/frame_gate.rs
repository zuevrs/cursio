//! A lossy comparison can stop an approved batch. Approval still binds the exact PNG.
use super::plan::{LiveSurface, SurfaceAnchor, SurfaceError, validate_anchor};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

const WIDTH: usize = 256;
const HEIGHT: usize = 160;
const CELLS: usize = WIDTH * HEIGHT;
type ObserveToken = u128;

fn token(value: impl Hash) -> ObserveToken {
    let half = |domain: u8| {
        let mut hash = DefaultHasher::new();
        domain.hash(&mut hash);
        value.hash(&mut hash);
        u128::from(hash.finish())
    };
    (half(0) << 64) | half(1)
}

pub struct LumaFrame {
    metadata: ObserveToken,
    grid: Vec<u8>,
}

impl LumaFrame {
    pub(super) fn surface(anchor: &SurfaceAnchor, w: u32, h: u32, rgba: &[u8]) -> Option<Self> {
        let b = anchor.bounds;
        let geometry = [b.x, b.y, b.width, b.height, anchor.scale_factor].map(f64::to_bits);
        Self::new((anchor.window_id, anchor.display_id, &anchor.generation, geometry), w, h, rgba)
    }

    pub fn new(context: impl Hash, w: u32, h: u32, rgba: &[u8]) -> Option<Self> {
        let (w, h) = (w as usize, h as usize);
        if w == 0 || h == 0 || w.checked_mul(h)?.checked_mul(4)? != rgba.len() { return None; }
        // Cover every source pixel, including the last partial bin. Small images repeat samples.
        let span = |i: usize, n: usize, size: usize| {
            let start = i * size / n;
            start..((i + 1) * size / n).max(start + 1)
        };
        let mut grid = Vec::with_capacity(CELLS);
        for y in 0..HEIGHT {
            let rows = span(y, HEIGHT, h);
            for x in 0..WIDTH {
                let cols = span(x, WIDTH, w);
                let count = (rows.len() * cols.len()) as u64;
                let mut sum = 0u64;
                for row in rows.clone() {
                    let offset = row * w;
                    let bytes = &rgba[4 * (offset + cols.start)..4 * (offset + cols.end)];
                    for &[r, g, b, _] in bytes.as_chunks::<4>().0 {
                        sum += 77 * u64::from(r) + 150 * u64::from(g) + 29 * u64::from(b);
                    }
                }
                grid.push(((sum + count * 128) / (count * 256)) as u8);
            }
        }
        Some(Self { metadata: token((context, w, h)), grid })
    }
}

#[derive(Debug, PartialEq)]
pub enum FrameDiff {
    Unchanged,
    CursorFlickerOnly,
    MeaningfulChange {
        dirty_cells: usize,
        changed_ratio: f64,
        // Left, top, width and height in grid cells.
        dirty_box: (usize, usize, usize, usize),
    },
}

/// No comparison is reported when either observation is missing.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenDelta {
    Changed,
    NoChange,
}

impl From<FrameDiff> for ScreenDelta {
    fn from(diff: FrameDiff) -> Self {
        match diff {
            FrameDiff::MeaningfulChange { .. } => Self::Changed,
            FrameDiff::Unchanged | FrameDiff::CursorFlickerOnly => Self::NoChange,
        }
    }
}

#[derive(Clone, Default)]
pub struct FrameGate {
    latest: Option<Arc<LumaFrame>>,
    observation_id: String,
    delta: Option<ScreenDelta>,
}

impl FrameGate {
    /// Compare the full-resolution target before considering any window-wide
    /// exception. Downsampling can hide a one-pixel change under a pointer.
    pub(in crate::screen) fn check_step(original: &[u8], next: &[u8], action: &super::plan::VisualAction,
        anchor: &SurfaceAnchor, advancing: bool, editing: bool) -> Result<(), SurfaceError>
    {
        if original == next { return Ok(()) }
        let (w, h, old) = super::pixels(original).ok_or(SurfaceError::InvalidFrame)?;
        let (nw, nh, new) = super::pixels(next).ok_or(SurfaceError::InvalidFrame)?;
        if (w, h) != (nw, nh) { return Err(SurfaceError::ViewChanged) }
        Self::check_pixels((w, h), &old, &new, action, anchor, advancing, editing)
    }

    fn check_pixels((w, h): (u32, u32), old: &[u8], new: &[u8], action: &super::plan::VisualAction,
        anchor: &SurfaceAnchor, advancing: bool, editing: bool) -> Result<(), SurfaceError>
    {
        use super::plan::VisualAction::*;
        let pins = match action {
            Drag { from, to } => [Some(*from), Some(*to)],
            Click { at } | DoubleClick { at } | Scroll { at, .. } | Hover { at } => [Some(*at), None],
            _ => [None, None],
        };
        let sx = f64::from(w) / anchor.bounds.width;
        let sy = f64::from(h) / anchor.bounds.height;
        let (mut left, mut top, mut right, mut bottom, mut count) = (w, h, 0, 0, 0u64);
        for (i, (a, b)) in old.chunks_exact(4).zip(new.chunks_exact(4)).enumerate() {
            if a == b { continue }
            let (x, y) = (i as u32 % w, i as u32 / w);
            if pins.iter().flatten().any(|p| {
                (f64::from(x) - p.u * f64::from(w)).abs() <= (12. * sx).max(3.)
                    && (f64::from(y) - p.v * f64::from(h)).abs() <= (12. * sy).max(3.)
            }) { return Err(SurfaceError::ViewChanged) }
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
            count += 1;
        }
        // After a completed step the broader page check runs separately.
        if count == 0 || advancing { return Ok(()) }
        let (width, height) = (right + 1 - left, bottom + 1 - top);
        let caret = editing && pins[0].is_some() && f64::from(width) <= (2. * sx).ceil()
            && height >= 5 * width && (6. * sy..=36. * sy).contains(&f64::from(height))
            && count == u64::from(width) * u64::from(height);
        if caret { Ok(()) } else { Err(SurfaceError::FrameStale) }
    }

    /// Only a completed step may advance the pixel baseline. Keep the original
    /// geometry throughout the batch so small movements cannot accumulate.
    pub(super) fn after_step(anchor: &SurfaceAnchor, sample: &LiveSurface) -> Result<SurfaceAnchor, SurfaceError> {
        let mut next = anchor.clone();
        next.frame_sha256.clone_from(&sample.current.as_ref().ok_or(SurfaceError::WindowGone)?.frame_sha256);
        validate_anchor(&next, sample)?;
        Ok(next)
    }

    /// Compare to the approved view throughout the batch. Successive small
    /// redraws must not gradually replace the entire coordinate system.
    pub(in crate::screen) fn check_view(original: &LumaFrame, anchor: &SurfaceAnchor, png: &[u8]) -> Result<(), SurfaceError> {
        let (w, h, rgba) = super::pixels(png).ok_or(SurfaceError::InvalidFrame)?;
        let frame = LumaFrame::surface(anchor, w, h, &rgba).ok_or(SurfaceError::InvalidFrame)?;
        Self::same_view(original, &frame)
    }

    fn same_view(original: &LumaFrame, next: &LumaFrame) -> Result<(), SurfaceError> {
        if let FrameDiff::MeaningfulChange { changed_ratio, dirty_box: (_, _, w, h), .. } = Self::compare(original, next) {
            // A line of typing and a focus outline are local. A replacement
            // page can be mostly whitespace with text spread across the view.
            if changed_ratio >= 0.12 || (changed_ratio >= 0.035 && w >= WIDTH / 2 && h >= HEIGHT / 3) {
                return Err(SurfaceError::ViewChanged);
            }
        }
        Ok(())
    }

    pub fn compare(prev: &LumaFrame, next: &LumaFrame) -> FrameDiff {
        if prev.metadata != next.metadata {
            return FrameDiff::MeaningfulChange { dirty_cells: CELLS, changed_ratio: 1.0, dirty_box: (0, 0, WIDTH, HEIGHT) };
        }
        if prev.grid == next.grid { return FrameDiff::Unchanged; }
        let (mut left, mut top, mut right, mut bottom) = (WIDTH, HEIGHT, 0, 0);
        let mut dirty_cells = 0;
        for (i, (a, b)) in prev.grid.iter().zip(&next.grid).enumerate() {
            if a == b { continue; }
            dirty_cells += 1;
            let (x, y) = (i % WIDTH, i / WIDTH);
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = y + 1;
        }
        let (width, height) = (right - left, bottom - top);
        let changed_ratio = dirty_cells as f64 / CELLS as f64;
        if width <= 6 && height <= 24 && width <= height && changed_ratio < 0.005 {
            FrameDiff::CursorFlickerOnly
        } else {
            FrameDiff::MeaningfulChange { dirty_cells, changed_ratio, dirty_box: (left, top, width, height) }
        }
    }

    pub(in crate::screen) fn latest(&self) -> Option<&Arc<LumaFrame>> { self.latest.as_ref() }

    pub fn delta(&self) -> Option<ScreenDelta> { self.delta }

    /// Keep a stable progress key through blinks. A missing or stale client ID always gets pixels.
    pub fn observe(&mut self, next: LumaFrame, since: Option<&str>) -> (&str, bool) {
        self.delta = self.latest.as_ref().map(|prev| Self::compare(prev, &next).into());
        let changed = self.delta != Some(ScreenDelta::NoChange);
        if changed {
            self.observation_id = format!("{:032x}", token((next.metadata, &next.grid)));
        }
        self.latest = Some(Arc::new(next));
        (&self.observation_id, !changed && since == Some(self.observation_id.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::session::tests::anchor;

    #[test]
    fn only_a_caret_outside_both_endpoints_can_change_before_dispatch() {
        use super::super::plan::{NormPoint, VisualAction};
        let mut a = anchor();
        a.bounds.width = 200.;
        a.bounds.height = 100.;
        let old = vec![0; 200 * 100 * 4];
        let stroke = |x: usize| {
            let mut next = old.clone();
            for y in 44..56 { next[(200 * y + x) * 4] = 255; }
            next
        };
        let from = NormPoint { u: 0.1, v: 0.5 };
        let to = NormPoint { u: 0.9, v: 0.5 };
        let action = VisualAction::Drag { from, to };
        let check = |next: &[u8], edit| FrameGate::check_pixels((200,100), &old, next, &action, &a, false, edit);
        assert!(check(&stroke(100), true).is_ok());
        assert!(check(&stroke(100), false).is_err());
        for x in [20, 180] { assert_eq!(check(&stroke(x), true), Err(SurfaceError::ViewChanged)); }
        let mut overlay = stroke(100);
        overlay[4] = 255;
        assert!(check(&overlay, true).is_err());
    }

    fn patch(width: usize, height: usize) -> LumaFrame {
        let mut pixels = vec![0; CELLS * 4];
        for row in 9..9 + height {
            let start = (row * WIDTH + 12) * 4;
            pixels[start..start + width * 4].fill(255);
        }
        LumaFrame::surface(&anchor(), WIDTH as u32, HEIGHT as u32, &pixels).unwrap()
    }

    #[test]
    fn typing_and_focus_can_continue_but_a_replaced_view_cannot() {
        let blank = patch(0, 0);
        for small in [patch(2, 14), patch(90, 6), patch(45, 16)] {
            assert_eq!(FrameGate::same_view(&blank, &small), Ok(()));
        }
        assert_eq!(FrameGate::same_view(&blank, &patch(210, 130)), Err(SurfaceError::ViewChanged));
    }

    #[test]
    fn averages_bins_repeats_small_rasters_and_rejects_bad_buffers() {
        let small = LumaFrame::new(1, 1, 1, &[255, 0, 0, 255]).unwrap();
        assert_eq!(small.grid, vec![77; CELLS]);
        let pixels = [0, 0, 0, 255, 255, 255, 255, 255].repeat(CELLS);
        let wide = LumaFrame::new(1, 512, 160, &pixels).unwrap();
        assert_eq!(wide.grid, vec![128; CELLS]);
        assert!(LumaFrame::new(1, 0, 1, &[]).is_none());
        assert!(LumaFrame::new(1, 1, 1, &[255; 3]).is_none());
    }

    #[test]
    fn caret_and_unchanged_are_distinct_from_wider_or_taller_changes() {
        let blank = patch(0, 0);
        assert_eq!(FrameGate::compare(&blank, &patch(0, 0)), FrameDiff::Unchanged);
        for (w, h) in [(1, 12), (6, 24)] {
            let blink = patch(w, h);
            assert_eq!(FrameGate::compare(&blink, &blank), FrameDiff::CursorFlickerOnly);
            assert_eq!(FrameGate::compare(&blank, &blink), FrameDiff::CursorFlickerOnly);
        }
        for (w, h) in [(7, 24), (1, 25), (6, 1), (64, 30)] {
            assert_eq!(FrameGate::compare(&blank, &patch(w, h)), FrameDiff::MeaningfulChange {
                dirty_cells: w * h, changed_ratio: (w * h) as f64 / CELLS as f64, dirty_box: (12, 9, w, h),
            });
        }
    }

    #[test]
    fn since_observation_id_only_skips_the_latest_equivalent_picture() {
        let mut gate = FrameGate::default();
        let (first, skip) = gate.observe(patch(0, 0), Some("unknown"));
        assert!(!skip);
        let id = first.to_owned();
        assert_eq!(gate.observe(patch(0, 0), Some(&id)), (id.as_str(), true));
        assert_eq!(gate.observe(patch(2, 15), Some(&id)), (id.as_str(), true));
        assert!(!gate.observe(patch(0, 0), None).1);
        assert!(!gate.observe(patch(0, 0), Some("older")).1);
        let (next, skip) = gate.observe(patch(50, 20), Some(&id));
        assert!(!skip);
        assert_ne!(next, id);
        assert!(!gate.observe(patch(50, 20), Some(&id)).1);
    }

    #[test]
    fn only_a_second_observation_can_verify_delivery() {
        let mut gate = FrameGate::default();
        for (frame, expected) in [(patch(0, 0), None), (patch(2, 10), Some(ScreenDelta::NoChange)),
            (patch(2, 10), Some(ScreenDelta::NoChange)), (patch(42, 16), Some(ScreenDelta::Changed))] {
            gate.observe(frame, None);
            assert_eq!(gate.delta(), expected);
        }
    }

    #[test]
    fn geometry_scale_and_generation_invalidate_equal_pixels() {
        let original = anchor();
        let frame = |a: &SurfaceAnchor| LumaFrame::surface(a, 1, 1, &[0; 4]).unwrap();
        for change in 0..3 {
            let mut other = original.clone();
            match change {
                0 => other.bounds.x += 1.0,
                1 => other.scale_factor += 1.0,
                _ => other.generation.push('2'),
            }
            let mut gate = FrameGate::default();
            let id = gate.observe(frame(&original), None).0.to_owned();
            let (new, skip) = gate.observe(frame(&other), Some(&id));
            assert_ne!(new, id);
            assert!(!skip);
        }
    }
}
