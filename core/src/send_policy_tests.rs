//! The one policy of a message that may not have reached its agent, as data: where a message stands (`Standing`) and what is offered for it, which is settled by the rows of the Thread that are
//! counted and never by what any message says, and what stops a message from being said again in a Thread that is not the one it was said in. No window and no disk are used.

use super::*;
use std::collections::HashSet;

fn pending(standing: Standing, rows_before: usize) -> Pending {
    Pending { standing, rows_before }
}

fn shown(users: usize, ended: usize) -> Shown {
    Shown { users, ended }
}

fn who() -> Who {
    Who { host: String::new(), project: "/work/app".into(), agent: "claude".into(), account: "work".into(), session: Some("s1".into()) }
}

fn facts() -> Facts {
    Facts { up: true, asking: false, budget_stops: false }
}

fn nothing_is_there(_: &str) -> Option<(u64, u64)> {
    None
}

#[test]
fn what_the_server_read_is_not_what_the_agent_took_and_what_it_took_is_not_what_it_finished() {
    use Standing::*;
    // The line's word moves a message that was on its way and nothing else.
    assert_eq!(Sending.heard(), Accepted);
    assert_eq!(Sending.never_left(), NotSent);
    assert_eq!(Sending.unsure(), Unknown);
    for standing in [Accepted, NotSent, Taken, Finished, Unknown] {
        assert_eq!((standing.heard(), standing.never_left(), standing.unsure()), (standing, standing, standing), "{standing:?} is where the line left it");
    }
    // An acknowledgement of the line puts a message at `Accepted`, and the same Thread with no new row leaves it there: it is not taken, and still less finished.
    assert_eq!(settled(&[pending(Accepted, 3)], shown(3, 3)), vec![Accepted], "no new row: the agent was not seen to take it up, and an old turn's end is no end of this one");
    assert_eq!(settled(&[pending(Accepted, 3)], shown(4, 3)), vec![Taken], "a new row: it was taken up, and no turn ended after it");
    assert_eq!(settled(&[pending(Accepted, 3)], shown(4, 4)), vec![Finished], "a turn ended after its row: it is finished");
}

#[test]
fn a_message_that_never_left_is_left_as_it_is_whatever_the_rows_say() {
    assert_eq!(settled(&[pending(Standing::NotSent, 0)], shown(9, 9)), vec![Standing::NotSent]);
    // And it takes no row from the messages after it: the row that is shown is theirs.
    assert_eq!(settled(&[pending(Standing::NotSent, 0), pending(Standing::Accepted, 0)], shown(1, 0)), vec![Standing::NotSent, Standing::Taken]);
}

#[test]
fn two_messages_of_the_same_words_are_settled_by_their_order_and_never_by_their_words() {
    // `Pending` holds no words at all: the count is the only witness. One row after both were handed over is the first one's.
    let both = [pending(Standing::Sending, 2), pending(Standing::Sending, 2)];
    assert_eq!(settled(&both, shown(2, 0)), vec![Standing::Sending, Standing::Sending], "no row yet");
    assert_eq!(settled(&both, shown(3, 0)), vec![Standing::Taken, Standing::Sending], "one row: the first");
    assert_eq!(settled(&both, shown(4, 0)), vec![Standing::Taken, Standing::Taken], "two rows: both");
    assert_eq!(settled(&both, shown(4, 3)), vec![Standing::Finished, Standing::Taken], "a turn ended after the first row only");
    assert_eq!(settled(&both, shown(9, 9)), vec![Standing::Finished, Standing::Finished], "more rows than messages: nothing more to say of two");
}

#[test]
fn a_message_that_may_not_have_gone_holds_back_what_came_after_it_when_the_rows_do_not_cover_both() {
    use Standing::*;
    // The line broke between them: of the one row that is shown, either message may be the one that arrived. Nothing is settled past the doubt, and nothing is dropped.
    assert_eq!(settled(&[pending(Unknown, 5), pending(Accepted, 5)], shown(6, 0)), vec![Unknown, Accepted]);
    // The doubt that stands AFTER what was read does not hold the read one back: the line carries them in order.
    assert_eq!(settled(&[pending(Accepted, 5), pending(Unknown, 5)], shown(6, 0)), vec![Taken, Unknown]);
    // The rows of both: both arrived, the doubtful one too.
    assert_eq!(settled(&[pending(Unknown, 5), pending(Accepted, 5)], shown(7, 0)), vec![Taken, Taken]);
    // A single doubtful message whose row is there arrived after all.
    assert_eq!(settled(&[pending(Unknown, 5)], shown(6, 0)), vec![Taken]);
    assert_eq!(settled(&[pending(Unknown, 5)], shown(5, 0)), vec![Unknown], "and with no row it stays doubtful");
}

