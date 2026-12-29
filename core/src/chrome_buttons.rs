//! Which buttons of the window's chrome are drawn, as data (build127).
//!
//! The top bar and the head of a pane each carry buttons. Every one has an id that is also its probe name (a pane's buttons leave out
//! the pane's number; the sign of Find keeps the name it had in the strip over the Thread, `chat-find-open`), so that a script, a saved
//! list and a menu all say the same thing. A person hides the ones that may be hidden
//! (the config keys `bar_buttons_hidden` and `pane_buttons_hidden` are lists of ids); what is hidden, and what a narrow bar or head has no
//! room for, is a plain line in the one `...` menu with its key, so nothing is lost by hiding it.
//!
//! The bar and the head ask this file what is drawn: `Hidden::has` for the person's choice and `visible` for the room. Nothing in them
//! decides it again.
//!
//! The list that is NOT written (`Hidden::of`) is the calm set, the one a person who never opened Customize View sees. A window that a
//! script drives and a unit test read it as nothing hidden, so that every old script, picture and test keeps clicking the buttons it
//! always did; `CURSIO_CHROME=calm` asks for the calm set there (the new scripts and pictures do).

/// Where a button stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The bar over the panes (and, for the few buttons that stand in both, the vertical list's own row and foot).
    Bar,
    /// The head of a pane.
    Pane,
}

/// One button of the chrome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Button {
    /// The probe name, without a pane's number.
    pub id: &'static str,
    /// What a menu line and a list of Customize View call it. It is the English key of the words in the table of a language, and whoever shows it
    /// asks for them: `tr!(button.words)`.
    pub words: &'static str,
    pub place: Place,
    /// Whether a person may hide it. The rest are always drawn: the one `...` menu holds what is hidden, and the head's close button and
    /// the head's own pieces are what makes a pane a pane.
    pub hideable: bool,
    /// Whether the calm set hides it.
    pub calm_hidden: bool,
    /// The keymap row whose key does the same, for the line of a menu (`keymap::live::shown`); empty when it has none.
    pub key: &'static str,
    /// A tool that is OFF until a person turns it on, the other way round from the rest: a list of the file turns it on with `+` and its id (`TURNED_ON`), and no other list,
    /// the calm set or a window that a script drives has it. Customize View has its row like any other, and a list that hides nothing hides nothing of it.
    pub opt_in: bool,
}

const fn bar(id: &'static str, words: &'static str, key: &'static str, calm_hidden: bool) -> Button {
    Button { id, words, place: Place::Bar, hideable: true, calm_hidden, key, opt_in: false }
}

const fn pane(id: &'static str, words: &'static str, key: &'static str, calm_hidden: bool) -> Button {
    Button { id, words, place: Place::Pane, hideable: true, calm_hidden, key, opt_in: false }
}

/// A tool of a pane's head that is off until a person turns it on (`Button::opt_in`).
const fn tool(id: &'static str, words: &'static str, key: &'static str) -> Button {
    Button { id, words, place: Place::Pane, hideable: true, calm_hidden: false, key, opt_in: true }
}

const fn fixed(id: &'static str, words: &'static str, place: Place) -> Button {
    Button { id, words, place, hideable: false, calm_hidden: false, key: "", opt_in: false }
}

/// Every button the model knows, in the order a list shows them (the bar's from the left, then the head's).
///
/// `tabs-all` (the list of all tabs), `tabs-list`, the update mark, the plugins' chips and the head's state chips are not here: they are
/// facts that show only while they are true, and a person never chose them. The head's switch between a Thread and the agent's screen is
/// ONE id here, `pane-switch`, for both directions (`build133` t5): what is drawn is called `pane-chat` or `pane-term` by where it goes, and those
/// stay the probe names a script clicks, but they are no ids of this table. It is drawn only on a pane whose agent has both forms, so a line of the
/// list that hides it says nothing of a pane that has none.
pub const BUTTONS: &[Button] = &[
    bar("sessions", tr_const!("Sessions"), "focus-sessions", false),
    // The filter of the list, `Only what the agents do`, is the first button of the LIST's foot with the table's id `side-eye` (its probe name; a funnel since design36, his
    // A735: move the filter button into the sidebar, up or down, as Rex has it, and his A762 picture: Rex's filter stands at the left of the foot of its list, its new-tab
    // buttons at the right). It is no choice: it is drawn whenever the list is, so the calm set does not hide it, Customize View has no line for it and a word of it in a
    // saved list does nothing. A list that is put away, and the drawer of a list that hides itself, have no foot on the screen: the one `...` menu has a line for it there.
    fixed("side-eye", tr_const!("Activity"), Place::Bar),
    bar("new-tab", tr_const!("New tab"), "new-tab", false),
    bar("projects-chip", tr_const!("Projects"), "go-to-project", false),
    bar("palette", tr_const!("Search"), "command-palette", false),
    // The eye of the tabs along the top (b3344, Rex Beta's eye of its strip): a press opens the card with the list of what the agents do (`workspace/sidebar_activity.rs`). A window with its
    // tabs in the vertical list HAS that list and its funnel (`side-eye`), so only the strip draws the eye and only the strip's Customize View has a row for it (`ONLY_IN_THE_STRIP`).
    // It is a choice as the other bar buttons are, and no calm-set one: Rex draws it always.
    bar("bar-activity", tr_const!("Activity"), "", false),
    bar("bar-board", tr_const!("Board"), "", true),
    bar("files", tr_const!("Files and changes"), "toggle-files", false),
    // The window's menu has ONE id wherever its button stands (his A949k): at the right end of the bar, and in a window in one row, which draws no bar, in the first head, first in its right
    // group, with the tip `Window menu` (`pane_view`; the `...` of every head is the pane's menu). It is no choice and Customize View has no line for it; the place here stays the bar's.
    fixed("bar-more", tr_const!("More"), Place::Bar),
    pane("chat-find-open", tr_const!("Find"), "find", false),
    pane("pane-zoom", tr_const!("Zoom"), "zoom-pane", true),
    pane("pane-split-right", tr_const!("Split right"), "split-right", true),
    pane("pane-split-down", tr_const!("Split down"), "split-down", true),
    pane("pane-float", tr_const!("Float pane"), "pop-out-pane", true),
    pane("pane-switch", tr_const!("Switch Thread and Terminal"), "switch-form", true),
    // The tools that are off until a person turns them on (`Button::opt_in`): the pencil that names the pane, and the one that makes a Terminal new.
    tool("pane-rename", tr_const!("Rename pane"), ""),
    tool("pane-reset", tr_const!("Reset terminal"), ""),
    fixed("pane-move", tr_const!("More"), Place::Pane),
    fixed("pane-close", tr_const!("Close pane"), Place::Pane),
];

/// What the probe name of a plugin's button in a head begins with (`ButtonView::pane_probe`): its id is `pane-plugin-PLUGIN-ACTION`, and
/// a person may hide it like the head's own, though the plugin may not be running now.
pub const PLUGIN_BUTTON: &str = "pane-plugin-";

