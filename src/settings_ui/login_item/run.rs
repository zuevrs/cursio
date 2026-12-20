//! The login item of a PC (`build300_win_long_tail_window_place`, item 3): one value, `Cursio`, in the person's own `Run` key,
//! `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`, which Windows reads when the person signs in and which needs no right of an administrator.
//! The value holds the launcher of the install (`cursio-launch.exe`, the program that a double-click starts: it starts the build that `current` names, so the entry
//! stays right after an update; the path of a build's own folder would not), in quotes.
//!
//! Nothing here writes by itself. The key is written from `set_enabled`, which the switch of the row on the General page calls when the person presses it, and
//! from no other place: the status of the row is read, never repaired, and a Cursio that is not installed (it runs from the folder of a build, so there is no
//! launcher beside it) has no switch to press. The registry is behind `Run` so that the rules are tested against a stand-in that is a few values in memory, with the
//! calls it was given written down; the real one (`Registry`) is the calls of `advapi32`, declared here by hand as `access/win32.rs` declares its own. Its
//! keys, and the root that they are below, are fields, so that a test can point it at keys that are no one's (it reads there) and at a hive of its own, a file that
//! is loaded as a key that only the test's process sees, where the real calls write the value and take it away again with the real names. The real key of the person
//! is written by the switch of the row and by nothing else: no test writes it, since a value there stays at every sign-in.
//!
//! Windows has a second thing to say about a program that starts at sign-in: Settings, under Apps and Startup (and Task Manager's list), can turn a value off
//! without removing it, by a note of its own in `StartupApproved\Run`. A value that the person turned off there does not start the program, so the row says off
//! (`RequiresApproval`, as a Mac says it when System Settings holds the item back), and the switch, pressed on, takes that note away with the write of the value:
//! the person who presses the switch has asked for the program to start.
//!
//! A Remove of this install (`cursio uninstall`, and the sheet of Settings, About) switches the login item off as well, and there the value is no switch of the person's but the entry of whichever install
//! wrote it last: a person who has two installs turns it on in the second one, and it then starts the launcher of the second. The Remove of the first takes the value away only while it starts the launcher
//! of the first (`switch_off_if_ours`), reads it again at the moment of taking and not from a look that was made before the press, and leaves what it cannot read as its own (`starts`), saying so (`Whose`).
//! The switch of the row on the General page is the person's own press on what the row shows, and is not held to this.

use super::{LoginItemStatus, Whose};
use std::path::Path;

/// Where Windows reads what starts at sign-in, below `HKEY_CURRENT_USER`: the key of the person's own, which is the one that a program that is installed for one person writes.
pub(super) const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Settings and Task Manager note that the person turned a value of `RUN_KEY` off: the same name, and a value whose first byte is odd when it is off.
pub(super) const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// The name of the value that is Cursio's, in both keys.
pub(super) const VALUE: &str = "Cursio";

/// The registry as the login item needs it: the one value, and the note of the person.
pub(super) trait Run {
    /// What the value holds, or none when there is no such value.
    fn command(&self) -> Result<Option<String>, String>;
    /// Whether the person turned the value off in Settings, which leaves it where it is and does not start the program.
    fn turned_off(&self) -> Result<bool, String>;
    /// Writes the value (and takes the note of the person away: the switch that asks for this is the person's).
    fn put(&mut self, command: &str) -> Result<(), String>;
    /// Takes the value away, when it is there.
    fn remove(&mut self) -> Result<(), String>;
}

/// What Windows is to run at sign-in: the launcher, in quotes, as a path with a space in it must be.
pub(super) fn command_for(launcher: &Path) -> String {
    format!("\"{}\"", launcher.display())
}

/// How the row stands: `NotFound` for a Cursio that has no launcher (it is not installed, so it cannot say what an update should start), `Failed` where the registry would not be read,
/// `RequiresApproval` for a value that the person turned off in Settings, and on or off by the value itself. It reads and nothing else.
pub(super) fn status(run: &dyn Run, launcher: Option<&Path>) -> LoginItemStatus {
    if launcher.is_none() {
        return LoginItemStatus::NotFound;
    }
    match run.command() {
        Err(_) => LoginItemStatus::Failed,
        Ok(None) => LoginItemStatus::NotRegistered,
        Ok(Some(_)) => match run.turned_off() {
            Err(_) => LoginItemStatus::Failed,
            Ok(true) => LoginItemStatus::RequiresApproval,
            Ok(false) => LoginItemStatus::Enabled,
        },
    }
}

/// What the switch does: on writes the value for the launcher (over one that was there, so that an entry that names a place the install left is mended by the person's press),
/// off takes it away, and the status that follows is read back and not assumed. A Cursio with no launcher changes nothing and says so.
pub(super) fn set_enabled(run: &mut dyn Run, launcher: Option<&Path>, enable: bool) -> Result<LoginItemStatus, String> {
    let Some(launcher) = launcher else { return Ok(LoginItemStatus::NotFound) };
    if enable {
        run.put(&command_for(launcher))?;
    } else {
        run.remove()?;
    }
    Ok(status(run, Some(launcher)))
}

