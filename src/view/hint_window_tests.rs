//! The hint at a shell prompt, drawn in a window of GPUI's test platform: the key cap and its word after the grey rest until a
//! suggestion has been taken with a key, the quiet grey after, the tooltip that tells where the rest came from when the pointer
//! rests on it, and what is learnt of the lines that are run (their folder and how they ended). The ranking itself is data and
//! is pinned in `typeahead::tests`; this is what the window does with it.
use super::*;
use crate::history::{Cache, Place};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, point, px};
use std::collections::BTreeMap;

/// The prompt of a run of Cursio's own scripts: eight cells, and where the typing begins.
const PROMPT: &str = "cursio> ";
const FOLDER: &str = "/Users/me/project";

/// What a shell's file says: `git status` is the one that is run, and `git stash` and `git stage` are run less.
fn lines() -> Vec<&'static str> {
    let mut lines = Vec::new();
    for round in 0..12 {
        lines.push("git status");
        if round % 4 == 0 {
            lines.push("git stash");
        }
        if round % 6 == 0 {
            lines.push("git stage .");
        }
    }
    lines
}

/// A window of one pane with a shell's history that was written for it.
struct Pane {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
    cache: Arc<Cache>,
    dir: PathBuf,
}

impl Pane {
    /// The pane shows `PROMPT` and `typed` after it, in the folder `FOLDER`, the cursor at the end, followed from the first cell
    /// after the prompt; the shell's history is `history`.
    fn open(cx: &mut TestAppContext, tag: &str, history: &[&str], typed: &str) -> Pane {
        let dir = std::env::temp_dir().join(format!("cursio-hint-window-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("zsh_history");
        std::fs::write(&file, history.join("\n") + "\n").unwrap();
        let cache = Cache::new(Place::Here(file.to_str().unwrap().to_string()));

        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo {
            id: 81,
            pid: 1,
            cols: 80,
            rows: 24,
            scrollback: 100,
            process: "zsh".into(),
            cwd: Some(FOLDER.into()),
            title: None,
            exited: None,
            status: None,
            name: None,
            ports: Vec::new(),
            parent: None,
            children: Vec::new(),
            manager: false,
            tab: None,
        };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(81);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        let pane = Pane { handle, terminal, view, cache, dir };
        pane.feed(cx, &format!("{PROMPT}{typed}"));
        cx.update(|cx| {
            pane.view.update(cx, |view, _| {
                view.history = Some(pane.cache.clone());
                view.typing = Typing::From(GridPoint::new(Line(0), Column(PROMPT.len())));
            });
        });
        pane
    }

    /// What the shell prints, as the screen takes it.
    fn feed(&self, cx: &mut TestAppContext, text: &str) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| {
                let mut parser = Processor::<StdSyncHandler>::new();
                parser.advance(&mut *terminal.term.lock(), text.as_bytes());
            });
        });
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it.
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// Frames are drawn until the history file has been read (it is read on a thread of its own) and the rest of the line is
    /// drawn, as long as it takes up to a few seconds.
    fn settle(&self, cx: &mut TestAppContext) -> Option<HintArea> {
        for _ in 0..300 {
            self.draw(cx);
            if let Some(area) = cx.update(|cx| self.view.read(cx).hint_area.clone()) {
                return Some(area);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    /// What the last frame drew of the rest of the line, now.
    fn area(&self, cx: &mut TestAppContext) -> Option<HintArea> {
        self.draw(cx);
        cx.update(|cx| self.view.read(cx).hint_area.clone())
    }

    /// The width of a cell of the screen, in points.
    fn cell(&self, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| f32::from(self.view.read(cx).geometry.cell.width))
    }

    /// A key of the keyboard, at the prompt, as the view takes it.
    fn key(&self, cx: &mut TestAppContext, key: &str) {
        let keystroke = gpui_kit::Keystroke::parse(key).expect("a key");
        cx.update(|cx| self.view.update(cx, |view, cx| view.note_key(&keystroke, cx)));
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[gpui_kit::test]
fn a_key_cap_and_its_word_follow_the_grey_rest_until_a_suggestion_was_taken_with_a_key(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, "cap", &lines(), "git st");
    crate::suggest::learned_here(false);
    let area = pane.settle(cx).expect("the history is read and the rest of the line is drawn");
    assert_eq!(area.text, "atus");
    assert_eq!(area.why, typeahead::Why::History, "nothing was run in this folder yet that Cursio saw: it is from the history");
    let cell = pane.cell(cx);
    assert!(cell > 1.0, "the screen has cells ({cell})");
    // The text is four cells; the cap is two cells after it and two cells wide; its word, `accept`, a cell after the cap.
    let wide = |area: &HintArea| f32::from(area.bounds.size.width) / cell;
    assert!((wide(&area) - (4.0 + 2.0 + 2.0 + 1.0 + 6.0)).abs() < 0.01, "text, gap, cap, gap and word: {} cells", wide(&area));

    // Once one was taken with a key it is the quiet grey as it was: the text alone.
    crate::suggest::learned_here(true);
    let area = pane.area(cx).expect("the rest is still drawn");
    assert!((wide(&area) - 4.0).abs() < 0.01, "the text alone: {} cells", wide(&area));
}

#[gpui_kit::test]
fn a_line_that_was_run_in_this_folder_says_so_and_a_shells_line_says_it_is_from_the_history(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, "folder", &lines(), "git st");
    crate::suggest::learned_here(true);
    // Cursio has seen `git stash` run in this folder four times: it is the first, though the shell has run `git status` more.
    for at in 0..4 {
        pane.cache.own().note(crate::marks::now() - 1000 * (at + 1), FOLDER, "git stash", Some(0));
    }
    let area = pane.settle(cx).expect("the rest of the line is drawn");
    assert_eq!(area.text, "ash");
    assert_eq!(area.why, typeahead::Why::Folder { times: 4 });
}

/// The boxes of the names that start with `prefix` in a frame drawn for them: left and top edge, width and height.
fn boxes(pane: &Pane, cx: &mut TestAppContext, prefix: &str) -> BTreeMap<String, [f32; 4]> {
    cx.update_window(pane.handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget_named(prefix);
        window.render_frame(cx);
        crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                if !name.starts_with(prefix) {
                    return None;
                }
                let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
            })
            .collect()
    })
    .expect("the window is open")
}

