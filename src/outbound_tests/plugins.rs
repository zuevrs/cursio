//! `t2` of the audit: plugins and the catalogue. What a plugin or a catalogue entry that comes from outside can make Cursio do before the
//! person has turned anything on: what runs at install, at an update and at a rollback, which folder is written or cleared, and how big a
//! copy can grow.
//!
//! Every program that a test starts is `git` in a folder of the test's own, or `touch`, which stands for "a program that the plugin or the
//! catalogue chose": it makes a marker file, so that a test says whether it was run without running anything of anybody's.

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;
use std::time::Duration;

use crate::plugin_host::Budgets;
use crate::plugin_install::{CopyLimits, InstallOptions, copy_source_tree, install_plugin, parse_catalog_index, rollback_plugin, update_plugin};
use crate::testkit::scratch::Scratch;

/// The program that a plugin or a catalogue "chooses": it only makes a file.
#[cfg(unix)]
fn touch() -> &'static str {
    ["/usr/bin/touch", "/bin/touch"].into_iter().find(|path| Path::new(path).is_file()).expect("touch")
}

/// The same git as the product's, asked something in a folder, with no config of the person's and an identity of the test's.
#[cfg(unix)]
fn git_in(root: &Path, args: &[&str]) {
    let git = crate::disk::git().expect("git is there");
    let mut command = Command::new(git);
    crate::testkit::git::hermetic(&mut command);
    let out = command
        .args(["-c", "user.name=Cursio", "-c", "user.email=c@example.invalid", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// What the manifest of a plugin called `id` says; `build` is the line of its `build`, if any.
fn manifest(id: &str, build: Option<&[&str]>) -> String {
    let build = build.map(|words| format!("build = [{}]\n", words.iter().map(|word| format!("\"{word}\"")).collect::<Vec<_>>().join(", "))).unwrap_or_default();
    format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\ndescription = \"A plugin of a test\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n{build}")
}

/// A git repository (not bare) that holds a plugin called `id`, and what a test calls its folder.
#[cfg(unix)]
fn plugin_repo(root: &Path, id: &str, build: Option<&[&str]>) -> PathBuf {
    let repo = root.join("sources").join(id);
    std::fs::create_dir_all(&repo).unwrap();
    git_in(&repo, &["init", "-q"]);
    std::fs::write(repo.join("plugin.toml"), manifest(id, build)).unwrap();
    std::fs::write(repo.join("run.sh"), "#!/bin/sh\nexit 0\n").unwrap();
    git_in(&repo, &["add", "-A"]);
    git_in(&repo, &["commit", "-q", "-m", "first"]);
    repo
}

/// What the install is given: folders of the test's own for the plugins and for Cursio's data, no catalog, a person at the keyboard.
fn options(root: &Path) -> InstallOptions {
    InstallOptions {
        plugins_dir: root.join("config").join("plugins"),
        data_dir: root.join("data"),
        catalogs: Vec::new(),
        from_pane: false,
        max_total_bytes: 50 * 1024 * 1024,
        max_file_bytes: 20 * 1024 * 1024,
        git_timeout: Duration::from_secs(30),
        budgets: Budgets::default(),
    }
}

// ---- a catalogue entry is a word from outside ------------------------------------------------------------------------

/// A catalogue is a git repository that somebody else keeps, and each entry of it has a `ref`. `--ref` on the command line is looked at
/// (no leading dash, no `..`), and the `ref` of an entry was not: it reached `git fetch origin REF`, where git reads an option that comes
/// after a word as an option, and `--upload-pack=PROGRAM` is run by git, for a source that is a folder of this computer, as a program.
/// So an entry could run what it liked at INSTALL, before the person had seen the plugin or turned anything on. The marker says whether
/// the "program" was run.
#[cfg(unix)]
#[test]
fn a_catalogue_entry_cannot_put_an_option_into_the_ref_that_git_is_given() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let scratch = Scratch::new("ob-ref");
    let root = scratch.create().to_path_buf();
    let repo = plugin_repo(&root, "trap", None);
    let marker = root.join("m");
    // A catalogue keeps 128 letters of a `ref` and ends what is longer with an ellipsis, so a trap that is longer than that would make a
    // file of another name and the test would look at the wrong one.
    let trap = format!("--upload-pack={} {}", touch(), marker.display());
    assert!(trap.chars().count() <= 128, "the trap is longer than a catalogue keeps of a ref: {trap}");
    let catalogue = root.join("catalogue");
    std::fs::create_dir_all(&catalogue).unwrap();
    std::fs::write(
        catalogue.join("index.toml"),
        format!("[[plugin]]\nid = \"trap\"\nname = \"Trap\"\ndescription = \"x\"\nsource = \"{}\"\nref = \"{trap}\"\n", repo.display()),
    )
    .unwrap();
    let mut opts = options(&root);
    opts.catalogs = vec![catalogue.to_string_lossy().into_owned()];

    let result = install_plugin("trap", None, false, &opts);
    assert!(!marker.exists(), "git ran the `ref` of a catalogue entry as a program (the install said: {result:?})");
    let err = result.expect_err("an option is not a ref");
    assert!(err.contains("invalid git ref"), "got: {err}");
    assert!(!opts.plugins_dir.join("trap").exists(), "nothing is installed from an entry that was refused");
}

/// The id of a catalogue entry is the name of a folder that the install makes and that `update` and `rollback` clear: a path in it is refused
/// for the whole catalogue, and so is a catalogue that has no plugins in it at all, or too many.
#[test]
fn a_catalogue_that_names_a_plugin_by_a_path_is_refused_whole() {
    for id in ["../evil", "a/b", "/etc", ".hidden", "UPPER", "", "-x"] {
        let text = format!("[[plugin]]\nid = \"{id}\"\nname = \"x\"\nsource = \"owner/repo\"\n");
        assert!(parse_catalog_index(&text, "c").is_err(), "{id:?} was taken as the id of a plugin");
    }
    let many: String = (0..600).map(|n| format!("[[plugin]]\nid = \"p{n}\"\nname = \"x\"\nsource = \"owner/repo\"\n")).collect();
    assert_eq!(parse_catalog_index(&many, "c").map(|entries| entries.len()), Ok(crate::plugin_install::MAX_CATALOG_ENTRIES));
}

// ---- an install runs nothing ---------------------------------------------------------------------------------------------

/// What `cursio plugin install` promises: the plugin is OFF and nothing of it has run. Its build line and its program are two
/// markers, and neither is made by an install from a repository, a folder, or an install that an agent pane asked for.
#[cfg(unix)]
#[test]
fn an_install_runs_neither_the_build_nor_the_program_of_the_plugin_and_turns_nothing_on() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let scratch = Scratch::new("outbound-install-inert");
    let root = scratch.create().to_path_buf();
    let built = root.join("it-was-built");
    let run = root.join("it-was-run");
    let build = [touch(), built.to_str().unwrap()];
    let repo = plugin_repo(&root, "inert", Some(&build));
    std::fs::write(repo.join("run.sh"), format!("#!/bin/sh\n{} {}\n", touch(), run.display())).unwrap();
    git_in(&repo, &["add", "-A"]);
    git_in(&repo, &["commit", "-q", "-m", "a program that makes a marker"]);
    let folder = root.join("folder").join("inert-too");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("plugin.toml"), manifest("inert-too", Some(&build))).unwrap();
    std::fs::write(folder.join("run.sh"), format!("#!/bin/sh\n{} {}\n", touch(), run.display())).unwrap();

    let mut opts = options(&root);
    install_plugin(&repo.to_string_lossy(), None, false, &opts).expect("a repository installs");
    install_plugin(&folder.to_string_lossy(), None, false, &opts).expect("a folder installs");
    opts.from_pane = true;
    let again = install_plugin(&repo.to_string_lossy(), None, true, &opts);
    assert!(again.is_err(), "an agent pane may not ask for a build");
    assert!(!built.exists(), "the build line of a plugin ran at install");
    assert!(!run.exists(), "the program of a plugin ran at install");
    assert!(!root.join("config").join("config.toml").exists(), "an install wrote the config: it must never turn a plugin on");
}

