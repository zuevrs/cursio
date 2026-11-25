//! The recipe for the Shortcuts app on the scripts page (b3552, his A1065a). Cursio has no action of its own in that app, so the page tells how the `cursio` command does the same through the
//! action Run Shell Script: it lists the Computers and the panes and runs a command in one of them. A recipe that names a verb or a flag that the command has not is worse than none, so every
//! line of it is read against the usage text of `cursio --help`: its verb is one of the verbs there, and each flag it gives is one of that verb's, or `--machine`, which every verb takes.

use super::{documents, section};

/// The usage of the verb that begins with `words` (`machine list`, `send`): its line of `cursio --help` and the lines under it, down to the next line that begins a usage.
fn usage_of(words: &str) -> Option<String> {
    let mut paragraph = String::new();
    let mut inside = false;
    for line in crate::help().lines() {
        if let Some(rest) = line.strip_prefix("       cursio ") {
            inside = rest == words || rest.starts_with(&format!("{words} "));
        }
        if inside {
            paragraph.push_str(line);
            paragraph.push('\n');
        }
    }
    (!paragraph.is_empty()).then_some(paragraph)
}

/// Whether `flag` is a word of the usage, and not only the beginning of one (`--time` is in `--timeout`, and is no flag of the verb).
fn has_flag(usage: &str, flag: &str) -> bool {
    usage.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-')).any(|word| word == flag)
}

/// The scripts page, and the section of it for the Shortcuts app.
fn recipe_of(page: &str) -> &str {
    section(page, "Run a command from the Shortcuts app")
}

fn scripts_page() -> String {
    documents().into_iter().find(|(path, _)| path.ends_with("docs/scripts.md")).expect("docs/scripts.md is one of the documents").1
}

#[test]
fn every_command_of_the_shortcuts_recipe_is_a_verb_of_the_usage_and_every_flag_it_gives_is_one_of_the_verbs() {
    let page = scripts_page();
    let recipe = recipe_of(&page);
    let every_verb_takes_machine = crate::help().lines().any(|line| line.trim_start().starts_with("cursio ... --machine NAME"));
    assert!(every_verb_takes_machine, "the usage says that every verb takes `--machine NAME`: mend the recipe and this test with it");
    let mut seen = Vec::new();
    let mut fenced = false;
    for line in recipe.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        let Some(command) = line.strip_prefix("$CURSIO ").filter(|_| fenced) else {
            continue;
        };
        let command = command.split(" #").next().unwrap_or_default();
        let words: Vec<&str> = command.split_whitespace().collect();
        let two = words.iter().take(2).copied().collect::<Vec<_>>().join(" ");
        let (verb, usage) = [two.as_str(), words[0]]
            .into_iter()
            .find_map(|verb| usage_of(verb).map(|usage| (verb.to_string(), usage)))
            .unwrap_or_else(|| panic!("`{command}` begins with no verb of `cursio --help`"));
        for flag in words.iter().take_while(|word| **word != "--").filter(|word| word.starts_with("--")) {
            assert!((*flag == "--machine" && every_verb_takes_machine) || has_flag(&usage, flag), "`{command}` gives {flag}, which the usage of `{verb}` does not have:\n{usage}");
        }
        seen.push(verb);
    }
    for verb in ["machine list", "ps", "send", "run"] {
        assert!(seen.iter().any(|seen| seen == verb), "the recipe shows no `{verb}`: {seen:?}");
    }
}

#[test]
fn the_flags_that_the_recipe_names_in_its_sentences_are_flags_of_send_and_the_pages_that_point_to_it_say_so() {
    let page = scripts_page();
    let recipe = recipe_of(&page);
    let send = usage_of("send").expect("`send` is a verb of the usage");
    let mut named = Vec::new();
    let mut fenced = false;
    for line in recipe.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            named.extend(line.split('`').skip(1).step_by(2).filter(|span| span.starts_with("--")).filter_map(|span| span.split(' ').next()));
        }
    }
    assert!(named.contains(&"--when") && named.contains(&"--force"), "the recipe says what to do where `send` refuses a pane: {named:?}");
    for flag in named {
        assert!(send.contains(flag), "the recipe names {flag} for `send`, and the usage of `send` does not have it:\n{send}");
    }
    assert!(page.contains("Shortcuts app"), "the page's opening says that it has a recipe for the Shortcuts app");
    let index = documents().into_iter().find(|(path, _)| path.ends_with("docs/README.md")).expect("docs/README.md is one of the documents").1;
    assert!(index.contains("Shortcuts app"), "the index of the documents points to the recipe");
}
