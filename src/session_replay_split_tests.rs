//! What a window shows of a pane when the server's picture of it is put in again while the window is partway through what the program printed: after the line broke and was mended, or when the
//! window asks for the pane again (`Sink::restore`, `Server::attach`). The picture is a reset and the rows as the terminal holds them, and what the terminal is in the middle of (half a letter,
//! half a sequence, a string that has no end yet) comes right after it as output (`Taps::pending`), so that what the program prints next begins in the middle of what the window did see begin.
//! The far end here is a model of the server's pane (the emulator, its parser and its taps, `snapshot::snapshot` for the picture) or a script that says what a server says; the window is the real
//! `Sink` and, for the wire, the real `Session`. No program runs and no pane has a pseudo-terminal.

use super::hostile_kit::*;
use super::*;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

const COLS: usize = 24;
const ROWS: usize = 6;
const HISTORY: usize = 100;

/// What the program of a pane said of its title, as the server keeps it for the picture.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Option<String>>>);

impl EventListener for Said {
    fn send_event(&self, event: PtyEvent) {
        match event {
            PtyEvent::Title(title) => *lock(&self.0) = Some(title),
            PtyEvent::ResetTitle => *lock(&self.0) = None,
            _ => {}
        }
    }
}

/// A pane as the server holds it: the emulator, the parser that feeds it and the taps that keep what a read ended in the middle of.
struct Holder {
    term: Term<Said>,
    parser: Processor<StdSyncHandler>,
    taps: osc::Taps,
    title: Said,
}

impl Holder {
    fn new() -> Holder {
        let title = Said::default();
        let term = Term::new(osc::emulator(HISTORY, Osc52::OnlyCopy), &GridSize { cols: COLS, rows: ROWS }, title.clone());
        Holder { term, parser: Processor::new(), taps: osc::Taps::default(), title }
    }

    /// What the program printed, as one read of it.
    fn print(&mut self, bytes: &[u8]) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, bytes);
    }

    /// What a window that looks at the pane now is sent (`Server::attach`): the picture, and after it what the terminal is in the middle of.
    fn shown(&mut self) -> (Vec<u8>, Vec<u8>) {
        let title = lock(&self.title.0).clone();
        (crate::snapshot::snapshot(&mut self.term, title.as_deref()), self.taps.pending_for(&self.parser))
    }
}

/// The window's side of a pane: the real sink, its terminal, and what the sink tells the window.
struct Shown {
    sink: Arc<Sink>,
    term: Arc<FairMutex<Term<Proxy>>>,
    heard: UnboundedReceiver<Incoming>,
}

fn shown() -> Shown {
    let (tx, heard) = unbounded();
    let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
    let term = Arc::new(FairMutex::new(Term::new(osc::emulator(HISTORY, Osc52::OnlyCopy), &GridSize { cols: COLS, rows: ROWS }, proxy.clone())));
    Shown { sink: Sink::new(term.clone(), proxy), term, heard }
}

/// A cell as the next bytes can see it: a blank is its background and nothing else (the picture does not keep what a pen left on a blank: `snapshot::tests::same_grid`).
type Seen = (char, Color, Color, u32, Vec<char>, Option<(String, String)>);

fn cells_of<T: EventListener>(term: &Term<T>) -> Vec<Vec<Seen>> {
    let grid = term.grid();
    (grid.topmost_line().0..=grid.bottommost_line().0)
        .map(|line| {
            (0..grid.columns())
                .map(|column| {
                    let cell = &grid[Line(line)][Column(column)];
                    if cell.c == ' ' || cell.c == '\t' {
                        return (' ', Color::Named(NamedColor::Foreground), cell.bg, 0, Vec::new(), None);
                    }
                    let link = cell.hyperlink().map(|link| (link.id().to_string(), link.uri().to_string()));
                    (cell.c, cell.fg, cell.bg, u32::from(cell.flags.bits()), cell.zerowidth().map(<[char]>::to_vec).unwrap_or_default(), link)
                })
                .collect()
        })
        .collect()
}

