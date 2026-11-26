//! The keys of the pack "the rail and the tabs" (`build117`): what an empty file says, what the file's words give, that a wrong word costs
//! the key and not the file, the line of the template where a person finds the key, the row of `docs/REFERENCE.md` that tells it and what the
//! settings write for it. A key of this pack is added here with its tests, the way `agents_told_tests.rs` holds the keys of build105.
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// `text` as the config file of a folder of its own, read the way the window reads it.
fn load(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = kit::folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let read = Config::load_from(&path);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file is not touched by being read");
    let _ = std::fs::remove_dir_all(&dir);
    read
}

/// The template's own line for a flat key with its `# ` taken off, as a person uncomments it: it must be one line and parse.
fn template_line(key: &str) -> String {
    let lines: Vec<String> =
        TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} = "))).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(lines.len(), 1, "the template has one line for {key}");
    lines.concat()
}

/// A flat key stands among the keys before the first table of the template, where a line that is uncommented is a key of the file and
/// not one of a table.
fn before_the_first_table(key: &str) {
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    let at = TEMPLATE.lines().position(|line| line.starts_with(&format!("# {key} = "))).unwrap();
    assert!(at < first_table, "{key} stands before the first table of the template");
}

/// The row of the top table of the reference that is the key's own.
fn reference_row(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for {key}"))
}