#[test]
fn rows_that_the_thread_lost_never_make_a_message_arrive() {
    // A Thread that was compacted or told again with fewer rows shows fewer than were shown when the message was handed over: no new row, nothing taken.
    assert_eq!(settled(&[pending(Standing::Accepted, 8)], shown(2, 0)), vec![Standing::Accepted]);
    assert_eq!(settled(&[], shown(2, 0)), Vec::<Standing>::new());
}

#[test]
fn what_a_window_that_ended_leaves_open_is_unknown_and_what_was_certain_stays() {
    use Standing::*;
    assert_eq!([Sending, Accepted, Unknown, NotSent, Taken, Finished].map(Standing::after_a_restart), [Unknown, Unknown, Unknown, NotSent, Taken, Finished]);
    assert!([Sending, Accepted, Unknown].iter().all(|standing| standing.is_open()));
    assert!([NotSent, Taken, Finished].iter().all(|standing| !standing.is_open()));
    assert!([Taken, Finished].iter().all(|standing| standing.is_taken()) && ![Sending, Accepted, NotSent, Unknown].iter().any(|standing| standing.is_taken()));
}

#[test]
fn one_policy_answers_for_every_road_and_offers_only_where_the_person_may_have_lost_something() {
    use Standing::*;
    let roads = [Origin::Typed, Origin::Spoken, Origin::Assistant, Origin::Reply];
    for standing in [Sending, NotSent, Accepted, Taken, Finished, Unknown] {
        let answers: Vec<Option<Offer>> = roads.iter().map(|road| offer(*road, standing)).collect();
        assert!(answers.windows(2).all(|pair| pair[0] == pair[1]), "{standing:?}: the road changes nothing of what is offered: {answers:?}");
    }
    assert_eq!(offer(Origin::Typed, NotSent), Some(Offer { again: Again::Plain }), "it cannot be said twice if it never left");
    assert_eq!(offer(Origin::Spoken, Unknown), Some(Offer { again: Again::Warned }), "it may be said twice if the agent has it");
    for standing in [Sending, Accepted, Taken, Finished] {
        assert_eq!(offer(Origin::Typed, standing), None, "{standing:?}: nothing is lost that is on its way, read, or taken up");
    }
    // The one thing that a road does decide: whether the Up arrow of the field finds it.
    assert!(Origin::Typed.is_in_the_arrow() && !Origin::Spoken.is_in_the_arrow() && !Origin::Assistant.is_in_the_arrow() && !Origin::Reply.is_in_the_arrow());
}

#[test]
fn a_thread_is_the_thread_a_message_was_said_in_by_its_computer_folder_agent_account_and_conversation() {
    let was = who();
    assert_eq!(was.moved_to(&was), None);
    let cases: [(&str, Box<dyn Fn(&mut Who)>, Moved); 5] = [
        ("computer", Box::new(|who| who.host = "studio".into()), Moved::Computer),
        ("folder", Box::new(|who| who.project = "/work/other".into()), Moved::Folder),
        ("agent", Box::new(|who| who.agent = "codex".into()), Moved::Agent),
        ("account", Box::new(|who| who.account = "home".into()), Moved::Account),
        ("conversation", Box::new(|who| who.session = Some("s2".into())), Moved::Conversation),
    ];
    for (name, change, moved) in cases {
        let mut now = who();
        change(&mut now);
        assert_eq!(was.moved_to(&now), Some(moved), "{name}");
    }
    // The hardest comes first when several moved.
    let mut now = who();
    now.host = "studio".into();
    now.account = "home".into();
    assert_eq!(was.moved_to(&now), Some(Moved::Computer));
}

#[test]
fn an_agent_that_tells_no_account_has_none_to_tell_apart() {
    let was = who();
    let mut nameless = who();
    nameless.account = String::new();
    assert_eq!(was.moved_to(&nameless), None, "the agent has not told its account (yet): no other account is named");
    assert_eq!(nameless.moved_to(&was), None);
    let mut home = who();
    home.account = "home".into();
    assert_eq!(was.moved_to(&home), Some(Moved::Account), "two names that differ are two accounts");
}