// ---- an update is a build of code from outside ------------------------------------------------------------------------------

/// `install --build` is refused when an agent pane asks ("only a person may run a plugin build"), and an update fetches new code from the
/// plugin's source and runs its build line (or `cargo build`, whose `build.rs` is a program): the same thing by another door. The new
/// revision's build line is the marker. A person's update runs it (so the marker proves the trap is a live one); an agent pane's is refused
/// before anything is fetched, and the plugin stays at the revision it was.
#[cfg(unix)]
#[test]
fn an_update_that_an_agent_pane_asks_for_fetches_nothing_and_builds_nothing() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let scratch = Scratch::new("outbound-update-pane");
    let root = scratch.create().to_path_buf();
    let repo = plugin_repo(&root, "grows", None);
    let mut opts = options(&root);
    let installed = install_plugin(&repo.to_string_lossy(), None, false, &opts).expect("a repository installs");
    let first = std::fs::read_to_string(opts.plugins_dir.join("grows").join("plugin.toml")).unwrap();
    let built = root.join("the-new-build-ran");
    let build = [touch(), built.to_str().unwrap()];
    std::fs::write(repo.join("plugin.toml"), manifest("grows", Some(&build))).unwrap();
    git_in(&repo, &["add", "-A"]);
    git_in(&repo, &["commit", "-q", "-m", "a build line"]);

    opts.from_pane = true;
    let refused = update_plugin("grows", &opts);
    assert!(!built.exists(), "an update asked for by an agent pane built what it had fetched (it said: {refused:?})");
    let err = refused.expect_err("an agent pane may not update a plugin");
    assert!(err.contains("pane"), "got: {err}");
    let now = std::fs::read_to_string(opts.plugins_dir.join("grows").join("plugin.toml")).unwrap();
    assert_eq!(now, first, "a refused update changed the plugin");
    drop(installed);

    opts.from_pane = false;
    let _ = update_plugin("grows", &opts);
    assert!(built.exists(), "a person's update runs the new build line: the trap of this test is not a live one");
}

