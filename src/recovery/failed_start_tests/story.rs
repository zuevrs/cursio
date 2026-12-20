//! A build whose starts fail, told on the computer of `failed_start_tests`: the record that each start leaves, the offer that the third one makes, and what each choice of the person comes to. Every process of the
//! story is a number in the test's own table: one that "fails" has ended before a window of it worked, and one that "works" has stood for the time that makes a window count.

use super::*;
use crate::launch_record::{FAILED_STARTS, Offer};

/// The starts of `version` by the processes `pids`, one after the other: each is counted and goes on, and each ends before a window of it worked.
fn fail(c: &Computer, table: &Table, version: &str, pids: &[Pid]) {
    for &pid in pids {
        assert!(matches!(c.begin(version, pid, |other| table.runs(other)), Begin::Normal), "the start by {pid} goes on, and is counted where a start is");
        table.begin(pid);
        table.end(pid);
    }
}

/// The offer that the start of `version` by the process `pid` makes.
fn offered(c: &Computer, table: &Table, version: &str, pid: Pid) -> Offer {
    match c.begin(version, pid, |other| table.runs(other)) {
        Begin::Offer(offer) => offer,
        Begin::Normal => panic!("the start by {pid} was to be an offer, and none was made: the record says {:?}", c.record()),
    }
}

/// The record of a computer where the earlier build has worked, as an update leaves it for the new build's first start.
fn after_an_update(c: &Computer) {
    launch_record::write_at(&c.record_file(), &Record { healthy: Some(build_of(OLD)), ..Record::default() }).unwrap();
}

fn pointers(c: &Computer) -> (Option<String>, Option<String>) {
    (c.install.current(), c.install.previous())
}

#[test]
fn two_starts_that_end_before_a_window_works_make_the_third_an_offer_and_the_way_back_is_taken() {
    let c = Computer::new("start-cap", &["Cursio"]);
    let table = Table::default();
    after_an_update(&c);
    fail(&c, &table, NEW, &[101, 102]);
    assert_eq!(c.record(), Record { healthy: Some(build_of(OLD)), trying: Some(build_of(NEW)), attempts: FAILED_STARTS, pid: 102 });
    let offer = offered(&c, &table, NEW, 103);
    assert_eq!(offer.failed, FAILED_STARTS);
    assert_eq!(c.record().attempts, FAILED_STARTS, "the offer counts none: the start that it holds back is not one");

    let outside = Offering::new(&c, NEW, &[Chosen::Back]);
    assert!(matches!(outside.run(offer.failed), Then::End), "going back ends the start that was held back");
    assert_eq!(outside.cards.take(), vec![Facts { failed: FAILED_STARTS, back: Some(OLD.to_string()), note: None }], "one card, which offers the earlier build by its version");
    assert_eq!(pointers(&c), (Some(OLD.to_string()), Some(NEW.to_string())), "the earlier build is what the next start is, and the failed one is kept");
    assert!(c.install.exe(NEW).unwrap().is_file() && c.install.exe(OLD).unwrap().is_file(), "no folder is touched");
    assert_eq!(outside.launches.take(), vec![stub_launch(&c)], "the small program is started once, with no word: it starts what `current` names");
    // The build that `current` names is what is started next.
    let next = c.install.current().expect("a build is current");
    assert_eq!(next, OLD);
    assert!(matches!(c.begin(&next, 201, |pid| table.runs(pid)), Begin::Normal));
}

