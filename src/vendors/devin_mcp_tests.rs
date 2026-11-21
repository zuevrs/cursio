//! Cursio's tools on the list of Devin CLI's tool servers (`cursio mcp install devin`). The real program was run on 2026-11-21 (3000.14.30821, no account): `devin mcp add -s user NAME --
//! COMMAND ARGS` wrote `<home>/.config/devin/mcp_config.json` as `{"mcpServers": {NAME: {"command", "args", "transport": "stdio"}}}`, and under the team settings of an organization that turns
//! servers off it printed `MCP servers are disabled by your organization` and wrote nothing. The card installs through that command (`mcp_install`), so what these tests prove is that the
//! machinery gives the command exactly the words that were typed, reads back the entry that the program writes, and tells a refusal in the program's own words. The program in them is a stand-in
//! `sh` script of the test's own, the only folder of its PATH, in a home of its own; never a real Devin.
//!
//! What no run showed: the exit code of a refused `add` and the stream its line went to, so the stand-in refuses with 1 on its error output as every other agent's does (an assumption, said in
//! the test), and what `devin mcp remove NAME --scope user` does (it was not run: the stand-in takes it because the page of its commands has it).

use super::VendorId;
use crate::mcp_setup::Agent;

fn agent() -> Agent {
    Agent::all().iter().copied().find(|agent| VendorId::from(*agent) == VendorId::Devin).expect("Devin is one of the agents that `cursio mcp install` knows")
}

#[test]
fn the_machinery_gives_devin_the_words_that_were_typed_against_the_real_program() {
    let exe = std::path::Path::new("/opt/cursio/cursio");
    let (remove, add) = agent().commands(exe, &[]).expect("Devin has a command for it");
    assert_eq!(add, ["mcp", "add", "-s", "user", "cursio", "--", "/opt/cursio/cursio", "mcp"], "SEEN: this is the line whose result was the file below");
    assert_eq!(remove, ["mcp", "remove", "cursio", "--scope", "user"], "the page's word: this one was not run");
    let (_, with_words) = agent().commands(exe, &["--only".to_string(), "chat".to_string()]).unwrap();
    assert_eq!(&with_words[6..], ["/opt/cursio/cursio", "mcp", "--only", "chat"], "what Cursio's tools are started with comes after the program, as it does for the other agents");
    assert!(agent().entry(exe, &[]).is_none(), "its own command writes the entry, so Cursio writes none");
}

#[cfg(unix)]
mod stand_in {
    use super::*;
    use crate::agent_files_tests::states::{child_folder, run_child_with};
    use crate::mcp_setup::{self, Line, Standing};
    use crate::testkit::scratch::Scratch;
    use crate::testkit::stage::{executable, first_run};
    use std::path::{Path, PathBuf};

    /// The program `devin`, as far as the two commands go: `mcp add -s user NAME -- COMMAND ARGS` writes the file as it was seen (and remembers the words it was given in `argv.log`, one on
    /// each line), `mcp remove NAME --scope user` takes the file away, and anything else is refused as an unknown command. `REFUSE` in its folder says what it refuses with.
    const DEVIN: &str = r#"#!/bin/sh
here="$(dirname "$0")/.."
if [ "$#" -eq 0 ]; then exit 0; fi
for word in "$@"; do printf '%s\n' "$word"; done > "$here/argv.log"
if [ -f "$here/refuse" ]; then cat "$here/refuse" >&2; exit 1; fi
file="$HOME/.config/devin/mcp_config.json"
if [ "$1" = mcp ] && [ "$2" = add ]; then
  [ "$3" = -s ] && [ "$4" = user ] && [ "$6" = -- ] || { echo "error: unexpected words after add" >&2; exit 2; }
  name="$5"; command="$7"; shift 7
  list=""
  for word in "$@"; do list="$list${list:+, }\"$word\""; done
  mkdir -p "$HOME/.config/devin"
  printf '{\n  "mcpServers": {\n    "%s": {\n      "command": "%s",\n      "args": [%s],\n      "transport": "stdio"\n    }\n  }\n}\n' "$name" "$command" "$list" > "$file"
  echo "Added MCP server $name"
  exit 0
fi
if [ "$1" = mcp ] && [ "$2" = remove ]; then
  [ "$4" = --scope ] && [ "$5" = user ] || { echo "error: unexpected words after remove" >&2; exit 2; }
  rm -f "$file"
  exit 0
fi
echo "error: unknown command" >&2
exit 2
"#;

