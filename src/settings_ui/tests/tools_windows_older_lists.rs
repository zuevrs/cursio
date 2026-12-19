//! What the Tools page says of the list of an agent that was put on it before Windows gave the third level the words it has now. On Windows the level has no `--screen` (the server there has no tool of the screen,
//! `Server::new_on`), and the lists that `cursio mcp install` wrote earlier have it. Such a list is never taken for the level and is never made one by reading it; what it can do is said by what the server gives
//! and not by what the list asks for; and the list of a Thread says the third level as its card does. The system is a value (`windows`), since a test is never run as Windows (`win_help::here`); the lists are
//! words, and nothing here reads the file of an agent or starts a program but the one test that says so. What a Mac says is held in the same places, as it was. One test for each promise, named for it.

use super::tools_page::{LEVELS, Stands, level_name, level_of_on, older_level_of_on, stands_of, what_a_level_gives};
use super::*;
use crate::mcp::{Group, Options};
use mcp_setup::Standing;

/// The third level as it was put on an agent's list before Windows had five words for it: every group, in the order of `Group::ALL`.
const OLDER_THIRD: [&str; 6] = ["--panes", "--browser", "--screen", "--project", "--publish", "--plugins"];
/// The third level as Windows writes it now.
const PC_THIRD: [&str; 5] = ["--panes", "--browser", "--project", "--publish", "--plugins"];

const PANES: config::ToolsSet = config::ToolsSet::Panes;
const LOOK: config::ToolsSet = config::ToolsSet::Look;
const SCREEN: config::ToolsSet = config::ToolsSet::Screen;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn system(windows: bool) -> &'static str {
    if windows { "a PC" } else { "a Mac" }
}

/// How the row of an agent whose own list is `serve` stands, where `chosen` is the level that the page holds and the system that `windows` says writes it as it does.
fn stands(serve: &[&str], chosen: config::ToolsSet, windows: bool) -> Stands {
    stands_of(true, &Standing::Current(words(serve)), false, &chosen.options_on(windows).words())
}

/// What the line `It can ...` of a row says for `serve`, on the system that `windows` says, with the chosen level that the page holds.
fn can_of(serve: &[&str], chosen: config::ToolsSet, windows: bool) -> Option<String> {
    stands(serve, chosen, windows).can_line_on(chosen, windows)
}

#[test]
fn the_third_level_is_five_words_on_a_pc_and_six_on_a_mac_and_only_the_exact_older_six_are_named_as_it_there() {
    assert_eq!(SCREEN.options_on(false).words(), words(&OLDER_THIRD), "the six that every list of the third level was written with are the Mac's words still");
    assert_eq!(SCREEN.options_on(true).words(), words(&PC_THIRD));
    for level in &LEVELS {
        for windows in [false, true] {
            let exact = level.set.options_on(windows).words();
            assert_eq!(level_of_on(&exact, windows), Some(level.set), "{} as {}", level.title, system(windows));
            assert_eq!(older_level_of_on(&exact, windows), None, "the words that the system writes a level with are not an older way of writing it: {} as {}", level.title, system(windows));
        }
    }
    // Six words are the third level on a Mac, as they were; on a PC they are only the older way of writing it, and the level is what the five are.
    assert_eq!((level_of_on(&words(&OLDER_THIRD), false), older_level_of_on(&words(&OLDER_THIRD), false)), (Some(SCREEN), None));
    assert_eq!((level_of_on(&words(&OLDER_THIRD), true), older_level_of_on(&words(&OLDER_THIRD), true)), (None, Some(SCREEN)));
    assert_eq!((level_of_on(&words(&PC_THIRD), true), older_level_of_on(&words(&PC_THIRD), true)), (Some(SCREEN), None));
    assert_eq!(level_of_on(&words(&PC_THIRD), false), None, "five words are no level of a Mac");
    // The two levels that have no screen are written alike on both systems, so they have no older way.
    for set in [PANES, LOOK] {
        assert_eq!(set.options_on(true).words(), set.options_on(false).words(), "{}", level_name(set));
    }
}

