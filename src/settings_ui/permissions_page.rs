//! The page `macOS permissions` (b2608): ONE place that says, for each thing Cursio asks macOS for, whether Cursio has it, what works because of it, and a button that
//! opens the pane of System Settings where it is switched on. Before it the asks were spread over three pages: `Also the screen` of the Tools page asked for the screen
//! and the mouse, the Dictation page for the microphone, and the key that points at the screen met the same Screen Recording by surprise.
//!
//! The page asks nothing by itself. A button asks (macOS shows its own question the first time) and opens the pane; what the person allowed there is read again when the
//! window comes back to the front, as the Tools page reads it.
//!
//! A Windows build has no such page: it is not in the list (`Page::listed`), for Windows asks a program for none of the four, and four rows that said so would be four
//! lines of nothing.
//!
//! macOS is never asked in a test. The page talks to the system through `System`, and a test puts `Fake` in its place.

use super::permissions_capture::capture_searchable;
use super::*;
use crate::screen::{MICROPHONE_PANE, NOTIFICATIONS_PANE, Need, SPEECH_PANE};
use crate::speech;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What Cursio asks macOS for, in the order the page lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Permission {
    ScreenRecording,
    Accessibility,
    Microphone,
    Notifications,
}

impl Permission {
    pub(super) const ALL: [Permission; 4] = [Permission::ScreenRecording, Permission::Accessibility, Permission::Microphone, Permission::Notifications];

    /// The word that names its row to a script (`permission-screen-recording-open`).
    pub(super) const fn word(self) -> &'static str {
        match self {
            Permission::ScreenRecording => "screen-recording",
            Permission::Accessibility => "accessibility",
            Permission::Microphone => "microphone",
            Permission::Notifications => "notifications",
        }
    }

    /// The title of its row: the name that System Settings gives the pane.
    pub(super) fn title(self) -> &'static str {
        match self {
            Permission::ScreenRecording => tr!("Screen Recording"),
            Permission::Accessibility => tr!("Accessibility"),
            Permission::Microphone => tr!("Microphone"),
            Permission::Notifications => tr!("Notifications"),
        }
    }

    /// What works because of it, in a sentence a person has the words for.
    pub(super) fn works(self) -> &'static str {
        match self {
            Permission::ScreenRecording => tr!("The screen tools and Point at the screen can see other apps"),
            Permission::Accessibility => tr!("The screen tools can click and type in other apps"),
            Permission::Microphone => tr!("Dictation hears you; it needs Speech Recognition as well"),
            Permission::Notifications => tr!("Banners when an agent needs you or has finished"),
        }
    }

    /// The words that find its row in a search, which it does not say itself.
    pub(super) const fn search_words(self) -> &'static str {
        match self {
            Permission::ScreenRecording => "permission permissions macos privacy security screen recording record capture picture screenshot point at the screen tools allow",
            Permission::Accessibility => "permission permissions macos privacy security accessibility mouse keyboard click type control screen tools read text window capture allow",
            Permission::Microphone => "permission permissions macos privacy security microphone mic speech recognition dictation voice listen allow",
            Permission::Notifications => "permission permissions macos privacy security notifications banners alerts sounds allow",
        }
    }

    /// The probe name of the icon to drag, for the two whose lists take an app that is dragged into them (`permissions_drag`).
    pub(super) const fn drag_id(self) -> &'static str {
        match self {
            Permission::ScreenRecording => "permission-screen-recording-drag",
            Permission::Accessibility => "permission-accessibility-drag",
            Permission::Microphone => "permission-microphone-drag",
            Permission::Notifications => "permission-notifications-drag",
        }
    }

    /// The probe name of the button of its row.
    const fn button_id(self) -> &'static str {
        match self {
            Permission::ScreenRecording => "permission-screen-recording",
            Permission::Accessibility => "permission-accessibility",
            Permission::Microphone => "permission-microphone",
            Permission::Notifications => "permission-notifications",
        }
    }
}

/// How macOS stands towards Cursio about one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    Allowed,
    /// Switched off, or refused when it was asked (macOS does not say which of the two for the screen and the mouse).
    NotAllowed,
    /// macOS has not been asked yet: it asks the first time something needs it, or when the button does.
    NotAsked,
    /// What the system would not say (a run outside an app bundle, or an answer that has not come yet).
    Unknown,
}

