//! A tab carried to the top or the foot of a list of the vertical tabs that goes on scrolls the list by itself (b1850, D8), as a tab carried to either end of the strip does (`tab_gap::pull_strip`):
//! the same zone and the same speeds (`tabs::edge_pull`, along the other axis), ONE timer for the whole carry that beats every `PULL_EVERY` on the motion clock and ends where the tab is let go, and
//! what the list moves under the pointer is told to the rows at the next beat as a move of the pointer is, so the line or the crown goes to the row that is under it now. Where motion is not wanted
//! (`widgets::moves`) there is no timer, as a scripted run has none in the background.

use super::tab_gap::{PULL_EVERY, Pull};
use super::*;
use std::time::Instant;

/// How many timers a carry has started over the list (a test reads it: one for a whole carry).
#[cfg(test)]
pub(super) static LIST_TIMERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// What the list knows of a carry for its timer: where the pointer was at its last move, the motion clock at the last beat, and whether a timer runs. In memory, never saved.
#[derive(Default)]
pub(super) struct ListPull {
    pointer: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    pulled: Option<Instant>,
    timer: bool,
}

impl Workspace {
    /// The pointer of a carry is at `position` (in the window's points): the timer reads it, and the carry has its timer from its first move over the list.
    pub(super) fn list_pointer(&mut self, position: gpui_kit::Point<gpui_kit::Pixels>, window: &Window, cx: &mut Context<Self>) {
        let pull = &mut self.sidebar.pull;
        pull.pointer = Some(position);
        if pull.timer || !widgets::moves() {
            return;
        }
        pull.timer = true;
        pull.pulled = Some(widgets::now());
        self.keep_pulling_list(window, cx);
    }

    /// The one timer of a carry over the list: it beats every `PULL_EVERY` while a tab is carried and scrolls the list where the pointer is in the last of its top or its foot (`pull_list`). What the
    /// list has moved under the pointer is told to the rows at the next beat, from where the pointer is at that beat and not from where it was when the list moved: a hand that went on has the last word.
    fn keep_pulling_list(&mut self, window: &Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        LIST_TIMERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        cx.spawn_in(window, async move |this, cx| {
            let mut moved = false;
            loop {
                cx.background_executor().timer(PULL_EVERY).await;
                if std::mem::take(&mut moved) {
                    let position = this.read_with(cx, |this, _| this.sidebar.pull.pointer).ok().flatten();
                    if let Some(position) = position {
                        let _ = cx.update(|window, cx| {
                            if cx.has_active_drag() {
                                let event = gpui_kit::MouseMoveEvent { position, pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: window.modifiers() };
                                window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
                            }
                        });
                    }
                }
                match this.update(cx, |this, cx| this.pull_list(cx)) {
                    Ok(Pull::Moved) => moved = true,
                    Ok(Pull::Rest) => {}
                    Ok(Pull::Over) | Err(_) => break,
                }
            }
            let _ = this.update(cx, |this, _| this.sidebar.pull = ListPull::default());
        })
        .detach();
    }

    /// One beat of the timer: the list is scrolled by what the pointer asks (`tabs::edge_pull`: none outside the zone at either end, up to `tabs::EDGE_SPEED` at the end) for the time since the last
    /// beat on the motion clock, and not past either end of it. A pointer that is not over the list's column asks nothing; one past its top or its foot asks the most.
    fn pull_list(&mut self, cx: &mut Context<Self>) -> Pull {
        let now = widgets::now();
        if !cx.has_active_drag() {
            return Pull::Over;
        }
        let list = self.sidebar.scroll.bounds();
        let pull = &mut self.sidebar.pull;
        let seconds = pull.pulled.map_or(0.0, |before| now.saturating_duration_since(before).as_secs_f32());
        pull.pulled = Some(now);
        let Some(pointer) = pull.pointer else { return Pull::Rest };
        if pointer.x < list.origin.x || pointer.x > list.origin.x + list.size.width {
            return Pull::Rest;
        }
        let design = |real: gpui_kit::Pixels| crate::scale::design(f32::from(real));
        let speed = tabs::edge_pull(design(pointer.y), design(list.origin.y), design(list.origin.y + list.size.height));
        let offset = self.sidebar.scroll.offset();
        let (from, most) = (-f32::from(offset.y), f32::from(self.sidebar.scroll.max_offset().y));
        let to = tabs::pulled_offset(from, speed * crate::scale::factor(), seconds, most);
        if speed == 0.0 || to == from {
            return Pull::Rest;
        }
        self.sidebar.scroll.set_offset(gpui_kit::point(offset.x, gpui_kit::px(-to)));
        cx.notify();
        Pull::Moved
    }
}
