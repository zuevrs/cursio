//! Cursio's tools on the lists of Droid, Antigravity and Gemini CLI by the agents' own commands (`cursio mcp install droid`, `antigravity`, `gemini`). The commands were run against the real programs
//! (A1061b item 2, 2026-11-22; Droid 1.17.0, `agy` 1.5.14, Gemini CLI 0.68.0; each in a private home): `droid mcp add cursio -- PROGRAM mcp` and `agy mcp add cursio -- PROGRAM mcp` wrote the entry
//! (Droid with a `type` and `disabled: false`, `agy` with `disabled: false`), `gemini mcp add -s user cursio PROGRAM mcp` wrote `command` and `args`, and each `list` showed it and each `remove` took it
//! off. So what these tests prove is only that the machinery gives each program exactly the words that were typed and reads back the entry that the program writes, in the place the card names. The
//! program in them is a stand-in `sh` script of the test's own, the only folder of its PATH, in a home of its own; never a real agent.
//!
//! What no run showed: the words of a level (`--read-only`, `--screen`) that come AFTER the program's own `mcp` were not typed against any of the three, so the stand-in passes them on as the programs'
//! own argument parsing is expected to. The page reads the entry back from the file, so an agent that swallowed such a word would show as another level, never as a lie.

use super::VendorId;
use crate::mcp_setup::Agent;

fn agent(vendor: VendorId) -> Agent {
    Agent::all().iter().copied().find(|agent| VendorId::from(*agent) == vendor).expect("the agent is one that `cursio mcp install` knows")
}

/// What was typed against the real program of each agent.
struct Typed {
    vendor: VendorId,
    title: &'static str,
    /// The words of `add` before the program's own path.
    lead: &'static [&'static str],
    /// The words of `remove`.
    remove: &'static [&'static str],
}

const TYPED: [Typed; 3] = [
    Typed { vendor: VendorId::Droid, title: "Droid", lead: &["mcp", "add", "cursio", "--"], remove: &["mcp", "remove", "cursio"] },
    Typed { vendor: VendorId::Antigravity, title: "Antigravity", lead: &["mcp", "add", "cursio", "--"], remove: &["mcp", "remove", "cursio"] },
    Typed { vendor: VendorId::Gemini, title: "Gemini CLI", lead: &["mcp", "add", "-s", "user", "cursio"], remove: &["mcp", "remove", "-s", "user", "cursio"] },
];

#[test]
fn the_machinery_gives_each_agent_the_words_that_were_typed_against_its_real_program() {
    let exe = std::path::Path::new("/opt/cursio/cursio");
    for typed in &TYPED {
        let agent = agent(typed.vendor);
        let (remove, add) = agent.commands(exe, &[]).unwrap_or_else(|| panic!("{} has a command for it", typed.title));
        let mut want_add = typed.lead.to_vec();
        want_add.extend(["/opt/cursio/cursio", "mcp"]);
        assert_eq!(add, want_add, "SEEN: this is the line of {} whose result was the file the card names", typed.title);
        assert_eq!(remove, typed.remove, "SEEN: the line of {} that took the entry off", typed.title);
        let (_, with_words) = agent.commands(exe, &["--read-only".to_string()]).unwrap();
        assert_eq!(&with_words[typed.lead.len()..], ["/opt/cursio/cursio", "mcp", "--read-only"], "what Cursio's tools are started with comes after the program, as it does for the other agents");
        assert!(agent.entry(exe, &[]).is_none(), "its own command writes the entry, so Cursio writes none for {}", typed.title);
    }
}

#[test]
fn each_card_names_the_file_that_its_program_was_seen_to_write_and_is_given_tools() {
    // The file is counted from the agent's own folder, except where the card says it is in the home root (Antigravity's customization root is beside its state root).
    let want = [(VendorId::Droid, "mcp.json", false), (VendorId::Antigravity, ".gemini/config/mcp_config.json", true), (VendorId::Gemini, "settings.json", false)];
    for (vendor, file, in_home_root) in want {
        let spec = vendor.spec();
        assert!(spec.mcp_install, "{} is given tools by its own command", spec.key);
        assert_eq!(spec.mcp_config_rel, Some(file), "{}: the file the real program wrote", spec.key);
        assert_eq!(spec.mcp_config_in_home_root, in_home_root, "{}", spec.key);
        match spec.mcp_shape {
            Some(super::McpConfigShape::StandardMcpServers { top_key }) => assert_eq!(top_key, "mcpServers", "{}", spec.key),
            _ => panic!("{}: the entries are under `mcpServers`", spec.key),
        }
    }
}

