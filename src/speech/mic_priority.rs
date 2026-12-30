//! Input preferences and a local recording for checking the selected microphone.

use std::time::{Duration, Instant};
use std::sync::{Condvar, Mutex};

/// Counts describe UI state. Only the handle that closes the native stream
/// can release this claim, even after its window has forgotten the capture.
#[derive(Default)]
pub(crate) struct AudioOwner {
    busy: Mutex<bool>,
    closed: Condvar,
}

pub(crate) static AUDIO: AudioOwner = AudioOwner { busy: Mutex::new(false), closed: Condvar::new() };

pub(crate) struct AudioLease<'a>(&'a AudioOwner);

impl AudioOwner {
    pub(crate) fn claim(&self, wait: Duration) -> Option<AudioLease<'_>> {
        let busy = self.busy.lock().ok()?;
        let (mut busy, _) = self.closed.wait_timeout_while(busy, wait, |busy| *busy).ok()?;
        if *busy { return None }
        *busy = true;
        Some(AudioLease(self))
    }

    pub(crate) fn busy(&self) -> bool {
        self.busy.lock().map_or(true, |busy| *busy)
    }
}

impl Drop for AudioLease<'_> {
    fn drop(&mut self) {
        if let Ok(mut busy) = self.0.busy.lock() {
            *busy = false;
            self.0.closed.notify_one();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicKind {
    BuiltIn,
    Usb,
    Bluetooth,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MicDevice {
    pub id: String,
    pub name: String,
    pub kind: MicKind,
    pub connected: bool,
}

/// No match can mean either a missing choice or an empty preference list.
pub fn resolve_priority<'a>(priority_order: &[String], available: &'a [MicDevice]) -> Option<&'a MicDevice> {
    priority_order.iter().filter(|id| !id.is_empty()).find_map(|id| {
        available.iter().find(|mic| mic.connected && mic.id == *id)
    })
}

/// WASAPI opens a capture endpoint by ID. The console role is the normal
/// input. A multimedia fallback is only for a machine without that role.
/// WinRT cannot be bound to an ID, so a split default must not be used there.
#[cfg(any(windows, test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WindowsEndpoint {
    pub id: String,
    pub online: bool,
}

#[cfg(any(windows, test))]
impl WindowsEndpoint {
    pub(crate) fn resolve(order: &[String], mut active: impl FnMut(&str) -> Option<String>,
        console: Option<String>, media: Option<String>, communications: Option<String>) -> Option<Self> {
        let id = if order.iter().all(String::is_empty) {
            console.clone().or_else(|| media.clone())?
        } else {
            order.iter().filter(|id| !id.is_empty()).find_map(|id| active(id))?
        };
        let online = [&console, &media, &communications].iter().all(|role| role.as_ref() == Some(&id));
        Some(Self { id, online })
    }

    /// The old picker saved WinMM manufacturer, product and truncated name.
    /// Two such entries may refer to different devices. Never guess which.
    pub(crate) fn legacy<'a>(key: &str, entries: &'a [(String, String)]) -> Option<&'a str> {
        let mut matches = entries.iter().filter(|(old, _)| old == key);
        let id = &matches.next()?.1;
        matches.next().is_none().then_some(id)
    }
}

#[cfg(all(windows, feature = "gui"))]
pub(crate) fn install_live_audio() {
    use crate::codex_bridge::subscription::{Audio, Microphone, install_audio};
    install_audio(Audio {
        claim: || Some(Box::new(AUDIO.claim(Duration::from_secs(2))?)),
        input: |order| {
            let input = WindowsEndpoint::current(order)?;
            let devices = WindowsEndpoint::devices();
            let mic = devices.iter().find(|mic| mic.connected && mic.id == input.id)?;
            if devices.iter().filter(|other| other.connected && other.name == mic.name).count() != 1 { return None }
            Some(Microphone { uid: input.id, name: mic.name.clone(), handle: 0, source: None })
        },
    });
}

#[cfg(all(target_os = "macos", feature = "gui"))]
pub(crate) fn install_live_audio() {
    use crate::codex_bridge::subscription::{Audio, Microphone, install_audio};
    install_audio(Audio {
        claim: || Some(Box::new(AUDIO.claim(Duration::from_secs(2))?)),
        input: |order| {
            let input = MacInput::current(order)?;
            let devices = MacInput::devices();
            let mic = devices.iter().find(|mic| mic.id == input.uid)?;
            if devices.iter().filter(|other| other.name == mic.name).count() != 1 || !input.still_connected()
                || mic.name != input.name() { return None }
            Some(Microphone { uid: input.uid, name: mic.name.clone(), handle: input.device, source: input.source })
        },
    });
}