#[test]
fn a_start_that_ended_before_a_window_worked_is_a_failed_one_and_a_window_that_worked_is_never_held_against_its_build() {
    let c = Computer::new("start-ack", &["Cursio"]);
    let table = Table::default();
    let runs = |pid: Pid| table.runs(pid);
    // A crash before the build was told to work: counted, and found by the start after it.
    fail(&c, &table, NEW, &[101]);
    assert_eq!(c.record().attempts, 1);
    // A window that stood for the time: the count is gone, and what becomes of its process after that (a crash, the end of the session) fails nothing.
    assert!(matches!(c.begin(NEW, 102, runs), Begin::Normal));
    table.begin(102);
    c.works(NEW, 102);
    table.end(102);
    assert_eq!(c.record(), Record { healthy: Some(build_of(NEW)), trying: None, attempts: 0, pid: 0 });
    for pid in [103, 104, 105] {
        fail(&c, &table, NEW, &[pid]);
    }
    assert_eq!(c.record().attempts, 0, "a build that has worked is never on trial again");
    // A mark that a stale write left beside the name of the build that worked is no failure either.
    launch_record::write_at(&c.record_file(), &Record { healthy: Some(build_of(NEW)), trying: Some(build_of(NEW)), attempts: 5, pid: 77 }).unwrap();
    assert!(matches!(c.begin(NEW, 106, runs), Begin::Normal));
    // The marks of another build that did not work are not wiped by this one's health: that build is offered.
    launch_record::write_at(&c.record_file(), &Record { healthy: Some(build_of(NEW)), trying: Some(build_of(OLD)), attempts: 2, pid: 77 }).unwrap();
    assert!(matches!(c.begin(OLD, 107, runs), Begin::Offer(Offer { failed: 2 })));
}

#[test]
fn a_second_window_beside_a_start_that_still_goes_counts_nothing_and_a_second_way_back_is_refused() {
    let c = Computer::new("start-twice", &["Cursio"]);
    let table = Table::default();
    let runs = |pid: Pid| table.runs(pid);
    // Two double-clicks: the first process wrote its start down, and is there when the second one begins.
    assert!(matches!(c.begin(NEW, 101, runs), Begin::Normal));
    table.begin(101);
    assert!(matches!(c.begin(NEW, 102, runs), Begin::Normal));
    assert_eq!(c.record(), Record { healthy: None, trying: Some(build_of(NEW)), attempts: 1, pid: 101 }, "the second window is no start of its own");
    // The first one fails. The starts after it are counted from its own: two failed starts, and then the offer.
    table.end(101);
    fail(&c, &table, NEW, &[103]);
    assert_eq!(c.record().attempts, 2);
    let offer = offered(&c, &table, NEW, 104);
    assert_eq!(offer.failed, FAILED_STARTS);

    // Two processes are held back at once, and each shows a card that offers the way back. The first one's press is taken.
    let facts = our_facts(NEW, Layout::Version(1), Held::Maybe);
    let look = || back::find_folders(&c.install, &c.running(), &facts, &|_: &Path| Ok(says(OLD, 7, Some(1))));
    let drawn_before = look().expect("the card of the second process offered the way back");
    assert_eq!(drawn_before.version, OLD);
    let first = Offering::new(&c, NEW, &[Chosen::Back]);
    assert!(matches!(first.run(offer.failed), Then::End));
    assert_eq!(first.launches.take().len(), 1, "the small program is started once");
    // The second one's press looks again before it goes back (`back::go`), and the look refuses: this is no longer the build that is current.
    let why = look().expect_err("the look that a press makes before it goes back finds nothing to go back to");
    assert!(why.contains("not the build that is current"), "{why}");
    assert_eq!(pointers(&c), (Some(OLD.to_string()), Some(NEW.to_string())), "the earlier build is current once, and not put back by the second press");
}

#[test]
fn a_card_that_is_quit_or_closed_changes_nothing_and_a_window_that_the_person_ends_fails_nothing() {
    let c = Computer::new("start-cancel", &["Cursio"]);
    let table = Table::default();
    let runs = |pid: Pid| table.runs(pid);
    fail(&c, &table, NEW, &[101, 102]);
    let before = c.record();
    // Quit on the card: the start ends, and nothing is counted, started or changed.
    let offer = offered(&c, &table, NEW, 103);
    let quit = Offering::new(&c, NEW, &[Chosen::Nothing]);
    assert!(matches!(quit.run(offer.failed), Then::End));
    assert!(quit.launches.take().is_empty(), "nothing is started");
    assert_eq!(c.record(), before, "the offer counted no start");
    assert_eq!(pointers(&c), (Some(NEW.to_string()), Some(OLD.to_string())));
    // The next double-click is offered again: the offer comes as often as the person starts, until a window works.
    let offer = offered(&c, &table, NEW, 104);
    // The card is closed: the start goes on as it would have gone without a card, and is counted although the ones before it failed.
    let closed = Offering::new(&c, NEW, &[Chosen::Start]);
    assert!(matches!(closed.run(offer.failed), Then::Start));
    launch_record::begin_anyway_at(&c.record_file(), &build_of(NEW), 105);
    assert_eq!(c.record().attempts, 3);
    // That window is ended by the person in its first seconds: the start is taken back, and is not held against the build.
    launch_record::quit_at(&c.record_file(), &build_of(NEW), 105);
    assert_eq!(c.record().attempts, 2);
    assert!(matches!(c.begin(NEW, 106, runs), Begin::Offer(Offer { failed: 2 })), "the offer is still made: the build has not worked");
}

