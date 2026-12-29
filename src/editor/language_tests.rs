//! The editor's own sentences in the language of the window (`i18n_other_a`, group B): a line with the name of an editor or of a computer in
//! it is put together from the sentence of the table, a sentence kept in a `const` is found by its English text where it is asked for, and
//! what the config and `state.json` know an editor by does not follow the language. With Russian forced the tests read the real
//! `i18n/ru.tsv`, so the rows they name are the ones that are in it (`Open in {} on {machine}` and the line about a project of another computer).
//!
//! The two lints at the end are the slice's (`Other window files`, 28 files of the window): no name that a machine reads (a variable of the environment, a key of
//! a JSON, a probe's name, a font) is put behind the language, and the words of the engine that other files read back by their English text are still bare, each
//! with the file that reads it.

use super::*;
use crate::i18n::{self, Lang};
use crate::words_test::{Literal, literals, root, without_test_items};

const REMOTE: &str = "A project on another computer opens over ssh.";

#[test]
fn with_english_the_lines_of_the_editor_are_what_the_code_wrote() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(door_title(Editor::Zed, Some("devbox")), "Open in Zed on devbox");
    assert_eq!(door_title(Editor::Zed, None), "Open in Zed");
    assert_eq!(door_hint(Editor::Zed, Some("devbox")), "Zed reaches devbox over ssh and opens it there");
    assert_eq!(door_hint(Editor::Cursor, None), "Opens it in Cursor on this Mac");
    assert_eq!(auto_line(Editor::VsCode, Why::Env("EDITOR")), "Auto: VS Code, the one $EDITOR names");
    assert_eq!(not_connected("devbox"), "devbox is not connected. Try again when it is back; Settings, Computers says how it stands");
    assert_eq!(REMOTE_LINE, REMOTE);
    assert_eq!(tr!(REMOTE_LINE), REMOTE, "English asks no table");
}

#[test]
fn with_russian_a_sentence_with_the_name_of_an_editor_and_of_a_computer_is_the_row_of_the_table_with_both_put_in() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(door_title(Editor::Zed, Some("devbox")), "Открыть в Zed на devbox");
    assert_eq!(door_title(Editor::SublimeText, Some("old Mac")), "Открыть в Sublime Text на old Mac", "the name is put in as it is, whatever it holds");

    // These three sentences had no row when this was written and were English still, with their holes filled as the code wrote them: mended to the new fact,
    // which is the rows that the Russian words of the window brought; the holes are filled in the same way.
    assert_eq!(door_title(Editor::Zed, None), "Открыть в Zed");
    assert_eq!(door_hint(Editor::Zed, Some("devbox")), "Zed подключается к devbox по ssh и открывает его там");
    assert_eq!(door_hint(Editor::Cursor, None), "Открывает его в Cursor на этом Mac");
    assert_eq!(auto_line(Editor::VsCode, Why::Env("EDITOR")), "Авто: VS Code, тот, что назван в $EDITOR");
}

#[test]
fn on_a_pc_the_hint_of_an_editor_that_opens_the_file_here_says_this_pc_in_each_language() {
    crate::testkit::pc_keys::as_a_pc(|| {
        assert_eq!(door_hint(Editor::Cursor, None), "Opens it in Cursor on this PC");
        assert_eq!(door_hint(Editor::Zed, Some("devbox")), "Zed reaches devbox over ssh and opens it there", "an editor of another computer names no computer of ours");
        let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
        assert_eq!(door_hint(Editor::Cursor, None), "Открывает его в Cursor на этом ПК");
    });
}

#[test]
fn a_sentence_kept_in_a_const_is_found_by_its_english_text_where_it_is_asked_for() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let said = tr!(REMOTE_LINE);
    assert_ne!(said, REMOTE, "the row of the table is what is shown");
    assert!(said.starts_with("Проект на другом компьютере") && said.contains("ssh"), "{said}");
    // The const is the key and does not move: the settings page and the table find the line by it.
    assert_eq!(REMOTE_LINE, REMOTE);
}

/// What the config and `state.json` know each editor by, one line each.
fn by_word() -> Vec<String> {
    Editor::ALL.iter().map(|editor| format!("{} | {} | {:?} | {:?}", editor.word(), editor.name(), Editor::from_word(editor.name()), Editor::from_word(editor.word()))).collect()
}

#[test]
fn what_the_config_knows_an_editor_by_is_the_same_in_every_language() {
    let english = by_word();
    assert_eq!(english.len(), Editor::ALL.len());
    assert!(english.iter().all(|line| line.matches("Some(").count() == 2), "each editor is found by its name and by its word: {english:?}");
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(by_word(), english, "the names, the words and the launchers of the table are no text of the window");
}