#[test]
fn a_list_that_is_not_the_exact_older_six_is_a_set_of_its_own_and_nothing_is_taken_from_it_to_make_it_a_level() {
    for said in [
        &["--screen"][..],
        &["--read-only", "--screen"],
        &["--panes", "--screen"],
        &["--screen", "--screen-only", "Notes"],
        &["--screen-only", "Notes"],
        &["--scope", "screen"],
        &["--panes", "--browser", "--screen", "--project", "--publish"],
        &["--panes", "--browser", "--screen", "--project", "--publish", "--plugins", "--read-only"],
        &["--panes", "--browser", "--screen", "--project", "--publish", "--plugins", "--profile", "work"],
        &["--panes", "--browser", "--screen", "--project", "--publish", "--plugins", "--screen-only", "Notes"],
        // The words of the third level in another order are the same tools, and not the words that were written.
        &["--plugins", "--publish", "--project", "--screen", "--browser", "--panes"],
        &["--all"],
        &["--bogus"],
    ] {
        for windows in [false, true] {
            assert_eq!(older_level_of_on(&words(said), windows), None, "{said:?} as {}", system(windows));
        }
        assert_eq!(level_of_on(&words(said), true), None, "{said:?} is no level of a PC either");
        for chosen in [PANES, LOOK, SCREEN] {
            let row = stands(said, chosen, true);
            assert_eq!((row.word(), row.step(), row.can_take()), ("Other level", Some("Update"), true), "{said:?} with {} chosen", level_name(chosen));
            assert_eq!(
                row.sentence_on(chosen, true),
                format!("It has a set of its own; you chose \u{201c}{}\u{201d}. Update gives it that one.", level_name(chosen)),
                "{said:?}"
            );
        }
    }
    // A list that is exactly the words of a level is that level for every chosen one, and a list of no words is the first level: nothing of this is changed.
    assert_eq!(older_level_of_on(&[], true), None);
    assert_eq!(level_of_on(&[], true), Some(PANES));
}

#[test]
fn an_older_list_is_never_what_a_pc_holds_whichever_level_is_chosen_and_update_is_its_step() {
    for chosen in [PANES, LOOK, SCREEN] {
        let row = stands(&OLDER_THIRD, chosen, true);
        assert_eq!(row, Stands::Other(words(&OLDER_THIRD)), "{} chosen: the list is kept as it was read, and it is not what is held", level_name(chosen));
        assert_eq!((row.word(), row.step(), row.can_take()), ("Other level", Some("Update"), true), "{} chosen", level_name(chosen));
    }
    // The five words are what the page holds where the third level is chosen, and another level when another is chosen.
    assert_eq!(stands(&PC_THIRD, SCREEN, true), Stands::Holds(words(&PC_THIRD)));
    assert_eq!(stands(&PC_THIRD, PANES, true), Stands::Other(words(&PC_THIRD)));
    // A Mac holds the six as it did.
    assert_eq!(stands(&OLDER_THIRD, SCREEN, false), Stands::Holds(words(&OLDER_THIRD)));
    assert_eq!(stands(&OLDER_THIRD, PANES, false), Stands::Other(words(&OLDER_THIRD)));
}