/// A UID survives a reconnect. The numeric handle and jack source belong to
/// just this connection, so a new stream must resolve the UID again.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MacInput {
    pub device: u32,
    pub uid: String,
    pub source: Option<u32>,
}

#[cfg(any(target_os = "macos", test))]
impl MacInput {
    pub(crate) fn resolve(order: &[String], mut lookup: impl FnMut(&str) -> Option<Self>,
        default: impl FnOnce() -> Option<Self>) -> Option<Self> {
        if order.iter().all(String::is_empty) { return default() }
        order.iter().filter(|uid| !uid.is_empty()).find_map(|uid| {
            lookup(uid).filter(|input| input.device != 0 && input.uid == *uid)
        })
    }

    /// Never authorize capture on an input the unit silently substituted.
    pub(crate) fn bind(&self, set: impl FnOnce(u32) -> bool, verify: impl FnOnce() -> bool) -> bool {
        set(self.device) && verify()
    }

    /// Check the device the unit actually opened, including after engine startup.
    pub(crate) fn matches(&self, actual: Option<u32>, live: Option<&Self>) -> bool {
        actual == Some(self.device) && live == Some(self)
    }
}

const CAPACITY: usize = 10 * 16_000;

/// Signed 16-bit mono at 16 kHz. Playback borrows the two halves in time order.
pub struct LoopbackBuffer {
    pcm: Box<[i16]>,
    next: usize,
    len: usize,
    level: f32,
    peak: f32,
}

impl Default for LoopbackBuffer {
    fn default() -> Self {
        Self { pcm: vec![0; CAPACITY].into_boxed_slice(), next: 0, len: 0, level: -96.0, peak: -96.0 }
    }
}

impl LoopbackBuffer {
    pub fn push(&mut self, block: &[i16]) {
        if block.is_empty() {
            return;
        }
        let block = &block[block.len().saturating_sub(CAPACITY)..];
        let energy: f64 = block.iter().map(|&s| f64::from(s).powi(2)).sum();
        let rms = (energy / block.len() as f64).sqrt() / 32768.0;
        self.level = (20.0 * rms.log10()).max(-96.0) as f32;
        self.peak = self.peak.max(self.level);

        let first = block.len().min(CAPACITY - self.next);
        self.pcm[self.next..self.next + first].copy_from_slice(&block[..first]);
        self.pcm[..block.len() - first].copy_from_slice(&block[first..]);
        self.next = (self.next + block.len()) % CAPACITY;
        self.len = (self.len + block.len()).min(CAPACITY);
    }

    pub fn samples(&self) -> (&[i16], &[i16]) {
        (&self.pcm[self.next..self.len], &self.pcm[..self.next])
    }

    /// Latest block RMS in dBFS, with a finite floor for silence.
    pub fn level_db(&self) -> f32 {
        self.level
    }

    /// Highest block RMS since the test began.
    pub fn peak_db(&self) -> f32 {
        self.peak
    }

    /// Revalidate after the queue stops. A new handle for the same UID
    /// starts with an empty recording, even if the old ring was already full.
    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn validate(&mut self, opened: &MacInput, live: Option<&MacInput>) -> bool {
        if live == Some(opened) { return true }
        self.clear();
        false
    }

    pub fn clear(&mut self) {
        self.pcm.fill(0);
        std::hint::black_box(&self.pcm[..]);
        self.next = 0;
        self.len = 0;
        self.level = -96.0;
        self.peak = -96.0;
    }
}

