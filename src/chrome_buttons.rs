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
    /// What a menu line and a list of Customize View call it.
    pub words: &'static str,
    pub place: Place,
    /// Whether a person may hide it. The rest are always drawn: the one `...` menu holds what is hidden, and the head's close button and
    /// the head's own pieces are what makes a pane a pane.
    pub hideable: bool,
    /// Whether the calm set hides it.
    pub calm_hidden: bool,
    /// The keymap row whose key does the same, for the line of a menu (`keymap::live::shown`); empty when it has none.
    pub key: &'static str,
}

const fn bar(id: &'static str, words: &'static str, key: &'static str, calm_hidden: bool) -> Button {
    Button { id, words, place: Place::Bar, hideable: true, calm_hidden, key }
}

const fn pane(id: &'static str, words: &'static str, key: &'static str, calm_hidden: bool) -> Button {
    Button { id, words, place: Place::Pane, hideable: true, calm_hidden, key }
}

const fn fixed(id: &'static str, words: &'static str, place: Place) -> Button {
    Button { id, words, place, hideable: false, calm_hidden: false, key: "" }
}

/// Every button the model knows, in the order a list shows them (the bar's from the left, then the head's).
///
/// `tabs-all` (the list of all tabs), `tabs-list`, the update mark, the plugins' chips and the head's state chips are not here: they are
/// facts that show only while they are true, and a person never chose them. The head's switch between a Thread and the agent's screen is
/// ONE id here, `pane-switch`, for both directions (`build133` t5): what is drawn is called `pane-chat` or `pane-term` by where it goes, and those
/// stay the probe names a script clicks, but they are no ids of this table. It is drawn only on a pane whose agent has both forms, so a line of the
/// list that hides it says nothing of a pane that has none.
pub const BUTTONS: &[Button] = &[
    bar("sessions", "Sessions", "focus-sessions", false),
    // The layout button of the list at the side is hidden by the calm set (build149, his A570: "I do not see what this icon is for, Rex has none of it"). Its other
    // doors stay: Customize View, a line of the one `...` menu, the palette's command and the View menu, and Settings.
    bar("tabs-layout", "Tab layout", "", true),
    // The filter of the list, `Only what the agents do`, is the first button of the LIST's foot with the table's id `side-eye` (its probe name; a funnel since design36, his
    // A735: move the filter button into the sidebar, up or down, as Rex has it, and his A762 picture: Rex's filter stands at the left of the foot of its list, its new-tab
    // buttons at the right). It is no choice: it is drawn whenever the list is, so the calm set does not hide it, Customize View has no line for it and a word of it in a
    // saved list does nothing. A list that is put away, and the drawer of a list that hides itself, have no foot on the screen: the one `...` menu has a line for it there.
    fixed("side-eye", "Activity", Place::Bar),
    bar("new-tab", "New tab", "new-tab", false),
    bar("projects-chip", "Projects", "go-to-project", false),
    bar("palette", "Search", "command-palette", false),
    bar("bar-new-task", "New task", "", true),
    bar("bar-board", "Board", "", true),
    bar("files", "Files and changes", "toggle-files", false),
    fixed("bar-more", "More", Place::Bar),
    pane("chat-find-open", "Find", "find", false),
    pane("pane-zoom", "Zoom", "zoom-pane", true),
    pane("pane-split-right", "Split right", "split-right", true),
    pane("pane-split-down", "Split down", "split-down", true),
    pane("pane-float", "Picture in picture", "pop-out-pane", true),
    pane("pane-switch", "Switch Thread and Terminal", "switch-form", true),
    fixed("pane-move", "More", Place::Pane),
    fixed("pane-close", "Close pane", Place::Pane),
];

/// What the probe name of a plugin's button in a head begins with (`ButtonView::pane_probe`): its id is `pane-plugin-PLUGIN-ACTION`, and
/// a person may hide it like the head's own, though the plugin may not be running now.
pub const PLUGIN_BUTTON: &str = "pane-plugin-";

