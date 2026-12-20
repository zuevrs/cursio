//! Settings, Dictation: the block `Corrected words` (the `[[voice_term]]` tables): one line for each entry, a line that opens to change the words or take the entry out, what the file would refuse said
//! and not written, `Undo` for the last change, a search over the list, and the block where the page has its other rows and nowhere else. The window is told of the choices as it always is (a
//! `Pick`); no Thread is open, and no file is written but by the tests that say they ask the real writer, which write a scratch folder's own. What the settings file holds, which an `Undo` is
//! weighed against (`changed::settings_text`), is a text that the test keeps: the writer's answers change it as a save does, and another hand's writing changes it without telling the window.

use super::keyboard_page::touch;
use super::*;
use crate::config::voice_terms::{TermEdit, VoiceTerm};
use crate::settings_ui::changed;

const FILE: &str = r#"
[voice]
send_words = ["send"]

[[voice_term]]
heard = "курсио"
text = "Cursio"

[[voice_term]]
heard = "аппа"
text = "App"
project = "/w/app"

[[voice_term]]
heard = "open ai"
text = "OpenAI"
project = "/w/app"
machine = "box"
"#;

fn entry(heard: &str, text: &str, project: Option<&str>, machine: Option<&str>) -> VoiceTerm {
    VoiceTerm { heard: heard.into(), text: text.into(), project: project.map(str::to_string), machine: machine.map(str::to_string) }
}

