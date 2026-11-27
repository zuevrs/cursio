//! The half of Spotlight's index that talks to the system (b2583): the items are made and given to `CSSearchableIndex`, and the press on a result is heard by the application's delegate.
//!
//! The program links CoreSpotlight, which every Mac that runs it has, and asks for the classes of the framework by name, as the banners' are asked for (`macos/banner.rs`). Nothing here reaches the index
//! in a program that is not an app bundle (the system keeps an index for an app, and a build that is run from its folder, a test or a script is none). The application's delegate is GPUI's own class, which does not know of a press on a result:
//! the method that answers it is added to the class before the application runs.

use super::{Entry, Handed};
use block2::RcBlock;
use log::warn;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{Encode, msg_send, sel};
use objc2_foundation::{NSArray, NSError, NSString};
use std::ffi::CString;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{SystemTime, UNIX_EPOCH};

// The index and the classes of its items are in CoreSpotlight (which brings UniformTypeIdentifiers with it): the program links the framework so that its classes are there when they are asked for.
#[link(name = "CoreSpotlight", kind = "framework")]
unsafe extern "C" {}

/// The name that groups the items of this program in the index: one delete by it takes all of them away, whatever their identifiers were, before the ones that are there now are given.
const DOMAIN: &str = "dev.cursio.threads";

/// What kind of thing an item is, for the system to sort a result by: content that has a name and no file.
const CONTENT_TYPE: &str = "public.content";

/// The two words that a press on a result is told in: the type of the activity that the system starts the program with (the value of `CSSearchableItemActionType`) and the key under which its user info carries the identifier that the item was
/// given (the value of `CSSearchableItemActivityIdentifier`). They are the framework's constants; a test reads the constants and says that these are the same.
const ACTION_TYPE: &str = "com.apple.corespotlightitem";
const IDENTIFIER_KEY: &str = "kCSSearchableItemActivityIdentifier";

/// How long an item stays in the index if the program is not run again to give it anew: the system's own is a month.
const KEPT_FOR: f64 = 90.0 * 24.0 * 3600.0;

/// Whether the program is an app bundle: the one that the system keeps an index for.
fn bundled() -> bool {
    objc2_foundation::NSBundle::mainBundle().bundleIdentifier().is_some()
}

/// Whether the index can be given Threads in this run. A test never reaches the index of the Mac that runs it, whatever it is run in.
pub fn available() -> bool {
    !cfg!(test) && bundled()
}

/// The seconds from 1970 of a time, for a date of the system.
fn seconds(at: SystemTime) -> f64 {
    at.duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64())
}

/// The system's class of dates: the index is given a date for the last change of a Thread and one for when its item goes away.
fn dates() -> Option<&'static AnyClass> {
    AnyClass::get(c"NSDate")
}

/// What the attributes of one item are, as the index reads them: the name, the line under it, the words that find it and when it last changed.
fn attributes_of(entry: &Entry) -> Option<Retained<AnyObject>> {
    let kinds = AnyClass::get(c"UTType")?;
    let sets = AnyClass::get(c"CSSearchableItemAttributeSet")?;
    let dates = dates()?;
    // SAFETY: every selector below is the framework's own, with the types that its header gives: `NSString`, `NSArray` of them and `NSDate` for the properties, an `NSString` identifier for the type. Each object that is made is held by its
    // `Retained` for as long as it is used.
    unsafe {
        let kind: Option<Retained<AnyObject>> = msg_send![kinds, typeWithIdentifier: &*NSString::from_str(CONTENT_TYPE)];
        let allocated: Allocated<AnyObject> = msg_send![sets, alloc];
        let set: Option<Retained<AnyObject>> = msg_send![allocated, initWithContentType: &*kind?];
        let set = set?;
        let _: () = msg_send![&*set, setTitle: &*NSString::from_str(&entry.name)];
        let _: () = msg_send![&*set, setContentDescription: &*NSString::from_str(&entry.detail)];
        let words: Vec<Retained<NSString>> = entry.keywords.iter().map(|word| NSString::from_str(word)).collect();
        let _: () = msg_send![&*set, setKeywords: &*NSArray::from_retained_slice(&words)];
        let changed: Retained<AnyObject> = msg_send![dates, dateWithTimeIntervalSince1970: seconds(entry.at)];
        let _: () = msg_send![&*set, setContentModificationDate: &*changed];
        Some(set)
    }
}

