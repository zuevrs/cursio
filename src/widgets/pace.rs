//! How often what never ends asks for a frame (F09). The breathing dot, the word that shimmers, the sign of work and the ripples of the empty
//! window each ask a timer for their next frame, 24 times a second, for as long as they are on the screen and an agent works. On a
//! Mac that runs on its battery, that is in Low Power Mode or that has told the system it is hot, that is a cost whose use nobody sees, so those loops
//! ask for fewer frames: half of them on the battery, a quarter in Low Power Mode and where the system itself says that it is under thermal strain
//! (`Serious` or `Critical`). The loops are still the same loops, and the one pace is worked out here for all of them, so that two of them are never at
//! two paces.
//!
//! A window that is hidden or covered asks for none: GPUI's platform requests no frame for a window that is not visible (`WindowVisibility::Hidden`),
//! and the timer of a loop is set while its frame is laid out, so the loops of a window that nobody can see stop by themselves and start again with the
//! first frame that is drawn. A window that is not in front but can be seen keeps the pace that its machine gives it. The marks that stand still while
//! the Thread's own line moves (`work_motion`, A829) are untouched: this is about the pace of what moves, not about what moves.

use gpui_kit::{App, ThermalState};
use std::sync::atomic::{AtomicBool, Ordering};

/// What a machine says about itself that the pace of a loop follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    /// The Mac runs on its battery, and not on a power adapter or a UPS (a Mac with no battery never is).
    pub battery: bool,
    /// Low Power Mode is on (the person asked the Mac to spend less).
    pub low_power: bool,
    /// The system has said that it is hot enough to slow itself (`ThermalState::Serious` or `Critical`).
    pub hot: bool,
}

/// How much of its pace a loop keeps on the battery.
pub const ON_BATTERY: f32 = 0.5;
/// How much of its pace a loop keeps in Low Power Mode and where the machine is hot.
pub const SAVING: f32 = 0.25;
/// The fewest frames a second that a loop is asked for, so that what breathes still moves while it saves all it can (a loop that has fewer to begin with keeps its own).
const LEAST_FPS: f32 = 2.0;

/// How much of its full pace a loop keeps on `machine`: all of it on power, half on the battery, a quarter in Low Power Mode or where it is hot.
pub fn share(machine: Machine) -> f32 {
    if machine.low_power || machine.hot {
        SAVING
    } else if machine.battery {
        ON_BATTERY
    } else {
        1.0
    }
}

/// The frames a second that a loop whose full pace is `full` is asked for on `machine`.
pub fn pace_for(full: f32, machine: Machine) -> f32 {
    (full * share(machine)).max(LEAST_FPS.min(full))
}

/// The frames a second that a loop whose full pace is `full` is asked for on this machine, now.
pub fn paced(full: f32) -> f32 {
    pace_for(full, machine())
}

/// Whether the system said that it is hot, as the platform last told (`watch_thermal`). A bit that is read on every loop's frame, so it is not asked for.
static HOT: AtomicBool = AtomicBool::new(false);

/// Whether the system said that it is critically hot (`ThermalState::Critical`), as the platform last told: the one state in which the hold that keeps the Mac awake lets go of it.
static CRITICAL: AtomicBool = AtomicBool::new(false);

/// Whether the system said, by its own notification, that it is critically hot. A test does not ask it: what it says is the machine's and not the test's (`this_computer::power::assume`).
#[cfg_attr(test, allow(dead_code))]
pub fn critically_hot() -> bool {
    CRITICAL.load(Ordering::Relaxed)
}

/// Takes what the platform says of the heat now, and again whenever it changes. The first call begins the listening; the later ones only read.
pub fn watch_thermal(cx: &mut App) {
    note_thermal(cx.thermal_state());
    static LISTENING: std::sync::Once = std::sync::Once::new();
    LISTENING.call_once(|| {
        cx.on_thermal_state_change(|cx| note_thermal(cx.thermal_state())).detach();
    });
}

/// Takes what the platform says of the heat: `Serious` and `Critical` are hot enough to slow the loops, `Nominal` and `Fair` are not.
pub fn note_thermal(state: ThermalState) {
    HOT.store(matches!(state, ThermalState::Serious | ThermalState::Critical), Ordering::Relaxed);
    CRITICAL.store(matches!(state, ThermalState::Critical), Ordering::Relaxed);
}

