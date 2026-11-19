//! What the writer of the settings sheet does with a file, on throwaway Codex files in a throwaway home: it changes ONE value and keeps the rest as
//! it stands. Each test compares the whole file, so a comment, a blank line, a key it does not know or the token of a provider that goes missing or
//! moves shows as a difference. What it refuses is in `refusal_tests`. No real Codex runs here, and no file of the person who runs the tests is read.

use super::*;
use crate::agent_sheet::test_home::TestHome;

pub(super) const APPROVAL: &[&str] = &["approval_policy"];
pub(super) const SANDBOX: &[&str] = &["sandbox_mode"];
pub(super) const NETWORK: &[&str] = &["sandbox_workspace_write", "network_access"];
pub(super) const EFFORT: &[&str] = &["model_reasoning_effort"];
pub(super) const DAY: &str = "2026-11-10";

/// A token that a real file holds under a provider: a fake. It must come out of every change where it went in, and be in no sentence.
pub(super) const FAKE: &str = "FAKE-SECRET-VALUE-0042";

/// A file as a person keeps one: comments above keys and at the end of a line, blank lines, a table of the sandbox, a provider with a token and a server.
pub(super) const RICH: &str = "# Codex settings, kept by hand.\nmodel = \"gpt-5\"          # the model of a new Thread\n\n# How much it asks.\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\" # a project's files only\n\n[sandbox_workspace_write]\n# Commands reach the network only when this is on.\nnetwork_access = false\n\n[model_providers.acme]\nname = \"Acme\"\nexperimental_bearer_token = \"FAKE-SECRET-VALUE-0042\"\n\n[mcp_servers.cursio]\ncommand = \"/opt/cursio\"\nargs = [\"mcp\"]\n";

/// A Codex folder in a throwaway home. Its backups are kept in the home too, outside the Codex folder, as Cursio's own folder is outside it.
pub(super) struct Bench {
    pub home: TestHome,
    pub file: PathBuf,
    pub copies: PathBuf,
}

impl Bench {
    /// A home with `.codex/config.toml` holding `text`.
    pub fn with(name: &str, text: &str) -> Bench {
        let home = TestHome::new(name);
        let file = home.write(".codex/config.toml", text);
        let copies = home.path("cursio/settings-backups/codex");
        Bench { home, file, copies }
    }

    /// A home with the folder of Codex and no file in it.
    pub fn without_file(name: &str) -> Bench {
        let home = TestHome::new(name);
        std::fs::create_dir_all(home.path(".codex")).unwrap();
        let file = home.path(".codex/config.toml");
        let copies = home.path("cursio/settings-backups/codex");
        Bench { home, file, copies }
    }

    /// A home that has nothing of Codex at all.
    pub fn without_folder(name: &str) -> Bench {
        let home = TestHome::new(name);
        let file = home.path(".codex/config.toml");
        let copies = home.path("cursio/settings-backups/codex");
        Bench { home, file, copies }
    }

    pub fn place(&self, day: &str) -> Place<'_> {
        Place { vendor: VendorId::Codex, file: &self.file, copies: self.copies.clone(), day: day.to_string() }
    }

    pub fn set(&self, path: &[&str], put: Put<'_>) -> Result<Done, Refusal> {
        change(&self.place(DAY), path, Act::Set(put))
    }

    pub fn unset(&self, path: &[&str]) -> Result<Done, Refusal> {
        change(&self.place(DAY), path, Act::Unset)
    }

    pub fn back(&self, path: &[&str], was: &Was) -> Result<Done, Refusal> {
        change(&self.place(DAY), path, Act::Back(was))
    }

    pub fn text(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap()
    }

    /// The names in the folder of Codex: nothing but the file stays there (no backup, no piece of a write).
    pub fn in_the_folder(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.file.parent().unwrap()).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// The names in the folder of backups, in order.
    pub fn copy_names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.copies).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// The name that the backup of the day `age` days before `DAY` has.
    pub fn copy_of(&self, age: i64) -> String {
        let (year, month, day) = crate::zone::civil_from_days(crate::zone::days_from_civil(2026, 11, 10) - age);
        copy_name(&self.file, &format!("{year:04}-{month:02}-{day:02}"))
    }

    /// A file in the folder of backups, as an earlier change left it or as somebody put it there.
    pub fn leave(&self, name: &str) {
        std::fs::create_dir_all(&self.copies).unwrap();
        std::fs::write(self.copies.join(name), "an earlier text").unwrap();
    }
}

