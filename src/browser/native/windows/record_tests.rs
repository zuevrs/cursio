//! The record of a page on Windows (`record.rs`), against a web view that writes what it is asked (`Fake`: the order of the calls, what is heard and what is left unsaid, how a record ends and what it does with the
//! answers that come late) and against the stand-in that has the system's own calls and handlers (`stand_in`: what the adapter makes of them). A real web view is no part of this: that the script runs in a page, that
//! its messages arrive, and that the script outlives a page that loads another are for a run with a real window.

use super::super::stand_in;
use super::*;
use futures::channel::mpsc::UnboundedReceiver;
use std::collections::HashSet;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2WebMessageReceivedEventArgs;
use windows::Win32::Foundation::{E_INVALIDARG, S_OK};
use windows::core::w;

/// The tab whose page the record is of.
const TAB: TabId = 7;

/// What a page's script posts as its greeting, as the script posts it.
const HELLO: &str = r#"{"n":"cp-1234","k":"h"}"#;

/// The word that the records of the tests that run the script's own messages through `capture` carry.
const WORD: &str = "cp-0123456789abcdef";

/// A web view that writes what it is asked, in order, and says what the test has it say: the answers wait until the test gives them, as the system's come from the message loop.
#[derive(Default)]
struct Fake {
    /// Each call, in order: `listen`, `add SOURCE`, `remove ID`, `run SOURCE` and `unlisten`.
    calls: RefCell<Vec<String>>,
    /// What each registration of a script is to be answered to, from the first (none for one that was answered inside the call).
    waiting: RefCell<Vec<Option<Added>>>,
    /// What each listening hears, from the first: kept after it is stopped, as the system may still hold a handler that it was told to let go of.
    ears: RefCell<Vec<Heard>>,
    /// The calls that the web view refuses, by their names (`listen`, `add`, `remove`, `run`).
    refused: RefCell<HashSet<&'static str>>,
    /// What the web view answers to the next registration of a script inside the call itself, if the test says so.
    inside: RefCell<Option<Result<String, String>>>,
    /// What the window was told by an answer that came inside a call.
    told: RefCell<Vec<Event>>,
}

impl Fake {
    fn did(&self, call: String) {
        self.calls.borrow_mut().push(call);
    }

    fn refuses(&self, call: &str) -> bool {
        self.refused.borrow().contains(call)
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    /// The registration that was made `n`th (from 0) is answered: what the record tells the window of it is returned.
    fn answer(&self, n: usize, outcome: Result<String, String>) -> Option<Event> {
        let done = self.waiting.borrow_mut()[n].take().expect("a registration is answered once");
        done(outcome)
    }

    /// The page posts `text` to the listening that was added `n`th (from 0), which the web view calls whether or not it was stopped: what the record tells the window of it is returned.
    fn says(&self, n: usize, text: &str) -> Option<Event> {
        let mut ears = self.ears.borrow_mut();
        let heard = &mut ears[n];
        heard(text)
    }
}

impl Scripts for Rc<Fake> {
    fn add(&self, source: &str, done: Added) -> Result<(), String> {
        self.did(format!("add {source}"));
        if self.refuses("add") {
            return Err("the web view refused add".to_string());
        }
        let inside = self.inside.borrow_mut().take();
        match inside {
            Some(outcome) => {
                let told = done(outcome);
                self.told.borrow_mut().extend(told);
                self.waiting.borrow_mut().push(None);
            }
            None => self.waiting.borrow_mut().push(Some(done)),
        }
        Ok(())
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.did(format!("remove {id}"));
        if self.refuses("remove") {
            return Err("the web view refused remove".to_string());
        }
        Ok(())
    }

    fn run(&self, source: &str) -> Result<(), String> {
        self.did(format!("run {source}"));
        if self.refuses("run") {
            return Err("the web view refused run".to_string());
        }
        Ok(())
    }

