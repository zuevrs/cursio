//! `cursio actions`: ONE machine-readable list of what a program or an agent can ask Cursio to do: every verb of the command line and every tool of
//! the MCP server (`build105`, t7).
//!
//! It keeps no list of its own. The verbs are the table that the shell completions are made of (`completions::VERBS`: name, one line, the words that
//! follow and the flags), which a test of `main.rs` holds to the text of `cursio --help` both ways, with the lines of the usage that `cursio VERB
//! --help` prints (`usage_of`); whether a verb takes `--machine` is what the usage says and what the dispatcher's own tables say (`FAR_VERBS`,
//! `control::PANE_VERBS`). The tools are `mcp::listing()`, made of the table that the MCP server itself lists and calls its tools by
//! (`mcp::all_tools`). A verb that is added to `--help`, or a tool that is added to that table, is in the list by itself, and the tests here say that
//! each is, that nothing else is, and that every verb the dispatcher knows is there.

use serde_json::{Value, json};

/// One verb of the command line, as the table of its words has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verb {
    /// The word after `cursio`: `ps`, `tab`, `agent`, `--list`, `-e`.
    pub name: &'static str,
    /// What it is for, in one line (the line that the menus of the shell's completions show).
    pub about: &'static str,
    /// The words that may follow it first (`install` and `look` of `hooks`); none for a verb that has none.
    pub then: &'static [&'static str],
    /// The flags it takes, as they are typed.
    pub flags: &'static [&'static str],
    /// Whether it takes `--json`: what it prints can be read by a program.
    pub json: bool,
    /// Whether it takes `--machine NAME`: another computer's Cursio does it. Its flags name it, or the dispatcher hands the verb to that computer
    /// (`FAR_VERBS`), or it is one of the commands that work panes (`control::PANE_VERBS`, which all take a computer but `skill`).
    pub machine: bool,
    /// What `cursio VERB --help` prints: the lines of `cursio --help` that are about it, as they stand there.
    pub help: String,
}

/// The commands that work panes that take no computer: it prints the Skill and has no computer to be about (`computers_tests::sweep` holds this
/// to the same fact).
const NO_COMPUTER: &[&str] = &["skill"];

/// Whether the verb `name` takes `--machine NAME`.
fn takes_a_computer(name: &str, flags: &[&str]) -> bool {
    flags.contains(&"--machine")
        || crate::cli_hooks::is_far_verb(name)
        || (crate::control::run_known(name) && !NO_COMPUTER.contains(&name))
}

/// The verbs of this build, as the tests read them: for the system that they are run as (never Windows: `win_help::here`). `cursio actions` asks `verbs_on`.
#[cfg(any(test, test_support))]
pub fn verbs() -> Vec<Verb> {
    verbs_on(crate::win_help::here())
}

/// The verbs of the system that `windows` says, in the order of the table of the completions, without the ones that Windows refuses (`completions::offered`).
pub fn verbs_on(windows: bool) -> Vec<Verb> {
    crate::completions::offered(windows)
        .into_iter()
        .map(|verb| Verb {
            name: verb.name,
            about: verb.about,
            then: verb.then,
            flags: verb.flags,
            json: verb.flags.contains(&"--json"),
            machine: takes_a_computer(verb.name, verb.flags),
            help: crate::cli_hooks::usage_of(verb.name).unwrap_or_default(),
        })
        .collect()
}

fn verb_value(verb: &Verb) -> Value {
    json!({
        "name": verb.name,
        "about": verb.about,
        "then": verb.then,
        "flags": verb.flags,
        "json": verb.json,
        "machine": verb.machine,
        "help": verb.help,
    })
}

fn tool_value(tool: &crate::mcp::Listed) -> Value {
    let args: Vec<Value> = tool.args.iter().map(|(name, required)| json!({ "name": name, "required": required })).collect();
    json!({
        "name": tool.name,
        "title": tool.title,
        "about": tool.about,
        "group": tool.group,
        "level": tool.level,
        "effect": tool.effect,
        "web": tool.web,
        "args": args,
    })
}

/// What `cursio actions --json` prints: the verbs, then the tools.
pub fn list_json() -> Value {
    list_json_on(crate::win_help::here())
}

/// `list_json` for the system that `windows` says.
pub fn list_json_on(windows: bool) -> Value {
    json!({
        "version": env!("CURSIO_VERSION"),
        "verbs": verbs_on(windows).iter().map(verb_value).collect::<Vec<_>>(),
        "tools": crate::mcp::listing_on(windows).iter().map(tool_value).collect::<Vec<_>>(),
    })
}

/// What `cursio actions` prints for a person: a line for each verb and for each tool.
pub fn list_text() -> String {
    list_text_on(crate::win_help::here())
}

/// `list_text` for the system that `windows` says.
pub fn list_text_on(windows: bool) -> String {
    let mut out = String::from("Verbs of the command line (cursio VERB --help says more):\n");
    for verb in verbs_on(windows) {
        out.push_str(&format!("  {:<14} {}\n", verb.name, verb.about));
    }
    out.push_str("\nTools of the MCP server (cursio mcp tools):\n");
    for tool in crate::mcp::listing_on(windows) {
        out.push_str(&format!("  {:<20} {}\n", tool.name, tool.about));
    }
    out
}

/// `cursio actions [--json]`. `--help` is answered before it gets here (`HELP_FROM_USAGE`).
pub fn command(args: &[String]) -> i32 {
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            other => {
                eprintln!("cursio actions: unknown argument `{other}`\n\n{}", crate::cli_hooks::usage_of("actions").unwrap_or_default());
                return 2;
            }
        }
    }
    if json {
        println!("{}", list_json());
    } else {
        print!("{}", list_text());
    }
    0
}
