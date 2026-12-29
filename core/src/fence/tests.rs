use super::*;
use std::collections::BTreeSet;

/// A folder of this test's own, with the real path that the system gives it (`/var` is `/private/var`), emptied.
fn scene(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap().join(format!("cursio-fence-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    crate::testkit::scratch::remove_at_exit(&base);
    base
}

fn ground_in(scene: &Path) -> Ground {
    Ground { home: scene.join("home"), profile: scene.join("data/fence/agent.sb") }
}

fn no_env(_: &str) -> Option<OsString> {
    None
}

/// What a POSIX shell makes of a line: the words, with white space outside quotes between them, `'...'` as it stands, `"..."` with a backslash before `\`, `"`, `$` and a backtick,
/// and a backslash outside quotes taking the next sign. Enough to read what `quote` wrote and what the tests write.
fn shell_words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut open = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(opener), _) if ch == opener => quote = None,
            (Some('"'), '\\') | (None, '\\') => {
                if let Some(next) = chars.next() {
                    word.push(next);
                    open = true;
                }
            }
            (Some(_), _) => word.push(ch),
            (None, '\'' | '"') => {
                quote = Some(ch);
                open = true;
            }
            (None, _) if ch.is_whitespace() => {
                if open {
                    words.push(std::mem::take(&mut word));
                    open = false;
                }
            }
            (None, _) => {
                word.push(ch);
                open = true;
            }
        }
    }
    if open {
        words.push(word);
    }
    words
}

// ---- which start is fenced ------------------------------------------------------------------------------------------------------------

#[test]
fn only_the_three_agents_that_have_no_fence_of_their_own_are_fenced() {
    for &vendor in crate::vendors::all() {
        assert_eq!(is_for(vendor), matches!(vendor, VendorId::OpenCode | VendorId::Omp | VendorId::Pi), "{vendor:?}");
    }
}

#[test]
fn a_start_is_fenced_only_where_the_setting_the_system_the_tool_and_the_process_all_allow() {
    for bits in 0..16u8 {
        let [setting, mac, tool, inside] = [bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0];
        let all_say_yes = setting && mac && tool && !inside;
        assert_eq!(fenced_when(setting, mac, tool, inside), all_say_yes, "setting {setting}, a Mac {mac}, the tool {tool}, already inside a fence {inside}");
    }
    // A computer that is not a Mac has no `sandbox-exec`, whatever its file of settings says.
    assert!(!fenced_when(true, false, false, false));
}

#[test]
fn a_test_is_never_fenced_by_the_machine_it_runs_on() {
    assert!(ground().is_none(), "no test reads the settings or the system");
    let _said = ground_in_test(ground_in(Path::new("/tmp/x")));
    assert!(ground().is_some());
}

#[test]
fn the_profile_file_is_made_once_and_holds_the_text_of_the_profile() {
    let path = profile_file().expect("the data folder of a test can be written");
    assert!(path.ends_with("fence/agent.sb"), "{path:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), PROFILE);
    assert_eq!(profile_file().as_deref(), Some(path.as_path()), "asked again, it is the same file");
}

// ---- the profile and the words that go with it ----------------------------------------------------------------------------------------

fn parameters_of_the_profile() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = PROFILE;
    while let Some(at) = rest.find("(param \"") {
        rest = &rest[at + "(param \"".len()..];
        names.insert(rest[..rest.find('"').unwrap()].to_string());
    }
    names
}

fn sample_places() -> Places {
    Places { project: PathBuf::from("/work/app"), git: None, home: PathBuf::from("/Users/me"), own: vec![PathBuf::from("/Users/me/.pi")] }
}

#[test]
fn the_words_define_every_parameter_that_the_profile_reads_and_no_other() {
    let words = prefix(Path::new("/data/fence/agent.sb"), &sample_places()).unwrap();
    let defined: BTreeSet<String> = words.windows(2).filter(|pair| pair[0] == "-D").map(|pair| pair[1].split('=').next().unwrap().to_string()).collect();
    assert_eq!(defined, parameters_of_the_profile(), "a parameter that the profile reads and no word defines is an error of `sandbox-exec`, and the agent does not start");
    assert_eq!(parameters_of_the_profile().len(), 3 + OWN_SLOTS);
}

