//! What a golden picture takes from the machine it is drawn on, and no longer does (b625).
//!
//! A golden picture is compared with one that was drawn on another day, perhaps on another Mac mini. Two things of the machine were in it, and neither is the app's:
//!
//! * THE HEIGHT. A window asks for a size and AppKit gives it at most the visible part of the screen: 1055 points tall on the 1920 x 1080 mini the baselines were drawn on
//!   (the menu bar took 25), 1415 on a mini with a 2560 x 1440 monitor. A scene that says `resize 884 1250` drew 1055 tall once and 1250 now, and thirteen pictures failed
//!   by size. In a golden run the `resize` step asks for what that screen allowed (`golden_size`), so the picture is the same size on every screen. Only the HEIGHT is cut:
//!   AppKit never held a width (`golden_program_icons_strip_rest` is 2400 points wide in its baseline, on a 1920 point screen).
//! * THE POINTER. GPUI asks the platform where the real pointer is when a window is made and again at every `Window::bounds_changed`: when its size changes (and when it moves
//!   or comes to the front). So the pointer of a run was wherever the machine's own stood, and it came back there some steps after every `resize`, at no time that a script
//!   can wait for: a hover that a scene says (`hover X Y`) was taken away, and a pane's buttons, which a hover over the pane lights, were lit or not by where the Mac's own
//!   pointer was (107 of 655 pictures in 60 scenes drawn before any pointer step carry them lit in their baselines). The Mac that drew the baselines had its pointer at one
//!   place on its screen, and the windows opened at one place, so that every read of the pointer gave the same point of the window: `HOME`, in the window's own points.
//!   A golden run has a pointer of its own, `Pointer`, that does what that Mac's did and nothing else: it stands at `HOME` when the window is made and whenever the window's
//!   size changes, and a step that moves it on purpose (`hover`, `click`, `ctl` ...: `moves_the_pointer`) puts it where the script says until the next size change. Real events
//!   no longer matter: before each step the pointer is put back with one move when GPUI has it elsewhere.
//!   A move is an input, and GPUI says the mouse was the last input after it, which takes the ring off the field (`field::ring_shown` wants the keyboard) in every picture that is
//!   drawn after a `key`. GPUI shows no hover while the keyboard was the last input, so the pointer cannot be seen then and `sends` sends nothing.
//!   `CURSIO_GOLDEN_POINTER=only` gives no pointer to a picture that no scene hovers (it starts outside every window): every baseline that carries `HOME`'s hover must then be
//!   drawn again, so it is asked for and is not the default. `CURSIO_GOLDEN_POINTER=X,Y` moves `HOME` (an experiment). `CURSIO_GOLDEN_TRACE=FILE` appends one line for each step
//!   (the step, where GPUI has the pointer, the size of the window, what was put back): who moved the pointer, when a picture shows a hover that nobody said.
//!
//! Only a golden run (`CURSIO_GOLDEN`, as `widgets::deterministic_clock` reads it) is held to either; every other scripted run keeps what it had.

/// The tallest window a golden run asks for: the visible height of the 1920 x 1080 screen that drew the baselines (`golden_picture_viewer-*` is 1055 tall).
pub const MAX_HEIGHT: f32 = 1055.0;

/// Where a golden run of the `Only` mode keeps the pointer until the script moves it: far outside any window, so that no element is hovered.
const NOWHERE: (f32, f32) = (-1000.0, -1000.0);

/// Where the pointer stood, in the window's own points, on the Mac that drew the baselines. Read back from them: the head of a pane is lit in the baselines of a window 700 points wide
/// (its pane ends at 688) and not in the one of 560 (it ends at 548), so x is between the two; 600 draws all 70 pictures of the nine scenes that tell it as their baselines are, and 480
/// drew three of them (`golden_header_split_560-dark`, `golden_chat_docks_worst_520-*`) with a lit head that the baselines do not have. The baselines approved after the monitor was
/// attached to the Mac mini (2026-11-01 20:07) were drawn with the screen's own pointer, which stood at (492, 724) of the window: a scene that cares says where the pointer is (`hover`).
pub const HOME: (f32, f32) = (600.0, 195.0);

