//! The ledger of the Library (`installed.toml`) is ONE file for the files of every agent, and the turn that a change of an agent's file
//! takes (`install::hold`) is of that file's folder. So two changes of files of two agents at the same moment each read the ledger as it
//! was and write it whole: the one that writes second takes away what the first put in it, and the first agent's file holds an entry
//! that the ledger does not know is Cursio's, which Cursio never takes out (b45). The ledger's read, change and write are one turn.
//! Every file is in a folder of the test's own.

use super::*;
use std::sync::Barrier;

fn home(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-library-ledger-{name}-{}", std::process::id()));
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
fn changes_of_the_files_of_two_agents_at_once_both_stay_in_the_ledger() {
    for round in 0..60 {
        let home = home(&format!("two-agents-{round}"));
        std::fs::create_dir_all(home.join(".cursor")).unwrap();
        std::fs::create_dir_all(home.join(".gemini")).unwrap();
        let library = Library::at(home.join("lib"));
        library.add_server(Server::stdio("docs", "npx", &["-y", "docs-server"]), false).unwrap();
        library.add_server(Server::remote("wiki", "https://wiki.example.com/mcp"), false).unwrap();
        let folders = Folders::under(&home);
        for file in [folders.cursor.join("mcp.json"), folders.gemini.join("settings.json")] {
            std::fs::write(&file, "{\n  \"mcpServers\": {}\n}\n").unwrap();
        }
        // Each plan is made from its own agent's file as it is now, as two windows that look at the Library together would make them.
        let asks = [(Agent::Cursor, "docs"), (Agent::Gemini, "wiki")];
        let plans: Vec<Plan> =
            asks.iter().map(|(agent, name)| servers_plan(&library, &folders, *agent, &[name.to_string()], false).unwrap()).collect();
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
        for (lines, (_, server)) in told.iter().zip(asks) {
            assert!(lines.iter().all(|line| !line.bad), "round {round}: {server}: files of two agents do not wait for each other and do not fail: {}", said(lines));
        }
        let ledger = std::fs::read_to_string(library.ledger_file()).unwrap_or_default();
        for (agent, server) in asks {
            let file = std::fs::read_to_string(folders.mcp_file(agent)).unwrap();
            assert!(file.contains(server), "round {round}: {server} was said to be put, and it is not in the file of {agent:?}: {file}");
            assert!(
                ledger.contains(&format!("server = \"{server}\"")),
                "round {round}: {server} is in the file of {agent:?} and the ledger does not know it (the other change wrote over it): {ledger}"
            );
        }
        let _ = std::fs::remove_dir_all(&home);
    }
}
