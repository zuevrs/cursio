//! What the Windows taskbar knows the program by (`build177_win_keys_fonts_and_look`, t7): an `AppUserModelID`. The taskbar puts the windows of one
//! program under one icon by it, and joins the icon that was pinned to the windows of the program that the pin started when the shortcut and the
//! process carry the same one. A process that sets none is known by the path of its program, so a build that is run from another folder is not
//! under the icon of the one that was pinned.
//!
//! The call is declared here, as `os_time` declares its own, and nothing is linked but the system library that has it. On any other system there is
//! nothing to set, and what this file has outside of tests is nothing.
//!
//! The same identity is what a banner of the system is posted under. GPUI posts one only when it has been told who the program is
//! (`tell_gpui`): without it the Windows platform logs `cannot show a system notification without an app identity` and drops the banner
//! (`gpui-pre-windows` 0.3.10, `system_notifications.rs:141-147`), so the Welcome sheet promised banners that never came. Telling it writes
//! nothing: what Windows keeps of an unpackaged program's identity is written by GPUI itself, when the first banner is posted.

/// The identity: the one the program has on a Mac as the identifier of its bundle (`bundle.sh`, `screen.rs`), so that it is one on every system.
#[cfg(any(all(windows, feature = "gui"), test))]
pub(crate) const APP_USER_MODEL_ID: &str = "dev.cursio.terminal";

/// The name a banner is headed with, the one of the window's title. GPUI keeps it as the second word of `App::set_app_identity` and writes it as
/// `DisplayName` under the identity's key when the first banner is posted.
///
/// There is no word for an icon to go with it, and none can be given from here: `set_app_identity(identifier, name)` takes two words
/// (`gpui-pre` 0.3.10, `app.rs:1948`), the key it writes has a `DisplayName` and nothing else (`gpui-pre-windows` 0.3.10, `system_notifications.rs:190-199`)
/// and a banner is made of text and buttons with no image (`:157-188`). The icon of a banner is the one of a Start menu shortcut that carries the
/// same identity, and only the installer makes that: the installer of `build206_win_launch_identity` gives its shortcut `AppUserModelID:
/// "dev.cursio.terminal"` (`release/windows/cursio.iss`, `[Icons]`), which is the identity above, and the one of this tree has no such entry yet.
/// The crate is not copied to add one: a test pins the version that was read (`tests`), so that a newer one is read again.
#[cfg(any(all(windows, feature = "gui"), test))]
pub(crate) const DISPLAY_NAME: &str = "Cursio";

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

/// Tells GPUI who the program is, for the banners it posts: the identity above, and the name of the program. It is asked once, as the app starts and
/// before a banner could be posted. GPUI names the process to the taskbar with the same identity once more, which `set` has done already.
#[cfg(all(feature = "gui", any(windows, all(test, feature = "offscreen"))))]
pub fn tell_gpui(cx: &gpui_kit::App) {
    cx.set_app_identity(APP_USER_MODEL_ID, DISPLAY_NAME);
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

    #[test]
    fn a_banner_is_headed_with_the_name_of_the_window() {
        assert_eq!(DISPLAY_NAME, "Cursio");
        // The title is asked for through `tr!` since the language layer reached `app.rs`; the table has no other word for the name, so in every language it is the name
        // that a banner is headed with. Mended to the new fact: the table has a row for the name now (the count of the Russian table owes one for every text that the code
        // asks for), and the row says the name itself.
        assert!(
            include_str!("app.rs").contains(&format!("title: Some(tr!(\"{DISPLAY_NAME}\").into())")),
            "the window's title (`app.rs`) is not the name that a banner is headed with"
        );
        let row = include_str!("../i18n/ru.tsv").lines().find(|line| line.starts_with(&format!("{DISPLAY_NAME}\t")));
        assert_eq!(row, Some(format!("{DISPLAY_NAME}\t{DISPLAY_NAME}").as_str()), "the table gives the name of the window another word");
    }

    #[test]
    fn the_gpui_that_was_read_for_the_icon_of_a_banner_is_the_one_that_is_pinned() {
        // The pinned GPUI takes the name of the program and no icon (see `DISPLAY_NAME` for the lines). When Cargo.lock moves to another
        // version, this fails so that those lines are read again: it may take an icon by then, and the program is to give it.
        //
        // Read again for 0.3.10 (gpui-kit 0.8.1): `set_app_identity` still takes the identifier and the name and no icon (`gpui-pre`, `app.rs:1948`),
        // and `system_notifications.rs` of `gpui-pre-windows` is the same file as it was in 0.3.9, byte for byte, so every line that `DISPLAY_NAME`
        // names holds (the refusal without an identity at 143, `DisplayName` the only value of the key at 194, a banner of text and buttons).
        let lock = include_str!("../Cargo.lock").replace("\r\n", "\n");
        for name in ["gpui-pre", "gpui-pre-windows"] {
            let pinned = format!("name = \"{name}\"\nversion = \"0.3.10\"\n");
            assert!(
                lock.contains(&pinned),
                "Cargo.lock no longer pins `{name}` at 0.3.10: read `App::set_app_identity` and `register_app_user_model_id` again for an icon to give, \
                 then change the version here"
            );
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "os_identity/toast_tests.rs"]
mod toast_tests;
