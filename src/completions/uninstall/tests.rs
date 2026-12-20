//! Tests only: what `completions uninstall` finds in an rc file and cuts out of it, and what it does to a file. The bytes are as they are on a disk. Nothing here reads
//! the environment or a home: the files are in a folder of the test's own. What it does against a whole home (every shell, install and then uninstall) is
//! `agent_files_tests::completions_uninstall_tests`, which runs in a child process with a home of its own.

use super::*;
use crate::completions::{USAGE, command, script};
use crate::testkit::scratch::Scratch;

/// What `install` appends to the rc file of zsh whose folder is `folder`: a blank line, the comment, and the two lines.
fn zsh_block(folder: &str) -> String {
    format!("\n{MARKER}\nfpath=({folder} $fpath)\nautoload -Uz compinit && compinit\n")
}

fn bash_block() -> String {
    format!("\n{MARKER}\n[ -f ~/.local/share/bash-completion/completions/cursio ] && . ~/.local/share/bash-completion/completions/cursio\n")
}

/// The bytes that are left of `bytes` when the blocks of `shell` are cut.
fn cut(shell: Shell, bytes: &[u8]) -> Vec<u8> {
    without(bytes, &blocks_in(shell, bytes).cuts)
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn ask(shell: &[Shell], dry: bool) -> Ask<'_> {
    Ask { shells: shell, named: false, folder: None, dry, summary: false }
}

// ---- the lines install writes are the lines that are looked for ------------------------------------------------------------------

#[test]
fn the_lines_that_install_writes_are_the_lines_that_uninstall_knows_by_their_shape() {
    // `plan` is what `install` adds and where: for each shell that has an rc file its lines are as many as `lines_under_the_marker` says and each has the shape that is
    // looked for, so a change of the words of `install` that is not made here too is red here, and not a block that is never found.
    let home = Path::new("/Users/me");
    for shell in SHELLS {
        let lines = plan(shell, home, None, &[], &|_| false).rc.map(|rc| rc.lines).unwrap_or_default();
        assert_eq!(lines.len(), lines_under_the_marker(shell), "{shell:?}: {lines:?}");
        for (at, line) in lines.iter().enumerate() {
            assert!(is_an_install_line(shell, at, line), "{shell:?}, line {at}: {line}");
        }
    }
}

#[test]
fn a_line_of_the_person_that_looks_like_one_of_installs_is_not_one() {
    for (shell, at, line) in [
        (Shell::Zsh, 0, "fpath=(~/mine $fpath) # kept"),
        (Shell::Zsh, 0, "export FPATH=~/mine"),
        (Shell::Zsh, 1, "autoload -Uz compinit"),
        (Shell::Zsh, 2, "autoload -Uz compinit && compinit"),
        (Shell::Bash, 0, "[ -f ~/a/cursio ] && . ~/b/cursio"),
        (Shell::Bash, 0, "source ~/.local/share/bash-completion/completions/cursio"),
        (Shell::Bash, 0, "[ -f ~/a/other ] && . ~/a/other"),
        (Shell::Fish, 0, "complete -c cursio"),
        (Shell::PowerShell, 0, ". ~/cursio-completions.ps1"),
    ] {
        assert!(!is_an_install_line(shell, at, line), "{shell:?}, line {at}: {line}");
    }
}

// ---- what is cut -------------------------------------------------------------------------------------------------------------------

#[test]
fn the_block_install_wrote_is_cut_and_every_other_byte_stays() {
    let mine = "# mine\nexport EDITOR=vi\n";
    let with = format!("{mine}{}", zsh_block(ZSH_FOLDER));
    assert_eq!(cut(Shell::Zsh, with.as_bytes()), mine.as_bytes());
    let bash = format!("export PAGER=less\n{}", bash_block());
    assert_eq!(cut(Shell::Bash, bash.as_bytes()), b"export PAGER=less\n");
    // Lines that the person added before and after it stay with it gone; the blank line that was theirs and not install's stays too.
    let around = format!("export A=1\n\nalias ll='ls -l'\n{}alias la='ls -a'\nexport B=2\n", zsh_block(ZSH_FOLDER));
    assert_eq!(cut(Shell::Zsh, around.as_bytes()), b"export A=1\n\nalias ll='ls -l'\nalias la='ls -a'\nexport B=2\n");
    // A file that begins with the block (an rc file that was not there) is left empty, and is there.
    assert_eq!(cut(Shell::Zsh, zsh_block(ZSH_FOLDER).as_bytes()), b"");
}

#[test]
fn a_file_that_had_no_end_to_its_last_line_has_the_end_that_install_gave_it() {
    // `install` ends such a line before it adds the blank one, so what comes back is the person's lines with their last line ended: the one byte that install added.
    let before = "export A=1";
    let after_install = format!("{before}\n{}", zsh_block(ZSH_FOLDER));
    assert_eq!(cut(Shell::Zsh, after_install.as_bytes()), b"export A=1\n");
}