/// Whether this run draws golden pictures: `CURSIO_GOLDEN` set and not `0`.
pub fn golden_run() -> bool {
    std::env::var_os("CURSIO_GOLDEN").is_some_and(|value| !value.is_empty() && value != "0")
}

/// The size a `resize` step asks the window for: in a golden run no taller than `MAX_HEIGHT`, otherwise as the script said.
pub fn golden_size(golden: bool, width: f32, height: f32) -> (f32, f32) {
    if golden { (width, height.min(MAX_HEIGHT)) } else { (width, height) }
}

/// Where a golden run's pointer stands when the window is made and whenever its size changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    /// Where it stood on the Mac of the baselines.
    At((f32, f32)),
    /// Outside every window, so that no element is hovered.
    Outside,
}

/// The start of this run: `CURSIO_GOLDEN_POINTER` says `only` for `Outside` or `X,Y` for another place than `HOME`; anything else is `HOME`.
pub fn pointer_start() -> Start {
    parse_start(std::env::var("CURSIO_GOLDEN_POINTER").ok().as_deref())
}

fn parse_start(word: Option<&str>) -> Start {
    let word = word.map(str::trim).unwrap_or("");
    if word == "only" {
        return Start::Outside;
    }
    let numbers: Vec<f32> = word.split(',').filter_map(|part| part.trim().parse().ok()).collect();
    match numbers[..] {
        [x, y] => Start::At((x, y)),
        _ => Start::At(HOME),
    }
}

/// Where the window's pointer is to be put back to, or `None` when there is nothing to do: it is where the run means it to be, or neither that place nor the pointer is over the
/// window (nothing shows the difference, and a move that nobody asked for is not sent). `window` is the size of the window in points.
pub fn put_back(now: (f32, f32), scripted: (f32, f32), window: (f32, f32)) -> Option<(f32, f32)> {
    if now == scripted {
        return None;
    }
    let over = |(x, y): (f32, f32)| x >= 0.0 && y >= 0.0 && x < window.0 && y < window.1;
    (over(now) || over(scripted)).then_some(scripted)
}

/// Whether the move that puts the pointer back is sent. Not while the keyboard was the last input: the move would make the mouse the last input (GPUI sets it from the event) and take
/// the ring off the field, and with the keyboard as the last input GPUI shows no hover, so the pointer is not seen. Not while a drag is held either: a move with no button lets it go.
pub fn sends(back: Option<(f32, f32)>, keyboard: bool, dragging: bool) -> Option<(f32, f32)> {
    back.filter(|_| !keyboard && !dragging)
}

/// Whether a step moves the pointer on purpose: the steps whose arms of the harness send a mouse event to the window (a move, a press, a wheel). The pointer as such a step leaves it is
/// the script's place. A step that is not named here never is: a machine's move that lands during `wait` or `theme` is not taken for the script's, and a step that is missed from this
/// list errs towards the old pointer, `HOME`, never towards a pointer that nobody put. A test reads the harness's own source and fails for a step that sends a mouse event and is
/// not named here (`ctlr`, `ctlm` and `rclick` were once left out: the menu that a right click opened lost the pointer that opened it).
pub fn moves_the_pointer(command: &str) -> bool {
    matches!(
        command,
        "hover" | "click" | "rclick" | "dclick" | "tap" | "drag" | "hold" | "scroll" | "scrollpx" | "swipepx" | "scrollbench" | "ctl" | "tapctl" | "ctlr" | "ctlm" | "ctlhover"
            | "ctldrag" | "ctld" | "ctlscroll" | "ctlinto" | "ctlhold" | "ctlup" | "point" | "quick"
    )
}