/// What stands before the id of a tool that is off until it is turned on, in the list of the file (`Button::opt_in`): `+pane-rename`.
pub const TURNED_ON: &str = "+";

/// The button with this id, when the model knows it.
pub fn button(id: &str) -> Option<&'static Button> {
    BUTTONS.iter().find(|button| button.id == id)
}

/// The buttons of one place, in the order of `BUTTONS`.
pub fn buttons(place: Place) -> impl Iterator<Item = &'static Button> {
    BUTTONS.iter().filter(move |button| button.place == place)
}

/// The doors that have no button of their own while the list stands in the layout: the Sessions are its past rows (`Home::Rows` in `plan`, `build297_sessions_in_the_list`,
/// his A857) and the projects are the chip in the second row of its head (`Home::Chip`, `build_vertical_list_project_chip`, his A983a, which replaced the heading of a project as the
/// way to one: «в горизонтальной есть projects, а вертикальной нет»), so the vertical layout draws no button for either, and Customize View has no row to hide it by. Keys, commands
/// and the palette's lines stay.
pub const MOVED_INTO_THE_LIST: &[&str] = &["sessions", "projects-chip"];

/// The door the strip along the top gave up (`build311_horizontal_project_chip`, his A912a): the project's chip is the strip's chip of the scope now (`Home::Chip`), which is no
/// button a person hides: it is the one way to the project whose tabs the strip shows. The word stays in a person's file. The clock of the Sessions is not in this list any more
/// (`build_horizontal_sessions_door`, his A983c): the strip draws it again, first after the traffic lights, and it is the person's to hide, so the strip has its row.
pub const LEFT_OUT_OF_THE_STRIP: &[&str] = &["projects-chip"];

/// The doors that only the strip along the top has (b3344): the eye that opens the card of what the agents do. The list of tabs has that activity itself (its funnel filters it), so a
/// window with the list in the layout draws no eye and Customize View has no row for it there.
pub const ONLY_IN_THE_STRIP: &[&str] = &["bar-activity"];

/// The buttons of one place that a person may choose to hide in a window whose tabs are in the list (`vertical`) or along the top: the rows of Customize View. Neither layout has a row
/// for a door it does not draw (`MOVED_INTO_THE_LIST` for the list, `LEFT_OUT_OF_THE_STRIP` for the strip), for there is no button there to hide; the clock of the Sessions is a row of
/// the strip and of no list, so is the eye (`ONLY_IN_THE_STRIP`), and the pane's head is the same in both.
pub fn offered(place: Place, vertical: bool) -> impl Iterator<Item = &'static Button> {
    let left_out = if vertical { MOVED_INTO_THE_LIST } else { LEFT_OUT_OF_THE_STRIP };
    buttons(place).filter(move |button| button.hideable && !left_out.contains(&button.id) && !(vertical && ONLY_IN_THE_STRIP.contains(&button.id)))
}

/// Whether a button of this id may be hidden: the ones the table says, and any plugin's button of a head. An id that is none of them is
/// not a button of ours (a word a person typed, a button of a later Cursio): it is kept in the file and does nothing.
pub fn can_hide(id: &str) -> bool {
    match button(id) {
        Some(button) => button.hideable,
        None => id.starts_with(PLUGIN_BUTTON) && id.len() > PLUGIN_BUTTON.len(),
    }
}

/// The ids the calm set hides in this place, in the order of `BUTTONS`.
pub fn calm_ids(place: Place) -> Vec<String> {
    buttons(place).filter(|button| button.calm_hidden).map(|button| button.id.to_string()).collect()
}

/// Whether this window wears the calm chrome when the person has said nothing: a person's own window always, a window that a script drives
/// and a unit test only when `CURSIO_CHROME=calm` asks, so that every old script, picture and test keeps the buttons it always clicked.
/// The pane's short title (`pane_view::head_sentence`) is part of the same calm and asks the same question.
pub fn calm_window() -> bool {
    let driven = cfg!(any(test, test_support)) || std::env::var_os("CURSIO_SCRIPT").is_some();
    !driven || std::env::var_os("CURSIO_CHROME").is_some_and(|word| word == "calm")
}

/// What a person has hidden in one place: the ids as the file wrote them, in the file's order, with the ones that are no button of ours
/// kept (a file is the person's own, and a later Cursio may know them) and ignored (`has`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    ids: Vec<String>,
}

impl Hidden {
    /// What a file says: its words, each once.
    pub fn saved(words: &[String]) -> Hidden {
        let mut ids: Vec<String> = Vec::with_capacity(words.len());
        for word in words {
            let word = word.trim();
            if !word.is_empty() && !ids.iter().any(|id| id == word) {
                ids.push(word.to_string());
            }
        }
        Hidden { ids }
    }

    /// The calm set of a place.
    pub fn calm(place: Place) -> Hidden {
        Hidden { ids: calm_ids(place) }
    }

    /// What a window shows in this place when the file says `saved` (the key is not written when it is `None`): the file's list, which
    /// is empty when the person turned everything on, else the calm set, except in a window that a script drives and in a unit test, which
    /// read it as nothing hidden unless `CURSIO_CHROME=calm` asks for the calm set. This is the one place that decides it.
    pub fn of(place: Place, saved: Option<&[String]>) -> Hidden {
        match saved {
            Some(words) => Hidden::saved(words),
            None if calm_window() => Hidden::calm(place),
            None => Hidden::default(),
        }
    }

    /// Whether the person hid the button with this id. A button that cannot be hidden is never hidden, whatever the file says. A tool that is off until a person turns it on
    /// (`Button::opt_in`) counts as hidden unless the list says `+` and its id.
    pub fn has(&self, id: &str) -> bool {
        if button(id).is_some_and(|button| button.opt_in) {
            return !self.ids.iter().any(|saved| saved.strip_prefix(TURNED_ON) == Some(id));
        }
        can_hide(id) && self.ids.iter().any(|saved| saved == id)
    }

    /// The same set with this button hidden or shown. The ids that are none of ours stay where they were, and a button hidden now goes
    /// at the end.
    pub fn with(&self, id: &str, hide: bool) -> Hidden {
        // A tool that is off until it is turned on is written the other way round: `+` and its id while it is on.
        if button(id).is_some_and(|button| button.opt_in) {
            let word = format!("{TURNED_ON}{id}");
            let mut ids: Vec<String> = self.ids.iter().filter(|saved| **saved != word).cloned().collect();
            if !hide {
                ids.push(word);
            }
            return Hidden { ids };
        }
        let mut ids: Vec<String> = self.ids.iter().filter(|saved| *saved != id).cloned().collect();
        if hide && can_hide(id) {
            ids.push(id.to_string());
        }
        Hidden { ids }
    }

    /// The ids as they are written to the file.
    pub fn written(&self) -> &[String] {
        &self.ids
    }

    /// The set for a frame in which the board has `waits` things for the person: hidden, the board's button still comes back with its
    /// number while something waits (the number is the reason to draw a button), and goes again when nothing does.
    pub fn board_back_when(&self, waits: bool) -> Hidden {
        if waits { self.with("bar-board", false) } else { self.clone() }
    }

