//! Putting Cursio's context extension in omp's folder and taking it out (`cursio hooks install|uninstall|status omp --context`): it is put in only when asked for and only as the one file, never over a
//! file that is not Cursio's, never while a named profile of omp is selected, and nothing else of omp's is read or changed. What the extension itself says is `src/acp/tests/omp_context_producer.rs`.

use super::*;
use crate::testkit::scratch::fresh;

fn here() -> Around {
    Around::default()
}

fn named(profile: &str) -> Around {
    Around { profile: Some(profile.to_string()), version: None }
}

fn said(verb: &str, folder: &Path, dry: bool, around: &Around) -> (Vec<String>, Option<String>) {
    command_in(verb, folder, dry, around)
}

/// Every file under `folder` with its bytes, in order: what a command left behind.
fn tree(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(at: &Path, found: &mut Vec<(PathBuf, Vec<u8>)>) {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(at).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, found);
            } else {
                found.push((path.clone(), std::fs::read(&path).unwrap_or_default()));
            }
        }
    }
    let mut found = Vec::new();
    walk(folder, &mut found);
    found
}

/// A folder of omp's as a person has it: settings that switch an extension off, a file of their own, and another profile's folder.
fn a_persons_folder(name: &str) -> PathBuf {
    let folder = fresh(name);
    std::fs::write(folder.join("config.yml"), "disabledExtensions:\n  - cursio-context.ts\ntheme: dark\n").unwrap();
    std::fs::create_dir_all(folder.join("extensions")).unwrap();
    std::fs::write(folder.join("extensions").join("mine.ts"), "export default function () {}\n").unwrap();
    std::fs::create_dir_all(folder.join("profiles").join("work").join("agent").join("extensions")).unwrap();
    std::fs::write(folder.join("profiles").join("work").join("agent").join("extensions").join("theirs.ts"), "// theirs\n").unwrap();
    folder
}

#[test]
fn a_dry_run_says_what_it_would_write_and_writes_nothing() {
    let folder = a_persons_folder("omp_context_dry");
    let before = tree(&folder);
    let (lines, problem) = said("install", &folder, true, &here());
    assert_eq!(problem, None);
    assert!(!lines.is_empty());
    assert!(lines.iter().any(|line| line.contains("cursio.context.v1")), "it says what the file does: {lines:?}");
    assert_eq!(tree(&folder), before, "a dry run writes nothing");
    let (_, problem) = said("uninstall", &folder, true, &here());
    assert_eq!(problem, None);
    assert_eq!(tree(&folder), before, "and takes nothing out");
}

#[test]
fn an_install_puts_in_the_one_file_and_changes_nothing_else_of_omp() {
    let folder = a_persons_folder("omp_context_install");
    let before = tree(&folder);
    let absent = said("status", &folder, false, &here());
    assert_eq!(absent.1, None);
    let (_, problem) = said("install", &folder, false, &here());
    assert_eq!(problem, None);
    let after = tree(&folder);
    let added: Vec<_> = after.iter().filter(|entry| !before.contains(entry)).collect();
    assert_eq!(added.len(), 1, "one file is added: {added:?}");
    assert_eq!(added[0].0, file_in(&folder));
    assert_eq!(std::str::from_utf8(&added[0].1).unwrap(), SOURCE);
    assert_eq!(after.len(), before.len() + 1, "and no file of omp's or of the person's is changed or gone");
    // Where it is already there nothing is written again, and the status says it is there.
    let present = said("status", &folder, false, &here());
    assert_eq!(present.1, None);
    assert_ne!(present.0, absent.0, "status tells the file there from none");
    let (_, problem) = said("install", &folder, false, &here());
    assert_eq!(problem, None);
    assert_eq!(tree(&folder), after);
}

#[test]
fn an_uninstall_takes_out_the_file_of_cursio_and_only_that() {
    let folder = a_persons_folder("omp_context_uninstall");
    let before = tree(&folder);
    said("install", &folder, false, &here());
    assert!(file_in(&folder).exists());
    let (_, problem) = said("uninstall", &folder, false, &here());
    assert_eq!(problem, None);
    assert!(!file_in(&folder).exists());
    assert_eq!(tree(&folder), before, "what was there is there as it was");
    // Where there is none, it is no fault to ask.
    let (lines, problem) = said("uninstall", &folder, false, &here());
    assert_eq!((problem, lines.is_empty()), (None, false));
    assert_eq!(tree(&folder), before);
}

