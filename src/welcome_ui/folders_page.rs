//! The second page of the first run: where the first Thread starts. When the agents' own history names folders that are still there, the card that Continue was pressed on shows "Pick a
//! folder to start in" (`welcome::folders`: up to six folders, newest first, one ticked, and one row that opens the system's dialog) and Skip and Start in its foot. On a clean machine, with
//! no history, the page has no rows, says so, and its Start is the system's dialog for a folder. Continue's own work is done as it always was; what it says, in one quiet line at the foot of
//! the first tab, is said when this page ends.
//!
//! Start opens the ticked folder, or the one that the dialog gave, as the Thread of the agent that was chosen (`WelcomeEvent::Started`, which the window answers with
//! `Workspace::start_first_thread`; with nobody chosen, as Open Folder does it). Skip ends the card with the chosen agent's Thread in the place where a new Thread opens
//! (`WelcomeEvent::FirstThread`), and with nobody chosen as Continue ends it without the page. Esc ends the card and starts nothing. A folder that is gone when it is asked for is said on the
//! page and taken off it, and the page, the agent and the other folders stay; a dialog that is cancelled changes nothing.
//!
//! The history is read in the background once a first run's card is open (`WelcomeView::look_for_folders`). A Continue that comes before the read has ended waits for it, `READ_WAITS` at the
//! most, with the ring beside it. A card that is not the first run's (the palette's, or the one that comes back from a sign-in) never reads and never has the page.

use super::*;
use crate::welcome::folders::{self, Folder, Pick};
use gpui_kit::Role;
use std::path::{Path, PathBuf};
use crate::design::{Form, Shaped};

/// How long a Continue that came before the read of the history had ended waits for it: a read that is slow is a disk that is slow, and the page comes with what there is (the folders that
/// come later are put in it).
const READ_WAITS: Duration = Duration::from_millis(1500);

/// Which page of the card is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    /// The agents: today's card.
    Agents,
    /// The folders. `note_failed` is what Continue found out about the note at the start of a session, which the end of the card still
    /// has to say (`WelcomeView::finish`).
    Folders { note_failed: bool },
}

/// What the page of folders holds.
pub(super) struct Folders {
    /// Whether the read of the history was started: it is started once, by the card of the first run.
    asked: bool,
    /// Whether the read has ended, with folders or without: a card that is the first run's has the page from then on.
    read_ended: bool,
    /// The folders that the read found, and which of them is ticked. None until it has ended, and when it found none.
    pick: Option<Pick>,
    /// The stops of the Tab key: one for each folder, and the last for "Choose another folder...".
    stops: Vec<FocusHandle>,
    pub(super) page: Page,
    /// The keyboard goes to the ticked folder in the next frame that is drawn: a card is given the window only when it is drawn.
    take_keyboard: bool,
    /// Continue was pressed before the read had ended: what it found out about the note, kept for the page that comes when the read ends or has been waited for (`READ_WAITS`).
    waiting: Option<bool>,
    /// What the page says of the folder that was asked for and is not there (or cannot be read), until another one is asked for.
    refused: Option<String>,
    _reading: Option<Task<()>>,
    _waiting: Option<Task<()>>,
    choosing: Option<Task<()>>,
}

impl Folders {
    pub(super) fn new() -> Folders {
        Folders {
            asked: false,
            read_ended: false,
            pick: None,
            stops: Vec::new(),
            page: Page::Agents,
            take_keyboard: false,
            waiting: None,
            refused: None,
            _reading: None,
            _waiting: None,
            choosing: None,
        }
    }

    /// Whether the card is the first run's: it was told to look for the folders of this page, which no other card is.
    pub(super) fn asked(&self) -> bool {
        self.asked
    }

    /// Whether the card is on this page.
    pub(super) fn on_page(&self) -> bool {
        matches!(self.page, Page::Folders { .. })
    }

    /// A card that was told to look and whose read has not ended, for a test.
    #[cfg(all(test, feature = "offscreen"))]
    #[cfg(unix)]
    pub(super) fn mark_asked_for_test(&mut self) {
        self.asked = true;
    }

    /// The page comes, when the card is the first run's and it is not there yet: with the folders that the read found, or with none, where it says so and offers the system's dialog. Whether it came.
    fn show(&mut self, note_failed: bool) -> bool {
        if !self.asked || self.on_page() {
            return false;
        }
        self.page = Page::Folders { note_failed };
        self.take_keyboard = true;
        true
    }

