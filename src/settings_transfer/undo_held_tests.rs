//! A settings transfer and its undo when a program holds the file that keeps the way back (`settings-transfer-undo.json`). A scanner, an indexer or a backup that has the file open for reading, and has not let others delete it, can read it,
//! and Windows does not let it be taken away, or have another file put over it, for as long as that lasts. The undo then put the keys back, could not take the way back away, said nothing of it and counted the keys as done. Asked again it found the way
//! back there and used it once more, and counted the same keys as changed after the transfer. A transfer that was refused after its way back was kept left that one in the place of the one before it, unsaid, when it could not take it away either.
//! The way back is now the last thing that a transfer writes before its file is replaced, so a transfer that is refused for what is known before that (the disk is full for the new file, the file is read only) does not touch the way back of the one
//! before it, held or not; what is left is the refusal of the replacement itself, after the way back was kept, and the last tests of `held` make it happen, as a program that holds the settings file or as the agent that saves its own.
//!
//! The tests of `held` hold the file as such a program does, with a real handle on the real file, and say what a person meets: the words, the settings file, the way back and the state folder. A hold is Windows's own, so they are Windows's alone. The
//! words that an undo and a refused transfer say of a way back that stays are made by the code for every system, and are tested for every system at the top. So are the words of a refused transfer that could not put the way back of the one before it back: they
//! tell a record that was taken away from one that stays (a program holds it), each with its cause, and are in the words of the window in each language. A way back that was lost is never told as a record that merely stays.
//!
//! No test here pins a word: what a sentence says is asked of the code that makes it (`apply::lost_words`), and the tests say which sentence a case is told in, with which cause.

use super::apply::{self, Fault, Stuck};
use crate::i18n::Lang;

/// Why a record could not be taken away, as a person is told: one cause for every test below.
const WHY: &str = "another program is using it";

/// What is said of a record that stays, after what was done.
const LEFT: &str = "What was kept for taking it back could not be taken away (another program is using it).";

#[test]
fn an_undo_whose_way_back_stays_says_how_many_keys_are_back_and_how_many_were_left_and_then_why() {
    assert_eq!(apply::undone_words(2, 1, WHY), format!("Put back 2 settings. 1 was changed after the transfer and is left as it is. {LEFT}"));
    assert_eq!(apply::undone_words(1, 2, WHY), format!("Put back 1 setting. 2 were changed after the transfer and are left as they are. {LEFT}"));
    assert_eq!(apply::undone_words(3, 0, WHY), format!("Put back 3 settings. {LEFT}"));
    // A count of none is not said: a retry whose keys were all put back by the try before it says what was left and why and no `Put back 0 settings.`, and an undo that had nothing to do says only why.
    assert_eq!(apply::undone_words(0, 2, WHY), format!("2 were changed after the transfer and are left as they are. {LEFT}"));
    assert_eq!(apply::undone_words(0, 0, WHY), LEFT);
}

#[test]
fn a_refused_transfer_whose_way_back_stays_says_what_refused_it_and_then_that_the_way_back_stays() {
    let refused = "cannot write C:/home/config.toml: the disk is full; nothing was changed";
    let stays = || Some(Stuck::Stays(WHY.to_string()));
    assert_eq!(apply::refused(refused.to_string(), stays()), Fault::Words(format!("{refused}. {LEFT}")));
    // The mark that ends what refused it is not said twice.
    assert_eq!(apply::refused(format!("{refused}."), stays()), Fault::Words(format!("{refused}. {LEFT}")));
    // Where nothing stays a refusal is told as it was: its own words, and for the file that changed since the preview the fault that says to open it again.
    assert_eq!(apply::refused(refused.to_string(), None), Fault::Words(refused.to_string()));
    let changed = "C:/home/config.toml the settings file changed after the preview was made";
    assert_eq!(apply::refused(changed.to_string(), None), Fault::Changed);
    assert_eq!(apply::refused(changed.to_string(), stays()), Fault::Words(format!("{}. {LEFT}", Fault::Changed.words())), "what stays is told after it, and the refusal in the words that a person is given for it");
}

