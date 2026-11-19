//! The services that a person lists in the config, `[[service]]` (build145, t4 and t6, R17), and how they join the ones that a folder's own files give: the
//! reader keeps the entries one by one, an entry is for the folders inside its project, and a name that is in both lists is the person's, shown once, with the
//! person's command. Nothing here runs a command: a list is only read and put together.

use super::*;
use crate::config::{Config, ServiceConfig, Services};
use std::path::Path;

fn entry(name: &str, command: &str, project: &str) -> ServiceConfig {
    ServiceConfig { name: name.into(), command: command.into(), project: project.into() }
}

/// The names, the commands and where each came from, in the order of the list.
fn said(list: &[ProjectService]) -> Vec<(&str, &str, &str)> {
    list.iter().map(|service| (service.name.as_str(), service.command.as_str(), service.source.label())).collect()
}

fn read(text: &str) -> Services {
    Config::parse(text).expect("a config").services
}

#[test]
fn the_reader_keeps_the_entries_one_by_one_and_tells_the_wrong_ones() {
    let services = read(concat!(
        "[[service]]\nname = \"web\"\ncommand = \"npm run dev\"\nproject = \"/work/app\"\n",
        "[[service]]\nname = \"no-command\"\nproject = \"/work/app\"\n",
        "[[service]]\nname = \"blank-command\"\ncommand = \"  \"\nproject = \"/work/app\"\n",
        "[[service]]\ncommand = \"make\"\nproject = \"/work/app\"\n",
        "[[service]]\nname = \"two-lines\"\ncommand = \"make\\nmake\"\nproject = \"/work/app\"\n",
        "[[service]]\nname = \"far\"\ncommand = \"make\"\nproject = \"app\"\n",
        "[[service]]\nname = \"nowhere\"\ncommand = \"make\"\n",
        "[[service]]\nname = \"extra\"\ncommand = \"make\"\nproject = \"/work/app\"\ncolour = \"red\"\n",
        "[[service]]\nname = \"api\"\ncommand = \"cargo run\"\nproject = \"/work/api\"\n",
        "[[service]]\nname = \"WEB\"\ncommand = \"other\"\nproject = \"/work/app/\"\n",
    ));
    let kept: Vec<(&str, &str)> = services.list.iter().map(|service| (service.name.as_str(), service.command.as_str())).collect();
    assert_eq!(kept, [("web", "npm run dev"), ("api", "cargo run")], "the others hold when one is wrong");
    let told = services.problems.join("\n");
    for part in [
        "service \"no-command\": missing field `command`",
        "service \"blank-command\": has no command",
        "service number 4: missing field `name`",
        "service \"two-lines\": has a command that is not one line",
        "service \"far\": has a project that is not a whole path",
        "service \"nowhere\": missing field `project`",
        "service \"extra\": unknown field `colour`",
        "service \"WEB\": is a second service of that name for that folder",
    ] {
        assert!(told.contains(part), "{part:?} is not told in:\n{told}");
    }
    assert_eq!(services.problems.len(), 8, "{told}");
    assert!(!told.contains('!'), "{told}");
}

/// b2732: two entries of one name are for one folder where the system reads the two spellings of the folder as one (`os_fs::same_place`: on Windows the slash, the capitals of any alphabet and
/// a separator at the end are no difference); on a Mac `/work/app` and `/WORK/app` are two folders.
#[test]
fn two_entries_of_one_name_are_for_one_folder_where_windows_spells_the_folder_two_ways_and_for_two_on_a_mac() {
    let (first, second) = if cfg!(windows) {
        ("C:\\\u{420}\u{430}\u{431}\u{43e}\u{442}\u{430}\\App", "c:/\u{440}\u{410}\u{411}\u{41e}\u{422}\u{410}/APP\\")
    } else {
        ("/\u{440}\u{430}\u{431}\u{43e}\u{442}\u{430}/app", "/\u{420}\u{410}\u{411}\u{41e}\u{422}\u{410}/app")
    };
    let services = read(&format!(
        "[[service]]\nname = \"web\"\ncommand = \"npm run dev\"\nproject = '{first}'\n[[service]]\nname = \"WEB\"\ncommand = \"other\"\nproject = '{second}'\n"
    ));
    assert_eq!(services.list.len(), if cfg!(windows) { 1 } else { 2 }, "{first} and {second}: {:?}", services.problems);
    if cfg!(windows) {
        assert_eq!(services.list[0].command, "npm run dev", "the first of the two is the one");
        assert_eq!(services.problems, ["service \"WEB\": is a second service of that name for that folder"]);
    } else {
        assert!(services.problems.is_empty(), "{:?}", services.problems);
    }
}