#[test]
fn line_ends_of_other_kinds_and_bytes_that_are_not_text_are_kept_as_they_are() {
    // The lines of a file that was written on Windows and the block, which `install` ends with a bare line feed: the CRLF of the person's lines stays.
    let crlf = format!("export A=1\r\nexport B=2\r\n{}", zsh_block(ZSH_FOLDER));
    assert_eq!(cut(Shell::Zsh, crlf.as_bytes()), b"export A=1\r\nexport B=2\r\n");
    // A letter in Latin-1 in a comment is not UTF-8, and is still the person's whole shell.
    let mut latin = b"# caf\xe9\nexport A=1\n".to_vec();
    latin.extend_from_slice(zsh_block(ZSH_FOLDER).as_bytes());
    assert_eq!(cut(Shell::Zsh, &latin), b"# caf\xe9\nexport A=1\n");
    // A byte order mark at the head of the file is the person's.
    let mut bom = b"\xef\xbb\xbfexport A=1\n".to_vec();
    bom.extend_from_slice(zsh_block(ZSH_FOLDER).as_bytes());
    assert_eq!(cut(Shell::Zsh, &bom), b"\xef\xbb\xbfexport A=1\n");
}

#[test]
fn the_blank_line_before_the_comment_goes_only_when_there_is_one() {
    // The person took the blank line out: the comment and the lines go, and the line before them is not touched.
    let tight = format!("export A=1\n{MARKER}\nfpath=(~/.zsh/completions $fpath)\nautoload -Uz compinit && compinit\nexport B=2\n");
    assert_eq!(cut(Shell::Zsh, tight.as_bytes()), b"export A=1\nexport B=2\n");
    // The comment is the first line of the file.
    let first = format!("{MARKER}\nfpath=(~/.zsh/completions $fpath)\nautoload -Uz compinit && compinit\nexport B=2\n");
    assert_eq!(cut(Shell::Zsh, first.as_bytes()), b"export B=2\n");
}

#[test]
fn a_block_that_the_person_changed_is_left_whole_and_said() {
    // The first line is install's and the second is not: the lines under the comment are not the ones that install writes, so all of it is the person's.
    let changed = format!("export A=1\n\n{MARKER}\nfpath=(~/.zsh/completions $fpath)\nautoload -Uz compinit\n");
    let blocks = blocks_in(Shell::Zsh, changed.as_bytes());
    assert!(blocks.cuts.is_empty(), "{blocks:?}");
    assert_eq!(blocks.edited, [3]);
    // A comment with nothing under it, at the end of the file.
    let bare = format!("export A=1\n{MARKER}\n");
    assert_eq!(blocks_in(Shell::Zsh, bare.as_bytes()).edited, [2]);
    // A comment of the person's that only begins like it is not install's, and is not said.
    let like = format!("{MARKER} (mine)\nfpath=(~/.zsh/completions $fpath)\nautoload -Uz compinit && compinit\n");
    let blocks = blocks_in(Shell::Zsh, like.as_bytes());
    assert!(blocks.cuts.is_empty() && blocks.edited.is_empty(), "{blocks:?}");
}

#[test]
fn the_same_two_lines_without_the_comment_are_the_persons_own() {
    // What a person wrote by hand before they ever ran `install` has no comment of install's over it, and install would have found the lines there (`has_line`) and
    // added nothing: there is nothing of install's to take out.
    let own = "fpath=(~/.zsh/completions $fpath)\nautoload -Uz compinit && compinit\n";
    assert!(blocks_in(Shell::Zsh, own.as_bytes()).cuts.is_empty());
    assert_eq!(cut(Shell::Zsh, own.as_bytes()), own.as_bytes());
}

#[test]
fn two_blocks_are_both_cut_and_the_folders_they_name_are_told() {
    let twice = format!("export A=1\n{}export B=2\n{}", zsh_block("~/.zsh/completions"), zsh_block("/opt/mine"));
    let blocks = blocks_in(Shell::Zsh, twice.as_bytes());
    assert_eq!(blocks.cuts.len(), 2);
    assert_eq!(without(twice.as_bytes(), &blocks.cuts), b"export A=1\nexport B=2\n");
    assert_eq!(blocks.first_lines, ["fpath=(~/.zsh/completions $fpath)", "fpath=(/opt/mine $fpath)"]);
    assert_eq!(folder_of_line(Path::new("/Users/me"), &blocks.first_lines[0]), Some(PathBuf::from("/Users/me/.zsh/completions")));
    assert_eq!(folder_of_line(Path::new("/Users/me"), &blocks.first_lines[1]), Some(PathBuf::from("/opt/mine")));
    assert_eq!(folder_of_line(Path::new("/Users/me"), "export A=1"), None);
}

