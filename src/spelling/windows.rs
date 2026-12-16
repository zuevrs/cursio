//! The checker of Windows, `ISpellChecker`, asked through COM as the taskbar's object is (`os_taskbar.rs`): the one that the system's own apps use, with the languages whose dictionaries
//! the person has installed. It is asked in two of them, the language of the person's region and English, and a word is wrong only where both say so, since a word of one of the two is a
//! word.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::ops::Range;
use std::{ptr, slice};

use super::Dictionary;
use super::system::{Units, both, tag_of};

type HResult = i32;

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// `CLSID_SpellCheckerFactory`: the object that the checkers are asked of.
static CLSID_SPELL_CHECKER_FACTORY: Guid = Guid { data1: 0x7ab3_6653, data2: 0x1796, data3: 0x484b, data4: [0xbd, 0xfa, 0xe7, 0x4f, 0x1d, 0xb7, 0xc1, 0xdc] };
/// `IID_ISpellCheckerFactory`.
static IID_ISPELL_CHECKER_FACTORY: Guid = Guid { data1: 0x8e01_8a9d, data2: 0x2415, data3: 0x4677, data4: [0xbf, 0x08, 0x79, 0x4e, 0xa6, 0x1f, 0x94, 0xbb] };

const COINIT_APARTMENTTHREADED: u32 = 0x2;
const CLSCTX_INPROC_SERVER: u32 = 0x1;
const RPC_E_CHANGED_MODE: HResult = 0x8001_0106_u32 as HResult;
const S_OK: HResult = 0;
/// The `CORRECTIVE_ACTION`s that name a word that is wrong: it has suggestions, or it has one replacement. A word typed twice is `DELETE` (3), and a text with no fault is `NONE` (0).
const GET_SUGGESTIONS: i32 = 1;
const REPLACE: i32 = 2;
/// The most that is read from one answer, whatever the system keeps giving: a text has no more faults than words, and nobody reads more offers than this.
const MOST_FAULTS: usize = 4_096;
const MOST_OFFERS: usize = 16;
const LOCALE_NAME_MAX_LENGTH: usize = 85;

/// The three methods that every COM object starts with.
#[repr(C)]
struct Unknown {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(this: *mut c_void) -> u32,
}

/// The methods of `ISpellCheckerFactory` in their order. Only the ones that are called have a type; the others only keep the place.
#[repr(C)]
struct FactoryMethods {
    unknown: Unknown,
    // SupportedLanguages.
    not_called: *const c_void,
    is_supported: unsafe extern "system" fn(this: *mut c_void, tag: *const u16, supported: *mut i32) -> HResult,
    create_spell_checker: unsafe extern "system" fn(this: *mut c_void, tag: *const u16, checker: *mut *mut c_void) -> HResult,
}

/// The methods of `ISpellChecker` in their order, as far as the ones that are called.
#[repr(C)]
struct CheckerMethods {
    unknown: Unknown,
    // LanguageTag.
    not_called: *const c_void,
    check: unsafe extern "system" fn(this: *mut c_void, text: *const u16, faults: *mut *mut c_void) -> HResult,
    suggest: unsafe extern "system" fn(this: *mut c_void, word: *const u16, offers: *mut *mut c_void) -> HResult,
}

/// The methods of `IEnumSpellingError`.
#[repr(C)]
struct FaultsMethods {
    unknown: Unknown,
    next: unsafe extern "system" fn(this: *mut c_void, fault: *mut *mut c_void) -> HResult,
}

/// The methods of `ISpellingError`.
#[repr(C)]
struct FaultMethods {
    unknown: Unknown,
    start_index: unsafe extern "system" fn(this: *mut c_void, start: *mut u32) -> HResult,
    length: unsafe extern "system" fn(this: *mut c_void, length: *mut u32) -> HResult,
    corrective_action: unsafe extern "system" fn(this: *mut c_void, action: *mut i32) -> HResult,
}

