//! Windows only: a stand-in build that is a batch file that `cmd` runs. What `build_plugin_dir` records of one is what `tests::stand_in_build_records_ok_error_with_file_line_and_timeout`
//! says it records of the `sh` stand-in on a Unix: that test is for a Unix alone (it writes a script with `printf` and `chmod`), so here is its twin, with the lines of the build as a
//! batch file would print them (a Windows build prints `\r\n`, and the place of an error with the backslashes of a path there).

use super::*;
use crate::testkit::scratch::Scratch;

/// `cmd` running the batch file `name` of the plugin's folder, which is the working folder of a build.
fn batch(name: &str) -> Vec<String> {
    ["cmd", "/d", "/c", name].iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_stand_in_build_that_is_a_batch_file_is_recorded_as_built_as_failed_with_the_place_of_the_error_and_as_timed_out() {
    let scratch = Scratch::new("plugin-build-batch");
    let plugin_dir = scratch.create().join("plugins").join("demo");
    let data_dir = scratch.path().join("data");
    fs::create_dir_all(plugin_dir.join("target").join("release")).unwrap();
    // What cargo leaves on Windows is `demo.exe`, and what a manifest names to run is the word that `plugin new` writes.
    let run_argv = vec!["target/release/demo".to_string()];

    // 1. A build that ends well and leaves the program.
    fs::write(plugin_dir.join("ok.bat"), "@echo off\r\necho    Compiling demo v0.1.0 1>&2\r\necho.> target\\release\\demo.exe\r\nexit /b 0\r\n").unwrap();
    let built = build_plugin_dir("demo", &plugin_dir, &data_dir, Some(&batch("ok.bat")), Some(&run_argv), &Budgets::default()).expect("the build runs");
    assert_eq!(built.exit_code, 0, "{}", built.stdout_summary);
    assert!(!built.timed_out && built.status.ok);
    assert_eq!(built.status.state.as_deref(), Some("ok"));
    assert!(built.status.when.is_some() && built.status.seconds.is_some());
    assert!(built.stdout_summary.contains("demo: built in") && built.stdout_summary.contains("build log:"), "{}", built.stdout_summary);
    assert!(plugin_dir.join("target").join("release").join("demo.exe").is_file(), "the program is where the build put it");
    let loaded = load_build_status(&data_dir, "demo", &plugin_dir, None).expect("the status that was saved");
    assert!(loaded.ok && loaded.state.as_deref() == Some("ok"));

    // 2. A build that fails with what rustc prints: the place of the error is said with the first error.
    let failing = [
        "@echo off",
        "echo    Compiling demo v0.1.0 (C:\\tmp\\demo) 1>&2",
        "echo error[E0425]: cannot find value `missing_var` in this scope 1>&2",
        "echo   --^> src\\main.rs:14:9 1>&2",
        "echo    ^| 1>&2",
        "echo 14 ^|         missing_var + 1 1>&2",
        "echo. 1>&2",
        "echo error: could not compile `demo` (bin \"demo\") due to 1 previous error 1>&2",
        "exit /b 101",
        "",
    ]
    .join("\r\n");
    fs::write(plugin_dir.join("fail.bat"), failing).unwrap();
    let failed = build_plugin_dir("demo", &plugin_dir, &data_dir, Some(&batch("fail.bat")), Some(&run_argv), &Budgets::default()).expect("a build that fails is an outcome");
    assert_eq!(failed.exit_code, 1);
    assert!(!failed.status.ok && !failed.timed_out);
    assert_eq!(failed.status.state.as_deref(), Some("failed"));
    let said = failed.status.message.as_deref().unwrap_or("");
    assert!(said.contains("src\\main.rs:14:9") && said.contains("error[E0425]"), "the place and the code of the error: {said}");
    assert!(!said.contains('\r'), "a line break of the build is no part of what is said: {said:?}");
    assert!(failed.stdout_summary.contains("error[E0425]") && failed.stdout_summary.contains("src\\main.rs:14:9"), "{}", failed.stdout_summary);
    assert!(failed.stdout_summary.lines().last().is_some_and(|last| last.starts_with("build log: ")), "the last line is the log's place: {}", failed.stdout_summary);
    let log = fs::read_to_string(&failed.log_path).unwrap();
    assert!(log.contains("error[E0425]"), "the log has what the build printed: {log}");

    // 3. A build that is over its budget is ended and said to be.
    fs::write(plugin_dir.join("slow.bat"), "@echo off\r\nping -n 6 127.0.0.1 > nul\r\n").unwrap();
    let budgets = Budgets { build_timeout: Duration::from_millis(300), kill_grace: Duration::from_millis(100), ..Budgets::default() };
    let slow = build_plugin_dir("demo", &plugin_dir, &data_dir, Some(&batch("slow.bat")), Some(&run_argv), &budgets).expect("a build that is ended is an outcome");
    assert_eq!(slow.exit_code, 124);
    assert!(slow.timed_out && !slow.status.ok);
    assert_eq!(slow.status.state.as_deref(), Some("timeout"));
}
