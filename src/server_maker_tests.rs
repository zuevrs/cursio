//! What the window that made a pane is told of it as the pane is seated (`Server::tell_the_maker`, b950): the pid of its shell, which the window
//! reads what runs in the pane by (`Session::shell_pid`, the word of the pane's head). The server speaks of a pane again only when its foreground
//! program, its folder, its ports or its password change (`watch_panes`), so a shell that stood at its prompt with programs in the background was
//! never told to the window that made it, and its head had no word for them while a program in front had. The panes are the server's test panes
//! (no program, no terminal, no pty) and the window is a queue that can be read.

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
