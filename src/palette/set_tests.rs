//! `set ` in the one search (`build106`, t3): the switches of the Terminal and Notifications pages as `Enable X` and `Disable X`, found by
//! typing `set bell`, and by their own words as any command; never listed at rest; and the words that look like it and are not it.

use super::*;
use crate::config::Config;
use crate::settings_ui::switches;

fn nothing_picked() -> One {
    One { sources: Sources::default(), recent: Vec::new() }
}

/// What the window lists for these settings: a few ordinary commands, the ones written by hand that set something, and a row for each switch.
fn entries_for(config: &Config) -> Vec<Entry> {
    let mut entries: Vec<Entry> = [
        Command::NewTab,
        Command::SplitRight,
        Command::ToggleGlass,
        Command::ToggleSecureKeyboardEntry,
        Command::ChangeTheme,
    ]
    .map(Entry::command)
    .to_vec();
    entries.extend(
        switches::facts(config).iter().map(|fact| Entry::setting(&fact.id, &fact.title, fact.to, &fact.words, fact.page, fact.blocked)),
    );
    entries
}

fn titles(rows: &[Row]) -> Vec<String> {
    rows.iter().map(|row| row.entry.title.clone()).collect()
}

fn ids(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter_map(|row| match &row.entry.choice {
            Choice::Setting { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn set_and_a_blank_narrow_to_the_settings_and_nothing_else_does() {
    assert_eq!(goto::split("set bell"), (Narrow::Settings, "bell"));
    assert_eq!(goto::split("set "), (Narrow::Settings, ""));
    assert_eq!(goto::split("  set   visual bell"), (Narrow::Settings, "visual bell"), "a leading blank and several after");
    assert_eq!(goto::split("SET bell"), (Narrow::Settings, "bell"), "in any case");
    assert_eq!(goto::split("Set\tbell"), (Narrow::Settings, "bell"), "a tab is a blank");
    // The word alone, or inside a longer word, or a word that ends in it, is a query like any other.
    assert_eq!(goto::split("set"), (Narrow::All, "set"));
    assert_eq!(goto::split("settings"), (Narrow::All, "settings"));
    assert_eq!(goto::split("setup hooks"), (Narrow::All, "setup hooks"));
    assert_eq!(goto::split("reset bell"), (Narrow::All, "reset bell"));
    assert_eq!(goto::split("a set bell"), (Narrow::All, "a set bell"));
    // A prefix character still goes first.
    assert_eq!(goto::split("> set bell"), (Narrow::Commands, "set bell"));
    assert_eq!(goto::split("set > bell"), (Narrow::Settings, "> bell"));
    // A cut that falls inside a letter is no word `set`, and is no panic.
    assert_eq!(goto::split("s\u{e9}t bell"), (Narrow::All, "s\u{e9}t bell"));
    assert_eq!(goto::split("\u{1f469}\u{200d}\u{1f469}"), (Narrow::All, "\u{1f469}\u{200d}\u{1f469}"));
    assert_eq!(goto::split("se"), (Narrow::All, "se"));
}

#[test]
fn set_with_words_lists_the_switches_that_the_words_find_and_no_other_command() {
    let entries = entries_for(&Config::default());
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "bell");
    let ids = ids(&rows);
    assert!(ids.contains(&"visual-bell".to_string()), "the visual bell is a switch of the Terminal page: {ids:?}");
    assert!(ids.contains(&"told-bell".to_string()), "and the bell's notifications of the Notifications page: {ids:?}");
    assert!(rows.iter().all(|row| row.entry.choice.is_setting()), "only switches: {:?}", titles(&rows));
    assert!(!titles(&rows).iter().any(|title| title == "New tab"), "an ordinary command is not a switch");
}

#[test]
fn set_with_nothing_after_it_lists_every_switch_and_the_commands_written_by_hand_that_set_something() {
    let config = Config::default();
    let entries = entries_for(&config);
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "");
    assert_eq!(rows.len(), switches::facts(&config).len() + 3, "a row for each switch, and the glass, the secure keyboard and the theme");
    let titles = titles(&rows);
    // Mended to the NEW fact (fix163, t1): build104 t2 landed on main after this test was written, and a hand-written command says the state it goes TO
    // (`Interface style: Glass` while the glass is off), so it was never `Toggle translucent window` on this tree; what is held is the same.
    assert!(titles.contains(&"Interface style: Glass".to_string()), "the words of the ones written by hand are theirs: {titles:?}");
    assert!(!titles.iter().any(|title| title == "New tab" || title == "Split right"));
    assert!(rows.iter().all(|row| row.group.is_empty()), "one flat list: a narrowed list has no headings");
}

#[test]
fn a_switch_is_found_by_its_own_words_as_any_command_and_by_the_words_the_page_says_it_with() {
    let entries = entries_for(&Config::default());
    // No prefix, no `set`: the commands group lists it for what was typed.
    let rows = search(&entries, &nothing_picked(), Narrow::All, "visual bell");
    let first = rows.iter().find(|row| row.group == Kind::Command.heading()).map(|row| row.entry.title.clone());
    // Mended to the new fact: the switch is named as its row is (`Bell flash`), and the name it had (`visual bell`) is one of its words, so the query still finds it.
    assert_eq!(first.as_deref(), Some("Disable bell flash"), "on by default, so a press disables: {:?}", titles(&rows));
    // A word the title does not have, but the switch's own words do.
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "osc 52");
    assert_eq!(ids(&rows).first().map(String::as_str), Some("clipboard-osc52"), "{:?}", titles(&rows));
    // The list of commands (`>`) finds one by its words too: a word of them that the query begins (the ranker never read two words of a query
    // across the keywords, and `set done sound` finds it by its name).
    let rows = search(&entries, &nothing_picked(), Narrow::Commands, "grid");
    assert!(ids(&rows).contains(&"notify-grid-done-sound".to_string()), "{:?}", titles(&rows));
}

#[test]
fn the_rows_are_not_listed_at_rest_where_the_groups_are_counted() {
    let entries = entries_for(&Config::default());
    let rows = search(&entries, &nothing_picked(), Narrow::All, "");
    assert!(ids(&rows).is_empty(), "nothing typed lists the commands a person knows: {:?}", titles(&rows));
    let commands: Vec<&Row> = rows.iter().filter(|row| row.group == Kind::Command.heading()).collect();
    assert!(!commands.is_empty(), "the commands group is there");
    assert!(commands.iter().all(|row| matches!(row.entry.choice, Choice::Command(_))), "and holds the commands a person knows");
    // `>` and nothing after it lists the commands, with none of the switches among them; `>` with words finds one.
    let rows = search(&entries, &nothing_picked(), Narrow::Commands, "");
    assert!(ids(&rows).is_empty(), "{:?}", titles(&rows));
    assert!(!titles(&rows).is_empty(), "the ordinary commands are still there");
    let rows = search(&entries, &nothing_picked(), Narrow::Commands, "told bell");
    assert!(ids(&rows).iter().all(|id| id.contains("bell")), "{:?}", ids(&rows));
}

#[test]
fn what_was_picked_lately_is_kept_by_the_switch_and_comes_back_as_the_row_it_is_now() {
    let off = Config::parse("[terminal]\nvisual_bell = false\n").unwrap();
    let on = Config::default();
    let was_off = entries_for(&off);
    let was_on = entries_for(&on);
    let pick = |entries: &[Entry]| entries.iter().find(|entry| matches!(&entry.choice, Choice::Setting { id, .. } if id == "visual-bell")).cloned().unwrap();
    // Mended to the new fact: the switch is named as its row is (`Bell flash`).
    assert_eq!(pick(&was_off).title, "Enable bell flash");
    assert_eq!(pick(&was_on).title, "Disable bell flash");
    let key = pick(&was_off).choice.key().expect("a switch is remembered");
    assert_eq!(Some(key.clone()), pick(&was_on).choice.key(), "Enable and Disable are one thing to remember");
    assert_eq!(key, "setting:visual-bell");
    // Found again by its key, it is the row as the switch stands now.
    assert_eq!(recalled(&was_on, &key).map(|entry| entry.title), Some("Disable bell flash".to_string()));
    assert_eq!(recalled(&was_off, &key).map(|entry| entry.title), Some("Enable bell flash".to_string()));
}

#[test]
fn a_switch_that_hangs_under_a_switch_that_is_off_says_so_under_its_title() {
    let banners_off = Config::parse("[notifications]\nenabled = false\n").unwrap();
    let entries = entries_for(&banners_off);
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "bell");
    let told = rows.iter().find(|row| matches!(&row.entry.choice, Choice::Setting { id, .. } if id == "told-bell")).expect("it is listed");
    assert_eq!(told.entry.detail.as_deref(), Some("Banners are off, so a press changes nothing"));
    let visual = rows.iter().find(|row| matches!(&row.entry.choice, Choice::Setting { id, .. } if id == "visual-bell")).expect("it is listed");
    // Mended to the NEW fact (his A1163d): the visual bell is a switch of the Notifications page, beside the bell's banner.
    assert_eq!(visual.entry.detail.as_deref(), Some("Notifications"), "a switch that hangs under nothing says only the page it is on");
}