/// The button with this id, when the model knows it.
pub fn button(id: &str) -> Option<&'static Button> {
    BUTTONS.iter().find(|button| button.id == id)
}

/// The buttons of one place, in the order of `BUTTONS`.
pub fn buttons(place: Place) -> impl Iterator<Item = &'static Button> {
    BUTTONS.iter().filter(move |button| button.place == place)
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
    let driven = cfg!(test) || std::env::var_os("CURSIO_SCRIPT").is_some();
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

    /// Whether the person hid the button with this id. A button that cannot be hidden is never hidden, whatever the file says.
    pub fn has(&self, id: &str) -> bool {
        can_hide(id) && self.ids.iter().any(|saved| saved == id)
    }

    /// The same set with this button hidden or shown. The ids that are none of ours stay where they were, and a button hidden now goes
    /// at the end.
    pub fn with(&self, id: &str, hide: bool) -> Hidden {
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
    #[cfg(test)]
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

/// The order in which the bar's right side gives way when it is too narrow, the first step first: the project's chip, then a new task and
/// the board together (they went together before the person could hide them), then the files' button. The search, the one menu, the new
/// tab, the Sessions button and the layout button never go: what they take is counted before the right side is judged.
pub const BAR_ORDER: &[&[&str]] = &[&["projects-chip"], &["bar-new-task", "bar-board"], &["files"]];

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
        // Mended to the new fact (build149, rule 8; his A570: "I do not see what these icons are for, Rex has none of it"): the calm set hides the layout
        // button as well as a new task and the board, in the order of the table. They are no loss: Customize View, the one `...` menu, the palette and the View menu
        // keep their doors. Mended again to the new fact (design36, rule 8; his A735 and A762, the filter button into the sidebar, at the foot): the eye of the list left
        // the set, it is the funnel of the list's foot now and is drawn whenever the list is, so the set is three ids.
        assert_eq!(
            calm_ids(Place::Bar),
            words(&["tabs-layout", "bar-new-task", "bar-board"]),
            "the bar hides the layout button, a new task and the board, and not the filter of the list"
        );
        assert_eq!(
            calm_ids(Place::Pane),
            words(&["pane-zoom", "pane-split-right", "pane-split-down", "pane-float", "pane-switch"]),
            "the head hides what arranges panes and the switch between a Thread and a Terminal (the owner's pictures 02 and 03: a lone `>_`): its find, menu and close stay"
        );
        // `tabs-layout` is no longer one that stays (build149): it is in the calm set above. The Sessions button is never hidden by it, and the buttons that
        // put the list away and bring it back (`side-hide`, `side-show`) are no ids of this table at all, so no set can hide them.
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
        let old_calm = Hidden::saved(&words(&["tabs-layout", "side-eye", "bar-new-task", "bar-board"]));
        assert!(!can_hide("side-eye") && !old_calm.has("side-eye"), "the funnel is never hidden, whatever the file says");
        assert!(old_calm.has("tabs-layout") && old_calm.has("bar-new-task") && old_calm.has("bar-board"), "the rest of that list still hides what it did");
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
        // Mended to the new fact (build149, rule 8): the calm bar set was four ids (the layout button and the eye of the list joined the new task and the board),
        // so the lists that said "in any order" and "a stranger" name all four. Mended again (design36, rule 8): the eye is the always-drawn funnel now, so it is three.
        assert!(calm_bar.has("bar-new-task") && calm_bar.has("bar-board") && calm_bar.has("tabs-layout") && !calm_bar.has("side-eye") && !calm_bar.has("files"));
        let three = ["bar-board", "bar-new-task", "tabs-layout"];
        assert!(calm_bar.is_calm(Place::Bar) && Hidden::saved(&words(&three)).is_calm(Place::Bar), "in any order");
        assert!(!Hidden::saved(&words(&["bar-board"])).is_calm(Place::Bar) && !Hidden::default().is_calm(Place::Bar));
        assert!(!Hidden::saved(&words(&["bar-board", "bar-new-task"])).is_calm(Place::Bar), "the two that were the whole set once are not it now");
        assert!(Hidden::saved(&words(&[three[0], three[1], "stranger", three[2]])).is_calm(Place::Bar), "a stranger does not make it another set");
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
        assert!(calm.board_back_when(true).has("bar-new-task"), "a new task does not come back with it");
        assert!(!Hidden::default().board_back_when(false).has("bar-board"), "nothing hides it");
        // Mended to the new fact (build149, rule 8): what stays hidden beside the new task is the layout button as well (and the eye until design36 made it the
        // funnel that is always drawn).
        assert_eq!(
            calm.board_back_when(true).board_back_when(false).written(),
            ["tabs-layout", "bar-new-task"],
            "and it goes again when nothing waits"
        );
    }

    fn bar_slots() -> Vec<Slot<'static>> {
        vec![
            Slot { id: "projects-chip", width: 110.0 },
            Slot { id: "bar-new-task", width: 28.0 },
            Slot { id: "bar-board", width: 44.0 },
            Slot { id: "files", width: 28.0 },
        ]
    }

    #[test]
    fn a_wide_room_draws_everything_that_is_not_hidden() {
        let all = visible(1000.0, &bar_slots(), &Hidden::default(), BAR_ORDER);
        assert_eq!(all.shown, words(&["projects-chip", "bar-new-task", "bar-board", "files"]));
        assert!(all.hidden.is_empty() && all.overflow.is_empty());
        let calm = visible(1000.0, &bar_slots(), &Hidden::calm(Place::Bar), BAR_ORDER);
        assert_eq!(calm.shown, words(&["projects-chip", "files"]));
        assert_eq!(calm.hidden, words(&["bar-new-task", "bar-board"]));
        assert!(calm.undrawn("bar-board") && !calm.undrawn("files") && calm.draws("files"));
    }

    #[test]
    fn a_narrow_room_gives_up_by_the_order_and_a_step_takes_all_its_buttons() {
        let none = Hidden::default();
        let at = |room: f32| visible(room, &bar_slots(), &none, BAR_ORDER);
        // 210 is what all four need.
        assert_eq!(at(210.0).shown.len(), 4);
        let project_gone = at(209.0);
        assert_eq!((project_gone.shown.len(), project_gone.overflow.clone()), (3, words(&["projects-chip"])));
        assert_eq!(at(100.0).shown, words(&["bar-new-task", "bar-board", "files"]));
        let tasks_gone = at(99.0);
        assert_eq!(tasks_gone.shown, words(&["files"]), "the new task and the board go together");
        assert_eq!(tasks_gone.overflow, words(&["projects-chip", "bar-new-task", "bar-board"]));
        assert_eq!(at(27.0).shown, Vec::<String>::new());
        assert_eq!(at(27.0).overflow, words(&["projects-chip", "bar-new-task", "bar-board", "files"]));
    }

    #[test]
    fn a_hidden_button_gives_its_room_to_the_others() {
        let calm = Hidden::calm(Place::Bar);
        // The project's chip and the files' button need 138, where all four needed 210.
        assert_eq!(visible(138.0, &bar_slots(), &calm, BAR_ORDER).shown, words(&["projects-chip", "files"]));
        let narrower = visible(137.0, &bar_slots(), &calm, BAR_ORDER);
        assert_eq!(narrower.shown, words(&["files"]));
        assert_eq!(narrower.overflow, words(&["projects-chip"]));
        assert_eq!(narrower.hidden, words(&["bar-new-task", "bar-board"]), "the two that are hidden stay told apart from the one that had no room");
    }

    #[test]
    fn a_button_that_is_in_no_step_never_goes() {
        let slots = [Slot { id: "palette", width: 24.0 }, Slot { id: "files", width: 28.0 }];
        let split = visible(0.0, &slots, &Hidden::default(), BAR_ORDER);
        assert_eq!(split.shown, words(&["palette"]));
        assert_eq!(split.overflow, words(&["files"]));
    }
}