// ---- what is done to a file --------------------------------------------------------------------------------------------------------

fn run_on_file(file: &Path, dry: bool) -> (Outcome, String) {
    let home = file.parent().unwrap().to_path_buf();
    let mut out = Vec::new();
    let mut outcome = Outcome::default();
    blocks_of_file(&ask(&[Shell::Zsh], dry), Shell::Zsh, &home, file, &mut Vec::new(), &mut outcome, &mut out);
    (outcome, String::from_utf8(out).unwrap())
}

#[test]
fn a_dry_run_says_what_it_would_cut_and_cuts_nothing() {
    let scratch = Scratch::new("completions-uninstall-dry");
    let dir = scratch.create();
    let rc = dir.join(".zshrc");
    let text = format!("export A=1\n{}", zsh_block(ZSH_FOLDER));
    std::fs::write(&rc, &text).unwrap();
    let (outcome, said) = run_on_file(&rc, true);
    assert_eq!((outcome.taken, outcome.left.len(), outcome.failed.len()), (1, 0, 0), "{said}");
    assert!(said.starts_with("Would take out the comment and the 2 lines under it"), "{said}");
    assert_eq!(std::fs::read_to_string(&rc).unwrap(), text);
}

#[test]
fn the_cut_is_written_whole_and_a_second_look_finds_nothing() {
    let scratch = Scratch::new("completions-uninstall-cut");
    let dir = scratch.create();
    let rc = dir.join(".zshrc");
    std::fs::write(&rc, format!("export A=1\n{}export B=2\n", zsh_block(ZSH_FOLDER))).unwrap();
    let (outcome, said) = run_on_file(&rc, false);
    assert_eq!(outcome.taken, 1, "{said}");
    assert!(said.starts_with("Took out the comment and the 2 lines under it"), "{said}");
    assert_eq!(std::fs::read_to_string(&rc).unwrap(), "export A=1\nexport B=2\n");
    let (again, said) = run_on_file(&rc, false);
    assert_eq!((again.taken, said.as_str()), (0, ""));
}

#[cfg(unix)]
#[test]
fn the_file_keeps_its_mode_and_a_link_to_it_stays_a_link() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("completions-uninstall-mode");
    let dir = scratch.create();
    let real = dir.join("dotfiles").join("zshrc");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, format!("export A=1\n{}", zsh_block(ZSH_FOLDER))).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
    let link = dir.join(".zshrc");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert_eq!(take_block(&link, Shell::Zsh), Ok(1));
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link was replaced by a file");
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "export A=1\n");
    assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o7777, 0o640);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_read_only_is_refused_and_left_as_it_is() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("completions-uninstall-readonly");
    let dir = scratch.create();
    let rc = dir.join(".zshrc");
    let text = format!("export A=1\n{}", zsh_block(ZSH_FOLDER));
    std::fs::write(&rc, &text).unwrap();
    std::fs::set_permissions(&rc, std::fs::Permissions::from_mode(0o444)).unwrap();
    let (outcome, said) = run_on_file(&rc, false);
    assert_eq!((outcome.taken, outcome.failed.len()), (0, 1), "{said}");
    assert!(said.starts_with("Not done: "), "{said}");
    assert_eq!(std::fs::read_to_string(&rc).unwrap(), text);
}

// ---- the scripts -------------------------------------------------------------------------------------------------------------------

#[test]
fn only_a_plain_file_with_the_line_of_cursio_in_its_head_is_a_script_of_ours() {
    let scratch = Scratch::new("completions-uninstall-script");
    let dir = scratch.create();
    let ours = dir.join("_cursio");
    std::fs::write(&ours, script(Shell::Zsh)).unwrap();
    assert!(matches!(script_at(Shell::Zsh, &ours), Script::Ours));
    // The script of another shell is not the one that this shell's install writes.
    assert!(matches!(script_at(Shell::Bash, &ours), Script::Left(_)));
    let theirs = dir.join("theirs");
    std::fs::write(&theirs, "#compdef cursio\n_arguments '*: :_files'\n").unwrap();
    assert!(matches!(script_at(Shell::Zsh, &theirs), Script::Left(_)));
    assert!(matches!(script_at(Shell::Zsh, &dir.join("nothing")), Script::Absent));
    let folder = dir.join("a-folder");
    std::fs::create_dir(&folder).unwrap();
    assert!(matches!(script_at(Shell::Zsh, &folder), Script::Left(_)));
    #[cfg(unix)]
    {
        let link = dir.join("a-link");
        std::os::unix::fs::symlink(&ours, &link).unwrap();
        assert!(matches!(script_at(Shell::Zsh, &link), Script::Left(_)), "a link is the person's, even one that goes to a script of ours");
    }
}

