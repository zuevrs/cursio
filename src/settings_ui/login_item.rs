//! The "Open at login" row of the General page in Settings (it was a row of Appearance until build242).
//!
//! macOS keeps login-item registration in `SMAppService.mainApp`, which the person can also change in System Settings -> General -> Login
//! Items. This row reads and updates that system state directly (never `config.toml`) and stays behind a seam so tests and offscreen or
//! scripted runs never register a login item on the machine they run on.
//!
//! Windows keeps it in one value of the person's own `Run` key (`run.rs`, `build300_win_long_tail_window_place`, item 3), written only when the person presses the
//! switch of this row, or takes it away when the person removes this install (`switch_off`, and then only a value that starts the launcher of this install); the seam keeps
//! the tests and the offscreen and scripted runs off it there too.

use super::*;
#[cfg(not(test))]
use std::sync::Mutex;

mod change;
pub(in crate::settings_ui) use change::Change;
#[cfg(any(windows, test))]
mod run;

/// Search keywords for finding the "Open at login" row on the General page.
const LOGIN_ITEM_WORDS: &str =
    "login item launch startup start boot open automatically macos system settings";

/// The same for a PC, which has no System Settings and starts what the person's own `Run` key lists when the person signs in.
const LOGIN_ITEM_WORDS_PC: &str = "login item launch startup start boot open automatically sign in windows startup apps";

/// The words that find the row, in those of the system that the page is drawn for.
pub(super) fn login_item_words() -> &'static str {
    if mac_only::windows_here() { LOGIN_ITEM_WORDS_PC } else { LOGIN_ITEM_WORDS }
}

/// The state of Cursio's login item as reported by `SMAppService.mainApp` (or by the fake seam in tests and offscreen runs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginItemStatus {
    /// `SMAppServiceStatusNotRegistered` (`0`): off, pressable.
    NotRegistered,
    /// `SMAppServiceStatusEnabled` (`1`): on, pressable.
    Enabled,
    /// `SMAppServiceStatusRequiresApproval` (`2`): waiting for approval in System Settings -> Login Items.
    RequiresApproval,
    /// `SMAppServiceStatusNotFound` (`3`): Cursio is not running from an app bundle where macOS accepts a login item.
    NotFound,
    /// A call to `register` or `unregister` was refused by macOS.
    Failed,
}

impl LoginItemStatus {
    /// Maps the raw `SMAppServiceStatus` integer (`NSInteger`) to [`LoginItemStatus`].
    #[cfg(any(not(windows), test))]
    pub fn from_raw(raw: isize) -> Self {
        match raw {
            0 => Self::NotRegistered,
            1 => Self::Enabled,
            2 => Self::RequiresApproval,
            _ => Self::NotFound,
        }
    }
}

/// What the "Open at login" row shows for a given [`LoginItemStatus`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoginItemRow {
    pub title: &'static str,
    pub detail: &'static str,
    pub checked: bool,
    pub enabled: bool,
    pub show_open_settings: bool,
    pub describe: &'static str,
}

/// Plain mapping from [`LoginItemStatus`] to what the Settings row shows.
pub fn login_item_row(status: LoginItemStatus) -> LoginItemRow {
    match status {
        LoginItemStatus::NotRegistered => LoginItemRow {
            title: tr!("Open at login"),
            detail: "",
            checked: false,
            enabled: true,
            show_open_settings: false,
            describe: "off",
        },
        LoginItemStatus::Enabled => LoginItemRow {
            title: tr!("Open at login"),
            detail: "",
            checked: true,
            enabled: true,
            show_open_settings: false,
            describe: "on",
        },
        LoginItemStatus::RequiresApproval => LoginItemRow {
            title: tr!("Open at login"),
            detail: tr!("Needs your approval in System Settings \u{2192} Login Items"),
            checked: false,
            enabled: true,
            show_open_settings: true,
            describe: "requires approval",
        },
        LoginItemStatus::NotFound => LoginItemRow {
            title: tr!("Open at login"),
            detail: tr!("Available when Cursio is in Applications"),
            checked: false,
            enabled: false,
            show_open_settings: false,
            describe: "unavailable",
        },
        LoginItemStatus::Failed => LoginItemRow {
            title: tr!("Open at login"),
            detail: tr!("Move Cursio to Applications to open it at login"),
            checked: false,
            enabled: false,
            show_open_settings: false,
            describe: "unavailable",
        },
    }
}