#[test]
fn what_is_said_of_an_older_list_on_a_pc_names_its_level_and_the_one_that_update_gives_and_no_window() {
    for (chosen, sentence) in [
        (PANES, "It has \u{201c}Also the screen\u{201d}; you chose \u{201c}Panes and browser\u{201d}. Update gives it the one you chose."),
        (LOOK, "It has \u{201c}Also the screen\u{201d}; you chose \u{201c}Look only\u{201d}. Update gives it the one you chose."),
        // The older six are the level that is chosen, and not what Update would give: it is a set of its own, as it is said of every list that is not the words of the level.
        (SCREEN, "It has a set of its own; you chose \u{201c}Also the screen\u{201d}. Update gives it that one."),
    ] {
        let row = stands(&OLDER_THIRD, chosen, true);
        assert_eq!(row.sentence_on(chosen, true), sentence, "{} chosen", level_name(chosen));
        let can = can_of(&OLDER_THIRD, chosen, true).expect("what the list can do");
        assert_eq!(can, format!("It can {}.", SCREEN.options_on(true).can()), "{} chosen: what it can do is what a PC gives at the level that it was written as", level_name(chosen));
        assert!(!can.contains("window"), "{} chosen: {can}", level_name(chosen));
    }
    // The same six on a Mac are what they were: the level, and the screen among what it can do.
    let on_a_mac = stands(&OLDER_THIRD, PANES, false);
    assert_eq!(on_a_mac.sentence_on(PANES, false), "It has \u{201c}Also the screen\u{201d}; you chose \u{201c}Panes and browser\u{201d}. Update gives it the one you chose.");
    assert_eq!(on_a_mac.can_line_on(PANES, false), Some(format!("It can {}.", SCREEN.options_on(false).can())));
    assert!(on_a_mac.can_line_on(PANES, false).is_some_and(|line| line.contains("see and work any window")));
}

#[test]
fn a_list_that_asks_for_nothing_but_the_screen_says_no_line_of_what_it_can_do_on_a_pc_and_a_wider_one_says_what_the_server_gives() {
    for said in [&["--screen"][..], &["--read-only", "--screen"], &["--screen-only", "Notes"], &["--screen", "--screen-only", "Notes"], &["--scope", "screen"], &["--scope", "screen", "--read-only"]] {
        assert_eq!(can_of(said, PANES, true), None, "{said:?}: a list that gives no tool on a PC says nothing of what it can do");
        // The same words on a Mac say what they say there.
        let on_a_mac = can_of(said, PANES, false).unwrap_or_else(|| panic!("{said:?} says what it can do on a Mac"));
        assert!(on_a_mac.contains("window"), "{said:?}: {on_a_mac}");
    }
    let panes = Options::parse_on(&words(&["--panes"]), true).expect("a list of its own").can();
    assert_eq!(can_of(&["--panes", "--screen"], PANES, true), Some(format!("It can {panes}.")), "the screen is not among what it can do, and the rest is");
    let read = Options::parse_on(&words(&["--panes", "--read-only"]), true).expect("a list of its own").can();
    assert_eq!(can_of(&["--panes", "--screen", "--read-only"], PANES, true), Some(format!("It can {read}.")), "and a list that only reads still does");
    let kept = Options::parse_on(&words(&["--browser"]), true).expect("a list of its own").can();
    assert_eq!(can_of(&["--browser", "--screen-only", "Notes", "--screen"], PANES, true), Some(format!("It can {kept}.")), "the apps that the screen was kept to are not said of a PC");
    // A list that has no screen in it says what it says on every system, and so does one that asks for no tool.
    for said in [&["--panes"][..], &PC_THIRD, &["--scope", "none"]] {
        assert_eq!(can_of(said, PANES, true), can_of(said, PANES, false), "{said:?}");
    }
    assert_eq!(can_of(&PC_THIRD, SCREEN, true), Some(format!("It can {}.", SCREEN.options_on(true).can())));
}

#[test]
fn words_that_are_no_options_say_no_line_on_either_system_and_are_a_set_of_their_own() {
    for windows in [false, true] {
        let row = stands(&["--bogus"], PANES, windows);
        assert_eq!(row.can_line_on(PANES, windows), None, "{}", system(windows));
        assert_eq!(row.sentence_on(PANES, windows), "It has a set of its own; you chose \u{201c}Panes and browser\u{201d}. Update gives it that one.", "{}", system(windows));
    }
    // What a person would be given where no list stands yet is said for the system: the third level, put on a PC, can do what a PC has.
    let none = stands_of(true, &Standing::Absent, false, &SCREEN.options_on(true).words());
    assert_eq!(none.can_line_on(SCREEN, true), Some(format!("At \u{201c}Also the screen\u{201d} it could {}.", SCREEN.options_on(true).can())));
    assert_eq!(none.can_line_on(SCREEN, false), Some(format!("At \u{201c}Also the screen\u{201d} it could {}.", SCREEN.options_on(false).can())));
    assert!(!none.can_line_on(SCREEN, true).is_some_and(|line| line.contains("window")), "Give puts no screen on a PC, so it is not said that it could");
}

