//! The list of the windows that a person may choose from, over the fake Windows: what is offered is what a look would be made of and nothing else, it is told in points, it is short and safe
//! to say, and nothing is read inside a window to make it.

use super::backend::{Backend, Hwnd, Monitor, Process, Rect, WindowFacts};
use super::fake_tests::{Fake, OTHER, OWN_PID, WINDOW, mail_token, program, window_facts, window_token};
use super::offer::{Choice, MOST_LOOKED_AT, choices};
use std::cell::Cell;

const MOST: usize = 13;

fn offered(fake: &Fake) -> Vec<Choice> {
    choices(fake, MOST).expect("a list is made")
}

fn tokens(found: &[Choice]) -> Vec<String> {
    found.iter().map(|choice| choice.token.clone()).collect()
}

#[test]
fn the_windows_of_the_screen_are_offered_front_to_back_and_told_as_a_person_reads_them() {
    let mut fake = Fake::new();
    let found = offered(&fake);
    assert_eq!(tokens(&found), [window_token(), mail_token()]);
    let notes = &found[0];
    assert_eq!((notes.hwnd, notes.window.id), (WINDOW as u32, WINDOW as u32));
    assert_eq!((notes.window.app.as_str(), notes.window.title.as_str(), notes.window.pid), ("notes", "Notes", 2000));
    assert_eq!((notes.window.x, notes.window.y, notes.window.width, notes.window.height), (100.0, 100.0, 800.0, 600.0), "a scale of 100 percent: a point is a pixel");
    assert_eq!((notes.window.layer, notes.window.alpha), (0, 1.0));
    assert_eq!(found[1].window.app, "mail");

    // The one in front is the first, and a number that the system lists and that is no window now is passed over.
    fake.raise(OTHER);
    fake.ghosts = vec![0x999];
    assert_eq!(tokens(&offered(&fake)), [mail_token(), window_token()]);
}

#[test]
fn a_window_on_a_monitor_of_another_scale_is_told_in_its_own_points() {
    let mut fake = Fake::new();
    fake.monitors = vec![Monitor { id: 1, rect: Rect::new(0, 0, 3840, 2160), dpi: 192 }];
    fake.window_mut(WINDOW).dpi = 192;
    fake.window_mut(WINDOW).rect = Rect::new(200, 200, 1600, 1200);
    let found = offered(&fake);
    let notes = &found[0];
    assert_eq!((notes.window.x, notes.window.y, notes.window.width, notes.window.height), (100.0, 100.0, 800.0, 600.0), "twice the pixels are the same points");
}

#[test]
fn a_window_that_a_look_would_refuse_end_or_hold_is_not_offered() {
    type Change = fn(&mut Fake);
    let changes: [(&str, Change); 24] = [
        ("minimized", |fake| fake.window_mut(WINDOW).minimized = true),
        ("hidden", |fake| fake.window_mut(WINDOW).visible = false),
        ("on another desktop", |fake| fake.window_mut(WINDOW).cloaked = true),
        ("asked not to be captured", |fake| fake.window_mut(WINDOW).capture_blocked = true),
        ("part of another window", |fake| fake.window_mut(WINDOW).root = OTHER),
        ("no title but what cannot be seen", |fake| fake.window_mut(WINDOW).title = " \u{200b}\n\t ".into()),
        ("the desktop", |fake| fake.window_mut(WINDOW).class = "Progman".into()),
        ("the taskbar", |fake| fake.window_mut(WINDOW).class = "shell_traywnd".into()),
        ("on no monitor", |fake| fake.window_mut(WINDOW).rect = Rect::new(5000, 5000, 800, 600)),
        ("of a scale that is not believed", |fake| fake.window_mut(WINDOW).dpi = 0),
        ("too small to be meant", |fake| fake.window_mut(WINDOW).rect = Rect::new(100, 100, 90, 50)),
        ("a prompt for a password", |fake| fake.window_mut(WINDOW).class = "Credential Dialog Xaml Host".into()),
        ("of a program that has more rights", |fake| fake.program_mut(2000).elevated = true),
        ("of a protected program", |fake| fake.program_mut(2000).protected = true),
        ("of another person", |fake| fake.program_mut(2000).same_user = false),
        ("of another session", |fake| fake.program_mut(2000).same_session = false),
        ("of a prompt of the system", |fake| fake.program_mut(2000).image = "Consent.EXE".into()),
        ("of a program that has no name", |fake| fake.program_mut(2000).image = String::new()),
        ("of a program that Windows will not say of", |fake| {
            fake.programs.insert(2000, Process::Denied);
        }),
        ("of a program that is gone", |fake| {
            fake.programs.remove(&2000);
        }),
        ("of the program that runs Cursio, by its file", |fake| fake.program_mut(2000).image = "C:\\Apps\\Cursio\\Cursio.EXE".into()),
        ("of the program that runs Cursio, by its number", |fake| fake.window_mut(WINDOW).pid = OWN_PID),
        ("with no number of its own", |fake| fake.window_mut(WINDOW).hwnd = 0),
        ("with a number that does not fit the strip", |fake| {
            let window = fake.window_mut(WINDOW);
            window.hwnd = 0x1_0000_0100;
            window.root = 0x1_0000_0100;
        }),
    ];
    for (what, change) in changes {
        let mut fake = Fake::new();
        change(&mut fake);
        assert_eq!(tokens(&offered(&fake)), [mail_token()], "{what}: only the other window is offered");
    }
}

