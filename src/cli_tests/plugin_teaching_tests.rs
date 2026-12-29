//! The text that teaches an agent or a person the plugin path stands on the commands that the binary really has (fix132 r7).
//!
//! ONE test reads every backticked `cursio ...` command line of the texts that teach (the skill that the Library offers, the guide that
//! `cursio plugin --skill` prints and that a scaffold writes as its README, and every file of `docs/`) and checks each against the tables of
//! the binary: the verb is one of `cursio --help`; for `cursio plugin` the subcommand is in `SUBCOMMANDS` and each flag is in `cursio plugin --help`
//! and is read by the parser; for any other verb each flag is in that verb's lines of `cursio --help`. A text that names a flag that does not
//! exist fails it, and says which line of which text. The calls are of the crate's own tables, as functions: no process is started.

use crate::plugin_cmd::{SUBCOMMANDS, USAGE};

/// The texts that teach, each with where it is.
fn texts() -> Vec<(String, String)> {
    let mut texts = vec![
        ("the skill cursio-plugins (src/library.rs)".to_string(), crate::library::builtin_cursio_plugins_skill_md()),
        ("the guide of cursio plugin --skill (src/plugin_scaffold.rs)".to_string(), crate::plugin_scaffold::plugin_authoring_guide_md().to_string()),
    ];
    let folder = crate::testkit::tree::root().join("docs");
    let mut files: Vec<_> = std::fs::read_dir(&folder).expect("the docs folder is in the source tree").flatten().map(|entry| entry.path()).collect();
    files.sort();
    for file in files.into_iter().filter(|file| file.extension().is_some_and(|extension| extension == "md")) {
        let text = std::fs::read_to_string(&file).unwrap();
        texts.push((format!("docs/{}", file.file_name().unwrap().to_string_lossy()), text));
    }
    texts
}

/// The backticked `cursio ...` command lines of a text: the spans of a line, and the lines of a fenced block that start with the word.
fn command_lines(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            let command = trimmed.trim_start_matches("$ ");
            if command == "cursio" || command.starts_with("cursio ") {
                found.push(command.to_string());
            }
            continue;
        }
        // The spans of a line are the pieces between the backticks, every second one.
        for (at, piece) in line.split('`').enumerate() {
            let piece = piece.trim();
            if at % 2 == 1 && (piece == "cursio" || piece.starts_with("cursio ")) {
                found.push(piece.to_string());
            }
        }
    }
    found
}

/// The verbs of `cursio --help`: the word after `cursio` at the start of a line of it.
fn verbs_of_help(help: &str) -> Vec<String> {
    help.lines()
        .filter_map(|line| line.strip_prefix("       cursio ").or_else(|| line.strip_prefix("cursio ")))
        .filter_map(|rest| rest.split_whitespace().next())
        .flat_map(|word| word.split('|'))
        .map(str::to_string)
        .collect()
}

/// A word of a command line as a flag, without what a text puts after it (`--ref=main`, `--description`).
fn flag_of(word: &str) -> Option<&str> {
    let flag = word.split(['=', '"', '\'']).next().unwrap_or(word);
    (flag.starts_with('-') && flag != "-" && flag != "--" && !flag.starts_with("---")).then_some(flag)
}