fn first() -> VoiceTerm {
    entry("курсио", "Cursio", None, None)
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, search: Option<&str>, heard: Option<&str>, text: Option<&str>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_voice_term(search, heard, text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn opened(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Dictation, config);
    open_more(cx, handle, &view, dictation_page::MORE_ID);
    changed::set_test_file(Some(FILE.to_string()));
    (guard, handle, view)
}

/// The window is told the file's words, as it is when a change was written.
fn is_set(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// The writer takes `edit` (the real one, on the text that the window weighs an `Undo` against), and the window is told so before it is told the file's words, as the shell tells it after a save that
/// went through: the line and the `Undo` of the block are as the press said they would be only from then on.
fn taken(cx: &mut TestAppContext, view: &Entity<SettingsView>, edit: TermEdit) {
    let changes = Pick::VoiceTerm(edit).changes();
    let before = changed::settings_text();
    let after = crate::config_edit::apply(&before, &changes).expect("the writer takes what the window asked");
    changed::set_test_file(Some(after.clone()));
    cx.update(|cx| view.update(cx, |view, cx| view.saved(&before, &after, &changes, cx)));
}

/// The window is told the file's words as the shell tells them after a save: what the file holds now.
fn shown(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    is_set(cx, handle, view, &Config::parse(&changed::settings_text()).expect("the file reads"));
}

/// Another program, or another window, writes `edit` into the file: the window is not told (the shell takes the file up a moment later), and an `Undo` that is pressed before is weighed against the
/// file as it is.
fn by_another_hand(edit: TermEdit) {
    let after = crate::config_edit::apply(&changed::settings_text(), &Pick::VoiceTerm(edit).changes()).expect("the writer takes what another hand wrote");
    changed::set_test_file(Some(after));
}

/// The writer refuses what the window asked, and the window is told why, as the shell tells it.
fn refused(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, why: &str) {
    cx.update(|cx| view.update(cx, |view, cx| view.fail(why.to_string(), cx)));
    drawn(cx, handle);
}

/// The settings file of a test that uses the real writer: a scratch folder's own, for as long as this is held, so that nothing of a person's is written. Only a test that holds the lock of the windows
/// (`opened` takes it, and this is made after it) holds this, so that no other window test reads where the file is while it is this one's.
#[cfg(unix)]
struct Disk {
    place: crate::testkit::scratch::Scratch,
    before: Option<std::ffi::OsString>,
}

#[cfg(unix)]
impl Disk {
    fn held(label: &str, text: &str) -> Disk {
        let place = crate::testkit::scratch::Scratch::new(label);
        place.create();
        std::fs::write(place.path().join("config.toml"), text).expect("the settings file of the test");
        changed::set_test_file(Some(text.to_string()));
        let before = std::env::var_os("CURSIO_CONFIG");
        // SAFETY: it is given back when this is dropped, before the lock of the windows is, and the only readers of the name in a window test are the window's own, which ask under the lock.
        unsafe { std::env::set_var("CURSIO_CONFIG", place.path().join("config.toml")) };
        Disk { place, before }
    }

    /// What the settings file says now.
    fn text(&self) -> String {
        std::fs::read_to_string(self.place.path().join("config.toml")).unwrap_or_default()
    }

    /// The folder lets nobody make a file in it, as a folder that another account owns does, and the writer is refused. Whether it does: a person that nothing refuses (an administrator) cannot be shown
    /// the failure, and the test leaves it.
    fn shut(&self) -> bool {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(self.place.path(), std::fs::Permissions::from_mode(0o500)).expect("the folder of the test");
        let probe = self.place.path().join("probe");
        let writable = std::fs::File::create(&probe).is_ok();
        let _ = std::fs::remove_file(&probe);
        !writable
    }

    /// The right to make a file in the folder is given back.
    fn open_again(&self) {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(self.place.path(), std::fs::Permissions::from_mode(0o700)).expect("the folder of the test");
    }
}

#[cfg(unix)]
impl Drop for Disk {
    fn drop(&mut self) {
        match self.before.take() {
            // SAFETY: as in `held`.
            Some(path) => unsafe { std::env::set_var("CURSIO_CONFIG", path) },
            // SAFETY: as in `held`.
            None => unsafe { std::env::remove_var("CURSIO_CONFIG") },
        }
    }
}

/// What the shell does with the choice that the window sent last: the real writer is asked for it, and the window is told how it went, as `Shell::write_changes_said` tells it: the reason where it was
/// refused, and where it went through the text of the file around it and then the file's words.
#[cfg(unix)]
fn shell_writes(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, disk: &Disk, picks: &Rc<RefCell<Vec<Pick>>>) -> Result<(), String> {
    let pick = picks.borrow().last().cloned().expect("the window sent a choice");
    let changes = pick.changes();
    let before = disk.text();
    match crate::config_edit::save_telling(&changes) {
        Err(refusal) => {
            refused(cx, handle, view, &refusal.words);
            Err(refusal.words)
        }
        Ok(_) => {
            let after = disk.text();
            changed::set_test_file(Some(after.clone()));
            cx.update(|cx| view.update(cx, |view, cx| view.saved(&before, &after, &changes, cx)));
            is_set(cx, handle, view, &Config::parse(&after).expect("the file that the writer left reads"));
            Ok(())
        }
    }
}

/// What the text of a settings file keeps for the words heard, in the order it keeps them: the writer's way of writing an entry is no concern of a test that asks what the file says.
fn kept_for(text: &str, heard: &str) -> Vec<String> {
    Config::parse(text).expect("the file reads").voice_terms.iter().filter(|term| term.heard == heard).map(|term| term.text.clone()).collect()
}

#[gpui_kit::test]
fn the_block_lists_each_entry_in_the_order_of_the_file_under_the_words_that_send(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let boxes = drawn(cx, handle);
    for name in ["voice-term-line-0", "voice-term-line-1", "voice-term-line-2", "voice-terms-search"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("voice-term-line-3") && !boxes.has("voice-term-heard"), "no more lines than entries, and no line is open until one is pressed");
    assert!(boxes.at("voice-send-words-field").y < boxes.at("voice-term-line-0").y, "the block stands under the words that send");
    assert!(boxes.at("voice-term-line-0").y < boxes.at("voice-term-line-1").y && boxes.at("voice-term-line-1").y < boxes.at("voice-term-line-2").y);
    assert!(said(cx, &view).contains("  corrected words: 3 kept\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_page_with_no_entry_says_what_the_block_is_for_and_has_no_search(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = opened(cx, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-terms-none") && !boxes.has("voice-terms-search") && !boxes.has("voice-term-line-0"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_block_is_not_shown_where_the_page_has_no_other_row_because_dictation_is_off(cx: &mut TestAppContext) {
    let mut config = Config::parse(FILE).unwrap();
    config.voice.enabled = false;
    let (_guard, handle, _view) = settings_window(cx, Page::Dictation, &config);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("dictation") && !boxes.has("voice-term-line-0") && !boxes.has("voice-terms-none"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_press_on_a_line_opens_it_with_its_words_and_a_second_press_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    touch(cx, handle, &view, "voice-term-line-0");
    let boxes = drawn(cx, handle);
    for name in ["voice-term-heard", "voice-term-text", "voice-term-use", "voice-term-reset", "voice-term-remove"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let typed = cx.update(|cx| (view.read(cx).voice_terms.heard.read(cx).text().to_string(), view.read(cx).voice_terms.text.read(cx).text().to_string()));
    assert_eq!(typed, ("курсио".to_string(), "Cursio".to_string()), "the two fields say what the entry says");
    assert!(said(cx, &view).contains("    open: \"курсио\" -> \"Cursio\""), "{}", said(cx, &view));
    // One line is open at a time: another line takes its place.
    touch(cx, handle, &view, "voice-term-line-1");
    let typed = cx.update(|cx| view.read(cx).voice_terms.heard.read(cx).text().to_string());
    assert_eq!(typed, "аппа");
    touch(cx, handle, &view, "voice-term-line-1");
    assert!(!drawn(cx, handle).has("voice-term-use"), "a second press shuts the line");
}

#[gpui_kit::test]
fn use_picks_the_change_of_that_entry_and_undo_picks_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("  CURSIO  "));
    touch(cx, handle, &view, "voice-term-use");
    let now = entry("курсио", "CURSIO", None, None);
    let change = TermEdit::Replace { was: first(), now: now.clone() };
    assert_eq!(*picks.borrow(), [Pick::VoiceTerm(change.clone())], "the words are kept as the file would keep them, and nothing else is picked");
    // Mended to the new fact: nothing of the change is said until the file has taken it, so that a write that is refused offers no way back from a change that was not made.
    assert!(!drawn(cx, handle).has("voice-term-undo"), "no Undo while the change is not written");
    // The file takes it and is told back: the line says what was done and has Undo, which picks the way back.
    taken(cx, &view, change);
    let mut config = Config::parse(FILE).unwrap();
    config.voice_terms[0] = now.clone();
    is_set(cx, handle, &view, &config);
    assert!(drawn(cx, handle).has("voice-term-undo"));
    assert!(said(cx, &view).contains("    undo: Changed to CURSIO for курсио\n"), "{}", said(cx, &view));
    touch(cx, handle, &view, "voice-term-undo");
    let back = TermEdit::Replace { was: now, now: first() };
    assert_eq!(picks.borrow().last(), Some(&Pick::VoiceTerm(back.clone())));
    assert_eq!(picks.borrow().len(), 2);
    // Mended to the new fact: the way back is used up once the file has taken it, and not by the press.
    assert!(drawn(cx, handle).has("voice-term-undo"), "Undo stands while the way back is not written");
    taken(cx, &view, back);
    is_set(cx, handle, &view, &Config::parse(FILE).unwrap());
    assert!(!drawn(cx, handle).has("voice-term-undo"), "Undo goes once the file has taken it");
    assert_eq!(kept_for(&changed::settings_text(), "курсио"), ["Cursio"], "the entry is as it was before the change");
}

#[gpui_kit::test]
fn return_in_a_field_of_an_open_line_is_use_and_in_the_search_it_is_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, Some("cur"), None, Some("Cursio!"));
    touch(cx, handle, &view, "voice-terms-search");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert!(picks.borrow().is_empty(), "Return in the search writes nothing");
    touch(cx, handle, &view, "voice-term-text");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(*picks.borrow(), [Pick::VoiceTerm(TermEdit::Replace { was: first(), now: entry("курсио", "Cursio!", None, None) })]);
}

#[gpui_kit::test]
fn remove_takes_that_entry_out_and_undo_puts_it_back_where_the_file_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-1");
    touch(cx, handle, &view, "voice-term-remove");
    let gone = entry("аппа", "App", Some("/w/app"), None);
    assert_eq!(*picks.borrow(), [Pick::VoiceTerm(TermEdit::Remove(gone.clone()))]);
    // Mended to the new fact: the line is shut when the entry is gone from the file, and not by the press.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-term-heard") && !boxes.has("voice-term-undo"), "the line stays open and there is no Undo while the entry is not taken out: {:?}", boxes.0.keys().collect::<Vec<_>>());
    taken(cx, &view, TermEdit::Remove(gone.clone()));
    let mut config = Config::parse(FILE).unwrap();
    config.voice_terms.remove(1);
    is_set(cx, handle, &view, &config);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("voice-term-heard"), "the line is shut with the entry gone");
    assert!(boxes.has("voice-term-line-1") && !boxes.has("voice-term-line-2") && boxes.has("voice-term-undo"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().last(), Some(&Pick::VoiceTerm(TermEdit::Add(gone))));
}

#[gpui_kit::test]
fn what_the_file_would_refuse_is_said_and_not_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    for (heard, text, why) in [
        (None, Some("/model"), "begin with"),
        (None, Some("курсио"), "are the words heard"),
        (Some("запусти send"), None, "end with a word that sends"),
        (Some("  "), Some(" "), "need words"),
    ] {
        type_in(cx, handle, &view, None, heard, text);
        touch(cx, handle, &view, "voice-term-use");
        assert!(said(cx, &view).contains("    refused: ") && said(cx, &view).contains(why), "{why}: {}", said(cx, &view));
        assert!(picks.borrow().is_empty(), "{why}: nothing is picked for words that the file would refuse");
        // The fields go back to the entry for the next case.
        type_in(cx, handle, &view, None, Some("курсио"), Some("Cursio"));
    }
    // Words that the same list keeps for the same place are no other entry's to take.
    let mut config = Config::parse(FILE).unwrap();
    config.voice_terms.push(entry("мир", "World", None, None));
    is_set(cx, handle, &view, &config);
    type_in(cx, handle, &view, None, Some("мир"), None);
    assert!(said(cx, &view).contains("kept for these words already"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_search_narrows_the_list_by_the_words_heard_the_words_typed_or_the_project(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    type_in(cx, handle, &view, Some("openai"), None, None);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-term-line-2") && !boxes.has("voice-term-line-0") && !boxes.has("voice-term-line-1"), "one entry has `OpenAI`, and a line keeps the number of its entry in the file: {:?}", boxes.0.keys().collect::<Vec<_>>());
    type_in(cx, handle, &view, Some("zzz"), None, None);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("voice-term-line-0") && boxes.has("voice-terms-no-match") && boxes.has("voice-terms-search"), "nothing found is said, and the search stays");
    type_in(cx, handle, &view, Some(""), None, None);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-term-line-0") && boxes.has("voice-term-line-2"), "an empty search lists every entry");
}

#[gpui_kit::test]
fn the_page_search_finds_the_block_by_its_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["corrected words", "dictation vocabulary"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Dictation && *title == "Corrected words"), "{query:?}: {found:?}");
    }
}