    /// Whether this is what the calm set says in this place, however it is written. The tests pin that a saved list means the calm set in
    /// any order and with strangers in it; the window never asks, so it is not built for the app.
    #[cfg(any(test, test_support))]
    pub fn is_calm(&self, place: Place) -> bool {
        let calm = Hidden::calm(place);
        buttons(place).all(|button| self.has(button.id) == calm.has(button.id))
    }
}

/// A button that is there to be drawn now, and the room it takes with the gap before it.
#[derive(Clone, Copy, Debug)]
pub struct Slot<'a> {
    pub id: &'a str,
    pub width: f32,
}

/// What `visible` made of the buttons that are there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Split {
    /// Drawn, in the order the slots came.
    pub shown: Vec<String>,
    /// Not drawn because the person hid them.
    pub hidden: Vec<String>,
    /// Not drawn because there is no room, in the order they went.
    pub overflow: Vec<String>,
}

impl Split {
    /// Whether the button is drawn.
    pub fn draws(&self, id: &str) -> bool {
        self.shown.iter().any(|shown| shown == id)
    }

    /// Whether the button is there but not drawn, whatever the reason: what a line of the `...` menu stands for.
    pub fn undrawn(&self, id: &str) -> bool {
        self.hidden.iter().chain(&self.overflow).any(|undrawn| undrawn == id)
    }
}

/// The order in which the bar's right side gives way when it is too narrow, the first step first: the project's chip, then the strip's eye (b3344: it goes before the board and the files
/// do, so the room that those two need is what it was), then the board, then the files' button. The search, the one menu, the new tab and the Sessions button never go: what they take is
/// counted before the right side is judged.
pub const BAR_ORDER: &[&[&str]] = &[&["projects-chip"], &["bar-activity"], &["bar-board"], &["files"]];

/// Which of the buttons that are there are drawn in `room` points: those the person did not hide, less the steps of `order` that the room
/// asks for, each step taking all its buttons at once. A button that is in no step never goes. The ones that are not drawn are told apart
/// (hidden by the person, or no room) because the menu says the same lines for both.
pub fn visible(room: f32, slots: &[Slot<'_>], hidden: &Hidden, order: &[&[&str]]) -> Split {
    let mut split = Split::default();
    let mut drawn: Vec<(&str, f32)> = Vec::with_capacity(slots.len());
    for slot in slots {
        if hidden.has(slot.id) {
            split.hidden.push(slot.id.to_string());
        } else {
            drawn.push((slot.id, slot.width));
        }
    }
    let mut used: f32 = drawn.iter().map(|(_, width)| *width).sum();
    for step in order {
        if used <= room {
            break;
        }
        for id in *step {
            if let Some(at) = drawn.iter().position(|(drawn_id, _)| drawn_id == id) {
                let (gone, width) = drawn.remove(at);
                used -= width;
                split.overflow.push(gone.to_string());
            }
        }
    }
    split.shown = drawn.into_iter().map(|(id, _)| id.to_string()).collect();
    split
}

// ---- where the doors stand (his A858, the study `research95`: the list is ONE column) -------------------------------------------------------------

/// What a frame has of the list of tabs, as far as the places of the chrome's doors go (`plan`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    /// The list stands in the layout, at the left or at the right, in a window wide enough for it: its head and its foot hold the doors that moved there.
    Shown,
    /// The tabs are in a list that is not in the layout now: put away (a window in one row, or the pill that comes with the pointer) or hiding in its drawer. The bar holds
    /// every door, as it did.
    Away,
    /// The tabs are along the top, by the setting or because the window is under 480 points. There is no column, and the bar holds every door, as it did.
    Strip,
}

impl Column {
    /// The column of a frame. `vertical` is the setting (`tabs = vertical`), `listed` that the list takes room in the layout of this frame (a window under 480 points has
    /// none, whatever the setting says), `away` that the list is put away or hides itself.
    pub fn of(vertical: bool, listed: bool, away: bool) -> Column {
        match (vertical, listed, away) {
            (true, true, _) => Column::Shown,
            (true, false, true) => Column::Away,
            _ => Column::Strip,
        }
    }
}

/// Where one door of the chrome stands in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    /// The first row of the list, at the end that is away from the button that puts the list away.
    Head,
    /// The last row of the list, the foot.
    Foot,
    /// The right end of the bar; for the Sessions' clock its left end, the first button after the traffic lights.
    Bar,
    /// Nowhere on the screen: a line of the one `...` menu stands for it (the person hid it).
    Menu,
    /// By the filter's funnel, at the left of the list's foot: the Board's count stands there while something waits.
    Funnel,
    /// The list's own rows, where a door that moved into the list stands: the past rows for the Sessions (`build297_sessions_in_the_list`, his A857, his A1089a), in the layout or in the
    /// drawer of a list that is away. Such a door has no button in the head, the foot or the bar and no line of the one menu; its key, its command and its palette line are what they are everywhere.
    Rows,
    /// The chip that says whose tabs the strip or the list shows and opens the menu of the projects (`strip_scope.rs`): the Projects' home wherever the tabs are drawn, at the left of
    /// the tabs along the top (`build311_horizontal_project_chip`; it takes the place the bar's project chip had there, so that the row has one chip for the project and not two) and
    /// in the second row of the list's head while the list stands in the layout (`build_vertical_list_project_chip`, his A983a). It is one chip made one way, reading one state.
    Chip,
}

/// What `plan` is asked about one frame.
#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    pub column: Column,
    /// What the person hid of the bar's buttons (the calm set where they never chose).
    pub hidden: &'a Hidden,
    /// A newer Cursio or agent is out (`update_notice`): its mark has a place.
    pub update: bool,
    /// Something waits for the person (a tab asks, or an agent's work is to be looked over: `Alerts::total() > 0`): the Board's count has a place.
    pub waits: bool,
}

/// Where the doors that have two homes stand in one frame. The bar and the list both ask this one plan and decide nothing of their own, so a door is never drawn twice or in
/// neither: while the list stands in the layout its head holds the search and its foot the one menu, and a window that has no column in the layout has them at the right end of
/// the bar, where they always were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub search: Home,
    pub more: Home,
    /// The mark of a newer Cursio or agent: none while nothing is newer, else in the foot of the list (between the funnel and the one menu) while the list stands in the layout,
    /// and at the right end of the bar, before its buttons, everywhere else. Its probe names (`update-mark`, `update-mark-KEY`, `update-mark-word`) are the
    /// same in both places. A window in one row has no bar for the second home: there the mark is the dot on the first head's window menu and the first line of that menu
    /// (`Workspace::window_door_dot`, `updates_line`), and the foot of the list's drawer still has the mark itself.
    pub update: Option<Home>,
    /// The Board's count: none while nothing waits. While the list stands in the layout and the person's bar has no Board button (the calm set, which is what they have where they
    /// never chose) it is a count by the funnel in the foot of the list, and the bar does not bring its button back; everywhere else it is the bar's Board button, which comes back
    /// with its number while something waits (`Hidden::board_back_when`) and is there all the time where the person kept it. The Board's line in the funnel's menu is no part of this:
    /// it stands there whether anything waits or not.
    pub board: Option<Home>,
    /// The Sessions: while the list stands in the layout, or is away and has its edge, they are its past rows (`Rows`: no button and no line, ⌥⌘S and the palette turn them on and put the keyboard in
    /// the foot's filter; an away list's edge, its door and its drawer bring the rows, his A1405); where the tabs are along the top the bar's clock, the first button after the traffic lights
    /// (`Bar`: `build_horizontal_sessions_door`, his A983c), or a line of the one menu (`Menu`) where the person hid it. The capsule of a list put away keeps its plus and its way back and the clock
    /// is out of it and of the drawer's bar (`build311_horizontal_project_chip`, his A914c). The chip's menu, ⌥⌘S, ⇧⌘S and the palette are the other ways to them everywhere.
    pub sessions: Home,
    /// The projects: where the tabs are drawn, the one chip of the scope (`Chip`, which names whose tabs are shown): at the left of the tabs along the top, and in the second row of
    /// the head of the list while it stands in the layout (his A983a); in a window whose list is away the bar's chip, or a line of the one menu where the person hid it.
    pub projects: Home,
}

