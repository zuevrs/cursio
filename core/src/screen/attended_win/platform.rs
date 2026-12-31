//! The platform that a person is given on Windows: one window chosen from a list.
//!
//! `Door` is the door of the adapter; this puts limits in front of it that the person's side of a lease has no way to get around:
//! - Only what was offered can be chosen. The list (`offer`) is made of the windows that a look would be made of (`offer::choices`), and each is given a ticket, which is what the strip
//!   carries as the window's number; the system's own number never leaves this module. A number that is no ticket of a list that is still good is no window at all: the number of a
//!   window that nobody offered (a window of another program that the person never saw, or one that was named by something that is not the strip) cannot be lent. A ticket is good for a
//!   few minutes, and the person's taking the lease back (which is also what closing the assembly does, and so what a strip that is disconnected does) tears the table up. The end of a
//!   lease does not: the host lets go of the platform to lend again, and a person who lends the same window again within the time is asked for nothing more than the yes of the card.
//! - A ticket names the window as it was when the list was made: the number, the program and when it started, and the thread. A window that was closed since, or whose number another
//!   window has now, is refused (the number of a closed window is given to the next one that is made).
//! - Only the host can arm an action lease. A view lease remains read-only at the door.
//!
//! A lease ends by itself when its window does: `Door::standing` asks whether the window is still the one that was lent (`Door::watch`), at each of the host's polls.
//!
//! Where the lent window stands is asked at the same poll (`window_place`), so that the host's strip is told of a window that was moved or resized, and takes off what it drew for the old place.
//! The number that is asked about is the ticket that the strip knows the window by, and only the window that was picked last answers to it (`Looks::last`): a ticket is for choosing, and a lease
//! that outlives its ticket is still told when its window moves. What is read is the one window of the lease that is armed (`Door::window_place`), and no other.

#[cfg(all(windows, feature = "windows-automation"))]
use crate::screen::attended_visual::{plan::{LiveSurface, SurfaceError}, win_driver::WinSurfaceDriver};

#[cfg(all(windows, feature = "windows-automation"))]
pub fn surface_driver<'a>(
    hwnd: windows::Win32::Foundation::HWND, pid: u32, origin: (i32, i32),
    sample: &'a mut dyn FnMut(bool) -> Result<LiveSurface, SurfaceError>, interrupted: &'a dyn Fn() -> bool,
) -> WinSurfaceDriver<'a> {
    WinSurfaceDriver::new(hwnd, pid, origin, sample, interrupted)
}

#[cfg(any(test, windows))]
#[path = "budget.rs"]
pub(super) mod budget;

use super::backend::Backend;
use super::door::{Boundary, Door, Gate};
use super::offer::choices;
use crate::screen::Window;
use crate::screen::attended::{Picked, Platform, Rect, Standing};
use crate::unpoisoned::Locked as _;
use serde_json::Value;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// How long a list is good for, in milliseconds. A person who chose a window and was away for longer chooses it again, which is what a window that was moved, replaced or closed since
/// would ask of them anyway.
pub(super) const TICKET_MS: u64 = 5 * 60 * 1000;

/// The most tickets that are kept: the windows of the last few lists, and no more than a person reads.
pub(super) const MOST_TICKETS: usize = 64;

/// What the screen button's list is given: the windows that may be chosen, front to back, and where there are none because they could not be listed, the words of why.
pub struct Offer {
    pub windows: Vec<Window>,
    pub unlisted: Option<String>,
}

/// A window of a list, as it was when the list was made.
struct Offered {
    ticket: u32,
    hwnd: u32,
    token: String,
    at: u64,
}

/// The platform of the host on Windows over a gate.
pub(super) struct Looks<G: Gate> {
    door: Door<G>,
    table: Mutex<Vec<Offered>>,
    tickets: AtomicU32,
    /// The ticket of the window that was picked last, and the system's number for it: what the poll asks the door about, when the lease that it was picked for has outlived the ticket's time.
    last: Mutex<Option<(u32, u32)>>,
}

