//! What a person is told, at the places where the window and the commands tell of a failure of the disk or of a program: the cause in
//! plain words after what was being done (`io_words` has the words themselves, and its own tests). Each failure is one that the test
//! makes for itself in a folder of its own, and none of the lines may carry the system's `(os error N)`.

use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-error-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(feature = "gui")]
#[cfg(unix)]
#[test]
fn an_editor_that_will_not_start_says_why_in_plain_words() {
    use crate::editor::{Editor, failed};
    // The line says why it did not start and then what a person does about it (it used to stop at the reason).
    assert_eq!(
        failed(Editor::Zed, &std::io::Error::from_raw_os_error(libc::EACCES)),
        "Zed did not start: permission was denied. Try opening it yourself, or choose another editor in Settings, Projects"
    );
    // What the launcher wrote for itself is kept.
    assert_eq!(
        failed(Editor::VsCode, &std::io::Error::other("the launcher is not executable")),
        "VS Code did not start: the launcher is not executable. Try opening it yourself, or choose another editor in Settings, Projects"
    );
}

#[cfg(feature = "gui")]
#[cfg(unix)]
#[test]
fn the_tools_page_that_cannot_find_cursio_says_why_in_plain_words_and_what_to_do() {
    use crate::settings_ui::lost_program_words;
    assert_eq!(
        lost_program_words(&std::io::Error::from_raw_os_error(libc::ENOENT)),
        "Cursio cannot tell where its own program is: it is not there. Open Cursio again from its app and try again"
    );
    let said = lost_program_words(&std::io::Error::from_raw_os_error(libc::EACCES));
    assert!(said.contains("permission was denied") && !said.contains("os error"), "{said}");
    assert!(!said.contains("where is cursio"), "{said}");
}