#[test]
fn a_screen_that_is_not_the_persons_to_look_at_gives_no_list_and_says_why() {
    type Change = fn(&mut Fake);
    let changes: [(&str, Change, &str); 4] = [
        ("locked", |fake| fake.calm = false, "locked"),
        ("not counted in the real pixels", |fake| fake.aware = false, "real pixels"),
        ("monitors that lie over each other", |fake| fake.monitors.push(Monitor { id: 2, rect: Rect::new(960, 0, 1920, 1080), dpi: 96 }), "monitors"),
        ("nothing wired", |fake| fake.wired = false, "no Windows backend"),
    ];
    for (what, change, said) in changes {
        let mut fake = Fake::new();
        change(&mut fake);
        let why = choices(&fake, MOST).expect_err("no list is made");
        assert!(why.contains(said), "{what}: {why}");
    }
}

#[test]
fn window_control_is_not_offered_on_a_pc_yet() {
    // The switch is a constant, and its flip is its own change, made after a look at a real desktop (`attended_win::OFFERED`): the change that flips it says so here as well.
    assert!(!std::hint::black_box(super::OFFERED));
}

/// `n` windows of one program that are not shown.
fn crowd(n: u32) -> Vec<WindowFacts> {
    (0..n).map(|at| WindowFacts { visible: false, ..window_facts(0x1000 + Hwnd::from(at), 2200, 100 + at, "HiddenWindow", "Hidden", Rect::new(0, 0, 400, 300)) }).collect()
}

#[test]
fn no_more_windows_than_are_asked_for_are_offered_and_a_crowd_of_windows_that_are_not_shown_is_not_all_asked_of() {
    // A crowd of windows that are not shown, in front of the two that are: the list does not look past as many windows as it is told to.
    let mut fake = Fake::new();
    fake.programs.insert(2200, Process::Alive(program(2200, 7000, "hidden.exe")));
    let shown = std::mem::take(&mut fake.windows);
    fake.windows = crowd(600).into_iter().chain(shown).collect();
    assert!(offered(&fake).is_empty(), "the two that are shown are behind more windows than are looked at");

    // With the crowd behind them they are found; no program of a window that is not shown is asked of, and no more windows are looked at than the bound.
    let mut fake = Fake::new();
    fake.programs.insert(2200, Process::Alive(program(2200, 7000, "hidden.exe")));
    fake.windows.extend(crowd(600));
    let counting = Counting { fake: &fake, windows: Cell::new(0), programs: Cell::new(0) };
    assert_eq!(tokens(&choices(&counting, MOST).expect("a list")), [window_token(), mail_token()]);
    assert_eq!(counting.programs.get(), 2 * 2, "a program is asked of for each of the two that are shown, to name it and again by the look that vouches for it");
    assert_eq!(counting.windows.get(), MOST_LOOKED_AT + 2, "the windows that are looked at are as many as the bound, and the two that are offered are asked of once more");

    // At most as many as are asked for, from the front.
    assert_eq!(tokens(&choices(&fake, 1).expect("a list")), [window_token()]);
    assert!(choices(&fake, 0).expect("a list").is_empty());
}

#[test]
fn nothing_is_read_inside_a_window_done_in_one_or_drawn_to_make_the_list() {
    let fake = Fake::new();
    assert_eq!(offered(&fake).len(), 2);
    assert_eq!((fake.reads, fake.asked.len(), fake.done.len(), fake.lights.len()), (0, 0, 0, 0), "no tree was read, no element was called, no frame was shown");
}

#[test]
fn a_title_is_made_safe_to_say_and_short() {
    let mut fake = Fake::new();
    fake.window_mut(WINDOW).title = "  Notes\u{202e}live\n\tnow  ".into();
    let told = offered(&fake)[0].window.title.clone();
    assert_eq!(told, "Noteslive  now", "no mark that makes text run backwards, no line break, none of the space around it");

    fake.window_mut(WINDOW).title = "x".repeat(300);
    let told = offered(&fake)[0].window.title.clone();
    assert_eq!(told.chars().count(), 120);
}

/// The fake as the list asks of it, with a count of the windows and of the programs that it was asked of.
struct Counting<'a> {
    fake: &'a Fake,
    windows: Cell<usize>,
    programs: Cell<usize>,
}

impl Backend for Counting<'_> {
    fn wired(&self) -> bool {
        self.fake.wired()
    }

    fn input_desktop_is_default(&self) -> bool {
        self.fake.input_desktop_is_default()
    }

    fn own_pid(&self) -> u32 {
        self.fake.own_pid()
    }

    fn dpi_aware(&self) -> bool {
        self.fake.dpi_aware()
    }

    fn monitors(&self) -> Vec<Monitor> {
        self.fake.monitors()
    }

    fn window(&self, hwnd: Hwnd) -> Option<WindowFacts> {
        self.windows.set(self.windows.get() + 1);
        self.fake.window(hwnd)
    }

    fn process(&self, pid: u32) -> Process {
        self.programs.set(self.programs.get() + 1);
        self.fake.process(pid)
    }

    fn top_levels(&self) -> Vec<Hwnd> {
        self.fake.top_levels()
    }
}