#[cfg(unix)]
mod stand_in {
    use super::*;
    use crate::agent_files_tests::states::{child_folder, run_child_with};
    use crate::mcp_setup::{self, Line, Standing};
    use crate::testkit::scratch::Scratch;
    use crate::testkit::stage::{executable, first_run};
    use std::path::{Path, PathBuf};

    /// The program of one agent, as far as the two commands go. `add` checks the words that were typed (`@LEAD@`, then the program's path and its words), writes its file as it was seen (`@TYPE@` and
    /// `@DISABLED@` are the keys that only some programs wrote) and remembers the words it was given in `argv.log`, one on each line; `remove` checks its words and leaves the file with no server;
    /// anything else is refused as an unknown command.
    const PROGRAM: &str = r#"#!/bin/sh
here="$(dirname "$0")/.."
if [ "$#" -eq 0 ]; then exit 0; fi
for word in "$@"; do printf '%s\n' "$word"; done > "$here/argv.log"
folder="$HOME/@DIR@"
file="$folder/@FILE@"
if [ "$1" = mcp ] && [ "$2" = add ]; then
  case "$*" in "@LEAD@ "*) ;; *) echo "error: unexpected words after add" >&2; exit 2 ;; esac
  shift @SHIFT@
  command="$1"; shift
  list=""
  for word in "$@"; do list="$list${list:+, }\"$word\""; done
  mkdir -p "$folder"
  printf '{\n  "mcpServers": {\n    "cursio": {\n@TYPE@      "command": "%s",\n      "args": [%s]@DISABLED@\n    }\n  }\n}\n' "$command" "$list" > "$file"
  echo "added"
  exit 0
fi
if [ "$1" = mcp ] && [ "$2" = remove ]; then
  case "$*" in "@REMOVE@") ;; *) echo "error: unexpected words after remove" >&2; exit 2 ;; esac
  mkdir -p "$folder"
  printf '{\n  "mcpServers": {}\n}\n' > "$file"
  exit 0
