//! Cursor Agent's persistent sessions (`persistent`): what a line of tmux's list says, which of them are sessions that run, what an answer or the lack of
//! one means, and the one question that is ever asked, put to a stand-in `tmux` that writes what the test says and refuses every other question. No real
//! tmux and no real Cursor Agent is started, and none is looked for.

use super::persistent::*;
use super::running::{Doing, Known, Reading};
use super::*;

/// A line of the list as Cursor Agent's format writes it: name, attached, managed, workspace, version, chat, created, activity, title, folder.
fn line(name: &str, attached: &str, chat: &str, title: &str, folder: &str) -> String {
    format!("{name}\t{attached}\t1\tabc123\t1\t{chat}\t1800000000\t1800000100\t{title}\t{folder}")
}

fn list(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

#[test]
fn the_question_that_is_asked_has_the_ten_fields_that_are_read() {
    let fields: Vec<&str> = FORMAT.split('\t').collect();
    assert_eq!(fields.len(), FIELDS);
    assert!(fields.iter().all(|field| field.starts_with("#{") && field.ends_with('}')), "{fields:?}");
    // The two that are text come last, so that a folder with a tab in it is still one field (the rest of the line).
    assert_eq!(&fields[8..], ["#{pane_title}", "#{session_path}"]);
}

#[test]
fn a_line_is_a_persistent_session_only_when_cursor_agent_made_it() {
    let good = line("cursor-ab12", "0", "11111111-aaaa-bbbb", "Port the parser", "/work/app");
    let found = persistent_of(&good);
    assert_eq!(found.len(), 1);
    let one = &found[0];
    assert_eq!((one.name.as_str(), one.attached, one.chat.as_str()), ("cursor-ab12", 0, "11111111-aaaa-bbbb"));
    assert_eq!((one.title.as_str(), one.folder.clone()), ("Port the parser", PathBuf::from("/work/app")));
    assert_eq!(one.created, Some(UNIX_EPOCH + Duration::from_secs(1_800_000_000)));
    assert_eq!(one.active, Some(UNIX_EPOCH + Duration::from_secs(1_800_000_100)));
    // A person's own tmux session on that server, or one that another program made, has no mark of Cursor Agent's or not the one of this list.
    let not_ours = [
        "mine\t0\t\t\t\t\t1800000000\t1800000100\tshell\t/work/app".to_string(),
        "mine\t1\t0\tabc\t1\tc-1\t1800000000\t1800000100\tshell\t/work/app".to_string(),
        "cursor-x\t0\t1\t\t1\tc-1\t1800000000\t1800000100\tno workspace\t/work/app".to_string(),
        "cursor-x\t0\t1\tabc\t2\tc-1\t1800000000\t1800000100\tanother version of the list\t/work/app".to_string(),
        "cursor-x\t0\t1\tabc\t\tc-1\t1800000000\t1800000100\tno version\t/work/app".to_string(),
    ];
    for text in &not_ours {
        assert!(persistent_of(text).is_empty(), "{text:?}");
    }
    // A name that is not of the pattern Cursor Agent gives its sessions is not read (it would go to a command line and to a row).
    for name in ["", "-r", ".x", "a b", "a;rm", "a\u{202e}b", &"a".repeat(81)] {
        assert!(persistent_of(&line(name, "0", "c-1", "t", "/work/app")).is_empty(), "{name:?}");
    }
    assert_eq!(persistent_of(&line(&"a".repeat(80), "0", "c-1", "t", "/work/app")).len(), 1, "eighty is the most it gives");
    // Fewer fields than the question has, and nothing at all, is no session and no panic.
    for text in ["", "\n\n", "cursor-x", "cursor-x\t0\t1\tabc\t1\tc-1", "no tabs at all but a very long line ".repeat(500).as_str()] {
        assert!(persistent_of(text).is_empty(), "{:?}", &text[..text.len().min(40)]);
    }
}

#[test]
fn what_a_line_says_that_cannot_be_shown_is_made_safe() {
    // The title is a line of words: the controls and the marks that turn text round are taken out.
    let found = persistent_of(&line("cursor-x", "0", "c-1", "Two\u{1b}[31m lines\u{202e} of   words", "/work/app"));
    assert_eq!(found[0].title, "Two [31m lines of words");
    // The folder is the rest of the line, a tab in it included.
    let found = persistent_of("cursor-x\t0\t1\tabc\t1\tc-1\t1800000000\t1800000100\tt\t/work/a\tb c");
    assert_eq!(found[0].folder, PathBuf::from("/work/a\tb c"));
    // A number of attached terminals that is not one is none, and a time that is not one is none.
    let found = persistent_of("cursor-x\tmany\t1\tabc\t1\tc-1\tyesterday\t-5\tt\t/work/app");
    assert_eq!((found[0].attached, found[0].created, found[0].active), (0, None, None));
    let found = persistent_of("cursor-x\t0\t1\tabc\t1\tc-1\t0\t99999999999999999999\tt\t/work/app");
    assert_eq!((found[0].created, found[0].active), (None, None));
    // A list that ends without a line break, one that ends with a return, and a blank line between two.
    let two = format!("{}\r\n\r\n{}", line("cursor-a", "0", "c-1", "a", "/work/app"), line("cursor-b", "0", "c-2", "b", "/work/app"));
    assert_eq!(persistent_of(&two).len(), 2);
}

#[test]
fn a_persistent_session_runs_when_it_has_a_chat_to_go_back_to_and_a_place() {
    let text = list(&[
        line("cursor-open", "1", "c-open", "Screen open somewhere", "/work/app"),
        line("cursor-away", "0", "c-away", "No terminal on it", "/work/app"),
        line("cursor-new", "0", "", "No chat has begun in it", "/work/app"),
        line("cursor-dash", "0", "--resume", "A chat id that is an option", "/work/app"),
        line("cursor-space", "0", "a b", "A chat id with a space", "/work/app"),
        line("cursor-near", "0", "c-near", "A folder that is not a place", "work/app"),
        line("cursor-void", "0", "c-void", "No folder at all", ""),
    ]);
    let running = persistent_running(&persistent_of(&text));
    let ids: Vec<&str> = running.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["c-open", "c-away"]);
    assert_eq!(running[0].doing, Some(Doing::Open), "a terminal is attached");
    assert_eq!(running[1].doing, Some(Doing::Background), "none is");
    for one in &running {
        assert_eq!((one.product, one.known, one.folder.clone()), (Product::Cursor, Known::Listed, PathBuf::from("/work/app")));
        assert_eq!(one.since, Some(UNIX_EPOCH + Duration::from_secs(1_800_000_000)), "it began when tmux says the session did");
        assert_eq!(one.at, UNIX_EPOCH + Duration::from_secs(1_800_000_100), "and was last at work when tmux says it was");
        assert_eq!(one.file, None, "the sessions are inside tmux, no file of Cursor Agent's is named");
    }
    assert_eq!(running[0].title, "Screen open somewhere");
    // A title that is very long is cut as every other title is; a session that says no time at all is old, not new.
    let long = persistent_running(&persistent_of(&line("cursor-long", "0", "c-long", &"word ".repeat(60), "/work/app")));
    assert!(long[0].title.chars().count() <= 90 && long[0].title.ends_with('\u{2026}'), "{:?}", long[0].title);
    let timeless = persistent_running(&persistent_of("cursor-t\t0\t1\tabc\t1\tc-t\t\t\tNo clock\t/work/app"));
    assert_eq!((timeless[0].since, timeless[0].at), (None, UNIX_EPOCH));
}