/// Where the cursor is, how the pen is set and which modes are on.
fn manner_of<T: EventListener>(term: &Term<T>) -> String {
    let grid = term.grid();
    let pen = &grid.cursor.template;
    format!("{:?} {:?} {:?} {:?} {:?}", grid.cursor.point, pen.fg, pen.bg, pen.flags, term.mode())
}

/// The text of every row, from the oldest line of the history to the last row of the screen, for the words of a failure.
fn text_of<T: EventListener>(term: &Term<T>) -> Vec<String> {
    cells_of(term).iter().map(|row| row.iter().map(|cell| cell.0).collect::<String>().trim_end().to_string()).collect()
}

/// What the window made of the title that it was told, the last word of it: a title, none, or no word at all.
fn title_heard(events: &[Incoming]) -> Option<Option<String>> {
    events.iter().fold(None, |was, event| match event {
        Incoming::Pty(PtyEvent::Title(title)) => Some(Some(title.clone())),
        Incoming::Pty(PtyEvent::ResetTitle) => Some(None),
        _ => was,
    })
}

fn events_of(heard: &mut UnboundedReceiver<Incoming>) -> Vec<Incoming> {
    std::iter::from_fn(|| heard.try_recv().ok()).collect()
}

fn notices_of(heard: &mut UnboundedReceiver<Incoming>) -> Vec<String> {
    events_of(heard)
        .into_iter()
        .filter_map(|event| match event {
            Incoming::Notice(notice) => Some(notice.body),
            _ => None,
        })
        .collect()
}

/// What a program prints that is made to be cut anywhere: letters of two, three and four bytes and a mark that goes with a letter, a colour in true colour, a link that ends with `ESC \`, a title that
/// ends with a bell, a line that is cleared and one that has no end.
fn stream() -> Vec<u8> {
    [
        "h\u{e9}llo w\u{f6}rld\r\n",
        "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440}\r\n",
        "\u{65e5}\u{672c}\u{8a9e} e\u{301} \u{1f642}\r\n",
        "\x1b[1;38;2;200;10;30mred bold\x1b[0m plain\r\n",
        "\x1b]8;id=a;https://example.test/x\x1b\\link\x1b]8;;\x1b\\ after\r\n",
        "\x1b]2;a title\x07",
        "\x1b[2K\x1b[1Gno newline",
    ]
    .concat()
    .into_bytes()
}

/// What a program prints that holds back a part of its screen: a synchronized update, whose lines the terminal does not draw until the update ends.
fn updated() -> Vec<u8> {
    "before\r\n\x1b[?2026hheld\r\n\x1b[?2026lafter".as_bytes().to_vec()
}

/// Where `what` begins in the stream.
fn at(stream: &[u8], what: &str) -> usize {
    stream.windows(what.len()).position(|bytes| bytes == what.as_bytes()).unwrap_or_else(|| panic!("{what:?} is not in the stream"))
}

/// A window that heard `heard` bytes of the stream, and is shown the pane the server has made of the first `cut`; then the program prints the rest, as one read or a byte at a time. The window and the
/// server that it should be the same as. `send_pending` is whether what the terminal is in the middle of is sent after the picture, as the server does; the bytes that it is, for a test to look at.
fn replayed(stream: &[u8], heard: usize, cut: usize, by_byte: bool, send_pending: bool) -> (Shown, Holder, Vec<u8>) {
    let window = shown();
    window.sink.feed(&stream[..heard]);
    let mut far = Holder::new();
    far.print(&stream[..cut]);
    let (picture, pending) = far.shown();
    window.sink.restore_for_test(COLS as u16, ROWS as u16, &picture);
    if send_pending && !pending.is_empty() {
        window.sink.feed(&pending);
    }
    let rest = &stream[cut..];
    if by_byte {
        rest.chunks(1).for_each(|byte| window.sink.feed(byte));
    } else {
        window.sink.feed(rest);
    }
    far.print(rest);
    (window, far, pending)
}

fn same(window: &Shown, far: &Holder) -> bool {
    let (window, far) = (window.term.lock(), &far.term);
    cells_of(&*window) == cells_of(far) && manner_of(&*window) == manner_of(far)
}

