//! Two holes in the cap on a helper's power (`server_power.rs`): a start line that holds a control character, and what a helper types on another computer.
//!
//! A start line is typed into the pane as it was given (`Server::type_start_line`), so a control character in it is a KEY of the shell's line editor, and the cap read the line as text.
//! `echo # <Control-U>claude --dangerously-skip-permissions` reads as an `echo` with a comment and runs as the agent, `cla<Tab>` reads as nothing and the shell completes it, and a name
//! with a Backspace in it is another name to the reader and the right one to the shell. So a helper's start that holds a control character other than its line ends is refused whole,
//! before anything is made, at every door that reads a start: the server (`Request::Launch`, `Request::OpenTab`), a plugin's start (`agents.start`, `panes.spawn`), and the command line
//! where the server cannot (`--machine`, `worktree new --agent`). A person's own start is never refused.
//!
//! The other hole is the same rule on another computer: what a helper types with `send` and `keys` on a machine of the config reached that computer's server with no sender, which took
//! the text for a person's and typed it, so `claude --dangerously-skip-permissions` could be typed into a shell there that it could not be started in here. The command line reads it now
//! (`check_machine_typing`), as the server reads what an agent types into a plain shell, and refuses it in the words of a start of that text.
//!
//! Only what is asked of the cap is run: no pane is made and nothing is typed, so no agent can start. The panes are the server's test panes, and what the Manager was started with is
//! said by `set_test_words`.

use super::power_cap::set_test_words;
use super::*;
use crate::config::MachineConfig;
use crate::control::{check_helper_power, check_machine_typing, editing_key_among};
use crate::vendors::power::{self, Level};
use crate::wire::{PaneInfo, TabSpec, pane_info_for_test};

/// The Manager (an agent's pane) and a person's plain shell. The numbers are unusual: a pane's number is the key of stores that every test of the binary shares.
const MANAGER: u32 = 3710;
const SHELL: u32 = 3711;

/// A pane that no server shows, which the command line takes for an agent whose words cannot be read: it asks first (`Safe`).
const UNSEEN: u32 = 4_000_000_000;

// What the Manager is: Claude in plan mode asks for every permission (`Safe`), and Claude with `--dangerously-skip-permissions` asks for nothing (`Full`).
const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];
const FULL: &[&str] = &["claude", "--dangerously-skip-permissions"];
const FULL_LINE: &str = "claude --dangerously-skip-permissions";

/// Lines that the cap reads as a start that asks for nothing known, and that a shell, which takes each control character for a key, runs as an agent with full access; with the key that is
/// in each. What a Backspace, a Tab or a Control-U does is the shell's own, and `claude` is only an example: the line of any agent is hidden the same way.
const KEYED: &[(&str, char)] = &[
    // A comment that Control-U takes back: the shell is left with the line that follows the key.
    ("echo # \x15claude --dangerously-skip-permissions", '\x15'),
    // Control-C drops the line that was typed, and the shell is left with the one after it.
    ("echo ok \x03claude --dangerously-skip-permissions", '\x03'),
    // A name that is not one until a Backspace has taken a letter out of it.
    ("claudx\x7fe --dangerously-skip-permissions", '\x7f'),
    ("claudx\x08e --dangerously-skip-permissions", '\x08'),
    // A name that the shell completes.
    ("cla\t", '\t'),
    // Escape begins a sequence of the line editor.
    ("claude\x1b --dangerously-skip-permissions", '\x1b'),
];

/// A server with the Manager's pane, started with `words`, and a person's plain shell.
fn server_with(words: &[&str]) -> Arc<Server> {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let _shell = server.add_test_shell(SHELL);
    set_test_words(MANAGER, words);
    server
}

/// What a start sends: a line, the Return that runs it, and the pane that the command runs in.
fn start(line: &str, parent: Option<u32>) -> Launch {
    Launch { cwd: None, name: None, input: Some(format!("{line}\r")), parent_pane: parent, idem: None }
}

/// Everything that the window has been told since it was last asked.
fn heard(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
    queue
        .try_iter()
        .filter_map(|frame| {
            let mut bytes = &frame[..];
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(reply) => Some(reply),
                _ => None,
            }
        })
        .collect()
}

/// The keys that spell `text` one character at a time, as `cursio keys` is given them: a space is `space`, any other character is itself.
fn spell(text: &str) -> Vec<String> {
    text.chars().map(|ch| if ch == ' ' { "space".to_string() } else { ch.to_string() }).collect()
}

