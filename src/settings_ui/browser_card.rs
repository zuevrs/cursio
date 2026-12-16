//! The Browser section of the Tools page: how the browser of the agents stands on this computer, in one sentence with the buttons that go
//! with it (choose a browser, install Chrome, test it, use the one Cursio finds), whether a Browser tab comes up by itself (`browser_panel`), which
//! Chromium browsers there are for the browser that agents use, and a way to start its profile over.
//!
//! The browser of the agents is a Chromium of its own with a profile of its own (`browser.rs`), so what an agent signs in to
//! there is not in the browser the person uses. Resetting that profile is the way to sign out of everything at once, and
//! it is the one thing here that cannot be taken back: it takes two presses, it does not touch a browser that an agent has
//! been using a moment ago, and it only ever removes the folder called `profile` of the agents' browser.
//!
//! The list of browsers comes from `browser.rs` (`installed`, `standing`): the card keeps none of its own, so what it shows is
//! what the browser would run. The place of the profile is said here again, from what `browser.rs` gives, until it offers it.

use super::*;
use crate::browser;
pub(super) use crate::browser::Found;
use crate::config::BrowserPanel;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// An agent that opened a page this long ago, or less, is still using the browser: it is not stopped under it.
const IN_USE: Duration = Duration::from_secs(60);

/// How long a reset waits for the browser to let go of its files once it was told to stop.
const STOP_WITHIN: Duration = Duration::from_secs(5);

/// Where the profile of the agents' browser is kept: the one `browser.rs` gives the browser that has no name of its own.
fn profile_dir() -> PathBuf {
    config::data_dir().join("browser").join(browser::DEFAULT_PROFILE).join("profile")
}

/// Takes the profile away. It is not there already: no harm (`false`). Only a folder called `profile` is taken, and a link with
/// that name is taken away as a link, not followed to what it points at.
fn clear_profile(dir: &Path) -> Result<bool, String> {
    if dir.file_name().and_then(|name| name.to_str()) != Some("profile") {
        return Err(tr_f!("{} is not a profile folder of the browser, and is not touched", dir.display()));
    }
    let meta = match std::fs::symlink_metadata(dir) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(tr_f!("the profile could not be looked at: {}", crate::io_words::why(&error))),
    };
    let gone = if meta.is_dir() { std::fs::remove_dir_all(dir) } else { std::fs::remove_file(dir) };
    gone.map(|()| true).map_err(|error| tr_f!("the profile could not be removed: {}", crate::io_words::why(&error)))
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
            return Err(tr!("An agent is using the browser. Try again when it is done").to_string());
        }
        First::Stop => {
            browser::command(&["stop".to_string()]);
            // The process takes a moment to let go of the folder; nothing is started while waiting.
            let until = std::time::Instant::now() + STOP_WITHIN;
            while browser::running(profile) && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(100));
            }
            if browser::running(profile) {
                return Err(tr!("The browser did not stop, so its profile was left as it is").to_string());
            }
        }
        First::Nothing => {}
    }
    match clear_profile(dir)? {
        true => Ok(tr!("The browser's profile was cleared").to_string()),
        false => Ok(tr!("The browser has no profile yet, so there was nothing to clear").to_string()),
    }
}


/// How long a test waits for the browser to start and answer: the longest a person is left looking at `Testing…`.
#[cfg(not(test))]
const TRY_WITHIN: Duration = Duration::from_secs(20);

/// What the row of chips says under its title.
pub(super) const FOUND_ABOUT: &str = tr_const!("Agents use the highlighted browser");

/// What finds the row of how the browser stands, besides its title and what it says.
pub(super) const BROWSER_WORDS: &str = "browser chrome chromium edge brave arc vivaldi path setup install choose test works missing not found windows agents web";

/// The room that the sentence of how the browser stands keeps for itself: "Google Chrome is used: /Applications/Google Chrome.app" is about 330 points, and with the two buttons beside it
/// in a narrow window it was cut. Where the line is too short for both, the buttons stand under the sentence (`words_room`), and a wide window keeps them beside it.
const STATUS_ROOM: f32 = 330.0;

