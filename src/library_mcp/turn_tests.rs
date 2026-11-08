//! Two changes of one agent's file at the same moment (a window and `cursio library`, or two windows): they take the folder's turn
//! (`install::hold`) as every other writer of an agent's file does, so that the second finds the file as the first left it and says
//! so ("changed while it was being looked at"), and does not write over it, nor meet the staging file that the first is writing.
//! Every file is in a folder of the test's own.

use super::*;
use std::sync::Barrier;

fn home(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-library-turns-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    // Spelled the way the files are found, so that paths can be compared (a temp folder is a link on a Mac).
    path.canonicalize().unwrap()
}

fn said(lines: &[Line]) -> String {
    lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[cfg_attr(windows, ignore = "the turn of a folder cannot be taken on Windows (a folder is not locked like a file there), so nobody has it and writers go on at once")]
#[test]
fn two_changes_of_one_agent_file_at_once_take_turns_and_neither_is_lost_nor_fails_in_the_disks_words() {
    for round in 0..40 {
        let home = home(&format!("two-{round}"));
        std::fs::create_dir_all(home.join(".cursor")).unwrap();
        let library = Library::at(home.join("lib"));
        library.add_server(Server::stdio("docs", "npx", &["-y", "docs-server"]), false).unwrap();
        library.add_server(Server::remote("wiki", "https://wiki.example.com/mcp"), false).unwrap();
        let folders = Folders::under(&home);
        let file = folders.cursor.join("mcp.json");
        std::fs::write(&file, "{\n  \"mcpServers\": {}\n}\n").unwrap();
        // Both plans are made from the file as it is now, as two windows that look at it together would make them.
        let servers = ["docs", "wiki"];
        let plans: Vec<Plan> =
            servers.iter().map(|name| servers_plan(&library, &folders, Agent::Cursor, &[name.to_string()], false).unwrap()).collect();
        let gate = Barrier::new(plans.len());
        let told: Vec<Vec<Line>> = std::thread::scope(|scope| {
            let threads: Vec<_> = plans
                .iter()
                .map(|plan| {
                    let (library, gate) = (&library, &gate);
                    scope.spawn(move || {
                        gate.wait();
                        apply(library, plan)
                    })
                })
                .collect();
            threads.into_iter().map(|thread| thread.join().unwrap()).collect()
        });
        let now: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        for (lines, server) in told.iter().zip(servers) {
            if lines.iter().all(|line| !line.bad) {
                assert!(now["mcpServers"][server].is_object(), "round {round}: {server} was said to be put, and it is not in the file: {now}");
            } else {
                let text = said(lines);
                assert!(text.contains("changed while it was being looked at"), "round {round}: {server} failed in other words: {text}");
            }
        }
        assert!(told.iter().any(|lines| lines.iter().all(|line| !line.bad)), "round {round}: nothing was written: {told:?}");
        // What is in the file is what the ledger says Cursio put there: no server that nobody knows of.
        let ledger = std::fs::read_to_string(library.ledger_file()).unwrap_or_default();
        for server in servers {
            if now["mcpServers"][server].is_object() {
                assert!(ledger.contains(&format!("server = \"{server}\"")), "round {round}: {server} is in the file and the ledger does not know it: {ledger}");
            }
        }
        let beside: Vec<_> = std::fs::read_dir(&folders.cursor).unwrap().flatten().map(|entry| entry.file_name()).collect();
        assert_eq!(beside.len(), 2, "round {round}: something is left beside the file (its copy is the other): {beside:?}");
        let _ = std::fs::remove_dir_all(&home);
    }
}
