//! Tests only: what the readers of a stranger's bytes do with what a stranger might write (`mutate`). The scanner of terminal
//! output for notifications, the one for the messages of omp's windows (the Tern Surface Protocol), the frames of the session
//! server's socket and the config file. Each is given `INPUTS` inputs with a seed of its own, and may not panic, may not take
//! more than 200 ms for one, and keeps to what its own assertions say (what comes out of a cut input, how much comes out of how
//! little). The readers that are private to their module have their own `fuzz` module beside them.

use super::mutate::{self, INPUTS, Rng, within};
use crate::config::Config;
use crate::osc::{Heard, REPORT_LIMIT, Scanner};
use crate::pty::Size;
use crate::tsp::{Filter, Piece, STRING_LIMIT, Tsp};
use crate::wire::{self, Reply, Request};
use serde_json::Value;

const TEN_MB: usize = 10 << 20;

fn corpus(items: &[&str]) -> Vec<Vec<u8>> {
    items.iter().map(|item| item.as_bytes().to_vec()).collect()
}

// ---- the scanner of output (osc) ------------------------------------------------------------------------------------------

/// What a program may say in its output, and how many things the scanner hears in it.
const OSC_FRAMES: &[(&str, usize)] = &[
    ("\x1b]9;Build finished\x07", 1),
    ("\x1b]9;Build finished\x1b\\", 1),
    ("\x1b]777;notify;Title;Body text\x07", 1),
    ("\x1b]99;i=1:d=0:p=title;Hello\x1b\\\x1b]99;i=1:p=body;World\x1b\\", 1),
    ("\x1b]777;notify;warp://cli-agent;{\"v\":1,\"event\":\"stop\",\"summary\":\"done\"}\x07", 1),
    // A conversation as `cursio acp` writes it, with the key of its pane; and as a stranger writes it, with none or with
    // one of his own: the scanner hears all three, and the window decides which is one (see `chat::open`).
    ("\x1b]7700;00112233445566778899aabbccddeeff;{\"t\":\"said\",\"text\":\"hi\"}\x07", 1),
    ("\x1b]7700;{\"t\":\"said\",\"text\":\"hi\"}\x07", 1),
    ("\x1b]7700;ffeeddccbbaa99887766554433221100;{\"t\":\"said\",\"text\":\"hi\"}\x1b\\", 1),
    ("\x1b]0;a window title\x07", 0),
    // ConEmu's progress is no message but it is heard, as a `Heard::Progress` (`progress.rs`, build69 f3): it was no thing before, it is one now.
    ("\x1b]9;4;3;50\x07", 1),
    ("\x1b]9;4;1;40\x1b\\", 1),
    ("\x1b]9;4;0\x07", 1),
    // The Program Status Protocol: a report is heard, the probe is not (the scanner that answers takes it), and the end of a program (a prompt or the
    // end of a command of the shell) and a full reset are heard where they are said.
    ("\x1b]7501;state=working:msg=SGk=\x07", 1),
    ("\x1b]7501;state=blocked:kind=permission:id=build/test\x1b\\", 1),
    ("\x1b]7501;?\x07", 0),
    ("\x1b]133;A\x07", 1),
    ("\x1b]133;D;0\x1b\\", 1),
    ("\x1bc", 1),
    ("text \x1b[31mred\x1b[0m \x1b]8;;https://example.com\x07link\x1b]8;;\x07\r\n", 0),
];

fn scanners() -> [(usize, fn() -> Scanner); 2] {
    [(4096, Scanner::default), (REPORT_LIMIT, || Scanner::with_limit(REPORT_LIMIT))]
}

#[test]
fn a_notification_that_is_cut_anywhere_says_nothing_until_it_ends() {
    for (frame, count) in OSC_FRAMES {
        let frame = frame.as_bytes();
        for (_, scanner) in scanners() {
            assert_eq!(scanner().hear(frame).len(), *count, "{}", mutate::show(frame));
            for cut in 0..frame.len() {
                let heard = scanner().hear(&frame[..cut]);
                assert!(heard.is_empty(), "cut at {cut} of {}: {heard:?}", mutate::show(frame));
            }
        }
    }
}

