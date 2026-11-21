//! The web view's runtime that the pages need: whether the system has it (`found`), and, in the rows that follow, how it is started and what is done when it ends.
//!
//! The runtime is a program of Microsoft's that is set up apart from Cursio, for every person of the computer or for one person, and Cursio never sets it up: it starts no installer and carries none, so a
//! system that does not have it keeps the pictures. Whether a system has it is read the way Microsoft's page "Distribute your app and the WebView2 Runtime" says, under "Detect if a WebView2 Runtime is
//! already installed": the value `pv` of the runtime's key in the machine's part of the registry, then in the person's, and a key that has no value, an empty one or `0.0.0.0` says none. The key says a
//! version, and a version is only there if the folder that is named after it holds the program that the pages start (a key outlives a folder that was taken away). The registry is only read, never written.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The runtime's name in Microsoft's updater: the last part of the key that says its version, for every way the runtime is set up (the small installer, the offline one, an update).
const CLIENT: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
/// The program that the runtime starts for the pages, in the folder of its version.
const PROGRAM: &str = "msedgewebview2.exe";

/// For whom the runtime was set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    /// For every person of the computer: it is in the machine's part of the registry, and under `Program Files`.
    Machine,
    /// For one person: it is in that person's part of the registry, and in a folder of their own.
    Person,
}

impl Whose {
    fn words(self) -> &'static str {
        match self {
            Whose::Machine => "set up for every person of this computer",
            Whose::Person => "set up for this person alone",
        }
    }
}

/// A runtime that this system has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Found {
    pub whose: Whose,
    /// The version that the key says, as Microsoft writes it (`157.0.4341.60`).
    pub version: String,
    /// The folder of that version: it holds `PROGRAM`.
    pub folder: PathBuf,
}

/// Why the system has none, for the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Missing {
    /// No key says a version: there is no key, or it says none (no text, or `0.0.0.0`), or what it says is not a version.
    NoKey,
    /// A key says a version, and the folder of it has not the program (the folder was taken away, or the setup did not end).
    NoProgram(PathBuf),
}

impl Missing {
    fn words(&self) -> String {
        match self {
            Missing::NoKey => "no version of it is set up".to_string(),
            Missing::NoProgram(folder) => format!("the version that is set up has no program in {}", folder.display()),
        }
    }
}

/// What one key of the registry said: the version (`pv`) and, where the setup wrote it, the folder that holds the folders of the versions (`location`). None where the key or the value is not there, or is not text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Said {
    pv: Option<String>,
    location: Option<String>,
}

/// Whether the text is a version that a runtime has: numbers between dots (two to four of them), not all zero. The folder of the runtime is named after it, so nothing else is let through (`..\..`).
fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    (2..=4).contains(&parts.len()) && parts.iter().all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())) && parts.iter().any(|part| part.bytes().any(|byte| byte != b'0'))
}

/// The runtime that the keys say, in the order they are given (the machine's, then the person's), and that has its program in the folder of its version. A key that says none, or a folder that has not the
/// program, is passed over for the next key: a person may have a runtime of their own where the machine's is gone. The folder is the key's own `location` where it says one (a full path), and else
/// the one that the setup makes (`standard`).
fn find(said: &[(Whose, Said)], standard: impl Fn(Whose) -> Option<PathBuf>, is_file: impl Fn(&Path) -> bool) -> Result<Found, Missing> {
    let mut lacking = None;
    for (whose, said) in said {
        let Some(version) = said.pv.as_deref().map(str::trim).filter(|text| is_version(text)) else { continue };
        let own = said.location.as_deref().map(|text| PathBuf::from(text.trim())).filter(|base| base.is_absolute());
        let Some(base) = own.or_else(|| standard(*whose)) else { continue };
        let folder = base.join(version);
        if is_file(&folder.join(PROGRAM)) {
            return Ok(Found { whose: *whose, version: version.to_string(), folder });
        }
        lacking.get_or_insert(folder);
    }
    Err(lacking.map_or(Missing::NoKey, Missing::NoProgram))
}

