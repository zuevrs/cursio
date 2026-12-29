//! An agent is on the Mac when its own program is, and an adapter that its Thread could fetch is no sign of it (`been_here`, `missing_program`, `wanted_ahead`). The three agents that go
//! through an npm adapter are the table: a Mac with omp, OpenCode and dsh and with none of them (the owner's, with no Codex and no Claude Code, where a Thread of either fetched the
//! adapter's own copy of the program and ran it against the vendor's servers); a Mac with one of them; and what is left behind where an agent was, or never was. No `npm` runs and no agent:
//! a stand-in program is a file that exits.

use super::*;
use crate::testkit::scratch::Scratch;

/// The agents that go through an adapter, each with its program and the line that a Thread of it runs after the `--` of `cursio acp`.
fn agents() -> Vec<(Adapter, &'static str, Vec<String>)> {
    known()
        .into_iter()
        .map(|adapter| {
            let program = vendors::by_key(adapter.name).expect("an adapter is of a card").spec().tui_binary;
            let line = vec!["npx".to_string(), "-y".to_string(), adapter.spec()];
            (adapter, program, line)
        })
        .collect()
}

/// A Mac whose programs are `programs`, each a file that exits, in one folder that is its whole PATH; and the folder where the adapters are kept.
fn mac(scratch: &Scratch, programs: &[&str]) -> Where {
    let root = scratch.create().to_path_buf();
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    #[cfg(unix)]
    for program in programs {
        let _ = crate::testkit::stage::executable(&bin.join(program), "#!/bin/sh\nexit 0\n");
    }
    #[cfg(not(unix))]
    assert!(programs.is_empty(), "a stand-in program is made on a Unix only");
    Where { home: root.join("adapters"), path: bin.into_os_string() }
}

/// What an agent leaves where it was, or where another computer's sign-in was copied: its own folder with a file of its own in it, and an adapter that a window of an older Cursio
/// put on the computer ahead of a Thread.
fn leftovers(w: &Where) {
    let root = w.home.parent().unwrap();
    for (folder, file) in [(".claude", "settings.json"), (".codex", "config.toml"), (".pi", "settings.json")] {
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::write(root.join(folder).join(file), "{}").unwrap();
    }
    for (adapter, ..) in agents() {
        let folder = format!("{}-{}", adapter.name, adapter.pin.as_deref().unwrap_or("1.0.0"));
        fs::create_dir_all(w.home.join(&folder)).unwrap();
        write_pointer(&w.home, adapter.name, "current", &folder).unwrap();
    }
}

#[test]
fn the_agents_that_go_through_an_adapter_are_the_ones_the_table_below_is_about() {
    let names: Vec<&str> = agents().iter().map(|(adapter, ..)| adapter.name).collect();
    for name in ["claude", "codex", "pi"] {
        assert!(names.contains(&name), "{name} goes through an adapter: {names:?}");
    }
}

#[test]
fn a_mac_with_none_of_them_has_none_of_them_whatever_is_left_behind() {
    let scratch = Scratch::new("present-none");
    // Omp, OpenCode and dsh are there (and the launcher of an adapter, which is no agent): none of the three that go through an adapter is.
    let programs: &[&str] = if cfg!(unix) { &["omp", "opencode", "dsh", "npx", "node", "npm", "claudex"] } else { &[] };
    let w = mac(&scratch, programs);
    leftovers(&w);
    for (adapter, program, line) in agents() {
        assert!(!been_here(&w, &adapter), "{}: a folder, a sign-in file and an adapter that is in place do not make its program", adapter.name);
        assert_eq!(missing_program(&w, &line), Some(program), "{}: a Thread of it has nothing to run but the copy that the adapter would fetch", adapter.name);
    }
    assert!(wanted_ahead(&w, &|adapter| been_here(&w, adapter)).is_empty(), "a window puts no adapter on a Mac for an agent that is not on it");
}

#[cfg(unix)]
#[test]
fn a_mac_with_one_of_them_has_that_one_and_no_other() {
    for (here, program, _) in agents() {
        let scratch = Scratch::new(&format!("present-only-{}", here.name));
        let w = mac(&scratch, &[program, "npx"]);
        for (adapter, other, line) in agents() {
            let this_one = adapter.name == here.name;
            assert_eq!(been_here(&w, &adapter), this_one, "{} with only {program} on the Mac", adapter.name);
            assert_eq!(missing_program(&w, &line), if this_one { None } else { Some(other) }, "{} with only {program} on the Mac", adapter.name);
        }
        let wanted: Vec<&str> = wanted_ahead(&w, &|adapter| been_here(&w, adapter)).iter().map(|adapter| adapter.name).collect();
        assert_eq!(wanted, [here.name], "a window puts ahead the adapter of the agent that is on the Mac, and of none other");
    }
}

#[cfg(unix)]
#[test]
fn what_is_not_a_program_of_the_agent_is_not_the_agent() {
    for (adapter, program, line) in agents() {
        for (at, how) in ["a file that cannot be run", "a folder of that name", "a program whose name only begins with it"].into_iter().enumerate() {
            let scratch = Scratch::new(&format!("present-not-a-program-{}-{at}", adapter.name));
            let w = mac(&scratch, &[]);
            let bin = PathBuf::from(&w.path);
            match at {
                0 => {
                    let _ = crate::testkit::stage::with_mode(&bin.join(program), "#!/bin/sh\nexit 0\n", 0o644);
                }
                1 => fs::create_dir_all(bin.join(program)).unwrap(),
                _ => {
                    let _ = crate::testkit::stage::executable(&bin.join(format!("{program}x")), "#!/bin/sh\nexit 0\n");
                }
            }
            assert!(!been_here(&w, &adapter), "{}: {how} is no program of it", adapter.name);
            assert_eq!(missing_program(&w, &line), Some(program), "{}: {how}", adapter.name);
        }
    }
}

#[test]
fn a_line_that_is_no_adapters_is_not_asked_whether_its_agent_is_there() {
    let scratch = Scratch::new("present-other-lines");
    let w = mac(&scratch, &[]);
    let package = known().into_iter().find(|adapter| adapter.name == "claude").map(|adapter| adapter.package).expect("Claude Code goes through an adapter");
    let words = |line: &[&str]| -> Vec<String> { line.iter().map(|word| word.to_string()).collect() };
    for (what, line) in [
        ("another agent's own start", words(&["opencode", "acp"])),
        ("a package that is no adapter", words(&["npx", "-y", "left-pad"])),
        ("nothing", words(&[])),
        ("the agent's own program", words(&["claude"])),
        ("a flag of npx that this does not read", words(&["npx", "--package", "left-pad", "claude"])),
    ] {
        assert_eq!(missing_program(&w, &line), None, "{what} is not an adapter's line");
    }
    // The person's own version of the adapter is npx's own choice and is run as it was asked: the person who wrote it knows what is on the Mac.
    let own_version = words(&["npx", "-y", &format!("{package}@0.0.1")]);
    assert_eq!(missing_program(&w, &own_version), None, "a version that the card does not name is the person's");
}
