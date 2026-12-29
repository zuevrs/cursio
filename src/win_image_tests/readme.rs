//! What `release/windows/README.md` says of the Windows image (t4) and what the pages of the repository say of Windows (t6): each fact that a person
//! or a release maintainer acts on is held, so that a rewrite of the page cannot drop it without a test saying which. Since A881 the steps and the list
//! for a PC are `docs/WINDOWS.md`, under `## What does not work yet` (the README's old `## On Windows`, moved word for word), and the README keeps ONE
//! sentence about Windows and a link to it: the tests below were mended to that new place and say so on their lines.

use super::{read, unix};

const FOLDER_README: &str = "release/windows/README.md";

#[test]
fn the_readme_of_the_folder_says_how_the_zip_is_made_on_the_test_pc_and_where_it_ends() {
    let text = unix(&read(FOLDER_README));
    // The page names no tool of the maintainer's own (it used to name the one that made the zip and the folder it pulled the zip into); the steps and the
    // places on the PC are what is held.
    for needle in [
        "### Making the zip on the Windows test PC",
        "a worktree of REV under `C:\\cp\\w\\`",
        "`C:\\cp\\out\\VERSION\\`",
        "to a folder outside the repository",
        "DRAFT release by hand",
        "`release.yml` is the Mac release and has no Windows step",
        "`CI_WINDOWS_RUNS_ON`",
        "It has not been built",
    ] {
        assert!(text.contains(needle), "{FOLDER_README} does not say `{needle}`");
    }
    // Every file that the section names is in the folder, and the table of the folder lists it.
    for file in ["package.ps1", "cursio.cmd", "cursio_launch.rs", "Read me first.txt", "cursio.iss"] {
        assert!(text.contains(&format!("| `{file}` |")), "{FOLDER_README} has no row for {file}");
        assert!(crate::testkit::tree::root().join("release/windows").join(file).is_file(), "{file} is not in release/windows");
    }
}

#[test]
fn the_readme_of_the_folder_says_what_a_clean_pc_needs_in_the_words_the_program_says_and_with_the_measures_that_were_made() {
    let text = unix(&read(FOLDER_README));
    for needle in [
        "Windows 10 version 1809 (build 17763) or later",
        "### Git for Windows (a hard need)",
        "`%LOCALAPPDATA%\\Programs\\Git\\cmd`",
        "[target.x86_64-pc-windows-msvc]",
        "`dumpbin /dependents`",
        "`VCRUNTIME140.dll`",
        // Mended to the new fact (WebView2 is bound in for a later page): the section was `### WebView2: not needed, not read` and said that no pane of Cursio uses it. It said then that a
        // build with the feature `native-browser` carries the binding, names its three crates and the one thing that takes them in, and that nothing calls it and nothing reads the registry
        // yet. Mended again (b2916), now that the page is written: it says what a person gets, which is WebView2 where the PC has the runtime, the pictures where it has not and nothing
        // installed; that the program of the zip is built with the feature and how that is left out; and that the key of the runtime is read, and only read.
        "### WebView2: used when the PC has it, the pictures when not, nothing installed",
        "are drawn on Windows by WebView2, the web view that Windows has of its own",
        "there the Browser shows the pictures that the agent's browser draws, as it always did, and Cursio installs nothing for WebView2",
        "It starts no installer and carries none",
        "so no `WebView2Loader.dll` stands beside it",
        "`package.ps1` builds with `cargo build --locked --release --features native-browser`",
        "`CURSIO_NATIVE_BROWSER=0` in the environment leaves the feature out",
        "`webview2-com` (the binding)",
        "`webview2-com-sys` (the declarations of its calls",
        "`webview2-com-macros` (the macros that make its callbacks)",
        "only the files of the Windows page of the Browser (`src/browser/native/windows*`) may name WebView2 or its key",
        "reading, and only reading, the key by which Microsoft documents that a runtime is there",
        "HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        "the value `pv`",
        "`HKEY_CURRENT_USER\\Software\\Microsoft\\EdgeUpdate\\Clients\\{...}`",
        // The table of what the programs import measures the program that the script builds (with the feature, which brings in the layers of the window), and says that the loader of WebView2 is no library of its own.
        "| `cursio.exe`, made by `package.ps1` (with the feature `native-browser`, as the part on WebView2 below says) |",
        "none of the C runtime and no `WebView2Loader.dll`",
        // The sentence of the part that says what the script builds with is the one of the script (`package.rs` holds that).
        "It builds with `cargo build --locked --release --features native-browser`",
    ] {
        assert!(text.contains(needle), "{FOLDER_README} does not say `{needle}`");
    }
    assert!(!text.contains("No pane of Cursio uses WebView2 now"), "{FOLDER_README} still promises that no pane uses WebView2, and the binding is in the build of the native page");
    for old in ["Nothing calls the binding yet", "a binding for a later page", "so that a later step can draw", "leaves that feature off", "nothing reads the registry for WebView2"] {
        assert!(!text.contains(old), "{FOLDER_README} still says `{old}`: the page is written, and the program of the zip has it");
    }
    // The sentence it quotes is the one the program says at start and in `cursio doctor`, and the address is the one of the worktree's sentence.
    assert!(text.contains(&crate::win_git::missing_words()), "the README quotes the words of a missing git:\n{}", crate::win_git::missing_words());
    assert!(text.contains(crate::win_git::GET_IT));
    // The floor that it names is the installer's.
    assert!(unix(&read("release/windows/cursio.iss")).contains("MinVersion=10.0.17763"));
}

