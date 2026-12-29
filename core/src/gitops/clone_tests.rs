//! The tests of the clone (b873): the address that a person pastes is read whole or refused (a table of good ones and a table of hostile ones),
//! git's progress lines are said calmly, a clone of a LOCAL bare repository (no network) brings the files, and one that fails, is stopped or
//! is quiet for too long leaves nothing behind but what was there before.

use super::clone::*;
use super::tests::Place;
use super::*;
use std::fs;
use std::path::PathBuf;

/// A bare repository with two files in it, to clone from; its address is `file://` + the path, so that git talks to it as it does to a server.
fn remote_of(place: &Place) -> (PathBuf, String) {
    let seed = place.repo("seed");
    place.write(&seed, "README.md", "hello\n");
    place.write(&seed, "src/main.rs", "fn main() {}\n");
    place.save(&seed, "first");
    let remote = place.bare("remote.git");
    place.git(&seed, &["push", "-q", &remote.display().to_string(), "main"]);
    let url = format!("file://{}", remote.display());
    (remote, url)
}

/// Runs the clone as the window does and gives back what it told.
fn clone_of(source: &Source, dest: &Path) -> (Result<Cloned, Error>, Vec<String>) {
    let mut told = Vec::new();
    let result = clone(source, dest, Limits::USUAL, &Cancel::default(), &mut |words| told.push(words.to_string()));
    (result, told)
}

/// A `gh` that is a script of the test's own: it ends with `script` after saying what it is told to say.
#[cfg(unix)]
fn gh_script(place: &Place, script: &str) {
    let path = crate::testkit::stage::executable(&place.dir.join("bin-gh"), format!("#!/bin/sh\n{script}\n"));
    use_gh_in_tests(Some(path));
}

#[test]
fn an_address_that_is_a_repository_is_read_whole_and_named() {
    let good: &[(&str, &str, &str, Option<&str>, bool)] = &[
        ("https://github.com/owner/repo", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), false),
        ("https://github.com/owner/repo.git", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), false),
        ("  https://github.com/owner/repo/  ", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), false),
        ("https://github.com/owner/repo/tree/main/src", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), false),
        ("https://github.com/owner/repo/pull/12", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), false),
        ("https://github.com/owner/repo?tab=readme-ov-file#install", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), false),
        ("HTTPS://GitHub.com/Owner/Repo", "https://github.com/Owner/Repo.git", "Repo", Some("Owner/Repo"), false),
        ("github.com/owner/repo", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), false),
        ("git@github.com:owner/repo.git", "git@github.com:owner/repo.git", "repo", Some("owner/repo"), false),
        ("ssh://git@github.com/owner/repo.git", "ssh://git@github.com/owner/repo.git", "repo", Some("owner/repo"), false),
        ("owner/repo", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), true),
        ("owner/repo.git", "https://github.com/owner/repo.git", "repo", Some("owner/repo"), true),
        ("owner/.github", "https://github.com/owner/.github.git", ".github", Some("owner/.github"), true),
        ("owner/my.repo_2-x", "https://github.com/owner/my.repo_2-x.git", "my.repo_2-x", Some("owner/my.repo_2-x"), true),
        ("octo_acme/repo", "https://github.com/octo_acme/repo.git", "repo", Some("octo_acme/repo"), true),
        ("https://gitlab.com/group/sub/project.git", "https://gitlab.com/group/sub/project.git", "project", None, false),
        ("https://git.example.org:8443/team/tool", "https://git.example.org:8443/team/tool", "tool", None, false),
        ("git@git.example.org:team/tool.git", "git@git.example.org:team/tool.git", "tool", None, false),
    ];
    for (text, url, name, github, short) in good {
        let found = address(text).unwrap_or_else(|why| panic!("{text:?} is an address, and was refused: {why}"));
        assert_eq!(found.url, *url, "{text:?}");
        assert_eq!(found.name, *name, "{text:?}");
        assert_eq!(found.github.as_deref(), *github, "{text:?}");
        assert_eq!(found.short, *short, "{text:?}");
    }
    assert_eq!(address("owner/repo").unwrap().shown(), "owner/repo");
    assert_eq!(address("https://gitlab.com/group/project").unwrap().shown(), "project");
}