#[test]
fn the_scanner_of_output_is_given_what_a_stranger_might_print() {
    let frames: Vec<Vec<u8>> = OSC_FRAMES.iter().map(|(frame, _)| frame.as_bytes().to_vec()).collect();
    let mut rng = Rng::new(0x05c1);
    mutate::run("osc", &frames, INPUTS, 0x05c, |input| {
        for (limit, scanner) in scanners() {
            let whole = scanner().hear(input);
            // However the pipe cut the output, the same was heard.
            let mut cut = scanner();
            let again: Vec<Heard> = mutate::pieces(&mut rng, input).into_iter().flat_map(|part| cut.hear(part)).collect();
            assert_eq!(again, whole, "cut in pieces");
            // What was heard in the start of the output is the start of what was heard in it all: nothing from a cut command.
            let part = scanner().hear(&input[..rng.below(input.len() + 1)]);
            assert!(whole.starts_with(&part), "a cut input said what the whole does not: {part:?}");
            for heard in &whole {
                match heard {
                    Heard::Notice(notice) => {
                        assert!(notice.title.as_ref().is_none_or(|title| title.chars().count() <= 80), "{notice:?}");
                        assert!(notice.body.chars().count() <= 240, "{notice:?}");
                    }
                    // A command that is not UTF-8 is read as text with a replacement for each byte, which is three bytes.
                    Heard::Report(text) | Heard::Chat(text) => assert!(text.len() <= 3 * limit, "{} bytes", text.len()),
                    Heard::Progress(progress) => assert!(progress.percent.is_none_or(|percent| percent <= 100), "{progress:?}"),
                    // A report holds no more than its own limits allow, whatever was cut and joined to make it.
                    Heard::ProgramStatus(crate::program_status::Event::Report(report)) => {
                        assert!(report.msg.as_ref().is_none_or(|msg| msg.len() <= crate::program_status::MAX_MSG), "{report:?}");
                        assert!(report.title.as_ref().is_none_or(|title| title.len() <= crate::program_status::MAX_TITLE), "{report:?}");
                        assert!(report.progress.is_none_or(|percent| percent <= 100), "{report:?}");
                    }
                    Heard::ProgramStatus(_) => {}
                }
            }
        }
    });
}

#[test]
fn what_never_ends_is_a_scan_and_costs_no_more() {
    let endless = [b"\x1b]9;".as_slice(), &vec![b'a'; TEN_MB]].concat();
    for (what, input) in [
        ("a command of 10 MB that has no end", endless),
        ("10 MB of escapes", vec![0x1b; TEN_MB]),
        ("10 MB of text with no escape", vec![b'x'; TEN_MB]),
        ("10 MB of NUL", vec![0; TEN_MB]),
    ] {
        for (_, scanner) in scanners() {
            let heard = within(what, 1, || scanner().hear(&input));
            assert!(heard.is_empty(), "{what}: {} things heard", heard.len());
        }
    }
    // A flood of short ones is heard one by one, and as many as there are.
    let flood = b"\x1b]9;x\x07".repeat(150_000);
    assert_eq!(within("a flood of notices", 1, || Scanner::default().hear(&flood)).len(), 150_000);
}

// ---- the messages of omp's windows (tsp) ---------------------------------------------------------------------------------

const SIZE: Size = Size { cols: 60, rows: 12, cell_w: 8, cell_h: 17 };

fn apc(verb: char, body: &str) -> String {
    format!("\x1b_tsp;{verb};{body}\x1b\\")
}