/// The pointer, put on this point of the window, and the frame drawn for it.
fn point_to(pane: &Pane, cx: &mut TestAppContext, (x, y): (f32, f32)) {
    cx.update_window(pane.handle, |_, window, cx| {
        let position = point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Time goes by for the window's clock and for the tooltips' (a pointer that rests).
fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_pointer_that_rests_on_the_grey_rest_is_told_where_it_is_from_and_which_keys_take_it(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, "tip", &lines(), "git st");
    crate::suggest::learned_here(true);
    for at in 0..12 {
        pane.cache.own().note(crate::marks::now() - 1000 * (at + 1), FOLDER, "git stash", Some(0));
    }
    let area = pane.settle(cx).expect("the rest of the line is drawn");
    assert_eq!(area.why, typeahead::Why::Folder { times: 12 });
    let rest = *boxes(&pane, cx, "terminal-hint").get("terminal-hint").expect("the grey rest is an element the pointer can rest on");
    // It is where the text is: the box that the screen drew it in.
    let drawn = area.bounds;
    assert!((rest[0] - f32::from(drawn.origin.x)).abs() < 1.0 && (rest[1] - f32::from(drawn.origin.y)).abs() < 1.0, "{rest:?} {drawn:?}");
    assert!((rest[2] - f32::from(drawn.size.width)).abs() < 1.0 && (rest[3] - f32::from(drawn.size.height)).abs() < 1.0, "{rest:?} {drawn:?}");

    // Off it the window says nothing.
    point_to(&pane, cx, (1.0, 1.0));
    wait(cx, Duration::from_millis(1500));
    assert!(boxes(&pane, cx, "tooltip").is_empty(), "the pointer is somewhere else: no card");

    // On it, after the rest of the pointer, the window's own tooltip: where it came from, and a row for each key with the key
    // as a cap at the right edge.
    point_to(&pane, cx, (rest[0] + rest[2] / 2.0, rest[1] + rest[3] / 2.0));
    wait(cx, Duration::from_millis(1500));
    let card = boxes(&pane, cx, "tooltip");
    assert!(card.contains_key("tooltip"), "the card is up: {card:?}");
    for row in 0..3 {
        assert!(card.contains_key(&format!("tooltip-row-{row}")), "row {row} of 'from this folder', 'all' and 'a word': {card:?}");
    }
    assert!(!card.contains_key("tooltip-row-3"), "three rows and no more: {card:?}");
    assert!(!card.contains_key("tooltip-keys-0"), "where it is from is no key");
    assert!(card.contains_key("tooltip-keys-1") && card.contains_key("tooltip-keys-2"), "a cap for each key: {card:?}");
    // The card stands `TIP_BESIDE` off the text, as every tooltip does.
    let tip = card["tooltip"];
    let (right, below) = (rest[0] + rest[2], rest[1] + rest[3]);
    let gap = (tip[0] - right).max(rest[0] - (tip[0] + tip[2])).max(tip[1] - below).max(rest[1] - (tip[1] + tip[3]));
    assert!((gap - crate::widgets::TIP_BESIDE).abs() <= 1.5, "the card stands {gap} points from the text: {tip:?} {rest:?}");
}

#[gpui_kit::test]
fn the_card_is_not_up_for_a_rest_that_is_another_after_a_key_was_typed(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, "typed", &lines(), "git st");
    crate::suggest::learned_here(true);
    let area = pane.settle(cx).expect("the rest of the line is drawn");
    let rest = *boxes(&pane, cx, "terminal-hint").get("terminal-hint").expect("an element to rest on");
    point_to(&pane, cx, (rest[0] + rest[2] / 2.0, rest[1] + rest[3] / 2.0));
    wait(cx, Duration::from_millis(1500));
    assert!(boxes(&pane, cx, "tooltip").contains_key("tooltip"), "the card is up for {}", area.text);
    // A letter is typed: the rest is another text, another element, and the old card is not left up for it.
    pane.key(cx, "a");
    pane.feed(cx, "a");
    let area = pane.area(cx).expect("a rest for `git sta`");
    assert_eq!(area.text, "tus");
    assert!(boxes(&pane, cx, "tooltip").is_empty(), "the card said what the old text was");
}

#[gpui_kit::test]
fn a_line_that_is_sent_is_noted_with_its_folder_and_how_it_ended_when_the_next_line_is_begun(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, "learn", &lines(), "");
    cx.update(|cx| {
        pane.terminal.update(cx, |terminal, _| {
            crate::marks::tag(&mut terminal.term.lock(), 0, Some(FOLDER));
        })
    });
    // The first key of the line; the screen then shows what was typed.
    pane.key(cx, "g");
    pane.feed(cx, "git status");
    // Enter: the shell runs it, says it began and that it ended with 1, and draws the next prompt.
    pane.key(cx, "enter");
    cx.update(|cx| {
        pane.terminal.update(cx, |terminal, _| {
            let mut term = terminal.term.lock();
            let mut parser = Processor::<StdSyncHandler>::new();
            parser.advance(&mut *term, b"\r\n");
            let now = crate::marks::now();
            crate::marks::command_started(&mut term, now);
            parser.advance(&mut *term, b"fatal: not a git repository\r\n");
            crate::marks::command_ended(&mut term, Some(1), now + 20);
            parser.advance(&mut *term, PROMPT.as_bytes());
            crate::marks::tag(&mut term, 0, Some(FOLDER));
        })
    });
    // Not yet: the end of a command is read when the next line is begun.
    assert!(pane.cache.own().runs().is_empty(), "a command is noted when it is known how it ended");
    pane.key(cx, "l");
    let runs = pane.cache.own().runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!((runs[0].folder.as_str(), runs[0].line.as_str(), runs[0].exit), (FOLDER, "git status", Some(1)));
}