/// What the words of the zip and the table of the builds say of the Browser's pages (b2916): the read-me is the person's (it has no word of a Mac, which `told.rs` holds), and the table says which
/// scripts build with the feature that shows them.
#[test]
fn the_read_me_of_the_zip_and_the_table_of_builds_say_that_webview2_is_used_where_it_is_and_never_installed() {
    let read_me = unix(&read("release/windows/Read me first.txt")).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        read_me.contains("no WebView2 to install: the pages that you open yourself in the Browser use the WebView2 that Windows has, when the PC has it, and Cursio installs nothing for it; when the PC has none, the Browser shows pictures of the page"),
        "the read-me of the zip does not say what is done with WebView2: {read_me}"
    );
    assert!(!read_me.contains("no WebView2)"), "the read-me still says `no WebView2`, as if the program did not use it");
    let reference = unix(&read("docs/REFERENCE.md"));
    assert!(
        reference.contains("`./bundle.sh` (macOS) and `release/windows/package.ps1` (Windows) build with it, and `CURSIO_NATIVE_BROWSER=0` leaves it out of both"),
        "the table of builds does not say that the script of Windows builds with the feature"
    );
}

const ROOT_README: &str = "README.md";
/// The page that holds the steps and the list for a PC, and the heading it holds them under (the README's old `## On Windows`, A881).
const WINDOWS_PAGE: &str = "docs/WINDOWS.md";
const WINDOWS_HEADING: &str = "\n## What does not work yet\n";

/// The text of the part of a page that follows `heading`, up to the next heading of the same level.
fn part<'a>(text: &'a str, heading: &str) -> &'a str {
    let from = text.find(heading).unwrap_or_else(|| panic!("the page has no {heading:?}"));
    let rest = &text[from + heading.len()..];
    &rest[..rest.find("\n## ").unwrap_or(rest.len())]
}