#[test]
fn a_config_without_the_table_has_no_services_and_nothing_to_tell() {
    let services = read("theme = \"dark\"\n");
    assert!(services.list.is_empty() && services.problems.is_empty());
    let services = read("service = \"web\"\n");
    assert!(services.list.is_empty() && services.problems.len() == 1, "{:?}", services.problems);
}

#[test]
fn a_name_is_cut_by_whole_clusters_and_a_command_is_never_cut() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let long = format!("{}{family}", "a".repeat(39));
    let command = "x".repeat(crate::config::MOST_SERVICE_COMMAND);
    let text = format!(
        "[[service]]\nname = \"{long}\"\ncommand = \"{command}\"\nproject = \"/work/app\"\n[[service]]\nname = \"too-long\"\ncommand = \"{command}x\"\nproject = \"/work/app\"\n"
    );
    let services = read(&text);
    assert_eq!(services.list.len(), 1, "{:?}", services.problems);
    assert_eq!(services.list[0].name, "a".repeat(39), "the family of four is one letter: it goes whole or not at all");
    assert_eq!(services.list[0].command, command, "a command is typed as it stands, so it is kept whole");
    assert_eq!(services.problems.len(), 1);
    assert!(services.problems[0].starts_with("service \"too-long\": has a command that is too long"), "{:?}", services.problems);
}

#[test]
fn an_entry_is_for_the_folders_inside_its_project() {
    let entries = [entry("web", "npm run dev", "/work/app"), entry("api", "cargo run", "/work/api"), entry("tools", "make tools", "~/app")];
    let home = Path::new("/Users/me");
    let names = |dirs: &[&str]| -> Vec<String> {
        let dirs: Vec<&Path> = dirs.iter().map(Path::new).collect();
        own_services(&entries, &dirs, Some(home)).into_iter().map(|service| service.name).collect()
    };
    assert_eq!(names(&["/work/app"]), ["web"]);
    assert_eq!(names(&["/work/app/src/deep"]), ["web"], "a folder inside the project is the project's");
    assert_eq!(names(&["/work/apple"]), Vec::<String>::new(), "a folder whose name begins the same is not inside it");
    assert_eq!(names(&["/work"]), Vec::<String>::new(), "the folder above the project is not the project");
    assert_eq!(names(&["/Users/me/app/x"]), ["tools"], "the home folder is what `~` says");
    assert_eq!(names(&["/work/app", "/work/api"]), ["web", "api"], "a project of two folders has both, in the order of the config");
    assert_eq!(names(&["/elsewhere"]), Vec::<String>::new(), "a project that is not the pane's gives none");
    assert_eq!(own_services(&entries, &[Path::new("/Users/me/app")], None).len(), 0, "`~` with no home folder is no folder");
    let got = own_services(&entries, &[Path::new("/work/app")], Some(home));
    assert_eq!(said(&got), [("web", "npm run dev", "your list")]);
    assert_eq!(got[0].source, ServiceSource::Config);
}

#[cfg(unix)]
#[test]
fn what_the_command_of_the_folder_says_lists_his_commands_first_and_never_runs_one() {
    // `cursio project services` is this merge: his commands first, then the folder's own. A command stands as a word and is not run by listing it.
    let dir = std::env::temp_dir().join(format!("cursio-own-services-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Makefile"), "build:\n\ttrue\n").unwrap();
    let marker = dir.join("made-by-a-command");
    let command = format!("touch {}", marker.display());
    let mine = vec![entry("mark", &command, dir.to_str().unwrap())];
    let list = merge_services(own_services(&mine, &[dir.as_path()], None), discover_services(&dir));
    assert_eq!(said(&list)[0], ("mark", command.as_str(), "your list"), "it is listed as it was written");
    assert!(list.iter().any(|service| service.name == "build" && service.source == ServiceSource::Makefile), "{list:?}");
    assert!(!marker.exists(), "listing is all that is done with a command");
    std::fs::remove_dir_all(&dir).ok();
}
