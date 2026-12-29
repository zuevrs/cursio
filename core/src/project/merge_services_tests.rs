//! The services that a person lists in the config, `[[service]]` (build145, t4 and t6, R17), and how they join the ones that a folder's own files give: the
//! reader keeps the entries one by one, an entry is for the folders inside its project, and a name that is in both lists is the person's, shown once, with the
//! person's command. Nothing here runs a command: a list is only read and put together.

use super::*;
use crate::config::{Config, ServiceConfig, Services};
use std::path::Path;

fn entry(name: &str, command: &str, project: &str) -> ServiceConfig {
    ServiceConfig { name: name.into(), command: command.into(), project: project.into() }
}

fn found(name: &str, command: &str, source: ServiceSource) -> ProjectService {
    ProjectService { name: name.into(), command: command.into(), source }
}

/// The names, the commands and where each came from, in the order of the list.
fn said(list: &[ProjectService]) -> Vec<(&str, &str, &str)> {
    list.iter().map(|service| (service.name.as_str(), service.command.as_str(), service.source.label())).collect()
}

fn read(text: &str) -> Services {
    Config::parse(text).expect("a config").services
}

#[test]
fn the_two_lists_are_one_list_with_his_first() {
    let mine = |list: &[(&str, &str)]| -> Vec<ProjectService> { list.iter().map(|(name, command)| found(name, command, ServiceSource::Config)).collect() };
    let files = |list: &[(&str, &str)]| -> Vec<ProjectService> { list.iter().map(|(name, command)| found(name, command, ServiceSource::PackageJson)).collect() };
    // (his, the folder's, what the list says: name, command and where it came from)
    type Case<'a> = (Vec<ProjectService>, Vec<ProjectService>, Vec<(&'a str, &'a str, &'a str)>);
    let table: [Case; 8] = [
        (vec![], vec![], vec![]),
        (mine(&[("web", "npm run web")]), vec![], vec![("web", "npm run web", "your list")]),
        (vec![], files(&[("dev", "npm run dev")]), vec![("dev", "npm run dev", "package.json")]),
        (
            mine(&[("web", "npm run web")]),
            files(&[("dev", "npm run dev")]),
            vec![("web", "npm run web", "your list"), ("dev", "npm run dev", "package.json")],
        ),
        // A name in both is one row: his, with his command (the folder's `dev` runs with a flag that he does not want).
        (
            mine(&[("dev", "npm run dev -- --port 4000")]),
            files(&[("dev", "npm run dev"), ("build", "npm run build")]),
            vec![("dev", "npm run dev -- --port 4000", "your list"), ("build", "npm run build", "package.json")],
        ),
        // The case of the letters does not make another name.
        (mine(&[("Dev", "make dev")]), files(&[("dev", "npm run dev"), ("DEV", "other")]), vec![("Dev", "make dev", "your list")]),
        // Two of his of one name: the first. Two of the folder's of one name stay as the folder's files gave them.
        (
            mine(&[("web", "first"), ("WEB", "second")]),
            files(&[("build", "npm run build"), ("build", "again")]),
            vec![("web", "first", "your list"), ("build", "npm run build", "package.json"), ("build", "again", "package.json")],
        ),
        (mine(&[("a", "1"), ("b", "2"), ("c", "3")]), files(&[("b", "20"), ("d", "4")]), vec![
            ("a", "1", "your list"),
            ("b", "2", "your list"),
            ("c", "3", "your list"),
            ("d", "4", "package.json"),
        ]),
    ];
    for (n, (his, theirs, says)) in table.into_iter().enumerate() {
        assert_eq!(said(&merge_services(his, theirs)), says, "row {}", n + 1);
    }
}

#[test]
fn two_hundred_entries_are_read_and_a_folder_is_shown_the_most_that_a_list_holds() {
    let mut text = String::new();
    for n in 0..200 {
        text.push_str(&format!("[[service]]\nname = \"job-{n:03}\"\ncommand = \"make job-{n:03}\"\nproject = \"/work/app\"\n"));
    }
    let services = read(&text);
    assert_eq!((services.list.len(), services.problems.len()), (200, 0), "the file may hold as many as a person writes");
    let shown = own_services(&services.list, &[Path::new("/work/app")], None);
    assert_eq!(shown.len(), OWN_SERVICES_MOST, "a list of a folder is a card of rows to choose from");
    assert_eq!((shown[0].name.as_str(), shown[OWN_SERVICES_MOST - 1].name.as_str()), ("job-000", "job-031"), "the first are the ones kept, in the order written");
    // Merged with a full list of the folder's own, his come first and the whole is still the most that a list holds in rows he can see: his, then theirs.
    let theirs: Vec<ProjectService> = (0..SERVICES_MOST).map(|n| found(&format!("task-{n}"), "make", ServiceSource::Makefile)).collect();
    let both = merge_services(shown, theirs);
    assert_eq!(both.len(), 2 * SERVICES_MOST);
    assert_eq!(both[0].source, ServiceSource::Config);
    assert_eq!(both[SERVICES_MOST].source, ServiceSource::Makefile);
}

#[test]
fn an_entry_whose_project_is_not_open_has_no_row_in_a_list_that_is_not_its_projects() {
    // The config may keep commands for projects that are closed or gone: they are in the file and in no list but their own project's.
    let entries = [entry("web", "npm run dev", "/work/closed")];
    assert!(own_services(&entries, &[Path::new("/work/app")], None).is_empty());
    assert_eq!(own_services(&entries, &[Path::new("/work/closed")], None).len(), 1);
}