#[test]
fn the_readme_has_a_windows_part_with_the_smartscreen_steps_the_logs_and_what_is_not_done_as_a_list() {
    // Mended to the new place (A881): the part is `docs/WINDOWS.md`'s `## What does not work yet`, and the README keeps one sentence and the link.
    let text = unix(&read(WINDOWS_PAGE));
    let windows = part(&text, WINDOWS_HEADING);
    for needle in [
        "\"Windows protected your PC\" (SmartScreen)",
        "click **More info**, then **Run anyway**",
        "`cursio-<version>-windows-x64.zip`",
        "`.sha256` file",
        "[Git for Windows](https://git-scm.com/download/win)",
        "`%LOCALAPPDATA%\\cursio\\logs`",
        "`window.log`",
        "`server.log`",
        "`crash-<date>-<time>-<number>.txt`",
        "never a path of yours",
        // Mended to the new fact (WebView2 is bound in for a later page): the step said `no WebView2` and nothing more; it said then that the build of the native page carries a binding that nothing calls.
        // Mended again (b2916), now that the page is written: the pages that a person opens use the WebView2 that Windows has when the PC has it, they are the pictures when it has not, and nothing is installed.
        "and no WebView2 to install: the pages that you open yourself in the Browser use the WebView2 that Windows has when the PC has it, they are the pictures of the agent's browser when it has not, and Cursio installs nothing for it",
        // Mended to the new fact: the link is written from `docs/`, so it climbs one folder (it was `(release/windows/README.md)` in the README).
        "[release/windows/README.md](../release/windows/README.md)",
    ] {
        assert!(windows.contains(needle), "the Windows part of `{WINDOWS_PAGE}` does not say `{needle}`");
    }
    assert!(windows.contains(crate::win_git::GET_IT), "the README gives the place to get Git for Windows that the program says");
    // The names it gives are the names that the code writes (the crash file's is held in crash_file).
    assert_eq!(crate::window_log::FILE, "window.log");
    assert!(crate::config::log_path().ends_with("server.log"));
    // What is not done is a list, a line for each thing, and the verbs that `cursio doctor` lists as not there yet are in it (a test of the doctor
    // holds that list to `NOT_YET`).
    let gaps = windows.split("What does not work on Windows yet:\n").nth(1).expect("the Windows part lists what does not work yet");
    let items = gaps.lines().filter(|line| line.starts_with("- ")).count();
    assert!(items >= 10, "{items} lines of what does not work yet: the list of the reports of build174 to build182 is longer");
    // `cursio browser` is not among them any more: it runs on Windows. The list says what was seen of it and what was not (the pane in a real window), and
    // no longer says that it is not there (mended to the new fact: the line that said so was `... and the Browser pane (`cursio browser`) are not there`).
    for verb in ["cursio screen", "cursio rail", "cursio --voice"] {
        assert!(gaps.contains(&format!("`{verb}`")), "the list does not name `{verb}`, which `cursio doctor` lists as not on Windows yet");
    }
    // The shared Codex server is not among them any more (mended to the new fact: the line said that `app-server` was not there): `cursio app-server` goes to the socket in the home of Codex,
    // and the list says what was tried (stand-ins for `codex`) and what was not (a real Codex on Windows).
    assert!(!gaps.contains("the shared Codex server (`app-server`) are not there"), "the README still says that the shared Codex server is not on Windows");
    // Mended to the new fact: the line named the relay `cursio app-server`, a verb that `cursio --help` does not list (`docs_tests` holds every verb that a document shows to that list), so it says the relay by what starts it.
    assert!(gaps.contains("the relay that the adapter of Codex starts") && gaps.contains("not been tried against a real Codex on Windows"), "the list does not say what was tried of the shared Codex server");
    assert!(!gaps.contains("the Browser pane (`cursio browser`) are not there"), "the README still says that the browser is not on Windows");
    assert!(gaps.contains("The browser of the agents (`cursio browser`") && gaps.contains("has not been seen by a person"), "the list says what was seen of the browser, and what was not");
    // The pages that a person opens are a line of the list too (b2916): written and tested without a screen, what a person has seen of them not yet written, and the one constant that says whether the
    // program shows them. The line says nothing that the constant's value changes, so the switch is one line of the code and the words stand when it is made.
    assert!(
        gaps.contains("The pages that you open yourself in the Browser (drawn by WebView2, where the PC has its runtime) are written and tested without a screen, and what a person has seen of them in a real window is not written here yet.")
            && gaps.contains("The program shows them only where one constant says so (`SHOWN` in `src/browser/native/windows/mod.rs`) and shows the pictures otherwise."),
        "the list does not say that the pages of the person's own are written, and what decides whether they are shown"
    );
    assert!(read("src/browser/native/windows/mod.rs").contains("const SHOWN: bool = "), "the switch that the list names is not in the file that it names");
    // The README keeps ONE sentence about Windows and a link to the person's page, and the sentence of the floor of the Mac release is where it was.
    // Mended to the new fact: the README had a line about the other systems that named the part as "(On Windows, above)"; the part is not in the README
    // any more, and the README's own line says "On a PC?" and links the install guide of the website, since `docs/WINDOWS.md` is for whoever writes code for Windows and a person
    // on a PC was sent to it for the steps.
    let readme = unix(&read(ROOT_README));
    assert!(readme.contains("](https://cursio.dev/install/#windows)"), "the README does not link the Windows steps of the install guide");
    assert!(!readme.contains("](docs/WINDOWS.md"), "the README sends a person to the page for whoever writes the code");
    assert!(readme.contains("macOS 15 or newer"));
}