/// Whether `command`, the text that the value holds, starts the launcher `launcher` and nothing besides it. Cursio writes the launcher in quotes (`command_for`), and the same file without them is as
/// much this install's. The two places are read as Windows reads a place, with no regard to the case of a letter and with `/` for `\`. A value with a word after the program, one that names the
/// launcher by a variable (`%LOCALAPPDATA%`) or by a short name, one whose quote is not closed and one that holds nothing are not read as this install's: what is not known to be this install's is another's.
pub(super) fn starts(command: &str, launcher: &Path) -> bool {
    let command = command.trim();
    let program = match command.strip_prefix('"') {
        Some(quoted) => match quoted.split_once('"') {
            Some((program, "")) => program,
            _ => return false,
        },
        None => command,
    };
    let place = |text: &str| text.trim().replace('/', "\\").to_lowercase();
    let program = place(program);
    !program.is_empty() && program == place(launcher.to_string_lossy().as_ref())
}

/// How the login item stands for a Remove of the install whose launcher is `launcher`: as `status` says where the value is this install's, where there is none and where the registry would not say, and
/// `Another` where the value is there and starts something else. It reads and nothing else, and a Cursio that has no launcher makes no call (it cannot say what is its own).
pub(super) fn whose(run: &dyn Run, launcher: Option<&Path>) -> Whose {
    let Some(launcher) = launcher else { return Whose::This(LoginItemStatus::NotFound) };
    match run.command() {
        Ok(Some(command)) if !starts(&command, launcher) => Whose::Another,
        _ => Whose::This(status(run, Some(launcher))),
    }
}

/// What a Remove of the install whose launcher is `launcher` does with the login item: it takes the value away while the value starts that launcher, and in no other case. The value is read here, at the
/// moment of taking, and what an earlier look said of it is not trusted: another install of the person's may have written its own launcher over it since (`Run::put` writes over whatever is there, and
/// that entry is the other's), and then it is left as it is and `Another` says so. A value that is not there is gone already; one that the registry would not say is a failure, and nothing is taken.
/// What stands afterwards is read back and not assumed. The registry has no call that takes a value only if it still holds what was read, so an install that wrote its launcher between the read and
/// the taking, which are two calls of the system one after the other, is not seen.
pub(super) fn switch_off_if_ours(run: &mut dyn Run, launcher: Option<&Path>) -> Result<Whose, String> {
    let Some(launcher) = launcher else { return Ok(Whose::This(LoginItemStatus::NotFound)) };
    match run.command()? {
        None => Ok(Whose::This(LoginItemStatus::NotRegistered)),
        Some(command) if starts(&command, launcher) => {
            run.remove()?;
            Ok(whose(run, Some(launcher)))
        }
        Some(_) => Ok(Whose::Another),
    }
}

/// The registry of the person, by the calls of `advapi32`. Reads and writes the two keys that it was made for (`persons_own` makes it for the real ones), and the value of
/// the name that it was given in them, and nothing else.
#[cfg(windows)]
pub(super) struct Registry {
    /// The key that the two below are below: `HKEY_CURRENT_USER`, or the root of a hive that a test made for itself.
    root: isize,
    run_key: &'static str,
    approved_key: &'static str,
    value: &'static str,
}

#[cfg(windows)]
impl Registry {
    /// The keys of the person: the one that Windows reads at sign-in and the one that Settings notes in.
    pub(super) fn persons_own() -> Registry {
        Registry::at(RUN_KEY, APPROVED_KEY, VALUE)
    }

    /// A registry made for other keys, which a test points at keys that no one has.
    pub(super) fn at(run_key: &'static str, approved_key: &'static str, value: &'static str) -> Registry {
        Registry { root: native::HKEY_CURRENT_USER, run_key, approved_key, value }
    }
}

#[cfg(windows)]
impl Run for Registry {
    fn command(&self) -> Result<Option<String>, String> {
        native::read_text(self.root, self.run_key, self.value)
    }

    fn turned_off(&self) -> Result<bool, String> {
        Ok(native::read_first_byte(self.root, self.approved_key, self.value)?.is_some_and(|byte| byte & 1 == 1))
    }

    fn put(&mut self, command: &str) -> Result<(), String> {
        native::write_text(self.root, self.run_key, self.value, command)?;
        native::delete_value(self.root, self.approved_key, self.value)
    }

    fn remove(&mut self) -> Result<(), String> {
        native::delete_value(self.root, self.run_key, self.value)
    }
}

/// The calls of the registry. Each takes the key that the others are below (the person's own, `HKEY_CURRENT_USER`, for the real one), the key below it and the name of a
/// value, and says in words why when the system said no.
#[cfg(windows)]
mod native {
    use crate::io_words;
    use std::ffi::c_void;