/// A button of the status row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    /// Names a browser by hand, in the system's file picker.
    Choose,
    /// Takes the person to the page of Chrome, where none was found.
    Install,
    /// Starts the browser, asks it which one it is and puts it away again.
    Test,
    /// Takes the choice out of the file, so that Cursio finds a browser again by itself.
    UseFound,
}

impl Button {
    fn id(self) -> &'static str {
        match self {
            Button::Choose => "settings-browser-choose",
            Button::Install => "settings-browser-install",
            Button::Test => "settings-browser-test",
            Button::UseFound => "settings-browser-use-found",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Button::Choose => tr!("Choose a browser\u{2026}"),
            Button::Install => tr!("Install Chrome"),
            Button::Test => tr!("Test"),
            Button::UseFound => tr!("Use the one Cursio finds"),
        }
    }
}

/// The buttons that a way of standing can use, the one that is always there first. None where the browser cannot run yet: the sentence says so,
/// and nothing can be chosen, installed or tried there. `chosen_in_the_file` is whether the choice is the config's own key, which is the only
/// one that can be taken out here: a browser that `CURSIO_BROWSER` names is the variable's.
fn buttons(standing: &browser::Standing, chosen_in_the_file: bool) -> Vec<Button> {
    let mut list = match standing {
        browser::Standing::NotOnThisSystemYet => return Vec::new(),
        browser::Standing::NotFound => vec![Button::Choose, Button::Install],
        browser::Standing::Ready { .. } | browser::Standing::Chosen { .. } => vec![Button::Choose, Button::Test],
        browser::Standing::ChosenMissing { .. } => vec![Button::Choose],
    };
    if chosen_in_the_file && matches!(standing, browser::Standing::Chosen { .. } | browser::Standing::ChosenMissing { .. }) {
        list.push(Button::UseFound);
    }
    list
}

/// What a test says when the browser answered: its name and its first number, as a person says them (`Chrome 131`).
fn works(product: &str) -> String {
    let product = product.trim();
    let (name, version) = product.split_once('/').unwrap_or((product, ""));
    let name = name.strip_prefix("Headless").unwrap_or(name).trim();
    let major = version.split('.').next().unwrap_or("").trim();
    match (name.is_empty(), major.is_empty()) {
        (true, _) => tr!("Works").to_string(),
        (false, true) => tr_f!("Works: {name}", name = name),
        (false, false) => tr_f!("Works: {name} {major}", name = name, major = major),
    }
}

/// What a test says when it did not: the first line of the reason, not a log.
fn did_not_work(why: &str) -> String {
    match controls::reason_line(why) {
        line if line.is_empty() => tr!("Did not work").to_string(),
        line => tr_f!("Did not work: {line}", line = line),
    }
}

/// Whether a test puts the browser away when it is done: it does, except one that was running already and that an agent used a moment ago
/// (the reset leaves it alone for the same reason).
fn ends_after_try(was_running: bool, opened: Option<SystemTime>, now: SystemTime) -> bool {
    !(was_running && in_use(opened, now))
}

/// The test: starts the browser, asks it which one it is, and puts it away again. It waits for a browser and for files: not for the thread
/// of a window.
#[cfg(not(test))]
fn try_browser() -> Result<String, String> {
    let profile = browser::DEFAULT_PROFILE;
    let (was_running, opened) = (browser::running(profile), browser::opened_at(profile));
    let answer = browser::start_within(profile, TRY_WITHIN).and_then(|()| browser::product(profile));
    if ends_after_try(was_running, opened, SystemTime::now()) {
        browser::command(&["stop".to_string()]);
    }
    answer.map(|product| works(&product)).map_err(|why| did_not_work(&why))
}

