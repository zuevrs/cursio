//! The offer to keep a corrected word as the window has it, from the press to the settings file (`Workspace::keep_term`, then `Shell::on_workspace`): the entry is written by the one door of the settings, a write that
//! cannot be made gives the offer back in the Thread that asked with the reason and with the file as it was, and the same press keeps the word, once, when the file can be written again. The settings file is a
//! scratch one for the whole of each test, so that nothing of the person's is written, and no agent runs.

use super::*;
use crate::testkit::scratch::Scratch;
use std::time::Duration;

/// The settings file is a scratch one for as long as this is held. Only a test that holds the window lock (a `scene` does) holds this, so that no other window test reads the file while it is another one.
struct TheFile {
    place: Scratch,
    before: Option<std::ffi::OsString>,
}

impl TheFile {
    fn held(label: &str, text: &str) -> TheFile {
        let place = Scratch::new(label);
        place.create();
        std::fs::write(place.path().join("config.toml"), text).expect("the settings file of the test");
        let before = std::env::var_os("CURSIO_CONFIG");
        // SAFETY: it is given back when this is dropped, before the test ends, and the only readers of the name in a window test are the window's own, which ask under the lock that the test holds.
        unsafe { std::env::set_var("CURSIO_CONFIG", place.path().join("config.toml")) };
        TheFile { place, before }
    }

    fn path(&self) -> std::path::PathBuf {
        self.place.path().join("config.toml")
    }

    /// What the file says now.
    fn text(&self) -> String {
        std::fs::read_to_string(self.path()).unwrap_or_default()
    }

    /// The folder lets nobody make a file in it, as a folder that another account owns does, and a writer of the settings is refused. Whether it is: a person that nothing refuses (an administrator) cannot be
    /// shown the failure, and the test leaves it.
    #[cfg(unix)]
    fn shut(&self) -> bool {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(self.place.path(), std::fs::Permissions::from_mode(0o500)).expect("the folder of the test");
        let probe = self.place.path().join("probe");
        let writable = std::fs::File::create(&probe).is_ok();
        let _ = std::fs::remove_file(&probe);
        !writable
    }

    /// The right to make a file in the folder is given back.
    #[cfg(unix)]
    fn opened(&self) {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(self.place.path(), std::fs::Permissions::from_mode(0o700)).expect("the folder of the test");
    }
}

impl Drop for TheFile {
    fn drop(&mut self) {
        match self.before.take() {
            // SAFETY: as in `held`.
            Some(path) => unsafe { std::env::set_var("CURSIO_CONFIG", path) },
            // SAFETY: as in `held`.
            None => unsafe { std::env::remove_var("CURSIO_CONFIG") },
        }
    }
}

/// The Thread of the scene has the words of a talk in its field, the person puts `курсио` right by hand as `Cursio`, and the offer to keep it stands over the field.
fn offered(cx: &mut TestAppContext, o: &Opened) {
    begin_a_talk(cx, o, "открой курсио");
    stop_listening(cx, o);
    hears(cx, o, Heard::Said("открой курсио".to_string()));
    assert_eq!(draft_of(cx, o, THREAD), "открой курсио ");
    o.handle
        .update(cx, |_, window, cx| {
            let chat = o.shell.read(cx).local().read(cx).voice_chat_to_stop(THREAD).expect("a Thread");
            let composer = chat.read(cx).composer.clone();
            composer.update(cx, |input, cx| {
                input.set_selected_range(13..25, cx);
                input.focus(window, cx);
            });
        })
        .expect("the window is open");
    cx.run_until_parked();
    cx.simulate_input(o.handle, "Cursio");
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(1500));
    cx.run_until_parked();
    assert_eq!(draft_of(cx, o, THREAD), "открой Cursio ");
    assert_eq!(offer_in(cx, o), Some(("курсио".to_string(), "Cursio".to_string())), "the correction is offered");
}

/// The press of `All projects` on the offer over the field of the Thread.
fn keep_for_all(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| {
        let chat = shell.local().read(cx).voice_chat_to_stop(THREAD).expect("a Thread");
        chat.update(cx, |chat, cx| chat.keep_term_for_test(true, window, cx));
    });
}