#[test]
fn a_safe_start_is_no_start_of_the_build_so_the_next_ordinary_start_is_offered_again() {
    let c = Computer::new("start-safe-record", &["Cursio"]);
    let table = Table::default();
    fail(&c, &table, NEW, &[101, 102]);
    let before = c.record();
    let offer = offered(&c, &table, NEW, 103);
    let safe_choice = Offering::new(&c, NEW, &[Chosen::Safe]);
    assert!(matches!(safe_choice.run(offer.failed), Then::End), "the start that was held back ends, and the safe window takes its place");
    let launches = safe_choice.launches.take();
    assert_eq!(launches.len(), 1);
    assert_eq!(launches[0].program, c.running(), "the safe start is the build that failed, by its own file");
    // The program that was planned is told what makes its start no start of the build (`launch_record::counted_run`): a home of its own, and the word that it is a safe start.
    let told = env_of(&launches[0]);
    let set = |name: &str| told.get(name).is_some_and(Option::is_some);
    assert!(!launch_record::counted_run(true, set("CURSIO_HOME"), set("CURSIO_SAFE")));
    assert_eq!(c.record(), before, "so the record of the build is as it was");
    // The safe window ends, or fails to come up: the next ordinary start is offered again, and the person has the same choices.
    let again = offered(&c, &table, NEW, 104);
    assert_eq!(again.failed, FAILED_STARTS);
}

#[test]
fn a_choice_that_did_not_work_is_told_on_the_card_that_follows_and_the_person_chooses_again() {
    let c = Computer::new("start-note", &["Cursio"]);
    let mut outside = Offering::new(&c, NEW, &[Chosen::Safe, Chosen::Back, Chosen::Nothing]);
    outside.safe = Err(std::io::ErrorKind::NotFound);
    outside.stub = Err("cursio-launch.exe is not beside the builds, so run the setup again".to_string());
    assert!(matches!(outside.run(FAILED_STARTS), Then::End), "the person ends the offer when nothing worked");
    let cards = outside.cards.take();
    assert_eq!(cards.len(), 3);
    assert_eq!(cards[0].note, None);
    assert!(cards[1].note.as_deref().is_some_and(|note| note.contains("Cursio was not found")), "the safe start that could not be made is told on the next card: {:?}", cards[1].note);
    assert!(cards[2].note.as_deref().is_some_and(|note| note.contains("earlier version was not started")), "so is the way back that could not be started: {:?}", cards[2].note);
    for card in &cards {
        assert_eq!((card.failed, card.back.as_deref()), (FAILED_STARTS, Some(OLD)), "the way back stays on offer on every card, and the number of failed starts is the one that was held back");
    }
    let launches = outside.launches.take();
    assert_eq!(launches.len(), 2, "the safe start and the small program were each told to start, once");
    assert_eq!(launches[0].program, c.running());
    assert_eq!(launches[1], stub_launch(&c));
    assert_eq!(pointers(&c), (Some(NEW.to_string()), Some(OLD.to_string())), "the pointers are as they were behind a card that says it was not done");
    assert_eq!(std::fs::read_dir(c.temp()).unwrap().count(), 0, "and the folder of the safe start that was not made is gone");
}