/// In a test no browser is started: the test says what the answer is (`set_test_try`), and what it did not say is a failure.
#[cfg(test)]
fn try_browser() -> Result<String, String> {
    TEST_TRIES.with(|tries| tries.set(tries.get() + 1));
    TEST_TRY.with(|slot| slot.borrow().clone()).unwrap_or_else(|| Err("a test of a window never starts a browser".to_string()))
}

/// How what a row says under its title is to be read: it sets its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Quiet,
    Warn,
    Good,
    Bad,
}

/// What the section keeps besides the config.
pub(super) struct Extras {
    /// The browsers that were found when the settings opened.
    found: Vec<Found>,
    /// How the browser of the agents stands (`browser::standing`): what the row says, which program is used, and which buttons it has.
    standing: browser::Standing,
    /// Reset was pressed once: a second press does it.
    sure: bool,
    /// A reset is going on.
    busy: bool,
    /// What the last reset said, and whether it went wrong.
    said: Option<(String, bool)>,
    /// A test of the browser is going on.
    trying: bool,
    /// What the last test said, and whether it went wrong. It goes when the browser stands another way: it was about the other one.
    tried: Option<(String, bool)>,
}

impl Extras {
    pub(super) fn new() -> Extras {
        let (found, standing) = on_this_computer();
        Extras { found, standing, sure: false, busy: false, said: None, trying: false, tried: None }
    }

    /// Looks at the computer again: a browser was chosen or taken out, or the settings are shown once more.
    pub(super) fn look_again(&mut self) {
        let (found, standing) = on_this_computer();
        if standing != self.standing {
            self.tried = None;
        }
        self.found = found;
        self.standing = standing;
    }
}

/// The browsers that are on this computer, and how the browser of the agents stands. A test says its own (`set_test_browsers`): which browsers a Mac
/// has is whose Mac it is (a runner has Chrome, Chrome for Testing and Edge, a developer's Mac what its owner installed), the chips
/// of the section are laid out by them, and a test of the page must not depend on that.
fn on_this_computer() -> (Vec<Found>, browser::Standing) {
    #[cfg(test)]
    if let Some(says) = TEST_BROWSERS.with(|slot| slot.borrow().clone()) {
        return says;
    }
    (browser::installed(), browser::standing())
}

