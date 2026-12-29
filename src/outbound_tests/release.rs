//! Item t6 of the audit: the release and the repository's supply chain. Who can send something here: anyone who reads the public
//! repository, anyone who opens a pull request (a fork included), and a stranger's crate or action that is added by a careless line.
//!
//! These tests read the workflows, the release scripts, `bundle.sh`, `deny.toml` and `Cargo.lock` as text (no YAML crate is a dependency,
//! and the shape of the files is simple enough that a line reader of eighty lines is the whole parser), and pin what the audit found true:
//! a run for a pull request reaches no secret, the token writes in one job only, no event's text is pasted into a shell, an action is one of
//! six, the app is made of five named files, the entitlements ask for the microphone alone. A line of the files that moves any of this is a
//! new fact for the owner to look at, not a quiet edit.

use std::collections::BTreeSet;

use super::programs::sources;

fn read(rel: &str) -> String {
    std::fs::read_to_string(crate::testkit::tree::root().join(rel)).unwrap_or_else(|why| panic!("{rel} was not read: {why}"))
}

const CI: &str = ".github/workflows/ci.yml";
const RELEASE: &str = ".github/workflows/release.yml";
const WORKFLOWS: &[&str] = &[CI, RELEASE];

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The lines of a file with their numbers (from 1), the lines that are only a comment taken out.
fn code_lines(text: &str) -> Vec<(usize, &str)> {
    text.lines().enumerate().map(|(at, line)| (at + 1, line)).filter(|(_, line)| !line.trim_start().starts_with('#')).collect()
}

/// One step of a job: its lines from the `- ` that begins it to the line before the next line that is no deeper than that dash.
/// The dash line is shown with the dash taken out, so that every key of the step stands at `dash + 2`.
struct Step {
    first: usize,
    last: usize,
    dash: usize,
    lines: Vec<String>,
}

fn steps(text: &str) -> Vec<Step> {
    let lines = code_lines(text);
    let mut out: Vec<Step> = Vec::new();
    let mut open: Option<Step> = None;
    for (number, line) in lines {
        let trimmed = line.trim_start();
        let begins = trimmed
            .strip_prefix("- ")
            .is_some_and(|rest| ["name:", "uses:", "run:", "id:", "if:", "env:", "with:", "shell:"].iter().any(|key| rest.starts_with(key)));
        if let Some(step) = open.as_mut() {
            if !trimmed.is_empty() && indent(line) <= step.dash {
                out.push(open.take().unwrap());
            } else {
                step.last = number;
                step.lines.push(line.to_string());
                continue;
            }
        }
        if begins {
            let dash = indent(line);
            let shown = format!("{}  {}", " ".repeat(dash), &trimmed[2..]);
            open = Some(Step { first: number, last: number, dash, lines: vec![shown] });
        }
    }
    out.extend(open);
    out
}

impl Step {
    fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// The value of a key that stands at the step's own depth: the rest of its line and, for a block, the lines under it.
    fn value_of(&self, key: &str) -> Option<String> {
        let key_indent = self.dash + 2;
        let mut found = None::<String>;
        for line in &self.lines {
            if line.trim().is_empty() {
                if let Some(value) = found.as_mut() {
                    value.push('\n');
                }
                continue;
            }
            if indent(line) == key_indent {
                if found.is_some() {
                    break;
                }
                if let Some(rest) = line.trim_start().strip_prefix(key).and_then(|rest| rest.strip_prefix(':')) {
                    found = Some(format!("{}\n", rest.trim()));
                    continue;
                }
            } else if indent(line) > key_indent
                && let Some(value) = found.as_mut() {
                    value.push_str(line);
                    value.push('\n');
                }
        }
        found
    }
}

fn step_at(all: &[Step], number: usize) -> Option<&Step> {
    all.iter().find(|step| step.first <= number && number <= step.last)
}