/// A run for PowerShell that is told the folder (`--dir`), so that no rc file and no home is looked at. The script is `cursio-completions.ps1` in that folder.
fn run_in_folder(dir: &Path, dry: bool) -> (Outcome, String) {
    let ask = Ask { shells: &[Shell::PowerShell], named: true, folder: Some(dir), dry, summary: true };
    let mut out = Vec::new();
    let outcome = run(&ask, dir, &[], &mut out);
    (outcome, String::from_utf8(out).unwrap())
}

#[test]
fn a_script_that_became_the_persons_between_the_preview_and_the_press_is_left_whole_and_so_is_their_profile() {
    let scratch = Scratch::new("completions-uninstall-swapped");
    let dir = scratch.create();
    let file = dir.join("cursio-completions.ps1");
    // The profile is the person's: a line that loads the script stands among lines that are not Cursio's, as an editor of Windows ends them.
    let profile = dir.join("Microsoft.PowerShell_profile.ps1");
    let profile_text = format!("Set-Alias g git\r\n. '{}'\r\nfunction prompt {{ 'PS> ' }}\r\n", file.display());
    std::fs::write(&profile, &profile_text).unwrap();
    std::fs::write(&file, script(Shell::PowerShell)).unwrap();
    // The preview names the script as Cursio's, and takes nothing.
    let (preview, said) = run_in_folder(dir, true);
    assert_eq!((preview.taken, preview.left.len(), preview.failed.len()), (1, 0, 0), "{said}");
    assert!(said.starts_with("Would take out the powershell completions: "), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), script(Shell::PowerShell));
    // Before the press, the person puts a script of their own in its place: whose it is is read again when the press is made.
    let theirs = "function Invoke-Cursio { cursio --my-way @args }\r\n";
    std::fs::write(&file, theirs).unwrap();
    let (pressed, said) = run_in_folder(dir, false);
    assert_eq!((pressed.taken, pressed.left.len(), pressed.failed.len()), (0, 1, 0), "{said}");
    assert!(said.starts_with("Left ") && said.contains("it is not a script that Cursio made"), "{said}");
    assert!(!said.contains("Took out"), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), theirs, "what stands there now is left as it is");
    // Pressed again, it says the same and changes nothing.
    let (again, said) = run_in_folder(dir, false);
    assert_eq!((again.taken, again.left.len(), again.failed.len()), (0, 1, 0), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), theirs);
    assert_eq!(std::fs::read_to_string(&profile).unwrap(), profile_text, "the profile of the person is never written");
}

#[cfg(windows)]
#[test]
fn a_script_that_a_program_holds_is_not_done_and_the_next_press_takes_it_out_once_the_program_lets_go() {
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = Scratch::new("completions-uninstall-held");
    let dir = scratch.create();
    let file = dir.join("cursio-completions.ps1");
    std::fs::write(&file, script(Shell::PowerShell)).unwrap();
    // A program that has the file open lets reads through and no delete (share mode 1 is `FILE_SHARE_READ`).
    let holder = std::fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
    let (stuck, said) = run_in_folder(dir, false);
    assert_eq!((stuck.taken, stuck.left.len(), stuck.failed.len()), (0, 0, 1), "{said}");
    assert!(said.starts_with("Not done: "), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), script(Shell::PowerShell), "the script is whole where it was");
    // The program lets go, and the press that is made again takes the script out.
    drop(holder);
    let (done, said) = run_in_folder(dir, false);
    assert_eq!((done.taken, done.left.len(), done.failed.len()), (1, 0, 0), "{said}");
    assert!(!file.exists(), "{said}");
}

// ---- the verb ----------------------------------------------------------------------------------------------------------------------

#[test]
fn the_verb_refuses_what_it_does_not_take_before_it_looks_at_any_file() {
    // Each of these ends at the words, with the usage and the code 2, and none of them reads a home.
    for words in [
        &["install", "--dry-run"][..],
        &["uninstall", "csh"],
        &["uninstall", "zsh", "bash"],
        &["zsh", "--dry-run"],
        &["--dry-run"],
        &["uninstall", "--dir"],
    ] {
        assert_eq!(command(&args(words)), 2, "{words:?}");
    }
}

#[test]
fn the_usage_says_the_way_back_beside_the_way_in() {
    assert!(USAGE.contains("cursio completions uninstall [zsh|bash|fish|powershell] [--dry-run] [--dir DIR]"), "{USAGE}");
    assert!(USAGE.contains("--dry-run says what it would take out and takes nothing"), "{USAGE}");
}

const ZSH_FOLDER: &str = "~/.zsh/completions";
