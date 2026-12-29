use super::*;
use crate::testkit::scratch::Scratch;

fn record(way: Way, marks: &[(Stage, u64)]) -> Record {
    let mut clock = Clock::press(way, "claude", 1_000_000);
    for &(stage, ms) in marks {
        clock.mark(stage, ms);
    }
    clock.finish()
}

#[test]
fn every_stage_has_one_word_and_that_word_is_what_the_file_says() {
    for stage in Stage::ALL {
        assert_eq!(serde_json::to_string(&stage).unwrap(), format!("\"{}\"", stage.word()), "{stage:?}");
        assert!(!stage.label().is_empty());
    }
    let mut words: Vec<_> = Stage::ALL.iter().map(|stage| stage.word()).collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), Stage::ALL.len(), "two stages have one word");
    let mut sorted = Stage::ALL;
    sorted.sort();
    assert_eq!(sorted, Stage::ALL, "ALL is the order a start goes through the stages");
    for way in [Way::ToThread, Way::ToTerminal, Way::NewThread] {
        assert_eq!(serde_json::to_string(&way).unwrap(), format!("\"{}\"", way.word()));
    }
}

#[test]
fn a_clock_keeps_the_first_time_of_a_stage_and_puts_the_marks_in_the_order_of_time() {
    let mut clock = Clock::press(Way::ToThread, "codex", 5_000);
    assert!(clock.mark(Stage::ComposerReady, 900));
    assert!(clock.mark(Stage::ShellUp, 300));
    assert!(clock.mark(Stage::Decided, 3));
    assert!(!clock.mark(Stage::ShellUp, 800), "a second time of a stage says nothing new");
    // Two stages in the same millisecond keep the order of the start.
    assert!(clock.mark(Stage::OldEnded, 3));
    let record = clock.finish();
    let order: Vec<_> = record.marks.iter().map(|mark| (mark.stage, mark.ms)).collect();
    assert_eq!(
        order,
        [(Stage::Press, 0), (Stage::Decided, 3), (Stage::OldEnded, 3), (Stage::ShellUp, 300), (Stage::ComposerReady, 900)]
    );
    assert!(record.done, "the composer is what a Thread's start ends in");
    assert_eq!(record.total(), 900);
}

#[test]
fn a_start_is_done_by_the_stage_that_its_way_waits_for() {
    let thread = record(Way::NewThread, &[(Stage::ShellUp, 40), (Stage::FirstRow, 90)]);
    assert!(!thread.done, "a first row is not a composer that can be used");
    let screen = record(Way::ToTerminal, &[(Stage::ShellUp, 40), (Stage::TuiFirstScreen, 700)]);
    assert!(screen.done);
    let not_yet = record(Way::ToTerminal, &[(Stage::ShellUp, 40)]);
    assert!(!not_yet.done);
    assert_eq!(Stage::last_for(Way::ToThread), Stage::ComposerReady);
}

#[test]
fn what_another_program_noted_is_a_time_of_the_start_unless_it_is_older_than_the_press() {
    let mut clock = Clock::press(Way::ToThread, "claude", 10_000);
    assert!(clock.external(Stage::ShellUp, 10_250));
    assert!(clock.external(Stage::LineTyped, 9_950), "the clocks of two programs differ by a few milliseconds");
    assert!(!clock.external(Stage::AcpStarted, 9_000), "a note from before the press is of an earlier start of the pane");
    let record = clock.finish();
    assert_eq!(record.ms_of(Stage::ShellUp), Some(250));
    assert_eq!(record.ms_of(Stage::LineTyped), Some(0));
    assert_eq!(record.ms_of(Stage::AcpStarted), None);
}

#[test]
fn the_composer_that_another_program_noted_never_ends_a_start_that_the_window_gave_up_on() {
    // `cursio acp` notes that its engine takes a prompt, for a Thread that no window watches (fix209): a start that the window gave up on is
    // not made `done` by that, and only the window's own look at the composer ends one.
    for way in [Way::NewThread, Way::ToThread] {
        let mut gave_up = Clock::press(way, "omp", 10_000);
        assert!(gave_up.external(Stage::Hello, 10_300), "hello is a time of the start");
        assert!(gave_up.external(Stage::Ready, 12_000), "so is the agent's ready");
        assert!(!gave_up.external(Stage::ComposerReady, 12_000), "the composer is what the window saw, not what a program said");
        assert!(!gave_up.has(Stage::ComposerReady));
        let record = gave_up.finish();
        assert!(!record.done, "{way:?}: the start that was given up on stays not finished");
        assert_eq!((record.ms_of(Stage::Hello), record.ms_of(Stage::Ready)), (Some(300), Some(2_000)));

        let mut saw = Clock::press(way, "omp", 10_000);
        assert!(saw.external(Stage::Ready, 12_000));
        assert!(saw.mark(Stage::ComposerReady, 2_040));
        assert!(saw.finish().done, "{way:?}: the window's own mark ends it");
    }
}

