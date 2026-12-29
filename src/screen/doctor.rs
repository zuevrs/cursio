//! A snapshot for the CLI and Settings. Never request access, capture a frame or send an event.

use serde::Serialize;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CheckStatus {
    Ok,
    Warn,
    Blocked,
    Unsupported,
}

#[derive(Debug, Serialize)]
pub(crate) struct DoctorCheck {
    pub id: &'static str,
    pub label: &'static str,
    pub status: CheckStatus,
    pub detail: &'static str,
    pub fix_hint: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub(crate) struct DoctorReport {
    pub platform: &'static str,
    pub ready_for_ax: bool,
    pub ready_for_visual: bool,
    pub checks: Vec<DoctorCheck>,
}

impl DoctorCheck {
    fn new(id: &'static str, label: &'static str, pass: bool, success: &'static str,
        failure: CheckStatus, detail: &'static str, hint: &'static str) -> Self {
        if pass {
            Self { id, label, status: CheckStatus::Ok, detail: success, fix_hint: None }
        } else {
            Self { id, label, status: failure, detail, fix_hint: Some(hint) }
        }
    }
}

/// Readiness means interactive control. Monitoring and overlay exclusion have fallbacks.
/// Missing required observations must never turn into a positive result.
fn report(platform: &'static str, checks: Vec<DoctorCheck>) -> DoctorReport {
    let passed = |id: &str| checks.iter().any(|c| c.id == id && c.status == CheckStatus::Ok);
    let (ready_for_ax, ready_for_visual) = match platform {
        "macos" => {
            let input = passed("secure_input") && passed("event_posting");
            (input && passed("accessibility"), input && passed("screen_recording"))
        }
        "windows" => {
            let desktop = passed("input_desktop");
            (desktop && passed("uia"), desktop && passed("dpi_awareness"))
        }
        _ => (false, false),
    };
    DoctorReport { platform, ready_for_ax, ready_for_visual, checks }
}

pub(crate) fn format_human(report: &DoctorReport) -> String {
    let ready = |ok| if ok { "ready" } else { "not ready" };
    let mut out = format!("Screen doctor ({})\nAccessibility: {}\nVisual control: {}\n",
        report.platform, ready(report.ready_for_ax), ready(report.ready_for_visual));
    for check in &report.checks {
        let status = match check.status {
            CheckStatus::Ok => "ok",
            CheckStatus::Warn => "warning",
            CheckStatus::Blocked => "blocked",
            CheckStatus::Unsupported => "unsupported",
        };
        let _ = writeln!(out, "[{status}] {}: {}", check.label, check.detail);
        if let Some(hint) = check.fix_hint {
            let _ = writeln!(out, "  {hint}");
        }
    }
    out
}

pub(crate) fn to_json(report: &DoctorReport) -> serde_json::Result<String> {
    serde_json::to_string(report)
}

pub(crate) fn command(rest: &[String]) -> super::Done {
    let args = super::Args::read(rest, &["--json"], &[])?;
    super::only_words(&args, 0, "doctor")?;
    let result = run();
    let out = if args.flag(&["--json"]) {
        format!("{}\n", to_json(&result).map_err(|error| error.to_string())?)
    } else {
        format_human(&result)
    };
    Ok((if result.ready_for_ax && result.ready_for_visual { 0 } else { 1 }, out))
}

#[cfg(any(target_os = "macos", test))]
fn mac_report(record: bool, ax: bool, listen: bool, post: bool, secure: bool, exclusion: bool) -> DoctorReport {
    use CheckStatus::{Blocked, Warn};
    let privacy = crate::os_words::by_system(|| "Open Privacy & Security and allow the app that started this check.",
        || "Review the app's privacy permissions.");
    let backend = if exclusion {
        "ScreenCaptureKit (SCScreenshotManager) with overlay exclusion"
    } else {
        "CoreGraphics for windows, screencapture for fallback and displays."
    };
    report("macos", vec![
        DoctorCheck { id: "capture_backend", label: "Capture backend", status: CheckStatus::Ok, detail: backend, fix_hint: None },
        DoctorCheck::new("screen_recording", "Screen Recording", record, "Capture allowed.", Blocked, "Capture not allowed.", privacy),
        DoctorCheck::new("accessibility", "Accessibility", ax, "Control allowed.", Blocked, "Control not allowed.", privacy),
        DoctorCheck::new("input_monitoring", "Input Monitoring", listen, "Can listen for input.", Warn,
            "Global input monitoring unavailable.", "Allow Input Monitoring if you need global input events."),
        DoctorCheck::new("event_posting", "Event posting", post, "Can send input.", Blocked,
            "Cannot send mouse or keyboard events.", "Review Accessibility access for the app that started this check."),
        DoctorCheck::new("secure_input", "Secure Keyboard Input", !secure, "Inactive.", Blocked,
            "Secure input is active.", "Finish entering private text, leave the protected field and check again."),
        DoctorCheck::new("overlay_exclusion", "Overlay exclusion", exclusion, "Cursio is excluded from native captures.", Warn,
            "Display captures may include overlays.", "Share one window or hide overlays before capture."),
    ])
}

/// Keep the system framework loaded for the lifetime of asynchronous callbacks.
/// Looking up the macOS 14 class does not enumerate windows or prompt for access.
#[cfg(target_os = "macos")]
pub(super) fn screenshot_available() -> bool {
    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const libc::c_char) -> *mut libc::c_void;
    }
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // SAFETY: both names are static, terminated strings. Only Apple's system framework is loaded.
    *AVAILABLE.get_or_init(|| unsafe {
        !libc::dlopen(c"/System/Library/Frameworks/ScreenCaptureKit.framework/ScreenCaptureKit".as_ptr(), libc::RTLD_LAZY).is_null()
            && !objc_getClass(c"SCScreenshotManager".as_ptr()).is_null()
    })
}

