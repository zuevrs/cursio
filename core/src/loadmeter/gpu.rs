//! What the I/O registry of a Mac says of the GPU (b1708; the GPU card of the Diagnostics page reads it, `diag_live::gpu`). It is read the way the system's own monitors read it. Each program that has a
//! connection to the graphics accelerator has an entry of its own in the registry that says who it is (`IOUserClientCreator`, written `pid 412, WindowServer`) and keeps the nanoseconds of GPU time the
//! program has used since it began (`accumulatedGPUTime`, in the entry's `AppUsage`); the accelerator's own entry says how busy the whole device was (`Device Utilization %`). Nothing is asked of any
//! program and nothing is read of any program but that name; the reader needs no right but the one every program has to ask the registry. Another system has no registry, and `read` says nothing there.

use std::time::Instant;

/// A program that has a connection to the accelerator, and the GPU time it has used since it began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub pid: u32,
    pub name: String,
    pub nanos: u64,
}

/// What the registry said at one moment.
#[derive(Clone, Debug)]
pub struct Reading {
    pub at: Instant,
    /// How busy the whole device was, in whole percent, as the accelerator says it; none where it does not.
    pub busy: Option<u32>,
    pub clients: Vec<Client>,
}

/// The pid and the name out of an entry's `IOUserClientCreator`: `pid 412, WindowServer`. A text of another shape is no one. Only the Mac's registry reads it (and the tests), so no other system's build has it.
#[cfg(any(target_os = "macos", test))]
pub fn parse_creator(text: &str) -> Option<(u32, String)> {
    let rest = text.trim().strip_prefix("pid ")?;
    let (pid, name) = rest.split_once(',')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    Some((pid.trim().parse().ok()?, crate::window_log::tidy(name, 80)))
}

/// The registry as it stands now; none where there is none to ask or it says nothing.
pub fn read() -> Option<Reading> {
    registry::read()
}

