//! An extension that Cursio put in an agent's folder and a person then changed is theirs: it is left as it is, in every form, and every way of asking says so.
//! And the one thing that this rests on: the text of an extension never changes under the same number on its mark line.

use super::*;
use crate::vendors::opencode::{Line, forced};

fn folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(name)
}

/// The extension with a line of a person's own at its end.
fn changed(text: &str) -> String {
    format!("{text}// a line of my own\n")
}

#[test]
fn a_file_is_told_from_an_older_one_a_cut_one_and_one_that_a_person_changed() {
    let source = Which::Pi.source();
    assert_eq!(mine(source, source), Mine::Current);
    assert_eq!(mine("export default {}\n", source), Mine::Not);
    assert_eq!(mine("", source), Mine::Not);
    // Another number on the mark line: an older Cursio's, whatever else is in it.
    assert_eq!(mine("// cursio-extension: 0\nold();\n", source), Mine::Older);
    // The same text with other line ends or a byte order mark in front of it: put right, and nobody's work is lost.
    assert_eq!(mine(&source.replace('\n', "\r\n"), source), Mine::Older);
    assert_eq!(mine(&format!("\u{feff}{source}"), source), Mine::Older);
    // A file that was cut short while it was written (every cut that still says whose it is).
    let first = source.lines().next().unwrap();
    for cut in (first.len()..source.len()).filter(|cut| source.is_char_boundary(*cut)).step_by(37) {
        assert_eq!(mine(&source[..cut], source), Mine::Older, "cut at {cut}");
    }
    // This Cursio's mark and another text: a person's own work.
    assert_eq!(mine(&changed(source), source), Mine::Edited);
    assert_eq!(mine(&source.replacen("\n", "\n// mine\n", 1), source), Mine::Edited);
    assert_eq!(mine(&source.replace("function", "function_"), source), Mine::Edited);
}

#[test]
fn the_text_of_each_extension_has_the_number_it_was_pinned_with() {
    /// FNV-1a over the text with its line ends as `\n`, the same on every system.
    fn print(text: &str) -> u64 {
        text.replace("\r\n", "\n").bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
    }
    // A file with this Cursio's mark line and another text is taken for one that a person changed (`mine`), and left alone; an extension whose text changed under the same
    // number would leave every older copy of itself where it is. So the number goes up with the text, and the pair is put here.
    const PINNED: &[(&str, &str, u64)] = &[
        ("pi", "// cursio-extension: 6", 0x0e3c_ff98_61c5_40f9),
        ("opencode index.js", "// cursio-extension: 4", 0x3d45_6a15_653f_b4be),
        ("opencode tui.js", "// cursio-extension: 4", 0x1117_fc06_3c0d_aa49),
        ("dsh", "// cursio-extension: dsh 1", 0x46b8_83d4_747d_1c08),
        ("omp context", "// cursio-extension: omp-context 1", 0xbddf_18c3_0059_af7e),
    ];
    let mut found: Vec<(String, &str)> =
        vec![("pi".to_string(), Which::Pi.source()), ("dsh".to_string(), dsh::PLUGIN), ("omp context".to_string(), omp_context::SOURCE)];
    for &(name, text) in Which::OpenCode.form_listing().expect("OpenCode has a folder form").1 {
        found.push((format!("opencode {name}"), text));
    }
    assert_eq!(found.len(), PINNED.len(), "an extension that Cursio writes has no pin: {:?}", found.iter().map(|(label, _)| label).collect::<Vec<_>>());
    for (label, text) in found {
        let (_, line, pinned) = PINNED.iter().find(|(name, ..)| *name == label).unwrap_or_else(|| panic!("{label} has no pin"));
        assert_eq!(
            print(text),
            *pinned,
            "{label}: its text changed under the number it had. Raise the number on its first line, and pin the new line and {:#018x} for it here",
            print(text)
        );
        assert_eq!(text.lines().next().unwrap_or_default(), *line, "{label}: the number on its mark line is not the pinned one");
    }
}