/// The story of a number that another program took: the first window (101) is opened twice over (102 is the second window) and fails, the person starts again (103) and that one fails too, and its number is
/// taken at once by another program, one that began a minute after the line of that start was written and that stays. What `runs` makes of the number 103 is what the third start (104) finds.
fn taken_number(c: &Computer, table: &Table, runs: impl Fn(Pid, Option<Duration>) -> bool) -> Begin {
    let file = c.record_file();
    let build = build_of(NEW);
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).expect("a clock after 1970");
    // The first window began a few seconds before it wrote its start down, and is there when a second one is opened: that is no start.
    assert!(matches!(launch_record::begin_since_at(&file, &build, 101, &runs), Begin::Normal));
    table.begin(101);
    table.began.borrow_mut().insert(101, now - Duration::from_secs(5));
    assert!(matches!(launch_record::begin_since_at(&file, &build, 102, &runs), Begin::Normal));
    assert_eq!(c.record().attempts, 1, "the second window of a start that still goes counts nothing");
    // The first one fails and ends. The second start of the person (103) fails too, and its number is another program's at once.
    table.end(101);
    assert!(matches!(launch_record::begin_since_at(&file, &build, 103, &runs), Begin::Normal));
    assert_eq!(c.record().attempts, 2);
    table.begin(103);
    table.began.borrow_mut().insert(103, now + Duration::from_secs(60));
    launch_record::begin_since_at(&file, &build, 104, &runs)
}

/// What a start asks of a number that the last line of the record names: is it there, and did it begin no later than the line was written (`launch_record::is_the_window`), as the table of the test has it.
fn asked(table: &Table) -> impl Fn(Pid, Option<Duration>) -> bool {
    move |pid, written| launch_record::is_the_window(pid, written, |other| table.runs(other), |other| table.began.borrow().get(&other).copied())
}

#[test]
fn a_number_that_another_program_took_does_not_hide_a_start_that_failed() {
    let c = Computer::new("start-reused", &["Cursio"]);
    let table = Table::default();
    // A program that began after the start was written down is not the window that wrote it: the offer is made.
    match taken_number(&c, &table, asked(&table)) {
        Begin::Offer(offer) => assert_eq!(offer.failed, FAILED_STARTS),
        Begin::Normal => panic!("a start that failed was taken for a window that still starts, because its number is another program's now: nothing was counted ({:?}) and no way out was offered", c.record()),
    }
}

#[test]
fn asking_only_whether_the_number_is_there_is_what_a_number_that_another_program_took_fools() {
    // The question that a start asked of the record before: is the number of the window that wrote it still there? The same story, told with that question, has no end: the person is never offered a way out.
    let c = Computer::new("start-reused-before", &["Cursio"]);
    let table = Table::default();
    let there = |pid: Pid, _written: Option<Duration>| table.runs(pid);
    assert!(matches!(taken_number(&c, &table, there), Begin::Normal), "the third start is taken for a second window");
    assert_eq!(c.record().attempts, 2, "and counts nothing, as does every start after it until the other program ends");
}

/// Sets the time that the line of the record says it was written at: a file keeps the time that it is given, so the story has a clock of its own.
fn written_at(c: &Computer, at: Duration) {
    std::fs::File::options().write(true).open(c.record_file()).unwrap().set_modified(SystemTime::UNIX_EPOCH + at).unwrap();
}

/// The time since 1970 that is `thousandths` of a second.
fn millis(thousandths: u64) -> Duration {
    Duration::from_millis(thousandths)
}