    /// How many folders the page offers: none on a clean machine.
    fn offered(&self) -> usize {
        self.pick.as_ref().map_or(0, |pick| pick.rows().len())
    }

    /// What Continue found out about the note at the start of a session, as the page was reached.
    fn note_failed(&self) -> bool {
        matches!(self.page, Page::Folders { note_failed: true })
    }

    /// The stop of the folder `ix`, or of the last row when `ix` is the number of folders.
    fn stop(&self, ix: usize) -> Option<&FocusHandle> {
        self.stops.get(ix)
    }

    /// The folder that has the keyboard, if one does: the tick goes where the keyboard is when it is brought there by Tab.
    fn follow_keyboard(&mut self, window: &Window) {
        let Some(pick) = self.pick.as_mut() else { return };
        let held = (0..pick.rows().len()).find(|&ix| self.stops.get(ix).is_some_and(|stop| stop.is_focused(window)));
        if let Some(ix) = held {
            pick.tick(ix);
        }
    }

    /// Which stop has the keyboard: the place of a folder, the number of folders for the last row, none when a button or the card has it.
    #[cfg(all(test, feature = "offscreen"))]
    #[cfg(unix)]
    pub(super) fn keyboard_at(&self, window: &Window) -> Option<usize> {
        self.stops.iter().position(|stop| stop.is_focused(window))
    }

    /// Whether the card itself or one of the folders has the keyboard: not a button, which is pressed by its own key.
    fn card_or_folder_has_keyboard(&self, card: &FocusHandle, window: &Window) -> bool {
        let folders = self.pick.as_ref().map_or(0, |pick| pick.rows().len());
        card.is_focused(window) || (0..folders).any(|ix| self.stops.get(ix).is_some_and(|stop| stop.is_focused(window)))
    }
}

/// What a test gives as the agents' history, where a real run gives none: a test that gives none reads none, for what is looked at in a
/// test is never this Mac's.
#[cfg(test)]
fn stand_in() -> Option<Vec<Folder>> {
    Some(FOLDER_STAND_INS.with(|stand_ins| stand_ins.borrow().clone()).unwrap_or_default())
}

#[cfg(not(test))]
fn stand_in() -> Option<Vec<Folder>> {
    None
}

#[cfg(test)]
thread_local! {
    static FOLDER_STAND_INS: std::cell::RefCell<Option<Vec<Folder>>> = const { std::cell::RefCell::new(None) };
}

/// The folders that the next first-run cards of this test find in the history, until the thread's test ends.
#[cfg(all(test, feature = "offscreen"))]
#[cfg(unix)]
pub(crate) fn stand_in_folders(rows: Vec<Folder>) {
    FOLDER_STAND_INS.with(|stand_ins| *stand_ins.borrow_mut() = Some(rows));
}

impl WelcomeView {
    /// The card of the first run looks for the folders its second page offers: the history is read in the background, and the page
    /// comes only when it has rows. The window calls this for the card it opens by itself the first time, and for no other.
    pub fn look_for_folders(&mut self, cx: &mut Context<Self>) {
        if self.folders.asked {
            return;
        }
        self.folders.asked = true;
        // This is the first run's card, which asks which agent the first Thread is of (`choosing`).
        self.begin_first_run();
        if let Some(found) = stand_in() {
            self.folders_read(found, cx);
            return;
        }
        let read = cx.background_executor().spawn(async { folders::read_here() });
        self.folders._reading = Some(cx.spawn(async move |this, cx| {
            let found = read.await;
            let _ = this.update(cx, |this, cx| this.folders_read(found, cx));
        }));
    }

    /// The read has ended. Nothing is changed on the card that is showing: the page comes when Continue is pressed, or now when it was pressed before the read had ended.
    pub(super) fn folders_read(&mut self, found: Vec<Folder>, cx: &mut Context<Self>) {
        self.folders.read_ended = true;
        self.put_folders(Pick::new(found), cx);
        if let Some(note_failed) = self.folders.waiting.take() {
            self.folders._waiting = None;
            self.come_to_page(note_failed, cx);
        } else if self.folders.on_page() {
            // The wait for it ran out and the page is up with none: the folders that come now are put in it, ticked first.
            self.folders.take_keyboard = true;
        }
        cx.notify();
    }

    /// The folders of the page are these (none on a clean machine), each with its stop of the Tab key, and the last stop for the row that opens the dialog.
    fn put_folders(&mut self, pick: Option<Pick>, cx: &mut Context<Self>) {
        self.folders.stops = (0..=pick.as_ref().map_or(0, |pick| pick.rows().len())).map(|_| cx.focus_handle().tab_stop(true)).collect();
        self.folders.pick = pick;
    }