/// The pointer of a golden run: where the script put it, and `start` until it has and again after every change of the window's size.
pub struct Pointer {
    /// Where the pointer stands when the window is made and whenever the window's size changes: what the platform's read gave on the Mac of the baselines.
    start: (f32, f32),
    /// Where the run means the pointer to be now.
    scripted: (f32, f32),
    /// The size of the window as the last step began: a change is GPUI having read the platform's pointer again.
    size: Option<(f32, f32)>,
    /// The step that ran last moved the pointer on purpose.
    moved: bool,
}

impl Pointer {
    pub fn new(start: Start) -> Self {
        let start = match start {
            Start::At(at) => at,
            Start::Outside => NOWHERE,
        };
        Self { start, scripted: start, size: None, moved: false }
    }

    /// Called before each step runs, with the window's pointer as GPUI has it NOW and the window's size: the place to move it to, if it must go back. `command` is the step that is
    /// about to run. What the step before did is settled here: a step that moves the pointer on purpose left it at the script's place; a change of the window's size is the platform's
    /// read (the machine's pointer is in `now`), and the place is `start` again, as it was on the Mac of the baselines; anything else the machine did is undone by the move.
    pub fn begin(&mut self, command: &str, now: (f32, f32), window: (f32, f32)) -> Option<(f32, f32)> {
        if self.moved {
            self.scripted = now;
        }
        if self.size.is_some_and(|size| size != window) {
            self.scripted = self.start;
        }
        self.size = Some(window);
        self.moved = moves_the_pointer(command);
        put_back(now, self.scripted, window)
    }

    /// Where the run means the pointer to be now (for the trace).
    pub fn place(&self) -> (f32, f32) {
        self.scripted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f32, f32) = (1320.0, 836.0);
    /// Where a mini with a monitor has the real pointer, in the window's points (the trace of `golden_dsh_tools_unreached`: 492 across and 724 down, at every size of the window).
    const MACHINE: (f32, f32) = (492.0, 724.0);

    #[test]
    fn a_golden_run_asks_for_no_more_height_than_the_screen_of_the_baselines_gave() {
        assert_eq!(golden_size(true, 884.0, 1250.0), (884.0, 1055.0), "a picture viewer asked for 1250 and its baseline is 1055 tall");
        assert_eq!(golden_size(true, 1000.0, 1500.0), (1000.0, 1055.0));
        assert_eq!(golden_size(true, 1320.0, 836.0), (1320.0, 836.0), "a window that fits is left alone");
        assert_eq!(golden_size(true, 1000.0, 1055.0), (1000.0, 1055.0), "the limit itself is allowed");
    }

    #[test]
    fn the_width_is_never_cut() {
        assert_eq!(golden_size(true, 2400.0, 480.0), (2400.0, 480.0), "golden_program_icons_strip_rest is 2400 wide in its baseline, drawn on a 1920 point screen");
        assert_eq!(golden_size(true, 3000.0, 2000.0), (3000.0, 1055.0));
    }

    #[test]
    fn only_a_golden_run_is_held_to_it() {
        assert_eq!(golden_size(false, 884.0, 1250.0), (884.0, 1250.0));
        assert_eq!(golden_size(false, 2400.0, 1500.0), (2400.0, 1500.0));
    }

    #[test]
    fn the_pointer_is_put_back_only_when_it_shows() {
        assert_eq!(put_back((10.0, 10.0), (10.0, 10.0), WINDOW), None, "where the run means it");
        assert_eq!(put_back((600.0, 200.0), NOWHERE, WINDOW), Some(NOWHERE), "the machine's pointer is over the window and the run's is not");
        assert_eq!(put_back((-300.0, 450.0), (100.0, 50.0), WINDOW), Some((100.0, 50.0)), "the script hovered and the machine's pointer is away: the hover came back");
        assert_eq!(put_back((-300.0, 450.0), NOWHERE, WINDOW), None, "both are outside: nothing differs, no move is sent");
        assert_eq!(put_back((1320.0, 100.0), NOWHERE, WINDOW), None, "the right edge is outside");
        assert_eq!(put_back((0.0, 0.0), NOWHERE, WINDOW), Some(NOWHERE), "the top left corner is inside");
    }

