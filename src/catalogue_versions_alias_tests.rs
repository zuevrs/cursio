//! What is kept of a program's version, on a PC that names one file more than one way (`catalogue_versions.rs`): a version is kept for a FILE, so a list that names the place of the file in capitals, between `/`
//! or in the long form that the system gives it finds what was kept, and an update that ended lets go of what was kept whichever way it named the file. The programs are empty files of the test's own in the
//! folders of an account whose name is in another alphabet and has a space in it: nothing is started.

use super::*;

/// A program in a folder of this test's own, under the folders of an account with such a name, and the file that a list keeps its answers in.
fn program_and_file(name: &str) -> (PathBuf, PathBuf) {
    let base = crate::testkit::scratch::fresh(name);
    let dir = base.join("Анна Иванова").join("npm");
    std::fs::create_dir_all(&dir).unwrap();
    let program = dir.join("codex.cmd");
    std::fs::write(&program, "@exit /b 0\r\n").unwrap();
    (program, base.join("program-versions.json"))
}

/// The place of a file as the next walk of the PATH may name it: in capitals, between `/`, and in the long form of the system.
fn spellings(program: &Path) -> Vec<PathBuf> {
    let words = program.to_string_lossy().into_owned();
    vec![PathBuf::from(words.to_uppercase()), PathBuf::from(words.replace('\\', "/")), PathBuf::from(format!(r"\\?\{words}"))]
}

#[test]
fn a_version_kept_for_a_file_is_believed_when_the_next_list_names_its_place_another_way() {
    let (program, file) = program_and_file("versions-alias-kept");
    let versions = Versions::open(&file);
    assert_eq!(versions.version_of(&program, || Some("1.0".to_string())).as_deref(), Some("1.0"));
    versions.save();
    for spelled in spellings(&program) {
        let never = || -> Option<String> { panic!("{spelled:?}: the file is the one that said it, and it is not asked again") };
        assert_eq!(Versions::open(&file).version_of(&spelled, never).as_deref(), Some("1.0"), "{spelled:?}");
    }
}

#[test]
fn an_update_that_ended_lets_go_of_the_answer_by_whatever_way_it_names_the_file_and_the_next_list_asks_again() {
    for kind in 0..3 {
        let (program, file) = program_and_file(&format!("versions-alias-forget-{kind}"));
        let versions = Versions::open(&file);
        assert_eq!(versions.version_of(&program, || Some("1.0".to_string())).as_deref(), Some("1.0"));
        versions.save();
        // The update ended, and found the file by another spelling of its place than the list did.
        let spelled = spellings(&program).swap_remove(kind);
        let ended = Versions::open(&file);
        ended.forget(&spelled);
        ended.save();
        assert_eq!(
            Versions::open(&file).version_of(&program, || Some("2.0".to_string())).as_deref(),
            Some("2.0"),
            "{spelled:?}: what was kept of the file is not believed after the update that named it so"
        );
    }
}

#[test]
fn two_files_that_are_two_copies_of_one_agent_are_kept_apart_whatever_the_spelling_of_their_places() {
    let (script, file) = program_and_file("versions-alias-copies");
    let program = script.with_file_name("codex.exe");
    std::fs::write(&program, "not a program, never run").unwrap();
    let versions = Versions::open(&file);
    assert_eq!(versions.version_of(&script, || Some("0.45.0".to_string())).as_deref(), Some("0.45.0"));
    assert_eq!(versions.version_of(&program, || Some("0.46.0".to_string())).as_deref(), Some("0.46.0"), "the other copy is asked for itself, and not told what the script said");
    versions.save();
    // Each copy is told by its own answer, under the spelling that the list names it by.
    for (copy, said) in [(&script, "0.45.0"), (&program, "0.46.0")] {
        for spelled in spellings(copy) {
            let never = || -> Option<String> { panic!("{spelled:?}: kept") };
            assert_eq!(Versions::open(&file).version_of(&spelled, never).as_deref(), Some(said), "{spelled:?}");
        }
    }
}
