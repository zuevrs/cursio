//! Where the work of a new Thread runs: in the folder the Thread is in, or in a worktree that is made for it.
//!
//! A new task used to be a sheet of its own. It is one chip in the row over the field of the empty Thread now: the row already says where the Thread
//! works (the folder and its branch), where it runs and who it is with, and this is the one thing more that a person may want to settle before the first
//! message, whether the agent works in the folder itself or in a worktree of its own (a branch and a folder, so that the project's own folder stays as
//! it is). The window knows the folder and git, so it tells the Thread what to say (`Isolation`, `set_isolation_source`), and a press goes back as
//! `ChatEvent::Isolation`; the Thread draws the chip, the menu behind it (the two ways, and the branch the worktree is made from), and the line under the
//! field while the first message waits for the worktree.
//!
//! A third way is a worktree on a branch that is there already (`Existing branch`: one of the project's that no folder has checked out, or one that only the remote has):
//! the menu then lists those branches in place of the ones to make a new branch from, and archiving the task keeps the branch (`worktree::Start`).
//!
//! The chip stands only while the Thread has not begun: it is part of the row of the empty room, which is there until a message is said or held, and
//! only where the window says that there is something to choose (a folder that is a git repository with a commit, on this Mac). It is the ONE
//! door to it: the palette's `New task...` and the Board's button open a new Thread with the chip already on `New worktree`.

use super::*;
use gpui_kit::component::Disableable as _;
use std::rc::Rc;
use crate::design::{Form, Shaped};
use super::isolation_halt::{halt_lines, Halt};
use crate::reasons::{Reason, Spot};

/// The names of the two ways (the rows of the menu, and what a script reads), what the chip says of each (`Isolation::chip_words`), and the line under the
/// field while a worktree is made.
pub const THIS_FOLDER: &str = tr_const!("This folder");
pub const NEW_WORKTREE: &str = tr_const!("New worktree");
/// The third way: a worktree on a branch that is there already.
pub const EXISTING_BRANCH: &str = tr_const!("Existing branch");
/// What the chip says while the work stays in the folder: where it will run, and not the name of the way.
pub const IN_THIS_FOLDER: &str = tr_const!("In this folder");
pub const MAKING: &str = tr_const!("Making the worktree");
/// The one line that the first Task says under its field, and a press on the chip is what it points at. The person asked what a Task does to their folders, and
/// `worktree` told them nothing, so this says it in the plain words of what is made.
// words-allow: the owner's question was whether a person is told that a Task makes a copy of the project; the line says it in those words, and not `worktree`
pub const COPY_NOTE: &str = tr_const!("Works in a copy of this project; press the chip to use this folder");
const CANCEL: &str = tr_const!("Cancel");

/// How wide the menu of the chip is at the least and at the most: the two notes of its rows are a line or two of small print, and a branch's name is one line.
const MENU_MIN: f32 = 260.0;
const MENU_MAX: f32 = 340.0;

/// What the window tells a Thread about where its work will run, asked at each frame (`Source`). It is told only for a Thread that has the choice, and
/// the Thread itself leaves it out once something was said or held in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Isolation {
    /// What the project is called (its main folder's name), for the note under `This folder`.
    pub project: String,
    /// `New worktree` is chosen: the first message makes a worktree and the Thread goes on in it.
    pub worktree: bool,
    /// The branches a worktree can be made from, the one that is checked out first.
    pub bases: Vec<String>,
    /// The one of `bases` that is chosen.
    pub base: usize,
    /// `Existing branch` is chosen: the worktree is made on one of `branches` as it is (`worktree` is on too, as the first message makes a worktree in both ways).
    pub existing: bool,
    /// The branches a worktree can be made on that are there already: the project's own that no folder has checked out, then the ones that only the remote has.
    pub branches: Vec<OnBranch>,
    /// The one of `branches` that is chosen.
    pub branch: usize,
    /// What is being done while the first message waits for the worktree, if it does.
    pub making: Option<Making>,
    /// The folder that holds the worktrees of this project, as the config says it and written with `~` for the home folder (`~/Projects/app-worktrees`): the menu says it,
    /// in a dim line under the rows that make a worktree (`kept_line`), so that a person knows where the copy goes. None where `worktree_dir` is no whole path, which making
    /// says in its own words.
    pub kept_in: Option<String>,
    /// The Task has no choice to make: `task_worktree = "always"` keeps the worktree on, so the chip is not drawn (the line under the field while it is made is).
    pub fixed: bool,
    /// This is the first Task that a person has opened, and it says once, in a line under the field, that a copy of the project is made for it (`COPY_NOTE`).
    pub says_copy: bool,
}

