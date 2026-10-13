use super::*;

/// Streams recorded from a real private tmux 3.7c (`.par/runs/tmuxctl/tool/record_tmux.py`): each scenario in both
/// forms, `-CC` under a pty and `-C` over pipes.
const FIXTURES: [(&str, &[u8]); 14] = [
    ("attach.c", include_bytes!("../../tests/fixtures/tmuxcc/attach.c.raw")),
    ("attach.cc", include_bytes!("../../tests/fixtures/tmuxcc/attach.cc.raw")),
    ("windows.c", include_bytes!("../../tests/fixtures/tmuxcc/windows.c.raw")),
    ("windows.cc", include_bytes!("../../tests/fixtures/tmuxcc/windows.cc.raw")),
    ("output.c", include_bytes!("../../tests/fixtures/tmuxcc/output.c.raw")),
    ("output.cc", include_bytes!("../../tests/fixtures/tmuxcc/output.cc.raw")),
    ("capture.c", include_bytes!("../../tests/fixtures/tmuxcc/capture.c.raw")),
    ("capture.cc", include_bytes!("../../tests/fixtures/tmuxcc/capture.cc.raw")),
    ("detach.c", include_bytes!("../../tests/fixtures/tmuxcc/detach.c.raw")),
    ("detach.cc", include_bytes!("../../tests/fixtures/tmuxcc/detach.cc.raw")),
    ("exit.c", include_bytes!("../../tests/fixtures/tmuxcc/exit.c.raw")),
    ("exit.cc", include_bytes!("../../tests/fixtures/tmuxcc/exit.cc.raw")),
    ("flow.c", include_bytes!("../../tests/fixtures/tmuxcc/flow.c.raw")),
    ("flow.cc", include_bytes!("../../tests/fixtures/tmuxcc/flow.cc.raw")),
];

fn fixture(name: &str) -> &'static [u8] {
    FIXTURES.iter().find(|(known, _)| *known == name).unwrap_or_else(|| panic!("no fixture {name}")).1
}

fn events_of(raw: &[u8]) -> Vec<Event> {
    Parser::new().feed(raw)
}

/// What a reply says, with the times that differ between recordings taken out.
fn plain(events: Vec<Event>) -> Vec<Event> {
    events
        .into_iter()
        .map(|event| match event {
            Event::Reply(reply) => Event::Reply(Reply { time: 0, number: 0, ..reply }),
            other => other,
        })
        .collect()
}

fn replies(events: &[Event]) -> Vec<&Reply> {
    events.iter().filter_map(|event| if let Event::Reply(reply) = event { Some(reply) } else { None }).collect()
}