#[test]
fn a_change_alters_one_value_and_keeps_every_comment_blank_line_unknown_key_and_the_token() {
    let bench = Bench::with("write-rich", RICH);
    let done = bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert_eq!(done, Done { was: Was::Value("\"on-request\"".to_string()), changed: true });
    assert_eq!(bench.text(), RICH.replacen("approval_policy = \"on-request\"", "approval_policy = \"never\"", 1));
    // The comment at the end of the line stays on the line of its value, and the table of the sandbox is changed in the place it is.
    bench.set(SANDBOX, Put::Word("read-only")).unwrap();
    bench.set(NETWORK, Put::Flag(true)).unwrap();
    let expected = RICH
        .replacen("approval_policy = \"on-request\"", "approval_policy = \"never\"", 1)
        .replacen("sandbox_mode = \"workspace-write\" #", "sandbox_mode = \"read-only\" #", 1)
        .replacen("network_access = false", "network_access = true", 1);
    assert_eq!(bench.text(), expected);
    assert!(bench.text().contains(FAKE), "the token of the provider is where it was");
    assert_eq!(bench.text().matches("[sandbox_workspace_write]").count(), 1, "the table that is there is used, and no second one is made");
}

#[test]
fn a_key_that_is_not_there_goes_after_the_keys_of_its_table_and_before_the_first_table() {
    let bench = Bench::with("write-new-root-key", RICH);
    let done = bench.set(EFFORT, Put::Word("high")).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: true });
    assert_eq!(bench.text(), RICH.replacen("# a project's files only\n", "# a project's files only\nmodel_reasoning_effort = \"high\"\n", 1));
    // Back to no key: the file is as it was, to the byte.
    let undone = bench.back(EFFORT, &Was::Unset).unwrap();
    assert!(undone.changed);
    assert_eq!(bench.text(), RICH);
}

#[test]
fn a_table_is_made_only_for_a_key_that_needs_one_and_taken_away_when_the_key_goes() {
    let before = "model = \"x\" # m\n\n# servers\n[mcp_servers.a]\ncommand = \"x\"\n";
    let bench = Bench::with("write-new-table", before);
    let done = bench.set(NETWORK, Put::Flag(true)).unwrap();
    assert_eq!(done.was, Was::Unset);
    assert_eq!(bench.text(), format!("{before}\n[sandbox_workspace_write]\nnetwork_access = true\n"));
    // Taking the key out again leaves no empty table behind: the file is what it was.
    let undone = bench.back(NETWORK, &Was::Unset).unwrap();
    assert!(undone.changed);
    assert_eq!(bench.text(), before);
}

#[test]
fn a_key_in_an_inline_table_and_a_dotted_key_are_changed_where_they_stand() {
    let bench = Bench::with("write-inline", "sandbox_workspace_write = { network_access = false }\n");
    bench.set(NETWORK, Put::Flag(true)).unwrap();
    assert_eq!(bench.text(), "sandbox_workspace_write = { network_access = true }\n");
    let bench = Bench::with("write-dotted", "# top\nsandbox_workspace_write.network_access = false # why\nmodel = \"x\"\n");
    bench.set(NETWORK, Put::Flag(true)).unwrap();
    assert_eq!(bench.text(), "# top\nsandbox_workspace_write.network_access = true # why\nmodel = \"x\"\n");
}

#[test]
fn taking_a_key_out_keeps_its_comments_and_the_blank_lines_above_it() {
    let bench = Bench::with("write-unset", RICH);
    let done = bench.unset(APPROVAL).unwrap();
    assert_eq!(done, Done { was: Was::Value("\"on-request\"".to_string()), changed: true });
    // The lines that stood above the key go to the key after it, so the file is the old one without that line.
    assert_eq!(bench.text(), RICH.replacen("approval_policy = \"on-request\"\n", "", 1));
    // The comment at the end of a key's line is a line of its own once the key is gone.
    bench.unset(SANDBOX).unwrap();
    assert_eq!(bench.text(), RICH.replacen("approval_policy = \"on-request\"\n", "", 1).replacen("sandbox_mode = \"workspace-write\" # a project's files only\n", "# a project's files only\n", 1));
    assert!(bench.text().contains(FAKE));
}