/// What a refused transfer says when it could not give back what it did to the state folder: after what refused it, what is left, and the causes in the words of `io_words`. The way back of the transfer before it that was lost is told as that (`lost_words`), and a record that was
/// taken away is not told as one that stays: where a program holds the record both are told (`lost_and_left_words`), each with its own cause, so that a record that is held is not taken for a disk that is full.
#[test]
fn a_refused_transfer_that_lost_the_way_back_of_the_one_before_it_says_so_with_the_cause_and_tells_a_record_that_stays_from_one_that_was_taken_away() {
    let refused = "cannot write C:/home/config.toml: the disk is full; nothing was changed";
    let (put_back, taken_away) = ("the cause of the put back", "the cause of the record that stays");
    let told = |stuck: Stuck| match apply::refused(refused.to_string(), Some(stuck)) {
        Fault::Words(said) => said,
        other => panic!("a refusal that could not give back is told in words: {other:?}"),
    };
    let lost = told(Stuck::Lost(put_back.to_string()));
    let lost_and_stays = told(Stuck::LostAndStays { lost: put_back.to_string(), stays: taken_away.to_string() });
    let stays = told(Stuck::Stays(taken_away.to_string()));
    // What refused the transfer comes first, as it does where only a record stays, and then what is left.
    assert_eq!(lost, format!("{refused}. {}", apply::lost_words(put_back)));
    assert_eq!(lost_and_stays, format!("{refused}. {}", apply::lost_and_left_words(put_back, taken_away)));
    assert!(lost.contains(put_back) && !lost.contains(taken_away), "a record that was taken away has no cause that it stays: {lost}");
    assert!(lost_and_stays.contains(put_back) && lost_and_stays.contains(taken_away), "a record that is held is told with both causes: {lost_and_stays}");
    assert!(stays.contains(taken_away) && !stays.contains(put_back), "a record that stays and a way back that was not lost: {stays}");
    // Three things that a person is told apart: the way back of the one before it is lost in the first two and in no other.
    assert!(lost != lost_and_stays && lost != stays && lost_and_stays != stays);
    // The refusal that says to open the file again is told in the words that a person is given for it, and then the same.
    let changed = "C:/home/config.toml the settings file changed after the preview was made";
    assert_eq!(apply::refused(changed.to_string(), Some(Stuck::Lost(put_back.to_string()))), Fault::Words(format!("{}. {}", Fault::Changed.words(), apply::lost_words(put_back))));
}

/// Whether a text has a letter of Russian in it.
fn cyrillic(text: &str) -> bool {
    text.chars().any(|ch| ('\u{0400}'..='\u{04ff}').contains(&ch))
}

/// A window that speaks Russian says all of it in Russian, the causes aside (they are the words of the system, `io_words`, and are told as they are): no English sentence of ours stands in the line, and what is said of the way back of the transfer before it is in
/// the table of the window as it is for the other sentences. The causes that a case holds are told in it, each once, and the sentences are not the English ones.
#[test]
fn what_a_refused_transfer_says_of_the_way_back_of_the_one_before_it_is_in_the_words_of_the_window_all_through() {
    let (put_back, taken_away) = ("the cause of the put back", "the cause of the record that stays");
    let all = [
        (Stuck::Stays(taken_away.to_string()), vec![taken_away]),
        (Stuck::Lost(put_back.to_string()), vec![put_back]),
        (Stuck::LostAndStays { lost: put_back.to_string(), stays: taken_away.to_string() }, vec![put_back, taken_away]),
    ];
    for (stuck, causes) in all {
        let english = {
            let _speaking = crate::testkit::i18n::forced::speak(Lang::En);
            stuck.words()
        };
        let russian = {
            let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
            stuck.words()
        };
        assert!(cyrillic(&russian) && russian != english, "{stuck:?}: a window that speaks Russian is not told it in English: {russian}");
        let mut ours = russian.clone();
        for cause in &causes {
            assert_eq!(russian.matches(cause).count(), 1, "{stuck:?}: the cause is told once, as the system says it: {russian}");
            ours = ours.replace(cause, "");
        }
        assert!(!ours.chars().any(|ch| ch.is_ascii_alphabetic()), "{stuck:?}: an English sentence of ours stands in a Russian line: {russian}");
        assert!(!cyrillic(&english), "{stuck:?}: and a window that speaks English is told it in English: {english}");
    }
}