/// Two lines of the list that the code has outgrown (`os_conpty::resize_loss_tests` and `os_fs::link_tests` run on a PC): a pane that is resized while a program prints has every line, so the list
/// does not say that one can be lost, and Cursio's own links to folders are a junction or a copy where Windows refuses a symbolic link, so the line about links says that and what still asks for the
/// right. The README of the folder sends a person to the page that has the list.
#[test]
fn the_list_does_not_say_that_a_resized_pane_loses_a_line_and_says_what_a_link_needs_now() {
    let text = unix(&read(WINDOWS_PAGE));
    let windows = part(&text, WINDOWS_HEADING);
    let gaps = windows.split("What does not work on Windows yet:\n").nth(1).expect("the Windows part lists what does not work yet");
    assert!(!gaps.contains("resized while it prints"), "the list says that a resized pane can lose a line, and a pane that is resized while a program prints has every one");
    let marks = gaps.lines().find(|line| line.contains("mark their prompts")).expect("a line of the list says which shells mark their prompts");
    assert!(marks.contains("cmd cannot say where a command starts or ends") && marks.contains("Git Bash and of WSL are written and tested without those shells"), "{marks}");
    let links = gaps.lines().find(|line| line.contains("symbolic link")).expect("a line of the list says what a symbolic link needs on Windows");
    assert!(links.contains("Developer Mode") && links.contains("junction") && links.contains("copies the folder"), "the line about links does not say what is done where Windows refuses one: {links}");
    assert!(!links.contains("were not run there"), "the line about links says that tests were not run, and the ones that matter run on a PC without the right: {links}");
    let folder = unix(&read(FOLDER_README));
    assert!(folder.contains("](../../docs/WINDOWS.md#what-does-not-work-yet)") && !folder.contains("../../README.md#on-windows"), "the README of the folder sends a person to a part of the README that is not there: the list is `docs/WINDOWS.md`'s");
}

#[test]
fn the_readme_names_the_crash_file_as_the_code_names_it_and_says_what_is_in_it() {
    // Mended to the new place (A881): the part is `docs/WINDOWS.md`'s `## What does not work yet`.
    let text = unix(&read(WINDOWS_PAGE));
    let windows = part(&text, WINDOWS_HEADING);
    // `crash-<date>-<time>-<number>.txt` is `crash-2026-11-05-011012-4242.txt`: the date, the time of day and the number of the process.
    let name = crate::crash_file::file_name(1_793_841_012, 4242);
    assert_eq!(name, "crash-2026-11-05-011012-4242.txt");
    assert!(windows.contains("`crash-<date>-<time>-<number>.txt`") && name.starts_with("crash-") && name.ends_with(".txt"));
    // What the README says is in it (the version and the first words of the panic) is what `text` writes, and it says no more.
    let file = crate::crash_file::text("1.2.3", "abc", 1_793_841_012, "panic in the main thread at a/b.rs:1:2: words");
    assert!(file.contains("version: 1.2.3") && file.contains("panic in the main thread at a/b.rs:1:2: words"), "{file}");
    assert!(windows.contains("with the version and the first words of the panic and never a path of yours"));
}