#[test]
fn an_extension_that_a_person_changed_is_left_as_it_is_and_every_way_of_asking_says_so() {
    for which in [Which::Pi, Which::OpenCode] {
        let dir = folder(&format!("edited-{}", which.word()));
        let path = which.file_in(&dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let theirs = changed(which.source());
        std::fs::write(&path, &theirs).unwrap();
        // The one-file form is asked for by name, so that what the program on this computer is does not matter.
        let (state, place) = hooked_in_form(which, &dir, false);
        let Hooked::Unreadable(why) = state else { panic!("{}: {state:?}", which.word()) };
        assert!(why.contains("was changed after Cursio put it there") && why.contains(&place), "{why}");
        for verb in ["status", "install", "uninstall"] {
            for dry in [true, false] {
                let (lines, problem) = command_in_form(verb, which, &dir, dry, false);
                let problem = problem.unwrap_or_else(|| panic!("{} {verb}: nothing was said: {lines:?}", which.word()));
                assert!(problem.contains("was changed after Cursio put it there") && problem.contains(&path.display().to_string()), "{problem}");
                assert!(!problem.contains("somebody else's"), "it is Cursio's file that a person changed: {problem}");
                assert_eq!(std::fs::read_to_string(&path).unwrap(), theirs, "{} {verb} (dry {dry}) touched the file", which.word());
            }
        }
        // Moved away, the place is free and Cursio puts its own.
        std::fs::remove_file(&path).unwrap();
        let (lines, problem) = command_in_form("install", which, &dir, false, false);
        assert_eq!(problem, None, "{lines:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), which.source());
        assert!(matches!(hooked_in_form(which, &dir, false).0, Hooked::Yes));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_file_of_the_folder_form_that_a_person_changed_is_left_with_the_others_and_said() {
    let _two = forced(Line::Two);
    let dir = folder("edited-folder-form");
    let (lines, problem) = command_in("install", Which::OpenCode, &dir, false);
    assert_eq!(problem, None, "{lines:?}");
    let base = dir.join("plugins").join("cursio");
    let (index, tui) = (base.join("index.js"), base.join("tui.js"));
    let theirs = changed(&std::fs::read_to_string(&tui).unwrap());
    std::fs::write(&tui, &theirs).unwrap();
    let index_before = std::fs::read(&index).unwrap();
    let (state, _) = hooked_in(Which::OpenCode, &dir);
    assert!(matches!(&state, Hooked::Unreadable(why) if why.contains("was changed after Cursio put it there") && why.contains("tui.js")), "{state:?}");
    for verb in ["status", "install", "uninstall"] {
        let (lines, problem) = command_in(verb, Which::OpenCode, &dir, false);
        let problem = problem.unwrap_or_else(|| panic!("{verb}: nothing was said: {lines:?}"));
        assert!(problem.contains("was changed after Cursio put it there") && problem.contains("tui.js"), "{problem}");
        assert_eq!(std::fs::read_to_string(&tui).unwrap(), theirs, "{verb} touched the file that was changed");
        assert_eq!(std::fs::read(&index).unwrap(), index_before, "{verb} touched a file beside it");
    }
    // Moved away, the folder is put right, and then taken out whole.
    std::fs::remove_file(&tui).unwrap();
    let (lines, problem) = command_in("install", Which::OpenCode, &dir, false);
    assert_eq!(problem, None, "{lines:?}");
    assert!(matches!(hooked_in(Which::OpenCode, &dir).0, Hooked::Yes));
    let (lines, problem) = command_in("uninstall", Which::OpenCode, &dir, false);
    assert_eq!(problem, None, "{lines:?}");
    assert!(!base.exists(), "the folder of Cursio's own is taken out with its files");
    let _ = std::fs::remove_dir_all(&dir);
}