/// A workflow's steps must be read in whole, or every test below would pass over nothing.
#[test]
fn the_reader_of_the_workflows_finds_every_step() {
    let ci = steps(&read(CI));
    let release = steps(&read(RELEASE));
    // fix147 (CI on our own Mac): every job of ci.yml gained a step that waits for a quiet Mac and one that lets it go, the Linux and macOS
    // jobs the Mac's build tools, the Linux job the Linux target and its clippy, the dependencies job cargo-deny of its own: twenty-three steps
    // (ten, eight and five), fifteen of them with a `run:`. The dmg job gained the same two guards: twenty-two steps in release.yml (twenty
    // and two), seventeen with a `run:`.
    // MENDED to the new fact, not loosened: the crate may be cut into packages, and each of the two jobs that compile gained one step, `The crate`,
    // that says so once (it has a `run:`): twenty-five steps in ci.yml (eleven, nine and five), seventeen of them with a `run:`.
    assert_eq!(ci.len(), 25, "ci.yml has twenty-five steps (eleven, nine and five); the reader found {}", ci.len());
    assert_eq!(release.len(), 22, "release.yml has twenty-two steps (twenty and two); the reader found {}", release.len());
    let runs = ci.iter().chain(&release).filter(|step| step.value_of("run").is_some()).count();
    assert_eq!(runs, 34, "seventeen steps of ci.yml and seventeen of release.yml have a `run:`; the reader found {runs}");
}

/// `actions/checkout` leaves the run's token in `.git/config` unless it is told not to, and every later step (cargo runs the `build.rs`
/// of all 800 crates) can read it. The token is read-only here and ends with the run, so the harm is small; the cure is one line, and the
/// release job already has it. Red on the three checkouts of `ci.yml` before t6 mended them.
#[test]
fn every_checkout_leaves_no_token_in_the_checked_out_folder() {
    let mut seen = 0;
    let mut kept = Vec::new();
    for file in WORKFLOWS {
        for step in steps(&read(file)) {
            if step.value_of("uses").is_some_and(|uses| uses.starts_with("actions/checkout@")) {
                seen += 1;
                if !step.text().contains("persist-credentials: false") {
                    kept.push(format!("{file}:{}", step.first));
                }
            }
        }
    }
    assert_eq!(seen, 4, "the workflows have four checkouts (three in ci.yml, one in release.yml)");
    assert!(kept.is_empty(), "these checkouts keep the token of the run in the folder for every later step: {kept:?}");
}

/// A trigger that runs on a stranger's words (a comment, an issue) or with the rights of the base repository on a pull request's code is the
/// classic way into a repository's secrets. None is used; a pull request runs as `pull_request`, with a read-only token and no secret
/// when it comes from a fork.
#[test]
fn no_workflow_starts_on_a_trigger_that_runs_a_stranger_s_words_or_code_with_the_rights_of_the_repository() {
    let dangerous = [
        "pull_request_target", "workflow_run", "issue_comment", "issues", "discussion", "discussion_comment", "pull_request_review",
        "pull_request_review_comment", "repository_dispatch", "fork", "watch",
    ];
    for file in WORKFLOWS {
        let text = read(file);
        let events: Vec<String> = code_lines(&text)
            .into_iter()
            .skip_while(|(_, line)| !line.starts_with("on:"))
            .skip(1)
            .take_while(|(_, line)| line.starts_with(' ') || line.is_empty())
            .filter(|(_, line)| indent(line) == 2)
            .map(|(_, line)| line.trim().trim_end_matches(':').to_string())
            .collect();
        assert!(events.iter().any(|event| event == "pull_request" || event == "push"), "{file}: the `on:` block was not read: {events:?}");
        for event in &events {
            assert!(!dangerous.contains(&event.as_str()), "{file} starts on `{event}`: it runs on words or code of a stranger with the repository's rights");
        }
    }
}

