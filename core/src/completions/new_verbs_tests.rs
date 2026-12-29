//! The verbs of build84 in the completions: `open` takes a path, `--machine` and `--focus`, and `-e` is a verb of one dash, which fish writes as a short
//! option and the other two shells list among the words.

use super::*;

fn verb_named(name: &str) -> &'static Verb {
    VERBS.iter().find(|verb| verb.name == name).unwrap_or_else(|| panic!("no verb {name}"))
}

#[test]
fn open_takes_a_path_and_the_machine_and_dash_e_takes_the_flags_of_its_wait() {
    let open = verb_named("open");
    // `--focus` is the second flag since the usage of `cursio open` names it (pack_agents_briefing_channels_1128): the completions follow the usage.
    assert_eq!(open.flags, &["--machine", "--focus"]);
    assert_eq!(open.more, More::Paths);
    let run = verb_named("-e");
    // `--close` (build96, t11: the tab ends by itself when the program ends well) is a flag of `-e` since, and the last of them.
    assert_eq!(run.flags, &["--name", "--wait", "--timeout", "--close"]);
    assert_eq!(run.more, More::Nothing);
}

#[test]
fn fish_writes_a_verb_of_one_dash_as_a_short_option_and_not_as_a_word() {
    let text = script(Shell::Fish);
    assert!(text.contains("complete -c cursio -n '__fish_use_subcommand' -s e -d "), "{text}");
    assert!(text.contains("complete -c cursio -n '__fish_use_subcommand' -a open -d "), "{text}");
    // A word that begins with a dash after `-a` would be taken for an option of `complete` itself.
    assert!(!text.contains(" -a -e "), "{text}");
    assert!(text.contains("complete -c cursio -n '__fish_seen_subcommand_from -e' -l wait\n"), "{text}");
    assert!(text.contains("complete -c cursio -n '__fish_seen_subcommand_from open' -l machine\n"), "{text}");
    assert!(text.contains("complete -c cursio -n '__fish_seen_subcommand_from open' -F\n"), "{text}");
}

#[test]
fn bash_and_zsh_list_both_verbs_and_complete_what_follows_each() {
    let bash = script(Shell::Bash);
    assert!(bash.contains("compgen -W \"open -e --safe "), "{bash}");
    // The words after `-e` are the four flags of its line, `--close` (build96, t11) the last.
    assert!(bash.contains("        -e)\n") && bash.contains("compgen -W \"--name --wait --timeout --close\""), "{bash}");
    // The words after `open` are `--machine` and `--focus`, the second since the usage of `cursio open` names it.
    assert!(bash.contains("        open)\n") && bash.contains("compgen -W \"--machine --focus\""), "{bash}");
    let zsh = script(Shell::Zsh);
    assert!(zsh.contains("'open:open a folder as a tab, or a file in the viewer'"), "{zsh}");
    assert!(zsh.contains("'-e:run a command in a new tab, in the folder you are in'"), "{zsh}");
    let open = zsh.split("        open)\n").nth(1).and_then(|rest| rest.split(";;").next()).expect("a case for open");
    assert!(open.contains("compadd -- --machine") && open.contains("_files"), "{open}");
}

/// r125 mend: fix132 r7 made the usage text name all fifteen subcommands of `cursio plugin` and its `--skill`, and the completions still offered
/// six (the test that holds the usage and the completions to each other went red). The completions now offer every one that the command has.
#[test]
fn plugin_is_offered_with_every_subcommand_it_has_and_its_skill_flag() {
    let plugin = verb_named("plugin");
    let has: Vec<&str> = crate::plugin_cmd::SUBCOMMANDS.iter().map(|(name, _)| *name).collect();
    let offered: Vec<&str> = plugin.then.to_vec();
    for name in &has {
        assert!(offered.contains(name), "`cursio plugin {name}` is not offered after `plugin`: {offered:?}");
    }
    for name in &offered {
        assert!(has.contains(name), "`{name}` is offered after `plugin` and the command has no such subcommand: {has:?}");
    }
    assert!(plugin.flags.contains(&"--skill"), "{:?}", plugin.flags);
}

/// The flags of `plugin new` (`--rust`, `--python`, `--node`, `--description`), of `build` (`--release`), `install` (`--ref`, `--build`), `update` (`--all`) and
/// `search` (`--refresh`) were in the usage text and not in the completions, which offered six words after `plugin`. The usage is read for every word that
/// starts with two dashes, and the completions must offer each of them and no word that the usage does not say (`--help` is the one the command takes and
/// the usage does not name).
#[test]
fn plugin_is_offered_with_every_flag_its_usage_names_and_no_other() {
    let plugin = verb_named("plugin");
    let usage = crate::plugin_cmd::usage_on(false);
    let mut named: Vec<&str> = usage
        .split(|ch: char| !(ch == '-' || ch.is_ascii_alphanumeric()))
        .filter(|word| word.starts_with("--") && word.len() > 2)
        .collect();
    named.sort_unstable();
    named.dedup();
    assert!(named.len() >= 12, "the usage was not read: {named:?}");
    for flag in &named {
        assert!(plugin.flags.contains(flag), "`{flag}` is in the usage of `cursio plugin` and is not offered after `plugin`: {:?}", plugin.flags);
    }
    for flag in plugin.flags {
        assert!(named.contains(flag) || *flag == "--help", "`{flag}` is offered after `plugin` and its usage does not name it: {named:?}");
    }
}