#[cfg(windows)]
mod held {
    use super::super::apply::{self, Fault, Stuck, Undone};
    use super::super::fixtures_tests::{Place, ReadOnly, doc_text, was_reached, when_the_way_back_is_kept};
    use super::super::preview::Preview;
    use super::{LEFT, WHY};
    use crate::testkit::atomic_file::kit::{DISK_FULL, WRITE_CUT, WriteCut};
    use std::cell::RefCell;
    use std::fs::{File, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::path::Path;
    use std::rc::Rc;
    use toml::Value;

    /// What the transfer brings: two keys of the look.
    const INCOMING: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 110\n";

    /// What a newer transfer brings: the same look and another size, so that its way back is not the way back of the first.
    const LATER: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 125\n";

    /// A file that the transfer changes, with words of its own that an undo must leave.
    const FIRST: &str = "# the first file\ntheme = \"dark\"\nui_scale = 100\nlocal_note = \"first\"\n";

    /// A file with values that are neither.
    const OTHER: &str = "# the second file\ntheme = \"light\"\nui_scale = 90\nlocal_note = \"second\"\n";

    /// What the way back is kept as in the state folder.
    const RECORD: &str = "settings-transfer-undo.json";

    /// `FILE_SHARE_READ` of Windows: others may read the file, and none may write it, delete it or put a file over it.
    const SHARE_READ: u32 = 1;

    /// A program that has the file open for reading and has not let others delete it: what a scanner, an indexer or a backup is to a file that it reads. The file can be read and cannot be taken away. It lets go when the handle is dropped.
    fn hold_for_reading(path: &Path) -> File {
        OpenOptions::new().read(true).share_mode(SHARE_READ).open(path).expect("the file is held")
    }

    /// A program that has the file open and lets nobody else open it at all.
    fn hold_exclusively(path: &Path) -> File {
        OpenOptions::new().read(true).share_mode(0).open(path).expect("the file is held")
    }

    fn text(place: &Place) -> String {
        place.text().expect("the file is there")
    }

    fn at(place: &Place, key: &str) -> Option<Value> {
        let all: toml::Table = toml::from_str(&text(place)).expect("the file is TOML");
        all.get(key).cloned()
    }

    /// A second settings file that keeps its way back in the state folder of `first`.
    fn sharing_with(first: &Place, text: Option<&str>) -> Place {
        Place { data: first.data.clone(), ..Place::new(text) }
    }

    /// The transfer is made to the file of `place`.
    fn transfer(place: &Place) {
        let now = place.text();
        let preview = Preview::build(&doc_text(INCOMING, "mac"), now.as_deref(), None).expect("the file is previewed");
        apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    }

    /// A newer transfer to the file of `place`, made from the file as it is now.
    fn later(place: &Place) -> Preview {
        Preview::build(&doc_text(LATER, "mac"), place.text().as_deref(), None).expect("the file is previewed")
    }

    /// The way back as it is kept in the state folder `data`.
    fn kept_way_back(data: &Path) -> String {
        std::fs::read_to_string(data.join(RECORD)).expect("a way back is kept")
    }

    /// What is in the state folder `data`, by name.
    fn names_in(data: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(data).expect("the state folder is there").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// What is told of the record when it is asked to be taken away while it is held: what the system says of this very removal, which does nothing where it is refused.
    fn why_it_cannot_be_taken_away(record: &Path) -> String {
        let error = std::fs::remove_file(record).expect_err("a record that is held is not taken away");
        crate::io_words::why_at(record, &error)
    }

    /// What is told of the record when a way back is asked to be put over it while it is held: what the writer says of this very write, which waits a second for the program to let go and leaves everything as it was where the program does not.
    fn why_it_cannot_be_put_over(record: &Path) -> String {
        let error = crate::atomic_file::write(record, b"a way back", crate::atomic_file::Mode::Usual).expect_err("a record that is held is not put over");
        crate::io_words::why(&error)
    }

    /// A second transfer to the file of `place`, made from the file as it is now, that the writer refuses in its last moment: the agent saves its own settings once the way back was kept, and `disturb` is done in the same moment. What the refusal says, which is told in words
    /// whatever else was done.
    fn refused_late(place: &Place, disturb: impl FnOnce() + 'static) -> String {
        let config = place.config.clone();
        when_the_way_back_is_kept(move || {
            let now = std::fs::read_to_string(&config).expect("the file is there");
            std::fs::write(&config, format!("{now}{AGENT_LINE}")).expect("the agent saves its settings");
            disturb();
        });
        let result = apply::apply_in(&place.config, &place.data, &later(place));
        assert!(was_reached(), "the moment after the way back was kept was not reached, so this shows nothing: {result:?}");
        let Err(Fault::Words(said)) = result else { panic!("a refusal that comes after the way back was kept is told in words: {result:?}") };
        said
    }

    /// What is told of the record when it is asked to be read while it is held so that nobody can.
    fn why_it_cannot_be_read(record: &Path) -> String {
        let error = std::fs::read_to_string(record).expect_err("a record that is held so cannot be read");
        crate::io_words::cannot_at("read", record, &error)
    }

    /// The next write on this thread lets `skip` writes go through, and is then cut: the new file keeps `kept` bytes and the disk says that it is full.
    fn cut_after(skip: usize, kept: u64) {
        WRITE_CUT.with(|slot| slot.set(Some(WriteCut { skip, kept, code: DISK_FULL })));
    }

    /// Whether a write met the cut (and took it): a cut that no write reached shows nothing, and is taken off so that it is not met by whatever comes next.
    fn was_met() -> bool {
        WRITE_CUT.with(std::cell::Cell::take).is_none()
    }

    #[test]
    fn the_cause_that_a_person_is_told_of_a_held_record_is_that_a_program_is_using_it() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let record = place.data.join(RECORD);
        let held = hold_for_reading(&record);
        assert_eq!(why_it_cannot_be_taken_away(&record), WHY, "what a held record is told as, so that the tests below are about the words and not the cause");
        drop(held);
    }

    #[test]
    fn an_undo_whose_way_back_is_held_puts_the_keys_back_and_says_that_the_way_back_stays() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let (record, kept) = (place.data.join(RECORD), kept_way_back(&place.data));
        let held = hold_for_reading(&record);
        let result = apply::undo_in(&place.config, &place.data);
        // The keys are back, and what was done and what was not is told together, as what stops an undo is: a count of an undo that is done would hide that the way back stays.
        assert_eq!(result, Err(Fault::Words(format!("Put back 2 settings. {LEFT}"))));
        assert_eq!((at(&place, "theme"), at(&place, "ui_scale")), (Some(Value::String("dark".into())), Some(Value::Integer(100))), "the keys are back");
        let now = text(&place);
        assert!(now.contains("# the first file") && now.contains("local_note = \"first\""), "the words of the file are as they were:\n{now}");
        assert_eq!(kept_way_back(&place.data), kept, "the way back is as it was, for the next try");
        assert_eq!(names_in(&place.data), [RECORD], "nothing else is left in the state folder");
        drop(held);
    }