/// Text that an event carries (a branch's name, a pull request's title) pasted into a shell with `${{ }}` is code that the sender wrote. Every
/// workflow here gives what it needs through `env:` and reads it as `"$NAME"`; this pins that no `run:` has an expression in it.
#[test]
fn a_run_step_reads_what_an_event_says_through_env_and_never_inline() {
    let mut inline = Vec::new();
    for file in WORKFLOWS {
        for step in steps(&read(file)) {
            if let Some(run) = step.value_of("run")
                && run.contains("${{") {
                    inline.push(format!("{file}:{}", step.first));
                }
        }
    }
    assert!(inline.is_empty(), "these `run:` blocks have an expression of the workflow in them (give it through `env:`): {inline:?}");
}

/// The token reads and nothing more at the top of each file; the one job that makes the DRAFT release writes (`contents` only) and runs
/// nothing but `gh`. Another write right, or a write at the top, is a wider token for every step of every run, builds of a fork's pull request included.
#[test]
fn the_token_reads_everything_and_writes_in_the_one_job_that_makes_the_draft() {
    let mut writes = Vec::new();
    // Every workflow of the folder, and not only the ones that the other tests of this file name: a file that is added comes under the same rule.
    let mut files: Vec<String> = std::fs::read_dir(crate::testkit::tree::root().join(".github/workflows"))
        .expect("the folder of the workflows")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml"))
        .map(|name| format!(".github/workflows/{name}"))
        .collect();
    files.sort();
    assert!(WORKFLOWS.iter().all(|file| files.iter().any(|found| found == file)), "the workflows that this file names are in the folder: {files:?}");
    for file in &files {
        let text = read(file);
        assert!(text.contains("\npermissions:\n  contents: read\n"), "{file} has no top `permissions:` with `contents: read` alone");
        for (number, line) in code_lines(&text) {
            let line = line.trim();
            if line.ends_with(": write") || line.contains("write-all") || line.starts_with("id-token:") {
                writes.push(format!("{file}:{number} {line}"));
            }
        }
    }
    assert_eq!(writes.len(), 1, "the only right to write is `contents: write` of the draft job: {writes:?}");
    assert!(writes[0].starts_with(RELEASE) && writes[0].ends_with("contents: write"), "{writes:?}");
    let release = read(RELEASE);
    let draft_job = release.split("\n  draft:\n").nth(1).expect("the draft job");
    assert!(draft_job.contains("    permissions:\n      contents: write\n"), "the write right is in the draft job");
    assert!(!draft_job.contains("actions/checkout"), "the job that may write checks out nothing: it runs no code of the repository");
    assert!(!draft_job.contains("cargo ") && !draft_job.contains("bundle.sh") && !draft_job.contains("sh release/"), "the job that may write builds and runs nothing but `gh`");
}

/// A pull request, from a fork or not, never signs: `SIGN` is false for it, and a secret is named only on a step that needs `SIGN` (or what only
/// a signed run sets), plus the two booleans at the top of the job that say which secrets exist. `ci.yml` names none.
#[test]
fn a_secret_is_read_only_by_steps_that_a_pull_request_never_reaches() {
    assert!(!read(CI).contains("secrets."), "ci.yml names a secret");
    let text = read(RELEASE);
    let all = steps(&text);
    let mut named = 0;
    for (number, line) in code_lines(&text) {
        if !line.contains("secrets.") {
            continue;
        }
        named += 1;
        match step_at(&all, number) {
            Some(step) => {
                let body = step.text();
                assert!(
                    body.contains("env.SIGN == 'true'") || body.contains("env.NOTARIZED == 'true'"),
                    "release.yml:{number} names a secret in a step that is not tied to `SIGN`: {}",
                    line.trim()
                );
            }
            None => {
                let line = line.trim();
                assert!(line.starts_with("SECRETS_SET:") || line.starts_with("SIGN:"), "release.yml:{number}: a secret outside a step: {line}");
                if line.starts_with("SIGN:") {
                    assert!(line.contains("github.event_name != 'pull_request'"), "SIGN is not false for a pull request: {line}");
                }
            }
        }
    }
    assert!(named >= 12, "the reader found only {named} lines that name a secret");
    let draft_job = text.split("\n  draft:\n").nth(1).expect("the draft job");
    assert!(!draft_job.contains("secrets."), "the draft job uses the run's own token alone");
}

