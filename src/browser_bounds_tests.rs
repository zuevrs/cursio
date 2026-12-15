//! What a page, a person's typing or a browser that goes down can make the host and the command do or say without end: a page that goes on changing its address, a dialog
//! that is raised in a loop, an address of megabytes, a width of a million points, a command of megabytes, text that is cut inside a letter, a folder that the host keeps
//! for as long as it lives, and a host that ends before it answers. Each is bounded, or told in its own words.

use super::*;
use crate::testkit::hostile;

fn event(method: &str, session: &str) -> Event {
    Event { method: method.to_string(), params: Value::Null, session: Some(session.to_string()) }
}

fn words(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_page_that_goes_on_changing_its_address_is_not_waited_for_without_end() {
    let (tx, rx) = mpsc::channel();
    let feeding = Arc::new(AtomicBool::new(true));
    let feeder = {
        let feeding = feeding.clone();
        std::thread::spawn(move || {
            // A page that sets its address every few milliseconds: one sign after the other that it has loaded.
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
            while feeding.load(Ordering::SeqCst) && Instant::now() < until {
                if tx.send(event("Page.navigatedWithinDocument", "S1")).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        })
    };
    let began = Instant::now();
    let loaded = settle_within(&rx, "S1", Duration::from_millis(400), Duration::from_millis(200));
    let took = began.elapsed();
    feeding.store(false, Ordering::SeqCst);
    feeder.join().expect("the feeder ends");
    assert!(loaded, "it had loaded");
    assert!(took < crate::testkit::slack_for(Duration::from_secs(3)), "waited {took:?} for a page that goes on changing its address, and 400 ms was all it was to be given");
}

#[test]
fn a_page_that_loads_and_is_quiet_is_waited_for_a_little_and_one_that_never_loads_for_the_time_it_has() {
    let (tx, rx) = mpsc::channel();
    tx.send(event("Page.loadEventFired", "S1")).expect("sent");
    // What another tab says is not this one's.
    tx.send(event("Page.navigatedWithinDocument", "S2")).expect("sent");
    let began = Instant::now();
    assert!(settle_within(&rx, "S1", Duration::from_secs(20), Duration::from_millis(150)));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "it was quiet, and was waited for as long as that: {:?}", began.elapsed());
    // The network going quiet ends it at once.
    tx.send(event("Page.frameStoppedLoading", "S1")).expect("sent");
    let mut idle = event("Page.lifecycleEvent", "S1");
    idle.params = json!({"name": "networkIdle"});
    tx.send(idle).expect("sent");
    let began = Instant::now();
    assert!(settle_within(&rx, "S1", Duration::from_secs(20), Duration::from_secs(20)));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?}", began.elapsed());
    // A page that says nothing is given its time, and is not said to have loaded.
    let began = Instant::now();
    assert!(!settle_within(&rx, "S1", Duration::from_millis(200), Duration::from_millis(100)));
    assert!(began.elapsed() >= Duration::from_millis(150), "{:?}", began.elapsed());
    drop(tx);
}

#[test]
fn a_page_that_raises_a_dialog_in_a_loop_leaves_a_few_notes_and_not_a_million() {
    let mut notes = Vec::new();
    for turn in 0..100_000 {
        add_note(&mut notes, format!("an alert dialog said \"{turn}\", and was accepted"));
    }
    assert!(notes.len() <= MOST_NOTES + 1, "{} notes are kept for the next answer", notes.len());
    assert_eq!(notes[0], "an alert dialog said \"0\", and was accepted", "the first are the ones that are told");
    assert_eq!(notes.last().map(String::as_str), Some(MORE_NOTES), "and the last says that there were more");
    // As many as are let through are all kept, with nothing said of more.
    let mut few = Vec::new();
    for turn in 0..MOST_NOTES {
        add_note(&mut few, turn.to_string());
    }
    assert_eq!(few.len(), MOST_NOTES);
    assert!(few.iter().all(|note| note != MORE_NOTES));
}

