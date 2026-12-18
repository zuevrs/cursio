use super::handoff::Carry;
use super::managers::{ManagerDo, ManagerLine};
use super::pane_view::HeaderMenuDo;
use super::send::Taker;
use super::*;
use gpui_kit::WeakEntity;

// ---- the menu of a pane ------------------------------------------------------------------------------------------------------

/// Which menu of a pane it is. The right button on the pane's screen brings up the short one: what is done with the text, and where the pane
/// goes. The right button on its head brings up all of it, and so does the `...` of every head, the first head of a window in one row too (his A949k); the window's own lines
/// are another menu with a door of its own (`open_window_menu`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaneMenuKind {
    Screen,
    Head,
}

/// How far above the bottom of its box the words of the caption of a list stand.
const CAPTION_BELOW: f32 = 2.0;

/// How long after the program began git is not asked what has changed in the project that is shown: the first frame does not need it, and a start with a big project should not begin with it.
const CHANGES_CALM_AT_START: Duration = Duration::from_millis(1500);

/// Why `Open scrollback in editor` is greyed: the words of the palette's door when no editor is found (`editor::nobody`, pinned equal).
const NO_EDITOR: &str = tr_const!("No editor was found: Cursor, Zed or VS Code. Install one of them, then try again");

/// What a line of the menu of a pane does.
#[derive(Clone, Debug)]
pub(super) enum LineDo {
    /// What is done to the screen or to the pane.
    Pane(PaneDo),
    /// A line of the head that had no room, or that it does not carry at all.
    Head(HeaderMenuDo),
    /// A way to carry the session on.
    Carry(Carry),
    /// A word about managers.
    Manager(ManagerDo),
    /// Opens the list of the tabs the pane can go to ("Move to…").
    Tabs,
    /// A question beside the Thread, in a fork of it that only reads: its card opens over the pane (`chat_ui/side`).
    Side,
    /// A line of the bar's one menu, carried by the `bar-more` of the first head of a window in one row, which has no bar to have it: a line of the window's menu of that head, which has no
    /// line of the pane's (`one_row.rs`).
    Bar(super::bar_menu::MoreDo),
    /// A line of the menu of a Thread that works on the words that were selected in it when the menu opened (Copy, Ask agent; `Workspace::hold_the_words`). A press on a line of a
    /// menu is a press on the window, which lets go of selected words (and the bar that holds them) before the line is chosen, so the line is given the words to keep.
    Words(PaneDo, String),
    /// A line about the page that a Browser pane shows (the size of its text, Find, Select an element ...): the head's one `...` lists them ahead of the pane's own lines
    /// (`Workspace::page_menu_groups`).
    Page(super::browser_view::PageDo),
    /// A line for the link or the path that was under the pointer where the right button was pressed (`link_lines`, b3453): the first group of the screen's menu.
    Link(LinkDo),
}

/// What a line for a link or a path under the pointer does.
#[derive(Clone, Debug)]
pub(super) enum LinkDo {
    /// The file that a path (or a `file:` address) names is shown in the system's file manager, selected.
    Show(PathBuf),
    /// The page that a web address names opens in the Browser of the window, in the tab it has for pages or a new one.
    Preview(String),
    /// What Quick Look shows for the link: the file in the system's panel, or the page of the address, fetched for it (`Workspace::quick_look_target`).
    QuickLook(crate::quicklook::Target),
}

/// A line of the menu of a pane.
#[derive(Clone, Debug)]
pub(super) struct MenuLine {
    pub label: String,
    /// What a script calls it: `pane-menu-KEY`.
    pub key: String,
    /// The keys that do the same, said at the end of the line.
    pub shortcut: &'static str,
    pub what: LineDo,
    pub enabled: bool,
    /// Why a line that cannot be used is greyed: said when it is rested on.
    pub why_not: Option<&'static str>,
    /// The bold first line of the tip that says why (`Older Cursio server`); none says the reason alone.
    pub why_title: &'static str,
    /// What the line also does, in a word or two at its end before its keys, in plain faint words (`closes tab`); none is "".
    pub note: &'static str,
    /// The picture before the words (a path of the assets). A line with none keeps its place empty while the menu has pictures
    /// (`line_item`), so that the words of every line start in one column.
    pub icon: Option<&'static str>,
    /// It ends the pane: the words and the picture are in the red of the theme.
    pub destructive: bool,
    /// A check stands at the right end of the line: a switch of the bar's menu that is on (`bar_menu::MoreLine::checked`).
    pub checked: bool,
}

impl MenuLine {
    pub(super) fn new(label: impl Into<String>, key: impl Into<String>, shortcut: &'static str, what: LineDo) -> MenuLine {
        MenuLine { label: label.into(), key: key.into(), shortcut, what, enabled: true, why_not: None, why_title: "", note: "", icon: None, destructive: false, checked: false }
    }

    /// The same line with a picture before its words.
    pub(super) fn with_icon(self, icon: &'static str) -> MenuLine {
        MenuLine { icon: Some(icon), ..self }
    }

    /// The line as `describe` says it: its words, and its note in brackets after them.
    pub(super) fn said(&self) -> String {
        if self.note.is_empty() { self.label.clone() } else { format!("{} ({})", self.label, self.note) }
    }

    fn pane(label: &str, key: &str, shortcut: &'static str, what: PaneDo) -> MenuLine {
        MenuLine::new(label, key, shortcut, LineDo::Pane(what))
    }
}

/// What a menu of a pane is made from, as plain data: the lines are made from this and from nothing else (`pane_menu_lines`).
#[derive(Default, Clone)]
pub(super) struct PaneFacts {
    /// Whether the pane shows a Thread (`pane.shows_chat()`): a Thread has no terminal screen to select all of or clear.
    pub shows_chat: bool,
    /// Something is selected on the pane's screen.
    pub selected: bool,
    /// Who takes the words of an ask (`Workspace::taker_for`): the row says "Ask agent" or "Ask agent…", and is greyed when nobody can.
    pub taker: Option<Taker>,
    /// "Zoom pane" or "Unzoom pane".
    pub zoom: Option<MenuLine>,
    /// "Float pane" for a tiled pane, "Dock pane" for a float; greyed with its reason where the pane cannot pop out.
    pub float: Option<MenuLine>,
    /// "New floating pane" (b2273), the line after it; greyed with its reason where the tab keeps three floats already.
    pub new_float: Option<MenuLine>,
    /// The tabs the pane can go to, one line each: the list that "Move to…" opens.
    pub tabs: Vec<MenuLine>,
    /// "New tab": the pane goes out into a tab of its own, the last place of the list that "Move to…" opens (it is none where the pane is all its tab has).
    pub break_out: Option<MenuLine>,
    /// "New window": an agent that runs in this window goes out into a window of its own (`Workspace::can_move_to_window`), the line after "New tab"; in the window of an agent, "Main window",
    /// the way back (`Workspace::window_line`). Both menus have it in the list: the list is the one place that says where a pane can go.
    pub window: Option<MenuLine>,
    /// The chips of the head that had no room, and what the head does not carry at all.
    pub head: Vec<MenuLine>,
    /// What carries the session on.
    pub carry: Vec<MenuLine>,
    /// Marking the agent as a manager, and briefing one.
    pub managers: Vec<MenuLine>,
    /// "Open scrollback in editor": a Terminal's; greyed with its reason where this Mac has no editor.
    pub scrollback: Option<MenuLine>,
    /// "Close pane": says that the tab goes with it where the pane is all its tab has.
    pub close: Option<MenuLine>,
    /// "Restart shell": a Terminal's, in the lines of its screen; greyed with its reason where the pane is no shell, the server is older or the link
    /// is down (`Workspace::restart_not_now`).
    pub restart: Option<MenuLine>,
    /// "Mark as read" for a pane that rings (an agent that finished or failed while nobody looked, or a pane that was marked), "Mark as unread" for one that was looked at
    /// (`Workspace::read_line`, b3705, and for every pane that is no page: b4146): the head's, first in the lines that are of the session.
    pub read: Option<MenuLine>,
    /// The lines for the link or the path under the pointer where the menu was asked for (`link_lines_at`); none where it was not on one, and in the head's menu, which is not
    /// asked from a place on the screen.
    pub link: Vec<MenuLine>,
    /// "Close other panes" (b1618), the line after "Close pane": only where the pane has company in its tab, the floats counted.
    pub close_others: Option<MenuLine>,
    /// "Rename pane…": the card that names the pane (`pane_names.rs`), the last line of the group of what is done to the pane; every pane has it but the page of a new tab.
    pub rename: Option<MenuLine>,
    /// "Reset terminal": the terminal of the pane made new (`pane_reset.rs`), between Clear screen and Restart shell; a Terminal has it.
    pub reset: Option<MenuLine>,
}

/// The lines of the menu of a pane: groups, with a line drawn between one and the next.
pub(super) struct PaneMenuLines {
    pub groups: Vec<Vec<MenuLine>>,
}

impl PaneMenuLines {
    /// The keys of the lines, in the order they are shown, one list for each group.
    #[cfg(test)]
    pub(super) fn keys(&self) -> Vec<Vec<&str>> {
        self.groups.iter().map(|group| group.iter().map(|line| line.key.as_str()).collect()).collect()
    }

    /// What `describe` says of the menu: the labels, in order, with what a line also does in brackets (`Close pane (closes tab)`), and what
    /// cannot be done now says so.
    pub(super) fn says(&self) -> String {
        let mut words: Vec<String> = Vec::new();
        for line in self.groups.iter().flatten() {
            words.push(if line.enabled { line.said() } else { format!("{} (not now)", line.said()) });
        }
        words.join(", ")
    }
}

/// "Ask agent" with the keys that do the same: where it is taken to is said by `taker` ("Ask agent…" is a list of agents to pick
/// from). Where nobody can take the words there is no line: a grey one has no tip to say why, and a line that cannot apply is left out.
fn ask_line(taker: Taker) -> Option<MenuLine> {
    let (label, what) = match taker {
        Taker::Nobody => return None,
        Taker::Pick => (tr!("Ask agent\u{2026}"), PaneDo::AskWhich),
        _ => (tr!("Ask agent"), PaneDo::Ask),
    };
    Some(MenuLine::pane(label, "ask", crate::keymap::live::shown("ask-agent"), what).with_icon(assets::BOT))
}

/// The lines that are about the text: Copy and Ask agent while something is selected, then Paste and, for a Terminal, Select all (a Thread
/// has no terminal screen to select all of).
fn screen_groups(shows_chat: bool, selected: bool, taker: Option<Taker>) -> Vec<Vec<MenuLine>> {
    let mut about_text = Vec::new();
    if selected {
        about_text.push(MenuLine::pane(tr!("Copy"), "copy", crate::keymap::live::shown("copy"), PaneDo::Copy).with_icon(assets::COPY));
        about_text.extend(ask_line(taker.unwrap_or(Taker::Nobody)));
    }
    let mut rest = vec![MenuLine::pane(tr!("Paste"), "paste", crate::keymap::live::shown("paste"), PaneDo::Paste).with_icon(assets::PASTE)];
    if !shows_chat {
        rest.push(MenuLine::pane(tr!("Select all"), "select-all", crate::keymap::live::shown("select-all"), PaneDo::SelectAll).with_icon(assets::SCAN));
    }
    vec![about_text, rest]
}

/// The two lines that split the pane. Their acts are the head's (`HeaderMenuDo::SplitRight` and `SplitDown`), which a head that has folded
/// its buttons also lists: `pane_menu_lines` drops a line of the head that a line above it already is, so that none is said twice.
fn split_lines() -> [MenuLine; 2] {
    [
        MenuLine::new(tr!("Split right"), "split-right", crate::keymap::live::shown("split-right"), LineDo::Head(HeaderMenuDo::SplitRight)).with_icon(assets::SPLIT_RIGHT),
        MenuLine::new(tr!("Split down"), "split-down", crate::keymap::live::shown("split-down"), LineDo::Head(HeaderMenuDo::SplitDown)).with_icon(assets::SPLIT_DOWN),
    ]
}

/// What is done to the screen of a Terminal besides the text, in two groups: looking for something in it or reading it as a file, and making it clean or new (clear it, make the
/// terminal new, start the shell again). (`scrollback` is the line that `Workspace::pane_facts` made, greyed where this Mac has no editor.)
fn screen_lines(scrollback: Option<MenuLine>, reset: Option<MenuLine>, restart: Option<MenuLine>) -> [Vec<MenuLine>; 2] {
    let find = MenuLine::pane(tr!("Find"), "find", crate::keymap::live::shown("find"), PaneDo::Find).with_icon(assets::SEARCH);
    let clear = MenuLine::pane(tr!("Clear screen"), "clear", crate::keymap::live::shown("clear-screen"), PaneDo::Clear).with_icon(assets::ERASER);
    [std::iter::once(find).chain(scrollback).collect(), std::iter::once(clear).chain(reset).chain(restart).collect()]
}

/// "Restart shell": the pane's shell ended and a fresh login shell started in the same folder, place and name, with the old lines kept above a quiet
/// mark. It has no key of its own (a key that ends a shell is not given to a finger by accident). `not_now` greys it, with the reason in a tip.
fn restart_line(not_now: Option<restart::NotNow>) -> MenuLine {
    MenuLine {
        enabled: not_now.is_none(),
        why_not: not_now.map(|why| why.says),
        why_title: not_now.map_or("", |why| why.title),
        ..MenuLine::pane(tr!("Restart shell"), "restart", "", PaneDo::Restart).with_icon(assets::RELOAD)
    }
}

/// "Reset terminal": the pane's terminal made new, with its modes and the lines above its screen (`pane_reset.rs`). It has no key of its own: the palette has the command.
fn reset_line() -> MenuLine {
    MenuLine::pane(tr!("Reset terminal"), "reset", "", PaneDo::Reset).with_icon(assets::UNDO)
}

/// "Rename pane…": the name that a person gives the pane (`pane_names.rs`). It has no key of its own: the palette has the command.
fn rename_line() -> MenuLine {
    MenuLine::pane(tr!("Rename pane\u{2026}"), "rename", "", PaneDo::Rename).with_icon(assets::PENCIL)
}

/// "Close pane": red, with its keys; where the pane is all its tab has the line says that the tab goes with it, as the lines of the list of
/// tabs do (`alone`).
fn close_line(alone: bool) -> MenuLine {
    MenuLine {
        note: if alone { tr!(move_pane::CLOSES_TAB) } else { "" },
        destructive: true,
        ..MenuLine::pane(tr!("Close pane"), "close", crate::keymap::live::shown("close-pane"), PaneDo::Close).with_icon(assets::CLOSE)
    }
}

/// "Close other panes" (b1618, Rex Beta's `pane.close_others`): every other pane of the tab, the floats among them, is closed, with the asks that closing one pane has
/// (`Workspace::close_other_panes`). It has no key of its own, and it is not red: the pane the menu is of stays.
fn close_others_line() -> MenuLine {
    MenuLine::pane(tr!("Close other panes"), "close-others", "", PaneDo::CloseOthers).with_icon(assets::MINUS)
}