#[test]
fn the_readme_says_that_windows_11_is_the_only_windows_with_a_run_written_down_and_does_not_promise_windows_10() {
    // Mended to the new place (A881): the first paragraph is that of `docs/WINDOWS.md`'s `## What does not work yet`, and the README's one sentence
    // about Windows is held below as the pointer.
    let page = unix(&read(WINDOWS_PAGE));
    let windows = part(&page, WINDOWS_HEADING);
    let first = windows.trim_start().split("\n\n").next().expect("the Windows part has a first paragraph");
    // What was run is Windows 11 (the build was tried on a Windows 11 PC). The floor of the code is named, and it is told not to be a promise: the README said "a first build for
    // 64-bit Windows 10 (version 1809 or newer) and Windows 11" while nothing had run on Windows 10 (the 1809 is what the pseudo-console of a pane needs).
    // Mended to the new fact (b4370): the page said "It has been run on Windows 11 and on no other Windows" and "Nobody has run it on Windows 10", which no file of the repository can say;
    // it says now what the page of the Windows image writes down, and that none is written down on another Windows.
    assert!(first.contains("There is a first build for 64-bit Windows 11."), "{first}");
    assert!(first.contains("writes down were on Windows 11, and none is written down on another Windows."), "{first}");
    assert!(first.contains("Windows 10 version 1809 or newer") && first.contains("No run on Windows 10 is written down"), "{first}");
    assert!(first.contains("not a promise that it works there"), "{first}");
    assert!(!first.contains("first build for 64-bit Windows 10") && !first.contains("Windows 10 (version 1809 or newer) and Windows 11"), "{first}");
    // The README's one sentence about Windows says the same in short, in the Install part. Mended to the new fact: the README has no Download part, and
    // the pointer links the Windows steps of the install guide (`https://cursio.dev/install/#windows`), the person's page, and not `docs/WINDOWS.md`, which is for the code.
    let readme = unix(&read(ROOT_README));
    let install = part(&readme, "\n## Install\n");
    let pointer = install.lines().find(|line| line.starts_with("On a PC?")).expect("the Install part points a person on a PC to the Windows part");
    // Mended to the new fact (b4370): the pointer said "it has been run on no other Windows" and says now that the runs that are written down were on Windows 11.
    assert!(pointer.contains("64-bit Windows 11") && pointer.contains("the runs that are written down were on Windows 11") && !pointer.contains("Windows 10"), "{pointer}");
    assert!(pointer.contains("](https://cursio.dev/install/#windows)") && !pointer.contains("docs/WINDOWS.md"), "{pointer}");
    // The floor that the README names is the one that the installer and the doctor name (the README of the folder holds the same line).
    assert!(unix(&read("release/windows/cursio.iss")).contains("MinVersion=10.0.17763") && unix(&read("core/src/doctor/windows.rs")).contains("Windows 10 version 1809"));
}

#[test]
fn the_download_part_asks_a_person_on_an_intel_mac_or_windows_on_arm_to_open_an_issue_and_says_they_would_be_the_first() {
    // Mended to the new fact (A881): the part that holds the requirements is `## Install` (it was `## Download`), and the repository is `zuevrs/cursio`
    // (the line used to point at the Issues page of the old owner's name).
    let text = unix(&read(ROOT_README));
    let download = part(&text, "\n## Install\n");
    let line = download.lines().find(|line| line.starts_with("Intel Mac or Windows on ARM? Open an issue")).expect("the Install part has the line for the two kinds of machine that nobody has tried");
    assert!(line.contains("https://github.com/zuevrs/cursio/issues") && line.contains("has not been tried on either") && line.contains("you would be the first"), "{line}");
    // It stands with the requirements, after the sentence that says who the release is for and before the words about the alpha, and not at the end of the page.
    let at = |needle: &str| download.find(needle).unwrap_or_else(|| panic!("the Install part has no {needle:?}"));
    assert!(at("You need a Mac with Apple silicon") < at("Intel Mac or Windows on ARM?") && at("Intel Mac or Windows on ARM?") < at("This is an alpha"));
}

