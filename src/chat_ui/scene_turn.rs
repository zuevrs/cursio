//! The picture of a part that is turned or sheared, made on the processor: the graphics card draws a picture where a rectangle says and cannot turn it, so a part whose pose has a turn or a shear is
//! drawn through a flat map (`plugin_scenes::nest::Affine`) into a picture of its own at the screen's resolution, which the card then draws as it draws every other. The same picture serves while the part
//! has not moved by so much as a pixel at its farthest corner (`State::turned`), and a part that only grows or shifts never comes here.
//!
//! THE SAMPLING is bilinear on colours that are multiplied by their alpha, as the graphics card would have done it, and the result is handed back with colours that are not (straight alpha, as
//! every picture of a scene is held): a part with a hard edge turned by thirty degrees has no dark fringe, because the see-through pixels beside the edge count for nothing in the colour.
//!
//! THE THREADS. A scene that runs asks for a new picture of each part that turns every few frames, and a picture is a few million pixels of sampling: made on the window's own thread it was most of a frame, and
//! a scene whose every part turns spent the frames it asked for on this alone. So while the scene runs (`scene_parts::Turns::begin_live`) the pictures are made on `threads()` threads of their own (`spawn`),
//! and the window draws the picture it has until the new one is there; where the scene stands still, or no thread could be started, the picture is made where it is asked for, as it always was.

use crate::plugin_scenes::nest::Affine;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};

/// The longest side that a picture may have, in pixels (the same bound as the decoder's), and the most pixels that one turned picture may have: a part that would need more is not drawn turned.
pub const MAX_SIDE: usize = 16_384;
pub const MOST_PIXELS: usize = 6_000_000;

/// A picture made by `turn`: its pixels (blue, green, red, alpha, colour not multiplied by alpha), its size, and where its top left corner lies in the plane that the map led to, in whole pixels from the point
/// that the map takes the picture's own top left corner to.
#[derive(Clone, Debug, PartialEq)]
pub struct Turned {
    pub bgra: Vec<u8>,
    pub width: usize,
    pub height: usize,
    pub left: i32,
    pub top: i32,
}

/// The picture `bgra` (`width` by `height` pixels) drawn through `map`, which takes a pixel of the picture to a pixel of the plane: the smallest picture that holds all of it with a pixel to spare on every side.
/// None for a picture that has no size or whose pixels are not all there, a map that is not numbers or that flattens the picture to a line, and a result that would be wider than `MAX_SIDE` or have more than
/// `most` pixels (the caller asks for what it may afford).
pub fn turn(bgra: &[u8], width: usize, height: usize, map: Affine, most: usize) -> Option<Turned> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE || bgra.len() != width.checked_mul(height)?.checked_mul(4)? {
        return None;
    }
    let inverse = map.inverse()?;
    let corners = [map.apply([0.0, 0.0]), map.apply([width as f32, 0.0]), map.apply([0.0, height as f32]), map.apply([width as f32, height as f32])];
    let reach = |pick: fn(&[f32; 2]) -> f32, low: bool| corners.iter().map(pick).fold(if low { f32::INFINITY } else { f32::NEG_INFINITY }, |at, value| if low { at.min(value) } else { at.max(value) });
    let (low_x, high_x, low_y, high_y) = (reach(|c| c[0], true), reach(|c| c[0], false), reach(|c| c[1], true), reach(|c| c[1], false));
    if ![low_x, high_x, low_y, high_y].iter().all(|n| n.is_finite() && n.abs() < 1.0e6) {
        return None;
    }
    let (left, top) = (low_x.floor() as i64 - 1, low_y.floor() as i64 - 1);
    let (across, down) = ((high_x.ceil() as i64 + 1 - left) as usize, (high_y.ceil() as i64 + 1 - top) as usize);
    if across == 0 || down == 0 || across > MAX_SIDE || down > MAX_SIDE || across.checked_mul(down)? > most {
        return None;
    }
    let mut out = vec![0u8; across * down * 4];
    let (limit_x, limit_y) = (width as i64, height as i64);
    for row in 0..down {
        // The pixel's centre goes back to the picture, and the picture is sampled half a pixel earlier, where the centre of its first pixel is the point 0.5.
        let (px, py) = (left as f32 + 0.5, (top + row as i64) as f32 + 0.5);
        let mut sx = inverse.a * px + inverse.c * py + inverse.e - 0.5;
        let mut sy = inverse.b * px + inverse.d * py + inverse.f - 0.5;
        for column in 0..across {
            let (x0, y0) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - x0, sy - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            if x0 >= -1 && y0 >= -1 && x0 < limit_x && y0 < limit_y {
                let (mut alpha, mut blue, mut green, mut red) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                for (dx, dy, weight) in [(0i64, 0i64, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                    let (x, y) = (x0 + dx, y0 + dy);
                    if weight <= 0.0 || x < 0 || y < 0 || x >= limit_x || y >= limit_y {
                        continue;
                    }
                    let at = (y as usize * width + x as usize) * 4;
                    let covered = weight * f32::from(bgra[at + 3]);
                    alpha += covered;
                    blue += covered * f32::from(bgra[at]);
                    green += covered * f32::from(bgra[at + 1]);
                    red += covered * f32::from(bgra[at + 2]);
                }
                if alpha >= 0.5 {
                    let to = (row * across + column) * 4;
                    out[to] = (blue / alpha).round().clamp(0.0, 255.0) as u8;
                    out[to + 1] = (green / alpha).round().clamp(0.0, 255.0) as u8;
                    out[to + 2] = (red / alpha).round().clamp(0.0, 255.0) as u8;
                    out[to + 3] = alpha.round().clamp(0.0, 255.0) as u8;
                }
            }
            sx += inverse.a;
            sy += inverse.b;
        }
    }
    Some(Turned { bgra: out, width: across, height: down, left: left as i32, top: top as i32 })
}

