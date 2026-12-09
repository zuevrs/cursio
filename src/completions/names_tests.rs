//! The names that the completions ask for while a person types (build102, t5): which words of the command line take a pane, a tab or a machine,
//! what `cursio completions names` says, that it is never in the way (a slow or a broken answer is nothing, within 300 ms), and what the three
//! scripts do with it, where the shell is here to be asked.

use super::names::{At, Names, POINTING, bounded, command_in, flag_names, machine_lines, pane_lines, render, tab_lines};
use super::*;
use crate::config::Config;
use crate::wire::{PaneInfo, is_turning, pane_info_for_test};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

fn verb_named(name: &str) -> &'static Verb {
    VERBS.iter().find(|verb| verb.name == name).unwrap_or_else(|| panic!("no verb {name}"))
}

fn pair(name: &str, about: &str) -> (String, String) {
    (name.to_string(), about.to_string())
}

/// A folder of its own for each call: the tests of this file run side by side.
fn temp(name: &str) -> PathBuf {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("cursio-completions-names-{name}-{}-{}", std::process::id(), CALLS.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ---- the table ------------------------------------------------------------------------------

#[test]
fn every_place_of_a_name_is_a_verb_that_has_the_word_before_it() {
    for place in POINTING {
        let verb = verb_named(place.verb);
        if let At::After(word) = place.at {
            assert!(verb.then.contains(&word), "`cursio {} {word}` is not a word that the completions offer after `{}`", place.verb, place.verb);
        }
    }
    // A verb that has words that come first and a name that is first too is offered both, by every shell: `machine` is the one.
    for place in POINTING.iter().filter(|place| place.at == At::First) {
        assert!(verb_named(place.verb).then.is_empty() || place.verb == "machine", "{}", place.verb);
    }
}

#[test]
fn a_place_is_told_once_and_every_kind_of_name_has_a_place() {
    for (n, place) in POINTING.iter().enumerate() {
        assert!(!POINTING[..n].iter().any(|before| before.verb == place.verb && before.at == place.at), "{place:?} is in the table twice");
    }
    for kind in Names::ALL {
        assert!(POINTING.iter().any(|place| place.names == kind), "{kind:?} is named nowhere on the line");
        assert_eq!(Names::of_word(kind.word()), Some(kind));
    }
    assert_eq!(Names::of_word("panes "), None);
    assert_eq!(Names::of_word(""), None);
}

#[test]
fn the_flags_that_take_a_name_are_flags_of_the_verbs_and_the_others_are_left_alone() {
    for flag in ["--machine", "--pane"] {
        assert!(flag_names(flag).is_some(), "{flag}");
        assert!(VERBS.iter().any(|verb| verb.flags.contains(&flag)), "no verb takes {flag}");
    }
    assert_eq!(flag_names("--machine"), Some(Names::Machines));
    assert_eq!(flag_names("--pane"), Some(Names::Panes));
    for flag in ["--json", "--machines", "--name", "--panes", ""] {
        assert_eq!(flag_names(flag), None, "{flag}");
    }
}

#[test]
fn the_helper_is_not_a_word_that_the_scripts_offer() {
    // `names` is for the scripts: a person who types `cursio completions ` is offered the shells, `install` and its way back `uninstall`.
    assert_eq!(verb_named("completions").then, &["zsh", "bash", "fish", "powershell", "install", "uninstall"]);
    assert!(USAGE.contains("cursio completions names panes|tabs|machines [--described]"), "{USAGE}");
    assert!(USAGE.contains("300 ms"), "{USAGE}");
}

// ---- what the helper says -------------------------------------------------------------------

#[test]
fn the_panes_are_offered_by_number_in_order_each_with_its_name_or_its_program() {
    let panes = vec![
        PaneInfo { name: Some("build".into()), ..pane_info_for_test(12) },
        pane_info_for_test(3),
        PaneInfo { process: "vim".into(), cwd: Some("/work".into()), ..pane_info_for_test(40) },
        PaneInfo { process: String::new(), cwd: Some("/srv/app".into()), ..pane_info_for_test(41) },
    ];
    assert_eq!(pane_lines(&panes), [pair("3", "zsh"), pair("12", "build"), pair("40", "vim"), pair("41", "/srv/app")]);
    assert_eq!(pane_lines(&[]), Vec::<(String, String)>::new());
}

#[test]
fn what_is_said_beside_a_name_is_one_short_line() {
    let long = "x".repeat(300);
    let panes = vec![PaneInfo { name: Some(format!("two\nlines\tand a tab {long}")), ..pane_info_for_test(1) }];
    let lines = pane_lines(&panes);
    assert!(!lines[0].1.contains(['\n', '\t', '\r']), "{:?}", lines[0].1);
    assert!(lines[0].1.chars().count() <= 50, "{}", lines[0].1.chars().count());
    // A cut is made between whole clusters: a family of emoji is kept or dropped as one.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let panes = vec![PaneInfo { name: Some(format!("{}{family}", "a".repeat(48))), ..pane_info_for_test(2) }];
    let said = &pane_lines(&panes)[0].1;
    assert!(said == &"a".repeat(48) || said.ends_with(family), "{said:?}");
}

#[test]
fn what_is_said_beside_a_name_holds_no_control_character_whoever_chose_the_words() {
    // The program that a pane runs and the folder that it stands in are named by a stranger on a Unix computer, and a shell prints the words beside a
    // name as they are: an escape in one of them is run by the terminal that shows the menu, and a mark that turns the line round reads another line.
    let hostile = "\u{1b}]0;title\u{7}\u{1b}[31mred\u{9b}1m\u{202e}\u{85}end\u{1b}";
    let panes = vec![
        PaneInfo { process: hostile.into(), ..pane_info_for_test(1) },
        PaneInfo { process: String::new(), cwd: Some(hostile.into()), ..pane_info_for_test(2) },
        PaneInfo { name: Some(hostile.into()), ..pane_info_for_test(3) },
        PaneInfo { tab: Some(4), process: hostile.into(), cwd: Some(hostile.into()), ..pane_info_for_test(4) },
        PaneInfo { tab: Some(5), name: Some(hostile.into()), ..pane_info_for_test(5) },
    ];
    let lines: Vec<(String, String)> = pane_lines(&panes).into_iter().chain(tab_lines(&panes)).collect();
    assert_eq!(lines.len(), 7);
    for (id, about) in &lines {
        assert!(!about.chars().any(|ch| ch.is_control() || is_turning(ch)), "{id}: {about:?}");
        assert!(about.contains("red"), "{id}: the words that are left are still the words: {about:?}");
        assert_eq!(about, about.trim(), "{id}: {about:?}");
    }
}

#[test]
fn the_tabs_are_the_groups_the_server_has_by_number_and_the_panes_of_no_tab_are_none() {
    let panes = vec![
        PaneInfo { tab: Some(6), cwd: Some("/b".into()), ..pane_info_for_test(9) },
        PaneInfo { tab: Some(5), name: Some("api".into()), ..pane_info_for_test(4) },
        PaneInfo { tab: Some(5), name: Some("later".into()), ..pane_info_for_test(5) },
        pane_info_for_test(2),
        PaneInfo { tab: Some(6), name: Some("web".into()), ..pane_info_for_test(10) },
        PaneInfo { tab: Some(7), cwd: Some("/c".into()), ..pane_info_for_test(11) },
    ];
    // The first name that a pane of the tab has says it, and where none has one the first folder does.
    assert_eq!(tab_lines(&panes), [pair("5", "api"), pair("6", "web"), pair("7", "/c")]);
    assert_eq!(tab_lines(&[pane_info_for_test(1)]), Vec::<(String, String)>::new());
}

#[test]
fn the_machines_are_the_entries_of_the_config_in_the_order_they_are_written() {
    let config = Config::parse("[[machine]]\nname = \"nas\"\nhost = \"me@nas.local\"\n[[machine]]\nname = \"box\"\nhost = \"devbox\"\n").unwrap();
    assert_eq!(machine_lines(&config), [pair("nas", "me@nas.local"), pair("box", "devbox")]);
    assert_eq!(machine_lines(&Config::default()), Vec::<(String, String)>::new());
}

#[test]
fn what_is_said_beside_a_machine_is_one_plain_line_whatever_the_host_in_the_file_says() {
    // The host of a computer is what the file says (a person's own, written by hand: the page of Settings takes none like this), and the helper puts it after a tab on the line of the
    // name for fish and PowerShell: a line end or a tab in it would begin the line of another name, an escape in it is run by the terminal that shows the menu, and a mark that turns
    // the line round reads another line.
    let config = Config::parse("[[machine]]\nname = \"nas\"\nhost = \"me@nas\\nfake\\tword\\u001b]0;title\\u0007\\u202ered\"\n[[machine]]\nname = \"box\"\nhost = \"devbox\"\n").unwrap();
    let lines = machine_lines(&config);
    assert_eq!(lines.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["nas", "box"]);
    for (name, about) in &lines {
        assert!(!about.chars().any(|ch| ch.is_control() || is_turning(ch)), "{name}: {about:?}");
        assert_eq!(about, about.trim(), "{name}: {about:?}");
    }
    assert!(lines[0].1.starts_with("me@nas") && lines[0].1.contains("fake") && lines[0].1.contains("red"), "the words that are left are still the words: {:?}", lines[0].1);
    assert_eq!(lines[1].1, "devbox");
    // So the answer of the helper is one line for each computer, and the first word of each is its name.
    let said = render(&lines, true, None);
    assert_eq!(said.lines().map(|line| line.split('\t').next().unwrap_or("")).collect::<Vec<_>>(), ["nas", "box"], "{said:?}");
}

#[test]
fn a_name_the_shell_would_split_is_left_out_and_no_more_than_two_hundred_are_offered() {
    let lines = vec![pair("ok", "fine"), pair("two words", "split"), pair("", "empty"), pair("tab\there", "x"), pair("plain", "")];
    assert_eq!(render(&lines, false, None), "ok\nplain\n");
    // With the words, a tab and the words; a name with none says only itself.
    assert_eq!(render(&lines, true, None), "ok\tfine\nplain\n");
    let many: Vec<(String, String)> = (0..500).map(|n| pair(&n.to_string(), "")).collect();
    assert_eq!(render(&many, false, None).lines().count(), 200);
    assert_eq!(render(&[], true, None), "");
}

#[test]
fn a_name_that_bash_would_run_or_change_is_left_out_and_the_others_are_kept() {
    // The script of bash gives every name to `compgen -W`, which EXPANDS what it is given: a computer called `$(...)` or with a backtick in its name would be run by the
    // Tab after `--machine` (and `<(...)` too), `$HOME` would be a path, `{a,b}` two words, `*` (and `@(a|b)`, where the shell has `extglob` on, as the completions of
    // bash have it) the files of the folder, and a quote or a backslash would be taken away.
    let hostile = [
        "x@(a|b)",
        "$(touch${IFS}x)",
        "`touch${IFS}x`",
        "${HOME}",
        "$HOME",
        "<(touch${IFS}x)",
        ">(touch${IFS}x)",
        "{a,b}",
        "*",
        "x?",
        "[a-z]",
        "it's",
        "say\"hi\"",
        "a\\b",
        "~root",
        "esc\u{1b}[31m",
        "bell\u{7}",
    ];
    let mut lines: Vec<(String, String)> = hostile.iter().map(|name| pair(name, "x")).collect();
    lines.extend([pair("box", "me@box"), pair("build-01.example.com", ""), pair("me@nas:22", ""), pair("caf\u{e9}", ""), pair("a~b", "")]);
    // Whatever the script that asks, but PowerShell's (which quotes: see `names_shell_tests`): the shells that read a name, and a person who asks by hand and says no shell.
    for shell in [None, Some(Shell::Bash), Some(Shell::Zsh), Some(Shell::Fish)] {
        assert_eq!(render(&lines, false, shell), "box\nbuild-01.example.com\nme@nas:22\ncaf\u{e9}\na~b\n", "{shell:?}");
        assert_eq!(render(&lines, true, shell), "box\tme@box\nbuild-01.example.com\nme@nas:22\ncaf\u{e9}\na~b\n", "{shell:?}");
    }
}

// ---- never in the way -----------------------------------------------------------------------

fn three_panes() -> Option<Vec<PaneInfo>> {
    Some(vec![pane_info_for_test(3), PaneInfo { tab: Some(5), name: Some("api".into()), ..pane_info_for_test(12) }])
}

fn no_server() -> Option<Vec<PaneInfo>> {
    None
}

fn hung_server() -> Option<Vec<PaneInfo>> {
    std::thread::sleep(Duration::from_secs(5));
    three_panes()
}

fn odd_server() -> Option<Vec<PaneInfo>> {
    panic!("the server said something that is not a list of panes")
}

fn two_machines() -> Config {
    Config::parse("[[machine]]\nname = \"box\"\nhost = \"devbox\"\n[[machine]]\nname = \"nas\"\nhost = \"nas.local\"\n").unwrap()
}

fn no_config() -> Config {
    Config::default()
}

fn said(kind: Names, described: bool, within: Duration, panes: fn() -> Option<Vec<PaneInfo>>, config: fn() -> Config) -> (i32, String, Duration) {
    let began = Instant::now();
    let mut out = Vec::new();
    let code = command_in(kind, described, None, within, panes, config, &mut out);
    (code, String::from_utf8(out).unwrap(), began.elapsed())
}

#[test]
fn the_helper_says_what_it_has_one_to_a_line_and_the_machines_without_a_server() {
    let long = Duration::from_secs(5);
    assert_eq!(said(Names::Panes, false, long, three_panes, no_config).1, "3\n12\n");
    assert_eq!(said(Names::Panes, true, long, three_panes, no_config).1, "3\tzsh\n12\tapi\n");
    assert_eq!(said(Names::Tabs, false, long, three_panes, no_config).1, "5\n");
    // The machines are the config's: no server is asked.
    assert_eq!(said(Names::Machines, true, long, hung_server, two_machines).1, "box\tdevbox\nnas\tnas.local\n");
}

#[test]
fn a_computer_without_a_server_or_with_a_slow_or_a_broken_one_says_nothing_and_ends_well() {
    let began = Instant::now();
    for (what, panes) in [("none", no_server as fn() -> Option<Vec<PaneInfo>>), ("hung", hung_server), ("odd", odd_server)] {
        for kind in [Names::Panes, Names::Tabs] {
            let (code, text, took) = said(kind, true, Duration::from_millis(300), panes, two_machines);
            assert_eq!((code, text.as_str()), (0, ""), "{what} {kind:?}");
            assert!(took < Duration::from_secs(3), "{what} {kind:?}: {took:?}");
        }
    }
    // Two waits of 300 ms, a long way from the five seconds that the hung server would have taken.
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(4), Duration::from_secs(5)), "{:?}", began.elapsed());
    // No machine is named by a config that names none.
    assert_eq!(said(Names::Machines, false, Duration::from_millis(300), three_panes, no_config).1, "");
}

