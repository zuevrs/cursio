//! A lossy comparison can stop an approved batch. Approval still binds the exact PNG.
use super::plan::{LiveSurface, Point, SurfaceAnchor, SurfaceError, SurfaceRect, VisualAction, validate_anchor};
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

/// The host supplies pixels synchronously through check_step, but returns
/// only lease facts to the driver. Scope the hover comparison to one such
/// callback, on this worker, for this window and this exact click.
#[cfg_attr(test, derive(Clone))]
struct ClickSample {
    window: u32,
    generation: String,
    at: Point,
    control: SurfaceRect,
    hover: Option<String>,
    checked: bool,
    confirm: bool,
}

thread_local! {
    static CLICK: std::cell::RefCell<Option<ClickSample>> = const { std::cell::RefCell::new(None) };
}

impl ClickSample {
    fn accepts(&self, anchor: &SurfaceAnchor, action: &VisualAction) -> bool {
        !self.checked && self.window == anchor.window_id && self.generation == anchor.generation
            && matches!(action, VisualAction::Click { .. } | VisualAction::DoubleClick { .. })
            && action.points(anchor).is_ok_and(|(point, _)| point == self.at)
    }

    fn highlight(&self, (w, h): (u32, u32), old: &[u8], new: &[u8], anchor: &SurfaceAnchor) -> bool {
        let r = self.control;
        let b = anchor.bounds;
        let contains = |x, y| (r.x..r.right()).contains(&x) && (r.y..r.bottom()).contains(&y);
        if r.check().is_err() || !contains(self.at.0, self.at.1)
            || r.width * r.height >= b.width * b.height * 0.12 { return false }
        let mut count = 0;
        let mut tip: Option<(f64, f64, f64, f64)> = None;
        for (i, (a, c)) in old.chunks_exact(4).zip(new.chunks_exact(4)).enumerate() {
            if a == c { continue }
            let x = b.x + (f64::from(i as u32 % w) + 0.5) * b.width / f64::from(w);
            let y = b.y + (f64::from(i as u32 / w) + 0.5) * b.height / f64::from(h);
            if !contains(x, y) {
                tip = Some(match tip {
                    None => (x, y, x, y),
                    Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
                });
            }
            count += 1;
        }
        // A tooltip can appear just above or below the pointer. It must
        // stay clear of the target and settle in a second identical read.
        if let Some((left, top, right, bottom)) = tip {
            let (x, y) = self.at;
            if right - left > 320. || bottom - top > 80. || right < x - 24. || left > x + 24.
                || !((13.0..=48.0).contains(&(top - y)) || (13.0..=48.0).contains(&(y - bottom))) {
                return false
            }
        }
        count > 0 && count * 100 < w * h * 12
    }
}

impl FrameGate {
    /// Re-enter the entire observation and dispatch path for the second
    /// down. Failure after the first tap can never be retried as a new pair.
    #[cfg(any(test, target_os = "macos", all(windows, feature = "windows-automation")))]
    pub(super) fn taps(double: bool, mut tap: impl FnMut(i64, &mut Option<String>) -> Result<(), SurfaceError>)
        -> Result<(), SurfaceError>
    {
        let mut hover = None;
        tap(1, &mut hover)?;
        if double {
            std::thread::sleep(std::time::Duration::from_millis(40));
            tap(2, &mut hover).map_err(|_| SurfaceError::DispatchUncertain)?;
        }
        Ok(())
    }

    /// A named native control must be resolved again after this call. Only
    /// the first approach may explain a redraw. Later taps use the exact
    /// post-hover image, even if the page reverts to its original pixels.
    #[cfg(any(test, target_os = "macos", all(windows, feature = "windows-automation")))]
    pub(super) fn click_sample(anchor: &SurfaceAnchor, at: Point, control: Option<SurfaceRect>,
        hover: &mut Option<String>, mut read: impl FnMut() -> Result<(), SurfaceError>) -> Result<(), SurfaceError>
    {
        let Some(control) = control else { return read() };
        struct Clear;
        impl Drop for Clear {
            fn drop(&mut self) { CLICK.set(None); }
        }
        if CLICK.with_borrow(Option::is_some) { return Err(SurfaceError::ViewChanged) }
        let _clear = Clear;
        CLICK.set(Some(ClickSample { window: anchor.window_id, generation: anchor.generation.clone(),
            at, control, hover: hover.take(), checked: false, confirm: false }));
        read()?;
        let mut sample = CLICK.take().filter(|s| s.checked).ok_or(SurfaceError::FrameStale)?;
        if sample.confirm {
            sample.checked = false;
            CLICK.set(Some(sample));
            read()?;
            sample = CLICK.take().filter(|s| s.checked).ok_or(SurfaceError::FrameStale)?;
        }
        *hover = sample.hover;
        Ok(())
    }

