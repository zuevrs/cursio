//! The tables, the reader of the program's files and the tests of `win_rules`. What it is for, what a table says and how a file is read
//! is told in the header of the module itself, `src/win_rules.rs`.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::Path;

/// A file, how many places of a kind it has, and in a few words what they do.
type Row = (&'static str, usize, &'static str);

/// One kind of place, and where the program has it today.
struct Table {
    /// What a place is, in the words of a failure.
    what: &'static str,
    /// Why it is wrong on Windows, and what to do instead.
    why: &'static str,
    /// How many places of this kind a line of code has: the line, and the same line with comments, strings and characters blanked.
    places: fn(&str, &str) -> usize,
    /// Sorted by file, each file once.
    rows: &'static [Row],
}

const HOME: Table = Table {
    what: "a read of the HOME variable",
    why: "Windows has USERPROFILE and no HOME (Git Bash sets one); take the folder from the one function of the Windows work that asks for it",
    places: |line, code| count(line, code, "var(\"HOME\")", false) + count(line, code, "var_os(\"HOME\")", false),
    rows: &[
        ("src/theme/custom/delete.rs", 1, "`real_bin` finds `~/.Trash` of a Mac and returns nothing, before it reads HOME, on any other system"),
    ],
};

const COMMAND: Table = Table {
    what: "a child program started with Command::new(",
    why: "from a program with no console every child opens a console window unless it is started with CREATE_NO_WINDOW, and a script is npx.cmd, not npx; start it with `os_exec::command`, which does that",
    places: |line, code| count(line, code, "Command::new(", true),
    rows: &[
        ("core/src/acp/cli.rs", 1, "`run_login_within` runs the sign-in line of an agent with the console of the person, which a window flag would cut it off from"),
        ("core/src/config.rs", 1, "`open_with` runs the opener of the system with the path as its one argument: `/usr/bin/open` of a Mac, `xdg-open` of a Linux and Notepad (`os_exec::text_editor`) of Windows, a program with a window of its own and no console to hide"),
        ("src/files.rs", 1, "`start` runs `/usr/bin/open` of a Mac to open a file or show it in the Finder; a Windows starts Explorer by `os_exec::command`, which is not this call"),
        ("src/harness.rs", 1, "the scripted app of a build that is not an offscreen one runs `/usr/sbin/screencapture` of a Mac for the picture of a window of the rail, only where `CURSIO_SCRIPT` is set (`shot` and `shotr` ask it on a Mac alone)"),
        ("core/src/import/plist.rs", 1, "`plutil_xml` runs `/usr/bin/plutil` of a Mac to turn a property list into text"),
        ("core/src/os_exec.rs", 1, "`command` is the one place that starts a helper, and it starts it with no console window"),
        ("src/region.rs", 1, "`take` runs `/usr/sbin/screencapture` of a Mac to take a picture of the screen"),
        ("core/src/remote.rs", 1, "`exec_with` runs ssh, and with `inherit` it shares the console of the person who ran it, so it asks for no window only without"),
        // MENDED to the new fact (`fix351`): the start goes through `os_process::spawn_detached`, which also keeps the standard handles of the program that ran the command from the server.
        // MENDED to the new fact (`b2447`): the start goes through `os_token::start_detached`, which is `os_process::spawn_detached` for a program that is not elevated and a start with a reduced token for one that is.
        ("core/src/server.rs", 1, "`start_daemon` starts this program as the standalone server through `os_token::start_detached` (`os_process::spawn_detached`, or a start with a reduced token where this program is elevated), with flags of its own (`DETACHED_PROCESS`), which a window flag would replace, and with none of the standard handles of the program that ran it"),
    ],
};

const TMP: Table = Table {
    what: "a literal /tmp folder",
    why: "Windows has no /tmp; ask std::env::temp_dir()",
    places: |line, code| count(line, code, "\"/tmp\"", false) + count(line, code, "\"/tmp/", false),
    rows: &[
        ("core/src/ssh_ask.rs", 1, "`system_places` offers `/tmp` after the temporary folder of the account for a Unix, whose folder may leave no room for the name of a socket; a Windows (`cfg!(windows)`) takes the temporary folder alone"),
        ("core/src/term_images/files.rs", 1, "`remove_if_made_for_the_terminal` takes a file away only under a temporary folder, and `/tmp` is one of them"),
        ("core/src/typeahead/rank.rs", 1, "`same_folder` knows the `/private` that a Mac puts before `/tmp`, `/var` and `/etc`"),
    ],
};

const SLASH_JOIN: Table = Table {
    what: "a name with a / in it given to join(",
    why: "a place joined as `a/b` has two kinds of separator on Windows (`C:\\Users\\me\\.config/opencode`); add the names one at a time (`.join(\"a\").join(\"b\")`) or through `os_paths::below`, and for a place that is written with `/` on every system (a URL, what git prints, a computer far away) keep the text out of join(",
    places: slash_joins,
    rows: &[],
};

const SLASH_LAST: Table = Table {
    what: "the last name of a path cut at a / alone",
    why: "a path on Windows has `\\` between its names; take the last name with `os_paths::last_part` or `os_paths::name_of`, and for text that has `/` on every system (a URL, what git prints, a computer far away) keep the cut and say so in the row",
    places: |line, code| count(line, code, ".rsplit('/')", false),
    rows: &[
        ("core/src/acp/plan.rs", 1, "`facts_words` takes the model out of `provider/model`, which is not a place"),
        ("core/src/acp/strict/walk.rs", 1, "`variant_name` reads a JSON schema reference (`#/definitions/Name`), which is not a place"),
        ("core/src/chat_offer.rs", 2, "`title` shows a path below the project, which the file list gives as git does, with `/`"),
        ("src/chat_ui/pictures.rs", 1, "`address_tail` takes the last name of an address on the web (`https://example.com/docs/arch.png`), which has `/` on every system"),
        ("core/src/checkpoint.rs", 2, "`next_number` and `next_after` read the last part of a git ref name, which git prints with `/` on every system"),
        ("core/src/complete.rs", 1, "`complete_in_process_with` asks the completions of zsh and fish, and those are not on Windows"),
        // Mended to the NEW fact: the row of `src/farwatch.rs` is gone, the file no longer cuts a path at a `/` alone, and a row above the count would let a new place in unseen.
        ("core/src/pricing.rs", 1, "`base_id` takes the model out of `provider/model`, which is not a place"),
        ("core/src/project.rs", 1, "`search` reads the name of a path that git printed, with `/`"),
        ("src/quicklook/fetch.rs", 1, "`saved_name` takes the last part of the path of an address on the web (`https://example.com/docs/arch.png`), which has `/` on every system"),
        // MENDED to the new fact (`b3028`): `base_name` cuts a path at a `/` and at a `\` (pinned with the paths of Windows and of a Unix by `computers/base_name_tests.rs`), so one place is left: `files_block`
        // shortens the offers of `transfer::offered`, which are made with `/` as the other computer says its paths.
        ("src/settings_ui/computers.rs", 1, "`files_block` shows the last name of an offer, which is a path of another computer"),
        ("core/src/transfer.rs", 1, "`base_of` takes the last name of a path of another computer"),
        ("src/view.rs", 1, "`offer_view` shows the last part of what zsh or fish offered for the word, with the `/` they write"),
        ("src/workspace/card/changes_filter.rs", 1, "`is_test_path` reads the folders and the name of a path that git printed for a changed file, with `/` on every system"),
        ("core/src/worktree/ignored.rs", 1, "`kind_of` reads the folders and the name of a path that git printed for an ignored file, with `/` on every system"),
    ],
};

const SHELL_VAR: Table = Table {
    what: "a read of the SHELL variable",
    why: "Windows has no SHELL (Git Bash sets one) and no login shell to ask; a login shell is asked for by the name `os_paths::login_shell_path` gives (none on Windows), and the shell of a pane is the one `pty::user_shell` chooses",
    places: |line, code| count(line, code, "var(\"SHELL\")", false) + count(line, code, "var_os(\"SHELL\")", false),
    rows: &[
        ("core/src/completions.rs", 2, "`of_environment` names the shell that the person is in (Git Bash sets one) for the script to install, and `command` says what `$SHELL` was when it names none"),
        ("core/src/pty.rs", 1, "`user_shell` of Windows takes the shell that a person set in `SHELL` (Git Bash and MSYS do) before it looks for PowerShell"),
    ],
};

const PATH_JOIN: Table = Table {
    what: "a list joined with a colon",
    why: "a PATH is joined with the letter of the system (`os_exec::path_separator`, a semicolon on Windows, where a colon is the end of a drive), or by `std::env::join_paths`",
    places: |line, code| count(line, code, ".join(\":\")", false),
    rows: &[("src/keys.rs", 1, "`code_points` writes the numbers of the letters of a key with a colon between them, which is not a PATH")],
};

const RENAME: Table = Table {
    what: "a file or a folder put in its place with std::fs::rename(",
    why: "Windows refuses a rename for a moment while another program holds the file or the folder (a virus scanner, a search index, a second writer); ask `os_fs::rename_over`, which tries again for a second and says in words why it gave up",
    places: |line, code| count(line, code, "fs::rename(", true),
    rows: &[
        ("core/src/atomic_file.rs", 1, "`keep_aside` moves a file that cannot be read to `NAME.bad` and copies it where the rename is refused, so a wait would only put the copy off"),
        ("src/harness/serve.rs", 1, "`write_done` marks a chunk of the scripted app as done, which only a Mac that runs `CURSIO_SCRIPT` reads"),
        ("core/src/os_fs.rs", 1, "`windows_rename::over` is the one rename of a Windows, and the one that tries again"),
        ("src/theme/custom/delete.rs", 1, "`run` moves a theme file into the Trash of a Mac, which no other system has"),
    ],
};

const MAC_KEYS: Table = Table {
    what: "a string with a Mac's key glyphs in it (\u{2318} \u{2325} \u{21e7} \u{2303}) that a person wrote by hand",
    why: "a Windows window has no such keys, and says Ctrl+Shift+T where a Mac says \u{21e7}\u{2318}T; ask the key map for the keys of the command (`keymap::live::keys_or`, or `tip_keys` for a tooltip, or `chord_or` for a key that is no command of the table, or `mac_only` for a key that only a Mac's window reads, or `tab_keys` and `secondary_name` for the tab's number and the key that is held), which says the Mac's words as they were on a Mac and what the window binds on a PC, and for a place that is a Mac's alone say so in the row",
    places: mac_key_glyphs,
    rows: &[
        ("core/src/hotkey.rs", 2, "`Hotkey::describe` draws a key with the Mac's glyphs and `spec_named` refuses one with no modifier in the Mac's words, for a window that is a Mac's; a PC's window says both its own way through the same two functions (`describe_as_a_pc`: `Ctrl+Alt+C`, and `Hold Ctrl with the key`), and the keys themselves are registered on a PC by `hotkey/win32.rs` (`build300_win_long_tail_window_place`)"),
        ("src/os_words.rs", 1, "`system_words_as` is the one function that knows the line of the Menu bar icon row that says the Mac's Option, and the form of it on Windows"),
        ("src/settings_ui/terminal_page.rs", 1, "`menu_bar_about` says the Mac's Option once, for the Menu bar icon row and for the entry of its search, and asks `os_words::system_words` for the form of it on Windows"),
        ("core/src/vendors/omp.rs", 1, "`DRAFT_FRAME` holds the hint that omp draws in an empty box (the glyphs of its shift and tab keys, then `to change thinking effort`) as a string to match against omp's own screen: the glyphs are what omp draws on every system, and no window of Cursio shows them"),
    ],
};