#[test]
fn a_comment_that_has_no_key_to_stand_beside_is_kept_at_the_end_of_the_file() {
    let bench = Bench::with("write-unset-only", "# a\napproval_policy = \"never\" # i\n");
    bench.unset(APPROVAL).unwrap();
    assert_eq!(bench.text(), "# a\n# i\n");
    // A table that has a comment of its own stays when its key goes; one with none goes with it.
    let bench = Bench::with("write-unset-table", "model = \"x\"\n\n# net\n[sandbox_workspace_write]\nnetwork_access = true # why\n\n[other]\ny = 1\n");
    bench.unset(NETWORK).unwrap();
    assert_eq!(bench.text(), "model = \"x\"\n\n# net\n[sandbox_workspace_write]\n# why\n\n[other]\ny = 1\n");
    let bench = Bench::with("write-unset-quiet-table", "model = \"x\"\n\n[sandbox_workspace_write]\nnetwork_access = true\n\n[other]\ny = 1\n");
    bench.unset(NETWORK).unwrap();
    assert_eq!(bench.text(), "model = \"x\"\n\n[other]\ny = 1\n");
}

#[test]
fn taking_out_a_dotted_key_hands_its_comments_to_the_next_key() {
    let bench = Bench::with("write-unset-dotted", "# top\n\n# above dotted\nsandbox_workspace_write.network_access = true # why\nmodel = \"x\"\n");
    bench.unset(NETWORK).unwrap();
    assert_eq!(bench.text(), "# top\n\n# above dotted\n# why\nmodel = \"x\"\n");
}

#[test]
fn a_value_that_was_a_literal_string_is_put_back_as_a_literal_string_with_its_comment() {
    let before = "approval_policy = 'never'   # keep\n";
    let bench = Bench::with("write-literal", before);
    let done = bench.set(APPROVAL, Put::Word("on-request")).unwrap();
    assert_eq!(done.was, Was::Value("'never'".to_string()));
    assert_eq!(bench.text(), "approval_policy = \"on-request\"   # keep\n");
    bench.back(APPROVAL, &done.was).unwrap();
    assert_eq!(bench.text(), before, "an undo gives back the value as it was spelled, with the spaces and the comment after it");
}

#[test]
fn a_number_where_a_word_goes_is_replaced_and_put_back_as_a_number() {
    let bench = Bench::with("write-number", "approval_policy = 3\n");
    let done = bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert_eq!(done.was, Was::Value("3".to_string()));
    bench.back(APPROVAL, &done.was).unwrap();
    assert_eq!(bench.text(), "approval_policy = 3\n");
}

#[test]
fn what_the_file_already_says_changes_nothing_and_keeps_no_backup() {
    let bench = Bench::with("write-same", RICH);
    let done = bench.set(APPROVAL, Put::Word("on-request")).unwrap();
    assert_eq!(done, Done { was: Was::Value("\"on-request\"".to_string()), changed: false });
    assert_eq!(bench.text(), RICH);
    // And no key to take out is nothing to do.
    let done = bench.unset(EFFORT).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: false });
    assert_eq!(bench.text(), RICH);
    assert!(!bench.copies.exists(), "no change, no backup");
}