/// The items of `entries`, each known by its link. One whose attributes the system could not make is left out.
pub(super) fn items_of(entries: &[Entry]) -> Result<Retained<NSArray<AnyObject>>, String> {
    let items = AnyClass::get(c"CSSearchableItem").ok_or("the system has no index of things to search")?;
    let dates = dates().ok_or("the system has no dates")?;
    let mut made: Vec<Retained<AnyObject>> = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(set) = attributes_of(entry) else { continue };
        // SAFETY: `-initWithUniqueIdentifier:domainIdentifier:attributeSet:` takes two `NSString`s and the attribute set, and `-setExpirationDate:` an `NSDate`; each object is held by its `Retained` while it is used.
        let item: Option<Retained<AnyObject>> = unsafe {
            let allocated: Allocated<AnyObject> = msg_send![items, alloc];
            let item: Option<Retained<AnyObject>> = msg_send![
                allocated,
                initWithUniqueIdentifier: &*NSString::from_str(&entry.link),
                domainIdentifier: &*NSString::from_str(DOMAIN),
                attributeSet: &*set
            ];
            if let Some(item) = &item {
                let expires: Retained<AnyObject> = msg_send![dates, dateWithTimeIntervalSinceNow: KEPT_FOR];
                let _: () = msg_send![&**item, setExpirationDate: &*expires];
            }
            item
        };
        made.extend(item);
    }
    if made.is_empty() {
        return Err("no item could be made".to_string());
    }
    Ok(NSArray::from_retained_slice(&made))
}

/// What the index told of a call, in a line for the log: none when it took it.
fn failure(error: *mut NSError) -> Option<String> {
    // SAFETY: the index passes the error of a call, which is live for the length of the block, or null where there is none.
    unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string())
}

/// Gives `entries` to the index: the items of this program that it has are taken away by their domain, and these are put in their place. The call returns when both are handed over; the index takes them in its own time.
pub fn give(entries: &[Entry]) -> Result<(), String> {
    if !available() {
        return Err("the program is no app bundle so the system keeps no index for it".to_string());
    }
    let items = items_of(entries)?;
    let class = AnyClass::get(c"CSSearchableIndex").ok_or("the system has no index of things to search")?;
    // SAFETY: `+isIndexingAvailable` and `+defaultSearchableIndex` are the framework's class methods, and the index that the second gives is shared by every thread.
    let index: Retained<AnyObject> = unsafe {
        let available: Bool = msg_send![class, isIndexingAvailable];
        if !available.as_bool() {
            return Err("the system does not index for this account".to_string());
        }
        let index: Option<Retained<AnyObject>> = msg_send![class, defaultSearchableIndex];
        index.ok_or("the system gave no index")?
    };
    let taken = index.clone();
    let indexed = RcBlock::new(|error: *mut NSError| {
        if let Some(why) = failure(error) {
            warn!("the index of Spotlight did not take the Threads: {why}");
        }
    });
    let deleted = RcBlock::new(move |error: *mut NSError| {
        if let Some(why) = failure(error) {
            warn!("the index of Spotlight did not take the old Threads away: {why}");
        }
        // SAFETY: `-indexSearchableItems:completionHandler:` takes an `NSArray` of items and a block that it copies for as long as it needs it.
        unsafe {
            let _: () = msg_send![&*taken, indexSearchableItems: &*items, completionHandler: &*indexed];
        }
    });
    // SAFETY: `-deleteSearchableItemsWithDomainIdentifiers:completionHandler:` takes an `NSArray` of `NSString`s and a block that it copies for as long as it needs it.
    unsafe {
        let domains = NSArray::from_retained_slice(&[NSString::from_str(DOMAIN)]);
        let _: () = msg_send![&*index, deleteSearchableItemsWithDomainIdentifiers: &*domains, completionHandler: &*deleted];
    }
    Ok(())
}

