//! The web view's runtime that the pages need: whether the system has it (`found`), and how it is started (`start`: the environment that the pages are made in, which the system gives to a callback, inside the
//! call or some time later). An environment that the system could not make is told to the window as an event (`wire`). What is done when the runtime ends comes with the page that needs it.
//!
//! The runtime is a program of Microsoft's that is set up apart from Cursio, for every person of the computer or for one person, and Cursio never sets it up: it starts no installer and carries none, so a
//! system that does not have it keeps the pictures. Whether a system has it is read the way Microsoft's page "Distribute your app and the WebView2 Runtime" says, under "Detect if a WebView2 Runtime is
//! already installed": the value `pv` of the runtime's key in the machine's part of the registry, then in the person's, and a key that has no value, an empty one or `0.0.0.0` says none. The key says a
//! version, and a version is only there if the folder that is named after it holds the program that the pages start (a key outlives a folder that was taken away). The registry is only read, never written.
//!
//! The binding's loader is linked into the program as a static library (on MSVC, `webview2-com-sys` links `WebView2LoaderStatic`), so no `WebView2Loader.dll` stands beside `cursio.exe` or is imported by it. What the loader
//! does is to find the runtime's own library in the runtime's folder and to load that: the code that the pages run is the runtime's, from its folder, and none of it is carried by Cursio.

use super::super::{Event, Events};
use super::wire;
use std::cell::{OnceCell, RefCell};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler, ICoreWebView2Environment, ICoreWebView2EnvironmentOptions,
};
use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler, take_pwstr};
use windows::Win32::System::Com::{APTTYPE, APTTYPE_MAINSTA, APTTYPE_STA, APTTYPEQUALIFIER, CoGetApartmentType};
use windows::core::{PCWSTR, PWSTR};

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

/// The folder, in the person's own folder of the browser (`browser::profile`), where the runtime keeps what the pages hold (it calls it the user data folder): their logins, cookies and caches. It is the person's
/// alone and apart from the agent's browser, as the person's own folder is, and it is left as it was when the runtime is let go of, for the next start.
pub(super) const USER_DATA: &str = "webview2";

/// What an environment is made from.
pub(super) struct Settings<'a> {
    /// The folder that the runtime keeps what the pages hold in. It is made if it is not there.
    pub user_data: &'a Path,
    /// The folder of a runtime to start, or none for the one that the system has, which is how an app that carries no runtime of its own asks.
    pub runtime: Option<&'a Path>,
    /// What is given to the runtime's browser besides what it is started with.
    pub arguments: &'a str,
}

/// What waits for the environment: requests that were made before it came, each run once with it by the handler that gets it.
type Waiting = Vec<Box<dyn FnOnce(&ICoreWebView2Environment)>>;

/// The runtime of one window's pages: the environment that they are made in, once it is there. The system gives it to a handler on the thread that asked: inside the call of `start` (which is what the
/// runtime of a Windows 11 did when it was measured, and what nothing here may rely on) or later, from that thread's message loop (which, for a window, is the window's own, and nothing waits for it). A copy of a runtime is
/// the same runtime: `web::Live` takes one for the time of a request, so that the runtime that it keeps can be replaced while no borrow of it is held.
#[derive(Clone)]
pub(super) struct Runtime {
    environment: Rc<OnceCell<ICoreWebView2Environment>>,
    waiting: Rc<RefCell<Waiting>>,
}

impl Runtime {
    /// A runtime whose environment has not come, and does not: what a test of the code that asks it for pages stands in with.
    #[cfg(test)]
    pub(super) fn waiting() -> Runtime {
        Runtime { environment: Rc::new(OnceCell::new()), waiting: Rc::new(RefCell::new(Waiting::new())) }
    }

    /// How many requests wait for the environment.
    #[cfg(test)]
    pub(super) fn pending(&self) -> usize {
        self.waiting.borrow().len()
    }

    /// Whether the environment has come.
    #[cfg(test)]
    pub(super) fn ready(&self) -> bool {
        self.environment.get().is_some()
    }