/// The 28 files of the slice `Other window files` (his A1033): what the two lints below read.
const SLICE: [&str; 28] = [
    "src/access.rs",
    "src/access/win32.rs",
    "core/src/acp/engine/keep.rs",
    "core/src/acp/engine/session.rs",
    "src/acp_registry.rs",
    "src/acp_registry/parse.rs",
    "src/assets.rs",
    "src/assets/sheet.rs",
    "src/backdrop.rs",
    "src/backdrop/win32.rs",
    "core/src/browser/standing.rs",
    "src/caption.rs",
    "src/design/gallery.rs",
    "src/dictation.rs",
    "src/dock_icon.rs",
    "src/echo_ahead.rs",
    "src/editor.rs",
    "src/editor/table.rs",
    "src/farwatch.rs",
    "src/frame_watch.rs",
    "src/glass_style.rs",
    "src/guide.rs",
    "core/src/hotkey.rs",
    "core/src/hotkey/pc.rs",
    "core/src/hotkey/win32.rs",
    "src/jump_button.rs",
    "src/keymap/bindings.rs",
    "src/keymap/chains.rs",
];

/// The strings of a source of the slice, with the items that only a test builds left out.
fn literals_of(name: &str) -> Vec<Literal> {
    let source = std::fs::read_to_string(root().join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    literals(&without_test_items(&source))
}

/// A text that is a name for a machine and no word for a person: a variable of the environment, a key of a config or of a JSON, a method of the
/// wire, a word of a command line, a probe's name, a path or a library.
fn is_a_name_for_a_machine(text: &str) -> bool {
    fn lower(ch: char) -> bool {
        ch.is_ascii_lowercase() || ch.is_ascii_digit()
    }
    fn upper(ch: char) -> bool {
        ch.is_ascii_uppercase() || ch.is_ascii_digit()
    }
    let one_word = !text.contains(' ');
    let made_of = |kind: fn(char) -> bool, extra: &[char]| text.chars().all(|ch| kind(ch) || extra.contains(&ch));
    (one_word && text.contains('_') && made_of(upper, &['_']))
        || (one_word && text.contains('_') && made_of(lower, &['_']))
        || (one_word && text.contains('-') && made_of(lower, &['-']))
        || (one_word && text.contains('/') && made_of(lower, &['/', '_']))
        || text.starts_with("--")
        || text.contains(" --")
        || text.starts_with('/')
        || text.contains("$CURSIO_BIN")
        || text.ends_with(".dll")
}

/// What stays bare in the slice, a file and a text each, and where the lint looks for it: a move of the code fails here and does not pass for nothing.
/// Variables of the environment, keys of a JSON, the names of a font and of a value of the registry, the names that a person calls a browser by, the key contexts of the key table, the words
/// of the config that the tmux set is written in, the caps of a PC's keyboard and the pieces of a line that the window writes to its own log.
const BARE: &[(&str, &str)] = &[
    ("src/access.rs", "CURSIO_ACCESS"),
    ("src/access/win32.rs", "CURSIO_ACCESS_FILE"),
    ("src/access/win32.rs", "EnableTransparency"),
    ("core/src/acp/engine/keep.rs", "sessionId"),
    // MENDED to the new fact: the row of `src/acp_registry.rs` for `Cursio` is gone with its text (the name that the reader of the registry gave in the command line of the program it ran; the registry
    // is read in the program itself now), so the lint has nothing to look for there.
    ("src/assets.rs", "CURSIO_ICON_STROKE"),
    ("src/assets/sheet.rs", "CURSIO_GALLERY"),
    ("src/backdrop.rs", "CURSIO_BACKDROP_TONE"),
    ("src/backdrop.rs", "not asked"),
    ("core/src/browser/standing.rs", "Microsoft Edge"),
    ("src/caption.rs", "Segoe MDL2 Assets"),
    ("src/design/gallery.rs", "CURSIO_DESIGN"),
    ("src/design/gallery.rs", "Menlo"),
    ("src/frame_watch.rs", "a display changed"),
    ("src/glass_style.rs", "CURSIO_GLASS_STRENGTH"),
    ("src/guide.rs", "CURSIO_SCRIPT"),
    ("core/src/hotkey.rs", "Delete"),
    ("core/src/hotkey.rs", "Ctrl"),
    ("src/keymap/bindings.rs", "Workspace"),
    ("src/keymap/bindings.rs", "Palette"),
    ("src/keymap/chains.rs", "focus-pane-"),
    ("src/keymap/chains.rs", "prefix left"),
];

#[test]
fn no_variable_key_probe_name_font_or_word_of_a_command_line_in_the_slice_is_put_behind_the_language() {
    for name in SLICE {
        for lit in literals_of(name).iter().filter(|lit| lit.wrapped.is_some()) {
            assert!(!is_a_name_for_a_machine(&lit.text), "{name}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }
    for &(name, text) in BARE {
        let places: Vec<Literal> = literals_of(name).into_iter().filter(|lit| lit.text == text).collect();
        assert!(!places.is_empty(), "{text:?} is no longer in {name}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{text:?} is behind the language in {name}");
    }
    // The lint knows a machine's name when it sees one.
    for name in ["CURSIO_SCRIPT", "checkpoints_max_files", "focus-pane-left", "session/prompt", "--auth", "claude --acp", "user32.dll"] {
        assert!(is_a_name_for_a_machine(name), "{name}");
    }
    for words in ["Space", "Focus pane", "Jump to Bottom", "no answer", "git said: {}"] {
        assert!(!is_a_name_for_a_machine(words), "{words}");
    }
}

/// Texts of the engine that another part of the program reads back by their English words: the engine tells the window in notes and the window finds what a note is by what it says.
/// A row is the engine's file, a piece of its text, the file that reads it and the piece that file looks for (in lower case where the reader makes the words lower case first). They stay
/// bare until each reader asks by a mark and not by the words: a text of this list that is put behind the language is no longer found by its reader in a Russian window.
const READ_BACK: &[(&str, &str, &str, &str)] = &[
    ("core/src/acp/engine/session.rs", "starting {}", "core/src/control.rs", "starting "),
    ("core/src/acp/engine/session.rs", "Ctrl-C stops what it is doing", "core/src/control.rs", "Ctrl-C stops what it is doing"),
    ("core/src/acp/engine/session.rs", "waiting for the program that has this session open", "core/src/thread_states.rs", "waiting for the program"),
    ("core/src/acp/engine/session.rs", "the first it printed was: ", "core/src/thread_states.rs", "the first it printed was: "),
    ("core/src/acp/engine/session.rs", "the agent did not say which version of the Agent Client Protocol it speaks", "core/src/thread_states.rs", "which version of the agent client protocol it speaks"),
    ("core/src/acp/engine/session.rs", "the agent speaks version", "core/src/models_probe.rs", "the agent speaks version"),
    ("core/src/acp/engine/session.rs", "the agent speaks version", "core/src/thread_states.rs", "speaks version "),
    ("core/src/acp/engine/session.rs", "the agent did not say which version", "core/src/models_probe.rs", "the agent did not say which version"),
    ("core/src/acp/engine/session.rs", "cannot be asked on the side", "src/chat_ui/side/words.rs", "cannot be asked on the side"),
    ("core/src/acp/engine/session.rs", "no session: ", "src/chat_ui/side/words.rs", "no session"),
    ("core/src/acp/engine/session.rs", "no session: ", "core/src/thread_states.rs", "no session: "),
    ("core/src/acp/engine/session.rs", "could not start and was left out", "core/src/chat/asides.rs", " could not start"),
    ("core/src/acp/engine/session.rs", "could not start and was left out", "core/src/chat/asides.rs", " and was left out"),
    ("core/src/acp/engine/session.rs", "Sign in: {name}", "core/src/waiting.rs", "sign in"),
    ("core/src/acp/engine/session.rs", "signing in failed", "core/src/thread_states/errors_form.rs", "signing_in_failed"),
    ("core/src/acp/engine/session.rs", "model `{requested}` is not offered by", "core/src/thread_states/errors_form.rs", "model+is_not_offered_by"),
    ("core/src/acp/engine/session.rs", "did not change to", "core/src/chat/setting_notes.rs", " did not change to "),
    ("core/src/acp/engine/session.rs", "Mode", "core/src/chat/setting_notes.rs", "Mode"),
    ("core/src/acp/engine/session.rs", "Model", "core/src/chat/setting_notes.rs", "Model"),
];

#[test]
fn the_notes_of_the_engine_that_other_code_reads_by_their_english_words_are_bare_and_are_still_read_that_way() {
    for &(engine, text, reader, looked_for) in READ_BACK {
        let said: Vec<Literal> = literals_of(engine).into_iter().filter(|lit| lit.text.contains(text)).collect();
        assert!(!said.is_empty(), "{text:?} is no longer in {engine}: take the row out of the list, or find where the text moved");
        assert!(said.iter().all(|lit| lit.wrapped.is_none()), "{engine} puts {text:?} behind the language, and {reader} reads it by its English words");
        assert!(literals_of(reader).iter().any(|lit| lit.text.contains(looked_for)), "{reader} does not look for {looked_for:?} any more: {engine} may put the text behind the language");
    }
}