impl Standing {
    /// The word of the status beside the button.
    pub(super) fn shown(self) -> &'static str {
        match self {
            Standing::Allowed => tr!("Allowed"),
            Standing::NotAllowed => tr!("Not allowed"),
            Standing::NotAsked => tr!("Not asked yet"),
            Standing::Unknown => tr!("Unknown"),
        }
    }

    /// The same, as a script reads it from the page's line of the dump: one word with no blank in it, as the dump's other words are, never translated.
    pub(super) const fn word(self) -> &'static str {
        match self {
            Standing::Allowed => "allowed",
            Standing::NotAllowed => "not-allowed",
            Standing::NotAsked => "not-asked",
            Standing::Unknown => "not-known",
        }
    }
}

/// The button of a row, where a button helps, and none where it does not: a thing that is allowed has nothing to open, and the banners that were never asked are asked by the first banner,
/// so there is nothing in the pane yet. Where macOS has the thing not allowed (or the screen and the mouse not asked yet), the press asks it and opens the pane of System Settings, and the
/// button is the one that asks to be pressed; where the system would not say, the button only opens the pane, to look, and is quiet. The microphone that was never asked has the system's own
/// question, `Allow...`.
pub(super) fn button_of(which: Permission, standing: Standing) -> Option<(&'static str, Kind)> {
    let pane = tr!("Open System Settings");
    match (which, standing) {
        (_, Standing::Allowed) | (Permission::Notifications, Standing::NotAsked) => None,
        (Permission::Microphone, Standing::NotAsked) => Some((tr!("Allow\u{2026}"), Kind::Secondary)),
        (_, Standing::Unknown) => Some((pane, Kind::Quiet)),
        _ => Some((pane, Kind::Secondary)),
    }
}

/// What the system says of banners (`UNAuthorizationStatus`: 0 not asked, 1 refused, 2 allowed, 3 provisional, 4 ephemeral), or nothing yet.
pub(super) fn banners_standing(status: Option<isize>) -> Standing {
    match status {
        Some(0) => Standing::NotAsked,
        Some(1) => Standing::NotAllowed,
        Some(2..=4) => Standing::Allowed,
        _ => Standing::Unknown,
    }
}

/// What the page asks the Mac. The real one reads the system; a test puts `Fake` in its place, so that nothing is asked of macOS and no picture is taken.
pub(super) trait System {
    /// Whether macOS has let Cursio see the screen and work the mouse and the keyboard.
    fn screen(&self) -> crate::screen::Access;
    /// The microphone and speech recognition: what Dictation says of its leave.
    fn microphone(&self) -> speech::Access;
    /// What the system said of banners (see `banners_standing`), when it has said.
    fn banners(&mut self) -> Option<isize>;
    /// Has macOS ask for one thing (its own question, the first time).
    fn ask(&mut self, need: Need);
    /// Opens an address: a pane of System Settings.
    fn open(&mut self, address: &str, cx: &gpui_kit::App);
    /// Whether an answer that is not there yet will be there in a moment, so that the page looks again.
    fn answers_later(&self) -> bool {
        false
    }
    /// The app that this program is part of, as the folder that the list of an app in System Settings takes: none for a program that does not run from an app (`permissions_drag::bundle_of`).
    fn bundle(&self) -> Option<PathBuf> {
        None
    }
    /// Starts the system's drag of that app out of the window, from the press that is being handled; whether it began.
    fn drag_out(&mut self, _bundle: &Path, _window: &Window) -> bool {
        false
    }
}

/// The Mac itself.
pub(super) struct Mac;