/// The rule that lets ssh in on the small PC is made for the networks that a PC is on at home or at work (Private) and the ones that a domain names (Domain), and for no Public one: a PC that is
/// taken to a cafe does not answer ssh there. Windows itself makes a rule of this name when the OpenSSH capability is added, for the networks that it chooses, so the usual way through the step
/// is a rule that is already there: that one is NOT changed (it may be a choice of the person), and the script says which networks it is open on and what to type when the PC is on a network
/// that is not one of them. The script writes a firewall rule, so it is never run here, only read (and parsed, by whoever edits it: `[System.Management.Automation.Language.Parser]::ParseFile`).
#[test]
fn the_rule_for_ssh_is_made_for_private_and_domain_networks_and_a_rule_that_is_there_is_told_and_not_changed() {
    const SCRIPT: &str = "release/windows/setup_pc.ps1";
    const RULE: &str = "OpenSSH-Server-In-TCP";
    // What a person types to see the kind of each network, and to make one network a Private one (`-InterfaceAlias`: the one network, and not every network of the PC).
    const SEE: &str = "Get-NetConnectionProfile";
    const MAKE_PRIVATE: &str = "Set-NetConnectionProfile -InterfaceAlias";
    let script = unix(&read(SCRIPT));
    let made: Vec<&str> = script.lines().filter(|line| line.contains("New-NetFirewallRule")).collect();
    assert_eq!(made.len(), 1, "one place makes the rule: {made:?}");
    for word in [&format!("-Name '{RULE}'") as &str, "-Direction Inbound", "-Protocol TCP", "-Action Allow", "-LocalPort 22", "-Profile Private,Domain"] {
        assert!(made[0].contains(word), "the rule is made without `{word}`: {}", made[0]);
    }
    assert!(!made[0].contains("Public") && !made[0].contains("Any"), "the rule is not made for a Public network, or for every one: {}", made[0]);
    // The step looks at the rule once, keeps what it found, and tells the networks of a rule that is there from the rule itself; a rule that is not there is the one that is made.
    let step = script.split("Step 'OpenSSH Server:").nth(1).and_then(|rest| rest.split("\nStep ").next()).expect("the script has the step of the OpenSSH Server");
    assert!(step.contains(&format!("$rule = Get-NetFirewallRule -Name '{RULE}' -ErrorAction SilentlyContinue")), "the step does not look for the rule by its name once:\n{step}");
    let (there, none) = step.split("if ($rule) {").nth(1).and_then(|rest| rest.split_once("} else {")).expect("the step has `if ($rule) { ... } else { ... }`");
    assert!(there.contains("$($rule.Profile)") && there.contains("is already there") && !there.contains("New-NetFirewallRule"), "a rule that is there is told by its own networks, and not made again:\n{there}");
    assert!(none.contains("New-NetFirewallRule") && none.contains("Private and Domain"), "a rule that is not there is made, and the words say for which networks:\n{none}");
    for (branch, which) in [(there, "a rule that is there"), (none, "a rule that was made")] {
        for word in [SEE, MAKE_PRIVATE, "-NetworkCategory Private"] {
            assert!(branch.contains(word), "the words of {which} do not say `{word}`:\n{branch}");
        }
    }
    // Nothing in the script changes a rule that is there, or a network: a line that names one of these is a line of words, which a person types.
    for line in script.lines().map(str::trim_start).filter(|line| !line.starts_with('#')) {
        for change in ["Set-NetFirewallRule", "Remove-NetFirewallRule", "Enable-NetFirewallRule", "Disable-NetFirewallRule", "Rename-NetFirewallRule", "Set-NetFirewallProfile", "Set-NetConnectionProfile"] {
            assert!(!line.contains(change) || line.starts_with("Say "), "the script changes what is there with `{change}`: {line}");
        }
    }
    assert!(script.contains("and the firewall opened for port 22 on Private and Domain networks"), "the head of the script says it too");
    // The pages that speak of the firewall say the same: the two kinds of network, and the two things to type.
    for (page, part) in [("docs/WINDOWS_PC.md", "the page of the people who set up the PC"), (FOLDER_README, "the README of the folder, in the loop with the PC")] {
        let text = unix(&read(page));
        for word in ["Private and Domain", SEE, MAKE_PRIVATE, "-NetworkCategory Private"] {
            assert!(text.contains(word), "{part} ({page}) does not say `{word}`");
        }
    }
    let table = unix(&read("docs/WINDOWS_PC.md"));
    let row = table.lines().find(|line| line.starts_with("| OpenSSH Server |")).expect("the table of the steps has the row of the OpenSSH Server");
    assert!(row.contains("Private and Domain"), "the row of the step says for which networks port 22 is open: {row}");
}