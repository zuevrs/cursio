//! A start about another computer carries nothing of this one's panes (b177, `fix74_remote_parent_and_rig_word`): no parent, a key of the
//! pane's own, and a word on stderr. A server takes the parent of a start as its own pane (`server_remote_parent_tests.rs`: the report of
//! the helper is typed into it, the caps count it), and a pane number means something only to the computer that gave it. The three
//! commands build what they send in `spawn_launch`, `agent_start_launch` and `tab_launches`: a command itself needs a server, and the
//! computer it is about (`MACHINE`) is set once for a whole process, so these are the places a test can reach. A `MachineConfig` here is a
//! name and nothing is reached over ssh.

use super::*;
use crate::server::{IdemEntry, IdemOutcome, check_idem_table};
use std::collections::HashMap;

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

#[test]
fn a_start_sends_the_pane_it_runs_in_to_this_computer_and_none_to_another() {
    let machine = devbox();
    assert_eq!(remote_safe_parent(Some(7), None), Some(7));
    assert_eq!(remote_safe_parent(Some(7), Some(&machine)), None);
    assert_eq!(remote_safe_parent(None, Some(&machine)), None);
    assert_eq!(remote_safe_parent(None, None), None);
}

#[cfg_attr(windows, ignore = "a path written with a leading slash and no drive is read on Windows as a path on the current drive, so the words carry a drive the test does not expect")]
#[test]
fn spawn_sends_no_parent_to_another_computer_and_keeps_it_for_this_one() {
    let args = Args::read(&words(&["--name", "w", "--cwd", "/work", "--run", "ls", "--idem", "k"]), &[], &["--name", "--cwd", "--run", "--idem"]).unwrap();
    let sent = |parent_pane, idem: &str| Launch {
        cwd: Some("/work".into()),
        name: Some("w".into()),
        input: Some("ls\r".into()),
        parent_pane,
        idem: Some(idem.into()),
    };
    assert_eq!(spawn_launch(&args, Some(7), Some(&devbox())), sent(None, "pane7:k"));
    assert_eq!(spawn_launch(&args, Some(7), None), sent(Some(7), "k"));
    assert_eq!(spawn_launch(&args, None, Some(&devbox())), sent(None, "k"), "a person at a terminal has no pane to put before the key");
}

#[cfg_attr(windows, ignore = "a path written with a leading slash and no drive is read on Windows as a path on the current drive, so the words carry a drive the test does not expect")]
#[test]
fn agent_start_sends_no_parent_to_another_computer_and_keeps_it_for_this_one() {
    let options = ["--name", "--cwd", "--prompt", "--timeout", "--idem", "--model"];
    let args = Args::read(&words(&["--name", "review", "--cwd", "/work", "--idem", "k"]), &["--wait", "--terminal"], &options).unwrap();
    let sent = |parent_pane, idem: &str| Launch {
        cwd: Some("/work".into()),
        name: Some("review".into()),
        input: Some("claude\r".into()),
        parent_pane,
        idem: Some(idem.into()),
    };
    assert_eq!(agent_start_launch(&args, "claude", Some(7), Some(&devbox())), sent(None, "pane7:k"));
    assert_eq!(agent_start_launch(&args, "claude", Some(7), None), sent(Some(7), "k"));
    assert_eq!(agent_start_launch(&args, "claude", None, Some(&devbox())), sent(None, "k"));
    // No key asked for: none is made up.
    let bare = Args::read(&words(&["--name", "review"]), &["--wait", "--terminal"], &options).unwrap();
    assert_eq!(agent_start_launch(&bare, "claude", Some(7), Some(&devbox())).idem, None);
}