fi
echo "error: unknown command" >&2
exit 2
"#;

    /// Where one agent's real program wrote its file, and which keys it wrote, as it was seen.
    struct Wrote {
        program: &'static str,
        /// The folder of the file, counted from the home.
        dir: &'static str,
        file: &'static str,
        /// Droid wrote `"type": "stdio"` in front of the command.
        typed: bool,
        /// Droid and `agy` wrote `"disabled": false` after the arguments.
        disabled: bool,
    }

    fn wrote(vendor: VendorId) -> Wrote {
        match vendor {
            VendorId::Droid => Wrote { program: "droid", dir: ".factory", file: "mcp.json", typed: true, disabled: true },
            VendorId::Antigravity => Wrote { program: "agy", dir: ".gemini/config", file: "mcp_config.json", typed: false, disabled: true },
            VendorId::Gemini => Wrote { program: "gemini", dir: ".gemini", file: "settings.json", typed: false, disabled: false },
            other => panic!("no stand-in for {other:?}"),
        }
    }

    fn script(typed: &Typed) -> String {
        let wrote = wrote(typed.vendor);
        PROGRAM
            .replace("@DIR@", wrote.dir)
            .replace("@FILE@", wrote.file)
            .replace("@LEAD@", &typed.lead.join(" "))
            .replace("@SHIFT@", &typed.lead.len().to_string())
            .replace("@REMOVE@", &typed.remove.join(" "))
            .replace("@TYPE@", if wrote.typed { "      \"type\": \"stdio\",\\n" } else { "" })
            .replace("@DISABLED@", if wrote.disabled { ",\\n      \"disabled\": false" } else { "" })
    }

    /// What one step said and left, read by the test that asked for it.
    struct Step {
        lines: Vec<Line>,
        argv: Vec<String>,
        file: Option<serde_json::Value>,
        listed: String,
        standing: String,
    }

    /// The things a person does with one agent, run in a child (a home and a PATH of its own: `HOME` and `PATH` are the process's, and a test must not move them): put Cursio's tools on its list
    /// (step 1), put them on again with the words of a level (step 2), take them off (step 3). With `no_program` the PATH has no program of the agent's and only step 1 is run. In the child this
    /// runs the steps when the agent is the one that the parent named, and returns None either way; in the test's own process it starts the child and returns what the child left.
    fn run(test: &str, typed: &Typed, no_program: bool) -> Option<Vec<Step>> {
        let agent = agent(typed.vendor);
        let wrote = wrote(typed.vendor);
        if let Some(folder) = child_folder() {
            if std::fs::read_to_string(folder.join("which")).unwrap_or_default().trim() != typed.title {
                return None;
            }
            let exe = PathBuf::from("/opt/cursio/cursio");
            let home = PathBuf::from(std::env::var_os("HOME").expect("the child has a home"));
            if !no_program {
                first_run(&executable(&folder.join("bin").join(wrote.program), script(typed)));
            }
            let record = |step: usize, lines: Vec<Line>| {
                let said = lines.iter().map(|line| format!("{}{}", if line.bad { "BAD " } else { "" }, line.text)).collect::<Vec<_>>().join("\n");
                std::fs::write(folder.join(format!("said{step}")), said).unwrap();
                let _ = std::fs::copy(folder.join("argv.log"), folder.join(format!("argv{step}")));
                let _ = std::fs::copy(home.join(wrote.dir).join(wrote.file), folder.join(format!("file{step}")));
                let listed = mcp_setup::listed(agent);
                std::fs::write(folder.join(format!("listed{step}")), format!("{listed:?}")).unwrap();
                std::fs::write(folder.join(format!("standing{step}")), format!("{:?}", mcp_setup::standing(listed, &exe))).unwrap();
            };
            record(1, mcp_setup::change_one(agent, false, false, false, &[], &exe));
            if !no_program {
                let _ = std::fs::remove_file(folder.join("argv.log"));
                record(2, mcp_setup::change_one(agent, false, false, false, &["--read-only".to_string()], &exe));
                let _ = std::fs::remove_file(folder.join("argv.log"));
                record(3, mcp_setup::change_one(agent, true, false, false, &[], &exe));
            }
            return None;
        }
        let scratch = Scratch::new(&format!("{}-mcp-stand-in-{}", wrote.program, if no_program { "none" } else { "run" }));
        let folder = scratch.create().to_path_buf();
        let home = folder.join("home");
        std::fs::create_dir_all(folder.join("bin")).unwrap();
        std::fs::create_dir_all(home.join(wrote.dir)).unwrap();
        std::fs::write(folder.join("which"), typed.title).unwrap();
        let path = format!("{}:/usr/bin:/bin", folder.join("bin").display());
        // Droid reads the folder that HOLDS its own from `FACTORY_HOME_OVERRIDE`: a person's own value is put back where the test's home is.
        run_child_with(test, &folder, &home, &[("PATH", Path::new(&path)), ("CURSIO_PATH_ONLY", Path::new("1")), ("FACTORY_HOME_OVERRIDE", home.as_path())]);
        let read = |name: String| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
        Some(
            (1..=3)
                .filter(|step| !read(format!("said{step}")).is_empty())
                .map(|step| Step {
                    lines: read(format!("said{step}"))
                        .lines()
                        .map(|line| match line.strip_prefix("BAD ") {
                            Some(text) => Line::failed(text.to_string()),
                            None => Line { text: line.to_string(), bad: false },
                        })
                        .collect(),
                    argv: read(format!("argv{step}")).lines().map(str::to_string).collect(),
                    file: serde_json::from_str(&read(format!("file{step}"))).ok(),
                    listed: read(format!("listed{step}")),
                    standing: read(format!("standing{step}")),
                })
                .collect(),
        )
    }

    /// The test's own full path, which `run_child_with` runs again alone in the child.
    macro_rules! me {
        ($name:literal) => {
            concat!("vendors::mcp_cli_cards_tests::stand_in::", $name)
        };
    }

    #[test]
    fn each_agent_is_given_the_seen_words_and_what_its_program_wrote_is_read_back_with_the_words_of_a_level_and_taken_off() {
        for typed in &TYPED {
            let test = me!("each_agent_is_given_the_seen_words_and_what_its_program_wrote_is_read_back_with_the_words_of_a_level_and_taken_off");
            let Some(steps) = run(test, typed, false) else { continue };
            let title = typed.title;
            assert_eq!(steps.len(), 3, "{title}: three steps were run");
            let (put_on, with_level, took_off) = (&steps[0], &steps[1], &steps[2]);

            let mut want_add = typed.lead.iter().map(|word| word.to_string()).collect::<Vec<_>>();
            want_add.extend(["/opt/cursio/cursio".to_string(), "mcp".to_string()]);
            assert_eq!(put_on.argv, want_add, "{title}: the program was given exactly the words that were typed against the real one");
            assert_eq!(put_on.lines.len(), 1, "{title}: {:?}", put_on.lines);
            assert!(!put_on.lines[0].bad && put_on.lines[0].text.starts_with(&format!("{title}: Cursio's tools are on its list (/opt/cursio/cursio mcp)")), "{title}: {:?}", put_on.lines);
            assert!(put_on.listed.contains("Yes") && put_on.listed.contains("/opt/cursio/cursio") && put_on.listed.contains("\"mcp\""), "{title}: Cursio reads back what the program wrote, in the place the card names: {}", put_on.listed);
            assert_eq!(put_on.standing, format!("{:?}", Standing::Current(Vec::new())), "{title}: and it says that this Cursio is the one that the agent starts");
            // The keys that only some programs wrote do not stop Cursio from finding its tools in the entry.
            let wrote = wrote(typed.vendor);
            let entry = put_on.file.as_ref().expect("the program wrote its file")["mcpServers"]["cursio"].clone();
            assert_eq!(entry["command"], "/opt/cursio/cursio", "{title}: {entry}");
            assert_eq!(entry.get("type").is_some(), wrote.typed, "{title}: only Droid wrote a `type`: {entry}");
            assert_eq!(entry.get("disabled").is_some(), wrote.disabled, "{title}: Droid and `agy` wrote `disabled: false`: {entry}");
            if wrote.disabled {
                assert_eq!(entry["disabled"], false, "{title}: an entry that the program wrote is not turned off");
            }

            want_add.push("--read-only".to_string());
            assert_eq!(with_level.argv, want_add, "{title}: the words of a level come after the program's own");
            assert_eq!(with_level.standing, format!("{:?}", Standing::Current(vec!["--read-only".to_string()])), "{title}: and are read back as the level that the entry holds");

            assert_eq!(took_off.argv, typed.remove, "{title}: the words that were typed against the real program");
            assert_eq!(took_off.lines, [Line { text: format!("{title}: Cursio's tools are off its list"), bad: false }], "{title}");
            assert_eq!(took_off.file, Some(serde_json::json!({ "mcpServers": {} })), "{title}: the stand-in left the file with no server");
            assert!(took_off.listed.contains("Not"), "{title}: nothing is on the list now: {}", took_off.listed);
            assert_eq!(took_off.standing, format!("{:?}", Standing::Absent), "{title}");
        }
    }

    #[test]
    fn where_the_program_is_not_on_the_path_it_is_said_and_nothing_is_written() {
        for typed in &TYPED {
            let test = me!("where_the_program_is_not_on_the_path_it_is_said_and_nothing_is_written");
            let Some(steps) = run(test, typed, true) else { continue };
            let title = typed.title;
            assert_eq!(steps.len(), 1, "{title}: only the first step is run where nothing is there to run");
            assert_eq!(steps[0].lines, [Line { text: format!("{title} is not installed here"), bad: true }], "{title}: named, and not here: that is a fault to say");
            assert!(steps[0].argv.is_empty() && steps[0].file.is_none(), "{title}: nothing was run and nothing was written");
            assert!(steps[0].listed.contains("Not"), "{title}: and nothing is on its list: {}", steps[0].listed);
        }
    }
}