/// Where a picture that `spawn` was asked to make is left: nothing until the thread that took it is done, and then what `turn` made of it (none where it could not make one).
pub type Slot = Arc<Mutex<Option<Option<Turned>>>>;

/// How many threads make turned pictures while a scene runs: one fewer than the machine has cores (the window's own thread is not one of them), at least one and at most three. A picture is a few million
/// pixels at the most (`MOST_PIXELS`), so more threads than that only fight the window's own for the memory bus.
fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |cores| cores.get().saturating_sub(1)).clamp(1, 3)
}

type Job = Box<dyn FnOnce() + Send>;

/// Gives `job` to the threads that make turned pictures, which the first job starts and which live as long as the program does. False where no thread could be started, and the caller makes the picture
/// itself.
fn send(job: Job) -> bool {
    static POOL: OnceLock<Option<Mutex<Sender<Job>>>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<Job>();
        let receiver = Arc::new(Mutex::new(receiver));
        let mut started = 0;
        for number in 0..threads() {
            let receiver = receiver.clone();
            let thread = std::thread::Builder::new().name(format!("scene-turn-{number}")).spawn(move || {
                loop {
                    // The lock is let go before the job runs, so the other threads take the next jobs while this one works.
                    let next = match receiver.lock() {
                        Ok(queue) => queue.recv(),
                        Err(_) => return,
                    };
                    match next {
                        Ok(job) => job(),
                        Err(_) => return,
                    }
                }
            });
            started += usize::from(thread.is_ok());
        }
        (started > 0).then(|| Mutex::new(sender))
    });
    match pool {
        Some(sender) => sender.lock().is_ok_and(|sender| sender.send(job).is_ok()),
        None => false,
    }
}

/// Asks the threads that make turned pictures for `turn(bgra, width, height, map, most)` of a picture that is held by `source` (its pixels are read there, on the thread that makes it): the result is left in
/// the slot that is returned, and the caller looks at it from time to time. None where no thread could be given the job. A panic in `turn` leaves a slot with no picture in it and takes down no thread.
pub fn spawn(source: Arc<gpui_kit::RenderImage>, width: usize, height: usize, map: Affine, most: usize) -> Option<Slot> {
    let slot: Slot = Arc::default();
    let left = slot.clone();
    let job: Job = Box::new(move || {
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| source.as_bytes(0).and_then(|bytes| turn(bytes, width, height, map, most)))).unwrap_or(None);
        if let Ok(mut place) = left.lock() {
            *place = Some(made);
        }
    });
    send(job).then_some(slot)
}

#[cfg(test)]
#[path = "scene_turn_tests.rs"]
mod tests;
