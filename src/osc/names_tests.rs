//! The names that a server counts for the starts that a shell says in a pane (`Taps::naming`) and that a window goes on from when it is sent the picture of the pane, which ends with the name that the server had got to
//! (`Taps::seed`, `seed_of`, `OSC 7772`): the same start has the same name in both, whatever their clocks say of when it began and whatever each takes for a run. The shell's words are the ones that `cmdblocks` is told
//! by; no pane, no window and no server runs.

use super::*;
use alacritty_terminal::grid::Dimensions;

struct Size;
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        24
    }
    fn screen_lines(&self) -> usize {
        24
    }
    fn columns(&self) -> usize {
        80
    }
}

struct Quiet;
impl EventListener for Quiet {}

/// A screen and the scanner that hears the shell's words for it.
struct Screen {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Screen {
    fn new(taps: Taps) -> Screen {
        Screen { term: Term::new(emulator(100, Osc52::OnlyCopy), &Size, Quiet), parser: Processor::new(), taps }
    }

    fn hear(&mut self, bytes: &[u8]) {
        advance(&mut self.parser, &mut self.term, &mut self.taps, None, bytes);
    }

    /// A prompt, the command typed at it, the shell saying that it is run, what it printed and that it is done.
    fn run(&mut self, command: &str) {
        self.hear(format!("\x1b]133;A\x07$ \x1b]133;B\x07{command}\r\n\x1b]133;C\x07out\r\n\x1b]133;D;0\x07").as_bytes());
    }

    /// The name that each run on the screen has, the oldest first.
    fn names(&self) -> Vec<Option<u64>> {
        crate::marks::marks(&self.term).iter().map(|mark| mark.serial).collect()
    }