/// "Open scrollback in editor", the screen of a Terminal read as a file. Where this Mac has no editor (`listed` is false) the line is there,
/// greyed, and says what is missing.
fn scrollback_line(listed: bool) -> MenuLine {
    MenuLine {
        enabled: listed,
        why_not: (!listed).then_some(tr!(NO_EDITOR)),
        ..MenuLine::pane(tr!("Open scrollback in editor"), "open-scrollback", "", PaneDo::OpenScrollback).with_icon(assets::FILE_TEXT)
    }
}

/// The lines for a link or a path under the pointer (b3453; Rex Beta lists `Show in Finder` for a path and `Preview` for a link first in the menu of a pane): `Show in Finder` (`Show
/// in Explorer` on a PC) for a path that names a file that is there, or a `file:` address of one, and `Preview` for a web address, which opens the page in the Browser of the window
/// and not in the person's own browser. A Mac's menu has `Quick Look \u{201c}name\u{201d}` after either, as Rex Beta's does: the file, or the page of the address, in the system's panel (the
/// panel is the Mac's own, so a PC has no such line). A mail address, an FTP address and a link that starts a program have no line here: the system has its own door for those, and the
/// Browser shows none of them.
pub(super) fn link_lines(link: &crate::links::Link) -> Vec<MenuLine> {
    let quick_look = |target: crate::quicklook::Target| {
        let label = tr_f!("Quick Look \u{201c}{name}\u{201d}", name = crate::quicklook::name_of(&target));
        (!crate::os_words::windows_words()).then(|| MenuLine::new(label, "link-quick-look", crate::keymap::live::shown("quick-look"), LineDo::Link(LinkDo::QuickLook(target))).with_icon(assets::EYE))
    };
    let file = link.file.as_ref().map(|file| file.path.clone()).or_else(|| crate::links::local_file(&link.uri));
    if let Some(path) = file {
        let label = tr!(crate::os_words::file_words(tr_const!("Show in Finder")));
        let show = MenuLine::new(label, "link-show", "", LineDo::Link(LinkDo::Show(path.clone()))).with_icon(assets::FOLDER_OPEN);
        return std::iter::once(show).chain(quick_look(crate::quicklook::Target::File(path))).collect();
    }
    if crate::links::apps::is_web(&link.uri) {
        let preview = MenuLine::new(tr!("Preview"), "link-preview", "", LineDo::Link(LinkDo::Preview(link.uri.clone()))).with_icon(assets::GLOBE);
        return std::iter::once(preview).chain(quick_look(crate::quicklook::Target::Web(link.uri.clone()))).collect();
    }
    Vec::new()
}

/// Where a line of the head's menu stands, in the order that the menu draws them: what is done to the pane (its number is one of its names, beside Rename), what the head shows of the
/// Thread and of what runs in the pane, the ways to carry the Thread on, what is taken out of it, what the Thread is (its mark, its folders, its agent's settings, its managers), and
/// Sleep with the notices at the foot.
#[derive(Clone, Copy)]
enum Part {
    Pane,
    Shows,
    Carry,
    Taken,
    Session,
    Tail,
}

/// How many places the head's lines have (`Part`).
const PARTS: usize = 6;

/// The place of a line of the head: by what it does, whatever its words are.
fn part_of(what: &LineDo) -> Part {
    match what {
        LineDo::Head(HeaderMenuDo::CopyPaneNumber) => Part::Pane,
        LineDo::Head(HeaderMenuDo::CopySessionId(_) | HeaderMenuDo::CopyThreadMarkdown | HeaderMenuDo::ExportThread | HeaderMenuDo::ExportThreadMarkdown) => Part::Taken,
        LineDo::Head(HeaderMenuDo::MarkThreadUnread | HeaderMenuDo::AddFolder | HeaderMenuDo::OmpSettings) => Part::Session,
        LineDo::Head(HeaderMenuDo::Sleep | HeaderMenuDo::Wake | HeaderMenuDo::Notices) => Part::Tail,
        _ => Part::Shows,
    }
}

/// The lines of the menu `kind` of a pane, in the order of one list for both: the link or the path under the pointer, for the screen's menu only (Show in Finder for a
/// path, Preview for a web address: b3453) | the text (Copy and Ask agent while something is selected, Paste, Select all) | what is done to the pane (Split right, Split down,
/// Float pane or Dock pane, New floating pane | Zoom, Rename pane…, Move to…, which opens the list of the places it can go to) | the screen of a Terminal (Find, Open scrollback in
/// editor, Clear screen, Reset terminal, Restart shell) | Close pane and, where the pane has company, Close other panes at the very end. The menu of the head has all of that, and
/// between the screen's lines and Close what the head alone has, as three families with a line between them: what is done to the pane (its number, beside Rename), what is done to
/// its Thread (the switch to the Terminal and what runs in the pane, then Fork and the other ways to carry it on, then what is copied and exported, then its mark, its folders, its settings
/// and its managers), and last Sleep and the notices. Nothing is only in the right button's menu but the lines for a link under the pointer, and a Thread keeps the lines that apply
/// to it. None of the bar's lines is in it: where a head carries them (`Workspace::window_groups_of`), its `bar-more` opens them as a menu of their own.
pub(super) fn pane_menu_lines(kind: PaneMenuKind, facts: PaneFacts) -> PaneMenuLines {
    let PaneFacts { shows_chat, selected, taker, zoom, float, new_float, tabs, break_out, window, head, carry, managers, scrollback, close, restart, read, link, close_others, rename, reset } = facts;
    // ONE line goes to the places that a pane can go to (a tab, a tab of its own, a window): they are a list of their own, which the line opens in place of the menu (`open_move_list`).
    let move_to = (!tabs.is_empty() || break_out.is_some() || window.is_some()).then(|| MenuLine::new(tr!("Move to\u{2026}"), "move", "", LineDo::Tabs).with_icon(assets::SWAP));
    let mut groups = screen_groups(shows_chat, selected, taker);
    // What the right button is on stands first: the link or the path of the screen's text that is under it (`link_lines`), a group of its own.
    if kind == PaneMenuKind::Screen {
        groups.insert(0, link);
    }
    // What is done to the pane: how it stands among the others (split it, make it float), then what it is called and how it is shown (zoom, rename, its number) and where it goes. Each
    // group has one to four lines (`at_most_four`).
    groups.push(split_lines().into_iter().chain(float).chain(new_float).collect());
    let mut about_pane: Vec<MenuLine> = zoom.into_iter().chain(rename).collect();
    let screen: Vec<Vec<MenuLine>> = if shows_chat { Vec::new() } else { screen_lines(scrollback, reset, restart).into() };
    let mut of_the_thread: Vec<Vec<MenuLine>> = Vec::new();
    if kind == PaneMenuKind::Head {
        let shown: Vec<String> = groups.iter().chain(&screen).flatten().chain(&about_pane).map(|line| line.key.clone()).collect();
        let mut parts: Vec<Vec<MenuLine>> = (0..PARTS).map(|_| Vec::new()).collect();
        // ONE line says what the mark of a pane can be made now. A pane that rings has `Mark as read` and nothing offers `Mark as unread` over it (it is unread). One that does not ring has
        // `Mark as unread`: the Thread's own line where the Thread has one (`thread_unread.rs`: it brings the `New` line back and rings the pane too, `line_do`), else the pane's.
        let rings = read.as_ref().is_some_and(|line| line.key == "mark-read");
        let thread_marks = !rings && head.iter().any(is_thread_mark);
        // What the session is (its mark, its folders and settings, its managers) stands apart from what is taken out of it (its id, its document, its export): the two exports are
        // never cut apart, as a chop of the whole run into fours did.
        parts[Part::Session as usize] = read.into_iter().filter(|line| !(thread_marks && line.key == "mark-unread")).collect();
        for line in head.into_iter().filter(|line| !shown.contains(&line.key) && !(rings && is_thread_mark(line))).map(pictured) {
            parts[part_of(&line.what) as usize].push(line);
        }
        parts[Part::Carry as usize].extend(carry.into_iter().map(pictured));
        parts[Part::Session as usize].extend(managers.into_iter().map(pictured));
        about_pane.append(&mut parts[Part::Pane as usize]);
        // The head's order, which is also the order of what a person does with a Thread: how it is shown, where it is carried on, what is taken out of it, what it is, then Sleep. What is shown
        // and the ways to carry it on are one group while they are four lines or fewer: two lines that stand side by side have no need of a divider between them.
        let mut take = |part: Part| std::mem::take(&mut parts[part as usize]);
        let (shows, carries) = (take(Part::Shows), take(Part::Carry));
        if shows.len() + carries.len() <= controls::MOST_IN_A_GROUP {
            of_the_thread.push(shows.into_iter().chain(carries).collect());
        } else {
            of_the_thread.extend([shows, carries]);
        }
        of_the_thread.extend([take(Part::Taken), take(Part::Session), take(Part::Tail)]);
    }
    about_pane.extend(move_to);
    groups.push(about_pane);
    groups.extend(screen);
    groups.extend(of_the_thread);
    groups.push(close.into_iter().chain(close_others).collect());
    PaneMenuLines { groups: at_most_four(groups.into_iter().filter(|group| !group.is_empty()).collect()) }
}

/// Every group of a menu has one to four lines: a group that has more is cut into groups of about the same size, in the order of its lines.
fn at_most_four(groups: Vec<Vec<MenuLine>>) -> Vec<Vec<MenuLine>> {
    let mut cut = Vec::new();
    for group in groups {
        let mut lines = group.into_iter();
        for size in controls::balanced(lines.len(), controls::MOST_IN_A_GROUP) {
            cut.push(lines.by_ref().take(size).collect());
        }
    }
    cut
}

/// Whether a line of the head is the Thread's own `Mark as unread`.
fn is_thread_mark(line: &MenuLine) -> bool {
    matches!(line.what, LineDo::Head(HeaderMenuDo::MarkThreadUnread))
}

/// The line of a menu for the mark that a pane can be given (`Workspace::read_line`): `Mark as read` with the bell where the pane rings (`rings`: the ring is put out), `Mark as unread` with the
/// bell and its dot where it does not (the ring is lit again). The Thread's own `Mark as unread` (`thread_unread.rs`) is the same act for a pane that shows a Thread and has the same dot.
pub(super) fn mark_line(rings: bool) -> MenuLine {
    let (label, key, what, icon) =
        if rings { (tr!("Mark as read"), "mark-read", PaneDo::MarkRead, assets::BELL) } else { (tr!("Mark as unread"), "mark-unread", PaneDo::MarkUnread, assets::BELL_DOT) };
    MenuLine::new(label, key, "", LineDo::Pane(what)).with_icon(icon)
}

/// The pictures of the lines that are made where the pane is known (`move_pane`, `float`, the menu's own `window` line) and so are not given by `act_icon`. Said here beside it, so that
/// the one test (`no_two_lines_of_a_panes_menu_share_a_picture`) holds the whole list: a line has a picture of its own, and a pair that did the same thing (Zoom and Move to window, Picture in
/// picture and New floating pane) is told apart by it.
pub(super) mod picture {
    use crate::assets;
    pub(crate) const ZOOM: &str = assets::MAXIMIZE;
    pub(crate) const UNZOOM: &str = assets::MINIMIZE;
    pub(crate) const FLOAT: &str = assets::PIP;
    pub(crate) const FLOAT_BACK: &str = assets::PIP_BACK;
    pub(crate) const NEW_FLOAT: &str = assets::PLUS;
    /// A tab in the list of "Move to…": the picture that the palette's list of tabs gives a tab.
    pub(crate) const TAB: &str = assets::PROMPT;
    /// "New tab" in that list: a plus, as the palette's `Move pane to new tab` has.
    pub(crate) const NEW_TAB: &str = assets::PLUS;
    pub(crate) const TO_WINDOW: &str = assets::OPEN;
    /// The line that stops something (`Stop task run`, `End` of a row): the one square that stops anything (`controls::stop_mark`), and no other shape.
    pub(crate) const STOP: &str = assets::SQUARE; // look-allow: the one stop square, as the picture of a line that stops something
}

/// The picture of what a line of the head does, for every act that `HeaderMenuDo` has. `pane_view` makes these rows and knows no pictures; the menu gives them one. There is no `_` arm,
/// so that an act that is added does not build until it has a picture here, or is said to be a fact (a branch, a status, a count of subagents), which is told and not done and has none:
/// a line of a menu cannot ship bare. No two lines of one menu have the same picture: the three that copy, the two that export and the one that opens the list of notices each have their
/// own, and the bell is the mark's alone (`read_marks`). Sleep and Wake share the crescent, the one mark of a Thread that sleeps (`assets::MOON`): a Thread has one of them, never both.
fn head_act_icon(what: &HeaderMenuDo) -> Option<&'static str> {
    use HeaderMenuDo as Act;
    Some(match what {
        Act::SwitchForm(crate::agents::Form::Terminal) => assets::TERMINAL,
        Act::SwitchForm(crate::agents::Form::Chat) => assets::CHAT,
        Act::SetUp => assets::SLIDERS_HORIZONTAL,
        Act::Track(_) => assets::EYE,
        Act::NotAnAgent(_) => assets::BELL_OFF,
        Act::Info => return None,
        Act::GoToManager(_) => assets::ARROW_LEFT,
        Act::Services => assets::PLUG,
        Act::Processes => assets::LIST,
        Act::Roster => assets::KANBAN,
        Act::SplitRight => assets::SPLIT_RIGHT,
        Act::SplitDown => assets::SPLIT_DOWN,
        Act::CopySessionId(_) => assets::LINK,
        // A plugin's command, as the palette draws one (`Choice::PluginCommand`).
        Act::Plugin { .. } => assets::ZAP,
        Act::OmpSettings => assets::SETTINGS,
        Act::FindInThread => assets::SEARCH,
        Act::Wake | Act::Sleep => assets::MOON,
        Act::CopyPaneNumber => assets::LIST_ORDERED,
        // The list of what the window said is information, not a warning: the triangle is for what needs the person (a failed turn, an ask) everywhere else in the window.
        Act::Notices => assets::INFORMATION_CIRCLE,
        Act::CopyThreadMarkdown => assets::CODE_BLOCK,
        Act::ExportThread => assets::ARROW_DOWN,
        Act::ExportThreadMarkdown => assets::FILE_TEXT,
        Act::MarkThreadUnread => assets::BELL_DOT,
        Act::RunTask(crate::worktree::run::Action::Run) => assets::PLAY,
        Act::RunTask(crate::worktree::run::Action::Test) => assets::CHECK,
        Act::RunTask(crate::worktree::run::Action::Build) => assets::WRENCH,
        Act::StopTaskRun => picture::STOP,
        Act::AddFolder => assets::FOLDER_PLUS,
        // The sound of a scene: the line that does what the speaker of the head does, the one that sets the volume and the one that sets the ambience.
        Act::SceneSound => assets::VOLUME_HIGH,
        Act::SceneVolume => assets::VOLUME_UP,
        Act::SceneAmbience => assets::AUDIO_LINES,
    })
}

