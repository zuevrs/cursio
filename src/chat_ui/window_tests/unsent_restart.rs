//! A message with quotes and files, in the window that ends between the file that holds it and the agent's word that it has it (`unsent.rs`, `send_policy`, `sends_kept`).
//!
//! The window that ends is the first window of a test and is left as a crash leaves it: it wrote the record before the line was asked, and nothing is written at its end. The window that comes up reads that
//! file, is told by hand what the Thread's rows are, and is looked at: the whole of the message must be there for the person to deal with (its words with the chip that stood in them, the quotes and the
//! files in the order they went, in the Thread it was said in), nothing may be said to the agent by coming up, and every road out of the card is a press. What the disk does to a file in between (a
//! file written to, a file taken away, a quote that the system tidied) is done to it by hand, here.

use super::send_recovery::{all_notes, followed, line_says, said_count};
use super::unsent::{comes_up, offered, on_disk, turn_over, user};
use super::*;
use crate::cmdblocks::Part;
use crate::excerpt::{self, Capture, Record, Run};
use crate::scrollsave::{self, ChatDraft, SavedChip};
use crate::send_policy::Standing;
use crate::sends_kept;
use crate::session::Outcome;

/// A quote of `words` taken from the output of `command`, which began at `started`.
fn a_quote(words: &str, command: &str, started: u64) -> Capture {
    let run = Run { started, digest: excerpt::digest(command), part: Part::Output, first: 1, lines: 1, command: Some(command.to_string()), exit: Some(0), twin: false, serial: None, cwd: None, output: None };
    Capture::new(words, Record { pane: 7, run: Some(run), project: Some("/projects/restart-app".to_string()), at: started }).expect("words to quote")
}

/// What the window that ended had put into its message: the words with a chip standing in them, and the files as the field held them (a quote, a file, a quote, a file).
struct Interrupted {
    words: String,
    chips: Vec<SavedChip>,
    files: Vec<String>,
    /// The keys that the Thread's file is written under.
    keys: Vec<String>,
}

/// A window that hands a message of words (a chip among them), two quotes and two files to a line that never says that the agent has it, and ends there. `name` makes the files and the quotes this
/// test's own, and `state` is the folder of the run's drafts, in which the record is looked for as soon as the line was asked.
fn interrupted(cx: &mut TestAppContext, name: &str, state: &Path) -> Interrupted {
    let (first, second) = (a_file(&format!("{name}-first.txt")), a_file(&format!("{name}-second.txt")));
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let chip = prompt_chips::chip_of(&crate::chat_offer::Offer::File("src/lib.rs".into())).expect("a file is a chip");
        let words = format!("compare these with {}and list what differs", chip.text);
        view.update(cx, |view, cx| {
            assert!(view.add_excerpt(&a_quote("alpha", &format!("{name} one"), 41_000), cx));
            view.attach(std::slice::from_ref(&first), cx);
            assert!(view.add_excerpt(&a_quote("beta", &format!("{name} two"), 42_000), cx));
            view.attach(std::slice::from_ref(&second), cx);
            let at = "compare these with ".len();
            let token = chip.token();
            let stood = [SavedChip { start: at, end: at + chip.text.len(), id: token.id().to_string(), label: token.label().to_string() }];
            view.composer.update(cx, |input, cx| input.set_value(prompt_chips::restored(&words, &stood), window, cx));
        });
        let chips = view.update(cx, |view, cx| prompt_chips::kept(view.composer.read(cx).tokens(), 0));
        assert_eq!(chips.len(), 1, "the chip stands in the words of the field");
        let files = view.update(cx, |view, _| view.attached());
        assert_eq!(files.len(), 4, "{files:?}");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!((view.update(cx, |view, cx| view.draft(cx)).as_str(), view.update(cx, |view, _| view.attached())), ("", Vec::<String>::new()), "what was sent has left the field");
        assert_eq!(followed(&terminal, cx).len(), 1, "the line was asked");
        // The record is in the file before the agent has said anything: the whole of the message as it was, in the Thread that it was said in.
        let kept = on_disk(&view, state, cx);
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!((kept[0].words.as_str(), kept[0].standing, kept[0].again), (words.as_str(), Standing::Sending, 0));
        assert_eq!(kept[0].chips, chips, "where the chip stood");
        assert_eq!(kept[0].files.iter().map(|file| file.path.clone()).collect::<Vec<_>>(), files, "the files in the order they went");
        assert!(kept[0].files.iter().all(|file| file.size > 0), "each with what it was when the message was handed over: {:?}", kept[0].files);
        assert_eq!(kept[0].who, view.update(cx, |view, cx| view.who_now(cx)), "and where it was said");
        Interrupted { words, chips, files, keys: view.read(cx).draft_keys_all(cx) }
    })
    .unwrap()
}

