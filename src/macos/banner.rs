//! The half of a banner's picture that talks to the system (b3508, `notify::picture`). GPUI's own post of a banner has the words and the buttons and no attachment, so a banner that has a picture is built here from the same calls
//! (`UNUserNotificationCenter`, `UNMutableNotificationContent`, `UNNotificationRequest`, `UNNotificationAction` and `UNNotificationCategory`) with one more, `UNNotificationAttachment`, and handed to the same center under the same name:
//! a press on it comes back through GPUI's own delegate as a press on one of GPUI's banners does, and a newer banner of the same name takes its place.
//!
//! The system answers on queues of its own, so each answer is waited for here for a bounded time, all of them together within `WAIT`. A system that does not answer in time turns the pictures off for the rest of the run, and a banner that
//! the system turns down is posted by GPUI, plain, as every banner was. A banner is built here only after the person has allowed banners (`allowed`): the first banner of a run that has not been allowed yet is GPUI's, which is the one that
//! asks the person, as it always did.
//!
//! Nothing here runs in a test: the build for scripts has stubs (`macos::post_banner`), a test of the picture stops at the request it builds (`picture::request_in`), and what the system does with a request is seen only in a real window.

use crate::notify::picture::{self, Request};
use block2::RcBlock;
use log::{info, warn};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::{NSError, NSString};
use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long one banner may keep the window's thread waiting for the system, for all its answers together.
const WAIT: Duration = Duration::from_millis(400);

/// The classes of the system that are asked for by name in more than one place here.
const CENTER: &CStr = c"UNUserNotificationCenter";
const ARRAY: &CStr = c"NSArray";
const MUTABLE_ARRAY: &CStr = c"NSMutableArray";

/// Set when the system did not answer within `WAIT`: no picture is tried again in this run.
static DOWN: AtomicBool = AtomicBool::new(false);

/// Set once the system has said that banners are allowed (`UNAuthorizationStatus` authorized, provisional or ephemeral), so that it is not asked again.
static ALLOWED: AtomicBool = AtomicBool::new(false);

/// Why a banner was not handed over: the system turned it down (the banner is GPUI's), or it did not answer in time (the pictures are off).
enum Failed {
    Refused(String),
    Stalled,
}

/// What an object that the system gave back is held in while a call waits for it: a set that the system made is read-only and may be read from any thread.
struct Held(Option<Retained<AnyObject>>);

// SAFETY: the set of categories that the center answers with is not changed by anyone after it is given; it crosses from the queue that answers to the thread that waits and is read there.
unsafe impl Send for Held {}

/// The time left of `WAIT`.
struct Wait {
    until: Instant,
}

impl Wait {
    fn from_now() -> Wait {
        Wait { until: Instant::now() + WAIT }
    }

    /// The answer that is sent into `heard`, or a stall when it does not come in time.
    fn hear<T>(&self, heard: &mpsc::Receiver<T>) -> Result<T, Failed> {
        heard.recv_timeout(self.until.saturating_duration_since(Instant::now())).map_err(|_| Failed::Stalled)
    }
}

/// Whether a banner with a picture can be tried in this run: the system has not stalled on one, the call is on the window's thread, the program is in an app bundle (the center ends the process of a program that is not,
/// as GPUI's own guard says) and the system has the center.
pub fn ready() -> bool {
    !DOWN.load(Ordering::Relaxed)
        && objc2::MainThreadMarker::new().is_some()
        && objc2_foundation::NSBundle::mainBundle().bundleIdentifier().is_some()
        && AnyClass::get(CENTER).is_some()
}

/// Hands `request` to the system. Whether it took it: false is a banner for GPUI to post, plain.
pub fn post(request: &Request) -> bool {
    match send(request) {
        Ok(()) => true,
        Err(Failed::Refused(why)) => {
            info!("a banner with a picture was not taken, so it is told without: {why}");
            false
        }
        Err(Failed::Stalled) => {
            DOWN.store(true, Ordering::Relaxed);
            warn!("the system did not answer a banner with a picture in time, so banners are told without one from now on");
            false
        }
    }
}

fn class(name: &'static CStr) -> Result<&'static AnyClass, Failed> {
    AnyClass::get(name).ok_or_else(|| Failed::Refused(["the system has no class", &*name.to_string_lossy()].join(" ")))
}

/// The one string that an `NSString` of the system holds, for a log line.
fn text_of(string: *mut AnyObject) -> String {
    // SAFETY: a non-null pointer that the system gives for an `NSString` property is a live `NSString` for the call.
    unsafe { string.cast::<NSString>().as_ref() }.map(|string| string.to_string()).unwrap_or_default()
}

/// The constant that names the type of an attachment's file in its options, which the framework exports as a pointer to an `NSString`. None where the framework does not have it: the system then reads the type from the file's
/// extension, and the file is a `.png`.
fn type_hint_key() -> Option<&'static AnyObject> {
    // SAFETY: `dlsym` gives the address of the exported variable, which holds a pointer to a constant `NSString`, or null where there is no such name.
    unsafe {
        let symbol = libc::dlsym(libc::RTLD_DEFAULT, c"UNNotificationAttachmentOptionsTypeHintKey".as_ptr());
        if symbol.is_null() {
            return None;
        }
        (*symbol.cast::<*const AnyObject>()).as_ref()
    }
}