const FILE_MANAGER_WORDS: Table = Table {
    what: "a string that says Finder, Reveal or Trash (the words of a Mac's file manager and bin) to a person",
    why: "a Windows window shows a file in Explorer and keeps what is thrown away in the Recycle Bin; give the line to `os_words::file_words`, which says the system's own words, and for a string that is no words for a person (a path, a name) say so in the row",
    places: mac_file_words,
    rows: &[
        // Lowered to the new fact: the line of a session's file says `Show the file in Finder` as the others do, so it has no `Reveal` any more.
        ("src/os_words.rs", 3, "`file_words_as` is the one function that knows the lines of a Mac and the form of each on Windows"),
        // Mended to the NEW fact (his A1046a-c, the tab chain): the command that brings a put-away strip or list back is called `Reveal the tabs`, a verb for tabs and no file manager.
        // Mended to the NEW fact (the setting `Pane head`): the command that draws the head of a pane again when it is hidden is called `Reveal pane head`, the same verb for something put away.
        // Mended to the NEW fact (the command `Reveal toolbar`, Rex Beta's name for it): the command that brings the window's top row for a moment when it is away is called `Reveal toolbar`, the same verb again.
        ("src/palette.rs", 3, "`Command::RevealTabs` is titled `Reveal the tabs`, the verb for bringing the put-away tabs back, `Command::RevealToolbar` is titled `Reveal toolbar`, the same verb for the window's top row, and `Command::RevealPaneHead` is titled `Reveal pane head`, the same verb for the head of a pane: no file manager is meant by any of the three"),
        // Mended to the NEW fact (the app's own file takes the chosen artwork): the line under the row `App icon artwork` says where a Mac app's picture is shown when its own file has it, and Finder is one of those
        // places. The row is in `mac_only::ABSENT`, so a Windows window never draws it or the line.
        ("src/settings_ui/general_page.rs", 1, "`APP_ICON_ART_ABOUT_ON_FILE` says Finder among the places that show a Mac app's own icon, under the row `App icon artwork`; Windows hides the row (`mac_only::ABSENT`) and asks for the line only on a Mac"),
        // Mended to the NEW fact: the sheet `Remove Cursio from this Mac…` is on a PC too, as `Remove Cursio from this PC…` (`mac_only::ABSENT` no longer holds its row), and its last button there
        // starts the uninstaller of Setup or moves the folder to the Recycle Bin and shows it in Explorer. The count is the same, and what the lines are for is not: they are the Mac's words of
        // the same sheet, `ThisMac::trash` says no on any other system, and the lines of a PC are chosen by `on_a_pc` and say neither word; the same file's sheet of all my agents says neither.
        ("src/settings_ui/leave.rs", 14, "the sheet says Trash and Finder in the lines it speaks on a Mac, for the two things its last button does there (and `Finder` in the dump, where a PC's says `Explorer`); a PC's sheet has lines of its own that say Recycle Bin and Explorer"),
        // Mended to the NEW fact (the command `Reveal toolbar`): the sentence under the Toolbar row names the command that brings the top row back for a moment.
        ("src/settings_ui/terminal_page.rs", 2, "`hidden_words` names that command in the sentence under the Tab list row, `Reveal the tabs`, and `toolbar_words` names `Reveal toolbar` in the sentence under the Toolbar row: no file manager is meant by either"),
        ("src/theme/custom/delete.rs", 1, "`system_bin` names `.Trash`, the folder of a Mac's bin, which is a path and no words"),
    ],
};

const MAC_KEY_WORDS: Table = Table {
    what: "a string that names a Mac's modifier keys in words (Cmd, Option, Command-, Command+, Command key) to a person",
    why: "a Windows window says Ctrl and Alt where a Mac says Command and Option; give the line to `os_words::system_words`, or say the key with `os_words::alt_key`, `held_with`, `prompt_keys` or `example_chord`, or ask the key map (`keymap::live`), which say the system's own words, and for a string that is no words for a person (a setting or a menu of another program, named as that program names it) say so in the row",
    places: mac_key_words,
    rows: &[
        ("src/chat_ui/send_ways.rs", 1, "`send_describe` is the line of the scripted app's `chat` step, which a Mac runs (`CURSIO_SCRIPT`), and the tests of the step pin it"),
        ("src/highlight/code.rs", 1, "`RUST` lists `Option` among the type names of Rust that the highlighter colours: a word of the language, not of a key"),
        ("core/src/import.rs", 4, "`Imported::comes` names the Option key setting of the Mac program that is imported from, as that program names it"),
        ("core/src/import/plist.rs", 1, "`Option Key Sends` is the name of an iTerm2 setting in its property list, read as it is written there"),
        // Mended to the new fact (b3631): eight, one more for the title of the row `Option-click moves cursor`, which Windows says with Alt.
        ("src/os_words.rs", 8, "`system_words_as` and the three functions beside it (`held_with_as`, `alt_key_as`, `prompt_keys_as`) are the one place that knows the Mac's words and what each says on Windows"),
        ("src/settings_transfer/allow.rs", 1, "`FIELDS` names the row `Option as Meta` as the Mac's page titles it, to look it up: the two places that show it to a person (`Left::name` and the preview) give it to `os_words::system_words` first, so a PC says `Alt as Meta`"),
        ("src/settings_ui/catalogue_page/more.rs", 1, "`send_with_about_as` says the Mac's Command-Return once and the PC's Enter and Ctrl-Enter in the sentence beside it, and which of the two is drawn is `mac_only::windows_here` (the two pills of the row say the system's own keys through `chord_or`)"),
        ("src/settings_ui/rows.rs", 1, "`HAS_ITS_OWN` names the row `Option as Meta` as the Mac's page titles it, to leave it out of the doors: the title is matched against the table `rows.tsv` and never said to a person (the title of a door that is said goes through `os_words::system_words`)"),
        ("core/src/win_help.rs", 1, "`PHRASES` holds the Mac's `Option key` of the usage text, the words that are looked for in it and said `Alt key` on Windows: a string to match, which no window shows"),
    ],
};

const MAC_COMPUTER_WORDS: Table = Table {
    what: "a string that says this Mac, your Mac, System Settings or Terminal.app (the words of a Mac's own computer and settings) to a person",
    why: "a Windows window says this PC and calls its own settings Settings; give a sentence with no hole to `os_words::system_words` (`tr!(os_words::system_words(tr_const!(\"...\")))`), or write a sentence that has a hole once for each system and give both to `os_words::by_system` on one line, and for a string that is no words for a person (a log, a note for a test, the name of a program) or that only a Mac reaches say so in the row",
    places: mac_computer_words,
    rows: &[
        ("core/src/chat/closed_folder.rs", 1, "`KEPT_BY_MACOS` is the note of a folder that macOS keeps from the app: `acp::engine::folder` says it only where `macos` is true (the refusal EPERM), and no other system gives it"),
        // Mended to the NEW fact: the way to where System Settings allows the microphone is said once for each system now (`os_words::by_system`), so the strings left that say this Mac are the line about where the voice is recognized
        // and the note of the first screen that says where the sound goes (`where_words`), whose PC's words stand beside it.
        ("src/chat_ui/call_strip.rs", 2, "the Mac's words of the strip of a spoken call: where the voice is recognized, and the note that says where it goes; a PC's strip says the words of Windows (`voice::call::windows_pane`, `where_words`)"),
        ("src/chat_ui/notes/closed_folder.rs", 1, "`OPEN_SETTINGS` is the one button of that note, which only a Mac is ever shown"),
        ("src/empty_steps.rs", 1, "`Empty::ThreadNoAgent` holds the first screen's key of the sentence that the field of a Thread with no agent says: `welcome::plan::none_found` says it once for each system (a PC's is `this PC`), and the copy here is what the tests of the table read"),
        ("core/src/import.rs", 2, "`Source::Terminal` is named `Terminal.app` as the Mac's own program is called, and the line that says no settings were found lists the programs that were looked for as each is named, Windows Terminal among them"),
        ("core/src/import/plist.rs", 1, "the refusal of a file with no profiles names the Mac's `Terminal.app`, whose property list is read there, as that program is named"),
        ("src/import_ui.rs", 1, "`READS` says whose files can be read (a file that is picked by hand can be any of them), which is the same on every system"),
        ("src/os_words.rs", 17, "`system_words_as` is the one function that knows the Mac's words of the computer and of the settings and what each says on Windows"),
        ("core/src/screen.rs", 1, "`cursio screen check` says what the two permissions of macOS are for; the verb is refused on Windows (`windows_not_yet` in `main.rs`) and never gets there"),
        ("src/settings_ui.rs", 1, "`SettingsView::describe` is the dump of the settings that the tests of the window read, and a person is shown none of it"),
        ("src/settings_ui/catalogue_page/more.rs", 1, "`SEARCH_THREADS_ABOUT` is the Mac's words of the row `Search Threads`, and `search_threads_about_as` says `this computer` where the window is a PC's"),
        ("src/settings_ui/dictation_page.rs", 1, "`DEVICE_TITLE` is the Mac's name of the row that keeps the voice on the computer: a PC's page says `On this PC` (`dictation_page::device_title` asks `os_words::system_words_as`)"),
        // Mended to the NEW fact: a PC is given this sheet too, as `Remove Cursio from this PC…`, so its row is no longer in `mac_only::ABSENT`. The count is the same and the places are not: they are the Mac's
        // half of each sentence that the sheet writes whole for each system, and the PC's half is chosen by `on_a_pc`; the refusal has no hole and goes to `os_words::system_words`, so it is no place any more.
        ("src/settings_ui/leave.rs", 3, "the Mac's half of what the sheet of `Remove Cursio from this Mac` says once for each system (its title, and the sentences that open it while it reads and while it asks); the PC's half of each is chosen by `on_a_pc`"),
        ("src/settings_ui/login_item.rs", 1, "`login_item_row` is the Mac's row of `Open at login`, which waits for an approval in System Settings; `pc_row` is the row that a PC is given, and names the Settings of Windows"),
        ("src/settings_ui/page_words.rs", 1, "the arm of `if windows` that says `Auto follows your Mac`, with the words of a PC beside it on the line"),
        ("src/settings_ui/pane_rows.rs", 1, "`BORDER_ANIMATION` holds the Mac's words of the row `Highlight movement`, and `border_animation_about` says the system's own"),
        ("src/settings_ui/permissions_drag.rs", 1, "the page `macOS permissions` is not one of a PC (`Page::Permissions` is left out where the window is Windows')"),
        ("src/settings_ui/permissions_page.rs", 1, "the page `macOS permissions` is not one of a PC (`Page::Permissions` is left out where the window is Windows')"),
        ("src/settings_ui/speech_rows.rs", 1, "the line under `Reply voice` says that this Mac has no voice to speak with: the Mac's half of the sentence, the PC's is chosen by `mac_only::windows_here` (`This PC has no voice to speak with`)"),
        ("src/settings_ui/ssh_agent_block.rs", 1, "`Choice::Mac` is offered only on a Mac (`ssh_agent::Choice::offered`), as the agent that macOS runs for the person is a thing of macOS"),
        ("src/settings_ui/style_cards.rs", 1, "`NOTE_REDUCED` is the Mac's note and `NOTE_REDUCED_WINDOWS` the PC's: `plan` is asked for the one of the system that the window is on"),
        ("src/settings_ui/tools_page.rs", 1, "the button under the row `Also the screen` is drawn only while macOS has not let Cursio read the screen, and `screen::access` says that all is allowed on any other system"),
        ("src/shell.rs", 2, "`unreachable!` says no more than a panic would, and a person is shown none of it; and `open_region` says it only after `!cfg!(target_os = \"macos\")` has sent a PC away with `Pointing at the screen is for the Mac`"),
        ("src/shell/memory_notice.rs", 1, "a line of `window.log` that no person is shown, said only on a Mac (`watch_memory` returns before it everywhere else)"),
        ("src/shell/window_capture_key.rs", 1, "said only after `!cfg!(target_os = \"macos\") && !self.scripted` has sent a PC away with `Window capture is for the Mac`"),
        ("src/speech.rs", 1, "`DICTATION_OFF` is what a failure of the Mac's own recognizer (`kLSRErrorDomain` 201) is told as: `listen` refuses everywhere else, so no other system is ever given that failure"),
        ("core/src/thread_states/errors_form.rs", 2, "`CHECK_CLOCK` holds the Mac's words and is the key that `clock_note` gives to `os_words::system_words`, which says what a PC's settings call the clock"),
        ("src/uninstall.rs", 2, "a row that is `on_a_mac_only` and has no place on Windows, and `SWITCH_OFF_BY_HAND`, which chooses by `cfg!(windows)` on its line"),
        ("core/src/update_check/now.rs", 1, "`CHECK_THE_CLOCK` is said only where `cfg!(target_os = \"macos\")`, for the refusal of a certificate that a Mac's own client gives"),
        ("core/src/vendors/devin.rs", 1, "`source` is a note of where the colours of the mark were read from, for whoever mends the card, and a person is shown none of it"),
        ("core/src/vendors/grok.rs", 1, "`source` is a note of where the colours of the mark were read from, for whoever mends the card, and a person is shown none of it"),
        ("core/src/vendors/omp.rs", 1, "`source` is a note of where the colours of the mark were read from, for whoever mends the card, and a person is shown none of it"),
        ("core/src/vendors/pi.rs", 1, "`source` is a note of where the colours of the mark were read from, for whoever mends the card, and a person is shown none of it"),
        ("core/src/win_help.rs", 1, "`PHRASES` holds the Mac's `of this Mac` of the usage, the words that are looked for in it and said `of this computer` on Windows: a string to match, which no window shows"),
    ],
};