impl System for Mac {
    fn screen(&self) -> crate::screen::Access {
        crate::screen::access()
    }
    fn microphone(&self) -> speech::Access {
        speech::access()
    }
    fn banners(&mut self) -> Option<isize> {
        #[cfg(target_os = "macos")]
        {
            // The answer that is there is the one of the last time: the system is asked again for the next look.
            let said = crate::macos::banner_status();
            crate::macos::ask_banner_status();
            said
        }
        #[cfg(not(target_os = "macos"))]
        None
    }
    fn ask(&mut self, need: Need) {
        crate::screen::ask_for(need);
    }
    fn open(&mut self, address: &str, cx: &gpui_kit::App) {
        // A test and a run that a script drives (`offscreen`, as `screen::ask_for` has it) never open System Settings: the test that wants to know what would be opened puts `Fake`
        // in the place of the Mac.
        if !cfg!(test) && !cfg!(feature = "offscreen") {
            crate::links::open(address, cx);
        }
    }
    fn answers_later(&self) -> bool {
        cfg!(all(target_os = "macos", not(feature = "offscreen")))
    }
    fn bundle(&self) -> Option<PathBuf> {
        // Asked once: the app a program runs from does not change while it runs.
        static BUNDLE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
        BUNDLE.get_or_init(|| std::env::current_exe().ok().and_then(|exe| super::permissions_drag::bundle_of(&exe))).clone()
    }
    fn drag_out(&mut self, bundle: &Path, window: &Window) -> bool {
        // As `open` does, a test and a run that a script drives never start the system's drag.
        !cfg!(test) && !cfg!(feature = "offscreen") && super::permissions_drag::start(bundle, window)
    }
}

/// What the system said at the last look, all of it, so that a frame draws what was read and not what the system says in the middle of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Standings {
    pub(super) screen: crate::screen::Access,
    pub(super) microphone: speech::Access,
    pub(super) banners: Option<isize>,
}

impl Standings {
    /// Before the page has looked: nothing is allowed and nothing is known, and the page is never drawn so.
    pub(super) fn unread() -> Standings {
        Standings { screen: crate::screen::Access::default(), microphone: speech::Access::Undecided, banners: None }
    }

    pub(super) fn read(system: &mut dyn System) -> Standings {
        Standings { screen: system.screen(), microphone: system.microphone(), banners: system.banners() }
    }

    pub(super) fn of(&self, which: Permission) -> Standing {
        let yes_no = |yes: bool| if yes { Standing::Allowed } else { Standing::NotAllowed };
        match which {
            Permission::ScreenRecording => yes_no(self.screen.recording),
            Permission::Accessibility => yes_no(self.screen.accessibility),
            Permission::Microphone => match &self.microphone {
                speech::Access::Ready => Standing::Allowed,
                speech::Access::Undecided => Standing::NotAsked,
                speech::Access::Refused(_) => Standing::NotAllowed,
            },
            Permission::Notifications => banners_standing(self.banners),
        }
    }

    /// The pane that the button of the microphone opens: the one of Speech Recognition when that is what is refused, and the microphone's otherwise.
    pub(super) fn microphone_pane(&self) -> &'static str {
        match &self.microphone {
            speech::Access::Refused(why) if why.starts_with("Speech") => SPEECH_PANE,
            _ => MICROPHONE_PANE,
        }
    }

    /// The pane that the button of a permission opens.
    pub(super) fn pane(&self, which: Permission) -> &'static str {
        match which {
            Permission::ScreenRecording => Need::Recording.pane_address(),
            Permission::Accessibility => Need::Accessibility.pane_address(),
            Permission::Microphone => self.microphone_pane(),
            Permission::Notifications => NOTIFICATIONS_PANE,
        }
    }

    /// The line of the page in the dump that scripts read: each permission by its word (not the translated title) and how macOS stands.
    pub(super) fn line(&self) -> String {
        let said: Vec<String> = Permission::ALL.iter().map(|which| format!("{} {}", which.word(), self.of(*which).word())).collect();
        format!("  permissions: {}\n", said.join("; "))
    }
}