fn send(request: &Request) -> Result<(), Failed> {
    let wait = Wait::from_now();
    let centers = class(CENTER)?;
    let center: Retained<AnyObject> = {
        // SAFETY: `+[UNUserNotificationCenter currentNotificationCenter]` is the shared center, which `ready` has made sure is there for a program in an app bundle.
        let center: Option<Retained<AnyObject>> = unsafe { msg_send![centers, currentNotificationCenter] };
        center.ok_or_else(|| Failed::Refused("the system has no notification center".to_string()))?
    };
    if !allowed(&center, &wait)? {
        return Err(Failed::Refused("banners are not allowed yet".to_string()));
    }
    let attachment = attachment_of(request)?;
    // SAFETY: every selector below is the framework's own, with the argument types that its header gives (`NSString`, `NSArray`, `NSSet`, `NSUInteger` for the option sets, a null trigger for a banner that is shown at once). Each object that
    // is made is held by its `Retained` for as long as it is used, and the main thread's run loop has the pool that the objects of the convenience constructors are put in.
    unsafe {
        let content: Retained<AnyObject> = msg_send![class(c"UNMutableNotificationContent")?, new];
        let _: () = msg_send![&*content, setTitle: &*NSString::from_str(&request.title)];
        if let Some(subtitle) = &request.subtitle {
            let _: () = msg_send![&*content, setSubtitle: &*NSString::from_str(subtitle)];
        }
        let _: () = msg_send![&*content, setBody: &*NSString::from_str(&request.body)];
        if let Some(thread) = &request.thread {
            let _: () = msg_send![&*content, setThreadIdentifier: &*NSString::from_str(thread)];
        }
        let pictures: Retained<AnyObject> = msg_send![class(ARRAY)?, arrayWithObject: &*attachment];
        let _: () = msg_send![&*content, setAttachments: &*pictures];
        if !request.buttons.is_empty() {
            let name = register_category(&center, request, &wait)?;
            let _: () = msg_send![&*content, setCategoryIdentifier: &*name];
        }
        let posted: Retained<AnyObject> = msg_send![
            class(c"UNNotificationRequest")?,
            requestWithIdentifier: &*NSString::from_str(&request.identifier),
            content: &*content,
            trigger: None::<&AnyObject>
        ];
        let (told, heard) = mpsc::channel::<Option<String>>();
        let done = RcBlock::new(move |error: *mut AnyObject| {
            let said = if error.is_null() {
                None
            } else {
                let words: *mut AnyObject = msg_send![error, localizedDescription];
                Some(text_of(words))
            };
            let _ = told.send(said);
        });
        let _: () = msg_send![&*center, addNotificationRequest: &*posted, withCompletionHandler: &*done];
        match wait.hear(&heard)? {
            None => Ok(()),
            Some(why) => Err(Failed::Refused(why)),
        }
    }
}

/// Whether the person has allowed banners: asked of the system once, and kept when it is yes. Not asked-yet is a no here, so that the first banner of a run is GPUI's, which asks the person.
fn allowed(center: &AnyObject, wait: &Wait) -> Result<bool, Failed> {
    if ALLOWED.load(Ordering::Relaxed) {
        return Ok(true);
    }
    let (told, heard) = mpsc::channel::<isize>();
    let answer = RcBlock::new(move |settings: *mut AnyObject| {
        // SAFETY: the settings object that the center answers with is live for the call; `authorizationStatus` is an `NSInteger`.
        let status: isize = if settings.is_null() { -1 } else { unsafe { msg_send![settings, authorizationStatus] } };
        let _ = told.send(status);
    });
    // SAFETY: `-getNotificationSettingsWithCompletionHandler:` takes a block that it copies for as long as it needs it.
    unsafe {
        let _: () = msg_send![center, getNotificationSettingsWithCompletionHandler: &*answer];
    }
    // 2 is allowed, 3 provisional and 4 ephemeral; 0 is not asked yet and 1 is refused.
    let allowed = matches!(wait.hear(&heard)?, 2..=4);
    if allowed {
        ALLOWED.store(true, Ordering::Relaxed);
    }
    Ok(allowed)
}

