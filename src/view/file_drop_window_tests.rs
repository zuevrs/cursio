//! A file let go on a pane as a window gets it. The system tells a window of files carried over it by the drag alone (`FileDropEvent`), never by
//! a move of the pointer, and a key pressed just before leaves the window in keyboard mode, where no element is hovered, and a drop is taken by
//! the hovered element only: the file was let go on nothing, and nothing happened (`file_drag`). A drop is made here as the system makes it:
//! each of its three events is one turn of the window's loop, with the frame drawn in between.
use super::ground_window_tests::Pane;
use super::*;
use gpui_kit::{FileDropEvent, Keystroke, Modifiers, PlatformInput, TestAppContext};

impl Pane {
    /// The middle of the pane's text, where a person lets a file go.
    fn middle(&self, cx: &mut TestAppContext) -> Point<Pixels> {
        cx.update(|cx| self.view.read(cx).geometry.bounds.center())
    }

    /// A key goes down in the window as the system hands it over, so the window takes note of what came last.
    fn key_goes_down(&self, cx: &mut TestAppContext, key: &'static str) {
        let event = KeyDownEvent { keystroke: Keystroke::parse(key).expect("a keystroke"), is_held: false, prefer_character_input: false };
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(PlatformInput::KeyDown(event), cx);
        })
        .expect("the window is open");
        self.draw(cx);
    }

    /// The pointer moves to a place in the window, with no button down.
    fn move_to(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }), cx);
        })
        .expect("the window is open");
        self.draw(cx);
    }

    /// Whether the window takes the last thing that came to it for a key.
    fn keyboard_was_last(&self, cx: &mut TestAppContext) -> bool {
        cx.update_window(self.handle, |_, window, _| window.last_input_was_keyboard()).expect("the window is open")
    }

    /// A file is carried over the pane and let go: entered, still over it, let go.
    fn let_go(&self, cx: &mut TestAppContext, at: Point<Pixels>, path: &std::path::Path) {
        let paths = ExternalPaths(vec![path.to_path_buf()].into());
        for event in [FileDropEvent::Entered { position: at, paths }, FileDropEvent::Pending { position: at }, FileDropEvent::Submit { position: at }] {
            cx.update_window(self.handle, |_, window, cx| {
                window.dispatch_event(PlatformInput::FileDrop(event), cx);
            })
            .expect("the window is open");
            self.draw(cx);
        }
    }

    /// Everything the pane was asked to send, as one text.
    fn sent(&self, cx: &mut TestAppContext) -> String {
        cx.update(|cx| {
            let bytes: Vec<u8> = self.terminal.read(cx).written_bytes().concat();
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }
}

fn a_file() -> std::path::PathBuf {
    std::env::temp_dir().join("cursio-drop-on-a-pane").join("plain.txt")
}

#[gpui_kit::test]
fn a_file_let_go_on_a_pane_after_the_pointer_moved_is_typed_there(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 121, false);
    let at = pane.middle(cx);
    pane.move_to(cx, at);
    assert!(!pane.keyboard_was_last(cx));
    pane.let_go(cx, at, &a_file());
    let typed = pane.sent(cx);
    assert!(typed.contains("plain.txt"), "the name of the file is typed where it was let go: {typed:?}");
}

#[gpui_kit::test]
fn a_file_let_go_on_a_pane_right_after_a_key_is_typed_there_as_well(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 122, false);
    let at = pane.middle(cx);
    pane.key_goes_down(cx, "backspace");
    assert!(pane.keyboard_was_last(cx), "the last thing that came to the window was a key");
    let before = pane.sent(cx);
    pane.let_go(cx, at, &a_file());
    let typed = pane.sent(cx);
    let new = typed.strip_prefix(&before).unwrap_or(&typed);
    assert!(new.contains("plain.txt"), "the name of the file is typed where it was let go, the key before it or not: {new:?}");
    assert!(!pane.keyboard_was_last(cx), "files carried over the window are a pointer at work: the window is out of keyboard mode");
}

/// The pane is asked to run `words` in place of the login shell, as a shell of the menu of a new tab asks (`Terminal::program`), or none.
fn run_in_place_of_the_shell(pane: &Pane, cx: &mut TestAppContext, words: Option<&[&str]>) {
    cx.update(|cx| pane.terminal.update(cx, |terminal, _| terminal.program = words.map(|words| words.iter().map(|word| word.to_string()).collect())));
}

#[gpui_kit::test]
fn a_file_let_go_on_a_pane_is_typed_in_the_words_of_the_shell_the_pane_runs(cx: &mut TestAppContext) {
    // A name with a blank and a quote in it is where the shells' words differ: `'it'\''s mine.txt'` for the POSIX shells (fish among them), `'it''s mine.txt'` for PowerShell and `"it's mine.txt"` for `cmd`.
    let file = std::env::temp_dir().join("cursio-drop-on-a-pane").join("it's mine.txt");
    let pane = Pane::open(cx, 123, false);
    let at = pane.middle(cx);
    pane.move_to(cx, at);
    let typed_after_a_drop = |cx: &mut TestAppContext, program: Option<&[&str]>| {
        run_in_place_of_the_shell(&pane, cx, program);
        let before = pane.sent(cx);
        pane.let_go(cx, at, &file);
        let typed = pane.sent(cx);
        typed.strip_prefix(&before).unwrap_or(&typed).to_string()
    };
    let programs: [(&[&str], &str); 5] = [
        (&["fish"], r"it'\''s mine.txt'"),
        (&["/bin/zsh", "-l"], r"it'\''s mine.txt'"),
        (&[r"C:\Program Files\Git\bin\bash.exe", "--login", "-i"], r"it'\''s mine.txt'"),
        (&["pwsh", "-NoLogo"], "it''s mine.txt'"),
        (&[r"C:\Windows\System32\cmd.exe"], "it's mine.txt\""),
    ];
    for (program, spelling) in programs {
        let new = typed_after_a_drop(cx, Some(program));
        assert!(new.contains(spelling), "{program:?}: the name is spelt for the shell the pane runs: {new:?}");
    }
    // The login shell names no program, and an agent is no shell: the name is spelt for the shell that a new pane starts with.
    let default = crate::os_shell::typed_form().quote(&file.to_string_lossy()).expect("a name with no control character");
    let agent: &[&str] = &["claude"];
    for program in [None, Some(agent)] {
        let new = typed_after_a_drop(cx, program);
        assert!(new.contains(&default), "{program:?}: a pane that runs no shell is typed to as the default shell is: {new:?}");
    }
}
