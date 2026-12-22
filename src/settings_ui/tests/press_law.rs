//! The law of a press that does something. Where a control of the settings, of the update card or of a Thread acts, it says its work in ITS OWN place: it asks once, in
//! the row, the card or the sheet where it was pressed and nowhere else; while it works its label or its row says so; and where it did not work it says why, where the
//! person is looking, until the next press. One table lists the controls that act, with what each one does of that, and the tests read the table against the sources and
//! against the words of the window: the table is whole (every event of the settings is a press with a row, a door, or a thing that the page tells; every control that asks
//! has a row), its words are words of the window (rows of the Russian table), and a line that says a failure carries its cause. A fault that is known and left open is a row
//! of its own (`Fails::Open`), so that it stands in the table with its reason and the count of them can only go down. Nothing of a look is pinned: no size,
//! no colour, no sentence beyond the keys of the table.

use std::collections::BTreeSet;
use std::path::Path;

/// Where a press asks, once, before it does what is not undone.
#[derive(Clone, Copy)]
enum Asks {
    /// It asks nothing: what it does costs nothing, is put back by pressing again, or only types a line for the person to run.
    Nothing,
    /// The row of the control asks (a second press, or a line under it) and nothing else does: the name is what the page keeps of the question.
    InRow(&'static str),
    /// A card of the page asks, in the place where the page puts such a card: the name is the page's own.
    OnCard(&'static str),
    /// A sheet, or the pane in front of the first window, asks where only that window knows what the act ends: the page asks nothing of its own.
    InFirstWindow(&'static str),
}

/// What the control shows in its own place while the work goes on.
#[derive(Clone, Copy)]
enum Works {
    /// The act is over in the frame that it was pressed in (a copy, a write of the settings file, a door that opens): there is no time to show, and the words say which.
    Over(&'static str),
    /// The label of the control, or the line of its row, says these words (a row of the words table).
    Words(&'static str),
    /// The state of the row, as the page keeps it (a name that stands in the sources).
    Row(&'static str),
}

/// What it says when it did not work.
#[derive(Clone, Copy)]
enum Fails {
    /// It cannot fail, and why.
    Cannot(&'static str),
    /// A line of the words that carries the cause, where the person pressed, until the next press (a row of the words table, with a hole for the cause).
    Why(&'static str),
    /// The row keeps the words of the failure in its own state (a name that stands in the sources).
    Row(&'static str),
    /// The act opens a tab, a sheet or a window in front of the person, and that says it in its own words.
    Opened(&'static str),
    /// A fault that is known and left open: where it is said now.
    Open(&'static str),
}

/// One control that acts.
struct Press {
    /// Its probe name, or the front of a family of them (`updates-update-` for `updates-update-KEY`); for a control of the first window, or for a kind of control, a label.
    probe: &'static str,
    /// Whether the sources hold the probe: a label of the first window's own, or a kind of control, is not held.
    held: bool,
    asks: Asks,
    works: Works,
    fails: Fails,
}

const fn press(probe: &'static str, asks: Asks, works: Works, fails: Fails) -> Press {
    Press { probe, held: true, asks, works, fails }
}

const fn label(probe: &'static str, asks: Asks, works: Works, fails: Fails) -> Press {
    Press { probe, held: false, asks, works, fails }
}

use Asks::{InFirstWindow, InRow, Nothing, OnCard};
use Fails::{Cannot, Opened, Why};
use Works::{Over, Words};

const CLIPBOARD: &str = "the words are put on the clipboard in the frame of the press";
const WRITE: &str = "the choice is written and takes effect in the frame of the press";
const NO_WAY: &str = "a write to the clipboard has no way to fail";

/// The controls that act: the Updates and About pages, Diagnostics, the pages of the agents, the tools, the computers, the plugins, the pages that write the settings, the
/// sheet that takes Cursio off the Mac, and the buttons of the Thread's cards and of the palette that act on the app.
const TABLE: &[Press] = &[
    // ---- Updates and About
    press("general-check-now", Nothing, Words("Checking\u{2026}"), Fails::Row("Says::Offline")),
    press("update-all", Nothing, Words("Updating\u{2026}"), Fails::Row("Says::Failed")),
    press("updates-update-", Nothing, Words("Updating\u{2026}"), Fails::Row("Says::Failed")),
    press("about-update", Nothing, Works::Row("Says::Updating"), Why("The update stopped: {why}")),
    press("updates-restart-cursio", InFirstWindow("Restart anyway"), Works::Row("Says::Updating"), Why("The update stopped: {why}")),
    press("about-server-end", InRow("End::Asking"), Words("Ending the panes\u{2026}"), Fails::Row("end_failed")),
    press("updates-copy-", Nothing, Over(CLIPBOARD), Cannot(NO_WAY)),
    press("about-copy-", Nothing, Over(CLIPBOARD), Cannot(NO_WAY)),
    press("about-update-show", Nothing, Over("Finder opens in the frame of the press"), Fails::Open("a file that is gone is shown to nobody and said nowhere")),
    // ---- Diagnostics
    press("diagnostics-report-preview", Nothing, Over("the report is read once and its card opens in the frame of the press"), Cannot("it only shows what the last look found, with nothing in it that is the person's own")),
    press("diagnostics-copy-report", Nothing, Over(CLIPBOARD), Cannot(NO_WAY)),
    press(
        "diagnostics-fix-",
        Nothing,
        Over("a line is copied, a page opens or a folder is shown in the frame of the press"),
        Opened("the sheet that sets agents up asks before it writes and says in its own lines what came of it"),
    ),
    press("diagnostics-storage-remove-old", Nothing, Words("Removing\u{2026}"), Why("Old versions were not removed: {why}")),
    press("diagnostics-check-again", Nothing, Words("Looking\u{2026}"), Cannot("it only reads what is on this Mac and shows what it found")),
    press("diagnostics-reset-sizes", InRow("diagnostics.asked"), Over("the sizes go back in the frame of the second press"), Cannot("nothing is written but the layout of the window")),
    press("diagnostics-forget-answers", InRow("diagnostics.asked"), Over("the answers are taken back in the frame of the second press"), Cannot("nothing is written but the kept answers")),
    // ---- Notifications, Permissions, General, Appearance
    press("notify-test", Nothing, Over("the notification is told in the frame of the press"), Cannot("the row says beforehand what a press does, with banners on or off")),
    press("play-sound-", Nothing, Over("the sound plays in the frame of the press"), Cannot("a tone is a file of the app's own that is played and nothing else")),
    press("allow-voice", Nothing, Over("the system asks in its own sheet, in front of the person"), Fails::Row("speech::Access::Refused")),
    press("import-theme", Nothing, Over("the file panel opens, and the look is worn when a file is chosen"), Why("Couldn\u{2019}t import a theme: {why}")),
    label("choice or switch", Nothing, Over(WRITE), Fails::Row("self.fail(")),
    // ---- Agents, accounts and tools
    press("agent-page-hooks-set-up", Nothing, Words("Setting up\u{2026}"), Fails::Row("tools_said")),
    press("agent-page-hooks-take-out", InRow("agent-page-hooks-take-out-sure"), Words("Taking out\u{2026}"), Fails::Row("tools_said")),
    press("agent-page-sign-in", Nothing, Over("the first window comes forward with the tab that runs the agent's own sign-in"), Opened("the tab says why in the agent's own words")),
    press("agent-page-allowed", Nothing, Over("the line leaves the list in the frame of the press"), Cannot("what is forgotten is a line of the window's own list")),
    press("tools-give", Nothing, Works::Row("tools_busy"), Fails::Row("tools_said")),
    press("region-now", Nothing, Over("the first window comes forward and draws the frame at once"), Opened("the page says what is missing under Also the screen")),
    press("accounts-sign-out-", InRow("Step::Sure"), Words("Signing out\u{2026}"), Why("It could not be asked from here: {why}. The line is typed in a new tab. {then}")),
    // ---- Computers
    press("connect-machine-", Nothing, Works::Row("self.asking(name)"), Fails::Row("there_said")),
    press("install-machine-", Nothing, Works::Row("there_busy"), Fails::Row("there_said")),
    press("setup-machine-", Nothing, Over("the first window comes forward with the tab that types the line"), Opened("the tab runs the line, and the page asks the Computer again when it ends")),
    press("forward-set-up-", Nothing, Over("the first window comes forward with the tab that types the line"), Opened("the tab runs the line, and only that forward is asked to try again when it ends")),
    press("reconnect-machine-", Nothing, Works::Row("Updating::Reconnecting"), Fails::Row("Reconnect::Failed")),
    press("forget-machine", Nothing, Over(WRITE), Fails::Row("self.fail(")),
    // ---- Schedules, Keyboard, Terminal, Projects, Browser
    press("schedule-run-now", Nothing, Works::Row("said.wrong"), Fails::Row("said.wrong")),
    press("schedule-delete", InRow("asking"), Over(WRITE), Fails::Row("self.fail(")),
    press("schedule-form-discard", InRow("Discard what you typed?"), Over("what was typed is put away in the frame of the press"), Cannot("putting away what was typed has no way to fail")),
    press("key-restore-all", InRow("restore_asked"), Over(WRITE), Fails::Row("self.fail(")),
    press("import-terminal", InFirstWindow("Import from another terminal"), Over("the first window comes forward with the sheet"), Opened("the sheet says why in its own lines")),
    press("terminal-padding-reset", Nothing, Over(WRITE), Fails::Row("self.fail(")),
    press("your-project-remove", InRow("yours.asking"), Over(WRITE), Fails::Row("self.fail(")),
    press("project-folder-remove-yes-", InRow("more.removing"), Over("the folder is taken out of the project in the frame of the second press"), Fails::Row("more.said")),
    press("catalogue-remove-", InRow("self.catalogue.sure"), Over(WRITE), Fails::Row("self.fail(")),
    press("settings-browser-reset", InRow("self.browser.sure"), Over("the profile is taken away in the frame of the second press"), Why("the profile could not be removed: {}")),
    // ---- The Library of the Customize page
    press("library-remove-", OnCard("library.preview"), Works::Row("self.library.working"), Fails::Row("library.said")),
    press("agents-find-", Nothing, Words("Reading the list\u{2026}"), Cannot("a list that cannot be read is told as one that has fewer lines")),
    // ---- Plugins
    press("plugin-reload-btn", Nothing, Works::Row("PluginStatus::Building"), Fails::Row("PluginStatus::Failed")),
    press("plugins-check-updates-btn", Nothing, Words("Checking\u{2026}"), Fails::Row("plugins-progress")),
    press("plugin-confirm", OnCard("plugin_confirm"), Works::Row("PluginStatus::Building"), Fails::Row("PluginStatus::Failed")),
    press("plugin-remove-confirm", OnCard("plugin_ask_remove"), Words("Removing\u{2026}"), Why("The plugin was not removed: {why}")),
    press("plugin-logs-btn", Nothing, Over("Finder opens in the frame of the press"), Fails::Open("a log that is not there yet is said by a pill of the first window only")),
    press("plugin-change-btn", Nothing, Over("the folder is copied away from the window's thread, and the first window comes forward with the new Thread when it is done"), Opened("the first window says what went wrong in a message with the plugin's name")),
    // ---- The sheet that takes Cursio off the Mac
    press("leave-go", OnCard("leave_start"), Works::Row("sheet.leaving"), Fails::Row("last_failed")),
    // ---- The first window: the cards of the Thread, and the commands of the palette that act on the app
    label("Stop", Nothing, Words("Stopping\u{2026}"), Why("It did not stop: {why}")),
    label("Reconnect now", Nothing, Words("Reconnecting to {machine}\u{2026}"), Why("Cannot reconnect to {machine}: {short}.")),
    label("Import Thread", Nothing, Over("a file panel opens, and the Thread opens when the file is read"), Why("{file} was not imported: {why}")),
    label("Install the cursio command", Nothing, Over("the link is made in the frame of the press and a notice says what was done"), Fails::Open("a window of a Computer comes back with nothing said")),
    label("Open settings file", Nothing, Over("the editor opens in the frame of the press"), Fails::Open("an editor that is not there is said in the log only")),
];

/// What a variant of `SettingsEvent` is.
enum Door {
    /// A press that acts: the rows of the table that say what it does of the law.
    Acts(&'static [&'static str]),
    /// A door: it only opens a place (a page, a file, a tab, a sheet) and has no work to show.
    Opens,
    /// The page tells the window something that no press of a person asked for: a setting that changed, a key that is being recorded, a look that is tried.
    Tells,
}

const SETTING: &[&str] = &["choice or switch"];

/// Every variant of `SettingsEvent`, as what it is. A new variant is a decision: it is put here, and where it acts it has a row in `TABLE`.
const DOORS: &[(&str, Door)] = &[
    ("Pick", Door::Acts(SETTING)),
    ("OpenFile", Door::Opens),
    ("Recording", Door::Tells),
    ("RailMiddle", Door::Acts(SETTING)),
    ("AllowVoice", Door::Acts(&["allow-voice"])),
    ("OpenMachine", Door::Opens),
    ("PointAtScreen", Door::Acts(&["region-now"])),
    ("Close", Door::Opens),
    ("ReconnectMachine", Door::Acts(&["reconnect-machine-"])),
    ("StartChat", Door::Acts(&["agent-page-sign-in"])),
    ("TypeInNewTab", Door::Opens),
    ("Import", Door::Acts(&["import-terminal"])),
    ("Plugin", Door::Acts(&["plugin-reload-btn", "plugins-check-updates-btn", "plugin-confirm", "plugin-remove-confirm", "plugin-logs-btn", "plugin-change-btn"])),
    ("PickForProject", Door::Acts(SETTING)),
    ("ResetForProject", Door::Acts(SETTING)),
    ("CustomizeButtons", Door::Opens),
    ("CheckForUpdates", Door::Acts(&["general-check-now"])),
    ("UpdateAgent", Door::Acts(&["updates-update-"])),
    ("OpenPath", Door::Opens),
    ("Show", Door::Opens),
    ("OpenCustomize", Door::Opens),
    ("EditLook", Door::Opens),
    ("TrustedLinksChanged", Door::Tells),
    ("UsageMonth", Door::Tells),
    ("QuitAndEnd", Door::Acts(&["leave-go"])),
    ("TryLook", Door::Tells),
    ("OpenAgentSheet", Door::Opens),
    ("OpenCustomizeFor", Door::Opens),
    ("TestNotification", Door::Acts(&["notify-test"])),
    ("PlayTone", Door::Acts(&["play-sound-"])),
    ("NewLook", Door::Opens),
    ("ChooseScene", Door::Opens),
    ("ForgetAllowed", Door::Acts(&["agent-page-allowed"])),
    ("UpdateAll", Door::Acts(&["update-all"])),
    ("OpenRun", Door::Opens),
    ("UpdateFromWindow", Door::Acts(&["about-update", "updates-restart-cursio"])),
    ("ResetWindowSizes", Door::Acts(&["diagnostics-reset-sizes"])),
    ("ForgetSavedAnswers", Door::Acts(&["diagnostics-forget-answers"])),
    ("LookAgain", Door::Tells),
    ("SetUpComputer", Door::Acts(&["setup-machine-"])),
    ("SetUpForward", Door::Acts(&["forward-set-up-"])),
    ("ReadVersionsAgain", Door::Tells),
    ("EndAndOpenAgain", Door::Acts(&["about-server-end"])),
    // An Undo of the strip or of the tray of changes (`changed.rs`) writes the values that a choice had before back by the save that every choice goes through, as `Reset to general` does:
    // it is over in the frame of the press, the strip says `Undone`, and where the writer refuses it says `{name} was not undone: {why}` there and the page says it under its head.
    ("Restore", Door::Acts(SETTING)),
    // The row `Import theme` hands the colours of the file that was chosen to the first window, which opens them to be looked at before anything is kept (`theme_import.rs`): nothing is written or picked by the event.
    ("ReviewLook", Door::Opens),
    // The row `Add another agent` of General opens the first steps over the first window and changes nothing itself: what the steps do is done by their own review, and told there.
    ("OpenSetup", Door::Opens),
];

/// The files of the settings that put a question into a control (`destructive_button`: the red control that asks once, in its place) and the rows of the table that say what each
/// of those controls does of the law. A new file that asks is added here with its row, so that a question is never put somewhere that the table does not know.
const ASKERS: &[(&str, &[&str])] = &[
    ("settings_ui/agent_page/cursio.rs", &["agent-page-hooks-take-out"]),
    ("settings_ui/browser_card.rs", &["settings-browser-reset"]),
    ("settings_ui/catalogue_page.rs", &["catalogue-remove-"]),
    ("settings_ui/diagnostics_page.rs", &["diagnostics-reset-sizes", "diagnostics-forget-answers"]),
    ("settings_ui/keyboard_page.rs", &["key-restore-all"]),
    ("settings_ui/leave.rs", &["leave-go"]),
    ("settings_ui/library_page.rs", &["library-remove-"]),
    ("settings_ui/more_folders.rs", &["project-folder-remove-yes-"]),
    ("settings_ui/schedule_form/view.rs", &["schedule-form-discard"]),
    ("settings_ui/schedules.rs", &["schedule-delete"]),
    ("settings_ui/updates_page.rs", &["about-server-end"]),
    ("settings_ui/your_projects_remove.rs", &["your-project-remove"]),
];

/// The words that name a cause in a line that says a failure.
const CAUSE: [&str; 8] = ["{why}", "{cause}", "{problem}", "{error}", "{reason}", "{said}", "{short}", "{}"];

/// How many controls may stand with a known fault. The number only goes down: a new fault is mended, or is said to a person, and is not added here.
const OPEN_AT_MOST: usize = 4;

fn root() -> &'static Path {
    crate::testkit::tree::root()
}

/// A source file up to its test module.
fn live_text(text: &str) -> String {
    text.split("\n#[cfg(test)]\nmod tests {").next().unwrap_or_default().to_string()
}

/// The sources of the settings and of the shell that answers them, without their tests.
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, base: &Path, into: &mut Vec<(String, String)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).expect("a folder of the sources").map(|entry| entry.expect("an entry of the folder").path()).collect();
        entries.sort();
        for path in entries {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string();
            if path.is_dir() {
                if !matches!(name.as_str(), "tests" | "window_tests") {
                    walk(&path, base, into);
                }
            } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
                let shown = path.strip_prefix(base).expect("under the sources").to_string_lossy().replace('\\', "/");
                into.push((shown, live_text(&std::fs::read_to_string(&path).expect("a source file"))));
            }
        }
    }
    let base = root().join("src");
    let mut files = Vec::new();
    for file in ["settings_ui.rs", "shell.rs"] {
        files.push((file.to_string(), live_text(&std::fs::read_to_string(base.join(file)).expect("a source"))));
    }
    for folder in ["settings_ui", "shell"] {
        if base.join(folder).is_dir() {
            walk(&base.join(folder), &base, &mut files);
        }
    }
    files
}

/// The English keys of the Russian table: a line of the window has a row there (the words test holds that every `tr!` has one).
fn shipped_words() -> BTreeSet<String> {
    let table = std::fs::read_to_string(root().join("i18n/ru.tsv")).expect("the Russian table");
    table.lines().filter_map(|line| line.split('\t').next()).map(str::to_string).collect()
}

/// The names of the variants of `SettingsEvent`.
fn event_variants() -> BTreeSet<String> {
    let text = std::fs::read_to_string(root().join("src/settings_ui.rs")).expect("the settings source");
    let start = text.find("pub enum SettingsEvent {").expect("the events of the settings");
    let body = &text[start..];
    let body = &body[..body.find("\n}\n").expect("the end of the events")];
    body.lines()
        .filter_map(|line| {
            let line = line.strip_prefix("    ")?;
            let name: String = line.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            (line.chars().next()?.is_ascii_uppercase() && !name.is_empty()).then_some(name)
        })
        .collect()
}

fn row(probe: &str) -> &'static Press {
    TABLE.iter().find(|press| press.probe == probe).unwrap_or_else(|| panic!("{probe} has no row in TABLE"))
}

#[test]
fn every_event_of_the_settings_is_a_press_with_a_row_a_door_or_a_thing_the_page_tells() {
    let variants = event_variants();
    let listed: BTreeSet<String> = DOORS.iter().map(|(name, _)| name.to_string()).collect();
    let missing: Vec<&String> = variants.difference(&listed).collect();
    assert!(missing.is_empty(), "{missing:?} are events of the settings that DOORS does not know: say what each one is, and where it acts give it a row in TABLE");
    let stale: Vec<&String> = listed.difference(&variants).collect();
    assert!(stale.is_empty(), "{stale:?} are in DOORS and are not events of the settings any more");
    for (name, door) in DOORS {
        if let Door::Acts(rows) = door {
            assert!(!rows.is_empty(), "{name} acts and names no row");
            for probe in *rows {
                row(probe);
            }
        }
    }
}

#[test]
fn every_press_that_acts_has_a_working_state_and_a_failure_that_names_why() {
    let words = shipped_words();
    let files = sources();
    let held = |name: &str| files.iter().any(|(_, text)| text.contains(name));
    let said = |key: &str, what: &str| assert!(words.contains(key), "{what}: {key:?} is no row of the Russian table, so it is no line of the window");
    let long_enough = |reason: &str, what: &str| assert!(reason.split_whitespace().count() >= 4, "{what}: a reason is said in words, not in a name");
    let mut seen = BTreeSet::new();
    let mut open = 0;
    for press in TABLE {
        let at = press.probe;
        assert!(seen.insert(at), "{at} stands twice in TABLE");
        if press.held {
            assert!(held(at), "{at}: no control of the sources has this name");
        }
        match press.asks {
            Asks::Nothing => {}
            Asks::InRow(name) | Asks::OnCard(name) | Asks::InFirstWindow(name) => assert!(held(name), "{at}: what asks, `{name}`, is in no source"),
        }
        match press.works {
            Works::Over(reason) => long_enough(reason, at),
            Works::Words(key) => said(key, at),
            Works::Row(name) => assert!(held(name), "{at}: the state `{name}` is in no source"),
        }
        match press.fails {
            Fails::Cannot(reason) | Fails::Opened(reason) => long_enough(reason, at),
            Fails::Open(reason) => {
                long_enough(reason, at);
                open += 1;
            }
            Fails::Why(key) => {
                said(key, at);
                assert!(CAUSE.iter().any(|hole| key.contains(hole)), "{at}: {key:?} names no cause: a failure says why");
            }
            Fails::Row(name) => assert!(held(name), "{at}: the state `{name}` is in no source"),
        }
    }
    assert!(open <= OPEN_AT_MOST, "{open} controls stand with a known fault: mend one, or say it to a person, before another is added");
}

#[test]
fn a_control_that_asks_is_a_row_that_says_where_it_asks_once() {
    let files = sources();
    let asking: BTreeSet<&str> = files
        .iter()
        .filter(|(_, text)| text.contains("destructive_button("))
        .map(|(name, _)| name.as_str())
        .collect();
    let listed: BTreeSet<&str> = ASKERS.iter().map(|(file, _)| *file).collect();
    assert_eq!(asking, listed, "a file puts a question into a control and ASKERS does not say so (or the other way round): the question needs a row in TABLE that says where it asks");
    for (file, rows) in ASKERS {
        for probe in *rows {
            let press = row(probe);
            assert!(!matches!(press.asks, Asks::Nothing), "{file}: {probe} asks, and its row says it asks nothing");
        }
    }
}
