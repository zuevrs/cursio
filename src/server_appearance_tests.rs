//! Which ground the programs of a server chose their colours for (b4939, `server_appearance.rs`): a window that said its ground with its palette is told the ground of the window that sent the palette last, when it
//! says it and whenever that changes; a window of an older build says none and is told nothing, and a command line is no window. The windows are the server's test windows (a queue to read, no socket).

use super::*;

type Frame = Arc<Vec<u8>>;

/// A connection: a window of the person (it said `outside` in its greeting, as every window does) or a command line.
fn connection(id: u64, window: bool) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: window, native: false, feeds: AtomicBool::new(false), tabs: true, lag: Arc::new(Lag::default()) };
    (Arc::new(client), queue)
}

/// A connection comes the way `serve_within` takes one: it is among the clients.
fn join(server: &Arc<Server>, window: &Arc<Client>) {
    lock(&server.clients).push(window.clone());
}

/// A connection goes the way `serve_within` lets one go.
fn leave(server: &Arc<Server>, window: &Arc<Client>) {
    lock(&server.clients).retain(|other| other.id != window.id);
    server.forget_appearance(window);
}

/// The window sends the palette that programs are told of, with the ground it is drawn on (or with none, as a window of an older build does).
fn gives_palette(server: &Arc<Server>, window: &Arc<Client>, dark: Option<bool>) {
    assert!(server.handle(window, Request::Palette { colors: vec![[10, 20, 30]; 4], dark }), "the connection goes on");
}

/// What the window was told of the ground that the programs chose for, oldest first.
fn told(heard: &mpsc::Receiver<Frame>) -> Vec<bool> {
    std::iter::from_fn(|| heard.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(Reply::ProgramsFor { dark }) => Some(dark),
                _ => None,
            }
        })
        .collect()
}

#[test]
fn a_window_that_says_its_ground_is_told_the_ground_that_the_programs_chose_for_and_one_that_says_none_is_told_nothing() {
    let server = Server::new_test_server();
    let ((one, heard_one), (older, heard_older), (line, heard_line)) = (connection(1, true), connection(2, true), connection(3, false));
    for connection in [&one, &older, &line] {
        join(&server, connection);
    }
    gives_palette(&server, &older, None);
    assert!(told(&heard_older).is_empty(), "a window of an older build says no ground and is told nothing");
    gives_palette(&server, &one, Some(true));
    assert_eq!(told(&heard_one), vec![true], "saying its ground with its palette, the window is told that the programs chose for it");
    assert!(told(&heard_older).is_empty() && told(&heard_line).is_empty(), "a window of an older build and a command line are told nothing of it");
}

#[test]
fn the_ground_is_the_one_of_the_window_that_sent_the_palette_last_and_every_window_is_told_when_it_changes() {
    let server = Server::new_test_server();
    let ((dark, heard_dark), (light, heard_light)) = (connection(1, true), connection(2, true));
    join(&server, &dark);
    gives_palette(&server, &dark, Some(true));
    assert_eq!(told(&heard_dark), vec![true]);

    // A window in the other mode comes and sends its palette: programs that start now choose for its ground, and the dark one is told so.
    join(&server, &light);
    gives_palette(&server, &light, Some(false));
    assert_eq!(told(&heard_light), vec![false], "the window that came is told which ground the programs choose for now, its own");
    assert_eq!(told(&heard_dark), vec![false], "and the window that was there is told that it changed");

    // The person uses the terminal in the dark window, which sends its palette again: it is the one that programs choose for, and the light one is told.
    gives_palette(&server, &dark, Some(true));
    assert_eq!(told(&heard_dark), vec![true], "the window that took the palette over is told its own ground");
    assert_eq!(told(&heard_light), vec![true], "and the other, that it changed");

    // The same palette again changes nothing, and nobody is told again.
    gives_palette(&server, &dark, Some(true));
    assert!(told(&heard_dark).is_empty() && told(&heard_light).is_empty(), "a ground that did not change is not told again");
}

#[test]
fn a_window_that_changes_its_own_ground_is_told_the_new_one_and_the_others_with_it() {
    let server = Server::new_test_server();
    let ((one, heard_one), (other, heard_other)) = (connection(1, true), connection(2, true));
    for window in [&one, &other] {
        join(&server, window);
    }
    gives_palette(&server, &one, Some(true));
    gives_palette(&server, &other, Some(true));
    told(&heard_one);
    told(&heard_other);
    // The person puts the light look on in `one`: its palette goes again with the other ground.
    gives_palette(&server, &one, Some(false));
    assert_eq!(told(&heard_one), vec![false]);
    assert_eq!(told(&heard_other), vec![false], "the window that stayed dark learns that the programs now choose for light");
}

#[test]
fn a_window_that_goes_takes_what_it_said_with_it_and_leaves_the_ground_that_the_programs_chose_for_as_it_was() {
    let server = Server::new_test_server();
    let ((dark, heard_dark), (light, heard_light)) = (connection(1, true), connection(2, true));
    for window in [&dark, &light] {
        join(&server, window);
    }
    gives_palette(&server, &dark, Some(true));
    gives_palette(&server, &light, Some(false));
    told(&heard_dark);
    told(&heard_light);
    leave(&server, &light);
    assert!(!lock(&server.appearances.said).contains_key(&2), "what a window said of itself goes with it");
    assert_eq!(*lock(&server.appearances.chosen), Some(false), "the programs were given its palette, and that stays");
    assert!(told(&heard_dark).is_empty(), "nobody is told that a window left: the ground that the programs chose for is what it was");
}