const NOT_UNIX: Table = Table {
    what: "an item behind `cfg(not(unix))`, the stand-in that a Windows is given for what a Unix does",
    why: "a stand-in builds and is then wrong without a word where it leaves out what the Unix side does (the store of the accounts had one that took no lock, and an update was lost); give Windows the thing itself behind `cfg(windows)` or in an `os_*` module, and for a stand-in that is right say in the row what it leaves out",
    places: |line, code| count(line, code, "cfg(not(unix))", false),
    rows: &[
        // Mended to the NEW fact: the row of `src/acp/warm.rs` is gone, a Windows holds a warm adapter on the loopback socket of `os_socket` and the file has no stand-in left, and a row above the count would let a new one in unseen.
        ("core/src/complete.rs", 1, "`is_executable` asks `os_fs::is_executable`, which reads the extension of the name against `PATHEXT` where a Unix reads the mode bits: the same answer"),
        // A new row (b1702): the fence is the Mac's own profile of `sandbox-exec`.
        ("core/src/fence.rs", 1, "`ground` reads no Seatbelt on Windows (`inside` is false there), and the fence is the Mac's alone: `mac` is false on Windows, so `fenced_when` says no before `inside` is read and every agent starts as it always did"),
        // A new row: the window that a Thread's agent may be lent for a picture (`mcp::window`) is reached by the private socket of the window's process.
        ("core/src/mcp/window.rs", 1, "`relay` answers no window on Windows and leaves out the socket that a Unix reaches the window's process by (as `cursio screen attended` does, which a program of Windows ends with 3 before it gets there): there is no relay there to ask, so nothing is lent, and the tool is listed to no agent and called by none: the same answer as a Unix gives when no window is lent"),
        // A new row, the table mended to the NEW fact: the folder of the server's socket, which a Unix may move to a short one.
        ("core/src/os_paths.rs", 1, "`runtime_dir` answers the data folder on Windows and leaves out the short folder that a Unix gives the socket under `/tmp` when the data folder is too deep for the address of a unix socket (`runtime_dir_in`): a Windows has no unix socket, the server's address there is the file `server.json` in the data folder (`config::socket_path`), which has no such limit, and the function is built there for tests only"),
        // New rows: the server that turns into another build of itself with the panes running is Unix's alone, since a program cannot be put over a running one on Windows, where an update still asks a person to end all panes.
        ("core/src/pty.rs", 1, "`wait_ended` waits for nothing on Windows: the waiter of a pane takes the status of its program as it always did, for no turn of the server into another build could lose it there"),
        ("src/region.rs", 1, "`make_dir` makes the folder of the pictures with the access that its parent gives, where a Unix makes it for its owner alone"),
        ("core/src/running.rs", 1, "`is_gone` takes `NotFound` for the process that ended between the look and the press, as `os_process` says it: the same answer"),
        ("core/src/screen.rs", 1, "`dispatch` answers `attended`, a command that only a Unix has (its relay is a Unix socket), as it answers the other screen commands where this is not a Mac, and does nothing else: a program of Windows ends the verb with 3 before it gets there (`windows_not_yet` in `main.rs`)"),
        ("core/src/server.rs", 1, "`run_daemon_resumed` ends with a line that says this system does not turn a running server into a new build: `--resume` is a Unix flag, and an update of a Windows window leaves the server of the old build as it was and asks a person to end all panes (`docs/INSTALL.md`, section 7)"),
        ("core/src/server_swap.rs", 4, "a Windows has no turn of the server into another build: the reader of a pane waits as it did before the turn, `forget_leftover` has no file to take away, `formats_line` says layout 0, which no server accepts, and `upgrade` says in a line that this system cannot, so a window of a new build meets the old server with the row that asks a person to end all panes"),
    ],
};

const UNIX_ROOT: Table = Table {
    what: "a path compared with the root of a Unix, `Path::new(\"/\")`",
    why: "the root of a disk on Windows is `C:\\`, which is not equal to it, so a folder that is checked so and is the root of a disk is let through (the saved list of projects and the open of a project each kept `C:\\` for a project); ask `has_root() && parent().is_none()`, as `project::not_everything` and `State::migrate_projects` do",
    places: |line, code| {
        ["== Path::new(\"/\")", "!= Path::new(\"/\")", "== std::path::Path::new(\"/\")", "!= std::path::Path::new(\"/\")"].iter().map(|pattern| count(line, code, pattern, false)).sum()
    },
    rows: &[],
};

const TABLES: [&Table; 14] =
    [&HOME, &COMMAND, &TMP, &SLASH_JOIN, &SLASH_LAST, &SHELL_VAR, &PATH_JOIN, &RENAME, &NOT_UNIX, &UNIX_ROOT, &MAC_KEYS, &FILE_MANAGER_WORDS, &MAC_KEY_WORDS, &MAC_COMPUTER_WORDS];

/// The width in bytes of the Mac modifier glyph that starts `rest`, as itself or as the escape `\u{2318}` in program text, or 0 when none does.
fn mac_glyph_at(rest: &str) -> usize {
    const ESCAPED: [&str; 4] = ["2318", "2325", "21e7", "2303"];
    if let Some(inner) = rest.strip_prefix("\\u{") {
        let named = inner.get(..4).is_some_and(|hex| ESCAPED.iter().any(|escaped| hex.eq_ignore_ascii_case(escaped)));
        return if named && inner.get(4..5) == Some("}") { "\\u{".len() + 4 + 1 } else { 0 };
    }
    match rest.chars().next() {
        Some(glyph @ ('\u{2318}' | '\u{2325}' | '\u{21e7}' | '\u{2303}')) => glyph.len_utf8(),
        _ => 0,
    }
}

/// Whether the text at byte `at` of a line is inside a string: the blanked copy of the line keeps the quotes of a string and blanks what is inside it, so an odd number of quotes
/// before `at` says that a string is open there (a comment has none of its own, and a character is no quote). A string that goes on from the line before is not seen.
fn in_a_string(code: &str, at: usize) -> bool {
    code.as_bytes().iter().take(at).filter(|&&byte| byte == b'"').count() % 2 == 1
}

/// Whether the text at byte `at` of a line is the Mac's words given to a call that asks the key map (`keys_or("find", "\u{2318}F")`, `chord_or("\u{2318}\u{21b5}", "ctrl-enter")`, `mac_only("\u{2325}\u{2318}P")`): the call is the
/// place that asks, and the glyphs are what it says on a Mac.
fn asked_of_the_key_map(line: &str, at: usize) -> bool {
    given_to_a_call(line, at, &["keys_or(", "keys_or_as(", "tip_keys(", "chord_or(", "mac_only("])
}

/// Whether the text at byte `at` of a line is inside the parentheses of one of `calls` (`name(`) that are still open there: the call is the place that asks, and it is on the one line.
fn given_to_a_call(line: &str, at: usize, calls: &[&str]) -> bool {
    let before = &line[..at];
    calls.iter().any(|call| before.rfind(call).is_some_and(|open| !before[open..].contains(')')))
}

/// How many words of a Mac's file manager and bin a line says inside a string, and not as the line that is given to `file_words(`, which says them as the system does.
fn mac_file_words(line: &str, code: &str) -> usize {
    ["Finder", "Reveal", "Trash"]
        .iter()
        .map(|word| line.match_indices(word).filter(|&(at, _)| in_a_string(code, at) && !given_to_a_call(line, at, &["file_words("])).count())
        .sum()
}

