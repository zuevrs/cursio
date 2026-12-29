//! The read that is asked ONCE (`ModelList::OneShotOnce`, dsh): where it is asked and where it is not, the note that it was made (`small_jobs::probe_noted`) which stops a second one whatever the
//! first gave, and the ways a read can end before the agent has answered `session/new`, which make no session and so do not use the ask up. No real agent runs: dsh is a script that stands in under
//! its name in a folder of the test's own, answers the handshake and `session/new`, and writes a file for each `session/new` it hears, as dsh writes a session folder at once.

use super::*;
// Only the tests that run a stand-in script (a Unix's `sh`) make a scratch folder: Windows would count the import unused.
#[cfg(unix)]
use crate::testkit::scratch::Scratch;

const A_WEEK: Duration = STALE_AFTER;

fn words(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| word.to_string()).collect()
}

/// How dsh's own card says that its models are read.
fn dsh_way() -> ModelList {
    crate::vendors::by_key("dsh").expect("dsh is a card").spec().model_list
}

/// A key that no other test has, for a card of the test's own: the keys of the agents' own cards are the window tests', which tell the store what those agents list.
fn key_for(name: &str) -> &'static str {
    Box::leak(format!("probe-once-{name}").into_boxed_str())
}

/// dsh's card with another key and the way to read that the test names.
fn card_of(key: &'static str, how: ModelList) -> &'static VendorSpec {
    let mut spec = *crate::vendors::by_key("dsh").expect("dsh is a card").spec();
    spec.key = key;
    spec.model_list = how;
    Box::leak(Box::new(spec))
}

// ---- the card and the rule of asking ----------------------------------------------------------------------

#[test]
fn dshs_card_takes_the_read_that_is_asked_once_and_says_what_it_leaves_behind() {
    let start = words(&["dsh", "--profile", "acp"]);
    let dsh = crate::vendors::by_key("dsh").expect("dsh is a card").spec();
    assert_eq!(plan(dsh, &start), Plan::OneShotOnce { command: start.clone(), within: ONE_SHOT_WITHIN });
    assert!(matches!(plan(dsh, &[]), Plan::Nothing { .. }), "an agent that cannot be started has no tab, and nothing to ask");
    let ModelList::OneShotOnce { why } = dsh.model_list else { panic!("dsh is read once: {:?}", dsh.model_list) };
    assert!(why.contains("one empty session") && why.contains("19 November 2026"), "the card says what is left behind and when that was taken: {why}");
}

#[test]
fn the_read_is_asked_where_no_list_is_known_and_never_where_one_is_however_old() {
    let once = card_of(key_for("ages"), dsh_way());
    // A list of this run, of a day ago, of a week ago and of a year ago: none is asked again (a Thread of the agent keeps the list fresh).
    for (what, age) in [("this run's", Duration::ZERO), ("a day old", Duration::from_secs(86_400)), ("a week old", A_WEEK), ("a year old", Duration::from_secs(365 * 86_400))] {
        assert!(ask(once, "dsh", "dsh --profile acp", Some(age), Vec::new()).is_none(), "{what}: the read that makes a session is never asked to refresh a list");
    }
    assert!(!reading(once.key), "and the agent is not marked as being read");
    // The read that leaves nothing behind is asked again behind a list that is a week old, which is what this kind does not do.
    let leaves_nothing = card_of(key_for("ages-one-shot"), ModelList::OneShot);
    assert!(ask(leaves_nothing, "dsh", "dsh --profile acp", Some(A_WEEK), Vec::new()).is_some());
    // Where no list is known at all it is asked, and the agent is marked as being read at once.
    let job = ask(once, "dsh", "dsh --profile acp", None, Vec::new()).expect("no list is known: asked");
    assert!(reading(once.key));
    drop(job);
}

// ---- dsh as a program that stands in ------------------------------------------------------------------------

/// A program that stands in for dsh by the name of its card, in a folder of the test's: staged whole and put in place by a rename (as `tests::stand_in` does).
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    let part = dir.join(format!("{name}.part"));
    std::fs::write(&part, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&part, &path).unwrap();
    path
}

/// What `session/new` of dsh says where it has six models, `m1` the one it has.
#[cfg(unix)]
const SIX: &str = r#""result":{"sessionId":"s1","configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"m1","options":[{"value":"m1","name":"Model 1"},{"value":"m2","name":"Model 2"},{"value":"m3","name":"Model 3"},{"value":"m4","name":"Model 4"},{"value":"m5","name":"Model 5"},{"value":"m6","name":"Model 6"}]}]}"#;
/// A session and no model in it.
#[cfg(unix)]
const NO_MODEL: &str = r#""result":{"sessionId":"s1","configOptions":[]}"#;
/// No session: dsh would not make one.
#[cfg(unix)]
const REFUSED: &str = r#""error":{"code":-32603,"message":"no profile"}"#;
#[cfg(unix)]
const SIX_VALUES: [&str; 6] = ["m1", "m2", "m3", "m4", "m5", "m6"];