/// Where each door stands. A button that the person hid is theirs: a hidden search is a line of the one menu in every window. The one menu is never hidden (it holds the lines
/// for what is).
pub fn plan(facts: Facts<'_>) -> Plan {
    let column = facts.column == Column::Shown;
    // A door that has no place of its own in a window whose list is away stands where the bar would draw its button, and is a line of the one menu where the person hid it.
    let away = |id: &str| if facts.hidden.has(id) { Home::Menu } else { Home::Bar };
    Plan {
        // The clock is the strip's door to the Sessions: the bar's button where the tabs are along the top, and a line of the one menu where the person hid it. In a window whose list is away the
        // capsule has the plus and the way back instead of it (his A914c), and the Sessions are the rows of the list that its edge, its door, its key and the palette bring: no line of the menu
        // either (his A1405), and the word `sessions` of a saved file does nothing.
        sessions: match facts.column {
            Column::Shown | Column::Away => Home::Rows,
            Column::Strip if !facts.hidden.has("sessions") => Home::Bar,
            Column::Strip => Home::Menu,
        },
        // The tabs along the top have the strip's chip, and the list in the layout has the same chip in its head, whatever the person's file says of the old project chip: it is the way to
        // the scope, so it is never hidden. Only a list that is away leaves the old chip of the bar to say which project the tab in front is of.
        projects: if facts.column == Column::Away { away("projects-chip") } else { Home::Chip },
        search: if facts.hidden.has("palette") { Home::Menu } else if column { Home::Head } else { Home::Bar },
        more: if column { Home::Foot } else { Home::Bar },
        update: facts.update.then_some(if column { Home::Foot } else { Home::Bar }),
        board: facts.waits.then_some(if column && facts.hidden.has("bar-board") { Home::Funnel } else { Home::Bar }),
    }
}