#[gpui_kit::test]
fn a_change_that_the_writer_refused_leaves_the_line_the_typed_words_and_the_way_back_from_the_change_before(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    // A change that was written, so that the block has a way back from it.
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("CURSIO"));
    touch(cx, handle, &view, "voice-term-use");
    let one = entry("курсио", "CURSIO", None, None);
    taken(cx, &view, TermEdit::Replace { was: first(), now: one.clone() });
    let mut config = Config::parse(FILE).unwrap();
    config.voice_terms[0] = one;
    is_set(cx, handle, &view, &config);
    let undo = "    undo: Changed to CURSIO for курсио\n";
    assert!(said(cx, &view).contains(undo), "{}", said(cx, &view));
    // Another entry is changed, and the writer refuses.
    touch(cx, handle, &view, "voice-term-line-1");
    type_in(cx, handle, &view, None, None, Some("APP"));
    touch(cx, handle, &view, "voice-term-use");
    let was = entry("аппа", "App", Some("/w/app"), None);
    let now = entry("аппа", "APP", Some("/w/app"), None);
    let asked = Pick::VoiceTerm(TermEdit::Replace { was: was.clone(), now: now.clone() });
    assert_eq!(picks.borrow().last(), Some(&asked));
    refused(cx, handle, &view, "the file cannot be written");
    let seen = said(cx, &view);
    assert!(seen.contains("    open: \"аппа\" -> \"App\""), "the line is open on the entry that the file has: {seen}");
    assert!(seen.contains(undo), "the way back from the change before is offered still: {seen}");
    assert!(seen.contains("  problem: the file cannot be written\n"), "{seen}");
    let typed = cx.update(|cx| (view.read(cx).voice_terms.heard.read(cx).text().to_string(), view.read(cx).voice_terms.text.read(cx).text().to_string()));
    assert_eq!(typed, ("аппа".to_string(), "APP".to_string()), "what was typed is in the fields still");
    // The same press asks for the same change, and once that is written the line and Undo are those of it.
    touch(cx, handle, &view, "voice-term-use");
    assert_eq!(picks.borrow().len(), 3);
    assert_eq!(picks.borrow().last(), Some(&asked), "the same change is asked for again, once");
    assert!(!said(cx, &view).contains("  problem: "), "the press takes the old problem away");
    taken(cx, &view, TermEdit::Replace { was, now: now.clone() });
    config.voice_terms[1] = now;
    is_set(cx, handle, &view, &config);
    let seen = said(cx, &view);
    assert!(seen.contains("    open: \"аппа\" -> \"APP\"") && seen.contains("    undo: Changed to APP for аппа\n"), "{seen}");
}