impl SettingsView {
    /// The four rows, one for each thing that Cursio asks macOS for, in one card, and under them the setup of the capture of the window in front (`permissions_capture`).
    pub(super) fn permissions_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let rows = Permission::ALL.iter().map(|which| self.permission_row(*which, cx)).collect();
        let mut items = self.calm_group(calm::Group::untitled(), rows);
        items.extend(self.capture_items(cx));
        items
    }

    /// One row: the name macOS gives it, what works because of it in one line, and at the right how macOS stands and, where it helps, the button of the row.
    fn permission_row(&self, which: Permission, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let control = self.standing_and_button(which, which.button_id(), cx);
        // The icon of Cursio to drag into the list of System Settings stands left of the word that says how macOS stands, for the two whose lists take an app (`permissions_drag`), and the line says what it is for.
        let drag = self.drag_icon(which, cx);
        let works = match &drag {
            Some(_) => format!("{} \u{b7} {}", which.works(), super::permissions_drag::drag_hint()),
            None => which.works().to_string(),
        };
        let control = match drag {
            Some(icon) => div().flex_none().flex().items_center().gap(px(controls::MD)).child(icon).child(control),
            None => control,
        };
        // A microphone that macOS refused says why, as the Dictation page does.
        let detail = match (&self.permissions.microphone, which) {
            (speech::Access::Refused(why), Permission::Microphone) => Some((why.clone(), theme.danger)),
            _ => Some((works, theme.text_dim)),
        };
        self.calm_told(which.title(), detail, which.search_words(), control)
    }

    /// How macOS stands for one thing, in a word, and the button that goes with it where one helps. `id` names the two for a script (`ID-standing`, `ID-open`) and is the button's own:
    /// the row of the permission and the step of the capture that needs it are two places for the one answer, and a press on either does the same.
    pub(super) fn standing_and_button(&self, which: Permission, id: &'static str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let standing = self.permissions.of(which);
        let tone = match standing {
            Standing::Allowed => theme.ok,
            Standing::NotAllowed => theme.warn,
            Standing::NotAsked | Standing::Unknown => theme.text_dim,
        };
        let status = named(div().flex_none().text_size(px(12.0)).text_color(tone).child(standing.shown()), move || format!("{id}-standing"));
        let button = button_of(which, standing).map(|(label, kind)| {
            named(
                widgets::button(id, label, kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.permission_pressed(which, cx))),
                move || format!("{id}-open"),
            )
        });
        div().flex_none().flex().items_center().gap(px(controls::MD)).child(status).children(button)
    }

    /// What a press on the button of a row does: asks macOS for what the button is for (the first time macOS shows its own question) and opens the pane of System
    /// Settings where it is switched on. The microphone that was never asked is the system's own question, which the window asks (`SettingsEvent::AllowVoice`, as the
    /// Dictation page's button does) and no pane is opened, for there is nothing in the pane to switch yet.
    pub(super) fn permission_pressed(&mut self, which: Permission, cx: &mut Context<Self>) {
        let standing = self.permissions.of(which);
        let pane = self.permissions.pane(which);
        match which {
            Permission::ScreenRecording | Permission::Accessibility => {
                let need = if which == Permission::ScreenRecording { Need::Recording } else { Need::Accessibility };
                if standing != Standing::Allowed {
                    self.permissions_system.ask(need);
                }
                self.permissions_system.open(pane, cx);
            }
            Permission::Microphone if standing == Standing::NotAsked => cx.emit(SettingsEvent::AllowVoice),
            Permission::Microphone | Permission::Notifications => self.permissions_system.open(pane, cx),
        }
        self.read_permissions(cx);
    }

    /// What macOS has let Cursio do is read again: when the page opens, when the window comes back to the front (the person was in System Settings, switching it on),
    /// after a press, and when the system has answered about banners. Only this page looks, and only while it is the page: what is not drawn is not looked into.
    pub(super) fn read_permissions(&mut self, cx: &mut Context<Self>) {
        // The page `Notifications` tells when macOS has refused banners (`banners_refused_row`) and looks at nothing else of the Mac.
        if self.page == Page::Notifications {
            self.read_banners(cx);
            return;
        }
        if self.page != Page::Permissions {
            return;
        }
        self.read_permissions_once(cx);
        // The system answers about banners a moment after it is asked: the page looks again when it has had time to.
        if self.permissions.banners.is_none() && self.permissions_system.answers_later() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let _ = this.update(cx, |this, cx| this.read_permissions_once(cx));
            })
            .detach();
        }
    }

    fn read_permissions_once(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Permissions {
            return;
        }
        let now = Standings::read(&mut *self.permissions_system);
        if now != self.permissions {
            self.permissions = now;
            cx.notify();
        }
    }

    /// What macOS says of banners, read again for the page `Notifications` and for nothing else: as the page of the permissions looks, and again a moment later where the system answers late.
    fn read_banners(&mut self, cx: &mut Context<Self>) {
        self.read_banners_once(cx);
        if self.permissions.banners.is_none() && self.permissions_system.answers_later() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let _ = this.update(cx, |this, cx| this.read_banners_once(cx));
            })
            .detach();
        }
    }

    fn read_banners_once(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Notifications {
            return;
        }
        let now = self.permissions_system.banners();
        if now != self.permissions.banners {
            self.permissions.banners = now;
            cx.notify();
        }
    }

    /// Whether macOS has refused banners: what it says when it was asked and the person said no, or switched them off in System Settings. Not while they are allowed, never asked or not known.
    fn banners_are_refused(&self) -> bool {
        self.permissions.of(Permission::Notifications) == Standing::NotAllowed
    }

    /// The line of the page `Notifications` that says macOS has refused banners, and has the button to the pane where they are switched on: the row of the page of the permissions (`permission_row`), with
    /// the same name, the same words and the same button, and none while banners are not refused. The switch of banners says yes either way; this is where a person learns why nothing is shown.
    pub(super) fn banners_refused_row(&self, cx: &mut Context<Self>) -> Option<Item> {
        self.banners_are_refused().then(|| self.permission_row(Permission::Notifications, cx))
    }

    /// The row of the table of the search that goes with that line, where the line stands.
    pub(super) fn banners_refused_searchable(&self) -> Option<(&'static str, String, &'static str, Option<&'static str>)> {
        let which = Permission::Notifications;
        self.banners_are_refused().then(|| (which.title(), which.works().to_string(), which.search_words(), None))
    }

    /// What a search looks through on this page: the four rows, and the three of the capture of the window in front.
    pub(super) fn permissions_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        if mac_only::windows_here() {
            return Vec::new();
        }
        let mut rows: Vec<_> = Permission::ALL.iter().map(|which| (which.title(), which.works().to_string(), which.search_words(), None)).collect();
        rows.extend(capture_searchable(self.config.capture.enabled));
        rows
    }

    /// The lines of the dump that scripts read, only while the page is open: how macOS stands, and how the capture of the window in front stands.
    pub(super) fn permissions_describe(&self) -> String {
        if self.page != Page::Permissions {
            return String::new();
        }
        format!("{}{}", self.permissions.line(), self.capture_line())
    }
}