#[test]
fn a_slow_answer_is_given_up_at_the_limit_a_quick_one_is_given_and_a_panic_is_nothing() {
    let began = Instant::now();
    assert_eq!(bounded(Duration::from_millis(50), || { std::thread::sleep(Duration::from_secs(5)); 1 }), None);
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(5)), "{:?}", began.elapsed());
    assert_eq!(bounded(Duration::from_secs(5), || 7), Some(7));
    assert_eq!(bounded(Duration::from_secs(5), || -> u32 { panic!("odd") }), None);
}

#[test]
fn a_kind_that_is_not_one_is_said_and_is_not_a_success() {
    // Nothing is read for it: a kind that is not one stops before a server or a config is asked.
    assert_eq!(command(&["names".to_string(), "windows".to_string()]), 2);
    assert_eq!(command(&["names".to_string()]), 2);
    assert_eq!(command(&["names".to_string(), "panes".to_string(), "extra".to_string()]), 2);
}

// ---- what the scripts say -------------------------------------------------------------------

#[test]
fn every_script_asks_the_helper_for_each_kind_and_after_each_flag_that_takes_a_name() {
    let (bash, zsh, fish) = (script(Shell::Bash), script(Shell::Zsh), script(Shell::Fish));
    for text in [&bash, &zsh, &fish] {
        assert!(text.contains("cursio completions names"), "{text}");
    }
    for kind in Names::ALL {
        assert!(bash.contains(&format!("_cursio_names {}", kind.word())), "bash {kind:?}");
        assert!(zsh.contains(&format!("_cursio_offer {}", kind.word())), "zsh {kind:?}");
        assert!(fish.contains(&format!("(__cursio_names {})", kind.word())), "fish {kind:?}");
    }
    for (flag, kind) in [("--machine", "machines"), ("--pane", "panes")] {
        assert!(bash.contains(&format!("{flag}) COMPREPLY=( $(compgen -W \"$(_cursio_names {kind})\"")), "bash {flag}");
        assert!(zsh.contains(&format!("{flag}) _cursio_offer {kind}; return ;;")), "zsh {flag}");
        for verb in VERBS.iter().filter(|verb| verb.flags.contains(&flag) && !verb.name.starts_with("--")) {
            let line = format!("complete -c cursio -n '__fish_seen_subcommand_from {}; and __fish_prev_arg_in {flag}' -a '(__cursio_names {kind})'\n", verb.name);
            assert!(fish.contains(&line), "fish {} {flag}", verb.name);
        }
    }
}