    #[test]
    fn a_move_that_puts_the_pointer_back_is_not_sent_while_the_keyboard_was_the_last_input() {
        let back = Some((10.0, 10.0));
        assert_eq!(sends(back, true, false), None, "a move makes the mouse the last input: the ring of the field goes out of a picture drawn after a key, and no hover shows after a key anyway");
        assert_eq!(sends(back, false, false), back, "after a click or a hover the move is sent");
        assert_eq!(sends(back, false, true), None, "a held drag has its button down and a move with none lets it go");
        assert_eq!(sends(None, false, false), None, "nothing to put back");
    }

    #[test]
    fn the_start_is_home_unless_the_word_says_otherwise() {
        assert_eq!(parse_start(None), Start::At(HOME));
        assert_eq!(parse_start(Some("")), Start::At(HOME));
        assert_eq!(parse_start(Some("only")), Start::Outside);
        assert_eq!(parse_start(Some(" only ")), Start::Outside);
        assert_eq!(parse_start(Some("300,120")), Start::At((300.0, 120.0)));
        assert_eq!(parse_start(Some("300, 120.5")), Start::At((300.0, 120.5)));
        assert_eq!(parse_start(Some("300")), Start::At(HOME), "one number is no place");
        assert_eq!(parse_start(Some("x,y")), Start::At(HOME), "words that are not numbers are no place");
    }

    #[test]
    fn the_steps_that_move_the_pointer_are_the_mouse_steps_and_no_other() {
        for step in ["hover", "click", "rclick", "dclick", "tap", "tapctl", "ctl", "ctlr", "ctlm", "ctlinto", "ctlhover", "drag", "hold", "scroll", "scrollpx", "point"] {
            assert!(moves_the_pointer(step), "{step}");
        }
        for step in ["resize", "wait", "wait_for", "frame", "render", "theme", "type", "key", "chatstart", "describe", "quit", "railhover", "active"] {
            assert!(!moves_the_pointer(step), "{step}");
        }
    }

    /// The steps of the harness that send a mouse event to the window, read from the harness itself: an arm of its `match command` whose body calls a `mouse_*` helper or sends a mouse
    /// or wheel input. The steps that drive the rail's own window (`rail*`) do not touch the window's pointer.
    fn steps_that_send_a_mouse_event(source: &str) -> Vec<String> {
        const SENDS: [&str; 8] = [
            "mouse_click(", "mouse_tap(", "mouse_drag(", "mouse_press_release(", "PlatformInput::MouseMove", "PlatformInput::MouseDown", "PlatformInput::MouseUp", "PlatformInput::Scroll(",
        ];
        let from = source.find("            match command {\n").expect("the harness has no `match command` where it was");
        let (mut found, mut names, mut sends) = (Vec::new(), Vec::<String>::new(), false);
        for line in source[from..].lines().skip(1) {
            // The arms stand at 16 spaces; the match ends with a closing brace at 12.
            if line.starts_with("            }") {
                break;
            }
            let text = line.trim_start();
            if line.len() - text.len() == 16 && text.starts_with('"') && text.contains("=>") {
                if sends {
                    found.append(&mut names);
                }
                names = text.split("=>").next().unwrap_or("").split('|').filter_map(|part| Some(part.trim().strip_prefix('"')?.split('"').next()?.to_string())).collect();
                sends = false;
            }
            sends |= SENDS.iter().any(|call| text.contains(call));
        }
        if sends {
            found.append(&mut names);
        }
        found
    }

