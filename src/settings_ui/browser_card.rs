//! The Browser section of the Tools page: when the browser panel comes up (`browser_panel`), which Chromium browsers there are
//! for the browser that agents use, and a way to start its profile over.
//!
//! The browser of the agents is a Chromium of its own with a profile of its own (`browser.rs`), so what an agent signs in to
//! there is not in the browser the person uses. Resetting that profile is the way to sign out of everything at once, and
//! it is the one thing here that cannot be taken back: it takes two presses, it does not touch a browser that an agent has
//! been using a moment ago, and it only ever removes the folder called `profile` of the agents' browser.
//!
//! `browser.rs` is not changed for this: the list of browsers below and the place of the profile are said here again,
//! from what its public functions give, until it offers them itself.

use super::*;
use crate::browser;
use crate::config::BrowserPanel;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The Chromium apps of macOS that the browser of the agents can run, as their `.app` folders are named. The order is the one
/// `browser::find_browser` looks in, so the first of them that is here is the one that is run.
const APPS: &[&str] = &[
    "Google Chrome",
    "Google Chrome Canary",
    "Chromium",
    "Google Chrome for Testing",
    "Brave Browser",
    "Microsoft Edge",
    "Arc",
    "Dia",
    "Vivaldi",
    "Thorium",
    "Helium",
];

/// The programs of other systems, found where `PATH` looks.
const PROGRAMS: &[&str] = &["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "brave-browser"];

/// An agent that opened a page this long ago, or less, is still using the browser: it is not stopped under it.
const IN_USE: Duration = Duration::from_secs(60);

/// How long a reset waits for the browser to let go of its files once it was told to stop.
const STOP_WITHIN: Duration = Duration::from_secs(5);

/// A browser that is on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) name: String,
    pub(super) path: PathBuf,
}

/// The browsers that are in these places: apps in the folders of apps, programs in the folders of programs.
fn installed_in(app_folders: &[PathBuf], program_folders: &[PathBuf]) -> Vec<Found> {
    let mut found = Vec::new();
    for app in APPS {
        let path = app_folders.iter().map(|folder| folder.join(format!("{app}.app/Contents/MacOS/{app}"))).find(|path| path.is_file());
        found.extend(path.map(|path| Found { name: app.to_string(), path }));
    }
    for program in PROGRAMS {
        let path = program_folders.iter().map(|folder| folder.join(program)).find(|path| path.is_file());
        found.extend(path.map(|path| Found { name: program.to_string(), path }));
    }
    found
}

/// The browsers that are on this computer.
fn installed() -> Vec<Found> {
    let apps: Vec<PathBuf> = if cfg!(target_os = "macos") {
        let home = crate::os_paths::home_var().map(PathBuf::from);
        std::iter::once(PathBuf::from("/Applications")).chain(home.map(|home| home.join("Applications"))).collect()
    } else {
        Vec::new()
    };
    let programs: Vec<PathBuf> = std::env::var_os("PATH").map(|path| crate::agents::path_dirs(&path)).unwrap_or_default();
    installed_in(&apps, &programs)
}

/// Where the profile of the agents' browser is kept: the one `browser.rs` gives the browser that has no name of its own.
fn profile_dir() -> PathBuf {
    config::data_dir().join("browser").join(browser::DEFAULT_PROFILE).join("profile")
}

/// Takes the profile away. It is not there already: no harm (`false`). Only a folder called `profile` is taken, and a link with
/// that name is taken away as a link, not followed to what it points at.
fn clear_profile(dir: &Path) -> Result<bool, String> {
    if dir.file_name().and_then(|name| name.to_str()) != Some("profile") {
        return Err(format!("{} is not a profile folder of the browser, and is not touched", dir.display()));
    }
    let meta = match std::fs::symlink_metadata(dir) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("the profile could not be looked at: {}", crate::io_words::why(&error))),
    };
    let gone = if meta.is_dir() { std::fs::remove_dir_all(dir) } else { std::fs::remove_file(dir) };
    gone.map(|()| true).map_err(|error| format!("the profile could not be removed: {}", crate::io_words::why(&error)))
}

