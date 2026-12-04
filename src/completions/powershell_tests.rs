//! The completions for PowerShell: the script is made from the same table as the others, and where a PowerShell is on this computer (`pwsh`, or Windows
//! PowerShell) it is run as PowerShell runs a completer when a person presses Tab (`CompleteInput`), with a stand-in `cursio` that says the names of panes,
//! tabs and machines. Nothing here reads or writes a profile: PowerShell is started with `-NoProfile`, and the script is a file in a folder of the test.

use super::*;
use std::process::{Command, Stdio};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-completions-ps-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A PowerShell that is here: `pwsh` (on any system), else Windows PowerShell.
fn a_powershell() -> Option<&'static str> {
    ["pwsh", "powershell"].into_iter().find(|program| {
        Command::new(program)
            .args(["-NoProfile", "-NonInteractive", "-Command", "exit 0"])
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|done| done.status.success())
    })
}

/// The machines that the stand-in `cursio` has, unless a test names others.
const MACHINES: &str = "box\tdev machine\nit's here\tan odd name\n";

/// A `cursio` that is only what the completer asks of the real one: `completions names KIND` prints the file `names-KIND.txt` beside it.
fn stand_in_cursio(dir: &Path, machines: &str) {
    std::fs::write(dir.join("names-panes.txt"), "3\tbuild\n4\tserver\n").unwrap();
    std::fs::write(dir.join("names-tabs.txt"), "1\tmain\n2\tdocs\n").unwrap();
    std::fs::write(dir.join("names-machines.txt"), machines).unwrap();
    std::fs::write(dir.join("zz-only-a-file.txt"), "").unwrap();
    #[cfg(windows)]
    std::fs::write(
        dir.join("cursio.cmd"),
        "@echo off\r\nif \"%~1 %~2\"==\"completions names\" type \"%~dp0names-%~3.txt\" 2>nul\r\nexit /b 0\r\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = dir.join("cursio");
        std::fs::write(&file, "#!/bin/sh\n[ \"$1 $2\" = \"completions names\" ] && cat \"$(dirname \"$0\")/names-$3.txt\" 2>/dev/null\nexit 0\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// What PowerShell says for each line when it is asked for completions with the cursor at the end of the line, as `OFFER|line|text<TAB>text`,
/// `TIP|line|text=tooltip,text=tooltip` for each (a name may have a comma in it, and none has a tab) and `CODES|line|` the letters of each text as the hex numbers of its
/// characters (a text of ASCII only is all that is said as it is). None where there is no PowerShell to ask. The console is given the code page of a PC's window while it is asked
/// (437: the OEM one of the system, which is what a window has until a person changes it), for a program says what it says in UTF-8 and PowerShell reads that as the code page.
fn asked(name: &str, lines: &[&str]) -> Option<String> {
    asked_among(name, MACHINES, lines)
}

/// `asked`, with the machines that the stand-in `cursio` says (one to a line, a name and its words after a tab).
fn asked_among(name: &str, machines: &str, lines: &[&str]) -> Option<String> {
    let program = a_powershell()?;
    let dir = temp(name);
    stand_in_cursio(&dir, machines);
    let quoted: Vec<String> = lines.iter().map(|line| format!("'{}'", line.replace('\'', "''"))).collect();
    let check = format!(
        "$ErrorActionPreference = 'Stop'\n\
         $window = [Console]::OutputEncoding\n\
         try {{ [Console]::OutputEncoding = [System.Text.Encoding]::GetEncoding(437) }} catch {{ }}\n\
         {}\nforeach ($line in @({})) {{\n\
         \x20   $found = [System.Management.Automation.CommandCompletion]::CompleteInput($line, $line.Length, $null).CompletionMatches\n\
         \x20   'OFFER|' + $line + '|' + (($found | ForEach-Object {{ $_.CompletionText }}) -join \"`t\")\n\
         \x20   'TIP|' + $line + '|' + (($found | ForEach-Object {{ $_.CompletionText + '=' + $_.ToolTip }}) -join ',')\n\
         \x20   'CODES|' + $line + '|' + (($found | ForEach-Object {{ (($_.CompletionText.ToCharArray() | ForEach-Object {{ '{{0:X4}}' -f [int]$_ }}) -join '.') }}) -join ' ')\n}}\n\
         try {{ [Console]::OutputEncoding = $window }} catch {{ }}\n",
        Shell::of_word("powershell").map(script).expect("a script for PowerShell"),
        quoted.join(", ")
    );
    std::fs::write(dir.join("check.ps1"), check).unwrap();
    let path = std::env::join_paths(std::iter::once(dir.clone()).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).unwrap();
    // The script is read as text and run in the session, as a person's profile would run it: no file of it is run, so no policy of the computer is in the way.
    let done = Command::new(program)
        .args(["-NoProfile", "-NonInteractive", "-Command", "Get-Content -Raw -LiteralPath .\\check.ps1 | Invoke-Expression"])
        .current_dir(&dir)
        .env("PATH", path)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    assert!(done.status.success(), "{program} failed: {}\n{said}", String::from_utf8_lossy(&done.stderr));
    let _ = std::fs::remove_dir_all(dir);
    Some(said)
}

fn offered(said: &str, line: &str) -> Vec<String> {
    let start = format!("OFFER|{line}|");
    let found = said.lines().find_map(|text| text.trim_end().strip_prefix(start.as_str())).unwrap_or_else(|| panic!("no answer for {line:?} in\n{said}"));
    found.split('\t').filter(|word| !word.is_empty()).map(str::to_string).collect()
}

/// What was offered for `line` as the hex numbers of the characters of each text, a dot between them (`0063.0061`).
fn codes(said: &str, line: &str) -> Vec<String> {
    let start = format!("CODES|{line}|");
    let found = said.lines().find_map(|text| text.trim_end().strip_prefix(start.as_str())).unwrap_or_else(|| panic!("no codes for {line:?} in\n{said}"));
    found.split(' ').filter(|word| !word.is_empty()).map(str::to_string).collect()
}

#[test]
fn powershell_is_a_shell_that_has_a_script_for_cursio() {
    let shell = Shell::of_word("powershell").expect("`cursio completions powershell` has a script to print");
    // `pwsh` is what PowerShell 7 is called on every system, and what $SHELL names where a person has set it.
    assert_eq!(Shell::of_word("pwsh"), Some(shell));
    assert_eq!(shell.word(), "powershell");
    let text = script(shell);
    assert!(text.contains("Register-ArgumentCompleter -Native"), "{text}");
    for verb in VERBS {
        assert!(text.contains(verb.name), "the verb {} is not in the script", verb.name);
    }
}

#[test]
fn powershell_script_is_ascii() {
    // A file without a mark is read by Windows PowerShell as the code page of the computer and by PowerShell 7 as UTF-8: a letter outside ASCII would mean two things.
    let text = script(Shell::PowerShell);
    assert!(text.is_ascii(), "{:?}", text.chars().find(|letter| !letter.is_ascii()));
}

#[test]
fn a_quote_in_a_word_of_the_powershell_script_is_written_twice() {
    assert_eq!(powershell_quoted("a'b"), "'a''b'");
    assert_eq!(powershell_quoted("it\u{2019}s"), "'it\u{2019}\u{2019}s'");
    assert_eq!(powershell_quoted("a`b$c \"d\""), "'a`b$c \"d\"'");
    assert_eq!(powershell_list(&["x", "y'z"]), "@('x', 'y''z')");
    assert_eq!(powershell_list(&[]), "@()");
}

#[test]
fn powershell_gets_a_file_and_a_line_for_the_profile_and_nothing_is_written_into_the_profile() {
    let home = temp("install");
    // A stand-in for a profile: whatever the install does, it is the same afterwards.
    let profile = home.join("profile.ps1");
    std::fs::write(&profile, "# the person's own\n").unwrap();
    let all = |_: &Path| true;
    let folder = home.join("kept");
    let asked = plan(Shell::PowerShell, &home, Some(&folder), &[], &all);
    assert_eq!(asked, Plan { file: folder.join("cursio-completions.ps1"), rc: None });
    // Where no folder is asked for, the file is beside the settings of Cursio.
    let usual = plan(Shell::PowerShell, &home, None, &[], &all);
    assert!(usual.file.ends_with(Path::new("cursio").join("cursio-completions.ps1")), "{usual:?}");
    assert_eq!(usual.rc, None);

    let mut said = Vec::new();
    put_in_place(Shell::PowerShell, &asked, false, &mut "".as_bytes(), &mut said).unwrap();
    let said = String::from_utf8(said).unwrap();
    assert_eq!(std::fs::read_to_string(&asked.file).unwrap(), script(Shell::PowerShell));
    assert!(said.contains(&format!("    . {}\n", powershell_quoted(&asked.file.display().to_string()))), "{said}");
    assert!(said.contains("$PROFILE") && !said.contains("looks there by itself"), "{said}");
    // The profile is the person's: not asked about, not read, not written, and `--yes` does not change that.
    put_in_place(Shell::PowerShell, &asked, true, &mut "".as_bytes(), &mut Vec::new()).unwrap();
    assert_eq!(std::fs::read_to_string(&profile).unwrap(), "# the person's own\n");
    assert_eq!(std::fs::read_dir(&home).unwrap().count(), 2, "the profile and the folder of the file, and nothing else");
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn a_powershell_that_runs_the_script_offers_what_bash_does() {
    // After `hooks` the verbs are offered, and then the agents that have hooks, as the cards say (`hook_agents`, read against the script of bash by `agents_tests`): a list of them that is written out here went
    // stale when four cards gained hooks, and this test runs only where a PowerShell is.
    let after_hooks: Vec<&str> = ["install", "uninstall", "status", "look"].into_iter().chain(hook_agents().iter().copied()).collect();
    let cases: &[(&str, &[&str])] = &[
        ("cursio ho", &["hooks"]),
        ("cursio hooks ", &after_hooks),
        ("cursio hooks install c", &["claude", "codex", "cursor"]),
        ("cursio hooks install claude --d", &["--dry-run"]),
        ("cursio worktree n", &["new"]),
        ("cursio completions ", &["zsh", "bash", "fish", "powershell", "install", "uninstall"]),
        // The names come from `cursio completions names`, as they do for the other shells; a name with a quote and a space is quoted whole.
        ("cursio read ", &["3", "4"]),
        ("cursio tab go ", &["1", "2"]),
        ("cursio read --machine ", &["box", "'it''s here'"]),
    ];
    let lines: Vec<&str> = cases.iter().map(|(line, _)| *line).chain(["cursio read --machine box ", "cursio ps zz-"]).collect();
    let Some(said) = asked("offers", &lines) else {
        eprintln!("SKIPPED: no PowerShell here to run the script");
        return;
    };
    for (line, expect) in cases {
        assert_eq!(offered(&said, line), *expect, "{line:?}");
    }
    // The menu shows what each name is.
    let tips = said.lines().find(|text| text.starts_with("TIP|cursio read |")).unwrap();
    assert_eq!(tips.trim_end(), "TIP|cursio read |3=build,4=server");
    // After --machine a pane of this computer is not offered, and where the script has nothing to offer PowerShell completes files, as it does for any command.
    assert!(!offered(&said, "cursio read --machine box ").iter().any(|word| word == "3" || word == "4"));
    assert!(offered(&said, "cursio ps zz-").iter().any(|word| word.ends_with("zz-only-a-file.txt")), "{said}");
}

#[test]
fn a_name_that_powershell_reads_as_more_than_one_word_is_offered_in_quotes() {
    // Left bare after `--machine`, `@work` is the splat of a variable `$work` (the command gets no word at all), `a,b` is a list, `a,` is no command at all and `,a` is `a`,
    // and `-x:y` is a parameter and its value. Names of the person's own, which a Computer may be called anything. What is plain is offered as it is.
    let machines = "@work\tx\none,two\tx\nending,\tx\n,leading\tx\n-x:y\tx\nme@box\tx\nplain-name_1.example.com\tx\n50%+1=2\tx\n";
    let Some(said) = asked_among("odd-names", machines, &["cursio read --machine "]) else {
        eprintln!("SKIPPED: no PowerShell here to run the script");
        return;
    };
    assert_eq!(
        offered(&said, "cursio read --machine "),
        ["'@work'", "'one,two'", "'ending,'", "',leading'", "'-x:y'", "me@box", "plain-name_1.example.com", "50%+1=2"]
    );
}

#[test]
fn the_names_that_the_helper_gives_powershell_are_offered_in_quotes_whole_and_the_others_are_not_there() {
    // The stand-in says here what the helper says to the script of PowerShell (`names::render`, with the shell it is asked for): a Computer that is called what bash would run, or has a space
    // or a quote in its name, is there, and is offered inside single quotes, where PowerShell reads nothing of it. A name with a line end or an escape in it is not given at all.
    let names = ["my box", "it's here", "$(Get-Date)", "$HOME", "`ls`", "a;b", "a&b", "[x]", "*", "{a,b}", "~root", "say \"hi\"", "x@(a|b)"];
    let mut lines: Vec<(String, String)> = names.iter().map(|name| (name.to_string(), "words".to_string())).collect();
    lines.extend(["two\nlines", "esc\u{1b}[31m", "box"].map(|name| (name.to_string(), "x".to_string())));
    let machines = names::render(&lines, true, Some(Shell::PowerShell));
    assert!(!machines.contains("two\nlines") && !machines.contains('\u{1b}'), "{machines:?}");
    let Some(said) = asked_among("helper-names", &machines, &["cursio read --machine "]) else {
        eprintln!("SKIPPED: no PowerShell here to run the script");
        return;
    };
    let expect: Vec<String> = names.iter().map(|name| format!("'{}'", name.replace('\'', "''"))).chain(["box".to_string()]).collect();
    assert_eq!(offered(&said, "cursio read --machine "), expect);
}

#[test]
fn a_name_with_letters_outside_ascii_is_offered_as_it_is_in_a_window_that_has_the_oem_code_page() {
    // `cursio` prints UTF-8, and what a program prints is read by PowerShell as the code page of the console, which in a window of a PC is the OEM one (437, or 866 on a Russian one) and not
    // UTF-8: a name with an accent came as its letters and two others, and a name in Cyrillic as a row of lines and boxes. Names are the person's own, in any letters.
    let machines = "caf\u{e9}\tx\n\u{441}\u{435}\u{440}\u{432}\u{435}\u{440}\ty\nbox\tz\n";
    let Some(said) = asked_among("non-ascii", machines, &["cursio read --machine "]) else {
        eprintln!("SKIPPED: no PowerShell here to run the script");
        return;
    };
    assert_eq!(codes(&said, "cursio read --machine "), ["0063.0061.0066.00E9", "0441.0435.0440.0432.0435.0440", "0062.006F.0078"]);
}

#[test]
fn a_word_that_is_begun_in_quotes_is_completed_as_the_word_inside_them() {
    // PowerShell gives a completer the word as it was written with the quote that closes it added (`'b` comes as `'b'`, a lone `'` as `''`), so no name began with it: nothing was offered
    // after a quote, and PowerShell completed files in its place (a file whose name begins with a b went into `cursio read --machine 'b`). Quoting a word as it is typed is what many do.
    let lines = ["cursio read --machine 'b", "cursio read --machine \"b", "cursio read --machine 'b'", "cursio tab go '"];
    let Some(said) = asked("quoted", &lines) else {
        eprintln!("SKIPPED: no PowerShell here to run the script");
        return;
    };
    for line in &lines[..3] {
        assert_eq!(offered(&said, line), ["box"], "{line:?}");
    }
    assert_eq!(offered(&said, lines[3]), ["1", "2"], "a quote with nothing in it offers every name");
}