/// The picture of a way to carry a session on: a fork is a branch, as the Thread's own Fork button has it, and a hand-off goes on to another agent.
pub(super) fn carry_icon(what: Carry) -> &'static str {
    match what {
        Carry::Fork => assets::GIT_BRANCH,
        Carry::HandOff(_) | Carry::Door => assets::ARROW_RIGHT,
    }
}

/// The picture of a line about managers: a manager wears the crown, a brief goes to it, and the mark that is taken off steps down.
fn manager_icon(what: ManagerDo) -> &'static str {
    match what {
        ManagerDo::Adopt => assets::CROWN,
        ManagerDo::Brief => assets::SEND,
        ManagerDo::Unmake => assets::CHEVRONS_DOWN,
        ManagerDo::Reply => assets::SQUARE_PEN,
    }
}

/// The picture that a line has from what it does, for the lines whose makers (`pane_view`, `managers`, the carry lines) know no pictures. The lines that are made where the pane is known
/// (`Workspace::move_lines`, `mark_line`) and the lines of the bar, the page and a link come with their own, and none is given here.
pub(super) fn act_icon(what: &LineDo) -> Option<&'static str> {
    match what {
        LineDo::Head(what) => head_act_icon(what),
        LineDo::Carry(what) => Some(carry_icon(*what)),
        LineDo::Manager(what) => Some(manager_icon(*what)),
        LineDo::Side => Some(assets::PANEL_RIGHT),
        LineDo::Pane(_) | LineDo::Words(..) | LineDo::Tabs | LineDo::Bar(_) | LineDo::Page(_) | LineDo::Link(_) => None,
    }
}

/// The line with the picture that `act_icon` has for it, unless it has one already.
pub(super) fn pictured(line: MenuLine) -> MenuLine {
    match (line.icon, act_icon(&line.what)) {
        (None, Some(icon)) => line.with_icon(icon),
        _ => line,
    }
}

/// Whether a line of the menu of a pane is drawn, on a system that is Windows (`windows`) or is not. A Mac draws a line that cannot be used greyed and says why when it is rested on;
/// a PC's menu leaves that line out, for its reason is a tip that waits for a pointer at rest, and a grey line that says no word on why only puzzles: the line comes back where it
/// can be used. The one rule for every line that greys (Float pane, Open scrollback in editor, Restart shell), whatever the reason.
pub(super) fn drawn_as(windows: bool, line: &MenuLine) -> bool {
    line.enabled || !windows
}