impl Plan {
    /// The probe names of what stands at `home`, in the order it is drawn: the mark of an update first (it stands before the bar's buttons and before the foot's menu), then the
    /// search, the Board's count and the one menu. In the bar they are the names of the bar's buttons, in the head, the foot and by the funnel those of the list's (the mark keeps
    /// its name in both). Whether the bar's Board button is drawn is also a matter of the room (`bar_draws_with`); this says where it would stand.
    #[cfg(any(test, test_support))]
    pub fn at(&self, home: Home) -> Vec<&'static str> {
        let update = self.update.map(|at| (at, "update-mark", "update-mark"));
        let board = self.board.map(|at| (at, "bar-board", "side-eye-badge"));
        let all = [update, Some((self.search, "palette", "side-search")), board, Some((self.more, "bar-more", "side-more"))];
        all.into_iter().flatten().filter(|(at, ..)| *at == home).map(|(_, in_bar, in_column)| if home == Home::Bar { in_bar } else { in_column }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn every_id_is_one_probe_name_and_stands_once() {
        let mut seen = std::collections::HashSet::new();
        for button in BUTTONS {
            assert!(seen.insert(button.id), "{} is there twice", button.id);
            assert!(!button.id.is_empty() && !button.id.contains(char::is_whitespace), "{:?} is not a probe name", button.id);
            assert!(!button.words.is_empty(), "{} has no words", button.id);
            assert!(!button.id.chars().last().is_some_and(|last| last.is_ascii_digit()), "{} ends in a pane's number", button.id);
            assert!(button.hideable || !button.calm_hidden, "{} cannot be hidden and is hidden by the calm set", button.id);
        }
    }

    #[test]
    fn the_calm_sets_are_the_inventory() {
        // Mended to the new fact (fix417, his A852, rule 8: "New task is not needed there", and the layout button "is not needed at all"): a new task and the layout
        // button are no buttons of the chrome any more (the command, the palette's rows, the View menu and the `tabs` setting stay), so the calm bar set is the board
        // alone. (build149 had put the layout button and the new task in it; design36 had taken the eye of the list out.)
        assert_eq!(calm_ids(Place::Bar), words(&["bar-board"]), "the bar hides the board and not the filter of the list");
        assert_eq!(
            calm_ids(Place::Pane),
            words(&["pane-zoom", "pane-split-right", "pane-split-down", "pane-float", "pane-switch"]),
            "the head hides what arranges panes and the switch between a Thread and a Terminal (the owner's pictures 02 and 03: a lone `>_`): its find, menu and close stay"
        );
        // The Sessions button is never hidden by it, and the buttons that put the list away and bring it back (`side-hide`, `side-show`) are no ids of this table at
        // all, so no set can hide them.
        for kept in ["sessions", "side-eye", "new-tab", "projects-chip", "palette", "files", "bar-more", "chat-find-open", "pane-move", "pane-close"] {
            let place = button(kept).expect("a button of ours").place;
            assert!(!Hidden::calm(place).has(kept), "{kept} stays in the calm set");
        }
    }

    #[test]
    fn what_cannot_be_hidden_is_never_hidden_whatever_the_file_says() {
        let hidden = Hidden::saved(&words(&["bar-more", "pane-close", "pane-move", "tabs-all", "palette"]));
        assert!(!hidden.has("bar-more") && !hidden.has("pane-close") && !hidden.has("pane-move"));
        assert!(!hidden.has("tabs-all"), "the list of all tabs is a state, never a choice");
        assert!(hidden.has("palette"));
        // The filter of the list is drawn whenever the list is (design36): a saved list that names it, as every list does that a person wrote after opening Customize View
        // before this (the calm set wrote the eye into it), does nothing, and the word stays in the file.
        // Mended to the new fact (fix417, rule 8): the same holds for a new task and the layout button, which are no buttons now (fix417, his A852); the list that Customize View wrote
        // before still hides the board, and still reads as the calm set.
        let old_calm = Hidden::saved(&words(&["tabs-layout", "side-eye", "bar-new-task", "bar-board"]));
        assert!(!can_hide("side-eye") && !old_calm.has("side-eye"), "the funnel is never hidden, whatever the file says");
        assert!(!old_calm.has("tabs-layout") && !old_calm.has("bar-new-task") && old_calm.has("bar-board"), "the rest of that list still hides what it did");
        assert!(old_calm.is_calm(Place::Bar), "and it still reads as the calm set");
        assert_eq!(old_calm.written(), ["tabs-layout", "side-eye", "bar-new-task", "bar-board"], "the file's own word is not rewritten by reading it");
        // Mended to the new fact (`build133` t5, rule 8): the switch is hidden by its one id, `pane-switch`, which the calm set hides; `pane-chat` and
        // `pane-term` are what is drawn, the probe names a script clicks, and are no ids of the table.
        assert!(can_hide("pane-switch") && !can_hide("pane-chat") && !can_hide("pane-term"), "the switch is one id, and the names of what is drawn are none");
        assert_eq!(button("pane-switch").map(|button| (button.key, button.calm_hidden)), Some(("switch-form", true)));
    }

    #[test]
    fn an_id_that_is_none_of_ours_is_kept_and_does_nothing() {
        let hidden = Hidden::saved(&words(&["bar-board", "a-button-of-a-later-cursio", "", "  ", "bar-board"]));
        assert_eq!(hidden.written(), ["bar-board", "a-button-of-a-later-cursio"], "each word once, the stranger kept, the empty ones gone");
        assert!(hidden.has("bar-board") && !hidden.has("a-button-of-a-later-cursio"));
        let again = hidden.with("palette", true);
        assert_eq!(again.written(), ["bar-board", "a-button-of-a-later-cursio", "palette"], "a new one goes last and the stranger stays");
        assert_eq!(again.with("bar-board", false).written(), ["a-button-of-a-later-cursio", "palette"]);
        assert_eq!(again.with("bar-more", true), again, "what cannot be hidden is not added");
    }

    #[test]
    fn a_plugins_button_is_hidden_by_its_own_id() {
        let id = "pane-plugin-notes-open";
        assert!(can_hide(id) && !can_hide("pane-plugin-"), "any plugin's button, never the bare beginning");
        let hidden = Hidden::saved(&words(&[id]));
        assert!(hidden.has(id) && !hidden.has("pane-plugin-notes-close"));
        assert!(hidden.with(id, false).written().is_empty());
    }

    #[test]
    fn a_written_list_wins_and_an_empty_one_is_nothing_hidden() {
        let calm_bar = Hidden::calm(Place::Bar);
        assert_eq!(Hidden::of(Place::Bar, Some(&words(&["files"]))).written(), ["files"]);
        assert!(Hidden::of(Place::Bar, Some(&[])).written().is_empty(), "turning everything on is a choice, not the calm set");
        // Mended to the new fact (fix417, rule 8): the calm bar set is the board alone (a new task and the layout button are no buttons), so a list that still names those two
        // reads as the calm set, as one with a stranger in it does, and a list that hides more or less than the board does not.
        assert!(calm_bar.has("bar-board") && !calm_bar.has("bar-new-task") && !calm_bar.has("tabs-layout") && !calm_bar.has("side-eye") && !calm_bar.has("files"));
        let old = ["bar-board", "bar-new-task", "tabs-layout"];
        assert!(calm_bar.is_calm(Place::Bar) && Hidden::saved(&words(&old)).is_calm(Place::Bar), "the old three still read as the calm set");
        assert!(Hidden::saved(&words(&["bar-board"])).is_calm(Place::Bar) && !Hidden::default().is_calm(Place::Bar));
        assert!(!Hidden::saved(&words(&["bar-board", "files"])).is_calm(Place::Bar), "one more hidden is another set");
        assert!(Hidden::saved(&words(&[old[1], old[0], "stranger", old[2]])).is_calm(Place::Bar), "a stranger does not make it another set");
    }

    #[test]
    fn a_test_and_a_driven_window_read_an_unsaid_list_as_nothing_hidden() {
        // `cfg!(test)` is true here, and nothing sets CURSIO_CHROME in the tests.
        if std::env::var_os("CURSIO_CHROME").is_none() {
            assert!(!calm_window());
            assert!(Hidden::of(Place::Bar, None).written().is_empty() && Hidden::of(Place::Pane, None).written().is_empty());
        }
    }

    #[test]
    fn the_board_comes_back_with_its_number_while_something_waits() {
        let calm = Hidden::calm(Place::Bar);
        assert!(calm.board_back_when(false).has("bar-board"), "hidden by default while nothing waits");
        assert!(!calm.board_back_when(true).has("bar-board"), "the number is the reason to draw it");
        assert!(!Hidden::default().board_back_when(false).has("bar-board"), "nothing hides it");
        // Mended to the new fact (fix417, rule 8): nothing else is hidden beside the board by the calm set (a new task and the layout button are no buttons), so while something
        // waits the calm set has nothing hidden at all, and the set that asks for no more is the calm set itself.
        assert!(calm.board_back_when(true).written().is_empty(), "nothing else is hidden beside it");
        assert_eq!(calm.board_back_when(false).written(), ["bar-board"], "and it goes again when nothing waits");
    }

    /// fix417 (his A852: "New task is not needed there", the layout button "is not needed at all"): neither is a button of the chrome, so no table, no saved list and no
    /// menu has a line for them; the id of either in a saved list is kept in the file and does nothing, as the id of a button of a later Cursio does.
    #[test]
    fn a_new_task_and_the_layout_are_no_buttons() {
        for id in ["bar-new-task", "tabs-layout"] {
            assert!(button(id).is_none() && !can_hide(id), "{id} is no button");
            assert!(!Hidden::saved(&words(&[id])).has(id), "{id} in a file hides nothing");
            assert_eq!(Hidden::saved(&words(&[id])).written(), [id], "{id} stays in the file");
            assert!(!calm_ids(Place::Bar).iter().any(|calm| calm == id) && BAR_ORDER.iter().all(|step| !step.contains(&id)));
        }
    }

    fn bar_slots() -> Vec<Slot<'static>> {
        vec![Slot { id: "projects-chip", width: 110.0 }, Slot { id: "bar-board", width: 44.0 }, Slot { id: "files", width: 28.0 }]
    }

    #[test]
    fn a_wide_room_draws_everything_that_is_not_hidden() {
        let all = visible(1000.0, &bar_slots(), &Hidden::default(), BAR_ORDER);
        assert_eq!(all.shown, words(&["projects-chip", "bar-board", "files"]));
        assert!(all.hidden.is_empty() && all.overflow.is_empty());
        let calm = visible(1000.0, &bar_slots(), &Hidden::calm(Place::Bar), BAR_ORDER);
        assert_eq!(calm.shown, words(&["projects-chip", "files"]));
        assert_eq!(calm.hidden, words(&["bar-board"]));
        assert!(calm.undrawn("bar-board") && !calm.undrawn("files") && calm.draws("files"));
    }