    /// `then` is run with the environment: at once where it has come, and else by the handler that gets it, in the order that the requests were made (nothing waits for it: a tab that is opened before the
    /// environment is there has its page asked for when it is). A request that waits is let go of with the runtime (the handler that the system holds keeps nothing of it), and is never run if the environment does
    /// not come, or comes after the runtime was let go of.
    pub(super) fn when_ready(&self, then: impl FnOnce(&ICoreWebView2Environment) + 'static) {
        match self.environment.get() {
            Some(environment) => then(environment),
            None => self.waiting.borrow_mut().push(Box::new(then)),
        }
    }
}

/// Asks the system for an environment to make the pages in, and does not wait for it: the system gives the environment to the handler that is made here, inside this call or later (`Runtime::ready` says
/// whether it has). The thread has to be a single-threaded apartment, which the window's own is (measured: the main one of the application), and the system has to be able to call it back, which it does
/// from the message loop that the window runs.
pub(super) fn start(settings: &Settings<'_>, events: &Arc<Events>) -> Result<Runtime, String> {
    start_with(settings, events, apartment, make)
}

/// `start` with the check of the thread and the call to the system given, so that a test stands in for both. The handler keeps the environment that comes in the runtime (the window's side never sees a COM
/// object) and tells the window only of a failure, as an event: an environment that did not come is the end of the web view. It holds the runtime by weak references, so that an answer that comes after the runtime was
/// let go of runs nothing and tells nothing.
fn start_with(
    settings: &Settings<'_>,
    events: &Arc<Events>,
    apartment: impl FnOnce() -> Result<(), String>,
    make: impl FnOnce(&Settings<'_>, &ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler) -> windows::core::Result<()>,
) -> Result<Runtime, String> {
    apartment()?;
    std::fs::create_dir_all(settings.user_data).map_err(|why| crate::io_words::cannot("make", settings.user_data.display(), &why))?;
    let environment = Rc::new(OnceCell::new());
    let waiting = Rc::new(RefCell::new(Waiting::new()));
    // The system holds the handler until it answers, which may be long after the window is gone, or never: the handler holds the runtime by weak references, so that it keeps no request of a window that was closed.
    let (kept, kept_waiting) = (Rc::downgrade(&environment), Rc::downgrade(&waiting));
    let events = events.clone();
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |made, environment| {
        wire::tell(&events, || {
            let (Some(kept), Some(kept_waiting)) = (kept.upgrade(), kept_waiting.upgrade()) else {
                // Nothing waits for the answer: the runtime was let go of, with its window or where the environment was made again. The environment that comes is let go of as it is, and a failure is no end of a web view that is not there.
                match made {
                    Ok(()) => log::info!("the web view's environment came after the runtime that asked for it was let go of, and is let go of as it is"),
                    Err(why) => log::info!("the web view's environment of a runtime that was let go of was not made: {}", words(&why)),
                }
                return None;
            };
            match (made, environment) {
                (Ok(()), Some(environment)) => {
                    log::info!("the web view's environment is made: the runtime says it is {}", version_of(&environment));
                    let _ = kept.set(environment);
                    // What waited for it is run now, with the list let go of first: a request may make another.
                    let waited = std::mem::take(&mut *kept_waiting.borrow_mut());
                    if let Some(environment) = kept.get() {
                        for then in waited {
                            then(environment);
                        }
                    }
                    None
                }
                (Ok(()), None) => Some(Event::Down { why: "the web view's environment is made, and the system gave none".to_string() }),
                (Err(why), _) => Some(Event::Down { why: format!("the web view's environment was not made: {}", words(&why)) }),
            }
        })
    }));
    make(settings, &handler).map_err(|why| format!("the web view's environment was not asked for: {}", words(&why)))?;
    Ok(Runtime { environment, waiting })
}