/// The methods of `IEnumString`, which the offers come in.
#[repr(C)]
struct OffersMethods {
    unknown: Unknown,
    next: unsafe extern "system" fn(this: *mut c_void, wanted: u32, items: *mut *mut u16, got: *mut u32) -> HResult,
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *const c_void, flags: u32) -> HResult;
    fn CoCreateInstance(class: *const Guid, outer: *mut c_void, context: u32, interface: *const Guid, object: *mut *mut c_void) -> HResult;
    fn CoTaskMemFree(memory: *mut c_void);
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
}

/// The text as the calls take it: UTF-16, ended by a zero.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The name of the language of the person's region, as `ru-RU`.
fn user_locale() -> Option<String> {
    let mut name = [0_u16; LOCALE_NAME_MAX_LENGTH];
    // SAFETY: `name` has the room that the call is told it has, and it writes no more than that.
    let len = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    // The count has the zero that ends the name in it.
    (len > 1).then(|| String::from_utf16_lossy(&name[..len as usize - 1]))
}

/// A COM object, with the one reference that the call that made it gave, let go when it is dropped. `T` is the table of its methods.
struct Com<T> {
    object: *mut c_void,
    methods: PhantomData<T>,
}

impl<T> Com<T> {
    /// # Safety
    /// `object` is a live COM object that holds a reference for this to let go, and the table of its methods is a `T`.
    unsafe fn of(object: *mut c_void) -> Com<T> {
        Com { object, methods: PhantomData }
    }

    fn methods(&self) -> &T {
        // SAFETY: the first word of a COM object is the pointer to the table of its methods, which lives as long as the object does.
        unsafe { &**self.object.cast::<*const T>() }
    }
}

impl<T> Drop for Com<T> {
    fn drop(&mut self) {
        // SAFETY: every table starts with the methods of `IUnknown`, and the object is ours, with the one reference that `of` was given.
        unsafe {
            let unknown = &**self.object.cast::<*const Unknown>();
            (unknown.release)(self.object);
        }
    }
}

/// A string that a call made with `CoTaskMemAlloc`, copied out and freed.
///
/// # Safety
/// `item` is not null and ends in a zero, and nothing else frees it.
unsafe fn take(item: *mut u16) -> String {
    // SAFETY: the string is read as far as its zero, which `item` has.
    let text = unsafe {
        let mut len = 0;
        while *item.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(slice::from_raw_parts(item, len))
    };
    // SAFETY: the memory is ours to free, once, and `text` has its own copy.
    unsafe { CoTaskMemFree(item.cast()) };
    text
}

impl Com<FactoryMethods> {
    fn supports(&self, tag: &str) -> bool {
        let tag = wide(tag);
        let mut supported = 0;
        // SAFETY: `tag` is a string that ends in a zero and lives through the call; `supported` is where it puts its answer.
        let said = unsafe { (self.methods().is_supported)(self.object, tag.as_ptr(), &mut supported) };
        said >= 0 && supported != 0
    }

    fn checker(&self, tag: &str) -> Option<Com<CheckerMethods>> {
        let tag = wide(tag);
        let mut object = ptr::null_mut();
        // SAFETY: `tag` is a string that ends in a zero and lives through the call; `object` is where it puts the checker that it makes, which has the one reference that we keep.
        let said = unsafe { (self.methods().create_spell_checker)(self.object, tag.as_ptr(), &mut object) };
        if said < 0 || object.is_null() {
            return None;
        }
        // SAFETY: `object` is a live `ISpellChecker` with a reference that the call gave us.
        Some(unsafe { Com::of(object) })
    }
}