/// A branch a worktree can be made on that is there already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnBranch {
    /// Its name, as git has it here, or as `origin` has it for one that only the remote has.
    pub name: String,
    /// Only the remote has it: the worktree is made on a branch of that name that is made here and follows the remote's.
    pub remote: bool,
}

/// A worktree that is being made for the first message of this Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Making {
    /// What is being done, in words: the line under the field (`Making the worktree`, `Running the setup: ...`, what a Cancel waits for).
    pub words: String,
    /// Cancel was asked: the button is gone, and the words say what is waited for.
    pub stopping: bool,
    /// How long the making has gone on (`wait_ladder::Wait::Making`): the line says the seconds once they are a few.
    pub age: std::time::Duration,
    /// The making is held at a step that did not end well: the card that says which, and the ways on, in place of the line.
    pub halt: Option<Halt>,
}

/// What a press in the menu of the chip or under the field asks of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// `This folder`.
    Folder,
    /// `New worktree`.
    Worktree,
    /// A branch of the list to make the worktree from: its place in `Isolation::bases`.
    Base(usize),
    /// `Existing branch`: the worktree is made on a branch that is there already, the one that `Branch` names.
    Existing,
    /// A branch of the list to make the worktree on: its place in `Isolation::branches`.
    Branch(usize),
    /// The first message was sent with `New worktree` chosen: its words and the files that go along with it. The field keeps them until the worktree is made.
    Make { words: String, files: Vec<String> },
    /// `Cancel` under the field, or Escape, while the worktree is made.
    Cancel,
    /// The Thread is in its room: look at its folder, so that it can say whether there is a choice. Said once for a Thread.
    Look,
    /// The line that the first Task says (`COPY_NOTE`) is in a frame that the Thread draws: it was said, and the window keeps that it was. Said once for a Thread, by the first
    /// frame that has the line (the window used to count the line as said when it decided that the Thread was to say it, and a pane too low for the line never drew it).
    NoteDrawn,
    /// `Retry` on the card of a making that is held: the step that did not end well is run again, in the same folder.
    Retry,
    /// `Continue` on that card: the Thread goes on in the Worktree as it is.
    GoOn,
    /// `Terminal` on that card: a shell of its own in the Worktree.
    Terminal,
}

/// How the window says what the chip of a Thread says, asked at each frame: none where there is nothing to choose.
pub type Source = Rc<dyn Fn(&App) -> Option<Isolation>>;

impl Isolation {
    /// The branch a worktree is made from, as the chip's menu names it.
    pub fn base_name(&self) -> Option<&str> {
        self.bases.get(self.base).map(String::as_str)
    }

    /// The branch the worktree is made on, as the chip's menu names it, while `Existing branch` is chosen.
    pub fn branch_name(&self) -> Option<&str> {
        self.branches.get(self.branch).map(|on| on.name.as_str())
    }

    /// The name of the way that is chosen: what a script reads, and the title of its row in the menu.
    pub fn words(&self) -> &'static str {
        if self.existing {
            tr!(EXISTING_BRANCH)
        } else if self.worktree {
            tr!(NEW_WORKTREE)
        } else {
            tr!(THIS_FOLDER)
        }
    }

    /// What the chip says of what is chosen: the way and no more, so that it stays a few words wide (`New worktree`; `On feature` on a branch that is there already; `In this
    /// folder` while the work stays). Where the copy goes is a dim line of the menu's rows (`kept_line`), where a person who asks looks for it.
    pub fn chip_words(&self) -> String {
        if !self.worktree {
            return tr!(IN_THIS_FOLDER).to_string();
        }
        // On a branch that is there already the way is said by the branch.
        match (self.existing, self.branch_name()) {
            (true, Some(branch)) => tr_f!("On {branch}", branch = branch),
            (true, None) => tr!(EXISTING_BRANCH).to_string(),
            (false, _) => tr!(NEW_WORKTREE).to_string(),
        }
    }

    /// Whether the line under the field says, once, that a copy of the project is made: the first Task, with the worktree chosen and a chip to press. Where the
    /// chip is not drawn (`fixed`) or the work stays in the folder, the line would point at nothing.
    pub fn note_stands(&self) -> bool {
        self.says_copy && self.worktree && !self.fixed
    }
}

