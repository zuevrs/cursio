//! What the window that made a pane is told of it as the pane is seated (`Server::tell_the_maker`, b950): the pid of its shell, which the window
//! reads what runs in the pane by (`Session::shell_pid`, the word of the pane's head). The server speaks of a pane again only when its foreground
//! program, its folder, its ports or its password change, or another program takes the front (`watch_panes`), so a shell that stood at its prompt with programs in the background was
//! never told to the window that made it, and its head had no word for them while a program in front had. The panes are the server's test panes
//! (no program, no terminal, no pty) and the window is a queue that can be read. And the name that the runs of the pane begin from (`Server::name_for_the_maker`), which it is told before the program can print a word.

use super::light_tests::window;
use super::*;

/// A pane's number is the key of stores that every test of the binary shares, so this is an unusual one.
const PANE: u32 = 5101;

/// The panes and the pids that a window was told of, oldest first: what `Reply::Info` says of the program there.
fn told(queue: &mpsc::Receiver<Frame>) -> Vec<(u32, Option<u32>)> {
    std::iter::from_fn(|| queue.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(Reply::Info { pane, pid, .. }) => Some((pane, pid)),
                _ => None,
            }
        })
        .collect()
}

#[test]
fn the_window_that_made_a_shell_is_told_its_pid_as_the_pane_is_seated_and_a_pane_that_nobody_asked_for_tells_no_one() {
    let server = Server::new_test_server();
    let _inputs = server.add_test_pane(PANE, None, "zsh", None);
    let pane = server.pane(PANE).expect("the pane was added");
    let (maker, queue) = window(1);
    Server::tell_the_maker(Some(&maker), &pane);
    // A plain shell has no key of a Thread to tell, but its pid is what the window reads its programs by (`add_test_pane` gives a pane 100 and its number).
    assert_eq!(told(&queue), vec![(PANE, Some(100 + PANE))], "the window that asked for a plain shell is told its pid");
    // A pane that an agent started for itself (`launch`) has no window that asked for it: there is no one to tell, and the windows learn of it as they always did.
    Server::tell_the_maker(None, &pane);
    assert!(told(&queue).is_empty(), "no window asked, so none is told");
}

/// The panes and the bytes that a window was sent as what a pane printed, oldest first.
fn printed(queue: &mpsc::Receiver<Frame>) -> Vec<(u32, Vec<u8>)> {
    std::iter::from_fn(|| queue.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Output { pane, data } => Some((pane, data)),
                _ => None,
            }
        })
        .collect()
}

#[test]
fn the_window_that_made_a_pane_is_told_the_name_its_runs_begin_from_as_a_frame_of_its_own_and_a_scanner_that_names_none_tells_nothing() {
    let server = Server::new_test_server();
    let _inputs = server.add_test_pane(PANE + 1, None, "zsh", None);
    let pane = server.pane(PANE + 1).expect("the pane was added");
    let (maker, queue) = window(1);
    // A scanner that names no run (a server of an earlier build's) has no name to say.
    Server::name_for_the_maker(Some(&maker), &pane);
    assert!(printed(&queue).is_empty(), "no name, nothing is said");
    // One that names its runs says the name that the next start follows, to the window that asked for the pane, as a frame that is that name and nothing else: what the window goes on from.
    lock(&pane.inner).taps = osc::Taps::naming();
    let begins_from = osc::seed_of(&lock(&pane.inner).taps.seed()).expect("a scanner that names its runs has a name to begin from");
    Server::name_for_the_maker(Some(&maker), &pane);
    let said = printed(&queue);
    assert_eq!(said.len(), 1, "one frame: {said:?}");
    assert_eq!(said[0].0, PANE + 1);
    assert_eq!(osc::seed_alone(&said[0].1), Some(begins_from), "the whole of the frame is the name");
    // A pane that an agent started for itself has no window that asked for it, and none is told.
    Server::name_for_the_maker(None, &pane);
    assert!(printed(&queue).is_empty(), "no window asked, so none is told");
}