/// The actions a workflow may run. Two are GitHub's own (`actions/`), four are another person's: each of those four is a place where a
/// maintainer's account decides what runs here, so a seventh has to be read first, and the table of them (file, line, ref today) is in the
/// audit's report. Docker images and local actions are not used.
const ACTIONS: &[&str] = &[
    "actions/checkout", "actions/upload-artifact", "actions/download-artifact", "dtolnay/rust-toolchain", "Swatinem/rust-cache",
    "EmbarkStudios/cargo-deny-action",
];

#[test]
fn the_actions_that_the_workflows_use_are_these_six_and_no_others() {
    let mut used = BTreeSet::new();
    let mut count = 0;
    for file in WORKFLOWS {
        for step in steps(&read(file)) {
            if let Some(uses) = step.value_of("uses") {
                count += 1;
                let (name, version) = uses.trim().split_once('@').unwrap_or_else(|| panic!("{file}:{}: `{}` has no ref", step.first, uses.trim()));
                assert!(!version.is_empty(), "{file}:{}: no ref", step.first);
                assert!(ACTIONS.contains(&name), "{file}:{} runs `{name}`, an action that the audit did not read: add it to ACTIONS and to the table of the report", step.first);
                used.insert(name.to_string());
            }
        }
    }
    assert_eq!(count, 13, "the workflows have thirteen `uses:` lines");
    assert_eq!(used.len(), ACTIONS.len(), "every action of the list is used: {used:?}");
    let dependabot = read(".github/dependabot.yml");
    assert!(dependabot.contains("package-ecosystem: github-actions"), "dependabot does not update the steps of the workflows");
    assert!(dependabot.contains("package-ecosystem: cargo"), "dependabot does not update the libraries");
    // The public repository stays quiet: a limit of 0 opens no pull request for a version update, in any ecosystem (security updates are a separate
    // setting that the limit does not touch).
    let code = code_lines(&dependabot);
    let ecosystems = code.iter().filter(|(_, line)| line.trim_start().starts_with("- package-ecosystem:")).count();
    let silent = code.iter().filter(|(_, line)| line.trim() == "open-pull-requests-limit: 0").count();
    assert_eq!(ecosystems, 2, "dependabot.yml names the libraries and the steps of the workflows, nothing more");
    assert_eq!(silent, ecosystems, "every ecosystem of dependabot.yml keeps `open-pull-requests-limit: 0`: a version update opens no pull request");
}

/// The release looks at its tag before a compiler is fetched, and a tag is the only thing that makes a draft: the version of `Cargo.toml`
/// is read by the same line as `bundle.sh` reads it.
#[test]
fn the_release_checks_its_tag_before_a_compiler_is_fetched() {
    let text = read(RELEASE);
    let body: String = code_lines(&text).iter().map(|(_, line)| format!("{line}\n")).collect();
    let check = body.find("bash release/check_tag.sh").expect("the tag is checked");
    let compiler = body.find("uses: dtolnay/rust-toolchain").expect("the compiler is fetched");
    assert!(check < compiler, "the tag is checked after the compiler is fetched");
    assert!(body.contains("--verify-tag"), "the draft is made without `--verify-tag`");
    assert!(body.contains("--draft"), "the release is not a draft");
    assert!(!body.contains("gh release create") || !body.contains("--latest"), "a release made here must not take the place of the latest");
}

/// Every `cargo` of a workflow keeps to the lock file: a dependency that moved between the commit and the run would be built unseen.
#[test]
fn cargo_is_run_with_the_lock_in_every_workflow() {
    let mut seen = 0;
    for file in WORKFLOWS {
        for (number, line) in code_lines(&read(file)) {
            if ["cargo build", "cargo test", "cargo clippy", "cargo check", "cargo run", "cargo install", "cargo metadata"].iter().any(|word| line.contains(word)) {
                seen += 1;
                assert!(line.contains("--locked"), "{file}:{number} runs cargo without `--locked`: {}", line.trim());
            }
        }
    }
    // fix147: on our own Mac the Linux job also runs clippy for the Linux target, and the dependencies job installs cargo-deny (`cargo install
    // --locked`): seven lines (clippy and test in the Linux job and the macOS job, the Linux target's clippy, the install, and build in release.yml).
    assert_eq!(seen, 7, "the workflows run cargo seven times (clippy, test and the Linux target's clippy, clippy and test, the install of cargo-deny in ci.yml, build in release.yml): {seen}");
}