#[test]
fn what_tmux_answers_is_a_list_a_list_of_none_or_a_list_that_could_not_be_had() {
    let ran = |ok: bool, stdout: &str, stderr: &str| Outcome::Ran { ok, stdout: stdout.to_string(), stderr: stderr.to_string() };
    // No program to ask: nothing to read, which is not a failure and is said by nothing.
    assert_eq!(reading_of(Outcome::Missing), Reading::Absent);
    // A list, and a list with no session in it.
    let Reading::Said(found) = reading_of(ran(true, &list(&[line("cursor-a", "0", "c-1", "a", "/work/app")]), "")) else { panic!("a list") };
    assert_eq!(found.len(), 1);
    assert_eq!(reading_of(ran(true, "", "")), Reading::Said(Vec::new()));
    // A server that is not there says so in its own words, which are the answer of an agent with no persistent session, not a failure.
    for words in [
        "no server running on /tmp/tmux-501/cursor-agent",
        "error connecting to /tmp/tmux-501/cursor-agent (No such file or directory)",
        "failed to connect to server",
        "no sessions",
        "NO SERVER RUNNING ON /tmp/tmux-501/cursor-agent\n",
    ] {
        assert_eq!(reading_of(ran(false, "", words)), Reading::Said(Vec::new()), "{words:?}");
    }
    // Anything else that it says is a list that could not be read, in a few clean words; it never says nothing.
    let Reading::Unreadable(why) = reading_of(ran(false, "", "protocol version mismatch (client 8, server 7)\n")) else { panic!("unreadable") };
    assert_eq!(why, "protocol version mismatch (client 8, server 7)");
    let Reading::Unreadable(why) = reading_of(ran(false, "", "")) else { panic!("unreadable") };
    assert_eq!(why, "it ended with an error");
    let Reading::Unreadable(why) = reading_of(ran(false, "", &format!("bad\u{1b}[2J\n{}", "long ".repeat(100)))) else { panic!("unreadable") };
    assert!(why.starts_with("bad [2J long") && why.chars().count() <= 80 && !why.contains('\u{1b}') && !why.contains('\n'), "{why:?}");
    assert_eq!(reading_of(Outcome::TimedOut), Reading::Unreadable("it did not answer in time".to_string()));
    assert_eq!(reading_of(Outcome::Failed("permission denied".to_string())), Reading::Unreadable("permission denied".to_string()));
}

