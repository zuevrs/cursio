//! Only physical shortcut edges and displacement are retained. The callbacks
//! consume a shortcut only when it belongs to the active host.
use std::time::{Duration, Instant};

#[derive(Default)]
struct Gestures {
    origin: (i32, i32),
    #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
    hotkeys: [bool; 4],
    #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
    modifiers: u16,
    held: bool,
    last: Option<Instant>,
}

impl Gestures {
    fn moved(&mut self, point: (i32, i32), own: bool) -> bool {
        let dx = f64::from(point.0) - f64::from(self.origin.0);
        let dy = f64::from(point.1) - f64::from(self.origin.1);
        let crossed = dx * dx + dy * dy > 100.0;
        if own || crossed { self.origin = point; }
        !own && crossed
    }

    fn escape(&mut self, down: bool, now: Instant) -> Option<bool> {
        if std::mem::replace(&mut self.held, down) || !down { return None }
        Some(self.last.replace(now).is_some_and(|last| now.duration_since(last) <= Duration::from_millis(700)))
    }
}

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
pub(super) use native::Watch;

#[cfg(all(windows, feature = "windows-automation", not(test)))]
mod native {
    use super::{Gestures, Instant};
    use crate::screen::attended::{Standing, PausedBy};
    use crate::screen::attended_visual::win_driver::OWN_INPUT_EXTRA_INFO;
    use std::cell::RefCell;
    use std::sync::{Arc, atomic::{AtomicU8, Ordering::SeqCst}, mpsc};
    use windows::Win32::{
        Foundation::{HINSTANCE, LPARAM, LRESULT, POINT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::{Input::KeyboardAndMouse::VK_ESCAPE, WindowsAndMessaging::*},
    };

    const RUN: u8 = 0;
    const PAUSE: u8 = 1;
    const STOP: u8 = 2;

    thread_local! {
        static INPUT: RefCell<Option<(Gestures, Arc<AtomicU8>)>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn mouse(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
        if code == 0 && word.0 == WM_MOUSEMOVE as usize {
            // SAFETY: HC_ACTION supplies this structure for the callback's lifetime.
            let event = unsafe { &*(data.0 as *const MSLLHOOKSTRUCT) };
            INPUT.with_borrow_mut(|state| {
                if let Some((gesture, signal)) = state
                    && gesture.moved((event.pt.x, event.pt.y), event.dwExtraInfo == OWN_INPUT_EXTRA_INFO) {
                    signal.fetch_max(PAUSE, SeqCst);
                }
            });
        }
        // SAFETY: forward the untouched arguments to the next hook.
        unsafe { CallNextHookEx(None, code, word, data) }
    }

    unsafe extern "system" fn keyboard(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
        if code == 0 {
            // SAFETY: HC_ACTION supplies a live low-level keyboard event.
            let event = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
            if event.dwExtraInfo == OWN_INPUT_EXTRA_INFO || event.flags.contains(LLKHF_INJECTED) {
                // SAFETY: pass through the original hook arguments.
                return unsafe { CallNextHookEx(None, code, word, data) };
            }
            if event.vkCode == u32::from(VK_ESCAPE.0) {
                INPUT.with_borrow_mut(|state| {
                    if let Some((gesture, signal)) = state
                        && let Some(stop) = gesture.escape(!event.flags.contains(LLKHF_UP), Instant::now()) {
                        signal.fetch_max(if stop { STOP } else { PAUSE }, SeqCst);
                    }
                });
            } else if INPUT.with_borrow_mut(|state| {
                use crate::screen::attended_guard::controls;
                let Some((gesture, signal)) = state else { return false };
                let down = !event.flags.contains(LLKHF_UP);
                let key = event.vkCode;
                // VK_LSHIFT through VK_RMENU, and the two Windows keys.
                if matches!(key, 0xa0..=0xa5 | 0x5b..=0x5c) {
                    let bit = 1 << (if key >= 0xa0 { key - 0xa0 } else { key - 0x5b + 6 });
                    if down { gesture.modifiers |= bit } else { gesture.modifiers &= !bit }
                    return false;
                }
                let slot = match key { 0x0d => 0, 0x77 => 1, _ => return false };
                let held = std::mem::replace(&mut gesture.hotkeys[slot], down);
                if held || !down {
                    let used = gesture.hotkeys[slot + 2];
                    if !down { gesture.hotkeys[slot + 2] = false; }
                    return used;
                }
                if signal.load(SeqCst) != RUN { return false }
                let consumed = match slot {
                    0 if matches!(gesture.modifiers, 4 | 8 | 12) => controls::approve(),
                    1 if gesture.modifiers == 0 => {
                        let mut point = POINT::default();
                        // SAFETY: point is a writable POINT for this call.
                        unsafe { GetPhysicalCursorPos(&mut point) }.is_ok()
                            && controls::point_here(f64::from(point.x), f64::from(point.y))
                    }
                    _ => false,
                };
                gesture.hotkeys[slot + 2] = consumed;
                consumed
            }) {
                return LRESULT(1);
            }
        }
        // SAFETY: forward all other keys unchanged.
        unsafe { CallNextHookEx(None, code, word, data) }
    }

    struct Installed(HHOOK);
    impl Drop for Installed {
        fn drop(&mut self) {
            // SAFETY: each handle belongs to this thread and is released once.
            unsafe { let _ = UnhookWindowsHookEx(self.0); }
        }
    }

    struct RevokeOnExit(Arc<AtomicU8>);
    impl Drop for RevokeOnExit {
        fn drop(&mut self) { self.0.store(STOP, SeqCst); }
    }

    pub(in super::super) struct Watch {
        thread: u32,
        state: Arc<AtomicU8>,
        pump: std::thread::JoinHandle<()>,
    }

    impl Watch {
        pub(in super::super) fn start() -> Option<Self> {
            let state = Arc::new(AtomicU8::new(RUN));
            let signal = state.clone();
            let (send, receive) = mpsc::sync_channel(1);
            let pump = std::thread::Builder::new().name("window-control-input".into()).spawn(move || {
                let _exit = RevokeOnExit(signal.clone());
                // SAFETY: the queue, callback state and both hooks live on this
                // thread until the message loop quits or reports an error.
                unsafe {
                    let mut msg = MSG::default();
                    let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                    let mut point = POINT::default();
                    if GetPhysicalCursorPos(&mut point).is_err() { return }
                    INPUT.set(Some((Gestures { origin: (point.x, point.y), ..Default::default() }, signal)));
                    let Ok(module) = GetModuleHandleW(None) else { return };
                    let instance = Some(HINSTANCE(module.0));
                    let Ok(pointer) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), instance, 0) else { return };
                    let _pointer = Installed(pointer);
                    let Ok(keys) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), instance, 0) else { return };
                    let _keys = Installed(keys);
                    if send.send(GetCurrentThreadId()).is_err() { return }
                    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                        DispatchMessageW(&msg);
                    }
                }
            }).ok()?;
            let remaining = crate::screen::attended_visual::delivery::remaining_ms().min(1000);
            let thread = receive.recv_timeout(std::time::Duration::from_millis(remaining)).ok()?;
            Some(Self { thread, state, pump })
        }

        pub(in super::super) fn standing(&self) -> Option<Standing> {
            match self.state.load(SeqCst) {
                RUN => None,
                PAUSE => Some(Standing::Paused(PausedBy::Manual)),
                _ => Some(Standing::Escaped),
            }
        }

        pub(in super::super) fn resume(&self) {
            let _ = self.state.compare_exchange(PAUSE, RUN, SeqCst, SeqCst);
        }
    }

    impl Drop for Watch {
        fn drop(&mut self) {
            if !self.pump.is_finished() {
                // SAFETY: the pump announced its queue before returning this handle.
                unsafe { let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_accumulates_from_the_latest_injected_position() {
        let mut gestures = Gestures::default();
        assert!(!gestures.moved((500, -30), true));
        assert!(!gestures.moved((506, -22), false));
        assert!(gestures.moved((507, -22), false));
    }

    #[test]
    fn escape_requires_two_distinct_presses_in_time() {
        let mut gestures = Gestures::default();
        let now = Instant::now();
        assert_eq!(gestures.escape(true, now), Some(false));
        assert_eq!(gestures.escape(true, now), None);
        assert_eq!(gestures.escape(false, now), None);
        assert_eq!(gestures.escape(true, now + Duration::from_millis(700)), Some(true));
        gestures.escape(false, now + Duration::from_millis(701));
        assert_eq!(gestures.escape(true, now + Duration::from_millis(1401)), Some(false));
    }
}