/// Whether the row over the field has the chip in a pane of this size. A Small pane has one line for the folder, the place and the agent, and the chip is
/// there only where it says something that is not the usual: a worktree that is chosen or being made (a Thread in the folder itself is what every Thread is).
/// A Task that `task_worktree = "always"` made has no chip in a pane of any size.
pub(super) fn stands(isolation: &Isolation, small: bool) -> bool {
    !isolation.fixed && (!small || isolation.worktree || isolation.making.is_some())
}

/// The note under `This folder` in the menu: where the agent works and where what it changes ends up.
pub(super) fn folder_note(project: &str) -> String {
    tr_f!("Works in {project} itself", project = project)
}

/// The note under `New worktree` in the menu: what is made, and from what.
pub(super) fn worktree_note(base: Option<&str>) -> String {
    match base {
        Some(base) => tr_f!("Its own branch and folder, from {base}", base = base),
        None => tr!("Its own branch and folder").to_string(),
    }
}

/// The note under `Existing branch` in the menu: what is made, and what archiving does with the branch.
pub(super) fn existing_note() -> String {
    tr!("Its own folder on that branch; archiving keeps the branch").to_string()
}

/// The dim second line of the rows that make a worktree: the folder that the worktrees of the project are made in. None where the config names no whole path.
pub(super) fn kept_line(kept_in: Option<&str>) -> Option<String> {
    kept_in.map(|folder| tr_f!("In {folder}", folder = folder))
}

/// The line that the words of the note are set on: the one that the Thread's other 14-point rows are given, so that the height that the room works out for the note is the
/// height it is drawn at, and not what the font's own line would make of it (22 or 23, depending on the font).
pub(super) const NOTE_LINE: f32 = rich::TOOL_LINE;

/// How many lines the note takes in a column `line` points wide, set in the window's own font at the size of the Thread's rows and wrapped as the layout wraps it. The room is
/// asked for this before the note is drawn: a note that is only measured by what it was drawn at the last time would be asked what it took in a pane that gave it none.
pub(super) fn note_lines(window: &Window, line: f32) -> usize {
    let run = window.text_style().to_run(tr!(COPY_NOTE).len());
    let shaped = window.text_system().shape_text(SharedString::from(tr!(COPY_NOTE)), px(THREAD_ROW), &[run], Some(px(line.max(1.0))), None);
    shaped.map_or(1, |lines| lines.iter().map(|one| one.wrap_boundaries().len() + 1).sum()).max(1)
}

/// How much room the note needs under the block of the field: the point that what hangs there is set from the block's foot, its `lines`, and the air that the starters keep
/// from the pane's foot under their last line, because the note is what stands in their place.
pub(super) fn note_need(lines: usize) -> f32 {
    S1 + lines as f32 * NOTE_LINE + chat_states::starters::AIR_UNDER
}

/// Whether the note stands in `room`, `lines` saying how many lines it takes in the width that the room gives it. It hangs from the foot of the block like the starters and
/// takes no room of its own, so a pane that is too low runs it past its foot, where nothing scrolls, and what the card cuts off is a line that was never read: where the room
/// under the block is less than it needs the note is not drawn, and the field, the row over it and the pane stay as they were (the starters, which need less, may be drawn
/// instead). A pane that has not measured its room yet (the first frame) gives it its room, and the next frame says whether it stays.
pub(super) fn note_fits(room: Option<chat_states::starters::Room>, lines: impl FnOnce(f32) -> usize) -> bool {
    let Some(room) = room else { return true };
    // A hair of slack, as the starters have it: the room is read from a box that is laid out on whole points.
    room.under + 0.5 >= note_need(lines(room.line))
}

/// How tall the line of a worktree in the making is, as the room reckons it: Cancel, the tallest thing in it. The words are one line (cut with an ellipsis where they do not fit
/// beside Cancel), so that the height that the room works out for the line is the height it is drawn at, whatever a project's setup says.
pub(super) const MAKING_LINE: f32 = CHIP;

/// How much room the line of a worktree in the making needs under the block of the field: from the block's foot, the line and the air that the starters keep from the pane's foot.
pub(super) fn making_need() -> f32 {
    S1 + MAKING_LINE + chat_states::starters::AIR_UNDER
}

