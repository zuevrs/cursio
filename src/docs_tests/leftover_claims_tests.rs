//! b2731: the claims that a page, a picture's words or the head of a file made and the code did not hold, found when the pages were read against the code (the leftovers of that
//! audit). Each test holds the page to what the program does, or to what the file next to it says: a page that says it of every computer when only one does, a list that leaves
//! out a name the code has, a picture's words for what it does not show, a number for a program that is not in this repository. A test names the page and what to mend when it fails.

use super::root;
use std::ffi::OsString;
use std::path::PathBuf;

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

/// A text with its line ends taken for spaces: where a line breaks is not what is held.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `docs/agents.md` names the variable of each card that has one, says that not every agent has one, and says what dsh does with its own: `DSH_HOME` is followed for the sessions and the
/// plugin of dsh and not for its card, which looks in `~/.dsh` only (`VendorSpec::current_home`).
#[test]
fn the_page_of_the_agents_names_each_variable_that_moves_the_settings_of_a_card_and_says_what_dsh_does_with_its_own() {
    let page = read("docs/agents.md");
    let line = flat(page.lines().find(|line| line.contains("variable that moves")).expect("the line of docs/agents.md that names the variables that move the settings of an agent"));
    let mut named = 0;
    for vendor in crate::testkit::vendors::all() {
        let spec = vendor.spec();
        for variable in spec.config_env_vars {
            named += 1;
            assert!(line.contains(&format!("`{variable}`")), "docs/agents.md does not name `{variable}`, which the card of {} follows", spec.display_name);
        }
    }
    assert!(named >= 9, "the cards name {named} variables, and the page was read against nine: the walk of the cards is not looking where they are");
    let without: Vec<&str> = crate::testkit::vendors::all().iter().map(|vendor| vendor.spec()).filter(|spec| spec.config_env_vars.is_empty()).map(|spec| spec.display_name).collect();
    assert!(without.contains(&"dsh"), "dsh follows a variable now: say it on the page, and mend this test");
    assert!(!line.contains("Each agent has"), "{without:?} follow no variable, and the page says that each agent has one");
    for said in ["`DSH_HOME`", "sessions", "plugin", "`~/.dsh`"] {
        assert!(line.contains(said), "docs/agents.md does not say {said} of dsh's `DSH_HOME`, which its sessions and its plugin follow and its card does not: {line}");
    }
}

/// Rule 9 of `docs/WINDOWS.md`: a pane starts the shell that `SHELL` names where something set it (Git Bash and MSYS do), and else the first of `pwsh`, `powershell` and `cmd`.
#[test]
fn rule_nine_of_the_page_for_windows_says_that_the_shell_of_a_pane_is_the_one_shell_names_where_something_set_it() {
    let git_bash = OsString::from(r"C:\Program Files\Git\usr\bin\bash.exe");
    assert_eq!(crate::os_shell::pane_shell(Some(git_bash.clone()), || panic!("a shell was looked for, and `SHELL` names one")), PathBuf::from(&git_bash), "the shell that `SHELL` names is the pane's");
    assert_eq!(crate::os_shell::pane_shell(Some(OsString::new()), || PathBuf::from("pwsh")), PathBuf::from("pwsh"), "a `SHELL` that says nothing is none");
    assert_eq!(crate::os_shell::pane_shell(None, || PathBuf::from("pwsh")), PathBuf::from("pwsh"));
    let page = read("docs/WINDOWS.md");
    let rule = flat(page.lines().find(|line| line.starts_with("9. ")).expect("rule 9 of docs/WINDOWS.md"));
    for said in ["Git Bash", "MSYS", "`SHELL`", "`pwsh`", "`powershell`", "`cmd`"] {
        assert!(rule.contains(said), "rule 9 does not say {said}, which the choice of a pane's shell reads (`os_shell::pane_shell`): {rule}");
    }
    assert!(!rule.contains("Windows has none: it is"), "rule 9 says that Windows has no `SHELL` and that the shell is `pwsh` first, and a pane starts the shell that `SHELL` names: {rule}");
}