impl<G: Gate> Looks<G> {
    pub(super) fn new(gate: G) -> Self {
        Looks { door: Door::new(gate), table: Mutex::new(Vec::new()), tickets: AtomicU32::new(0), last: Mutex::new(None) }
    }

    /// The list: up to `most` windows of `backend`'s system that may be chosen, each as the strip is told of it, with a ticket for its number. `backend` is the one that the gate's adapter
    /// stands on, and nothing is read inside any window to make it. The tickets are stamped with the system's own clock, which is the gate's (`door::program_ms`), and the gate is not asked
    /// for anything here: a caller may be holding the adapter that `backend` is part of.
    pub(super) fn offer(&self, backend: &impl Backend, most: usize) -> Offer {
        let at = backend.now();
        let (found, unlisted) = match choices(backend, most) {
            Ok(found) => (found, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        let mut table = self.table.locked();
        table.retain(|offered| at.saturating_sub(offered.at) < TICKET_MS);
        let windows = found
            .into_iter()
            .map(|choice| {
                let ticket = self.tickets.fetch_add(1, Ordering::Relaxed).wrapping_add(1).max(1);
                table.push(Offered { ticket, hwnd: choice.hwnd, token: choice.token, at });
                Window { id: ticket, ..choice.window }
            })
            .collect();
        let over = table.len().saturating_sub(MOST_TICKETS);
        table.drain(..over);
        Offer { windows, unlisted }
    }

    /// The tickets are torn up: nothing that was offered can be chosen again, and no window is remembered as the one that was picked.
    fn tear_up(&self) {
        self.table.locked().clear();
        *self.last.locked() = None;
    }
}

impl<G: Gate> Platform for Looks<G> {
    fn windows_action(&self, call: &Value) -> Option<Value> {
        super::windows_link::action(self, call)
    }

    fn call(&self, request: &Value) -> Value {
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        {
            if request["op"] == "preview" && request.get("image").is_some() {
                return picture(request).unwrap_or_else(|| serde_json::json!({
                    "ok":false, "reason":"Look at the shared window again", "evidence":{"code":"stale_frame"}
                }));
            }
            if !matches!(request["op"].as_str(), Some("pause" | "stop"))
                && (native_interruption() || matches!(request["op"].as_str(), Some("act" | "replay"))
                    && crate::screen::attended_guard::controls::input_blocked()) {
                return serde_json::json!({"ok":false,"reason":"Window control was interrupted","evidence":{"code":"paused"}});
            }
        }
        let answer = self.door.call(request);
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        if request["op"] == "stop" { ACTIVE.locked().take(); }
        answer
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        *self.last.locked() = None;
        let now = self.door.now();
        let offered = self
            .table
            .locked()
            .iter()
            .find(|offered| offered.ticket == window && now.saturating_sub(offered.at) < TICKET_MS)
            .map(|offered| (offered.hwnd, offered.token.clone()));
        let Some((hwnd, token)) = offered else {
            return Err("that window is not in the list that was shown: open the list and choose it again".to_string());
        };
        let picked = self.door.pick(hwnd)?;
        if picked.window != token {
            return Err("that window was closed, or another window has its number now: open the list and choose again".to_string());
        }
        *self.last.locked() = Some((window, hwnd));
        Ok(picked)
    }

    fn renew_choice(&self, window: u32, token: &str) {
        let Some((ticket, hwnd)) = *self.last.locked() else { return };
        if ticket != window { return }
        let mut table = self.table.locked();
        table.retain(|entry| entry.ticket != ticket);
        table.push(Offered { ticket, hwnd, token: token.to_string(), at: self.door.now() });
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        let Some((ticket, hwnd)) = *self.last.locked() else { return Err("Choose a window first".into()) };
        let now = self.door.now();
        let still_offered = self.table.locked().iter().any(|entry| {
            entry.ticket == ticket && entry.hwnd == hwnd && entry.token == picked.window && now.saturating_sub(entry.at) < TICKET_MS
        });
        if !still_offered || !self.door.matches_pick(hwnd, &picked.window) {
            return Err("Choose the window again".into());
        }
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        let input = Active {
            ticket, lease: lease.to_owned(), window: picked.window.clone(), thread: thread.to_owned(),
            generation: picked.generation.clone(), until: now.saturating_add(seconds.saturating_mul(1000)),
            watch: super::hooks::Watch::start().ok_or("Windows could not monitor Escape")?,
        };
        self.door.arm(thread, lease, picked, acts, seconds)?;
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        {
            *ACTIVE.locked() = Some(input);
            if self.door.standing() == Standing::Revoked {
                ACTIVE.locked().take();
                return Err("Window control ended".into());
            }
        }
        Ok(())
    }

    fn disarm(&self) {
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        ACTIVE.locked().take();
        self.door.disarm();
    }

    fn revoke(&self) {
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        ACTIVE.locked().take();
        self.door.revoke();
        self.tear_up();
    }

    fn allow_resume(&self) {
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        if let Some(active) = ACTIVE.locked().as_ref() { active.watch.resume(); }
        self.door.allow_resume();
    }

    fn bring_forward(&self) -> Result<(), String> {
        self.door.bring_forward()
    }

    fn lent_app_in_front(&self) -> Option<bool> {
        self.door.lent_app_in_front()
    }

    fn standing(&self) -> Standing {
        // The native driver asks before every character and drag segment.
        if crate::screen::attended_visual::delivery::remaining_ms() == 0 {
            return Standing::Paused(crate::screen::attended::PausedBy::Focus);
        }
        #[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
        if let Some(signal) = ACTIVE.locked().as_ref().and_then(|active| active.watch.standing()) {
            return signal;
        }
        self.door.standing()
    }

    /// Where the window that is lent stands now, by the ticket that it was lent by: the window that was picked last answers to its own ticket, and a ticket that was never given, or is another's,
    /// or a number of the system's own is no window to ask about. The door says the rest: it reads the window of the lease that is armed, and no other.
    fn window_place(&self, window: u32) -> Option<Rect> {
        let (ticket, hwnd) = (*self.last.locked())?;
        if ticket != window {
            return None;
        }
        self.door.window_place(hwnd)
    }
}

/// The host retains one ticket table and one active window lease.
static SHIPPED: OnceLock<Arc<Looks<Boundary>>> = OnceLock::new();

fn the_shipped() -> &'static Arc<Looks<Boundary>> {
    SHIPPED.get_or_init(|| Arc::new(Looks::new(Boundary)))
}

/// The platform that the station of the program is given.
pub fn shipped() -> Arc<dyn Platform> {
    the_shipped().clone()
}

/// The list for the screen button, from the system that the program runs on.
#[cfg(all(windows, not(any(test, test_support))))]
pub fn offered(most: usize) -> Offer {
    the_shipped().offer(&super::system::System, most)
}

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
struct Active {
    ticket: u32,
    thread: String,
    lease: String,
    window: String,
    generation: String,
    until: u64,
    watch: super::hooks::Watch,
}

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

#[cfg(all(windows, feature = "windows-automation", test_support, not(test)))]
pub fn interrupted() -> bool { true }

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
pub fn interrupted() -> bool {
    use crate::screen::attended_guard::controls;
    // UI Automation walks the same tree for observation and for dispatch.
    // Local typing fences the latter, while native revocation fences both.
    native_interruption() || controls::releasing_input() && controls::input_blocked()
}

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
fn native_interruption() -> bool {
    super::HALTS.waiting() || ACTIVE.locked().as_ref().is_none_or(|active| {
        active.watch.standing().is_some() || super::door::program_ms() >= active.until
    })
}

#[cfg(all(windows, feature = "windows-automation"))]
pub fn visual_target(ticket: u32) -> Option<(windows::Win32::Foundation::HWND, u32, (i32, i32), u32, f64, bool)> {
    #[cfg(any(test, test_support))]
    { let _ = ticket; None }
    #[cfg(not(any(test, test_support)))]
    {
        use super::{automation, identity::Identity, ops, system::System};
        let (lease, window) = ACTIVE.locked().as_ref().filter(|a| a.ticket == ticket)
            .map(|a| (a.lease.clone(), a.window.clone()))?;
        let identity = Identity::parse(&window).ok()?;
        let valid = || {
            if interrupted() || the_shipped().standing() != Standing::Running { return None }
            let active = ACTIVE.locked();
            let current = active.as_ref().filter(|a| a.lease == lease && a.ticket == ticket)?;
            (current.window == window).then_some(())
        };
        valid()?;
        let class = {
            let adapter = super::ADAPTER.try_lock().ok()?;
            let binding = adapter.bindings.get(&lease)?;
            binding.usable().ok()?;
            let super::revoke::Place::Window { identity: held, class } = &binding.place else { return None };
            if *held != identity { return None }
            class.clone()
        };
        let (_, geometry) = ops::vouched(&System, &identity, Some(&class), true).ok()?;
        let password = automation::password_present(identity.hwnd, identity.pid)?;
        if ops::vouched(&System, &identity, Some(&class), true).ok()?.1 != geometry { return None }
        valid()?;
        let hwnd = windows::Win32::Foundation::HWND(usize::try_from(identity.hwnd).ok()? as *mut _);
        Some((hwnd, identity.pid, (geometry.window.x, geometry.window.y), geometry.monitor()?.id, geometry.scale(), password))
    }
}

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
fn picture(request: &Value) -> Option<Value> {
    use super::{ADAPTER, revoke::Place, system};
    if request["v"] != 1 || request["scope"] != "window" || request.get("selector").is_some() { return None }
    let frame = request["frame"].as_str()?;
    let lease = request["lease"].as_str()?;
    let valid = || {
        if native_interruption() || the_shipped().standing() != Standing::Running { return None }
        let guard = ACTIVE.locked();
        let active = guard.as_ref()?;
        if active.lease != lease || request["thread"] != active.thread || request["window"] != active.window
            || request["generation"] != active.generation { return None }
        Some(())
    };
    valid()?;
    let (identity, class, previous) = {
        let adapter = ADAPTER.try_lock().ok()?;
        let binding = adapter.bindings.get(lease)?;
        binding.usable().ok()?;
        let Place::Window { identity, class } = &binding.place else { return None };
        let observed = binding.frame.as_ref()?;
        if observed.token != frame || request["window"] != identity.token() { return None }
        (identity.clone(), class.clone(), observed.clone())
    };
    let side = request["image"]["max_side"].as_u64()?.min(4096) as u32;
    let bytes = request["image"]["max_bytes"].as_u64()?.min(4 * 1024 * 1024) as usize;
    let picture = system::capture_window_png(&identity, &class, &previous, side, bytes)?;
    valid()?;
    let (live, geometry) = super::ops::vouched(&system::System, &identity, Some(&class), true).ok()?;
    if geometry != previous.geometry || live.window.title != previous.title { return None }
    let adapter = ADAPTER.try_lock().ok()?;
    let binding = adapter.bindings.get(lease)?;
    binding.usable().ok()?;
    if binding.frame.as_ref()?.token != frame || native_interruption() || !picture.current() { return None }
    Some(serde_json::json!({"ok":true,"reason":"looked","evidence":{
        "state":"running","window":request["window"],"generation":request["generation"],"frame":frame,
        "masked":true,"image":{"mime":"image/png","width":picture.width,"height":picture.height,"data":picture.data}
    }}))
}

/// A picker never calls pick or arm. Re-read the original ticket on both
/// sides of the synchronous native call, including after a revoke or expiry.
#[cfg(any(test, all(windows, feature = "windows-automation", not(test_support))))]
impl<G: Gate> Looks<G> {
    fn preview_identity(&self, ticket: u32, pid: u32, now: u64, open: &std::sync::atomic::AtomicBool) -> Option<super::Identity> {
        if !open.load(Ordering::Acquire) { return None }
        let table = self.table.locked();
        let entry = table.iter().find(|entry| entry.ticket == ticket)?;
        let identity = super::Identity::parse(&entry.token).ok()?;
        (now.checked_sub(entry.at)? < TICKET_MS && identity.pid == pid && identity.hwnd == u64::from(entry.hwnd)
            && identity.thread != 0 && identity.started != 0)
            .then_some(identity)
    }
}

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
pub fn thumbnail(ticket: u32, pid: i32, open: Arc<std::sync::atomic::AtomicBool>) -> Option<Vec<u8>> {
    use super::{automation, ops, system::System};
    let pid = u32::try_from(pid).ok()?;
    let identity = the_shipped().preview_identity(ticket, pid, System.now(), &open)?;
    let until = budget::deadline(750);
    budget::preview(pid, until, move || {
        let current = || System.now() < until
            && the_shipped().preview_identity(ticket, pid, System.now(), &open).as_ref() == Some(&identity);
        if !current() { return None }
        let (live, geometry) = ops::vouched(&System, &identity, None, false).ok()?;
        let same_window = || ops::vouched(&System, &identity, Some(&live.window.class), false)
            .is_ok_and(|(now, place)| now.window.title == live.window.title && place == geometry);
        let valid = || {
            current() && same_window()
                && automation::inspect_passwords(identity.hwnd, pid, until, || !open.load(Ordering::Acquire)) == Some(false)
                && same_window() && current()
        };
        let png = crate::screen::attended_visual::win_driver::thumbnail(identity.hwnd, valid)?;
        current().then_some(png)
    })?
}

/// A one-use return address for a strip that borrowed the keyboard from
/// the shared window. The picker ticket itself may expire during a long lease.
#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
pub struct FocusReturn {
    ticket: u32,
    lease: String,
    generation: String,
    identity: super::Identity,
}

#[cfg(all(windows, feature = "windows-automation", not(any(test, test_support))))]
impl FocusReturn {
    pub fn from_foreground(ticket: u32) -> Option<Self> {
        let active = ACTIVE.locked();
        let held = active.as_ref().filter(|a| a.ticket == ticket && super::door::program_ms() < a.until)?;
        let identity = super::Identity::parse(&held.window).ok()?;
        if super::system::System.foreground() != Some(identity.hwnd) { return None }
        Some(Self { ticket, lease: held.lease.clone(), generation: held.generation.clone(), identity })
    }