/// The lines of `cursio plugin --help` that are about one subcommand: from the line that names it to the line that names the next, or to the
/// closing line (`any of them: --machine NAME`). `--skill` is the one flag that stands where a subcommand does.
fn usage_of_sub(usage: &str, sub: &str) -> String {
    let mut text = String::new();
    let mut inside = false;
    for line in usage.lines() {
        let named = line.trim_start().trim_start_matches("usage: ").strip_prefix("cursio plugin ");
        if let Some(named) = named {
            inside = named.split_whitespace().next() == Some(sub);
        } else if line.trim().is_empty() || line.trim_start().starts_with("any of them") {
            inside = false;
        }
        if inside {
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}

/// What a command line names that the binary does not have, or `None` where every word of it is real. `help` is `cursio --help`, `usage_of` gives
/// the lines of one verb in it, `plugin_usage` is `cursio plugin --help`, `plugin_subs` its subcommands and `parsers` the source that reads the
/// flags of the plugin verb.
fn unreal(line: &str, help: &str, usage_of: &dyn Fn(&str) -> Option<String>, plugin_usage: &str, plugin_subs: &[&str], parsers: &str) -> Option<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [_, verb, rest @ ..] = words.as_slice() else { return None };
    // `cursio .`, `cursio PATH` and `cursio some/folder` open a folder: a path is no verb. `cursio 'cursio://open?folder=PATH'` puts a link to the window (b2578): an address is no verb either,
    // and a text writes it in quotes for a shell. `--help` and `--version` are read before any verb.
    if matches!(*verb, "." | ".." | "PATH" | "--help" | "-h" | "--version" | "-V")
        || verb.starts_with(['/', '~', '.'])
        || crate::control::is_link_word(verb.trim_matches(['\'', '"']))
    {
        return None;
    }
    if verb.starts_with('-') {
        return (!help.contains(&format!("cursio {verb}"))).then(|| format!("`cursio {verb}` is not in `cursio --help`"));
    }
    if *verb == "plugin" {
        // A subcommand, or none (`cursio plugin --skill`, `cursio plugin`): the flags are those of its own lines.
        let (sub, flags) = match rest.split_first() {
            Some((first, flags)) if first.chars().all(|ch| ch.is_ascii_lowercase()) => (*first, flags),
            _ => ("--skill", rest),
        };
        if sub != "--skill" && !plugin_subs.contains(&sub) {
            return Some(format!("`cursio plugin {sub}` is not a subcommand: they are {}", plugin_subs.join(", ")));
        }
        // What follows the name of a command of a plugin is that plugin's own to read.
        if sub == "run" {
            return None;
        }
        let own = usage_of_sub(plugin_usage, sub);
        for flag in flags.iter().filter_map(|word| flag_of(word)) {
            if flag != "--machine" && !own.contains(flag) {
                return Some(format!("`{flag}` is not in the lines of `cursio plugin {sub}` in `cursio plugin --help`"));
            }
            if !parsers.contains(&format!("\"{flag}\"")) {
                return Some(format!("`{flag}` is in the usage of `cursio plugin` and nothing reads it"));
            }
        }
        return None;
    }
    if !verbs_of_help(help).iter().any(|known| known == verb) {
        return Some(format!("`cursio {verb}` is not a verb of `cursio --help`"));
    }
    let Some(usage) = usage_of(verb) else { return Some(format!("`cursio {verb}` has no lines in `cursio --help`")) };
    rest.iter().filter_map(|word| flag_of(word)).find(|flag| !usage.contains(flag)).map(|flag| format!("`{flag}` is not in the lines of `cursio {verb}` in `cursio --help`"))
}

fn plugin_subs() -> Vec<&'static str> {
    SUBCOMMANDS.iter().map(|(name, _)| *name).collect()
}

fn parsers() -> String {
    format!("{}\n{}", crate::testkit::tree::read("core/src/plugin_cmd.rs"), crate::testkit::tree::read("core/src/control.rs"))
}

#[test]
fn every_command_line_that_the_texts_of_the_plugin_path_name_is_one_that_the_binary_has() {
    let (help, subs, parsers) = (crate::help(), plugin_subs(), parsers());
    let mut checked = 0;
    let mut wrong = Vec::new();
    let mut read: Vec<(String, usize)> = Vec::new();
    for (place, text) in texts() {
        let lines = command_lines(&text);
        read.push((place.clone(), lines.len()));
        for line in lines {
            checked += 1;
            if let Some(why) = unreal(&line, &help, &crate::usage_of, USAGE, &subs, &parsers) {
                wrong.push(format!("{place}: `{line}`: {why}"));
            }
        }
    }
    // Each text that teaches the plugin path is really read: a text that came out empty would pass for ever.
    for (place, least) in [("the skill cursio-plugins (src/library.rs)", 5), ("the guide of cursio plugin --skill (src/plugin_scaffold.rs)", 5), ("docs/REFERENCE.md", 30)] {
        let found = read.iter().find(|(name, _)| name == place).map(|(_, count)| *count);
        assert!(found.is_some_and(|count| count >= least), "{place}: {found:?} command lines were read, and at least {least} are there");
    }
    assert!(checked >= 100, "the texts have {checked} command lines: the reading of them has broken");
    assert_eq!(wrong, Vec::<String>::new(), "a text names a command or a flag that the binary does not have");
}

