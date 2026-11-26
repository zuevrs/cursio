//! What the Services menu's answers read off a pasteboard, and that the provider answers the messages that `Info.plist` names (b2582). The system's own pasteboard is
//! not asked for: it is the pasteboard server's, which a test run has no part in. A stand-in that answers the two messages the code sends (`pasteboardItems` and
//! `stringForType:`) holds what the system would, and the code reads it as it reads the system's.

use crate::open_door::OLD_TEXT_TYPE;
use crate::services::{Provider, text_on, urls_on};
use objc2::rc::Retained;
use objc2::{AllocAnyThread, ClassType, DefinedClass, define_class, msg_send, sel};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString};

/// What one item of a pasteboard holds: the type it is of and its text.
struct Typed {
    kind: &'static str,
    text: String,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Item` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "CursioServicesTestItem"]
    #[ivars = Typed]
    struct Item;

    unsafe impl NSObjectProtocol for Item {}

    impl Item {
        #[unsafe(method_id(stringForType:))]
        fn string_for_type(&self, kind: &NSString) -> Option<Retained<NSString>> {
            let held = self.ivars();
            (kind.to_string() == held.kind).then(|| NSString::from_str(&held.text))
        }
    }
);

/// What a pasteboard holds: its text under each type it has, and the addresses of its items.
struct Held {
    words: Vec<(&'static str, String)>,
    urls: Vec<String>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Board` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "CursioServicesTestBoard"]
    #[ivars = Held]
    struct Board;

    unsafe impl NSObjectProtocol for Board {}

    impl Board {
        #[unsafe(method_id(stringForType:))]
        fn string_for_type(&self, kind: &NSString) -> Option<Retained<NSString>> {
            let kind = kind.to_string();
            self.ivars().words.iter().find(|(name, _)| *name == kind).map(|(_, text)| NSString::from_str(text))
        }

        #[unsafe(method_id(pasteboardItems))]
        fn pasteboard_items(&self) -> Option<Retained<NSArray<NSObject>>> {
            let items: Vec<Retained<NSObject>> = self.ivars().urls.iter().map(|url| Retained::into_super(item(url))).collect();
            Some(NSArray::from_retained_slice(&items))
        }
    }
);

fn item(url: &str) -> Retained<Item> {
    let this = Item::alloc().set_ivars(Typed { kind: "public.file-url", text: url.to_string() });
    // SAFETY: `NSObject`'s `init` is its designated initializer.
    unsafe { msg_send![super(this), init] }
}

fn board(words: &[(&'static str, &str)], urls: &[&str]) -> Retained<Board> {
    let this = Board::alloc().set_ivars(Held { words: words.iter().map(|(kind, text)| (*kind, text.to_string())).collect(), urls: urls.iter().map(|url| url.to_string()).collect() });
    // SAFETY: `NSObject`'s `init` is its designated initializer.
    unsafe { msg_send![super(this), init] }
}

#[test]
fn the_words_of_a_pasteboard_are_read_as_plain_text_and_where_it_has_the_old_name_of_the_type_as_that() {
    let new = board(&[("public.utf8-plain-text", "selected words")], &[]);
    assert_eq!(text_on(&new).as_deref(), Some("selected words"));
    let old = board(&[(OLD_TEXT_TYPE, "older program")], &[]);
    assert_eq!(text_on(&old).as_deref(), Some("older program"));
    let both = board(&[(OLD_TEXT_TYPE, "old"), ("public.utf8-plain-text", "new")], &[]);
    assert_eq!(text_on(&both).as_deref(), Some("new"), "the system's name is asked first");
    let neither = board(&[("public.rtf", "{\\rtf1}")], &[]);
    assert_eq!(text_on(&neither), None, "words of another type are not read");
}

#[test]
fn the_words_keep_their_letters_and_their_line_breaks_as_they_came() {
    let words = "\u{043F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442} \u{2713}\nsecond line\r\nthird";
    let found = board(&[("public.utf8-plain-text", words)], &[]);
    assert_eq!(text_on(&found).as_deref(), Some(words));
}

#[test]
fn the_addresses_of_a_pasteboard_are_those_of_its_items_in_order_and_none_where_it_has_no_items() {
    let found = board(&[], &["file:///tmp/one.txt", "file:///tmp/My%20Notes/two.md"]);
    assert_eq!(urls_on(&found), vec!["file:///tmp/one.txt".to_string(), "file:///tmp/My%20Notes/two.md".to_string()]);
    assert_eq!(urls_on(&board(&[], &[])), Vec::<String>::new());
}

#[test]
fn what_is_read_off_a_pasteboard_is_read_as_the_window_reads_it() {
    // The words of the pasteboard become a prompt that a new Thread takes, and its addresses become paths: the whole road but the system's own call.
    let found = board(&[("public.utf8-plain-text", "  why does this fail?\n")], &["file:///tmp/log%20one.txt"]);
    let words = text_on(&found).expect("the pasteboard holds words");
    assert_eq!(crate::deeplink::selection(&words), Ok(crate::deeplink::Link::Prompt("why does this fail?".to_string())));
    assert_eq!(
        crate::deeplink::files(&urls_on(&found)),
        Ok(crate::deeplink::Link::Files(vec![std::path::PathBuf::from("/tmp/log one.txt")]))
    );
}

#[test]
fn the_provider_answers_every_message_that_the_plist_names() {
    let class = Provider::class();
    assert!(class.responds_to(sel!(openInCursio:userData:error:)), "Open in Cursio");
    assert!(class.responds_to(sel!(askInCursio:userData:error:)), "Ask the agent in Cursio");
    assert!(class.responds_to(sel!(attachToCursio:userData:error:)), "Attach to a Cursio Thread");
    assert!(!class.responds_to(sel!(sendToCursio:userData:error:)), "a message that no entry names is not answered");
}