    /// The name of the newest run on the screen.
    fn last_name(&self) -> Option<u64> {
        self.names().last().copied().flatten()
    }
}

#[test]
fn a_server_names_each_run_that_it_hears_and_a_scanner_that_is_not_a_server_names_none() {
    let mut server = Screen::new(Taps::naming());
    let mut plain = Screen::new(Taps::default());
    for screen in [&mut server, &mut plain] {
        screen.run("ls");
        screen.run("ls");
    }
    let named = server.names();
    assert_eq!(named.len(), 2);
    assert!(named.iter().all(Option::is_some), "every run is named: {named:?}");
    assert_ne!(named[0], named[1], "two runs of one command have two names");
    assert_eq!(plain.names(), vec![None, None], "a scanner that was told nothing of names gives none");
}

#[test]
fn a_window_that_began_from_the_name_that_ends_a_picture_names_the_next_run_as_the_server_does() {
    let mut server = Screen::new(Taps::naming());
    server.run("ls");
    let seed = server.taps.seed();
    assert!(seed.starts_with(b"\x1b]7772;") && seed.ends_with(b"\x07"), "the name is said as a command of its own: {seed:?}");
    // The window was sent a picture that ends with it; the runs that come after are heard by both.
    let mut window = Screen::new(Taps::after_picture_seeded(seed_of(&seed)));
    window.run("pwd");
    server.run("pwd");
    let (heard, held) = (window.names(), server.names());
    assert!(heard[0].is_some(), "the window names the run that it heard");
    assert_eq!(heard, vec![held[1]], "the run that both heard has one name, and the one that only the server heard is not in the window's rows");
    // A window that was sent no name (the picture of a server of an earlier build) names nothing, as it did.
    let mut unsent = Screen::new(Taps::after_picture_seeded(None));
    unsent.run("pwd");
    assert_eq!(unsent.names(), vec![None]);
}

#[test]
fn every_start_that_the_shell_says_takes_a_name_also_where_the_window_and_the_server_do_not_both_take_it_for_a_run() {
    let mut server = Screen::new(Taps::naming());
    // The shell says the start of a command, and the picture of the pane is sent here: the server has a command running, the window that was put the picture in has heard no prompt.
    server.hear(b"\x1b]133;A\x07$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07");
    let mut window = Screen::new(Taps::after_picture_seeded(seed_of(&server.taps.seed())));
    // The command says another start (a program that does), and ends. The server has the first still running and does not take the second for a run; the window has none running and does.
    let said = b"\x1b]133;C\x07out\r\n\x1b]133;D;0\x07";
    server.hear(said);
    window.hear(said);
    // The next command: counting only the starts that each took for a run, the two would call it by two names.
    server.run("pwd");
    window.run("pwd");
    assert!(server.last_name().is_some());
    assert_eq!(window.last_name(), server.last_name(), "the run after the start that only one took has one name in both");
}

#[test]
fn the_name_that_ends_a_picture_is_read_from_its_end_and_nowhere_else() {
    assert_eq!(seed_of(b"rows\x1b]7772;42\x07"), Some(42));
    assert_eq!(seed_of(b"\x1b]7772;7\x07"), Some(7), "a picture of nothing but the name");
    assert_eq!(seed_of(format!("rows\x1b]7772;{}\x07", u64::MAX).as_bytes()), Some(u64::MAX));
    let mut big = vec![b'x'; 5 << 20];
    big.extend_from_slice(b"\x1b]7772;9\x07");
    assert_eq!(seed_of(&big), Some(9), "a picture of megabytes is read at its end");
    // Not at the end: what a program printed is not in a picture, and a name that other bytes follow is not the server's.
    assert_eq!(seed_of(b"\x1b]7772;42\x07rows"), None);
    assert_eq!(seed_of(b"\x1b]7772;42\x07\x1b[0m"), None);
    // No picture, none that has a name, and no name that is no number.
    assert_eq!(seed_of(b""), None);
    assert_eq!(seed_of(b"rows"), None);
    assert_eq!(seed_of(b"rows\x1b]7772;\x07"), None);
    assert_eq!(seed_of(b"rows\x1b]7772;-1\x07"), None);
    assert_eq!(seed_of(b"rows\x1b]7772;4x\x07"), None);
    assert_eq!(seed_of(b"rows\x1b]7771;42\x07"), None, "another command of the server's");
    assert_eq!(seed_of(b"rows\x1b]7772;123456789012345678901234\x07"), None, "more digits than a name has");
    assert_eq!(seed_of(b"rows\x1b]7772;99999999999999999999\x07"), None, "twenty digits that are more than a name can be");
}

#[test]
fn the_name_that_a_server_says_first_of_a_pane_is_read_only_where_it_is_the_whole_of_the_frame() {
    assert_eq!(seed_alone(b"\x1b]7772;42\x07"), Some(42));
    assert_eq!(seed_alone(format!("\x1b]7772;{}\x07", u64::MAX).as_bytes()), Some(u64::MAX));
    // A name with other bytes in its frame is no name that the server said by itself: a picture's name is read at its end by `seed_of`, and what a program prints is not read at all.
    assert_eq!(seed_alone(b"rows\x1b]7772;42\x07"), None);
    assert_eq!(seed_alone(b"\x1b]7772;42\x07rows"), None);
    assert_eq!(seed_alone(b"\x1b]7772;42\x07\x1b]7772;43\x07"), None, "two names are no one name");
    // None, and none that is no number or that did not end.
    assert_eq!(seed_alone(b""), None);
    assert_eq!(seed_alone(b"\x1b]7772;\x07"), None);
    assert_eq!(seed_alone(b"\x1b]7772;-1\x07"), None);
    assert_eq!(seed_alone(b"\x1b]7772;+1\x07"), None);
    assert_eq!(seed_alone(b"\x1b]7772;4x\x07"), None);
    assert_eq!(seed_alone(b"\x1b]7772;42"), None, "a name that did not end");
    assert_eq!(seed_alone(b"\x1b]7771;42\x07"), None, "another command of the server's");
    assert_eq!(seed_alone(b"\x1b]7772;123456789012345678901\x07"), None, "more digits than a name has");
    assert_eq!(seed_alone(b"\x1b]7772;99999999999999999999\x07"), None, "twenty digits that are more than a name can be");
}

#[test]
fn a_window_that_began_from_the_name_that_the_server_began_from_names_every_run_as_the_server_does_with_no_picture_sent() {
    // The server's scanner before the shell has said a word, and the name that it says first to the window that asked for the pane.
    let mut server = Screen::new(Taps::naming());
    let first = seed_alone(&server.taps.seed()).expect("a scanner that names its runs says the name that it begins from");
    let mut window = Screen::new(Taps::named_from(first));
    for command in ["ls", "pwd", "ls"] {
        server.run(command);
        window.run(command);
    }
    let (heard, held) = (window.names(), server.names());
    assert_eq!(heard.len(), 3);
    assert!(heard.iter().all(Option::is_some), "every run is named: {heard:?}");
    assert_eq!(heard, held, "the runs that both heard from the first have one name each in both");
    // A window that was told no name names none, and a window that began from another name names no run as the server does.
    let mut unsent = Screen::new(Taps::default());
    unsent.run("ls");
    assert_eq!(unsent.names(), vec![None]);
    let mut other = Screen::new(Taps::named_from(first.wrapping_add(1)));
    other.run("ls");
    assert_ne!(other.names(), vec![held[0]], "another name to begin from is no run of the server's");
}

#[test]
fn what_a_program_prints_is_no_name_for_a_scanner_of_the_window_or_the_server() {
    let word = b"\x1b]7772;42\x07";
    // The scanner reads no name from what is printed: a name comes only with a picture, and only from its end.
    for mut taps in [Taps::naming(), Taps::default(), Taps::after_picture(), Taps::after_picture_seeded(Some(7))] {
        assert!(taps.hear(word).is_empty());
    }
    let mut window = Screen::new(Taps::after_picture_seeded(Some(7)));
    window.hear(word);
    window.run("ls");
    assert_eq!(window.names(), vec![Some(next_name(7))], "the word of a program took no name: the start of the run is the first start after 7");
}

#[test]
fn the_runs_of_two_panes_and_the_runs_of_a_pane_that_a_server_made_again_have_no_name_in_common() {
    let mut names = Vec::new();
    for _ in 0..4 {
        let mut screen = Screen::new(Taps::naming());
        screen.run("ls");
        screen.run("ls");
        names.extend(screen.names());
    }
    let mut distinct = names.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), names.len(), "no name is another's: {names:?}");
}

#[test]
fn the_name_that_follows_a_name_is_never_one_that_came_before_it() {
    let mut seen = std::collections::HashSet::new();
    let mut name = 7;
    for _ in 0..10_000 {
        name = next_name(name);
        assert!(seen.insert(name), "a name came twice");
    }
}