#[test]
fn what_update_gives_is_the_chosen_level_in_the_words_of_the_system_and_never_a_wider_one_than_the_list_it_replaces() {
    let older = Options::parse_on(&words(&OLDER_THIRD), true).expect("the older six are options");
    assert!(older.asks_for_unserved_on(true), "the older six ask for what a PC has not");
    for chosen in [PANES, LOOK, SCREEN] {
        let given = chosen.options_on(true);
        assert!(!given.asks_for_unserved_on(true), "{}: what Update writes on a PC asks for nothing that it has not", level_name(chosen));
        assert!(!given.groups.contains(&Group::Screen), "{}", level_name(chosen));
        assert!(given.groups.iter().all(|group| older.groups.contains(group)), "{}: nothing is given that the older list did not have", level_name(chosen));
        assert!(given.screen_only.is_empty(), "{}", level_name(chosen));
        // It is written in words that are read back as the level, and the page then holds them.
        let wanted = given.words();
        assert_eq!(level_of_on(&wanted, true), Some(chosen), "{}", level_name(chosen));
        assert_eq!(stands_of(true, &Standing::Current(wanted.clone()), false, &wanted), Stands::Holds(wanted), "{}", level_name(chosen));
    }
}

#[test]
fn the_list_of_a_thread_says_each_level_as_its_card_does_on_each_system() {
    for level in &LEVELS {
        let chat = config::ChatTools::of(level.set);
        assert_eq!(what_a_level_gives(chat), Some(tr!(level.what)), "{} on a Mac", level.title);
        crate::testkit::pc_keys::as_a_pc(|| {
            assert_eq!(what_a_level_gives(chat), Some(tr!(crate::os_words::system_words(level.what))), "{} on a PC: as its card says it", level.title);
        });
    }
    crate::testkit::pc_keys::as_a_pc(|| {
        assert_eq!(
            what_a_level_gives(config::ChatTools::All),
            Some("Panes and browser, and commit, push and pull requests. Other windows are not available."),
            "a PC is not told what macOS asks, nor that it has any window"
        );
    });
    assert!(what_a_level_gives(config::ChatTools::All).is_some_and(|said| said.contains("any window") && said.contains("macOS asks first")), "a Mac is told as it was");
    assert_eq!(what_a_level_gives(config::ChatTools::None), None, "a Thread with no tools is no level of the card");
    crate::testkit::pc_keys::as_a_pc(|| assert_eq!(what_a_level_gives(config::ChatTools::None), None));
}

#[test]
fn a_level_is_said_to_give_the_screen_only_where_the_words_that_start_its_server_do() {
    // The sentence of a level and the groups that `ChatTools::serve` starts for it on a system are one fact: `any window` is in the first where `--screen` is in the second.
    for level in &LEVELS {
        let chat = config::ChatTools::of(level.set);
        let serve: Vec<String> = chat.serve().expect("a level of the card gives tools").iter().map(|word| word.to_string()).collect();
        for windows in [false, true] {
            let started = Options::parse_on(&serve, windows).expect("the words that start the server");
            let said = crate::os_words::system_words_as(windows, level.what);
            assert_eq!(said.contains("any window"), started.groups.contains(&Group::Screen), "{} as {}: {said}", level.title, system(windows));
            assert_eq!(said.contains("macOS"), started.groups.contains(&Group::Screen), "{} as {}: {said}", level.title, system(windows));
        }
    }
}