// ---- the one question ---------------------------------------------------------------------------------------------------------

/// A folder with a `cursor-agent` that does nothing and a `tmux` that is the given script, for the programs to be looked for in.
fn programs(tmux: &str) -> Vec<PathBuf> {
    let dir = crate::testkit::scratch::fresh("persistent");
    crate::testkit::stage::executable(&dir.join("cursor-agent"), "#!/bin/sh\nexit 0\n");
    crate::testkit::stage::executable(&dir.join("tmux"), tmux);
    vec![dir]
}

/// A `tmux` that lists what is in `answer.txt` beside it, and refuses every other question and every other place for the socket.
fn lists_what_is_beside_it() -> &'static str {
    "#!/bin/sh\n\
     [ \"$#\" -eq 8 ] && [ \"$1\" = -u ] && [ \"$2\" = -L ] && [ \"$3\" = cursor-agent ] && [ \"$4\" = -f ] && [ \"$5\" = /dev/null ] && [ \"$6\" = list-sessions ] && [ \"$7\" = -F ] \
     || { echo \"not a listing: $*\" >&2; exit 2; }\n\
     [ \"$TMUX_TMPDIR\" = /tmp ] || { echo \"the socket is not where Cursor Agent keeps it\" >&2; exit 3; }\n\
     while IFS= read -r row; do printf '%s\\n' \"$row\"; done < \"${0%/*}/answer.txt\"\n"
}

fn say(dirs: &[PathBuf], text: &str) {
    std::fs::write(dirs[0].join("answer.txt"), text).unwrap();
}

const PATIENT: Duration = Duration::from_secs(30);

#[test]
fn the_list_of_a_server_is_asked_with_one_question_and_read() {
    let dirs = programs(lists_what_is_beside_it());
    say(
        &dirs,
        &list(&[
            line("cursor-open", "1", "c-open", "Screen open somewhere", "/work/app"),
            "somebody-elses\t0\t\t\t\t\t1800000000\t1800000100\ta shell\t/home".to_string(),
            line("cursor-away", "0", "c-away", "No terminal on it", "/work/other"),
        ]),
    );
    let Reading::Said(found) = persistent_in(&dirs, PATIENT) else { panic!("the stand-in lists, and was asked a listing and nothing else") };
    let got: Vec<(&str, Option<Doing>)> = found.iter().map(|one| (one.id.as_str(), one.doing)).collect();
    assert_eq!(got, [("c-open", Some(Doing::Open)), ("c-away", Some(Doing::Background))]);
}