/// Whether an agent opened a page a moment ago. A clock that is behind the file's own is taken as "now": better not to stop it.
fn in_use(opened: Option<SystemTime>, now: SystemTime) -> bool {
    opened.is_some_and(|at| now.duration_since(at).map_or(true, |age| age <= IN_USE))
}

/// What a reset does about the browser's process before the profile is touched.
#[derive(Debug, PartialEq, Eq)]
enum First {
    /// No browser runs: the folder is not in use.
    Nothing,
    /// One runs and has been idle: it is stopped, as `cursio browser stop` does.
    Stop,
    /// One runs and an agent is at it: nothing is done.
    Refuse,
}

fn first(running: bool, opened: Option<SystemTime>, now: SystemTime) -> First {
    match (running, in_use(opened, now)) {
        (false, _) => First::Nothing,
        (true, false) => First::Stop,
        (true, true) => First::Refuse,
    }
}

/// The reset itself, which waits for files and a process: not for the thread of a window.
fn reset_profile(dir: &Path) -> Result<String, String> {
    let profile = browser::DEFAULT_PROFILE;
    match first(browser::running(profile), browser::opened_at(profile), SystemTime::now()) {
        First::Refuse => {
            return Err("An agent used the browser a moment ago, so it was left as it is. Try again when it is done".to_string());
        }
        First::Stop => {
            browser::command(&["stop".to_string()]);
            // The process takes a moment to let go of the folder; nothing is started while waiting.
            let until = std::time::Instant::now() + STOP_WITHIN;
            while browser::running(profile) && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(100));
            }
            if browser::running(profile) {
                return Err("The browser did not stop, so its profile was left as it is".to_string());
            }
        }
        First::Nothing => {}
    }
    match clear_profile(dir)? {
        true => Ok("The browser's profile was cleared: what was signed in to there is signed out, and the next page starts fresh".to_string()),
        false => Ok("The browser has no profile yet, so there was nothing to clear".to_string()),
    }
}

/// What the section keeps besides the config.
pub(super) struct Extras {
    /// The browsers that were found when the settings opened.
    found: Vec<Found>,
    /// The one agents run, if there is one: `CURSIO_BROWSER`, or the first of the list.
    used: Option<PathBuf>,
    /// Reset was pressed once: a second press does it.
    sure: bool,
    /// A reset is going on.
    busy: bool,
    /// What the last reset said, and whether it went wrong.
    said: Option<(String, bool)>,
}

impl Extras {
    pub(super) fn new() -> Extras {
        let (found, used) = on_this_computer();
        Extras { found, used, sure: false, busy: false, said: None }
    }
}

/// The browsers that are on this computer, and the one agents run. A test says its own (`set_test_browsers`): which browsers a Mac
/// has is whose Mac it is (a runner has Chrome, Chrome for Testing and Edge, a developer's Mac what its owner installed), the chips
/// of the section are laid out by them, and a test of the page must not depend on that.
fn on_this_computer() -> (Vec<Found>, Option<PathBuf>) {
    #[cfg(test)]
    if let Some(says) = TEST_BROWSERS.with(|slot| slot.borrow().clone()) {
        return says;
    }
    (installed(), browser::find_browser())
}

#[cfg(test)]
thread_local! {
    static TEST_BROWSERS: std::cell::RefCell<Option<(Vec<Found>, Option<PathBuf>)>> = const { std::cell::RefCell::new(None) };
}

/// What `on_this_computer` says for the test that is running, instead of what the Mac says (none: ask the Mac): the browsers found
/// and the one that is used.
#[cfg(test)]
pub(super) fn set_test_browsers(says: Option<(Vec<Found>, Option<PathBuf>)>) {
    TEST_BROWSERS.with(|slot| *slot.borrow_mut() = says);
}