    /// `HKEY_CURRENT_USER`, the predefined key that is the person's own (the constant is a sign-extended 32-bit number).
    pub(super) const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    /// `RRF_RT_REG_SZ` and `RRF_RT_REG_EXPAND_SZ`: only a value that is text is read (a value that names a variable is read as it is written, `RRF_NOEXPAND`).
    const TEXT: u32 = 0x2 | 0x4 | 0x1000_0000;
    /// `RRF_RT_REG_BINARY`.
    const BINARY: u32 = 0x8;
    /// `KEY_SET_VALUE`, and `REG_SZ` with `REG_OPTION_NON_VOLATILE` (the value stays when the person signs out: it is what the key is for).
    const KEY_SET_VALUE: u32 = 0x2;
    const REG_SZ: u32 = 1;
    const NON_VOLATILE: u32 = 0;
    /// `ERROR_FILE_NOT_FOUND`: no such key or value, which is an answer and no failure.
    const NOT_FOUND: i32 = 2;
    /// The longest value that is read, in bytes: a command line is nowhere near it.
    const MOST: u32 = 64 * 1024;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        // The same declaration as `access/win32.rs` and `browser/win.rs` make (a different one is a `clashing_extern_declarations` warning). The four that the tests of the file
        // call themselves (to write what the login item never writes: another program's entry, and the note of Settings) are visible to them.
        pub(super) fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
        pub(super) fn RegCreateKeyExW(
            key: isize,
            sub_key: *const u16,
            reserved: u32,
            class: *mut u16,
            options: u32,
            access: u32,
            security: *const c_void,
            result: *mut isize,
            disposition: *mut u32,
        ) -> i32;
        pub(super) fn RegSetValueExW(key: isize, value: *const u16, reserved: u32, kind: u32, data: *const u8, size: u32) -> i32;
        fn RegDeleteKeyValueW(key: isize, sub_key: *const u16, value: *const u16) -> i32;
        pub(super) fn RegCloseKey(key: isize) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The words for a status of the registry that is not success.
    fn why(said: i32) -> String {
        tr_f!("the registry said no ({})", io_words::why(&std::io::Error::from_raw_os_error(said)))
    }