/// The call to the system: the options (the arguments that are added to the runtime's own), the folder of the runtime if one is named, the user data folder and the handler.
fn make(settings: &Settings<'_>, handler: &ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler) -> windows::core::Result<()> {
    let options: ICoreWebView2EnvironmentOptions = CoreWebView2EnvironmentOptions::default().into();
    if !settings.arguments.is_empty() {
        let arguments = wide(OsStr::new(settings.arguments));
        // SAFETY: the text is NUL-ended and outlives the call, which copies it.
        unsafe { options.SetAdditionalBrowserArguments(PCWSTR(arguments.as_ptr()))? };
    }
    let runtime = settings.runtime.map(|folder| wide(folder.as_os_str()));
    let user_data = wide(settings.user_data.as_os_str());
    let runtime = runtime.as_ref().map_or(PCWSTR::null(), |folder| PCWSTR(folder.as_ptr()));
    // SAFETY: both folders are NUL-ended and outlive the call; the options and the handler are live objects that the call takes its own reference to; the system calls the handler back on this thread, inside
    // the call or later from the message loop.
    unsafe { CreateCoreWebView2EnvironmentWithOptions(runtime, PCWSTR(user_data.as_ptr()), &options, handler) }
}

/// Whether this thread is one that the system can call back: a single-threaded apartment of COM. A thread that is not one is told so here in words; the system would answer with a number.
fn apartment() -> Result<(), String> {
    let (mut kind, mut qualifier) = (APTTYPE::default(), APTTYPEQUALIFIER::default());
    // SAFETY: both are written by the call and read by nothing else.
    unsafe { CoGetApartmentType(&mut kind, &mut qualifier) }.map_err(|why| format!("this thread has no apartment of COM: {}", words(&why)))?;
    if kind == APTTYPE_STA || kind == APTTYPE_MAINSTA { Ok(()) } else { Err("the web view needs a single-threaded apartment of COM, and this thread is not one".to_string()) }
}

/// The version that the runtime of an environment says it is, as it says it itself.
fn version_of(environment: &ICoreWebView2Environment) -> String {
    let mut text = PWSTR::null();
    // SAFETY: the environment is a live object, and the call writes a text that is the caller's to free, which `take_pwstr` does.
    match unsafe { environment.BrowserVersionString(&mut text) } {
        Ok(()) => take_pwstr(text),
        Err(why) => format!("(no version: {})", words(&why)),
    }
}

/// What the system said, for the log: the words of its own codes (the ones of `HRESULT_FROM_WIN32`), and the number of any other, which is how the pages of the runtime name them.
pub(super) fn words(error: &windows::core::Error) -> String {
    let code = error.code().0 as u32;
    if code >> 16 == 0x8007 {
        format!("{} (0x{code:08x})", crate::io_words::why(&std::io::Error::from_raw_os_error((code & 0xFFFF) as i32)))
    } else {
        format!("the system said 0x{code:08x}")
    }
}

