//! Windows that are never a target.
//!
//! Some windows are not to be driven by anybody's agent, however the person asked: the surface where Cursio itself asks for the approval, a program that runs with more
//! rights than Cursio does (what an agent did there would be done with those rights), a protected program, the prompts of the system that guard a password or an
//! elevation, a program of another user or another session, and a window that has asked not to be captured. The check runs when a window is first named, and again
//! whenever something is about to be done, because what a program is does not change but what its window shows does.

use super::backend::Backend;
use super::identity::Live;
use super::wire::Refusal;

/// Programs whose windows guard a secret or a decision of the system. By the name of the file, in lower case. The list is of surfaces, not of everything that is
/// risky: whether a click in an ordinary program is risky is for the person to say in the approval, not for a list.
const SYSTEM_SURFACES: &[&str] = &[
    "consent.exe",
    "logonui.exe",
    "winlogon.exe",
    "lsass.exe",
    "credentialuibroker.exe",
    "credwiz.exe",
    "securityhealthsystray.exe",
    "windowsdefender.exe",
    "taskmgr.exe",
];

/// Windows of the system that ask for a password or a permission, by their class (`GetClassNameW`), in any program that hosts them. Compared without regard to case.
const SYSTEM_CLASSES: &[&str] = &["Credential Dialog Xaml Host", "$$$Secure UAP Dummy Window Class For Interaction"];

/// The name of the file of Cursio's own program.
const OWN_IMAGE: &str = "cursio.exe";

/// The name of the file of a program, in lower case, whether Windows said it with its folder or without.
fn file_name(image: &str) -> String {
    image.rsplit(['\\', '/']).next().unwrap_or("").trim().to_ascii_lowercase()
}

pub(super) fn classify(backend: &impl Backend, live: &Live) -> Result<(), Refusal> {
    let (window, process) = (&live.window, &live.process);
    let own = backend.own_pid();
    let image = file_name(&process.image);
    if (own != 0 && process.pid == own) || image == OWN_IMAGE {
        return Err(Refusal::new("own_window", crate::screen::OWN_WINDOW_REFUSAL));
    }
    // What a program is is told by the name of its file, so a program whose name cannot be read cannot be told from one that guards a secret.
    if image.is_empty() {
        return Err(Refusal::new("inaccessible", "Windows did not say what that program is, so Cursio will not work in it"));
    }
    if process.elevated {
        return Err(Refusal::new("elevated", "that program runs with more rights than Cursio, so Cursio will not work in it"));
    }
    if process.protected {
        return Err(Refusal::new("protected", "that is a protected program of the system"));
    }
    if !process.same_user || !process.same_session {
        return Err(Refusal::new("other_user", "that program belongs to another user or another session"));
    }
    if SYSTEM_SURFACES.contains(&image.as_str()) || SYSTEM_CLASSES.iter().any(|class| window.class.eq_ignore_ascii_case(class)) {
        return Err(Refusal::new("system_surface", "that window belongs to a prompt of the system that guards a password or a permission"));
    }
    if window.capture_blocked {
        return Err(Refusal::new("capture_blocked", "that window has asked not to be captured"));
    }
    Ok(())
}
