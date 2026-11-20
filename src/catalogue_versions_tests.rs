//! The list of the agents, asked together and kept (fix131 r6): the programs are asked for their version at the same time, and what one said
//! is not asked again while it is the same file. The programs are stand-ins of the tests' own, scripts in a folder of the test's: no agent is run.

use super::*;
#[cfg(unix)]
use std::time::SystemTime;

/// How long a stand-in is given: a program that is run for the first time is held back by the system's security software, and the test asks
/// what the stand-ins say and not how soon they start.
#[cfg(unix)]
const STAND_IN_WITHIN: Duration = Duration::from_secs(60);

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-versions-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("home")).unwrap();
    dir
}

/// A stand-in that says `said` for `--version` and writes a line to `count` each time that it is run.
#[cfg(unix)]
fn counting(dir: &Path, name: &str, said: &str, count: &Path) -> PathBuf {
    crate::testkit::stage::executable(
        &dir.join("bin").join(name),
        format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo run >> '{}'; echo '{said}'; fi\n", count.display()),
    )
}

#[cfg(unix)]
fn runs(count: &Path) -> usize {
    std::fs::read_to_string(count).map_or(0, |text| text.lines().count())
}

/// The list as a person's window has it, kept in `file`.
#[cfg(unix)]
fn list(dir: &Path, file: &Path) -> Vec<RosterEntry> {
    agent_roster_with(&Config::default(), &[dir.join("bin")], Some(&dir.join("home")), STAND_IN_WITHIN, Some(file))
}

#[cfg(unix)]
fn version_of(roster: &[RosterEntry], id: &str) -> Option<String> {
    roster.iter().find(|entry| entry.id == id).and_then(|entry| entry.version.clone())
}

#[cfg(unix)]
fn set_changed(program: &Path, to: SystemTime) {
    std::fs::File::options().write(true).open(program).unwrap().set_modified(to).unwrap();
}