    pub fn restore(self, strip: u64) {
        use super::system::System;
        let current = || ACTIVE.locked().as_ref().is_some_and(|a| {
            a.ticket == self.ticket && a.lease == self.lease && a.generation == self.generation
                && a.window == self.identity.token() && System.now() < a.until
        });
        if System.foreground() != Some(strip) || !current() { return }
        let Ok((live, _)) = super::ops::vouched(&System, &self.identity, None, false) else { return };
        super::system::hand_back_if(&live.window, budget::deadline(250), |front| front == strip && current());
    }
}

#[cfg(test)]
#[test]
fn thumbnails_reject_closed_expired_replaced_or_revoked_tickets() {
    use super::fake_tests::{Fake, WINDOW};
    use std::sync::atomic::AtomicBool;
    let mut fake = Fake::new();
    let looks = Looks::new(Boundary);
    let offer = looks.offer(&fake, 1);
    let ticket = offer.windows[0].id;
    let open = AtomicBool::new(true);
    let now = fake.now();
    let read = || looks.preview_identity(ticket, 2000, now, &open);
    let before = read().unwrap();
    assert_eq!(before.hwnd, WINDOW);
    assert!(looks.preview_identity(ticket, 2001, now, &open).is_none());
    assert!(looks.preview_identity(ticket, 2000, now + TICKET_MS, &open).is_none());
    assert!(super::ops::vouched(&fake, &before, None, false).is_ok());
    fake.program_mut(before.pid).started += 1;
    assert!(super::ops::vouched(&fake, &before, None, false).is_err());
    // Simulate closing the picker during PrintWindow, before publishing.
    open.store(false, Ordering::Release);
    assert!(read().is_none());
    let reopened = AtomicBool::new(true);
    looks.tear_up();
    assert!(looks.preview_identity(ticket, 2000, now, &reopened).is_none());
}