#[test]
fn a_pane_that_is_shown_again_in_the_middle_of_what_a_program_printed_ends_as_the_server_does_with_the_cut_at_any_byte() {
    let stream = stream();
    let (mut runs, mut held, mut missed_without) = (0, 0, 0);
    for cut in 0..=stream.len() {
        // The window had heard all of it up to the cut, or only the half of that: the line was down while the program went on.
        for heard in [cut, cut / 2] {
            for by_byte in [false, true] {
                let (mut window, far, pending) = replayed(&stream, heard, cut, by_byte, true);
                assert!(
                    same(&window, &far),
                    "cut at {cut} of {} bytes, the window had heard {heard}, the rest by byte {by_byte}, pending {pending:?}:\nwindow {:?}\nserver {:?}",
                    stream.len(),
                    text_of(&*window.term.lock()),
                    text_of(&far.term)
                );
                let events = events_of(&mut window.heard);
                let want = lock(&far.title.0).clone().map(Some);
                assert_eq!(title_heard(&events), want, "cut at {cut}: the title that the window ends with");
                runs += 1;
            }
        }
        // The test can tell: a window that is not sent what the terminal is in the middle of does not end where the server does, at most of the cuts where there is any.
        let (window, far, pending) = replayed(&stream, cut, cut, false, false);
        if !pending.is_empty() {
            held += 1;
            if !same(&window, &far) {
                missed_without += 1;
            }
        } else {
            assert!(same(&window, &far), "cut at {cut}: nothing is pending and the window ends as the server does");
        }
    }
    assert_eq!(runs, 4 * (stream.len() + 1));
    assert!(held >= 60, "{held} cuts of {} leave something pending", stream.len());
    assert!(missed_without >= held / 2, "{missed_without} of the {held} cuts that leave something pending are drawn otherwise when it is not sent");
}

#[test]
fn a_picture_that_comes_while_the_program_is_in_a_synchronized_update_ends_as_the_server_does() {
    // The server's picture is of the screen before the update, and the update is not over: the terminal holds its lines, and they are drawn when it ends.
    let stream = updated();
    let begin = at(&stream, "\x1b[?2026h");
    let end = at(&stream, "\x1b[?2026l");
    for cut in begin + 1..=end {
        let (window, far, pending) = replayed(&stream, cut, cut, false, true);
        assert!(same(&window, &far), "cut at {cut}, pending {pending:?}: window {:?}, server {:?}", text_of(&*window.term.lock()), text_of(&far.term));
    }
    // The control: what a window was sent after the picture before the update was said (`Taps::pending`) leaves it without the lines that the terminal holds, at the cuts where it holds any.
    let mut short = 0;
    for cut in begin + 1..=end {
        let window = shown();
        let mut far = Holder::new();
        far.print(&stream[..cut]);
        let title = lock(&far.title.0).clone();
        let picture = crate::snapshot::snapshot(&mut far.term, title.as_deref());
        let pending = far.taps.pending();
        window.sink.restore_for_test(COLS as u16, ROWS as u16, &picture);
        if !pending.is_empty() {
            window.sink.feed(&pending);
        }
        window.sink.feed(&stream[cut..]);
        far.print(&stream[cut..]);
        short += usize::from(!same(&window, &far));
    }
    assert!(short >= 3, "{short} cuts of the update end with a window that lacks its lines when it is sent only what `pending` says");
}

#[test]
fn a_notice_that_was_half_heard_before_a_picture_is_not_finished_by_the_output_that_follows_the_picture() {
    // The program ended the notice while the line was down, so the picture is of a screen with no notice in it and nothing is pending. What comes next is a line of its own that ends with a bell.
    let mut far = Holder::new();
    far.print(b"$ ");
    let (picture, pending) = far.shown();
    assert!(pending.is_empty());
    let mut window = shown();
    window.sink.feed(b"\x1b]9;Build fini");
    window.sink.restore_for_test(COLS as u16, ROWS as u16, &picture);
    window.sink.feed(b"next line\x07");
    assert_eq!(notices_of(&mut window.heard), Vec::<String>::new(), "the words of a notice from before the picture were joined to the words that came after it");
}