#[test]
fn the_first_change_of_a_day_keeps_the_file_as_it_stood_and_a_later_one_of_that_day_does_not_replace_it() {
    let bench = Bench::with("write-days", RICH);
    change(&bench.place("2026-11-10"), APPROVAL, Act::Set(Put::Word("never"))).unwrap();
    let first = bench.copies.join("config-2026-11-10.toml");
    assert_eq!(std::fs::read_to_string(&first).unwrap(), RICH, "the text before the change, to the byte, token and comments and all");
    change(&bench.place("2026-11-10"), SANDBOX, Act::Set(Put::Word("read-only"))).unwrap();
    assert_eq!(std::fs::read_to_string(&first).unwrap(), RICH, "how the file stood when the day began");
    // The next day has a copy of its own, of what the file was when that day began.
    let after_the_first_day = bench.text();
    change(&bench.place("2026-11-11"), EFFORT, Act::Set(Put::Word("low"))).unwrap();
    assert_eq!(std::fs::read_to_string(bench.copies.join("config-2026-11-11.toml")).unwrap(), after_the_first_day);
    let mut names: Vec<String> = std::fs::read_dir(&bench.copies).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["config-2026-11-10.toml", "config-2026-11-11.toml"]);
    // Nothing is kept beside the person's file.
    assert_eq!(bench.in_the_folder(), ["config.toml"]);
}

#[test]
fn the_backup_has_the_mode_of_the_file_and_nobody_else_may_read_it() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let bench = Bench::with("write-copy-mode", RICH);
        std::fs::set_permissions(&bench.file, std::fs::Permissions::from_mode(0o600)).unwrap();
        bench.set(APPROVAL, Put::Word("never")).unwrap();
        let copy = bench.copies.join("config-2026-11-10.toml");
        assert_eq!(std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777, 0o600, "a copy of a file that holds a token is as private as the file");
        assert_eq!(std::fs::metadata(&bench.copies).unwrap().permissions().mode() & 0o777, 0o700, "and so is the folder it is in");
    }
}

#[test]
fn the_mode_of_the_file_stays_and_a_new_file_is_for_the_person_alone() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        for mode in [0o600, 0o640, 0o644] {
            let bench = Bench::with(&format!("write-mode-{mode:o}"), RICH);
            std::fs::set_permissions(&bench.file, std::fs::Permissions::from_mode(mode)).unwrap();
            bench.set(NETWORK, Put::Flag(true)).unwrap();
            assert_eq!(std::fs::metadata(&bench.file).unwrap().permissions().mode() & 0o7777, mode, "{mode:o} stays");
            assert_eq!(bench.in_the_folder(), ["config.toml"], "no piece of the write is left beside the file");
        }
        let bench = Bench::without_file("write-new-mode");
        bench.set(APPROVAL, Put::Word("never")).unwrap();
        assert_eq!(std::fs::metadata(&bench.file).unwrap().permissions().mode() & 0o7777, 0o600);
    }
}

#[test]
fn a_file_that_is_a_link_stays_a_link_and_the_file_it_points_at_is_the_one_that_changes() {
    #[cfg(unix)]
    {
        let bench = Bench::without_file("write-link");
        let kept = bench.home.write("dotfiles/codex.toml", RICH);
        std::os::unix::fs::symlink(&kept, &bench.file).unwrap();
        bench.set(APPROVAL, Put::Word("never")).unwrap();
        assert!(std::fs::symlink_metadata(&bench.file).unwrap().file_type().is_symlink(), "the link in the folder of Codex is still a link");
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), RICH.replacen("approval_policy = \"on-request\"", "approval_policy = \"never\"", 1));
        assert_eq!(std::fs::read_to_string(bench.copies.join("config-2026-11-10.toml")).unwrap(), RICH, "and the backup is of the file the link leads to");
    }
}

#[test]
fn a_file_with_crlf_lines_keeps_them_on_every_line_and_a_byte_order_mark_stays() {
    let crlf = RICH.replace('\n', "\r\n");
    let bench = Bench::with("write-crlf", &crlf);
    bench.set(EFFORT, Put::Word("medium")).unwrap();
    let text = bench.text();
    assert!(!text.replace("\r\n", "").contains('\n') && !text.replace("\r\n", "").contains('\r'), "every line ends the same way as before: {text:?}");
    assert_eq!(text.replace("\r\n", "\n"), RICH.replacen("# a project's files only\n", "# a project's files only\nmodel_reasoning_effort = \"medium\"\n", 1));
    let marked = format!("\u{feff}{RICH}");
    let bench = Bench::with("write-bom", &marked);
    bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert_eq!(bench.text(), marked.replacen("approval_policy = \"on-request\"", "approval_policy = \"never\"", 1));
}