#[cfg_attr(windows, ignore = "a file where a folder should be is told it is there already on Windows, not that part of the path is not a folder")]
#[test]
fn a_report_that_cannot_be_made_names_the_folder_and_says_why() {
    let dir = folder("report");
    let file = dir.join("file");
    std::fs::write(&file, "x").unwrap();
    let out = file.join("reports");
    let said = crate::report::make(Some(out.as_path())).expect_err("a report cannot be made inside a file");
    assert_eq!(said, format!("{}: part of the path is not a folder", out.display()));
    // The files of the report are written in a folder of its own: the same words where that folder cannot be made.
    let parts = crate::report::Parts { files: vec![("a.txt".to_string(), "x".to_string())] };
    let said = crate::report::write(&file, "report", &parts, false).expect_err("a report cannot be written inside a file");
    assert_eq!(said, format!("{}: part of the path is not a folder", file.join("report").display()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "gui")]
#[test]
fn a_hunk_that_cannot_be_put_back_says_which_file_and_why_in_plain_words() {
    use crate::chat_tools::{ToolHunk, apply_hunk};
    let dir = folder("hunk");
    let hunk = |path: &str| ToolHunk { index: 0, path: Some(path.to_string()), skipped_before: None, added: 0, removed: 0, lines: Vec::new() };
    assert_eq!(apply_hunk(&dir, None, &hunk("gone.rs"), true), Err("Reading gone.rs failed: it is not there".to_string()));
    std::fs::create_dir_all(dir.join("a_folder")).unwrap();
    assert_eq!(apply_hunk(&dir, None, &hunk("a_folder"), true), Err("Reading a_folder failed: it is a folder, not a file".to_string()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_the_library_reads_and_cannot_says_why_and_a_file_that_is_not_text_says_so() {
    let dir = folder("library");
    let bytes = dir.join("skill.md");
    std::fs::write(&bytes, [0xff, 0xfe, 0x00, 0x80]).unwrap();
    let said = crate::library_import::read_regular_capped(&bytes, 1024).unwrap_err();
    assert_eq!(said, format!("cannot read {}: it is not text that Cursio can read", bytes.display()));
    let gone = dir.join("gone.md");
    let said = crate::library_import::read_regular_capped(&gone, 1024).unwrap_err();
    assert_eq!(said, format!("cannot read {}: it is not there", gone.display()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_of_the_import_that_cannot_be_read_says_why() {
    let dir = folder("import");
    let said = crate::import::read_limited(&dir, 1024).unwrap_err();
    assert!(!said.contains("os error"), "{said}");
    let gone = dir.join("gone.conf");
    let said = crate::import::read_limited(&gone, 1024).unwrap_err();
    assert_eq!(said, format!("cannot read {}: it is not there", gone.display()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_of_the_project_that_cannot_be_read_says_why_in_plain_words() {
    let dir = folder("project");
    let gone = dir.join("gone.txt");
    assert_eq!(crate::disk::glance(&dir, "gone.txt", 1024, 10).err().as_deref(), Some("It cannot be read: it is not there."));
    assert_eq!(crate::project::page(&gone, None, None, 1024).err().as_deref(), Some("it cannot be read: it is not there"));
    let root = dir.join("gone-root");
    assert_eq!(crate::project::inside(&root, "x.txt").err().as_deref(), Some("the project's folder cannot be read: it is not there"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rotation_that_could_not_be_saved_says_so_and_why_in_the_note_of_a_rate_limit_and_in_the_command() {
    use crate::accounts::{RateLimitOutcome, add_in, run_in};
    use crate::sessions::Product;
    let dir = folder("rotation");
    add_in(&dir, Product::Claude, "work", 100).unwrap();
    add_in(&dir, Product::Claude, "team", 100).unwrap();
    // A folder where the file of the accounts should be: nothing can be written there.
    std::fs::remove_file(dir.join("accounts.json")).unwrap();
    std::fs::create_dir(dir.join("accounts.json")).unwrap();
    let args: Vec<String> = ["rotate", "claude", "work"].iter().map(|word| word.to_string()).collect();
    let said = run_in(&args, &dir, 101).unwrap_err();
    assert_eq!(said, "could not save the change: it is a folder, not a file");
    assert!(!said.contains("os error") && !said.contains("no ready"), "{said}");
    // The note of the rate limit says it after the profile that hit the limit, in the same words.
    let outcome = RateLimitOutcome {
        product: "claude".to_string(),
        exhausted_profile: "work".to_string(),
        next_profile: None,
        auto_rotated: false,
        handoff_env: None,
        not_saved: Some("permission was denied".to_string()),
    };
    assert_eq!(outcome.note(), "Rate limit reached on profile work; could not save the change: permission was denied");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn git_that_is_not_there_is_one_sentence_for_the_tools_the_checkpoints_and_the_diff_of_a_file() {
    // An agent reads it in the JSON of `cursio git`, one that runs `cursio checkpoint` reads it on its error line, and a person reads
    // it in the diff pane when git cannot be found for the file that was clicked: one fact, one sentence.
    let tools = crate::gitops::Error::NoGit.to_string();
    assert_eq!(tools, "git is not installed");
    assert_eq!(crate::checkpoint::Error::NoGit.to_string(), tools, "the checkpoints say it as the tools do");
    // What asks git for a file's diff (`disk::ask_git`) says the same, as it takes its words from the one place the other two do.
    assert_eq!(crate::disk::GIT_NOT_INSTALLED, tools);
}

#[test]
fn a_browser_that_is_not_there_is_one_sentence_for_the_card_the_pane_the_commands_and_the_tools_of_an_agent() {
    // Build259: the card in Settings and the browser pane say `sentence`, and `cursio browser` and the agent's tools (which run it) begin their line
    // with the same words and go on with what to do, in the one line, so that an agent can pass it on and never has a bare `not available` to guess from.
    use crate::browser::Standing;
    let gone = Standing::ChosenMissing { path: PathBuf::from("/gone/chrome") };
    assert_eq!(gone.sentence(), "The browser you chose is not there: /gone/chrome");
    for standing in [Standing::NotFound, gone, Standing::NotOnThisSystemYet] {
        let said = standing.problem().expect("none to run, so something to say");
        assert!(said.starts_with(&standing.sentence()), "{said}");
        assert!(!said.contains("os error") && !said.contains("not available") && !said.contains('\n'), "{said}");
    }
}

#[cfg(feature = "gui")]
#[test]
fn a_picture_of_the_screen_that_cannot_be_kept_says_why() {
    let dir = folder("region");
    let file = dir.join("file");
    std::fs::write(&file, "x").unwrap();
    let folder_asked = file.join("sub");
    let said = crate::region::take((0, 0, 1, 1), &folder_asked.join("shot.png"), true).unwrap_err();
    assert_eq!(said, format!("{} cannot be made: part of the path is not a folder", folder_asked.display()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_helper_that_asks_for_more_than_the_mode_its_manager_is_in_has_is_refused_with_the_mode_in_plain_words() {
    // Build76: a Manager's power follows the mode it is in now, so the refusal says which mode held the helper back, in the agent's own name for it.
    use crate::vendors::power::{Level, verdict_in};
    let manager = ["claude".to_string(), "--dangerously-skip-permissions".to_string()];
    let said = verdict_in(Level::Full, "lead", Some(&manager[..]), Some("plan")).unwrap_err();
    assert_eq!(
        said,
        "refused: a helper does not get more power than its Manager: it asked for full access and lead is in plan mode, which has less; ask the user to start it"
    );
    assert!(said.is_ascii() && !said.contains("os error"), "{said}");
}

#[test]
fn a_folder_that_a_start_is_asked_to_begin_in_and_is_gone_is_told_in_words_by_every_door() {
    // b438: `cursio acp --cwd DIR` said `DIR: No such file or directory (os error 2)` and the whole usage; b436: `spawn`, `agent start` and
    // `tab new` started in the folder of the server and said nothing. Now the doors say one thing, from one function (`start_folder`).
    let gone = "/nonexistent/cursio-error-words/work";
    let said = crate::acp::folder_line(std::path::Path::new(gone)).expect("a folder that is not there is something to say");
    assert_eq!(said, format!("cursio: acp: {gone} is not a folder: it is not there"));
    assert!(!said.contains("os error") && !said.contains("usage") && !said.contains('\n'), "{said}");
    assert_eq!(crate::start_folder::check(gone), Err(format!("{gone} is not a folder: it is not there")));
}

// The places of the plugin commands, the hooks, the worktrees, the checkpoints and the machine verbs (fix132 r4).
#[path = "error_words_plugins_tests.rs"]
mod plugins;