#[test]
fn an_address_that_could_be_an_option_a_program_or_a_walk_out_of_the_folder_is_refused() {
    let hostile: &[&str] = &[
        "",
        "   ",
        // An option of git or of ssh: a dash in front is never an address.
        "--upload-pack=touch /tmp/x",
        "--upload-pack=touch${IFS}/tmp/x",
        "-u",
        "--config=core.sshCommand=touch",
        "-oProxyCommand=touch/repo",
        "https://-evil.com/owner/repo",
        "https://evil.com-/owner/repo",
        "ssh://-oProxyCommand=touch/owner/repo",
        "ssh://git@-oProxyCommand=touch/owner/repo",
        "git@-oProxyCommand=touch:owner/repo",
        "-oProxyCommand=touch:owner/repo",
        // Another transport, a program, a file.
        "ext::sh -c touch% /tmp/x",
        "ext::touch",
        "file:///etc/passwd",
        "/etc/passwd",
        "git://github.com/owner/repo",
        "http://github.com/owner/repo",
        "javascript:alert(1)",
        "C:\\Users\\x",
        // A walk out of the folder, in the path of an address or in the shorthand.
        "../repo",
        "owner/..",
        "owner/repo/..",
        "owner/repo/../../x",
        "https://github.com/owner/../x",
        "https://github.com/owner/repo/../x",
        "https://example.com/a/../b",
        "https://example.com/a/./b",
        "https://example.com/a%2e%2e/b",
        "https://example.com//b",
        "./owner/repo",
        "owner//repo",
        // Spaces, line breaks, marks that are not seen, the shell's words.
        "https://example.com/a b/c",
        "owner/repo name",
        "owner/repo\nsecond",
        "owner/re\tpo",
        "owner/repo\u{0}",
        "owner/rep\u{202e}o",
        "owner/rep\u{200b}o",
        "$(touch x)/repo",
        "`touch x`/repo",
        "owner/repo;ls",
        "owner/repo|ls",
        "owner/repo&x",
        "owner/repo'x",
        "owner/repo\"x",
        // A secret in the address, a host that is not a host, a repository that is not there.
        "https://user:pass@github.com/owner/repo",
        "https://token@github.com/owner/repo",
        "https://exämple.com/owner/repo",
        "https://exa mple.com/owner/repo",
        "https://example.com:99999/owner/repo",
        "https://example.com:abc/owner/repo",
        "https://example.com/owner",
        "https://example.com/",
        "https://example.com",
        "https://github.com/owner",
        "https://github.com/",
        "https://github.com/owner/repo/extra",
        "https://github.com/-owner/repo",
        "git@github.com:owner",
        "git@github.com:owner/repo:more",
        "git@github.com:80:owner/repo",
        "owner",
        "owner/",
        "/repo",
    ];
    for text in hostile {
        let result = address(text);
        assert!(result.is_err(), "{text:?} was taken for an address: {result:?}");
        let words = result.unwrap_err();
        assert!(!words.is_empty() && !words.ends_with('.') && words.starts_with(|first: char| first.is_uppercase()), "{text:?}: the sentence is a line of the window: {words:?}");
    }
    let long = format!("https://example.com/owner/{}", "r".repeat(300));
    assert!(address(&long).is_err());
    // What a paste carries at its two ends (a space, a tab, the line break) is not part of the address and is trimmed; what is inside is not.
    for text in ["  owner/repo\n", "\towner/repo ", "owner/repo\r\n"] {
        assert_eq!(address(text).unwrap().url, address("owner/repo").unwrap().url, "{text:?}");
    }
    // Whatever is taken is never an option, never walks, and has no mark that is not seen.
    for text in hostile.iter().chain(["owner/repo", "git@github.com:o/r.git", "https://github.com/o/r/tree/-x"].iter()) {
        if let Ok(found) = address(text) {
            assert!(!found.url.starts_with('-') && !found.name.starts_with('-'), "{text:?}");
            assert!(!found.url.contains("..") && !found.name.contains('/'), "{text:?}: {found:?}");
        }
    }
}

#[test]
fn a_repository_name_is_a_folder_name_that_is_safe_to_make() {
    for text in ["https://github.com/o/r.git", "git@host.org:team/sub/tool.git", "ssh://host.org/a/b", "o/r"] {
        let found = address(text).unwrap();
        assert!(!found.name.is_empty() && !found.name.contains(['/', '\\', ' ']) && found.name != "." && found.name != "..", "{found:?}");
    }
}

