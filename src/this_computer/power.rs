//! What this computer has left to spend: whether it runs on its battery and how much of it is left, and whether it is critically hot. The hold that keeps the Mac awake while agents work
//! (`workspace::awake`) lets go of the Mac when it is on its battery and nearly empty, or critically hot, and the line under the row of the setting says why while that holds. `lets_go` is the
//! rule as a plain function over what the system says; `letting_go` asks it of this computer now.
//!
//! The system is asked at most once in `KEPT` and the answer is kept, so that a window that asks at every beat and a page of the settings that asks at every frame never make a call of their own.
//! A computer for a desk (no battery), one that runs on power and a read that gave no charge are never judged low: what is not known of a computer is not held against it. The heat is the
//! system's own word for it, told by its notification (`widgets::critically_hot`).

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// On the battery and below this many percent of charge, the hold lets go.
pub const LOW_PERCENT: u8 = 10;

/// How long a read of the battery is believed. A charge falls a percent in minutes, and nothing here needs it nearer than this.
const KEPT: Duration = Duration::from_secs(30);

/// What the system says of where the power comes from. Only a Mac is read (`read_now`), so the other systems never make most of these.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Battery {
    /// No internal battery is listed: a computer for a desk.
    None,
    /// It runs on power (an adapter), whatever its battery holds.
    OnPower,
    /// It runs on its battery.
    OnBattery,
    /// The system gave no answer, or one that cannot be read.
    Unknown,
}

/// What the system said of the battery: where the power comes from, and the charge in percent where it gave one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub battery: Battery,
    pub charge: Option<u8>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl Reading {
    /// A computer for a desk, which is also what a test is on.
    pub const DESK: Reading = Reading { battery: Battery::None, charge: None };
    /// Nothing is known.
    pub const UNKNOWN: Reading = Reading { battery: Battery::Unknown, charge: None };
}

/// Why the hold lets go of the Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// On the battery, below `LOW_PERCENT`.
    LowBattery,
    /// The system says that the computer is critically hot.
    TooHot,
}

impl Why {
    /// The line under the row of the setting: why the hold is let go, and what brings it back. It names the number that the rule uses.
    pub fn words(self) -> &'static str {
        match self {
            Why::LowBattery => tr!("Paused: battery below 10%. Plug in to resume"),
            Why::TooHot => tr!("Paused: too hot. Resumes when it has cooled"),
        }
    }
}

/// The rule: the hold lets go of the Mac on the battery below `LOW_PERCENT`, and where the computer is critically hot, on power or not. A computer with no battery, one on power, and a battery
/// that the system gave no charge for are never low. Where both hold, the battery is the reason that is said.
pub fn lets_go(battery: Battery, charge: Option<u8>, critically_hot: bool) -> Option<Why> {
    if battery == Battery::OnBattery && charge.is_some_and(|percent| percent < LOW_PERCENT) {
        return Some(Why::LowBattery);
    }
    critically_hot.then_some(Why::TooHot)
}

/// Whether the hold lets go of the Mac now, and why: the rule asked of this computer, by the kept read of its battery and the system's word for its heat.
pub fn letting_go() -> Option<Why> {
    let reading = reading();
    lets_go(reading.battery, reading.charge, heat())
}

/// The charge as a percent of what the battery holds. The system names the charge and the most in one unit, which is percent on a Mac with a battery of its own. None where there is no most.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn percent(now: i64, most: i64) -> Option<u8> {
    if most <= 0 {
        return None;
    }
    u8::try_from(now.clamp(0, most).saturating_mul(100) / most).ok()
}

/// What the battery says at `now`: the answer of `last` while it is younger than `KEPT`, and else what `ask` says, which is then the answer that is kept. A `now` before the
/// time of the kept answer (a clock that went back) is not older than it.
fn kept(last: &Mutex<Option<(Instant, Reading)>>, now: Instant, ask: impl FnOnce() -> Reading) -> Reading {
    let mut last = last.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, answer)) = *last
        && now.saturating_duration_since(at) < KEPT
    {
        return answer;
    }
    let answer = ask();
    *last = Some((now, answer));
    answer
}

/// What the battery says now: read from the system at most once in `KEPT`, and the answer of the last read between.
#[cfg(not(test))]
pub fn reading() -> Reading {
    static LAST: Mutex<Option<(Instant, Reading)>> = Mutex::new(None);
    kept(&LAST, Instant::now(), read_now)
}

/// Whether the system says that this computer is critically hot.
#[cfg(not(test))]
fn heat() -> bool {
    crate::widgets::critically_hot()
}

/// The battery as the system says it is, read now. Only a Mac is read: another system's answer is not known, and so it is never judged low.
#[cfg_attr(test, allow(dead_code))]
fn read_now() -> Reading {
    #[cfg(target_os = "macos")]
    {
        system::read()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Reading::UNKNOWN
    }
}