/// What this machine is, now, from the system: the power source and Low Power Mode are read at most every few seconds, since the loops ask at each of
/// their frames and neither changes that fast.
#[cfg(not(test))]
pub fn machine() -> Machine {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    const BELIEVED: Duration = Duration::from_secs(5);
    static LAST: Mutex<Option<(Instant, Machine)>> = Mutex::new(None);
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, machine)) = *last
        && now.saturating_duration_since(at) < BELIEVED
    {
        return machine;
    }
    let machine = read_now();
    *last = Some((now, machine));
    machine
}

/// A test never reads the machine that it runs on: it is on power unless the test says (`assume`), so that what a test pins does not depend on the Mac it runs on.
#[cfg(test)]
pub fn machine() -> Machine {
    ASSUMED.with(std::cell::Cell::get)
}

#[cfg(test)]
std::thread_local! {
    static ASSUMED: std::cell::Cell<Machine> = const { std::cell::Cell::new(Machine { battery: false, low_power: false, hot: false }) };
}

/// The machine that a test is on until the guard is dropped, which puts it back on power.
#[cfg(test)]
pub fn assume(machine: Machine) -> Assumed {
    ASSUMED.with(|cell| cell.set(machine));
    Assumed
}

/// What `assume` gives back: when it is dropped, also when a test fails on the way, the machine is on power again.
#[cfg(test)]
pub struct Assumed;

#[cfg(test)]
impl Drop for Assumed {
    fn drop(&mut self) {
        ASSUMED.with(|cell| cell.set(Machine::default()));
    }
}

/// The machine as the system says it is, read now.
pub fn read_now() -> Machine {
    #[cfg(target_os = "macos")]
    {
        Machine { battery: system::on_battery(), low_power: system::low_power(), hot: HOT.load(Ordering::Relaxed) }
    }
    #[cfg(not(target_os = "macos"))]
    {
        Machine { hot: HOT.load(Ordering::Relaxed), ..Machine::default() }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use core_foundation::base::{CFType, CFTypeRef, TCFType};
    use core_foundation::string::{CFString, CFStringRef};
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
        fn IOPSGetProvidingPowerSourceType(snapshot: CFTypeRef) -> CFStringRef;
    }

    /// Whether the Mac runs on its battery now (`Battery Power`), and not on an adapter (`AC Power`) or a UPS: the power source that provides the power.
    pub fn on_battery() -> bool {
        // SAFETY: `IOPSCopyPowerSourcesInfo` follows the create rule, so the snapshot is ours and `CFType` lets it go; `IOPSGetProvidingPowerSourceType`
        // follows the get rule, so the string lives as long as the snapshot, and it is turned into a `String` before the snapshot is dropped.
        unsafe {
            let raw = IOPSCopyPowerSourcesInfo();
            if raw.is_null() {
                return false;
            }
            let snapshot = CFType::wrap_under_create_rule(raw);
            let source = IOPSGetProvidingPowerSourceType(snapshot.as_CFTypeRef());
            if source.is_null() {
                return false;
            }
            // The system names the source it draws on in its own words (Battery Power, AC Power, UPS Power): read here, never shown.
            CFString::wrap_under_get_rule(source).to_string().starts_with("Battery")
        }
    }

    /// Whether Low Power Mode is on: the one call that `NSProcessInfo` has for it, `isLowPowerModeEnabled`.
    pub fn low_power() -> bool {
        // Foundation's own class, which every process that has a window has loaded, so the macro finds it. Naming it through the macro, and not as a string,
        // also keeps its name out of the texts that the words lint counts as the window's own.
        let class = objc2::class!(NSProcessInfo);
        // SAFETY: `processInfo` is the process's shared object (never nil), and `isLowPowerModeEnabled` is a getter that takes nothing and answers a BOOL.
        unsafe {
            let info: *mut AnyObject = msg_send![class, processInfo];
            if info.is_null() {
                return false;
            }
            let on: Bool = msg_send![info, isLowPowerModeEnabled];
            on.as_bool()
        }
    }
}
