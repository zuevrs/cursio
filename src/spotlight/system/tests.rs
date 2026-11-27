//! The half of Spotlight's index that talks to the system (`spotlight/system.rs`, b2583), as far as it can be seen without the index itself: the items that would be given are made and read back, the two words that a press on
//! a result is told in are the framework's own, a press is answered as the system asks it, and the method that answers it is added to a class with the types that the system calls it with. The index of this Mac is never given anything here.

use super::*;
use crate::deeplink::Link;
use objc2::ClassType;
use objc2::runtime::ClassBuilder;
use objc2_foundation::NSObject;
use std::ffi::CStr;
use std::sync::OnceLock;
use std::time::Duration;

fn entry(number: u64, name: &str) -> Entry {
    Entry {
        link: format!("cursio://thread?agent=claude&session=t{number}"),
        name: name.to_string(),
        detail: "Claude Code \u{b7} api".to_string(),
        keywords: vec!["api".to_string(), "Claude Code".to_string(), "cursio".to_string(), "Thread".to_string()],
        at: UNIX_EPOCH + Duration::from_secs(1_700_000_000 + number),
    }
}

/// An `NSString` that a framework exports as a constant, by the name of the constant.
fn exported(name: &CStr) -> Option<String> {
    assert!(AnyClass::get(c"CSSearchableIndex").is_some(), "the framework of the index is part of this program");
    // SAFETY: `dlsym` gives the address of an exported variable, which holds a pointer to a constant `NSString`, or null where there is no such name.
    unsafe {
        let symbol = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr());
        if symbol.is_null() {
            return None;
        }
        (*symbol.cast::<*const NSString>()).as_ref().map(|text| text.to_string())
    }
}

/// An `NSUserActivity` of this type with this user info, as the system makes one for a press on a result.
fn activity_of(kind: &str, info: Option<&AnyObject>) -> Retained<AnyObject> {
    let class = AnyClass::get(c"NSUserActivity").expect("Foundation has user activities");
    // SAFETY: `-initWithActivityType:` takes an `NSString`, and `-setUserInfo:` an `NSDictionary`.
    unsafe {
        let allocated: Allocated<AnyObject> = msg_send![class, alloc];
        let activity: Retained<AnyObject> = msg_send![allocated, initWithActivityType: &*NSString::from_str(kind)];
        if let Some(info) = info {
            let _: () = msg_send![&*activity, setUserInfo: info];
        }
        activity
    }
}

/// A dictionary of one key and one value.
fn dictionary(key: &str, value: &AnyObject) -> Retained<AnyObject> {
    let class = AnyClass::get(c"NSDictionary").expect("Foundation has dictionaries");
    // SAFETY: `+dictionaryWithObject:forKey:` takes an object and a key that is copied.
    unsafe { msg_send![class, dictionaryWithObject: value, forKey: &*NSString::from_str(key)] }
}

/// What a press with this activity does: whether it was taken, and what was handed over.
fn pressed(activity: *mut AnyObject) -> (bool, Vec<Handed>) {
    let mut handed = Vec::new();
    let taken = continued(activity, |link| handed.push(link));
    (taken, handed)
}

#[test]
fn the_two_words_of_a_press_on_a_result_are_the_ones_that_the_framework_exports() {
    assert_eq!(exported(c"CSSearchableItemActionType").as_deref(), Some(ACTION_TYPE));
    assert_eq!(exported(c"CSSearchableItemActivityIdentifier").as_deref(), Some(IDENTIFIER_KEY));
}

#[test]
fn an_item_is_known_by_its_link_and_carries_the_name_and_the_projects_and_the_words_and_the_time() {
    let items = items_of(&[entry(7, "fix the build"), entry(3, "an older one")]).expect("the items are made");
    assert_eq!(items.len(), 2);
    let item = items.objectAtIndex(0);
    // SAFETY: the properties read are the framework's own: strings, an array of them, dates and an attribute set.
    unsafe {
        let id: Retained<NSString> = msg_send![&*item, uniqueIdentifier];
        let domain: Retained<NSString> = msg_send![&*item, domainIdentifier];
        assert_eq!(id.to_string(), "cursio://thread?agent=claude&session=t7");
        assert_eq!(domain.to_string(), DOMAIN);
        let set: Retained<AnyObject> = msg_send![&*item, attributeSet];
        let title: Retained<NSString> = msg_send![&*set, title];
        let detail: Retained<NSString> = msg_send![&*set, contentDescription];
        let words: Retained<NSArray<NSString>> = msg_send![&*set, keywords];
        assert_eq!(title.to_string(), "fix the build");
        assert_eq!(detail.to_string(), "Claude Code \u{b7} api");
        assert_eq!(words.iter().map(|word| word.to_string()).collect::<Vec<_>>(), ["api", "Claude Code", "cursio", "Thread"]);
        let changed: Retained<AnyObject> = msg_send![&*set, contentModificationDate];
        let since_1970: f64 = msg_send![&*changed, timeIntervalSince1970];
        assert_eq!(since_1970, 1_700_000_007.0);
        // The item outlives a month, which is what the system keeps one for by itself: the Threads are given again every run, and a Mac that is not used for a while is not emptied.
        let expires: Retained<AnyObject> = msg_send![&*item, expirationDate];
        let left: f64 = msg_send![&*expires, timeIntervalSinceNow];
        let day = 24.0 * 3600.0;
        assert!(left > 89.0 * day && left < 91.0 * day, "{} days", left / day);
    }
}