/// What the offer over the field of the Thread says: the words heard and the words to type.
fn offer_in(cx: &mut TestAppContext, o: &Opened) -> Option<(String, String)> {
    o.shell.read_with(cx, |shell, cx| {
        let chat = shell.local().read(cx).voice_chat_to_stop(THREAD).expect("a Thread");
        chat.read(cx).term_offer_for_test().map(|(heard, text, _, _)| (heard, text))
    })
}

/// Why the offer stands again, once an entry was not kept.
fn trouble_in(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_chat_to_stop(THREAD).expect("a Thread").read(cx).term_trouble_for_test())
}

/// The words that the Thread waits for an answer for after a press.
fn held_in(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_chat_to_stop(THREAD).expect("a Thread").read(cx).term_asked_for_test())
}

/// How many entries of corrected words the text of the file has.
fn entries_in(text: &str) -> usize {
    text.matches("[[voice_term]]").count()
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_corrected_word_that_the_settings_file_refused_comes_back_with_the_reason_and_the_same_press_keeps_it_once_when_the_folder_lets_it_be_written(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-term-refused");
    let o = scene(cx);
    let file = TheFile::held("shell-dictation-term-refused", "# my settings\n");
    offered(cx, &o);
    if !file.shut() {
        return;
    }
    keep_for_all(cx, &o);
    assert_eq!(file.text(), "# my settings\n", "nothing was written");
    assert_eq!(offer_in(cx, &o), Some(("курсио".to_string(), "Cursio".to_string())), "the offer is back in the Thread where the press was made");
    let why = trouble_in(cx, &o).expect("the Thread says why the word was not kept");
    assert!(why.contains("nothing was changed"), "{why}");
    assert_eq!((held_in(cx, &o), draft_of(cx, &o, THREAD)), (None, "открой Cursio ".to_string()), "the words are as the person left them, and the Thread waits for nothing");
    // Pressed again while the folder still refuses: the same answer, and still nothing in the file.
    keep_for_all(cx, &o);
    assert!(offer_in(cx, &o).is_some() && trouble_in(cx, &o).is_some());
    assert_eq!(file.text(), "# my settings\n");
    // The folder is put right, and the same press keeps the word, once. The card is gone, and what the person wrote in the file is still there.
    file.opened();
    keep_for_all(cx, &o);
    assert_eq!((offer_in(cx, &o), trouble_in(cx, &o), held_in(cx, &o)), (None, None, None));
    let text = file.text();
    assert!(text.starts_with("# my settings\n"), "{text}");
    assert_eq!(entries_in(&text), 1, "{text}");
    assert!(text.contains("heard = \"курсио\"") && text.contains("text = \"Cursio\""), "{text}");
}

#[gpui_kit::test]
fn an_entry_that_the_file_has_already_is_not_written_twice_and_the_offer_goes_without_a_complaint(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-term-kept");
    let o = scene(cx);
    let file = TheFile::held("shell-dictation-term-kept", "# my settings\n");
    offered(cx, &o);
    // Another hand kept the very same entry after the offer was made and before this window read the file again (Settings of another window, a text editor, another Cursio).
    let kept = "# my settings\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n";
    std::fs::write(file.path(), kept).expect("the file");
    keep_for_all(cx, &o);
    let text = file.text();
    assert_eq!(entries_in(&text), 1, "the same entry is not written beside the one that is there: {text}");
    assert!(text.starts_with("# my settings\n") && text.contains("text = \"Cursio\""), "{text}");
    assert_eq!((offer_in(cx, &o), trouble_in(cx, &o), held_in(cx, &o)), (None, None, None), "what was asked for is so");
}

#[gpui_kit::test]
fn an_entry_that_the_file_refuses_for_its_own_list_gives_the_offer_back_with_the_reason_and_the_file_as_it_was(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-term-conflict");
    let o = scene(cx);
    let file = TheFile::held("shell-dictation-term-conflict", "# my settings\n");
    offered(cx, &o);
    // The file has other words for the same words in the same place (kept by another hand since this window read it): the file says no, and the window does not know it yet.
    let other = "# my settings\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Other\"\n";
    std::fs::write(file.path(), other).expect("the file");
    keep_for_all(cx, &o);
    assert_eq!(file.text(), other, "nothing was written over what the file says");
    assert_eq!(offer_in(cx, &o), Some(("курсио".to_string(), "Cursio".to_string())), "the offer is back");
    let why = trouble_in(cx, &o).expect("and says why");
    assert!(why.contains("other words are kept for these words"), "{why}");
}