#[test]
fn every_script_offers_the_names_where_the_table_says_a_name_stands() {
    let (bash, zsh, fish) = (script(Shell::Bash), script(Shell::Zsh), script(Shell::Fish));
    for place in POINTING {
        let kind = place.names.word();
        let at = match place.at {
            At::First => String::new(),
            At::After(word) => format!(" {word}"),
        };
        let line = format!("complete -c cursio -n '__fish_seen_subcommand_from {}; and __cursio_first{at}' -a '(__cursio_names {kind})'\n", place.verb);
        assert!(fish.contains(&line), "fish: {line}");
        if let At::After(word) = place.at {
            let block = |text: &str, verb: &str| {
                let start = text.find(&format!("        {verb})\n")).unwrap_or_else(|| panic!("no case for {verb}"));
                let rest = &text[start..];
                rest[..rest.find(";;").unwrap()].to_string()
            };
            let bash_case = block(&bash, place.verb);
            let zsh_case = block(&zsh, place.verb);
            assert!(bash_case.contains(&format!("elif _cursio_first {word}; then\n                COMPREPLY=( $(compgen -W \"$(_cursio_names {kind})\"")), "bash {bash_case}");
            assert!(zsh_case.contains(&format!("elif _cursio_first {word}; then\n                _cursio_offer {kind}\n")), "zsh {zsh_case}");
        }
    }
    // The first word after a verb that has no words of its own is a name: `read PANE`.
    let bash_read = bash.split("        read)\n").nth(1).and_then(|rest| rest.split(";;").next()).expect("a case for read");
    assert!(bash_read.contains("elif _cursio_first; then") && bash_read.contains("_cursio_names panes"), "{bash_read}");
    let zsh_read = zsh.split("        read)\n").nth(1).and_then(|rest| rest.split(";;").next()).expect("a case for read");
    assert!(zsh_read.contains("elif _cursio_first; then\n                _cursio_offer panes"), "{zsh_read}");
    // `machine` has `list` and `update` and a machine as its first word, and all are offered there (mended in build145, t7, to the new fact: `list`
    // came, and the line said only `update`).
    let bash_machine = bash.split("        machine)\n").nth(1).and_then(|rest| rest.split(";;").next()).expect("a case for machine");
    assert!(bash_machine.contains("compgen -W \"list update $(_cursio_names machines)\""), "{bash_machine}");
    let zsh_machine = zsh.split("        machine)\n").nth(1).and_then(|rest| rest.split(";;").next()).expect("a case for machine");
    assert!(zsh_machine.contains("compadd -- list update\n                _cursio_offer machines\n"), "{zsh_machine}");
}