/// What was said to the agent since the window came up: the words and the files of each message.
fn said_with_files() -> Vec<(String, Vec<String>)> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            chat::Input::Say { text, files } => Some((text, files)),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn a_changed_file_stops_the_press_that_says_it_again_and_the_message_comes_back_whole_to_be_sent_by_hand(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-restart-changed");
    let before = interrupted(cx, "restart-changed", drafts.path());
    // A file of the message is written to while the window is gone: it is no more the file that the message went with.
    let longer = "now it says something else entirely, and a good deal longer than it did";
    std::fs::write(&before.files[1], longer).unwrap();
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        // The card has the one message, as it stood; the window that came up said nothing to the agent.
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect::<Vec<_>>(), [(before.words.as_str(), Standing::Unknown)]);
        assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_some(), "the card is over the field");
        assert_eq!(said_count(), 0);
        let id = cards[0].2.clone();
        // The plain press is turned away: it would not be the message. The card, the record and the files stay as they were.
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 0);
        assert_eq!(offered(&terminal, &view, cx).iter().map(|(_, _, id)| id.as_str()).collect::<Vec<_>>(), [id.as_str()]);
        let kept = on_disk(&view, drafts.path(), cx);
        assert_eq!(kept.iter().map(|record| record.id.as_str()).collect::<Vec<_>>(), [id.as_str()], "the record is the one that it was");
        assert_eq!(kept[0].files.iter().map(|file| file.path.clone()).collect::<Vec<_>>(), before.files);
        // `Put in field` brings it all back: the words with their chip, and every file in its order, the one that changed as it is now. Nothing is said.
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), before.words);
        assert_eq!(view.update(cx, |view, cx| prompt_chips::kept(view.composer.read(cx).tokens(), 0)), before.chips, "the chip stands where it stood");
        assert_eq!(view.update(cx, |view, _| view.attached()), before.files);
        let size = view.update(cx, |view, _| view.files.iter().find(|file| file.path == before.files[1]).map(|file| file.size));
        assert_eq!(size, Some(longer.len() as u64), "the file that changed weighs what it weighs now");
        assert_eq!(said_count(), 0, "coming back is not sending");
        assert!(offered(&terminal, &view, cx).is_empty(), "the card goes: the message is in the field");
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "and the file lets it go");
        // The person sends it: once, with the same words and the same files in the same order.
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_with_files(), [(before.words.clone(), before.files.clone())]);
        let kept = on_disk(&view, drafts.path(), cx);
        assert_eq!(kept.iter().map(|record| (record.words.as_str(), record.standing, record.again)).collect::<Vec<_>>(), [(before.words.as_str(), Standing::Sending, 0)], "the new send is the one record");
        assert!(offered(&terminal, &view, cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_and_a_quote_that_are_gone_come_back_as_what_is_left_and_the_thread_names_each_that_is_not(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-restart-gone");
    let before = interrupted(cx, "restart-gone", drafts.path());
    // The file is taken away, and so is the second quote, which the system tidies out of its temporary folder (`draft_missing`).
    std::fs::remove_file(&before.files[1]).unwrap();
    std::fs::remove_file(&before.files[2]).unwrap();
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect::<Vec<_>>(), [(before.words.as_str(), Standing::Unknown)]);
        let id = cards[0].2.clone();
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 0, "a message whose files are gone is not said again: it would not be the message");
        assert_eq!(offered(&terminal, &view, cx).len(), 1, "and the card stays");
        // What can come back comes, in its order, with the words and the chip; what cannot is named, once each, and not quietly dropped.
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), before.words);
        assert_eq!(view.update(cx, |view, cx| prompt_chips::kept(view.composer.read(cx).tokens(), 0)), before.chips);
        assert_eq!(view.update(cx, |view, _| view.attached()), [before.files[0].clone(), before.files[3].clone()]);
        let told = all_notes(&terminal, cx);
        assert_eq!(told.iter().filter(|note| note.contains("was not attached")).count(), 2, "{told:?}");
        assert!(told.iter().any(|note| note.contains("restart-gone-first.txt")), "the file is named: {told:?}");
        assert_eq!(said_count(), 0);
        // Sent by hand, it is the message of the files that are there, once.
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_with_files(), [(before.words.clone(), vec![before.files[0].clone(), before.files[3].clone()])]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_original_arriving_late_takes_the_card_away_and_a_press_on_the_old_card_changes_nothing(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-restart-late");
    let before = interrupted(cx, "restart-late", drafts.path());
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.len(), 1, "the first look found no row for it");
        let id = cards[0].2.clone();
        // The agent shows the message after all.
        terminal.update(cx, |terminal, cx| terminal.hears(&[user(&before.words)], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(offered(&terminal, &view, cx).is_empty(), "the Thread shows it now: nothing is offered");
        assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none(), "and the card is gone from over the field");
        // The card that was drawn before the row came is pressed, either way: nothing is said, nothing comes into the field.
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        assert_eq!(said_count(), 0);
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "");
        assert!(view.update(cx, |view, _| view.attached()).is_empty());
        // The row is the window's own program's word and not the agent's disk: the record stays while the turn is open, and goes with its end.
        assert_eq!(on_disk(&view, drafts.path(), cx).iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Taken]);
        terminal.update(cx, |terminal, cx| terminal.hears(&[turn_over()], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(on_disk(&view, drafts.path(), cx).is_empty());
        assert!(offered(&terminal, &view, cx).is_empty());
        assert_eq!(said_count(), 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_that_says_it_again_before_the_original_arrives_is_the_only_message_said(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-restart-retry");
    let before = interrupted(cx, "restart-retry", drafts.path());
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        let id = offered(&terminal, &view, cx)[0].2.clone();
        // The person presses `Send again`: the words, the chip's place and every file go once, in the order they went.
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_with_files(), [(before.words.clone(), before.files.clone())]);
        let kept = on_disk(&view, drafts.path(), cx);
        assert_eq!(kept.iter().map(|record| (record.standing, record.again)).collect::<Vec<_>>(), [(Standing::Sending, 1)], "the new attempt took the place of the old record");
        assert_ne!(kept[0].id, id);
        let tries = followed(&terminal, cx);
        line_says(&terminal, *tries.last().expect("the new attempt is followed"), Outcome::Heard, cx);
        view.update(cx, |view, cx| view.sync(cx));
        // The first message arrives late, as a row: it is the row that the one record waits for, and no second card is made of it, nor a second message.
        terminal.update(cx, |terminal, cx| terminal.hears(&[user(&before.words)], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(offered(&terminal, &view, cx).is_empty());
        assert_eq!(said_count(), 1, "nothing is said again for a row that comes");
        assert_eq!(on_disk(&view, drafts.path(), cx).iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Taken]);
        // The row of the message that was said again comes too: still nothing is offered or said.
        terminal.update(cx, |terminal, cx| terminal.hears(&[user(&before.words)], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(offered(&terminal, &view, cx).is_empty());
        assert_eq!(said_count(), 1);
        terminal.update(cx, |terminal, cx| terminal.hears(&[turn_over()], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "the turn is over: nothing is left to offer");
        assert_eq!(said_count(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_ordinary_draft_comes_back_beside_the_card_and_the_message_goes_after_it_with_its_chip_and_files(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-restart-draft");
    let before = interrupted(cx, "restart-draft", drafts.path());
    let note = a_file("restart-draft-note.md");
    let note_path = note.to_string_lossy().into_owned();
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    // What the person went on writing after the message left the field was kept by the window that ended: the file is put there by hand, and the Thread reads it as it reads a key that it has not read.
    let written = ChatDraft { text: "a thought for later".into(), files: vec![note_path.clone()], ..Default::default() };
    scrollsave::write_chat_draft_in(drafts.path(), &before.keys, &written).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "a thought for later");
        assert_eq!(view.update(cx, |view, _| view.attached()), [note_path.clone()]);
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect::<Vec<_>>(), [(before.words.as_str(), Standing::Unknown)], "the card is there beside the draft");
        assert_eq!(said_count(), 0, "neither the draft nor the message was sent by coming back");
        view.update(cx, |view, cx| view.unsent_put_back(&cards[0].2, window, cx));
        // The message goes at the end of the draft with a blank line between, its chip moved as far as its words went; the files of the draft stay first.
        let lead = "a thought for later\n\n";
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), format!("{lead}{}", before.words));
        let moved: Vec<SavedChip> = before.chips.iter().map(|chip| SavedChip { start: chip.start + lead.len(), end: chip.end + lead.len(), id: chip.id.clone(), label: chip.label.clone() }).collect();
        assert_eq!(view.update(cx, |view, cx| prompt_chips::kept(view.composer.read(cx).tokens(), 0)), moved);
        let all: Vec<String> = std::iter::once(note_path.clone()).chain(before.files.iter().cloned()).collect();
        assert_eq!(view.update(cx, |view, _| view.attached()), all);
        // And the draft that the next window reads is that field, whole: nothing is left to offer, and nothing was said.
        let kept = scrollsave::read_chat_draft_in(drafts.path(), &before.keys).expect("the draft was kept");
        assert_eq!((kept.text.as_str(), &kept.files, &kept.chips), (format!("{lead}{}", before.words).as_str(), &all, &moved));
        assert!(on_disk(&view, drafts.path(), cx).is_empty());
        assert!(offered(&terminal, &view, cx).is_empty());
        assert_eq!(said_count(), 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_restart_that_numbers_the_panes_again_carries_the_record_whole_and_the_thread_still_finds_it(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-restart-numbers");
    let before = interrupted(cx, "restart-numbers", drafts.path());
    let pane_key = before.keys.iter().find(|key| key.starts_with("chat-pane:")).expect("the Thread is kept under its pane's number too").clone();
    let old: u32 = pane_key.rsplit(':').next().and_then(|number| number.parse().ok()).expect("the number of the pane");
    let new_key = format!("chat-pane::{}", old + 5);
    let written = sends_kept::read_in(drafts.path(), std::slice::from_ref(&pane_key));
    assert_eq!(written.len(), 1, "the record is under the number of the pane");
    // The new server gives the panes numbers again from the start: the pane that had this number has another now.
    ChatView::carry_drafts_of_a_restart("", &[(old, old + 5)]);
    assert_eq!(sends_kept::read_in(drafts.path(), std::slice::from_ref(&new_key)), written, "the same record at the new number: words, chips, files and what each file was");
    assert!(sends_kept::read_in(drafts.path(), &[pane_key]).is_empty(), "and the number that no pane has now holds none");
    // The Thread that comes up finds it by its conversation's own key: one card, the message as it was, and nothing said.
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, _, cx| {
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect::<Vec<_>>(), [(before.words.as_str(), Standing::Unknown)]);
        assert_eq!(said_count(), 0);
    })
    .unwrap();
}