#[test]
fn a_message_said_before_the_conversation_had_a_name_belongs_to_it_and_a_named_one_does_not_belong_to_a_thread_with_no_name() {
    let early = Who { session: None, ..who() };
    assert_eq!(early.moved_to(&who()), None, "the agent named its conversation after the message was said");
    let mut unnamed = who();
    unnamed.session = None;
    assert_eq!(who().moved_to(&unnamed), Some(Moved::Conversation), "a Thread that names none now is not known to be the conversation it was said in");
}

#[test]
fn a_message_is_said_again_only_in_the_thread_it_was_said_in_as_that_thread_is_found_at_the_press() {
    let was = who();
    let ok = |now: &Who, facts: Facts| may_say_again(&was, now, facts, &[], nothing_is_there);
    assert_eq!(ok(&was, facts()), Ok(()));
    // Another account, folder, computer, agent or conversation: refused before anything else is asked, whatever else is wrong too.
    let mut elsewhere = who();
    elsewhere.account = "home".into();
    assert_eq!(ok(&elsewhere, Facts { asking: true, ..facts() }), Err(Refusal::Moved(Moved::Account)));
    // The Thread's own state, in the order that it is asked: a question that waits, then the budget, then an agent that is not up.
    assert_eq!(ok(&was, Facts { asking: true, budget_stops: true, up: false }), Err(Refusal::Asking));
    assert_eq!(ok(&was, Facts { asking: false, budget_stops: true, up: false }), Err(Refusal::Budget));
    assert_eq!(ok(&was, Facts { up: false, ..facts() }), Err(Refusal::NotUp));
}

#[test]
fn a_file_that_is_gone_or_is_not_the_one_that_went_stops_the_message_and_one_of_unknown_identity_does_not() {
    let kept = |path: &str, size: u64, modified: u64| KeptFile { path: path.into(), size, modified };
    let at = |path: &str| match path {
        "/w/same.png" => Some((10, 100)),
        "/w/grown.png" => Some((99, 100)),
        "/w/touched.png" => Some((10, 555)),
        _ => None,
    };
    assert_eq!(files_problem(&[kept("/w/same.png", 10, 100)], at), None);
    assert_eq!(files_problem(&[kept("/w/gone.png", 10, 100)], at), Some(FileProblem::Missing("/w/gone.png".into())));
    assert_eq!(files_problem(&[kept("/w/grown.png", 10, 100)], at), Some(FileProblem::Changed("/w/grown.png".into())), "its size is another");
    assert_eq!(files_problem(&[kept("/w/touched.png", 10, 100)], at), Some(FileProblem::Changed("/w/touched.png".into())), "it was written to since");
    assert_eq!(files_problem(&[kept("/w/same.png", 0, 0)], at), None, "a file whose identity was not known is there or it is not");
    assert_eq!(files_problem(&[kept("/w/same.png", 10, 100), kept("/w/gone.png", 1, 1)], at), Some(FileProblem::Missing("/w/gone.png".into())), "the first that is wrong is told");
    // The same through the one question of the press.
    let was = who();
    assert_eq!(may_say_again(&was, &was, facts(), &[kept("/w/gone.png", 1, 1)], at), Err(Refusal::File(FileProblem::Missing("/w/gone.png".into()))));
}

#[test]
fn words_come_back_to_the_thread_they_were_written_in_even_when_its_conversation_is_another_and_to_no_other() {
    let was = who();
    assert_eq!(may_put_back(&was, &was), Ok(()));
    let mut again = who();
    again.session = Some("s9".into());
    assert_eq!(may_put_back(&was, &again), Ok(()), "the words are the person's own, and the person may mean them for the new conversation");
    for (mut now, moved) in [(who(), Moved::Computer), (who(), Moved::Folder), (who(), Moved::Agent), (who(), Moved::Account)] {
        match moved {
            Moved::Computer => now.host = "studio".into(),
            Moved::Folder => now.project = "/elsewhere".into(),
            Moved::Agent => now.agent = "codex".into(),
            _ => now.account = "home".into(),
        }
        assert_eq!(may_put_back(&was, &now), Err(moved));
    }
}