#[test]
fn a_notice_that_a_picture_does_not_cut_is_heard_once_whole_or_in_pieces() {
    // Whole, after the picture.
    let mut window = shown();
    window.sink.feed(b"\x1b]9;half");
    window.sink.restore_for_test(COLS as u16, ROWS as u16, &Holder::new().shown().0);
    window.sink.feed(b"\x1b]9;all done\x07");
    assert_eq!(notices_of(&mut window.heard), ["all done"]);
    // Begun before the picture and not ended when it was made: the server says how far it had come, and the rest follows.
    let mut far = Holder::new();
    far.print(b"\x1b]9;Build fini");
    let (picture, pending) = far.shown();
    assert!(pending.starts_with(b"\x1b]9;"), "{pending:?}");
    let mut window = shown();
    window.sink.feed(b"\x1b]9;Build fini");
    window.sink.restore_for_test(COLS as u16, ROWS as u16, &picture);
    window.sink.feed(&pending);
    window.sink.feed(b"shed\x07");
    assert_eq!(notices_of(&mut window.heard), ["Build finished"], "heard once, and whole");
    // The end of it is the two bytes `ESC \` and the picture came between them.
    let mut far = Holder::new();
    far.print(b"\x1b]9;hi\x1b");
    let (picture, pending) = far.shown();
    let mut window = shown();
    window.sink.feed(b"\x1b]9;hi\x1b");
    window.sink.restore_for_test(COLS as u16, ROWS as u16, &picture);
    window.sink.feed(&pending);
    window.sink.feed(b"\\");
    assert_eq!(notices_of(&mut window.heard), ["hi"]);
}

#[test]
fn every_parser_that_reads_a_pane_s_output_begins_again_at_its_picture() {
    let window = shown();
    window.sink.feed(b"\x1b_Gf=100,a=T;AAAA");
    assert!(lock(&window.sink.apc).buffered_len() > 0, "the picture of a program is half heard");
    window.sink.restore_for_test(COLS as u16, ROWS as u16, &Holder::new().shown().0);
    assert_eq!(lock(&window.sink.apc).buffered_len(), 0, "what was half read of a picture before the screen was put in is no part of what comes after it");
    // A picture of iTerm2 is read by the same parser, from an OSC.
    window.sink.feed(b"\x1b]1337;File=inline=1:AAAA");
    assert!(lock(&window.sink.apc).buffered_len() > 0);
    window.sink.restore_for_test(COLS as u16, ROWS as u16, &Holder::new().shown().0);
    assert_eq!(lock(&window.sink.apc).buffered_len(), 0);
}

/// The moment that both ends of a pane stamp the marks of its commands with: the same for each, so that what they stamp can be compared (`Taps::now`).
const AT: u64 = 5_000;

/// What a shell says as it draws its prompts and runs commands: a prompt of two lines, a command that is typed over two lines (the prompt that asks for the rest of it is not marked), one that ends well and one
/// that fails, and a prompt at the end that waits. `own` is whether the shell is Cursio's own, which says so in each of its marks.
fn prompted(own: bool) -> Vec<u8> {
    let tag = if own { ";cursio" } else { "" };
    let (a, b, c) = (format!("\x1b]133;A{tag}\x07"), format!("\x1b]133;B{tag}\x07"), format!("\x1b]133;C{tag}\x07"));
    let more = format!("\x1b]133;A;k=s{tag}\x07> \x1b]133;B{tag}\x07");
    let (done, failed) = (format!("\x1b]133;D;0{tag}\x07"), format!("\x1b]133;D;1{tag}\x07"));
    [
        format!("{a}~/p\r\n$ {b}echo \"one\r\n"),
        format!("{more}two\"\r\n{c}one\r\ntwo\r\n{done}"),
        format!("{a}~/p\r\n$ {b}false\r\n{c}{failed}"),
        format!("{a}~/p\r\n$ {b}"),
    ]
    .concat()
    .into_bytes()
}

/// A prompt whose lines come while the program holds back its screen in a synchronized update, so that the terminal has not drawn them when the picture is made.
fn prompted_in_an_update() -> Vec<u8> {
    "\x1b]133;A\x07~/p\r\n\x1b[?2026hhold\r\nmore\r\n\x1b[?2026l$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07a\r\n\x1b]133;D;0\x07".as_bytes().to_vec()
}