/// The attachment of the banner: the PNG at its path, under the banner's own name, with its type told where the framework gives the key. The system takes the file into its own keeping when it makes the attachment.
fn attachment_of(request: &Request) -> Result<Retained<AnyObject>, Failed> {
    let refused = |why: &str| Failed::Refused(why.to_string());
    let path = request.attachment.path.to_str().ok_or_else(|| refused("the picture's path is not text"))?;
    // SAFETY: `+[NSURL fileURLWithPath:]` and `+[NSDictionary dictionaryWithObject:forKey:]` take what they are given (the dictionary's key is the framework's own `NSString`), and
    // `+[UNNotificationAttachment attachmentWithIdentifier:URL:options:error:]` answers an attachment or fills the error.
    unsafe {
        let url: Retained<AnyObject> = msg_send![class(c"NSURL")?, fileURLWithPath: &*NSString::from_str(path)];
        let options: Option<Retained<AnyObject>> = match type_hint_key() {
            Some(key) => {
                let hint = NSString::from_str(request.attachment.type_hint);
                let dictionary: Retained<AnyObject> = msg_send![class(c"NSDictionary")?, dictionaryWithObject: &*hint, forKey: key];
                Some(dictionary)
            }
            None => None,
        };
        let made: Result<Retained<AnyObject>, Retained<NSError>> = msg_send![
            class(c"UNNotificationAttachment")?,
            attachmentWithIdentifier: &*NSString::from_str(&request.attachment.identifier),
            URL: &*url,
            options: options.as_deref(),
            error: _
        ];
        made.map_err(|error| Failed::Refused(error.localizedDescription().to_string()))
    }
}

/// Registers the buttons of `request` as a category of the center and gives its name. The center keeps ONE set of categories and `setNotificationCategories:` replaces the whole of it, so the set is read first and this category
/// is added to it: GPUI's own categories, and the ones of banners that are still on show, stay.
fn register_category(center: &AnyObject, request: &Request, wait: &Wait) -> Result<Retained<NSString>, Failed> {
    let name = NSString::from_str(&picture::category_name(&request.buttons));
    let (told, heard) = mpsc::channel::<Held>();
    let answer = RcBlock::new(move |set: *mut AnyObject| {
        // SAFETY: a non-null set that the center answers with is live for the call, and `retain` keeps it for as long as the waiting thread reads it.
        let _ = told.send(Held(unsafe { Retained::retain(set) }));
    });
    // SAFETY: `-getNotificationCategoriesWithCompletionHandler:` takes a block that it copies for as long as it needs it.
    unsafe {
        let _: () = msg_send![center, getNotificationCategoriesWithCompletionHandler: &*answer];
    }
    let Held(before) = wait.hear(&heard)?;
    // SAFETY: the selectors are the framework's and Foundation's own, with the types that their headers give; the objects are held by their `Retained` while they are used.
    unsafe {
        let actions: Retained<AnyObject> = msg_send![class(MUTABLE_ARRAY)?, arrayWithCapacity: request.buttons.len()];
        for (id, label) in &request.buttons {
            let action: Option<Retained<AnyObject>> = msg_send![
                class(c"UNNotificationAction")?,
                actionWithIdentifier: &*NSString::from_str(id),
                title: &*NSString::from_str(label),
                options: 0usize
            ];
            if let Some(action) = action {
                let _: () = msg_send![&*actions, addObject: &*action];
            }
        }
        let no_intents: Retained<AnyObject> = msg_send![class(ARRAY)?, array];
        let category: Retained<AnyObject> = msg_send![
            class(c"UNNotificationCategory")?,
            categoryWithIdentifier: &*name,
            actions: &*actions,
            intentIdentifiers: &*no_intents,
            options: 0usize
        ];
        let kept: Retained<AnyObject> = msg_send![class(MUTABLE_ARRAY)?, arrayWithCapacity: 1usize];
        if let Some(before) = before {
            let all: Retained<AnyObject> = msg_send![&*before, allObjects];
            let count: usize = msg_send![&*all, count];
            for at in 0..count {
                let item: *mut AnyObject = msg_send![&*all, objectAtIndex: at];
                if item.is_null() {
                    continue;
                }
                let named: *mut AnyObject = msg_send![item, identifier];
                let same: Bool = msg_send![named, isEqualToString: &*name];
                if !same.as_bool() {
                    let _: () = msg_send![&*kept, addObject: item];
                }
            }
        }
        let _: () = msg_send![&*kept, addObject: &*category];
        let set: Retained<AnyObject> = msg_send![class(c"NSSet")?, setWithArray: &*kept];
        let _: () = msg_send![center, setNotificationCategories: &*set];
    }
    Ok(name)
}
