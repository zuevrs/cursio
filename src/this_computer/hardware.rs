//! What the machine that the window is on is, read from the system once: a Mac that lists an internal battery among its power sources is a laptop, one that lists none is a computer for a desk
//! (a Mac mini, a Studio, an iMac, a Mac Pro). The model name does not say it on a Mac with Apple silicon (`Mac14,2` is a MacBook Air and `Mac14,3` a Mac mini), and a power source that is not
//! a battery (an uninterruptible supply on a USB cable) must not make a desk computer a laptop, so what is read is the kind of each source, which the system words `InternalBattery`.

use super::Kind;

/// The kind of machine this is, now. A system that is not read yet (Windows, Linux) is taken to have a battery, so it says laptop, which is what every list said before the kind was asked.
pub(super) fn kind_now() -> Kind {
    #[cfg(target_os = "macos")]
    {
        super::kind_from(system::has_internal_battery())
    }
    #[cfg(not(target_os = "macos"))]
    {
        super::kind_from(true)
    }
}

#[cfg(target_os = "macos")]
mod system {
    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::{CFType, CFTypeRef, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::string::CFString;

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
        fn IOPSCopyPowerSourcesList(snapshot: CFTypeRef) -> CFArrayRef;
        fn IOPSGetPowerSourceDescription(snapshot: CFTypeRef, source: CFTypeRef) -> CFDictionaryRef;
    }

    /// Whether the system lists a power source of the kind `InternalBattery`.
    pub fn has_internal_battery() -> bool {
        // SAFETY: `IOPSCopyPowerSourcesInfo` and `IOPSCopyPowerSourcesList` follow the create rule, so what they give is ours and the wrappers let it go; `IOPSGetPowerSourceDescription`
        // follows the get rule, so its dictionary lives as long as the snapshot, which outlives the loop, and it is wrapped under the get rule (retained). A null answer at any step is
        // no battery.
        unsafe {
            let raw = IOPSCopyPowerSourcesInfo();
            if raw.is_null() {
                return false;
            }
            let snapshot = CFType::wrap_under_create_rule(raw);
            let sources = IOPSCopyPowerSourcesList(snapshot.as_CFTypeRef());
            if sources.is_null() {
                return false;
            }
            let sources: CFArray<CFType> = CFArray::wrap_under_create_rule(sources);
            sources.iter().any(|source| {
                let description = IOPSGetPowerSourceDescription(snapshot.as_CFTypeRef(), source.as_CFTypeRef());
                if description.is_null() {
                    return false;
                }
                let description: CFDictionary<CFString, CFType> = CFDictionary::wrap_under_get_rule(description);
                // The system's own words for the kind of a source (`Type`, `InternalBattery`, `UPS`): read here, never shown.
                description.find(&CFString::from_static_string("Type")).and_then(|kind| kind.downcast::<CFString>()).is_some_and(|kind| kind.to_string() == "InternalBattery")
            })
        }
    }
}