#[test]
fn words_that_no_switch_has_list_nothing_and_say_what_was_looked_in() {
    let entries = entries_for(&Config::default());
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "zzzqqq");
    assert!(rows.is_empty());
    let one = nothing_picked();
    let (said, hint) = nothing_in_one(&one, Narrow::Settings, "zzzqqq");
    assert_eq!(said, "Nothing matches");
    assert_eq!(hint, None);
}

#[test]
fn a_title_that_begins_with_set_is_found_by_typing_it_whole_when_the_switches_have_nothing_for_the_rest() {
    let mut entries = entries_for(&Config::default());
    entries.push(Entry::command(Command::OpenWelcome));
    // `Set up agents` is the NAME of a command (r155: `onboarding_gui.sh` typed it and the palette listed nothing, narrowed to switches that have no
    // words `up agents`): `set ` narrows nothing then, and the whole text is looked for everywhere.
    let (narrow, rows) = rows_for(&entries, &nothing_picked(), "set up agents");
    assert_eq!(narrow, Narrow::All, "nothing is narrowed when the switches have nothing for the words");
    assert_eq!(titles(&rows).first().map(String::as_str), Some("Set up agents"), "{:?}", titles(&rows));
    assert_eq!(words_of(narrow, "set up agents"), "set up agents", "the words are all of what was typed");
    assert_eq!(words_of(narrow, "  set up agents"), "set up agents", "a blank before them is not one of them");
    // `set bell` is still the switches, and only them.
    let (narrow, rows) = rows_for(&entries, &nothing_picked(), "set bell");
    assert_eq!(narrow, Narrow::Settings);
    assert!(!rows.is_empty() && rows.iter().all(|row| row.entry.choice.is_setting()), "{:?}", titles(&rows));
    assert_eq!(words_of(narrow, "set bell"), "bell");
    // Words that no switch and no title has stay narrowed to the settings, which say there is nothing in them.
    let (narrow, rows) = rows_for(&entries, &nothing_picked(), "set zzzqqq");
    assert_eq!((narrow, rows.len()), (Narrow::Settings, 0));
    assert_eq!(words_of(narrow, "set zzzqqq"), "zzzqqq");
    // `set ` and a blank alone list every switch, as before; a prefix other than `set` is cut as it always was.
    let (narrow, rows) = rows_for(&entries, &nothing_picked(), "set ");
    assert_eq!(narrow, Narrow::Settings);
    assert!(rows.len() > 10, "every switch: {}", rows.len());
    assert_eq!(words_of(Narrow::Commands, ">split"), "split");
}