/// The story of `taken_number` where everything happens within the second 1000 of the story's clock. The first window (101) began 150 ms before it wrote its start down, at 200 ms, and is there when a second one (102) is
/// opened: that is no start. The first one fails and ends. The second start of the person (103) is counted at 700 ms and fails too, and its number goes to a program that began at `taken`: what `runs` makes of that number is what
/// the third start (104) finds.
fn taken_in_the_second(c: &Computer, table: &Table, taken: Duration, runs: impl Fn(Pid, Option<Duration>) -> bool) -> Begin {
    let (file, build) = (c.record_file(), build_of(NEW));
    assert!(matches!(launch_record::begin_since_at(&file, &build, 101, &runs), Begin::Normal));
    written_at(c, millis(1_000_200));
    table.begin(101);
    table.began.borrow_mut().insert(101, millis(1_000_050));
    assert!(matches!(launch_record::begin_since_at(&file, &build, 102, &runs), Begin::Normal));
    assert_eq!(c.record().attempts, 1, "the second window of a start that still goes counts nothing, although the first began in the second of its line");
    table.end(101);
    assert!(matches!(launch_record::begin_since_at(&file, &build, 103, &runs), Begin::Normal));
    assert_eq!(c.record().attempts, 2);
    written_at(c, millis(1_000_700));
    table.begin(103);
    table.began.borrow_mut().insert(103, taken);
    launch_record::begin_since_at(&file, &build, 104, &runs)
}

#[test]
fn a_number_that_another_program_took_within_the_second_of_the_line_does_not_hide_a_start_that_failed() {
    let c = Computer::new("start-reused-same-second", &["Cursio"]);
    let table = Table::default();
    // The program began 200 ms after the line was written, in the same second, and stays: it is not the window that wrote it, and the offer is made.
    match taken_in_the_second(&c, &table, millis(1_000_900), asked(&table)) {
        Begin::Offer(offer) => assert_eq!(offer.failed, FAILED_STARTS),
        Begin::Normal => panic!("a start that failed was taken for a window that still starts, because its number was taken within the second of its line: nothing was counted ({:?}) and no way out was offered", c.record()),
    }
    assert_eq!(c.record().attempts, FAILED_STARTS, "the offer counted no start");
}

#[test]
fn the_same_story_told_by_the_second_alone_has_no_end_and_a_window_that_is_there_is_never_passed() {
    // By the second alone (the time of the line and of the program cut to the whole second, which is what a start was told by before it was told by the tick) the program that took the number is the window that wrote the
    // line: the third start counts nothing, and the next after it, until that program ends.
    let c = Computer::new("start-reused-whole-second", &["Cursio"]);
    let table = Table::default();
    let by_the_second = |pid: Pid, written: Option<Duration>| {
        let whole = |at: Duration| Duration::from_secs(at.as_secs());
        launch_record::is_the_window(pid, written.map(whole), |other| table.runs(other), |other| table.began.borrow().get(&other).copied().map(whole))
    };
    assert!(matches!(taken_in_the_second(&c, &table, millis(1_000_900), by_the_second), Begin::Normal), "the third start is taken for a second window");
    assert_eq!(c.record().attempts, 2);

    // The window that is there is never passed, however near its line it began: 103 began at 500 ms, before its line at 700 ms, and is there, so the start that comes is no start and no offer. The line itself says
    // 700 ms, and the window is the same window whether it is asked by the tick or by the second. When it ends, the number is nobody's and the offer is made.
    let c = Computer::new("start-live-same-second", &["Cursio"]);
    let table = Table::default();
    assert!(matches!(taken_in_the_second(&c, &table, millis(1_000_500), asked(&table)), Begin::Normal), "the window of 103 is there: a window beside it is no start");
    let before = c.record();
    assert_eq!(before.attempts, FAILED_STARTS);
    assert!(matches!(launch_record::begin_since_at(&c.record_file(), &build_of(NEW), 105, asked(&table)), Begin::Normal), "and again");
    assert_eq!(c.record(), before, "nothing was counted and nothing was offered while it is there");
    table.end(103);
    assert!(matches!(launch_record::begin_since_at(&c.record_file(), &build_of(NEW), 106, asked(&table)), Begin::Offer(Offer { failed: FAILED_STARTS })), "once it has ended the way out is offered");
}

