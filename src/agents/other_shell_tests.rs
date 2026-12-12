//! A person whose login shell is not sh, zsh or fish (Nushell, tcsh, elvish) still has their agents found (`fix164`, A4). `ask_shell` asked only
//! the shells whose words it knew, and for any other it gave up and said that no agent was there: the first screen then offered to install what
//! the person already had. A shell it does not know is asked with `which`, which each of them has, and its answer is read for the one thing that
//! counts, a way from the root that ends in the name asked for: nu prints a table, tcsh prints a line for a program that is not there, and a
//! shell prints whatever its startup files say. The shells here are programs of the test's own, named as the real ones are.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A shell program of the test's own, staged whole and run once, with no word at all, in the time of the test. The system holds back the first run of a
/// program that it has not seen, one at a time over the whole Mac, and a gate that runs its shards together has that line seconds deep: a shell that was
/// written a moment ago, asked in the six seconds that a shell is given to answer (`login_shell_output`), could lose all of them before it had begun, and
/// a shell whose words are known (it is asked once, and there is no second way) was told as one with no agents. Run so, each of these shells ends at
/// once and says nothing that anyone reads (its output goes nowhere).
#[cfg(unix)]
fn staged(path: &Path, body: impl AsRef<[u8]>) -> PathBuf {
    let program = stage::executable(path, body);
    stage::first_run(&program);
    program
}

/// A shell of the test's own called `name`, with the agents `agent-one` and `agent-two` in the `bin` beside it and no `agent-three`. It does not
/// know `command -v` (an error in nu and in elvish) and it knows `which NAME`, which prints, for a program that it has, what the shell code `show`
/// prints (`$name` and `$path` are the two) and for one that it has not, `NAME: Command not found.` as tcsh does. A flag in `refuses` is one that
/// it fails on, as elvish fails on `-l`. The script it is asked is the last word it is given, after `-l -i -c` or after `-c` alone.
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, show: &str, refuses: Option<&str>) -> PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    for agent in ["agent-one", "agent-two"] {
        stage::executable(&bin.join(agent), "#!/bin/sh\n");
    }
    let mut body = String::from("#!/bin/sh\n");
    if let Some(flag) = refuses {
        body += &format!("case \"$1\" in {flag}) echo 'unknown flag' >&2; exit 2;; esac\n");
    }
    body += "for script; do :; done\n";
    body += "case \"$script\" in *'command -v'*) echo 'command -v: not a command here' >&2; exit 1;; esac\n";
    body += "echo 'a startup file says hello'\n";
    body += &format!(
        "which() {{\n  for name in \"$@\"; do\n    path=\"{}/$name\"\n    if [ -x \"$path\" ]; then {show}; else echo \"$name: Command not found.\"; fi\n  done\n}}\n",
        bin.display()
    );
    body += "eval \"$script\"\n";
    staged(&dir.join(name), body)
}

#[cfg(unix)]
fn asked(shell: &Path) -> Vec<String> {
    let names: Vec<String> = ["agent-one", "agent-two", "agent-three"].iter().map(|name| name.to_string()).collect();
    let mut found: Vec<String> = ask_shell(shell, &names).into_iter().collect();
    found.sort();
    found
}

/// How nu shows what `which` found: a row of a table.
#[cfg(unix)]
const TABLE_ROW: &str = "printf '\u{2502} 0 \u{2502} %s \u{2502} %s \u{2502} external \u{2502}\\n' \"$name\" \"$path\"";

#[cfg(unix)]
#[test]
fn a_login_shell_that_is_not_sh_zsh_or_fish_is_asked_with_which_and_its_agents_are_found() {
    let scratch = Scratch::new("other-shell-which");
    let dir = scratch.create().to_path_buf();
    let nu = stand_in(&dir, "nu", TABLE_ROW, None);
    assert_eq!(asked(&nu), ["agent-one", "agent-two"], "nu prints a table");
    let tcsh = stand_in(&dir, "tcsh", "echo \"$path\"", None);
    assert_eq!(asked(&tcsh), ["agent-one", "agent-two"], "tcsh prints the way, and a line that says a program is not there is not one");
}

#[cfg(unix)]
#[test]
fn a_shell_that_has_no_flag_for_a_login_is_asked_without_it() {
    let scratch = Scratch::new("other-shell-flags");
    let dir = scratch.create().to_path_buf();
    // elvish fails on `-l`: the same question is put again with `-c` alone.
    let elvish = stand_in(&dir, "elvish", "echo \"$path\"", Some("-l"));
    assert_eq!(asked(&elvish), ["agent-one", "agent-two"]);
}

#[cfg(unix)]
#[test]
fn what_a_shell_says_that_is_not_a_way_to_an_agent_finds_nothing() {
    let scratch = Scratch::new("other-shell-junk");
    let dir = scratch.create().to_path_buf();
    // A way whose last word is another name, one that only begins like a name asked for, a folder's way and a bare name are not the agent.
    let junk = "echo \"/usr/bin/$name-wrapper /opt/$name-not /opt/other/agent-three/ $name\"";
    let other = stand_in(&dir, "xonsh", junk, None);
    assert_eq!(asked(&other), Vec::<String>::new());
    // A shell that fails, and one that is not there, find nothing.
    let failing = staged(&dir.join("nu-fails"), "#!/bin/sh\nexit 3\n");
    assert_eq!(asked(&failing), Vec::<String>::new());
    assert_eq!(asked(&dir.join("not-there")), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn a_shell_whose_words_are_known_is_still_asked_with_command_v() {
    let scratch = Scratch::new("other-shell-zsh");
    let dir = scratch.create().to_path_buf();
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    stage::executable(&bin.join("agent-one"), "#!/bin/sh\n");
    // The test's zsh runs what it is given with the sh that is there, in a PATH that has the agent.
    let zsh = staged(&dir.join("zsh"), format!("#!/bin/sh\nPATH=\"{}:/usr/bin:/bin\"\nfor script; do :; done\neval \"$script\"\n", bin.display()));
    assert_eq!(asked(&zsh), ["agent-one"]);
}

#[cfg(unix)]
#[test]
fn a_shell_that_is_asked_with_which_gives_the_way_of_each_agent_that_it_has() {
    let scratch = Scratch::new("other-shell-ways");
    let dir = scratch.create().to_path_buf();
    let nu = stand_in(&dir, "nu", TABLE_ROW, None);
    let names: Vec<String> = ["agent-one", "agent-two", "agent-three"].map(String::from).to_vec();
    let has = ask_shell_once(&nu, &names, FIRST_ASK);
    let bin = dir.join("bin");
    assert_eq!(has.ways, HashMap::from([("agent-one".to_string(), bin.join("agent-one")), ("agent-two".to_string(), bin.join("agent-two"))]));
    assert_eq!(has.found, ["agent-one", "agent-two"].map(String::from).into_iter().collect::<HashSet<_>>());
}