    #[test]
    fn an_undo_asked_again_while_the_way_back_is_held_leaves_what_the_person_changed_and_is_done_when_it_is_let_go_of() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let (record, kept) = (place.data.join(RECORD), kept_way_back(&place.data));
        let held = hold_for_reading(&record);
        assert!(matches!(apply::undo_in(&place.config, &place.data), Err(Fault::Words(_))), "the first ask puts the keys back and says that the way back stays");
        // The person opens it again and changes the file: a value of their own, and a line.
        place.edit(|now| now.replace("theme = \"dark\"", "theme = \"mine\"") + "# changed after the undo\n");
        let edited = text(&place);
        // Asked again, neither key says what the transfer wrote, so none is put back, and it is told what was left and why, with no count of none.
        let again = Fault::Words(format!("2 were changed after the transfer and are left as they are. {LEFT}"));
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(again.clone()), "the second ask");
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(again), "and the third says the same");
        assert_eq!((text(&place), kept_way_back(&place.data)), (edited.clone(), kept), "what they changed is theirs and so is every other line, and the way back is as it was");
        // The program lets go: the next ask takes the way back away, and is told as an undo that is done.
        drop(held);
        assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 0, kept: 2 }));
        assert_eq!(text(&place), edited, "the file is as they left it");
        assert!(names_in(&place.data).is_empty(), "the way back is gone");
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo), "and it is used once");
    }

    #[test]
    fn a_newer_transfer_waits_for_the_program_that_holds_the_way_back_and_is_made_when_it_lets_go() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let record = place.data.join(RECORD);
        let held = hold_for_reading(&record);
        assert!(matches!(apply::undo_in(&place.config, &place.data), Err(Fault::Words(_))), "the undo says that the way back stays");
        let (file, kept) = (text(&place), kept_way_back(&place.data));
        // The way back cannot be put over, and a file that cannot be taken back is never written: the transfer is refused, with nothing written and nothing left beside the way back.
        let refused = apply::apply_in(&place.config, &place.data, &later(&place));
        let Err(Fault::Words(said)) = refused else { panic!("a transfer whose way back cannot be kept is told in words: {refused:?}") };
        assert!(said.contains("cannot keep how to take it back"), "{said}");
        assert_eq!((text(&place), kept_way_back(&place.data), names_in(&place.data)), (file, kept.clone(), vec![RECORD.to_string()]));
        // Let go of, it is made, and its way back is its own: the one that stayed is not used for it and does not take it back.
        drop(held);
        apply::apply_in(&place.config, &place.data, &later(&place)).expect("applies once the way back can be put over");
        assert_ne!(kept_way_back(&place.data), kept, "the way back is the newer transfer's");
        assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 2, kept: 0 }));
        assert_eq!((at(&place, "theme"), at(&place, "ui_scale")), (Some(Value::String("dark".into())), Some(Value::Integer(100))));
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo));
    }

    /// What the writer says of a settings file that is read only, after the name of the file.
    const READ_ONLY: &str = "is read only, so nothing was changed; make it writable, then try again";

    /// A second transfer that is refused for two causes at once, a settings file that is read only and a way back that a program holds, is told the first of them, before the way back is asked for anything; the person mends it, and is
    /// told the other; and when that is mended too and the file is brought in again it is made, once, with a way back of its own. Neither refusal changes the file or the way back of the first transfer.
    #[test]
    fn a_second_transfer_to_a_read_only_file_while_the_way_back_is_held_is_told_each_cause_as_it_is_mended_and_is_made_once() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let (record, kept, made) = (place.data.join(RECORD), kept_way_back(&place.data), text(&place));
        let preview = later(&place);
        let held = hold_for_reading(&record);
        let file = ReadOnly::on(&place.config);
        let unchanged = |place: &Place| (text(place), kept_way_back(&place.data), names_in(&place.data)) == (made.clone(), kept.clone(), vec![RECORD.to_string()]);

        let refused = apply::apply_in(&place.config, &place.data, &preview);
        let Err(Fault::Words(said)) = refused else { panic!("a file that is read only is told in words: {refused:?}") };
        assert!(said.ends_with(READ_ONLY) && !said.contains("take it back"), "the file is told first: {said}");
        assert!(unchanged(&place), "the file and the way back are as they were");

        file.off();
        let refused = apply::apply_in(&place.config, &place.data, &preview);
        let Err(Fault::Words(said)) = refused else { panic!("a way back that cannot be kept is told in words: {refused:?}") };
        assert!(said.contains("cannot keep how to take it back") && !said.contains("read only"), "the way back is told next: {said}");
        assert!(unchanged(&place), "nothing was written, and nothing is left beside the way back");

        drop(held);
        let retry = later(&place);
        apply::apply_in(&place.config, &place.data, &retry).expect("applies once both are mended");
        assert_ne!(kept_way_back(&place.data), kept, "the way back is the one of the second transfer");
        for stale in [&preview, &retry] {
            assert_eq!(apply::apply_in(&place.config, &place.data, stale), Err(Fault::Changed), "pressing Apply again makes nothing twice");
        }
        assert_eq!(names_in(&place.data), [RECORD]);
        assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 1, kept: 0 }));
        assert_eq!((at(&place, "theme"), at(&place, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(110))), "the first transfer stands as it was made");
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo), "a way back is used once");
    }

    #[test]
    fn another_settings_file_is_neither_undone_nor_changed_by_the_way_back_that_is_held_for_the_first() {
        let first = Place::new(Some(FIRST));
        let second = sharing_with(&first, Some(OTHER));
        transfer(&first);
        let record = first.data.join(RECORD);
        let (kept, held) = (kept_way_back(&first.data), hold_for_reading(&record));
        // The way back is the first file's: the second is refused as it always was, and a transfer to it waits for the program, as one to the first does.
        assert_eq!(apply::undo_in(&second.config, &second.data), Err(Fault::OtherFile));
        let refused = apply::apply_in(&second.config, &second.data, &later(&second));
        let Err(Fault::Words(said)) = refused else { panic!("a transfer whose way back cannot be kept is told in words: {refused:?}") };
        assert!(said.contains("cannot keep how to take it back"), "{said}");
        assert_eq!((text(&second), kept_way_back(&first.data)), (OTHER.to_string(), kept), "the second file is not written, and the way back is the first's, as it was");
        // The first file is undone, and told that the way back stays.
        let undone = apply::undo_in(&first.config, &first.data);
        assert_eq!(undone, Err(Fault::Words(format!("Put back 2 settings. {LEFT}"))));
        drop(held);
        // The second file is transferred to once the program lets go, and the way back is then the second's: the first file does not take it back, and the second does, once.
        apply::apply_in(&second.config, &second.data, &later(&second)).expect("applies");
        assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::OtherFile));
        assert_eq!(apply::undo_in(&second.config, &second.data), Ok(Undone { restored: 2, kept: 0 }));
        assert_eq!((text(&first).contains("theme = \"dark\""), text(&second)), (true, OTHER.to_string()), "each file is as it was");
    }

    #[test]
    fn a_way_back_that_a_program_lets_nobody_read_is_told_and_neither_an_undo_nor_a_transfer_changes_anything() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let (record, kept, made) = (place.data.join(RECORD), kept_way_back(&place.data), text(&place));
        let held = hold_exclusively(&record);
        let reason = why_it_cannot_be_read(&record);
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::Words(reason.clone())), "a way back that cannot be read is told as that, and is not nothing to take back");
        let refused = apply::apply_in(&place.config, &place.data, &later(&place));
        let Err(Fault::Words(said)) = refused else { panic!("a way back that cannot be read is told in words: {refused:?}") };
        assert!(said.ends_with(&reason), "it says why the way back could not be read: {said}");
        assert_eq!(text(&place), made, "the file is as it was");
        assert_eq!(names_in(&place.data), [RECORD], "nothing is added to the state folder");
        drop(held);
        assert_eq!(kept_way_back(&place.data), kept, "the way back is as it was");
        assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 2, kept: 0 }), "it is used once the program lets go");
    }

    #[test]
    fn an_undo_whose_write_is_cut_while_the_way_back_is_held_changes_nothing_and_is_done_whole_when_asked_again() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let (record, kept, made) = (place.data.join(RECORD), kept_way_back(&place.data), text(&place));
        let held = hold_for_reading(&record);
        cut_after(0, 3);
        let result = apply::undo_in(&place.config, &place.data);
        assert!(was_met(), "the write was not cut, so this shows nothing: {result:?}");
        let Err(Fault::Words(said)) = result else { panic!("a write that the disk cuts is told in words: {result:?}") };
        assert!(said.contains("the disk is full") && !said.contains("Put back"), "{said}");
        assert_eq!((text(&place), kept_way_back(&place.data), names_in(&place.data)), (made, kept, vec![RECORD.to_string()]), "nothing is written, and nothing is left beside the way back");
        drop(held);
        assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 2, kept: 0 }), "asked again, it is done whole");
        assert!(names_in(&place.data).is_empty(), "and the way back is gone");
    }

    #[test]
    fn a_record_that_is_held_is_taken_away_by_no_one_and_the_cause_is_told_to_the_one_that_asked() {
        let place = Place::new(None);
        std::fs::create_dir_all(&place.data).expect("the state folder is made");
        let record = place.data.join(RECORD);
        let (earlier, kept, newer) = ("the way back of the first transfer", "the way back of the refused one", "the way back of a transfer that was made since");
        let read = || std::fs::read_to_string(&record).expect("the record is there");
        // One that is held and is a newer transfer's is not the asker's to take away, and nothing is wrong with it.
        std::fs::write(&record, newer).unwrap();
        let held = hold_for_reading(&record);
        assert_eq!(apply::use_up(&record, kept), Ok(()));
        assert_eq!(apply::give_back(&record, Some(earlier.as_bytes()), kept), Ok(()));
        assert_eq!(read(), newer);
        drop(held);
        // The one that the undo used, held: it stays, and the cause is told.
        std::fs::write(&record, kept).unwrap();
        let held = hold_for_reading(&record);
        let why = why_it_cannot_be_taken_away(&record);
        assert_eq!(apply::use_up(&record, kept), Err(why.clone()));
        // The one that a refused transfer kept, held: the earlier one cannot be put over it, nor can it be taken away, and neither is made of it. The earlier one is lost, and both causes are told, each as what it is; where there is none before it nothing is lost, and
        // what is told is the record that stays.
        let over = why_it_cannot_be_put_over(&record);
        assert_eq!(apply::give_back(&record, Some(earlier.as_bytes()), kept), Err(Stuck::LostAndStays { lost: over, stays: why.clone() }));
        assert_eq!(apply::give_back(&record, None, kept), Err(Stuck::Stays(why)));
        assert_eq!(read(), kept, "it stays as it was");
        // Let go of, it is given back as it always was.
        drop(held);
        assert_eq!(apply::give_back(&record, Some(earlier.as_bytes()), kept), Ok(()));
        assert_eq!(read(), earlier);
        // Held so that nobody can read it, it cannot be told whose it is: it is left, and the cause is told. Where a way back was before it, that one is not put over what cannot be read, and is lost.
        let held = hold_exclusively(&record);
        let reason = crate::io_words::why_at(&record, &std::fs::read(&record).expect_err("a record that is held so cannot be read"));
        assert_eq!(apply::use_up(&record, earlier), Err(reason.clone()));
        assert_eq!(apply::give_back(&record, None, earlier), Err(Stuck::Stays(reason.clone())));
        assert_eq!(apply::give_back(&record, Some(kept.as_bytes()), earlier), Err(Stuck::LostAndStays { lost: reason.clone(), stays: reason }));
        drop(held);
        assert_eq!(read(), earlier, "it stays as it was");
    }

    /// The disk is full for the new file of a transfer while a program holds the way back of the one before it. The way back is written last, after the new file is whole on the disk, so the disk is what refuses and is told as that: the record is not so much as asked for,
    /// there is no refusal of it to hide the disk's, and nothing of the first is lost. The disk has room and the program lets go: the same transfer is made once, with a way back of its own.
    #[test]
    fn a_disk_that_is_full_for_the_new_file_while_the_way_back_is_held_is_told_as_that_and_leaves_the_way_back_whole() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let (record, kept, made) = (place.data.join(RECORD), kept_way_back(&place.data), text(&place));
        let preview = later(&place);
        let held = hold_for_reading(&record);
        cut_after(0, 0);
        let refused = apply::apply_in(&place.config, &place.data, &preview);
        assert!(was_met(), "the write was not cut, so this shows nothing: {refused:?}");
        let Err(Fault::Words(said)) = refused else { panic!("a disk that is full is told in words: {refused:?}") };
        assert!(said.contains("the disk is full") && !said.contains("take it back"), "it is the disk that refuses, and not the way back that the program holds: {said}");
        assert_eq!((text(&place), kept_way_back(&place.data), names_in(&place.data)), (made, kept.clone(), vec![RECORD.to_string()]), "the file and the way back are as they were, and nothing is left beside the way back");
        // The program lets go and the disk has room: the same transfer is made once, and its way back is its own.
        drop(held);
        apply::apply_in(&place.config, &place.data, &preview).expect("applies once the program lets go");
        assert_ne!(kept_way_back(&place.data), kept, "the way back is the one of the second transfer");
        assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 1, kept: 0 }));
        assert_eq!((at(&place, "theme"), at(&place, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(110))), "the first transfer stands as it was made");
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo), "a way back is used once");
    }

    /// The refusal that comes after the way back was kept, as it comes in a day: a program holds the settings file itself (open for reading, not to be deleted), so the new file cannot take its place, which Windows refuses for as long as the writer waits, and then the writer says
    /// so. The way back that the transfer kept is taken away and the first's is put back (`give_back`); the file and the state folder are as they were, and the same transfer is made once the program lets go.
    #[test]
    fn a_settings_file_that_a_program_holds_refuses_the_transfer_after_its_way_back_was_kept_and_the_way_back_of_the_first_is_put_back() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let (kept, made) = (kept_way_back(&place.data), text(&place));
        let preview = later(&place);
        let held = hold_for_reading(&place.config);
        let refused = apply::apply_in(&place.config, &place.data, &preview);
        let Err(Fault::Words(said)) = refused else { panic!("a file that a program holds is told in words: {refused:?}") };
        assert!(said.contains("config.toml") && said.contains("nothing was changed") && !said.contains("take it back"), "{said}");
        assert_eq!((text(&place), kept_way_back(&place.data), names_in(&place.data)), (made, kept.clone(), vec![RECORD.to_string()]), "the file is as it was, and the way back is the first's, as it was kept");
        drop(held);
        apply::apply_in(&place.config, &place.data, &preview).expect("applies once the program lets go");
        assert_ne!(kept_way_back(&place.data), kept, "the way back is the one of the second transfer");
        assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 1, kept: 0 }));
        assert_eq!((at(&place, "theme"), at(&place, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(110))), "the first transfer stands as it was made");
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo), "a way back is used once");
    }

    /// What stays open (`apply`): the refusal that comes after the way back was kept, when a program holds the record that was just made. The agent saves its own settings in the moment between the way back being kept and the file being replaced, and a scanner has the new
    /// record open in the same moment: the way back of the first can be neither put over it nor can it be taken away, so it is lost. The refusal says that, with the cause of each (the first could not be put over the record, which the program holds, and the record could not be taken
    /// away), after what refused the transfer; and it is not the words of a transfer that has no way back before it to lose, which tell only of the record that stays. The record that stays is of a transfer that was not made, so an undo that uses it once the program lets go puts
    /// nothing back, leaves the file as it is and uses the record up.
    #[test]
    fn a_transfer_refused_after_its_way_back_was_kept_says_so_when_a_program_holds_that_way_back_and_what_stays_puts_nothing_back() {
        let place = Place::new(Some(FIRST));
        transfer(&place);
        let (record, kept) = (place.data.join(RECORD), kept_way_back(&place.data));
        // What the refusal says where nothing holds the record: the way back of the first is put back, and nothing is said of it.
        let usual = refused_late(&place, || {});
        assert_eq!(kept_way_back(&place.data), kept, "put back as it was kept, where nothing holds the record");
        let held: Rc<RefCell<Option<File>>> = Rc::default();
        let said = refused_late(&place, {
            let (record, held) = (record.clone(), held.clone());
            move || *held.borrow_mut() = Some(hold_for_reading(&record))
        });
        // The record is held, so the first's is put over it by no one (the write waits a second for the program to let go and says that it could not) and the record is taken away by no one: both are told, each with its cause, after what refused the transfer.
        let (over, away) = (why_it_cannot_be_put_over(&record), why_it_cannot_be_taken_away(&record));
        assert_eq!(said, format!("{}. {}", usual.trim_end_matches('.'), apply::lost_and_left_words(&over, &away)), "what refused the transfer, and then that the transfer before it can no longer be undone, and that what it kept stays, each with its cause");
        let saved = text(&place);
        assert!(saved.ends_with(AGENT_LINE) && saved.contains("ui_scale = 110"), "the file is as the agent saved it:\n{saved}");
        assert_ne!(kept_way_back(&place.data), kept, "the record that stays is the one that the refused transfer kept: the first's could be put back over it by no one");
        assert_eq!(names_in(&place.data), [RECORD], "and nothing else is left in the state folder");
        // The program lets go. The record is of a transfer that was not made, so no key says what it wrote: an undo puts nothing back, and uses it up.
        drop(held.borrow_mut().take());
        assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 0, kept: 1 }));
        assert_eq!(text(&place), saved, "the file is as it was");
        assert!(names_in(&place.data).is_empty(), "the record is used up");
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo));
    }

    /// What the agent adds to the settings file in the moment between the way back being kept and the file being replaced.
    const AGENT_LINE: &str = "# saved by the agent in the meantime\n";
}