/// The key, below the hive, that the setup of the runtime writes its version to.
fn key() -> String {
    format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{CLIENT}")
}

/// What the key of one of the two says. A 64-bit Windows keeps the machine's keys of the 32-bit setup apart, in `WOW6432Node`, and the 32-bit view of the plain key is that key (on a 32-bit Windows
/// there is one view, and it is the plain key): both are the key that Microsoft's page names for the machine. The person's key is the same in every view.
fn read(whose: Whose) -> Said {
    let (hive, view) = match whose {
        Whose::Machine => (registry::LOCAL_MACHINE, registry::VIEW_32),
        Whose::Person => (registry::CURRENT_USER, 0),
    };
    let key = key();
    Said { pv: registry::text(hive, &key, "pv", view), location: registry::text(hive, &key, "location", view) }
}

/// Where the setup puts the folders of the versions, when the key does not say.
fn standard_folder(whose: Whose) -> Option<PathBuf> {
    let root = match whose {
        Whose::Machine => std::env::var_os("ProgramFiles(x86)").or_else(|| std::env::var_os("ProgramFiles")),
        Whose::Person => std::env::var_os("LOCALAPPDATA"),
    }?;
    Some(PathBuf::from(root).join("Microsoft").join("EdgeWebView").join("Application"))
}

/// The runtime as the registry and the folders of this system say it is, read now.
pub(super) fn look() -> Result<Found, Missing> {
    let said: Vec<(Whose, Said)> = [Whose::Machine, Whose::Person].into_iter().map(|whose| (whose, read(whose))).collect();
    find(&said, standard_folder, |program| program.is_file())
}

/// The runtime of this system, read once: `caps` is asked at every layout of the window, and the registry is not read each time. A runtime that is set up while Cursio runs is found at its next start.
pub(super) fn found() -> Option<&'static Found> {
    static FOUND: OnceLock<Option<Found>> = OnceLock::new();
    FOUND
        .get_or_init(|| match look() {
            Ok(found) => {
                log::info!("the web view's runtime {} is there ({}): {}", found.version, found.whose.words(), found.folder.display());
                Some(found)
            }
            Err(missing) => {
                log::info!("the web view's runtime is not there: {}", missing.words());
                None
            }
        })
        .as_ref()
}

/// The registry, read and never written: the one key of it that the runtime's setup writes its version to.
mod registry {
    use std::ffi::c_void;