/// A line of a menu of a pane, as the library draws it: a picture, the words, the keys that do the same, and for the line that opens a list
/// a mark that it does. `aligned` says that some line of the menu has a picture: one that has none keeps the place empty. A line that cannot
/// be used is greyed, takes no click, and says why when it is rested on.
fn line_item(line: MenuLine, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, this: WeakEntity<Workspace>, theme: Theme, aligned: bool) -> PopupMenuItem {
    let MenuLine { label, key, shortcut, what, enabled, why_not, why_title, note, icon, destructive, checked } = line;
    let opens_list = matches!(what, LineDo::Tabs);
    crate::controls::menu_item(move |_, _| {
        let keys = (!shortcut.is_empty()).then(|| shortcut.into());
        let icon = icon.or(aligned.then_some(assets::BLANK));
        let look = controls::MenuLook { icon, keys, note: (!note.is_empty()).then(|| note.into()), destructive };
        let row = controls::menu_line(label.clone(), look, enabled, theme)
            .id(SharedString::from(key.clone()))
            .when(opens_list, |row| row.child(div().flex_none().child(glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, theme.text_dim))))
            .when(checked, |row| row.child(div().flex_none().child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
            .when_some(why_not, |row, why| {
                if why_title.is_empty() {
                    // A reason is said whole, with the one thing to do: the tip of a name is cut to a line, and a sentence that is cut loses its end.
                    row.tooltip(widgets::tip_of(why.to_string(), None, theme))
                } else {
                    row.tooltip(widgets::tip_with(why_title.to_string(), why.to_string(), theme))
                }
            });
        let key = key.clone();
        probe::named(row, move || format!("pane-menu-{key}"))
    })
    .disabled(!enabled)
    .on_click(move |_, window, cx| {
        let what = what.clone();
        this.update(cx, |this, cx| this.line_do(what, id, at, window, cx)).ok();
    })
}

impl Workspace {
    /// Opens the short menu of a pane where the right button was pressed on its screen. The keyboard goes to it, to be given back when it is
    /// closed.
    pub(super) fn open_pane_menu(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_menu_of_pane(id, at, PaneMenuKind::Screen, window, cx);
    }

    /// The whole menu of a pane, which the right button on its head brings up, and the `...` of every head.
    pub(super) fn open_head_menu(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_menu_of_pane(id, at, PaneMenuKind::Head, window, cx);
    }

    /// The window's menu, which the `bar-more` of the head that carries the window's lines opens (`carries_window_lines`: the first head of a window in one row, which has no bar to
    /// have them): the bar's lines and the list of notices, and not one line of the pane's. A head that carries none has no such button, and nothing is opened for it.
    pub(super) fn open_window_menu(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let groups = self.window_groups_of(id, cx);
        if groups.is_empty() {
            return;
        }
        self.note_focus(id, cx);
        self.open_menu_lines(id, at, PaneMenuLines { groups }, window, cx);
    }

    /// The line of the list of "Move to…" that is about windows (`agent_window.rs`): "New window" where the agent in the pane is in the window it began in (it goes out into a window of its
    /// own), "Main window" where it is in a window of its own (it goes back to the window it came from, which is still there). A pane that can do neither has none.
    pub(super) fn window_line(&self, id: PaneId, cx: &gpui_kit::App) -> Option<MenuLine> {
        let keys = crate::keymap::live::shown("move-to-window");
        if self.can_move_to_window(id, cx) {
            Some(MenuLine::pane(tr!("New window"), "move-to-window", keys, PaneDo::MoveToWindow).with_icon(picture::TO_WINDOW))
        } else if self.can_move_back_to_window(id, cx) {
            Some(MenuLine::pane(tr!("Main window"), "move-back-to-window", keys, PaneDo::MoveBackToWindow).with_icon(picture::TO_WINDOW))
        } else {
            None
        }
    }

    /// What is known of a pane where its menu is opened, as much of it as the menu `kind` has lines for.
    pub(super) fn pane_facts(&self, id: PaneId, kind: PaneMenuKind, cx: &gpui_kit::App) -> PaneFacts {
        self.pane_facts_as(crate::caption::windows_window(), id, kind, cx)
    }

    /// `pane_facts` for a window of a PC (`windows`) or not, so that one test says both.
    pub(super) fn pane_facts_as(&self, windows: bool, id: PaneId, kind: PaneMenuKind, cx: &gpui_kit::App) -> PaneFacts {
        // A line that cannot be used is greyed on a Mac, with its reason in a tip; a PC's menu leaves it out (`drawn_as`).
        let drawn = |line: Option<MenuLine>| line.filter(|line| drawn_as(windows, line));
        let shows_chat = self.panes.get(&id).is_some_and(Pane::shows_chat);
        let selected = self.selected_in(id, cx).is_some();
        let moves = self.move_lines(id, cx);
        // The pane that is all its tab has takes the tab with it when it is closed: the line says so.
        let in_tab = self.tab_of_pane(id).and_then(|ix| self.tabs.get(ix)).map(|tab| self.float.panes(tab).len());
        let mut close = close_line(in_tab == Some(1));
        // Where something runs in the pane, the note says what the press does to it, in place of the one that says the tab goes (`close_words.rs`).
        if let Some(note) = self.close_note_of_pane(id, cx) {
            close.note = note;
        }
        // A pane with company has the line that closes the others, which a pane that is all its tab has no use for.
        let close_others = in_tab.filter(|panes| *panes > 1).map(|_| close_others_line());
        // A Thread has no screen to read as a file.
        let scrollback = (!shows_chat).then(|| scrollback_line(self.scrollback_door_listed(id, &crate::editor::found())));
        let restart = (!shows_chat).then(|| restart_line(self.restart_not_now(id, cx)));
        let rename = self.can_rename_pane(id).then(rename_line);
        let reset = (!shows_chat && self.can_reset_terminal(id)).then(reset_line);
        PaneFacts {
            shows_chat,
            selected,
            taker: selected.then(|| self.taker_for(id, cx)),
            zoom: moves.zoom,
            float: drawn(moves.float),
            new_float: drawn(moves.new_float),
            tabs: moves.tabs,
            break_out: moves.break_out,
            window: self.window_line(id, cx),
            head: if kind == PaneMenuKind::Head {
                self.header_menu_rows(id, cx)
                    .into_iter()
                    .map(|(label, key, what, enabled)| {
                        // The key beside a line that has one: the sign of Find that had no room in the head is Command-F, and the switch that the head
                        // does not draw (no room, or the person hid it) is its own key (`switch-form`).
                        let keys = match what {
                            HeaderMenuDo::FindInThread => crate::keymap::live::shown("find"),
                            HeaderMenuDo::SwitchForm(_) => crate::keymap::live::shown("switch-form"),
                            _ => "",
                        };
                        MenuLine { enabled, ..MenuLine::new(label, key, keys, LineDo::Head(what)) }
                    })
                    .collect()
            } else {
                Vec::new()
            },
            carry: if kind == PaneMenuKind::Screen {
                Vec::new()
            } else {
                // A fork that the agent has no way to make itself begins a new session from a summary of the Thread: the line says so before it is pressed.
                let by_summary = self.carry_forks_by_summary(id, cx);
                let mut carry: Vec<MenuLine> = self
                    .carry_lines(id, cx)
                    .into_iter()
                    .map(|(label, key, what)| {
                        let note = if by_summary && matches!(what, Carry::Fork) { tr!("from a summary") } else { "" };
                        MenuLine { note, ..MenuLine::new(label, key, "", LineDo::Carry(what)) }
                    })
                    .collect();
                // A side is asked of a Thread, whichever way its agent forks, so its line is not one of the carries: it is added here, under
                // them, for a Thread that may have a side (or has its card open).
                if self.side_thread_in(id, cx).is_some() {
                    carry.push(MenuLine::new(tr!("Ask on the side"), "side", crate::keymap::live::shown("ask-on-the-side"), LineDo::Side));
                }
                carry
            },
            managers: if kind == PaneMenuKind::Head {
                self.manager_lines(id, cx)
                    .into_iter()
                    .map(|ManagerLine { label, key, what, why_not }| MenuLine {
                        why_not,
                        why_title: tr!("Older Cursio server"),
                        enabled: why_not.is_none(),
                        ..MenuLine::new(label, key, "", LineDo::Manager(what))
                    })
                    .collect()
            } else {
                Vec::new()
            },
            scrollback: drawn(scrollback),
            close: Some(close),
            restart: drawn(restart),
            read: if kind == PaneMenuKind::Head { self.read_line(id, cx) } else { None },
            // What is under the pointer is known where the menu is asked for (`link_lines_at`), not for a pane.
            link: Vec::new(),
            close_others,
            rename,
            reset,
        }
    }

    /// Opens the menu `kind` of a pane. A Browser pane and a page (the new tab's page, `start_tab.rs`) have the menu of what is done to the pane itself (`browser_menu_lines`): a page lies
    /// over a Thread whose agent is warm and was chosen by nobody, so its session to copy, its fork and its agent's settings would be doors to nothing while nothing is chosen.
    fn open_menu_of_pane(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, kind: PaneMenuKind, window: &mut Window, cx: &mut Context<Self>) {
        self.note_focus(id, cx);
        let is_page = self.panes.get(&id).is_some_and(|pane| pane.page);
        let mut menu = if self.is_browser_pane(id) || is_page {
            self.browser_menu_lines(id, cx)
        } else {
            pane_menu_lines(kind, PaneFacts { link: self.link_lines_at(id, at, kind, cx), ..self.pane_facts(id, kind, cx) })
        };
        self.hold_the_words(id, &mut menu, cx);
        self.open_menu_lines(id, at, menu, window, cx);
    }

    /// The lines for the link or the path under `at`, the point of the window where the right button was pressed on the screen of `id` (`link_lines`): none in the head's menu, which
    /// is not asked from a place on the screen, none in a Thread, whose links are its own, and none where the pointer is on neither.
    fn link_lines_at(&self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, kind: PaneMenuKind, cx: &gpui_kit::App) -> Vec<MenuLine> {
        let Some(pane) = self.panes.get(&id).filter(|pane| kind == PaneMenuKind::Screen && !pane.shows_chat()) else {
            return Vec::new();
        };
        pane.view.read(cx).link_under(at, cx).map_or_else(Vec::new, |link| link_lines(&link))
    }

    /// Does what a line for a link or a path says, the menu being put away: shows the file in the system's file manager, or opens the page in the Browser of the window (the door that
    /// a web link goes in when the setting `Web links` says Cursio: `TerminalViewEvent::OpenWebLink`).
    fn link_do(&mut self, what: LinkDo, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            LinkDo::Show(path) => files::open(&path, files::Open::Show),
            LinkDo::Preview(page) => {
                self.browser_open_url(&page, window, cx);
                self.touch(cx);
            }
            LinkDo::QuickLook(target) => self.quick_look_target(target, cx),
        }
    }

    /// The words that are selected in a pane, which Copy, Ask agent and the key that asks work on: what the bar over a Thread's selection holds while the pane shows a Thread, else
    /// what is selected on the pane's screen. The transcript of a Thread is not the terminal that stands under it, and the selection of one is not the other's.
    pub(super) fn selected_in(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.panes.get(&id)?;
        match &pane.chat {
            Some(chat) if pane.shows_chat() => chat.read(cx).bar_words(),
            _ => pane.terminal.read(cx).selection_text(),
        }
    }

    /// Gives the lines of a Thread's menu that work on words (Copy, Ask agent) the words that are selected in it as the menu opens. A press on a line is a press on the window, which
    /// lets go of the selection (and the bar that holds its words) before the line is chosen, so a line could not read them then. A Terminal's selection is the screen's and stays,
    /// so its lines read it when they are chosen, as they always did.
    fn hold_the_words(&self, id: PaneId, menu: &mut PaneMenuLines, cx: &gpui_kit::App) {
        if !self.panes.get(&id).is_some_and(Pane::shows_chat) {
            return;
        }
        let Some(words) = self.selected_in(id, cx) else { return };
        for line in menu.groups.iter_mut().flatten() {
            let what = match line.what {
                LineDo::Pane(what @ (PaneDo::Copy | PaneDo::Ask | PaneDo::AskWhich)) => what,
                _ => continue,
            };
            line.what = LineDo::Words(what, words.clone());
        }
    }

    /// The menu of a pane that is the Browser (the head's `...`, a right press on its head): what is done to a pane (split it, zoom it, move it to another tab or break it out
    /// to a tab of its own) and close it. The lines of a screen's text and of the shell that stands under it are not here: the pane shows a page, and there is no text of its own
    /// to copy and no shell to find in, clear or restart.
    pub(super) fn browser_menu_lines(&self, id: PaneId, cx: &gpui_kit::App) -> PaneMenuLines {
        let moves = self.move_lines(id, cx);
        let move_to = (!moves.tabs.is_empty() || moves.break_out.is_some()).then(|| MenuLine::new(tr!("Move to\u{2026}"), "move", "", LineDo::Tabs).with_icon(assets::SWAP));
        let in_tab = self.tab_of_pane(id).and_then(|ix| self.tabs.get(ix)).map(|tab| self.float.panes(tab).len());
        // The head of a Browser pane has ONE `...`: the page's lines come first, then a rule, then the pane's.
        let mut groups = if self.is_browser_pane(id) { self.page_menu_groups() } else { Vec::new() };
        groups.extend([
            split_lines().into_iter().chain(moves.zoom).chain(move_to).collect::<Vec<_>>(),
            // Mark as read while the pane rings, as unread while it does not (b4146): the Browser pane has them as every pane has; a page of a new tab has none.
            self.read_line(id, cx).into_iter().collect(),
            std::iter::once(close_line(in_tab == Some(1))).chain(in_tab.filter(|panes| *panes > 1).map(|_| close_others_line())).collect(),
        ]);
        PaneMenuLines { groups: groups.into_iter().filter(|group| !group.is_empty()).collect() }
    }

    /// The first line of the menu of a chip and of the `+N` chip (b2272): `Show all`, while two or more floats of the tab that holds the pane `id` are put
    /// away. It brings every one of them back, the ones that were put away by hand too.
    fn show_all_line(&self, id: PaneId) -> Option<MenuLine> {
        let tab = self.tabs.get(self.tab_of_pane(id)?)?;
        (self.float.minimized(tab.id).count() >= 2).then(|| MenuLine::pane(tr!("Show all"), "float-show-all", "", PaneDo::ShowAll).with_icon(assets::PIP))
    }

    /// The menu of the chip of a float that is put away (`float/strip.rs`, a right press on it): `Show all` while two or more are put away, bring the pane
    /// back, put it back in the split, or close it. The pane is not drawn, so the keyboard is not given to it (`note_focus` leaves a float that is put away
    /// alone).
    pub(super) fn open_chip_menu(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let show = MenuLine::pane(tr!("Show pane"), "float-show", "", PaneDo::Show(id)).with_icon(assets::PIP);
        let about_it: Vec<MenuLine> = self.show_all_line(id).into_iter().chain(std::iter::once(show)).chain(self.move_lines(id, cx).float).collect();
        let menu = PaneMenuLines { groups: vec![about_it, vec![close_line(false)]] };
        self.open_menu_lines(id, at, menu, window, cx);
    }

    /// The menu of the `+N` chip of the strip (`float/strip.rs`): `Show all` first, then a line for each float that is put away and has no room for a chip of its
    /// own, in the order of the chips; a line brings its pane back. It is opened for the first of them, and the keyboard is not given to a pane that is not drawn.
    pub(super) fn open_more_chips_menu(&mut self, panes: Vec<PaneId>, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(first) = panes.first().copied() else { return };
        let lines: Vec<MenuLine> = self
            .show_all_line(first)
            .into_iter()
            .chain(panes.into_iter().map(|pane| MenuLine::pane(&tr_f!("Show {}", self.float_look(pane, cx).name), &format!("float-show-{pane}"), "", PaneDo::Show(pane)).with_icon(assets::PIP)))
            .collect();
        self.open_menu_lines(first, at, PaneMenuLines { groups: vec![lines] }, window, cx);
    }

    /// Puts the menu of the pane `id` on the screen where the pointer was pressed: its groups of lines, a line drawn between one and the next.
    fn open_menu_lines(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, menu: PaneMenuLines, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let says = menu.says();
        let PaneMenuLines { groups, .. } = menu;
        let aligned = groups.iter().flatten().any(|line| line.icon.is_some());
        // A menu that is taller than the window would be cut at its foot, where the lines that are the last ones to reach are (`Close pane`): it is as tall as the window lets it be and its lines
        // scroll (`controls::build_menu`).
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(268.0));
            for (ix, group) in groups.into_iter().enumerate() {
                if ix > 0 {
                    menu = menu.separator();
                }
                for line in group {
                    menu = menu.item(line_item(line, id, at, this.clone(), theme, aligned));
                }
            }
            menu
        });
        self.show_pane_menu(id, at, says, popup, window, cx);
    }

    /// Remembers where the keyboard was before a context menu opened so that Esc gives it back to that control.
    pub(super) fn remember_menu_return_focus(&mut self, window: &Window, cx: &gpui_kit::App) {
        if self.pane_menu.is_none() && self.files_menu.is_none() && self.sidebar.menu.is_none() && !self.files.card.has_menu() {
            self.menu_return_focus = window.focused(cx);
        }
    }

    /// Whether a menu of the window is open with the keyboard in it. What gives the keyboard to the pane in front on its own (the Thread of a page that comes up some seconds after the
    /// tab that holds it) leaves it where it is then, as a person who has opened the menu would: the next key is the menu's, and the menu gives the keyboard back when it goes.
    pub(super) fn a_menu_holds_the_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        let holds = |focus: &Option<FocusHandle>| focus.as_ref().is_some_and(|focus| focus.contains_focused(window, cx));
        (self.sidebar.menu.is_some() && holds(&self.sidebar.menu_focus)) || (self.pane_menu.is_some() && holds(&self.pane_menu_focus)) || (self.files_menu.is_some() && holds(&self.files_menu_focus))
    }

    /// Whether the keyboard is in a place that a person went to and that is no pane: the palette, the filter of a panel, a list, the Board, a sheet. It is not so where it is in a pane
    /// (a Thread's field or a screen, a field that a Thread draws beside its own), or nowhere (on a handle that the frame does not draw), which the window mends by itself. What a program
    /// says of its own accord (a pane that ended, an agent that woke up) must not take the keyboard from such a place.
    pub(super) fn keyboard_put_elsewhere(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        window.focused(cx).is_some() && !window.context_stack().is_empty() && !self.panes.values().any(|pane| pane.holds_keyboard(window, cx))
    }

    /// Does `close`, which ends or moves panes that nobody asked to (the program in one ended, a timer let a helper go, another window closed their tab, the server put a helper beside its
    /// Manager, a Computer's panes were made again), and leaves the keyboard where it was unless `gone` had it. A closing gives the keyboard to the pane in front: right for a person who was typing in the pane that goes, wrong for one who is typing in the palette, in the filter
    /// of a list or in the field of a card while the program in another pane ends, whose next letters would then be typed into a shell.
    pub(super) fn close_unasked(&mut self, gone: &[PaneId], window: &mut Window, cx: &mut Context<Self>, close: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>)) {
        let had_it = gone.iter().any(|id| self.panes.get(id).is_some_and(|pane| pane.holds_keyboard(window, cx)));
        let held = window.focused(cx).filter(|_| !had_it && !window.context_stack().is_empty());
        close(self, window, cx);
        if let Some(held) = held {
            window.focus(&held, cx);
            // The place was drawn by what went (a field of a card on the pane that closed): the pane in front is the place then.
            if window.context_stack().is_empty() {
                self.focus_current(window, cx);
            }
        }
    }

    /// Restores the keyboard to the control that had it before the menu opened, or to the current pane. A control that is not drawn any more
    /// (a key opened another tab while the menu stood open, and the pane that held the keyboard is behind it) is no keyboard at all: the window
    /// had no key context and every shortcut was dead until a click (window monkey, seed 2092). The pane in front takes it then.
    pub(super) fn restore_menu_return_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.menu_return_focus.take() {
            window.focus(&focus, cx);
            if window.context_stack().is_empty() {
                self.focus_current(window, cx);
            }
        } else {
            self.focus_current(window, cx);
        }
    }

    /// Gives the keyboard to a newly opened context menu and highlights its first row so Up/Down and Return work right away.
    pub(super) fn focus_popup_menu_first_item(focus: &FocusHandle, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(focus, cx);
        window.dispatch_action(Box::new(gpui_kit::base::actions::SelectDown), cx);
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| {
                if !focus.is_focused(window) {
                    window.focus(&focus, cx);
                    window.dispatch_action(Box::new(gpui_kit::base::actions::SelectDown), cx);
                }
            }
        });
    }

    /// Puts a popup in the place of the pane's menu: the keyboard goes to it, and when it is let go the menu is closed.
    #[allow(clippy::too_many_arguments)]
    fn show_pane_menu(
        &mut self,
        id: PaneId,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        says: String,
        popup: Entity<PopupMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remember_menu_return_focus(window, cx);
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_pane_menu(window, cx));
        let focus = popup.focus_handle(cx);
        Self::focus_popup_menu_first_item(&focus, window, cx);
        self.pane_menu_focus = Some(focus);
        self.pane_menu = Some(PaneMenu { pane: id, at: (f32::from(at.x), f32::from(at.y)), says, door: None, popup, _let_go: let_go });
        self.files_menu = None;
        self.mark_menu = None;
        cx.notify();
    }

    /// Where the pane can go, as the list that "Move to…" has it: the other tabs, then the places that are new (a tab of its own, and a window of its own or, in the window of an agent, the
    /// window it came from), a line between the two. None where it has nowhere to go.
    pub(super) fn move_places(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<Vec<MenuLine>> {
        let moves = self.move_lines(id, cx);
        let new_ones: Vec<MenuLine> = moves.break_out.into_iter().chain(self.window_line(id, cx)).collect();
        [moves.tabs, new_ones].into_iter().filter(|group| !group.is_empty()).collect()
    }

    /// "Move to…": the list of the places the pane can go to opens in the place of the menu, under a caption that says what it is for.
    fn open_move_list(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let places = self.move_places(id, cx);
        if places.is_empty() {
            self.close_pane_menu(window, cx);
            return;
        }
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let says = format!("Move to: {}", places.iter().flatten().map(MenuLine::said).collect::<Vec<_>>().join(", "));
        let aligned = places.iter().flatten().any(|line| line.icon.is_some());
        // The tabs are as many as the window has, and the list is as tall as the window lets it be and its lines scroll (`controls::build_menu`).
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(268.0));
            // The caption is a quiet label and not a row: its words are small and faint, start where the lines under it start
            // (the menu pads every line already) and stand on the bottom of their box, next to the lines they name. The library never makes
            // an element lower than 26 points, which is as low as the caption gets (a row is 30 and the pitch 32).
            menu = menu.item(
                crate::controls::menu_item(move |_, _| {
                    let words = div().flex_none().self_end().pb(px(CAPTION_BELOW)).text_size(px(11.0)).text_color(theme.text_faint).child(tr!("Move to"));
                    probe::named(words, || "pane-menu-move-title".to_string())
                })
                .disabled(true),
            );
            for (ix, group) in places.into_iter().enumerate() {
                if ix > 0 {
                    menu = menu.separator();
                }
                for line in group {
                    menu = menu.item(line_item(line, id, at, this.clone(), theme, aligned));
                }
            }
            menu
        });
        self.show_pane_menu(id, at, says, popup, window, cx);
    }

    pub(super) fn close_pane_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane_menu.take().is_some() {
            self.restore_menu_return_focus(window, cx);
            cx.notify();
        }
    }

    /// A card that comes over the whole window (the first screen) takes away the list that was open under it. A list left open there takes the first press that is meant for the card, as a press
    /// outside of it, and the person has to press twice; the list of agents that a Thread with no agent opens by itself is the one that stood under the first screen's Continue.
    pub fn make_way_for_a_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_pane_menu(window, cx);
    }

    /// Does what a line of the menu of a pane says. The line that opens the list of tabs keeps the menu's place; every other closes it.
    pub(super) fn line_do(&mut self, what: LineDo, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            LineDo::Pane(what) => self.pane_menu_do(what, id, window, cx),
            LineDo::Head(HeaderMenuDo::MarkThreadUnread) => {
                self.header_menu_do(HeaderMenuDo::MarkThreadUnread, id, window, cx);
                // The pane rings for it as it does for every pane that is marked as unread (`unread_marks.rs`): the Thread's line is the menu's one Mark as unread.
                self.mark_pane_unread(id, cx);
            }
            LineDo::Head(what) => self.header_menu_do(what, id, window, cx),
            LineDo::Carry(what) => self.carry_do(what, id, at, window, cx),
            LineDo::Manager(what) => self.manager_do(what, id, window, cx),
            LineDo::Tabs => self.open_move_list(id, at, window, cx),
            LineDo::Side => {
                self.close_pane_menu(window, cx);
                self.ask_on_the_side_in(id, window, cx);
            }
            // What the bar's line did, in the place the menu was (Customize View opens where it was pressed).
            LineDo::Bar(what) => {
                self.close_pane_menu(window, cx);
                self.more_do(what, at, window, cx);
            }
            LineDo::Words(what, words) => self.words_do(what, words, id, window, cx),
            // What the page's lines did when the page had a menu of its own: the menu is closed, then the page does it.
            LineDo::Page(what) => {
                self.close_pane_menu(window, cx);
                self.page_menu_do(what, window, cx);
            }
            LineDo::Link(what) => {
                self.close_pane_menu(window, cx);
                self.link_do(what, window, cx);
            }
        }
    }

    /// Does what was picked in the menu of a pane, and closes the menu.
    pub(super) fn pane_menu_do(&mut self, what: PaneDo, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        let Some(view) = self.panes.get(&pane).map(|pane| pane.view.clone()) else {
            return;
        };
        match what {
            PaneDo::Copy => {
                view.update(cx, |view, cx| view.copy_selection(cx));
            }
            // A Thread has its field to write in and no screen to paste into: the keyboard goes to the field first and the words go in it, as the key does it there (a copied picture or file
            // is taken by the field, as it is for the key).
            PaneDo::Paste if self.panes.get(&pane).is_some_and(Pane::shows_chat) => {
                self.focus_pane(pane, window, cx);
                window.dispatch_action(Box::new(gpui_kit::component::input::Paste), cx);
            }
            PaneDo::Paste => view.update(cx, |view, cx| view.paste_text(cx)),
            PaneDo::Ask | PaneDo::AskWhich => {
                self.ask_agent_in(pane, window, cx);
            }
            PaneDo::SelectAll => view.update(cx, |view, cx| view.select_everything(cx)),
            PaneDo::Clear => view.read(cx).terminal.read(cx).clear_screen(),
            PaneDo::Zoom => self.toggle_zoom(pane, window, cx),
            // Chosen from the menu, a move of the only pane of a tab is the asking for it: the line says the tab goes.
            PaneDo::MoveTo(tab) => self.move_pane_to_tab(pane, tab, true, window, cx),
            PaneDo::BreakOut => self.break_pane_out(pane, window, cx),
            PaneDo::MoveToWindow => {
                self.move_pane_to_window(pane, window, cx);
            }
            PaneDo::MoveBackToWindow => self.move_back_to_window(cx),
            PaneDo::Float => {
                self.toggle_float(pane, window, cx);
            }
            // What the keys do, with the keyboard in this pane first: the Find of the pane's screen, the file of its scrollback, the close.
            PaneDo::Find => {
                self.focus_pane(pane, window, cx);
                self.run_command(Command::Find, window, cx);
            }
            PaneDo::OpenScrollback => {
                self.focus_pane(pane, window, cx);
                self.open_scrollback_door(cx);
            }
            PaneDo::Close => self.request_close_pane(pane, false, window, cx),
            // With the keyboard in this pane first, so that the note that says what is asked or why not is in the pane that was meant.
            PaneDo::Restart => {
                self.focus_pane(pane, window, cx);
                self.restart_shell(pane, false, cx);
            }
            // A line of the menu of a chip or of the `+N` chip: the float it names comes back out of the strip to the box it had.
            PaneDo::Show(target) => {
                self.restore_float(target, window, cx);
            }
            // The first line of the same menus while two or more are put away: all of the tab's floats come back, and the keyboard stays where it is.
            PaneDo::ShowAll => {
                self.show_all_floats(pane, window, cx);
            }
            // A new shell floats over this pane, or over the pane that a float floats over (`float/fresh.rs`).
            PaneDo::NewFloat => {
                self.new_floating_pane_over(pane, window, cx);
            }
            // What the person says of the agent of a pane that they are not in: the keyboard stays where it is.
            PaneDo::MarkRead => self.mark_pane_read(pane, cx),
            PaneDo::MarkUnread => self.mark_pane_unread(pane, cx),
            // The others of the tab are closed after the asks that closing a pane has (`tab_ops.rs`); this pane stays and keeps the keyboard.
            PaneDo::CloseOthers => self.close_other_panes(pane, window, cx),
            // The card that names the pane, with the keyboard in its field (`pane_names.rs`).
            PaneDo::Rename => self.start_pane_rename(pane, window, cx),
            // The pane's terminal made new, with the keyboard in this pane first (`pane_reset.rs`).
            PaneDo::Reset => {
                self.focus_pane(pane, window, cx);
                self.reset_pane_terminal(pane, cx);
            }
        }
        cx.notify();
    }

    /// Does what a line of the menu of a Thread says to the words that it holds (`hold_the_words`), and closes the menu. Copy puts them on the clipboard, as the Thread's own Copy does,
    /// and Ask agent hands them to the agent that takes them, as the key does (`ask_agent_about`).
    fn words_do(&mut self, what: PaneDo, words: String, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        match what {
            PaneDo::Copy => cx.write_to_clipboard(ClipboardItem::new_string(words)),
            PaneDo::Ask | PaneDo::AskWhich => {
                self.ask_agent_about(pane, Some(words), window, cx);
            }
            // Only these three are given words (`hold_the_words`).
            _ => {}
        }
        cx.notify();
    }

    // ---- what can be done with a file --------------------------------------

    /// Opens the menu of a file or a folder where it was asked for. The
    /// keyboard goes to it, to be given back when it is closed.
    pub(super) fn open_files_menu(&mut self, path: PathBuf, dir: bool, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_files_menu_with(path, dir, at, true, window, cx);
    }

    /// The same menu of a file, for the three dots in the head of the file that is read, where `prompt` is false: the lines that add the
    /// name to a prompt are left out, for the head's one button is that act. A row of the tree has them.
    pub(super) fn open_files_menu_with(
        &mut self,
        path: PathBuf,
        dir: bool,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        prompt: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mark = self.files.tree.as_ref().and_then(|tree| tree.mark_of(&path));
        // The pane in front takes the name as it is. An agent that is not in front is another place it can go.
        let agent = match self.who(cx).0 {
            who @ (Who::One(_) | Who::Many) => who,
            _ => Who::Nobody,
        };
        let far = self.far.is_some();
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let door = self.editor_door_words(Some(&path)).map(|(editor, title, _)| (editor, title));
        let mut items = Self::files_menu_items(dir, far, mark.is_some(), &agent, door.as_ref());
        if !prompt {
            items.retain(|(_, key, _)| !key.starts_with("mention"));
            // The head's old button for the editor that the config or the environment names and that has no door is a line of the
            // three dots now, by the editor's name, before the lines that copy the path.
            let named = if dir { None } else { self.preview_named_editor(&items.iter().map(|(label, _, _)| label.as_str()).collect::<Vec<_>>()) };
            if let Some(title) = named {
                let at = items.iter().position(|(_, key, _)| key == "copy").unwrap_or(items.len());
                items.insert(at, (title, "edit-named".to_string(), FilesDo::PreviewEdit));
            }
            // The text of the file that is read can be changed where it is read, when a save could put it back as it is (`quick_edit`).
            if !dir && self.preview_can_edit_at(&path) {
                items.insert(0, (tr!("Edit here").to_string(), "edit-here".to_string(), FilesDo::EditHere));
            }
        }
        // Copy, Paste and Move to Trash (`files_ops`) come after the lines that copy its path.
        items.extend(self.files_more_items(dir, far));
        // What running plugins offer to open the file with: a line each, `Open with NAME`, before the ones that copy its path.
        let openers = if dir { Vec::new() } else { plugins::openers_for(&self.plugins, &path.to_string_lossy()) };
        // And the viewers of Luau plugins that take the file (`[[file_viewers]]`), from the one resolver that a Thread's file chip uses too.
        let viewers = if dir { Vec::new() } else { self.viewer_offers(&path) };
        let popup = crate::controls::build_menu(window, cx, None, {
            let path = path.clone();
            move |mut menu, _, _| {
                menu = menu.min_w(px(252.0));
                for (label, key, what) in items {
                    if key == "copy" {
                        for line in plugins::open_with_items(&openers, &this, &path, theme) {
                            menu = menu.item(line);
                        }
                        for line in super::plugin_viewers::view_with_items(&viewers, &openers, &this, &path, theme) {
                            menu = menu.item(line);
                        }
                    }
                    let (this, path) = (this.clone(), path.clone());
                    menu = menu.item(
                        crate::controls::menu_item(move |_, _| {
                            probe::named(controls::menu_line(label.clone(), controls::MenuLook::default(), true, theme), {
                                let key = key.clone();
                                move || files_menu_probe(&key)
                            })
                        })
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.files_menu_do(what, path.clone(), window, cx)).ok();
                        }),
                    );
                }
                menu
            }
        });
        self.remember_menu_return_focus(window, cx);
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_files_menu(window, cx));
        let focus = popup.focus_handle(cx);
        // When the press is over: the tree of the files takes the keyboard on a press that is on it, after the row has
        // had it, and the menu is to have it, for Esc and the arrows.
        Self::focus_popup_menu_first_item(&focus, window, cx);
        self.files_menu_focus = Some(focus);
        self.files_menu = Some(FilesMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.mark_menu = None;
        cx.notify();
    }

    pub(super) fn close_files_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_menu.take().is_some() {
            // The row the menu was of is outlined by the tree until its rows are made again.
            self.files.list_made = 0;
            self.restore_menu_return_focus(window, cx);
            cx.notify();
        }
    }

    /// What the menu of a file has, in the order it is shown: the label, the
    /// name the probes know it by, and what it does.
    ///
    /// `door` is the editor that is chosen and what its entry says ("Open in Zed", "Open in Zed on devbox"): it comes next to
    /// "Show in Finder", for a file or a folder, here or on another computer, and takes the place of the entry of the same
    /// editor that opens a file of this Mac as the Mac does.
    pub(super) fn files_menu_items(
        dir: bool,
        far: bool,
        changed: bool,
        agent: &Who,
        door: Option<&(crate::editor::Editor, String)>,
    ) -> Vec<(String, String, FilesDo)> {
        let item = |label: &str, key: &str, what: FilesDo| (label.to_string(), key.to_string(), what);
        let door_item = door.map(|(_, title)| item(title, "open-editor", FilesDo::OpenInEditor(dir)));
        // The one act of putting the name on a prompt has the one name here as everywhere (`card::ADD_TO_PROMPT`).
        let mut items = vec![item(tr!(super::card::ADD_TO_PROMPT), "mention", FilesDo::Mention)];
        match agent {
            Who::One(name) => {
                items.push((tr_f!("Add to {name}\u{2019}s prompt", name = name), "mention-agent".to_string(), FilesDo::MentionAgent));
            }
            Who::Many => {
                items.push(item(tr!("Add to an agent\u{2019}s prompt\u{2026}"), "mention-agent", FilesDo::MentionAgent));
            }
            Who::Here(_) | Who::Nobody => {}
        }
        if !dir && changed {
            items.push(item(tr!("Show what changed"), "diff", FilesDo::Diff));
            // What the last commit has of it, beside what changed: a file of this Mac only (the git of another computer is not asked from here).
            if !far {
                items.push(item(tr!("View at HEAD"), "view-head", FilesDo::ViewAtHead));
            }
        }
        // The commits that touched it, renames followed: a file of this Mac only (the git of another computer is not asked from here).
        if !dir && !far {
            items.push(item(tr!("File history"), "file-history", FilesDo::History));
        }
        if far {
            // What is on another computer is not for the Finder or the apps of this Mac: a file of it is brought here first.
            if dir {
                items.push(item(tr!("Open a tab here"), "tab", FilesDo::Tab));
                items.push(item(tr!("Send a file here\u{2026}"), "upload", FilesDo::Upload));
            } else {
                items.push(item(tr!("Fetch\u{2026}"), "download", FilesDo::Download));
            }
            items.extend(door_item);
        } else if dir {
            items.push(item(tr!("Open a tab here"), "tab", FilesDo::Tab));
            items.push(item(tr!(crate::os_words::file_words(tr_const!("Show in Finder"))), "show", FilesDo::Show));
            items.extend(door_item);
        } else {
            items.push(item(tr!(crate::os_words::file_words(tr_const!("Show in Finder"))), "show", FilesDo::Show));
            items.push(item(tr!("Open"), "open", FilesDo::Open));
            items.extend(door_item);
            for editor in files::editors() {
                // The editor that has its own entry above is not offered twice.
                if door.is_some_and(|(chosen, _)| crate::editor::Editor::from_word(editor.app) == Some(*chosen)) {
                    continue;
                }
                items.push((tr_f!("Open in {}", editor.name), format!("edit-{}", probe::slug(editor.name, || "editor".into())), FilesDo::Edit(editor.app)));
            }
        }
        items.push(item(tr!("Copy path"), "copy", FilesDo::CopyPath));
        items.push(item(tr!("Copy path from the project"), "copy-relative", FilesDo::CopyRelative));
        items
    }

    /// Does what was picked in the menu of a file, and closes the menu.
    fn files_menu_do(&mut self, what: FilesDo, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.files_menu = None;
        self.focus_current(window, cx);
        match what {
            FilesDo::Mention => self.mention_path(&path, window, cx),
            FilesDo::MentionAgent => {
                self.send_to_agent(Send::Mention(path), window, cx);
            }
            FilesDo::Tab => self.open_tab(Some(path), None, window, cx),
            FilesDo::Diff => self.show_changes(&path, window, cx),
            FilesDo::Show => files::open(&path, files::Open::Show),
            // What the Mac does with a file that runs is decided in `files::open_arguments`, for every door and not for this one.
            FilesDo::Open => files::open(&path, files::Open::Default),
            // The program that was named may not be there: that is said, and not left as a menu line that does nothing.
            FilesDo::Edit(app) => {
                if let Some(words) = files::open_told(&path, files::Open::With(app)) {
                    self.say_here(words, true, cx);
                }
            }
            // A file is opened at its first line, or at the line that was picked in it when it is the file that is read.
            FilesDo::OpenInEditor(dir) => {
                let line = (!dir).then(|| line_to_open(self.preview_subject(), &path));
                self.open_in_editor(crate::editor::Which::Chosen, path.clone(), line, cx)
            }
            FilesDo::PreviewEdit => self.preview_edit(window, cx),
            FilesDo::EditHere => self.preview_edit_here(window, cx),
            FilesDo::ViewAtHead => self.preview_open_at(&path, "HEAD", window, cx),
            FilesDo::History => self.history_open(&path, window, cx),
            FilesDo::CopyPath | FilesDo::CopyRelative => {
                let root = self.files.tree.as_ref().map(|tree| tree.root()).or_else(|| self.preview_project_root());
                let text = match (what, root) {
                    (FilesDo::CopyRelative, Some(root)) => path.strip_prefix(root).unwrap_or(&path).to_string_lossy().into_owned(),
                    _ => path.to_string_lossy().into_owned(),
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.say(id, tr!("Copied").to_string(), false, cx);
                }
            }
            // The settings are where the computers are, and the sheet that sends and fetches files is theirs.
            FilesDo::Download => self.computer_do(crate::settings_ui::Computing::Download(path.to_string_lossy().into_owned()), cx),
            FilesDo::Upload => self.choose_file_to_send(path.to_string_lossy().into_owned(), cx),
            // Copy keeps the name for Paste; Move to Trash hands it to the system's Trash. Nothing in this menu removes a file for good.
            FilesDo::CopyFile => self.files_copy(path, cx),
            FilesDo::PasteFile => self.files_paste(path, cx),
            FilesDo::CopyRemoteUrl => self.files_remote_url(path, cx),
            #[cfg(target_os = "macos")]
            FilesDo::Trash => self.files_trash(path, window, cx),
        }
        cx.notify();
    }

    /// A tab in the project that shows what changed in a file, as git says it
    /// (what is new to git is shown against nothing).
    pub(super) fn show_changes(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let Some(mark) = tree.mark_of(path) else { return };
        let root = tree.root().to_path_buf();
        let inside = path.strip_prefix(&root).unwrap_or(path).to_string_lossy();
        let Some(line) = changes_line(&inside, mark == files::Mark::Untracked) else {
            self.say_here(tr!(crate::view::NOT_TYPED).to_string(), true, cx);
            return;
        };
        self.open_tab(Some(root), Some(line), window, cx);
    }

    /// Asks git what has changed in the project that is shown, here or over
    /// there, out of the way of the window. Not while it is being asked, and
    /// not more often than it is worth: a big project takes git a while.
    pub(super) fn ask_changes(&mut self, cx: &mut Context<Self>) {
        self.ask_changes_when(false, cx);
    }

    /// The same for what was seen to change (see `card_woken`): not held back to once in a few seconds, since it
    /// is not a look to see whether anything did, but still not while git is at it, and not before it has been left
    /// three times as long as the last asking took. What is wanted while it cannot be is asked when it can.
    pub(super) fn ask_changes_now(&mut self, cx: &mut Context<Self>) {
        self.ask_changes_when(true, cx);
    }

    fn ask_changes_when(&mut self, seen: bool, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        if self.files.changing.is_some() {
            // It changed while git was looking, so what git says may be from before it: once more when it has said.
            self.files.changes_again |= seen;
            return;
        }
        let far = match (&self.machine, &self.far) {
            (Some(_), Some(far)) => Some(far.clone()),
            (Some(_), None) => return,
            (None, _) => None,
        };
        let floor = if seen { Duration::ZERO } else { CHANGES_EVERY };
        // What git says of the changes is not in the first frame: it is asked once the window has had a moment to draw.
        let held = changes_held(floor, self.files.changes_took, self.files.changes_at.map(|at| at.elapsed())).max(crate::start_log::calm_left(CHANGES_CALM_AT_START));
        if !held.is_zero() {
            if seen {
                self.files.changes_again = true;
                if self.files.changes_retry.is_none() {
                    self.files.changes_retry = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(held).await;
                        let _ = this.update(cx, |this, cx| {
                            this.files.changes_retry = None;
                            if this.files.changes_again {
                                this.ask_changes_now(cx);
                            }
                        });
                    }));
                }
            }
            return;
        }
        self.files.changes_again = false;
        self.files.changes_at = Some(Instant::now());
        let root = tree.root().to_path_buf();
        self.files.changing = Some(cx.spawn(async move |this, cx| {
            let started = Instant::now();
            let asked = root.clone();
            let said = cx
                .background_executor()
                .spawn(async move {
                    match far {
                        Some(far) => far.ask(Question::Status { root: far::text_of(&asked) }).map(|told| told.changes),
                        None => crate::disk::status(&asked),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.changing = None;
                this.files.changes_took = started.elapsed();
                this.changes_came(&root, said, cx);
                if this.files.changes_again {
                    this.ask_changes_now(cx);
                }
            });
        }));
    }

    /// Git said what has changed. Where it could not say, what was known stays.
    fn changes_came(&mut self, root: &Path, said: Result<Vec<crate::disk::Change>, String>, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_mut() else { return };
        if tree.root() != root {
            // The pane went to another project while git was at the one that it was asked of, and what was asked for the
            // new one then was not, as git was busy: it is asked now, when git has said (see `ask_changes_when`).
            self.files.changes_again = true;
            return;
        }
        // A failure to say is no word of git that nothing has changed: what was known stays, and the Changes panel is told that it is not known (`card_changes`).
        let (news, not_known) = match said {
            Ok(list) => (tree.set_changes(list), false),
            Err(_) => (false, tree.fail_changes()),
        };
        if not_known {
            cx.notify();
        }
        // Only the changed ones were listed, and none are left: the tree is what there is to see.
        if !tree.has_changes() {
            self.files.changed_only = false;
        }
        if news {
            // What changed in the project moved (a commit, a file staged): the file in the viewer is not read again for that, and the bar along its changed lines is asked for again.
            self.preview_changed_ask(cx);
            cx.notify();
        }
        // What was woken for is looked at again now that the list is as git says: a change that is looked at, and the
        // counts of the lines.
        self.card_catch_up(cx);
    }

    /// Opens the right-click menu of whatever currently has the keyboard (`ContextMenu` / `Shift-F10` / `Menu`), placed at the
    /// pointer if it is inside the target's bounds or at the target's left edge just under its row (`probe::context_menu_at`).
    pub(super) fn open_focused_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(stop) = controls::stop_here(window) {
            if let Some(ix) = stop.strip_prefix("tab-").or_else(|| stop.strip_prefix("side-tab-")).and_then(|s| s.parse::<usize>().ok()) {
                if let Some(id) = self.tabs.get(ix).map(|tab| tab.id) {
                    let spot = probe::context_menu_at(&stop, (40.0, self.bar_height()), window);
                    self.open_tab_menu(id, spot, window, cx);
                }
                return;
            }
            if let Some(id) = stop
                .strip_prefix("pane-head-")
                .or_else(|| stop.strip_prefix("pane-move-"))
                .and_then(|s| s.parse::<PaneId>().ok())
            {
                if self.panes.contains_key(&id) {
                    let fallback = self
                        .layout
                        .panes
                        .iter()
                        .find(|(pane_id, _)| *pane_id == id)
                        .map_or((80.0, 60.0), |(_, rect)| (rect.x + crate::design::pane_head().left, rect.y + self.head_in_card(id, *rect)));
                    let spot = probe::context_menu_at(&stop, fallback, window);
                    self.open_head_menu(id, spot, window, cx);
                }
                return;
            }
            if stop == "sessions-list" {
                self.open_focused_session_menu(window, cx);
                return;
            }
            if stop == "files-tree" {
                let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
                let searching = self.files.search.as_ref().is_some_and(|field| !field.read(cx).text().trim().is_empty());
                if searching {
                    if let Some(&at) = self.files.found.get(self.files.pick)
                        && let Some(relative) = self.files.index.as_ref().and_then(|index| index.files.get(at)).cloned()
                    {
                        let probe_name = format!("files-found-{}", probe::slug(&relative, || self.files.pick.to_string()));
                        let spot = probe::context_menu_at(&probe_name, (200.0, 160.0), window);
                        self.open_files_menu(root.join(&relative), false, spot, window, cx);
                    }
                    return;
                }
                if let Some((ix, path, dir)) = self.files.list.as_ref().and_then(|list| {
                    let state = list.read(cx);
                    let ix = state.selected_index()?;
                    let entry = state.entry(ix)?;
                    let path = PathBuf::from(entry.item().id.as_str());
                    Some((ix, path, entry.is_folder()))
                }) {
                    let relative = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().into_owned();
                    let probe_name = format!("file-{}", probe::slug(&relative, || ix.to_string()));
                    let spot = probe::context_menu_at(&probe_name, (200.0, 160.0), window);
                    self.open_files_menu(path, dir, spot, window, cx);
                }
                return;
            }
            if stop == "changes-list" {
                let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
                let rows = self.ship_visual_rows();
                if rows.is_empty() {
                    return;
                }
                let pick = self.files.card.change_pick.min(rows.len() - 1);
                self.files.card.change_pick = pick;
                let row = &rows[pick];
                let probe_name = format!("change-{pick}");
                let spot = probe::context_menu_at(&probe_name, (200.0, 160.0), window);
                self.open_files_menu(root.join(&row.file.path), false, spot, window, cx);
                return;
            }
        }
        // Fallback when the active pane itself (or its header area) has the keyboard: open the active pane's head menu.
        if let Some(tab) = self.tabs.get(self.active) {
            let id = tab.focused;
            if self.panes.contains_key(&id) {
                let fallback = self
                    .layout
                    .panes
                    .iter()
                    .find(|(pane_id, _)| *pane_id == id)
                    .map_or((80.0, 60.0), |(_, rect)| (rect.x + crate::design::pane_head().left, rect.y + self.head_in_card(id, *rect)));
                let probe_name = format!("pane-head-name-{id}");
                let spot = probe::context_menu_at(&probe_name, fallback, window);
                self.open_head_menu(id, spot, window, cx);
            }
        }
    }
}