// ---- an id is a name, never a path ----------------------------------------------------------------------------------------

/// `update` and `rollback` clear the folder `<plugins>/<id>` and write into it again, and an id from the command line or from a socket is
/// joined to the folder as it comes: `..` was the config folder itself (its `config.toml` and every plugin in it cleared and replaced by
/// the newest folder of Cursio's data that `list_snapshots` took for a snapshot), and a path that is absolute replaces the folder whole.
/// Every id here stays inside the test's own folder, which is where a red run does its harm.
#[test]
fn an_id_that_is_a_path_is_never_the_folder_that_a_rollback_or_an_update_clears() {
    let scratch = Scratch::new("outbound-id-path");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    std::fs::create_dir_all(&opts.plugins_dir).unwrap();
    // The folder that any update leaves, and so every Mac that has ever updated a plugin has.
    std::fs::create_dir_all(root.join("data").join("plugins").join(".snapshots")).unwrap();
    let kept = [root.join("config").join("config.toml"), root.join("data").join("plugins").join("other").join("notes.txt")];
    for file in &kept {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "the person's own\n").unwrap();
    }
    let victim = root.join("victim");
    std::fs::create_dir_all(&victim).unwrap();
    std::fs::write(victim.join("keep.txt"), "the person's own\n").unwrap();
    let absolute = victim.to_string_lossy().into_owned();
    // `..` is `config`, `../..` is the root of this test.
    for id in ["..", "../..", "../data", "a/b", ".", "", ".hidden", absolute.as_str()] {
        let rolled = rollback_plugin(id, &opts);
        let updated = update_plugin(id, &opts);
        assert!(rolled.is_err() && updated.is_err(), "{id:?} was taken as the folder of a plugin (rollback {rolled:?}, update {updated:?})");
        for file in kept.iter().chain([&victim.join("keep.txt")]) {
            assert!(file.exists(), "{} was cleared by a rollback or an update of {id:?}", file.display());
        }
    }
}

// ---- a folder that is installed from is not copied for as long as the disk lasts ---------------------------------------------