#[test]
fn a_file_with_no_line_end_at_its_last_line_gets_one_before_the_new_key() {
    let bench = Bench::with("write-no-newline", "model = \"x\"");
    bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert_eq!(bench.text(), "model = \"x\"\napproval_policy = \"never\"\n");
    let bench = Bench::with("write-empty", "");
    bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert_eq!(bench.text(), "approval_policy = \"never\"\n");
    assert!(!bench.copies.exists(), "an empty file has nothing to keep");
}

#[test]
fn a_file_whose_last_line_has_no_line_end_is_edited_and_is_left_alone_when_nothing_changes() {
    // The last line is the key itself, with a comment at its end: the value changes, the comment stays, and the line gets its end.
    let bench = Bench::with("write-open-last", "model = \"x\"\napproval_policy = \"on-request\" # asks");
    let done = bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert!(done.changed);
    assert_eq!(bench.text(), "model = \"x\"\napproval_policy = \"never\" # asks\n");
    // The same value again writes nothing, and the file keeps its end as it was: no new line end, no backup.
    let bench = Bench::with("write-open-same", "approval_policy = \"never\"");
    let done = bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert_eq!(done, Done { was: Was::Value("\"never\"".into()), changed: false });
    assert_eq!(bench.text(), "approval_policy = \"never\"");
    assert!(!bench.copies.exists(), "nothing was changed, so nothing was kept");
    // A file that ends in a comment with no line end prints as it was written.
    let bench = Bench::with("write-open-comment", "model = \"x\"\n# the end");
    bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert_eq!(bench.text(), "model = \"x\"\napproval_policy = \"never\"\n# the end");
}

#[test]
fn a_file_that_is_not_there_is_made_in_the_folder_of_the_agent_and_nowhere_else() {
    let bench = Bench::without_file("write-missing");
    let done = bench.unset(APPROVAL).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: false });
    assert!(!bench.file.exists(), "taking a key out of no file makes no file");
    let done = bench.set(APPROVAL, Put::Word("never")).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: true });
    assert_eq!(bench.text(), "approval_policy = \"never\"\n");
    assert!(!bench.copies.exists(), "there was nothing to keep");
    // No folder of the agent: none is made for it.
    let bench = Bench::without_folder("write-no-folder");
    assert_eq!(bench.set(APPROVAL, Put::Word("never")), Err(Refusal::NoFolder));
    assert!(!bench.home.path(".codex").exists(), "a folder that is not there is not made");
}

#[test]
fn a_file_laid_out_in_many_ways_is_kept_to_the_byte_but_for_the_one_line() {
    let odd = "\u{20}\u{20}model\t=\t\"gpt-5\"\t\t# tabs\n\n\n# two blank lines above\n\tapproval_policy   =   \"on-request\"   \n\nnote = '''\nline one\n  line two\n'''\nwhen = 2026-11-10T12:00:00Z\nlist = [\n  1, 2,   # why\n  3,\n]\n\n[ sandbox_workspace_write ]\nnetwork_access=false\nwritable_roots = [\"/tmp/x\",\n   \"/tmp/y\"]\n\n[[hooks]]\nname = \"a\"\n\n[[hooks]]\nname = \"b\"\n\n# the last words of the file\n";
    let bench = Bench::with("write-odd", odd);
    bench.set(APPROVAL, Put::Word("never")).unwrap();
    bench.set(NETWORK, Put::Flag(true)).unwrap();
    assert_eq!(bench.text(), odd.replacen("\"on-request\"   \n", "\"never\"   \n", 1).replacen("network_access=false", "network_access=true", 1));
}

#[test]
fn the_names_of_a_day_are_those_of_the_system_clock_in_the_form_a_person_reads() {
    let place = Place::here(VendorId::Codex, Path::new("config.toml"));
    let parts: Vec<&str> = place.day.split('-').collect();
    assert_eq!(parts.iter().map(|part| part.len()).collect::<Vec<_>>(), [4, 2, 2], "{}", place.day);
    assert!(parts.iter().all(|part| part.chars().all(|c| c.is_ascii_digit())), "{}", place.day);
    assert!(place.copies.ends_with("settings-backups/codex"), "{:?}", place.copies);
    assert_eq!(copy_name(Path::new("/x/config.toml"), "2026-11-10"), "config-2026-11-10.toml");
    assert_eq!(copy_name(Path::new("/x/config"), "2026-11-10"), "config-2026-11-10");
}