/// A failed display capture downgrades preflight until native exclusion succeeds again.
#[cfg(target_os = "macos")]
pub(super) static DISPLAY_FALLBACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(target_os = "macos")]
pub(crate) fn run() -> DoctorReport {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGPreflightListenEventAccess() -> bool;
        fn CGPreflightPostEventAccess() -> bool;
    }
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
    }
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> u8;
    }
    let exclusion = screenshot_available() && !DISPLAY_FALLBACK.load(std::sync::atomic::Ordering::Relaxed);
    // SAFETY: these five permission and state queries take no arguments.
    unsafe {
        mac_report(CGPreflightScreenCaptureAccess(), AXIsProcessTrusted() != 0, CGPreflightListenEventAccess(),
            CGPreflightPostEventAccess(), IsSecureEventInputEnabled() != 0, exclusion)
    }
}

#[cfg(any(windows, test))]
fn windows_report(automation: Option<bool>, desktop: bool, dpi: bool, exclusion: bool) -> DoctorReport {
    use CheckStatus::{Blocked, Unsupported, Warn};
    let uia = match automation {
        Some(available) => DoctorCheck::new("uia", "UI Automation", available, "Automation client available.", Blocked,
            "Cannot create an automation client.", "Restart the app in an interactive session and check again."),
        None => DoctorCheck { id: "uia", label: "UI Automation", status: Unsupported, detail: "Not included in this build.",
            fix_hint: Some("Use a build with windows-automation enabled.") },
    };
    report("windows", vec![
        uia,
        DoctorCheck::new("input_desktop", "Input desktop", desktop, "Default desktop active.", Blocked,
            "Cannot confirm the default input desktop.", "Unlock the session or finish the system prompt and check again."),
        DoctorCheck::new("dpi_awareness", "DPI awareness", dpi, "Per-monitor scaling active.", Blocked,
            "Screen coordinates may be inaccurate.", "Check the app's high DPI compatibility overrides and restart it."),
        DoctorCheck::new("overlay_exclusion", "Overlay exclusion", exclusion, "WDA_EXCLUDEFROMCAPTURE supported.", Warn,
            "Capture exclusion unavailable.", "Hide overlays before taking a capture."),
    ])
}