/// What is copied into the app, named one by one: the program, two icons, the two programs for Linux computers and the one for Windows computers
/// (`bundle.sh`; the last is the file that a Windows computer made, put in as it is), the manifest, the Luau files and the pictures of each plugin that
/// `plugins/SHIPPED` names, and the compiled icon (`icon/put_icon.sh`, which `bundle.sh` runs: the file that `actool` has just compiled, or the finished
/// one that is kept in the tree).
/// A copy of a folder or of a pattern would put a `.git`, a `.par` or a fixture in the dmg without a line that says so; this fails when one is added.
#[test]
fn the_app_is_made_of_named_files_alone() {
    let copies = |text: &str, word: &str| -> BTreeSet<String> {
        code_lines(text).into_iter().map(|(_, line)| line.trim().to_string()).filter(|line| line.starts_with(word)).collect()
    };
    let bundle = read("bundle.sh");
    let expected: BTreeSet<String> = [
        // The program is the one of the CPU that CURSIO_MAC_ARCH names, so its place is a variable that stands for one of the two named files below
        // (it was `$target/release/cursio`, the one place, before the build for Intel Macs).
        r#"cp "$program" "$app/Contents/MacOS/cursio""#,
        r#"cp icon/AppIcon.icns "$app/Contents/Resources/AppIcon.icns""#,
        r#"cp icon/AppIconDark.icns "$app/Contents/Resources/AppIconDark.icns""#,
        r#"cp "$target/linux/$triple/release/cursio" "$app/Contents/Resources/remote/cursio-linux-$arch""#,
        // The program for Windows computers is one more named file, since the app carries it for "Install Cursio" (b2450): the pin is mended to that fact.
        r#"cp "$CURSIO_WINDOWS_EXE" "$app/Contents/Resources/remote/cursio-windows-x86_64.exe""#,
        // The plugins that come with the app (`plugins/SHIPPED` names the folders of `plugins/`): of each its manifest, and the files that the one `find` below names, which are its Luau code and
        // the pictures under its `img` (never its `tools` folder, never a file that begins with a dot). No folder and no pattern is copied.
        r#"cp "$src/plugin.toml" "$shipped/$name/plugin.toml""#,
        r#"cp "$src/$file" "$shipped/$name/$file""#,
    ]
    .iter()
    .map(|line| line.to_string())
    .collect();
    assert_eq!(copies(&bundle, "cp "), expected, "bundle.sh copies something else into the app");
    let finds = copies(&bundle, r#"(cd "$src" && find "#);
    let named = r#"(cd "$src" && find . -path ./tools -prune -o -type f \( -name '*.luau' -o \( -path './img/*' ! -name '.*' \) \) -print) | while IFS= read -r file; do"#;
    assert_eq!(finds, BTreeSet::from([named.to_string()]), "bundle.sh takes more or less than the Luau files and the pictures of a plugin that comes with the app");
    let programs: BTreeSet<String> =
        [r#"program="$target/release/cursio""#, r#"program="$target/$cargo_target/release/cursio""#].iter().map(|line| line.to_string()).collect();
    assert_eq!(copies(&bundle, "program="), programs, "bundle.sh takes the program of the app from a place that is not one of the two named ones");
    // The copy of the compiled icon moved out of bundle.sh into icon/put_icon.sh (fix322), and it has two ways now: the file that was just compiled
    // (the line that was in bundle.sh), and the finished file kept in the tree, for a Mac that has no actool. Both are named, and nothing else.
    let put_icon = read("icon/put_icon.sh");
    let put: BTreeSet<String> = [
        r#"cp "$icon_compiled/Assets.car" "$icon_app/Contents/Resources/Assets.car""#,
        r#"cp "$icon_car" "$icon_app/Contents/Resources/Assets.car""#,
    ]
    .iter()
    .map(|line| line.to_string())
    .collect();
    assert_eq!(copies(&put_icon, "cp "), put, "icon/put_icon.sh copies something else into the app");
    for word in ["ditto", "rsync", "tar ", "zip ", "cp -", "mv ", "ln "] {
        assert!(copies(&bundle, word).is_empty(), "bundle.sh uses `{word}`: a copy that is not a named file");
        assert!(copies(&put_icon, word).is_empty(), "icon/put_icon.sh uses `{word}`: a copy that is not a named file");
    }
    let dmg = read("release/make_dmg.sh");
    // The look of the image's window (release/dmg) is two named pictures in a hidden folder of the image, one line for both: the 1x and the 2x
    // one, which `tiffutil` may join into a third file there. A folder or a pattern is still not a copy that this allows. Mended to the new fact: the image
    // holds the app and the link to Applications, so the line that copied a note beside the app (`DMG_EXTRA`) is gone and nothing but the look is staged.
    let staged: BTreeSet<String> = [
        r#"cp "$here/dmg/background.png" "$here/dmg/background@2x.png" "$stage/.background/""#,
        r#"cp "$icon" "$stage/.VolumeIcon.icns""#,
    ]
    .iter()
    .map(|line| line.to_string())
    .collect();
    assert_eq!(copies(&dmg, "cp "), staged, "make_dmg.sh puts something else beside the app");
    let dittoed = copies(&dmg, "ditto");
    assert_eq!(dittoed.len(), 2, "make_dmg.sh copies the app and the stage, nothing more: {dittoed:?}");
    // The one link of the image is the one the app is dragged onto; a second `ln` would put something else beside it.
    let linked = copies(&dmg, "ln ");
    let to_applications: BTreeSet<String> = [r#"ln -s /Applications "$stage/Applications""#].iter().map(|line| line.to_string()).collect();
    assert_eq!(linked, to_applications, "make_dmg.sh makes a link other than the one to Applications: {linked:?}");
    let release = read(RELEASE);
    let release_copies = copies(&release, "cp ");
    // Mended to the new fact: no page of instructions goes with a release, so the licences are the one file that release.yml copies in.
    assert_eq!(release_copies.len(), 1, "release.yml puts the licences in, nothing more: {release_copies:?}");
    assert!(release_copies.iter().all(|line| line.contains("THIRD-PARTY-LICENSES.txt")), "{release_copies:?}");
}

/// The keys between the first `<dict>` and its `</dict>`, the comment of the file left out.
fn plist_keys(text: &str) -> Vec<String> {
    let mut without = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        without.push_str(&rest[..start]);
        rest = &rest[start..];
        match rest.find("-->") {
            Some(end) => rest = &rest[end + 3..],
            None => rest = "",
        }
    }
    without.push_str(rest);
    without
        .split("<key>")
        .skip(1)
        .filter_map(|part| part.split_once("</key>").map(|(key, _)| key.trim().to_string()))
        .collect()
}

/// Each entitlement is a power that a signed app has even when a person never agrees to it; Cursio's is the microphone (dictation). None of the
/// ones that let code be loaded or made at run time, or that drive other programs, is here, and the code names no service that needs one.
///
/// The plist has FOUR usage strings and no more: the microphone and speech recognition (dictation) and, since build104 t6, the local network, which
/// macOS 15 asks about for a program that a person runs in a Cursio terminal (ssh to a computer on the home network, a server on another machine) as
/// a child of Cursio, and, since fix157 t3, for Cursio itself when it wakes a computer (`wake.rs`) or connects to one of the person's (`remote.rs`):
/// with no string the system shows no question and refuses it. It is a usage string, not an entitlement, so the entitlements are
/// still the microphone alone. The fourth, since b2336 (his A994, the Focus mute): `NSFocusStatusUsageDescription`, the sentence of the ONE question that the Mac asks
/// before Cursio may see whether a Focus is on (`macos::focus_is_on`), so that the tone of the Sound cells stays quiet in a Focus as the system's banners do. It is a usage
/// string too, and the entitlements are still the microphone alone. The nine other `*UsageDescription` keys of the list below stay forbidden.
#[test]
fn the_entitlements_ask_for_the_microphone_alone_and_the_plist_for_nothing_the_code_does_not_use() {
    assert_eq!(plist_keys(&read("release/Cursio.entitlements")), ["com.apple.security.device.audio-input"], "the entitlements are not the microphone alone");
    let bundle = read("bundle.sh");
    let heredoc = bundle.split("<<PLIST").nth(1).and_then(|rest| rest.split("\nPLIST\n").next()).expect("the Info.plist of bundle.sh");
    let keys = plist_keys(heredoc);
    for need in ["NSMicrophoneUsageDescription", "NSSpeechRecognitionUsageDescription", "NSLocalNetworkUsageDescription", "NSFocusStatusUsageDescription", "LSMinimumSystemVersion", "CFBundleIdentifier"] {
        assert!(keys.iter().any(|key| key == need), "Info.plist lacks {need}: {keys:?}");
    }
    for never in [
        "NSAppTransportSecurity", "NSAllowsArbitraryLoads", "NSAppleEventsUsageDescription", "NSCameraUsageDescription", "NSContactsUsageDescription",
        "NSCalendarsUsageDescription", "NSPhotoLibraryUsageDescription", "NSLocationUsageDescription", "NSBluetoothAlwaysUsageDescription",
        "NSRemindersUsageDescription", "NSSystemAdministrationUsageDescription", "com.apple.security.get-task-allow",
    ] {
        assert!(!keys.iter().any(|key| key == never), "Info.plist has {never}");
    }
    // The NEW fact (build104 t6): the local network's string is allowed, and it is the only one beyond the two of dictation. This line is mended to it and
    // not loosened: any other `*UsageDescription` key is still a fault, and the words of this one are the agreed ones. The words after the first
    // sentence are mended by fix157 t3 to the true fact: build104's second sentence said that Cursio does not use the local network itself, and it does
    // (wake-on-LAN, ssh to a Computer), so the words now say what a program in a terminal and Cursio itself ask it for. The first sentence is as agreed.
    let mut usage: Vec<&str> = keys.iter().filter(|key| key.ends_with("UsageDescription")).map(String::as_str).collect();
    usage.sort_unstable();
    // The NEW fact of b2336 (his A994, the Focus mute): the Focus string is allowed, the fourth and the last; this line is mended to it and not loosened, and its words are
    // the agreed ones.
    assert_eq!(
        usage,
        ["NSFocusStatusUsageDescription", "NSLocalNetworkUsageDescription", "NSMicrophoneUsageDescription", "NSSpeechRecognitionUsageDescription"],
        "the plist has a usage string that was not agreed"
    );
    assert!(
        heredoc.contains("<key>NSFocusStatusUsageDescription</key><string>Cursio holds its own sounds back while a Focus is on. It asks the Mac only whether one is on, and nothing else about it.</string>"),
        "the words of the Focus string are not the agreed ones"
    );
    assert!(
        heredoc.contains(
            "<key>NSLocalNetworkUsageDescription</key><string>A program running in a Cursio terminal wants to use the local network. That may be ssh to a computer at home or a dev server. Cursio itself uses it to wake a computer and to connect to one of yours.</string>"
        ),
        "the words of the local network string are not the agreed ones (the first sentence as agreed, the rest as fix157 t3 mended it)"
    );
    // The services whose use would need another entitlement or another usage string. The microphone (AVCaptureDevice for audio) and speech
    // recognition are the two the plist has; accessibility is a question that the system asks without either.
    let words = [
        "NSAppleScript", "OSAScript", "osascript", "NSAppleEventDescriptor", "CLLocationManager", "CNContactStore", "EKEventStore",
        "PHPhotoLibrary", "CBCentralManager", "dlopen", "libloading", "MAP_JIT", "PROT_EXEC", "mprotect", "SCStream", "ScreenCaptureKit",
        "CGWindowListCreateImage", "CGDisplayCreateImage", "AVMediaTypeVideo",
    ];
    let mut found = Vec::new();
    for (rel, text) in sources() {
        // Skyfall and DeskDive use SCScreenshotManager for self-excluded window/display snapshots.
        // Allow only the system framework probe, its doctor label and the still-image configuration.
        // Screen Recording consent still applies. Streaming and other dynamic loads stay guarded.
        let text = match rel.as_str() {
            "screen/doctor.rs" => text.replace(
                r#"libc::dlopen(c"/System/Library/Frameworks/ScreenCaptureKit.framework/ScreenCaptureKit".as_ptr(), libc::RTLD_LAZY)"#, "")
                .replace("ScreenCaptureKit (SCScreenshotManager) with overlay exclusion", ""),
            "screen/attended_mac/capture.rs" => text.replace("SCStreamConfiguration", ""),
            "screen/ocr/macos.rs" => text.replace(
                r#"libc::dlopen(c"/System/Library/Frameworks/Vision.framework/Vision".as_ptr(), libc::RTLD_LAZY)"#, ""),
            _ => text,
        };
        for word in words {
            if text.contains(word) {
                found.push(format!("{rel}: {word}"));
            }
        }
    }
    assert!(found.is_empty(), "the code names a service that the entitlements and the plist do not cover (read the file `release/Cursio.entitlements` first): {found:?}");
}

/// `cargo deny` runs on CI only (the Dependencies job); these are the facts of its files that no run of it can lose quietly: nothing is
/// built from a git address or another registry, every crate has its checksum, nothing is a wildcard, a yanked crate fails, and every advisory
/// that is let through says why.
#[test]
fn the_dependencies_come_from_crates_io_alone_with_checksums_and_no_wildcard() {
    let lock = read("Cargo.lock");
    let packages = lock.matches("[[package]]").count();
    let checksums = lock.lines().filter(|line| line.starts_with("checksum = ")).count();
    assert!(packages > 700, "Cargo.lock was not read: {packages} packages");
    let local_packages = lock.split("[[package]]").skip(1)
        .filter(|entry| !entry.lines().any(|line| line.starts_with("source = ")))
        .count();
    assert_eq!(checksums, packages - local_packages, "every non-local crate has a checksum in the lock");
    let sources: BTreeSet<&str> = lock.lines().filter_map(|line| line.strip_prefix("source = ")).collect();
    assert_eq!(sources, BTreeSet::from([r#""registry+https://github.com/rust-lang/crates.io-index""#]), "the lock names a source other than crates.io");

    let manifest = read("Cargo.toml");
    for (number, line) in manifest.lines().enumerate() {
        let line = line.trim();
        assert!(!line.contains("= \"*\"") && !line.contains("version = \"*\""), "Cargo.toml:{} has a wildcard version: {line}", number + 1);
        assert!(!line.starts_with("git =") && !line.contains(", git =") && !line.contains("{ git ="), "Cargo.toml:{} names a git dependency", number + 1);
    }

    let deny = read("deny.toml");
    for need in [
        "wildcards = \"deny\"", "yanked = \"deny\"", "unknown-registry = \"deny\"", "unknown-git = \"deny\"", "allow-git = []",
        "allow-registry = [\"https://github.com/rust-lang/crates.io-index\"]",
    ] {
        assert!(deny.contains(need), "deny.toml no longer says `{need}`");
    }
    let ignored = deny.matches("{ id = \"RUSTSEC-").count();
    let reasons = deny.matches(", reason = \"").count();
    assert!(ignored > 0 && ignored == reasons, "{ignored} advisories are let through and {reasons} say why");
    for target in ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"] {
        assert!(deny.contains(target), "deny.toml does not look at what is shipped for {target}");
    }
}