    #[test]
    fn a_narrow_room_gives_up_by_the_order_and_a_step_takes_all_its_buttons() {
        let none = Hidden::default();
        let at = |room: f32| visible(room, &bar_slots(), &none, BAR_ORDER);
        // 182 is what all three need.
        assert_eq!(at(182.0).shown.len(), 3);
        let project_gone = at(181.0);
        assert_eq!((project_gone.shown.len(), project_gone.overflow.clone()), (2, words(&["projects-chip"])));
        assert_eq!(at(72.0).shown, words(&["bar-board", "files"]));
        let board_gone = at(71.0);
        assert_eq!(board_gone.shown, words(&["files"]));
        assert_eq!(board_gone.overflow, words(&["projects-chip", "bar-board"]));
        assert_eq!(at(27.0).shown, Vec::<String>::new());
        assert_eq!(at(27.0).overflow, words(&["projects-chip", "bar-board", "files"]));
    }

    #[test]
    fn a_hidden_button_gives_its_room_to_the_others() {
        let calm = Hidden::calm(Place::Bar);
        // The project's chip and the files' button need 138, where all three need 182.
        assert_eq!(visible(138.0, &bar_slots(), &calm, BAR_ORDER).shown, words(&["projects-chip", "files"]));
        let narrower = visible(137.0, &bar_slots(), &calm, BAR_ORDER);
        assert_eq!(narrower.shown, words(&["files"]));
        assert_eq!(narrower.overflow, words(&["projects-chip"]));
        assert_eq!(narrower.hidden, words(&["bar-board"]), "the one that is hidden stays told apart from the one that had no room");
    }

    #[test]
    fn a_button_that_is_in_no_step_never_goes() {
        let slots = [Slot { id: "palette", width: 24.0 }, Slot { id: "files", width: 28.0 }];
        let split = visible(0.0, &slots, &Hidden::default(), BAR_ORDER);
        assert_eq!(split.shown, words(&["palette"]));
        assert_eq!(split.overflow, words(&["files"]));
    }

    // ---- the plan (his A858, the study `research95_chrome_one_place`, end state A) ----

    /// The column that a frame has: the list in the layout is the only one that holds doors; a list that is put away or hides is away; the tabs along the top, by the setting
    /// or because a window under 480 points has no room for the list, are the strip.
    #[test]
    fn the_column_is_shown_only_where_the_list_stands_in_the_layout() {
        assert_eq!(Column::of(true, true, false), Column::Shown, "the list in the layout");
        assert_eq!(Column::of(true, false, true), Column::Away, "put away, or hiding in its drawer");
        assert_eq!(Column::of(true, false, false), Column::Strip, "the setting says vertical and a window under 480 points has no room for it");
        assert_eq!(Column::of(false, false, false), Column::Strip, "the tabs along the top");
        assert_eq!(Column::of(false, true, true), Column::Strip, "the setting says horizontal: no column, whatever else is said");
        assert_eq!(Column::of(true, true, true), Column::Shown, "a frame in which the list comes back is a frame with the column");
    }

    /// R4: while the column is shown its head holds the search and its foot the one menu and the bar has neither; everywhere else the bar holds both, as it did.
    #[test]
    fn the_search_and_the_menu_stand_in_the_column_while_it_is_shown_and_in_the_bar_everywhere_else() {
        let none = Hidden::default();
        for (column, search, more) in [
            (Column::Shown, Home::Head, Home::Foot),
            (Column::Away, Home::Bar, Home::Bar),
            (Column::Strip, Home::Bar, Home::Bar),
        ] {
            let seen = plan(Facts { column, hidden: &none, update: false, waits: false });
            assert_eq!((seen.search, seen.more), (search, more), "{column:?}");
        }
        let shown = plan(Facts { column: Column::Shown, hidden: &none, update: false, waits: false });
        assert_eq!((shown.at(Home::Head), shown.at(Home::Foot), shown.at(Home::Bar)), (vec!["side-search"], vec!["side-more"], Vec::<&str>::new()));
        let strip = plan(Facts { column: Column::Strip, hidden: &none, update: false, waits: false });
        assert_eq!((strip.at(Home::Head), strip.at(Home::Foot), strip.at(Home::Bar)), (Vec::<&str>::new(), Vec::<&str>::new(), vec!["palette", "bar-more"]));
    }

    /// R2: the mark of a newer Cursio or agent has no place while nothing is newer; else it stands in the foot while the column is shown (between the funnel and the one menu, so
    /// before `side-more` in the order the foot draws) and at the right end of the bar, before its buttons, everywhere else. It never stands in two places and keeps its name.
    #[test]
    fn the_update_mark_stands_in_the_foot_while_the_column_is_shown_and_in_the_bar_everywhere_else() {
        let none = Hidden::default();
        for column in [Column::Shown, Column::Away, Column::Strip] {
            assert_eq!(plan(Facts { column, hidden: &none, update: false, waits: false }).update, None, "{column:?}: nothing is newer, nothing is drawn");
        }
        for (column, home) in [(Column::Shown, Home::Foot), (Column::Away, Home::Bar), (Column::Strip, Home::Bar)] {
            let seen = plan(Facts { column, hidden: &none, update: true, waits: false });
            assert_eq!(seen.update, Some(home), "{column:?}");
            let homes: Vec<Home> = [Home::Head, Home::Foot, Home::Bar].into_iter().filter(|at| seen.at(*at).contains(&"update-mark")).collect();
            assert_eq!(homes, [home], "{column:?}: the mark stands at one home and no other");
        }
        let shown = plan(Facts { column: Column::Shown, hidden: &none, update: true, waits: false });
        assert_eq!(shown.at(Home::Foot), ["update-mark", "side-more"], "the foot's names, in the order they are drawn: the mark stands between the funnel and the menu's button");
        let strip = plan(Facts { column: Column::Strip, hidden: &none, update: true, waits: false });
        assert_eq!(strip.at(Home::Bar), ["update-mark", "palette", "bar-more"], "the bar's: the mark before the buttons");
        // A person who hid the search does not change where the mark stands.
        let hidden = Hidden::saved(&words(&["palette"]));
        assert_eq!(plan(Facts { column: Column::Shown, hidden: &hidden, update: true, waits: false }).update, Some(Home::Foot));
    }

    /// A button that the person hid is theirs in every window: a hidden search has no home but a line of the one menu, and the one menu cannot be hidden.
    #[test]
    fn a_search_the_person_hid_is_a_line_of_the_menu_in_every_window() {
        let hidden = Hidden::saved(&words(&["palette", "bar-more"]));
        for column in [Column::Shown, Column::Away, Column::Strip] {
            let seen = plan(Facts { column, hidden: &hidden, update: false, waits: false });
            assert_eq!(seen.search, Home::Menu, "{column:?}");
            assert_ne!(seen.more, Home::Menu, "{column:?}: the menu holds the lines and is never one");
            assert!(seen.at(Home::Head).is_empty() && !seen.at(Home::Bar).contains(&"palette"), "{column:?}: nothing draws it");
        }
    }