    /// What a run of `change_one` said and left, read by the test that asked for it.
    struct Left {
        lines: Vec<Line>,
        argv: Vec<String>,
        file: Option<String>,
        listed: String,
        standing: String,
    }

    /// Runs `change_one` for Devin in a child (a home and a PATH of its own: `HOME` and `PATH` are the process's, and a test must not move them). `before` is the file that the person has when it
    /// begins, `refuse` what the program refuses with (nothing: it does what it is asked), and `ways` says `remove` (the verb), `no program` (no `devin` on the PATH) and `all` (Devin was not named).
    fn run(test: &str, before: Option<&str>, refuse: Option<&str>, ways: &[&str]) -> Left {
        if let Some(folder) = child_folder() {
            let exe = PathBuf::from("/opt/cursio/cursio");
            let ways = std::fs::read_to_string(folder.join("ways")).unwrap_or_default();
            let has = |way: &str| ways.lines().any(|line| line == way);
            if !has("no program") {
                first_run(&executable(&folder.join("bin").join("devin"), DEVIN));
            }
            let lines = mcp_setup::change_one(agent(), has("remove"), false, has("all"), &[], &exe);
            let said = lines.iter().map(|line| format!("{}{}", if line.bad { "BAD " } else { "" }, line.text)).collect::<Vec<_>>().join("\n");
            std::fs::write(folder.join("said"), said).unwrap();
            let listed = mcp_setup::listed(agent());
            std::fs::write(folder.join("listed"), format!("{listed:?}")).unwrap();
            std::fs::write(folder.join("standing"), format!("{:?}", mcp_setup::standing(listed, &exe))).unwrap();
            return Left { lines, argv: Vec::new(), file: None, listed: String::new(), standing: String::new() };
        }
        let scratch = Scratch::new("devin-mcp-stand-in");
        let folder = scratch.create().to_path_buf();
        let home = folder.join("home");
        std::fs::create_dir_all(folder.join("bin")).unwrap();
        std::fs::create_dir_all(home.join(".config/devin")).unwrap();
        if let Some(text) = before {
            std::fs::write(home.join(".config/devin/mcp_config.json"), text).unwrap();
        }
        if let Some(words) = refuse {
            std::fs::write(folder.join("refuse"), format!("{words}\n")).unwrap();
        }
        std::fs::write(folder.join("ways"), ways.join("\n")).unwrap();
        let path = format!("{}:/usr/bin:/bin", folder.join("bin").display());
        run_child_with(test, &folder, &home, &[("PATH", Path::new(&path)), ("CURSIO_PATH_ONLY", Path::new("1"))]);
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
        Left {
            lines: read("said")
                .lines()
                .map(|line| match line.strip_prefix("BAD ") {
                    Some(text) => Line::failed(text.to_string()),
                    None => Line { text: line.to_string(), bad: false },
                })
                .collect(),
            argv: read("argv.log").lines().map(str::to_string).collect(),
            file: std::fs::read_to_string(home.join(".config/devin/mcp_config.json")).ok(),
            listed: read("listed"),
            standing: read("standing"),
        }
    }

    /// The test's own full path, which `run_child_with` runs again alone in the child.
    macro_rules! me {
        ($name:literal) => {
            concat!("vendors::devin_mcp_tests::stand_in::", $name)
        };
    }

    #[test]
    fn install_runs_the_seen_command_and_reads_back_the_entry_that_the_program_wrote() {
        if child_folder().is_some() {
            run("", None, None, &[]);
            return;
        }
        let left = run(me!("install_runs_the_seen_command_and_reads_back_the_entry_that_the_program_wrote"), None, None, &[]);
        assert_eq!(left.argv, ["mcp", "add", "-s", "user", "cursio", "--", "/opt/cursio/cursio", "mcp"], "the program was given exactly the words that were typed against the real one");
        assert_eq!(left.lines.len(), 1, "{:?}", left.lines);
        assert!(!left.lines[0].bad && left.lines[0].text.starts_with("Devin: Cursio's tools are on its list (/opt/cursio/cursio mcp)"), "{:?}", left.lines);
        let written: serde_json::Value = serde_json::from_str(left.file.as_deref().expect("the program wrote the file")).unwrap();
        assert_eq!(written, serde_json::json!({ "mcpServers": { "cursio": { "command": "/opt/cursio/cursio", "args": ["mcp"], "transport": "stdio" } } }), "the shape that was seen");
        assert!(left.listed.contains("Yes") && left.listed.contains("/opt/cursio/cursio") && left.listed.contains("\"mcp\""), "Cursio reads back what the program wrote, in the place the card names: {}", left.listed);
        assert_eq!(left.standing, format!("{:?}", Standing::Current(Vec::new())), "and it says that this Cursio is the one that Devin starts");
    }