#[test]
fn what_cursio_acp_noted_of_the_first_message_is_never_a_mark_of_a_start() {
    // A Thread that begins with a message (a task, a start prompt) notes `user_said` in the very moment the agent is ready, before the window's next look takes the
    // notes: the record must still end at the composer, so its total and the doctor's table do not move by what came after the start.
    for way in [Way::NewThread, Way::ToThread] {
        let mut clock = Clock::press(way, "claude", 10_000);
        assert!(clock.external(Stage::Ready, 12_000));
        for stage in [Stage::UserSaid, Stage::PromptSent, Stage::FirstReply] {
            assert!(stage.is_of_the_first_message());
            assert!(!clock.external(stage, 12_005), "{way:?}: {stage:?} is not a stage of the start");
        }
        assert!(clock.mark(Stage::ComposerReady, 2_040));
        let record = clock.finish();
        assert_eq!(record.marks.last().map(|mark| mark.stage), Some(Stage::ComposerReady), "{way:?}: {:?}", record.marks);
        assert_eq!(record.total(), 2_040);
    }
    // Every other stage is a stage of a start, and the pane's notes still hold the three words for whoever times the first words.
    assert_eq!(Stage::ALL.iter().filter(|stage| stage.is_of_the_first_message()).count(), 3);
    let home = Scratch::new("timeline_first_words");
    note_in(&home, 8, &[(Stage::Ready, 9_000), (Stage::UserSaid, 9_050), (Stage::PromptSent, 9_400), (Stage::FirstReply, 10_700)], None).unwrap();
    assert_eq!(last_note_in(&home, 8), Some((Stage::FirstReply, 10_700)), "`agent explain` says how far the first message has come");
    assert_eq!(take_in(&home, 8).stages.len(), 4);
}

#[test]
fn the_last_note_of_a_pane_is_what_a_helper_without_a_window_says_of_its_start() {
    let home = Scratch::new("timeline_last_note");
    assert_eq!(last_note_in(&home, 4), None, "no file, no stage");
    note_in(&home, 4, &[(Stage::AcpStarted, 7_000), (Stage::Hello, 7_040)], Some("direct")).unwrap();
    assert_eq!(last_note_in(&home, 4), Some((Stage::Hello, 7_040)), "a line that says how the adapter began is no stage");
    note_in(&home, 4, &[(Stage::Ready, 9_100), (Stage::ComposerReady, 9_100)], None).unwrap();
    assert_eq!(last_note_in(&home, 4), Some((Stage::ComposerReady, 9_100)), "of two at one time the later stage of the start");
    assert_eq!(last_note_in(&home, 5), None, "another pane's notes are another file");
    // Written out of order, the later time wins: the file is read for it and stays for the window's own `take`.
    note_in(&home, 6, &[(Stage::Hello, 5_000), (Stage::AcpStarted, 4_000), (Stage::Initialized, 5_000)], None).unwrap();
    assert_eq!(last_note_in(&home, 6), Some((Stage::Initialized, 5_000)));
    assert_eq!(take_in(&home, 6).stages.len(), 3, "looking at the notes took none of them away");
    assert_eq!(last_note_in(&home, 6), None, "and the window's take still empties the file");
    assert_eq!(Stage::from_word("composer_ready"), Some(Stage::ComposerReady));
    assert_eq!(Stage::from_word("warmed_up"), None);
    for stage in Stage::ALL {
        assert_eq!(Stage::from_word(stage.word()), Some(stage));
    }
}

#[test]
fn the_steps_say_how_long_each_stage_took() {
    let record = record(Way::ToThread, &[(Stage::ShellUp, 1500), (Stage::AcpStarted, 1700), (Stage::Initialized, 3700), (Stage::ComposerReady, 3800)]);
    let steps: Vec<_> = record.steps().into_iter().map(|(stage, since, took)| (stage.word(), since, took)).collect();
    assert_eq!(
        steps,
        [("press", 0, 0), ("shell_up", 1500, 1500), ("acp_started", 1700, 200), ("initialized", 3700, 2000), ("composer_ready", 3800, 100)]
    );
}

#[test]
fn the_file_keeps_the_last_fifty_and_lets_go_of_a_line_it_cannot_read() {
    let home = Scratch::new("timeline_keep");
    let file = home.join("switch-timeline.jsonl");
    for number in 0..(KEPT as u64 + 7) {
        let mut one = record(Way::ToThread, &[(Stage::ComposerReady, number)]);
        one.at = number;
        keep_in(&file, &one).unwrap();
    }
    let mut text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), KEPT);
    let all = read_in(&file);
    assert_eq!(all.first().unwrap().at, 7, "the oldest seven are gone");
    assert_eq!(all.last().unwrap().at, KEPT as u64 + 6);
    // A line that is no record is let go at the next write, and reading skips it.
    text.push_str("{\"half\": \n");
    std::fs::write(&file, &text).unwrap();
    assert_eq!(read_in(&file).len(), KEPT);
    keep_in(&file, &record(Way::NewThread, &[])).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap().lines().count(), KEPT);
    let newest = last_in(&file, 3);
    assert_eq!(newest.len(), 3);
    assert_eq!(newest[0].way, Way::NewThread, "the newest is first");
}