/// Whether the line of a worktree in the making stands in `room`. It hangs from the foot of the block like the note and the starters and takes no room of its own, so a pane that is too
/// low ran it past its foot, where nothing scrolls, with its Cancel: where the room under the block is less than it needs it is not drawn, and nothing else hangs in its place (the
/// starters are for a Thread that has said nothing yet); Escape still asks for the same as Cancel, and the field, the row over it and the pane stay as they were. A pane that has not
/// measured its room yet (the first frame) gives it its room, and the next frame says whether it stays.
pub(super) fn making_fits(room: Option<chat_states::starters::Room>) -> bool {
    let Some(room) = room else { return true };
    // A hair of slack, as the note has it: the room is read from a box that is laid out on whole points.
    room.under + 0.5 >= making_need()
}

/// Whether the first message, with the paths of its files, is more than the program takes as one message (`chat::too_long_to_say`), measured as the very `Say` that the Thread
/// in the worktree tells its agent when it is up (`first_message_goes_on`, then `held::flush_held`): the words and the paths as JSON inside a command, so that a quote or a line
/// break counts for the two bytes it becomes and a letter for the bytes it is made of, and not for the characters of the field.
pub(super) fn first_message_too_long(words: &str, files: &[String]) -> bool {
    chat::too_long_to_say(&chat::Input::Say { text: words.to_string(), files: files.to_vec() })
}

/// The words of the line under the field while the worktree is made, with the seconds that the making has gone on once they are a few: from `wait_ladder::COUNT_AT`, the second that the clock of a
/// start begins at, so that a worktree that takes long reads as progress and not as a standstill.
pub(super) fn making_words(words: &str, age: std::time::Duration) -> String {
    if age < crate::wait_ladder::COUNT_AT {
        return words.to_string();
    }
    format!("{words} {}", crate::elapsed::took_secs(age.as_secs()))
}

/// The words of the line under the field while a Cancel waits for git: git is let finish what it began, so that no half of a worktree is left.
pub const STOPPING_GIT: &str = tr_const!("Stopping once git is done\u{2026}");
/// The words of that line while a Cancel ends the project's setup.
pub const STOPPING_SETUP: &str = tr_const!("Stopping the setup\u{2026}");

/// A row of the menu: its words and, in small print under them, a line for what it means and, for the ways that make a worktree, a second one for where it goes
/// (`kept_line`). It is drawn in `live` at every frame and named `key`.
fn row_element(key: &'static str, title: &'static str, lines: Vec<String>, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    let lines: Vec<SharedString> = lines.into_iter().map(SharedString::from).collect();
    move |_, _| {
        let theme = live.get();
        let words = div().text_size(px(MENU_WORDS)).line_height(px(MENU_WORDS_LINE)).text_color(theme.text).child(title);
        let small = lines.iter().map(|line| div().w_full().min_w_0().text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(theme.text_dim).child(line.clone()));
        named(div().w_full().min_h(px(MENU_ROW)).py(px(S1)).flex().flex_col().child(words).children(small), move || key.to_string())
    }
}

/// A way of the menu: a check where it is the chosen one, and a press asks the window for it. `lines` are the small print under its words.
fn way_item(view: &WeakEntity<ChatView>, key: &'static str, title: &'static str, lines: Vec<String>, chosen: bool, choice: Choice, live: LiveTheme) -> PopupMenuItem {
    let view = view.clone();
    crate::controls::menu_item(row_element(key, title, lines, live)).checked(chosen).on_click(move |_, _, cx| {
        let choice = choice.clone();
        view.update(cx, |_, cx| cx.emit(ChatEvent::Isolation(choice))).ok();
    })
}