    #[test]
    fn every_step_of_the_harness_that_sends_a_mouse_event_is_named_in_the_list() {
        let found = steps_that_send_a_mouse_event(include_str!("../harness.rs"));
        for step in ["click", "tap", "drag", "hover", "ctl", "ctlr"] {
            assert!(found.iter().any(|name| name == step), "the reading of the harness does not find `{step}` (found {found:?}): the test reads nothing");
        }
        let missing: Vec<&String> = found.iter().filter(|name| !name.starts_with("rail") && !moves_the_pointer(name)).collect();
        assert!(missing.is_empty(), "steps that send a mouse event and are not in `moves_the_pointer`: {missing:?}; a golden run would take their pointer for the machine's and put it back");
    }

    #[test]
    fn the_reading_of_the_harness_finds_a_new_step_that_is_not_in_the_list() {
        let source = "fn run() {\n            match command {\n                \"key\" => {\n                    window.dispatch_event(PlatformInput::KeyDown(x), cx);\n                }\n                #[cfg(feature = \"offscreen\")]\n                \"flick\" | \"ctlflick\" if x => {\n                    mouse_click(&window, cx, at).await;\n                }\n                \"wait\" => {}\n            }\n}\n";
        assert_eq!(steps_that_send_a_mouse_event(source), vec!["flick".to_string(), "ctlflick".to_string()]);
        assert!(!moves_the_pointer("flick"));
    }

    #[test]
    fn until_the_script_moves_the_pointer_it_stands_at_home_whatever_the_machine_has() {
        let mut pointer = Pointer::new(Start::At(HOME));
        // The window was made with the machine's pointer over it: before the first step it goes home.
        assert_eq!(pointer.begin("active", MACHINE, WINDOW), Some(HOME));
        assert_eq!(pointer.begin("wait_for", HOME, WINDOW), None, "it is home");
        // A machine whose pointer is outside the window and a home that is outside it too (a window 410 points wide): nothing differs.
        assert_eq!(Pointer::new(Start::At(HOME)).begin("render", (-40.0, 900.0), (410.0, 700.0)), None);
    }

    #[test]
    fn a_read_of_the_machines_pointer_that_lands_during_a_step_that_moves_nothing_is_undone() {
        // The trace of `golden_extended_palette_off`: `resize 900 640`, then `type`, `wait_for`, `theme`, and at the second `type` the pointer was the machine's (492, 724).
        let mut pointer = Pointer::new(Start::At(HOME));
        assert_eq!(pointer.begin("active", MACHINE, WINDOW), Some(HOME));
        assert_eq!(pointer.begin("resize", HOME, WINDOW), None);
        assert_eq!(pointer.begin("type", HOME, WINDOW), None);
        assert_eq!(pointer.begin("theme", HOME, WINDOW), None);
        assert_eq!(pointer.begin("type", MACHINE, (900.0, 640.0)), Some(HOME), "the window changed its size: the pointer at (492, 724) is the machine's read, and home is inside the window");
        assert_eq!(pointer.begin("wait_for", HOME, (900.0, 640.0)), None);
        assert_eq!(pointer.begin("theme", HOME, (900.0, 640.0)), None);
        assert_eq!(pointer.begin("render", MACHINE, (900.0, 640.0)), Some(HOME), "`theme` moves nothing, so what stands at (492, 724) now is the machine's: put back");
    }

