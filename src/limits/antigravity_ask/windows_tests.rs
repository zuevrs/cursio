//! The ask of Antigravity for its quotas (`run`) on Windows, where the program that is asked is a few words of PowerShell, which every Windows has: the cases of the tests of `sh` that Unix runs
//! (`antigravity_ask.rs`), and what a program prints that is not well behaved. No program of Antigravity's is started: the stand-in is the one that answers.

use super::*;

const NOW: i64 = 1_790_000_000;

/// A program of the test's own: the PowerShell of the system, told `script`.
fn powershell(script: &str) -> Launch {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let args = ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"].into_iter().map(String::from).chain([script.to_string()]).collect();
    Launch { program: root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"), args }
}

/// A program that says each of `said` as a line of its output and each of `complained` as a line of its error output, and ends with `code`.
fn saying(said: &[&str], complained: &[&str], code: i32) -> Launch {
    let mut script = String::new();
    for line in said {
        script.push_str(&format!("[Console]::Out.WriteLine('{line}'); "));
    }
    for line in complained {
        script.push_str(&format!("[Console]::Error.WriteLine('{line}'); "));
    }
    script.push_str(&format!("exit {code}"));
    powershell(&script)
}

#[test]
fn on_windows_a_program_that_prints_a_report_is_asked_read_and_ended() {
    let report = ["Model quota usage", "Gemini 3.8 Pro   45% used  resets in 3h 12m", "Claude Sonnet 5.5   90% remaining, resets in 3d"];
    let told = run(&saying(&report, &[], 0), crate::testkit::slack_for(Duration::from_secs(30)), NOW).expect("the stand-in answers");
    assert_eq!(told.five_hour.map(|window| window.used), Some(45.0));
    assert_eq!(told.week.map(|window| window.used), Some(10.0));
}

#[test]
fn on_windows_a_program_that_says_it_is_not_signed_in_on_its_error_stream_is_a_sign_in_and_one_that_prints_no_quota_is_none() {
    let within = crate::testkit::slack_for(Duration::from_secs(30));
    assert_eq!(run(&saying(&[], &["error: not signed in"], 1), within, NOW), Err(Failure::SignIn));
    assert_eq!(run(&saying(&[], &["error: the service is down"], 1), within, NOW), Err(Failure::Refused("error: the service is down".to_string())));
    assert_eq!(run(&saying(&["Quota is unlimited"], &[], 0), within, NOW), Err(Failure::NoQuotas("Quota is unlimited".to_string())));
    assert_eq!(run(&saying(&[], &[], 0), within, NOW), Err(Failure::Silent));
}

#[test]
fn on_windows_a_program_that_is_not_there_is_not_installed_and_one_that_says_nothing_is_given_up_on() {
    let missing = asking(PathBuf::from(r"C:\nonexistent\agy.exe"));
    assert_eq!(run(&missing, Duration::from_secs(5), NOW), Err(Failure::NotInstalled));
    let quiet = powershell("Start-Sleep -Seconds 30");
    let began = Instant::now();
    assert_eq!(run(&quiet, Duration::from_millis(400), NOW), Err(Failure::Silent));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "it gave up when its time was out, and did not wait for the program");
}

/// A notice with a letter of the system's own code page in it (0xE9, which is no text), and then the line of the report: the notice is one line that is not read as text, and the quota after it is still read.
#[test]
fn on_windows_a_line_that_is_not_text_does_not_hide_the_quota_that_comes_after_it() {
    let script = "$out = [Console]::OpenStandardOutput(); $bytes = [byte[]](0x6e, 0x6f, 0x74, 0x65, 0x3a, 0x20, 0xe9, 0x0a); $out.Write($bytes, 0, $bytes.Length); $out.Flush(); [Console]::Out.WriteLine('Gemini 3.8 Pro   45% used  resets in 3h 12m'); exit 0";
    let told = run(&powershell(script), crate::testkit::slack_for(Duration::from_secs(30)), NOW).expect("the quota after the line that is not text is read");
    assert_eq!(told.five_hour.map(|window| window.used), Some(45.0));
}

#[test]
fn on_windows_a_program_that_prints_a_megabyte_with_no_line_end_is_answered_in_time_and_read_only_so_far() {
    let began = Instant::now();
    let answer = run(&powershell("$text = 'x' * 1048576; [Console]::Out.Write($text); exit 0"), crate::testkit::slack_for(Duration::from_secs(30)), NOW);
    assert!(matches!(answer, Err(Failure::NoQuotas(_) | Failure::Refused(_))), "what was printed is no report, and is said so: {:?}", answer.as_ref().err().map(Failure::words));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(25)), "the program was not waited for to the end of its time");
}
