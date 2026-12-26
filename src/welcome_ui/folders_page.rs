//! The second step of the first run: where the first Thread starts. When the agents' own history names folders that are still there, the card shows "Pick a folder to start in"
//! (`welcome::folders`: up to six folders, newest first, one ticked, and one row that opens the system's dialog) with Back, Skip and Continue in its foot. On a clean machine, with no
//! history, the step has no rows, says so, and its one button is the system's dialog for a folder. Nothing is written here: the step only says which folder, and Continue looks at it
//! once more before the review (the third step, `steps`) that says what will be done.
//!
//! The system's dialog gives a folder that is SELECTED (put at the top of the list and ticked), never started in: starting is the review's. A dialog that is cancelled changes nothing. A
//! folder that is gone, or is no folder, when it is asked for is said on the step and taken off it, and the agent and the other folders stay. A folder that the system keeps closed, or that
//! has not answered yet (a prompt of macOS that waits for the person), is said and STAYS, ticked, where the person put it: it is the folder they chose, and they will let it in and press
//! Continue again, not find it in the dialog again. Back keeps the folder; Skip and Esc end the card with nothing written, fetched or started.
//!
//! The history is read in the background once a first run's card is open (`WelcomeView::look_for_folders`). A Continue that comes before the read has ended waits for it, `READ_WAITS` at the
//! most. A card that is not the first run's (the palette's) never reads and never has the step.

use super::*;
use super::editors;
use crate::welcome::folders::{self, Folder, Pick};
use gpui_kit::Role;
use std::path::{Path, PathBuf};
use crate::design::{Form, Shaped};

/// How long a Continue that came before the read of the history had ended waits for it: a read that is slow is a disk that is slow, and the page comes with what there is (the folders that
/// come later are put in it).
const READ_WAITS: Duration = Duration::from_millis(1500);

/// Which step of the first run is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The agent: the marks, and which of them the first Thread is of.
    Agent,
    /// The folder that the first Thread opens in.
    Folder,
    /// What will be done, said before any of it is (`steps`).
    Review,
}

/// How the row that offers the recent folders of the person's editors stands. It asks, and nothing of an editor is looked at until it is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Editors {
    /// The row asks. No file of an editor has been looked at.
    Offer,
    /// The press was heard and the lists are being read, away from the window's thread.
    Looking,
    /// The read ended and gave no folder that is not on the page already.
    Nothing,
    /// The read ended and put this many folders on the page; the row is gone, for the folders say where they came from.
    Added(usize),
}

impl Editors {
    /// Whether the row is drawn: it is, until the folders are on the page.
    fn drawn(self) -> bool {
        !matches!(self, Editors::Added(_))
    }
}

/// A folder that was asked for and cannot be gone on with now: what the page says of it, and whether its row stays where the person put it (the system keeps it closed, or it has not answered
/// yet: it may be let in) or goes (it is gone, or is no folder).
pub(super) struct Refused {
    pub(super) said: String,
    pub(super) stays: bool,
}

/// What the page of folders holds.
pub(super) struct Folders {
    /// Whether the read of the history was started: it is started once, by the card of the first run.
    asked: bool,
    /// Whether the read has ended, with folders or without: a card that is the first run's has the page from then on.
    read_ended: bool,
    /// The folders that the read found, and which of them is ticked. None until it has ended, and when it found none.
    pub(super) pick: Option<Pick>,
    /// The stops of the Tab key: one for each folder, one for "Choose another folder..." and the last for the row of the editors.
    stops: Vec<FocusHandle>,
    /// How the row that offers the folders of the person's editors stands.
    pub(super) editors: Editors,
    pub(super) step: Step,
    /// The keyboard goes to the ticked folder in the next frame that is drawn: a card is given the window only when it is drawn.
    pub(super) take_keyboard: bool,
    /// Continue was pressed before the read had ended: the step comes when the read ends or has been waited for (`READ_WAITS`).
    waiting: bool,
    /// What the page says of the folder that was asked for and is not there (or cannot be read), until another one is asked for or ticked: the words are about the folder that was ticked.
    pub(super) refused: Option<String>,
    _reading: Option<Task<()>>,
    _waiting: Option<Task<()>>,
    _editors: Option<Task<()>>,
    pub(super) choosing: Option<Task<()>>,
}