#[gpui_kit::test]
fn a_line_typed_after_a_space_or_with_a_secret_in_it_is_noted_nowhere(cx: &mut TestAppContext) {
    for (tag, typed) in [("space", " git status"), ("secret", "export API_TOKEN=abcdefghijklmnopqrstuvwxyz0123456789")] {
        let pane = Pane::open(cx, tag, &lines(), "");
        cx.update(|cx| {
            pane.terminal.update(cx, |terminal, _| {
                crate::marks::tag(&mut terminal.term.lock(), 0, Some(FOLDER));
            })
        });
        pane.key(cx, &typed[..1].replace(' ', "space"));
        pane.feed(cx, typed);
        pane.key(cx, "enter");
        cx.update(|cx| {
            pane.terminal.update(cx, |terminal, _| {
                let mut term = terminal.term.lock();
                let mut parser = Processor::<StdSyncHandler>::new();
                parser.advance(&mut *term, b"\r\n");
                let now = crate::marks::now();
                crate::marks::command_started(&mut term, now);
                crate::marks::command_ended(&mut term, Some(0), now + 20);
                parser.advance(&mut *term, PROMPT.as_bytes());
                crate::marks::tag(&mut term, 0, Some(FOLDER));
            })
        });
        pane.key(cx, "l");
        assert!(pane.cache.own().runs().is_empty(), "{tag}: {:?}", pane.cache.own().runs());
    }
}

#[gpui_kit::test]
fn nothing_is_noted_while_hints_are_off(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, "off", &lines(), "");
    cx.update(|cx| {
        pane.view.update(cx, |view, _| view.suggest = false);
        pane.terminal.update(cx, |terminal, _| {
            crate::marks::tag(&mut terminal.term.lock(), 0, Some(FOLDER));
        })
    });
    pane.key(cx, "g");
    pane.feed(cx, "git status");
    pane.key(cx, "enter");
    cx.update(|cx| {
        pane.terminal.update(cx, |terminal, _| {
            let mut term = terminal.term.lock();
            let now = crate::marks::now();
            crate::marks::command_started(&mut term, now);
            crate::marks::command_ended(&mut term, Some(0), now + 20);
        })
    });
    pane.key(cx, "l");
    assert!(pane.cache.own().runs().is_empty(), "the setting that turns hints off turns the learning off too");
    assert!(pane.area(cx).is_none(), "and nothing is drawn");
}
