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

/// The window sends a palette with a background (the colours that a window sends are a whole table, whose background is at `wire::PALETTE_BACKGROUND`), and says no ground, as a window of an older build does.
fn gives_palette_of_background(server: &Arc<Server>, window: &Arc<Client>, background: [u8; 3], dark: Option<bool>) {
    let mut colors = vec![[128, 128, 128]; wire::PALETTE_BACKGROUND + 1];
    colors[wire::PALETTE_BACKGROUND] = background;
    assert!(server.handle(window, Request::Palette { colors, dark }), "the connection goes on");
}

#[test]
fn the_ground_of_the_programs_is_the_ground_the_window_said_and_for_a_window_that_said_none_the_background_of_its_palette() {
    let server = Server::new_test_server();
    let (window, _heard) = connection(1, true);
    join(&server, &window);
    assert_eq!(server.ground(), None, "before any palette nothing is known");
    gives_palette_of_background(&server, &window, [250, 250, 245], None);
    assert_eq!(server.ground(), Some(false), "a light background, said by the colours alone");
    gives_palette_of_background(&server, &window, [18, 18, 24], None);
    assert_eq!(server.ground(), Some(true), "a dark one");
    gives_palette_of_background(&server, &window, [250, 250, 245], Some(true));
    assert_eq!(server.ground(), Some(true), "what the window says of itself is the word, whatever its background");
    assert_eq!((appearance::colorfgbg(true), appearance::colorfgbg(false)), ("15;0", "0;15"), "white on black and black on white, as rxvt says them");
}

#[test]
fn a_pane_whose_program_asked_for_it_is_told_when_the_colours_turn_and_one_that_did_not_is_not() {
    let server = Server::new_test_server();
    let (window, _heard) = connection(1, true);
    join(&server, &window);
    let asks = server.add_test_shell(7);
    let silent = server.add_test_shell(8);
    gives_palette(&server, &window, Some(true));
    // pi's start sets the mode, and nothing is said while it is set: the colours are asked for, or waited for.
    server.print_test_pane(7, "\x1b[?25l\x1b[?2031h");
    assert!(asks.try_recv().is_err() && silent.try_recv().is_err());
    gives_palette(&server, &window, Some(false));
    assert_eq!(asks.try_recv().expect("the pane that asked is told that the colours are light now"), b"\x1b[?997;2n");
    assert!(silent.try_recv().is_err(), "a pane that did not ask is told nothing");
    gives_palette(&server, &window, Some(false));
    assert!(asks.try_recv().is_err(), "colours that did not change are not told again");
    gives_palette(&server, &window, Some(true));
    assert_eq!(asks.try_recv().expect("and dark again"), b"\x1b[?997;1n");
    // The program says that it wants no more of it.
    server.print_test_pane(7, "\x1b[?2031l");
    gives_palette(&server, &window, Some(false));
    assert!(asks.try_recv().is_err(), "a program that reset the mode is not told");
}

#[test]
fn a_program_that_asks_for_the_colours_is_answered_with_the_ground_the_programs_were_given() {
    let server = Server::new_test_server();
    let (window, _heard) = connection(1, true);
    join(&server, &window);
    let input = server.add_test_shell(7);
    let pane = server.pane(7).expect("the pane");
    let ask = |server: &Arc<Server>| {
        server.print_test_pane(7, "\x1b[?996n");
        answer(server, &pane, &mut lock(&pane.inner));
    };
    // Nothing is known: the question is left, as a terminal with no answer leaves it.
    ask(&server);
    assert!(input.try_recv().is_err(), "no palette, no answer");
    // A read of the pane gives its scanner the ground (`read_pane`); here the pane is given it as the server gives it to a read.
    gives_palette(&server, &window, Some(false));
    lock(&pane.inner).taps.ground = server.ground();
    ask(&server);
    assert_eq!(input.try_recv().expect("the answer"), b"\x1b[?997;2n");
}

#[test]
fn a_program_that_asks_whether_the_colour_mode_is_there_is_told_it_is_set_or_reset_before_any_window_has_spoken() {
    let server = Server::new_test_server();
    let input = server.add_test_shell(7);
    let pane = server.pane(7).expect("the pane");
    let ask = |server: &Arc<Server>, text: &str| {
        server.print_test_pane(7, text);
        answer(server, &pane, &mut lock(&pane.inner));
    };
    // No window has sent a palette: no colours are known and nothing is made up for the program, but the mode is there, and the emulator's own `not recognised` is not sent beside the answer.
    ask(&server, "\x1b[?2031$p");
    assert_eq!(input.try_recv().expect("the answer"), b"\x1b[?2031;2$y");
    assert!(input.try_recv().is_err(), "one answer to one question");
    ask(&server, "\x1b[?2031h\x1b[?2031$p");
    assert_eq!(input.try_recv().expect("set by the program"), b"\x1b[?2031;1$y");
    ask(&server, "\x1b[?2031l\x1b[?2031$p");
    assert_eq!(input.try_recv().expect("and reset again"), b"\x1b[?2031;2$y");
    assert!(input.try_recv().is_err());
}

#[test]
fn a_pane_is_told_when_the_background_of_a_palette_that_says_no_ground_turns() {
    let server = Server::new_test_server();
    let (window, _heard) = connection(1, true);
    join(&server, &window);
    let asks = server.add_test_shell(7);
    server.print_test_pane(7, "\x1b[?2031h");
    gives_palette_of_background(&server, &window, [18, 18, 24], None);
    assert_eq!(asks.try_recv().expect("the first ground that is known"), b"\x1b[?997;1n");
    gives_palette_of_background(&server, &window, [18, 18, 24], None);
    assert!(asks.try_recv().is_err(), "the same background is not told again");
    gives_palette_of_background(&server, &window, [250, 250, 245], None);
    assert_eq!(asks.try_recv().expect("and the light one"), b"\x1b[?997;2n");
}