#[test]
fn a_list_longer_than_a_pipe_holds_is_read_to_its_end() {
    let dirs = programs(lists_what_is_beside_it());
    let rows: Vec<String> = (0..2_000).map(|n| line(&format!("cursor-{n}"), "0", &format!("c-{n}"), &format!("Session number {n} of a very long list of them"), "/work/app")).collect();
    let text = list(&rows);
    assert!(text.len() > 200_000, "{} bytes: more than a pipe keeps while nobody reads it", text.len());
    say(&dirs, &text);
    let Reading::Said(found) = persistent_in(&dirs, PATIENT) else { panic!("a long list is a list") };
    assert_eq!(found.len(), 2_000);
}

#[test]
fn no_server_is_an_empty_list_and_a_failure_is_a_line_that_says_so() {
    let nobody = programs("#!/bin/sh\necho 'no server running on /tmp/tmux-501/cursor-agent' >&2\nexit 1\n");
    assert_eq!(persistent_in(&nobody, PATIENT), Reading::Said(Vec::new()));
    let broken = programs("#!/bin/sh\necho 'protocol version mismatch (client 8, server 7)' >&2\nexit 1\n");
    assert_eq!(persistent_in(&broken, PATIENT), Reading::Unreadable("protocol version mismatch (client 8, server 7)".to_string()));
}

#[test]
fn a_tmux_that_does_not_answer_is_ended_and_said_to_have_been_too_slow() {
    // `exec` so that what is ended is the program that sleeps and nothing is left behind it.
    let stuck = programs("#!/bin/sh\nexec sleep 20\n");
    let began = std::time::Instant::now();
    assert_eq!(persistent_in(&stuck, Duration::from_millis(300)), Reading::Unreadable("it did not answer in time".to_string()));
    // The program sleeps 20 s: the bound is stretched for a slow machine but never up to the end of that sleep, or a call that waited it out would pass.
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(15), Duration::from_secs(20)), "ended at its time and not at the program's: {:?}", began.elapsed());
}

#[test]
fn there_is_nothing_to_ask_where_tmux_or_cursor_agent_is_not() {
    // No tmux: Cursor Agent has no persistent sessions to list, and that is no failure.
    let only_the_agent = crate::testkit::scratch::fresh("persistent-no-tmux");
    crate::testkit::stage::executable(&only_the_agent.join("cursor-agent"), "#!/bin/sh\nexit 0\n");
    assert_eq!(persistent_in(&[only_the_agent], PATIENT), Reading::Absent);
    // No Cursor Agent: a tmux that this person has is not asked for what another program keeps (and is never started for it).
    let only_tmux = crate::testkit::scratch::fresh("persistent-no-agent");
    crate::testkit::stage::executable(&only_tmux.join("tmux"), "#!/bin/sh\necho 'it should not have been asked' >&2\nexit 9\n");
    assert_eq!(persistent_in(&[only_tmux], PATIENT), Reading::Absent);
    // And nowhere to look is nowhere.
    assert_eq!(persistent_in(&[], PATIENT), Reading::Absent);
    assert_eq!(persistent_in(&[PathBuf::from("relative/folder")], PATIENT), Reading::Absent, "a folder that is not given from the root is not looked in");
}

// ---- a second screen onto one of them (`Join a session...`, build273) ----------------------------------------------------------