#[test]
fn after_the_way_back_the_earlier_build_starts_and_a_window_of_it_that_works_is_written_down() {
    let c = Computer::new("start-back-works", &["Cursio"]);
    let table = Table::default();
    after_an_update(&c);
    fail(&c, &table, NEW, &[101, 102]);
    let offer = offered(&c, &table, NEW, 103);
    let outside = Offering::new(&c, NEW, &[Chosen::Back]);
    assert!(matches!(outside.run(offer.failed), Then::End));
    // The small program starts the build that `current` names, the earlier one, and a window of it comes up and stands for the time (this is the simulated boundary: nothing is started, and the 20 seconds are not waited).
    assert_eq!(c.install.current().as_deref(), Some(OLD));
    assert!(matches!(c.begin(OLD, 201, |pid| table.runs(pid)), Begin::Normal));
    table.begin(201);
    c.works(OLD, 201);
    assert_eq!(c.record().healthy, Some(build_of(OLD)), "the earlier build is the one that has worked");
    // Its window is ended by the person, and the next start of it goes on as any start of a build that has worked does.
    launch_record::quit_at(&c.record_file(), &build_of(OLD), 201);
    table.end(201);
    assert!(matches!(c.begin(OLD, 202, |pid| table.runs(pid)), Begin::Normal));
    assert_eq!(c.record().healthy, Some(build_of(OLD)));
}

#[test]
fn going_back_by_the_pointers_alone_leaves_the_earlier_build_named_as_working_so_that_its_failed_starts_are_never_counted() {
    // The way back before the record was looked at (`back::go_with`): the pointers change and the small program is started, and the record still names the earlier build as one that works, which a start does not count.
    let c = Computer::new("start-back-before", &["Cursio"]);
    let table = Table::default();
    after_an_update(&c);
    fail(&c, &table, NEW, &[101, 102]);
    let found = back::find_folders(&c.install, &c.running(), &our_facts(NEW, Layout::Version(1), Held::Maybe), &|_: &Path| Ok(says(OLD, 7, Some(1)))).expect("a way back");
    back::go_with(&found, &|_: &Path| panic!("a Windows opens no app"), &|_: &Install| Ok(())).expect("gone back");
    assert_eq!(c.install.current().as_deref(), Some(OLD));
    fail(&c, &table, OLD, &[201, 202, 203, 204]);
    assert_eq!(c.record().healthy, Some(build_of(OLD)));
    assert_eq!(c.record().attempts, 2, "four starts of the earlier build that ended before a window worked, and none is counted: the count is still the failed build's");
    assert!(matches!(c.begin(OLD, 205, |pid| table.runs(pid)), Begin::Normal), "and the person who starts it again is offered nothing, however often it fails");
}

#[test]
fn the_earlier_build_that_is_gone_back_to_is_offered_a_way_out_too_when_it_does_not_get_to_a_window() {
    let c = Computer::new("start-back-fails", &["Cursio"]);
    let table = Table::default();
    after_an_update(&c);
    fail(&c, &table, NEW, &[101, 102]);
    let offer = offered(&c, &table, NEW, 103);
    let first = Offering::new(&c, NEW, &[Chosen::Back]);
    assert!(matches!(first.run(offer.failed), Then::End));
    // The small program starts the earlier build, whose processes end before a window of it works, as the new build's did.
    assert_eq!(c.install.current().as_deref(), Some(OLD));
    fail(&c, &table, OLD, &[201, 202]);
    // The third start of it: the person is not left with a build that never opens and says nothing.
    let again = offered(&c, &table, OLD, 203);
    assert_eq!(again.failed, FAILED_STARTS);
    // The card of that offer: the build before this one is the one that failed, and it is newer, so there is no way back from here. The safe start and the usual start remain.
    let mut second = Offering::new(&c, OLD, &[Chosen::Safe]);
    second.earlier = Ok(says(NEW, 7, Some(1)));
    assert!(matches!(second.run(again.failed), Then::End));
    assert_eq!(second.cards.take(), vec![Facts { failed: FAILED_STARTS, back: None, note: None }]);
    let launches = second.launches.take();
    assert_eq!(launches.len(), 1);
    assert_eq!(launches[0].program, c.install.exe(OLD).unwrap(), "the safe start is of the build that fails now, by its own file, and not of the one that was left");
    assert_eq!(env_of(&launches[0]).get("CURSIO_SAFE"), Some(&Some("1".to_string())));
}