#[test]
fn the_words_that_put_a_program_under_the_fence_are_these_and_an_unused_place_is_the_null_device() {
    assert_eq!(
        prefix(Path::new("/data/fence/agent.sb"), &sample_places()).unwrap(),
        [
            "/usr/bin/sandbox-exec", "-f", "/data/fence/agent.sb",
            "-D", "WORKTREE=/work/app",
            "-D", "GITDIR=/dev/null",
            "-D", "HOME=/Users/me",
            "-D", "OWN0=/Users/me/.pi",
            "-D", "OWN1=/dev/null", "-D", "OWN2=/dev/null", "-D", "OWN3=/dev/null", "-D", "OWN4=/dev/null", "-D", "OWN5=/dev/null",
        ]
    );
}

#[cfg(unix)]
#[test]
fn a_place_that_is_not_text_gives_no_words() {
    use std::os::unix::ffi::OsStringExt as _;
    let mut places = sample_places();
    places.project = PathBuf::from(OsString::from_vec(vec![b'/', 0xff, 0xfe]));
    assert_eq!(prefix(Path::new("/data/fence/agent.sb"), &places), None);
}

#[test]
fn the_profile_takes_writes_away_first_and_what_hands_over_the_next_git_command_back_last() {
    let at = |text: &str| PROFILE.find(text).unwrap_or_else(|| panic!("the profile has no `{text}`"));
    let deny_all = at("(deny file-write*)\n");
    let allow = at("(allow file-write*");
    // The clone's own `.git` is inside the project and a Worktree's is the clone's: a hook and the settings of either are denied.
    let denied = [
        r#"(deny file-write* (subpath (string-append (param "GITDIR") "/hooks")))"#,
        r#"(deny file-write* (literal (string-append (param "GITDIR") "/config")))"#,
        r#"(deny file-write* (subpath (string-append (param "WORKTREE") "/.git/hooks")))"#,
        r#"(deny file-write* (literal (string-append (param "WORKTREE") "/.git/config")))"#,
    ];
    assert!(at("(allow default)") < deny_all && deny_all < allow, "later rules win: everything, then no writes, then the places");
    for text in denied {
        assert!(allow < at(text), "a hook and the settings of the repository are denied AFTER the folder that holds them is allowed: {text}");
    }
    for folder in ["/.ssh", "/.aws", "/.gnupg", "/Library/Keychains"] {
        assert!(PROFILE.contains(&format!(r#"(deny file-read* (subpath (string-append (param "HOME") "{folder}")))"#)), "{folder}");
    }
    assert!(!PROFILE.contains("(deny network"), "the network is not touched");
}

// ---- where a fenced start may write ---------------------------------------------------------------------------------------------------

#[test]
fn a_folder_with_no_git_is_the_project_and_has_no_git_folder() {
    let scene = scene("nogit");
    let folder = scene.join("work/plain");
    std::fs::create_dir_all(&folder).unwrap();
    let places = places(VendorId::Pi, &folder, &scene.join("home"), &no_env);
    assert_eq!((places.project, places.git), (folder, None));
}

#[test]
fn a_folder_in_a_clone_is_in_the_project_that_holds_it_and_its_git_folder_is_the_clones_own() {
    let scene = scene("clone");
    let clone = scene.join("work/clone");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join("src/deep")).unwrap();
    let places = places(VendorId::Omp, &clone.join("src/deep"), &scene.join("home"), &no_env);
    assert_eq!(places.project, clone, "an agent started in a folder below the root of the project works on the project");
    assert_eq!(places.git, Some(clone.join(".git")), "the folder whose hooks and settings the profile keeps read-only");
}

#[test]
fn a_linked_worktree_writes_the_git_folder_of_the_clone_it_was_made_from() {
    let scene = scene("linked");
    let clone = scene.join("work/clone");
    let worktree = scene.join("work/tasks/feat");
    let admin = clone.join(".git/worktrees/feat");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::write(admin.join("commondir"), "../..\n").unwrap();
    std::fs::write(worktree.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    let places = places(VendorId::OpenCode, &worktree, &scene.join("home"), &no_env);
    assert_eq!(places.project, worktree);
    assert_eq!(places.git, Some(clone.join(".git")), "a commit writes objects and branches in the clone's folder, which lies outside the Worktree");
}

#[test]
fn a_git_project_that_is_the_whole_of_the_home_folder_is_not_the_project() {
    let scene = scene("dotfiles");
    let home = scene.join("home");
    std::fs::create_dir_all(home.join(".git")).unwrap();
    let folder = home.join("code/tool");
    std::fs::create_dir_all(&folder).unwrap();
    let places = places(VendorId::Pi, &folder, &home, &no_env);
    assert_eq!((places.project, places.git), (folder, None), "dotfiles kept in git at the home folder would let the agent write everything that the person has");
}

#[cfg(unix)]
#[test]
fn a_folder_is_named_by_its_real_path_also_where_it_is_not_made_yet() {
    let scene = scene("links");
    let real = scene.join("real");
    std::fs::create_dir_all(&real).unwrap();
    std::os::unix::fs::symlink(&real, scene.join("link")).unwrap();
    assert_eq!(resolved(&scene.join("link")), real);
    assert_eq!(resolved(&scene.join("link/not/made/yet")), real.join("not/made/yet"), "the system compares real paths, and the agent's own folder is made by the agent");
}

#[test]
fn each_agent_may_write_its_own_folders_and_only_those() {
    let scene = scene("own");
    let home = scene.join("home");
    let under = |rel: &[&str]| rel.iter().map(|rel| home.join(rel)).collect::<Vec<_>>();
    assert_eq!(
        places(VendorId::OpenCode, &scene, &home, &no_env).own,
        under(&[".config/opencode", ".local/share/opencode", ".cache/opencode", ".local/state/opencode"]),
        "its settings, its data (sessions and sign-in), and the cache and state that it keeps beside them"
    );
    assert_eq!(places(VendorId::Omp, &scene, &home, &no_env).own, under(&[".omp"]), "the folder above `.omp/agent`, which holds the rest of what omp keeps");
    assert_eq!(places(VendorId::Pi, &scene, &home, &no_env).own, under(&[".pi"]));
}

#[test]
fn a_folder_that_a_variable_of_the_card_names_is_the_agents_own_too_where_it_is_a_whole_path() {
    let scene = scene("account");
    let home = scene.join("home");
    // A whole path of this system: `/srv/...` has no drive, so it is not whole on Windows.
    let account = scene.join("accounts").join("work");
    let env = |name: &str| match name {
        "PI_CODING_AGENT_DIR" => Some(account.clone().into_os_string()),
        "OMP_CODING_AGENT_DIR" => Some(OsString::from("relative/dir")),
        _ => None,
    };
    let own = places(VendorId::Omp, &scene, &home, &env).own;
    assert_eq!(own, [home.join(".omp"), account.clone()], "an account's folder is where its sign-in is written; a path that is not whole is nobody's");
    let twice = |_: &str| Some(OsString::from(home.join(".omp")));
    assert_eq!(places(VendorId::Omp, &scene, &home, &twice).own, [home.join(".omp")], "a place is said once");
}

#[test]
fn a_tilde_that_pi_takes_as_the_home_folder_is_that_folder_where_it_may_write_and_no_other_tilde_is() {
    let scene = scene("tilde");
    let home = scene.join("home");
    let env = |name: &str| match name {
        "PI_CODING_AGENT_DIR" => Some(OsString::from("~/pi-work")),
        "OMP_CODING_AGENT_DIR" => Some(OsString::from("~/omp-work")),
        _ => None,
    };
    // pi reads `~/pi-work` of its variable as `pi-work` in the home folder, and the fence lets it write there.
    assert_eq!(places(VendorId::Pi, &scene, &home, &env).own, [home.join(".pi"), home.join("pi-work")]);
    // The variable of pi is read the same by omp, which is a fork of it; the variable that is omp's own is read as it stands, and a path that is not whole is nobody's.
    assert_eq!(places(VendorId::Omp, &scene, &home, &env).own, [home.join(".omp"), home.join("pi-work")]);
    // `~user`, and a `~` that is not the first letter, are not the home folder.
    let other = |_: &str| Some(OsString::from("~someone/x"));
    assert_eq!(places(VendorId::Pi, &scene, &home, &other).own, [home.join(".pi")]);
}

// ---- the line of a Terminal -----------------------------------------------------------------------------------------------------------

/// The line that `guarded` makes for `plain` in `folder`, with the ground of `scene` and no variable in the environment of the process.
fn fenced_in(scene: &Path, plain: &str, folder: Option<&Path>) -> String {
    guarded_in(plain.to_string(), folder.and_then(Path::to_str), &ground_in(scene), &no_env)
}

fn the_work_folder(name: &str) -> (PathBuf, PathBuf) {
    let scene = scene(name);
    let work = scene.join("work");
    std::fs::create_dir_all(&work).unwrap();
    (scene, work)
}

// The line is written out here with the plain paths of a Mac; a Windows path has a `\` and a `:` in it, and is in quotes in the line.
#[cfg(unix)]
#[test]
fn a_start_of_an_agent_that_has_no_fence_gets_the_fence_in_front_of_its_program() {
    let (scene, work) = the_work_folder("line");
    let fenced = fenced_in(&scene, "opencode --model x/y\r", Some(&work));
    let home = scene.join("home");
    let expected = format!(
        "/usr/bin/sandbox-exec -f {profile} -D WORKTREE={work} -D GITDIR=/dev/null -D HOME={home} -D OWN0={home}/.config/opencode -D OWN1={home}/.local/share/opencode \
         -D OWN2={home}/.cache/opencode -D OWN3={home}/.local/state/opencode -D OWN4=/dev/null -D OWN5=/dev/null opencode --model x/y\r",
        profile = ground_in(&scene).profile.display(),
        work = work.display(),
        home = home.display(),
    );
    assert_eq!(fenced, expected);
}

#[test]
fn what_stands_before_the_program_and_after_it_is_kept_as_it_was() {
    let (scene, work) = the_work_folder("kept");
    let home = scene.join("home");
    // The word of the line as it is written in it: a path of Windows, with its `\` and its `:`, is in quotes there.
    let own = |agent: &str| format!("-D {}", quote(&format!("OWN0={}", home.join(agent).display())).unwrap());
    let fenced = fenced_in(&scene, "FOO=1 BAR='a b' /opt/homebrew/bin/pi --continue 'two words' \"$X\"\r\n", Some(&work));
    assert!(fenced.starts_with("FOO=1 BAR='a b' /usr/bin/sandbox-exec -f "), "{fenced}");
    assert!(fenced.contains(&own(".pi")), "{fenced}");
    assert!(fenced.ends_with(" /opt/homebrew/bin/pi --continue 'two words' \"$X\"\r\n"), "{fenced}");
    let omp = fenced_in(&scene, "omp", Some(&work));
    assert!(omp.ends_with(" omp") && omp.contains(&own(".omp")), "{omp}");
}

#[test]
fn a_fenced_line_is_the_words_of_the_fence_and_then_the_words_of_the_line_to_a_shell() {
    let scene = scene("roundtrip");
    // A folder that wants every kind of quoting: a space, a quote, a dollar sign, a backtick, a backslash and a letter with its accent
    // (a name that is made on Windows has no `"` and no `\`, so the folder made there has the rest).
    let work = scene.join(if cfg!(windows) { "it's a $HOME `x` café" } else { "it's a \"fine\" $HOME `x` \\ café" });
    std::fs::create_dir_all(&work).unwrap();
    let line = "pi --say 'hello  world' plain";
    let fenced = fenced_in(&scene, line, Some(&work));
    let words = shell_words(&fenced);
    let expected = prefix(&ground_in(&scene).profile, &places(VendorId::Pi, &work, &scene.join("home"), &no_env)).unwrap();
    let tail = shell_words(line);
    assert_eq!(words, [expected.clone(), tail].concat(), "{fenced}");
    assert!(words.iter().any(|word| *word == format!("WORKTREE={}", work.display())), "the folder arrives whole, in one word");
}

#[test]
fn a_line_that_is_not_plainly_one_start_of_these_agents_is_left_as_it_is() {
    let (scene, work) = the_work_folder("left");
    for line in [
        "claude --dangerously-skip-permissions\r",
        "codex\r",
        "\"$CURSIO_BIN\" acp --name omp --cwd /x -- omp acp\r",
        "cd /x && opencode\r",
        "opencode | tee out\r",
        "opencode &\r",
        "opencode > out\r",
        "opencode; ls\r",
        "(opencode)\r",
        "npx -y pi-acp\r",
        "env X=1 opencode\r",
        "echo opencode\r",
        "ls pi\r",
        "/usr/bin/sandbox-exec -f /tmp/own.sb opencode\r",
        "FOO=1\r",
        "\r",
        "",
        "   \r",
    ] {
        assert_eq!(fenced_in(&scene, line, Some(&work)), line, "{line:?}");
    }
}

#[test]
fn a_start_in_a_folder_that_is_not_known_is_not_fenced() {
    let (scene, work) = the_work_folder("nofolder");
    for folder in [None, Some(Path::new("")), Some(Path::new("relative/dir"))] {
        assert_eq!(fenced_in(&scene, "opencode\r", folder), "opencode\r", "{folder:?}");
    }
    assert_ne!(fenced_in(&scene, "opencode\r", Some(&work)), "opencode\r");
}

#[test]
fn a_start_is_not_fenced_where_the_ground_says_it_is_not_to_be() {
    let (scene, work) = the_work_folder("noground");
    assert_eq!(guarded("opencode\r".to_string(), work.to_str()), "opencode\r", "off, not a Mac, no tool or already inside a fence: no ground");
    let _ground = ground_in_test(ground_in(&scene));
    let fenced = guarded("opencode\r".to_string(), work.to_str());
    assert!(fenced.starts_with("/usr/bin/sandbox-exec -f ") && fenced.ends_with(" opencode\r"), "with a ground it is the ground's: {fenced}");
    assert_eq!(guarded("claude\r".to_string(), work.to_str()), "claude\r", "and an agent that is not one of the three stays as it is");
}

// The value is a path written in a line of a POSIX shell, where a `\` takes the next sign and a Windows path is not a word.
#[cfg(unix)]
#[test]
fn a_variable_that_names_the_agents_folder_is_read_from_the_line_and_a_value_that_is_not_known_gives_no_fence() {
    let (scene, work) = the_work_folder("vars");
    let accounts = scene.join("accounts/work");
    let plain = format!("PI_CODING_AGENT_DIR={} omp\r", accounts.display());
    let fenced = fenced_in(&scene, &plain, Some(&work));
    assert!(fenced.contains(&format!("-D OWN1={}", accounts.display())), "the account's folder is written to: {fenced}");
    let quoted = fenced_in(&scene, &format!("PI_CODING_AGENT_DIR='{}' omp", scene.join("a b").display()), Some(&work));
    assert!(quoted.contains(&format!("'OWN1={}'", scene.join("a b").display())), "{quoted}");
    for unknown in ["PI_CODING_AGENT_DIR=$HOME/.pi-work omp", "OMP_CODING_AGENT_DIR=~/x omp", "PI_CODING_AGENT_DIR=`pwd` omp"] {
        assert_eq!(fenced_in(&scene, unknown, Some(&work)), unknown, "a folder that the shell works out is not known here, and a fence that shuts the agent out of it would stop it");
    }
    let other = "SOMETHING_ELSE=$HOME omp";
    assert_ne!(fenced_in(&scene, other, Some(&work)), other, "a variable that the agent does not read its folder from does not matter");
}

#[test]
fn a_word_that_has_a_control_character_in_it_is_never_put_in_a_line() {
    assert_eq!(quote("a\nb"), None);
    assert_eq!(quote("a\u{7f}b"), None);
    let (scene, _work) = the_work_folder("control");
    // The folder is not made: the line is told where the pane starts, and a name with a tab in it cannot be made on Windows.
    let odd = scene.join("tab\there");
    assert_eq!(fenced_in(&scene, "opencode\r", Some(&odd)), "opencode\r");
}

#[test]
fn a_word_is_quoted_as_it_is_where_it_is_plain_and_in_single_quotes_where_it_is_not() {
    assert_eq!(quote("/Users/me/work-1/a.b_c+d,e:f@g%h=i").as_deref(), Some("/Users/me/work-1/a.b_c+d,e:f@g%h=i"));
    assert_eq!(quote("a b").as_deref(), Some("'a b'"));
    assert_eq!(quote("it's").as_deref(), Some("'it'\\''s'"));
    assert_eq!(quote("$HOME").as_deref(), Some("'$HOME'"));
    assert_eq!(quote("").as_deref(), Some("''"));
    for word in ["a b", "it's", "$HOME", "`x`", "\\", "!x", "é", "\"q\""] {
        assert_eq!(shell_words(&quote(word).unwrap()), [word], "{word}");
    }
}

#[test]
fn the_start_that_a_line_names_is_found_by_the_program_and_not_by_a_word_after_it() {
    let found = |line: &str| start_of(line).map(|start| (start.vendor, start.at));
    assert_eq!(found("opencode"), Some((VendorId::OpenCode, 0)));
    assert_eq!(found("A=1 B='x y' omp -p hi"), Some((VendorId::Omp, 12)));
    assert_eq!(found("/usr/local/bin/pi"), Some((VendorId::Pi, 0)));
    assert_eq!(found("claude opencode"), None);
    assert_eq!(found("cursor-agent --model omp"), None);
    assert_eq!(found("A=1"), None);
}

// ---- a fenced start is as much as its words ask for ------------------------------------------------------------------------------------

#[test]
fn a_fenced_line_asks_for_what_the_line_asked_and_names_the_same_agents() {
    use crate::vendors::power;
    let (scene, work) = the_work_folder("power");
    for plain in [
        "opencode",
        "opencode --auto",
        "FOO=1 opencode run --auto 'fix it'",
        "omp",
        "omp --auto-approve",
        "omp --approval-mode yolo",
        "omp --approval-mode always-ask",
        "omp --approval-mode write",
        "pi",
        "/opt/homebrew/bin/pi --continue",
    ] {
        let fenced = fenced_in(&scene, plain, Some(&work));
        assert_ne!(fenced, plain, "{plain}: fenced");
        assert_eq!(power::asked_by(&fenced), power::asked_by(plain), "{plain}: what the words ask for");
        assert_eq!(power::level_by(&fenced), power::level_by(plain), "{plain}: what the start lets the agent do");
        assert_eq!(power::names_an_agent(&fenced), power::names_an_agent(plain), "{plain}: the agent is still named");
    }
    // Spelled out, because the equal pairs above could be equal at `Unknown`.
    assert_eq!(power::asked_by(&fenced_in(&scene, "opencode --auto", Some(&work))), power::Level::Full);
    assert_eq!(power::asked_by(&fenced_in(&scene, "omp --approval-mode yolo", Some(&work))), power::Level::Full);
    assert_eq!(power::level_by(&fenced_in(&scene, "pi", Some(&work))), power::Level::Full, "pi has no approval step: it is `Full` fenced as it is bare");
}

// ---- the program that a Thread starts -------------------------------------------------------------------------------------------------

#[test]
fn only_the_agents_that_have_no_fence_get_one_for_a_thread() {
    let scene = scene("thread");
    let _ground = ground_in_test(ground_in(&scene));
    let folder = scene.join("work");
    std::fs::create_dir_all(&folder).unwrap();
    for vendor in [VendorId::OpenCode, VendorId::Omp, VendorId::Pi] {
        let words = thread_prefix(Some(vendor), &folder, &no_env).unwrap_or_else(|| panic!("{vendor:?}"));
        assert_eq!(&words[..3], [SANDBOX_EXEC, "-f", ground_in(&scene).profile.to_str().unwrap()]);
        assert!(words.contains(&format!("WORKTREE={}", folder.display())), "{vendor:?}");
    }
    for &vendor in crate::vendors::all().iter().filter(|vendor| !is_for(**vendor)) {
        assert_eq!(thread_prefix(Some(vendor), &folder, &no_env), None, "{vendor:?} has a fence of its own or none to turn on, and is started as it was");
    }
    assert_eq!(thread_prefix(None, &folder, &no_env), None, "an agent that is no card's");
}

#[test]
fn a_thread_that_is_not_to_be_fenced_gets_no_words() {
    let folder = scene("threadoff");
    assert_eq!(thread_prefix(Some(VendorId::OpenCode), &folder, &no_env), None, "no ground: the setting is off, or this is not a Mac");
}