#[gpui_kit::test]
fn a_removal_that_the_writer_refused_leaves_the_entry_and_the_line_and_the_press_asks_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-1");
    touch(cx, handle, &view, "voice-term-remove");
    let gone = Pick::VoiceTerm(TermEdit::Remove(entry("аппа", "App", Some("/w/app"), None)));
    assert_eq!(picks.borrow().last(), Some(&gone));
    refused(cx, handle, &view, "the file cannot be written");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-term-heard") && boxes.has("voice-term-line-2") && !boxes.has("voice-term-undo"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let seen = said(cx, &view);
    assert!(seen.contains("    open: \"аппа\" -> \"App\"") && seen.contains("  problem: the file cannot be written\n") && !seen.contains("    undo: "), "{seen}");
    touch(cx, handle, &view, "voice-term-remove");
    assert_eq!(picks.borrow().len(), 2);
    assert_eq!(picks.borrow().last(), Some(&gone), "the same removal is asked for again, once");
}

#[gpui_kit::test]
fn an_undo_that_the_writer_refused_is_not_used_up_and_the_press_asks_for_the_same_way_back_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("CURSIO"));
    touch(cx, handle, &view, "voice-term-use");
    let one = entry("курсио", "CURSIO", None, None);
    taken(cx, &view, TermEdit::Replace { was: first(), now: one.clone() });
    let mut config = Config::parse(FILE).unwrap();
    config.voice_terms[0] = one.clone();
    is_set(cx, handle, &view, &config);
    touch(cx, handle, &view, "voice-term-undo");
    let back = Pick::VoiceTerm(TermEdit::Replace { was: one, now: first() });
    assert_eq!(picks.borrow().last(), Some(&back));
    refused(cx, handle, &view, "the file cannot be written");
    assert!(drawn(cx, handle).has("voice-term-undo"), "a way back that was refused is not used up");
    assert!(said(cx, &view).contains("    undo: Changed to CURSIO for курсио\n"), "{}", said(cx, &view));
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().len(), 3);
    assert_eq!(picks.borrow().last(), Some(&back), "the same way back is asked for again, once");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_change_that_the_folder_refused_leaves_the_file_the_line_and_the_typed_words_and_the_press_writes_it_once_the_folder_allows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let disk = Disk::held("voice-terms-page-use", FILE);
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("CURSIO"));
    if !disk.shut() {
        return;
    }
    touch(cx, handle, &view, "voice-term-use");
    let why = shell_writes(cx, handle, &view, &disk, &picks).expect_err("a folder that nobody may write in refuses the file");
    assert_eq!(disk.text(), FILE, "the file is as it was: {why}");
    let seen = said(cx, &view);
    assert!(seen.contains("    open: \"курсио\" -> \"Cursio\"") && seen.contains(&format!("  problem: {why}\n")), "{seen}");
    assert!(!seen.contains("    undo: ") && drawn(cx, handle).has("voice-term-heard"), "no way back from what was not written, and the line is open: {seen}");
    let typed = cx.update(|cx| view.read(cx).voice_terms.text.read(cx).text().to_string());
    assert_eq!(typed, "CURSIO", "the words that were typed are there still");
    // The folder allows it, and the same press asks for the same change, which is written once.
    disk.open_again();
    touch(cx, handle, &view, "voice-term-use");
    assert_eq!(picks.borrow().len(), 2);
    assert_eq!(picks.borrow()[0], picks.borrow()[1], "the same change");
    shell_writes(cx, handle, &view, &disk, &picks).expect("the folder allows the file now");
    assert_eq!(kept_for(&disk.text(), "курсио"), ["CURSIO"], "{}", disk.text());
    let seen = said(cx, &view);
    assert!(seen.contains("    open: \"курсио\" -> \"CURSIO\"") && seen.contains("    undo: Changed to CURSIO for курсио\n") && !seen.contains("  problem: "), "{seen}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_removal_that_the_folder_refused_leaves_the_entry_in_the_file_and_the_line_open_and_the_press_takes_it_out_once_the_folder_allows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let disk = Disk::held("voice-terms-page-remove", FILE);
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-1");
    if !disk.shut() {
        return;
    }
    touch(cx, handle, &view, "voice-term-remove");
    let why = shell_writes(cx, handle, &view, &disk, &picks).expect_err("a folder that nobody may write in refuses the file");
    assert_eq!(disk.text(), FILE, "the file is as it was: {why}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-term-heard") && boxes.has("voice-term-line-2") && !boxes.has("voice-term-undo"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("    open: \"аппа\" -> \"App\""), "{}", said(cx, &view));
    disk.open_again();
    touch(cx, handle, &view, "voice-term-remove");
    assert_eq!(picks.borrow().len(), 2);
    assert_eq!(picks.borrow()[0], picks.borrow()[1], "the same removal");
    shell_writes(cx, handle, &view, &disk, &picks).expect("the folder allows the file now");
    let written = disk.text();
    assert!(kept_for(&written, "аппа").is_empty() && kept_for(&written, "курсио") == ["Cursio"] && kept_for(&written, "open ai") == ["OpenAI"], "{written}");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("voice-term-heard") && !boxes.has("voice-term-line-2") && boxes.has("voice-term-undo"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("    undo: Took out App for аппа\n"), "{}", said(cx, &view));
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_undo_that_the_folder_refused_is_not_used_up_and_the_press_writes_the_way_back_once_the_folder_allows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let disk = Disk::held("voice-terms-page-undo", FILE);
    let (picks, _listening) = listen(cx, &view);
    // A change that is written, so that there is a way back from it.
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("CURSIO"));
    touch(cx, handle, &view, "voice-term-use");
    shell_writes(cx, handle, &view, &disk, &picks).expect("the folder allows the file");
    assert_eq!(kept_for(&disk.text(), "курсио"), ["CURSIO"], "{}", disk.text());
    if !disk.shut() {
        return;
    }
    touch(cx, handle, &view, "voice-term-undo");
    let why = shell_writes(cx, handle, &view, &disk, &picks).expect_err("a folder that nobody may write in refuses the file");
    assert_eq!(kept_for(&disk.text(), "курсио"), ["CURSIO"], "the file is as it was: {why}");
    let seen = said(cx, &view);
    assert!(seen.contains("    undo: Changed to CURSIO for курсио\n") && seen.contains(&format!("  problem: {why}\n")), "a refusal does not use up the way back: {seen}");
    disk.open_again();
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().len(), 3);
    assert_eq!(picks.borrow()[1], picks.borrow()[2], "the same way back");
    shell_writes(cx, handle, &view, &disk, &picks).expect("the folder allows the file now");
    assert_eq!(kept_for(&disk.text(), "курсио"), ["Cursio"], "the entry is as it was before the change: {}", disk.text());
    assert!(!drawn(cx, handle).has("voice-term-undo"), "the way back goes once it is written");
}