fn tsp_corpus() -> Vec<Vec<u8>> {
    let open = apc('o', r#"{"id":"s:1","mode":"inline","title":"omp","role":"omp.session"}"#);
    let main = apc(
        'f',
        r#"{"sf":"s:1","s":1,"ops":[["add","main","s:1",null,{"id":"main","k":"col","c":[{"id":"t","k":"text","p":{"text":"hello ✓"}},{"id":"e","k":"edit","p":{"text":"typing","cursor":3}}]}]]}"#,
    );
    let more = apc(
        'f',
        r#"{"sf":"s:1","s":2,"ops":[["text","t","append"," more"],["set","e",{"cursor":2}],["splice","t",1,2,"xy"],["del","e"]]}"#,
    );
    let chunked = "\x1b_tsp;f;c=7;m=1;{\"sf\":\"s:1\",\"s\":3,\x1b\\\x1b_tsp;f;c=7;\"ops\":[[\"text\",\"t\",\"replace\",\"done\"]]}\x1b\\".to_string();
    let bell = "\x1b_tsp;q;{\"q\":\"hello\"}\x07";
    let mut items = vec![open, main, more, chunked, bell.to_string()];
    items.push(apc('x', r#"{"id":"s:1"}"#));
    items.push("\x1b_Gf=100,a=T;AAAA\x1b\\plain \x1b[31mred\x1b[0m\r\n".to_string());
    items.push(format!("{}{}{}", apc('o', r#"{"id":"s:2","mode":"screen"}"#), "text between", apc('x', r#"{"id":"s:2"}"#)));
    items.into_iter().map(String::into_bytes).collect()
}

/// What a pane prints that is not for the emulator, with the bytes that were held back put together the way a pipe cuts them.
fn flat(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for piece in pieces {
        match (out.last_mut(), piece) {
            (Some(Piece::Bytes(last)), Piece::Bytes(more)) => last.extend(more),
            (_, piece) => out.push(piece),
        }
    }
    out
}

/// How many events the program is told in `reply`, or what is wrong with it: every one is a message of the protocol with a body
/// in JSON, and nothing else is in it.
fn events_in(reply: &[u8]) -> Result<usize, String> {
    let text = String::from_utf8_lossy(reply);
    let mut count = 0;
    for part in text.split("\x1b\\").filter(|part| !part.is_empty()) {
        let body = part.strip_prefix("\x1b_tsp;").ok_or_else(|| format!("not a message: {}", mutate::show(part.as_bytes())))?;
        let json = body.get(2..).ok_or("a message that has no body")?;
        serde_json::from_str::<Value>(json).map_err(|error| format!("{error}: {}", mutate::show(part.as_bytes())))?;
        count += 1;
    }
    Ok(count)
}

#[test]
fn a_message_that_is_cut_anywhere_is_not_heard_until_it_ends() {
    for frame in tsp_corpus().iter().filter(|frame| frame.starts_with(b"\x1b_tsp;")) {
        let heard = |bytes: &[u8]| flat(Filter::default().feed(bytes)).into_iter().filter(|piece| matches!(piece, Piece::Message(_))).count();
        assert!(heard(frame) >= 1, "{}", mutate::show(frame));
        for cut in 0..frame.len() {
            // Not the whole of it is a message, and what there is of it is held, not handed to the emulator as text.
            let pieces = Filter::default().feed(&frame[..cut]);
            let said = pieces.iter().filter(|piece| matches!(piece, Piece::Message(_))).count();
            let whole_messages = heard(frame);
            assert!(said < whole_messages, "cut at {cut}: {said} of {whole_messages} messages in {}", mutate::show(frame));
            assert!(
                !pieces.iter().any(|piece| matches!(piece, Piece::Bytes(bytes) if bytes.windows(4).any(|w| w == b"tsp;"))),
                "cut at {cut}: the start of a message went to the emulator: {pieces:?}"
            );
        }
    }
}

#[test]
fn the_filter_of_messages_is_given_what_a_program_might_print() {
    let mut rng = Rng::new(0x75b1);
    mutate::run("tsp filter", &tsp_corpus(), INPUTS, 0x75b, |input| {
        let whole = flat(Filter::default().feed(input));
        let mut cut = Filter::default();
        let again = flat(mutate::pieces(&mut rng, input).into_iter().flat_map(|part| cut.feed(part)).collect());
        assert_eq!(again, whole, "cut in pieces");
        let bytes: usize = whole.iter().map(|piece| if let Piece::Bytes(bytes) = piece { bytes.len() } else { 0 }).sum();
        assert!(bytes <= input.len(), "{bytes} bytes for the emulator out of {}", input.len());
        for piece in &whole {
            if let Piece::Message(message) = piece {
                assert!(message.body.len() <= STRING_LIMIT, "a message of {} bytes", message.body.len());
            }
        }
        if !input.contains(&0x1b) {
            let expected = if input.is_empty() { vec![] } else { vec![Piece::Bytes(input.to_vec())] };
            assert_eq!(whole, expected, "text with no escape in it is passed on as it is");
        }
    });
}

#[test]
fn a_pane_that_speaks_the_protocol_is_given_what_a_program_might_say() {
    let mut rng = Rng::new(0x75b2);
    mutate::run("tsp engine", &tsp_corpus(), INPUTS, 0x75e, |input| {
        let mut tsp = Tsp::new(SIZE, true);
        let fed = tsp.feed(input);
        assert!(fed.clean.len() <= input.len(), "{} bytes for the emulator out of {}", fed.clean.len(), input.len());
        events_in(&fed.reply).unwrap_or_else(|why| panic!("a reply that is no message: {why}"));
        assert!(fed.reply.len() <= 32 * input.len() + 4096, "{} bytes of reply to {} bytes", fed.reply.len(), input.len());
        // What it kept can be drawn, asked about and drawn again at another size.
        let _ = tsp.paint();
        let _ = tsp.ask();
        let _ = tsp.resize(Size { cols: 20, rows: 5, ..SIZE });
        let _ = tsp.paint();
        // The same bytes in pieces leave the emulator the same text.
        let mut pieces = Tsp::new(SIZE, true);
        let clean: Vec<u8> = mutate::pieces(&mut rng, input).into_iter().flat_map(|part| pieces.feed(part).clean).collect();
        assert_eq!(clean, fed.clean, "cut in pieces");
    });
}

#[test]
fn a_message_in_pieces_that_never_ends_is_dropped_at_a_size_and_not_kept() {
    let piece = format!("\x1b_tsp;f;c=1;m=1;{}\x1b\\", "a".repeat(STRING_LIMIT - 64));
    let mut tsp = Tsp::new(SIZE, true);
    let mut told = String::new();
    // 30 MiB, which is more than may be joined (24 MiB): somewhere it is dropped, and the program is told.
    within("30 MiB in pieces", 2, || {
        for _ in 0..(30 << 20) / STRING_LIMIT {
            told.push_str(&String::from_utf8_lossy(&tsp.feed(piece.as_bytes()).reply));
        }
    });
    assert!(told.contains("dropped") && told.contains("over"), "the program was not told: {}", mutate::show(told.as_bytes()));
}

#[test]
fn what_is_appended_to_a_text_for_ever_is_refused_at_a_size() {
    let open = apc('o', r#"{"id":"s:1","mode":"inline","title":"omp","role":"omp.session"}"#);
    let main = apc('f', r#"{"sf":"s:1","s":1,"ops":[["add","main","s:1",null,{"id":"main","k":"col","c":[{"id":"t","k":"text","p":{"text":""}}]}]]}"#);
    let mut tsp = Tsp::new(SIZE, true);
    tsp.feed(open.as_bytes());
    tsp.feed(main.as_bytes());
    // 100 appends of 200 KB is 20 MB in one text, which each append copies whole. A program that goes on is told no at some size.
    let text = "x".repeat(200_000);
    let append = |s: u32| apc('f', &format!(r#"{{"sf":"s:1","s":{s},"ops":[["text","t","append","{text}"]]}}"#));
    let mut refused = None;
    within("100 appends of 200 KB", 2, || {
        for s in 2..102 {
            let reply = String::from_utf8_lossy(&tsp.feed(append(s).as_bytes()).reply).into_owned();
            if reply.contains("\"error\"") && refused.is_none() {
                refused = Some((s, reply));
            }
        }
    });
    let (at, said) = refused.expect("a text of 20 MB was taken whole");
    assert!(at < 80, "refused only at append {at}: {said}");
}

// ---- the frames of the session server's socket (wire) --------------------------------------------------------------------

fn wire_corpus() -> Vec<Vec<u8>> {
    vec![
        wire::control(&Request::Hello { version: wire::VERSION, outside: true, native: false, tabs: false }),
        wire::control(&Request::Say {
            pane: 3,
            text: "ls -la\n".into(),
            enter: true,
            from: None,
            when_idle: false,
            force: false,
        }),
        wire::control(&Request::Keys {
            pane: 3,
            keys: vec!["ctrl-c".into(), "enter".into()],
            from: None,
            when_idle: false,
            force: false,
        }),
        wire::control(&Request::Attach { pane: 3, cols: 80, rows: 24, cell_w: 8, cell_h: 17 }),
        wire::control(&Reply::Text { pane: 3, text: "screen text".into() }),
        wire::control(&Reply::Error { pane: Some(1), message: "no such pane".into() }),
        wire::control(&Reply::Ok),
        wire::input(1, b"typed \x1b[A"),
        wire::output(2, b"\x1b[31mred\x1b[0m output"),
        wire::snapshot(3, 80, 24, b"the whole screen"),
    ]
}

/// Frames read from `bytes` until one is not whole, each looked into as the other side would; how many there were.
fn read_all(mut bytes: &[u8]) -> usize {
    let mut frames = 0;
    while let Ok(raw) = wire::read_raw(&mut bytes) {
        frames += 1;
        let _ = if frames % 2 == 0 { raw.into_incoming().map(drop) } else { raw.into_outgoing().map(drop) };
    }
    frames
}

#[test]
fn a_frame_that_is_cut_anywhere_is_no_frame() {
    for frame in wire_corpus() {
        assert!(wire::read_raw(&mut &frame[..]).is_ok());
        for cut in 0..frame.len() {
            let error = wire::read_raw(&mut &frame[..cut]).err().unwrap_or_else(|| panic!("a frame of {cut} of {} bytes", frame.len()));
            assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof, "cut at {cut}: {error}");
        }
    }
}

#[test]
fn the_reader_of_frames_is_given_what_a_stranger_might_send() {
    let mut corpus = wire_corpus();
    corpus.push(wire_corpus().concat());
    mutate::run("wire frames", &corpus, INPUTS, 0x817e, |input| {
        let frames = read_all(input);
        assert!(frames * 5 <= input.len(), "{frames} frames out of {} bytes", input.len());
    });
}

#[test]
fn a_frame_that_says_it_is_huge_costs_what_was_sent() {
    // Every length there is, and a few bytes behind it.
    for len in [0_u32, 1, 1 << 20, 100 << 20, 512 << 20, (512 << 20) + 1, u32::MAX] {
        for kind in 0..5_u8 {
            let mut frame = vec![kind];
            frame.extend(len.to_le_bytes());
            frame.extend(b"abc");
            within("a frame that says it is huge", 1, || assert!(read_all(&frame) <= 1));
        }
    }
}

// ---- the config file (config) -----------------------------------------------------------------------------------------

/// The template with every setting turned on: what a config that was written by someone who has read all of it looks like.
fn everything_on() -> String {
    crate::config::TEMPLATE
        .lines()
        .map(|line| line.strip_prefix("# ").filter(|rest| rest.starts_with('[') || rest.contains(" = ")).unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn config_corpus() -> Vec<Vec<u8>> {
    let mut items = corpus(&[
        "theme = \"dark\"\nchat_tools = \"panes\"\nclipboard_osc52 = \"off\"\n[font]\nsize = 13.5\n[terminal]\nscrollback = 5000\n\
         option_as_meta = false\n[[agents]]\nname = \"Mine\"\ncommand = \"my-agent --flag\"\n[tools]\nset = \"look\"\n",
        "[[machine]]\nname = \"box\"\nhost = \"box.example.com\"\nuser = \"me\"\n[[schedule]]\nname = \"nightly\"\nwhen = \"weekdays 02:00\"\n\
         command = \"sh -c true\"\non_overlap = \"skip\"\nmax_minutes = 90\n[rail]\nshow = \"never\"\nside = \"left\"\nundo = 2.5\n",
        "project_roots = [\"~/code\", \"/srv\"]\nagent_programs = [\"claude\", \"codex\"]\nacp_agents = [\"A\", \"B\"]\n[window]\nwidth = 900\n\
         height = 600\n[hotkey]\nheight = 0.5\n[voice]\nmode = \"hold\"\n",
    ]);
    items.push(everything_on().into_bytes());
    items
}

/// Reads `text` as a config, and uses what comes out the way the window does.
fn read_config(text: &str) {
    match Config::parse(text) {
        Ok(config) => {
            let _ = config.machine_names();
            let _ = config.machine("box");
            let _ = config.rail.undo;
            assert!(config.terminal.scrollback <= 100_000 && (6.0..=72.0).contains(&config.font.size), "what is clamped");
            assert!(config.project_roots.len() <= 16 && config.acp_agents.len() <= 64, "what is capped");
        }
        Err(error) => {
            let said = Config::mistake_in(text, &error);
            assert!(said.starts_with("line "), "{said}");
        }
    }
}

#[test]
fn the_template_with_everything_turned_on_is_a_config() {
    let text = everything_on();
    Config::parse(&text).unwrap_or_else(|error| panic!("{}", Config::mistake_in(&text, &error)));
}

#[test]
fn the_reader_of_the_config_is_given_what_a_person_might_write() {
    mutate::run("config", &config_corpus(), INPUTS, 0xc0f16, |input| read_config(&String::from_utf8_lossy(input)));
}

#[test]
fn a_config_that_is_deep_or_long_is_refused_or_read_and_does_not_end_the_program() {
    // On a thread of the size of the one the window reads it on.
    let case = |what: &'static str, build: fn() -> String| (what, build);
    let cases = [
        case("deep arrays", || "a = ".to_string() + &"[".repeat(100_000)),
        case("deep inline tables", || "a = ".to_string() + &"{b = ".repeat(50_000)),
        case("20,000 tables of tables", || (0..20_000).map(|n| format!("[a{n}.b.c]\n")).collect()),
        case("a line of 10 MB", || format!("theme = \"{}\"", "x".repeat(TEN_MB))),
        case("a string with no end", || format!("theme = \"{}", "y".repeat(TEN_MB))),
        case("a number with no end", || format!("a = {}", "9".repeat(TEN_MB))),
        case("100,000 machines", || "[[machine]]\nname = \"m\"\nhost = \"h\"\n".repeat(100_000)),
        case("100,000 keys", || (0..100_000).map(|n| format!("k{n} = {n}\n")).collect()),
    ];
    for (what, build) in cases {
        let text = build();
        // What it costs is the work of the reading thread, which is that thread's CPU clock and not the wall's: a load of 100 gives a thread a
        // tenth of a core, and a read that costs a second of work then takes ten of the wall's time. The text is in memory and nothing in the
        // read waits for anything, so the wall time is only told when the CPU bound is broken.
        let handle = std::thread::Builder::new().name(what.into()).stack_size(8 << 20).spawn(move || {
            let wall_begun = std::time::Instant::now();
            let cpu_begun = mutate::thread_cpu_time();
            read_config(&text);
            (mutate::thread_cpu_time().saturating_sub(cpu_begun), wall_begun.elapsed())
        });
        let (cpu, wall) = handle.unwrap().join().unwrap_or_else(|_| panic!("{what}: it panicked"));
        assert!(cpu < mutate::LIMIT * 2, "{what}: {cpu:?} of CPU time (wall {wall:?})");
    }
}

// ---- inline terminal images (Kitty APC G... and iTerm2 OSC 1337) -----------------------------------------------------

fn term_images_corpus() -> Vec<Vec<u8>> {
    // 1x1 red PNG in base64.
    let png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    // Stored zlib stream for 1x1 RGB pixel [0xff, 0x00, 0x7f] -> `\x78\x01\x01\x03\x00\xfc\xff\xff\x00\x7f\x01\x80\x01\x80` -> `eAEBAwD8//8AfwGAAYA=`
    let zlib_rgb_b64 = "eAEBAwD8//8AfwGAAYA=";
    vec![
        format!("\x1b_Ga=T,f=100,i=1,c=4,r=2;{png_b64}\x1b\\").into_bytes(),
        format!("\x1b_Ga=t,f=100,i=2,m=1;{}\x1b\\\x1b_Gm=0;{}\x1b\\", &png_b64[..32], &png_b64[32..]).into_bytes(),
        b"\x1b_Ga=T,f=24,s=1,v=1,i=3;/wB/\x1b\\".to_vec(),
        b"\x1b_Ga=T,f=32,s=1,v=1,i=4;/wB/AA==\x1b\\".to_vec(),
        format!("\x1b_Ga=T,f=24,s=1,v=1,o=z,i=5;{zlib_rgb_b64}\x1b\\").into_bytes(),
        b"\x1b_Ga=p,i=1,p=9,c=8,r=4\x1b\\".to_vec(),
        b"\x1b_Ga=d,d=i,i=1\x1b\\".to_vec(),
        b"\x1b_Ga=d,d=p,i=1,p=9\x1b\\".to_vec(),
        b"\x1b_Ga=d,d=a\x1b\\".to_vec(),
        format!("\x1b]1337;File=name=a.png;inline=1;width=4;height=2:{png_b64}\x07").into_bytes(),
        format!("\x1b]1337;File=inline=1;width=120px;height=80px:{png_b64}\x1b\\").into_bytes(),
        b"\x1b_Ga=T,f=24,s=4294967295,v=4294967295;AAAA\x1b\\".to_vec(),
        b"\x1b_Ga=T,f=100,o=z;eAFjYAAAAAUAAQ==\x1b\\".to_vec(),
    ]
}

#[test]
fn the_store_and_parser_of_terminal_images_are_given_what_a_program_might_send() {
    use crate::term_images::{ApcParser, ImageStore, MAX_BYTES, MAX_IMAGES, MAX_PLACEMENTS, decompress_zlib, image_dimensions};

    let mut rng = Rng::new(0x61fa);
    mutate::run("term_images", &term_images_corpus(), INPUTS, 0x61fb, |input| {
        let mut store = ImageStore::new();
        let apc = ApcParser::default();
        for piece in mutate::pieces(&mut rng, input) {
            // Exercise APC G... framing and OSC 1337 framing directly on arbitrary splits.
            let _ = store.handle_kitty(piece, 0, 0, 0);
            let _ = store.handle_iterm2(piece, 0, 0, 0);
            let _ = decompress_zlib(piece, 64 * 1024);
            let _ = image_dimensions(piece);
            let _ = &apc;
        }
        let _ = store.handle_kitty(input, -5, 3, 10);
        let _ = store.handle_iterm2(input, 12, 0, 0);
        assert!(store.len() <= MAX_IMAGES, "{} images > {MAX_IMAGES}", store.len());
        assert!(store.total_bytes() <= MAX_BYTES, "{} bytes > {MAX_BYTES}", store.total_bytes());
        assert!(store.placement_count() <= MAX_PLACEMENTS, "{} placements > {MAX_PLACEMENTS}", store.placement_count());
    });
}

#[test]
fn terminal_images_survive_adversarial_zlib_truncated_base64_huge_dimensions_and_megabyte_lines() {
    use crate::term_images::{ImageStore, MAX_BYTES, MAX_IMAGES, MAX_PLACEMENTS, PixelFormat, decode_base64, decompress_zlib, encode_uncompressed_png, image_dimensions};

    let mut store = ImageStore::new();

    // 1. Valid stored-block zlib roundtrip + Kitty o=z transmission.
    let zlib_rgb_b64 = b"eAEBAwD8//8AfwN/AX8=";
    let raw_zlib = decode_base64(zlib_rgb_b64).unwrap();
    assert_eq!(decompress_zlib(&raw_zlib, 1024).as_deref(), Some(&[0xff, 0x00, 0x7f][..]));
    let id = store.handle_kitty(b"a=T,f=24,s=1,v=1,o=z;eAEBAwD8//8AfwN/AX8=", 0, 0, 0);
    assert!(id.is_some());

    // 2. Invalid zlib streams: bad CMF/FLG, preset dict, truncated deflate, bad nlen, bad Adler-32, unknown btype=3, distance > out.len(), output > max_out.
    for bad in [
        &b""[..],
        &b"\x78\x01"[..],
        &b"\x78\x00\x01\x00\x00\xff\xff\x00\x00\x00\x01"[..], // bad FCHECK
        &b"\x78\xbb\x01\x00\x00\xff\xff\x00\x00\x00\x01"[..], // FDICT set
        &b"\x78\x01\x01\x04\x00\x00\x00abcd\x00\x00\x00\x01"[..], // len != !nlen
        &b"\x78\x01\x07\x00\x00\x00\x00"[..], // btype = 3 (reserved)
        &b"\x78\x01\x01\x03\x00\xfc\xff\xff\x00\x7f\xde\xad\xbe\xef"[..], // wrong adler32
    ] {
        assert!(decompress_zlib(bad, 1024).is_none());
    }
    assert!(decompress_zlib(&raw_zlib, 2).is_none(), "output exceeding max_out must be rejected");
    assert!(store.handle_kitty(b"a=T,f=24,s=1,v=1,o=z;eAFjYAAAAAUAAQ==", 0, 0, 0).is_none());
    assert!(store.handle_kitty(b"a=T,f=24,s=1,v=1,o=x;/wB/", 0, 0, 0).is_none());

    // 3. Truncated base64, control chars \x00..\x1f, and arbitrary UTF-8 multibyte cuts in headers.
    let utf8_hdr = "a=T,f=100,k=🔥🎉🚀,s=1,v=1;iVBORw0K";
    for cut in 0..=utf8_hdr.len() {
        let _ = store.handle_kitty(&utf8_hdr.as_bytes()[..cut], 0, 0, 0);
        let _ = store.handle_iterm2(&utf8_hdr.as_bytes()[..cut], 0, 0, 0);
    }
    let ctrl_payload: Vec<u8> = (0u8..=0x1f).chain(b";AAAA".iter().copied()).collect();
    let _ = store.handle_kitty(&ctrl_payload, 0, 0, 0);
    let _ = store.handle_iterm2(&ctrl_payload, 0, 0, 0);

    // 4. Negative / huge dimensions (u32::MAX, i32::MIN in BMP, 100000x100000 in PNG IHDR).
    assert!(store.insert_image(None, PixelFormat::Rgb, 0, 10, vec![0; 30]).is_none());
    assert!(store.insert_image(None, PixelFormat::Rgb, u32::MAX, u32::MAX, vec![0; 64]).is_none());
    assert!(encode_uncompressed_png(u32::MAX, u32::MAX, 2, &[0; 64]).is_none());
    let mut huge_png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\xff\xff\xff\xff\xff\xff\xff\xff".to_vec();
    huge_png.extend_from_slice(&[8, 6, 0, 0, 0]);
    assert!(image_dimensions(&huge_png).is_none());
    let mut min_bmp = vec![0u8; 30];
    min_bmp[0..2].copy_from_slice(b"BM");
    min_bmp[18..22].copy_from_slice(&i32::MIN.to_le_bytes());
    min_bmp[22..26].copy_from_slice(&i32::MIN.to_le_bytes());
    assert!(image_dimensions(&min_bmp).is_none());

    // 5. 1 MB single line fed into Kitty and iTerm2 handlers and placement flood cap.
    let one_mb = vec![b'A'; 1 << 20];
    within("1 MB Kitty & iTerm2 line", 2, || {
        let _ = store.handle_kitty(&one_mb, 0, 0, 0);
        let _ = store.handle_iterm2(&one_mb, 0, 0, 0);
    });
    let valid_id = store.insert_image(Some(77), PixelFormat::Rgb, 1, 1, vec![1, 2, 3]).unwrap();
    for row in 0..(MAX_PLACEMENTS * 3) {
        store.place_image(valid_id, None, row as i32, 0, 0, Some(2), Some(1), None, None);
    }
    assert!(store.placement_count() <= MAX_PLACEMENTS);
    assert!(store.len() <= MAX_IMAGES && store.total_bytes() <= MAX_BYTES);
}

// ---- structured terminal blocks (OSC 7770 tsp_cards and APC cursio;) -------------------------------------------------

fn tsp_cards_corpus() -> Vec<Vec<u8>> {
    corpus(&[
        r#"7770;{"type":"task_start","id":"t1","title":"Build & test"}"#,
        r#"7770;{"type":"tool_start","id":"c1","name":"cargo check","parent_id":"s1","output":"Checking cursio"}"#,
        r#"7770;{"type":"tool_end","id":"c1","name":"cargo check","status":"done","elapsed_ms":340,"output":"Finished"}"#,
        r#"7770;{"type":"subtask_start","id":"s1","agent":"worker","title":"Fuzz","status":"running","tools":2}"#,
        r#"7770;{"type":"subtask_end","id":"s1","status":"done","tools":3}"#,
        r#"7770;{"type":"thinking","id":"th1","text":"Checking edge cases","status":"done","elapsed_ms":120}"#,
        r#"7770;{"type":"plan","id":"p1","phases":[{"title":"Fuzz","status":"done"},{"title":"Report","status":"running"}],"done":1,"total":2}"#,
        r#"7770;{"type":"compact","id":"cm1","summary":"Summarized 42 turns"}"#,
        r#"7770;{"type":"ask","id":"a1","kind":"select","question":"Which lane?","options":[{"label":"Fast","value":"fast","recommended":true},{"label":"Full"}],"other":true}"#,
        r#"7770;{"type":"ask_clear","id":"a1"}"#,
        r#"7770;{"type":"task_done","id":"t1","status":"done","elapsed_ms":1200}"#,
        r#"cursio;tool_start;{"id":"c2","name":"rg","output":"src/main.rs:1"}"#,
    ])
}

#[test]
fn the_cards_of_osc_7770_are_given_what_a_program_might_emit() {
    use crate::tsp_cards::{MAX_SESSION_NODES, Session, parse_osc};

    mutate::run("tsp_cards", &tsp_cards_corpus(), INPUTS, 0x7770, |input| {
        let text = String::from_utf8_lossy(input);
        let mut store = Session::default();
        for line in text.split('\n') {
            if let Some(ev) = parse_osc(line) {
                store.apply_at(ev, 0);
            }
        }
        let cards = store.cards();
        assert!(cards.len() <= MAX_SESSION_NODES);
        if let Some(ask) = store.ask() {
            let _ = ask.menu();
            let _ = ask.answer(0);
            let _ = ask.reply_press("ok");
        }
    });
}

#[test]
fn tsp_cards_and_apc_cursio_survive_utf8_cuts_deep_json_and_megabyte_lines() {
    use crate::tsp_cards::{MAX_SESSION_NODES, Session, parse_osc};

    let sample = "7770;{\"type\":\"tool_start\",\"id\":\"t-🔥\",\"name\":\"rg 🎉\",\"parent_id\":\"sub-1\",\"output\":\"line 1\\nline 2 🚀\"}";
    for cut in 0..=sample.len() {
        let slice = String::from_utf8_lossy(&sample.as_bytes()[..cut]);
        let _ = parse_osc(&slice);
    }

    // Deeply nested JSON (300 levels) must return None without stack overflow.
    let deep = format!("7770;{{\"type\":\"task_start\",\"extra\":{}0{}}}", "[".repeat(300), "]".repeat(300));
    assert!(parse_osc(&deep).is_none());

    // 1 MB single line must be rejected immediately in < 1s.
    let one_mb = format!("7770;{{\"type\":\"tool_start\",\"id\":\"big\",\"name\":\"x\",\"output\":\"{}\"}}", "a".repeat(1 << 20));
    within("1 MB OSC 7770 line", 1, || assert!(parse_osc(&one_mb).is_none()));

    // Subtask tool_count saturation at usize::MAX and node flood cap at MAX_SESSION_NODES.
    let mut store = Session::default();
    let max_sub = format!("7770;{{\"type\":\"subtask_start\",\"id\":\"smax\",\"agent\":\"a\",\"title\":\"t\",\"tools\":{}}}", usize::MAX);
    store.apply_at(parse_osc(&max_sub).unwrap(), 0);
    store.apply_at(parse_osc(r#"7770;{"type":"tool_start","id":"child","name":"sh","parent_id":"smax"}"#).unwrap(), 0);
    for i in 0..(MAX_SESSION_NODES + 100) {
        let ev = parse_osc(&format!(r#"7770;{{"type":"compact","id":"c-{i}","summary":"s"}}"#)).unwrap();
        store.apply_at(ev, i as i32);
    }
    assert_eq!(store.node_count(), MAX_SESSION_NODES);
    assert!(store.memory_bytes() > 0);
}