#[cfg(windows)]
pub(crate) fn run() -> DoctorReport {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> isize;
        fn GetUserObjectInformationW(object: isize, index: i32, information: *mut c_void, length: u32, needed: *mut u32) -> i32;
        fn CloseDesktop(desktop: isize) -> i32;
        fn GetThreadDpiAwarenessContext() -> isize;
        fn GetAwarenessFromDpiAwarenessContext(context: isize) -> i32;
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut Version) -> i32;
    }
    #[repr(C)]
    struct Version {
        size: u32, major: u32, minor: u32, build: u32, platform: u32, service_pack: [u16; 128],
    }
    // SAFETY: request DESKTOP_READOBJECTS only. The UOI_NAME buffer length is in bytes.
    // Close the owned handle even if the name query fails.
    let desktop = unsafe {
        let handle = OpenInputDesktop(0, 0, 1);
        handle != 0 && {
            let mut name = [0u16; 64];
            let mut needed = 0;
            let ok = GetUserObjectInformationW(handle, 2, name.as_mut_ptr().cast(), size_of_val(&name) as u32, &mut needed);
            CloseDesktop(handle);
            let end = name.iter().position(|&unit| unit == 0).unwrap_or(name.len());
            ok != 0 && String::from_utf16_lossy(&name[..end]).eq_ignore_ascii_case("Default")
        }
    };
    // SAFETY: read the current thread's DPI context and fill one RTL_OSVERSIONINFOW.
    // Before Windows 10 2004 the exclusion flag behaved like WDA_MONITOR.
    let (dpi, exclusion) = unsafe {
        let mut version: Version = std::mem::zeroed();
        version.size = size_of::<Version>() as u32;
        (GetAwarenessFromDpiAwarenessContext(GetThreadDpiAwarenessContext()) == 2,
            RtlGetVersion(&mut version) == 0 && version.build >= 19041)
    };
    #[cfg(feature = "windows-automation")]
    let automation = {
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
        use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
        // SAFETY: release the client before balancing a successful COM initialization.
        // RPC_E_CHANGED_MODE means the caller already owns an apartment of another kind.
        unsafe {
            let init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let available = (init.is_ok() || init.0 == 0x80010106u32 as i32)
                && CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER).is_ok();
            if init.is_ok() {
                CoUninitialize();
            }
            Some(available)
        }
    };
    #[cfg(not(feature = "windows-automation"))]
    let automation = None;
    windows_report(automation, desktop, dpi, exclusion)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn run() -> DoctorReport {
    report(std::env::consts::OS, vec![DoctorCheck {
        id: "desktop", label: "Desktop control", status: CheckStatus::Unsupported,
        detail: "No desktop backend for this platform.", fix_hint: Some("Run the check on macOS or Windows."),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readiness(report: DoctorReport) -> (bool, bool) {
        (report.ready_for_ax, report.ready_for_visual)
    }

    #[test]
    fn mac_capture_and_exclusion_follow_the_same_backend() {
        for native in [true, false] {
            let result = mac_report(true, true, true, true, false, native);
            let backend = result.checks.iter().find(|c| c.id == "capture_backend").unwrap();
            let exclusion = result.checks.iter().find(|c| c.id == "overlay_exclusion").unwrap();
            assert_eq!(backend.detail.contains("SCScreenshotManager"), native);
            assert_eq!(exclusion.status, if native { CheckStatus::Ok } else { CheckStatus::Warn });
            assert_eq!(exclusion.fix_hint.is_none(), native);
        }
    }

    #[test]
    fn mac_permissions_gate_their_own_paths() {
        for record in [false, true] {
            for ax in [false, true] {
                let result = mac_report(record, ax, false, true, false, false);
                assert_eq!(result.checks.iter().filter(|c| c.status == CheckStatus::Warn).count(), 2);
                assert_eq!(readiness(result), (ax, record));
            }
        }
        assert_eq!(readiness(mac_report(true, true, true, false, false, true)), (false, false));
    }

    #[test]
    fn protected_input_blocks_both_until_cleared() {
        let protected = mac_report(true, true, true, true, true, true);
        let check = protected.checks.iter().find(|c| c.id == "secure_input").unwrap();
        assert_eq!(check.status, CheckStatus::Blocked);
        assert!(check.fix_hint.is_some());
        assert_eq!(readiness(protected), (false, false));
        assert_eq!(readiness(mac_report(true, true, true, true, false, true)), (true, true));
    }

    #[test]
    fn windows_requires_the_default_desktop_and_distinguishes_missing_uia() {
        for automation in [None, Some(false), Some(true)] {
            for desktop in [false, true] {
                for dpi in [false, true] {
                    let result = windows_report(automation, desktop, dpi, false);
                    let uia = result.checks.iter().find(|c| c.id == "uia").unwrap();
                    assert_eq!(uia.status == CheckStatus::Unsupported, automation.is_none());
                    assert_eq!(readiness(result), (desktop && automation == Some(true), desktop && dpi));
                }
            }
        }
    }

    #[test]
    fn incomplete_reports_are_never_ready_by_default() {
        for platform in ["macos", "windows", "linux"] {
            assert_eq!(readiness(report(platform, Vec::new())), (false, false));
        }
    }

    #[test]
    fn json_preserves_fields_status_names_and_null_hints() {
        let result = windows_report(None, true, false, false);
        let value: serde_json::Value = serde_json::from_str(&to_json(&result).unwrap()).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 4);
        assert_eq!(value["platform"], "windows");
        assert_eq!(value["ready_for_ax"], false);
        assert_eq!(value["ready_for_visual"], false);
        let checks = value["checks"].as_array().unwrap();
        assert_eq!(checks.len(), 4);
        for (check, (id, status)) in checks.iter().zip([
            ("uia", "unsupported"), ("input_desktop", "ok"), ("dpi_awareness", "blocked"), ("overlay_exclusion", "warn"),
        ]) {
            assert_eq!(check.as_object().unwrap().len(), 5);
            assert_eq!(check["id"], id);
            assert_eq!(check["status"], status);
            assert!(check["label"].is_string() && check["detail"].is_string());
            assert_eq!(check.get("fix_hint").unwrap().is_null(), status == "ok");
        }
    }

    #[test]
    fn human_output_includes_each_observation_and_recovery() {
        let result = mac_report(false, true, true, true, false, false);
        let text = format_human(&result);
        assert!(text.contains(result.platform));
        for check in &result.checks {
            assert!(text.contains(check.label) && text.contains(check.detail));
            if let Some(hint) = check.fix_hint {
                assert!(text.contains(hint));
            }
        }
    }
}