const REFUSED_FOR_CHANGE: &str = "  change note: Not undone, the file says something else now: ";

#[gpui_kit::test]
fn an_undo_is_refused_where_another_hand_wrote_other_words_for_that_entry_and_what_it_wrote_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("CURSIO"));
    touch(cx, handle, &view, "voice-term-use");
    let now = entry("курсио", "CURSIO", None, None);
    taken(cx, &view, TermEdit::Replace { was: first(), now: now.clone() });
    shown(cx, handle, &view);
    // Another hand puts other words to type for the same words and the same place, before the shell has taken the file up.
    by_another_hand(TermEdit::Replace { was: now, now: entry("курсио", "Cursio (mine)", None, None) });
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().len(), 1, "nothing is asked of the writer: only the press of Use was made");
    assert_eq!(kept_for(&changed::settings_text(), "курсио"), ["Cursio (mine)"], "what the other hand wrote is the file's, and the old words are not written over it");
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("{REFUSED_FOR_CHANGE}курсио\n")), "the strip says it in the words it has for a setting: {seen}");
    assert!(seen.contains("    undo: Changed to CURSIO for курсио\n") && !seen.contains("  problem: "), "the way back stays, and no write was refused, for none was asked: {seen}");
    assert!(drawn(cx, handle).has("settings-changed-note"));
}