    /// Continue has done its work: the page of folders follows on a first run, with folders or without, and else the card ends. `note_failed` says that the note at the start of a session could
    /// not be turned on (see `finish`). A read of the history that has not ended is waited for, `READ_WAITS` at the most.
    pub(super) fn after_continue(&mut self, note_failed: bool, cx: &mut Context<Self>) {
        if !self.folders.asked {
            self.finish(note_failed, cx);
            return;
        }
        if !self.folders.read_ended {
            self.folders.waiting = Some(note_failed);
            self.folders._waiting = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(READ_WAITS).await;
                let _ = this.update(cx, |this, cx| this.read_waited_for(cx));
            }));
            cx.notify();
            return;
        }
        self.come_to_page(note_failed, cx);
    }

    /// The read has not ended in the time that Continue waits for it: the page comes with what there is.
    pub(super) fn read_waited_for(&mut self, cx: &mut Context<Self>) {
        if let Some(note_failed) = self.folders.waiting.take() {
            self.come_to_page(note_failed, cx);
        }
    }

    /// The page is shown. It starts at its top, and a press of Continue that is a double click or a key that repeats is not a Start.
    fn come_to_page(&mut self, note_failed: bool, cx: &mut Context<Self>) {
        if !self.folders.show(note_failed) {
            self.finish(note_failed, cx);
            return;
        }
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.settling.begin(Instant::now());
        cx.notify();
    }

    /// A click on a folder: it is ticked, and has the keyboard.
    fn tick_folder(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.folders.pick.as_mut() else { return };
        if ix >= pick.rows().len() {
            return;
        }
        pick.tick(ix);
        if let Some(stop) = self.folders.stop(ix) {
            window.focus(stop, cx);
        }
        cx.notify();
    }

    /// Up and Down move the tick, and the keyboard with it when a folder had it.
    fn move_tick(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.folders.pick.as_mut() else { return };
        let had_keyboard = (0..pick.rows().len()).any(|ix| self.folders.stops.get(ix).is_some_and(|stop| stop.is_focused(window)));
        if down {
            pick.down();
        } else {
            pick.up();
        }
        let ticked = pick.ticked();
        if had_keyboard && let Some(stop) = self.folders.stop(ticked) {
            window.focus(stop, cx);
        }
        cx.notify();
    }

    /// A key on the page of folders. Whether it was one of the page's.
    pub(super) fn folders_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if event.keystroke.modifiers.modified() {
            return false;
        }
        match event.keystroke.key.as_str() {
            "up" => self.move_tick(false, window, cx),
            "down" => self.move_tick(true, window, cx),
            // Return starts in the ticked folder while the card or a folder has the keyboard: a button that has it is pressed by it.
            // A held Return repeats: the repeats are nobody's second press, so only the first one starts.
            "enter" if self.folders.card_or_folder_has_keyboard(&self.focus, window) => {
                if !event.is_held {
                    self.start(1, cx);
                }
            }
            _ => return false,
        }
        true
    }

    /// Start (or Return): the ticked folder is where the first Thread of the chosen agent starts, and the card goes. On a clean machine, where no folder is offered, it is the system's dialog for
    /// one. `clicks` is the place of the click in its gesture (see `Settling`).
    fn start(&mut self, clicks: usize, cx: &mut Context<Self>) {
        if self.ended || !self.settling.takes(Instant::now(), clicks) {
            return;
        }
        match self.folders.pick.as_ref().map(|pick| pick.folder().path.clone()) {
            Some(folder) => self.start_in(folder, cx),
            None => self.choose_another(cx),
        }
    }

    /// The card ends with a folder to start in, if it is there still: what Continue did is said as it is when Continue ends the card, and the agent that is chosen goes with the folder (none when
    /// nobody is chosen). A folder that is not there any more, or cannot be read, is said on the page and, when it was one of the rows, taken off it: the page, the choice and the other folders stay.
    fn start_in(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        if let Some(said) = self.refused_folder(&folder) {
            self.folders.refused = Some(said);
            self.forget_row(&folder, cx);
            cx.notify();
            return;
        }
        self.folders.refused = None;
        let note_failed = self.folders.note_failed() | self.trouble.take().is_some();
        let (told, note) = self.result(note_failed);
        let agent = self.choice.agent();
        self.end(WelcomeEvent::Started { folder, agent, told, note }, cx);
    }

    /// What is wrong with a folder that is asked for, as a sentence that names it; none when it can be opened (the question that the window asks after the card has gone, asked while the person
    /// can still choose another).
    fn refused_folder(&self, folder: &Path) -> Option<String> {
        let trouble = crate::workspace::Workspace::folder_trouble_of(folder)?;
        Some(format!("{} {trouble}.", crate::projects::shown(folder, crate::procinfo::home().as_deref())))
    }

    /// The row of this folder is taken off the page, the tick going to the row that took its place, and the last row of all is what is left when none is: the page of a clean machine.
    fn forget_row(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some(mut pick) = self.folders.pick.take() else { return };
        match pick.rows().iter().position(|row| row.path == folder) {
            Some(ix) if pick.without(ix) => self.put_folders(Some(pick), cx),
            Some(_) => self.put_folders(None, cx),
            None => self.put_folders(Some(pick), cx),
        }
        self.folders.take_keyboard = true;
    }

    /// Skip: no folder is chosen. With an agent chosen its Thread is started in the place where a new Thread opens, and the first tab goes if nothing was done in it; with nobody chosen the card
    /// ends as Continue ends it without the page, and the first tab stays.
    pub(super) fn skip(&mut self, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        let note_failed = self.folders.note_failed() | self.trouble.take().is_some();
        let Some(agent) = self.choice.agent() else {
            self.finish(note_failed, cx);
            return;
        };
        let (told, note) = self.result(note_failed);
        self.end(WelcomeEvent::FirstThread { agent, told, note }, cx);
    }

    /// Esc on the page: the card ends as Continue ends it without the page, and nothing is started, whichever agent is chosen.
    pub(super) fn leave(&mut self, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        let note_failed = self.folders.note_failed() | self.trouble.take().is_some();
        self.finish(note_failed, cx);
    }

    /// "Choose another folder...": the system's dialog for a folder; the one that is chosen is started in as the ticked one is. A dialog that is cancelled, or answered with nothing, changes nothing:
    /// the page, the folders and the agent stay.
    fn choose_another(&mut self, cx: &mut Context<Self>) {
        if self.ended || self.folders.choosing.is_some() {
            return;
        }
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr!(folders::START).into()),
        });
        self.folders.choosing = Some(cx.spawn(async move |this, cx| {
            let chosen = match asked.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let _ = this.update(cx, |this, cx| {
                this.folders.choosing = None;
                if let Some(path) = chosen {
                    this.start_in(path, cx);
                }
            });
        }));
    }

    // ---- the page ------------------------------------------------------------

    /// What the page says, for tests and scripts.
    pub(super) fn describe_folders(&self) -> String {
        let none = self.folders.offered() == 0;
        let mut out = format!("welcome: open\n  page: folders\n  footer: [{}] [{}]\n", tr!(folders::SKIP), tr!(if none { folders::FIRST } else { folders::START }));
        out.push_str(&format!("  line: {}\n  said: {}\n", tr!(folders::TITLE), tr!(if none { folders::NONE } else { folders::LINE })));
        if let Some(agent) = self.choice.agent() {
            out.push_str(&format!("  first thread: {}\n", Self::first_thread_with(agent)));
        }
        if let Some(pick) = &self.folders.pick {
            for (ix, folder) in pick.rows().iter().enumerate() {
                let ticked = if ix == pick.ticked() { " [ticked]" } else { "" };
                out.push_str(&format!("  folder {}: {}{ticked}\n", ix + 1, folder.spoken()));
            }
        }
        if !none {
            out.push_str(&format!("  other: [{}]\n", tr!(folders::OTHER)));
        }
        if let Some(said) = &self.folders.refused {
            out.push_str(&format!("  refused: {said}\n"));
        }
        if let Some(problem) = &self.trouble {
            out.push_str(&format!("  trouble: {problem}\n"));
        }
        out
    }

    /// What the page says of the agent whose first Thread this is, so that the pair of the agent and the folder is on the screen where it is chosen.
    fn first_thread_with(agent: Agent) -> String {
        tr_f!("Your first Thread is with {name}.", name = agent.title())
    }

    /// One folder: the agent's mark, the folder's name over where it is, and when an agent last worked in it; the ticked one is lit and
    /// has a tick at its end. A name or a path that does not fit is cut at its end by the row, after a whole grapheme when it is very long.
    /// It is a stop of the Tab key that a script can name (`keyboard` says `welcome-folder-N`), as the other stops of the window are.
    fn folder_row(&self, ix: usize, folder: &Folder, ticked: bool, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let ring = ticked && window.last_input_was_keyboard() && self.folders.stop(ix).is_some_and(|stop| stop.is_focused(window));
        let mut row = div()
            .id(("welcome-folder", ix))
            .key_context(controls::stop_context(format!("welcome-folder-{ix}")))
            .flex_none()
            .w_full()
            .h(px(48.0))
            .px(px(10.0))
            .shaped(Form::Control)
            .flex()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .role(Role::ListBoxOption)
            .aria_label(SharedString::from(folder.spoken()))
            .aria_selected(ticked)
            .when(ticked, move |row| row.bg(design::selected(&theme, Tone::Floating)))
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Floating)))
            .when(ring, move |row| row.shadow(controls::focus_ring(&theme)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.tick_folder(ix, window, cx)));
        if let Some(stop) = self.folders.stop(ix) {
            row = row.track_focus(stop);
        }
        named(
            row.child(agent_tile(theme, folder.agent.name(), 24.0, None))
                .child(named(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().text_size(px(13.5)).text_color(theme.text).child(SharedString::from(cut(&folder.name, NAME_LONGEST))))
                        .child(div().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(cut(&folder.shown, PATH_LONGEST)))),
                    move || format!("welcome-folder-text-{ix}"),
                ))
                .child(named(
                    div().flex_none().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(folder.ago.clone())),
                    move || format!("welcome-folder-ago-{ix}"),
                ))
                .child(div().flex_none().size(px(16.0)).when(ticked, move |mark| {
                    mark.child(crate::workspace::glyph(assets::CHECK, controls::ICON, theme.text))
                })),
            move || format!("welcome-folder-{ix}"),
        )
        .into_any_element()
    }

    /// The last row: it opens the system's dialog, and is not a folder to tick.
    fn other_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let at = self.folders.pick.as_ref().map_or(0, |pick| pick.rows().len());
        let ring = window.last_input_was_keyboard() && self.folders.stop(at).is_some_and(|stop| stop.is_focused(window));
        let mut row = div()
            .id("welcome-folders-other")
            .key_context(controls::stop_context("welcome-folders-other"))
            .flex_none()
            .w_full()
            .h(px(40.0))
            .px(px(10.0))
            .shaped(Form::Control)
            .flex()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .text_size(px(13.5))
            .text_color(theme.text_dim)
            .role(Role::Button)
            .aria_label(SharedString::from(tr!(folders::OTHER)))
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Floating)))
            .when(ring, move |row| row.shadow(controls::focus_ring(&theme)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                    this.choose_another(cx);
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose_another(cx)));
        if let Some(stop) = self.folders.stop(at) {
            row = row.track_focus(stop);
        }
        named(
            row.child(
                div()
                    .flex_none()
                    .size(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::workspace::glyph(assets::FOLDER_OPEN, controls::ICON, theme.text_dim)),
            )
            .child(tr!(folders::OTHER)),
            || "welcome-folders-other".to_string(),
        )
        .into_any_element()
    }

    /// The body of the page: its title and its line, the folders, the last row, and what went wrong with a setting that could not be
    /// saved, if something did. The keyboard is taken to the ticked folder when the page has just come.
    pub(super) fn folders_parts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.folders.follow_keyboard(window);
        if std::mem::take(&mut self.folders.take_keyboard)
            && let Some(ticked) = self.folders.pick.as_ref().map(|pick| pick.ticked())
            && let Some(stop) = self.folders.stop(ticked).cloned()
        {
            window.focus(&stop, cx);
        }
        let none = self.folders.offered() == 0;
        let agent = self.choice.agent();
        let mut parts: Vec<AnyElement> = vec![
            self.line(tr!(folders::TITLE)).pt(px(4.0)).into_any_element(),
            self.said(tr!(if none { folders::NONE } else { folders::LINE })).pt(px(2.0)).pb(px(if agent.is_some() { 2.0 } else { 8.0 })).into_any_element(),
        ];
        if let Some(agent) = agent {
            parts.push(self.said(Self::first_thread_with(agent)).pb(px(8.0)).into_any_element());
        }
        // A clean machine has no folder to tick: the foot's own button is the system's dialog, and nothing is listed.
        if !none {
            let rows: Vec<(usize, Folder, bool)> = self.folders.pick.as_ref().map_or_else(Vec::new, |pick| {
                pick.rows().iter().enumerate().map(|(ix, folder)| (ix, folder.clone(), ix == pick.ticked())).collect()
            });
            let list = div()
                .id("welcome-folders")
                .flex_none()
                .w_full()
                .flex()
                .flex_col()
                .role(Role::ListBox)
                .aria_label(SharedString::from(tr!("Folders")))
                .children(rows.iter().map(|(ix, folder, ticked)| self.folder_row(*ix, folder, *ticked, window, cx)));
            parts.push(list.into_any_element());
            parts.push(self.other_row(window, cx));
        }
        if let Some(said) = self.folders.refused.clone() {
            parts.push(named(
                div().flex_none().pt(px(8.0)).text_size(px(12.5)).text_color(self.theme.danger).child(SharedString::from(said)),
                || "welcome-folders-refused".to_string(),
            ).into_any_element());
        }
        if let Some(problem) = self.trouble.clone() {
            parts.push(
                div().flex_none().pt(px(8.0)).text_size(px(12.5)).text_color(self.theme.danger).child(SharedString::from(problem)).into_any_element(),
            );
        }
        parts
    }

    /// The foot of the page: Skip at the left, Start at the right. No update line: it was said on the page before.
    pub(super) fn folders_foot(&self, short: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        // With nothing to tick, the primary button is the system's dialog for a folder (`start`).
        let start = if self.folders.offered() == 0 { folders::FIRST } else { folders::START };
        div()
            .min_h(px(if short { 44.0 } else { 56.0 }))
            .flex_none()
            .px(px(controls::XL))
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(named(
                widgets::button("welcome-folders-skip", tr!(folders::SKIP), Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.skip(cx))),
                || "welcome-folders-skip".to_string(),
            ))
            .child(div().flex_1())
            // The ring that turns beside it while the card waits for the read of the history, or for the dialog's answer: it is being done, and nothing is stuck.
            .when(self.folders.choosing.is_some(), |foot| foot.child(self.ring("welcome-folders-choosing")))
            .child(named(
                widgets::button("welcome-folders-start", tr!(start), Kind::Primary, theme)
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| this.start(event.click_count(), cx))),
                || "welcome-folders-start".to_string(),
            ))
    }
}