/// dsh as it was recorded: `initialize` says that it can close a session and not that it can delete one, `session/new` writes a file in `made` at once (as dsh writes a session folder) and
/// says `reply`, and `session/close` is answered. Its name is dsh's, and the start line that names it is the one a Thread of it would use.
#[cfg(unix)]
fn dsh_that_answers(dir: &Path, made: &Path, reply: &str) -> PathBuf {
    std::fs::create_dir_all(made).unwrap();
    let body = format!(
        r#"
read -r init
printf '%s\n' '{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"agentCapabilities":{{"sessionCapabilities":{{"close":{{}}}}}}}}}}'
read -r new
: > '{made}'/session-$$
printf '%s\n' '{{"jsonrpc":"2.0","id":2,{reply}}}'
read -r closing
printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{}}}}'
read -r rest
"#,
        made = made.display()
    );
    stand_in(dir, "dsh", &body)
}

/// How many sessions dsh was asked to make: a file for each `session/new` that it heard.
#[cfg(unix)]
fn sessions_made(made: &Path) -> usize {
    std::fs::read_dir(made).map(|files| files.flatten().count()).unwrap_or(0)
}

/// The line that starts the program, as a Thread's start line is given to the read.
#[cfg(unix)]
fn line_of(program: &Path) -> String {
    crate::catalogue::shown_line(&[program.to_string_lossy().into_owned()])
}

#[cfg(unix)]
fn plan_of(program: &Path, within: Duration) -> Plan {
    Plan::OneShotOnce { command: vec![program.to_string_lossy().into_owned()], within }
}

/// The values of a list, as the tab lists them.
#[cfg(unix)]
fn values(list: &[(String, String)]) -> Vec<&str> {
    list.iter().map(|(value, _)| value.as_str()).collect()
}

// ---- the list that a Thread kept ----------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_list_that_a_thread_or_an_earlier_run_kept_is_never_asked_for() {
    let scratch = Scratch::new("probe-once-kept");
    let _disk = crate::small_jobs::keep_in(scratch.create());
    let now = SystemTime::now();
    let six: Vec<(String, String)> = SIX_VALUES.iter().map(|value| (value.to_string(), value.to_uppercase())).collect();
    // A list that an earlier run kept long ago (a Thread of dsh said it): `age_of` is what `begin` asks.
    let earlier = card_of(key_for("kept-earlier"), dsh_way());
    crate::small_jobs::keep_for_test(earlier.key, &six, 1_700_000_000);
    assert!(crate::small_jobs::age_of(earlier.key, now).is_some_and(|age| age > A_WEEK), "the list is older than a week");
    assert!(
        ask(earlier, "dsh", "dsh --profile acp", crate::small_jobs::age_of(earlier.key, now), Vec::new()).is_none(),
        "an old list is shown, and the read that makes a session is not asked to refresh it"
    );
    // A list that a Thread of this run said: as new as the run.
    let this_run = card_of(key_for("kept-this-run"), dsh_way());
    crate::small_jobs::seen(this_run.key, six);
    assert!(ask(this_run, "dsh", "dsh --profile acp", crate::small_jobs::age_of(this_run.key, now), Vec::new()).is_none());
    assert!(!crate::small_jobs::probe_made(earlier.key) && !crate::small_jobs::probe_made(this_run.key), "nothing was asked, so no note was made");
}

// ---- once for a home -----------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn the_read_is_made_once_across_two_runs_whatever_the_first_gave_and_once_more_in_another_home() {
    let scratch = Scratch::new("probe-once-runs");
    let dir = scratch.create();
    let (home, other_home, made) = (dir.join("home"), dir.join("other-home"), dir.join("made"));
    let dsh = dsh_that_answers(dir, &made, NO_MODEL);
    let (line, spec, now) = (line_of(&dsh), card_of(key_for("runs"), dsh_way()), SystemTime::now());
    let asked = || ask(spec, "dsh", &line, crate::small_jobs::age_of(spec.key, now), Vec::new());

    // The first run: asked; dsh makes its session and lists no model, so there is no list, and the ask is used up all the same.
    let disk = crate::small_jobs::keep_in(&home);
    asked().expect("the first run asks").run();
    assert_eq!(failed(spec.key).as_deref(), Some("the agent listed no model"));
    assert!(crate::small_jobs::listed(spec.key).is_empty() && crate::small_jobs::age_of(spec.key, now).is_none(), "no list is known");
    assert_eq!(sessions_made(&made), 1);
    assert!(crate::small_jobs::probe_made(spec.key));
    assert!(asked().is_none(), "the tab lit again in the run asks nothing");

    // A later run: nothing of this run is known, and the note is read from its file again.
    held(&READS).remove(spec.key);
    drop(disk);
    let disk = crate::small_jobs::keep_in(&home);
    assert!(asked().is_none(), "no list is known and it is still not asked: the first run made its session");
    assert_eq!(sessions_made(&made), 1);

    // Another home has made none: it is asked once there.
    drop(disk);
    let _other = crate::small_jobs::keep_in(&other_home);
    held(&READS).remove(spec.key);
    asked().expect("another home asks").run();
    assert_eq!(sessions_made(&made), 2, "one session for each home");
}