/// How many names of a Mac's modifier keys a line says in words inside a string (`Cmd`, `Option` as words of their own, `Command-` and `Command+` as in `Command-K`, `Command key`), and
/// not the line that is given to a call that says the system's own words (`system_words(`) or asks the key map (`keys_or(`, `chord_or(`, `mac_only(`).
fn mac_key_words(line: &str, code: &str) -> usize {
    const NAMES: [&str; 5] = ["Cmd", "Option", "Command-", "Command+", "Command key"];
    const CALLS: [&str; 6] = ["system_words(", "keys_or(", "keys_or_as(", "tip_keys(", "chord_or(", "mac_only("];
    NAMES
        .iter()
        .map(|name| {
            line.match_indices(name)
                .filter(|&(at, _)| {
                    // A word of its own, and not the type of the language (`"Option::is_none"` of an attribute, `Option<String>` in a string of code).
                    let rest = &line[at + name.len()..];
                    let whole = !name.ends_with(|last: char| last.is_ascii_alphabetic()) || (!rest.starts_with("::") && !rest.starts_with('<') && rest.bytes().next().is_none_or(|next| !is_word(next)));
                    let starts = at == 0 || !is_word(line.as_bytes()[at - 1]);
                    starts && whole && in_a_string(code, at) && !given_to_a_call(line, at, &CALLS)
                })
                .count()
        })
        .sum()
}

/// How many names of a Mac's own computer and settings a line says inside a string (`this Mac`, `This Mac`, `your Mac`, `System Settings`, `Terminal.app`, each as words of its own), and not
/// the line that is given to a call that says the system's own words: `system_words(` for a sentence with no hole, and `by_system(` for one that has a hole and is written whole for each system.
fn mac_computer_words(line: &str, code: &str) -> usize {
    const NAMES: [&str; 5] = ["this Mac", "This Mac", "your Mac", "System Settings", "Terminal.app"];
    const CALLS: [&str; 2] = ["system_words(", "by_system("];
    NAMES
        .iter()
        .map(|name| {
            line.match_indices(name)
                .filter(|&(at, _)| {
                    let starts = at == 0 || !is_word(line.as_bytes()[at - 1]);
                    let ends = line.as_bytes().get(at + name.len()).is_none_or(|&next| !is_word(next));
                    starts && ends && in_a_string(code, at) && !given_to_a_call(line, at, &CALLS)
                })
                .count()
        })
        .sum()
}

/// How many runs of a Mac's modifier glyphs a line has inside a string, the glyphs of one key being one run (`\u{21e7}\u{2318}W`), and not the Mac's words of a call that asks the
/// key map.
fn mac_key_glyphs(line: &str, code: &str) -> usize {
    let (mut places, mut at, mut in_run) = (0, 0, false);
    while at < line.len() {
        let width = mac_glyph_at(&line[at..]);
        if width == 0 {
            in_run = false;
            at += line[at..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        if !in_run && in_a_string(code, at) && !asked_of_the_key_map(line, at) {
            places += 1;
        }
        (in_run, at) = (true, at + width);
    }
    places
}

/// How many times a line gives `join(` a literal that has a `/` between names (`"a/b"`, `"../x"`), and not one that is a separator
/// for a list of words (`" / "`) or has the `/` only at its ends (`"/etc"`, `"src/"`).
fn slash_joins(line: &str, code: &str) -> usize {
    line.match_indices(".join(\"")
        .filter(|&(at, _)| code.as_bytes().get(at) == line.as_bytes().get(at))
        .filter(|&(at, _)| {
            let rest = &line[at + ".join(\"".len()..];
            let Some(end) = rest.find('"') else { return false };
            let inner = rest[..end].trim_matches('/');
            inner.contains('/') && !inner.contains("://") && inner.split('/').all(|name| !name.trim().is_empty())
        })
        .count()
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// How many times `pattern` is in `line` as code: its first character is the same in `code` (the line with comments, strings and
/// characters blanked), and with `word` it does not go on from a longer word (`MyCommand::new(` is not `Command::new(`).
fn count(line: &str, code: &str, pattern: &str, word: bool) -> usize {
    line.match_indices(pattern)
        .filter(|&(at, _)| {
            code.as_bytes().get(at) == line.as_bytes().get(at) && (!word || at == 0 || !is_word(line.as_bytes()[at - 1]))
        })
        .count()
}

/// A blank that takes as many bytes as the character it stands for, and keeps the line breaks, so an offset and a line number mean the
/// same in a text and in its blanked copy.
fn blank(out: &mut String, c: char) {
    match c {
        '\n' | '\r' => out.push(c),
        _ => out.extend(std::iter::repeat_n(' ', c.len_utf8())),
    }
}

/// `text` with everything that is not code blanked out: the inside of a comment, of a string (also a raw one) and of a character
/// becomes blanks, the quotes stay. The flag says the file ended in code, not inside a string or a comment, which is how a mistake of
/// this reading shows.
fn blanked(text: &str) -> (String, bool) {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_code = true;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                blank(&mut out, chars[i]);
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            // A block comment, which nests.
            let mut depth = 0;
            in_code = false;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        in_code = true;
                        break;
                    }
                } else {
                    blank(&mut out, chars[i]);
                    i += 1;
                }
            }
        } else if (c == 'r' || ((c == 'b' || c == 'c') && next == Some('r'))) && !(i > 0 && is_word_char(chars[i - 1])) && raw_string_at(&chars, i).is_some() {
            // r"..", r#".."#, br#".."#: the prefix and the quotes stay, the inside goes.
            let (open, hashes) = raw_string_at(&chars, i).unwrap_or((i, 0));
            out.extend(&chars[i..=open]);
            i = open + 1;
            in_code = false;
            while i < chars.len() {
                if chars[i] == '"' && (0..hashes).all(|k| chars.get(i + 1 + k) == Some(&'#')) {
                    out.push('"');
                    out.extend(std::iter::repeat_n('#', hashes));
                    i += 1 + hashes;
                    in_code = true;
                    break;
                }
                blank(&mut out, chars[i]);
                i += 1;
            }
        } else if c == '"' {
            out.push('"');
            i += 1;
            in_code = false;
            while i < chars.len() {
                match chars[i] {
                    '\\' => {
                        blank(&mut out, '\\');
                        if let Some(&escaped) = chars.get(i + 1) {
                            blank(&mut out, escaped);
                        }
                        i += 2;
                    }
                    '"' => {
                        out.push('"');
                        i += 1;
                        in_code = true;
                        break;
                    }
                    other => {
                        blank(&mut out, other);
                        i += 1;
                    }
                }
            }
        } else if c == '\'' {
            if next == Some('\\') {
                // '\n', '\'', '\u{1F600}': to the quote that closes it, after the escaped character.
                let mut end = i + 3;
                while end < chars.len() && chars[end] != '\'' && chars[end] != '\n' {
                    end += 1;
                }
                out.push('\'');
                for &inner in &chars[i + 1..end.min(chars.len())] {
                    blank(&mut out, inner);
                }
                if chars.get(end) == Some(&'\'') {
                    out.push('\'');
                    end += 1;
                }
                i = end;
            } else if chars.get(i + 2) == Some(&'\'') && next != Some('\'') {
                // 'x': one character, which may be a quote or a brace.
                out.push('\'');
                blank(&mut out, chars[i + 1]);
                out.push('\'');
                i += 3;
            } else {
                // A lifetime or a label.
                out.push('\'');
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    (out, in_code)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// If a raw string starts at `at` (`r"`, `r#"`, `br##"`, `cr"`): where its opening quote is, and how many `#` it has.
fn raw_string_at(chars: &[char], at: usize) -> Option<(usize, usize)> {
    let mut i = at + if chars[at] == 'r' { 1 } else { 2 };
    let mut hashes = 0;
    while chars.get(i) == Some(&'#') {
        hashes += 1;
        i += 1;
    }
    (chars.get(i) == Some(&'"')).then_some((i, hashes))
}

/// Whether a condition of `cfg` keeps its item out of a program built for Windows: `test`, `unix`, a `target_os` or a `target_family`
/// that is not windows, `not(windows)`, or an `all(..)` with one of them among its parts. `any(..)` and every other `not(..)` never do
/// (`any(target_os = "macos", test)` is compiled on Windows in a test build, and `not(unix)` is the Windows way itself).
fn hides(condition: &str) -> bool {
    let condition = condition.trim();
    if let Some(parts) = condition.strip_prefix("all(").and_then(|rest| rest.strip_suffix(')')) {
        let mut depth = 0;
        let mut start = 0;
        let mut hidden = false;
        for (at, c) in parts.char_indices().chain([(parts.len(), ',')]) {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    hidden |= hides(&parts[start..at]);
                    start = at + 1;
                }
                _ => {}
            }
        }
        return hidden;
    }
    if let Some(inner) = condition.strip_prefix("not(").and_then(|rest| rest.strip_suffix(')')) {
        // Only the one `not` that says "everything but Windows" keeps an item out; `not(unix)` and `not(test)` are built there.
        return matches!(inner.trim(), "windows" | "target_os = \"windows\"" | "target_family = \"windows\"");
    }
    match condition.split_once('=') {
        Some((key, value)) => matches!(key.trim(), "target_os" | "target_family") && value.trim().trim_matches('"') != "windows",
        None => matches!(condition, "test" | "any(test, test_support)" | "unix"),
    }
}

/// Whether an attribute (`#[cfg(unix)]`) is a gate that keeps its item out of a program built for Windows.
fn gate_hides(attribute: &str) -> bool {
    attribute.trim().strip_prefix("#[cfg(").and_then(|rest| rest.strip_suffix(")]")).is_some_and(hides)
}

/// The next gate at or after `from`, as an offset in `code`; `text` is the same file with its strings, for the words of the attribute.
fn next_gate(text: &str, code: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(found) = code[at..].find("#[cfg(") {
        let start = at + found;
        if gate_hides(&text[start..after_bracket(code.as_bytes(), start + 1)]) {
            return Some(start);
        }
        at = start + 1;
    }
    None
}