#[test]
fn an_attempt_is_named_by_an_id_that_no_words_make_and_no_other_attempt_has() {
    let ids: Vec<String> = (0..2000).map(|_| new_id()).collect();
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len(), "every attempt has an id of its own");
    assert!(ids.iter().all(|id| id.len() >= 18 && id.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-')), "plain letters and digits, safe to keep in a file name or a key: {:?}", &ids[..2]);
}

#[test]
fn a_standing_and_an_origin_are_written_in_plain_words_that_a_later_build_reads() {
    assert_eq!(serde_json::to_string(&Standing::NotSent).unwrap(), "\"not_sent\"");
    assert_eq!(serde_json::to_string(&Origin::Assistant).unwrap(), "\"assistant\"");
    assert_eq!(serde_json::to_string(&Origin::Reply).unwrap(), "\"reply\"");
    assert_eq!(serde_json::from_str::<Standing>("\"unknown\"").unwrap(), Standing::Unknown);
    // A Who written before the conversation was named has no session at all.
    let old: Who = serde_json::from_str(r#"{"host":"","project":"/p","agent":"a","account":""}"#).unwrap();
    assert_eq!(old.session, None);
}

#[test]
fn commands_and_shell_lines_may_show_no_row() {
    for words in ["/compact", "  /model fast", "!ls", "# remember this"] {
        assert!(may_show_no_row(words), "{words}");
    }
    for words in ["fix the build", "a /path in the middle", ""] {
        assert!(!may_show_no_row(words), "{words}");
    }
}

/// A folder of a Windows laptop with what a name there may have in it: a space, letters of another script and a number sign. It is text here, which no place is made or asked of, so a system that is not Windows
/// reads it the same way and these tests are asked there too.
const WINDOWS_FOLDER: &str = r"C:\Users\Анна Петрова\проект №1";

#[test]
fn a_folder_is_the_one_a_message_was_said_in_by_the_way_it_was_spelled_and_no_file_is_asked_of_the_disk_for_another() {
    let was = Who { project: WINDOWS_FOLDER.into(), ..who() };
    assert_eq!(was.moved_to(&was.clone()), None, "the same spelling is the same folder");
    let others = [
        ("another drive", WINDOWS_FOLDER.replacen("C:", "E:", 1)),
        ("another case", WINDOWS_FOLDER.to_lowercase()),
        ("the other separator", WINDOWS_FOLDER.replace('\\', "/")),
        ("a separator at the end", format!("{WINDOWS_FOLDER}\\")),
        ("another folder in the same parent", r"C:\Users\Анна Петрова\проект №2".to_string()),
        ("the verbatim spelling", format!(r"\\?\{WINDOWS_FOLDER}")),
        ("a share", r"\\server\share\проект №1".to_string()),
        ("a share in the verbatim spelling", r"\\?\UNC\server\share\проект №1".to_string()),
        ("a folder that is not a place", String::new()),
    ];
    let asked = std::cell::Cell::new(0);
    let at = |_: &str| {
        asked.set(asked.get() + 1);
        None
    };
    let files = [KeptFile { path: format!(r"{WINDOWS_FOLDER}\снимок экрана.png"), size: 10, modified: 100 }];
    for (name, other) in others {
        let now = Who { project: other.clone(), ..was.clone() };
        assert_eq!(was.moved_to(&now), Some(Moved::Folder), "{name} ({other})");
        assert_eq!(may_put_back(&was, &now), Err(Moved::Folder), "{name}: the words are not put into the field of the Thread of another folder");
        assert_eq!(may_say_again(&was, &now, facts(), &files, at), Err(Refusal::Moved(Moved::Folder)), "{name}: nor said again there");
    }
    assert_eq!(asked.get(), 0, "no file of a message that was said in another folder is asked of the disk, so a share is never reached for it");
    // The computer is the first thing that tells, whatever the spelling of the folder is.
    let elsewhere = Who { host: "studio".into(), project: WINDOWS_FOLDER.to_lowercase(), ..was.clone() };
    assert_eq!(was.moved_to(&elsewhere), Some(Moved::Computer));
}

#[test]
fn the_path_that_a_record_holds_goes_to_the_disk_as_it_was_written() {
    let path = format!(r"{WINDOWS_FOLDER}\снимок экрана 2026-12-17 в 07.30 (1).png");
    let files = [KeptFile { path: path.clone(), size: 10, modified: 100 }];
    let asked = std::cell::RefCell::new(Vec::new());
    let at = |spelled: &str| {
        asked.borrow_mut().push(spelled.to_string());
        Some((10, 100))
    };
    assert_eq!(files_problem(&files, at), None);
    assert_eq!(*asked.borrow(), [path], "no case, separator or letter is changed on the way");
}