    /// The bytes of the value `name` of `key` below `root` that are of the kinds `flags` allows: none where the key or the value is not there. Nothing is written.
    fn read(root: isize, key: &str, name: &str, flags: u32) -> Result<Option<Vec<u8>>, String> {
        let (key, name) = (wide(key), wide(name));
        let mut size = MOST;
        let mut data = vec![0_u8; MOST as usize];
        // SAFETY: the names are NUL-ended and outlive the call; the buffer has the `size` bytes that it says it has; the type is not asked for; the call reads and writes nothing in the registry.
        let said = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), flags, std::ptr::null_mut(), data.as_mut_ptr().cast(), &mut size) };
        match said {
            0 => {
                data.truncate((size as usize).min(MOST as usize));
                Ok(Some(data))
            }
            NOT_FOUND => Ok(None),
            other => Err(why(other)),
        }
    }

    /// The text of the value, without the NUL that ends it.
    pub(super) fn read_text(root: isize, key: &str, name: &str) -> Result<Option<String>, String> {
        let Some(bytes) = read(root, key, name, TEXT)? else { return Ok(None) };
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        let end = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
        Ok(Some(String::from_utf16_lossy(&units[..end])))
    }

    /// The first byte of a value that is bytes (what Settings notes in).
    pub(super) fn read_first_byte(root: isize, key: &str, name: &str) -> Result<Option<u8>, String> {
        Ok(read(root, key, name, BINARY)?.and_then(|bytes| bytes.first().copied()))
    }

    /// Writes `text` as the value `name` of `key` below `root`, which is made if it is not there. This is the one write of the login item, and `Run::put` is its one caller.
    pub(super) fn write_text(root: isize, key: &str, name: &str, text: &str) -> Result<(), String> {
        let (key, name, data) = (wide(key), wide(name), wide(text));
        let mut opened = 0_isize;
        // SAFETY: the names are NUL-ended and outlive the calls; no class, no security descriptor and no disposition are given (null); `opened` is a handle that is closed below; the data are the
        // UTF-16 units of the text with the NUL that `REG_SZ` ends with, and the size says their bytes.
        unsafe {
            let said = RegCreateKeyExW(root, key.as_ptr(), 0, std::ptr::null_mut(), NON_VOLATILE, KEY_SET_VALUE, std::ptr::null(), &mut opened, std::ptr::null_mut());
            if said != 0 {
                return Err(why(said));
            }
            let said = RegSetValueExW(opened, name.as_ptr(), 0, REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32);
            RegCloseKey(opened);
            if said != 0 {
                return Err(why(said));
            }
        }
        Ok(())
    }

    /// Takes the value `name` of `key` below `root` away; one that is not there (or a key that is not) is already gone.
    pub(super) fn delete_value(root: isize, key: &str, name: &str) -> Result<(), String> {
        let (key, name) = (wide(key), wide(name));
        // SAFETY: the names are NUL-ended and outlive the call.
        let said = unsafe { RegDeleteKeyValueW(root, key.as_ptr(), name.as_ptr()) };
        if said == 0 || said == NOT_FOUND { Ok(()) } else { Err(why(said)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A registry that is a few values in memory, with the calls that it was given written down in the order of their asking.
    #[derive(Default)]
    struct Memory {
        /// The values of the `Run` key: Cursio's, and the one of another program that must never be touched.
        values: Vec<(String, String)>,
        /// Whether the person turned Cursio's value off in Settings.
        off: bool,
        /// What every call answers while the registry refuses.
        refuses: Option<&'static str>,
        calls: std::cell::RefCell<Vec<String>>,
    }

    impl Memory {
        fn with_another_program() -> Memory {
            Memory { values: vec![("Other".to_string(), "\"C:\\Other\\other.exe\" --quiet".to_string())], ..Memory::default() }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }

        fn ours(&self) -> Option<&str> {
            self.values.iter().find(|(name, _)| name == VALUE).map(|(_, command)| command.as_str())
        }
    }

    impl Run for Memory {
        fn command(&self) -> Result<Option<String>, String> {
            self.calls.borrow_mut().push("command".to_string());
            self.refuses.map_or_else(|| Ok(self.ours().map(str::to_string)), |why| Err(why.to_string()))
        }

        fn turned_off(&self) -> Result<bool, String> {
            self.calls.borrow_mut().push("turned_off".to_string());
            self.refuses.map_or(Ok(self.off), |why| Err(why.to_string()))
        }

        fn put(&mut self, command: &str) -> Result<(), String> {
            self.calls.borrow_mut().push(format!("put {command}"));
            if let Some(why) = self.refuses {
                return Err(why.to_string());
            }
            self.values.retain(|(name, _)| name != VALUE);
            self.values.push((VALUE.to_string(), command.to_string()));
            self.off = false;
            Ok(())
        }

        fn remove(&mut self) -> Result<(), String> {
            self.calls.borrow_mut().push("remove".to_string());
            if let Some(why) = self.refuses {
                return Err(why.to_string());
            }
            self.values.retain(|(name, _)| name != VALUE);
            Ok(())
        }
    }

    /// The launcher of an install, as a folder of the test has it.
    fn launcher() -> PathBuf {
        Path::new("Programs").join("Cursio Install").join("cursio-launch.exe")
    }

    #[test]
    fn the_key_and_the_name_are_the_ones_that_windows_reads_at_sign_in() {
        assert_eq!(RUN_KEY, r"Software\Microsoft\Windows\CurrentVersion\Run");
        assert_eq!(VALUE, "Cursio");
        assert!(APPROVED_KEY.starts_with(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\"), "the note of Settings is below the same part of the registry");
        assert!(APPROVED_KEY.ends_with(r"\Run"));
    }

    #[test]
    fn the_command_is_the_launcher_in_quotes_so_that_a_folder_with_a_space_in_it_is_one_word() {
        let command = command_for(&launcher());
        assert!(command.starts_with('"') && command.ends_with("cursio-launch.exe\""), "{command}");
        assert!(command.contains("Cursio Install"), "the folder is kept whole: {command}");
        // The quotes are what make `Cursio Install` one word: the program is the text between them.
        assert_eq!(command.matches('"').count(), 2, "{command}");
    }

    #[cfg(windows)]
    #[test]
    fn the_command_of_an_install_of_a_person_is_the_launcher_beside_the_folders_of_the_builds() {
        let launcher = Path::new(r"C:\Users\Ann Lee\AppData\Local\Programs\Cursio\cursio-launch.exe");
        assert_eq!(command_for(launcher), r#""C:\Users\Ann Lee\AppData\Local\Programs\Cursio\cursio-launch.exe""#);
    }

    #[test]
    fn the_switch_on_writes_the_one_value_for_the_launcher_and_off_takes_only_that_value_away() {
        let mut run = Memory::with_another_program();
        let launcher = launcher();
        assert_eq!(status(&run, Some(&launcher)), LoginItemStatus::NotRegistered, "nothing is there before the person presses the switch");
        assert_eq!(run.ours(), None);

        assert_eq!(set_enabled(&mut run, Some(&launcher), true), Ok(LoginItemStatus::Enabled));
        assert_eq!(run.ours(), Some(command_for(&launcher).as_str()), "the value holds the launcher of the install");
        assert_eq!(run.values.len(), 2, "the value of another program is where it was");

        assert_eq!(set_enabled(&mut run, Some(&launcher), false), Ok(LoginItemStatus::NotRegistered));
        assert_eq!(run.ours(), None);
        assert_eq!(run.values, [("Other".to_string(), "\"C:\\Other\\other.exe\" --quiet".to_string())], "the value of another program is still there, as it was written");
    }

    #[test]
    fn reading_the_row_writes_nothing_and_a_value_that_names_another_place_is_mended_only_by_the_press_of_the_switch() {
        let mut run = Memory::with_another_program();
        run.values.push((VALUE.to_string(), "\"C:\\Old Place\\cursio-launch.exe\"".to_string()));
        let launcher = launcher();
        assert_eq!(status(&run, Some(&launcher)), LoginItemStatus::Enabled, "a value of the name is the person's switch on, wherever it points");
        assert_eq!(run.calls(), ["command", "turned_off"], "the row only reads");
        assert_eq!(run.ours(), Some("\"C:\\Old Place\\cursio-launch.exe\""), "and what it read is left as it was");

        assert_eq!(set_enabled(&mut run, Some(&launcher), true), Ok(LoginItemStatus::Enabled));
        assert_eq!(run.ours(), Some(command_for(&launcher).as_str()), "the press writes the launcher of this install over it");
    }

    #[test]
    fn a_value_that_the_person_turned_off_in_settings_is_off_and_the_switch_on_takes_that_note_away() {
        let mut run = Memory { off: true, ..Memory::with_another_program() };
        run.values.push((VALUE.to_string(), command_for(&launcher())));
        let launcher = launcher();
        assert_eq!(status(&run, Some(&launcher)), LoginItemStatus::RequiresApproval, "Windows does not start what Settings turned off, so the row is not on");
        assert_eq!(set_enabled(&mut run, Some(&launcher), true), Ok(LoginItemStatus::Enabled), "the person who presses the switch has asked for the start");
        assert!(!run.off);
    }

    #[test]
    fn a_cursio_that_is_not_installed_has_no_switch_to_press_and_changes_nothing() {
        let mut run = Memory::with_another_program();
        assert_eq!(status(&run, None), LoginItemStatus::NotFound);
        assert_eq!(set_enabled(&mut run, None, true), Ok(LoginItemStatus::NotFound));
        assert_eq!(set_enabled(&mut run, None, false), Ok(LoginItemStatus::NotFound));
        assert!(run.calls().is_empty(), "no call is made for a Cursio that cannot say what to start: {:?}", run.calls());
        assert_eq!(run.values.len(), 1);
    }

    #[test]
    fn a_registry_that_refuses_is_a_failure_that_is_told_and_leaves_what_was_there() {
        let mut run = Memory::with_another_program();
        run.values.push((VALUE.to_string(), command_for(&launcher())));
        run.refuses = Some("the registry said no (access is denied)");
        let launcher = launcher();
        assert_eq!(status(&run, Some(&launcher)), LoginItemStatus::Failed);
        assert_eq!(set_enabled(&mut run, Some(&launcher), false), Err("the registry said no (access is denied)".to_string()));
        assert_eq!(set_enabled(&mut run, Some(&launcher), true), Err("the registry said no (access is denied)".to_string()));
        assert_eq!(run.ours(), Some(command_for(&launcher).as_str()), "what a refused call was to change is left as it was");
    }

    /// The launcher of a second install of the person's: another folder, the same file.
    fn second_launcher() -> PathBuf {
        Path::new("Programs").join("Cursio Second").join("cursio-launch.exe")
    }

    /// A registry that holds the value as it is written for `launcher`, and the entry of another program.
    fn written_for(launcher: &Path) -> Memory {
        let mut run = Memory::with_another_program();
        run.values.push((VALUE.to_string(), command_for(launcher)));
        run
    }

    #[test]
    fn a_remove_takes_away_the_value_that_starts_the_launcher_of_this_install_and_nothing_else() {
        let launcher = launcher();
        let mut run = written_for(&launcher);
        assert_eq!(whose(&run, Some(&launcher)), Whose::This(LoginItemStatus::Enabled), "the look before the press: it is this install's, and on");
        assert_eq!(switch_off_if_ours(&mut run, Some(&launcher)), Ok(Whose::This(LoginItemStatus::NotRegistered)));
        assert_eq!(run.ours(), None, "the value of this install is taken away");
        assert_eq!(run.values, [("Other".to_string(), "\"C:\\Other\\other.exe\" --quiet".to_string())], "and the entry of another program is where it was");
    }

    #[test]
    fn a_value_that_another_install_wrote_since_the_look_is_left_where_it_is_and_the_remove_says_so() {
        let launcher = launcher();
        let mut run = written_for(&launcher);
        // The sheet looked: the value is this install's, and on.
        assert_eq!(whose(&run, Some(&launcher)), Whose::This(LoginItemStatus::Enabled));
        // The person turns Open at login on in a second install, whose switch writes its own launcher over the value.
        let second = second_launcher();
        run.put(&command_for(&second)).unwrap();
        run.calls.borrow_mut().clear();
        // The press: the value is read again, and it is the second install's.
        assert_eq!(switch_off_if_ours(&mut run, Some(&launcher)), Ok(Whose::Another));
        assert_eq!(run.ours(), Some(command_for(&second).as_str()), "the entry of the second install is left as it wrote it");
        assert_eq!(run.calls(), ["command"], "the press read the value and took nothing away: {:?}", run.calls());
        assert_eq!(whose(&run, Some(&launcher)), Whose::Another, "and a look at it now says so");
    }

    #[test]
    fn a_value_that_is_not_known_to_start_this_installs_launcher_is_left_where_it_is() {
        let launcher = launcher();
        let own = command_for(&launcher);
        let odd = [
            ("the launcher of another install", command_for(&second_launcher())),
            ("another program", "\"C:\\Other\\other.exe\" --quiet".to_string()),
            ("a word after the program", format!("{own} --minimized")),
            ("a quote that is not closed", format!("\"{}", launcher.display())),
            ("a variable in the place", "%LOCALAPPDATA%\\Programs\\Cursio\\cursio-launch.exe".to_string()),
            ("the name of the file alone", "cursio-launch.exe".to_string()),
            ("another program of this install's folder", format!("\"{}\"", launcher.with_file_name("cursio.exe").display())),
            ("the same file name in another folder", format!("\"{}\"", Path::new("Programs").join("Cursio").join("cursio-launch.exe").display())),
            ("a way round that this does not resolve", format!("\"{}\"", Path::new("Programs").join("Cursio Install").join("..").join("Cursio Install").join("cursio-launch.exe").display())),
            ("nothing", String::new()),
            ("blanks", "   ".to_string()),
            ("two quotes", "\"\"".to_string()),
        ];
        for (what, value) in odd {
            let mut run = Memory::with_another_program();
            run.values.push((VALUE.to_string(), value.clone()));
            assert!(!starts(&value, &launcher), "{what}: {value:?}");
            assert_eq!(whose(&run, Some(&launcher)), Whose::Another, "{what}: the look says it is not this install's");
            assert_eq!(switch_off_if_ours(&mut run, Some(&launcher)), Ok(Whose::Another), "{what}");
            assert_eq!(run.ours(), Some(value.as_str()), "{what}: it is left as it was");
            assert!(!run.calls().iter().any(|call| call == "remove"), "{what}: nothing was taken away: {:?}", run.calls());
        }
    }

    #[test]
    fn what_the_switch_writes_is_read_back_as_this_installs_in_the_spellings_that_windows_reads_as_one_file() {
        for launcher in [launcher(), PathBuf::from(r"C:\Users\Анна Ли\AppData\Local\Programs\Cursio Install\cursio-launch.exe")] {
            let command = command_for(&launcher);
            assert!(starts(&command, &launcher), "what the switch writes is this install's: {command}");
            for spelled in [command.to_uppercase(), command.to_lowercase(), command.replace('\\', "/"), command.trim_matches('"').to_string(), format!("  {command}\t")] {
                assert!(starts(&spelled, &launcher), "{spelled:?}");
            }
        }
    }

    #[test]
    fn a_value_that_the_person_turned_off_in_settings_is_this_installs_too_and_goes_with_it() {
        let launcher = launcher();
        let mut run = Memory { off: true, ..written_for(&launcher) };
        assert_eq!(whose(&run, Some(&launcher)), Whose::This(LoginItemStatus::RequiresApproval));
        assert_eq!(switch_off_if_ours(&mut run, Some(&launcher)), Ok(Whose::This(LoginItemStatus::NotRegistered)));
        assert_eq!(run.ours(), None);
    }

    #[test]
    fn a_registry_that_will_not_say_whose_the_value_is_is_a_failure_and_takes_nothing() {
        let launcher = launcher();
        let mut run = written_for(&launcher);
        run.refuses = Some("the registry said no (access is denied)");
        assert_eq!(whose(&run, Some(&launcher)), Whose::This(LoginItemStatus::Failed));
        assert_eq!(switch_off_if_ours(&mut run, Some(&launcher)), Err("the registry said no (access is denied)".to_string()));
        assert!(!run.calls().iter().any(|call| call == "remove"), "{:?}", run.calls());
        run.refuses = None;
        assert_eq!(run.ours(), Some(command_for(&launcher).as_str()), "what was there is left");
    }

    #[test]
    fn a_value_that_is_not_there_is_off_already_and_a_cursio_with_no_launcher_reads_and_changes_nothing() {
        let launcher = launcher();
        let mut run = Memory::with_another_program();
        assert_eq!(whose(&run, Some(&launcher)), Whose::This(LoginItemStatus::NotRegistered));
        assert_eq!(switch_off_if_ours(&mut run, Some(&launcher)), Ok(Whose::This(LoginItemStatus::NotRegistered)));
        assert_eq!(run.values.len(), 1, "the entry of another program is where it was");

        let mut registry = written_for(&launcher);
        assert_eq!(whose(&registry, None), Whose::This(LoginItemStatus::NotFound));
        assert_eq!(switch_off_if_ours(&mut registry, None), Ok(Whose::This(LoginItemStatus::NotFound)));
        assert!(registry.calls().is_empty(), "no call is made for a Cursio that cannot say what is its own: {:?}", registry.calls());
        assert_eq!(registry.ours(), Some(command_for(&launcher).as_str()));
    }

    #[test]
    fn the_switch_of_the_row_is_the_persons_own_press_and_still_takes_the_value_away_wherever_it_points() {
        // The row shows on for a value of the name, whichever install wrote it, and the press that turns it off is the person's: only a Remove of an install asks whose the value is.
        let launcher = launcher();
        let mut run = written_for(&second_launcher());
        assert_eq!(status(&run, Some(&launcher)), LoginItemStatus::Enabled);
        assert_eq!(set_enabled(&mut run, Some(&launcher), false), Ok(LoginItemStatus::NotRegistered));
        assert_eq!(run.ours(), None);
    }

    // The real registry is read, on keys that no one has, to see that its calls are declared as the system has them and that a key that is not there is an answer. It is never written to
    // here: the write of the real key is not tried on a computer that is not the person's, and a trial that writes below another key would leave a key behind where it is cut short.
    #[cfg(windows)]
    #[test]
    fn the_registry_of_a_person_says_that_a_key_that_is_not_there_is_not_there() {
        let nobody = Registry::at(r"Software\Cursio-trial-no-such-key\Run", r"Software\Cursio-trial-no-such-key\StartupApproved\Run", VALUE);
        assert_eq!(nobody.command(), Ok(None), "no key, no value, and no failure");
        assert_eq!(nobody.turned_off(), Ok(false), "no note of the person either");
        // The real key is read too (it has other programs' values on most computers, and none of Cursio's on a computer where the switch was never pressed): the answer is a value or none.
        let own = Registry::persons_own();
        assert!(own.command().is_ok(), "the Run key of the person can be read: {:?}", own.command());
        assert!(own.turned_off().is_ok(), "and so can the note: {:?}", own.turned_off());
    }

    #[cfg(windows)]
    #[link(name = "advapi32")]
    unsafe extern "system" {
        // `RegLoadAppKeyW` (Windows 8 and later) loads a hive that is a file as a key of its own, and needs no right of an administrator.
        fn RegLoadAppKeyW(file: *const u16, result: *mut isize, access: u32, options: u32, reserved: u32) -> i32;
    }

    /// A registry of a test's own, so that the calls of the real one are made with the real names and no key of the person is written: a hive that is a file, loaded as a key that only this
    /// process sees (`REG_PROCESS_APPKEY`: no other process can load it while it is loaded). The system makes the file when it is not there. It is let go of when this is dropped, which is
    /// before the folder that holds the file is taken away, and a test that is cut short leaves a file in a temporary folder and no key anywhere.
    #[cfg(windows)]
    struct Hive {
        root: isize,
    }

    #[cfg(windows)]
    impl Hive {
        fn load(file: &Path) -> Hive {
            let file: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(file.as_os_str()).chain(std::iter::once(0)).collect();
            let mut root = 0_isize;
            // SAFETY: the name is NUL-ended and outlives the call, and `root` is written with a handle that `drop` closes. 0xF003F is `KEY_ALL_ACCESS`, 1 is `REG_PROCESS_APPKEY`, and the last is reserved.
            let said = unsafe { RegLoadAppKeyW(file.as_ptr(), &mut root, 0xF_003F, 1, 0) };
            assert_eq!(said, 0, "a hive of its own is loaded from a file: {}", std::io::Error::from_raw_os_error(said));
            Hive { root }
        }

        /// The registry of the login item with the real names of its keys and of its value, below the root of this hive.
        fn registry(&self) -> Registry {
            Registry { root: self.root, run_key: RUN_KEY, approved_key: APPROVED_KEY, value: VALUE }
        }

        /// A value of a kind, or of a name, that the login item never writes: the entry of another program, or the note that Settings makes.
        fn set(&self, key: &str, name: &str, kind: u32, data: &[u8]) {
            let (key, name) = (nul_ended(key), nul_ended(name));
            let mut opened = 0_isize;
            // SAFETY: the names are NUL-ended and outlive the calls; `opened` is a handle that is closed below; the size is the bytes that `data` has.
            unsafe {
                let said = native::RegCreateKeyExW(self.root, key.as_ptr(), 0, std::ptr::null_mut(), 0, 0x2, std::ptr::null(), &mut opened, std::ptr::null_mut());
                assert_eq!(said, 0, "the key is made: {}", std::io::Error::from_raw_os_error(said));
                let said = native::RegSetValueExW(opened, name.as_ptr(), 0, kind, data.as_ptr(), data.len() as u32);
                native::RegCloseKey(opened);
                assert_eq!(said, 0, "the value is set: {}", std::io::Error::from_raw_os_error(said));
            }
        }

        /// The kind (`REG_SZ` is 1, `REG_BINARY` 3) and the size in bytes of a value as it is kept, or none where the key or the value is not there. The data are read into a buffer: asked for
        /// none, the call says the size that a string needs and adds the room for a NUL that it may have to make, which is two bytes that are not in what was stored.
        fn kind_and_size(&self, key: &str, name: &str) -> Option<(u32, u32)> {
            let (key, name) = (nul_ended(key), nul_ended(name));
            let mut data = [0_u8; 1024];
            let (mut kind, mut size) = (0_u32, data.len() as u32);
            // SAFETY: the names are NUL-ended and outlive the call; the buffer has the `size` bytes that it says it has. The flags are `RRF_RT_ANY` and `RRF_NOEXPAND`.
            let said = unsafe { native::RegGetValueW(self.root, key.as_ptr(), name.as_ptr(), 0xFFFF | 0x1000_0000, &mut kind, data.as_mut_ptr().cast(), &mut size) };
            (said == 0).then_some((kind, size))
        }
    }

    #[cfg(windows)]
    impl Drop for Hive {
        fn drop(&mut self) {
            // SAFETY: the handle is the one that `load` was given, and is closed once.
            unsafe { native::RegCloseKey(self.root) };
        }
    }

    #[cfg(windows)]
    fn nul_ended(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The bytes that a `REG_SZ` value of `text` holds: its UTF-16 units and the NUL that ends it.
    #[cfg(windows)]
    fn bytes_of(text: &str) -> Vec<u8> {
        nul_ended(text).into_iter().flat_map(u16::to_le_bytes).collect()
    }

    // The write of the real key was never run on a computer that is not the person's, since a value that stays at sign-in is not tried there. The calls that write are the same calls on any root,
    // so they are run here, whole, on a root of a hive of their own and with the real names: the keys are made below it, the value is written, read back, written over and taken away, and the
    // values of others, and the note of Settings for another program, are where they were. What this does not show is Windows starting the launcher at sign-in.
    #[cfg(windows)]
    #[test]
    fn the_real_calls_write_and_take_away_the_value_on_a_registry_of_their_own_and_leave_the_values_of_others() {
        let folder = crate::testkit::scratch::Scratch::new("login-item-hive");
        let hive = Hive::load(&folder.create().join("hive.dat"));
        let mut registry = hive.registry();
        // A folder with a space, and a person whose name is not ASCII: the quotes and the units of UTF-16 must come back as they went.
        let launcher = Path::new(r"C:\Users\Анна Ли\AppData\Local\Programs\Cursio Install\cursio-launch.exe");
        let command = command_for(launcher);

        let other = "\"C:\\Other\\other.exe\" --quiet";
        let off_by_settings = [3, 0, 0, 0, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80];
        assert_eq!(registry.command(), Ok(None), "no key, no value, and no failure in a registry that has nothing");
        assert_eq!(registry.turned_off(), Ok(false));
        assert_eq!(status(&registry, Some(launcher)), LoginItemStatus::NotRegistered);
        hive.set(RUN_KEY, "Other", 1, &bytes_of(other));
        hive.set(APPROVED_KEY, "Other", 3, &off_by_settings);

        assert_eq!(set_enabled(&mut registry, Some(launcher), true), Ok(LoginItemStatus::Enabled), "the switch on writes the value, and the status that follows is read back");
        assert_eq!(registry.command(), Ok(Some(command.clone())), "the command comes back as it was written");
        assert_eq!(hive.kind_and_size(RUN_KEY, VALUE), Some((1, bytes_of(&command).len() as u32)), "it is text (REG_SZ) of the units of the command and one NUL, and no byte more");
        assert_eq!(hive.kind_and_size(APPROVED_KEY, VALUE), None, "no note of Settings is made for it");

        // The press of the switch on over a value that names another place writes the launcher of this install over it, and there is still one value of the name.
        let old = "\"C:\\Old Place\\cursio-launch.exe\"";
        registry.put(old).unwrap();
        assert_eq!(registry.command(), Ok(Some(old.to_string())));
        assert_eq!(set_enabled(&mut registry, Some(launcher), true), Ok(LoginItemStatus::Enabled));
        assert_eq!(registry.command(), Ok(Some(command.clone())));
        assert_eq!(hive.kind_and_size(RUN_KEY, VALUE), Some((1, bytes_of(&command).len() as u32)), "the value that was written over is the one value of the name, and no bytes of the old one are left in it");

        // A value that the person turned off in Settings reads off, and the switch on takes the note away and nothing but it.
        hive.set(APPROVED_KEY, VALUE, 3, &off_by_settings);
        assert_eq!(status(&registry, Some(launcher)), LoginItemStatus::RequiresApproval);
        assert_eq!(set_enabled(&mut registry, Some(launcher), true), Ok(LoginItemStatus::Enabled));
        assert_eq!(hive.kind_and_size(APPROVED_KEY, VALUE), None, "the note of this value is gone");
        assert_eq!(hive.kind_and_size(APPROVED_KEY, "Other"), Some((3, 12)), "the note for another program is where it was");

        assert_eq!(set_enabled(&mut registry, Some(launcher), false), Ok(LoginItemStatus::NotRegistered), "the switch off takes the value away");
        assert_eq!(hive.kind_and_size(RUN_KEY, VALUE), None);
        assert_eq!(native::read_text(hive.root, RUN_KEY, "Other"), Ok(Some(other.to_string())), "the entry of another program is where it was, as it was written");
        assert_eq!(set_enabled(&mut registry, Some(launcher), false), Ok(LoginItemStatus::NotRegistered), "a value that is gone is gone, and it is no failure");
        let mut nowhere = Registry { run_key: r"Software\Cursio-trial-no-such-key\Run", approved_key: r"Software\Cursio-trial-no-such-key\StartupApproved\Run", ..hive.registry() };
        assert_eq!(nowhere.remove(), Ok(()), "and so is a value below a key that is not there");
        assert_eq!(hive.kind_and_size(r"Software\Cursio-trial-no-such-key\Run", VALUE), None, "which is not made by taking a value away");
    }
}
