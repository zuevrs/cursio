//! Whether the window is put on the screen when Cursio starts (`show_window_on_launch`, b3493, after Rex Beta's `Show window on launch`).
//!
//! Off, Cursio starts in the background: the app is running, its icon is where `Show app icon` puts it, the shortcut works, and the window is made but not shown (`app.rs` opens it with no
//! front and no activation, and the shell starts with `visible` false, as a window that was sent away has it). A click on the icon, the shortcut, or a folder or a link that the system
//! hands over brings it, as any window that is away is brought (`Shell::show`). Three things keep it coming up whatever the key says: a scripted run (a script drives the window), the
//! first start (the welcome is the window's, `welcome::seen`), and a system where nothing would bring the window back: the key is a Mac's, where an icon is always left (`app_icon::presence`).

use crate::config::Config;

/// Whether the window is put on the screen when Cursio starts: the key's word, where the key is kept, and always where it is not or where the window is wanted anyway.
pub(crate) fn opens_the_window(config: &Config, scripted: bool, welcome_seen: bool) -> bool {
    scripted || !welcome_seen || config.show_window_on_launch || !cfg!(target_os = "macos")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn off() -> Config {
        Config::parse("show_window_on_launch = false\n").expect("a file of the test")
    }

    #[test]
    fn the_window_opens_unless_the_file_says_off() {
        assert!(opens_the_window(&Config::default(), false, true), "as Cursio has always started");
        assert!(opens_the_window(&Config::parse("").expect("an empty file"), false, true));
        assert!(opens_the_window(&Config::parse("show_window_on_launch = true\n").expect("a file of the test"), false, true));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn off_starts_a_mac_in_the_background() {
        assert!(!opens_the_window(&off(), false, true), "no window: the app is there by its icon");
    }

    #[test]
    fn a_scripted_run_and_the_first_start_open_the_window_whatever_the_key_says() {
        assert!(opens_the_window(&off(), true, true), "a script drives the window");
        assert!(opens_the_window(&off(), true, false));
        assert!(opens_the_window(&off(), false, false), "the welcome is shown in the window the first time");
    }
}