/// Mended to the new fact (the update of a Mac from the window, `mac_install`): the pages used to say that Cursio never installs or replaces itself on a Mac, and that only Windows has the card's
/// `Update` and `Restart to update`. A Mac that runs from an app it may replace does the steps too (`workspace/update_window/mac.rs`), so the pages say what the two buttons do on a Mac and on Windows,
/// that only `Install updates automatically` restarts it by itself, and keep the steps by hand for a Mac that cannot. A page may still say "never installs or replaces itself" of a Mac, and then only of the one that cannot.
#[test]
fn the_pages_say_what_the_update_does_on_a_mac_and_on_windows_and_never_that_a_mac_cannot_install() {
    for page in ["README.md", "docs/GUIDE.md"] {
        let text = flat(&read(page));
        for word in ["Update", "Restart to update", "Windows", "Mac"] {
            assert!(text.contains(word), "{page} does not say `{word}` of what the update does");
        }
        // Mended to the new fact (`install_updates` is on unless the file says `false`): the pages say that only that switch restarts it by itself, no longer that nothing does unless it is turned on.
        assert!(text.contains("restarts by itself only through"), "{page} does not say that only `Install updates automatically` restarts it by itself");
        for sentence in text.split(". ").filter(|sentence| sentence.contains("never installs or replaces itself") || sentence.contains("never opens, installs or replaces itself")) {
            assert!(
                sentence.contains("cannot"),
                "{page} says that a Mac never installs or replaces itself, and a Mac that runs from an app it may replace does: {sentence}"
            );
        }
    }
}

/// `docs/RELEASE.md` says what the governor of the Mac mini does; the governor is a program of that machine (`release/RUNNER.md` says so), and nothing in this repository holds its 45 minutes.
#[test]
fn the_page_of_the_release_says_that_the_governor_it_describes_is_not_in_this_repository() {
    let page = read("docs/RELEASE.md");
    let line = flat(page.lines().find(|line| line.contains("governor of the machine")).expect("the line of docs/RELEASE.md about the governor of the Mac mini"));
    assert!(line.contains("not in this repository"), "docs/RELEASE.md describes the governor of the Mac mini without saying that it is not in this repository, as `release/RUNNER.md` does: {line}");
    assert!(flat(&read("release/RUNNER.md")).contains("(on the Mac mini, not in this repository)"), "release/RUNNER.md no longer says where the governor is: the page of the release says it by it");
}

/// The words of the picture of the search are what it shows. Mended to the new fact (the picture was drawn again from the current app, whose list holds the sessions under the tabs): the
/// word `notes` finds a tab, two commands that were run, the commands of Cursio and the files `release-notes.md` and `notes.md` (the sessions are the rows of the list, and one of them
/// is opened as a Thread from its menu). The old words said that no file was shown.
#[test]
fn the_alt_text_of_the_picture_of_the_search_says_what_the_search_shows() {
    let page = read("docs/GUIDE.md");
    let line = page.lines().find(|line| line.contains("img/gif/find-anything.gif")).expect("the picture of the search in docs/GUIDE.md");
    let alt = line.split("alt=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("the alt text of the picture of the search");
    assert!(!alt.contains("files and a session"), "the alt text says that the search finds files and a session, and the picture shows the files and the session apart: {alt}");
    assert!(alt.contains("finds a tab, commands that were run, commands of Cursio and files"), "the alt text does not say what the search finds in the picture: {alt}");
    assert!(alt.contains("Return goes to the notes tab") && alt.contains("Open as Thread"), "the rest of the alt text is what the picture goes on to show: {alt}");
}

/// The head of `windows.yml` says when the job runs as the `on:` of the file does: a push to `main` only.
#[test]
fn the_head_of_the_windows_workflow_says_a_push_to_main_for_a_trigger_that_is_a_push_to_main() {
    let text = read(".github/workflows/windows.yml");
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let on = lines.iter().position(|line| *line == "on:").expect("the `on:` of the workflow");
    assert!(
        lines[on + 1] == "  push:" && lines[on + 2] == "    branches: [main]" && lines[on + 3] == "  pull_request:",
        "the trigger of the workflow is not a push to `main` and every pull request any more: mend the head of the file and this test"
    );
    let head = flat(&lines[..on].iter().filter(|line| line.starts_with('#')).map(|line| line.trim_start_matches('#')).collect::<Vec<_>>().join(" "));
    assert!(head.contains("on every push to main, every pull request"), "the head of windows.yml says `on every push` for a job that is run by a push to `main` only");
}