impl Folders {
    pub(super) fn new() -> Folders {
        Folders {
            asked: false,
            read_ended: false,
            pick: None,
            stops: Vec::new(),
            editors: Editors::Offer,
            step: Step::Agent,
            take_keyboard: false,
            waiting: false,
            refused: None,
            _reading: None,
            _waiting: None,
            _editors: None,
            choosing: None,
        }
    }

    /// Whether the card is the first run's: it was told to look for the folders of this page, which no other card is.
    pub(super) fn asked(&self) -> bool {
        self.asked
    }

    /// Whether the card is on this step.
    pub(super) fn on_page(&self) -> bool {
        self.step == Step::Folder
    }

    /// Whether the card is on the review.
    pub(super) fn on_review(&self) -> bool {
        self.step == Step::Review
    }

    /// A card that was told to look and whose read has not ended, for a test.
    #[cfg(all(test, feature = "offscreen"))]
    #[cfg(unix)]
    pub(super) fn mark_asked_for_test(&mut self) {
        self.asked = true;
    }

    /// The step comes, when the card is the first run's and it is not there yet: with the folders that the read found, or with none, where it says so and offers the system's dialog. Whether it came.
    fn show(&mut self) -> bool {
        if !self.asked || self.on_page() {
            return false;
        }
        self.step = Step::Folder;
        self.take_keyboard = true;
        true
    }

    /// How many folders the page offers: none on a clean machine.
    pub(super) fn offered(&self) -> usize {
        self.pick.as_ref().map_or(0, |pick| pick.rows().len())
    }

    /// The stop of the folder `ix`, or of the last row when `ix` is the number of folders.
    fn stop(&self, ix: usize) -> Option<&FocusHandle> {
        self.stops.get(ix)
    }