#[test]
fn the_level_that_a_thread_is_given_starts_no_tool_of_the_screen_on_a_pc_whatever_the_agent_and_the_project_say() {
    // The level is a word of the config and the same on every system (the agent's own level, then the rule of the project, `View::tools_for`); what it starts, and what the list of the Thread says of it, is the system's.
    let folder = crate::os_fs::canonical(crate::testkit::atomic_file::kit::folder("older-third-level-thread")).expect("a folder of the test");
    // What the file says in general, of the agent, and of the project's folder; and the level that a Thread of that agent in that folder is given.
    let table = [
        ("all", None, None, config::ChatTools::All),
        ("all", Some("panes"), None, config::ChatTools::Panes),
        ("panes", Some("all"), None, config::ChatTools::All),
        ("all", Some("all"), Some("read"), config::ChatTools::Read),
        ("all", Some("none"), None, config::ChatTools::None),
        ("read", Some("panes"), Some("all"), config::ChatTools::Panes),
        ("panes", None, Some("read"), config::ChatTools::Read),
    ];
    for (general, agent, project, level) in table {
        let mut text = format!("chat_tools = \"{general}\"\n");
        if let Some(agent) = agent {
            text.push_str(&format!("\n[agent_start.claude]\ntools = \"{agent}\"\n"));
        }
        if let Some(project) = project {
            text.push_str(&format!("\n[projects.\"{}\"]\nchat_tools = \"{project}\"\n", crate::testkit::in_toml(&folder)));
        }
        let file = config::Config::parse(&text).expect("a config of the test");
        let given = file.for_folder(&folder).tools_for(&file, Some(crate::vendors::VendorId::Claude));
        assert_eq!(given, level, "{general:?} {agent:?} {project:?}");
        for windows in [false, true] {
            let started = given.serve().map(|serve| Options::parse_on(&serve.iter().map(|word| word.to_string()).collect::<Vec<_>>(), windows).expect("the words that start the server"));
            let screen = started.as_ref().is_some_and(|options| options.groups.contains(&Group::Screen));
            assert_eq!(screen, !windows && given == config::ChatTools::All, "{general:?} {agent:?} {project:?} as {}: the screen is started only by the third level of a Mac", system(windows));
            let said = if windows { crate::testkit::pc_keys::as_a_pc(|| what_a_level_gives(given)) } else { what_a_level_gives(given) };
            assert_eq!(said.is_some_and(|said| said.contains("any window")), screen, "{general:?} {agent:?} {project:?} as {}: what the list says is what is started", system(windows));
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn reading_an_older_list_leaves_its_file_as_it_is_and_the_page_gets_the_words_that_were_written() {
    // A synthetic file of one agent in a folder of the test: the registration as it was written before the change, which is read the way the page reads it (`listed_in`, `standing`).
    let dir = crate::testkit::atomic_file::kit::folder("older-third-level-list");
    let file = dir.join("claude.json");
    let exe = std::path::Path::new("/stand/cursio");
    let args: Vec<String> = std::iter::once("mcp".to_string()).chain(OLDER_THIRD.iter().map(|word| word.to_string())).collect();
    assert_eq!(mcp_setup::NAME, "cursio", "the name that Cursio has on the lists of the agents");
    let text = serde_json::json!({ "mcpServers": { "cursio": { "command": exe.to_str().unwrap(), "args": args } } }).to_string();
    std::fs::write(&file, text).expect("a synthetic list");
    let before = std::fs::read(&file).expect("the bytes as they were written");
    for _ in 0..2 {
        let standing = mcp_setup::standing(mcp_setup::listed_in(mcp_setup::Agent::Claude, &file), exe);
        assert_eq!(standing, Standing::Current(words(&OLDER_THIRD)), "the page is given the words as they were written, and not other ones");
        for windows in [false, true] {
            let chosen = SCREEN.options_on(windows).words();
            let row = stands_of(true, &standing, false, &chosen);
            assert_eq!(matches!(row, Stands::Holds(_)), !windows, "{}: only a Mac holds the six", system(windows));
        }
        assert_eq!(std::fs::read(&file).expect("the file is there"), before, "reading a list writes nothing, however often it is read");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
