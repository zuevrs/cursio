//! omp's command card shows the command: omp words a call of its shell by what it is for (`Running deploy`) and says the command itself beside the title (`Tool::args`), so the card that
//! the row opens to is given that command where the title is no command line. A title that carries its command, a call that was given none and a call that is no command are said
//! as they always were.

use super::*;

fn call(title: &str, kind: &str, args: Option<&str>) -> Tool {
    Tool {
        id: "1".into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: args.map(str::to_string),
        purpose: None,
    }
}

const STATES: [ToolState; 4] = [ToolState::Running, ToolState::Done, ToolState::Failed, ToolState::Stopped];

#[test]
fn a_command_that_omp_words_by_what_it_is_for_opens_to_the_command_it_was_given() {
    let deploy = call("Running deploy", "execute", Some("./deploy.sh --prod"));
    for state in STATES {
        let row = said(&deploy, state);
        assert_eq!(row.raw.as_deref(), Some("./deploy.sh --prod"), "{state:?}: the card of the row is the command that was given");
        assert_eq!(row.object, "deploy", "{state:?}: the row keeps the words that omp said");
    }
    assert_eq!(written(&deploy), "./deploy.sh --prod");

    // Words that begin with a verb of their own are the row's verb and object, and the card is the command all the same.
    let checking = call("Checking the build", "execute", Some("cargo check --workspace"));
    let row = said(&checking, ToolState::Done);
    assert_eq!((row.verb.as_str(), row.object.as_str(), row.raw.as_deref()), ("Checking", "the build", Some("cargo check --workspace")));

    // A script of several lines is given whole, with the space round it taken off.
    let script = call("Run the migration", "execute", Some("\nset -e\npsql -f up.sql\n"));
    assert_eq!(said(&script, ToolState::Done).raw.as_deref(), Some("set -e\npsql -f up.sql"));

    // Where the agent also said what it is for (`Tool::purpose`) the card is the command that was given and not the words of the title.
    let mut purposed_call = call("Running deploy", "execute", Some("./deploy.sh --prod"));
    purposed_call.purpose = Some("Put the build on the staging machine".into());
    assert_eq!(purposed(&purposed_call, ToolState::Done).and_then(|row| row.raw).as_deref(), Some("./deploy.sh --prod"));
}

#[test]
fn a_title_that_carries_its_command_and_a_call_given_none_are_said_as_they_were() {
    // The shapes of a title that carries its command (`Run ls -la`, backticks, `Bash:`, `$`): the same row whether the call was given the very command beside it or nothing.
    for (title, command) in [
        ("Run ls -la", "ls -la"),
        ("Running cargo test --lib", "cargo test --lib"),
        ("`cargo test --lib`", "cargo test --lib"),
        ("Bash: cargo test --lib", "cargo test --lib"),
        ("bash: cargo test --lib", "cargo test --lib"),
        ("$ cargo test --lib", "cargo test --lib"),
    ] {
        let bare = call(title, "execute", None);
        let given = call(title, "execute", Some(format!("{command}\n").as_str()));
        assert_eq!(written(&bare), command, "{title}");
        assert_eq!(written(&given), command, "{title}");
        for state in STATES {
            assert_eq!(said(&given, state), said(&bare, state), "{title} ({state:?}): the command that the title says is not said twice");
        }
    }

    // A call that was given no command has the card it had: nothing to open to but what it printed.
    for state in STATES {
        assert_eq!(said(&call("Running deploy", "execute", None), state).raw, None, "{state:?}");
        assert_eq!(said(&call("Running deploy", "execute", Some("  \n")), state).raw, None, "{state:?}: space is no command");
    }
    assert_eq!(written(&call("Running deploy", "execute", None)), "deploy");

    // Only a call of the `execute` kind has the arguments for its command: what a tool of a server was given is no command line.
    for (title, kind) in [("Running deploy", "read"), ("Running deploy", "search"), ("mcp__ci__run_pipeline", "execute"), ("Tool: ci/run_pipeline", "execute")] {
        let bare = call(title, kind, None);
        let given = call(title, kind, Some("{\"branch\":\"main\"}"));
        for state in STATES {
            assert_eq!(said(&given, state), said(&bare, state), "{title} [{kind}] ({state:?})");
        }
    }
}