#[test]
fn what_each_script_did_before_is_in_it_still() {
    let bash = script(Shell::Bash);
    assert!(bash.contains("compgen -W \"open -e --safe "), "{bash}");
    assert!(bash.contains("            if [[ \"$cur\" == -* ]]; then\n                COMPREPLY=( $(compgen -W \"-n --lines --at\" -- \"$cur\") )\n"), "{bash}");
    let zsh = script(Shell::Zsh);
    assert!(zsh.contains("            if [[ \"$cur\" == -* ]]; then\n                compadd -- -n --lines --at\n"), "{zsh}");
    // The functions are there once, and the file still ends in the dispatch that zsh needs when it is loaded from the fpath.
    assert_eq!(zsh.matches("_cursio_names() {").count(), 1);
    assert!(zsh.trim_end().ends_with("fi"), "{zsh}");
}

/// What bash offers for `typed`, as bash asks, when `cursio` says the names of a computer that has the panes 3, 12 and 40, the tabs 5 and 6, and the
/// machines `box` and `nas`. The `cursio` here is a function of the shell: no program is started and no server is asked.
#[cfg(unix)]
fn bash_offers_names(typed: &[&str]) -> Option<Vec<String>> {
    let dir = temp("bash");
    let file = dir.join("cursio.bash");
    std::fs::write(&file, script(Shell::Bash)).unwrap();
    let line = format!(
        "cursio() {{ if [ \"$1 $2\" = 'completions names' ]; then case \"$3\" in panes) printf '3\\n12\\n40\\n' ;; tabs) printf '5\\n6\\n' ;; machines) printf 'box\\nnas\\n' ;; esac; fi; }}; \
         source {}; COMP_WORDS=({}); COMP_CWORD={}; _cursio; printf '%s\\n' \"${{COMPREPLY[@]}}\"",
        file.display(),
        typed.join(" "),
        typed.len() - 1
    );
    let done = std::process::Command::new("bash").arg("-c").arg(line).output().ok()?;
    let _ = std::fs::remove_dir_all(dir);
    Some(String::from_utf8_lossy(&done.stdout).lines().filter(|line| !line.is_empty()).map(str::to_string).collect())
}