fn skip_space(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

/// After the bracket that closes the `[` at `open`.
fn after_bracket(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0;
    for (at, &byte) in bytes.iter().enumerate().skip(open) {
        match byte {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
    }
    bytes.len()
}

/// Whether the item that starts at `at` is one of the kinds with a name (`fn`, `impl`, `mod` ..., after any `pub`), as against a field,
/// a match arm or a statement, which a `,` or a `;` ends.
fn is_item(bytes: &[u8], mut at: usize) -> bool {
    const ITEMS: [&str; 15] = ["fn", "mod", "impl", "struct", "enum", "trait", "const", "static", "type", "use", "extern", "unsafe", "async", "macro_rules", "union"];
    let word_at = |at: usize| (at..bytes.len()).find(|&k| !is_word(bytes[k])).unwrap_or(bytes.len());
    if bytes[at..].starts_with(b"pub") && word_at(at) == at + 3 {
        at = skip_space(bytes, at + 3);
        if bytes.get(at) == Some(&b'(') {
            at = skip_space(bytes, bytes[at..].iter().position(|&byte| byte == b')').map_or(bytes.len(), |close| at + close + 1));
        }
    }
    ITEMS.iter().any(|item| item.as_bytes() == &bytes[at.min(bytes.len())..word_at(at.min(bytes.len()))])
}

/// Where the item that a gate at `gate` holds ends (the offset after its last character): the gate and the attributes after it are
/// passed, then the item runs to the `;` that ends it, to the `}` that closes its first block, to the `,` that ends a field or a
/// match arm, or to the bracket of its parent that closes before any of them.
fn gated_end(code: &str, gate: usize) -> usize {
    let bytes = code.as_bytes();
    let mut at = gate;
    loop {
        at = skip_space(bytes, at);
        if bytes[at..].starts_with(b"#[") {
            at = after_bracket(bytes, at + 1);
        } else {
            break;
        }
    }
    let item = is_item(bytes, at);
    let mut depth = 0i32;
    let mut opened = false;
    for (k, &byte) in bytes.iter().enumerate().skip(at) {
        match byte {
            b'(' | b'[' => depth += 1,
            b'{' => {
                depth += 1;
                opened = true;
            }
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth < 0 {
                    return k;
                }
                if byte == b'}' && depth == 0 && opened {
                    return k + 1;
                }
            }
            b';' if depth == 0 => return k + 1,
            b',' if depth == 0 && !item => return k + 1,
            _ => {}
        }
    }
    bytes.len()
}

/// For each line of a file whether it is the program (true) or inside an item that a gate holds out of a Windows program (false).
fn program_lines(text: &str, code: &str) -> Vec<bool> {
    let count = code.lines().count();
    let mut starts = vec![0usize];
    starts.extend(code.match_indices('\n').map(|(at, _)| at + 1));
    let line_of = |at: usize| starts.partition_point(|&start| start <= at).saturating_sub(1).min(count.saturating_sub(1));
    let mut kept = vec![true; count];
    let mut from = 0;
    while let Some(gate) = next_gate(text, code, from) {
        let end = gated_end(code, gate).max(gate + 1);
        kept[line_of(gate)..=line_of(end - 1)].fill(false);
        from = end;
    }
    kept
}

/// A file of the program as the tables read it.
struct Source {
    name: String,
    text: String,
    code: String,
    kept: Vec<bool>,
}

impl Source {
    fn new(name: &str, text: &str) -> Source {
        let (code, _) = blanked(text);
        let kept = program_lines(text, &code);
        Source { name: name.to_string(), text: text.to_string(), code, kept }
    }
}

/// The modules that gates hold out whole in `file` (`#[cfg(test)] mod kit;`, `#[cfg(unix)] #[path = "x.rs"] mod y;`): the files they
/// are, as paths from the folder that has `src`, and the folders (ending in `/`) that hold what is under them.
fn gated_modules(file: &str, text: &str, found: &mut Vec<String>) {
    let (parent, stem) = (file.rsplit_once('/').map_or("", |(parent, _)| parent), file.strip_suffix(".rs").unwrap_or(file));
    let name = file.rsplit('/').next().unwrap_or(file);
    let own = if matches!(name, "main.rs" | "lib.rs" | "mod.rs") { parent } else { stem };
    let mut gated = false;
    let mut path = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with("#[cfg(") {
            gated |= gate_hides(line.find(")]").map_or(line, |end| &line[..end + 2]));
        } else if !gated || line.is_empty() || line.starts_with("//") {
            continue;
        } else if line.starts_with("#[path") {
            path = line.split('"').nth(1).map(str::to_string);
        } else if !line.starts_with("#[") {
            let rest = ["mod ", "pub mod ", "pub(crate) mod "].iter().find_map(|prefix| line.strip_prefix(prefix));
            if let Some(module) = rest.and_then(|rest| rest.strip_suffix(';')) {
                match &path {
                    Some(path) => found.push(format!("{parent}/{path}")),
                    None => found.extend([format!("{own}/{module}.rs"), format!("{own}/{module}/")]),
                }
            }
            (gated, path) = (false, None);
        }
    }
}

fn rust_files(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn workspace_files(root: &Path) -> Vec<std::path::PathBuf> {
    let mut dirs = vec![root.join("src"), root.join("core").join("src")];
    if let Ok(crates) = std::fs::read_dir(root.join("crates")) {
        dirs.extend(crates.flatten().map(|member| member.path().join("src")));
    }
    dirs.sort();
    let mut files = Vec::new();
    for dir in dirs {
        if dir.is_dir() {
            rust_files(&dir, &mut files);
        }
    }
    files
}

/// Every file of the workspace program: not a test (`words_test::is_test_file`), not held whole by a gate.
fn program_sources(root: &Path) -> Vec<Source> {
    let paths = workspace_files(root);
    let files: Vec<(String, String)> = paths
        .iter()
        .filter_map(|path| {
            let name = path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            fs::read_to_string(path).ok().map(|text| (name, text))
        })
        .collect();
    let mut held = Vec::new();
    for (name, text) in &files {
        gated_modules(name, text, &mut held);
    }
    files
        .iter()
        .filter(|(name, _)| !crate::words_test::is_test_file(name) && !held.iter().any(|held| held == name || (held.ends_with('/') && name.starts_with(held.as_str()))))
        .map(|(name, text)| Source::new(name, text))
        .collect()
}

/// The lines (one entry for each place, so a line with two is there twice) of each file that has places of a kind.
fn places_of(sources: &[Source], table: &Table) -> BTreeMap<String, Vec<usize>> {
    let mut found: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for source in sources {
        for (at, (line, code)) in source.text.lines().zip(source.code.lines()).enumerate() {
            if source.kept.get(at) == Some(&true) {
                (0..(table.places)(line, code)).for_each(|_| found.entry(source.name.clone()).or_default().push(at + 1));
            }
        }
    }
    found
}

/// What a table says of a tree: `wrong` is what fails the test, `lower` is a row that may go down.
#[derive(Default)]
struct Verdict {
    wrong: Vec<String>,
    lower: Vec<String>,
}

fn lines_of(lines: &[usize]) -> String {
    lines.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")
}

fn judge(table: &Table, found: &BTreeMap<String, Vec<usize>>) -> Verdict {
    let mut verdict = Verdict::default();
    for (file, lines) in found {
        match table.rows.iter().find(|(row, _, _)| *row == file.as_str()) {
            None => {
                for line in lines {
                    verdict.wrong.push(format!(
                        "{file}:{line}: {}, and {file} has no row; {}; if it has to stay, give the file a row that says why (src/win_rules/tests.rs, docs/WINDOWS.md)",
                        table.what, table.why
                    ));
                }
            }
            Some((_, most, why)) if lines.len() > *most => verdict.wrong.push(format!(
                "{file} has {} places of {} and its row allows {most} ({why}), at lines {}: {}; the tables only shrink (src/win_rules/tests.rs, docs/WINDOWS.md)",
                lines.len(),
                table.what,
                lines_of(lines),
                table.why
            )),
            Some((_, most, _)) if lines.len() < *most => verdict.lower.push(format!("lower the row of {file} from {most} to {} ({})", lines.len(), table.what)),
            Some(_) => {}
        }
    }
    for (row, most, _) in table.rows.iter().filter(|(row, _, _)| !found.contains_key(*row)) {
        verdict.lower.push(format!("take the row of {row} out: it says {most} and the file has none ({})", table.what));
    }
    verdict
}

/// What the tests of this file say that is no failure (a row that can go down). A note goes to the real stderr, not through the harness's capture, so that a green run says it too, and it waits for the
/// end of the process. A test that is run on its own (`--test-threads 1`, both streams in one file, as a harness runs the tests that take long) has the line `test NAME ... ` open while it runs, and a note
/// said then cuts it: the `ok` that follows is on no line that names the test, and the run reads a test that passed, with exit status 0, as a process that ended with no result.
static NOTES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
static SAY_AT_EXIT: std::sync::Once = std::sync::Once::new();

extern "C" fn say_the_notes() {
    // The tests are over, and a thread that is still about holds no lock that this needs: a lock that is held is skipped, never waited for.
    let Ok(mut notes) = NOTES.try_lock() else { return };
    for note in notes.drain(..) {
        let _ = writeln!(std::io::stderr(), "{note}");
    }
}

fn say(note: &str) {
    SAY_AT_EXIT.call_once(|| {
        // SAFETY: `say_the_notes` takes no argument, returns nothing and does not unwind.
        unsafe { libc::atexit(say_the_notes) };
    });
    if let Ok(mut notes) = NOTES.lock() {
        notes.push(note.to_string());
    }
}

fn root() -> &'static Path {
    crate::testkit::tree::root()
}

#[test]
fn the_program_has_no_new_place_that_is_wrong_on_windows_and_a_lower_count_says_so() {
    let sources = program_sources(root());
    let mut wrong = Vec::new();
    for table in TABLES {
        let verdict = judge(table, &places_of(&sources, table));
        wrong.extend(verdict.wrong);
        verdict.lower.iter().for_each(|note| say(note));
    }
    assert!(wrong.is_empty(), "{} place(s) that build on Windows and are wrong there:\n{}", wrong.len(), wrong.join("\n"));
}

/// Set in the process that the test below starts: it says a note, as the test above does for a row that can go down, and ends.
const NOTE_CHILD: &str = "CURSIO_WIN_RULES_NOTE_TEST_CHILD";
const NOTE_TEST: &str = "a_note_is_said_when_the_process_ends_and_never_on_the_line_of_the_test_that_is_running";
const PRETEND_NOTE: &str = "lower the row of src/pretend.rs from 2 to 1 (a place that is not there)";

/// A harness that runs one test on its own reads its result from the line `test NAME ... ok`, so a note must not be said on that line. The test is started again the way such a harness starts it
/// (`--test-threads 1`, both streams in ONE file): the result has to stand whole on its line, and the note comes after the run.
#[test]
fn a_note_is_said_when_the_process_ends_and_never_on_the_line_of_the_test_that_is_running() {
    if std::env::var_os(NOTE_CHILD).is_some() {
        say(PRETEND_NOTE);
        return;
    }
    let folder = crate::testkit::scratch::Scratch::new("win-rules-note");
    let both = folder.create().join("both.txt");
    let one_file = fs::File::create(&both).expect("the file that holds both streams");
    let mut command = std::process::Command::new(std::env::current_exe().expect("this test binary"));
    command
        .args(["--test-threads", "1", NOTE_TEST])
        .env(NOTE_CHILD, "1")
        .stdin(std::process::Stdio::null())
        .stdout(one_file.try_clone().expect("a second handle on the file"))
        .stderr(one_file);
    let mut child = crate::catalogue::spawn_until(&mut command, std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10))).expect("this test binary starts again");
    let status = child.wait().expect("it ends");
    let said = fs::read_to_string(&both).expect("what it said");
    assert!(status.success(), "the test that says the note did not pass:\n{said}");
    let line = said.lines().find(|line| line.starts_with("test ") && line.contains(NOTE_TEST)).unwrap_or_else(|| panic!("the test that says the note was not run:\n{said}"));
    assert!(line.ends_with(" ... ok"), "a note that is said while the test runs cuts the line that a harness reads for its result:\n{said}");
    let (ended, noted) = (said.find("test result: ok."), said.find(&format!("\n{PRETEND_NOTE}\n")));
    assert!(ended.is_some() && noted > ended, "the note comes after the run, on a line of its own:\n{said}");
}