#[gpui_kit::test]
fn an_undo_is_refused_where_another_hand_took_the_entry_out_and_nothing_is_written(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("CURSIO"));
    touch(cx, handle, &view, "voice-term-use");
    let now = entry("курсио", "CURSIO", None, None);
    taken(cx, &view, TermEdit::Replace { was: first(), now: now.clone() });
    shown(cx, handle, &view);
    by_another_hand(TermEdit::Remove(now));
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().len(), 1);
    assert!(kept_for(&changed::settings_text(), "курсио").is_empty(), "the file says what the other hand left: no entry for the words");
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("{REFUSED_FOR_CHANGE}курсио\n")) && !seen.contains("  problem: "), "{seen}");
}

#[gpui_kit::test]
fn the_undo_of_a_removal_is_refused_where_another_hand_wrote_other_words_for_those_words_and_goes_on_where_it_wrote_the_same(cx: &mut TestAppContext) {
    let gone = entry("аппа", "App", Some("/w/app"), None);
    // Other words for the same words and the same place.
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-1");
    touch(cx, handle, &view, "voice-term-remove");
    taken(cx, &view, TermEdit::Remove(gone.clone()));
    shown(cx, handle, &view);
    by_another_hand(TermEdit::Add(entry("аппа", "Other", Some("/w/app"), None)));
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().len(), 1, "the entry is not added over the other words");
    assert_eq!(kept_for(&changed::settings_text(), "аппа"), ["Other"]);
    assert!(said(cx, &view).contains(&format!("{REFUSED_FOR_CHANGE}аппа\n")), "{}", said(cx, &view));
    // The very same entry is put back by the other hand: it is what the Undo would do, and it is no hindrance.
    by_another_hand(TermEdit::Remove(entry("аппа", "Other", Some("/w/app"), None)));
    by_another_hand(TermEdit::Add(gone.clone()));
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().last(), Some(&Pick::VoiceTerm(TermEdit::Add(gone.clone()))));
    taken(cx, &view, TermEdit::Add(gone));
    assert_eq!(kept_for(&changed::settings_text(), "аппа"), ["App"]);
    assert!(!said(cx, &view).contains("    undo: "), "the way back goes once the file has taken it");
}

