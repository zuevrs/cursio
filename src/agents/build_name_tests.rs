//! A command that runs Cursio as the file of a build (b118): the first word of a Thread's command is Cursio's when it is `cursio`, a path
//! to it or where a pane keeps it (`$CURSIO_BIN`), and in a pane of a Computer that Cursio updated that path ends in
//! `cursio-<build>` (`server::pane_chat_and_env` gives `CURSIO_BIN` the server's own file), so the rule is the one that every place asks
//! (`remote_update::is_cursio_program`) and not the bare name.

use super::*;

#[test]
fn a_command_that_runs_cursio_as_the_file_of_a_build_is_a_thread_as_one_that_runs_cursio_is() {
    for program in [
        "cursio",
        "/usr/local/bin/cursio",
        "$CURSIO_BIN",
        "\"$CURSIO_BIN\"",
        "${CURSIO_BIN}",
        "cursio-9d8b40f12",
        "/home/me/.cursio/bin/cursio-9d8b40f12",
        "/home/me/.cursio/bin/cursio-9d8b40f12+0f0f0f0",
        "\"/home/me/.cursio/bin/cursio-0123456789ab\"",
    ] {
        let command = format!("{program} acp --name \"omp\" -- omp acp");
        assert_eq!(acp_command_of(&command), Some("omp acp"), "{program}");
        assert_eq!(form_of(&command), Form::Chat, "{program}");
        // What has to be installed for it to start is the agent, and not Cursio.
        assert_eq!(needs_of(&command), Some("omp"), "{program}");
        // A Thread is given the tools of a person's choice (`with_chat_tools`) before the agent's own words.
        let given = with_chat_tools(&command, crate::config::ChatTools::Panes);
        assert_eq!(given, format!("{program} acp --name \"omp\" --tools panes -- omp acp"), "{program}");
    }
}

#[test]
fn a_command_that_runs_cursio_through_the_link_of_a_mac_computer_is_a_thread_as_one_that_runs_cursio_is() {
    // `current_exe` says the link `~/.cursio/bin/current` on a Mac that a Computer's Cursio was run through (Linux says the file it points
    // at), so `CURSIO_BIN` there is that path, and a command that an agent wrote out from it begins with it (b129).
    for program in [
        "/Users/me/.cursio/bin/current",
        "\"/Users/me/.cursio/bin/current\"",
        "'/Users/me/.cursio/bin/current'",
        "$HOME/.cursio/bin/current",
        "~/.cursio/bin/current",
        ".cursio/bin/current",
    ] {
        let command = format!("{program} acp --name \"omp\" -- omp acp");
        assert_eq!(acp_command_of(&command), Some("omp acp"), "{program}");
        assert_eq!(form_of(&command), Form::Chat, "{program}");
        assert_eq!(needs_of(&command), Some("omp"), "{program}");
        let given = with_chat_tools(&command, crate::config::ChatTools::Panes);
        assert_eq!(given, format!("{program} acp --name \"omp\" --tools panes -- omp acp"), "{program}");
    }
    // A program that is only called `current` is no one's but its owner's, wherever it is but in the folder that an update makes.
    for program in [
        "current",
        "./current",
        "/usr/local/bin/current",
        "/Users/me/.cursio/current",
        "/Users/me/cursio/bin/current",
        "/Users/me/.cursio/bin/current/x",
        "/Users/me/.cursio/bin/previous",
    ] {
        let command = format!("{program} acp --name \"omp\" -- omp acp");
        assert_eq!(acp_command_of(&command), None, "{program}");
        assert_eq!(form_of(&command), Form::Terminal, "{program}");
        assert_eq!(needs_of(&command), Some(program), "{program}");
        assert_eq!(with_chat_tools(&command, crate::config::ChatTools::Panes), command, "{program}");
    }
}

#[test]
fn a_command_that_runs_a_program_that_is_only_called_alike_is_no_thread() {
    // A person's own `cursio-notes`, a name that only starts alike, and cargo's test binary (`cursio-<16 digits of a hash>`).
    for program in [
        "cursiox",
        "my-cursio",
        "cursio-notes",
        "/work/target/release/deps/cursio-585a734bdabb9712",
        "cursio-linux-x86_64",
        "cursio-9d8b40f12.part",
    ] {
        let command = format!("{program} acp --name \"omp\" -- omp acp");
        assert_eq!(acp_command_of(&command), None, "{program}");
        assert_eq!(form_of(&command), Form::Terminal, "{program}");
        assert_eq!(needs_of(&command), Some(program), "{program}");
        assert_eq!(with_chat_tools(&command, crate::config::ChatTools::Panes), command, "{program}");
    }
}