/// What `Taps::pending_for` says, without the sign that a prompt has begun (`OSC 133 ; A ; up=`) that it begins with where one has.
fn without_sign(pending: Vec<u8>) -> Vec<u8> {
    match pending.iter().position(|&byte| byte == 7) {
        Some(bell) if pending.starts_with(b"\x1b]133;A") && pending[..bell].windows(3).any(|key| key == b"up=") => pending[bell + 1..].to_vec(),
        _ => pending,
    }
}

/// A window that is shown the pane after the program printed `cut` bytes of the stream, and the program prints the rest, as one read or a byte at a time; and the server that it should be the same as, which was
/// printed all of it, and what the window was sent after the picture. `told` is whether that is all that the server sends (`Taps::pending_for`), or without the sign that a prompt has begun, which is what a
/// window was sent before it. Both stamp the marks of the commands by the same moment.
fn marked(stream: &[u8], cut: usize, by_byte: bool, told: bool) -> (Shown, Holder, Vec<u8>) {
    let window = shown();
    let mut far = Holder::new();
    far.taps.now = Some(AT);
    far.print(&stream[..cut]);
    let (picture, pending) = far.shown();
    let pending = if told { pending } else { without_sign(pending) };
    window.sink.restore_for_test(COLS as u16, ROWS as u16, &picture);
    lock(&window.sink.taps).now = Some(AT);
    if !pending.is_empty() {
        window.sink.feed(&pending);
    }
    let rest = &stream[cut..];
    if by_byte {
        rest.chunks(1).for_each(|byte| window.sink.feed(byte));
    } else {
        window.sink.feed(rest);
    }
    far.print(rest);
    (window, far, pending)
}

/// Whether the window ends with the marks that the server has, and the screen. The screen is held for one look at a time: the lock is not given twice.
fn marks_same(window: &Shown, far: &Holder) -> bool {
    let marks = crate::marks::marks(&*window.term.lock());
    marks == crate::marks::marks(&far.term) && same(window, far)
}

/// What the window and the server have, for the words of a failure.
fn report(window: &Shown, far: &Holder) -> String {
    let (text, marks) = {
        let term = window.term.lock();
        (text_of(&*term), crate::marks::marks(&*term))
    };
    format!("window {text:?}\nserver {:?}\nwindow marks {marks:?}\nserver marks {:?}", text_of(&far.term), crate::marks::marks(&far.term))
}

#[test]
fn a_pane_that_is_shown_between_the_beginning_and_the_end_of_a_prompt_is_given_the_mark_that_the_server_makes() {
    for stream in [prompted(false), prompted(true), prompted_in_an_update()] {
        let (mut runs, mut told, mut missed_without) = (0, 0, 0);
        for cut in 0..=stream.len() {
            for by_byte in [false, true] {
                let (window, far, pending) = marked(&stream, cut, by_byte, true);
                assert!(
                    marks_same(&window, &far),
                    "cut at {cut} of {} bytes, the rest by byte {by_byte}, pending {pending:?}:\n{}",
                    stream.len(),
                    report(&window, &far)
                );
                runs += 1;
                if !by_byte {
                    told += usize::from(without_sign(pending.clone()).len() != pending.len());
                }
            }
            // The test can tell: a window that is sent what it was before the sign (`Taps::pending`) has no mark for a prompt of another shell than Cursio's that was open at the picture, and for one of Cursio's own a mark
            // that does not say how many lines the prompt had (`Taps::after_picture`): it ends with the marks of the server at no cut that leaves one.
            let (window, far, _) = marked(&stream, cut, false, false);
            missed_without += usize::from(!marks_same(&window, &far));
        }
        assert_eq!(runs, 2 * (stream.len() + 1));
        assert!(told >= 20, "{told} cuts of {} bytes leave a prompt open and are told of it", stream.len());
        assert!(missed_without >= told / 2, "{missed_without} of the {told} cuts that leave a prompt open end with the marks of the server when it is not said");
    }
}