/// The line an editor is opened at for `path`: the line that was picked when `path` is the file that is read (`subject`, the file and
/// the picked line, the first when none), else the first.
fn line_to_open(subject: Option<(PathBuf, u32)>, path: &Path) -> u32 {
    subject.filter(|(shown, _)| shown == path).map_or(1, |(_, line)| line)
}

/// The name a script knows an entry of the menu of a file by: `files-menu-` and its key, except that the entry that opens the
/// file or the folder in an editor is `files-open-editor`.
pub(super) fn files_menu_probe(key: &str) -> String {
    if key == "open-editor" {
        "files-open-editor".to_string()
    } else {
        format!("files-menu-{key}")
    }
}

/// How much longer git is to be left alone, when it was last asked `since` ago: the shortest wait there is between two
/// askings (`floor`), or three times as long as the last one took, whichever is more, so that a project that is big
/// does not keep git busy. Nothing when it was never asked.
fn changes_held(floor: Duration, took: Duration, since: Option<Duration>) -> Duration {
    match since {
        Some(since) => floor.max(took * 3).saturating_sub(since),
        None => Duration::ZERO,
    }
}

/// What is typed into the shell of the tab that shows what changed in a file (its path from the project's folder), with the line
/// break that sends it: git's diff of it against the last commit, or against nothing for a file that git does not know yet. None
/// when the name holds a control character (see `view::shell_quote`): nothing is typed for it.
fn changes_line(inside: &str, untracked: bool) -> Option<String> {
    let inside = crate::view::shell_quote(inside)?;
    Some(if untracked { format!("git diff --no-index -- /dev/null {inside}\r") } else { format!("git diff HEAD -- {inside}\r") })
}