#[test]
fn a_progress_line_of_git_is_said_in_a_few_calm_words() {
    let table: &[(&str, Option<&str>)] = &[
        ("Receiving objects:  42% (1234/2940), 1.20 MiB | 3.00 MiB/s", Some("downloading 42%")),
        ("Receiving objects: 100% (2940/2940), 3.1 MiB | 4 MiB/s, done.", Some("downloading 100%")),
        ("remote: Counting objects:  45% (12/27)", Some("counting 45%")),
        ("remote: Enumerating objects: 123, done.", Some("counting")),
        ("remote: Compressing objects: 100% (5/5), done.", Some("counting 100%")),
        ("Resolving deltas:  12% (1/8)", Some("unpacking 12%")),
        ("Updating files: 100% (25/25), done.", Some("writing the files 100%")),
        ("Checking out files:  50% (1/2)", Some("writing the files 50%")),
        // A repository of Git LFS: the large files are fetched by the filter, after the objects are all there, and git says `Filtering content`.
        ("Filtering content:  42% (2/5), 1.20 MiB | 3.00 MiB/s", Some("downloading the large files 42%")),
        ("  Receiving objects:   7% (1/14)  ", Some("downloading 7%")),
        ("Receiving objects: 400% (1/1)", Some("downloading")),
        ("Cloning into 'repo'...", None),
        ("remote: Total 6 (delta 0), reused 0 (delta 0), pack-reused 0", None),
        ("warning: You appear to have cloned an empty repository.", None),
        ("fatal: repository 'https://github.com/o/r/' not found", None),
        ("Receiving objects", None),
        ("", None),
    ];
    for (line, words) in table {
        assert_eq!(calm(line).as_deref(), *words, "{line:?}");
    }
}

#[test]
fn owner_and_repo_goes_through_gh_where_it_is_signed_in_and_an_address_goes_as_it_was_written() {
    let short = address("owner/repo").unwrap();
    assert_eq!(Source::for_address(&short, || true), Source::GitHub("owner/repo".to_string()));
    assert_eq!(Source::for_address(&short, || false), Source::Url("https://github.com/owner/repo.git".to_string()));
    // A person who wrote the whole address chose the protocol, and gh is not even asked.
    for text in ["https://github.com/owner/repo", "git@github.com:owner/repo.git", "https://gitlab.com/g/p"] {
        let found = address(text).unwrap();
        let source = Source::for_address(&found, || panic!("gh was asked about {text}"));
        assert_eq!(source, Source::Url(found.url.clone()));
    }
}

#[cfg(unix)]
#[test]
fn gh_is_signed_in_where_it_says_so_and_not_where_it_says_no_or_is_not_there() {
    let Some(place) = Place::new("clone-gh-signed") else { return };
    place.fake_gh();
    place.gh_says("", "", 0);
    assert!(gh_signed_in());
    place.gh_says("", "You are not logged into any GitHub hosts. To log in, run: gh auth login", 1);
    assert!(!gh_signed_in());
    place.no_gh();
    assert!(!gh_signed_in());
    let args = place.dir.join("gh-args");
    assert!(!args.exists() || fs::read_to_string(args).unwrap().starts_with("auth\nstatus\n"), "it only asks who is signed in");
}