#[cfg(test)]
thread_local! {
    static TEST_BROWSERS: std::cell::RefCell<Option<(Vec<Found>, browser::Standing)>> = const { std::cell::RefCell::new(None) };
    static TEST_TRY: std::cell::RefCell<Option<Result<String, String>>> = const { std::cell::RefCell::new(None) };
    static TEST_TRIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What `on_this_computer` says for the test that is running, instead of what the Mac says (none: ask the Mac): the browsers found
/// and how the browser stands.
#[cfg(test)]
pub(super) fn set_test_browsers(says: Option<(Vec<Found>, browser::Standing)>) {
    TEST_BROWSERS.with(|slot| *slot.borrow_mut() = says);
}

/// What a test of the browser answers in the test that is running (none: it answers that it started nothing), and how many were run.
#[cfg(test)]
pub(super) fn set_test_try(says: Option<Result<String, String>>) {
    TEST_TRY.with(|slot| *slot.borrow_mut() = says);
    TEST_TRIES.with(|tries| tries.set(0));
}

#[cfg(test)]
pub(super) fn test_tries() -> usize {
    TEST_TRIES.with(std::cell::Cell::get)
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
        self.browser.said = Some((tr!("Resetting the browser's profile").to_string(), false));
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

    /// The settings are shown again after something was written (a browser was chosen or taken out): the card looks at the computer again. `show` does it
    /// itself; a test that changed the computer under an open window asks for it.
    #[cfg(test)]
    pub(super) fn look_at_browser(&mut self, cx: &mut Context<Self>) {
        self.browser.look_again();
        cx.notify();
    }

    /// A button of the status row was pressed.
    fn browser_pressed(&mut self, which: Button, cx: &mut Context<Self>) {
        match which {
            Button::Choose => self.choose_browser(cx),
            Button::Install => crate::links::open(browser::CHROME_PAGE, cx),
            Button::Test => self.try_the_browser(cx),
            Button::UseFound => self.pick(Pick::BrowserPath(String::new()), cx),
        }
    }

    /// `Choose a browser…`: the system's file picker (a script answers it with `answer_paths`) for a program or, on a Mac, an app.
    fn choose_browser(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Choose").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.browser_chosen(&path, cx));
            }
        })
        .detach();
    }

    /// What the picker answered: it is written as the key `browser_path`, and the card looks again when the file is read back.
    pub(super) fn browser_chosen(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.pick(Pick::BrowserPath(path.to_string_lossy().to_string()), cx);
    }

    /// `Test`: the browser is started away from the window, and the row says what came of it.
    pub(super) fn try_the_browser(&mut self, cx: &mut Context<Self>) {
        if self.browser.trying {
            return;
        }
        self.browser.trying = true;
        self.browser.tried = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async { try_browser() }).await;
            let _ = this.update(cx, |this, cx| {
                this.browser.trying = false;
                this.browser.tried = Some(match answer {
                    Ok(text) => (text, false),
                    Err(text) => (text, true),
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// What the status row says: the sentence of how the browser stands, and after it what the last test said.
    pub(super) fn browser_status_line(&self) -> (String, Tone) {
        let browser = &self.browser;
        let sentence = browser.standing.sentence();
        match &browser.tried {
            Some((tried, wrong)) => (format!("{sentence} \u{b7} {tried}"), if *wrong { Tone::Bad } else { Tone::Good }),
            None if browser.trying => (tr_f!("{sentence} \u{b7} Testing\u{2026}", sentence = sentence), Tone::Quiet),
            None => (sentence, if browser.standing.needs_attention() { Tone::Warn } else { Tone::Quiet }),
        }
    }

    /// What the reset row says under its title.
    pub(super) fn browser_reset_line(&self) -> (String, Tone) {
        match (&self.browser.said, self.browser.sure) {
            (Some((said, wrong)), _) => (said.clone(), if *wrong { Tone::Bad } else { Tone::Good }),
            (None, true) => (tr!("Press again to sign the agents' browser out of everything").to_string(), Tone::Bad),
            (None, false) => (tr!("Signs the agents\u{2019} browser out of everything").to_string(), Tone::Quiet),
        }
    }

    /// The browsers of the row of chips, the one that agents use lit. A browser that is named and is not among the ones that were found is shown
    /// too. Where the browser cannot run yet no browser is offered: there are none to choose between.
    pub(super) fn browser_chips(&self) -> Vec<(String, bool)> {
        let browser = &self.browser;
        if matches!(browser.standing, browser::Standing::NotOnThisSystemYet) {
            return Vec::new();
        }
        let used = browser.standing.program();
        let mut chips: Vec<(String, bool)> = browser.found.iter().map(|one| (one.name.clone(), used.as_ref() == Some(&one.path))).collect();
        if let Some(used) = &used
            && !browser.found.iter().any(|one| &one.path == used)
        {
            let name = used.file_name().map_or_else(|| used.display().to_string(), |name| name.to_string_lossy().to_string());
            chips.insert(0, (name, true));
        }
        chips
    }

    /// Whether the row `Browsers found` is drawn: only where there are at least two chips. One chip is the browser the row `Browser` above it already names in its
    /// sentence ("Google Chrome is used: ..."), so the row said it twice; with two or more it is the one place that shows what else there is. The page and its search ask this
    /// one place, so that they never differ (the way `menu_bar_click_applies` does it for the row `Menu bar click`).
    pub(super) fn browsers_are_listed(&self) -> bool {
        self.browser_chips().len() >= 2
    }

    fn browser_colour(&self, tone: Tone) -> Hsla {
        match tone {
            Tone::Quiet => self.theme.text_dim,
            Tone::Warn => self.theme.warn,
            Tone::Good => self.theme.ok,
            Tone::Bad => self.theme.danger,
        }
    }

    /// How the browser stands, as one row: the sentence, and the buttons that way of standing can use.
    pub(super) fn browser_status_item(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let (text, tone) = self.browser_status_line();
        let trying = self.browser.trying;
        let buttons = buttons(&self.browser.standing, self.config.browser_path.is_some()).into_iter().map(|which| {
            let going = which == Button::Test && trying;
            named(
                widgets::button(which.id(), if going { tr!("Testing\u{2026}") } else { which.label() }, widgets::Kind::Secondary, theme)
                    .disabled(going)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.browser_pressed(which, cx))),
                move || which.id().to_string(),
            )
        });
        let control = div().flex().flex_wrap().justify_end().gap(px(controls::SM)).children(buttons);
        calm::calmed(words_room(drawn(self.row_told(tr!("Browser"), Some((SharedString::from(text), self.browser_colour(tone))), BROWSER_WORDS, control)), STATUS_ROOM))
    }

    /// The browser's rows, in two lists that the Browser tab lays out one after the other: how the browser stands, with the buttons that state can use, and when the panel opens, and then what a
    /// person seldom changes (what the address field searches with, how far a page is zoomed, what browsers there are, and the reset).
    pub(super) fn browser_items(&self, cx: &mut Context<Self>) -> (Vec<Item>, Vec<Item>) {
        let theme = self.theme;
        let browser = &self.browser;
        let panel = self.segments(
            "settings-browser-panel",
            &[(tr!("Auto"), BrowserPanel::Auto), (tr!("Manual"), BrowserPanel::Manual)],
            self.config.browser_panel,
            Pick::BrowserPanel,
            cx,
        );

        let chips = self.browser_chips();
        // Left-aligned, and wrapped evenly in the line of the row: five names are three and two, and none runs out of the window.
        let widths: Vec<f32> = chips.iter().map(|(name, _)| controls::choice_shape::chip_width(cx, name)).collect();
        let found = controls::choice_shape::flow_balanced(&widths, self.row_room()).children(chips.iter().map(|(name, chosen)| {
            let id = probe::slug(name, || "browser".to_string());
            let id = format!("settings-browser-found-{id}");
            named(widgets::chip(SharedString::from(id.clone()), SharedString::from(name.clone()), *chosen, theme), move || id)
        }));

        let (reset_text, reset_tone) = self.browser_reset_line();
        // Reset signs the agents' browser out of everything: it asks first, and is filled only in its second press.
        let reset = named(
            controls::destructive_button("settings-browser-reset", if browser.sure { tr!("Sure? Reset it") } else { tr!("Reset") }, browser.sure, theme)
                .disabled(browser.busy)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.reset_browser(cx))),
            || "settings-browser-reset".to_string(),
        );

        // The head of the page's second tab is the tab's own name, so no word stands over the rows.
        let page = vec![
            Item::About(tr!("Agents use a profile of their own.")),
            self.browser_status_item(cx),
            calm::calmed(self.row(
                tr!("Open browser panel"),
                tr!("Auto makes a Browser tab when an agent opens a page"),
                "browser panel auto manual open show agent page web chromium",
                panel,
            )),
        ];
        // What the address field searches with, when what is typed is no address (`browser_search_row.rs`), and how far a page is zoomed when it opens (`browser_zoom_row.rs`).
        let mut more = vec![calm::calmed(self.browser_search_row(cx)), calm::calmed(self.browser_zoom_row(cx))];
        if self.browsers_are_listed() {
            more.push(calm::calmed(self.row_told(
                tr!("Browsers found"),
                Some((SharedString::from(tr!(FOUND_ABOUT)), theme.text_dim)),
                "browser browsers found chrome chromium brave edge arc vivaldi detected installed",
                found,
            )));
        }
        more.push(calm::calmed(self.row_told(
            tr!("Browser profile"),
            Some((SharedString::from(reset_text), self.browser_colour(reset_tone))),
            "browser reset profile cookies logins sign out clear forget cache stop",
            reset,
        )));
        (page, more)
    }

    /// The section, for tests: the panel, the browsers, the reset, and how the browser stands with the buttons of it.
    pub(super) fn describe_browser(&self) -> String {
        let browser = &self.browser;
        let names: Vec<&str> = browser.found.iter().map(|one| one.name.as_str()).collect();
        let labels: Vec<&str> = buttons(&browser.standing, self.config.browser_path.is_some()).into_iter().map(Button::label).collect();
        format!(
            "  browser: panel {} | found {} | used {} | reset {}{} | standing {} | says {:?} | buttons {} | test {}\n",
            self.config.browser_panel.word(),
            if names.is_empty() { "none".to_string() } else { names.join(", ") },
            browser.standing.program().map_or("none".to_string(), |path| path.display().to_string()),
            if browser.busy {
                "going on"
            } else if browser.sure {
                "asked once"
            } else {
                "ready"
            },
            browser.said.as_ref().map_or(String::new(), |(text, wrong)| format!(" | said {text:?}{}", if *wrong { " (wrong)" } else { "" })),
            browser.standing.word(),
            self.browser_status_line().0,
            if labels.is_empty() { "none".to_string() } else { labels.join(", ") },
            if browser.trying { "going on" } else { "idle" },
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

    #[test]
    fn the_buttons_of_a_state_are_the_ones_that_help_and_none_where_nothing_can_be_done() {
        let at = |name: &str| PathBuf::from(format!("/x/{name}"));
        let ready = browser::Standing::Ready { name: "Chrome".to_string(), path: at("chrome") };
        assert_eq!(buttons(&ready, false), [Button::Choose, Button::Test]);
        assert_eq!(buttons(&browser::Standing::NotFound, false), [Button::Choose, Button::Install]);
        assert!(buttons(&browser::Standing::NotOnThisSystemYet, true).is_empty(), "a sentence and nothing to press: nothing can be chosen, installed or tried there");
        let chosen = browser::Standing::Chosen { path: at("brave") };
        assert_eq!(buttons(&chosen, false), [Button::Choose, Button::Test], "a browser that the variable names has no key to take out");
        assert_eq!(buttons(&chosen, true), [Button::Choose, Button::Test, Button::UseFound]);
        let missing = browser::Standing::ChosenMissing { path: at("gone") };
        assert_eq!(buttons(&missing, true), [Button::Choose, Button::UseFound]);
        assert_eq!(buttons(&missing, false), [Button::Choose]);
    }

    #[test]
    fn a_test_that_worked_says_the_name_and_the_first_number_of_the_browser() {
        assert_eq!(works("Chrome/131.0.6778.204"), "Works: Chrome 131");
        assert_eq!(works("HeadlessChrome/120.0.1"), "Works: Chrome 120");
        assert_eq!(works("Chrome"), "Works: Chrome");
        assert_eq!(works("  "), "Works");
    }

    #[test]
    fn a_test_that_did_not_work_says_why_in_one_plain_line() {
        assert_eq!(did_not_work("the browser did not start in 20 seconds"), "Did not work: the browser did not start in 20 seconds");
        assert_eq!(did_not_work("\n\n  first\nsecond"), "Did not work: first", "the first line with words, not a log");
        assert_eq!(did_not_work("  "), "Did not work");
    }

    #[test]
    fn a_test_puts_away_the_browser_it_started_and_leaves_one_that_an_agent_is_using() {
        let now = SystemTime::now();
        let ago = |seconds: u64| Some(now - Duration::from_secs(seconds));
        assert!(ends_after_try(false, None, now), "it was started for the test: it ends with it");
        assert!(ends_after_try(false, ago(1), now), "a page opened a moment ago in a browser that was not running is no one's use of it");
        assert!(!ends_after_try(true, ago(5), now), "an agent used it a moment ago: it is left as it is");
        assert!(!ends_after_try(true, ago(60), now), "the minute is still in use, as it is for the reset");
        assert!(ends_after_try(true, ago(61), now));
        assert!(ends_after_try(true, None, now), "it runs and no agent opened a page in it");
    }
}