#[test]
fn the_address_of_a_page_is_told_up_to_a_bound_in_a_snapshot_and_in_the_tabs() {
    let long = format!("data:text/html,{}", "x".repeat(3_000_000));
    let page = outline(&[], "A page", &long, 12_000);
    assert!(page.text.len() < 13_000, "{} bytes of a snapshot that was asked to be 12000", page.text.len());
    assert!(page.text.starts_with("page \"A page\" data:text/html,xxx"), "{}", &page.text[..60]);
    // An ordinary address, a long one among them, is told whole, on one line.
    let ordinary = format!("https://example.com/search?q={}", "a".repeat(900));
    assert_eq!(shown_address(&ordinary), ordinary);
    assert_eq!(shown_address("https://example.com/a\nb\x1b[31m"), "https://example.com/a b [31m");
    // What is cut is cut between whole clusters, with the ellipsis.
    hostile::each_cluster_at_the_cut(MOST_ADDRESS - 1, "tail", |what, line, kept| {
        assert_eq!(shown_address(line), format!("{kept}\u{2026}"), "{what} at the cut of the address");
    });
}

#[test]
fn what_an_agent_is_told_of_a_page_is_cut_between_whole_clusters() {
    for most in [12, 40, 160, 400] {
        hostile::each_cluster_at_the_cut(most - 1, "tail", |what, line, kept| {
            assert_eq!(shorten(line, most), format!("{kept}\u{2026}"), "{what} at the cut of {most}");
        });
    }
}

#[test]
fn the_text_of_a_page_is_cut_between_whole_clusters_and_the_count_is_of_what_was_left_out() {
    for max in [12, 40, 200] {
        hostile::each_cluster_at_the_cut(max, "tail", |what, line, kept| {
            let left = line.chars().count() - kept.chars().count();
            assert_eq!(
                page_text(line, max),
                format!("{kept}\n\u{2026} ({left} more characters; see them with --max)"),
                "{what} at the cut of {max} characters of the text"
            );
        });
    }
    // A text that fits is the text, with its lines.
    assert_eq!(page_text("two\nlines\there", 100), "two\nlines\there");
}

#[test]
fn the_text_of_a_page_has_none_of_the_nine_characters_that_turn_a_line_round() {
    assert_eq!(page_text("Invoice \u{202e}gpj.exe\u{202c}\u{2066} due", 100), "Invoice gpj.exe due");
    // They are not counted among the characters that are told.
    assert_eq!(page_text("ab\u{202e}cdef", 4), "abcd\n\u{2026} (2 more characters; see them with --max)");
}

#[test]
fn a_picture_of_the_whole_page_is_not_asked_for_at_the_size_that_a_page_says() {
    let huge = json!({"cssContentSize": {"width": 5_000_000.0, "height": 6_000_000.0}});
    let clip = full_clip(&huge).expect("a clip");
    assert_eq!(clip["width"], json!(MOST_SHOT), "{clip}");
    assert_eq!(clip["height"], json!(MOST_SHOT), "{clip}");
    // A page of an ordinary size is taken as it is, by either name of its size, and one that says none has no clip.
    let plain = full_clip(&json!({"contentSize": {"width": 1280.0, "height": 3000.0}})).expect("a clip");
    assert_eq!((plain["width"].as_f64(), plain["height"].as_f64()), (Some(1280.0), Some(3000.0)));
    assert_eq!(full_clip(&json!({"cssContentSize": {}})).map(|clip| clip["width"].as_f64()), Some(Some(1280.0)));
    assert!(full_clip(&json!({})).is_none());
}

#[test]
fn a_host_that_ends_before_it_answers_is_told_so_and_not_as_a_garbled_answer() {
    for nothing in ["", "  \n", "\n"] {
        let said = crate::io_words::why(&answer_of(nothing).expect_err("no answer"));
        assert!(said.contains("ended") && !said.contains("garbled"), "{nothing:?} is said as {said:?}");
    }
    // What was said is what comes back, and a line that is not an answer is a garbled one.
    let answer = answer_of("{\"ok\":true,\"text\":\"here\"}\n").expect("an answer");
    assert!(answer.ok && answer.text == "here");
    let said = crate::io_words::why(&answer_of("not json").expect_err("garbled"));
    assert!(said.starts_with("a garbled answer"), "{said}");
}

#[test]
fn a_command_that_the_host_would_not_read_to_its_end_is_told_to_be_too_long_where_it_is_sent() {
    let long = Cmd::Eval { js: "x".repeat(MOST_COMMAND) };
    let said = crate::io_words::why(&command_line(&long).expect_err("too long"));
    assert!(said.contains("too long"), "{said}");
    // A command of the size that the host reads is one line, and what the host reads back is the command.
    let cmd = Cmd::Type { target: 3, text: "a \"quoted\"\nline".to_string(), enter: true, append: false };
    let line = command_line(&cmd).expect("a line");
    assert!(line.ends_with(b"\n") && !line[..line.len() - 1].contains(&b'\n'));
    assert_eq!(serde_json::from_slice::<Cmd>(&line).expect("the command"), cmd);
    assert!(command_line(&Cmd::Eval { js: "x".repeat(MOST_COMMAND / 2) }).is_ok());
}