#[test]
fn a_repository_on_this_computer_is_cloned_with_its_files_into_a_folder_that_is_made_with_the_ones_above_it() {
    let Some(place) = Place::new("clone-ok") else { return };
    let (_remote, url) = remote_of(&place);
    let dest = place.dir.join("projects/deeper/repo");
    let (cloned, told) = clone_of(&Source::Url(url), &dest);
    let cloned = cloned.unwrap();
    assert_eq!(cloned.path, dest);
    assert_eq!(cloned.branch.as_deref(), Some("main"));
    assert_eq!(fs::read_to_string(dest.join("README.md")).unwrap(), "hello\n");
    assert_eq!(fs::read_to_string(dest.join("src/main.rs")).unwrap(), "fn main() {}\n");
    assert!(status(&dest).is_ok(), "it is a repository git can read");
    for words in &told {
        assert!(["counting", "downloading", "unpacking", "writing the files"].iter().any(|step| words.starts_with(step)), "calm words only: {words:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_clone_that_a_program_makes_says_each_change_of_its_progress_once_whatever_ends_its_lines() {
    let Some(place) = Place::new("clone-progress") else { return };
    let (remote, _) = remote_of(&place);
    let git = disk::git().unwrap();
    // The way gh lets git's lines through: a carriage return between the lines of one step, a line break at its end.
    gh_script(
        &place,
        &format!(
            "if [ \"$1\" = auth ]; then exit 0; fi\n\
             printf 'Cloning into %s...\\n' \"$4\" >&2\n\
             printf 'remote: Counting objects:  50%% (1/2)\\r' >&2\n\
             printf 'remote: Counting objects:  50%% (1/2)\\r' >&2\n\
             printf 'Receiving objects:  42%% (1/2)\\rReceiving objects: 100%% (2/2), done.\\n' >&2\n\
             exec '{}' clone -q '{}' \"$4\"",
            git.display(),
            remote.display()
        ),
    );
    let dest = place.dir.join("by-gh");
    let (cloned, told) = clone_of(&Source::GitHub("owner/repo".to_string()), &dest);
    assert_eq!(told, ["counting 50%", "downloading 42%", "downloading 100%"]);
    assert_eq!(cloned.unwrap().path, dest);
    assert!(dest.join("README.md").is_file());
}

#[test]
fn a_clone_that_fails_takes_away_what_it_made_and_nothing_that_was_there() {
    let Some(place) = Place::new("clone-fails") else { return };
    // A folder that was there, with a file of the person's in it.
    let old = place.dir.join("old");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("mine.txt"), "mine").unwrap();
    let nowhere = Source::Url(format!("file://{}/nothing-here.git", place.dir.display()));
    // Into a folder that is made on the way, and one that is made with the three above it.
    for dest in [old.join("repo"), place.dir.join("one/two/three/repo")] {
        let (result, _) = clone_of(&nowhere, &dest);
        let error = result.unwrap_err();
        assert!(matches!(error, Error::Failed { .. }), "{error:?}");
        assert!(!dest.exists(), "{} was left behind", dest.display());
    }
    assert!(!place.dir.join("one").exists(), "the folders that the clone made are gone with it");
    assert_eq!(fs::read_to_string(old.join("mine.txt")).unwrap(), "mine", "what was there is as it was");
    // The words that a person is told say what is wrong in plain words.
    let (result, _) = clone_of(&nowhere, &place.dir.join("again"));
    let words = why(&result.unwrap_err(), "owner/repo");
    assert!(words.contains("there is no repository owner/repo") && words.contains("gh auth login"), "{words}");
}

#[cfg(unix)]
#[test]
fn a_clone_that_a_program_fails_is_told_as_gh_tells_it_and_leaves_nothing() {
    let Some(place) = Place::new("clone-gh-fails") else { return };
    let dest = place.dir.join("made/repo");
    gh_script(&place, "echo \"GraphQL: Could not resolve to a Repository with the name 'owner/repo'. (repository)\" >&2\nexit 1");
    let (result, _) = clone_of(&Source::GitHub("owner/repo".to_string()), &dest);
    let error = result.unwrap_err();
    assert!(matches!(error, Error::GhFailed { .. }), "{error:?}");
    assert!(why(&error, "owner/repo").starts_with("there is no repository owner/repo"));
    assert!(!place.dir.join("made").exists());
    gh_script(&place, "echo 'To get started with GitHub CLI, please run:  gh auth login' >&2\nexit 4");
    let (result, _) = clone_of(&Source::GitHub("owner/repo".to_string()), &dest);
    let error = result.unwrap_err();
    assert_eq!(error, Error::GhNotSignedIn);
    assert!(why(&error, "owner/repo").contains("needs a login"), "a private repository says that it needs a login and offers what can be done");
}

#[test]
fn a_folder_that_is_there_is_never_written_over_and_an_empty_one_is_not_taken_either() {
    let Some(place) = Place::new("clone-exists") else { return };
    let (_remote, url) = remote_of(&place);
    let full = place.dir.join("full");
    fs::create_dir_all(&full).unwrap();
    fs::write(full.join("mine.txt"), "mine").unwrap();
    let empty = place.dir.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let a_file = place.dir.join("a-file");
    fs::write(&a_file, "x").unwrap();
    for dest in [&full, &empty, &a_file] {
        let (result, told) = clone_of(&Source::Url(url.clone()), dest);
        assert_eq!(result.unwrap_err(), Error::Exists { path: dest.display().to_string() });
        assert!(told.is_empty());
    }
    assert_eq!(fs::read_to_string(full.join("mine.txt")).unwrap(), "mine");
    assert!(empty.is_dir() && fs::read_dir(&empty).unwrap().next().is_none(), "an empty folder stays empty and stays");
    assert_eq!(fs::read_to_string(&a_file).unwrap(), "x");
    let words = why(&Error::Exists { path: "/p/q".to_string() }, "o/r");
    assert!(words.contains("/p/q") && words.contains("there already"), "{words}");
}

#[test]
fn an_address_that_is_an_option_is_not_given_to_git_and_nothing_is_made() {
    let Some(place) = Place::new("clone-hostile") else { return };
    let proof = place.dir.join("PROOF");
    let nasty = [
        format!("--upload-pack=touch {}", proof.display()),
        format!("--upload-pack=touch${{IFS}}{}", proof.display()),
        "-u".to_string(),
        String::new(),
        "https://example.com/a\nb".to_string(),
    ];
    for text in nasty {
        let dest = place.dir.join("never");
        let (result, told) = clone_of(&Source::Url(text.clone()), &dest);
        assert!(matches!(result, Err(Error::BadAddress { .. })), "{text:?}: {result:?}");
        assert!(told.is_empty() && !dest.exists() && !proof.exists(), "{text:?}");
    }
    for repo in ["--upload-pack=x/y", "owner", "owner/repo/extra", "/a/b", "o/r name"] {
        let (result, _) = clone_of(&Source::GitHub(repo.to_string()), &place.dir.join("never"));
        assert!(matches!(result, Err(Error::BadAddress { .. })), "{repo:?}: {result:?}");
    }
    // A name of a folder is a name: it is not walked to, and not empty.
    for dest in ["", "../outside", "a/../../outside"] {
        let (result, _) = clone_of(&Source::Url("https://example.com/o/r".to_string()), Path::new(dest));
        assert!(matches!(result, Err(Error::BadPath { .. })), "{dest:?}: {result:?}");
    }
    assert!(!place.dir.join("outside").exists() && !place.dir.parent().unwrap().join("outside").exists());
}

#[cfg(unix)]
#[test]
fn a_clone_that_is_stopped_ends_with_the_program_and_takes_away_what_it_made() {
    let Some(place) = Place::new("clone-stop") else { return };
    let started = place.dir.join("started");
    // It makes the folder, puts something in it, says that it began, and goes on for a long time.
    gh_script(&place, &format!("mkdir -p \"$4\" && echo half > \"$4/half\"\ntouch '{}'\nsleep 30", started.display()));
    let cancel = Cancel::default();
    let (stopper, flag) = (cancel.clone(), started.clone());
    let helper = std::thread::spawn(move || {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
        while !flag.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        stopper.stop();
    });
    let dest = place.dir.join("made/repo");
    let began = Instant::now();
    let result = clone(&Source::GitHub("owner/repo".to_string()), &dest, Limits::USUAL, &cancel, &mut |_| {});
    helper.join().unwrap();
    assert_eq!(result.unwrap_err(), Error::Cancelled);
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(15), Duration::from_secs(30)), "the program that waits is ended, not waited for");
    assert!(!dest.exists() && !place.dir.join("made").exists(), "what the stopped clone made is gone");
    assert_eq!(why(&Error::Cancelled, "o/r"), "it was stopped");
}