/// A pick of a flat switch writes one key at the top of the file, on the template, on a file with tables above, on one that has the
/// person's own agents and on an empty one; turned off again it is the same line and not a new one.
fn a_flat_switch_is_written_at_the_top(key: &'static str, pick: fn(bool) -> Pick, read: fn(&Config) -> bool) {
    assert_eq!(pick(true).changes(), [Change::Set { table: "", key, value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &pick(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(read(&config), "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with(&format!("{key} = true"))), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        let off = apply(&on, &pick(false).changes()).unwrap();
        assert!(!read(&Config::parse(&off).unwrap()), "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with(key)).count(), 1, "{off}");
    }
}

/// A flat switch that is off until the file says on: an empty file, the defaults, the words of the file, a word that is not a switch, the
/// template's line.
fn a_flat_switch_is_off_until_it_is_turned_on(key: &'static str, read: fn(&Config) -> bool) {
    a_flat_switch_is_off_here_and_the_template_says(key, read, false);
}

/// The same for a switch whose line of the template is the word of a person's own window, which is on (`activity_default_tests`): the window that is held here is a script's, which is
/// where a switch is still off until the file says on.
fn a_flat_switch_is_off_here_and_the_template_says(key: &'static str, read: fn(&Config) -> bool, template_says: bool) {
    let _script = OwnWindow::scripted();
    assert!(!read(&Config::default()), "{key} is off by default");
    assert!(!read(&Config::parse("").unwrap()), "{key} is off in an empty file");
    assert!(read(&Config::parse(&format!("{key} = true")).unwrap()));
    assert!(!read(&Config::parse(&format!("{key} = false")).unwrap()));
    assert!(Config::parse(&format!("{key} = \"yes\"")).is_err(), "a word that is not a switch is refused by the strict reader, not read as on");
    assert_eq!(read(&Config::parse(&template_line(key)).unwrap()), template_says, "the template's line is the word of a person's own window");
    before_the_first_table(key);
}

/// A word that is not a switch costs the key and not the file: the key has its default, the rest is used, one line says where the mistake is.
fn a_wrong_word_costs_the_key_and_not_the_file(key: &str, read: fn(&Config) -> bool) {
    // The default of the key that is wrong is the one of the window that is held: a script's, which is the old one (`activity_default_tests` holds a person's own).
    let _script = OwnWindow::scripted();
    let text = format!("tabs = \"vertical\"\n{key} = \"always\"\nglass = true\n");
    let (config, problem) = load(&format!("rex-rail-bad-{key}"), &text);
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains(key) && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert!(!read(&config), "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

// ---- t1: activity_idle ----------------------------------------------------------------------------------------------------------------------

#[test]
fn activity_idle_is_off_until_the_person_turns_it_on() {
    a_flat_switch_is_off_until_it_is_turned_on("activity_idle", |config| config.activity_idle);
}

#[test]
fn the_switch_for_idle_processes_is_a_key_at_the_top_that_the_settings_write() {
    a_flat_switch_is_written_at_the_top("activity_idle", Pick::ActivityIdle, |config| config.activity_idle);
}

#[test]
fn a_wrong_word_for_activity_idle_costs_that_key_and_not_the_file() {
    a_wrong_word_costs_the_key_and_not_the_file("activity_idle", |config| config.activity_idle);
}

#[test]
fn the_reference_tells_activity_idle() {
    let row = reference_row("activity_idle");
    // Mended to the new fact by design36 (his A762, rule 8): the row said "the eye at the top of the vertical tabs"; the button is a funnel at the foot of them now.
    for word in ["`false`", "the funnel at the foot", "no agent", "3 seconds", "however quiet", "until you have seen the tab", "clicked its row", "not when it closes", "Settings, Rail", "`Enable idle processes in activity`"] {
        assert!(row.contains(word), "the row of activity_idle does not say {word}: {row}");
    }
}

// ---- t2: activity_each_process ----------------------------------------------------------------------------------------------------------------

#[test]
fn activity_each_process_is_off_until_the_person_turns_it_on() {
    // Mended to the new fact (his b4160): off is what a window that a script drives and a unit test have; a person's own window has it on until the file says, and the template's line is that word.
    a_flat_switch_is_off_here_and_the_template_says("activity_each_process", |config| config.activity_each_process, true);
}

#[test]
fn the_switch_for_each_process_is_a_key_at_the_top_that_the_settings_write() {
    a_flat_switch_is_written_at_the_top("activity_each_process", Pick::ActivityEachProcess, |config| config.activity_each_process);
}

#[test]
fn a_wrong_word_for_activity_each_process_costs_that_key_and_not_the_file() {
    a_wrong_word_costs_the_key_and_not_the_file("activity_each_process", |config| config.activity_each_process);
}

#[test]
fn the_two_switches_of_the_list_of_what_goes_on_are_two_keys_that_do_not_know_each_other() {
    let both = Config::parse("activity_idle = true\nactivity_each_process = false\n").unwrap();
    assert!(both.activity_idle && !both.activity_each_process);
    let other = Config::parse("activity_each_process = true\n").unwrap();
    assert!(other.activity_each_process && !other.activity_idle);
    // One pick writes one key and leaves the other where it was.
    let start = "activity_idle = true\n";
    let written = apply(start, &Pick::ActivityEachProcess(true).changes()).unwrap();
    let config = Config::parse(&written).unwrap();
    assert!(config.activity_idle && config.activity_each_process, "{written}");
}

#[test]
fn the_reference_tells_activity_each_process() {
    let row = reference_row("activity_each_process");
    // Mended to the new fact by design36 (his A762, rule 8): "the eye at the top of the vertical tabs" is the funnel at the foot of them, and "the eye off" is "the funnel not lit".
    // And to the new default (his b4160): the cell is `true`, the word of a person's own window, and the row still says the `false` that a file or a script's window has.
    assert!(row.starts_with("| `activity_each_process` | `true` |"), "{row}");
    for word in ["`false`", "the funnel at the foot", "more than one pane is busy", "one quiet line under it for each busy pane", "gives that pane the keyboard", "one row as ever", "the full list", "Settings, Rail", "`Enable each process in tabs`"] {
        assert!(row.contains(word), "the row of activity_each_process does not say {word}: {row}");
    }
}

// ---- t3: tab_icon_colour ----------------------------------------------------------------------------------------------------------------------

#[test]
fn tab_icon_colour_is_always_until_the_person_picks_another_and_the_four_words_are_read() {
    use TabIconColour::*;
    assert_eq!(Config::default().tab_icon_colour, Always);
    assert_eq!(Config::parse("").unwrap().tab_icon_colour, Always, "an empty file shows every colour as it always did");
    for (word, want) in [("always", Always), ("active_panes", ActivePanes), ("active_tabs", ActiveTabs), ("never", Never)] {
        assert_eq!(Config::parse(&format!("tab_icon_colour = \"{word}\"")).unwrap().tab_icon_colour, want, "{word}");
        assert_eq!(want.word(), word, "the word that is written is the word that is read");
    }
    assert!(Config::parse("tab_icon_colour = \"sometimes\"").is_err(), "a word that is none of the four is refused by the strict reader");
    assert!(Config::parse("tab_icon_colour = true").is_err(), "a switch is not one of the four");
    assert_eq!(Config::parse(&template_line("tab_icon_colour")).unwrap().tab_icon_colour, Always, "the template's line is the default");
    before_the_first_table("tab_icon_colour");
}

#[test]
fn a_wrong_word_for_tab_icon_colour_costs_that_key_and_not_the_file() {
    let (config, problem) = load("rex-rail-bad-tab-icon-colour", "tabs = \"vertical\"\ntab_icon_colour = \"sometimes\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("tab_icon_colour") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.tab_icon_colour, TabIconColour::Always, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_a_tab_icon_colour_writes_one_key_at_the_top_whatever_the_file_has() {
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for colour in [TabIconColour::Always, TabIconColour::ActivePanes, TabIconColour::ActiveTabs, TabIconColour::Never] {
        let pick = Pick::TabIconColour(colour);
        assert_eq!(pick.changes(), [Change::Set { table: "", key: "tab_icon_colour", value: Setting::Text(colour.word().to_string()) }]);
        for start in [TEMPLATE, own_agents, ""] {
            let written = apply(start, &pick.changes()).unwrap();
            let config = Config::parse(&written).unwrap();
            assert_eq!(config.tab_icon_colour, colour, "{written}");
            let line = format!("tab_icon_colour = \"{}\"", colour.word());
            assert!(written.lines().take_while(|line| !line.starts_with('[')).any(|found| found == line), "{written}");
            assert_eq!(written.lines().filter(|found| found.starts_with("tab_icon_colour")).count(), 1, "{written}");
            assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{written}");
        }
    }
}

#[test]
fn the_reference_tells_tab_icon_colour() {
    let row = reference_row("tab_icon_colour");
    for word in ["`\"always\"`", "`active_panes`", "`active_tabs`", "`never`", "the strip", "the list of tabs", "the overview", "`agent_icons`", "`plain` has no colour to take away", "muted grey", "Settings, Appearance"] {
        assert!(row.contains(word), "the row of tab_icon_colour does not say {word}: {row}");
    }
}

// ---- t4: tabs_fill ----------------------------------------------------------------------------------------------------------------------------

#[test]
fn tabs_fill_is_off_until_the_person_turns_it_on() {
    a_flat_switch_is_off_until_it_is_turned_on("tabs_fill", |config| config.tabs_fill);
}

#[test]
fn the_switch_for_the_strip_is_a_key_at_the_top_that_the_settings_write() {
    a_flat_switch_is_written_at_the_top("tabs_fill", Pick::TabsFill, |config| config.tabs_fill);
}

#[test]
fn a_wrong_word_for_tabs_fill_costs_that_key_and_not_the_file() {
    a_wrong_word_costs_the_key_and_not_the_file("tabs_fill", |config| config.tabs_fill);
}

#[test]
fn the_reference_tells_tabs_fill() {
    let row = reference_row("tabs_fill");
    for word in ["`false`", "stretch", "all of one width", "120 points", "200 points", "24 points are kept free", "the plus stays after the last tab", "no close button is taken away", "being renamed", "in cells as it always was", "gap as wide as the others", "not changed by it", "Settings, Rail", "`Fill the strip`"] {
        assert!(row.contains(word), "the row of tabs_fill does not say {word}: {row}");
    }
}

// ---- t5: shell_icons --------------------------------------------------------------------------------------------------------------------------

#[test]
fn shell_icons_are_drawn_until_the_person_says_plain_or_themed_and_the_three_words_are_read() {
    use ShellIcons::*;
    assert_eq!(Config::default().shell_icons, Drawn);
    assert_eq!(Config::parse("").unwrap().shell_icons, Drawn, "an empty file draws the programs as it always did");
    for (word, want) in [("drawn", Drawn), ("plain", Plain), ("themed", Themed)] {
        assert_eq!(Config::parse(&format!("shell_icons = \"{word}\"")).unwrap().shell_icons, want, "{word}");
        assert_eq!(want.word(), word, "the word that is written is the word that is read");
    }
    assert!(Config::parse("shell_icons = \"quiet\"").is_err(), "a word that is none of them is refused by the strict reader");
    assert!(Config::parse("shell_icons = true").is_err(), "a switch is not one of the three");
    assert_eq!(Config::parse(&template_line("shell_icons")).unwrap().shell_icons, Drawn, "the template's line is the default");
    before_the_first_table("shell_icons");
}

#[test]
fn a_wrong_word_for_shell_icons_costs_that_key_and_not_the_file() {
    let (config, problem) = load("rex-rail-bad-shell-icons", "tabs = \"vertical\"\nshell_icons = \"quiet\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("shell_icons") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.shell_icons, ShellIcons::Drawn, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_shell_icons_writes_one_key_at_the_top_whatever_the_file_has() {
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for icons in [ShellIcons::Drawn, ShellIcons::Plain, ShellIcons::Themed] {
        let pick = Pick::ShellIcons(icons);
        assert_eq!(pick.changes(), [Change::Set { table: "", key: "shell_icons", value: Setting::Text(icons.word().to_string()) }]);
        for start in [TEMPLATE, own_agents, ""] {
            let written = apply(start, &pick.changes()).unwrap();
            let config = Config::parse(&written).unwrap();
            assert_eq!(config.shell_icons, icons, "{written}");
            let line = format!("shell_icons = \"{}\"", icons.word());
            assert!(written.lines().take_while(|line| !line.starts_with('[')).any(|found| found == line), "{written}");
            assert_eq!(written.lines().filter(|found| found.starts_with("shell_icons")).count(), 1, "{written}");
            assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{written}");
        }
    }
}

#[test]
fn the_reference_tells_shell_icons() {
    let row = reference_row("shell_icons");
    for word in ["`\"drawn\"`", "`plain`", "`themed`", "no agent", "the strip", "the head of the pane", "cargo, node, git", "one quiet prompt", "left as they are", "Settings, Appearance"] {
        assert!(row.contains(word), "the row of shell_icons does not say {word}: {row}");
    }
}

// ---- t6: tab_numbers --------------------------------------------------------------------------------------------------------------------------

// Mended to the NEW fact (b3335): Rex Beta shows the numbers of the tabs with no switch, so a new window has them and the key turns them OFF; this pin said off until the person turned them on.
#[test]
fn tab_numbers_are_on_until_the_person_turns_them_off() {
    let read = |config: &Config| config.tab_numbers;
    assert!(read(&Config::default()), "tab_numbers is on by default");
    assert!(read(&Config::parse("").unwrap()), "tab_numbers is on in an empty file");
    assert!(!read(&Config::parse("tab_numbers = false").unwrap()));
    assert!(read(&Config::parse("tab_numbers = true").unwrap()));
    assert!(Config::parse("tab_numbers = \"yes\"").is_err(), "a word that is not a switch is refused by the strict reader, not read as on");
    assert!(read(&Config::parse(&template_line("tab_numbers")).unwrap()), "the template's line is the default");
    before_the_first_table("tab_numbers");
}

#[test]
fn the_switch_for_the_numbers_of_the_tabs_is_a_key_at_the_top_that_the_settings_write() {
    a_flat_switch_is_written_at_the_top("tab_numbers", Pick::TabNumbers, |config| config.tab_numbers);
}

// Mended to the NEW fact (b3335): the key that is wrong has its default, which is on now (the shared helper says off).
#[test]
fn a_wrong_word_for_tab_numbers_costs_that_key_and_not_the_file() {
    let text = "tabs = \"vertical\"\ntab_numbers = \"always\"\nglass = true\n";
    let (config, problem) = load("rex-rail-bad-tab_numbers", text);
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("tab_numbers") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert!(config.tab_numbers, "the key that is wrong has its default, which is on");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_reference_tells_tab_numbers() {
    let row = reference_row("tab_numbers");
    for word in ["`true`", "Cmd", "0.7 seconds", "the first nine tabs", "in the strip and in the list at the side", "Cmd 1 to Cmd 9", "the last tab has 9", "when Cmd is let go of", "loses the keyboard", "where motion is wanted", "no close button", "Settings, Rail", "`Tab numbers`"] {
        assert!(row.contains(word), "the row of tab_numbers does not say {word}: {row}");
    }
}

// ---- t7: tab_bounce ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn tab_bounce_is_off_until_the_person_turns_it_on() {
    a_flat_switch_is_off_until_it_is_turned_on("tab_bounce", |config| config.tab_bounce);
}

#[test]
fn the_switch_for_the_hop_is_a_key_at_the_top_that_the_settings_write() {
    a_flat_switch_is_written_at_the_top("tab_bounce", Pick::TabBounce, |config| config.tab_bounce);
}

#[test]
fn a_wrong_word_for_tab_bounce_costs_that_key_and_not_the_file() {
    a_wrong_word_costs_the_key_and_not_the_file("tab_bounce", |config| config.tab_bounce);
}

#[test]
fn the_reference_tells_tab_bounce() {
    let row = reference_row("tab_bounce");
    for word in ["`false`", "not in front", "3 points", "never hops", "not the one you are working in", "motion is not wanted", "A turn that fails does not hop", "strip along the top and the list at the side", "Settings, Rail", "`Tab icon bounce`"] {
        assert!(row.contains(word), "the row of tab_bounce does not say {word}: {row}");
    }
}