#[test]
fn a_window_is_told_of_the_prompt_that_has_begun_and_of_none_that_has_ended() {
    let says = |bytes: &[u8]| {
        let mut far = Holder::new();
        far.print(bytes);
        far.taps.pending_for(&far.parser)
    };
    assert_eq!(says(b"\x1b]133;A\x07"), b"\x1b]133;A;up=0\x07".to_vec(), "begun, and no line yet");
    assert_eq!(says(b"\x1b]133;A\x07~/p\r\n"), b"\x1b]133;A;up=1\x07".to_vec(), "one line feed since it began");
    assert_eq!(says(b"\x1b]133;A;cursio\x07~/p\r\n"), b"\x1b]133;A;cursio;up=1\x07".to_vec(), "Cursio's own shell says so, and the window takes the marks of it");
    assert!(says(b"\x1b]133;A\x07$ \x1b]133;B\x07").is_empty(), "ended");
    // MENDED to the new fact: the prompt that asks for the rest of a command is not marked, and is said to be that one, for a window that heard nothing of it takes the end of it for the end of one that is marked (`Taps::after_picture`).
    assert_eq!(says(b"\x1b]133;A;k=s\x07> "), b"\x1b]133;A;k=s\x07".to_vec(), "the prompt that asks for the rest of a command is not marked, and the window is told so");
    let more = b"\x1b]133;A;cursio\x07$ \x1b]133;B;cursio\x07\x1b]133;A;k=c;cursio\x07> ";
    assert_eq!(says(more), b"\x1b]133;A;k=s;cursio\x07".to_vec(), "Cursio's own shell says so, and the window takes the marks of it");
    assert!(says(b"$ ").is_empty(), "none has begun");
    let ours = b"\x1b]133;A;cursio\x07$ \x1b]133;B;cursio\x07ls\r\n\x1b]133;C;cursio\x07\x1b]133;D;0;cursio\x07\x1b]133;A\x07~/p\r\n";
    assert!(says(ours).is_empty(), "the prompt of another shell than the one whose marks are taken is not told");
    // Half of the end is in what comes after: the sign first, and the half after it.
    let half = says(b"\x1b]133;A\x07$ \x1b]133;");
    assert!(half.starts_with(b"\x1b]133;A;up=0\x07") && half.ends_with(b"\x1b]133;"), "{half:?}");
    // Inside an update the lines that the terminal holds are sent again and the window counts them: it is told those that came before.
    let inside = says(b"\x1b]133;A\x07a\r\n\x1b[?2026hb\r\nc\r\n");
    assert!(inside.starts_with(b"\x1b]133;A;up=1\x07\x1b[?2026h"), "{inside:?}");
}

/// The stages of a far end that a test moves on: a stage is waited for before what it is for is said.
type Stage = Arc<AtomicUsize>;

fn stage_reached(stage: &Stage, at_least: usize) -> bool {
    within(Duration::from_secs(10), || stage.load(Ordering::SeqCst) >= at_least)
}

fn say(write: &mut UnixStream, bytes: &[u8]) -> bool {
    std::io::Write::write_all(write, bytes).is_ok()
}

/// A far end that is a server of pane 3, whose line the test cuts: the first connection says what the window had heard when it broke (`heard` bytes of the stream), and the pane 4 beside it says `marker` after
/// it, which tells the test that all of it was taken in; the second connection is the same server, which has printed on to `cut` while the window was away, and answers its ask for pane 3 as `Server::attach`
/// does: the picture, what the terminal is in the middle of, and then what the program prints next, as one read or a byte at a time.
fn broken_line(stream: Vec<u8>, heard: usize, cut: usize, by_byte: bool, stage: Stage) -> Scripted {
    let (picture, pending) = {
        let mut far = Holder::new();
        far.print(&stream[..cut]);
        far.shown()
    };
    scripted(move |number, mut write, mut read| {
        if !say(&mut write, &welcome_bytes(7, vec![info(3), info(4)])) {
            return;
        }
        if number == 0 {
            if !stage_reached(&stage, 1) {
                return;
            }
            say(&mut write, &wire::output(3, &stream[..heard]));
            say(&mut write, &wire::output(4, b"marker"));
            // The line stays until the test cuts it.
            while wire::read_raw(&mut read).is_ok() {}
            return;
        }
        while let Ok(raw) = wire::read_raw(&mut read) {
            if let Ok(wire::Incoming::Request(Request::Attach { pane: 3, .. })) = raw.into_incoming() {
                say(&mut write, &wire::snapshot(3, COLS as u16, ROWS as u16, &picture));
                if !pending.is_empty() {
                    say(&mut write, &wire::output(3, &pending));
                }
                if by_byte {
                    stream[cut..].chunks(1).for_each(|byte| {
                        say(&mut write, &wire::output(3, byte));
                    });
                } else {
                    say(&mut write, &wire::output(3, &stream[cut..]));
                }
            }
        }
    })
}

