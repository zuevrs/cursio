//! The Mac's menu bar is a door to commands that a window with no menu bar has no other door to, and Windows has none: a command that only the menu holds could
//! not be reached there at all (`build177_win_keys_fonts_and_look`, t4). So every line of the menu has a row in the palette, or is named below with why it has
//! none. The test reads the menu that the window installs (`set_menus`) and the commands of the palette, and fails with the lines that only the menu holds.
use super::*;
use crate::palette::Command;
use gpui_kit::{Action, OwnedMenuItem, TestAppContext};
use std::collections::BTreeSet;

/// The lines of the menu whose row in the palette is not named as the action is: the action's name, and the command. The commands are typed, so that a command that is
/// renamed or taken out stops this list from compiling. A line whose action and command have one name is not here.
const NAMED_OTHERWISE: &[(&str, Command)] = &[
    ("QuitAndEndSessions", Command::QuitAndEnd),
    ("NewThread", Command::NewChat),
    ("OpenFind", Command::Find),
    ("OpenHistory", Command::History),
    // The palette's row shows the panel and gives it the keyboard; the menu's line also puts it away.
    ("ToggleSessions", Command::Sessions),
    ("ToggleFiles", Command::Files),
    // The palette says the tab list's two states as two rows: the menu's line is the one that fits.
    ("ToggleTabList", Command::HideTabList),
    ("OpenProjects", Command::Projects),
    ("OpenTabs", Command::GoToTab),
    ("OpenSessions", Command::GoToSession),
    ("OpenNotices", Command::Notices),
    ("IncreaseFontSize", Command::Bigger),
    ("DecreaseFontSize", Command::Smaller),
    ("ResetFontSize", Command::ActualSize),
    ("IncreaseUiScale", Command::ZoomInterfaceIn),
    ("DecreaseUiScale", Command::ZoomInterfaceOut),
    ("ResetUiScale", Command::ZoomInterfaceReset),
    ("Zoom", Command::ZoomWindow),
    ("FocusNextArea", Command::NextArea),
    ("FocusPreviousArea", Command::PreviousArea),
    ("FocusNextPane", Command::NextPane),
    ("FocusPreviousPane", Command::PreviousPane),
    ("NextMachine", Command::NextComputer),
    ("PreviousMachine", Command::PreviousComputer),
];

/// What the menu's edit lines are: they edit the text field that has the keyboard, and the system sends them there.
const A_FIELD_EDIT: &str = "an edit of the text field that has the keyboard, which the system sends it to: a row of the palette runs with the palette's own field in front, \
                            so it would edit the wrong text, and the keys of the field are its door";

/// The lines of the menu that have no row in the palette, and why none is wanted.
const LEFT_OUT: &[(&str, &str)] = &[
    ("Hide", "hides the whole app and brings it back by its Dock icon: a Mac thing that Windows has no word for (its taskbar minimizes a window, which Minimize does)"),
    ("HideOthers", "hides every other app: a Mac thing, and what Windows has of it (Win+D) is the system's to run and not Cursio's"),
    ("ShowAll", "brings back the apps that Hide Others put away, so it goes with Hide Others"),
    ("Undo", A_FIELD_EDIT),
    // The menu's Redo is not listed: the palette's `Command::Redo` (an archive put away again) has that name, so the name finds a row.
    ("Cut", A_FIELD_EDIT),
    ("Copy", A_FIELD_EDIT),
    ("Paste", A_FIELD_EDIT),
    ("SelectAll", A_FIELD_EDIT),
    ("TogglePalette", "is the palette itself: a row that opens the list would have to be in the list"),
];

fn action_name(action: &dyn Action) -> String {
    action.name().rsplit("::").next().unwrap_or_default().to_string()
}

fn has_a_row(name: &str) -> bool {
    Command::ALL.iter().any(|command| format!("{command:?}") == name) || NAMED_OTHERWISE.iter().any(|(named, _)| *named == name)
}

#[gpui_kit::test]
fn every_command_that_only_the_menu_holds_has_a_row_in_the_palette_or_is_named_here_with_why_not(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        set_menus(cx);
    });
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let (mut only_the_menu, mut lines) = (Vec::new(), BTreeSet::new());
    for menu in &menus {
        for item in &menu.items {
            let OwnedMenuItem::Action { name, action, .. } = item else { continue };
            let said = action_name(action.as_ref());
            // A line that asks for a command of the palette by its name (`RunCommand`, b5152: Close Other Panes) is that command's own door, whatever the command is called.
            if said == "RunCommand" && Command::ALL.iter().any(|command| RunCommand(*command).partial_eq(action.as_ref())) {
                lines.insert(said);
                continue;
            }
            if !has_a_row(&said) && !LEFT_OUT.iter().any(|(left, _)| *left == said) {
                only_the_menu.push(format!("{} > {name} ({said})", menu.name));
            }
            lines.insert(said);
        }
    }
    assert!(
        only_the_menu.is_empty(),
        "a window with no menu bar has no door to these lines: give each a row in the palette (`palette::Command`) or name it in LEFT_OUT with why it has none: {only_the_menu:#?}"
    );
    for (named, command) in NAMED_OTHERWISE {
        assert!(lines.contains(*named), "`{named}` is not a line of the menu now: take it out of NAMED_OTHERWISE");
        assert!(Command::ALL.contains(command), "{command:?} is not in the list of commands");
    }
    for (left, why) in LEFT_OUT {
        assert!(lines.contains(*left), "`{left}` is not a line of the menu now: take it out of LEFT_OUT");
        assert!(!has_a_row(left), "`{left}` has a row now: take it out of LEFT_OUT");
        assert!(why.len() > 30, "`{left}` says in words why it has no row");
    }
}