    /// Compare the full-resolution target before considering any window-wide
    /// exception. Downsampling can hide a one-pixel change under a pointer.
    pub(in crate::screen) fn check_step(original: &[u8], next: &[u8], action: &super::plan::VisualAction,
        anchor: &SurfaceAnchor, advancing: bool, editing: bool) -> Result<(), SurfaceError>
    {
        let click = !advancing && CLICK.with_borrow_mut(|current| {
            let Some(sample) = current.as_mut().filter(|s| s.accepts(anchor, action)) else { return false };
            sample.checked = true;
            true
        });
        if click && let Some(expected) = CLICK.with_borrow(|slot| slot.as_ref()?.hover.clone()) {
            return if crate::sha256::hex(next) == expected { Ok(()) } else { Err(SurfaceError::ViewChanged) };
        }
        if original == next {
            if click { CLICK.with_borrow_mut(|slot| {
                if let Some(sample) = slot { sample.hover = Some(crate::sha256::hex(next)); }
            }); }
            return Ok(())
        }
        let (w, h, old) = super::pixels(original).ok_or(SurfaceError::InvalidFrame)?;
        let (nw, nh, new) = super::pixels(next).ok_or(SurfaceError::InvalidFrame)?;
        if (w, h) != (nw, nh) { return Err(SurfaceError::ViewChanged) }
        let strict = Self::check_pixels((w, h), &old, &new, action, anchor, advancing, editing);
        if !click { return strict }
        CLICK.with_borrow_mut(|slot| {
            let sample = slot.as_mut().ok_or(SurfaceError::FrameStale)?;
            if strict.is_err() {
                if !sample.highlight((w, h), &old, &new, anchor) { return strict }
                let frame = |pixels| LumaFrame::surface(anchor, w, h, pixels).ok_or(SurfaceError::InvalidFrame);
                Self::same_view(&frame(&old)?, &frame(&new)?)?;
                sample.confirm = true;
            }
            sample.hover = Some(crate::sha256::hex(next));
            Ok(())
        })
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
    fn only_a_bound_click_can_explain_a_local_highlight() {
        let a = anchor();
        let action = VisualAction::Click { at: super::super::plan::NormPoint { u: 0.5, v: 0.5 } };
        let at = action.points(&a).unwrap().0;
        let sample = ClickSample { window: a.window_id, generation: a.generation.clone(), at,
            control: SurfaceRect { x: at.0 - 20., y: at.1 - 4., width: 40., height: 8. }, hover: None, checked: false, confirm: false };
        let old = vec![0; 200 * 100 * 4];
        let mut new = old.clone();
        new[4 * (50 * 200 + 80)..4 * (50 * 200 + 120)].fill(255);
        assert!(sample.accepts(&a, &action));
        assert!(sample.highlight((200, 100), &old, &new, &a));
        let canvas = ClickSample { control: a.bounds, ..sample.clone() };
        assert!(!canvas.highlight((200, 100), &old, &new, &a));
        assert_eq!(FrameGate::check_pixels((200, 100), &old, &new, &action, &a, false, false), Err(SurfaceError::ViewChanged));
        new[4 * (70 * 200 + 104)..4 * (70 * 200 + 136)].fill(255);
        assert!(sample.highlight((200, 100), &old, &new, &a));
        new[0] = 255;
        assert!(!sample.highlight((200, 100), &old, &new, &a));
        assert!(!sample.accepts(&a, &VisualAction::Wait { ms: 100 }));
        assert!(!sample.accepts(&SurfaceAnchor { window_id: 8, ..a }, &action));
    }

    #[test]
    fn a_replacement_between_taps_prevents_the_second_down() {
        let a = anchor();
        let action = VisualAction::DoubleClick { at: super::super::plan::NormPoint { u: 0.5, v: 0.5 } };
        let at = action.points(&a).unwrap().0;
        let mut sent = Vec::new();
        let result = FrameGate::taps(true, |count, hover| {
            let frame = if count == 1 { &b"first"[..] } else { &b"replacement"[..] };
            FrameGate::click_sample(&a, at, Some(a.bounds), hover, || {
                FrameGate::check_step(frame, frame, &action, &a, false, false)
            })?;
            sent.push(count);
            Ok(())
        });
        assert_eq!(sent, [1]);
        assert_eq!(result, Err(SurfaceError::DispatchUncertain));
        assert!(CLICK.with_borrow(Option::is_none));
    }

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