#[cfg(target_os = "macos")]
mod registry {
    use super::{parse_creator, Client, Reading};
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef, CFMutableDictionaryRef};
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use std::ffi::{c_char, c_void};
    use std::time::Instant;

    type IoObject = u32;
    type KernReturn = i32;

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
        fn IOServiceGetMatchingServices(main_port: u32, matching: CFDictionaryRef, existing: *mut IoObject) -> KernReturn;
        fn IOIteratorNext(iterator: IoObject) -> IoObject;
        fn IOObjectRelease(object: IoObject) -> KernReturn;
        fn IORegistryEntryCreateCFProperties(entry: IoObject, properties: *mut CFMutableDictionaryRef, allocator: *const c_void, options: u32) -> KernReturn;
        fn IORegistryEntryGetChildIterator(entry: IoObject, plane: *const c_char, iterator: *mut IoObject) -> KernReturn;
    }

    /// How many entries one walk looks at: a registry that says more is not trusted.
    const MOST_ENTRIES: usize = 512;

    /// An entry of the registry that is let go when it is dropped.
    struct Entry(IoObject);

    impl Drop for Entry {
        fn drop(&mut self) {
            unsafe { IOObjectRelease(self.0) };
        }
    }

    type Properties = CFDictionary<CFString, CFType>;

    fn drain(iterator: IoObject) -> Vec<Entry> {
        let owner = Entry(iterator);
        let mut found = Vec::new();
        while found.len() < MOST_ENTRIES {
            let next = unsafe { IOIteratorNext(owner.0) };
            if next == 0 {
                break;
            }
            found.push(Entry(next));
        }
        found
    }

    fn properties(entry: &Entry) -> Option<Properties> {
        let mut made: CFMutableDictionaryRef = std::ptr::null_mut();
        let status = unsafe { IORegistryEntryCreateCFProperties(entry.0, &mut made, std::ptr::null(), 0) };
        if status != 0 || made.is_null() {
            return None;
        }
        Some(unsafe { CFDictionary::wrap_under_create_rule(made as CFDictionaryRef) })
    }

    fn text(dictionary: &Properties, key: &'static str) -> Option<String> {
        let key = CFString::from_static_string(key);
        Some(dictionary.find(&key)?.downcast::<CFString>()?.to_string())
    }

    /// The numbers of `AppUsage` that say `accumulatedGPUTime`, summed: one entry for each queue the program has used.
    fn nanos_of(dictionary: &Properties) -> u64 {
        let key = CFString::from_static_string("AppUsage");
        let Some(usage) = dictionary.find(&key).and_then(|value| value.downcast::<core_foundation::array::CFArray>()) else { return 0 };
        let mut sum = 0u64;
        for item in usage.iter() {
            let Some(row) = (unsafe { CFType::wrap_under_get_rule(*item as _) }).downcast::<CFDictionary>() else { continue };
            let time = CFString::from_static_string("accumulatedGPUTime");
            let Some(value) = row.find(time.as_concrete_TypeRef() as *const c_void) else { continue };
            let Some(nanos) = (unsafe { CFType::wrap_under_get_rule(*value as _) }).downcast::<CFNumber>().and_then(|number| number.to_i64()) else { continue };
            sum = sum.saturating_add(nanos.max(0) as u64);
        }
        sum
    }

    /// How busy the device says it is: the whole percent of `Device Utilization %` in the accelerator's `PerformanceStatistics`.
    fn busy_of(dictionary: &Properties) -> Option<u32> {
        let key = CFString::from_static_string("PerformanceStatistics");
        let stats = dictionary.find(&key)?.downcast::<CFDictionary>()?;
        let name = CFString::from_static_string("Device Utilization %");
        let value = stats.find(name.as_concrete_TypeRef() as *const c_void)?;
        let percent = (unsafe { CFType::wrap_under_get_rule(*value as _) }).downcast::<CFNumber>()?.to_i64()?;
        Some(percent.clamp(0, 100) as u32)
    }

    pub fn read() -> Option<Reading> {
        let at = Instant::now();
        let mut iterator: IoObject = 0;
        let matching = unsafe { IOServiceMatching(c"IOAccelerator".as_ptr()) };
        if matching.is_null() {
            return None;
        }
        // The matching dictionary is given away to this call, which lets it go.
        if unsafe { IOServiceGetMatchingServices(0, matching as CFDictionaryRef, &mut iterator) } != 0 || iterator == 0 {
            return None;
        }
        let mut busy = None;
        let mut clients = Vec::new();
        for accelerator in drain(iterator) {
            if let Some(own) = properties(&accelerator) {
                busy = busy.or_else(|| busy_of(&own));
            }
            let mut children: IoObject = 0;
            if unsafe { IORegistryEntryGetChildIterator(accelerator.0, c"IOService".as_ptr(), &mut children) } != 0 || children == 0 {
                continue;
            }
            for child in drain(children) {
                let Some(own) = properties(&child) else { continue };
                let Some((pid, name)) = text(&own, "IOUserClientCreator").and_then(|creator| parse_creator(&creator)) else { continue };
                clients.push(Client { pid, name, nanos: nanos_of(&own) });
            }
        }
        Some(Reading { at, busy, clients })
    }
}

#[cfg(not(target_os = "macos"))]
mod registry {
    use super::Reading;

    pub fn read() -> Option<Reading> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_creator_of_a_connection_is_a_pid_and_a_name() {
        assert_eq!(parse_creator("pid 412, WindowServer"), Some((412, "WindowServer".to_string())));
        assert_eq!(parse_creator("  pid 7,Cursio  "), Some((7, "Cursio".to_string())));
        assert_eq!(parse_creator("pid 88, Google Chrome Helper (GPU)"), Some((88, "Google Chrome Helper (GPU)".to_string())), "a name may have spaces and brackets");
        for bad in ["", "WindowServer", "pid , x", "pid x, y", "pid 5,", "pid 5, ", "pid -1, x", "412, x"] {
            assert_eq!(parse_creator(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_name_that_a_program_gave_is_made_safe_for_a_line() {
        let (_, name) = parse_creator("pid 9, evil\nname\u{1b}[2J").expect("a creator");
        assert!(!name.contains('\n') && !name.contains('\u{1b}'), "{name:?}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_mac_answers_or_says_nothing_and_never_more_than_the_limits_allow() {
        // A Mac with no graphics accelerator to ask (a virtual machine) gives none; one with it gives names that are safe lines and counts that are numbers.
        if let Some(now) = registry::read() {
            assert!(now.busy.is_none_or(|busy| busy <= 100));
            assert!(now.clients.len() <= 512);
            for client in &now.clients {
                assert!(!client.name.is_empty() && !client.name.contains('\n'), "{:?}", client.name);
            }
        }
    }
}