#[test]
fn nothing_is_given_to_the_index_by_a_program_that_is_not_an_app_bundle_or_is_a_test() {
    assert!(!available());
    assert!(give(&[entry(1, "one")]).is_err());
    assert!(items_of(&[]).is_err(), "no items is nothing to give");
}

#[test]
fn a_press_on_a_result_of_a_thread_is_taken_and_hands_over_that_thread_as_a_link() {
    let link = NSString::from_str("cursio://thread?agent=claude&session=abc-123");
    let info = dictionary(IDENTIFIER_KEY, &link);
    let activity = activity_of(ACTION_TYPE, Some(&*info));
    let (taken, handed) = pressed(Retained::as_ptr(&activity).cast_mut());
    assert!(taken);
    assert_eq!(handed, vec![Ok(Link::Thread { agent: "claude".to_string(), session: "abc-123".to_string(), message: None })]);
}

#[test]
fn a_press_that_is_not_on_a_thread_of_ours_is_left_to_the_system_and_hands_nothing_over() {
    let thread = NSString::from_str("cursio://thread?agent=claude&session=abc-123");
    let prompt = NSString::from_str("cursio://prompt?text=hello");
    let site = NSString::from_str("https://example.com/");
    let number: Retained<AnyObject> = unsafe { msg_send![AnyClass::get(c"NSNumber").expect("Foundation has numbers"), numberWithInt: 5i32] };
    let with = |kind: &str, key: &str, value: &AnyObject| {
        let info = dictionary(key, value);
        let activity = activity_of(kind, Some(&*info));
        pressed(Retained::as_ptr(&activity).cast_mut())
    };
    // Another kind of activity that carries the same words is not a result of the index.
    assert_eq!(with("com.example.other", IDENTIFIER_KEY, &thread), (false, vec![]));
    // The words of the item are under another key, or are not text, or are no Thread: the press is not ours to act on.
    assert_eq!(with(ACTION_TYPE, "another key", &thread), (false, vec![]));
    assert_eq!(with(ACTION_TYPE, IDENTIFIER_KEY, &number), (false, vec![]));
    assert_eq!(with(ACTION_TYPE, IDENTIFIER_KEY, &prompt), (false, vec![]));
    assert_eq!(with(ACTION_TYPE, IDENTIFIER_KEY, &site), (false, vec![]));
    // No user info at all, and no activity at all.
    let bare = activity_of(ACTION_TYPE, None);
    assert_eq!(pressed(Retained::as_ptr(&bare).cast_mut()), (false, vec![]));
    assert_eq!(pressed(std::ptr::null_mut()), (false, vec![]));
}

/// A class of this test's own that stands for the application's delegate.
fn delegate_class() -> &'static AnyClass {
    static MADE: OnceLock<&'static AnyClass> = OnceLock::new();
    MADE.get_or_init(|| ClassBuilder::new(c"CursioSpotlightTestDelegate", NSObject::class()).expect("the name is free").register())
}

#[test]
fn the_method_that_answers_a_press_is_added_with_the_types_that_the_system_calls_it_with_and_is_answered() {
    let class = delegate_class();
    assert!(class.instance_method(selection_selector()).is_none());
    assert!(add_selection_to(class));
    let method = class.instance_method(selection_selector()).expect("the method is there");
    // The receiver and the selector, then the application, the activity and the block.
    assert_eq!(method.arguments_count(), 5);
    assert_eq!(method.return_type().to_str().unwrap(), Bool::ENCODING.to_string());
    let types: Vec<String> = (0..5).map(|at| method.argument_type(at).expect("an argument").to_str().unwrap().to_string()).collect();
    assert_eq!(types, ["@", ":", "@", "@", "@?"]);
    assert!(!add_selection_to(class), "a class that has the method is not given another");
    // Asked as the system asks it, a press that is not ours is not taken.
    let delegate: Retained<AnyObject> = unsafe { msg_send![class, new] };
    let none = std::ptr::null_mut::<AnyObject>();
    let restore = RcBlock::new(|_: *mut AnyObject| {});
    let elsewhere = activity_of("com.example.other", None);
    // SAFETY: the method that was added takes the application, the activity and a block, and answers a BOOL.
    unsafe {
        let nothing: Bool = msg_send![&*delegate, application: none, continueUserActivity: none, restorationHandler: &*restore];
        let other: Bool = msg_send![&*delegate, application: none, continueUserActivity: &*elsewhere, restorationHandler: &*restore];
        assert!(!nothing.as_bool() && !other.as_bool());
    }
}

#[test]
fn the_delegate_that_gpui_makes_is_the_class_that_is_asked_for_and_does_not_answer_a_press_yet() {
    let class = AnyClass::get(c"GPUIApplicationDelegate").expect("GPUI registers its delegate when the program loads");
    // If GPUI answers it one day, the method added here is refused and a press on a result would only bring the program forward: this says so.
    assert!(class.instance_method(selection_selector()).is_none());
}