impl Drop for LoopbackBuffer {
    fn drop(&mut self) {
        self.clear();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording {
    Start,
    Stop,
}

/// Start on press so that a long hold includes the first syllable.
#[derive(Default)]
pub struct HoldOrToggle {
    pressed: Option<Instant>,
    latched: bool,
}

impl HoldOrToggle {
    pub fn down(&mut self, now: Instant) -> Option<Recording> {
        if self.pressed.is_some() {
            return None;
        }
        self.pressed = Some(now);
        (!self.latched).then_some(Recording::Start)
    }

    pub fn up(&mut self, now: Instant) -> Option<Recording> {
        let elapsed = now.saturating_duration_since(self.pressed.take()?);
        self.latched = !self.latched && elapsed < Duration::from_millis(300);
        (!self.latched).then_some(Recording::Stop)
    }

    /// Forget the gesture on cancellation, capture failure or an external stop.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// EndpointFormFactor values from the audio API. Display names can be edited or localized.
#[cfg(feature = "gui")]
pub mod endpoint {
    use crate::voice::turns::Route;

    pub fn classify_endpoint(form_factor: u32, _name: &str) -> Route {
        const SPEAKERS: u32 = 1;
        const HEADPHONES: u32 = 3;
        const HEADSET: u32 = 5;
        match form_factor {
            HEADPHONES => Route::Headphones,
            HEADSET => Route::Headset,
            SPEAKERS => Route::Speakers,
            _ => Route::Unknown,
        }
    }

    #[cfg(windows)]
    pub fn read() -> Route {
        use crate::voice::turns::{Routes, SystemRoutes};
        SystemRoutes.route()
    }

    #[cfg(test)]
    #[test]
    fn only_a_known_form_factor_identifies_a_route() {
        for (factor, expected) in [(1, Route::Speakers), (2, Route::Unknown), (3, Route::Headphones),
                                   (5, Route::Headset), (0, Route::Unknown), (99, Route::Unknown)] {
            assert_eq!(classify_endpoint(factor, "Headphones"), expected);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_prefers_active_endpoint_ids_and_never_guesses_a_bluetooth_profile() {
        let choose = |ids: &[&str], order: &[String], console: Option<&str>, media: &str| {
            WindowsEndpoint::resolve(order, |id| ids.contains(&id).then(|| id.to_owned()),
                console.map(String::from), Some(media.into()), Some(media.into()))
        };
        let order = ["hands-free".into(), "usb".into()];
        let first = choose(&["usb", "hands-free"], &order, Some("built-in"), "usb").unwrap();
        assert_eq!(first.id, "hands-free");
        assert!(!first.online);
        assert!(choose(&["stereo"], &order, Some("built-in"), "usb").is_none());
        let next = choose(&["usb"], &order, Some("usb"), "usb").unwrap();
        assert_eq!(next.id, "usb");
        assert!(next.online);
        assert_ne!(first, next);
        assert_eq!(choose(&["hands-free"], &order, Some("built-in"), "usb"), Some(first));
        assert_eq!(choose(&[], &[], None, "usb").unwrap().id, "usb");
        let split = choose(&[], &[], Some("console"), "media").unwrap();
        assert_eq!(split.id, "console");
        assert!(!split.online);
        let old = [("winmm:1:2:Desk".into(), "one".into()), ("winmm:1:2:Desk".into(), "two".into())];
        assert_eq!(WindowsEndpoint::legacy("winmm:1:2:Desk", &old[..1]), Some("one"));
        assert!(WindowsEndpoint::legacy("winmm:1:2:Desk", &old).is_none());
    }

    #[test]
    fn hangup_does_not_release_the_stream_until_the_owner_closes_it() {
        let owner = AudioOwner::default();
        for _ in 0..8 {
            let host = owner.claim(Duration::ZERO).unwrap();
            std::thread::scope(|scope| {
                let (close, closing) = std::sync::mpsc::channel();
                scope.spawn(move || {
                    closing.recv().unwrap();
                    drop(host);
                });
                assert!(owner.busy());
                assert!(owner.claim(Duration::ZERO).is_none());
                close.send(()).unwrap();
                let dictation = owner.claim(Duration::from_secs(5)).unwrap();
                assert!(owner.claim(Duration::ZERO).is_none());
                drop(dictation);
                let call = owner.claim(Duration::ZERO).unwrap();
                assert!(owner.claim(Duration::ZERO).is_none());
                drop(call);
            });
            assert!(!owner.busy());
        }
    }

    #[test]
    fn reconnect_restores_priority_and_a_missing_id_never_matches_by_name() {
        let mic = |id: &str, connected| MicDevice {
            id: id.into(), name: "same".into(), kind: MicKind::Usb, connected,
        };
        let mut devices = [mic("b", true), mic("a", false)];
        let order = ["a".into(), "b".into()];
        assert_eq!(resolve_priority(&order, &devices), Some(&devices[0]));
        devices[1].connected = true;
        assert_eq!(resolve_priority(&order, &devices), Some(&devices[1]));
        assert_eq!(resolve_priority(&[], &devices), None);
        assert_eq!(resolve_priority(&["missing".into()], &devices), None);
    }

    #[test]
    fn saved_usb_beats_default_and_reconnect_resolves_a_new_handle() {
        let input = |uid: &str, device| MacInput { uid: uid.into(), device, source: None };
        let laptop = input("built-in", 4);
        let order = ["missing".into(), "usb".into(), "desk".into()];
        let choose = |devices: &[MacInput]| MacInput::resolve(&order,
            |uid| devices.iter().find(|candidate| candidate.uid == uid).cloned(), || Some(laptop.clone())).unwrap();
        let desk = input("desk", 8);
        let usb = input("usb", 11);
        let active = choose(&[desk.clone(), usb.clone()]);
        assert_eq!(active, usb);
        let unit = std::cell::Cell::new(laptop.device);
        assert!(active.bind(|id| { unit.set(id); true }, || active.matches(Some(unit.get()), Some(&usb))));
        assert_eq!(unit.get(), 11);
        assert!(!active.bind(|_| false, || panic!("a failed setter cannot authorize a stream")));
        assert!(!active.bind(|_| true, || active.matches(Some(laptop.device), Some(&usb))));
        assert!(!active.matches(Some(laptop.device), Some(&usb)));
        assert!(!active.matches(Some(11), None));
        assert_eq!(choose(&[input("usb", 0), desk.clone()]), desk);
        // Losing all saved inputs requires an explicit new choice.
        assert_eq!(MacInput::resolve(&order, |_| None, || Some(laptop.clone())), None);
        assert_eq!(MacInput::resolve(&[], |_| None, || Some(laptop.clone())), Some(laptop.clone()));
        let returned = choose(&[input("usb", 35)]);
        assert!(!active.matches(Some(11), Some(&returned)));
        assert!(returned.matches(Some(35), Some(&returned)));
        assert_eq!(MacInput::resolve(&order, |_| Some(input("reused", 11)), || None), None);
    }

    #[test]
    fn unplug_and_fast_reconnect_discard_all_loopback_samples() {
        let usb = MacInput { uid: "usb".into(), device: 12, source: None };
        let reconnected = MacInput { device: 31, ..usb.clone() };
        for replacement in [None, Some(&reconnected)] {
            let mut ring = LoopbackBuffer::default();
            ring.push(&vec![123; CAPACITY]);
            ring.push(&[456]);
            assert!(!ring.validate(&usb, replacement));
            assert!(ring.pcm.iter().all(|&sample| sample == 0));
            ring.push(&[789]);
            assert!(ring.validate(&reconnected, Some(&reconnected)));
            assert_eq!(ring.samples(), (&[][..], &[789][..]));
        }
    }

    #[test]
    fn wraps_in_order_and_erases_the_whole_recording() {
        let mut buffer = LoopbackBuffer::default();
        buffer.push(&vec![1; CAPACITY - 1]);
        buffer.push(&[2, 3]);
        let (a, b) = buffer.samples();
        assert_eq!(a.len() + b.len(), CAPACITY);
        assert_eq!(a.last(), Some(&2));
        assert_eq!(b, &[3]);
        buffer.push(&vec![4; CAPACITY + 1]);
        let (a, b) = buffer.samples();
        assert_eq!(a.len() + b.len(), CAPACITY);
        assert!(a.iter().chain(b).all(|&s| s == 4));
        buffer.clear();
        assert!(buffer.pcm.iter().all(|&s| s == 0));
        assert_eq!(buffer.samples(), (&[][..], &[][..]));
        assert_eq!(buffer.peak_db(), -96.0);
    }

    #[test]
    fn meter_distinguishes_block_rms_from_peak() {
        let mut buffer = LoopbackBuffer::default();
        buffer.push(&[i16::MIN, 0]);
        assert!((buffer.level_db() + 3.01).abs() < 0.01);
        buffer.push(&[0]);
        assert_eq!(buffer.level_db(), -96.0);
        assert!(buffer.peak_db() > buffer.level_db());
    }

    #[test]
    fn tap_hold_repeat_and_late_release() {
        let mut key = HoldOrToggle::default();
        let t = Instant::now();
        let end = t + Duration::from_millis(299);
        assert_eq!(key.down(t), Some(Recording::Start));
        assert_eq!(key.down(t), None);
        assert_eq!(key.up(end), None);
        assert_eq!(key.down(end), None);
        assert_eq!(key.up(end), Some(Recording::Stop));
        assert_eq!(key.down(end), Some(Recording::Start));
        assert_eq!(key.up(end + Duration::from_millis(300)), Some(Recording::Stop));
        assert_eq!(key.down(end), Some(Recording::Start));
        key.reset();
        assert_eq!(key.up(end), None);
    }
}