#[cfg(unix)]
#[test]
fn a_read_that_gave_six_models_keeps_them_and_the_note_and_two_opens_of_the_tab_make_one_session() {
    let scratch = Scratch::new("probe-once-six");
    let dir = scratch.create();
    let (home, made) = (dir.join("home"), dir.join("made"));
    let dsh = dsh_that_answers(dir, &made, SIX);
    let (line, spec, now) = (line_of(&dsh), card_of(key_for("six"), dsh_way()), SystemTime::now());
    let asked = || ask(spec, "dsh", &line, crate::small_jobs::age_of(spec.key, now), Vec::new());

    let disk = crate::small_jobs::keep_in(&home);
    // The tab is lit: the read is asked and the agent is marked as being read; it ends, and the six models are the list.
    let job = asked().expect("the first open asks");
    assert!(reading(spec.key));
    job.run();
    assert!(!reading(spec.key));
    assert_eq!(values(&crate::small_jobs::listed(spec.key)), SIX_VALUES);
    // The tab is lit a second time in the run: one session in all.
    assert!(asked().is_none());
    assert_eq!(sessions_made(&made), 1, "two opens of the tab, one session");
    assert!(crate::small_jobs::probe_made(spec.key), "the note is made where a list was given too");

    // A later run finds the list on disk, shows it as it is and asks nothing.
    held(&READS).remove(spec.key);
    crate::small_jobs::forget(spec.key);
    drop(disk);
    let disk = crate::small_jobs::keep_in(&home);
    assert_eq!(values(&crate::small_jobs::listed(spec.key)), SIX_VALUES, "read back from the file");
    assert!(asked().is_none());

    // The list is lost (the file was taken away): the note alone stops a second session.
    std::fs::remove_file(home.join("agent_models_seen.json")).unwrap();
    drop(disk);
    let _disk = crate::small_jobs::keep_in(&home);
    assert!(crate::small_jobs::listed(spec.key).is_empty() && crate::small_jobs::age_of(spec.key, now).is_none());
    assert!(asked().is_none(), "no list is known and the note says that the read was made");
    assert_eq!(sessions_made(&made), 1);
}

// ---- a read that made no session -----------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_job_that_ended_before_session_new_was_answered_leaves_no_note_and_a_later_run_asks_again() {
    let scratch = Scratch::new("probe-once-before");
    let dir = scratch.create();
    let (home, made) = (dir.join("home"), dir.join("made"));
    let (spec, now) = (card_of(key_for("before"), dsh_way()), SystemTime::now());
    let _disk = crate::small_jobs::keep_in(&home);

    // The first run: the program is not there. It left nothing, so the ask is not used up.
    let first = line_of(&dir.join("no-such-dsh"));
    ask(spec, "dsh", &first, crate::small_jobs::age_of(spec.key, now), Vec::new()).expect("the first run asks").run();
    assert!(failed(spec.key).is_some_and(|why| why.starts_with("cannot run")), "{:?}", failed(spec.key));
    assert!(!crate::small_jobs::probe_made(spec.key), "a read that never reached dsh is no ask used");

    // A later run, with dsh there: it asks, and this one is the one session.
    held(&READS).remove(spec.key);
    let dsh = dsh_that_answers(dir, &made, SIX);
    ask(spec, "dsh", &line_of(&dsh), crate::small_jobs::age_of(spec.key, now), Vec::new()).expect("the ask was not used up").run();
    assert_eq!(values(&crate::small_jobs::listed(spec.key)), SIX_VALUES);
    assert_eq!(sessions_made(&made), 1);
    assert!(crate::small_jobs::probe_made(spec.key));
}