#[test]
fn every_row_names_one_file_once_in_order_and_says_in_words_what_the_places_do() {
    for table in TABLES {
        let mut last = "";
        for (file, count, why) in table.rows {
            let source = file.starts_with("src/") || file.starts_with("core/src/")
                || file.strip_prefix("crates/").and_then(|p| p.split_once('/')).is_some_and(|(member, rest)| !member.is_empty() && rest.starts_with("src/"));
            assert!(source && file.ends_with(".rs"), "{}: `{file}` is not a workspace source file", table.what);
            assert!(*file > last, "{}: `{file}` is out of order or twice (the rows are sorted by file, each file once)", table.what);
            assert!(*count >= 1, "{}: the row of {file} says 0; a file with no place has no row", table.what);
            assert!(why.split_whitespace().count() >= 2, "{}: the row of {file} says why in {why:?}, which is not words", table.what);
            last = file;
        }
    }
}

/// The three numbers of `.github/windows-errors.txt`, `headless window tests`: exactly one line of three whole numbers with one space
/// between them, the shape that `release/windows/ratchet.sh` reads too.
fn numbers(text: &str) -> Result<[u64; 3], String> {
    let line = text.strip_suffix('\n').unwrap_or(text);
    let words: Vec<&str> = line.split(' ').collect();
    if line.contains('\n') || words.len() != 3 {
        return Err(format!("it must be ONE line of three numbers (headless window tests) with one space between them, and it is {text:?}"));
    }
    let mut numbers = [0u64; 3];
    for (slot, word) in numbers.iter_mut().zip(&words) {
        if word.is_empty() || !word.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("`{word}` is not a whole number"));
        }
        *slot = word.parse().map_err(|_| format!("`{word}` is too big to be a count"))?;
    }
    Ok(numbers)
}

#[test]
fn the_numbers_file_of_the_windows_check_is_one_line_of_three_whole_numbers() {
    let file = root().join(".github/windows-errors.txt");
    let text = fs::read_to_string(&file).unwrap_or_else(|why| panic!("{} cannot be read: {why}", file.display()));
    if let Err(why) = numbers(&text) {
        panic!(".github/windows-errors.txt: {why}");
    }
}

#[test]
fn the_numbers_file_is_refused_when_it_is_not_three_whole_numbers_on_one_line() {
    assert_eq!(numbers("404 424 843\n"), Ok([404, 424, 843]));
    assert_eq!(numbers("0 0 0"), Ok([0, 0, 0]));
    for bad in ["", "\n", "404 424\n", "404 424 843 1\n", "404  424 843\n", "404, 424, 843\n", "404 424 8x3\n", "404 424 -3\n", "404 424 +3\n", "404 424 3.5\n", "404\n424\n843\n", "404 424 843\n\n", " 404 424 843\n", "404 424 99999999999999999999\n"] {
        assert!(numbers(bad).is_err(), "{bad:?} is not three whole numbers on one line and was accepted");
    }
}

/// What a test that is ignored says of itself: the lines of `src` that have the word, ` = ` and a quote, with the reason between the quotes.
/// The needle is made of pieces so that this file does not count itself. `release/windows/ratchet.sh` counts the same lines with `grep -c`,
/// and `rg -c` over `src` adds up to the same number.
const IGNORE: &str = concat!("ignore", " = ", "\"");

/// The lines of `text` that ignore a test, each with its number and its reason. A line is counted once, however many it says.
fn ignores_in(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .filter_map(|(at, line)| {
            let (_, rest) = line.split_once(IGNORE)?;
            Some((at + 1, rest.split('"').next().unwrap_or_default().to_string()))
        })
        .collect()
}

/// Every ignored test of the workspace sources: the file, the line and the reason.
fn ignores_of(root: &Path) -> Vec<(String, usize, String)> {
    let paths = workspace_files(root);
    let mut found = Vec::new();
    for path in paths {
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let name = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        found.extend(ignores_in(&text).into_iter().map(|(line, reason)| (name.clone(), line, reason)));
    }
    found
}

/// The third number of `.github/windows-errors.txt` is not errors: the test code builds for Windows with none. It is how many tests are
/// ignored there, each with its reason in words, and it only goes down: a test that fails on Windows is mended, or an attribute that
/// ignores it on Windows says why it cannot run there, and the number is raised in the same commit that a person reads.
#[test]
fn the_tests_that_are_ignored_are_no_more_than_the_third_number_of_the_file_and_a_lower_count_says_so() {
    let file = root().join(".github/windows-errors.txt");
    let text = fs::read_to_string(&file).unwrap_or_else(|why| panic!("{} cannot be read: {why}", file.display()));
    let allowed = numbers(&text).unwrap_or_else(|why| panic!(".github/windows-errors.txt: {why}"))[2];
    let ignored = ignores_of(root()).len() as u64;
    assert!(
        ignored <= allowed,
        "{ignored} tests are ignored and .github/windows-errors.txt allows {allowed} (its third number): it GREW by {}; mend the test, never raise the file to make a check pass",
        ignored.saturating_sub(allowed)
    );
    if ignored < allowed {
        say(&format!("lower the third number of .github/windows-errors.txt from {allowed} to {ignored}"));
    }
}

#[test]
fn every_test_that_is_ignored_says_in_words_why() {
    let bad: Vec<String> = ignores_of(root())
        .into_iter()
        .filter(|(_, _, why)| why.split_whitespace().count() < 2)
        .map(|(file, line, why)| format!("{file}:{line}: the reason is {why:?}, which is not words"))
        .collect();
    assert!(bad.is_empty(), "a test that is ignored says why in words (two or more):\n{}", bad.join("\n"));
}

#[test]
fn an_ignored_test_is_a_line_with_the_word_and_a_quote_and_a_line_is_counted_once() {
    let text = concat!(
        "#[test]\n",
        "#[ignore = \"measures a real folder\"]\n",
        "fn a() {}\n",
        "#[cfg_attr(windows, ignore = \"the path has a backslash\")]\n",
        "#[test]\n",
        "fn b() {}\n",
        "#[ignore]\n",
        "#[ignore = 3]\n",
        "// one line with two: x(ignore = \"one\", ignore = \"two\")\n",
        "fn c() {}\n",
    );
    assert_eq!(
        ignores_in(text),
        vec![(2, "measures a real folder".to_string()), (4, "the path has a backslash".to_string()), (9, "one".to_string())]
    );
    assert!(ignores_in("").is_empty());
    assert_eq!(ignores_in("#[ignore = \"\"]\n"), vec![(1, String::new())], "an empty reason is found, so that the test of the words refuses it");
}

fn found_in(name: &str, text: &str, table: &Table) -> Vec<usize> {
    places_of(&[Source::new(name, text)], table).remove(name).unwrap_or_default()
}