impl SettingsView {
    /// "Reset browser profile": the first press says what it will do, the second does it.
    fn reset_browser(&mut self, cx: &mut Context<Self>) {
        if self.browser.busy {
            return;
        }
        if !self.browser.sure {
            self.browser.sure = true;
            self.browser.said = None;
            cx.notify();
            return;
        }
        self.browser.sure = false;
        self.browser.busy = true;
        self.browser.said = Some(("Resetting the browser's profile".to_string(), false));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async { reset_profile(&profile_dir()) }).await;
            let _ = this.update(cx, |this, cx| {
                this.browser.busy = false;
                this.browser.said = Some(match answer {
                    Ok(text) => (text, false),
                    Err(why) => (why, true),
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// The section: when the panel opens, what browsers there are, and the reset.
    pub(super) fn browser_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let browser = &self.browser;
        let panel = self.segments(
            "settings-browser-panel",
            &[("Auto", BrowserPanel::Auto), ("Manual", BrowserPanel::Manual)],
            self.config.browser_panel,
            Pick::BrowserPanel,
            cx,
        );

        // The browsers that were found; one that is named in `CURSIO_BROWSER` and is not in the list is shown too.
        let mut chips: Vec<(String, bool)> = browser.found.iter().map(|one| (one.name.clone(), browser.used.as_ref() == Some(&one.path))).collect();
        if let Some(used) = &browser.used
            && !browser.found.iter().any(|one| &one.path == used)
        {
            let name = used.file_name().map_or_else(|| used.display().to_string(), |name| name.to_string_lossy().to_string());
            chips.insert(0, (name, true));
        }
        let found = div().flex().flex_wrap().justify_end().gap(px(controls::SM)).children(chips.iter().map(|(name, chosen)| {
            let id = probe::slug(name, || "browser".to_string());
            let id = format!("settings-browser-found-{id}");
            named(widgets::chip(SharedString::from(id.clone()), SharedString::from(name.clone()), *chosen, theme), move || id)
        }));
        let found_detail = if chips.is_empty() {
            "No Chromium browser was found: install Chrome, Brave, Edge or Chromium, or name one in CURSIO_BROWSER"
        } else {
            "Agents use the highlighted browser"
        };

        let reset_detail = match (&browser.said, browser.sure) {
            (Some((said, wrong)), _) => (SharedString::from(said.clone()), if *wrong { theme.danger } else { theme.ok }),
            (None, true) => (SharedString::from("Press again to sign the agents' browser out of everything"), theme.danger),
            (None, false) => (SharedString::from("Signs the agents’ browser out of everything"), theme.text_dim),
        };
        // Reset signs the agents' browser out of everything: it asks first, and is filled only in its second press.
        let reset = named(
            controls::destructive_button("settings-browser-reset", if browser.sure { "Sure? Reset it" } else { "Reset" }, browser.sure, theme)
                .disabled(browser.busy)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.reset_browser(cx))),
            || "settings-browser-reset".to_string(),
        );

        vec![
            Item::Heading("Browser"),
            Item::About("Agents use a profile of their own: your sign-ins are not shared"),
            self.row(
                "Open browser panel",
                "Auto opens it when an agent opens a page",
                "browser panel auto manual open show agent page web chromium",
                panel,
            ),
            self.row_told(
                "Browsers found",
                Some((SharedString::from(found_detail), theme.text_dim)),
                "browser browsers found chrome chromium brave edge arc vivaldi detected installed",
                found,
            ),
            self.row_told(
                "Browser profile",
                Some(reset_detail),
                "browser reset profile cookies logins sign out clear forget cache stop",
                reset,
            ),
        ]
    }

    /// The section, for tests: the panel, the browsers, and the reset.
    pub(super) fn describe_browser(&self) -> String {
        let browser = &self.browser;
        let names: Vec<&str> = browser.found.iter().map(|one| one.name.as_str()).collect();
        format!(
            "  browser: panel {} | found {} | used {} | reset {}{}\n",
            self.config.browser_panel.word(),
            if names.is_empty() { "none".to_string() } else { names.join(", ") },
            browser.used.as_ref().map_or("none".to_string(), |path| path.display().to_string()),
            if browser.busy {
                "going on"
            } else if browser.sure {
                "asked once"
            } else {
                "ready"
            },
            browser.said.as_ref().map_or(String::new(), |(text, wrong)| format!(" | said {text:?}{}", if *wrong { " (wrong)" } else { "" })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of this test's own, empty.
    fn scratch(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-browser-card-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }

    #[test]
    fn the_browsers_in_a_place_are_the_apps_and_programs_that_are_there_in_the_order_they_are_run() {
        let dir = scratch("installed");
        let (apps, home_apps, bin, empty) = (dir.join("Applications"), dir.join("home/Applications"), dir.join("bin"), dir.join("nothing"));
        file(&apps.join("Brave Browser.app/Contents/MacOS/Brave Browser"));
        file(&home_apps.join("Google Chrome.app/Contents/MacOS/Google Chrome"));
        file(&home_apps.join("Brave Browser.app/Contents/MacOS/Brave Browser"));
        // A folder with the name of an app and no program in it is not a browser.
        std::fs::create_dir_all(apps.join("Arc.app/Contents/MacOS")).unwrap();
        file(&bin.join("chromium"));
        let found = installed_in(&[apps.clone(), home_apps.clone()], &[empty, bin.clone()]);
        let names: Vec<&str> = found.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["Google Chrome", "Brave Browser", "chromium"], "the order of the list, one for each name");
        assert_eq!(found[1].path, apps.join("Brave Browser.app/Contents/MacOS/Brave Browser"), "the first folder that has it");
        assert_eq!(found[2].path, bin.join("chromium"));
        assert!(installed_in(&[], &[]).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_profile_is_taken_away_with_what_is_in_it_and_one_that_is_not_there_is_no_harm() {
        let dir = scratch("clear");
        let profile = dir.join("browser/default/profile");
        file(&profile.join("Default/Cookies"));
        file(&profile.join("Local State"));
        let beside = dir.join("browser/default/host.sock");
        file(&beside);
        assert_eq!(clear_profile(&profile), Ok(true));
        assert!(!profile.exists(), "the profile is gone");
        assert!(beside.exists(), "what is beside it stays");
        assert_eq!(clear_profile(&profile), Ok(false), "a second reset has nothing to do");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_a_folder_called_profile_is_taken_and_a_link_is_not_followed() {
        let dir = scratch("guard");
        let other = dir.join("documents");
        file(&other.join("keep.txt"));
        let refused = clear_profile(&other).unwrap_err();
        assert!(refused.contains("is not a profile folder"), "{refused}");
        assert!(other.join("keep.txt").exists(), "a folder of another name is not touched");
        assert!(clear_profile(Path::new("")).is_err(), "no folder at all is no profile");
        #[cfg(unix)]
        {
            let link = dir.join("browser/profile");
            std::fs::create_dir_all(link.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(&other, &link).unwrap();
            assert_eq!(clear_profile(&link), Ok(true));
            assert!(std::fs::symlink_metadata(&link).is_err(), "the link is gone");
            assert!(other.join("keep.txt").exists(), "what it pointed at is not");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_profile_that_cannot_be_looked_at_or_taken_away_says_why_in_plain_words() {
        let dir = scratch("why");
        // A file where the folder of the profile should be: the way to the profile is not a way.
        file(&dir.join("browser"));
        let said = clear_profile(&dir.join("browser").join("profile")).unwrap_err();
        assert_eq!(said, "the profile could not be looked at: part of the path is not a folder");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_profile_of_the_agents_is_in_the_folder_of_their_browser() {
        let dir = profile_dir();
        assert!(dir.ends_with("browser/default/profile"), "{}", dir.display());
        assert!(dir.starts_with(config::data_dir()));
    }

    #[test]
    fn a_browser_that_an_agent_used_a_moment_ago_is_not_stopped_and_one_that_is_idle_is() {
        let now = SystemTime::now();
        let ago = |seconds: u64| Some(now - Duration::from_secs(seconds));
        assert_eq!(first(false, ago(1), now), First::Nothing, "nothing runs, so nothing is in the way");
        assert_eq!(first(true, ago(5), now), First::Refuse);
        assert_eq!(first(true, ago(60), now), First::Refuse, "the minute is still in use");
        assert_eq!(first(true, ago(61), now), First::Stop);
        assert_eq!(first(true, None, now), First::Stop, "it was never opened by an agent");
        assert_eq!(first(true, Some(now + Duration::from_secs(30)), now), First::Refuse, "a clock that is behind is not trusted");
    }
}