#[cfg(unix)]
#[test]
fn bash_offers_the_panes_the_tabs_and_the_machines_where_a_name_goes_and_nothing_else_there() {
    let Some(first) = bash_offers_names(&["cursio", "read", ""]) else {
        eprintln!("SKIPPED: no bash here");
        return;
    };
    assert_eq!(first, ["3", "12", "40"]);
    assert_eq!(bash_offers_names(&["cursio", "read", "1"]).unwrap(), ["12"]);
    // A flag comes first and is no name; a word that is not a flag ends the place.
    assert_eq!(bash_offers_names(&["cursio", "read", "-"]).unwrap(), ["-n", "--lines", "--at"]);
    assert_eq!(bash_offers_names(&["cursio", "send", "--no-enter", ""]).unwrap(), ["3", "12", "40"]);
    assert!(bash_offers_names(&["cursio", "send", "3", ""]).unwrap().is_empty());
    for verb in ["send", "keys", "answer", "wait", "name", "close", "restart"] {
        assert_eq!(bash_offers_names(&["cursio", verb, ""]).unwrap(), ["3", "12", "40"], "{verb}");
    }
    // After a word of the verb: the tabs for `tab go|close`, the panes for `agent prompt|stop|explain`, and the word itself while it is typed.
    assert_eq!(bash_offers_names(&["cursio", "tab", "go", ""]).unwrap(), ["5", "6"]);
    assert_eq!(bash_offers_names(&["cursio", "tab", "close", "6"]).unwrap(), ["6"]);
    // Mended to the new fact: `tab` gained `move`, `pin`, `unpin` and `reopen` between `rename` and `close`.
    assert_eq!(bash_offers_names(&["cursio", "tab", ""]).unwrap(), ["new", "ls", "go", "rename", "move", "pin", "unpin", "reopen", "close"]);
    assert_eq!(bash_offers_names(&["cursio", "tab", "go"]).unwrap(), ["go"]);
    // None of the four takes a tab by its number: `move`, `pin` and `unpin` name the tab by a pane of it after `--pane` (offered the panes, as after `--pane` of every verb), and `reopen` names nothing.
    for word in ["move", "pin", "unpin", "reopen"] {
        assert!(bash_offers_names(&["cursio", "tab", word, ""]).unwrap().is_empty(), "{word}: no tab is offered where none is taken");
    }
    for word in ["move", "pin", "unpin"] {
        assert_eq!(bash_offers_names(&["cursio", "tab", word, "--pane", ""]).unwrap(), ["3", "12", "40"], "{word}");
    }
    for word in ["prompt", "stop", "explain"] {
        assert_eq!(bash_offers_names(&["cursio", "agent", word, ""]).unwrap(), ["3", "12", "40"], "{word}");
        assert_eq!(bash_offers_names(&["cursio", "agent", word]).unwrap(), [word], "{word}");
    }
    assert!(bash_offers_names(&["cursio", "agent", "list", ""]).unwrap().is_empty());
    assert!(bash_offers_names(&["cursio", "tab", "ls", ""]).unwrap().is_empty());
    // `machine` offers its words and the machines first, and the machines after `update` (mended in build145, t7, to the new fact: `list` is a word of it
    // now, and a machine after `list` is not offered, as no name stands there).
    assert_eq!(bash_offers_names(&["cursio", "machine", ""]).unwrap(), ["list", "update", "box", "nas"]);
    assert!(bash_offers_names(&["cursio", "machine", "list", ""]).unwrap().is_empty());
    assert_eq!(bash_offers_names(&["cursio", "machine", "update", ""]).unwrap(), ["box", "nas"]);
    // Where nothing takes a name, nothing is offered: the shell then goes on to files.
    assert!(bash_offers_names(&["cursio", "ps", ""]).unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn bash_offers_a_machine_after_the_flag_and_no_pane_of_this_computer_for_a_line_that_names_another() {
    let Some(machines) = bash_offers_names(&["cursio", "open", "--machine", ""]) else {
        eprintln!("SKIPPED: no bash here");
        return;
    };
    assert_eq!(machines, ["box", "nas"]);
    assert_eq!(bash_offers_names(&["cursio", "git", "--machine", "n"]).unwrap(), ["nas"]);
    assert_eq!(bash_offers_names(&["cursio", "git", "--pane", ""]).unwrap(), ["3", "12", "40"]);
    assert_eq!(bash_offers_names(&["cursio", "git", "--pane", "4"]).unwrap(), ["40"]);
    // The panes that are known are the panes of this computer: not offered where the line says another computer.
    assert!(bash_offers_names(&["cursio", "git", "--machine", "box", "--pane", ""]).unwrap().is_empty());
    assert!(bash_offers_names(&["cursio", "project", "--machine", "box", "--pane", "1"]).unwrap().is_empty());
    // The machines are still the config's own on such a line.
    assert_eq!(bash_offers_names(&["cursio", "git", "--machine", "box", "--machine", ""]).unwrap(), ["box", "nas"]);
}

/// The same for fish, where there is one: `complete -C` is what the shell itself asks, and a function called `cursio` stands in for the program.
#[test]
fn fish_offers_the_names_where_the_table_says_and_each_with_its_words() {
    let dir = temp("fish");
    let file = dir.join("cursio.fish");
    std::fs::write(&file, script(Shell::Fish)).unwrap();
    let ask = |typed: &str| -> Option<Vec<String>> {
        let line = format!(
            "function cursio; if test \"$argv[1] $argv[2]\" = 'completions names'; switch $argv[3]; \
             case panes; printf '3\\tzsh\\n12\\tbuild\\n'; case tabs; printf '5\\tapi\\n'; case machines; printf 'box\\tdevbox\\n'; end; end; end; \
             source {}; complete -C '{typed}'",
            file.display()
        );
        let done = std::process::Command::new("fish").arg("-c").arg(line).output().ok()?;
        Some(String::from_utf8_lossy(&done.stdout).lines().map(str::to_string).collect())
    };
    let Some(panes) = ask("cursio read ") else {
        eprintln!("SKIPPED: no fish here");
        let _ = std::fs::remove_dir_all(dir);
        return;
    };
    assert!(panes.iter().any(|line| line == "3\tzsh") && panes.iter().any(|line| line == "12\tbuild"), "{panes:?}");
    let tabs = ask("cursio tab go ").unwrap();
    assert!(tabs.iter().any(|line| line == "5\tapi"), "{tabs:?}");
    assert!(!tabs.iter().any(|line| line.starts_with("3\t")), "{tabs:?}");
    let machines = ask("cursio open --machine ").unwrap();
    assert!(machines.iter().any(|line| line == "box\tdevbox"), "{machines:?}");
    // A pane of this computer is not offered where the line names another.
    let other = ask("cursio git --machine box --pane ").unwrap();
    assert!(!other.iter().any(|line| line.starts_with("3\t")), "{other:?}");
    let _ = std::fs::remove_dir_all(dir);
}