#[gpui_kit::test]
fn an_undo_goes_on_where_another_hand_wrote_other_entries_and_what_they_wrote_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("CURSIO"));
    touch(cx, handle, &view, "voice-term-use");
    let now = entry("курсио", "CURSIO", None, None);
    taken(cx, &view, TermEdit::Replace { was: first(), now: now.clone() });
    shown(cx, handle, &view);
    // Another hand changes the words of another entry, adds one and writes the same words for another place: none of it is the entry that was changed.
    by_another_hand(TermEdit::Replace { was: entry("open ai", "OpenAI", Some("/w/app"), Some("box")), now: entry("open ai", "OpenAI Inc", Some("/w/app"), Some("box")) });
    by_another_hand(TermEdit::Add(entry("мир", "World", None, None)));
    by_another_hand(TermEdit::Add(entry("курсио", "Cursio Dev", Some("/w/dev"), None)));
    touch(cx, handle, &view, "voice-term-undo");
    let back = TermEdit::Replace { was: now, now: first() };
    assert_eq!(picks.borrow().last(), Some(&Pick::VoiceTerm(back.clone())), "the way back is asked for");
    taken(cx, &view, back);
    let file = changed::settings_text();
    assert_eq!(kept_for(&file, "курсио"), ["Cursio", "Cursio Dev"], "the entry is as it was, and the one for another place is as the other hand wrote it: {file}");
    assert_eq!((kept_for(&file, "open ai"), kept_for(&file, "мир")), (vec!["OpenAI Inc".to_string()], vec!["World".to_string()]), "{file}");
    assert!(!said(cx, &view).contains("  change note: "), "nothing was refused");
}