#[test]
fn a_profile_with_no_name_is_refused_and_does_not_make_the_folder_of_all_the_browsers_the_profile() {
    for none in ["", "  ", "\t"] {
        assert_eq!(plan(&words(&["--profile", none, "status"])).expect_err("no name"), "--profile wants a name", "{none:?}");
    }
    assert_eq!(plan(&words(&["-p", "", "status"])).expect_err("no name"), "--profile wants a name");
    assert_eq!(plan(&words(&["--profile", "work", "status"])).expect("planned").profile, "work");
    assert_eq!(plan(&words(&["status"])).expect("planned").profile, DEFAULT_PROFILE);
}

#[test]
fn a_wait_with_nothing_to_wait_for_says_how_long_it_waited_and_not_how_long_it_was_asked_to() {
    assert_eq!(plain_wait(5), (Duration::from_secs(5), "waited 5 seconds".to_string()));
    assert_eq!(plain_wait(3600), (Duration::from_secs(60), "waited 60 seconds".to_string()));
    assert_eq!(plain_wait(u64::MAX).1, "waited 60 seconds");
}

#[test]
fn a_wait_of_one_second_says_second_and_none_says_seconds() {
    assert_eq!(plain_wait(1).1, "waited 1 second");
    assert_eq!(plain_wait(0).1, "waited 0 seconds");
    assert_eq!(ran_out_words(Some("Done"), None, false, true, 1), "\"Done\" did not appear after 1 second");
    assert_eq!(ran_out_words(None, None, true, true, 1), "not there after 1 second");
}

#[test]
fn a_wait_that_ran_out_says_which_of_its_two_conditions_did_not_come_true() {
    assert_eq!(ran_out_words(Some("Done"), None, false, true, 30), "\"Done\" did not appear after 30 seconds");
    assert_eq!(ran_out_words(None, Some("Loading"), true, false, 5), "\"Loading\" did not go away after 5 seconds");
    assert_eq!(
        ran_out_words(Some("Done"), Some("Loading"), false, false, 2),
        "\"Done\" did not appear and \"Loading\" did not go away after 2 seconds"
    );
    // The half that came true is not blamed.
    assert_eq!(ran_out_words(Some("Done"), Some("Loading"), true, false, 2), "\"Loading\" did not go away after 2 seconds");
    let long = "x".repeat(200);
    assert!(ran_out_words(Some(&long), None, false, true, 1).len() < 100, "a long text is cut");
}

#[test]
fn the_host_does_not_stay_in_the_folder_that_the_command_was_run_in() {
    // The host stays after the command is over. A process that is in a folder keeps a Windows from taking that folder away (the checkout of a Task that is archived)
    // for as long as the host lives, so it starts in the folder of its own profile.
    let folder = std::env::temp_dir().join("cursio-browser-host-folder");
    let command = host_command(PathBuf::from("cursio"), "work", 30.0, true, &folder);
    assert_eq!(command.get_current_dir(), Some(folder.as_path()));
    let args: Vec<String> = command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect();
    assert_eq!(args, ["browser", "--host", "--profile", "work", "--idle", "30", "--headed"]);
    let quiet = host_command(PathBuf::from("cursio"), "default", 1.5, false, &folder);
    assert_eq!(quiet.get_args().count(), 6, "no `--headed` unless it was asked for");
}

#[cfg(windows)]
#[test]
fn a_picture_that_cannot_replace_a_file_that_another_program_has_open_says_that() {
    use std::os::windows::fs::OpenOptionsExt;
    // A viewer that has the last picture open and lets nothing else touch it: the file cannot be taken away, and "it is there already" would be no answer to a person who
    // asked for it to be replaced.
    let place = crate::testkit::scratch::Scratch::new("browser-shot-held");
    let path = place.create().join("page.png");
    std::fs::write(&path, b"old").expect("a file");
    let _held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).expect("held open");
    let said = save_shot_within(Some(path.to_str().expect("a path of words")), place.path(), crate::os_fs::effective_user(), 1, b"png", 10_000)
        .expect_err("it cannot be written");
    assert!(said.ends_with("another program is using it"), "{said}");
}
