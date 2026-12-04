//! The lines of the settings that go through `os_words::system_words`, as a Mac says them and as Windows does: the words of `os_words` are tested against them, and the
//! pages that say them are read for the call (`os_words_pages_tests`).

/// The lines that go through `system_words`, as a Mac says them and as Windows does.
pub(crate) const SETTINGS_LINES: [(&str, &str); 19] = [
    ("Option as Meta", "Alt as Meta"),
    ("Option-click moves the cursor", "Alt-click moves the cursor"),
    ("tmux and vim over ssh copy to this Mac, only while you are in their pane", "tmux and vim over ssh copy to this computer, only while you are in their pane"),
    (
        "Opens the quick entry bar, or the menu. A right click always opens the menu, and Option shows or hides the window",
        "Opens the quick entry bar, or the menu. A right click always opens the menu",
    ),
    ("The number on the Dock icon, for the states ticked under Badge", "The number on the icon of the app, for the states ticked under Badge"),
    // The row of General that keeps the computer awake while an agent works does it on a PC too (`prevent_idle_sleep`), and says PC where it said Mac.
    ("Keep the Mac awake", "Keep this PC awake"),
    (
        "Stops the Mac’s idle sleep while any agent is working. Closing the lid still sleeps it.",
        "Stops the PC’s idle sleep while any agent is working. Closing the lid may still sleep it.",
    ),
    // Mended to the NEW fact (build300, item 1): the row of the menu bar icon is the tray icon on a PC, so it is titled and told for the tray (the line was "A click on it shows or
    // hides the window" while the row said that it was not here), and its search words name the notification area.
    ("Menu bar icon", "Tray icon"),
    ("⌥-click shows or hides the window", "Closing the window keeps Cursio running. Click the icon to bring it back, right-click for its menu"),
    ("tray status bar menu list", "tray notification area taskbar icon overflow close window keeps running background"),
    // The first screen says that no agent was found on the computer it is on: a PC is no Mac.
    ("No agent found on this Mac", "No agent found on this PC"),
    // The computer that the window is on has no name from its owner: a PC is no Mac, in a list and in a sentence (`this_computer`).
    ("This Mac", "This PC"),
    ("this Mac", "this PC"),
    // The block of the Computers page that names it.
    ("Name this Mac", "Name this PC"),
    ("Empty: it is called This Mac.", "Empty: it is called This PC."),
    ("Multiplies wheel and trackpad; Option on a wheel is five times faster", "Multiplies wheel and trackpad; Alt on a wheel is five times faster"),
    // The words of the computer in a sentence that has more in it (the Needs line of the catalogue), and the line of the Rail page for the agents that run outside Cursio.
    ("your Mac", "your PC"),
    (
        "Chats of Cursor, sessions in iTerm or over ssh: they tell Cursio about themselves through hooks",
        "Chats of Cursor, sessions in another terminal or over ssh: they tell Cursio about themselves through hooks",
    ),
    ("Other programs on this Mac cannot read what you type in Cursio", "Other programs on this PC cannot read what you type in Cursio"),
    // MENDED to the new fact (his A980b): `Option` (the choice of the sidebar swipe) and the two sentences that said the Dock (the row `Auto-hide the tab list`, fix434) left this table with the two rows; the test
    // below asks that every line here is said by a page, so a line that no page says would fail it. The row `Tab list` that replaced them says nothing of a Mac.
];