// What the words selected in a Thread do in the menu of its pane: Copy and Ask agent first, and Paste into its field (his A998f, `fix480`).
#[cfg(all(test, feature = "offscreen"))]
mod thread_words_tests;

// The law of a menu that opens from a control: inside the window, scrolling what does not fit, away on Escape and on a press outside.
#[cfg(all(test, feature = "offscreen"))]
mod law_tests;

// The same law read on lists that are made up (a few lines, a screenful, four hundred), with the arrow keys walking them.
#[cfg(all(test, feature = "offscreen"))]
mod law_lists_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of the menu as the tests make it: the label does not matter to what they look at, the key does.
    fn line(key: &str) -> MenuLine {
        MenuLine::new(key, key, "", LineDo::Pane(PaneDo::Paste))
    }

    fn lines(keys: &[&str]) -> Vec<MenuLine> {
        keys.iter().map(|key| line(key)).collect()
    }

    /// The line that pops a pane out, as `Workspace::move_lines` makes it for a pane that can.
    fn float_line() -> MenuLine {
        MenuLine::new("Float pane", "float", "\u{2303}\u{2318}P", LineDo::Pane(PaneDo::Float))
    }


    /// What is known of a pane in a tab with two other tabs to go to: selected or not, with an agent that can take the words.
    fn terminal_pane(selected: bool, taker: Taker) -> PaneFacts {
        PaneFacts {
            shows_chat: false,
            selected,
            taker: selected.then_some(taker),
            zoom: Some(line("zoom")),
            float: Some(float_line()),
            new_float: None,
            tabs: lines(&["move-1", "move-2"]),
            break_out: Some(line("break-out")),
            window: None,
            head: lines(&["services", "processes"]),
            carry: Vec::new(),
            managers: lines(&["manager-make"]),
            scrollback: Some(super::scrollback_line(true)),
            close: Some(super::close_line(false)),
            restart: Some(super::restart_line(None)),
            read: None,
            link: Vec::new(),
            close_others: None,
            rename: None,
            reset: None,
        }
    }

    /// An agent's thread with a session: its head has the switch to the terminal and the session's identifier, and it can be forked.
    fn thread_pane() -> PaneFacts {
        PaneFacts {
            shows_chat: true,
            selected: false,
            taker: None,
            zoom: Some(line("zoom")),
            float: Some(float_line()),
            new_float: None,
            tabs: lines(&["move-1"]),
            break_out: Some(line("break-out")),
            window: None,
            head: vec![
                line("form-screen"),
                MenuLine::new("copy-session-id", "copy-session-id", "", LineDo::Head(HeaderMenuDo::CopySessionId("s1".into()))),
                line("processes"),
            ],
            carry: lines(&["fork"]),
            managers: lines(&["manager-make", "manager-adopt"]),
            scrollback: None,
            close: Some(super::close_line(false)),
            restart: None,
            read: None,
            link: Vec::new(),
            close_others: None,
            rename: None,
            reset: None,
        }
    }

    /// The only pane of its tab: it cannot be zoomed or broken out, it cannot pop out (MENDED to the new fact: it has no Float pane line, as `Workspace::move_lines` leaves it out for a pane that can
    /// never float), moving it ends the tab and so does closing it (the line says so).
    fn lone_pane() -> PaneFacts {
        let close = super::close_line(true);
        PaneFacts {
            zoom: None,
            float: None,
            tabs: lines(&["move-1"]),
            break_out: None,
            head: lines(&["services"]),
            scrollback: Some(super::scrollback_line(true)),
            close: Some(close),
            restart: Some(super::restart_line(None)),
            ..PaneFacts::default()
        }
    }

    /// The groups of the picture, in its order, for a Terminal: the text, the pane (how it stands among the others, how it is shown, where it goes), the screen (what is looked for in it, what makes it
    /// clean or new), Close. MENDED to the new fact: every group of a menu has one to four lines (`at_most_four`), so what was one group of the pane is three and what was one of the screen is two.
    const SPLITS: [&str; 3] = ["split-right", "split-down", "float"];
    const SPLITS_ONLY: [&str; 2] = ["split-right", "split-down"];
    const SCREEN_FIND: [&str; 2] = ["find", "open-scrollback"];
    const SCREEN_CLEAN: [&str; 2] = ["clear", "restart"];

    #[test]
    fn the_screens_menu_is_the_pictures_list_in_this_windows_words() {
        let seen = Taker::Pane(7);
        // Something is selected: Copy and Ask agent | Paste, Select all | the pane (it splits and pops out | it zooms and goes to another place) | its screen
        // (find, read as a file, clear) | Close. The order is Tern's picture, the words are this window's. MENDED to the new fact: where the pane goes is ONE line, `Move to…`, with Zoom.
        let menu = pane_menu_lines(PaneMenuKind::Screen, terminal_pane(true, seen));
        assert_eq!(
            menu.keys(),
            [vec!["copy", "ask"], vec!["paste", "select-all"], SPLITS.to_vec(), vec!["zoom", "move"], SCREEN_FIND.to_vec(), SCREEN_CLEAN.to_vec(), vec!["close"]]
        );
        // Nothing is: Ask agent is not in the menu at all (it is not a row that is grey and teaches the feature), nor is Copy.
        let menu = pane_menu_lines(PaneMenuKind::Screen, terminal_pane(false, seen));
        assert_eq!(menu.keys(), [vec!["paste", "select-all"], SPLITS.to_vec(), vec!["zoom", "move"], SCREEN_FIND.to_vec(), SCREEN_CLEAN.to_vec(), vec!["close"]]);
        // What only the head has is not in it: no break out, no services, no processes, no manager.
        let all: Vec<&str> = menu.keys().into_iter().flatten().collect();
        for left_out in ["break-out", "services", "processes", "manager-make"] {
            assert!(!all.contains(&left_out), "{left_out}");
        }
        // A window with one tab, and a pane that has no company, has nowhere to move it to: no Move to line, and the others stay (MENDED to the new fact: a tab of its own and a window of its own are places too).
        let alone = PaneFacts { tabs: Vec::new(), break_out: None, window: None, ..terminal_pane(false, seen) };
        assert_eq!(
            pane_menu_lines(PaneMenuKind::Screen, alone).keys(),
            [vec!["paste", "select-all"], SPLITS.to_vec(), vec!["zoom"], SCREEN_FIND.to_vec(), SCREEN_CLEAN.to_vec(), vec!["close"]]
        );
        // An agent's thread keeps what applies to it: Paste, the pane's lines and Close; it has no screen to select all of, to find in, to read
        // as a file or to clear.
        assert_eq!(pane_menu_lines(PaneMenuKind::Screen, thread_pane()).keys(), [vec!["paste"], SPLITS.to_vec(), vec!["zoom", "move"], vec!["close"]]);
        // The only pane of a tab: no zoom (it has all of the tab), no Float pane (MENDED to the new fact: it can never pop out, and a line that cannot apply is left out; `New floating pane`
        // is the one that starts a float), and Close says that the tab goes with it.
        let lone = pane_menu_lines(PaneMenuKind::Screen, lone_pane());
        assert_eq!(
            lone.keys(),
            [vec!["paste", "select-all"], SPLITS_ONLY.to_vec(), vec!["move"], SCREEN_FIND.to_vec(), SCREEN_CLEAN.to_vec(), vec!["close"]]
        );
        let line_of = |key: &str| lone.groups.iter().flatten().find(|line| line.key == key).cloned().expect("the line is there");
        assert_eq!(line_of("close").said(), "Close pane (closes tab)");
    }

    /// What `open` is given for the menu's `Open` of a file, as `files::open` builds it: a test starts no program, so it reads the arguments.
    #[cfg(unix)]
    fn menu_open_arguments(path: &Path) -> Vec<String> {
        files::open_arguments(path, files::Open::Default).iter().map(|part| part.to_string_lossy().into_owned()).collect()
    }

    /// A file that came with a clone has no quarantine mark, so `open` on a `.command`, a `.terminal`, an app, a workflow, a script, an
    /// installer, a disk image or a jar RUNS it (fix103, L1). `Open` in the menu of a file opens those as text, whatever the capitals and
    /// whatever a link is called, and every other kind as the Mac would.
    #[cfg(unix)]
    #[test]
    fn open_in_the_files_menu_opens_a_file_that_runs_as_text_and_the_rest_as_the_mac_would() {
        let scratch = crate::testkit::scratch::Scratch::new("menu-open");
        let dir = scratch.create();
        let file = |name: &str| {
            let path = dir.join(name);
            std::fs::write(&path, "x").unwrap();
            path
        };
        let said = |path: &Path| path.to_string_lossy().into_owned();
        for name in ["a.command", "a.tool", "a.terminal", "a.app", "a.workflow", "a.scpt", "a.pkg", "a.dmg", "a.jar", "A.COMMAND", "a.Pkg", "a.tar.dmg", "b c.jar"] {
            let path = file(name);
            assert_eq!(menu_open_arguments(&path), ["-t".to_string(), said(&path)], "{name} runs when the Mac opens it, so it is opened as text");
        }
        for name in ["a.txt", "a.rs", "a.png", "a.pdf", "a.html", "a.md", "a", "a.command.txt", "a.commands", "a.app2", "command", "jar", "a.jarx"] {
            let path = file(name);
            assert_eq!(menu_open_arguments(&path), [said(&path)], "{name} is opened as the Mac opens it");
        }
        // A name that says `.txt` for a link to a script is that script; a link to a text is a text; a name that runs stays one.
        let script = file("run.command");
        let text = file("plain.md");
        for (link, target, as_text) in [("readme.txt", &script, true), ("notes.txt", &text, false), ("fake.command", &text, true)] {
            let link = dir.join(link);
            std::os::unix::fs::symlink(target, &link).unwrap();
            let arguments = menu_open_arguments(&link);
            assert_eq!(arguments.first().map(String::as_str) == Some("-t"), as_text, "{}: {arguments:?}", link.display());
            assert_eq!(arguments.last(), Some(&said(&link)), "the link itself is what `open` is given");
        }
        // What is not there is a name and nothing more.
        assert_eq!(menu_open_arguments(&dir.join("gone.jar")), ["-t".to_string(), said(&dir.join("gone.jar"))]);
        assert_eq!(menu_open_arguments(&dir.join("gone.txt")), [said(&dir.join("gone.txt"))]);
    }

    #[test]
    fn every_line_the_menu_makes_has_a_picture_and_the_keys_that_the_palette_says() {
        let menu = pane_menu_lines(PaneMenuKind::Screen, terminal_pane(true, Taker::Pane(7)));
        let line_of = |key: &str| menu.groups.iter().flatten().find(|line| line.key == key).cloned().unwrap_or_else(|| panic!("{key} is a line"));
        // The lines this file makes: each has a picture of the window's own set, and no two lines have the same one.
        let own = ["copy", "ask", "paste", "select-all", "split-right", "split-down", "move", "find", "clear", "restart", "close"];
        let mut pictures = Vec::new();
        for key in own {
            let icon = line_of(key).icon.unwrap_or_else(|| panic!("{key} has no picture"));
            assert!(!pictures.contains(&icon), "{key} has a picture that another line has: {icon}");
            pictures.push(icon);
        }
        // The keys at the end of a line are the palette's for the same act: one table of keys, said twice and not written twice.
        for (key, command) in [
            ("split-right", Command::SplitRight),
            ("split-down", Command::SplitDown),
            ("find", Command::Find),
            ("clear", Command::ClearScreen),
            ("close", Command::ClosePane),
        ] {
            assert_eq!(Some(line_of(key).shortcut), command.shortcut(), "{key}");
        }
        // Close is the one line that ends something: the red of the theme. The line that opens the list of tabs says so by its mark and has
        // no keys; the one that reads the scrollback has none either.
        assert!(line_of("close").destructive);
        assert!(own.iter().filter(|key| **key != "close").all(|key| !line_of(key).destructive), "only Close is red");
        assert_eq!(line_of("move").shortcut, "");
        assert_eq!(line_of("open-scrollback").shortcut, "");
        // A key that ends a shell is not given to a finger by accident: Restart shell has the palette and the menu, and no key.
        assert_eq!((line_of("restart").shortcut, Command::RestartShell.shortcut()), ("", None));
        assert_eq!(line_of("ask").shortcut, "\u{21e7}\u{2318}A");
    }

    #[test]
    fn ask_agent_is_a_row_only_while_something_is_selected_and_somebody_can_take_it() {
        let ask = |selected: bool, taker: Taker| -> Option<(String, bool, PaneDo)> {
            let menu = pane_menu_lines(PaneMenuKind::Screen, terminal_pane(selected, taker));
            menu.groups.iter().flatten().find(|line| line.key == "ask").map(|line| match line.what {
                LineDo::Pane(what) => (line.label.clone(), line.enabled, what),
                _ => unreachable!("the ask is an action of the screen"),
            })
        };
        assert_eq!(ask(false, Taker::Pane(1)), None);
        assert_eq!(ask(false, Taker::Nobody), None);
        assert_eq!(ask(true, Taker::Pane(1)), Some(("Ask agent".to_string(), true, PaneDo::Ask)));
        assert_eq!(ask(true, Taker::NewThread), Some(("Ask agent".to_string(), true, PaneDo::Ask)));
        // Several agents and none beside the pane: the row says a list opens.
        assert_eq!(ask(true, Taker::Pick), Some(("Ask agent\u{2026}".to_string(), true, PaneDo::AskWhich)));
        // Nobody can take the words: MENDED to the new fact (a line that cannot apply is left out, and a grey one has no tip to say why), there is no row.
        assert_eq!(ask(true, Taker::Nobody), None);
    }

    #[test]
    fn the_menu_of_the_head_has_the_screens_lines_and_between_them_and_close_all_the_pane_has() {
        let seen = Taker::Pane(7);
        // A terminal pane with a selection.
        let menu = pane_menu_lines(PaneMenuKind::Head, terminal_pane(true, seen));
        assert_eq!(
            menu.keys(),
            [
                vec!["copy", "ask"],
                vec!["paste", "select-all"],
                SPLITS.to_vec(),
                vec!["zoom", "move"],
                SCREEN_FIND.to_vec(),
                SCREEN_CLEAN.to_vec(),
                vec!["services", "processes"],
                vec!["manager-make"],
                vec!["close"]
            ]
        );
        // An agent's thread with a session: Paste, the pane's lines, then its Thread in three families: how it is shown and where it is carried on | what is taken out of it | what it is.
        // MENDED to the new fact: the ways to carry it on stand before what is copied, in the group of what is shown while the two are four lines or fewer.
        let menu = pane_menu_lines(PaneMenuKind::Head, thread_pane());
        assert_eq!(
            menu.keys(),
            [
                vec!["paste"],
                SPLITS.to_vec(),
                vec!["zoom", "move"],
                vec!["form-screen", "processes", "fork"],
                vec!["copy-session-id"],
                vec!["manager-make", "manager-adopt"],
                vec!["close"]
            ]
        );
        // The only pane of a tab: what its head has stands after the pane's own lines.
        let menu = pane_menu_lines(PaneMenuKind::Head, lone_pane());
        assert_eq!(
            menu.keys(),
            [vec!["paste", "select-all"], SPLITS_ONLY.to_vec(), vec!["move"], SCREEN_FIND.to_vec(), SCREEN_CLEAN.to_vec(), vec!["services"], vec!["close"]]
        );
    }

    #[test]
    fn nothing_the_screens_menu_has_is_missing_from_the_head_and_nothing_of_the_old_long_menu_is_out_of_reach() {
        for facts in [terminal_pane(true, Taker::Nobody), thread_pane(), lone_pane()] {
            let keys = |kind: PaneMenuKind, facts: &PaneFacts| -> Vec<String> {
                pane_menu_lines(kind, facts.clone()).keys().into_iter().flatten().map(str::to_string).collect()
            };
            let (screen, head) = (keys(PaneMenuKind::Screen, &facts), keys(PaneMenuKind::Head, &facts));
            for key in &screen {
                assert!(head.contains(key), "{key} is in the screen's menu and not in the head's");
            }
            // Close is the last line of both, and no line is twice in one menu.
            assert_eq!(screen.last().map(String::as_str), Some("close"));
            assert_eq!(head.last().map(String::as_str), Some("close"));
            for menu in [&screen, &head] {
                let mut once = menu.clone();
                once.sort();
                once.dedup();
                assert_eq!(once.len(), menu.len(), "a line is said twice: {menu:?}");
            }
            // Every line the pane has is in the head's menu once (the places it can go to are the list of `Move to…`, and not lines of the menu).
            let own = ["zoom", "float"].into_iter().filter(|key| head.contains(&key.to_string()));
            assert_eq!(own.count(), usize::from(facts.zoom.is_some()) + usize::from(facts.float.is_some()));
            assert!(!head.iter().any(|key| key == "break-out" || key == "move-to-window"), "the places are in the list, not in the menu: {head:?}");
            for line in facts.head.iter().chain(&facts.carry).chain(&facts.managers) {
                assert_eq!(head.iter().filter(|key| **key == line.key).count(), 1, "{}", line.key);
            }
        }
    }

    #[test]
    fn a_head_that_folded_its_buttons_does_not_say_the_splits_twice() {
        // The head had no room for its split buttons and lists them in its menu (`button_rows`): the menu has the two lines already, from the
        // picture's list, and its own are left out, so that each stands once and where the picture has them.
        let mut facts = terminal_pane(false, Taker::Nobody);
        facts.head = vec![
            MenuLine::new("Services", "services", "", LineDo::Head(HeaderMenuDo::Services)),
            MenuLine::new("Split right", "split-right", "", LineDo::Head(HeaderMenuDo::SplitRight)),
            MenuLine::new("Split down", "split-down", "", LineDo::Head(HeaderMenuDo::SplitDown)),
        ];
        let menu = pane_menu_lines(PaneMenuKind::Head, facts);
        let all: Vec<&str> = menu.keys().into_iter().flatten().collect();
        assert_eq!(all.iter().filter(|key| **key == "split-right").count(), 1);
        assert_eq!(all.iter().filter(|key| **key == "split-down").count(), 1);
        assert!(all.contains(&"services"), "the rest of the head's lines are kept");
        // The ones that stand are the picture's: with their keys, in the group of the pane.
        let split = menu.groups.iter().flatten().find(|line| line.key == "split-right").expect("the line");
        assert_eq!((split.shortcut, split.icon), ("\u{2318}D", Some(assets::SPLIT_RIGHT)));
        assert!(matches!(split.what, LineDo::Head(HeaderMenuDo::SplitRight)), "and the act is the head's own");
    }

    /// Every act that a line of the head can have, once, with a key as its maker gives it: the table that the pictures are walked over. `head_act_icon` has no `_` arm, so an act that is added to
    /// `HeaderMenuDo` does not build until it has its picture (or says it is a fact); this holds the other half, that every line the head makes has one but the facts.
    fn every_head_act() -> Vec<(&'static str, HeaderMenuDo)> {
        use crate::agents::Form;
        use crate::worktree::run::Action;
        vec![
            ("form-screen", HeaderMenuDo::SwitchForm(Form::Terminal)),
            ("form-chat", HeaderMenuDo::SwitchForm(Form::Chat)),
            ("set-up", HeaderMenuDo::SetUp),
            ("track-agent", HeaderMenuDo::Track("p".into())),
            ("not-agent", HeaderMenuDo::NotAnAgent("p".into())),
            ("branch", HeaderMenuDo::Info),
            ("go-to-manager", HeaderMenuDo::GoToManager(3)),
            ("services", HeaderMenuDo::Services),
            ("processes", HeaderMenuDo::Processes),
            ("roster", HeaderMenuDo::Roster),
            ("split-right", HeaderMenuDo::SplitRight),
            ("split-down", HeaderMenuDo::SplitDown),
            ("copy-session-id", HeaderMenuDo::CopySessionId("s".into())),
            ("plugin-a-b", HeaderMenuDo::Plugin { plugin: "a".into(), action: "b".into() }),
            ("agent-settings", HeaderMenuDo::OmpSettings),
            ("find-in-thread", HeaderMenuDo::FindInThread),
            ("wake-thread", HeaderMenuDo::Wake),
            ("sleep-thread", HeaderMenuDo::Sleep),
            ("copy-pane-number", HeaderMenuDo::CopyPaneNumber),
            ("notices", HeaderMenuDo::Notices),
            ("copy-thread-markdown", HeaderMenuDo::CopyThreadMarkdown),
            ("export-thread", HeaderMenuDo::ExportThread),
            ("export-thread-markdown", HeaderMenuDo::ExportThreadMarkdown),
            ("mark-thread-unread", HeaderMenuDo::MarkThreadUnread),
            ("task-run", HeaderMenuDo::RunTask(Action::Run)),
            ("task-test", HeaderMenuDo::RunTask(Action::Test)),
            ("task-build", HeaderMenuDo::RunTask(Action::Build)),
            ("task-stop", HeaderMenuDo::StopTaskRun),
            ("add-folder", HeaderMenuDo::AddFolder),
            ("scene-sound", HeaderMenuDo::SceneSound),
            ("scene-sound-volume", HeaderMenuDo::SceneVolume),
            ("scene-sound-ambience", HeaderMenuDo::SceneAmbience),
        ]
    }

    /// A line of the head as its maker gives it to the menu: its act, and no picture.
    fn act_line(key: &str, what: HeaderMenuDo) -> MenuLine {
        MenuLine::new(key, key, "", LineDo::Head(what))
    }

    /// The lines of the head that `keys` name, from the table of every act.
    fn acts(keys: &[&str]) -> Vec<MenuLine> {
        keys.iter().map(|key| every_head_act().into_iter().find(|(have, _)| have == key).map(|(key, what)| act_line(key, what)).unwrap_or_else(|| panic!("{key} is no act"))).collect()
    }

    #[test]
    fn the_lines_that_only_the_head_has_have_a_picture_when_they_are_an_act() {
        // MENDED to the new fact: a line has the picture of what it does (`act_icon`), not of the key it was given, and Sleep, Wake, Fork, the side, the managers' lines, the lines that go to a
        // helper's manager, set an agent up or track a program, the stop of a dev server and a plugin's line, which had none, have one. A fact (a branch, a status) is the one line without.
        for (key, what) in every_head_act() {
            let icon = pictured(act_line(key, what.clone())).icon;
            assert_eq!(icon.is_none(), what == HeaderMenuDo::Info, "{key}: a line of the head has a picture, and a fact is the one that has none");
        }
        let carried = [LineDo::Carry(Carry::Fork), LineDo::Carry(Carry::Door), LineDo::Side, LineDo::Manager(ManagerDo::Brief), LineDo::Manager(ManagerDo::Unmake), LineDo::Manager(ManagerDo::Adopt)];
        for what in carried {
            assert!(pictured(MenuLine::new("words", "key", "", what.clone())).icon.is_some(), "{what:?} has a picture");
        }
        assert_eq!(act_icon(&LineDo::Carry(Carry::Fork)), Some(assets::GIT_BRANCH), "the Thread's own Fork button has the same branch");
        // A Thread has Sleep or Wake, never both, so the crescent that marks a tab asleep can be the picture of both.
        assert_eq!(act_icon(&LineDo::Head(HeaderMenuDo::Sleep)), act_icon(&LineDo::Head(HeaderMenuDo::Wake)));
        // A line that came with a picture of its own keeps it.
        let own = MenuLine::new("x", "copy-session-id", "", LineDo::Tabs).with_icon(assets::BLANK);
        assert_eq!(pictured(own).icon, Some(assets::BLANK));
    }

    /// The Thread's head menu with every line that it can have at once, the ones that the window makes where it has the pane given by `picture` as the window gives them, and a mark that rings.
    fn full_thread_menu() -> PaneFacts {
        let made = |key: &str, icon: &'static str| line(key).with_icon(icon);
        let mut facts = thread_pane();
        // Words are selected in it, so that Copy and Ask agent are in the menu too.
        (facts.selected, facts.taker) = (true, Some(Taker::Pick));
        facts.zoom = Some(made("zoom", picture::ZOOM));
        facts.float = Some(made("float", picture::FLOAT));
        facts.new_float = Some(made("float-new", picture::NEW_FLOAT));
        facts.break_out = Some(made("break-out", picture::NEW_TAB));
        facts.window = Some(made("move-to-window", picture::TO_WINDOW));
        facts.rename = Some(rename_line());
        facts.close_others = Some(close_others_line());
        facts.read = Some(mark_line(true));
        facts.head = acts(&[
            "form-screen", "find-in-thread", "copy-pane-number", "copy-session-id", "copy-thread-markdown", "export-thread", "export-thread-markdown", "notices", "services", "agent-settings", "processes",
            "task-run", "task-test", "task-build", "task-stop", "set-up", "go-to-manager", "roster", "plugin-a-b", "sleep-thread", "add-folder", "scene-sound", "scene-sound-volume", "scene-sound-ambience",
        ]);
        facts.carry = vec![MenuLine::new("Fork this session", "fork", "", LineDo::Carry(Carry::Fork)), MenuLine::new("Ask on the side", "side", "", LineDo::Side)];
        facts.managers = vec![
            MenuLine::new("Brief this manager", "manager-brief", "", LineDo::Manager(ManagerDo::Brief)),
            MenuLine::new("Unmark this manager", "manager-unmark", "", LineDo::Manager(ManagerDo::Unmake)),
            MenuLine::new("Add to manager\u{2026}", "manager-adopt", "", LineDo::Manager(ManagerDo::Adopt)),
        ];
        facts
    }

    #[test]
    fn no_two_lines_of_a_panes_menu_share_a_picture() {
        // The head's menu of a Thread, and of a Terminal that has its screen's lines too: two lines with one picture would be read as one act.
        let mut terminal = terminal_pane(true, Taker::Pick);
        terminal.rename = Some(rename_line());
        terminal.close_others = Some(close_others_line());
        terminal.reset = Some(reset_line());
        terminal.read = Some(mark_line(false));
        terminal.head = acts(&["copy-pane-number", "notices", "services", "processes", "task-run", "task-stop", "track-agent", "not-agent", "roster", "set-up", "plugin-a-b"]);
        for (who, facts) in [("Thread", full_thread_menu()), ("Terminal", terminal)] {
            let menu = pane_menu_lines(PaneMenuKind::Head, facts);
            let mut seen: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
            for line in menu.groups.iter().flatten() {
                let Some(icon) = line.icon else { continue };
                if let Some(other) = seen.insert(icon, line.key.as_str()) {
                    panic!("{who}: {} and {other} have the one picture {icon}", line.key);
                }
            }
            assert!(seen.len() >= 12, "{who}: the menu has its pictures: {seen:?}");
        }
        // The two that ring a pane say it the same way: the Thread's own `Mark as unread` has the dot that the pane's has.
        assert_eq!(act_icon(&LineDo::Head(HeaderMenuDo::MarkThreadUnread)), mark_line(false).icon);
        assert_ne!(mark_line(true).icon, mark_line(false).icon, "the bell that is put out and the one that is lit again are two");
    }

    #[test]
    fn no_line_of_a_panes_menu_is_bare_but_the_facts_it_tells() {
        // Every line that a menu of a pane is made of, as the head makes the lines and the menu draws them: the Thread's with all that it can have, and a Terminal's. A line that is not an act
        // (`HeaderMenuDo::Info`: a branch, a status) is the one without a picture, and the menu keeps its place free.
        let mut facts = full_thread_menu();
        facts.head.push(act_line("branch", HeaderMenuDo::Info));
        let mut terminal = terminal_pane(true, Taker::Pick);
        terminal.zoom = Some(line("zoom").with_icon(picture::ZOOM));
        terminal.float = Some(line("float").with_icon(picture::FLOAT));
        terminal.managers = Vec::new();
        terminal.head = acts(&["services", "processes", "track-agent", "not-agent"]);
        for (who, facts) in [("Thread", facts), ("Terminal", terminal)] {
            for kind in [PaneMenuKind::Screen, PaneMenuKind::Head] {
                for line in pane_menu_lines(kind, facts.clone()).groups.iter().flatten() {
                    let fact = matches!(line.what, LineDo::Head(HeaderMenuDo::Info));
                    assert_eq!(line.icon.is_none(), fact, "{who}: {} has no picture in the menu of {kind:?}", line.key);
                }
            }
        }
    }

    #[test]
    fn the_head_menu_has_three_families_and_the_pane_ones_come_first_and_sleep_last_before_close() {
        // What is done to the pane | what is done to its Thread | Sleep and the notices | Close. The families are told by what a line does, so a line keeps its place whatever its words are.
        let menu = pane_menu_lines(PaneMenuKind::Head, full_thread_menu());
        let keys: Vec<&str> = menu.keys().into_iter().flatten().collect();
        let at = |key: &str| keys.iter().position(|have| *have == key).unwrap_or_else(|| panic!("{key} is a line: {keys:?}"));
        let pane = ["split-right", "float", "float-new", "zoom", "rename", "copy-pane-number", "move"];
        let thread = ["form-screen", "fork", "side", "copy-session-id", "export-thread-markdown", "add-folder", "agent-settings", "manager-adopt"];
        let tail = ["sleep-thread", "notices"];
        let (last_of_pane, first_of_thread) = (pane.iter().map(|key| at(key)).max().unwrap(), thread.iter().map(|key| at(key)).min().unwrap());
        assert!(last_of_pane < first_of_thread, "the pane's lines come before its Thread's: {keys:?}");
        let last_of_thread = thread.iter().map(|key| at(key)).max().unwrap();
        assert!(tail.iter().all(|key| at(key) > last_of_thread), "Sleep and the notices come after its Thread's: {keys:?}");
        assert!(tail.iter().all(|key| at(key) < at("close")), "and before Close: {keys:?}");
        // Fork and the ways to carry the Thread on stand before what is copied and exported, which stand before its mark, its folders and its settings.
        assert!(at("fork") < at("copy-session-id") && at("export-thread-markdown") < at("add-folder"), "{keys:?}");
        // The pane's number is one of the pane's names: it stands with Rename, before Move to.
        assert!(at("rename") < at("copy-pane-number") && at("copy-pane-number") < at("move"), "{keys:?}");
    }

    #[test]
    fn where_a_pane_can_go_is_one_line_that_is_there_while_it_has_somewhere_to_go() {
        let line_of = |facts: PaneFacts| pane_menu_lines(PaneMenuKind::Head, facts).keys().into_iter().flatten().any(|key| key == "move");
        let nowhere = PaneFacts { tabs: Vec::new(), break_out: None, window: None, ..terminal_pane(false, Taker::Nobody) };
        assert!(!line_of(nowhere.clone()), "a pane that has no other tab, no company and no agent to take out goes nowhere");
        assert!(line_of(PaneFacts { tabs: lines(&["move-1"]), ..nowhere.clone() }), "another tab is a place");
        assert!(line_of(PaneFacts { break_out: Some(line("break-out")), ..nowhere.clone() }), "a tab of its own is a place");
        assert!(line_of(PaneFacts { window: Some(line("move-to-window")), ..nowhere }), "a window of its own is a place");
        // And none of the places is a line of the menu: the list that the one line opens holds them.
        let head_menu = pane_menu_lines(PaneMenuKind::Head, full_thread_menu());
        let all: Vec<&str> = head_menu.keys().into_iter().flatten().collect();
        assert!(!all.iter().any(|key| ["break-out", "move-to-window", "move-back-to-window"].contains(key)) && !all.iter().any(|key| key.starts_with("move-") && *key != "move"), "{all:?}");
    }

    #[test]
    fn a_thread_head_has_the_one_mark_line_that_applies() {
        // The pane rings or not (`read`), and the Thread has work that was looked at or not (`thread`): the marks that the head shows.
        let marks = |read: Option<MenuLine>, thread: bool| -> Vec<(String, Option<&'static str>)> {
            let mut facts = thread_pane();
            facts.read = read;
            if thread {
                facts.head.push(MenuLine::new("Mark as unread", "mark-thread-unread", "", LineDo::Head(HeaderMenuDo::MarkThreadUnread)));
            }
            let menu = pane_menu_lines(PaneMenuKind::Head, facts);
            menu.groups.iter().flatten().filter(|line| line.key.starts_with("mark-")).map(|line| (line.key.clone(), line.icon)).collect()
        };
        let one = |key: &str, icon: &'static str| vec![(key.to_string(), Some(icon))];
        assert_eq!(marks(Some(mark_line(true)), true), one("mark-read", assets::BELL), "it rings: it is read and not offered as unread, whatever the Thread says");
        assert_eq!(marks(Some(mark_line(true)), false), one("mark-read", assets::BELL));
        assert_eq!(marks(Some(mark_line(false)), true), one("mark-thread-unread", assets::BELL_DOT), "it does not ring: the Thread's own line, with the dot of the pane's");
        assert_eq!(marks(Some(mark_line(false)), false), one("mark-unread", assets::BELL_DOT), "no work to bring back: the pane's own line");
        assert_eq!(marks(None, true), one("mark-thread-unread", assets::BELL_DOT), "an agent at work with a turn that was looked at keeps the Thread's line");
        assert!(marks(None, false).is_empty(), "an agent at work, with nothing looked at, has neither");
    }

    #[test]
    fn the_words_of_the_menu_say_what_cannot_be_done_now() {
        let mut facts = terminal_pane(true, Taker::Pick);
        facts.tabs.clear();
        facts.break_out = None;
        facts.zoom = Some(MenuLine::new("Zoom pane", "zoom", "\u{21e7}\u{2318}\u{21a9}", LineDo::Pane(PaneDo::Zoom)));
        facts.scrollback = Some(scrollback_line(false));
        let menu = pane_menu_lines(PaneMenuKind::Screen, facts);
        assert_eq!(
            menu.says(),
            "Copy, Ask agent\u{2026}, Paste, Select all, Split right, Split down, Float pane, Zoom pane, Find, Open scrollback in editor (not now), \
             Clear screen, Restart shell, Close pane"
        );
        assert_eq!(pane_menu_lines(PaneMenuKind::Screen, lone_pane()).says().rsplit(", ").next(), Some("Close pane (closes tab)"));
    }

    #[test]
    fn the_greyed_scrollback_line_gives_the_reason_the_palette_gives() {
        assert_eq!(NO_EDITOR, crate::editor::nobody());
    }

    #[cfg(unix)]
    #[test]
    fn what_shows_a_change_is_typed_for_a_name_that_is_quoted_and_is_not_typed_for_one_with_a_control_character() {
        assert_eq!(changes_line("src/a.rs", false).as_deref(), Some("git diff HEAD -- src/a.rs\r"));
        assert_eq!(changes_line("my notes/it's.txt", false).as_deref(), Some("git diff HEAD -- 'my notes/it'\\''s.txt'\r"));
        assert_eq!(changes_line("new.txt", true).as_deref(), Some("git diff --no-index -- /dev/null new.txt\r"));
        for name in ["a\nb", "a\rb", "a\u{3}b", "\u{1b}[2J", "a\u{7f}", "x y\u{15}"] {
            assert_eq!(changes_line(name, false), None, "{name:?}");
            assert_eq!(changes_line(name, true), None, "{name:?}");
        }
    }

    #[test]
    fn an_editor_is_opened_at_the_line_that_was_picked_in_the_file_that_is_read_and_at_the_first_for_any_other() {
        let read = Some((PathBuf::from("/p/src/a.rs"), 14));
        // The three dots of the head of the file that is read: the line that was picked.
        assert_eq!(line_to_open(read.clone(), Path::new("/p/src/a.rs")), 14);
        // A row of the tree for another file, or nothing read: the first line.
        assert_eq!(line_to_open(read, Path::new("/p/src/b.rs")), 1);
        assert_eq!(line_to_open(None, Path::new("/p/src/a.rs")), 1);
    }

    #[test]
    fn git_is_left_alone_for_three_times_what_the_last_asking_took_and_never_less_than_the_floor() {
        let secs = Duration::from_secs;
        let millis = Duration::from_millis;
        // Never asked: now.
        assert_eq!(changes_held(secs(4), millis(30), None), Duration::ZERO);
        // The timer's look: not before four seconds, whatever was quick.
        assert_eq!(changes_held(secs(4), millis(30), Some(secs(1))), secs(3));
        assert_eq!(changes_held(secs(4), millis(30), Some(secs(4))), Duration::ZERO);
        // What was seen to change: not held to four seconds, but a slow git is left three times as long.
        assert_eq!(changes_held(Duration::ZERO, millis(30), Some(millis(10))), millis(80));
        assert_eq!(changes_held(Duration::ZERO, millis(30), Some(millis(500))), Duration::ZERO);
        assert_eq!(changes_held(Duration::ZERO, secs(2), Some(secs(2))), secs(4));
        // A slow one holds the timer's look as well: three times 3 s is more than the floor.
        assert_eq!(changes_held(secs(4), secs(3), Some(secs(3))), secs(6));
    }
}