#[test]
fn the_file_is_private_and_holds_no_words_of_a_conversation_or_a_path() {
    let home = Scratch::new("timeline_private");
    let file = home.join("switch-timeline.jsonl");
    keep_in(&file, &record(Way::ToThread, &[(Stage::ShellUp, 12)])).unwrap();
    // The mode of a file is a Unix's; what the file says is the same on every system.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains('/'), "a path: {text}");
    assert_eq!(text.lines().count(), 1);
    let value: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["agent", "at", "done", "how", "marks", "way"]);
}

#[test]
fn the_doctors_table_has_the_stage_the_milliseconds_since_the_press_and_the_milliseconds_it_took() {
    let mut clock = Clock::press(Way::ToThread, "codex", 1_000);
    clock.started_as("npx");
    clock.mark(Stage::ShellUp, 1500);
    clock.mark(Stage::AdapterSpawned, 1800);
    clock.mark(Stage::Initialized, 3800);
    clock.mark(Stage::ComposerReady, 3900);
    let text = table(&[clock.finish()]);
    assert!(text.starts_with("to Thread, codex, adapter npx: 3900 ms\n"), "{text}");
    assert!(text.contains("stage") && text.contains("since press") && text.contains("took"), "{text}");
    let line = text.lines().find(|line| line.contains("adapter answered initialize")).unwrap();
    assert!(line.contains("3800 ms") && line.contains("2000 ms"), "{line}");
    assert!(table(&[]).contains("no Thread has been started here yet"));
    let open = table(&[record(Way::ToTerminal, &[(Stage::ShellUp, 3)])]);
    assert!(open.contains("not finished"), "{open}");
}

#[test]
fn a_panes_notes_are_taken_once_and_the_file_goes() {
    let home = Scratch::new("timeline_notes");
    let dir = home.join("switch-marks");
    note_in(&dir, 7, &[(Stage::ShellUp, 1_250), (Stage::LineTyped, 1_260)], None).unwrap();
    note_in(&dir, 7, &[(Stage::AcpStarted, 1_400)], None).unwrap();
    note_in(&dir, 7, &[], Some("npx")).unwrap();
    note_in(&dir, 8, &[(Stage::ShellUp, 9)], None).unwrap();
    let taken = take_in(&dir, 7);
    assert_eq!(taken.stages, [(Stage::ShellUp, 1_250), (Stage::LineTyped, 1_260), (Stage::AcpStarted, 1_400)]);
    assert_eq!(taken.how.as_deref(), Some("npx"));
    assert_eq!(take_in(&dir, 7), Taken::default(), "taken once");
    assert!(!dir.join("7.jsonl").exists());
    assert_eq!(take_in(&dir, 8).stages, [(Stage::ShellUp, 9)], "the other pane's notes are its own");
    assert_eq!(take_in(&dir, 99), Taken::default());
}

#[test]
fn a_panes_notes_have_a_bound_and_junk_in_the_file_is_let_go() {
    let home = Scratch::new("timeline_notes_bound");
    let dir = home.join("switch-marks");
    for at in 0..(MOST_NOTES as u64 + 20) {
        note_in(&dir, 3, &[(Stage::FirstUpdate, at)], None).unwrap();
    }
    let mut file = std::fs::read_to_string(dir.join("3.jsonl")).unwrap();
    assert_eq!(file.lines().count(), MOST_NOTES);
    file.push_str("not json\n{\"stage\":\"no_such_stage\",\"at\":1}\n");
    std::fs::write(dir.join("3.jsonl"), file).unwrap();
    let taken = take_in(&dir, 3).stages;
    assert_eq!(taken.len(), MOST_NOTES, "the two bad lines are skipped");
    assert_eq!(taken.first().unwrap().1, 20, "the oldest are the ones that went");
}

#[test]
fn the_notes_of_a_pane_that_nobody_took_are_taken_away_after_an_hour() {
    let home = Scratch::new("timeline_notes_old");
    let dir = home.join("switch-marks");
    note_in(&dir, 1, &[(Stage::ShellUp, 5)], None).unwrap();
    // Nothing is old enough yet: a new note for another pane leaves it.
    note_in(&dir, 2, &[(Stage::ShellUp, 6)], None).unwrap();
    assert!(dir.join("1.jsonl").exists());
    std::thread::sleep(Duration::from_millis(5));
    forget_old(&dir, Duration::from_millis(1));
    assert!(!dir.join("1.jsonl").exists() && !dir.join("2.jsonl").exists());
}

#[test]
fn the_doctors_table_names_the_field_that_took_words_before_the_agent_was_ready() {
    // build81_thread_ready_start, b2: the table of a Thread that opens ready says when the field came and, later, when the agent did.
    let mut clock = Clock::press(Way::NewThread, "claude", 1_000);
    clock.mark(Stage::FieldReady, 40);
    clock.mark(Stage::ComposerReady, 3900);
    let text = table(&[clock.finish()]);
    let line = text.lines().find(|line| line.contains("field ready")).expect(&text);
    assert!(line.contains("40 ms"), "{line}");
    assert!(text.find("field ready") < text.find("composer ready"), "{text}");
}