#[test]
fn hostile_words_after_set_are_no_panic_and_find_what_they_say() {
    let entries = entries_for(&Config::default());
    let one = nothing_picked();
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let long = "bell ".repeat(4000);
    for rest in [
        "",
        " ",
        family,
        "\u{1f1fa}\u{1f1f8} bell",
        "e\u{301}e\u{301}e\u{301}",
        "\u{5e4}\u{5e2}\u{5de}\u{5d5}\u{5df} bell",
        "\u{202e}llEb",
        "\u{0}\u{0}",
        long.as_str(),
    ] {
        let rows = search(&entries, &one, Narrow::Settings, rest);
        assert!(rows.iter().all(|row| row.entry.choice.is_setting()), "{rest:.20?}");
    }
    // The same words typed whole, through `split`, as the field gives them.
    for typed in ["set ", "set  ", "set \u{1f469}", "set \t bell"] {
        let (narrow, rest) = goto::split(typed);
        assert_eq!(narrow, Narrow::Settings, "{typed:?}");
        let _ = search(&entries, &one, narrow, rest);
    }
}

#[test]
fn the_commands_written_by_hand_that_set_something_are_the_ones_the_table_leaves_to_them() {
    for (id, name) in switches::own_commands() {
        let command = Command::ALL.iter().copied().find(|command| format!("{command:?}") == name).unwrap_or_else(|| panic!("{id}: no command {name}"));
        assert!(command.is_setting(), "{name} stands for {id}: `set ` lists it");
    }
    for command in [Command::NewTab, Command::Changes, Command::SplitRight] {
        assert!(!command.is_setting(), "{command:?} sets nothing that the settings hold");
    }
}

/// b596: `set sound` lists the four tones of the notification grid in the order of the page (Working, Needs you, Error, Done), and not in the
/// order of how long their names are (`Error` and `Done` are two letters shorter, and `Disable` one more than `Enable`).
#[test]
fn set_sound_lists_the_four_tones_in_the_order_of_the_page_and_not_of_the_length_of_their_names() {
    use crate::config::grid::{Way, STATES};
    let page: Vec<String> = STATES.iter().map(|state| switches::cell_id(*state, Way::Sound)).collect();
    let entries = entries_for(&Config::default());
    let found = ids(&search(&entries, &nothing_picked(), Narrow::Settings, "sound"));
    let tones: Vec<&String> = found.iter().filter(|id| page.contains(id)).collect();
    assert_eq!(tones, page.iter().collect::<Vec<_>>(), "all of `{found:?}`, the tones of the page first");
    // Whichever tones are on, so that a title says `Disable` and not `Enable`, they stay where the page has them.
    let mut config = Config::default();
    config.notifications.working_sound = true;
    config.notifications.error_sound = true;
    let found = ids(&search(&entries_for(&config), &nothing_picked(), Narrow::Settings, "sound"));
    let tones: Vec<&String> = found.iter().filter(|id| page.contains(id)).collect();
    assert_eq!(tones, page.iter().collect::<Vec<_>>(), "with some tones on: {found:?}");
}