#[cfg(unix)]
#[test]
fn a_clone_that_says_nothing_for_too_long_is_ended_and_leaves_nothing() {
    let Some(place) = Place::new("clone-quiet") else { return };
    gh_script(&place, "mkdir -p \"$4\"\nsleep 30");
    let dest = place.dir.join("made/repo");
    let limits = Limits { quiet: Duration::from_millis(400), whole: Duration::from_secs(60) };
    let began = Instant::now();
    let result = clone(&Source::GitHub("owner/repo".to_string()), &dest, limits, &Cancel::default(), &mut |_| {});
    assert!(matches!(result, Err(Error::Timeout { .. })), "{result:?}");
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(15), Duration::from_secs(30)), "the program that says nothing is ended, not waited for");
    assert!(!dest.exists() && !place.dir.join("made").exists());
}

#[test]
fn what_git_says_of_the_disk_and_of_the_network_is_told_in_the_words_of_the_rest_of_the_window() {
    let failed = |output: &str| Error::Failed { code: Some(128), output: output.to_string() };
    assert_eq!(why(&failed("fatal: could not create work tree dir '/x/y': Permission denied"), "o/r"), "permission was denied");
    assert_eq!(why(&failed("fatal: write error: No space left on device"), "o/r"), "the disk is full");
    assert!(why(&Error::Offline { output: "fatal: Could not resolve host: github.com".to_string() }, "o/r").contains("is there a network?"));
    assert!(why(&Error::Auth { output: "fatal: could not read Username".to_string() }, "o/r").contains("needs a login"));
    // A key that the server refused is a login, not a disk that said no.
    assert!(why(&failed("git@github.com: Permission denied (publickey)."), "o/r").contains("needs a login") || why(&failed("git@github.com: Permission denied (publickey)."), "o/r").contains("git said"));
    assert!(why(&Error::Timeout { secs: 180 }, "o/r").contains("did not answer"));
}