/// A branch of the list the worktree can be made from: its name on one line, a check where it is the chosen one.
fn base_item(view: &WeakEntity<ChatView>, at: usize, base: &str, chosen: bool, live: LiveTheme) -> PopupMenuItem {
    let view = view.clone();
    let key = format!("chat-isolation-base-{}", crate::probe::slug(base, || "branch".to_string()));
    let name = SharedString::from(base.to_string());
    crate::controls::menu_item(move |_, _| {
        let theme = live.get();
        let row = div().w_full().min_w_0().min_h(px(MENU_ROW)).flex().items_center().text_size(px(MENU_WORDS)).text_color(theme.text).truncate().child(name.clone());
        named(row, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .checked(chosen)
    .on_click(move |_, _, cx| {
        view.update(cx, |_, cx| cx.emit(ChatEvent::Isolation(Choice::Base(at)))).ok();
    })
}

/// A branch of the list the worktree can be made on: its name on one line (`at origin` for one that only the remote has), a check where it is the chosen one.
fn branch_item(view: &WeakEntity<ChatView>, at: usize, on: &OnBranch, chosen: bool, live: LiveTheme) -> PopupMenuItem {
    let view = view.clone();
    let key = format!("chat-isolation-branch-{}", crate::probe::slug(&on.name, || "branch".to_string()));
    let name = SharedString::from(if on.remote { tr_f!("{branch} (at origin)", branch = on.name.as_str()) } else { on.name.clone() });
    crate::controls::menu_item(move |_, _| {
        let theme = live.get();
        let row = div().w_full().min_w_0().min_h(px(MENU_ROW)).flex().items_center().text_size(px(MENU_WORDS)).text_color(theme.text).truncate().child(name.clone());
        named(row, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .checked(chosen)
    .on_click(move |_, _, cx| {
        view.update(cx, |_, cx| cx.emit(ChatEvent::Isolation(Choice::Branch(at)))).ok();
    })
}

/// The menu behind the chip: the ways, each with its note (the third only where the project has a branch to make a worktree on), and, where a worktree is chosen,
/// the branches to make it from (more than one of them) or, for `Existing branch`, the branches to make it on. It has no title: the chip says what it is.
fn menu(isolation: Isolation, live: LiveTheme, view: WeakEntity<ChatView>) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |mut menu, _, _| {
        menu = menu.min_w(px(MENU_MIN)).max_w(px(MENU_MAX)).max_h(px(360.0)).scrollable(true);
        let kept = kept_line(isolation.kept_in.as_deref());
        let folder = vec![folder_note(&isolation.project)];
        let worktree: Vec<String> = std::iter::once(worktree_note(isolation.base_name())).chain(kept.clone()).collect();
        menu = menu.item(way_item(&view, "chat-isolation-folder", tr!(THIS_FOLDER), folder, !isolation.worktree, Choice::Folder, live.clone()));
        menu = menu.item(way_item(&view, "chat-isolation-worktree", tr!(NEW_WORKTREE), worktree, isolation.worktree && !isolation.existing, Choice::Worktree, live.clone()));
        if !isolation.branches.is_empty() {
            let existing: Vec<String> = std::iter::once(existing_note()).chain(kept).collect();
            menu = menu.item(way_item(&view, "chat-isolation-existing", tr!(EXISTING_BRANCH), existing, isolation.existing, Choice::Existing, live.clone()));
        }
        if isolation.existing {
            menu = menu.item(PopupMenuItem::separator());
            menu = menu.item(quiet_label(tr!("On branch"), "chat-isolation-on".to_string(), live.clone()));
            for (at, on) in isolation.branches.iter().enumerate() {
                menu = menu.item(branch_item(&view, at, on, at == isolation.branch, live.clone()));
            }
        } else if isolation.worktree && isolation.bases.len() > 1 {
            menu = menu.item(PopupMenuItem::separator());
            menu = menu.item(quiet_label(tr!("Start from"), "chat-isolation-from".to_string(), live.clone()));
            for (at, base) in isolation.bases.iter().enumerate() {
                menu = menu.item(base_item(&view, at, base, at == isolation.base, live.clone()));
            }
        }
        menu
    }
}

impl ChatView {
    /// The window tells how to ask what the chip of this Thread says (`Source`). Without it there is no chip.
    pub fn set_isolation_source(&mut self, source: Source) {
        self.placing.isolation = Some(source);
    }

    /// Whether this Thread is in its room, where the chip may stand: it has not begun and has an agent to start in the folder it is in. A Thread with a
    /// message said or held in it, one that went back to a session or began anew, one with a state over it, and one on another computer is not.
    fn isolation_room(&self, cx: &App) -> bool {
        self.placing.isolation.is_some()
            && self.local
            && self.held.is_empty()
            && self.wants_middle(cx)
            && self.terminal.read(cx).chat().is_some_and(|log| !log.agentless)
    }

    /// What the chip says now: the window's word for it, in the room only.
    pub(super) fn isolation_now(&self, cx: &App) -> Option<Isolation> {
        let source = self.placing.isolation.as_ref().filter(|_| self.isolation_room(cx))?;
        source(cx)
    }

    /// Whether the first message of this Thread waits for a choice of where its work goes, from what the window read of it (`held`, `Workspace::isolation_for`): the answer of `isolation_now`
    /// for a caller that is the window itself, which cannot be read by the Thread from inside its own update.
    pub(crate) fn first_choice_of(&self, held: Option<Isolation>, cx: &App) -> bool {
        self.isolation_room(cx) && held.is_some_and(|isolation| isolation.worktree || isolation.making.is_some())
    }

    /// The room is on screen: the window is asked, once for this Thread, to look at the folder, so that the chip can say whether there is a choice. Nothing
    /// looks at a folder before this, so a Thread that is not in its room (every one that was restored with its history) costs no git.
    pub(super) fn isolation_ask(&self, cx: &mut Context<Self>) {
        if self.isolation_room(cx) && !self.placing.isolation_asked.replace(true) {
            cx.emit(ChatEvent::Isolation(Choice::Look));
        }
    }

    /// Whether the first message is waiting for a worktree to be made: the field takes no words and the line under it says why.
    pub(super) fn isolation_busy(&self, cx: &App) -> bool {
        self.isolation_now(cx).is_some_and(|isolation| isolation.making.is_some())
    }

    /// The chip: the branch glyph, `This folder` or `New worktree`, and a caret, a button that opens the menu under itself. It is a stop of the Tab key. While
    /// the worktree is made it is a label and cannot be pressed.
    pub(super) fn isolation_door(&self, isolation: &Isolation, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let ink = dim(theme);
        let picture = glyph(assets::GIT_BRANCH, crate::controls::ICON_SMALL, ink);
        let words = SharedString::from(isolation.chip_words());
        let words = div().min_w_0().truncate().pb(px(2.0 * field::x_lift(ROW))).child(words);
        let parts = vec![picture.into_any_element(), named(words, || "chat-isolation-words".to_string()).into_any_element()];
        let look = ButtonCustomVariant::new(cx)
            .color(theme.pill_hover.opacity(0.0))
            .foreground(ink)
            .hover(design::hover(&theme, Tone::Raised))
            .active(design::pressed(&theme, Tone::Raised));
        let view = cx.entity().downgrade();
        let button = Button::new(("isolation", 0usize))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(crate::controls::HIT))
            .px(px(newroom::PART_SIDE))
            .shaped(Form::Control)
            .text_size(px(ROW))
            .disabled(isolation.making.is_some())
            .dropdown_caret(true)
            .tab_stop(true)
            .key_context(crate::controls::stop_context("chat-isolation".to_string()))
            .children(parts);
        let button = button.dropdown_framed(Anchor::TopLeft, menu(isolation.clone(), self.card_theme.clone(), view));
        named(div().flex_none().max_w_full().min_w_0().child(button), || "chat-isolation".to_string()).into_any_element()
    }

    /// How wide the chip is drawn whole: the glyph, the words and the caret, with the room at the sides (`newroom::part_width`).
    pub(super) fn isolation_width(&self, isolation: &Isolation, window: &Window) -> f32 {
        let marks = crate::controls::ICON_SMALL + newroom::PART_GAP;
        let caret = newroom::PART_GAP + crate::controls::ICON_SMALL;
        newroom::part_width(marks, newroom::row_words(window, &isolation.chip_words()), caret)
    }

    /// The line that hangs under the field while the worktree is made: a spinner, what is being done, and Cancel (which is gone once it was asked, the
    /// words then say what is waited for). It takes the place of the starters.
    pub(super) fn isolation_making_view(&self, making: &Making, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        // What the wait shows is the ladder's (`wait_ladder::Wait::Making`): the way out stands from the first frame, and the words say their seconds from `making_words`.
        let rung = crate::wait_ladder::wait_ladder(crate::wait_ladder::Wait::Making, making.age);
        let view = cx.entity().downgrade();
        let look = ButtonCustomVariant::new(cx)
            .color(theme.pill_hover.opacity(0.0))
            .foreground(theme.text_dim)
            .hover(design::hover(&theme, Tone::Raised))
            .active(design::pressed(&theme, Tone::Raised));
        let cancel = Button::new(("isolation-cancel", 0usize))
            .label(tr!(CANCEL))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(CHIP))
            .px(px(S2))
            .shaped(Form::Chip)
            .text_size(px(THREAD_META))
            .tab_stop(true)
            .key_context(crate::controls::stop_context("chat-isolation-cancel".to_string()))
            .on_click(move |_, _, cx| {
                view.update(cx, |_, cx| cx.emit(ChatEvent::Isolation(Choice::Cancel))).ok();
            });
        // The words give way to Cancel, which stays inside the pane: what a project's setup says can be as long as its command, and set on one line that is as wide as the text it pushed
        // Cancel out of the pane; it is cut with an ellipsis now (`min_w_0`, `truncate`), so the line is one line high and as wide as the room beside Cancel.
        let line = named(
            div()
                .flex()
                .items_center()
                .gap(px(S2))
                .min_w_0()
                .text_size(px(THREAD_ROW))
                .text_color(dim(theme))
                .child(widgets::spinner(crate::controls::ICON_SMALL, theme.working(), "chat-isolation-spinner"))
                .child(div().min_w_0().truncate().child(SharedString::from(making_words(&making.words, making.age)))),
            || "chat-isolation-making".to_string(),
        );
        div()
            .flex()
            .items_center()
            .gap(px(S2))
            .w_full()
            .min_w_0()
            .child(line)
            .children((!making.stopping && rung.ways.contains(&crate::wait_ladder::Way::Cancel)).then(|| named(div().flex_none().child(cancel), || "chat-isolation-cancel".to_string())))
            .into_any_element()
    }

    /// The one quiet line that the first Task says, once: a copy of the project is made for it, and a press on the chip keeps the work in the folder. Dim, with
    /// nothing to press, so that a person who read it once has nothing more to do with it.
    fn isolation_note_view(&self) -> AnyElement {
        named(
            div().text_size(px(THREAD_ROW)).line_height(px(NOTE_LINE)).text_color(dim(self.theme)).child(tr!(COPY_NOTE)),
            || "chat-isolation-note".to_string(),
        )
        .into_any_element()
    }

    /// Whether the pane has the room for the note under its field, from what the last frame measured of the pane (`starters_room`).
    fn note_has_room(&self, window: &Window) -> bool {
        note_fits(self.starters_room(), |line| note_lines(window, line))
    }

    /// The line of the first Task is in this frame: the window is told, once for this Thread, so that it counts the line as said (`Choice::NoteDrawn`). A line that gave way for
    /// lack of room is not told of, and the window keeps it to be said by the next Thread that draws it.
    fn note_was_drawn(&self, cx: &mut Context<Self>) {
        if !self.placing.note_drawn.replace(true) {
            cx.emit(ChatEvent::Isolation(Choice::NoteDrawn));
        }
    }

    /// What hangs under the field in place of the starters: while the worktree is made, the line that says so with its Cancel, where the pane has the room for it (`making_fits`),
    /// and, in the room of the first Task (`Isolation::note_stands`), the quiet line that says what a Task makes, where the pane has the room for it (`note_fits`); the window is
    /// told when that one is in a frame (`note_was_drawn`).
    pub(super) fn isolation_line(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let isolation = self.isolation_now(cx)?;
        match &isolation.making {
            // A making that is held at a step that did not end well is a card of its own (`isolation_halt`), which gives way as the line does where the pane has no room for it; Escape then
            // still asks for Cancel.
            Some(making) => match &making.halt {
                Some(halt) => {
                    let (measure, running) = self.halt_measure(window, making, halt);
                    halt_lines(halt, measure, running, self.starters_room()).map(|lines| self.isolation_halt_view(making, halt, lines, cx))
                }
                None => making_fits(self.starters_room()).then(|| self.isolation_making_view(making, cx)),
            },
            None => {
                let stands = isolation.note_stands() && self.note_has_room(window);
                if stands {
                    self.note_was_drawn(cx);
                }
                stands.then(|| self.isolation_note_view())
            }
        }
    }

    /// Escape while the worktree is made asks for the same as `Cancel` does, once. Whether it was taken (an Escape that did nothing here goes on to
    /// the other things that it means).
    pub(super) fn isolation_cancel(&mut self, cx: &mut Context<Self>) -> bool {
        match self.isolation_now(cx).and_then(|isolation| isolation.making) {
            Some(making) if !making.stopping => {
                cx.emit(ChatEvent::Isolation(Choice::Cancel));
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    /// The first message of a Thread whose work is to run in a worktree is not said to the agent that is up in the folder: the window makes the worktree and
    /// the Thread goes on in it. Whether this press was taken: it was, with `New worktree` chosen. The words stay in the field until the worktree is there, and
    /// a second press while it is made does nothing.
    ///
    /// A message that is too long to be said at all (`first_message_too_long`) makes no worktree: the Thread in it would hold the words and tell them
    /// without measuring them, and the program drops what is too long and tells nobody, so the person would be left with a worktree and no message. The words
    /// and the files stay in the field and the choice of the worktree stays, and the Thread says why with the line that every other door says
    /// (`NotSentTooLong`), as a quiet note: a red one ends the room and the chip with it, and the cut words would then go to the agent in the folder itself.
    /// `raw` is what the field held at the press, which is kept to tell later what was written in it after (`written_since_press`).
    pub(super) fn isolation_takes(&mut self, text: &str, raw: &str, files: &[String], cx: &mut Context<Self>) -> bool {
        let Some(isolation) = self.isolation_now(cx).filter(|isolation| isolation.worktree) else { return false };
        if isolation.making.is_none() {
            if first_message_too_long(text, files) {
                self.quiet_once(Reason::NotSentTooLong.at(Spot::Note), cx);
            } else {
                self.first_pressed = Some(raw.to_string());
                cx.emit(ChatEvent::Isolation(Choice::Make { words: text.to_string(), files: files.to_vec() }));
            }
        }
        true
    }

    /// What the person wrote in the field after the first message was pressed with a worktree to be made. The words stay in the field while the worktree is made, and while a step that did not
    /// end well holds the making (`halt`), and the field is the person's meanwhile: a change made there is no part of the message that waits to go on. None where nothing was changed, and where
    /// the field was emptied.
    pub(crate) fn written_since_press(&self, cx: &App) -> Option<String> {
        let pressed = self.first_pressed.as_deref()?;
        let now = self.composer.read(cx).value().to_string();
        (now != pressed && !now.trim().is_empty()).then_some(now)
    }

    /// What the field held when the first message was pressed with a worktree to be made, if it was: the window keeps it with a making that is held, so that a window opened again knows the Thread
    /// that holds the same words for the one the making was held for (`Workspace::isolation_found`).
    pub(crate) fn pressed_words(&self) -> Option<String> {
        self.first_pressed.clone()
    }

    /// The words in the field, as they stand, with the blanks around them taken off.
    pub(crate) fn field_words(&self, cx: &App) -> String {
        self.composer.read(cx).value().trim().to_string()
    }

    /// Whether this Thread is in its room (`isolation_room`), asked by the window that is in the middle of an update of its own, where the chip's source (the window) cannot be read.
    pub(crate) fn in_its_room(&self, cx: &App) -> bool {
        self.isolation_room(cx)
    }

    /// A making that was held when a window before this one ended is held for this Thread again: `raw` is what the field held when the message was pressed, so that what is written in it from
    /// now is told from the message (`written_since_press`) when the Thread goes on.
    pub(crate) fn pressed_again(&mut self, raw: String) {
        self.first_pressed = Some(raw);
    }

    /// The worktree is there and the Thread goes on in it, in this pane's place (`Workspace::replace_chat_in_pane`): the first message waits here as one that
    /// is held, which is carried with the rest of the view and told to the agent when it is up, and the field and what was attached to it are empty, so that
    /// the new Thread is not given them twice. What the person wrote in the field after the press (`kept`, from `written_since_press` of the Thread that was left) was not part of the message:
    /// it is theirs still, and the field of this Thread holds it. So is a file that was dropped on the field after the press (the card of the field takes a drop while the worktree is made, though the
    /// field takes no words): only the files that were pressed go with the message.
    pub(crate) fn first_message_goes_on(&mut self, words: String, files: Vec<String>, kept: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.recall.push(&words, &files);
        self.files.retain(|file| !files.contains(&file.path));
        self.hold(words, files, cx);
        self.path_offers.clear();
        self.clear_field(window, cx);
        if let Some(kept) = kept {
            self.composer.update(cx, |input, cx| {
                input.set_value(kept.clone(), window, cx);
                input.set_cursor_position(end_of(&kept), window, cx);
            });
            self.empty = kept.trim().is_empty();
            self.draft_edited = true;
            self.draft_save_now(cx);
            cx.notify();
        }
    }
}