/// What the row shows for `status` on a PC, in the words of a PC: there is no System Settings to approve in and no Applications folder, and a Cursio that is not installed
/// (it runs from the folder of a build) has no launcher for the registry to name. A value that Settings turned off (Apps, Startup) is the PC's `RequiresApproval`: the switch
/// stands off and works, and pressed on it turns the value on again, so there is no button that opens another place. A refusal of the registry leaves the switch to be pressed again.
fn pc_row(status: LoginItemStatus) -> LoginItemRow {
    const STARTS: &str = tr_const!("Starts Cursio when you sign in to Windows");
    let row = |detail, checked, enabled, describe| LoginItemRow { title: tr!("Open at login"), detail, checked, enabled, show_open_settings: false, describe };
    match status {
        LoginItemStatus::NotRegistered => row(tr!(STARTS), false, true, "off"),
        LoginItemStatus::Enabled => row(tr!(STARTS), true, true, "on"),
        LoginItemStatus::RequiresApproval => row(tr!("Turned off in Windows Settings, under Apps \u{2192} Startup. Press the switch to turn it on again"), false, true, "requires approval"),
        LoginItemStatus::NotFound => row(tr!("Available when Cursio is installed with its setup"), false, false, "unavailable"),
        LoginItemStatus::Failed => row(tr!("Windows did not let Cursio change what starts when you sign in"), false, true, "failed"),
    }
}

/// What the row shows for `status` on the system that is `windows` or is not, so that one test says both.
pub fn login_item_row_as(windows: bool, status: LoginItemStatus) -> LoginItemRow {
    if windows { pc_row(status) } else { login_item_row(status) }
}

/// Seam for querying and changing the login item without calling `SMAppService` in tests or scripted runs.
#[derive(Clone, Copy)]
pub struct LoginItemSeam {
    pub status: fn() -> LoginItemStatus,
    pub set_enabled: fn(bool) -> Result<LoginItemStatus, String>,
    pub open_settings: fn(),
}

/// In-memory fake behaviour for tests and offscreen / scripted runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FakeLoginItem {
    /// Normal switch that toggles between `NotRegistered` (`false`) and `Enabled` (`true`).
    Normal(bool),
    /// Reports `RequiresApproval`, and opening login items increments the fake counter.
    RequiresApproval,
    /// Reports `NotFound` (unbundled binary or outside `/Applications`).
    NotFound,
    /// Starts `NotRegistered`, and attempting to flip it fails and moves to `Failed`.
    FailOnChange,
    /// Already in `Failed` after an earlier failed registration attempt.
    Failed,
}

struct FakeState {
    initialized: bool,
    mode: FakeLoginItem,
    opened_settings: usize,
}

#[cfg(not(test))]
static FAKE_STATE: Mutex<FakeState> = Mutex::new(FakeState {
    initialized: false,
    mode: FakeLoginItem::Normal(false),
    opened_settings: 0,
});

// The tests of the crate are threads of one process, and a test that sets a mode of the login item would show it to the window tests
// that draw the General page beside it (the mode of one is the row of another): each thread has a state of its own, as the scale does.
#[cfg(test)]
thread_local! {
    static FAKE_STATE: std::cell::RefCell<FakeState> =
        const { std::cell::RefCell::new(FakeState { initialized: false, mode: FakeLoginItem::Normal(false), opened_settings: 0 }) };
}