    #[test]
    fn what_the_script_put_is_kept_until_the_window_changes_its_size_and_then_the_pointer_is_home() {
        // The trace of `golden_dsh_tools_unreached`: `tapctl` moves the pointer to the chip, `resize 410 700` makes GPUI read the machine's pointer, which on the Mac of the baselines
        // was home, outside a window that narrow: the hover of the tap is gone in the baseline.
        let mut pointer = Pointer::new(Start::At(HOME));
        assert_eq!(pointer.begin("tapctl", HOME, (1000.0, 700.0)), None);
        assert_eq!(pointer.begin("wait", (150.0, 431.0), (1000.0, 700.0)), None, "the tap moved it to the chip: that is the script's place");
        assert_eq!(pointer.begin("render", (150.0, 431.0), (1000.0, 700.0)), None);
        assert_eq!(pointer.begin("resize", (150.0, 431.0), (1000.0, 700.0)), None);
        assert_eq!(pointer.begin("wait", (150.0, 431.0), (1000.0, 700.0)), None, "AppKit has not told the window its new size yet: nothing has changed");
        // The size changes: the machine's pointer (492, 724) is read, outside a window 410 across, and so is home: nothing is put back and no hover is left.
        assert_eq!(pointer.begin("render", MACHINE, (410.0, 700.0)), None);
        assert_eq!(pointer.place(), HOME);
        // In a window that is wide enough the pointer goes home.
        assert_eq!(pointer.begin("resize", MACHINE, (410.0, 700.0)), None);
        assert_eq!(pointer.begin("wait", MACHINE, (900.0, 600.0)), Some(HOME));
    }

    #[test]
    fn a_hover_of_the_script_survives_every_step_that_is_not_a_change_of_size() {
        let mut pointer = Pointer::new(Start::At(HOME));
        assert_eq!(pointer.begin("resize", HOME, WINDOW), None);
        assert_eq!(pointer.begin("hover", HOME, WINDOW), None);
        // `hover 100 50` moved it: where it stands is the script's place, and the machine takes it away during the wait.
        assert_eq!(pointer.begin("wait", (100.0, 50.0), WINDOW), None);
        assert_eq!(pointer.begin("render", MACHINE, WINDOW), Some((100.0, 50.0)), "put back where the script hovered");
        assert_eq!(pointer.begin("theme", (100.0, 50.0), WINDOW), None);
        assert_eq!(pointer.begin("render", (100.0, 50.0), WINDOW), None);
        // A second hover, by a click this time, replaces the first.
        assert_eq!(pointer.begin("click", (100.0, 50.0), WINDOW), None);
        assert_eq!(pointer.begin("render", (700.0, 300.0), WINDOW), None, "the click moved it to (700, 300)");
        assert_eq!(pointer.begin("render", MACHINE, WINDOW), Some((700.0, 300.0)));
    }

    #[test]
    fn a_put_back_that_was_not_sent_is_asked_for_again() {
        let mut pointer = Pointer::new(Start::At(HOME));
        assert_eq!(pointer.begin("hover", HOME, WINDOW), None);
        assert_eq!(pointer.begin("key", (50.0, 60.0), WINDOW), None);
        // The machine moved it and `key` is no step that moves it: the place is the script's, and the keyboard was the last input, so nothing is sent (`sends`).
        assert_eq!(pointer.begin("wait", (700.0, 400.0), WINDOW), Some((50.0, 60.0)));
        assert_eq!(pointer.begin("render", (700.0, 400.0), WINDOW), Some((50.0, 60.0)), "asked for again at the next step");
    }

    #[test]
    fn in_the_only_mode_the_pointer_starts_outside_and_no_hover_is_left_to_the_machine() {
        let mut pointer = Pointer::new(Start::Outside);
        // The window was made with the machine's pointer over it: before the first step it goes outside.
        assert_eq!(pointer.begin("resize", (600.0, 195.0), WINDOW), Some(NOWHERE));
        // `hover 100 50` is the script's own: the pointer as it stands is the script's place.
        assert_eq!(pointer.begin("hover", NOWHERE, WINDOW), None);
        assert_eq!(pointer.begin("wait", (100.0, 50.0), WINDOW), None);
        assert_eq!(pointer.begin("render", (-40.0, 900.0), WINDOW), Some((100.0, 50.0)), "the platform read the pointer, away from the hover");
        // The window changes its size: the machine's pointer is read and `start` is outside again.
        assert_eq!(pointer.begin("render", (100.0, 50.0), (700.0, 700.0)), Some(NOWHERE));
    }
}