#[test]
fn a_pane_whose_line_broke_is_put_back_by_the_server_and_ends_as_the_server_does_whatever_it_was_in_the_middle_of() {
    let stream = stream();
    // What the program was in the middle of when the line broke, or when the picture was made: a letter of two, three and four bytes, a colour, the address of a link, the end of a link that is `ESC` and a
    // backslash, a title, and the line that has no end.
    let cuts = [
        at(&stream, "\u{41f}") + 1,
        at(&stream, "\u{65e5}") + 2,
        at(&stream, "\u{1f642}") + 3,
        at(&stream, "\x1b[1;38;2;200") + 6,
        at(&stream, "https://example") + 5,
        at(&stream, "\x1b\\link") + 1,
        at(&stream, "a title") + 3,
        at(&stream, "no newline") + 3,
        stream.len(),
    ];
    for (index, cut) in cuts.into_iter().enumerate() {
        // The window had heard what the picture is of, or two bytes less than it.
        for heard in [cut, cut - 2] {
            let by_byte = index % 2 == 0;
            let stage: Stage = Arc::default();
            let far = broken_line(stream.clone(), heard, cut, by_byte, stage.clone());
            let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
            let mut window = shown();
            session.register(3, window.sink.clone());
            let (marked, _told) = pane_of(&session, 4);
            stage.store(1, Ordering::SeqCst);
            assert!(within(Duration::from_secs(10), || screen_of(&marked).contains("marker")), "cut {cut}: what the window heard before the line broke did not come");
            session.sever();
            let mut want = Holder::new();
            want.print(&stream);
            let ended = within(Duration::from_secs(10), || same(&window, &want));
            assert!(
                ended,
                "cut at {cut} of {} bytes, heard {heard}, the rest by byte {by_byte}:\nwindow {:?}\nserver {:?}",
                stream.len(),
                text_of(&*window.term.lock()),
                text_of(&want.term)
            );
            assert!(within(Duration::from_secs(10), || session.condition() == Condition::Up), "{:?}", session.condition());
            let mut news = Vec::new();
            assert!(
                within(Duration::from_secs(10), || {
                    news.extend(events_of(&mut window.heard));
                    news.iter().any(|event| matches!(event, Incoming::Reconnected))
                }),
                "cut {cut}: the pane was not told that its line was mended"
            );
            let of_the_line: Vec<&str> = news
                .iter()
                .filter_map(|event| match event {
                    Incoming::Reconnecting => Some("reconnecting"),
                    Incoming::Reconnected => Some("reconnected"),
                    Incoming::Lost => Some("lost"),
                    _ => None,
                })
                .collect();
            assert_eq!(of_the_line, ["reconnecting", "reconnected"], "cut at {cut}");
            assert_eq!(far.connects.load(Ordering::SeqCst), 2, "cut at {cut}: the line was mended once");
        }
    }
}