#[test]
fn a_file_of_an_older_cursio_is_replaced_and_status_says_it_is_older() {
    let folder = fresh("omp_context_older");
    let path = file_in(&folder);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "// cursio-extension: omp-context 0\nexport default function () {}\n").unwrap();
    let old = said("status", &folder, false, &here());
    assert_eq!(old.1, None);
    let (_, problem) = said("install", &folder, false, &here());
    assert_eq!(problem, None);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), SOURCE);
    assert_ne!(said("status", &folder, false, &here()).0, old.0);
}

#[test]
fn a_file_that_a_person_changed_or_that_is_not_cursios_is_left_alone_by_every_command() {
    let changed = format!("{SOURCE}// a line of my own\n");
    for (label, text) in [("changed", changed.as_str()), ("somebody else's", "export default function () {}\n"), ("empty", "")] {
        let folder = fresh("omp_context_theirs");
        let path = file_in(&folder);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let before = tree(&folder);
        for verb in ["status", "install", "uninstall"] {
            for dry in [true, false] {
                let (_, problem) = said(verb, &folder, dry, &here());
                assert!(problem.is_some(), "{label}: {verb} (dry {dry}) says that the file is not Cursio's to change");
                assert_eq!(tree(&folder), before, "{label}: {verb} (dry {dry}) left the file as it was");
            }
        }
    }
}

#[test]
fn a_named_profile_is_the_persons_and_nothing_is_put_in_for_it() {
    let folder = a_persons_folder("omp_context_profile");
    let before = tree(&folder);
    for dry in [true, false] {
        let (lines, problem) = said("install", &folder, dry, &named("work"));
        assert!(lines.is_empty(), "{lines:?}");
        assert!(problem.is_some_and(|words| words.contains("work")), "the profile is named in what is said");
        assert_eq!(tree(&folder), before);
    }
    let (lines, problem) = said("status", &folder, false, &named("work"));
    assert_eq!(problem, None);
    assert!(lines.iter().any(|line| line.contains("work")), "{lines:?}");
    // A file of Cursio's that is already in the folder goes out where asked, whichever profile is selected.
    said("install", &folder, false, &here());
    let (_, problem) = said("uninstall", &folder, false, &named("work"));
    assert_eq!(problem, None);
    assert_eq!(tree(&folder), before);
}

#[test]
fn the_environment_names_the_profile_as_omp_does() {
    let env = |pairs: &'static [(&'static str, &'static str)]| move |name: &str| pairs.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string());
    assert_eq!(profile_of(env(&[])), None);
    assert_eq!(profile_of(env(&[("OMP_PROFILE", "work")])), Some("work".to_string()));
    assert_eq!(profile_of(env(&[("PI_PROFILE", "work")])), Some("work".to_string()), "the older word");
    assert_eq!(profile_of(env(&[("OMP_PROFILE", " work ")])), Some("work".to_string()));
    assert_eq!(profile_of(env(&[("OMP_PROFILE", "default")])), None);
    assert_eq!(profile_of(env(&[("OMP_PROFILE", "  ")])), None);
    // OMP_PROFILE wins where it is defined, even empty: omp reads no other word then.
    assert_eq!(profile_of(env(&[("OMP_PROFILE", ""), ("PI_PROFILE", "work")])), None);
    assert_eq!(profile_of(env(&[("OMP_PROFILE", "home"), ("PI_PROFILE", "work")])), Some("home".to_string()));
}