/// A text as the system wants it: UTF-16 and ended with a NUL (a name that is not Unicode is kept as it is).
fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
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
    use super::super::stand_in;
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::S_OK;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::core::HRESULT;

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

    // ---- the environment ----

    fn folder_for(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("cursio-runtime-{name}-{}", std::process::id()))
    }

    /// What the system was asked for, and the handler that it was given to call back.
    #[derive(Default)]
    struct Asked {
        user_data: Option<PathBuf>,
        runtime: Option<PathBuf>,
        arguments: String,
        handler: Option<ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler>,
    }

    /// `start_with` as a test makes it: with no thread to check, and a system that takes the request and keeps what it was given.
    fn started(user_data: &Path, runtime: Option<&Path>, arguments: &str, events: &Arc<Events>) -> (Result<Runtime, String>, Asked) {
        let mut asked = Asked::default();
        let settings = Settings { user_data, runtime, arguments };
        let started = start_with(
            &settings,
            events,
            || Ok(()),
            |settings, handler| {
                asked = Asked {
                    user_data: Some(settings.user_data.to_path_buf()),
                    runtime: settings.runtime.map(Path::to_path_buf),
                    arguments: settings.arguments.to_string(),
                    handler: Some(handler.clone()),
                };
                Ok(())
            },
        );
        (started, asked)
    }

    #[test]
    fn the_environment_is_asked_for_in_a_folder_that_is_made_and_it_comes_later() {
        let folder = folder_for("asked");
        let _ = std::fs::remove_dir_all(&folder);
        let user_data = folder.join("webview2");
        let (events, _woken) = stand_in::listening();
        let (runtime, asked) = started(&user_data, Some(Path::new(r"D:\Runtime\Application\1.2.3.4")), "--a --b", &events);
        let runtime = runtime.expect("the system took the request");
        assert!(user_data.is_dir(), "the folder that the runtime keeps the pages' data in is made, with the folders above it");
        assert_eq!(asked.user_data.as_deref(), Some(user_data.as_path()));
        assert_eq!(asked.runtime.as_deref(), Some(Path::new(r"D:\Runtime\Application\1.2.3.4")), "a runtime that is named is the one that is asked for");
        assert_eq!(asked.arguments, "--a --b");
        assert!(asked.handler.is_some());
        assert!(!runtime.ready(), "the environment is what the system gives later");
        assert!(events.take().is_empty(), "a request that was taken is no news for the window");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn no_folder_and_no_apartment_stop_the_start_in_words_before_the_system_is_asked() {
        let folder = folder_for("blocked");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::write(&folder, b"a file where the folder is to be").expect("a file");
        let asked = std::cell::Cell::new(false);
        let below = folder.join("webview2");
        let (events, _woken) = stand_in::listening();
        let why = start_with(&Settings { user_data: &below, runtime: None, arguments: "" }, &events, || Ok(()), |_, _| {
            asked.set(true);
            Ok(())
        })
        .err()
        .expect("a folder cannot be made below a file");
        assert!(why.starts_with("cannot make "), "{why}");
        assert!(!asked.get(), "the system is not asked for an environment that has no folder to stand in");
        std::fs::remove_file(&folder).expect("the file is taken away");
        let why = start_with(&Settings { user_data: &below, runtime: None, arguments: "" }, &events, || Err("no apartment".to_string()), |_, _| {
            asked.set(true);
            Ok(())
        })
        .err()
        .expect("no apartment");
        assert_eq!(why, "no apartment");
        assert!(!asked.get() && !folder.exists(), "a thread that cannot be called back makes nothing and asks for nothing");
        assert!(events.take().is_empty(), "a start that stopped is the answer of the call, and there is no web view to tell the window of");
    }

    #[test]
    fn a_system_that_refuses_the_request_is_told_in_words() {
        let folder = folder_for("refused");
        let settings = Settings { user_data: &folder, runtime: Some(Path::new(r"C:\No\Such\Runtime")), arguments: "" };
        let (events, _woken) = stand_in::listening();
        let why = start_with(&settings, &events, || Ok(()), |_, _| Err(windows::core::Error::from(HRESULT(0x8007_0002_u32 as i32)))).err().expect("the system refuses");
        assert!(why.contains("not there") && why.contains("0x80070002"), "{why}");
        assert!(events.take().is_empty(), "a refusal is the answer of the call (measured: it is what a folder with no runtime in it gets), not an event");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_environment_that_the_system_gives_is_kept_and_let_go_of_with_the_runtime() {
        let folder = folder_for("kept");
        let (events, mut woken) = stand_in::listening();
        let (runtime, asked) = started(&folder, None, "", &events);
        let runtime = runtime.expect("started");
        let handler = asked.handler.expect("the system was given a handler");
        let (environment, released) = stand_in::environment("157.0.4341.60");
        assert_eq!(version_of(&environment), "157.0.4341.60");
        // SAFETY: the handler and the environment are live objects; this is the call that the system makes when the environment is made.
        unsafe { handler.Invoke(S_OK, &environment) }.expect("the handler takes it");
        assert!(runtime.ready());
        assert!(events.take().is_empty() && woken.try_recv().is_err(), "an environment that came is no news for the window, which is not woken for it");
        drop(environment);
        assert!(!released.load(Ordering::Acquire), "the runtime holds the environment that came");
        drop(handler);
        drop(runtime);
        assert!(released.load(Ordering::Acquire), "and lets it go with itself, which is what ends the runtime's processes");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_request_that_waits_for_the_environment_is_run_when_it_comes_and_one_after_it_is_run_at_once() {
        let folder = folder_for("when-ready");
        let (events, mut woken) = stand_in::listening();
        let (runtime, asked) = started(&folder, None, "", &events);
        let runtime = runtime.expect("started");
        let handler = asked.handler.expect("the system was given a handler");
        let seen: Rc<RefCell<Vec<String>>> = Rc::default();
        for name in ["first", "second"] {
            let seen = seen.clone();
            runtime.when_ready(move |environment| seen.borrow_mut().push(format!("{name} {}", version_of(environment))));
        }
        assert!(seen.borrow().is_empty(), "nothing is run before the environment is there");
        let (environment, _released) = stand_in::environment("157.0.4341.60");
        // SAFETY: the handler and the environment are live objects; this is the call that the system makes when the environment is made.
        unsafe { handler.Invoke(S_OK, &environment) }.expect("the handler takes it");
        assert_eq!(*seen.borrow(), ["first 157.0.4341.60", "second 157.0.4341.60"], "each is run once, in the order that it was asked, with the environment that came");
        let late = seen.clone();
        runtime.when_ready(move |environment| late.borrow_mut().push(format!("late {}", version_of(environment))));
        assert_eq!(seen.borrow().len(), 3, "a request that is made after the environment came is run at once");
        assert_eq!(seen.borrow()[2], "late 157.0.4341.60");
        assert!(events.take().is_empty() && woken.try_recv().is_err(), "a request that was run is no news for the window");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_request_that_waits_is_never_run_by_an_environment_that_did_not_come_and_is_let_go_of_with_the_runtime() {
        let folder = folder_for("never-ready");
        let (events, _woken) = stand_in::listening();
        let (runtime, asked) = started(&folder, None, "", &events);
        let runtime = runtime.expect("started");
        let handler = asked.handler.expect("the system was given a handler");
        let ran = Rc::new(Cell::new(false));
        let token = Rc::new(());
        {
            let (ran, held) = (ran.clone(), token.clone());
            runtime.when_ready(move |_| {
                let _held = &held;
                ran.set(true);
            });
        }
        // SAFETY: as in the test above.
        assert!(unsafe { handler.Invoke(HRESULT(0x8007_139F_u32 as i32), None::<&ICoreWebView2Environment>) }.is_ok());
        assert!(!ran.get(), "an environment that did not come runs nothing");
        assert_eq!(events.take().len(), 1, "and is the end of the web view, told once");
        assert_eq!(Rc::strong_count(&token), 2, "what waits is kept while the runtime is");
        drop(runtime);
        drop(handler);
        assert_eq!(Rc::strong_count(&token), 1, "and let go of with it");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_request_that_panics_when_the_environment_comes_is_the_end_of_the_web_view_and_does_not_cross_into_the_system() {
        let folder = folder_for("panic-ready");
        let (events, _woken) = stand_in::listening();
        let (runtime, asked) = started(&folder, None, "", &events);
        let runtime = runtime.expect("started");
        let handler = asked.handler.expect("the system was given a handler");
        runtime.when_ready(|_| panic!("a request that cannot be made"));
        let (environment, _released) = stand_in::environment("157.0.4341.60");
        // SAFETY: as in the test above.
        assert!(unsafe { handler.Invoke(S_OK, &environment) }.is_ok(), "a panic does not cross into the system");
        let told = events.take();
        assert_eq!(told.len(), 1);
        let why = stand_in::why_down(&told[0]);
        assert!(why.contains("panicked") && why.contains("a request that cannot be made"), "{why}");
        assert!(runtime.ready(), "the environment itself came, whatever a request did with it");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_environment_that_did_not_come_leaves_the_runtime_not_ready_and_the_system_is_answered_all_the_same() {
        let folder = folder_for("failed");
        let (stray, _) = stand_in::environment("1.2.3.4");
        let cases = [
            ("a failure and no environment", HRESULT(0x8007_139F_u32 as i32), None, "was not made: "),
            ("no failure and no environment", S_OK, None, "the system gave none"),
            ("a failure and an environment", HRESULT(0x8000_4005_u32 as i32), Some(&stray), "the system said 0x80004005"),
        ];
        for (what, code, environment, said) in cases {
            let (events, mut woken) = stand_in::listening();
            let (runtime, asked) = started(&folder, None, "", &events);
            let runtime = runtime.expect("started");
            let handler = asked.handler.expect("the system was given a handler");
            // SAFETY: as in the test above.
            let answered = unsafe { handler.Invoke(code, environment) };
            assert!(answered.is_ok(), "{what}: what the handler answers is no failure of the system's call");
            assert!(!runtime.ready(), "{what}");
            let told = events.take();
            assert_eq!(told.len(), 1, "{what}: the end of the web view is told to the window once");
            let why = stand_in::why_down(&told[0]);
            assert!(why.starts_with("the web view's environment is made") || why.starts_with("the web view's environment was not made"), "{what}: {why}");
            assert!(why.contains(said), "{what}: {why}");
            assert!(woken.try_recv().is_ok(), "{what}: the window is woken");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_environment_that_comes_after_its_runtime_was_let_go_of_runs_nothing_and_is_let_go_of_with_the_call() {
        let folder = folder_for("late-after-drop");
        let (events, mut woken) = stand_in::listening();
        let (runtime, asked) = started(&folder, None, "", &events);
        let runtime = runtime.expect("started");
        let handler = asked.handler.expect("the system was given a handler");
        let ran = Rc::new(Cell::new(false));
        {
            let ran = ran.clone();
            runtime.when_ready(move |_| ran.set(true));
        }
        // The pane is closed, or the environment is made again, while this one is on its way: the runtime is let go of, and the system still holds the handler that it is to call.
        drop(runtime);
        let (environment, released) = stand_in::environment("157.0.4341.60");
        // SAFETY: the handler and the environment are live objects; this is the call that the system makes when the environment is made.
        assert!(unsafe { handler.Invoke(S_OK, &environment) }.is_ok(), "the system is answered that all is well");
        assert!(!ran.get(), "a page is not asked for, for a pane that is gone: it would start the runtime's processes for nothing");
        assert!(events.take().is_empty() && woken.try_recv().is_err(), "an environment that comes late is no news for the window");
        drop(environment);
        assert!(released.load(Ordering::Acquire), "nothing keeps an environment that nobody wants: it is let go of with the call, which ends the runtime's processes");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_handler_that_the_system_still_holds_keeps_nothing_of_a_runtime_that_was_let_go_of() {
        let folder = folder_for("handler-holds");
        let (events, _woken) = stand_in::listening();
        let (runtime, asked) = started(&folder, None, "", &events);
        let runtime = runtime.expect("started");
        let _handler = asked.handler.expect("the system was given a handler");
        let token = Rc::new(());
        {
            let held = token.clone();
            runtime.when_ready(move |_| {
                let _held = &held;
            });
        }
        assert_eq!(Rc::strong_count(&token), 2, "what waits is kept by the runtime");
        drop(runtime);
        assert_eq!(Rc::strong_count(&token), 1, "the system may hold its handler for as long as it likes, and for ever if the environment never comes: what waited went with the runtime");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_environment_that_fails_after_its_runtime_was_let_go_of_is_no_end_of_the_web_view() {
        let folder = folder_for("failed-after-drop");
        let (stray, _) = stand_in::environment("1.2.3.4");
        let cases = [
            ("a failure and no environment", HRESULT(0x8007_139F_u32 as i32), None),
            ("no failure and no environment", S_OK, None),
            ("a failure and an environment", HRESULT(0x8000_4005_u32 as i32), Some(&stray)),
        ];
        for (what, code, environment) in cases {
            let (events, mut woken) = stand_in::listening();
            let (runtime, asked) = started(&folder, None, "", &events);
            let handler = asked.handler.expect("the system was given a handler");
            // The runtime that another has taken the place of (the environment was made again): the pages are in that other one, and it has not failed.
            drop(runtime.expect("started"));
            // SAFETY: as in the test above.
            assert!(unsafe { handler.Invoke(code, environment) }.is_ok(), "{what}: the system is answered that all is well");
            assert!(events.take().is_empty() && woken.try_recv().is_err(), "{what}: the window is told nothing and is not woken");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_runtime_that_a_copy_of_it_still_holds_gets_its_environment_and_runs_what_waited() {
        let folder = folder_for("copy-holds");
        let (events, mut woken) = stand_in::listening();
        let (runtime, asked) = started(&folder, None, "", &events);
        let runtime = runtime.expect("started");
        let handler = asked.handler.expect("the system was given a handler");
        let seen: Rc<RefCell<Vec<String>>> = Rc::default();
        // `web::Live` holds a copy of the runtime for the time of a request, and the one that it keeps may be replaced meanwhile: it is one runtime for as long as any copy is held.
        let copy = runtime.clone();
        {
            let seen = seen.clone();
            copy.when_ready(move |environment| seen.borrow_mut().push(version_of(environment)));
        }
        drop(runtime);
        let (environment, _released) = stand_in::environment("157.0.4341.60");
        // SAFETY: as in the test above.
        assert!(unsafe { handler.Invoke(S_OK, &environment) }.is_ok());
        assert_eq!(*seen.borrow(), ["157.0.4341.60"], "the copy is the runtime, and what waited in it is run with the environment that came");
        assert!(copy.ready());
        assert!(events.take().is_empty() && woken.try_recv().is_err(), "an environment that came is no news for the window");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_environment_that_the_system_gives_inside_the_call_that_asked_for_it_is_kept_and_a_failure_inside_it_is_told() {
        let folder = folder_for("inside-the-call");
        let settings = Settings { user_data: &folder, runtime: None, arguments: "" };
        // Measured with a real runtime: the handler ran inside the call that asked, before `start` had returned.
        let (events, mut woken) = stand_in::listening();
        let (environment, released) = stand_in::environment("157.0.4341.60");
        // SAFETY: the handler and the environment are live objects; this is the call that the system makes when the environment is made, here inside the call that asked for it.
        let runtime = start_with(&settings, &events, || Ok(()), |_, handler| unsafe { handler.Invoke(S_OK, &environment) }).expect("started");
        assert!(runtime.ready(), "the environment that came inside the call is the runtime's");
        let ran = Rc::new(Cell::new(false));
        {
            let ran = ran.clone();
            runtime.when_ready(move |_| ran.set(true));
        }
        assert!(ran.get(), "a request that is made after is run at once");
        assert!(events.take().is_empty() && woken.try_recv().is_err(), "an environment that came is no news for the window");
        drop(environment);
        assert!(!released.load(Ordering::Acquire), "the runtime holds it");
        drop(runtime);
        assert!(released.load(Ordering::Acquire), "and lets it go with itself");
        let (events, mut woken) = stand_in::listening();
        // SAFETY: as above; the system says that it could not make the environment, and gives none.
        let runtime = start_with(&settings, &events, || Ok(()), |_, handler| unsafe { handler.Invoke(HRESULT(0x8007_0002_u32 as i32), None::<&ICoreWebView2Environment>) }).expect("the call itself was taken");
        assert!(!runtime.ready());
        let told = events.take();
        assert_eq!(told.len(), 1, "the end of the web view is told once");
        assert!(stand_in::why_down(&told[0]).contains("it is not there"), "{}", stand_in::why_down(&told[0]));
        assert!(woken.try_recv().is_ok(), "and the window is woken");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_runtime_that_is_not_there_is_told_in_words_whether_the_call_is_refused_or_the_environment_fails_later() {
        let folder = folder_for("absent");
        // What the system says for a runtime that is not set up, a folder that holds none, a folder that the person may not use, one that another environment holds, a thread of the wrong apartment, and a number
        // that nothing here names.
        for code in [0x8007_0002_u32, 0x8007_0003, 0x8007_0005, 0x8007_139F, 0x8001_0106, 0x8000_4005] {
            let (hex, said) = (format!("0x{code:08x}"), HRESULT(code as i32));
            let named = Path::new(r"C:\No\Such\Runtime");
            // The call is refused: the answer of `start` is the words, and there is no web view yet to tell the window of.
            let (events, mut woken) = stand_in::listening();
            let settings = Settings { user_data: &folder, runtime: Some(named), arguments: "" };
            let why = start_with(&settings, &events, || Ok(()), |_, _| Err(windows::core::Error::from(said))).err().expect("the system refuses");
            assert!(why.starts_with("the web view's environment was not asked for: ") && why.contains(&hex), "{hex}: {why}");
            assert!(events.take().is_empty() && woken.try_recv().is_err(), "{hex}: a refusal is the answer of the call, and no event");
            // The call is taken and the environment fails later: the web view ends, once, and what waited is never run, nor what is asked for after.
            let (events, mut woken) = stand_in::listening();
            let (runtime, asked) = started(&folder, Some(named), "", &events);
            let runtime = runtime.expect("the call was taken");
            let handler = asked.handler.expect("the system was given a handler");
            let ran = Rc::new(Cell::new(0));
            let wait = |runtime: &Runtime| {
                let ran = ran.clone();
                runtime.when_ready(move |_| ran.set(ran.get() + 1));
            };
            wait(&runtime);
            // SAFETY: the handler is a live object; this is the call that the system makes when the environment is not made.
            assert!(unsafe { handler.Invoke(said, None::<&ICoreWebView2Environment>) }.is_ok(), "{hex}: what the handler answers is no failure of the system's call");
            let told = events.take();
            assert_eq!(told.len(), 1, "{hex}: the end of the web view is told once");
            let why = stand_in::why_down(&told[0]);
            assert!(why.starts_with("the web view's environment was not made: ") && why.contains(&hex), "{hex}: {why}");
            if code == 0x8007_0002 {
                assert!(why.contains("it is not there"), "{why}");
            }
            assert!(woken.try_recv().is_ok(), "{hex}: the window is woken");
            // SAFETY: as above.
            assert!(unsafe { handler.Invoke(said, None::<&ICoreWebView2Environment>) }.is_ok());
            assert!(events.take().is_empty(), "{hex}: the end is told once, however often the system says it");
            wait(&runtime);
            assert!(!runtime.ready() && ran.get() == 0, "{hex}: no environment, and no request is run");
            assert_eq!(runtime.pending(), 2, "{hex}: what was asked is kept until the runtime is let go of");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn only_a_single_threaded_apartment_may_start_the_runtime() {
        assert!(apartment().is_err(), "a thread that has made no apartment is not one");
        // SAFETY (the four calls that follow): the thread is the test's own, and each apartment is ended before the next is made and before the thread ends.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().expect("a multi-threaded apartment");
        let why = apartment().expect_err("a multi-threaded apartment is refused");
        assert!(why.contains("single-threaded"), "{why}");
        unsafe { CoUninitialize() };
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok().expect("a single-threaded apartment");
        assert_eq!(apartment(), Ok(()));
        unsafe { CoUninitialize() };
    }

    #[test]
    fn the_system_is_told_in_its_words_where_it_has_them_and_by_its_number_where_it_has_not() {
        let not_there = words(&windows::core::Error::from(HRESULT(0x8007_0002_u32 as i32)));
        assert!(not_there.contains("it is not there") && not_there.contains("(0x80070002)"), "{not_there}");
        assert_eq!(words(&windows::core::Error::from(HRESULT(0x8000_4005_u32 as i32))), "the system said 0x80004005");
    }

    #[test]
    fn the_loader_is_a_part_of_the_program_and_no_library_beside_it() {
        // The loader that the system ships as `WebView2Loader.dll` would be a library that this program imports, and it would be loaded with the program. The binding's loader is linked in as a static library
        // instead (on MSVC), so no module of that name is in this process, which carries the calls to the loader (`start` makes them).
        std::hint::black_box(start as fn(&Settings<'_>, &Arc<Events>) -> Result<Runtime, String>);
        let name = wide(OsStr::new("WebView2Loader.dll"));
        // SAFETY: the name is NUL-ended; the call loads nothing and takes no reference to the module.
        let module = unsafe { GetModuleHandleW(PCWSTR(name.as_ptr())) };
        assert!(module.is_err(), "WebView2Loader.dll is a library of this program, which has to carry the loader inside itself");
    }
}