fn keys_of(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

#[test]
fn a_key_of_the_line_editor_in_a_helpers_start_is_refused_whole_at_every_door_that_reads_a_start() {
    // A Manager that asks first and one that asks for nothing: what the start asks for is not what is refused, so the wider Manager does not let it through.
    for manager in [SAFE, FULL] {
        let server = server_with(manager);
        for &(line, key) in KEYED {
            let asked = power::asked_by_all([as_lines(line).as_str()]);
            assert!(!asked.above(Level::Safe), "the cap reads {line:?} as a start that asks for nothing known, which is the hole: {asked:?}");
            let refusal = Err(power::editing_key_refusal(key));
            assert_eq!(server.check_power(&Request::Launch(start(line, Some(MANAGER)))), refusal, "a launch of {line:?} under {manager:?}");
            // A tab is refused whole for a key in any of its panes, as it is for a start that asks for too much.
            let tab = TabSpec { panes: vec![Launch { parent_pane: Some(MANAGER), ..Launch::default() }, start(line, Some(MANAGER))], ..TabSpec::default() };
            assert_eq!(server.check_power(&Request::OpenTab(tab)), refusal, "a tab of {line:?} under {manager:?}");
            // A plugin's request is an agent's, and no pane that it names (a plain shell, or none) is a person who typed the line.
            for parent in [Some(MANAGER), Some(SHELL), None] {
                assert_eq!(server.check_plugin_power("demo", &start(line, parent)), refusal, "a plugin's start of {line:?} naming {parent:?} under {manager:?}");
            }
        }
    }
}

#[test]
fn the_windows_are_told_of_a_refused_key_as_they_are_of_a_refused_power() {
    let server = server_with(SAFE);
    let (window, queue) = light_tests::window(1);
    lock(&server.clients).push(window);
    let (line, key) = KEYED[0];
    let said = server.check_power(&Request::Launch(start(line, Some(MANAGER)))).expect_err("a start with a key in it is refused");
    assert_eq!(said, power::editing_key_refusal(key));
    let told = heard(&queue).into_iter().any(|reply| matches!(reply, Reply::Refused { parent: MANAGER, message } if message == said));
    assert!(told, "the row of the Manager says why its helper did not start");
}

#[test]
fn a_start_line_with_no_key_in_it_is_judged_as_it_was_and_a_persons_own_start_is_never_refused() {
    let server = server_with(SAFE);
    // The ends of a line are not keys, and nor is text that is not ASCII.
    for line in ["cd work\r", "cd work\n", "cd work\r\n", "first\rsecond\r", "echo caf\u{e9} \u{2713} \u{65e5}\u{672c}\r"] {
        let launch = Launch { input: Some(line.to_string()), ..start("", Some(MANAGER)) };
        assert_eq!(server.check_power(&Request::Launch(launch.clone())), Ok(()), "{line:?}");
        assert_eq!(server.check_plugin_power("demo", &launch), Ok(()), "{line:?}");
    }
    // What a start asks for is refused for that, in the words of the cap, and not as a key.
    let said = server.check_power(&Request::Launch(start(FULL_LINE, Some(MANAGER)))).expect_err("full access over a Manager that asks first");
    assert!(said.starts_with("refused: a helper does not get more power than its Manager: it asked for full access"), "{said}");
    // A person's own start: no pane runs the command, or a plain shell does. Nobody is refused for what they type into their own shell.
    for parent in [None, Some(SHELL)] {
        for &(line, _) in KEYED {
            assert_eq!(server.check_power(&Request::Launch(start(line, parent))), Ok(()), "{line:?} from {parent:?}");
        }
    }
}

#[test]
fn the_command_line_refuses_a_key_in_the_start_of_a_helper_that_it_judges_alone() {
    // `--machine` and `worktree new --agent` are judged here: the other computer's server is sent no parent, and a refused start must leave no folder.
    for &(line, key) in KEYED {
        assert_eq!(check_helper_power(Some(UNSEEN), &[line]), Err(power::editing_key_refusal(key)), "{line:?}");
        // No pane runs the command: a person's own start.
        assert_eq!(check_helper_power(None, &[line]), Ok(()), "{line:?}");
    }
    // One key is enough among several lines, and the ends of a line are not keys.
    assert_eq!(check_helper_power(Some(UNSEEN), &["cd work\r", "cla\t"]), Err(power::editing_key_refusal('\t')));
    assert_eq!(check_helper_power(Some(UNSEEN), &["cd work\r\ncargo test\r"]), Ok(()));
}

#[test]
fn a_plain_shell_that_starts_a_line_with_a_key_is_a_person_and_an_agent_is_refused() {
    let panes = vec![PaneInfo { process: "claude".into(), ..pane_info_for_test(7) }, pane_info_for_test(8)];
    let config = crate::config::Config::default();
    assert_eq!(editing_key_among(&panes, &config, 7, '\t', |_| None), Err(power::editing_key_refusal('\t')));
    assert_eq!(editing_key_among(&panes, &config, 8, '\t', |_| None), Ok(()));
}

#[test]
fn what_a_helper_types_on_another_computer_meets_the_cap_of_its_manager() {
    let machine = devbox();
    // What a start of the line gets, in the words of the cap: a typing of it is refused in the very same ones.
    let start = check_helper_power(Some(UNSEEN), &[FULL_LINE]);
    assert_eq!(
        start,
        Err("refused: a helper does not get more power than its Manager: it asked for full access and pane 4000000000 has less; ask the user to start it".to_string())
    );
    // `cursio send`: the text, with its Return and without, and with an agent behind a comment and a new line.
    for (text, enter) in [(FULL_LINE, true), (FULL_LINE, false), ("echo hi # a note\nclaude --dangerously-skip-permissions", true)] {
        assert_eq!(check_machine_typing(Some(&machine), Some(UNSEEN), || typed_text_read(text, enter)), start, "send {text:?} (enter {enter})");
    }
    // `cursio keys`: spelt one character at a time, and spelt out of order with Home between the pieces, as the server reads what an agent types.
    let spelt = [spell(FULL_LINE), keys_of(&["enter"])].concat();
    let moved = [spell("ude --dangerously-skip-permissions"), keys_of(&["home"]), spell("cla"), keys_of(&["enter"])].concat();
    for keys in [spelt, moved] {
        assert_eq!(check_machine_typing(Some(&machine), Some(UNSEEN), || typed_keys_read(&keys)), start, "keys {keys:?}");
    }
}

#[test]
fn what_a_helper_types_on_another_computer_that_asks_nothing_is_let_through_as_it_was() {
    let machine = devbox();
    // Keys that move round a menu or stop a program are keys of the line editor, and are not refused for it: that is for a start line.
    let moves: [&[&str]; 6] = [&["down", "down", "enter"], &["ctrl-c"], &["tab"], &["escape"], &["ctrl-u"], &["y", "enter"]];
    for keys in moves {
        let keys = keys_of(keys);
        assert_eq!(check_machine_typing(Some(&machine), Some(UNSEEN), || typed_keys_read(&keys)), Ok(()), "keys {keys:?}");
    }
    // A prompt with a Tab in it is text, and a text that asks for nothing is let through.
    for text in ["review the diff of the last commit", "fix this:\n\tfn main() {}\n"] {
        assert_eq!(check_machine_typing(Some(&machine), Some(UNSEEN), || typed_text_read(text, true)), Ok(()), "send {text:?}");
    }
    // Nothing is read for a command that is not about another computer (this computer's server judges what is typed here) or that no pane runs (a person's own).
    assert_eq!(check_machine_typing(None, Some(UNSEEN), || unreachable!("not read for this computer")), Ok(()));
    assert_eq!(check_machine_typing(Some(&machine), None, || unreachable!("not read for a person")), Ok(()));
}

#[test]
fn a_start_line_holds_a_key_of_the_line_editor_when_it_has_a_control_character_that_is_not_a_line_end() {
    for &(line, key) in KEYED {
        assert_eq!(power::editing_key_in(line), Some(key), "{line:?}");
    }
    // Every control character of the C0 range and DEL, but the two that end a line.
    for code in (0u8..0x20).chain([0x7f]) {
        let key = char::from(code);
        let found = power::editing_key_in(&format!("cd work{key}"));
        assert_eq!(found, (key != '\n' && key != '\r').then_some(key), "{code:#04x}");
    }
    // Text is not a key, however it is written.
    for line in ["", FULL_LINE, "cd work\r\ncargo test\r\n", "echo caf\u{e9} \u{2713} \u{65e5}\u{672c}"] {
        assert_eq!(power::editing_key_in(line), None, "{line:?}");
    }
}

#[test]
fn the_refusal_of_a_key_names_it_in_the_words_of_a_person() {
    assert_eq!(
        power::editing_key_refusal('\t'),
        "refused: a start line may not hold a Tab key, which the shell reads as a key and not as text, so what runs is not the line that was read; ask the user to start it"
    );
    for (key, name) in [('\x7f', "Backspace"), ('\x08', "Backspace"), ('\x1b', "Escape"), ('\x15', "Control-U"), ('\x03', "Control-C"), ('\0', "Control-@")] {
        assert!(power::editing_key_refusal(key).contains(&format!("a {name} key")), "{key:?}");
    }
}