fn with_state<R>(f: impl FnOnce(&mut FakeState) -> R) -> R {
    #[cfg(not(test))]
    {
        f(&mut FAKE_STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
    #[cfg(test)]
    {
        FAKE_STATE.with(|state| f(&mut state.borrow_mut()))
    }
}

fn parse_env_fake() -> FakeLoginItem {
    match std::env::var("CURSIO_FAKE_LOGIN_ITEM").ok().as_deref() {
        Some("enabled" | "on") => FakeLoginItem::Normal(true),
        Some("requires_approval") => FakeLoginItem::RequiresApproval,
        Some("not_found") => FakeLoginItem::NotFound,
        Some("fail") => FakeLoginItem::FailOnChange,
        Some("failed") => FakeLoginItem::Failed,
        _ => FakeLoginItem::Normal(false),
    }
}

fn with_fake<R>(f: impl FnOnce(&mut FakeState) -> R) -> R {
    with_state(|state| {
        if !state.initialized {
            state.initialized = true;
            state.mode = parse_env_fake();
        }
        f(state)
    })
}

#[cfg(test)]
pub fn set_fake_login_item(mode: FakeLoginItem) {
    with_state(|state| {
        state.initialized = true;
        state.mode = mode;
        state.opened_settings = 0;
    });
}

#[cfg(test)]
pub fn fake_opened_settings_count() -> usize {
    with_fake(|state| state.opened_settings)
}

fn fake_status() -> LoginItemStatus {
    with_fake(|state| match state.mode {
        FakeLoginItem::Normal(false) | FakeLoginItem::FailOnChange => LoginItemStatus::NotRegistered,
        FakeLoginItem::Normal(true) => LoginItemStatus::Enabled,
        FakeLoginItem::RequiresApproval => LoginItemStatus::RequiresApproval,
        FakeLoginItem::NotFound => LoginItemStatus::NotFound,
        FakeLoginItem::Failed => LoginItemStatus::Failed,
    })
}

fn fake_set_enabled(enable: bool) -> Result<LoginItemStatus, String> {
    with_fake(|state| match state.mode {
        FakeLoginItem::Normal(_) => {
            state.mode = FakeLoginItem::Normal(enable);
            Ok(if enable { LoginItemStatus::Enabled } else { LoginItemStatus::NotRegistered })
        }
        FakeLoginItem::RequiresApproval => {
            if enable {
                Ok(LoginItemStatus::RequiresApproval)
            } else {
                state.mode = FakeLoginItem::Normal(false);
                Ok(LoginItemStatus::NotRegistered)
            }
        }
        FakeLoginItem::NotFound => Ok(LoginItemStatus::NotFound),
        FakeLoginItem::FailOnChange | FakeLoginItem::Failed => {
            state.mode = FakeLoginItem::Failed;
            Err(tr!("Move Cursio to Applications to open it at login").to_string())
        }
    })
}

fn fake_open_settings() {
    with_fake(|state| {
        state.opened_settings += 1;
    });
}

/// The launcher of the install that this program runs from, which the value of the `Run` key names: none for a program that runs from the folder of a build (`win_install::beside`).
#[cfg(windows)]
fn launcher() -> Option<std::path::PathBuf> {
    crate::win_install::beside::this_install().map(|install| install.stub())
}

fn system_status() -> LoginItemStatus {
    #[cfg(target_os = "macos")]
    {
        LoginItemStatus::from_raw(crate::macos::login_item_status_raw())
    }
    #[cfg(windows)]
    {
        run::status(&run::Registry::persons_own(), launcher().as_deref())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        LoginItemStatus::NotFound
    }
}

fn system_set_enabled(enable: bool) -> Result<LoginItemStatus, String> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::set_login_item_enabled(enable).map(LoginItemStatus::from_raw)
    }
    // The one place that the real registry is written from, and it is reached only by the switch of the row (`SettingsView::change_login_item`): never by a start, by a read of the status or
    // by a test (`active_seam` gives those the fake).
    #[cfg(windows)]
    {
        run::set_enabled(&mut run::Registry::persons_own(), launcher().as_deref(), enable)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = enable;
        Err(tr!("Available when Cursio is in Applications").to_string())
    }
}

fn system_open_settings() {
    #[cfg(target_os = "macos")]
    crate::macos::open_login_items_settings();
}

/// Whether the seam is the fake one: a test, an offscreen or scripted run, or a person who asked for it.
fn fake_seam_in_use() -> bool {
    cfg!(test)
        || cfg!(feature = "offscreen")
        || std::env::var_os("CURSIO_SCRIPT").is_some()
        || std::env::var_os("CURSIO_FAKE_LOGIN_ITEM").is_some()
}

fn active_seam() -> LoginItemSeam {
    if fake_seam_in_use() {
        LoginItemSeam {
            status: fake_status,
            set_enabled: fake_set_enabled,
            open_settings: fake_open_settings,
        }
    } else {
        LoginItemSeam {
            status: system_status,
            set_enabled: system_set_enabled,
            open_settings: system_open_settings,
        }
    }
}

pub(super) fn current_status() -> LoginItemStatus {
    (active_seam().status)()
}