    fn listen(&self, heard: Heard) -> Result<Unlisten, String> {
        self.did("listen".to_string());
        if self.refuses("listen") {
            return Err("the web view refused listen".to_string());
        }
        self.ears.borrow_mut().push(heard);
        let web_view = self.clone();
        Ok(Box::new(move || web_view.did("unlisten".to_string())))
    }
}

/// The record of the page of `tab`, and the web view that it is asked of.
fn page_of(tab: TabId) -> (Record, Rc<Fake>) {
    let fake = Rc::new(Fake::default());
    (Record::new(tab, Box::new(fake.clone())), fake)
}

fn page() -> (Record, Rc<Fake>) {
    page_of(TAB)
}

/// The call that tells the document that is there to stop.
fn stops() -> String {
    format!("run {}", capture::UNSHIM)
}

#[test]
fn a_page_has_no_listening_no_script_and_no_record_until_the_person_asks() {
    let (record, fake) = page();
    assert!(!record.in_place());
    record.stop();
    assert!(fake.calls().is_empty(), "taking away what is not there asks nothing of the page: {:?}", fake.calls());
    assert_eq!(record.start(""), Err("the record has no script to put in".to_string()));
    assert!(fake.calls().is_empty(), "a record with no script is not begun: {:?}", fake.calls());
    assert!(!record.in_place());
}

#[test]
fn a_record_listens_first_then_has_its_script_kept_for_the_documents_to_come_and_runs_it_in_the_one_that_is_there() {
    let (record, fake) = page();
    assert_eq!(record.start("S"), Ok(()));
    assert_eq!(fake.calls(), ["listen", "add S", "run S"], "the handler is there before the script can say anything");
    assert!(record.in_place());
}

#[test]
fn a_record_ends_in_the_opposite_order_the_handler_first_then_the_script_by_its_id_then_the_document_that_is_there() {
    let (record, fake) = page();
    record.start("S").expect("begun");
    assert_eq!(fake.answer(0, Ok("7".to_string())), None, "the id is kept, and the window is told nothing");
    record.stop();
    assert_eq!(fake.calls(), ["listen", "add S", "run S", "unlisten", "remove 7", stops().as_str()]);
    assert!(!record.in_place());
    assert_eq!(fake.says(0, HELLO), None, "what a page says after the end is nobody's, even to a handler that the web view still holds");
    record.stop();
    assert_eq!(fake.calls().len(), 6, "a record that has ended is ended once");
}

#[test]
fn a_record_that_ends_before_the_id_came_has_its_script_taken_away_when_it_does() {
    let (record, fake) = page();
    record.start("S").expect("begun");
    record.stop();
    assert_eq!(fake.calls(), ["listen", "add S", "run S", "unlisten", stops().as_str()], "there is no id to take away yet");
    assert_eq!(fake.answer(0, Ok("9".to_string())), None);
    assert_eq!(fake.calls().last().map(String::as_str), Some("remove 9"), "the script that the record asked for and does not want is taken away as it is given");
    assert_eq!(fake.calls().len(), 6);
}

#[test]
fn a_record_that_begins_again_replaces_the_one_in_place_and_the_one_that_was_replaced_is_deaf_and_has_its_late_script_taken_away() {
    let (record, fake) = page();
    record.start("A").expect("begun");
    assert_eq!(fake.answer(0, Ok("a".to_string())), None);
    record.start("B").expect("begun again, with the first one in place");
    assert_eq!(fake.calls(), ["listen", "add A", "run A", "unlisten", "remove a", stops().as_str(), "listen", "add B", "run B"], "the one in place goes first, whichever way the new one goes");
    record.start("C").expect("begun again, with the second one's id not given yet");
    assert_eq!(fake.calls()[9..], ["unlisten", stops().as_str(), "listen", "add C", "run C"], "there is no id of the second to take away yet");
    assert_eq!(fake.says(0, HELLO), None, "the first listening is deaf");
    assert_eq!(fake.says(1, HELLO), None, "so is the second");
    assert_eq!(fake.says(2, HELLO), Some(Event::Script { tab: TAB, json: HELLO.to_string() }), "the one that is in place is heard");
    assert_eq!(fake.answer(1, Ok("b".to_string())), None);
    assert_eq!(fake.calls().last().map(String::as_str), Some("remove b"), "the script that the second asked for, which came after it went, is taken away");
    assert_eq!(fake.answer(2, Ok("c".to_string())), None);
    assert_eq!(fake.calls().len(), 15, "the id of the one in place is kept, and nothing is asked");
    record.stop();
    assert_eq!(fake.calls()[15..], ["unlisten", "remove c", stops().as_str()]);
}

#[test]
fn what_a_page_says_is_labelled_with_the_tab_whose_page_said_it_and_with_no_other() {
    let ((one, fake_one), (two, fake_two)) = (page_of(1), page_of(2));
    one.start("S").expect("begun");
    two.start("S").expect("begun");
    assert_eq!(fake_one.says(0, "a"), Some(Event::Script { tab: 1, json: "a".to_string() }));
    assert_eq!(fake_two.says(0, "b"), Some(Event::Script { tab: 2, json: "b".to_string() }));
    one.stop();
    assert_eq!(fake_one.says(0, "c"), None, "the page that was let go of says nothing");
    assert_eq!(fake_two.says(0, "d"), Some(Event::Script { tab: 2, json: "d".to_string() }), "and the record of the other page goes on");
    assert!(fake_two.calls().iter().all(|call| call != "unlisten"), "the other page was not asked to end anything: {:?}", fake_two.calls());
}

#[test]
fn only_what_a_message_of_the_record_can_be_is_passed_on_and_no_more_of_them_than_a_record_hears() {
    const { assert!(MOST_HEARD > 2 * capture::MOST_SEEN as usize + 2, "a record that sees all that it keeps is heard to the end") };
    let (record, fake) = page();
    record.start("S").expect("begun");
    let longest = "x".repeat(capture::MOST_MESSAGE);
    assert_eq!(fake.says(0, &longest), Some(Event::Script { tab: TAB, json: longest.clone() }), "the longest message that a record can say is heard");
    assert_eq!(fake.says(0, &format!("{longest}x")), None, "one byte more is no message of the record's");
    // Another record of the page counts from nothing: the messages that were too long were not counted either.
    record.start("S").expect("begun again");
    for n in 0..MOST_HEARD {
        assert!(fake.says(1, HELLO).is_some(), "message {n}");
    }
    assert_eq!(fake.says(1, HELLO), None, "a page that says more than a record hears is talking for itself");
    assert_eq!(fake.says(1, HELLO), None);
    assert_eq!(fake.says(1, &format!("{longest}x")), None);
}

#[test]
fn a_call_that_is_refused_takes_back_what_was_made_and_says_which_it_was() {
    for (refused, calls) in [("listen", vec!["listen"]), ("add", vec!["listen", "add S", "unlisten"]), ("run", vec!["listen", "add S", "run S", "unlisten"])] {
        let (record, fake) = page();
        fake.refused.borrow_mut().insert(refused);
        let Err(why) = record.start("S") else { panic!("{refused}: a call that is refused is a record that is not begun") };
        assert_eq!(why, format!("the web view refused {refused}"));
        assert_eq!(fake.calls(), calls, "{refused}");
        assert!(!record.in_place(), "{refused}: nothing is left in the page");
        if refused != "listen" {
            assert_eq!(fake.says(0, HELLO), None, "{refused}: the handler that was added is let go of");
        }
        if refused == "run" {
            // The script that was kept for the documents to come is not wanted either, and is taken away when its id comes.
            assert_eq!(fake.answer(0, Ok("5".to_string())), None);
            assert_eq!(fake.calls().last().map(String::as_str), Some("remove 5"));
        }
    }
}

#[test]
fn a_registration_that_the_web_view_answers_with_a_failure_ends_the_record_and_the_window_is_told_that_it_went() {
    let (record, fake) = page();
    record.start("S").expect("begun");
    assert_eq!(fake.answer(0, Err("no".to_string())), Some(Event::RecordLost { tab: TAB }));
    assert!(!record.in_place(), "a record that is not in the pages to come is let go of");
    assert_eq!(fake.calls(), ["listen", "add S", "run S", "unlisten", stops().as_str()], "there is no id to take away");
    assert_eq!(fake.says(0, HELLO), None);
    // The failure of a registration of a record that ended meanwhile is nobody's.
    let (record, fake) = page();
    record.start("S").expect("begun");
    record.stop();
    let before = fake.calls();
    assert_eq!(fake.answer(0, Err("no".to_string())), None);
    assert_eq!(fake.calls(), before);
    // Nor is that of one that a record that replaced it was begun over.
    let (record, fake) = page();
    record.start("A").expect("begun");
    record.start("B").expect("begun again");
    assert_eq!(fake.answer(0, Err("no".to_string())), None, "the record in place is not the one that the failure is of");
    assert!(record.in_place());
}

#[test]
fn an_answer_that_comes_inside_the_call_is_as_good_as_one_that_comes_later() {
    let (record, fake) = page();
    *fake.inside.borrow_mut() = Some(Ok("3".to_string()));
    record.start("S").expect("begun");
    assert!(fake.told.borrow().is_empty());
    record.stop();
    assert_eq!(fake.calls(), ["listen", "add S", "run S", "unlisten", "remove 3", stops().as_str()], "the id that came inside the call is the one that is taken away");
    // A failure inside the call ends the record before its script is run in the document: nobody is listening to it.
    let (record, fake) = page();
    *fake.inside.borrow_mut() = Some(Err("no".to_string()));
    record.start("S").expect("the call itself was taken");
    assert_eq!(*fake.told.borrow(), [Event::RecordLost { tab: TAB }]);
    assert!(!record.in_place());
    assert_eq!(fake.calls(), ["listen", "add S", "unlisten", stops().as_str()], "the script is never run in the document, which is told to stop in case");
}

#[test]
fn a_page_that_is_let_go_of_has_its_handler_taken_away_and_is_asked_nothing_after_and_hears_nothing() {
    let (record, fake) = page();
    record.start("S").expect("begun");
    assert_eq!(fake.answer(0, Ok("4".to_string())), None);
    record.close();
    assert_eq!(fake.calls(), ["listen", "add S", "run S", "unlisten"], "the web view that closes takes its scripts with it: only the handler is let go of");
    assert!(!record.in_place());
    assert_eq!(fake.says(0, HELLO), None);
    record.close();
    record.stop();
    assert_eq!(record.start("T"), Err("the page was let go of".to_string()));
    assert_eq!(fake.calls().len(), 4, "nothing more is asked of a page that is gone: {:?}", fake.calls());
    // A registration that was not answered when the page went is answered to nobody, well or ill.
    let (record, fake) = page();
    record.start("S").expect("begun");
    record.start("T").expect("begun again");
    record.close();
    let before = fake.calls();
    assert_eq!(fake.answer(0, Ok("8".to_string())), None);
    assert_eq!(fake.answer(1, Err("no".to_string())), None);
    assert_eq!(fake.calls(), before, "an answer that comes after the page went asks nothing of it");
}

#[test]
fn the_callbacks_hold_the_record_weakly_so_that_a_page_that_is_let_go_of_is_freed_whatever_the_web_view_still_holds() {
    let (record, fake) = page();
    record.start("S").expect("begun");
    let shared = Rc::downgrade(&record.shared);
    drop(record);
    assert!(shared.upgrade().is_none(), "nothing that the web view holds keeps the record");
    assert_eq!(Rc::strong_count(&fake), 1, "and nothing of the web view is kept by it");
    let before = fake.calls();
    assert_eq!(fake.says(0, HELLO), None);
    assert_eq!(fake.answer(0, Ok("1".to_string())), None);
    assert_eq!(fake.calls(), before, "a handler that outlives the page asks nothing of it");
}

// What `Wv2Scripts` does with the web view's own objects, which are stand-ins that are made by hand (`stand_in`): the calls that it makes, the handlers that it gives, and how it reads what they are told.

/// The adapter on a web view that is a stand-in, what that was asked, and the queue that the adapter's handlers put what they say in (with the wakes of it, which are kept so that the queue stays open).
struct Rig {
    scripts: Wv2Scripts,
    seen: Rc<stand_in::Traced>,
    events: Arc<Events>,
    _woken: UnboundedReceiver<()>,
}

fn rig() -> Rig {
    let (view, seen) = stand_in::devtools();
    let (events, woken) = stand_in::listening();
    Rig { scripts: Wv2Scripts::new(view, events.clone()), seen, events, _woken: woken }
}

/// What the registrations of scripts were answered to, in order.
type Told = Rc<RefCell<Vec<Result<String, String>>>>;

fn telling(told: &Told) -> Added {
    let put = told.clone();
    Box::new(move |outcome| {
        put.borrow_mut().push(outcome);
        None
    })
}

#[test]
fn a_script_is_registered_by_its_source_and_the_id_that_the_web_view_gives_it_is_told_once_and_a_failure_in_words() {
    let rig = rig();
    let told = Told::default();
    rig.scripts.add("SOURCE", telling(&told)).expect("the web view took the script");
    assert_eq!(rig.seen.scripts.borrow().len(), 1);
    assert_eq!(rig.seen.scripts.borrow()[0].0, "SOURCE");
    assert!(told.borrow().is_empty(), "the id comes later");
    let handler = rig.seen.scripts.borrow()[0].1.clone();
    // SAFETY: a call on a handler that is alive, with a text that is NUL-ended.
    unsafe { handler.Invoke(S_OK, w!("17")) }.expect("the handler took the answer");
    assert_eq!(*told.borrow(), [Ok("17".to_string())]);
    // SAFETY: as above.
    unsafe { handler.Invoke(S_OK, w!("18")) }.expect("a second answer is taken, and goes nowhere");
    assert_eq!(told.borrow().len(), 1, "an answer is told once");
    assert!(rig.events.take().is_empty(), "an answer is no event of the window: the record makes the one that there is");
    rig.scripts.add("OTHER", telling(&told)).expect("the web view took the script");
    let other = rig.seen.scripts.borrow()[1].1.clone();
    // SAFETY: as above.
    unsafe { other.Invoke(E_INVALIDARG, w!("")) }.expect("the handler took the answer");
    let told_now = told.borrow().clone();
    assert!(matches!(told_now.as_slice(), [_, Err(words)] if words.contains("0x80070057")), "the words of a failure carry its number: {told_now:?}");
}

#[test]
fn a_script_that_is_taken_away_is_taken_away_by_its_id_and_one_that_is_run_is_run_in_the_document_that_is_there() {
    let rig = rig();
    rig.scripts.remove("17").expect("the web view took the id");
    assert_eq!(*rig.seen.scripts_taken_away.borrow(), ["17"]);
    rig.scripts.run("SOURCE").expect("the web view took the script");
    assert_eq!(rig.seen.runs.borrow().len(), 1);
    assert_eq!(rig.seen.runs.borrow()[0].0, "SOURCE");
    let handler = rig.seen.runs.borrow()[0].1.clone();
    // SAFETY: a call on a handler that is alive, with a text that is NUL-ended.
    unsafe { handler.Invoke(S_OK, w!("null")) }.expect("the handler took the answer");
    // SAFETY: as above.
    unsafe { handler.Invoke(E_INVALIDARG, w!("")) }.expect("a script that did not run is no trouble of the handler's");
    assert!(rig.events.take().is_empty(), "how a script ends is the log's, and no event of the window");
}

#[test]
fn a_web_view_that_refuses_a_call_is_a_call_that_failed_in_the_words_of_what_it_refused_and_is_never_answered() {
    let rig = rig();
    rig.seen.refuses_scripts.set(true);
    let refused = rig.scripts.add("S", Box::new(|_| panic!("a call that was refused is not answered")));
    assert!(matches!(&refused, Err(why) if why.starts_with("AddScriptToExecuteOnDocumentCreated: ")), "{refused:?}");
    assert!(rig.seen.scripts.borrow().is_empty(), "the web view kept nothing of it");
    rig.seen.refuses_runs.set(true);
    let refused = rig.scripts.run("S");
    assert!(matches!(&refused, Err(why) if why.starts_with("ExecuteScript: ")), "{refused:?}");
    assert!(rig.seen.runs.borrow().is_empty());
    rig.seen.refuses_hearing.set(true);
    let Err(why) = rig.scripts.listen(Box::new(|_| None)) else { panic!("the web view refused the handler") };
    assert!(why.starts_with("add_WebMessageReceived: "), "{why}");
    assert!(rig.seen.hearing.borrow().is_empty());
}

#[test]
fn what_the_page_posts_is_heard_as_the_text_that_it_is_only_where_it_is_a_string_and_until_the_listening_is_stopped() {
    let rig = rig();
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let put = heard.clone();
    let listened = rig.scripts.listen(Box::new(move |text| {
        put.borrow_mut().push(text.to_string());
        Some(Event::Script { tab: 5, json: text.to_string() })
    }));
    let Ok(stop) = listened else { panic!("the web view took the handler") };
    assert_eq!(rig.seen.hearing.borrow().len(), 1);
    let (registration, handler) = rig.seen.hearing.borrow()[0].clone();
    assert_eq!(registration, stand_in::FIRST_REGISTRATION);
    let said = r#"{"n":"cp-1","k":"h"}"#;
    let arguments = stand_in::message_arguments(Some(said));
    // SAFETY: a call on a handler and on arguments that are alive, as the system makes it.
    unsafe { handler.Invoke(None::<&ICoreWebView2>, &arguments) }.expect("the handler took the message");
    assert_eq!(*heard.borrow(), [said]);
    assert_eq!(rig.events.take(), [Event::Script { tab: 5, json: said.to_string() }], "what the one that listens answers is what the window is told");
    // A message that is no string (an object, a number) is refused by the system's own call, and is no message of the record's.
    let object = stand_in::message_arguments(None);
    // SAFETY: as above.
    unsafe { handler.Invoke(None::<&ICoreWebView2>, &object) }.expect("a message that is no string is no trouble");
    // SAFETY: as above; an event that carries nothing.
    unsafe { handler.Invoke(None::<&ICoreWebView2>, None::<&ICoreWebView2WebMessageReceivedEventArgs>) }.expect("an event with no arguments is no trouble");
    assert_eq!(heard.borrow().len(), 1, "what is no string, and what carries nothing, is heard by nobody");
    assert!(rig.events.take().is_empty());
    assert!(rig.seen.hearing_taken_back.borrow().is_empty(), "the listening goes on until it is stopped");
    stop();
    assert_eq!(*rig.seen.hearing_taken_back.borrow(), [registration]);
    assert!(rig.seen.hearing.borrow().is_empty(), "the web view let the handler go");
}

#[test]
fn nothing_is_asked_of_the_web_view_until_the_record_begins_and_the_handler_is_let_go_of_with_the_page() {
    let rig = rig();
    let record = Record::new(TAB, Box::new(rig.scripts));
    assert!(rig.seen.scripts.borrow().is_empty() && rig.seen.runs.borrow().is_empty() && rig.seen.hearing.borrow().is_empty(), "a page that is not asked has none of the three");
    record.start("S").expect("the web view took the three calls");
    assert_eq!((rig.seen.scripts.borrow().len(), rig.seen.runs.borrow().len(), rig.seen.hearing.borrow().len()), (1, 1, 1));
    // SAFETY: a call on a handler that is alive, with a text that is NUL-ended.
    unsafe { rig.seen.scripts.borrow()[0].1.clone().Invoke(S_OK, w!("3")) }.expect("the id came");
    record.close();
    assert_eq!(*rig.seen.hearing_taken_back.borrow(), [stand_in::FIRST_REGISTRATION], "a page that is let go of lets go of its handler");
    assert!(rig.seen.scripts_taken_away.borrow().is_empty(), "and leaves the script to the web view that closes with it");
    assert_eq!(rig.seen.runs.borrow().len(), 1, "and tells no document to stop");
    assert!(rig.events.take().is_empty());
}

#[test]
fn a_failed_request_that_the_page_posts_reaches_the_window_as_a_row_that_holds_nothing_that_a_person_could_hold() {
    let rig = rig();
    let script = capture::shim(WORD);
    assert!(!script.is_empty());
    let record = Record::new(TAB, Box::new(rig.scripts));
    record.start(&script).expect("the web view took the three calls");
    assert_eq!(rig.seen.scripts.borrow()[0].0, script, "the script of the record is kept for the documents to come");
    assert_eq!(rig.seen.runs.borrow()[0].0, script, "and run in the one that is there");
    // SAFETY: a call on a handler that is alive, with a text that is NUL-ended.
    unsafe { rig.seen.scripts.borrow()[0].1.clone().Invoke(S_OK, w!("3")) }.expect("the id came");
    let handler = rig.seen.hearing.borrow()[0].1.clone();
    let say = |text: &str| {
        let arguments = stand_in::message_arguments(Some(text));
        // SAFETY: a call on a handler and on arguments that are alive, as the system makes it.
        unsafe { handler.Invoke(None::<&ICoreWebView2>, &arguments) }.expect("the handler took the message");
    };
    let secret = "S3CR3T";
    say(&format!(r#"{{"n":"{WORD}","k":"h"}}"#));
    // A page whose own script posts what the record's script would (the nonce can be read in the page) and an address that the script would have cut: the window cuts it again.
    say(&format!(r#"{{"n":"{WORD}","k":"s","i":1,"m":"get","u":"https://user:{secret}@api.test/items?token={secret}#top"}}"#));
    say(&format!(r#"{{"n":"{WORD}","k":"e","i":1,"s":503,"d":40}}"#));
    // A message with another word, and a request that went well: neither is a row.
    say(r#"{"n":"cp-other","k":"s","i":2,"m":"GET","u":"https://x.test/"}"#);
    say(&format!(r#"{{"n":"{WORD}","k":"s","i":3,"m":"GET","u":"https://api.test/fine"}}"#));
    say(&format!(r#"{{"n":"{WORD}","k":"e","i":3,"s":200,"d":4}}"#));
    let told = rig.events.take();
    assert_eq!(told.len(), 6, "every message that is a string reaches the window, which reads each as a stranger's: {told:?}");
    let mut found = capture::Capture::new(WORD.to_string());
    for (at, event) in told.iter().enumerate() {
        let Event::Script { tab, json } = event else { panic!("a message is told as a script's: {event:?}") };
        assert_eq!(*tab, TAB, "each message is labelled with the tab whose page said it");
        if let Some(seen) = capture::decode(json, WORD) {
            found.observe(at as u64 * 10, seen);
        }
    }
    assert!(found.hooked(), "the greeting came, so a record that finds nothing can say so");
    assert_eq!(found.seen(), 2, "the message with another word is not the record's");
    assert_eq!(found.rows().len(), 1, "the request that went well is no row");
    let row = &found.rows()[0];
    assert_eq!((row.method.as_str(), row.address.as_str(), row.outcome, row.took_ms), ("GET", "https://api.test/items", capture::Outcome::Status(503), 40));
    let rows: Vec<&capture::Row> = found.rows().iter().collect();
    let words = format!("{:?} {}", found.rows(), capture::report(&rows, "https://app.test/page", found.seen()));
    assert!(!words.contains(secret) && !words.contains("token") && !words.contains("user:"), "nothing that was in the address, past its path, is in what is kept or said: {words}");
    assert_eq!(found.stop(capture::Stop::Done), Some(capture::Stop::Done));
    assert_eq!(found.summary(), Some(capture::Summary::Failed { failed: 1, seen: 2 }));
    // The end: the handler goes, then the script of the documents to come, then the document that is there is told to stop.
    record.stop();
    assert_eq!(*rig.seen.hearing_taken_back.borrow(), [stand_in::FIRST_REGISTRATION]);
    assert_eq!(*rig.seen.scripts_taken_away.borrow(), ["3"]);
    let runs: Vec<String> = rig.seen.runs.borrow().iter().map(|(source, _)| source.clone()).collect();
    assert_eq!(runs, [script.as_str(), capture::UNSHIM]);
    say(&format!(r#"{{"n":"{WORD}","k":"s","i":9,"m":"GET","u":"https://api.test/late"}}"#));
    assert!(rig.events.take().is_empty(), "what the page says after the end is heard by nobody, even by a handler that the system still holds");
}