impl Com<CheckerMethods> {
    /// The places of a text, as the bytes of it, that this checker calls wrong.
    fn faults(&self, text: &[u16], units: &Units) -> Vec<Range<usize>> {
        let mut object = ptr::null_mut();
        // SAFETY: `text` ends in a zero and lives through the call; `object` is where it puts the list of faults, with a reference for us.
        let said = unsafe { (self.methods().check)(self.object, text.as_ptr(), &mut object) };
        if said < 0 || object.is_null() {
            return Vec::new();
        }
        // SAFETY: `object` is a live `IEnumSpellingError` with a reference that the call gave us.
        let faults: Com<FaultsMethods> = unsafe { Com::of(object) };
        let mut places = Vec::new();
        for _ in 0..MOST_FAULTS {
            let mut object = ptr::null_mut();
            // SAFETY: `object` is where the call puts the next fault, which has a reference for us; it says `S_OK` for one that it gave and `S_FALSE` when there is none.
            let said = unsafe { (faults.methods().next)(faults.object, &mut object) };
            if said != S_OK || object.is_null() {
                break;
            }
            // SAFETY: `object` is a live `ISpellingError` with a reference that the call gave us.
            let fault: Com<FaultMethods> = unsafe { Com::of(object) };
            let (mut start, mut length, mut action) = (0_u32, 0_u32, 0_i32);
            // SAFETY: each call writes one number into the place that it is given, which lives through the call.
            let read = unsafe {
                (fault.methods().start_index)(fault.object, &mut start) >= 0
                    && (fault.methods().length)(fault.object, &mut length) >= 0
                    && (fault.methods().corrective_action)(fault.object, &mut action) >= 0
            };
            if read && (action == GET_SUGGESTIONS || action == REPLACE) {
                places.extend(units.bytes(start as usize, length as usize));
            }
        }
        places
    }

    /// What this checker offers in place of a word, best first.
    fn offers(&self, word: &str) -> Vec<String> {
        let word = wide(word);
        let mut object = ptr::null_mut();
        // SAFETY: `word` ends in a zero and lives through the call; `object` is where it puts the list of offers, with a reference for us.
        let said = unsafe { (self.methods().suggest)(self.object, word.as_ptr(), &mut object) };
        if said < 0 || object.is_null() {
            return Vec::new();
        }
        // SAFETY: `object` is a live `IEnumString` with a reference that the call gave us.
        let offers: Com<OffersMethods> = unsafe { Com::of(object) };
        let mut found = Vec::new();
        for _ in 0..MOST_OFFERS {
            let (mut item, mut got) = (ptr::null_mut(), 0_u32);
            // SAFETY: the call writes at most one string, which `CoTaskMemAlloc` made and `take` frees, and says in `got` how many it wrote.
            let said = unsafe { (offers.methods().next)(offers.object, 1, &mut item, &mut got) };
            if said != S_OK || got != 1 || item.is_null() {
                break;
            }
            // SAFETY: `item` is a string that the call made, which ends in a zero and which nothing else frees.
            found.push(unsafe { take(item) });
        }
        found
    }
}

/// The language that is asked after the language of the person's region, in small letters: `tag_of` writes it as the system does.
const ENGLISH: &str = "en-us";

/// The system's checkers, held while the program runs. They belong to the thread that made them: the window's.
pub(super) struct System {
    // The checkers are made of the factory and are let go after it.
    checkers: Vec<Com<CheckerMethods>>,
    _factory: Com<FactoryMethods>,
}

impl System {
    /// The checkers for the language of the person's region and for English, where the system has a dictionary for them; none where it has for neither.
    pub(super) fn open() -> Option<System> {
        // SAFETY: the call takes no pointer but a null one that is reserved.
        let begun = unsafe { CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED) };
        // A thread that has COM already (the window's has, from GPUI) answers that it has, or that it has it another way: both do for this.
        if begun < 0 && begun != RPC_E_CHANGED_MODE {
            return None;
        }
        let mut object = ptr::null_mut();
        // SAFETY: the two ids are statics of this file, and `object` is where the call puts the pointer to what it makes.
        let made = unsafe { CoCreateInstance(&CLSID_SPELL_CHECKER_FACTORY, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_ISPELL_CHECKER_FACTORY, &mut object) };
        if made < 0 || object.is_null() {
            return None;
        }
        // SAFETY: `object` is a live `ISpellCheckerFactory`, which was asked for by that id, with a reference that the call gave us.
        let factory: Com<FactoryMethods> = unsafe { Com::of(object) };
        let mut tags: Vec<String> = user_locale().into_iter().collect();
        let english = tag_of(ENGLISH);
        if !tags.contains(&english) {
            tags.push(english);
        }
        let checkers: Vec<Com<CheckerMethods>> = tags.iter().filter(|tag| factory.supports(tag)).filter_map(|tag| factory.checker(tag)).collect();
        (!checkers.is_empty()).then_some(System { checkers, _factory: factory })
    }
}

