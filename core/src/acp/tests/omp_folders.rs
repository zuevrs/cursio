//! A folder that is added for a Thread of omp (`Add folder…`) reaches omp on the line that starts it, as omp's own flag.
//!
//! omp lists no `additionalDirectories` in what it says of itself, so the protocol's field is never told to it (`engine::can_extra_dirs`); its own `--help` lists `--add-dir=<value>`,
//! repeatable, and a program that is started with it works in the folders from its first moment. The words are a list for the program and not a line for a shell: a folder with a blank
//! in its name is one word, and nothing is quoted.

use super::omp_standin::{omp_rpc_options, work_folder};
use super::*;
use crate::acp::cli::{command_to_start, command_to_start_with_folders};
use crate::acp::options::{parsed_dirs, with_folder_flag};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

fn flag_for(dir: &Path) -> String {
    format!("--add-dir={}", dir.display())
}

#[test]
fn each_folder_is_one_word_of_its_own_after_the_words_that_were_there() {
    let line = words(&["omp", "--mode", "rpc"]);
    let dirs = [PathBuf::from("/work/shared"), PathBuf::from("/work/my docs")];
    assert_eq!(with_folder_flag(&line, "--add-dir", &dirs), words(&["omp", "--mode", "rpc", "--add-dir=/work/shared", "--add-dir=/work/my docs"]));
    assert_eq!(with_folder_flag(&line, "--add-dir", &[]), line, "no folder, no word");
}

#[test]
fn a_folder_that_the_line_names_already_is_not_named_again_in_either_spelling() {
    let line = words(&["omp", "--add-dir", "/work/shared", "--mode", "rpc", "--add-dir=/work/docs"]);
    let dirs = [PathBuf::from("/work/shared"), PathBuf::from("/work/docs"), PathBuf::from("/work/new")];
    assert_eq!(with_folder_flag(&line, "--add-dir", &dirs), [line.clone(), words(&["--add-dir=/work/new"])].concat());
    let twice = with_folder_flag(&words(&["omp"]), "--add-dir", &[PathBuf::from("/work/a"), PathBuf::from("/work/a")]);
    assert_eq!(twice, words(&["omp", "--add-dir=/work/a"]), "a folder that is given twice is told once");
}

#[test]
fn the_line_that_starts_omp_carries_the_folders_that_were_added() {
    let project = work_folder("omp-folders-project");
    let (shared, docs) = (work_folder("omp-folders-shared"), work_folder("omp-folders-docs"));
    let options = omp_rpc_options(&project, None);
    let started = command_to_start_with_folders(&options, &[shared.clone(), docs.clone()]);
    assert_eq!(started, [words(&["omp", "--mode", "rpc"]), vec![flag_for(&shared), flag_for(&docs)]].concat());
    // The words of the line as it was configured are the ones that a sign-in and a fall-back read: they stay as they were.
    assert_eq!(options.command, words(&["omp", "--mode", "rpc"]));
    // Nothing added, nothing changes: the start is the one that every Thread of omp had.
    assert_eq!(command_to_start_with_folders(&options, &[]), command_to_start(&options));
}

#[test]
fn the_line_a_window_types_for_omp_ends_as_an_omp_that_was_started_with_the_folder() {
    let project = work_folder("omp-folders-typed");
    let shared = work_folder("omp-folders-typed-shared");
    // The line as the window writes it for the next Thread: Cursio's own words, the folder among them, then omp's.
    let line = crate::agents::with_extra_folders("\"$CURSIO_BIN\" acp --name \"omp\" -- omp\r", std::slice::from_ref(&shared));
    // The folder is one word, in the quotes that the line puts round a path that needs them (every Windows path does, for its `\`; a Unix one does for a blank): it is taken out as it was
    // written before the line is cut at its blanks, and is the folder itself when the words are read.
    let folder = shared.to_string_lossy().into_owned();
    let line = line.replace(&crate::agents::quoted(&folder), "FOLDER");
    let args: Vec<String> = line.split_whitespace().skip(2).map(|word| if word == "FOLDER" { folder.clone() } else { word.trim_matches('"').to_string() }).collect();
    assert_eq!(args.first().map(String::as_str), Some("--name"), "{args:?}");
    let mut options = crate::acp::parse_args(&args, false, false, 80).expect("a line with a folder that is added");
    options.cwd = project;
    // What `run` does with an omp line before it starts the agent: it is omp's own protocol, in the mode that `omp_rpc` names.
    options.command = crate::acp::omp_rpc::resolve_omp_rpc_command(&options.command, options.omp_rpc).expect("omp's own protocol");
    options.omp_rpc = true;
    assert_eq!(parsed_dirs(), vec![shared.clone()], "the folder of the line is what the start is given");
    let started = command_to_start_with_folders(&options, &parsed_dirs());
    assert_eq!(started, [words(&["omp", "--mode", "rpc"]), vec![flag_for(&shared)]].concat());
}

#[test]
fn an_agent_that_is_not_omp_and_omp_in_its_other_way_are_started_as_they_were() {
    let project = work_folder("omp-folders-others");
    let shared = work_folder("omp-folders-others-shared");
    for line in [&["npx", "-y", "@agentclientprotocol/claude-agent-acp"][..], &["codex"][..], &["omp", "acp"][..]] {
        let options = Options { command: words(line), cwd: project.clone(), ..chatty() };
        assert_eq!(command_to_start_with_folders(&options, std::slice::from_ref(&shared)), command_to_start(&options), "{line:?}: no flag on a line that is not omp's own protocol");
    }
}