    /// R6: the Board's count has no place while nothing waits. While something does, it is a count by the funnel in the foot when the column is shown and the person's bar has no
    /// Board button (the calm set, which is what they have unless they chose), and the bar's own Board button everywhere else, and wherever the person kept that button.
    #[test]
    fn the_boards_count_stands_by_the_funnel_while_the_column_is_shown_and_the_bar_has_no_board_button() {
        let (kept, calm, chosen) = (Hidden::default(), Hidden::calm(Place::Bar), Hidden::saved(&words(&["bar-board"])));
        for column in [Column::Shown, Column::Away, Column::Strip] {
            for hidden in [&kept, &calm, &chosen] {
                assert_eq!(plan(Facts { column, hidden, update: false, waits: false }).board, None, "{column:?}: nothing waits, so there is no count");
            }
        }
        for (column, hidden, home) in [
            (Column::Shown, &calm, Home::Funnel),
            (Column::Shown, &chosen, Home::Funnel),
            (Column::Shown, &kept, Home::Bar),
            (Column::Away, &calm, Home::Bar),
            (Column::Away, &kept, Home::Bar),
            (Column::Strip, &calm, Home::Bar),
            (Column::Strip, &kept, Home::Bar),
        ] {
            let seen = plan(Facts { column, hidden, update: false, waits: true });
            assert_eq!(seen.board, Some(home), "{column:?}");
            let name = if home == Home::Funnel { "side-eye-badge" } else { "bar-board" };
            assert!(seen.at(home).contains(&name), "{column:?}: {name} stands at {home:?}: {:?}", seen.at(home));
        }
        let shown = plan(Facts { column: Column::Shown, hidden: &calm, update: false, waits: true });
        assert_eq!((shown.at(Home::Funnel), shown.at(Home::Bar), shown.at(Home::Foot)), (vec!["side-eye-badge"], Vec::<&str>::new(), vec!["side-more"]), "by the funnel, not in the bar");
        let strip = plan(Facts { column: Column::Strip, hidden: &calm, update: false, waits: true });
        assert_eq!(strip.at(Home::Bar), ["palette", "bar-board", "bar-more"], "in the bar, between the search and the one menu, where it always came back");
    }

    /// Every door has ONE home in every frame: what the plan names at the head, the foot, by the funnel and in the bar is each name once, and every name is a probe name that the
    /// window knows (the bar's are ids of the table, the column's are the new ones).
    #[test]
    fn every_door_has_one_home_and_each_name_is_a_probe_name() {
        for hidden in [Hidden::default(), Hidden::calm(Place::Bar), Hidden::saved(&words(&["palette"]))] {
            for column in [Column::Shown, Column::Away, Column::Strip] {
                for (update, waits) in [(false, false), (true, false), (false, true), (true, true)] {
                    let seen = plan(Facts { column, hidden: &hidden, update, waits });
                    let mut names: Vec<&str> = [Home::Head, Home::Foot, Home::Bar, Home::Funnel].into_iter().flat_map(|home| seen.at(home)).collect();
                    let count = names.len();
                    names.sort_unstable();
                    names.dedup();
                    assert_eq!(names.len(), count, "{column:?}: a name is drawn at two homes: {names:?}");
                    for name in &names {
                        // The mark of an update is no button of the table (the notice draws it) and keeps its name in the bar and in the foot.
                        assert!(
                            matches!(*name, "side-search" | "side-more" | "side-eye-badge" | "update-mark") || button(name).is_some_and(|button| button.place == Place::Bar),
                            "{name} is no probe name of ours"
                        );
                    }
                    assert_eq!(names.contains(&"update-mark"), update, "{column:?}: the mark is drawn exactly while something is newer");
                    assert_eq!(names.contains(&"side-eye-badge") || names.contains(&"bar-board"), waits, "{column:?}: the count is drawn exactly while something waits");
                }
            }
        }
    }

    /// R5 (`build297_sessions_in_the_list`, his A857, the study `research95`): the Sessions and the Projects are the list's own while the list stands in the layout. Mended to the new fact
    /// (`build311_horizontal_project_chip`, his A912a and A914c, rule 8): the Projects are the strip's chip where the tabs are along the top and the bar's own chip where the list is away.
    /// MENDED (`build_vertical_list_project_chip`, his A983a, rule 8): the Projects were the list's own rows (the headings of its projects) while the column is shown, `(Rows, Rows)`; they are
    /// the same one chip now, in the second row of the list's head, `(Rows, Chip)`: «в горизонтальной есть projects, а вертикальной нет». MENDED again to the new fact
    /// (`build_horizontal_sessions_door`, his A983c, rule 8): where the tabs are along the top the Sessions are the bar's clock again; in a window whose list is away they stood a line of the
    /// one menu, for the capsule keeps its plus and its way back. MENDED to the new fact (his A1405, rule 8): they are the list's rows there, with no line either, for the edge of the list brings
    /// them. The four windows of the order, and the frame in which a list that was put away comes back.
    #[test]
    fn the_sessions_are_the_lists_group_or_the_strips_clock_or_a_menu_line_and_the_projects_are_the_one_chip_in_the_list_and_in_the_strip_and_the_bars_chip_where_the_list_is_away() {
        let none = Hidden::default();
        for (window, column, sessions, projects) in [
            ("vertical", Column::of(true, true, false), Home::Rows, Home::Chip),
            ("horizontal", Column::of(false, false, false), Home::Bar, Home::Chip),
            ("narrow, a vertical setting under 480 points", Column::of(true, false, false), Home::Bar, Home::Chip),
            ("the list put away, or hiding in its drawer", Column::of(true, false, true), Home::Rows, Home::Bar),
            ("the frame in which the list comes back", Column::of(true, true, true), Home::Rows, Home::Chip),
        ] {
            let seen = plan(Facts { column, hidden: &none, update: false, waits: false });
            assert_eq!((seen.sessions, seen.projects), (sessions, projects), "{window}");
        }
    }

    /// The clock was drawn nowhere (`build311_horizontal_project_chip`, his A912a and A914c: the plan never gave the Sessions to the bar, whatever a person hid, and the word `sessions`
    /// in a saved list did nothing). MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is the bar's in the strip alone, a person's word `sessions`
    /// makes it a line of the one menu there, and in the list's rows and in a window whose list is away the word does nothing; it is read, kept and not rewritten by reading it.
    #[test]
    fn the_clock_is_the_bars_in_the_strip_alone_the_persons_word_makes_it_a_menu_line_there_and_the_word_stays_in_the_file() {
        let (kept, old) = (Hidden::default(), Hidden::saved(&words(&["sessions", "bar-board"])));
        // Mended to the new fact (his A1405, rule 8): a window whose list is away has the Sessions in the list's rows and no line, as a window whose list is shown has.
        for (column, drawn, hidden) in [(Column::Shown, Home::Rows, Home::Rows), (Column::Away, Home::Rows, Home::Rows), (Column::Strip, Home::Bar, Home::Menu)] {
            let seen = plan(Facts { column, hidden: &kept, update: true, waits: true });
            assert_eq!(seen.sessions, drawn, "{column:?}: nothing hidden");
            let seen = plan(Facts { column, hidden: &old, update: true, waits: true });
            assert_eq!(seen.sessions, hidden, "{column:?}: the person hid the clock");
        }
        assert!(old.has("sessions"), "the old word is still read as hidden");
        assert_eq!(old.written(), ["sessions", "bar-board"], "and is not rewritten by reading it");
        assert_eq!(old.with("bar-board", false).written(), ["sessions"], "a change of another button keeps it where it was");
    }