#[test]
fn an_undo_puts_the_key_in_again_when_somebody_took_it_out_meanwhile() {
    let bench = Bench::with("write-undo-removed", "model = \"x\"\n");
    bench.back(APPROVAL, &Was::Value("\"never\"".to_string())).unwrap();
    assert_eq!(bench.text(), "model = \"x\"\napproval_policy = \"never\"\n");
}

#[test]
fn a_change_waits_for_the_turn_of_the_folder_that_another_cursio_has_and_writes_nothing_before_it() {
    // `cursio hooks install codex` writes its trust tables into this same file, under the turn of the folder (`install::hold`). A change of the sheet
    // that does not wait for that turn reads the file, the install writes its tables, and the sheet then writes what it read over them.
    let bench = Bench::with("write-turn", RICH);
    let turn = crate::install::hold(&bench.file);
    let (file, copies) = (bench.file.clone(), bench.copies.clone());
    let changing = std::thread::spawn(move || {
        let place = Place { vendor: VendorId::Codex, file: &file, copies, day: DAY.to_string() };
        change(&place, APPROVAL, Act::Set(Put::Word("never")))
    });
    // A change that does not wait for the turn is done in a moment (two flushes of the disk), and it is looked for here until the end of a time that is
    // far more than that; a change that waits writes nothing in all of it (the wait of a writer for a turn is five seconds: `install::HOLD_WAIT`).
    // Stretched by the slack of the machine but never up to the five seconds of `HOLD_WAIT` (not visible from here): a writer that did not wait is told from one that did by that gap.
    let until = std::time::Instant::now() + crate::testkit::slack_below(std::time::Duration::from_secs(3), std::time::Duration::from_secs(5));
    while std::time::Instant::now() < until && !changing.is_finished() && bench.text() == RICH {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        !changing.is_finished() && bench.text() == RICH,
        "the change did not wait for the turn of the folder: it wrote the file while another Cursio had the turn"
    );
    drop(turn);
    let said = changing.join().unwrap();
    assert!(said.is_ok(), "{said:?}");
    assert_eq!(bench.text(), RICH.replacen("approval_policy = \"on-request\"", "approval_policy = \"never\"", 1));
}

#[test]
fn a_backup_that_is_kept_takes_away_the_backups_of_more_than_ninety_days_before_it_and_no_others() {
    let bench = Bench::with("write-old-copies", RICH);
    // A person who changed the file every day for four months: 120 backups, the newest of yesterday.
    for age in 1..=120 {
        bench.leave(&bench.copy_of(age));
    }
    bench.set(APPROVAL, Put::Word("never")).unwrap();
    let mut kept: Vec<String> = (0..=90).map(|age| bench.copy_of(age)).collect();
    kept.sort();
    let names = bench.copy_names();
    assert!(names == kept, "the backup of today and the ninety before it stay, the one of 91 days back and the ones before it go: {} are left, from {:?} to {:?}", names.len(), names.first(), names.last());
    assert_eq!(std::fs::read_to_string(bench.copies.join(bench.copy_of(0))).unwrap(), RICH, "the backup that was just kept is the file as it stood");
    // The limit moves with the day of the change: on the next day the one that was 90 days back is 91 days back.
    change(&bench.place("2026-11-11"), EFFORT, Act::Set(Put::Word("low"))).unwrap();
    let names = bench.copy_names();
    assert_eq!(names.len(), 91, "one came and one went: {names:?}");
    assert!(!names.contains(&bench.copy_of(90)) && names.contains(&bench.copy_of(89)) && names.contains(&"config-2026-11-11.toml".to_string()), "{names:?}");
}