#[test]
fn a_github_that_answered_badly_is_told_as_that_and_never_as_a_network_that_is_missing() {
    for cause in [Unreachable::Server { status: 503 }, Unreachable::RateLimit { wait_secs: Some(90) }, Unreachable::RateLimit { wait_secs: None }, Unreachable::Certificate, Unreachable::Network] {
        let words = why(&Error::GhUnreachable { why: cause, output: "gh said something".to_string() }, "o/r");
        assert_eq!(words, cause.words(), "the sentence is the one that says what `gh` found, and nothing of gh's own line");
        assert!(!words.contains("is there a network?"), "{cause:?}: {words}");
    }
    assert!(why(&Error::GhUnreachable { why: Unreachable::Server { status: 502 }, output: String::new() }, "o/r").contains("502"), "a gateway that is down says its status");
}

#[test]
fn the_command_line_clones_a_folder_on_this_computer_and_says_where_it_went() {
    let Some(place) = Place::new("clone-cli") else { return };
    let (remote, url) = remote_of(&place);
    // Made of its folders one by one: a `/` in the name is not what Windows writes between folders, and what the command says is the path as the system spells it.
    let dest = place.dir.join("from-cli").join("repo");
    let (code, out, err) = super::cli::answer(&["clone".to_string(), "--json".to_string(), url.clone(), dest.display().to_string()]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let said: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(said["ok"], true);
    assert_eq!(said["clone"]["path"], dest.display().to_string());
    assert_eq!(said["clone"]["branch"], "main");
    assert!(dest.join("README.md").is_file());
    // For a person: one line.
    let again = place.dir.join("from-cli").join("again");
    let (code, out, _) = super::cli::answer(&["clone".to_string(), remote.display().to_string(), again.display().to_string()]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("cloned remote into {} (on main)\n", again.display()));
    // A folder that is there: the failure of a command, with its kind; and nothing of it is changed.
    let (code, out, _) = super::cli::answer(&["clone".to_string(), "--json".to_string(), url, dest.display().to_string()]);
    assert_eq!(code, 1);
    let said: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((said["ok"].clone(), said["error"]["kind"].clone()), (false.into(), "exists".into()));
}

#[test]
fn the_command_line_clones_from_the_file_address_that_git_writes_with_the_slashes_of_a_drive_and_all() {
    let Some(place) = Place::new("clone-cli-file-address") else { return };
    let (remote, _) = remote_of(&place);
    // `file:///C:/dir/remote.git` where a path has a drive (the slash after `file://` is the address's own and no part of the path), and
    // `file:///tmp/dir/remote.git` where it has none (there the second slash is the path's root, and stays).
    let slashes = remote.display().to_string().replace('\\', "/");
    let url = format!("file:///{}", slashes.trim_start_matches('/'));
    let dest = place.dir.join("from-file-address");
    let (code, out, err) = super::cli::answer(&["clone".to_string(), "--json".to_string(), url, dest.display().to_string()]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(dest.join("README.md").is_file());
}

#[test]
fn the_command_line_never_takes_an_address_for_an_option() {
    let Some(place) = Place::new("clone-cli-hostile") else { return };
    let proof = place.dir.join("PROOF");
    let dest = place.dir.join("never").display().to_string();
    let args = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<String>>();
    let option = format!("--upload-pack=touch {}", proof.display());
    // As an option of the command: it is not one that is known.
    let (code, _, err) = super::cli::answer(&args(&["clone", &option, &dest]));
    assert_eq!(code, 2, "{err}");
    // After two dashes it is a word, and a word that begins with a dash is not an address.
    let (code, _, err) = super::cli::answer(&args(&["clone", "--", &option, &dest]));
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("does not begin with a dash"), "{err}");
    let (code, _, _) = super::cli::answer(&args(&["clone", "--json", "--", "-u", &dest]));
    assert_eq!(code, 2);
    // No address, or too many words.
    for words in [&["clone"][..], &["clone", "a/b", "c", "d"][..]] {
        assert_eq!(super::cli::answer(&args(words)).0, 2, "{words:?}");
    }
    assert!(!proof.exists() && !Path::new(&dest).exists());
}