/// What each way that a read can end says, and whether it may have left a session. The words are those of the read (`acp::read_models_within`) and `read_in`: a change of them that is not
/// followed here would count a read that made no session as one that did (a list that is not asked for again) or the other way round (one more session each run).
#[cfg(unix)]
#[test]
fn every_way_a_read_can_end_says_whether_a_session_may_be_there_and_the_words_are_the_reads_own() {
    let scratch = Scratch::new("probe-once-endings");
    let dir = scratch.create();
    let made = dir.join("made");
    std::fs::create_dir_all(&made).unwrap();
    let quick = Duration::from_secs(10);
    let initialized = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}"#;
    let read_of = |script: &str, within: Duration| read_in(&plan_of(&stand_in(dir, "dsh", script), within), "dsh", &[], None);

    // Before `session/new` was answered: no session, so the ask is not used up.
    let before = vec![
        ("the program is not there", read_in(&plan_of(&dir.join("no-such-dsh"), quick), "dsh", &[], None)),
        ("it ends at once", read_of("echo 'no profile' >&2\nexit 1", quick)),
        (
            "it refuses initialize",
            read_of("read -r init\nprintf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{\"code\":-32603,\"message\":\"no profile\"}}'\nread -r rest", quick),
        ),
        ("it speaks another version", read_of("read -r init\nprintf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":9}}'\nread -r rest", quick)),
        ("it never answers session/new", read_of(&format!("read -r init\nprintf '%s\\n' '{initialized}'\nread -r new\nsleep 60"), Duration::from_secs(2))),
    ];
    for (what, read) in &before {
        assert!(read.is_err() && !may_have_left_a_session(read, "dsh"), "{what}: no session was made, so the ask is not used up: {read:?}");
    }
    assert!(before[0].1.as_ref().is_err_and(|why| why.starts_with("cannot run")), "{:?}", before[0].1);
    assert!(before[4].1.as_ref().is_err_and(|why| why.starts_with("the agent did not answer in")), "{:?}", before[4].1);
    // The two that `read_in` says itself, before it starts anything.
    assert!(!may_have_left_a_session::<()>(&Err(not_here_yet("dsh")), "dsh"), "an adapter that is not here yet is not started");
    assert!(!may_have_left_a_session::<()>(&Err(format!("{NO_FOLDER}: permission denied")), "dsh"));
    assert!(may_have_left_a_session::<()>(&Err(not_here_yet("dsh")), "another name"), "words that are about another agent are no word of this read");

    // After it was answered: a session may be there, whatever dsh said, and so may it where the reason is not known.
    for (what, reply) in [("a list", SIX), ("no model", NO_MODEL), ("a refusal", REFUSED)] {
        let dsh = dsh_that_answers(dir, &made, reply);
        let read = read_in(&plan_of(&dsh, quick), "dsh", &[], None);
        assert!(may_have_left_a_session(&read, "dsh"), "{what}: session/new was answered, so the ask is used up: {read:?}");
    }
    assert!(may_have_left_a_session::<()>(&Err("something that nobody has said yet".to_string()), "dsh"));
}

// ---- the note ------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn the_note_is_kept_beside_the_lists_in_a_file_of_its_own_and_one_that_cannot_be_read_is_no_note() {
    let scratch = Scratch::new("probe-once-note");
    let dir = scratch.create();
    let (a, b, c) = ("probe-once-note-a", "probe-once-note-b", "probe-once-note-c");
    // A test build that named no folder keeps no note, and asks of none.
    crate::small_jobs::probe_noted(a);
    assert!(!crate::small_jobs::probe_made(a));
    let _disk = crate::small_jobs::keep_in(dir);
    assert!(!crate::small_jobs::probe_made(a));
    crate::small_jobs::probe_noted(a);
    crate::small_jobs::probe_noted(b);
    assert!(crate::small_jobs::probe_made(a) && crate::small_jobs::probe_made(b) && !crate::small_jobs::probe_made(c));
    // One file of its own, whole, and nothing left of the write; the lists' file is not touched.
    let names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["agent_models_probed.json"]);
    let said: BTreeMap<String, u64> = serde_json::from_slice(&std::fs::read(dir.join("agent_models_probed.json")).unwrap()).unwrap();
    assert_eq!(said.keys().map(String::as_str).collect::<Vec<_>>(), [a, b], "each agent once, by the key of its card");
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    assert!(said.values().all(|at| *at + 60 >= now && *at <= now), "with the time that it was made: {said:?}");
    // A file that says nothing that can be read is no note, and the next one replaces it whole.
    std::fs::write(dir.join("agent_models_probed.json"), "{ not json").unwrap();
    assert!(!crate::small_jobs::probe_made(a));
    crate::small_jobs::probe_noted(c);
    assert!(crate::small_jobs::probe_made(c) && !crate::small_jobs::probe_made(a));
}