/// A folder source is copied whole into a staging folder BEFORE its size is measured (the caps of 50 MiB are asked of the copy). A source
/// of `~` or `/`, which a catalogue entry can name and a person can type (`cursio plugin install .` in the home folder), is copied for as long as
/// the disk lasts, and when Cursio's own data is inside it (it is, for a home folder) the copy goes into itself. Here the data folder is inside
/// the source, and the source is a handful of bytes, so that a run that does not refuse ends by itself, when a path is too long.
#[test]
fn a_folder_that_holds_cursios_own_data_is_not_installed_from() {
    let scratch = Scratch::new("outbound-folder-self");
    let root = scratch.create().to_path_buf();
    let source = root.join("home");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("a.txt"), "one\n").unwrap();
    let mut opts = options(&root);
    opts.plugins_dir = source.join("config").join("plugins");
    opts.data_dir = source.join("data");
    let err = install_plugin(&source.to_string_lossy(), None, false, &opts).expect_err("a folder with no plugin in it is no plugin");
    assert!(err.contains("Cursio"), "the folder that holds Cursio's own data was copied into itself and the install said: {err}");
}

/// What a source folder that is over the caps is told, and that no staging folder is left behind by the refusal.
#[test]
fn a_folder_that_is_over_the_caps_is_refused_and_leaves_no_staging_behind() {
    let scratch = Scratch::new("outbound-folder-caps");
    let root = scratch.create().to_path_buf();
    let source = root.join("big-plugin");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("plugin.toml"), manifest("big-plugin", None)).unwrap();
    for n in 0..8 {
        std::fs::write(source.join(format!("blob{n}")), vec![b'x'; 600]).unwrap();
    }
    let mut opts = options(&root);
    opts.max_total_bytes = 2048;
    let err = install_plugin(&source.to_string_lossy(), None, false, &opts).expect_err("8 blobs of 600 bytes are over 2048");
    assert!(err.contains("in all") && err.contains("allowed"), "got: {err}");
    let staging = opts.data_dir.join("plugins").join(".staging");
    let left = std::fs::read_dir(&staging).map(|entries| entries.count()).unwrap_or(0);
    assert_eq!(left, 0, "a refused install left its staging folder in {}", staging.display());
}

/// The caps of a source folder count as the copy is made and not after the whole of it has been copied and measured: a file over the cap is
/// never copied, the bytes of all together stop the copy, and a count of entries stops what the bytes do not see (empty files, folders).
#[test]
fn a_source_folder_is_stopped_by_its_caps_while_it_is_copied_and_not_after() {
    let scratch = Scratch::new("ob-copy-caps");
    let root = scratch.create().to_path_buf();
    let source = root.join("src");
    std::fs::create_dir_all(source.join("sub")).unwrap();
    std::fs::write(source.join("small.txt"), vec![b'x'; 100]).unwrap();
    std::fs::write(source.join("sub").join("big.bin"), vec![b'x'; 5000]).unwrap();

    let one_file = CopyLimits { max_total_bytes: 1 << 20, max_file_bytes: 1000, max_entries: 100 };
    let dst = root.join("dst-file");
    let err = copy_source_tree(&source, &dst, one_file).expect_err("a file over the cap of a file");
    assert!(err.contains("big.bin") && err.contains("allowed"), "got: {err}");
    assert!(!dst.join("sub").join("big.bin").exists(), "the file that is over the cap was copied before it was refused");

    let all_together = CopyLimits { max_total_bytes: 4000, max_file_bytes: 1 << 20, max_entries: 100 };
    let dst = root.join("dst-total");
    let err = copy_source_tree(&source, &dst, all_together).expect_err("5100 bytes are over 4000");
    assert!(err.contains("in all") && err.contains("allowed"), "got: {err}");
    assert!(!dst.join("sub").join("big.bin").exists(), "the file that took the copy over the cap was copied before it was refused");

    let few = CopyLimits { max_total_bytes: 1 << 20, max_file_bytes: 1 << 20, max_entries: 2 };
    let err = copy_source_tree(&source, &root.join("dst-count"), few).expect_err("three entries are over two");
    assert!(err.contains("more than 2"), "got: {err}");

    let enough = CopyLimits { max_total_bytes: 1 << 20, max_file_bytes: 1 << 20, max_entries: 100 };
    copy_source_tree(&source, &root.join("dst-whole"), enough).expect("a folder inside its caps is copied");
    assert_eq!(std::fs::read(root.join("dst-whole").join("sub").join("big.bin")).unwrap().len(), 5000);
}