    /// The folder that has the keyboard, if one does: the tick goes where the keyboard is when it is brought there by Tab.
    fn follow_keyboard(&mut self, window: &Window) {
        let Some(pick) = self.pick.as_mut() else { return };
        let held = (0..pick.rows().len()).find(|&ix| self.stops.get(ix).is_some_and(|stop| stop.is_focused(window)));
        if let Some(ix) = held
            && pick.tick(ix)
        {
            self.refused = None;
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

/// What the editors list, as a test gives it: a test that gives none finds none, and nothing of this Mac's editors is ever looked at in a test. Each read that was asked for is counted.
#[cfg(test)]
fn editors_stand_in() -> Option<Vec<Folder>> {
    EDITOR_READS.with(|reads| reads.set(reads.get() + 1));
    Some(EDITOR_STAND_INS.with(|stand_ins| stand_ins.borrow().clone()).unwrap_or_default())
}

#[cfg(not(test))]
fn editors_stand_in() -> Option<Vec<Folder>> {
    None
}

#[cfg(test)]
thread_local! {
    static EDITOR_STAND_INS: std::cell::RefCell<Option<Vec<Folder>>> = const { std::cell::RefCell::new(None) };
    static EDITOR_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The folders that the editors list, for the cards of this test, until the thread's test ends; the count of reads begins again.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn stand_in_editors(rows: Vec<Folder>) {
    EDITOR_STAND_INS.with(|stand_ins| *stand_ins.borrow_mut() = Some(rows));
    EDITOR_READS.with(|reads| reads.set(0));
}

/// How many times the editors were read in this test: a card that was not pressed reads none.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn editor_reads() -> usize {
    EDITOR_READS.with(|reads| reads.get())
}

/// The folders that the next first-run cards of this test find in the history, until the thread's test ends.
#[cfg(all(test, feature = "offscreen"))]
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

    /// The read has ended. Nothing is changed on the card that is showing: the step comes when Continue is pressed, or now when it was pressed before the read had ended.
    pub(super) fn folders_read(&mut self, found: Vec<Folder>, cx: &mut Context<Self>) {
        self.folders.read_ended = true;
        // A folder that the person gave with the dialog while the read was still going stays, ticked, at the top of what the read found.
        let selected = self.selected_folder();
        let held = self.folders.pick.as_ref().and_then(|page| page.rows().first().filter(|row| row.agent.is_none() && row.editor.is_none()).cloned());
        // The folders that the editors gave stay too, if the person asked for them before the history came.
        let from_editors: Vec<Folder> = self.folders.pick.as_ref().map(|page| page.rows().iter().filter(|row| row.editor.is_some()).cloned().collect()).unwrap_or_default();
        let page = match held {
            Some(held) => Some(Pick::with_chosen(Pick::new(found), held)),
            None => Pick::new(found),
        };
        let mut page = if from_editors.is_empty() { page } else { Pick::with_more(page, from_editors).0 };
        // The wait may have expired and the person may already be reviewing a folder from an editor.
        if let (Some(page), Some(selected)) = (&mut page, selected) {
            if let Some(ix) = page.rows().iter().position(|row| folders::same_folder(&row.path, &selected)) {
                page.tick(ix);
            }
        }
        self.put_folders(page, cx);
        if std::mem::take(&mut self.folders.waiting) {
            self.folders._waiting = None;
            self.come_to_page(cx);
        } else if self.folders.on_page() {
            // The wait for it ran out and the step is up with none: the folders that come now are put in it, ticked first.
            self.folders.take_keyboard = true;
        }
        cx.notify();
    }

    /// The folders of the step are these (none on a clean machine), each with its stop of the Tab key, then a stop for the row that opens the dialog and the last for the row of the editors.
    fn put_folders(&mut self, pick: Option<Pick>, cx: &mut Context<Self>) {
        self.folders.stops = (0..=pick.as_ref().map_or(0, |pick| pick.rows().len()) + 1).map(|_| cx.focus_handle().tab_stop(true)).collect();
        self.folders.pick = pick;
    }

    /// The press of the row that offers the recent folders of the person's editors: the lists that the editors keep are read now, away from the window's thread, and for the first time. A second
    /// press of a row that is already looking, or has looked, reads nothing.
    pub(super) fn look_in_editors(&mut self, cx: &mut Context<Self>) {
        if self.ended || self.folders.editors != Editors::Offer {
            return;
        }
        self.folders.editors = Editors::Looking;
        if let Some(found) = editors_stand_in() {
            self.editors_read(found, cx);
            return;
        }
        let read = cx.background_executor().spawn(async { editors::read_here() });
        self.folders._editors = Some(cx.spawn(async move |this, cx| {
            let found = read.await;
            let _ = this.update(cx, |this, cx| this.editors_read(found, cx));
        }));
        cx.notify();
    }

    /// The editors' folders were read: those that the page does not have yet are put at its end, nothing is ticked that was not, and no folder is trusted, opened or written to by this. A page of a
    /// clean machine becomes a page of folders, the first of them ticked as the first row of any page is; what is ticked is still looked at once more when Continue is pressed.
    fn editors_read(&mut self, found: Vec<Folder>, cx: &mut Context<Self>) {
        self.folders._editors = None;
        let (page, added) = Pick::with_more(self.folders.pick.take(), found);
        self.put_folders(page, cx);
        self.folders.editors = if added == 0 { Editors::Nothing } else { Editors::Added(added) };
        self.folders.take_keyboard = true;
        cx.notify();
    }

    /// Continue on the agent step: the folder step follows, with folders or without. A read of the history that has not ended is waited for, `READ_WAITS` at the most.
    pub(super) fn to_folder_step(&mut self, cx: &mut Context<Self>) {
        if !self.folders.asked {
            return;
        }
        if !self.folders.read_ended {
            self.folders.waiting = true;
            self.folders._waiting = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(READ_WAITS).await;
                let _ = this.update(cx, |this, cx| this.read_waited_for(cx));
            }));
            cx.notify();
            return;
        }
        self.come_to_page(cx);
    }

    /// The read has not ended in the time that Continue waits for it: the step comes with what there is.
    pub(super) fn read_waited_for(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.folders.waiting) {
            self.come_to_page(cx);
        }
    }

    /// The step is shown. It starts at its top, and a press of Continue that is a double click or a key that repeats is not a second press.
    fn come_to_page(&mut self, cx: &mut Context<Self>) {
        if !self.folders.show() {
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
        if pick.tick(ix) {
            // What was said of the folder that was ticked is not said of this one.
            self.folders.refused = None;
        }
        if let Some(stop) = self.folders.stop(ix) {
            window.focus(stop, cx);
        }
        cx.notify();
    }

    /// Up and Down move the tick, and the keyboard with it when a folder had it.
    fn move_tick(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.folders.pick.as_mut() else { return };
        let had_keyboard = (0..pick.rows().len()).any(|ix| self.folders.stops.get(ix).is_some_and(|stop| stop.is_focused(window)));
        let moved = if down { pick.down() } else { pick.up() };
        let ticked = pick.ticked();
        if moved {
            self.folders.refused = None;
        }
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
            // Return goes on with the ticked folder while the card or a folder has the keyboard: a button that has it is pressed by it.
            // A held Return repeats: the repeats are nobody's second press, so only the first one goes on.
            "enter" if self.folders.card_or_folder_has_keyboard(&self.focus, window) => {
                if !event.is_held {
                    self.leave_folder_step(1, cx);
                }
            }
            _ => return false,
        }
        true
    }

    /// The folder that Continue goes on with: the ticked one, which is the one the dialog gave when the person chose by hand. None where nothing is offered (a clean machine).
    pub(super) fn selected_folder(&self) -> Option<PathBuf> {
        self.folders.pick.as_ref().map(|pick| pick.folder().path.clone())
    }

    /// Continue (or Return) on the folder step: the ticked folder is looked at once more, and the review follows. With no folder to take, where nothing is offered, it is the system's dialog for
    /// one. A folder that is gone is said on the step and taken off it, the tick going to another row; one that the system keeps closed, or that has not answered, is said and stays ticked, so that
    /// the next press takes it once it may be read. The step, the agent and the other folders stay either way. `clicks` is the place of the click in its gesture (see `Settling`).
    pub(super) fn leave_folder_step(&mut self, clicks: usize, cx: &mut Context<Self>) {
        if self.ended || !self.settling.takes(Instant::now(), clicks) {
            return;
        }
        let Some(folder) = self.selected_folder() else {
            self.choose_another(cx);
            return;
        };
        if let Some(refused) = self.refused_folder(&folder) {
            self.say_refused(&folder, refused, cx);
            cx.notify();
            return;
        }
        self.folders.refused = None;
        self.go_to(Step::Review, cx);
    }

    /// What is wrong with a folder that is asked for, as a sentence that names it, and whether the row stays where it is; none when it can be opened (the question that the window asks after the
    /// card has gone, asked while the person can still choose another).
    pub(super) fn refused_folder(&self, folder: &Path) -> Option<Refused> {
        let trouble = crate::workspace::Workspace::folder_trouble_kind_of(folder)?;
        let shown = crate::projects::shown(folder, crate::procinfo::home().as_deref());
        Some(Refused { said: format!("{shown} {}.", trouble.words()), stays: trouble.may_pass() })
    }

    /// The page says what is wrong with this folder. A folder that is gone has no use for its row, which is taken off; one that may yet be let in or answer keeps its row, ticked, for the person
    /// chose it and will press Continue again.
    pub(super) fn say_refused(&mut self, folder: &Path, refused: Refused, cx: &mut Context<Self>) {
        self.folders.refused = Some(refused.said);
        if !refused.stays {
            self.forget_row(folder, cx);
        }
    }

    /// The row of this folder is taken off the page, the tick going to the row that took its place, and the last row of all is what is left when none is: the step of a clean machine.
    pub(super) fn forget_row(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some(mut pick) = self.folders.pick.take() else { return };
        match pick.rows().iter().position(|row| row.path == folder) {
            Some(ix) if pick.without(ix) => self.put_folders(Some(pick), cx),
            Some(_) => self.put_folders(None, cx),
            None => self.put_folders(Some(pick), cx),
        }
        self.folders.take_keyboard = true;
    }

    /// "Choose another folder...": the system's dialog for a folder; the one that is chosen is selected as the ticked one is, and nothing starts. A dialog that is cancelled, or answered with
    /// nothing, changes nothing: the step, the folders and the agent stay.
    pub(super) fn choose_another(&mut self, cx: &mut Context<Self>) {
        if self.ended || self.folders.choosing.is_some() {
            return;
        }
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr!(folders::CHOOSE).into()),
        });
        self.folders.choosing = Some(cx.spawn(async move |this, cx| {
            let chosen = match asked.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let _ = this.update(cx, |this, cx| {
                this.folders.choosing = None;
                if let Some(path) = chosen {
                    this.take_chosen(path, cx);
                }
                cx.notify();
            });
        }));
    }

    /// The dialog gave a folder: it is put at the top of the list, ticked, in place of one that was given by hand before. A folder that is gone, or is no folder, is said on the step and selected
    /// by nobody; the rows that were there stay. One that the system keeps closed, or that has not answered, is said too, and is put at the top and ticked all the same: it is the folder the
    /// person chose, in a path that may be long to find again, and Continue takes it once it may be read.
    pub(super) fn take_chosen(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        match self.refused_folder(&path) {
            Some(refused) if !refused.stays => {
                self.folders.refused = Some(refused.said);
                return;
            }
            Some(refused) => self.folders.refused = Some(refused.said),
            None => self.folders.refused = None,
        }
        let home = crate::procinfo::home();
        let page = Pick::with_chosen(self.folders.pick.take(), Folder::by_hand(&path, home.as_deref()));
        self.put_folders(Some(page), cx);
        self.folders.take_keyboard = true;
    }

    // ---- the page ------------------------------------------------------------

    /// What the page says, for tests and scripts.
    pub(super) fn describe_folders(&self) -> String {
        let none = self.folders.offered() == 0;
        let mut out = format!(
            "welcome: open\n  page: folders\n  footer: [{}] [{}] [{}]\n",
            tr!("Back"),
            tr!(folders::SKIP),
            if none { tr!(folders::FIRST) } else { tr!("Continue") }
        );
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
        match self.folders.editors {
            Editors::Offer => out.push_str(&format!("  editors: [{}]\n", tr!(folders::EDITORS))),
            Editors::Looking => out.push_str(&format!("  editors: {}\n", tr!(folders::EDITORS_LOOKING))),
            Editors::Nothing => out.push_str(&format!("  editors: {}\n", tr!(folders::EDITORS_NONE))),
            Editors::Added(count) => out.push_str(&format!("  editors: {count} added\n")),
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
            row.child(match folder.agent {
                Some(agent) => agent_tile(theme, agent.name(), 24.0, None).into_any_element(),
                // A folder that the person gave has no agent's mark: it is the folder's own.
                None => div()
                    .flex_none()
                    .size(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::workspace::glyph(assets::FOLDER_OPEN, controls::ICON, theme.text_dim))
                    .into_any_element(),
            })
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
                    div().flex_none().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(folder.at_the_end())),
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

    /// The row that asks for the recent folders of the person's editors, in the dress of the row before it. It is a button until it is pressed; then it says that it is looking, and, when the lists gave
    /// nothing new, that there is nothing (not a button any more). It is the last stop of the Tab key.
    fn editors_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let state = self.folders.editors;
        let asks = state == Editors::Offer;
        let at = self.folders.pick.as_ref().map_or(0, |pick| pick.rows().len()) + 1;
        let ring = asks && window.last_input_was_keyboard() && self.folders.stop(at).is_some_and(|stop| stop.is_focused(window));
        let words = match state {
            Editors::Offer => tr!(folders::EDITORS),
            Editors::Looking => tr!(folders::EDITORS_LOOKING),
            Editors::Nothing | Editors::Added(_) => tr!(folders::EDITORS_NONE),
        };
        let mut row = div()
            .id("welcome-folders-editors")
            .flex_none()
            .w_full()
            .h(px(40.0))
            .px(px(10.0))
            .shaped(Form::Control)
            .flex()
            .items_center()
            .gap(px(10.0))
            .text_size(px(13.5))
            .text_color(if asks { theme.text_dim } else { theme.text_faint })
            .role(if asks { Role::Button } else { Role::Status })
            .aria_label(SharedString::from(words));
        if asks {
            row = row
                .key_context(controls::stop_context("welcome-folders-editors"))
                .cursor_pointer()
                .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Floating)))
                .when(ring, move |row| row.shadow(controls::focus_ring(&theme)))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                        this.look_in_editors(cx);
                        cx.stop_propagation();
                    }
                }))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.look_in_editors(cx)));
            if let Some(stop) = self.folders.stop(at) {
                row = row.track_focus(stop);
            }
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
            .child(words),
            || "welcome-folders-editors".to_string(),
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
        // Where the editors' folders are asked for, on a clean machine as well as on one with a history: the foot's own button is still the system's dialog there.
        if self.folders.editors.drawn() {
            parts.push(self.editors_row(window, cx));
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