/// A session of the list is gone to by the name that tmux gave it, which is what `persist attach` takes; the id of its chat is only how it is found.
#[test]
fn a_persistent_session_is_attached_to_by_its_name_and_one_that_is_not_listed_any_more_has_ended() {
    use super::join::Asked;
    let ran = |ok: bool, stdout: &str, stderr: &str| Outcome::Ran { ok, stdout: stdout.to_string(), stderr: stderr.to_string() };
    let listing = list(&[line("cursor-open", "1", "c-open", "Screen open somewhere", "/work/app"), line("cursor-away", "0", "c-away", "No terminal on it", "/work/other")]);
    assert_eq!(attach_of(ran(true, &listing, ""), "c-away", "cursor-agent"), Asked::Screen("cursor-agent persist attach cursor-away".to_string()));
    assert_eq!(attach_of(ran(true, &listing, ""), "c-open", "cursor-agent"), Asked::Screen("cursor-agent persist attach cursor-open".to_string()), "a session that a terminal has is one that another can join");
    // A chat that no session of the list runs ended since the list that was shown was read, and so did a server that is not there any more.
    assert_eq!(attach_of(ran(true, &listing, ""), "c-gone", "cursor-agent"), Asked::Ended);
    assert_eq!(attach_of(ran(true, "", ""), "c-away", "cursor-agent"), Asked::Ended);
    assert_eq!(attach_of(ran(false, "", "no server running on /tmp/tmux-501/cursor-agent"), "c-away", "cursor-agent"), Asked::Ended);
    // No program to ask is no way there; a tmux that does not answer or answers badly says so in a few clean words, and never says nothing.
    assert_eq!(attach_of(Outcome::Missing, "c-away", "cursor-agent"), Asked::NotHere);
    assert_eq!(attach_of(Outcome::TimedOut, "c-away", "cursor-agent"), Asked::Unsaid("it did not answer in time".to_string()));
    assert_eq!(attach_of(Outcome::Failed("permission denied".to_string()), "c-away", "cursor-agent"), Asked::Unsaid("permission denied".to_string()));
    assert_eq!(attach_of(ran(false, "", ""), "c-away", "cursor-agent"), Asked::Unsaid("it ended with an error".to_string()));
    let Asked::Unsaid(why) = attach_of(ran(false, "", &format!("bad\u{1b}[2J\n{}", "long ".repeat(100))), "c-away", "cursor-agent") else { panic!("a line that says why") };
    assert!(why.chars().count() <= 80 && !why.contains('\n') && !why.contains('\u{1b}'), "{why:?}");
    // A name that cannot be typed after `attach` is not typed.
    let odd = list(&[line("cursor away", "0", "c-odd", "A name with a blank", "/work/app")]);
    assert_eq!(attach_of(ran(true, &odd, ""), "c-odd", "cursor-agent"), Asked::Ended, "a name that Cursor Agent never gives is not a session of its own");
}

/// The same asked of a tmux that is looked for: one listing, and nothing attached or started.
#[test]
fn the_door_of_a_persistent_session_is_one_listing_of_tmux_and_nothing_is_attached() {
    use super::join::Asked;
    let dirs = programs(lists_what_is_beside_it());
    say(&dirs, &list(&[line("cursor-away", "0", "c-away", "No terminal on it", "/work/other")]));
    assert_eq!(attach_in(&dirs, PATIENT, Product::Cursor, "c-away"), Asked::Screen(format!("{} persist attach cursor-away", Product::Cursor.binary())));
    assert_eq!(attach_in(&dirs, PATIENT, Product::Cursor, "c-gone"), Asked::Ended);
    // No tmux, no Cursor Agent and nowhere to look are no way there, and nothing is asked of a program that is not the agent's.
    let only_the_agent = crate::testkit::scratch::fresh("persistent-attach-no-tmux");
    crate::testkit::stage::executable(&only_the_agent.join("cursor-agent"), "#!/bin/sh\nexit 0\n");
    assert_eq!(attach_in(&[only_the_agent], PATIENT, Product::Cursor, "c-away"), Asked::NotHere);
    let only_tmux = crate::testkit::scratch::fresh("persistent-attach-no-agent");
    crate::testkit::stage::executable(&only_tmux.join("tmux"), "#!/bin/sh\necho 'it should not have been asked' >&2\nexit 9\n");
    assert_eq!(attach_in(&[only_tmux], PATIENT, Product::Cursor, "c-away"), Asked::NotHere);
    assert_eq!(attach_in(&[], PATIENT, Product::Cursor, "c-away"), Asked::NotHere);
}