#[cfg(unix)]
#[test]
fn tab_new_sends_no_parent_to_another_computer_for_any_of_its_panes() {
    let groups = || vec![words(&["htop"]), words(&["sh -c 'echo a'"]), Vec::new()];
    let machine = devbox();
    let inputs = |panes: &[Launch]| panes.iter().map(|pane| pane.input.clone()).collect::<Vec<_>>();
    let there = tab_launches(groups(), Some("/work".into()), Some(7), Some(&machine));
    assert_eq!(there.len(), 3);
    assert!(there.iter().all(|pane| pane.parent_pane.is_none() && pane.cwd.as_deref() == Some("/work") && pane.idem.is_none()), "{there:?}");
    // What each pane runs is what it ran: a group with no words is a shell.
    assert_eq!(inputs(&there), vec![Some("htop\r".to_string()), Some("sh -c 'echo a'\r".to_string()), None]);
    let here = tab_launches(groups(), Some("/work".into()), Some(7), None);
    assert!(here.iter().all(|pane| pane.parent_pane == Some(7)), "{here:?}");
    assert_eq!(inputs(&here), inputs(&there));
    // The key of the tab as a whole is the one that is given the server.
    assert_eq!(remote_safe_idem(Some("fleet".into()), Some(7), Some(&machine)), Some("pane7:fleet".to_string()));
    assert_eq!(remote_safe_idem(Some("fleet".into()), Some(7), None), Some("fleet".to_string()));
}

#[test]
fn a_key_is_left_alone_when_there_is_nothing_to_tell_it_from_or_nothing_in_it() {
    let machine = devbox();
    assert_eq!(remote_safe_idem(None, Some(7), Some(&machine)), None);
    assert_eq!(remote_safe_idem(Some("k".into()), None, Some(&machine)), Some("k".to_string()));
    // The server drops a key with nothing in it (`launch` trims it): it is not made into a key by what goes before it.
    assert_eq!(remote_safe_idem(Some("  ".into()), Some(7), Some(&machine)), Some("  ".to_string()));
    assert_eq!(remote_safe_idem(Some(String::new()), Some(7), Some(&machine)), Some(String::new()));
}

#[test]
fn the_keys_of_two_managers_stay_apart_on_a_computer_that_is_told_no_parent() {
    let machine = devbox();
    let now = Instant::now();
    let command = Some("claude --print\r");
    let mut table = HashMap::new();
    // Manager 7 started a helper there (pane 1048577) under the key `review`: what `Server::launch` remembers of it, with no parent.
    let sent = remote_safe_idem(Some("review".into()), Some(7), Some(&machine)).unwrap();
    table.insert((None, sent.clone()), IdemEntry { pane: 1_048_577, input: command.map(str::to_string), at: now });
    // The same Manager asking again is given its helper back, as the key is for.
    assert_eq!(check_idem_table(&mut table, None, &sent, command, now), IdemOutcome::Replay(1_048_577));
    // Manager 9 on the same computer asks for `review` too, and with the same command: its helper is its own.
    let other = remote_safe_idem(Some("review".into()), Some(9), Some(&machine)).unwrap();
    assert_eq!(check_idem_table(&mut table, None, &other, command, now), IdemOutcome::Fresh);
    // Had the key gone as it was typed, Manager 7's entry would have been `(None, "review")` and Manager 9 would have been given its helper.
    let mut as_typed = HashMap::new();
    as_typed.insert((None, "review".to_string()), IdemEntry { pane: 1_048_577, input: command.map(str::to_string), at: now });
    assert_eq!(check_idem_table(&mut as_typed, None, "review", command, now), IdemOutcome::Replay(1_048_577));
}

#[test]
fn a_start_on_another_computer_from_a_pane_says_on_stderr_that_it_is_not_linked_to_the_pane() {
    let machine = devbox();
    assert_eq!(
        unlinked_note(Some(7), Some(&machine), &[1_048_577]).as_deref(),
        Some(
            "pane 1048577 on devbox is not linked to your pane 7, so nothing is reported to it when the work ends \
             (cursio wait --machine devbox 1048577 waits for it)"
        )
    );
    assert_eq!(
        unlinked_note(Some(7), Some(&machine), &[5, 6]).as_deref(),
        Some(
            "panes 5 6 on devbox are not linked to your pane 7, so nothing is reported to it when the work ends \
             (cursio wait --machine devbox 5 6 waits for it)"
        )
    );
    // Said when it is true: from a pane, to another computer, of something that was started.
    assert_eq!(unlinked_note(Some(7), None, &[5]), None, "on this computer the pane is the parent");
    assert_eq!(unlinked_note(None, Some(&machine), &[5]), None, "a person at a terminal has no pane to be linked to");
    assert_eq!(unlinked_note(Some(7), Some(&machine), &[]), None);
}