/// A far end that is one server and then another that came up in its place: the first has pane 3 and says `OLD` of it, the second says words of a pane 3 that is not the window's (a pane that is
/// not there, as it is for a window that has not asked), then waits for the test, and says `NEW` of the pane 3 that the window has registered by then.
fn another_server(stage: Stage) -> Scripted {
    scripted(move |number, mut write, mut read| {
        let (server, panes) = if number == 0 { (7, vec![info(3)]) } else { (8, Vec::new()) };
        if !say(&mut write, &welcome_bytes(server, panes)) {
            return;
        }
        if number == 0 {
            if !stage_reached(&stage, 1) {
                return;
            }
            say(&mut write, &wire::snapshot(3, 80, 24, b"\x1bc\x1b]2;old title\x1b\\OLD\r\n"));
            say(&mut write, &wire::output(3, b"old output\r\n"));
            while wire::read_raw(&mut read).is_ok() {}
            return;
        }
        // Said as soon as the new server is welcomed, to a window that has no pane 3 of this server: the words of the pane that went with the old one.
        say(&mut write, &wire::output(3, b"STALE output\r\n\x1b]2;stale title\x07"));
        say(&mut write, &wire::snapshot(3, 80, 24, b"\x1bcSTALE picture\r\n\x1b]2;stale picture title\x1b\\"));
        say(&mut write, &wire::control(&Reply::Exited { pane: 3, code: 9 }));
        if !stage_reached(&stage, 2) {
            return;
        }
        say(&mut write, &wire::output(9, b"marker"));
        if !stage_reached(&stage, 3) {
            return;
        }
        say(&mut write, &wire::snapshot(3, 80, 24, b"\x1bcNEW\r\n\x1b]2;new title\x1b\\"));
        say(&mut write, &wire::output(3, b"new output\r\n"));
        while wire::read_raw(&mut read).is_ok() {}
    })
}

#[test]
fn what_a_server_that_came_up_in_the_place_of_the_old_one_says_of_a_number_that_went_with_it_is_shown_nowhere() {
    let stage: Stage = Arc::default();
    let far = another_server(stage.clone());
    let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
    let (old, mut old_heard) = pane_of(&session, 3);
    stage.store(1, Ordering::SeqCst);
    assert!(within(Duration::from_secs(10), || screen_of(&old).contains("old output")), "the old server's pane did not come");
    let _ = events_of(&mut old_heard);
    session.sever();
    assert!(within(Duration::from_secs(10), || far.connects.load(Ordering::SeqCst) == 2 && session.server_id() == 8), "{:?}", session.condition());
    assert!(within(Duration::from_secs(10), || session.condition() == Condition::Up), "{:?}", session.condition());
    // The marker is behind the words of the pane that went, on the same line: when it is shown they have all been taken in.
    let (marked, _told) = pane_of(&session, 9);
    stage.store(2, Ordering::SeqCst);
    assert!(within(Duration::from_secs(10), || screen_of(&marked).contains("marker")), "the new server's words did not come");
    let old_screen = screen_of(&old);
    assert!(old_screen.contains("OLD") && !old_screen.contains("STALE"), "what the new server said of the number changed the pane that went with the old one: {old_screen:?}");
    let of_the_old: Vec<String> = events_of(&mut old_heard)
        .iter()
        .filter_map(|event| match event {
            Incoming::Reconnecting => Some("reconnecting".to_string()),
            Incoming::Lost => Some("lost".to_string()),
            Incoming::Reconnected => Some("reconnected".to_string()),
            Incoming::Exited(code) => Some(format!("exited {code}")),
            Incoming::Pty(PtyEvent::Title(title)) => Some(format!("title {title}")),
            _ => None,
        })
        .collect();
    assert_eq!(of_the_old, ["reconnecting", "lost"], "the pane that went with the old server is told that it is lost, and nothing the new server says of the number");
    // A pane of the new server takes the number: it shows what it is given, and nothing of what was said before it was there or of the pane that went.
    let (new, mut new_heard) = pane_of(&session, 3);
    stage.store(3, Ordering::SeqCst);
    assert!(within(Duration::from_secs(10), || screen_of(&new).contains("new output")), "the pane of the new server did not come");
    let new_screen = screen_of(&new);
    assert!(new_screen.contains("NEW") && !new_screen.contains("STALE") && !new_screen.contains("OLD") && !new_screen.contains("old output"), "{new_screen:?}");
    let titles: Vec<String> = events_of(&mut new_heard)
        .iter()
        .filter_map(|event| match event {
            Incoming::Pty(PtyEvent::Title(title)) => Some(title.clone()),
            Incoming::Exited(_) => Some("exited".to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(titles, ["new title"], "the new pane is given its own title and no word of the pane that went");
    let old_screen = screen_of(&old);
    assert!(old_screen.contains("OLD") && !old_screen.contains("NEW"), "the pane that went with the old server is not given the screen of the new one: {old_screen:?}");
}