#[cfg(test)]
use std::cell::RefCell;

/// What a test puts in the place of the Mac: what it says, and what was asked of it. The test keeps a handle (`Rc`) to read the record after the window has taken
/// the other end.
#[cfg(test)]
pub(super) struct Fake {
    pub(super) screen: crate::screen::Access,
    pub(super) microphone: speech::Access,
    pub(super) banners: Option<isize>,
    pub(super) asked: Vec<Need>,
    pub(super) opened: Vec<String>,
    /// How many times the page looked: a page that is not open looks at nothing.
    pub(super) looked: std::cell::Cell<usize>,
    /// The app that the program says it is part of (none, as a test binary is), and the apps whose drag was asked for.
    pub(super) bundle: Option<PathBuf>,
    pub(super) dragged: Vec<PathBuf>,
}

#[cfg(test)]
impl Fake {
    pub(super) fn saying(screen: crate::screen::Access, microphone: speech::Access, banners: Option<isize>) -> Rc<RefCell<Fake>> {
        Rc::new(RefCell::new(Fake {
            screen,
            microphone,
            banners,
            asked: Vec::new(),
            opened: Vec::new(),
            looked: std::cell::Cell::new(0),
            bundle: None,
            dragged: Vec::new(),
        }))
    }
}

#[cfg(test)]
impl System for Rc<RefCell<Fake>> {
    fn screen(&self) -> crate::screen::Access {
        let fake = self.borrow();
        fake.looked.set(fake.looked.get() + 1);
        fake.screen
    }
    fn microphone(&self) -> speech::Access {
        self.borrow().microphone.clone()
    }
    fn banners(&mut self) -> Option<isize> {
        self.borrow().banners
    }
    fn ask(&mut self, need: Need) {
        self.borrow_mut().asked.push(need);
    }
    fn open(&mut self, address: &str, _: &gpui_kit::App) {
        self.borrow_mut().opened.push(address.to_string());
    }
    fn bundle(&self) -> Option<PathBuf> {
        self.borrow().bundle.clone()
    }
    fn drag_out(&mut self, bundle: &Path, _: &Window) -> bool {
        self.borrow_mut().dragged.push(bundle.to_path_buf());
        true
    }
}
