//! What the Windows taskbar knows the program by (`build177_win_keys_fonts_and_look`, t7): an `AppUserModelID`. The taskbar puts the windows of one
//! program under one icon by it, and joins the icon that was pinned to the windows of the program that the pin started when the shortcut and the
//! process carry the same one. A process that sets none is known by the path of its program, so a build that is run from another folder is not
//! under the icon of the one that was pinned.
//!
//! The call is declared here, as `os_time` declares its own, and nothing is linked but the system library that has it. On any other system there is
//! nothing to set, and what this file has outside of tests is nothing.

/// The identity: the one the program has on a Mac as the identifier of its bundle (`bundle.sh`, `screen.rs`), so that it is one on every system.
#[cfg(any(all(windows, feature = "gui"), test))]
const APP_USER_MODEL_ID: &str = "dev.cursio.terminal";

/// The identity as the call takes it: UTF-16, ended by a zero.
#[cfg(any(all(windows, feature = "gui"), test))]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Names the program to the taskbar. It is asked once, before the first window is made, and holds for the process; it writes nothing anywhere. A
/// refusal is not told: the taskbar then knows the program by its path, as it did before.
#[cfg(all(windows, feature = "gui"))]
pub fn set() {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
    }

    let id = wide(APP_USER_MODEL_ID);
    // SAFETY: `id` is a text of UTF-16 ended by a zero that stays where it is through the call, which reads it and keeps a copy of its own.
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_taskbar_knows_the_program_by_the_identifier_of_its_bundle_in_the_form_the_system_takes() {
        // One identity for the program on every system: what the bundle of a Mac says.
        let bundle = format!("<key>CFBundleIdentifier</key><string>{APP_USER_MODEL_ID}</string>");
        assert!(include_str!("../bundle.sh").contains(&bundle), "`bundle.sh` has no line `{bundle}`: the two identities are not one");
        // The system takes at most 128 characters, no space among them, as words with dots between: `Company.Product`.
        assert!(!APP_USER_MODEL_ID.is_empty() && APP_USER_MODEL_ID.len() <= 128, "{APP_USER_MODEL_ID}");
        assert!(!APP_USER_MODEL_ID.contains(char::is_whitespace), "{APP_USER_MODEL_ID}");
        assert!(APP_USER_MODEL_ID.split('.').count() >= 2 && APP_USER_MODEL_ID.split('.').all(|word| !word.is_empty()), "{APP_USER_MODEL_ID}");
        // The call takes it as UTF-16 with the zero at its end, and nothing else.
        let said = wide(APP_USER_MODEL_ID);
        assert_eq!(said.last(), Some(&0));
        assert_eq!(said.iter().filter(|&&unit| unit == 0).count(), 1, "one zero, at the end");
        assert_eq!(String::from_utf16(&said[..said.len() - 1]).expect("it is UTF-16"), APP_USER_MODEL_ID);
    }
}