/// A test never reads the computer that it runs on: it is a computer for a desk that is not hot unless the test says (`assume`), so that what a test pins does not depend on the Mac it runs on.
#[cfg(test)]
pub fn reading() -> Reading {
    ASSUMED.with(|cell| cell.get().0)
}

#[cfg(test)]
fn heat() -> bool {
    ASSUMED.with(|cell| cell.get().1)
}

#[cfg(test)]
std::thread_local! {
    static ASSUMED: std::cell::Cell<(Reading, bool)> = const { std::cell::Cell::new((Reading::DESK, false)) };
}

/// The computer that a test is on until the guard is dropped, which puts it back to a desk that is not hot.
#[cfg(test)]
pub fn assume(reading: Reading, critically_hot: bool) -> Assumed {
    ASSUMED.with(|cell| cell.set((reading, critically_hot)));
    Assumed
}

/// What `assume` gives back: when it is dropped, also when a test fails on the way, the computer is a desk again.
#[cfg(test)]
pub struct Assumed;

#[cfg(test)]
impl Drop for Assumed {
    fn drop(&mut self) {
        ASSUMED.with(|cell| cell.set((Reading::DESK, false)));
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::{Battery, Reading, percent};
    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::{CFType, CFTypeRef, ItemRef, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
        fn IOPSCopyPowerSourcesList(snapshot: CFTypeRef) -> CFArrayRef;
        fn IOPSGetPowerSourceDescription(snapshot: CFTypeRef, source: CFTypeRef) -> CFDictionaryRef;
    }

    /// A number that the system gave for a key, none where it gave no number.
    fn count(value: Option<ItemRef<'_, CFType>>) -> Option<i64> {
        value.and_then(|value| value.downcast::<CFNumber>()).and_then(|value| value.to_i64())
    }

    /// The internal battery among the power sources: where the power comes from and the charge it says. No battery listed is a computer for a desk; no answer at all is not known.
    pub fn read() -> Reading {
        // SAFETY: `IOPSCopyPowerSourcesInfo` and `IOPSCopyPowerSourcesList` follow the create rule, so what they give is ours and the wrappers let it go; `IOPSGetPowerSourceDescription` follows
        // the get rule, so its dictionary lives as long as the snapshot, which outlives the loop, and it is wrapped under the get rule (retained). A null answer at any step is no answer.
        unsafe {
            let raw = IOPSCopyPowerSourcesInfo();
            if raw.is_null() {
                return Reading::UNKNOWN;
            }
            let snapshot = CFType::wrap_under_create_rule(raw);
            let sources = IOPSCopyPowerSourcesList(snapshot.as_CFTypeRef());
            if sources.is_null() {
                return Reading::UNKNOWN;
            }
            let sources: CFArray<CFType> = CFArray::wrap_under_create_rule(sources);
            for source in sources.iter() {
                let description = IOPSGetPowerSourceDescription(snapshot.as_CFTypeRef(), source.as_CFTypeRef());
                if description.is_null() {
                    continue;
                }
                let description: CFDictionary<CFString, CFType> = CFDictionary::wrap_under_get_rule(description);
                // The system's own keys and words for what a source says (`Type`, `InternalBattery`, `Power Source State`, `Battery Power`): a machine reads them here and no person does.
                let get = |key: &'static str| description.find(CFString::from_static_string(key));
                let kind = get("Type").and_then(|value| value.downcast::<CFString>()).map(|value| value.to_string());
                if !matches!(kind.as_deref(), Some("InternalBattery")) {
                    continue;
                }
                let charge = count(get("Current Capacity")).zip(count(get("Max Capacity"))).and_then(|(now, most)| percent(now, most));
                let state = get("Power Source State").and_then(|value| value.downcast::<CFString>()).map(|value| value.to_string());
                let battery = match state.as_deref() {
                    Some(state) if state.starts_with("Battery") => Battery::OnBattery,
                    Some(_) => Battery::OnPower,
                    None => Battery::Unknown,
                };
                return Reading { battery, charge };
            }
            // The system listed no battery of the computer's own: a computer for a desk.
            Reading::DESK
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule, over what the system can say: a desk, power, the battery at the edge of the line, nothing known, and heat.
    #[test]
    fn the_hold_lets_go_on_the_battery_below_ten_percent_or_in_critical_heat_and_never_on_what_is_not_known() {
        let table = [
            ("a desk computer with no battery", Battery::None, None, false, None),
            ("a desk computer that is critically hot", Battery::None, None, true, Some(Why::TooHot)),
            ("on power at 3 percent", Battery::OnPower, Some(3), false, None),
            ("on power and critically hot", Battery::OnPower, Some(80), true, Some(Why::TooHot)),
            ("on the battery at 0 percent", Battery::OnBattery, Some(0), false, Some(Why::LowBattery)),
            ("on the battery at 9 percent", Battery::OnBattery, Some(9), false, Some(Why::LowBattery)),
            ("on the battery at 10 percent", Battery::OnBattery, Some(10), false, None),
            ("on the battery at 11 percent", Battery::OnBattery, Some(11), false, None),
            ("on the battery at 100 percent", Battery::OnBattery, Some(100), false, None),
            ("on the battery with no charge read", Battery::OnBattery, None, false, None),
            ("a computer that the system did not answer for", Battery::Unknown, None, false, None),
            ("an answer that says no source and a charge of 5", Battery::Unknown, Some(5), false, None),
            ("critically hot and low on the battery: the battery is the reason said", Battery::OnBattery, Some(5), true, Some(Why::LowBattery)),
            ("critically hot with the battery full", Battery::OnBattery, Some(95), true, Some(Why::TooHot)),
        ];
        for (what, battery, charge, hot, expected) in table {
            assert_eq!(lets_go(battery, charge, hot), expected, "{what}");
        }
    }

    #[test]
    fn the_charge_is_a_percent_of_what_the_battery_holds_and_nothing_where_there_is_no_most() {
        let table = [((9, 100), Some(9)), ((10, 100), Some(10)), ((50, 200), Some(25)), ((199, 200), Some(99)), ((0, 100), Some(0)), ((101, 100), Some(100)), ((-4, 100), Some(0)), ((5, 0), None), ((5, -1), None)];
        for ((now, most), expected) in table {
            assert_eq!(percent(now, most), expected, "{now} of {most}");
        }
    }

    #[test]
    fn a_test_is_on_a_desk_that_is_not_hot_until_it_says_otherwise_and_goes_back_to_it() {
        assert_eq!(letting_go(), None);
        {
            let _low = assume(Reading { battery: Battery::OnBattery, charge: Some(9) }, false);
            assert_eq!(letting_go(), Some(Why::LowBattery));
        }
        assert_eq!(letting_go(), None, "the guard puts the desk back");
        let _hot = assume(Reading::DESK, true);
        assert_eq!(letting_go(), Some(Why::TooHot));
    }

    /// The line names the number that the rule uses, in both languages, so that a change of the one without the other is found here; and each line has its Russian row.
    #[test]
    fn the_line_that_says_why_names_the_number_that_the_rule_uses_and_has_its_russian_row() {
        let number = format!("{LOW_PERCENT}%");
        assert!(Why::LowBattery.words().contains(&number), "{}", Why::LowBattery.words());
        let (battery, heat) = (Why::LowBattery.words(), Why::TooHot.words());
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        for (english, said) in [(battery, Why::LowBattery.words()), (heat, Why::TooHot.words())] {
            assert_ne!(said, english, "the Russian row is there");
            assert!(!said.chars().any(|letter| letter.is_ascii_alphabetic()), "`{english}` is said `{said}`: no English letter is left");
        }
        assert!(Why::LowBattery.words().contains(&number), "{}", Why::LowBattery.words());
    }

    /// The system is asked once in `KEPT`: the answer is kept between, a clock that went back does not make it old, and the ask after `KEPT` is a new one.
    #[test]
    fn the_read_is_asked_of_the_system_once_in_thirty_seconds_and_kept_between() {
        let (last, start, asked) = (Mutex::new(None), Instant::now(), std::cell::Cell::new(0));
        let ask = |charge: u8| {
            asked.set(asked.get() + 1);
            Reading { battery: Battery::OnBattery, charge: Some(charge) }
        };
        let first = kept(&last, start, || ask(50));
        assert_eq!((first.charge, asked.get()), (Some(50), 1), "the first call asks");
        let between = kept(&last, start + KEPT - Duration::from_secs(1), || ask(40));
        assert_eq!((between.charge, asked.get()), (Some(50), 1), "a call before `KEPT` is over is told what was kept and asks nothing");
        let back = kept(&last, start.checked_sub(Duration::from_secs(5)).unwrap_or(start), || ask(35));
        assert_eq!((back.charge, asked.get()), (Some(50), 1), "a clock that went back is not older than the answer");
        let later = kept(&last, start + KEPT, || ask(30));
        assert_eq!((later.charge, asked.get()), (Some(30), 2), "when `KEPT` is over the system is asked again");
        let next = kept(&last, start + KEPT + Duration::from_secs(1), || ask(20));
        assert_eq!((next.charge, asked.get()), (Some(30), 2), "and that answer is the one that is kept now");
    }

    /// A read of a Mac answers one of the four and is not worse for being asked twice (which one depends on the Mac, so only that it answers).
    #[cfg(target_os = "macos")]
    #[test]
    fn the_read_of_the_power_sources_answers_and_is_the_same_twice() {
        let first = read_now();
        assert!(matches!(first.battery, Battery::None | Battery::OnPower | Battery::OnBattery | Battery::Unknown));
        assert!(first.charge.is_none_or(|percent| percent <= 100), "a charge is a percent: {first:?}");
        assert_eq!(read_now().battery, first.battery, "the power does not come from another place between two reads");
    }
}