/// How the login item stands, for a window that is opened or a page that is entered: the system is asked on a thread of its own and waited for a moment (`stuck_disk`), because the answer comes
/// from a service of the system (`SMAppService`, the person's `Run` key) and one that is slow to say must not hold the window. `kept` is what stood before; it stays when the system did not say,
/// and the system is asked again at the next look. A fake (a test, an offscreen or scripted run) answers at once on this thread, as the state that a test sets is this thread's own.
pub(super) fn status_within(kept: LoginItemStatus) -> LoginItemStatus {
    let seam = active_seam();
    if fake_seam_in_use() {
        return (seam.status)();
    }
    status_by(&crate::stuck_disk::place_of("login-item", std::path::Path::new("/")), seam.status, kept)
}

/// `status_within` for the system, with the place of the question and the question given, so that a test can hold it.
fn status_by(place: &std::path::Path, ask: impl FnOnce() -> LoginItemStatus + std::marker::Send + 'static, kept: LoginItemStatus) -> LoginItemStatus {
    crate::stuck_disk::within(place, crate::stuck_disk::PATIENCE_ASKED, ask).unwrap_or(kept)
}

/// Whose the login item is, as a Remove of this install asks it (`cursio uninstall` and the sheet of Settings, About).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Whose {
    /// This install's, or no one's: it stands as the status says (off, or on, or waiting for the person's approval), and a Remove of this install may switch it off.
    This(LoginItemStatus),
    /// There is a value, and it starts something else than the launcher of this install: the launcher of another install of the person's, or an entry that this one cannot read as its own. A Remove of this
    /// install leaves it as it is (`run::switch_off_if_ours`). Only on a PC do the installs of a person share one value under one name, and only there is this said.
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    Another,
}

/// How the login item stands, for `cursio uninstall`: what the row of Settings reads, through the same seam (so a test or an offscreen run reads the fake). On a PC it also says whose the value is.
pub(crate) fn status_now() -> Whose {
    if fake_seam_in_use() { Whose::This(current_status()) } else { system_whose() }
}

/// Switches the login item off for `cursio uninstall` and says how it stands afterwards; an error is the words of the refusal. The switch of the row turns off whatever the row shows on; this one does
/// not take what is not this install's (`Whose::Another`), and the value is read again at the moment of taking, not trusted from the look that the sheet made.
pub(crate) fn switch_off() -> Result<Whose, String> {
    if fake_seam_in_use() { (active_seam().set_enabled)(false).map(Whose::This) } else { system_switch_off() }
}

fn system_whose() -> Whose {
    #[cfg(windows)]
    {
        run::whose(&run::Registry::persons_own(), launcher().as_deref())
    }
    #[cfg(not(windows))]
    {
        Whose::This(system_status())
    }
}

fn system_switch_off() -> Result<Whose, String> {
    #[cfg(windows)]
    {
        run::switch_off_if_ours(&mut run::Registry::persons_own(), launcher().as_deref())
    }
    #[cfg(not(windows))]
    {
        system_set_enabled(false).map(Whose::This)
    }
}

pub(super) fn apply_login_item(enable: bool, seam: LoginItemSeam) -> LoginItemStatus {
    match (seam.set_enabled)(enable) {
        Ok(status) => status,
        Err(_) => LoginItemStatus::Failed,
    }
}

impl SettingsView {
    /// The row as it is drawn: what the status says, with the switch where the press put it while the system has not answered (`change::shown`).
    pub(super) fn login_item_row(&self) -> LoginItemRow {
        change::shown(self.login_item_change.pending(), login_item_row_as(mac_only::windows_here(), self.login_item))
    }

    /// The line under the title: the system's reason when it refused the last change, else what the status says.
    pub(super) fn login_item_detail(&self) -> String {
        self.login_item_said.clone().unwrap_or_else(|| self.login_item_row().detail.to_string())
    }