    #[test]
    fn the_second_install_asks_for_the_old_entry_to_go_first_and_the_list_has_one_cursio() {
        if child_folder().is_some() {
            run("", None, None, &[]);
            return;
        }
        let old = "{\n  \"mcpServers\": {\n    \"cursio\": { \"command\": \"/old/cursio\", \"args\": [\"mcp\"], \"transport\": \"stdio\" }\n  }\n}\n";
        let left = run(me!("the_second_install_asks_for_the_old_entry_to_go_first_and_the_list_has_one_cursio"), Some(old), None, &[]);
        let written: serde_json::Value = serde_json::from_str(left.file.as_deref().expect("a list")).unwrap();
        assert_eq!(written["mcpServers"]["cursio"]["command"], "/opt/cursio/cursio", "what is on the list is what was asked for now: {written}");
        assert_eq!(written["mcpServers"].as_object().unwrap().len(), 1);
    }

    #[test]
    fn uninstall_asks_devin_to_take_the_server_off_and_says_so() {
        if child_folder().is_some() {
            run("", None, None, &["remove"]);
            return;
        }
        let there = "{\n  \"mcpServers\": {\n    \"cursio\": { \"command\": \"/opt/cursio/cursio\", \"args\": [\"mcp\"], \"transport\": \"stdio\" }\n  }\n}\n";
        let left = run(me!("uninstall_asks_devin_to_take_the_server_off_and_says_so"), Some(there), None, &["remove"]);
        assert_eq!(left.argv, ["mcp", "remove", "cursio", "--scope", "user"]);
        assert_eq!(left.lines, [Line { text: "Devin: Cursio's tools are off its list".to_string(), bad: false }]);
        assert!(left.file.is_none(), "the stand-in took its file away");
    }

    /// ASSUMED, not seen: the real program printed `MCP servers are disabled by your organization` and wrote nothing, and which stream it used and what code it exited with were not looked at. Every other
    /// agent's program that refuses exits with a code and says why on its error output, so the stand-in does; if the real one exits with 0, Cursio says the tools are on the list when they are not
    /// (`mcp_setup::change_one` does not read the list again after `add`), and that is owed to one run of the real program.
    #[test]
    fn a_refusal_of_the_organization_reaches_the_person_as_the_programs_own_words_and_not_as_a_fault_of_cursios() {
        if child_folder().is_some() {
            run("", None, None, &[]);
            return;
        }
        let left = run(me!("a_refusal_of_the_organization_reaches_the_person_as_the_programs_own_words_and_not_as_a_fault_of_cursios"), None, Some("MCP servers are disabled by your organization"), &[]);
        assert_eq!(left.lines, [Line { text: "Devin: MCP servers are disabled by your organization".to_string(), bad: true }]);
        assert!(left.file.is_none(), "it wrote nothing, and Cursio wrote nothing in its place");
        assert!(left.listed.contains("Not"), "Cursio does not say that its tools are on the list: {}", left.listed);
    }

    #[test]
    fn where_devin_is_not_on_the_path_it_is_said_and_left_alone_when_it_was_not_named() {
        if child_folder().is_some() {
            run("", None, None, &[]);
            return;
        }
        let test = me!("where_devin_is_not_on_the_path_it_is_said_and_left_alone_when_it_was_not_named");
        let left = run(test, None, None, &["no program", "all"]);
        assert_eq!(left.lines, [Line { text: "Devin: not installed here, left alone".to_string(), bad: false }]);
        assert!(left.argv.is_empty() && left.file.is_none(), "nothing was run and nothing was written");
        let left = run(test, None, None, &["no program"]);
        assert_eq!(left.lines, [Line { text: "Devin is not installed here".to_string(), bad: true }], "named, and not here: that is a fault to say");
    }
}