#[test]
fn the_check_fails_on_a_flag_a_subcommand_and_a_verb_that_are_not_there_and_passes_the_real_ones() {
    let (help, subs, parsers) = (crate::help(), plugin_subs(), parsers());
    let check = |line: &str| unreal(line, &help, &crate::usage_of, USAGE, &subs, &parsers);
    for real in [
        "cursio plugin new ID --description \"x\"",
        "cursio plugin new <id> --description \"What this plugin does\"",
        "cursio plugin build ID --release --json",
        "cursio plugin logs ID -n 20",
        "cursio plugin install owner/repo --ref v1 --build",
        "cursio plugin --skill",
        "cursio plugin enable",
        "cursio plugin run ID NAME --what-the-plugin-itself-takes",
        "cursio plugin",
        "cursio spawn --name x",
        "cursio hooks install claude --usage",
        "cursio tab new --focus",
        "cursio .",
        "cursio PATH",
        "cursio 'cursio://prompt?text=hello'",
        "cursio cursio://open?folder=PATH",
        "cursio --safe",
        "cursio -e COMMAND",
        "cursio",
    ] {
        assert_eq!(check(real), None, "{real}");
    }
    for (wrong, why) in [
        ("cursio plugin new ID --template rust", "`--template` is not in the lines of `cursio plugin new`"),
        ("cursio plugin new ID --release", "`--release` is not in the lines of `cursio plugin new`"),
        ("cursio plugin frobnicate ID", "`cursio plugin frobnicate` is not a subcommand"),
        ("cursio plugin build ID --offline", "`--offline` is not in the lines of `cursio plugin build`"),
        ("cursio pluginz list", "`cursio pluginz` is not a verb of `cursio --help`"),
        ("cursio 'cursio:open'", "`cursio 'cursio:open'` is not a verb of `cursio --help`"),
        ("cursio spawn --nope", "`--nope` is not in the lines of `cursio spawn` in `cursio --help`"),
        ("cursio --nonsense", "`cursio --nonsense` is not in `cursio --help`"),
    ] {
        let said = check(wrong).unwrap_or_else(|| panic!("{wrong} was passed"));
        assert!(said.starts_with(why), "{wrong}: {said}");
    }
    // The reading of the texts: spans and the lines of a fenced block, and not what is only near the word.
    let text = "Run `cursio plugin build ID` and `not a command`.\n```sh\n  cursio plugin new x\n  $ cursio plugin dev x\n  echo cursio plugin gone\n```\nA `cursio` alone.";
    assert_eq!(command_lines(text), ["cursio plugin build ID", "cursio plugin new x", "cursio plugin dev x", "cursio"]);
}

#[test]
fn the_texts_name_every_subcommand_of_the_plugin_verb_where_they_list_them_and_the_help_does_too() {
    // `cursio --help` has the lines of the verb, and the row of docs/REFERENCE.md lists what it has: a subcommand that is added is named in both.
    let help = crate::help();
    let lines = crate::usage_of("plugin").expect("cursio --help has the plugin verb");
    let reference = std::fs::read_to_string(crate::testkit::tree::root().join("docs/REFERENCE.md")).unwrap();
    let row = reference.lines().find(|line| line.starts_with("| `cursio plugin` |")).expect("REFERENCE.md has the row of cursio plugin");
    let names = |text: &str| -> Vec<String> { text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-').map(str::to_string).collect() };
    let (in_help, in_row) = (names(&lines), names(row));
    for (name, _) in SUBCOMMANDS {
        assert!(in_help.iter().any(|word| word == name), "`cursio --help` does not name `{name}`: {lines}");
        assert!(in_row.iter().any(|word| word == name), "the row of `cursio plugin` in docs/REFERENCE.md does not name `{name}`: {row}");
    }
    assert!(lines.contains("--skill") && row.contains("--skill"), "the guide for an agent is named too");
    assert!(help.contains("cursio plugin"), "the plugin verb is in `cursio --help`");
}

#[test]
fn the_skill_and_the_guide_name_the_rust_and_the_edition_that_the_scaffold_needs_and_what_doctor_says() {
    let rust = crate::plugin_scaffold::SCAFFOLD_RUST_VERSION;
    let edition = crate::plugin_scaffold::SCAFFOLD_EDITION;
    let skill = crate::library::builtin_cursio_plugins_skill_md();
    let guide = crate::plugin_scaffold::plugin_authoring_guide_md();
    for (place, text) in [("the skill", skill.as_str()), ("the guide", guide)] {
        assert!(text.contains(rust), "{place} does not name Rust {rust}");
        assert!(text.contains(&format!("edition {edition}")), "{place} does not name edition {edition}");
        assert!(text.contains("cursio plugin doctor"), "{place} does not name doctor");
        assert!(text.contains("build.log"), "{place} does not say that doctor names the log of a build that failed");
    }
    // What doctor says is what the code says: the words of the texts are the code's.
    let code = crate::testkit::tree::read("core/src/plugin_cmd.rs");
    assert!(code.contains("fix the source and run cursio plugin build"), "doctor no longer says it: mend the texts with it");
    for text in [skill.as_str(), guide] {
        assert!(text.contains("fix the source"), "a text does not say what doctor tells of a build that failed");
    }
    // The skill stays what its own limit says: forty lines with the front matter.
    assert!(skill.lines().count() <= 40, "{} lines", skill.lines().count());
}