    /// The switch was pressed. The system is asked on a thread of its own, so that a service that is slow to answer holds no frame: the switch stands where the press put it, a press while the
    /// system has not answered is not heard, and the answer (or the reason of a refusal) is what the row shows when it comes. A fake (a test, an offscreen or scripted run) answers at once, on this
    /// thread, as the state that a test sets is this thread's own.
    pub(super) fn change_login_item(&mut self, enable: bool, cx: &mut Context<Self>) {
        if !self.login_item_row().enabled || self.login_item_change.pending().is_some() {
            return;
        }
        self.login_item_said = None;
        let seam = active_seam();
        if fake_seam_in_use() {
            self.login_item = apply_login_item(enable, seam);
            cx.notify();
            return;
        }
        let Some(answer) = self.login_item_change.ask(enable, move |wanted| (seam.set_enabled)(wanted)) else { return };
        self.login_item_slow = Some(crate::controls::SlowWatch::begin(cx));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |this, cx| {
                this.login_item_change.answered();
                this.login_item_slow = None;
                (this.login_item, this.login_item_said) = change::settled(answer);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn open_login_item_settings(&mut self, cx: &mut Context<Self>) {
        (active_seam().open_settings)();
        cx.notify();
    }

    pub(super) fn login_item_item(&self, cx: &mut Context<Self>) -> Item {
        let row = self.login_item_row();
        // A system that has not answered for long says so, as every read that stands still does (`controls::SlowWatch`).
        let slow = self.login_item_change.pending().is_some() && self.login_item_slow.as_ref().is_some_and(|watch| watch.is_slow());
        let detail = match &self.login_item_said {
            _ if slow => Some((SharedString::from(tr!(controls::TAKING_LONGER)), self.theme.text_dim)),
            Some(why) => Some((SharedString::from(why.clone()), self.theme.danger)),
            None => (!row.detail.is_empty()).then(|| (SharedString::from(row.detail), self.theme.text_dim)),
        };
        if !row.enabled {
            let disabled_switch = named(
                controls::hit_box("login-item", SWITCH)
                    .child(Switch::new("login-item-switch").checked(false).disabled(true)),
                || "login-item".to_string(),
            );
            return drawn(self.row_told(row.title, detail, login_item_words(), disabled_switch));
        }
        let switch = self.switched(
            "login-item".into(),
            "login-item".to_string(),
            row.checked,
            |this: &mut Self, now: bool, cx: &mut Context<Self>| this.change_login_item(now, cx),
            cx,
        );
        if row.show_open_settings {
            let open_button = named(
                widgets::button("login-item-settings", tr!("Open login items"), Kind::Secondary, self.theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_login_item_settings(cx))),
                || "login-item-settings".to_string(),
            );
            let control = div().flex().items_center().gap(px(controls::MD)).child(open_button).child(switch);
            drawn(self.row_told(row.title, detail, login_item_words(), control))
        } else {
            drawn(self.row_told(row.title, detail, login_item_words(), switch))
        }
    }

    pub(super) fn login_item_describe(&self) -> String {
        format!("  login item: {}\n", self.login_item_row().describe)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_login_item_status_maps_to_its_row_state_and_words() {
        struct Case {
            raw: Option<isize>,
            status: LoginItemStatus,
            expected: LoginItemRow,
        }

        let cases = [
            Case {
                raw: Some(0),
                status: LoginItemStatus::NotRegistered,
                expected: LoginItemRow {
                    title: "Open at login",
                    detail: "",
                    checked: false,
                    enabled: true,
                    show_open_settings: false,
                    describe: "off",
                },
            },
            Case {
                raw: Some(1),
                status: LoginItemStatus::Enabled,
                expected: LoginItemRow {
                    title: "Open at login",
                    detail: "",
                    checked: true,
                    enabled: true,
                    show_open_settings: false,
                    describe: "on",
                },
            },
            Case {
                raw: Some(2),
                status: LoginItemStatus::RequiresApproval,
                expected: LoginItemRow {
                    title: "Open at login",
                    detail: "Needs your approval in System Settings \u{2192} Login Items",
                    checked: false,
                    enabled: true,
                    show_open_settings: true,
                    describe: "requires approval",
                },
            },
            Case {
                raw: Some(3),
                status: LoginItemStatus::NotFound,
                expected: LoginItemRow {
                    title: "Open at login",
                    detail: "Available when Cursio is in Applications",
                    checked: false,
                    enabled: false,
                    show_open_settings: false,
                    describe: "unavailable",
                },
            },
            Case {
                raw: None,
                status: LoginItemStatus::Failed,
                expected: LoginItemRow {
                    title: "Open at login",
                    detail: "Move Cursio to Applications to open it at login",
                    checked: false,
                    enabled: false,
                    show_open_settings: false,
                    describe: "unavailable",
                },
            },
        ];

        for case in cases {
            if let Some(raw) = case.raw {
                assert_eq!(LoginItemStatus::from_raw(raw), case.status);
            }
            let got = login_item_row(case.status);
            assert_eq!(got, case.expected);
            assert!(!got.detail.starts_with("Could not") && !got.detail.starts_with("Couldn't"));
        }
    }

    #[test]
    fn login_item_seam_toggles_fake_state_and_maps_registration_failure_without_touching_the_os() {
        set_fake_login_item(FakeLoginItem::Normal(false));
        let seam = active_seam();
        assert_eq!((seam.status)(), LoginItemStatus::NotRegistered);
        assert_eq!(apply_login_item(true, seam), LoginItemStatus::Enabled);
        assert_eq!((seam.status)(), LoginItemStatus::Enabled);
        assert_eq!(apply_login_item(false, seam), LoginItemStatus::NotRegistered);
        assert_eq!((seam.status)(), LoginItemStatus::NotRegistered);

        set_fake_login_item(FakeLoginItem::FailOnChange);
        assert_eq!((seam.status)(), LoginItemStatus::NotRegistered);
        assert_eq!(apply_login_item(true, seam), LoginItemStatus::Failed);
        assert!(!login_item_row((seam.status)()).enabled);

        set_fake_login_item(FakeLoginItem::RequiresApproval);
        assert_eq!(fake_opened_settings_count(), 0);
        (seam.open_settings)();
        assert_eq!(fake_opened_settings_count(), 1);

        // Leave the fake in its default state for other tests.
        set_fake_login_item(FakeLoginItem::Normal(false));
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use super::*;
    use crate::settings_ui::window_tests::{click, drawn, listen, said, settings_window, Drawn};
    use gpui_kit::{px, AnyWindowHandle, Entity, TestAppContext};

    fn scroll_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
        let first = drawn(cx, handle);
        let (body, at) = (first.at("settings-body"), first.at(name));
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y - 150.0).max(0.0))));
                cx.notify();
            });
        })
        .expect("window is open");
        drawn(cx, handle)
    }

    #[gpui_kit::test]
    fn login_item_row_on_general_page_reflects_system_status_and_never_writes_config(cx: &mut TestAppContext) {
        set_fake_login_item(FakeLoginItem::Normal(false));
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
        let (picked, _sub) = listen(cx, &view);

        let boxes = scroll_to(cx, handle, &view, "login-item");
        assert!(boxes.has("login-item"));
        assert!(!boxes.has("login-item-settings"));
        assert!(said(cx, &view).contains("login item: off\n"));

        // Clicking `login-item` turns it on through the seam and emits no config `Pick`.
        click(cx, handle, "login-item");
        drawn(cx, handle);
        assert!(said(cx, &view).contains("login item: on\n"));
        assert!(picked.borrow().is_empty(), "Open Cursio at login must never write to config.toml");

        // When macOS requires approval in Login Items, the row shows the button that opens System Settings -> Login Items.
        set_fake_login_item(FakeLoginItem::RequiresApproval);
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx)))
            .expect("window is open");
        let boxes = scroll_to(cx, handle, &view, "login-item");
        assert!(boxes.has("login-item"));
        assert!(boxes.has("login-item-settings"));
        assert!(said(cx, &view).contains("login item: requires approval\n"));
        click(cx, handle, "login-item-settings");
        assert_eq!(fake_opened_settings_count(), 1);

        // When Cursio is not in Applications (`NotFound`), the switch is off and clicking it does nothing.
        set_fake_login_item(FakeLoginItem::NotFound);
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx)))
            .expect("window is open");
        let boxes = scroll_to(cx, handle, &view, "login-item");
        assert!(boxes.has("login-item"));
        assert!(!boxes.has("login-item-settings"));
        assert!(said(cx, &view).contains("login item: unavailable\n"));
        click(cx, handle, "login-item");
        drawn(cx, handle);
        assert!(said(cx, &view).contains("login item: unavailable\n"));
        assert!(picked.borrow().is_empty());

        set_fake_login_item(FakeLoginItem::Normal(false));
    }
}

#[cfg(test)]
mod stuck_tests;
#[cfg(test)]
mod change_tests;