    /// `HKEY_CURRENT_USER` and `HKEY_LOCAL_MACHINE`, the predefined keys (the constants are sign-extended 32-bit numbers).
    pub(super) const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    pub(super) const LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    /// `RRF_RT_REG_SZ` and `RRF_RT_REG_EXPAND_SZ`: only a value that is text is read, and one that names a variable comes back with it told.
    const TEXT: u32 = 0x2 | 0x4;
    /// `RRF_SUBKEY_WOW6432KEY`: the key as a 32-bit program sees it.
    pub(super) const VIEW_32: u32 = 0x0002_0000;
    /// The longest value that is read, in bytes: a version and a path are nowhere near it.
    const MOST: u32 = 64 * 1024;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        // The same declaration as `access/win32.rs`, `browser/win.rs` and `settings_ui/login_item/run.rs` make (a different one is a `clashing_extern_declarations` warning).
        fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The text that the value `value` of the key `key` of `hive` holds, as the `view` sees the key. None where there is no such key or value, or it is not text, or the system said no for any other reason.
    pub(super) fn text(hive: isize, key: &str, value: &str, view: u32) -> Option<String> {
        let (key, value) = (wide(key), wide(value));
        let flags = TEXT | view;
        let mut size = 0_u32;
        // SAFETY: both names are NUL-ended and outlive the call; with no buffer the call only says in `size` how many bytes the value has; the type is not asked for; nothing is written to the registry.
        let said = unsafe { RegGetValueW(hive, key.as_ptr(), value.as_ptr(), flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) };
        if said != 0 || !(2..=MOST).contains(&size) {
            return None;
        }
        let mut units = vec![0_u16; (size as usize).div_ceil(2)];
        // SAFETY: as above, and `units` has room for the `size` bytes that the call said, which is what it is given.
        let said = unsafe { RegGetValueW(hive, key.as_ptr(), value.as_ptr(), flags, std::ptr::null_mut(), units.as_mut_ptr().cast(), &mut size) };
        if said != 0 {
            return None;
        }
        // What is read ends with a NUL that is no part of the text; a value that changed between the two calls is cut where its text ends.
        let words = (size as usize / 2).min(units.len());
        let end = units[..words].iter().position(|unit| *unit == 0).unwrap_or(words);
        Some(String::from_utf16_lossy(&units[..end]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MACHINE_BASE: &str = r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application";
    const PERSON_BASE: &str = r"C:\Users\Someone\AppData\Local\Microsoft\EdgeWebView\Application";

    fn said(pv: Option<&str>, location: Option<&str>) -> Said {
        Said { pv: pv.map(str::to_string), location: location.map(str::to_string) }
    }

    fn standard(whose: Whose) -> Option<PathBuf> {
        Some(PathBuf::from(match whose {
            Whose::Machine => MACHINE_BASE,
            Whose::Person => PERSON_BASE,
        }))
    }

    fn everywhere(_: &Path) -> bool {
        true
    }

    fn nowhere(_: &Path) -> bool {
        false
    }

    #[test]
    fn the_machines_key_is_read_before_the_persons() {
        let both = [(Whose::Machine, said(Some("157.0.4341.60"), None)), (Whose::Person, said(Some("158.0.1.2"), None))];
        let found = find(&both, standard, everywhere).expect("a runtime is there");
        assert_eq!(found.whose, Whose::Machine);
        assert_eq!(found.version, "157.0.4341.60");
        assert_eq!(found.folder, Path::new(MACHINE_BASE).join("157.0.4341.60"), "the folder is named after the version, below the folder that the setup makes");
    }

    #[test]
    fn a_person_has_the_runtime_where_the_machine_says_none() {
        for none in [None, Some(""), Some("0.0.0.0")] {
            let both = [(Whose::Machine, said(none, None)), (Whose::Person, said(Some("158.0.1.2"), None))];
            let found = find(&both, standard, everywhere).unwrap_or_else(|missing| panic!("the machine says {none:?} and the person has one: {missing:?}"));
            assert_eq!((found.whose, found.version.as_str()), (Whose::Person, "158.0.1.2"), "{none:?}");
            assert_eq!(found.folder, Path::new(PERSON_BASE).join("158.0.1.2"));
        }
    }

    #[test]
    fn none_empty_zeros_and_what_is_no_version_say_none() {
        let bad = [None, Some(""), Some("   "), Some("0.0.0.0"), Some("0.0"), Some("157"), Some("a.b"), Some("1..2"), Some("1.2.3.4.5"), Some(r"..\..\evil"), Some(r"157.0.4341.60\.."), Some("157.0.4341.60/x")];
        for text in bad {
            let both = [(Whose::Machine, said(text, None)), (Whose::Person, said(text, None))];
            assert_eq!(find(&both, standard, everywhere), Err(Missing::NoKey), "{text:?} is no version, and the folders are all there");
        }
        assert_eq!(find(&[], standard, everywhere), Err(Missing::NoKey), "no key at all");
    }

    #[test]
    fn what_makes_a_version() {
        for good in ["157.0.4341.60", "1.0", "0.0.0.1", "99999.0.0"] {
            assert!(is_version(good), "{good}");
        }
        for bad in ["", "0.0.0.0", "157", " 157.0.4341.60", "157.0.4341.60 ", "1.2.3.4.5", "v1.2", "1.-2", "\u{ff11}.\u{ff12}"] {
            assert!(!is_version(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_folder_of_the_version_must_hold_the_program() {
        let both = [(Whose::Machine, said(Some("157.0.4341.60"), None)), (Whose::Person, said(Some("158.0.1.2"), None))];
        let only_the_persons = |program: &Path| program.starts_with(PERSON_BASE);
        let found = find(&both, standard, only_the_persons).expect("the person's runtime is whole");
        assert_eq!(found.whose, Whose::Person, "the machine's key names a folder with no program, so the person's is taken");
        let missing = find(&both, standard, nowhere).expect_err("no folder has a program");
        assert_eq!(missing, Missing::NoProgram(Path::new(MACHINE_BASE).join("157.0.4341.60")), "the first folder that was looked in is the one that is said");
        assert!(missing.words().contains("157.0.4341.60"));
        let exact = |program: &Path| program == Path::new(MACHINE_BASE).join("157.0.4341.60").join("msedgewebview2.exe");
        assert!(find(&both, standard, exact).is_ok(), "it is the runtime's own program that is asked for, in the folder of the version");
    }

    #[test]
    fn the_key_may_say_where_the_folders_are_and_else_the_setups_own_place_is_taken() {
        let asked = std::cell::RefCell::new(Vec::new());
        let record = |program: &Path| {
            asked.borrow_mut().push(program.to_path_buf());
            true
        };
        let own = [(Whose::Machine, said(Some("1.2.3.4"), Some(r"D:\Runtime\Application\")))];
        assert_eq!(find(&own, standard, record).expect("found").folder, Path::new(r"D:\Runtime\Application\1.2.3.4"));
        assert_eq!(asked.borrow().as_slice(), [PathBuf::from(r"D:\Runtime\Application\1.2.3.4\msedgewebview2.exe")]);
        // A `location` that is not a full path is not followed (it would be read from wherever the program stands); a key with no `location` has the setup's own.
        for location in [Some("Application"), Some(""), Some("  "), None] {
            let relative = [(Whose::Person, said(Some("1.2.3.4"), location))];
            assert_eq!(find(&relative, standard, everywhere).expect("found").folder, Path::new(PERSON_BASE).join("1.2.3.4"), "{location:?}");
        }
        let nothing = |_: Whose| None;
        assert_eq!(find(&[(Whose::Person, said(Some("1.2.3.4"), None))], nothing, everywhere), Err(Missing::NoKey), "with no folder to look in there is no runtime to say");
    }

    #[test]
    fn a_key_that_is_not_there_says_nothing() {
        assert_eq!(registry::text(registry::CURRENT_USER, r"Software\Cursio\NoSuchKeyForTheTests", "pv", 0), None);
        assert_eq!(registry::text(registry::LOCAL_MACHINE, r"SOFTWARE\Cursio\NoSuchKeyForTheTests", "pv", registry::VIEW_32), None);
        assert_eq!(registry::text(registry::CURRENT_USER, r"Software\Microsoft", "NoSuchValueForTheTests", 0), None, "a key that is there with no such value");
    }

    #[test]
    fn the_machines_key_is_read_where_microsofts_page_puts_it() {
        // Microsoft's page names `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{...}` for a 64-bit Windows; here the 32-bit view of the plain key is read, which is that key on a 64-bit
        // Windows. Read by either name the answer is the same (on a computer that has no runtime, both say nothing).
        if cfg!(target_pointer_width = "64") {
            let literal = format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{CLIENT}");
            for value in ["pv", "location"] {
                assert_eq!(registry::text(registry::LOCAL_MACHINE, &key(), value, registry::VIEW_32), registry::text(registry::LOCAL_MACHINE, &literal, value, 0), "{value}");
            }
        }
    }

    #[test]
    fn what_is_read_here_is_what_the_disk_has() {
        match look() {
            Ok(here) => {
                println!("the runtime of this system: {here:?}");
                assert!(is_version(&here.version), "{here:?}");
                assert!(here.folder.join(PROGRAM).is_file(), "{here:?}");
                assert_eq!(here.folder.file_name().and_then(|name| name.to_str()), Some(here.version.as_str()));
                assert_eq!(found(), Some(&here), "what is asked for once is what is read");
            }
            Err(missing) => {
                println!("no runtime on this system: {}", missing.words());
                assert!(!missing.words().is_empty());
                assert_eq!(found(), None);
            }
        }
    }
}