impl Dictionary for System {
    fn wrong(&self, text: &str) -> Vec<Range<usize>> {
        let units = Units::of(text);
        let text = wide(text);
        both(self.checkers.iter().map(|checker| checker.faults(&text, &units)).collect())
    }

    fn guesses(&self, text: &str, word: Range<usize>) -> Vec<String> {
        let Some(word) = text.get(word) else { return Vec::new() };
        let mut offered: Vec<String> = Vec::new();
        for checker in &self.checkers {
            for offer in checker.offers(word) {
                if !offered.contains(&offer) {
                    offered.push(offer);
                }
            }
        }
        offered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system's own checkers, where there are any (a machine with no dictionary installed has none): the misspelled word is wrong, and no other, and the right word is among the offers.
    #[test]
    fn the_checker_of_windows_calls_a_misspelled_english_word_wrong_and_offers_the_right_one_where_it_has_a_dictionary() {
        let Some(system) = System::open() else {
            eprintln!("this machine has no spelling dictionary: nothing here to check");
            return;
        };
        let text = "I wnat to go home now";
        let wrong = system.wrong(text);
        if wrong.is_empty() {
            eprintln!("the checkers of this machine gave no answer for an English sentence: nothing here to check");
            return;
        }
        assert_eq!(wrong.len(), 1, "{text}: {wrong:?}");
        assert_eq!(wrong[0], 2..6, "{text}");
        let guesses = system.guesses(text, 2..6);
        assert!(guesses.iter().any(|guess| guess == "want"), "{guesses:?}");
    }

    thread_local! {
        /// The names of the fake objects of these tests that were let go of on this thread, in the order they were.
        static RELEASED: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// A COM object as `Com` sees one: its first word is the address of a table that begins with the three methods of `IUnknown`, and the name is what its `Release` writes down. No call goes to the system.
    #[repr(C)]
    struct Fake {
        table: *const Unknown,
        name: &'static str,
    }

    unsafe extern "system" fn release(object: *mut c_void) -> u32 {
        // SAFETY: `object` is one of the `Fake`s of these tests.
        let name = unsafe { (*object.cast::<Fake>()).name };
        RELEASED.with(|released| released.borrow_mut().push(name));
        0
    }

    /// The checkers and the factory that they were made of are all held by the system's dictionary, and each is let go of once when it is dropped: none stays behind, and none is let go of twice. (The checkers
    /// come first in the struct and so go first, and the factory after them; a COM object that is let go of counts its references, so the order is no matter of safety, and what is looked at here is that
    /// every one of them is given back.)
    #[test]
    fn the_checkers_and_the_factory_of_the_system_are_each_let_go_of_once_when_the_dictionary_is_dropped() {
        let table = Unknown { query_interface: ptr::null(), add_ref: ptr::null(), release };
        let objects = ["factory", "checker of the region", "checker of English"].map(|name| Fake { table: &table, name });
        let [factory, region, english] = [0, 1, 2].map(|n| ptr::from_ref(&objects[n]).cast_mut().cast::<c_void>());
        RELEASED.with(|released| released.borrow_mut().clear());
        // SAFETY: each is a fake object whose table starts with a `Release` that only writes the name of the object down.
        let system = unsafe { System { checkers: vec![Com::of(region), Com::of(english)], _factory: Com::of(factory) } };
        assert!(RELEASED.with(|released| released.borrow().is_empty()), "nothing is let go of while the dictionary is held");
        drop(system);
        let mut let_go = RELEASED.with(|released| released.borrow().clone());
        let_go.sort_unstable();
        assert_eq!(let_go, ["checker of English", "checker of the region", "factory"], "each object is let go of once");
    }
}