#[test]
fn a_place_is_code_and_not_a_comment_a_string_a_character_or_a_longer_word() {
    let text = concat!(
        "fn f() {\n",
        "    let a = std::env::var(\"HOME\");\n",
        "    let b = std::env::var_os(\"HOME\");\n",
        "    // std::env::var(\"HOME\") in a comment\n",
        "    /// Command::new(\"git\") in a doc comment\n",
        "    let c = \"Command::new(\"; let d = '\"'; let e = Command::new(\"git\");\n",
        "    let f = MyCommand::new(1);\n",
        "    let g = format!(\"std::env::var(\\\"HOME\\\") and \\\"/tmp\\\"\");\n",
        "    /* var(\"HOME\")\n",
        "       Command::new(\"x\") */ let h = \"/tmp\";\n",
        "    let i = r#\"\n",
        "Command::new(\"in a raw string\")\n",
        "}\n",
        "\"#; let j = (\"/tmp/a\", \"/tmp\"); let k = tokio::process::Command::new(\"y\");\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &HOME), vec![2, 3]);
    assert_eq!(found_in("src/a.rs", text, &COMMAND), vec![6, 14], "{:?}", blanked(text).0);
    assert_eq!(found_in("src/a.rs", text, &TMP), vec![10, 14, 14]);
    assert_eq!(found_in("src/a.rs", "fn f() { a(var(\"HOME\"), var(\"HOME\")) }\n", &HOME), vec![1, 1], "two places on a line are two places");
}

#[test]
fn a_gate_hides_its_item_wherever_it_stands_and_nothing_after_it() {
    let text = concat!(
        "fn one() { Command::new(\"a\"); }\n",
        "#[cfg(test)]\n",
        "fn only_for_tests() {\n",
        "    Command::new(\"hidden\");\n",
        "    let raw = r#\"\n",
        "}\n",
        "\"#;\n",
        "}\n",
        "fn two() { Command::new(\"b\"); }\n",
        "struct S {\n",
        "    #[cfg(test)]\n",
        "    pub hidden: Vec<u8>,\n",
        "    shown: u8,\n",
        "}\n",
        "impl S {\n",
        "    #[cfg(all(test, feature = \"offscreen\"))]\n",
        "    pub(crate) fn fixture() -> S {\n",
        "        Command::new(\"hidden\");\n",
        "        S { hidden: Vec::new(), shown: 0 }\n",
        "    }\n",
        "    fn three() { Command::new(\"c\"); }\n",
        "}\n",
        "#[cfg(test)]\n",
        "mod declared_elsewhere;\n",
        "fn four() { Command::new(\"d\"); }\n",
        "#[cfg(any(test, feature = \"gui\"))]\n",
        "fn five() { Command::new(\"e\"); }\n",
        "#[cfg(not(test))]\n",
        "fn six() { Command::new(\"f\"); }\n",
        "#[cfg(test)]\n",
        "mod tests {\n",
        "    use super::*;\n",
        "    fn t() { Command::new(\"hidden\"); }\n",
        "}\n",
        "fn seven() { Command::new(\"g\"); }\n",
        "#[cfg(test)]\n",
        "#[allow(dead_code)]\n",
        "const HIDDEN: [(&str, u8); 2] = [(\"a\", 1), (\"b\", 2)];\n",
        "fn eight() { Command::new(\"h\"); }\n",
        "#[cfg(unix)]\n",
        "fn nine() { Command::new(\"hidden\"); }\n",
        "#[cfg(target_os = \"macos\")]\n",
        "mod mac {\n",
        "    pub fn ten() { Command::new(\"hidden\"); }\n",
        "}\n",
        "#[cfg(all(feature = \"gui\", target_os = \"macos\"))]\n",
        "fn eleven() { Command::new(\"hidden\"); }\n",
        "#[cfg(not(target_os = \"macos\"))]\n",
        "fn twelve() { Command::new(\"i\"); }\n",
        "#[cfg(windows)]\n",
        "fn thirteen() { Command::new(\"j\"); }\n",
        "#[cfg(any(target_os = \"macos\", test))]\n",
        "fn fourteen() { Command::new(\"k\"); }\n",
        "#[cfg(all(not(target_os = \"macos\"), feature = \"gui\"))]\n",
        "fn fifteen() { Command::new(\"l\"); }\n",
        "#[cfg(not(windows))]\n",
        "fn sixteen() { Command::new(\"hidden\"); }\n",
    );
    assert_eq!(found_in("src/a.rs", text, &COMMAND), vec![1, 9, 21, 25, 27, 29, 35, 39, 49, 51, 53, 55]);
}

#[test]
fn a_file_that_is_a_test_or_that_a_gate_holds_out_whole_is_not_read() {
    let tmp = std::env::temp_dir().join(format!("cursio_win_rules_tree_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let write = |name: &str, text: &str| {
        let path = tmp.join(name);
        fs::create_dir_all(path.parent().expect("a parent folder")).expect("make the folder");
        fs::write(path, text).expect("write the file");
    };
    let line = "fn f() { let _ = std::process::Command::new(\"x\"); }\n";
    write("src/main.rs", "#[cfg(test)]\nmod kit;\n#[cfg(test)]\n#[path = \"extra_tests.rs\"]\nmod extra;\nmod real;\n#[cfg(target_os = \"macos\")]\nmod mac;\n#[cfg(not(target_os = \"macos\"))]\nmod other;\n");
    write("src/real.rs", &format!("{line}#[cfg(test)]\nmod fixtures;\n#[cfg(test)]\nmod tests;\n"));
    write("src/kit.rs", line);
    write("src/mac.rs", line);
    write("src/mac/deeper.rs", line);
    write("src/other.rs", line);
    write("src/kit/deeper.rs", line);
    write("src/extra_tests.rs", line);
    write("src/real/fixtures.rs", line);
    write("src/real/fixtures/more.rs", line);
    write("src/real/tests.rs", line);
    write("src/real/tests/a.rs", line);
    write("src/real/window_tests/b.rs", line);
    write("src/real/shown.rs", line);
    write("core/src/lib.rs", "#[cfg(test)]\nmod kit;\n");
    write("core/src/kit.rs", line);
    write("crates/example/src/lib.rs", line);
    write("crates/example/build.rs", line);
    let mut names: Vec<String> = program_sources(&tmp).into_iter().map(|source| source.name).collect();
    let _ = fs::remove_dir_all(&tmp);
    names.sort();
    assert_eq!(names, ["core/src/lib.rs", "crates/example/src/lib.rs", "src/main.rs", "src/other.rs", "src/real.rs", "src/real/shown.rs"]);
}

#[test]
fn a_gate_keeps_an_item_out_of_windows_when_it_says_test_unix_or_an_os_that_is_not_windows() {
    for hidden in [
        "#[cfg(test)]",
        "#[cfg(any(test, test_support))]",
        "#[cfg(unix)]",
        "#[cfg(target_os = \"macos\")]",
        "#[cfg(target_os = \"linux\")]",
        "#[cfg(all(test, feature = \"offscreen\"))]",
        "#[cfg(all(feature = \"gui\", target_os = \"macos\"))]",
        "#[cfg(all(target_os = \"macos\", not(test)))]",
        "#[cfg(all(not(test), all(unix, feature = \"gui\")))]",
        "#[cfg(not(windows))]",
        "#[cfg(not(target_os = \"windows\"))]",
        "#[cfg(target_family = \"unix\")]",
        "#[cfg(all(feature = \"gui\", not(windows)))]",
    ] {
        assert!(gate_hides(hidden), "{hidden} is not compiled on Windows and was not hidden");
    }
    for shown in [
        "#[cfg(windows)]",
        "#[cfg(target_family = \"windows\")]",
        "#[cfg(not(unix))]",
        "#[cfg(not(target_family = \"unix\"))]",
        "#[cfg(not(test))]",
        "#[cfg(not(target_os = \"macos\"))]",
        "#[cfg(target_os = \"windows\")]",
        "#[cfg(feature = \"gui\")]",
        "#[cfg(any(test, feature = \"gui\"))]",
        "#[cfg(any(target_os = \"macos\", test))]",
        "#[cfg(all(not(target_os = \"macos\"), feature = \"gui\"))]",
        "#[cfg(all(feature = \"gui\", feature = \"offscreen\"))]",
        "#[cfg_attr(test, derive(Debug))]",
        "#[derive(Debug)]",
    ] {
        assert!(!gate_hides(shown), "{shown} is compiled on Windows and was hidden");
    }
}

fn table_of(rows: &'static [Row]) -> Table {
    Table { what: "a child program", why: "it opens a window", places: |line, code| count(line, code, "Command::new(", true), rows }
}

#[test]
fn a_new_place_names_its_file_and_line_and_a_higher_count_names_the_lines() {
    let found: BTreeMap<String, Vec<usize>> = [("src/new.rs".to_string(), vec![7, 90]), ("src/old.rs".to_string(), vec![3, 4, 5])].into();
    let verdict = judge(&table_of(&[("src/old.rs", 2, "the git calls")]), &found);
    assert!(verdict.lower.is_empty());
    assert_eq!(verdict.wrong.len(), 3, "{:?}", verdict.wrong);
    assert!(verdict.wrong[0].starts_with("src/new.rs:7: ") && verdict.wrong[1].starts_with("src/new.rs:90: "), "{:?}", verdict.wrong);
    assert!(verdict.wrong[2].starts_with("src/old.rs has 3 places") && verdict.wrong[2].contains("allows 2") && verdict.wrong[2].contains("lines 3, 4, 5"), "{:?}", verdict.wrong);
}

#[test]
fn a_lower_count_passes_and_says_to_lower_the_row_and_an_empty_file_to_take_it_out() {
    let found: BTreeMap<String, Vec<usize>> = [("src/old.rs".to_string(), vec![3])].into();
    let rows: &'static [Row] = &[("src/gone.rs", 1, "a call that went"), ("src/old.rs", 2, "the git calls")];
    let verdict = judge(&table_of(rows), &found);
    assert!(verdict.wrong.is_empty(), "{:?}", verdict.wrong);
    assert_eq!(verdict.lower.len(), 2, "{:?}", verdict.lower);
    assert!(verdict.lower.iter().any(|note| note.starts_with("lower the row of src/old.rs from 2 to 1")), "{:?}", verdict.lower);
    assert!(verdict.lower.iter().any(|note| note.starts_with("take the row of src/gone.rs out")), "{:?}", verdict.lower);
    assert!(judge(&table_of(&[("src/old.rs", 1, "the git calls")]), &found).lower.is_empty(), "a count that is the row's is quiet");
}

#[test]
fn every_file_of_the_program_is_read_to_its_end_in_code_with_its_braces_balanced() {
    let files = workspace_files(root());
    let mut wrong = Vec::new();
    for file in &files {
        let Ok(text) = fs::read_to_string(file) else { continue };
        let (code, in_code) = blanked(&text);
        let name = file.strip_prefix(root()).unwrap_or(file).display();
        if !in_code {
            wrong.push(format!("{name} ends inside a string or a comment"));
        }
        if code.len() != text.len() || code.lines().count() != text.lines().count() {
            wrong.push(format!("{name}: the blanked copy is not the shape of the file"));
        }
        let depth = code.bytes().fold(0i64, |depth, byte| depth + i64::from(byte == b'{') - i64::from(byte == b'}'));
        if depth != 0 {
            wrong.push(format!("{name}: {{ and }} differ by {depth} in the code, so a string or a character was read wrongly"));
        }
    }
    assert!(wrong.is_empty(), "the reading of Rust is wrong for {} file(s):\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_name_with_a_slash_between_names_given_to_join_is_a_place_and_a_separator_of_words_is_not() {
    let text = concat!(
        "fn f() {\n",
        "    let a = home.join(\".config/opencode\");\n",
        "    let b = home.join(\"../Resources/remote\");\n",
        "    let c = words.join(\" / \");\n",
        "    let d = root.join(\"/etc\").join(\"src/\").join(\"name\");\n",
        "    let e = home.join(\"a\").join(\"b\");\n",
        "    // home.join(\"a/b\") in a comment\n",
        "    let g = \"home.join(\\\"a/b\\\")\";\n",
        "    let h = url.join(\"https://host/x\");\n",
        "    let i = a.join(\"x/y\").join(\"p/q\");\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &SLASH_JOIN), vec![2, 3, 10, 10], "{:?}", blanked(text).0);
}

#[test]
fn the_last_name_cut_at_a_slash_alone_is_a_place_and_the_same_words_in_a_comment_or_a_string_are_not() {
    let text = concat!(
        "fn f() {\n",
        "    let a = path.rsplit('/').next().unwrap_or(path);\n",
        "    // path.rsplit('/') in a comment\n",
        "    let b = \"path.rsplit('/')\";\n",
        "    let c = os_paths::last_part(path);\n",
        "    let d = a.rsplit('/').next().and(b.rsplit('/').next());\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &SLASH_LAST), vec![2, 6, 6], "{:?}", blanked(text).0);
}

#[test]
fn a_read_of_the_shell_variable_is_a_place_and_the_same_words_in_a_comment_or_a_string_are_not() {
    let text = concat!(
        "fn f() {\n",
        "    let a = std::env::var_os(\"SHELL\");\n",
        "    // std::env::var(\"SHELL\") in a comment\n",
        "    let b = \"var_os(\\\"SHELL\\\")\";\n",
        "    let c = crate::os_paths::login_shell_path();\n",
        "    let d = (std::env::var(\"SHELL\"), std::env::var_os(\"SHELL\"));\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &SHELL_VAR), vec![2, 6, 6], "{:?}", blanked(text).0);
}

#[test]
fn a_list_joined_with_a_colon_is_a_place_and_a_list_joined_with_another_letter_is_not() {
    let text = concat!(
        "fn f() {\n",
        "    let a = dirs.join(\":\");\n",
        "    let b = dirs.join(\";\");\n",
        "    let c = dirs.join(&crate::os_exec::path_separator().to_string());\n",
        "    // dirs.join(\":\") in a comment\n",
        "    let d = \"dirs.join(\\\":\\\")\";\n",
        "    let e = words.join(\" : \");\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &PATH_JOIN), vec![2], "{:?}", blanked(text).0);
}

#[test]
fn a_rename_of_the_standard_library_is_a_place_and_the_same_words_in_a_comment_or_a_string_are_not() {
    let text = concat!(
        "fn f() {\n",
        "    std::fs::rename(&a, &b)?;\n",
        "    fs::rename(&c, &d).and_then(|()| std::fs::rename(&e, &g))?;\n",
        "    crate::os_fs::rename_over(&a, &b)?;\n",
        "    // std::fs::rename(&a, &b) in a comment\n",
        "    let s = \"fs::rename(\";\n",
        "    self.rename(1, name);\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &RENAME), vec![2, 3, 3], "{:?}", blanked(text).0);
}

#[test]
fn a_stand_in_for_what_a_unix_does_is_a_place_and_the_same_words_in_a_comment_a_string_or_beside_a_gate_for_a_unix_are_not() {
    let text = concat!(
        "#[cfg(not(unix))]\n",
        "fn a() {}\n",
        "fn f() {\n",
        "    // #[cfg(not(unix))] in a comment\n",
        "    let s = \"#[cfg(not(unix))]\";\n",
        "    #[cfg(not(unix))]\n",
        "    let _ = target;\n",
        "}\n",
        "#[cfg(unix)]\n",
        "fn b() {}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &NOT_UNIX), vec![1, 6], "{:?}", blanked(text).0);
}

#[test]
fn a_path_that_is_compared_with_the_root_of_a_unix_is_a_place_and_the_same_words_in_a_comment_a_string_or_a_join_are_not() {
    let text = concat!(
        "fn f(dir: &Path) {\n",
        "    if dir == Path::new(\"/\") {}\n",
        "    if dir != std::path::Path::new(\"/\") {}\n",
        "    // dir == Path::new(\"/\") in a comment\n",
        "    let s = r#\"dir != Path::new(\"/\")\"#;\n",
        "    let t = Path::new(\"/\").join(rest);\n",
        "    let u = dir.parent().unwrap_or(Path::new(\"/\"));\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &UNIX_ROOT), vec![2, 3], "{:?}", blanked(text).0);
}

#[test]
fn a_string_with_a_macs_key_glyphs_is_a_place_and_the_words_given_to_a_call_that_asks_the_key_map_a_comment_and_a_character_are_not() {
    let text = concat!(
        "fn f() {\n",
        "    let a = \"Close \\u{21e7}\\u{2318}W\";\n",
        "    let b = \"Find \u{2318}F, \u{2325}\u{2318}N\";\n",
        "    let c = keys_or(\"find\", \"\\u{2318}F\");\n",
        "    // \"\\u{2318}T\" in a comment\n",
        "    let d = '\\u{2318}';\n",
        "    let e = tip_keys(\"x\", \"\\u{21e7}\\u{2318}P\"); let f = \"\\u{2303}\\u{2318}P\";\n",
        "    let h = chord_or(\"\\u{2318}\\u{21b5}\", \"ctrl-enter\");\n",
        "    let g = \"\\u{2192} takes it\";\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &MAC_KEYS), vec![2, 3, 3, 7], "{:?}", blanked(text).0);
}

#[test]
fn a_name_of_a_macs_key_in_a_string_is_a_place_and_the_line_given_to_a_call_that_says_the_systems_own_a_comment_and_the_type_of_the_language_are_not() {
    let text = concat!(
        "fn f() {\n",
        "    let a = \"Hold Option and click\";\n",
        "    let b = \"Press Command-K, or Cmd+K\";\n",
        "    let c = system_words(\"Option as Meta\");\n",
        "    // \"Option\" in a comment\n",
        "    let d = \"Option::is_none and Option<u8> and Optional and MyOption\";\n",
        "    let e = chord_or(\"\\u{2325}\", \"alt\"); let f = \"Command key\";\n",
        "    let g: Option<u8> = None; let h = \"Command and Control\";\n",
        "}\n",
    );
    assert_eq!(found_in("src/a.rs", text, &MAC_KEY_WORDS), vec![2, 3, 3, 7], "{:?}", blanked(text).0);
}

/// The words of a string as the program has them, from the text between its quotes in the source: `\u{2019}` is the character, which is how the table of `os_words` has the line
/// (a line written with an escape is the same line, and read as raw text it matched no form).
fn unescaped(source: &str) -> String {
    let (mut out, mut chars) = (String::new(), source.chars());
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('u') if chars.clone().next() == Some('{') => {
                chars.next();
                let hex: String = chars.by_ref().take_while(|ch| *ch != '}').collect();
                out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
            }
            Some(other @ ('\\' | '\'')) => out.push(other),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[test]
fn a_line_written_with_a_unicode_escape_is_read_as_its_character() {
    assert_eq!(unescaped("Mac\\u{2019}s idle sleep"), "Mac\u{2019}s idle sleep");
    assert_eq!(unescaped("\\u{2325}-click it"), "\u{2325}-click it");
    assert_eq!(unescaped("plain, a \\\\ and a \\' stay"), "plain, a \\ and a ' stay");
    assert_eq!(unescaped("broken \\u{zz} and \\u12 and an end \\"), "broken  and \\u12 and an end \\");
}

/// A line that a place gives `system_words` has a form for Windows: the function says a line that it does not know as it was, and that would leave a Mac's word in a Windows window.
#[test]
fn every_line_that_a_place_gives_system_words_has_a_form_for_windows() {
    let (call, mut same) = ("system_words(\"", Vec::new());
    for source in program_sources(root()) {
        for (at, (line, code)) in source.text.lines().zip(source.code.lines()).enumerate() {
            if source.kept.get(at) != Some(&true) {
                continue;
            }
            for (found, _) in line.match_indices(call) {
                let words = unescaped(line[found + call.len()..].split('"').next().unwrap_or_default());
                let words = words.as_str();
                if code.as_bytes().get(found) == line.as_bytes().get(found) && crate::os_words::system_words_as(true, words) == words {
                    same.push(format!("{}:{}: `{words}` has no form for Windows (src/os_words.rs, `system_words_as`)", source.name, at + 1));
                }
            }
        }
    }
    assert!(same.is_empty(), "a line that goes through `system_words` and has no form there is said as the Mac says it:\n{}", same.join("\n"));
}

/// A call that asks the key map for a command that the key table does not have says nothing on a PC (and the Mac's words on a Mac), and nothing else would tell.
#[cfg(feature = "gui")]
#[test]
fn every_command_that_a_place_asks_the_key_map_for_is_a_row_of_the_key_table() {
    let mut unknown = Vec::new();
    for source in program_sources(root()) {
        for (at, (line, code)) in source.text.lines().zip(source.code.lines()).enumerate() {
            if source.kept.get(at) != Some(&true) {
                continue;
            }
            for call in ["keys_or(\"", "tip_keys(\""] {
                for (found, _) in line.match_indices(call) {
                    let id = line[found + call.len()..].split('"').next().unwrap_or_default();
                    if code.as_bytes().get(found) == line.as_bytes().get(found) && crate::keymap::table::row_of(id).is_none() {
                        unknown.push(format!("{}:{}: `{id}` is no command of the key table (src/keymap/table.rs)", source.name, at + 1));
                    }
                }
            }
        }
    }
    assert!(unknown.is_empty(), "a call that asks the key map for a command it does not have gets no keys:\n{}", unknown.join("\n"));
}

/// A place that gives `chord_or` the chord of a PC writes it as the key map writes a chord: one that the key map cannot read would leave a Mac's glyphs in a Windows window.
#[cfg(feature = "gui")]
#[test]
fn every_chord_that_a_place_gives_chord_or_is_one_the_key_map_can_read() {
    let mut unread = Vec::new();
    for source in program_sources(root()) {
        for (at, (line, code)) in source.text.lines().zip(source.code.lines()).enumerate() {
            if source.kept.get(at) != Some(&true) {
                continue;
            }
            for (found, _) in line.match_indices("chord_or(") {
                // The words are the second string of the call: `chord_or("<the Mac's>", "<the chord>")`.
                let Some(chord) = line[found..].split('"').nth(3) else { continue };
                if code.as_bytes().get(found) == line.as_bytes().get(found) && crate::keymap::chord::Chord::parse(chord).is_none() {
                    unread.push(format!("{}:{}: `{chord}` is no chord that the key map can read (src/keymap/chord.rs)", source.name, at + 1));
                }
            }
        }
    }
    assert!(unread.is_empty(), "a chord that the key map cannot read is left as the Mac's glyphs on a PC:\n{}", unread.join("\n"));
}

/// A place that writes the Mac's glyphs of a command's keys beside its id (`keys_or("close-pane", "⌘W")`) writes one of the chords that the table gives the command: the table is the master of
/// what a place says, and glyphs that it does not bind say a key that does nothing.
#[cfg(feature = "gui")]
#[test]
fn every_glyph_that_a_place_writes_beside_a_command_is_one_the_table_binds() {
    let mut stray = Vec::new();
    for source in program_sources(root()) {
        for (at, (line, code)) in source.text.lines().zip(source.code.lines()).enumerate() {
            if source.kept.get(at) != Some(&true) {
                continue;
            }
            for call in ["keys_or(\"", "tip_keys(\""] {
                for (found, _) in line.match_indices(call) {
                    // `keys_or("id", "glyphs")`: the pieces between the quotes are the id, the comma, and the glyphs. A call that gives the words another way is not read.
                    let mut pieces = line[found + call.len()..].split('"');
                    let (Some(id), Some(between), Some(glyphs)) = (pieces.next(), pieces.next(), pieces.next()) else { continue };
                    if between.trim() != "," || code.as_bytes().get(found) != line.as_bytes().get(found) {
                        continue;
                    }
                    let Some(row) = crate::keymap::table::row_of(id) else { continue };
                    let glyphs = unescaped(glyphs);
                    let said = crate::keymap::chord::Chord::typed(&glyphs);
                    let binds = row.default_chords().iter().filter_map(|word| crate::keymap::chord::Chord::parse(word)).any(|chord| Some(&chord) == said.as_ref());
                    if !binds {
                        stray.push(format!("{}:{}: `{glyphs}` is none of the keys that the table gives `{id}` (src/keymap/table.rs)", source.name, at + 1));
                    }
                }
            }
        }
    }
    assert!(stray.is_empty(), "a place that says keys by hand says the ones that the table binds:\n{}", stray.join("\n"));
}

/// A line that a place gives `file_words` has a form for Windows: the function says a line that it does not know as it was, and that would leave the Mac's word in a Windows window.
#[cfg(feature = "gui")]
#[test]
fn every_line_that_a_place_gives_file_words_has_a_form_for_windows() {
    let (call, mut same) = ("file_words(\"", Vec::new());
    for source in program_sources(root()) {
        for (at, (line, code)) in source.text.lines().zip(source.code.lines()).enumerate() {
            if source.kept.get(at) != Some(&true) {
                continue;
            }
            for (found, _) in line.match_indices(call) {
                let words = line[found + call.len()..].split('"').next().unwrap_or_default();
                if code.as_bytes().get(found) == line.as_bytes().get(found) && crate::os_words::file_words_as(true, words) == words {
                    same.push(format!("{}:{}: `{words}` has no form for Windows (src/os_words.rs, `file_words_as`)", source.name, at + 1));
                }
            }
        }
    }
    assert!(same.is_empty(), "a line that goes through `file_words` and has no form there is said as the Mac says it:\n{}", same.join("\n"));
}

/// b2731: the header of the module counts the kinds of place that it has tables for, in words (it said twelve when the table of a Mac's key words made thirteen), and says what each of the
/// last three reads. A table that is added is a kind that the header has to name, so the number is read from the header and not remembered.
#[test]
fn the_header_of_the_module_counts_its_kinds_of_place_as_the_tables_do_and_names_the_kinds_that_are_read_in_strings() {
    const NUMBERS: [&str; 17] =
        ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve", "Thirteen", "Fourteen", "Fifteen", "Sixteen"];
    let source = fs::read_to_string(root().join("src/win_rules.rs")).expect("src/win_rules.rs");
    let header = source.lines().take_while(|line| line.starts_with("//!")).map(|line| line.trim_start_matches("//!").trim()).collect::<Vec<_>>().join(" ");
    let counted = NUMBERS[TABLES.len()];
    assert!(header.contains(&format!("{counted} kinds of place")), "the header does not say `{counted} kinds of place`, and the module has {} tables", TABLES.len());
    for (kind, table) in [("Cmd", &MAC_KEY_WORDS), ("Finder", &FILE_MANAGER_WORDS), ("glyphs", &MAC_KEYS), ("this Mac", &MAC_COMPUTER_WORDS)] {
        assert!(header.contains(kind), "the header does not name the kind of place of `{}`: it has no word `{kind}`", table.what);
    }
    assert!(header.contains("os_words::system_words"), "the header does not say what a line that names a Mac's modifier keys is given to");
}