    /// A button that the person hid is a line of the one menu wherever the bar would draw it, and is nothing where the list holds the door: the word stays in the file and does
    /// nothing there. Hiding one of the two does not hide the other. The chip of the scope is nobody's to hide (it is the way to the scope): the old word does not move it, in the
    /// strip or in the list. MENDED (`build_vertical_list_project_chip`, his A983a, rule 8): the shown column said `(Rows, Rows)` for both words hidden, it says `(Rows, Chip)` now.
    #[test]
    fn a_door_that_moved_is_a_line_of_the_menu_where_its_button_was_hidden_and_none_where_the_list_holds_it() {
        let both = Hidden::saved(&words(&["sessions", "projects-chip"]));
        // Mended to the new fact (his A1405, rule 8): the Sessions of a window whose list is away are the list's rows, a line of no menu.
        for (column, sessions, projects) in [(Column::Shown, Home::Rows, Home::Chip), (Column::Away, Home::Rows, Home::Menu), (Column::Strip, Home::Menu, Home::Chip)] {
            let seen = plan(Facts { column, hidden: &both, update: false, waits: false });
            assert_eq!((seen.sessions, seen.projects), (sessions, projects), "{column:?}");
        }
        let chip = Hidden::saved(&words(&["projects-chip"]));
        let seen = plan(Facts { column: Column::Away, hidden: &chip, update: false, waits: false });
        assert_eq!((seen.sessions, seen.projects), (Home::Rows, Home::Menu));
        // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): a person who hid only the old chip still has the clock in the strip, and the chip is the scope's, in the strip and in the list.
        for column in [Column::Shown, Column::Strip] {
            let seen = plan(Facts { column, hidden: &chip, update: false, waits: false });
            assert_eq!(seen.projects, Home::Chip, "{column:?}: the old word of the chip does not move the chip");
        }
        let seen = plan(Facts { column: Column::Strip, hidden: &chip, update: false, waits: false });
        assert_eq!(seen.sessions, Home::Bar, "a person who hid only the old chip still has the clock in the strip");
    }

    /// The Sessions and the Projects change nothing of the other doors: the search, the menu, the mark of an update and the Board's count stand where they stood in every column.
    #[test]
    fn the_new_homes_leave_the_other_doors_where_they_were() {
        let none = Hidden::default();
        for (column, search, more) in [(Column::Shown, Home::Head, Home::Foot), (Column::Away, Home::Bar, Home::Bar), (Column::Strip, Home::Bar, Home::Bar)] {
            let seen = plan(Facts { column, hidden: &none, update: true, waits: true });
            assert_eq!((seen.search, seen.more), (search, more), "{column:?}");
            assert!(seen.update.is_some() && seen.board.is_some(), "{column:?}");
        }
    }

    /// R10 says again what R5 decided: the doors that the vertical layout's list of Customize View leaves out are exactly the ones the plan gives to the list's own place (the past rows
    /// for the Sessions, the chip of the head's second row for the Projects), and nothing else leaves it (the pane's head is the same in both layouts).
    /// MENDED (`build_vertical_list_project_chip`, his A983a, rule 8): both homes were `Rows`; the Projects' is the `Chip` now, which is no button to hide all the same.
    #[test]
    fn the_doors_with_no_row_in_the_vertical_list_are_the_ones_the_plan_gives_to_the_lists_own_place() {
        let none = Hidden::default();
        let shown = plan(Facts { column: Column::Shown, hidden: &none, update: false, waits: false });
        let homes = [("sessions", shown.sessions, Home::Rows), ("projects-chip", shown.projects, Home::Chip)];
        for (id, home, expected) in homes {
            assert_eq!(home, expected, "{id}");
            assert!(MOVED_INTO_THE_LIST.contains(&id), "{id} is named as moved");
        }
        assert_eq!(MOVED_INTO_THE_LIST.len(), homes.len(), "the list of what moved names the doors the plan names, and no other");
        // The strip gave up one door (`build311_horizontal_project_chip`): the old chip is the scope chip, so it is no row to turn on or off. MENDED to the new fact
        // (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is the strip's door again, so it is a row there, and the strip leaves out the chip alone.
        let strip = plan(Facts { column: Column::Strip, hidden: &none, update: false, waits: false });
        assert_eq!((strip.sessions, strip.projects), (Home::Bar, Home::Chip));
        assert_eq!(LEFT_OUT_OF_THE_STRIP, ["projects-chip"], "the strip gave up the chip and not the clock");
        assert!(LEFT_OUT_OF_THE_STRIP.iter().all(|id| MOVED_INTO_THE_LIST.contains(id)), "what the strip leaves out is a door that the list holds as well");
        let rows = |vertical| offered(Place::Bar, vertical).map(|button| button.id).collect::<Vec<_>>();
        // MENDED to the new fact (b3344, rule 8): the strip has the eye that opens the card of what the agents do, so its list has a row for it between the search and the Board; the list of
        // tabs has that activity itself (its funnel) and no eye.
        assert_eq!(rows(false), ["sessions", "new-tab", "palette", "bar-activity", "bar-board", "files"], "the strip offers what it draws: the clock and the eye, and not the scope's chip, which is no button to hide");
        assert_eq!(rows(true), ["new-tab", "palette", "bar-board", "files"], "the list offers those it has, and the eye of the strip is none of them");
        assert!(MOVED_INTO_THE_LIST.iter().all(|id| button(id).is_some_and(|button| button.hideable && button.place == Place::Bar)), "each is a bar button a person could hide");
        assert_eq!(offered(Place::Pane, true).count(), offered(Place::Pane, false).count(), "the head of a pane has all its rows in both");
        assert_eq!(offered(Place::Pane, false).count(), buttons(Place::Pane).filter(|button| button.hideable).count());
    }

    /// b3344: the eye of the strip is a bar button that a person may hide and the calm set leaves alone, it gives way after the project's chip and before the Board, and only the tabs
    /// along the top have a row for it.
    #[test]
    fn the_eye_of_the_strip_is_a_bar_button_that_only_the_strip_offers() {
        let eye = button("bar-activity").expect("the table has the eye");
        assert!(eye.hideable && !eye.calm_hidden && eye.place == Place::Bar && eye.key.is_empty());
        assert!(can_hide("bar-activity"));
        assert!(ONLY_IN_THE_STRIP.contains(&"bar-activity"));
        assert!(offered(Place::Bar, false).any(|button| button.id == "bar-activity"), "the strip has a row for it");
        assert!(offered(Place::Bar, true).all(|button| button.id != "bar-activity"), "the list holds the activity itself and has no row for an eye");
        let step = |id: &str| BAR_ORDER.iter().position(|step| step.contains(&id));
        assert!(step("projects-chip") < step("bar-activity") && step("bar-activity") < step("bar-board"), "after the chip and before the Board");
    }
}

#[cfg(test)]
#[path = "chrome_buttons_tools_tests.rs"]
mod tools_tests;