#[test]
fn an_omp_that_gives_no_breakdown_is_told_so_and_the_file_is_put_in_all_the_same() {
    let folder = fresh("omp_context_version");
    let lines = |version: Option<&str>| said("install", &folder, true, &Around { profile: None, version: version.map(str::to_string) }).0;
    let plain = lines(None).len();
    assert_eq!(lines(Some("19.0.0")).len(), plain + 1, "omp before {FIRST_WITH} gets a line of its own");
    assert_eq!(lines(Some("18.6.1")).len(), plain + 1);
    for fine in [FIRST_WITH, "19.7.1", "20.0.0", "not a version"] {
        assert_eq!(lines(Some(fine)).len(), plain, "{fine} says nothing more");
    }
    assert!(lines(Some("19.0.0")).iter().any(|line| line.contains("19.0.0")), "the version that was found is the one said");
    // The older omp is no reason to refuse: the PATH may find another omp than the one a Thread runs, and the file says nothing where there is no breakdown.
    let (_, problem) = said("install", &folder, true, &Around { profile: None, version: Some("19.0.0".to_string()) });
    assert_eq!(problem, None);
}

#[test]
fn the_file_has_the_mark_line_that_says_it_is_cursios_and_no_other_text_has_the_number() {
    assert_eq!(SOURCE.lines().next(), Some("// cursio-extension: omp-context 1"));
    assert_eq!(mine(SOURCE, SOURCE), Mine::Current);
    assert_eq!(mine(&format!("{SOURCE}// mine\n"), SOURCE), Mine::Edited);
    assert!(explain().contains(SOURCE), "the file for a hand to put in is the file that Cursio puts in");
}

#[test]
fn the_code_of_the_extension_runs_nothing_opens_nothing_and_touches_no_file() {
    let code: String = SOURCE.lines().map(|line| line.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    for word in [
        "import ", "require(", "child_process", "spawn", "exec(", "fetch(", "XMLHttpRequest", "WebSocket", "process.", "Bun.", "Deno.", "readFile", "writeFile", "fs.", "http", "eval(", "Function(", "setSettings",
        "settings", "env.", "localStorage",
    ] {
        assert!(!code.contains(word), "`{word}` is in the code of the extension, which is to run nothing and touch nothing");
    }
    // It speaks to omp by one call, and that one only: the status line under its own key.
    assert_eq!(code.matches(".setStatus(").count(), 1, "the one call that says the line");
    assert_eq!(code.matches("ctx.ui.").count(), 2, "the ui of omp is asked for nothing but setStatus (to see that it is there, and to say the line)");
}

#[test]
fn the_standing_of_the_file_is_one_value_that_a_page_can_choose_its_button_by() {
    let folder = fresh("omp_context_standing");
    assert_eq!(standing_in(&folder), Standing::Absent);
    said("install", &folder, false, &here());
    assert_eq!(standing_in(&folder), Standing::Current);
    let path = file_in(&folder);
    std::fs::write(&path, "// cursio-extension: omp-context 0\nexport default function () {}\n").unwrap();
    assert_eq!(standing_in(&folder), Standing::Older);
    // A file that is not Cursio's to change is left alone, and says which file it is.
    for text in [format!("{SOURCE}// a line of my own\n"), "export default function () {}\n".to_string()] {
        std::fs::write(&path, text).unwrap();
        let Standing::Left(why) = standing_in(&folder) else { panic!("a file that is not Cursio's to change is left alone") };
        assert!(why.contains(&path.display().to_string()), "it says which file: {why}");
    }
}

#[test]
fn where_the_extension_is_not_there_the_status_says_what_puts_it_there() {
    let folder = fresh("omp_context_status_absent");
    let (lines, problem) = said("status", &folder, false, &here());
    assert_eq!(problem, None);
    assert!(lines[0].contains(INSTALL_WITH) && lines[0].contains("--dry-run"), "the omission is answered with the command, and that it can be seen first: {lines:?}");
}

#[test]
fn what_is_said_of_omps_hooks_names_the_flag_that_has_the_extension() {
    for verb in [None, Some("install"), Some("uninstall"), Some("status")] {
        let words = optional_words(verb);
        assert!(words.contains("omp --context"), "{verb:?}: {words}");
        assert!(words.contains("Settings"), "{verb:?}: a person with no terminal is told where else it is: {words}");
    }
    assert!(optional_words(Some("install")).contains("--dry-run"), "install says that what it would write can be seen first");
}