/// The identifier of the item that a press on a result of the index is about: the activity must be the one that a result starts the program with, and carry an identifier that is text.
fn identifier_of(activity: *mut AnyObject) -> Option<String> {
    // SAFETY: the system passes a live `NSUserActivity` to the delegate, or null where there is none. `activityType` is an `NSString`, `userInfo` an `NSDictionary` or nil, and `objectForKey:` of one gives an object or nil.
    unsafe {
        let activity = activity.as_ref()?;
        let kind: Option<Retained<NSString>> = msg_send![activity, activityType];
        if kind?.to_string() != ACTION_TYPE {
            return None;
        }
        let info: Option<Retained<AnyObject>> = msg_send![activity, userInfo];
        let value: Option<Retained<AnyObject>> = msg_send![&*info?, objectForKey: &*NSString::from_str(IDENTIFIER_KEY)];
        Some(value?.downcast::<NSString>().ok()?.to_string())
    }
}

/// What a press on a result does: a Thread of ours is given to `give` as a link, and the press is taken; any other activity is none of ours and is left to the system.
pub(super) fn continued(activity: *mut AnyObject, give: impl FnOnce(Handed)) -> bool {
    let Some(handed) = identifier_of(activity).and_then(|identifier| super::thread_of(&identifier)) else { return false };
    give(handed);
    true
}

/// `-application:continueUserActivity:restorationHandler:` of the application's delegate. The window is handed the link as it is handed one that the system gave (`open_paths::hand_over_links`), so that a program that was not running opens
/// the Thread once its window is there. No panic goes back into the system.
extern "C" fn continue_user_activity(_this: *mut AnyObject, _cmd: Sel, _application: *mut AnyObject, activity: *mut AnyObject, _restore: *mut AnyObject) -> Bool {
    let taken = catch_unwind(AssertUnwindSafe(|| continued(activity, |handed| crate::open_paths::hand_over_links([handed])))).unwrap_or(false);
    Bool::new(taken)
}

/// The selector that the system asks the delegate with when a result of the index is pressed.
pub(super) fn selection_selector() -> Sel {
    sel!(application:continueUserActivity:restorationHandler:)
}

/// Adds the method that answers a press on a result to `class`. False where it was not added: the class has the method already, or the runtime refused it.
pub(super) fn add_selection_to(class: &AnyClass) -> bool {
    type Answer = extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject, *mut AnyObject) -> Bool;
    // The method returns a BOOL, takes the application, the activity and a block, and the runtime reads the types of a method from this text: the return, then the receiver and the selector, then the three.
    let Ok(types) = CString::new(format!("{}@:@@@?", Bool::ENCODING)) else { return false };
    let method: Answer = continue_user_activity;
    // SAFETY: an `Imp` is the runtime's own type for the address of any method, whatever its arguments are; the function has the five of the selector with the receiver and the selector first.
    let imp = unsafe { std::mem::transmute::<Answer, Imp>(method) };
    // SAFETY: `class_addMethod` adds a method to a class that was registered and is not in use as a superclass of one that is being made; it keeps the text of the types by copying it. The class is not changed in any way that Rust can see.
    unsafe { objc2::ffi::class_addMethod(std::ptr::from_ref(class).cast_mut(), selection_selector(), imp, types.as_ptr()) }.as_bool()
}

/// The application's delegate hears a press on a result: the method is added to GPUI's delegate, which is made when the application runs. False where there is no such class.
pub fn hear_selection() -> bool {
    AnyClass::get(c"GPUIApplicationDelegate").is_some_and(add_selection_to)
}

#[cfg(test)]
mod tests;