#[test]
fn what_is_not_a_backup_of_this_file_stays_in_the_folder_however_old_it_looks() {
    let bench = Bench::with("write-odd-names", RICH);
    let odd = [
        "config-old.toml",
        "config-2020-13-01.toml",
        "config-2025-02-29.toml",
        "config-2020-1-1.toml",
        "config-20200101.toml",
        "config-2020-01-01.toml.bak",
        "config-2020-01-01.txt",
        "other-2020-01-01.toml",
        "notes.txt",
        "2020-01-01.toml",
    ];
    for name in odd {
        bench.leave(name);
    }
    // A folder that has the name of a backup is none either.
    std::fs::create_dir_all(bench.copies.join("config-2020-01-02.toml")).unwrap();
    // These are backups of days long ago, a leap day among them: they go, once the ones that stay (the day's and ninety before it) are there.
    let old = ["config-2020-01-03.toml", "config-2024-02-29.toml"];
    for name in old {
        bench.leave(name);
    }
    for age in 1..=90 {
        bench.leave(&bench.copy_of(age));
    }
    bench.set(APPROVAL, Put::Word("never")).unwrap();
    let names = bench.copy_names();
    for name in odd {
        assert!(names.contains(&name.to_string()), "{name} was taken away: {names:?}");
    }
    assert!(bench.copies.join("config-2020-01-02.toml").is_dir(), "a folder is not taken away");
    for name in old {
        assert!(!names.contains(&name.to_string()), "{name} stayed: {names:?}");
    }
    assert!(names.contains(&"config-2026-11-10.toml".to_string()));
}

#[test]
fn the_backup_just_kept_and_the_newest_ones_stay_even_when_the_clock_says_that_all_are_old() {
    let bench = Bench::with("write-clock", RICH);
    let days = ["config-2026-01-01.toml", "config-2026-02-02.toml", "config-2026-03-03.toml", "config-2026-04-04.toml"];
    for name in days {
        bench.leave(name);
    }
    let written = bench.copies.join("config-2026-02-02.toml");
    assert_eq!(forget_old_copies(&bench.place("2000-01-01"), &written), 0, "a clock that stands in the past makes no backup old");
    assert_eq!(bench.copy_names(), days);
    // A clock that jumped years ahead: each backup is more than ninety days back by it, and none goes, for all of them are among the newest that stay (b2825: the one just
    // kept and the newest were all that stayed, and the history of years went in one change).
    assert_eq!(forget_old_copies(&bench.place("2099-01-01"), &written), 0);
    assert_eq!(bench.copy_names(), days);
    // With the newest ninety-one there as well, the four are beyond them and old by that clock: three go, and the one just kept stays.
    for age in 1..=KEEP_COPIES as i64 {
        bench.leave(&bench.copy_of(age));
    }
    assert_eq!(forget_old_copies(&bench.place("2099-01-01"), &written), 3);
    let names = bench.copy_names();
    assert_eq!(names.len(), KEEP_COPIES + 1, "{names:?}");
    assert!(names.contains(&"config-2026-02-02.toml".to_string()), "the one just kept stays however old it is: {names:?}");
    assert_eq!(forget_old_copies(&bench.place("2099-01-01"), &written), 0, "and nothing more goes the second time");
    assert_eq!(forget_old_copies(&bench.place("a day"), &written), 0, "a day that is not one is no reason to take anything away");
}

#[test]
fn a_clock_that_jumps_years_ahead_does_not_take_the_history_of_a_person_away_at_once() {
    let bench = Bench::with("write-clock-jump", RICH);
    // A person who changed the file now and then in the last two months: sixty backups, none of them old.
    for age in 1..=60 {
        bench.leave(&bench.copy_of(age));
    }
    // The clock jumps three years ahead, and the next change is the first of its day: every backup is more than ninety days back by that clock.
    change(&bench.place("2029-11-10"), APPROVAL, Act::Set(Put::Word("never"))).unwrap();
    let names = bench.copy_names();
    assert_eq!(names.len(), 61, "the sixty and the one just kept stay: no more is old than a clock that keeps time says, and that is none: {names:?}");
    assert!(names.contains(&bench.copy_of(60)) && names.contains(&"config-2029-11-10.toml".to_string()), "{names:?}");
}