/// The most of a folder's name that a row holds (what is longer is cut at the end of a whole grapheme, and the row's own end finishes
/// the rest). Folders are named by people, and a name may be as long as the system lets it be.
const NAME_LONGEST: usize = 80;

/// The most of a path that a row holds: a longer one is cut at its end, as the row's own end cuts one that is only too wide for the
/// row, so its start stays, which says where the folder lives (the folder's own name is the line above).
const PATH_LONGEST: usize = 90;

/// A person's text cut after a whole grapheme, with an ellipsis, when it has more than `most` characters. The row's own end finishes
/// what is still too wide; this keeps a hostile name from being laid out in full.
fn cut(text: &str, most: usize) -> String {
    let kept = crate::graphemes::head(text, most);
    if kept.len() == text.len() {
        kept.to_string()
    } else {
        format!("{kept}\u{2026}")
    }
}

#[cfg(test)]
mod tests {
    use super::cut;
    use unicode_segmentation::UnicodeSegmentation;

    #[test]
    fn a_short_text_is_shown_whole() {
        assert_eq!(cut("alpha", 80), "alpha");
        assert_eq!(cut("", 80), "");
        assert_eq!(cut("abcde", 5), "abcde");
    }

    #[test]
    fn a_long_text_is_cut_at_its_end_and_says_so() {
        assert_eq!(cut("abcdef", 5), "abcde\u{2026}");
        let long = "x".repeat(500);
        let shown = cut(&long, 80);
        assert_eq!(shown.chars().count(), 81);
        assert!(shown.ends_with('\u{2026}'));
    }

    #[test]
    fn a_cut_never_goes_through_the_middle_of_a_grapheme() {
        // A family is seven characters in one picture, a flag is two, and an accent is a letter and a mark.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let flag = "\u{1F1EB}\u{1F1F7}";
        let accented = "e\u{301}";
        for text in [format!("ab{family}{family}"), format!("ab{flag}{flag}"), format!("ab{accented}{accented}")] {
            let boundaries: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain([text.len()]).collect();
            for most in 0..text.chars().count() {
                let shown = cut(&text, most);
                let kept = shown.trim_end_matches('\u{2026}');
                assert!(text.starts_with(kept), "{kept:?} is a start of {text:?}");
                assert!(kept.chars().count() <= most, "{kept:?} holds more than {most} characters");
                assert!(boundaries.contains(&kept.len()), "{kept:?} ends inside a grapheme of {text:?}");
            }
        }
    }
}
