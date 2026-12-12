//! Where the person's own shell says a program is, beside that it has it. A POSIX shell prints a `cursio-way:NAME:WAY` line after the `cursio-agent:NAME` of each program that has a way from the
//! root (an alias or a function has none). A program that only that shell finds, because a version manager or a startup file put its folder on the PATH of a terminal, is then found by its way like
//! any other: asked its version, asked whether it is signed in, and run, where a name alone could be none of those. The shell here is a program of the test's own, run once with no word first (the
//! system looks at a program the first time it runs).
#![cfg(unix)]

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage;

/// A POSIX shell of the test's own, called `sh`: the folder `bin` is first on its PATH, a function stands for an alias (it has no way), and it runs the last word it is given, as a shell does after `-c`.
fn shell_with(dir: &Path, bin: &Path) -> PathBuf {
    let body = format!("#!/bin/sh\nPATH='{}':\"$PATH\"\nexport PATH\nagent_func() {{ :; }}\nfor script; do :; done\neval \"$script\"\n", bin.display());
    let shell = stage::executable(&dir.join("sh"), body);
    stage::first_run(&shell);
    shell
}

#[test]
fn a_shell_says_where_a_program_is_and_has_no_way_to_give_for_a_function() {
    let scratch = Scratch::new("shell-ways");
    let dir = scratch.create().to_path_buf();
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let one = stage::executable(&bin.join("agent-one"), "#!/bin/sh\n");
    let shell = shell_with(&dir, &bin);
    let names: Vec<String> = ["agent-one", "agent_func", "agent-none"].map(String::from).to_vec();
    let has = ask_shell_patiently(&shell, &names, Duration::from_secs(20), Duration::from_secs(30));
    assert!(has.complete(), "{has:?}");
    assert_eq!(has.found, ["agent-one", "agent_func"].map(String::from).into_iter().collect::<HashSet<_>>());
    assert_eq!(has.ways, HashMap::from([("agent-one".to_string(), one)]), "a program has a way, a function none, and what is not there is not named");
}

#[test]
fn only_a_way_that_starts_at_the_root_and_is_a_program_is_taken_from_what_a_shell_printed() {
    let scratch = Scratch::new("shell-ways-read");
    let dir = scratch.create().to_path_buf();
    let there = stage::executable(&dir.join("agent-one"), "#!/bin/sh\n");
    let not_run = dir.join("agent-two");
    std::fs::write(&not_run, "not a program").unwrap();
    let text = format!(
        "a startup file says hello\ncursio-way:agent-one:{there}\r\ncursio-way:agent-one:{not_run}\ncursio-way:agent-two:{not_run}\ncursio-way:agent-three:agent-three\n\
         cursio-way:agent-four:/no/such/agent-four\nnot cursio-way:agent-five:{there}\ncursio-way::{there}\n",
        there = there.display(),
        not_run = not_run.display()
    );
    assert_eq!(parse_ways(&text), HashMap::from([("agent-one".to_string(), there)]));
}

#[test]
fn each_folder_that_a_shell_named_is_kept_once_in_the_order_of_the_names() {
    let ways: HashMap<String, PathBuf> =
        [("b", "/tools/bin/b"), ("a", "/tools/bin/a"), ("c", "/other/c"), ("rel", "rel/rel")].into_iter().map(|(name, way)| (name.to_string(), PathBuf::from(way))).collect();
    let mut kept = vec![PathBuf::from("/already")];
    add_ways(&mut kept, &ways);
    assert_eq!(kept, [PathBuf::from("/already"), PathBuf::from("/tools/bin"), PathBuf::from("/other")], "a way that is not named from the root names no folder");
    add_ways(&mut kept, &ways);
    assert_eq!(kept.len(), 3, "a second ask that says the same leaves the list as it was");
}

#[test]
fn the_ways_that_the_first_ask_gave_before_it_ran_out_of_time_are_kept_with_the_second_ones() {
    let scratch = Scratch::new("shell-ways-twice");
    let dir = scratch.create().to_path_buf();
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let one = stage::executable(&bin.join("agent-one"), "#!/bin/sh\n");
    let two = stage::executable(&bin.join("agent-two"), "#!/bin/sh\n");
    // The first time it is asked it says the first agent and then sleeps; the second time it is quick and says the second one only.
    let mark = dir.join("asked-once");
    let body = format!(
        "#!/bin/sh\n[ $# -eq 0 ] && exit 0\nif [ -e '{m}' ]; then echo cursio-agent:agent-two; echo cursio-way:agent-two:{two}; exit 0; fi\n: > '{m}'\n\
         echo cursio-agent:agent-one\necho cursio-way:agent-one:{one}\nsleep 20\n",
        m = mark.display(),
        one = one.display(),
        two = two.display()
    );
    let shell = stage::executable(&dir.join("sh"), body);
    stage::first_run(&shell);
    let names: Vec<String> = ["agent-one", "agent-two"].map(String::from).to_vec();
    let has = ask_shell_patiently(&shell, &names, Duration::from_millis(1500), Duration::from_secs(20));
    assert!(has.complete(), "{has:?}");
    assert_eq!(has.found, ["agent-one", "agent-two"].map(String::from).into_iter().collect::<HashSet<_>>());
    assert_eq!(has.ways, HashMap::from([("agent-one".to_string(), one), ("agent-two".to_string(), two)]));
}