#[cfg(unix)]
#[test]
fn the_second_list_does_not_start_a_program_that_is_the_file_it_was() {
    let dir = folder("second");
    let (file, count) = (dir.join("versions.json"), dir.join("count"));
    counting(&dir, "pi", "pi 1.0", &count);
    let cold = list(&dir, &file);
    assert_eq!(version_of(&cold, "pi").as_deref(), Some("pi 1.0"));
    assert_eq!(runs(&count), 1);
    assert!(file.exists(), "what pi said is kept");
    let warm = list(&dir, &file);
    assert_eq!(runs(&count), 1, "pi was not started again");
    assert_eq!(warm, cold, "the list is the same list");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn an_upgraded_program_is_asked_again_by_its_size_and_by_its_time() {
    let dir = folder("upgrade");
    let (file, count) = (dir.join("versions.json"), dir.join("count"));
    counting(&dir, "pi", "pi 1.0", &count);
    list(&dir, &file);
    // A longer script is another size.
    counting(&dir, "pi", "pi 12.0.1", &count);
    assert_eq!(version_of(&list(&dir, &file), "pi").as_deref(), Some("pi 12.0.1"));
    assert_eq!(runs(&count), 2);
    // The same size, as the next version of a program often is, and another time of change.
    let program = counting(&dir, "pi", "pi 12.0.2", &count);
    set_changed(&program, SystemTime::now() + Duration::from_secs(5));
    assert_eq!(version_of(&list(&dir, &file), "pi").as_deref(), Some("pi 12.0.2"));
    assert_eq!(runs(&count), 3);
    // And what it said last is what is kept.
    assert_eq!(version_of(&list(&dir, &file), "pi").as_deref(), Some("pi 12.0.2"));
    assert_eq!(runs(&count), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_program_that_did_not_answer_in_time_is_not_kept_and_is_asked_at_the_next_list() {
    let dir = folder("silent");
    let (file, count) = (dir.join("versions.json"), dir.join("count"));
    crate::testkit::stage::executable(
        &dir.join("bin").join("pi"),
        format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo run >> '{}'; sleep 30; fi\n", count.display()),
    );
    let slow = agent_roster_with(&Config::default(), &[dir.join("bin")], Some(&dir.join("home")), Duration::from_millis(300), Some(&file));
    assert_eq!(version_of(&slow, "pi"), None, "version unknown, as it was");
    assert!(slow.iter().any(|entry| entry.id == "pi" && entry.installed));
    assert!(!file.exists(), "nothing was said, so nothing is kept");
    counting(&dir, "pi", "pi 1.0", &count);
    assert_eq!(version_of(&list(&dir, &file), "pi").as_deref(), Some("pi 1.0"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file as `save` writes it, for a program that said `version` at `asked_at` while it was the file that it is now.
#[cfg(unix)]
fn written_for(program: &Path, version: &str, asked_at: u64) -> String {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt as _;
    let meta = std::fs::metadata(program).unwrap();
    let changed = u128::try_from(meta.mtime()).unwrap() * 1_000_000_000 + u128::try_from(meta.mtime_nsec()).unwrap();
    format!(
        "{{\"programs\":{{{:?}:{{\"size\":{},\"changed\":{changed},\"asked_at\":{asked_at},\"version\":{version:?}}}}}}}",
        program.display().to_string(),
        meta.len()
    )
}

#[cfg(unix)]
fn seconds_now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs()
}

#[cfg(unix)]
#[test]
fn a_kept_answer_is_trusted_for_a_day_and_not_longer() {
    let dir = folder("a-day");
    let (file, count) = (dir.join("versions.json"), dir.join("count"));
    let program = counting(&dir, "pi", "pi 1.0", &count);
    // What a shim does: the program under it is another, and the file that says its name is the same one. A day is how long that is believed.
    std::fs::write(&file, written_for(&program, "pi 0.1", seconds_now() - 60)).unwrap();
    assert_eq!(version_of(&list(&dir, &file), "pi").as_deref(), Some("pi 0.1"), "an answer from a minute ago is the answer");
    assert_eq!(runs(&count), 0);
    std::fs::write(&file, written_for(&program, "pi 0.1", seconds_now() - 25 * 60 * 60)).unwrap();
    assert_eq!(version_of(&list(&dir, &file), "pi").as_deref(), Some("pi 1.0"), "one from the day before is asked again");
    assert_eq!(runs(&count), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_or_written_is_no_error_and_the_list_is_the_one_that_was_asked_for() {
    let dir = folder("broken");
    let count = dir.join("count");
    counting(&dir, "pi", "pi 1.0", &count);
    // Not what `save` writes, and a file of another kind that is far too big.
    for junk in [b"not json at all".to_vec(), b"{\"programs\":{\"/x\":{\"size\":\"big\"}}}".to_vec(), vec![b' '; 300 * 1024], b"null".to_vec()] {
        let file = dir.join("versions.json");
        std::fs::write(&file, &junk).unwrap();
        let before = runs(&count);
        assert_eq!(version_of(&list(&dir, &file), "pi").as_deref(), Some("pi 1.0"));
        assert_eq!(runs(&count), before + 1, "asked, as it was before the file");
        let kept = std::fs::read_to_string(&file).unwrap();
        assert!(kept.contains("pi 1.0"), "and what it said is kept in its place: {kept}");
    }
    // A folder where the file should be, and a file where its folder should be: it is read as nothing and cannot be written.
    let plain = dir.join("plain");
    std::fs::write(&plain, "x").unwrap();
    for file in [dir.join("home"), plain.join("versions.json")] {
        let before = runs(&count);
        assert_eq!(version_of(&list(&dir, &file), "pi").as_deref(), Some("pi 1.0"));
        assert_eq!(runs(&count), before + 1);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn two_programs_that_each_wait_a_second_are_listed_together_in_under_a_second_and_a_half() {
    let dir = folder("together");
    let log = dir.join("log");
    // The PACE is what the slack of the machine stretches: each program waits `pause` seconds, and the bound is stretched with it, so that the line
    // between "together" (one wait and what a busy machine adds to it) and "one after the other" (two waits) is where it is on a quiet Mac.
    let pause = crate::testkit::slack();
    for name in ["omp", "pi"] {
        crate::testkit::stage::executable(
            &dir.join("bin").join(name),
            format!(
                "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo 'start {name}' >> '{log}'; sleep {pause}; echo 'end {name}' >> '{log}'; echo '{name} 1.0'; fi\n",
                log = log.display()
            ),
        );
        // Run once with nothing asked: the first run of a program is held back by the system, and it is not what is timed.
        crate::testkit::stage::first_run(&dir.join("bin").join(name));
    }
    // What the roster costs here and now when its programs have nothing to wait for: the same two programs in a folder of their own, asked in homes of their own
    // (a version that is kept is not asked again) and answering at once. The start of a program and what the roster does around it are what a machine that is busy
    // makes slow, and the second that the programs wait is not: on a quiet Mac this is a few hundredths of a second and the line below is the one and a half seconds
    // that it always was, and where a start takes a third of a second (a run of thousands of tests at once) the line is that much later.
    let idle_bin = dir.join("idle").join("bin");
    std::fs::create_dir_all(&idle_bin).unwrap();
    for name in ["omp", "pi"] {
        crate::testkit::stage::executable(&idle_bin.join(name), format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo '{name} 1.0'; fi\n"));
        crate::testkit::stage::first_run(&idle_bin.join(name));
    }
    let mut idle = Duration::MAX;
    for round in 0..3 {
        let began = Instant::now();
        agent_roster_with(&Config::default(), std::slice::from_ref(&idle_bin), Some(&dir.join(format!("idle-home-{round}"))), STAND_IN_WITHIN, None);
        idle = idle.min(began.elapsed());
    }
    let began = Instant::now();
    let roster = agent_roster_with(&Config::default(), &[dir.join("bin")], Some(&dir.join("home")), STAND_IN_WITHIN, None);
    let took = began.elapsed();
    assert_eq!(version_of(&roster, "omp").as_deref(), Some("omp 1.0"));
    assert_eq!(version_of(&roster, "pi").as_deref(), Some("pi 1.0"));
    // Both began before either ended: that is the proof, whatever the load of the Mac does to the clock.
    let said: Vec<String> = std::fs::read_to_string(&log).unwrap().lines().map(str::to_string).collect();
    assert!(said[..2].iter().all(|line| line.starts_with("start ")), "{said:?}");
    // Never later than the two waits of the other way: that is the least that a roster which asks them one after the other takes, whatever the load is.
    let bound = crate::testkit::slack_for(Duration::from_millis(1600)).max(Duration::from_secs(1) * pause + idle * 6).min(Duration::from_secs(2) * pause);
    assert!(took < bound, "one after the other would be {:?}: {took:?} (the line is {bound:?}, and a roster that waits for nothing took {idle:?})", Duration::from_secs(2) * pause);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_kept_is_bounded_and_the_newest_answer_stays() {
    let dir = folder("bounded");
    let file = dir.join("versions.json");
    let kept = versions::Versions::open(&file);
    let mut last = PathBuf::new();
    for number in 0..80 {
        last = dir.join("bin").join(format!("program-{number:02}"));
        std::fs::write(&last, format!("{number}")).unwrap();
        assert_eq!(kept.version_of(&last, || Some(format!("v{number}"))), Some(format!("v{number}")));
    }
    kept.save();
    let book: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let programs = book["programs"].as_object().unwrap();
    assert_eq!(programs.len(), 64);
    assert!(programs.contains_key(&last.to_string_lossy().into_owned()), "the last one asked is kept");
    // And a program that cannot be looked at is asked every time and never kept.
    let gone = dir.join("bin").join("not-there");
    let mut asked = 0;
    for _ in 0..2 {
        assert_eq!(kept.version_of(&gone, || { asked += 1; Some("x 1".into()) }), Some("x 1".into()));
    }
    assert_eq!(asked, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_reader_of_a_version_gives_a_script_shim_on_windows_the_shims_time_and_any_other_program_what_it_was_asked_for() {
    // The look at the known bad versions asks the reader for `VERSION_WITHIN`: a script shim on Windows is given the shim's time, any other program what was asked.
    for shim in ["bin/agent.cmd", "bin/AGENT.BAT", "bin/cursor-agent.ps1"] {
        assert_eq!(bound_for(Path::new(shim), true, VERSION_WITHIN), SHIM_VERSION_WITHIN, "{shim} on Windows");
    }
    for program in ["bin/agent.exe", "bin/agent", "bin/agent.cmd.exe"] {
        assert_eq!(bound_for(Path::new(program), true, VERSION_WITHIN), VERSION_WITHIN, "{program} on Windows");
    }
    // A Mac and a Linux give those endings no meaning: every program there, a script too, is given what was asked.
    for program in ["bin/agent.cmd", "bin/agent.bat", "bin/agent.ps1", "bin/agent.exe", "bin/agent"] {
        assert_eq!(bound_for(Path::new(program), false, VERSION_WITHIN), VERSION_WITHIN, "{program} on a Mac");
    }
    // A time longer than the shim's is kept (a test hands a stand-in thirty seconds).
    let long = Duration::from_secs(30);
    assert_eq!(bound_for(Path::new("bin/agent.cmd"), true, long), long);
}

#[test]
fn a_slow_shim_on_windows_is_given_ten_seconds_for_its_version_and_any_other_program_what_the_list_gave_it() {
    let plain = Duration::from_secs(3);
    // What npm and an agent's own installer put on a Windows PATH is a script that starts a shell and then the agent under it: its ending says so, in any case.
    for shim in ["bin/agent.cmd", "bin/AGENT.CMD", "bin/claude.bat", "bin/cursor-agent.ps1", "cursor-agent.Cmd"] {
        assert_eq!(version_within_for(Path::new(shim), true, plain), Duration::from_secs(10), "{shim} on Windows");
    }
    // A program of any other kind, a name that only has `cmd` somewhere in it, and a file with no ending keep what they were given.
    for program in ["bin/claude.exe", "bin/claude", "bin/agent.cmd.exe", "bin/cmd", "bin/.cmd", "bin/agent.js", "bin/agent.cmdx"] {
        assert_eq!(version_within_for(Path::new(program), true, plain), plain, "{program} on Windows");
    }
    // A Mac and a Linux give those endings no meaning (a script there is run by its own first line, at the cost of any program): the same names get no more.
    for shim in ["bin/agent.cmd", "bin/claude.bat", "bin/cursor-agent.ps1"] {
        assert_eq!(version_within_for(Path::new(shim), false, plain), plain, "{shim} on a Mac");
    }
    // What the list was given is a time for a program and the least for a shim: a longer one is never cut (a test hands a minute to every program).
    let long = Duration::from_secs(60);
    assert_eq!(version_within_for(Path::new("bin/agent.cmd"), true, long), long);
    // And the list that a person's window and the verb ask for is given `VERSION_WITHIN`, so a shim of theirs has the ten seconds.
    assert_eq!(version_within_for(Path::new("bin/agent.cmd"), true, VERSION_WITHIN), Duration::from_secs(10));
    assert_eq!(version_within_for(Path::new("bin/agent.exe"), true, VERSION_WITHIN), VERSION_WITHIN);
}