fn heard_of(events: &[Event], wanted: u32) -> Vec<u8> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Output { pane, data } if *pane == wanted => Some(data.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

fn has(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// A small generator that needs no crate: the same numbers every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

// ---- the stream -------------------------------------------------------------------------------------------------

#[test]
fn what_tmux_escapes_comes_back_as_the_bytes_it_was() {
    assert_eq!(unescape(b"a\\015\\012b"), b"a\r\nb");
    assert_eq!(unescape(b"back\\134slash"), b"back\\slash");
    assert_eq!(unescape(b"\\033[31mred"), b"\x1b[31mred");
    // Bytes above 0x7f are not escaped by tmux: they pass as they are.
    assert_eq!(unescape("世 😀".as_bytes()), "世 😀".as_bytes());
    // What tmux never writes is kept and not guessed at.
    assert_eq!(unescape(b"a\\"), b"a\\");
    assert_eq!(unescape(b"\\9"), b"\\9");
    assert_eq!(unescape(b"\\12"), b"\\12");
    assert_eq!(unescape(b"\\477"), b"\\477");
    // Every byte there is survives being escaped and read.
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(unescape(&escape(&all)), all);
    assert!(!escape(&all).iter().any(|byte| *byte < b' '), "no control byte is left to end a line");
}

#[test]
fn the_attach_of_a_session_is_read_as_replies_and_notifications() {
    for name in ["attach.c", "attach.cc"] {
        let events = events_of(fixture(name));
        assert!(!events.iter().any(|event| matches!(event, Event::Junk { .. } | Event::Unknown { .. })), "{name}: {events:?}");
        // The first reply is the one to the attach itself: flags 0, nothing in it.
        let Event::Reply(first) = &events[0] else { panic!("{name}: {:?}", events[0]) };
        assert_eq!((first.flags, first.ok, first.lines.len()), (0, true, 0), "{name}");
        assert!(events.contains(&Event::SessionChanged { session: 0, name: "main".into() }), "{name}");
        assert!(events.contains(&Event::WindowRenamed { window: 0, name: "bash".into() }), "{name}");
        if name == "attach.c" {
            assert_eq!(events.last(), Some(&Event::Exit { reason: None }), "{name}");
        }
        let all = replies(&events);
        let ours: Vec<&&Reply> = all.iter().filter(|reply| reply.flags == 1).collect();
        assert_eq!(ours[0].text(), vec!["$0\tmain\t1".to_string()], "{name}");
        assert_eq!(ours[1].text(), vec!["@0\t0\t1\tb25d,80x24,0,0,0\tbash".to_string()], "{name}");
        assert_eq!(ours[2].text(), vec!["%0\t@0\t1\t80x24\t8,0".to_string()], "{name}");
        assert!(ours[3].lines.is_empty(), "{name}: the answer to refresh-client is empty");
        let changed = events.iter().find_map(|event| match event {
            Event::LayoutChange { window, layout, visible, flags } => Some((window, layout, visible, flags)),
            _ => None,
        });
        let (window, layout, visible, flags) = changed.expect("the layout changed with the client's size");
        assert_eq!((*window, layout.as_str(), visible.as_deref(), flags.as_str()), (0, "a87d,100x30,0,0,0", Some("a87d,100x30,0,0,0"), "*"));
    }
}

#[test]
fn both_forms_of_the_control_mode_say_the_same_things() {
    for name in ["attach", "windows", "output", "capture", "detach", "exit", "flow"] {
        let (c, cc) = (plain(events_of(fixture(&format!("{name}.c")))), plain(events_of(fixture(&format!("{name}.cc")))));
        for (form, events) in [("-C", &c), ("-CC", &cc)] {
            assert!(!events.iter().any(|event| matches!(event, Event::Junk { .. } | Event::Overlong { .. })), "{name} {form}: {events:?}");
            assert!(matches!(events.first(), Some(Event::Reply(_))), "{name} {form}");
        }
        // The replies and the notifications that are not about timing are the same in both.
        let kinds = |events: &[Event]| -> Vec<String> {
            events
                .iter()
                .filter(|event| matches!(event, Event::WindowAdd { .. } | Event::WindowClose { .. } | Event::WindowRenamed { .. } | Event::SessionChanged { .. } | Event::SessionRenamed { .. }))
                .map(|event| format!("{event:?}"))
                .collect()
        };
        assert_eq!(kinds(&c), kinds(&cc), "{name}");
    }
}

#[test]
fn what_a_pane_printed_is_unescaped_with_its_colours_and_wide_characters() {
    for name in ["output.c", "output.cc"] {
        let events = events_of(fixture(name));
        let heard = heard_of(&events, 0);
        assert!(has(&heard, b"\x1b[31mred\x1b[0m "), "{name}: the colour");
        assert!(has(&heard, "世 😀 back\\slash\ttab\x07".as_bytes()), "{name}: the wide character, the emoji, the backslash, the tab and the bell");
        assert!(has(&heard, b"\x1b]0;a title\x07\x1b]52;c;aGk=\x07"), "{name}: a title and a write to the clipboard come through whole");
    }
}

#[test]
fn what_a_flow_controlled_client_gets_is_read_as_output_too() {
    for name in ["flow.c", "flow.cc"] {
        let events = events_of(fixture(name));
        let heard = heard_of(&events, 0);
        assert!(has(&heard, b"299\r\n300\r\n"), "{name}");
        assert!(has(&heard, b"seq 1 300"), "{name}: the data after the colon begins with its own first space");
    }
    let one = events_of(b"%extended-output %4 17 : \\033[mx : y\n");
    assert_eq!(one, vec![Event::Output { pane: 4, data: b"\x1b[mx : y".to_vec() }]);
}

#[test]
fn what_the_commands_asked_for_comes_back_in_replies_with_their_lines() {
    for name in ["capture.c", "capture.cc"] {
        let events = events_of(fixture(name));
        let all = replies(&events);
        let screen = all
            .iter()
            .find(|reply| reply.lines.len() == 24 && has(&reply.lines[1], b"\x1b[1m\x1b[31mline 1\x1b[0m"))
            .unwrap_or_else(|| panic!("{name}: the screen of the pane, 24 rows with its colours"));
        assert!(screen.ok);
        let state = all.iter().find(|reply| reply.text() == vec!["8 4 0 80 24 0".to_string()]);
        assert!(state.is_some(), "{name}: the cursor and the size");
        let flags = all.iter().find(|reply| reply.text() == vec!["1|0|0|0|0|1".to_string()]);
        assert!(flags.is_some(), "{name}: the modes of the pane");
    }
}

#[test]
fn a_command_that_tmux_refuses_is_an_error_reply_with_what_it_said() {
    let events = events_of(fixture("windows.c"));
    let all = replies(&events);
    let last = all.last().expect("replies");
    assert!(!last.ok);
    assert_eq!(last.text(), vec!["parse error: unknown command: this-is-not-a-command".to_string()]);
}

#[test]
fn a_session_that_ends_says_exit_and_a_detach_does_too() {
    for name in ["detach.c", "detach.cc", "exit.c", "exit.cc"] {
        let events = events_of(fixture(name));
        assert_eq!(events.last(), Some(&Event::Exit { reason: None }), "{name}");
    }
    assert!(events_of(fixture("exit.c")).contains(&Event::SessionsChanged));
    assert_eq!(events_of(b"%exit server exited unexpectedly\n"), vec![Event::Exit { reason: Some("server exited unexpectedly".into()) }]);
}

#[test]
fn the_windows_of_a_session_are_followed_through_what_was_done_to_them() {
    let mut model = Model::default();
    let mut most_panes = 0;
    let mut zoomed_seen = false;
    for event in events_of(fixture("windows.c")) {
        model.apply(&event);
        if let Some(window) = model.windows.iter().find(|window| window.id == 1) {
            most_panes = most_panes.max(window.layout.as_ref().map_or(0, |layout| layout.panes().len()));
            zoomed_seen |= window.zoomed;
        }
    }
    assert_eq!(most_panes, 3, "the second window was split twice");
    assert!(!zoomed_seen);
    // At the end the second window is gone, the first has what it had, and the session has its new name.
    assert_eq!(model.session, Some((0, "renamed".into())));
    assert_eq!(model.windows.len(), 1);
    assert_eq!(model.windows[0].id, 0);
    assert_eq!(model.active, Some(0));
    assert_eq!(model.windows[0].layout, Some(Cell::Pane { id: 0, cols: 100, rows: 30, x: 0, y: 0 }));
}

#[test]
fn the_name_of_a_window_with_spaces_in_it_is_whole() {
    let events = events_of(b"%window-renamed @1 with space\n%window-renamed @2 \n%session-changed $3 my session\n");
    assert_eq!(events[0], Event::WindowRenamed { window: 1, name: "with space".into() });
    assert_eq!(events[1], Event::WindowRenamed { window: 2, name: String::new() });
    assert_eq!(events[2], Event::SessionChanged { session: 3, name: "my session".into() });
}

#[test]
fn a_word_that_is_not_known_is_let_go_of_and_said_once() {
    let mut parser = Parser::new();
    let first = parser.feed(b"%from-the-future @1 x\n");
    let second = parser.feed(b"%from-the-future @2 y\n%output %1 hi\n");
    assert_eq!(first, vec![Event::Unknown { word: "%from-the-future".into(), first: true }]);
    assert_eq!(second[0], Event::Unknown { word: "%from-the-future".into(), first: false });
    assert_eq!(second[1], Event::Output { pane: 1, data: b"hi".to_vec() });
}

#[test]
fn a_notification_with_something_wrong_in_it_is_junk_and_the_stream_goes_on() {
    let events = events_of(b"%window-add 5\n%output %x hi\n%layout-change @1\nplain words\n%window-add @7\n");
    assert!(matches!(events[0], Event::Junk { .. }), "{:?}", events[0]);
    assert!(matches!(events[1], Event::Junk { .. }));
    assert!(matches!(events[2], Event::Junk { .. }));
    assert!(matches!(events[3], Event::Junk { .. }));
    assert_eq!(events[4], Event::WindowAdd { window: 7 });
}

#[test]
fn a_line_a_program_printed_cannot_end_a_reply_it_is_in() {
    // A pane's text is a reply's lines, and a program wrote them: a `%end` that is not the one of this reply is text.
    let stream = b"%begin 100 7 1\n%end 100 8 1\n%end 99 7 1\n%exit spoof\n%end 100 7 1\n%exit\n";
    let events = events_of(stream);
    assert_eq!(events.len(), 2, "{events:?}");
    let Event::Reply(reply) = &events[0] else { panic!("{:?}", events[0]) };
    assert!(reply.ok);
    assert_eq!(reply.text(), vec!["%end 100 8 1".to_string(), "%end 99 7 1".to_string(), "%exit spoof".to_string()]);
    assert_eq!(events[1], Event::Exit { reason: None });
}

#[test]
fn the_pieces_a_stream_comes_in_do_not_change_what_is_heard() {
    for (name, raw) in FIXTURES {
        let whole = events_of(raw);
        for size in [1, 2, 3, 7, 64, 1000] {
            let mut parser = Parser::new();
            let mut pieces = Vec::new();
            for piece in raw.chunks(size) {
                pieces.extend(parser.feed(piece));
            }
            assert_eq!(pieces, whole, "{name} in pieces of {size}");
        }
    }
}

#[test]
fn a_stream_cut_anywhere_or_changed_does_not_panic_nor_grow_without_bound() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for (name, raw) in FIXTURES {
        // Cut at every place.
        for at in 0..raw.len().min(600) {
            let mut parser = Parser::new();
            parser.feed(&raw[..at]);
            assert!(parser.buffered() <= raw.len(), "{name} at {at}");
        }
        // Changed: bytes flipped, junk put in, ranges taken out and doubled.
        for _ in 0..120 {
            let mut bytes = raw.to_vec();
            for _ in 0..1 + dice.below(6) {
                let at = dice.below(bytes.len());
                match dice.below(5) {
                    0 => bytes[at] = dice.next() as u8,
                    1 => bytes.insert(at, dice.next() as u8),
                    2 => {
                        let end = (at + dice.below(40)).min(bytes.len());
                        bytes.drain(at..end);
                    }
                    3 => {
                        let end = (at + dice.below(40)).min(bytes.len());
                        let copy = bytes[at..end].to_vec();
                        bytes.splice(at..at, copy);
                    }
                    _ => bytes.insert(at, b'\n'),
                }
                if bytes.is_empty() {
                    bytes.push(b'%');
                }
            }
            let mut parser = Parser::new();
            let events = parser.feed(&bytes);
            let mut model = Model::default();
            for event in &events {
                model.apply(event);
            }
            assert!(parser.buffered() <= bytes.len(), "{name}");
        }
    }
    // Nothing at all that is a stream.
    for _ in 0..200 {
        let junk: Vec<u8> = (0..dice.below(3000)).map(|_| dice.next() as u8).collect();
        Parser::new().feed(&junk);
    }
}

#[test]
fn a_line_of_ten_million_bytes_is_let_go_of_and_the_stream_goes_on() {
    let mut parser = Parser::new();
    let mut seen = Vec::new();
    seen.extend(parser.feed(b"%output %0 hello\n"));
    // 10 MB with no newline, in the pieces a pipe gives.
    let piece = vec![b'a'; 64 * 1024];
    for _ in 0..160 {
        seen.extend(parser.feed(&piece));
        assert!(parser.buffered() <= MAX_LINE, "{} bytes are held", parser.buffered());
    }
    seen.extend(parser.feed(b"\n%output %0 world\n"));
    assert_eq!(seen.len(), 3, "{:?}", seen.iter().map(|event| format!("{event:?}").chars().take(60).collect::<String>()).collect::<Vec<_>>());
    assert_eq!(seen[0], Event::Output { pane: 0, data: b"hello".to_vec() });
    assert!(matches!(seen[1], Event::Overlong { bytes } if bytes >= 10_000_000), "{:?}", seen[1]);
    assert_eq!(seen[2], Event::Output { pane: 0, data: b"world".to_vec() });
    // The same in one piece, and in a reply: the reply is told to be cut, not lost.
    let mut parser = Parser::new();
    let mut big = b"%begin 1 2 1\nkept\n".to_vec();
    big.extend(vec![b'x'; 10 << 20]);
    big.extend(b"\nalso kept\n%end 1 2 1\n");
    let events = parser.feed(&big);
    let Event::Reply(reply) = &events[0] else { panic!("{:?}", events.len()) };
    assert!(reply.cut);
    assert_eq!(reply.text(), vec!["kept".to_string(), "also kept".to_string()]);
}

#[test]
fn a_reply_longer_than_the_most_there_is_room_for_is_cut() {
    let mut parser = Parser::new();
    let mut events = parser.feed(b"%begin 5 6 1\n");
    let line = vec![b'y'; 1 << 20];
    for _ in 0..70 {
        events.extend(parser.feed(&line));
        events.extend(parser.feed(b"\n"));
        assert!(parser.buffered() <= MAX_REPLY + MAX_LINE);
    }
    events.extend(parser.feed(b"%end 5 6 1\n"));
    let Event::Reply(reply) = &events[0] else { panic!("no reply") };
    assert!(reply.cut);
    assert!(reply.lines.len() < 70);
}

// ---- layouts -----------------------------------------------------------------------------------------------------

#[test]
fn the_checksum_is_the_one_tmux_wrote() {
    assert_eq!(checksum("80x24,0,0,0"), 0xb25d);
    assert_eq!(checksum("100x30,0,0,0"), 0xa87d);
    assert_eq!(checksum("100x30,0,0{50x30,0,0,1,49x30,51,0,2}"), 0xeb8f);
}

#[test]
fn every_layout_tmux_wrote_is_read_and_written_back_the_same() {
    let mut seen = 0;
    for (name, raw) in FIXTURES {
        for event in events_of(raw) {
            if let Event::LayoutChange { layout, visible, .. } = event {
                for text in std::iter::once(layout).chain(visible) {
                    let cell = parse_layout(&text).unwrap_or_else(|error| panic!("{name}: {text}: {error:?}"));
                    assert_eq!(format_layout(&cell), text, "{name}");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen >= 10, "{seen} layouts");
    for reply in replies(&events_of(fixture("attach.c"))) {
        for line in reply.text() {
            if let Some(layout) = line.split('\t').find(|field| field.contains("x") && field.contains(',')) {
                let cell = parse_layout(layout).expect("a layout of list-windows");
                assert_eq!(format_layout(&cell), layout);
            }
        }
    }
}

#[test]
fn a_layout_is_a_tree_of_panes_with_their_sizes_and_places() {
    let cell = parse_layout("2a37,100x30,0,0{69x30,0,0,1,30x30,70,0[30x15,70,0,2,30x14,70,16,3]}").unwrap();
    let Cell::Split { side_by_side, cols, rows, cells, .. } = &cell else { panic!("{cell:?}") };
    assert_eq!((*side_by_side, *cols, *rows, cells.len()), (true, 100, 30, 2));
    assert_eq!(cell.panes(), vec![(1, 69, 30), (2, 30, 15), (3, 30, 14)]);
    let Cell::Split { side_by_side, cells, .. } = &cells[1] else { panic!() };
    assert!(!side_by_side, "the right half is split top over bottom");
    assert_eq!(cells[1], Cell::Pane { id: 3, cols: 30, rows: 14, x: 70, y: 16 });
    // A pane a long-lived tmux numbered above 65535.
    let big = parse_cells("80x24,0,0,123456").unwrap();
    assert_eq!(big.panes(), vec![(123_456, 80, 24)]);
}

#[test]
fn a_layout_with_the_wrong_checksum_or_the_wrong_shape_is_refused() {
    assert!(parse_layout("ffff,80x24,0,0,0").is_err(), "the checksum");
    assert!(parse_layout("b25d,80x24,0,0,1").is_err(), "the pane changed and the checksum did not");
    assert!(parse_layout("80x24,0,0,0").is_err(), "no checksum");
    for body in ["", "80x24", "80x24,0,0", "80x24,0,0{", "80x24,0,0{1x1,0,0,1", "80x24,0,0{1x1,0,0,1)", "80x24,0,0,0,", "ax1,0,0,0", "99999x1,0,0,0", "1x1,0,0,0 "] {
        assert!(parse_cells(body).is_err(), "{body:?}");
        let with_sum = format!("{:04x},{body}", checksum(body));
        assert!(parse_layout(&with_sum).is_err(), "{with_sum:?}");
    }
    // Nested past anything tmux makes, and with more panes than a person can use: refused, not followed.
    let deep = format!("1x1,0,0{}1x1,0,0,1{}", "{1x1,0,0".repeat(100), "}".repeat(100));
    assert!(parse_cells(&deep).is_err());
    let wide = format!("1x1,0,0{{{}}}", vec!["1x1,0,0,1"; 600].join(","));
    assert!(parse_cells(&wide).is_err());
}

#[test]
fn a_layout_that_is_made_can_be_given_to_tmux() {
    let cell = Cell::Split {
        side_by_side: false,
        cols: 100,
        rows: 31,
        x: 0,
        y: 0,
        cells: vec![
            Cell::Pane { id: 4, cols: 100, rows: 15, x: 0, y: 0 },
            Cell::Pane { id: 5, cols: 100, rows: 15, x: 0, y: 16 },
        ],
    };
    let text = format_layout(&cell);
    assert!(text.contains(",100x31,0,0[100x15,0,0,4,100x15,0,16,5]"), "{text}");
    assert_eq!(parse_layout(&text).unwrap(), cell);
}

#[test]
fn layouts_that_are_made_up_read_back_as_they_were_made() {
    let mut dice = Dice(7);
    fn make(dice: &mut Dice, depth: usize, next: &mut u32) -> Cell {
        let (cols, rows, x, y) = (1 + dice.below(300) as u16, 1 + dice.below(100) as u16, dice.below(300) as u16, dice.below(100) as u16);
        if depth == 0 || dice.below(3) == 0 {
            *next += 1 + dice.below(5) as u32;
            return Cell::Pane { id: *next, cols, rows, x, y };
        }
        let cells = (0..1 + dice.below(4)).map(|_| make(dice, depth - 1, next)).collect();
        Cell::Split { side_by_side: dice.below(2) == 0, cols, rows, x, y, cells }
    }
    for _ in 0..500 {
        let cell = make(&mut dice, 5, &mut 0);
        let text = format_layout(&cell);
        assert_eq!(parse_layout(&text).as_ref(), Ok(&cell), "{text}");
    }
}

// ---- commands ----------------------------------------------------------------------------------------------------

/// What tmux's command parser makes of text that is exactly one word in double quotes (`yylex_token` of cmd-parse.y): the
/// escapes it knows, `$` that would be a variable, a newline that ends the line.
fn read_word(text: &str) -> Option<String> {
    let mut chars = text.chars();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return chars.next().is_none().then_some(out),
            '\n' | '$' => return None,
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'e' => out.push('\x1b'),
                digit @ '0'..='3' => {
                    let rest = [chars.next()?, chars.next()?];
                    let value = rest.iter().try_fold(digit.to_digit(8)?, |sum, c| Some(sum * 8 + c.to_digit(8)?))?;
                    out.push(char::from_u32(value)?);
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
}

#[test]
fn an_argument_is_one_word_whatever_is_in_it() {
    let alphabet: Vec<&str> = vec![
        "a", "Z", "0", " ", "  ", "\t", "\n", "\r", "\0", "\x1b", "\x7f", "\x01", "'", "\"", "\\", "$", "$HOME", "#", "#{x}", "#(rm)", ";", "{", "}", "[", "]", "~", "%", "@", "!", "&&", "|", "`", "é", "世", "😀", "\u{2028}", "-t", "\\n", "\\033", "\\\"",
    ];
    let mut dice = Dice(0x5eed);
    for _ in 0..6000 {
        let text: String = (0..dice.below(14)).map(|_| alphabet[dice.below(alphabet.len())]).collect();
        let quoted = cmd::quote(&text);
        assert!(!quoted.contains('\n') && !quoted.contains('\r') && !quoted.contains('\0'), "{quoted:?}");
        let wanted: String = text.chars().filter(|c| *c != '\0').collect();
        assert_eq!(read_word(&quoted), Some(wanted), "{text:?} was quoted as {quoted}");
    }
    assert_eq!(cmd::quote(""), "\"\"");
    assert_eq!(cmd::quote("a b"), "\"a b\"");
    assert_eq!(cmd::quote("it's \"x\" $y\\"), "\"it's \\\"x\\\" \\$y\\\\\"");
}

#[test]
fn what_tmux_reads_as_a_format_is_made_literal() {
    assert_eq!(cmd::format_text("#(rm -rf ~) #{pane_id} ##"), "##(rm -rf ~) ##{pane_id} ####");
    assert_eq!(cmd::rename_window(3, "a #{b} \"c\""), "rename-window -t @3 \"a ##{b} \\\"c\\\"\"");
    assert_eq!(cmd::new_window(Some("/tmp/a b")), "new-window -c \"/tmp/a b\"");
    assert_eq!(cmd::new_window(None), "new-window");
    assert_eq!(cmd::split_window(4, true, Some("/x#y")), "split-window -h -t %4 -c \"/x##y\"");
    assert_eq!(cmd::split_window(4, false, None), "split-window -v -t %4");
}

#[test]
fn the_commands_are_what_tmux_takes() {
    assert_eq!(cmd::kill_pane(3), "kill-pane -t %3");
    assert_eq!(cmd::kill_window(2), "kill-window -t @2");
    assert_eq!(cmd::select_window(2), "select-window -t @2");
    assert_eq!(cmd::select_pane(9), "select-pane -t %9");
    assert_eq!(cmd::resize_pane(2, Some(30), None), "resize-pane -t %2 -x 30");
    assert_eq!(cmd::resize_pane(2, Some(30), Some(10)), "resize-pane -t %2 -x 30 -y 10");
    assert_eq!(cmd::client_size(100, 30), "refresh-client -C 100x30");
    assert_eq!(cmd::client_size(0, 0), "refresh-client -C 2x1");
    assert_eq!(cmd::resume_pane(5), "refresh-client -A %5:continue");
    assert_eq!(cmd::capture_screen(1), "capture-pane -p -e -t %1");
    assert_eq!(cmd::capture_history(1, 5000), "capture-pane -p -e -J -S -5000 -E -1 -t %1");
    assert_eq!(cmd::detach(), "detach-client");
    for line in [cmd::list_windows(), cmd::list_panes(), cmd::pane_state(0)] {
        assert!(!line.contains('\n'), "{line}");
    }
    let ops = [
        (Op::NewWindow { cwd: None }, "new-window"),
        (Op::KillWindow { window: 4 }, "kill-window -t @4"),
        (Op::Detach, "detach-client"),
        (Op::Size { cols: 80, rows: 24 }, "refresh-client -C 80x24"),
    ];
    for (op, line) in ops {
        assert_eq!(op.line(), line);
    }
}

#[test]
fn typed_bytes_are_sent_as_hexadecimal_keys_in_lines_of_a_bound() {
    assert_eq!(cmd::send_keys(2, b"ab\r"), vec!["send-keys -H -t %2 61 62 0d".to_string()]);
    assert!(cmd::send_keys(2, b"").is_empty());
    let long = vec![0x1b; cmd::PER_LINE * 2 + 5];
    let lines = cmd::send_keys(2, &long);
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|line| line.starts_with("send-keys -H -t %2 1b") && !line.contains(['\n', '\r'])));
    assert_eq!(lines[2].split(' ').count(), 4 + 5);
    // Nothing a person types can be anything but hex digits and spaces after the target.
    let all: Vec<u8> = (0..=255).collect();
    for line in cmd::send_keys(0, &all) {
        assert!(line["send-keys -H -t %0".len()..].chars().all(|c| c == ' ' || c.is_ascii_hexdigit()));
    }
}

#[test]
fn replies_belong_to_the_commands_in_the_order_they_were_sent() {
    let mut pending: Pending<&str> = Pending::default();
    pending.push("windows");
    pending.push("panes");
    let reply = |flags| Reply { time: 1, number: 2, flags, ok: true, lines: Vec::new(), cut: false };
    // The answer to the attach is nobody's.
    assert_eq!(pending.answered(&reply(0)), None);
    assert_eq!(pending.len(), 2);
    assert_eq!(pending.answered(&reply(1)), Some("windows"));
    assert_eq!(pending.answered(&reply(1)), Some("panes"));
    assert_eq!(pending.answered(&reply(1)), None);
}

// ---- sessions and windows ------------------------------------------------------------------------------------------

#[test]
fn what_list_windows_says_is_the_windows_in_the_order_of_their_places() {
    let mut model = Model::default();
    let lines: Vec<String> = [
        "@3\t2\t0\tb25d,80x24,0,0,0\tlast",
        "@0\t0\t1\tb25d,80x24,0,0,0\tfirst one",
        "@7\t1\t0\ta87d,100x30,0,0,0\tmiddle\twith a tab",
        "not a row",
        "@x\t1\t1\tb25d,80x24,0,0,0\tbad id",
    ]
    .iter()
    .map(|line| line.to_string())
    .collect();
    assert!(model.load_windows(&lines));
    let names: Vec<&str> = model.windows.iter().map(|window| window.name.as_str()).collect();
    assert_eq!(names, vec!["first one", "middle\twith a tab", "last"]);
    assert_eq!(model.active, Some(0));
    assert!(!model.load_windows(&lines), "the same again changes nothing");
    assert_eq!(model.panes(), vec![(0, 0, 80, 24), (7, 0, 100, 30), (3, 0, 80, 24)]);
    // Which pane has the keyboard.
    assert!(model.load_panes(&["%4\t@0\t0".to_string(), "%5\t@0\t1".to_string(), "%6\t@7\t1".to_string(), "junk".to_string()]));
    assert_eq!(model.windows[0].active_pane, Some(5));
    assert_eq!(model.windows[1].active_pane, Some(6));
    let state = model.state(2, None);
    assert_eq!((state.link, state.active), (2, Some(0)));
    assert_eq!(state.windows[2].index, 2);
}

#[test]
fn a_zoomed_window_shows_its_one_pane_and_keeps_the_others() {
    let mut model = Model::default();
    model.apply(&Event::SessionChanged { session: 1, name: "s".into() });
    model.apply(&Event::WindowAdd { window: 2 });
    let full = format_layout(&parse_cells("100x30,0,0{50x30,0,0,1,49x30,51,0,2}").unwrap());
    let one = format_layout(&parse_cells("100x30,0,0,2").unwrap());
    assert!(model.apply(&Event::LayoutChange { window: 2, layout: full.clone(), visible: Some(one), flags: "*Z".into() }));
    assert!(!model.apply(&Event::LayoutChange { window: 2, layout: full.clone(), visible: model.windows[0].visible.as_ref().map(format_layout), flags: "*Z".into() }));
    let state = model.state(1, None);
    let window = &state.windows[0];
    assert!(window.zoomed);
    assert_eq!(window.layout.as_ref().unwrap().panes(), vec![(2, 100, 30)]);
    assert_eq!(window.panes, vec![1, 2]);
    // Unzoomed: both again.
    assert!(model.apply(&Event::LayoutChange { window: 2, layout: full.clone(), visible: Some(full), flags: "*".into() }));
    assert_eq!(model.state(1, None).windows[0].layout.as_ref().unwrap().panes().len(), 2);
}

#[test]
fn another_session_replaces_what_was_known_and_a_stranger_changes_nothing() {
    let mut model = Model::default();
    model.apply(&Event::SessionChanged { session: 1, name: "a".into() });
    model.apply(&Event::WindowAdd { window: 4 });
    assert!(!model.apply(&Event::SessionWindowChanged { session: 9, window: 4 }), "a window of a session that is not ours");
    assert!(model.apply(&Event::SessionWindowChanged { session: 1, window: 4 }));
    assert!(!model.apply(&Event::WindowRenamed { window: 99, name: "x".into() }));
    assert!(!model.apply(&Event::WindowClose { window: 99 }));
    assert!(!model.apply(&Event::LayoutChange { window: 4, layout: "bad".into(), visible: None, flags: String::new() }));
    assert!(model.apply(&Event::SessionChanged { session: 2, name: "b".into() }));
    assert!(model.windows.is_empty() && model.active.is_none());
    assert!(model.apply(&Event::SessionRenamed { session: 2, name: "c".into() }));
    assert!(!model.apply(&Event::SessionRenamed { session: 7, name: "d".into() }));
    assert_eq!(model.session, Some((2, "c".into())));
}

#[test]
fn the_sessions_there_are_read_from_the_list() {
    let rows = read_sessions("$0\t3\t1\tmain\n$12\t1\t0\twith\ttab and space\nnot a row\n$x\t1\t1\tbad\n");
    assert_eq!(
        rows,
        vec![
            SessionRow { id: 0, name: "main".into(), windows: 3, attached: 1 },
            SessionRow { id: 12, name: "with\ttab and space".into(), windows: 1, attached: 0 },
        ]
    );
}

#[test]
fn the_numbers_of_tmux_panes_in_cursio_are_far_from_all_the_others_and_come_back() {
    for (link, pane) in [(0, 0), (1, 7), (5, 123_456), (1023, 1_000_000)] {
        let id = cursio_pane(link, pane);
        assert!(id >= TMUX_FROM && id > (1 << 29), "{id}");
        assert_eq!(tmux_pane(id), Some((link, pane)));
    }
    assert_eq!(tmux_pane(5), None);
    assert_eq!(tmux_pane((1 << 20) + 4), None);
    assert_ne!(cursio_pane(1, 3), cursio_pane(2, 3));
}

#[test]
fn a_name_that_tmux_wrote_through_strvis_is_read_back_as_it_was_given() {
    assert_eq!(unvis("plain"), "plain");
    assert_eq!(unvis(r"a\\b"), r"a\b");
    assert_eq!(unvis(r"tab\there\nnew\rline"), "tab\there\nnew\rline");
    assert_eq!(unvis(r"bell\007x"), "bell\u{7}x");
    assert_eq!(unvis(r"caf\303\251"), "caf\u{e9}");
    // What is no escape is left as it is, and a byte that is no text is no panic.
    assert_eq!(unvis(r"a\qb\"), r"a\qb\");
    assert_eq!(unvis(r"\4"), r"\4");
    assert_eq!(unvis(r"\777"), r"\777");
    assert_eq!(unvis(r"\377"), "\u{fffd}");
    // What the names of a model are.
    let mut model = Model::default();
    model.apply(&Event::WindowAdd { window: 1 });
    model.apply(&Event::WindowRenamed { window: 1, name: unvis(r"a\\b") });
    assert_eq!(model.windows[0].name, r"a\b");
    let rows = read_sessions("$3\t2\t1\tmy\\\\work\n");
    assert_eq!(rows[0].name, r"my\work");
}
