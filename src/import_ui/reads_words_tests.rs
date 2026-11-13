//! What the import says it reads, under a file that it could not read (`build134_rex_small_words`, row 27 of Rex's 40 small things): every
//! terminal that it knows is named, and the formats are the ones that `import::load` takes, since a line that names a format the code does
//! not read would send a person to the wrong file.

use super::*;
use crate::import::{Source, UTF16_WORDS};
use crate::probe::lock_window;
use crate::theme::Appearance;
use gpui_kit::{AppContext as _, TestAppContext, WindowOptions};
use std::path::{Path, PathBuf};

#[test]
fn the_sentence_names_every_terminal_that_is_read_and_the_formats_it_reads() {
    for source in Source::ALL {
        assert!(READS.contains(source.title()), "{} is not named: {READS}", source.title());
    }
    // The formats are the ones of the files that are looked for: WezTerm's are Lua, Alacritty's TOML or YAML, the two of a Mac are lists, and Windows Terminal's is JSON.
    let home = Path::new("/home/x");
    let kinds = |source: Source| -> Vec<String> {
        let mut kinds: Vec<String> =
            source.places(home, None).iter().filter_map(|place| place.extension().and_then(|kind| kind.to_str())).map(str::to_string).collect();
        kinds.sort();
        kinds.dedup();
        kinds
    };
    assert_eq!(kinds(Source::WezTerm), ["lua"]);
    assert!(READS.contains("WezTerm (Lua)"), "{READS}");
    assert_eq!(kinds(Source::Alacritty), ["toml", "yml"]);
    assert!(READS.contains("Alacritty (TOML or YAML)"), "{READS}");
    assert_eq!(kinds(Source::Iterm), ["plist"]);
    assert_eq!(kinds(Source::Terminal), ["plist"]);
    assert!(READS.contains("property lists of iTerm2 and Terminal.app"), "{READS}");
    assert_eq!(kinds(Source::WindowsTerminal), ["json"]);
    assert!(READS.contains("JSON settings of Windows Terminal"), "{READS}");
    // Text is read as UTF-8, and a file in another coding is turned away with that word, so the two lines say the same.
    assert!(READS.contains("UTF-8") && UTF16_WORDS.contains("UTF-8"));
    // It is one sentence with a full stop, as the other notes of the dialog are, and does not shout.
    assert!(READS.ends_with('.') && !READS.contains('!'), "{READS}");
}

#[gpui_kit::test]
fn a_file_that_could_not_be_read_says_what_can_be(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let theme = Theme::new(Appearance::Dark);
    let (_handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| ImportView::new(Vec::new(), theme, window, cx))).expect("a window")
    });
    let problem = "/nonexistent/com.googlecode.iterm2.plist is not a property list".to_string();
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.read = Some(Read { source: Source::Iterm, path: PathBuf::from("/nonexistent/com.googlecode.iterm2.plist"), result: Err(problem.clone()) });
        })
    });
    let told = cx.update(|cx| view.read(cx).describe());
    assert!(told.contains(&format!("    problem: {problem}\n    reads: {READS}\n")), "{told}");
    // A file that was read says nothing of the kind.
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.read = Some(Read { source: Source::Iterm, path: PathBuf::from("/nonexistent/x"), result: Ok(Imported::new(Source::Iterm)) });
        })
    });
    assert!(!cx.update(|cx| view.read(cx).describe()).contains("reads:"));
}
