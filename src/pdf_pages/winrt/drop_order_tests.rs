//! The order that the objects of the system's drawing are let go of, told by objects that are made here and count their releases. `Com` asks of an object that its first word is the address of a table
//! of functions whose third is `Release` (`com!`), so an object of this file has a `Release` that writes its name down, and no call goes to the system. A `Loaded` lets its document go before
//! the two streams that it reads from, and the stream of memory before the one that the runtime made of it; an object is let go of once, one that is not there is not let go of at all, and the
//! turn of the engine is given back with the call that held it, whether or not that call entered the Runtime.

use super::tests::alone;
use super::*;
use std::cell::RefCell;

thread_local! {
    /// The names of the objects of this file that were let go of on this thread, in the order they were.
    static RELEASED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// The first three functions of the table of an interface, as the system lays them out: `com!` reads each as a word, by its place.
#[repr(C)]
struct Table {
    query: unsafe extern "system" fn(Ptr, *const Guid, *mut Ptr) -> Hr,
    add_ref: unsafe extern "system" fn(Ptr) -> Hr,
    release: unsafe extern "system" fn(Ptr) -> Hr,
}

/// The table that every object of this file points to.
static TABLE: Table = Table { query, add_ref, release };

/// An object as `com!` sees one: its first word is the address of its table, and `other` is what its `QueryInterface` gives.
#[repr(C)]
struct Fake {
    table: *const Table,
    name: &'static str,
    other: Ptr,
}

/// `QueryInterface`, the first function of the table: another interface of the same object, which is a reference of its own.
unsafe extern "system" fn query(object: Ptr, _: *const Guid, out: *mut Ptr) -> Hr {
    // SAFETY: `object` is one of the `Fake`s of this file, and `out` is the place that `Com::query` gives.
    unsafe { *out = (*object.cast::<Fake>()).other };
    0
}

/// `AddRef`, the second: nothing here counts references up.
unsafe extern "system" fn add_ref(_: Ptr) -> Hr {
    2
}

/// `Release`, the third: writes the name of the object down.
unsafe extern "system" fn release(object: Ptr) -> Hr {
    // SAFETY: `object` is one of the `Fake`s of this file.
    let name = unsafe { (*object.cast::<Fake>()).name };
    RELEASED.with(|released| released.borrow_mut().push(name));
    0
}

/// The object `name`, which has no other interface.
fn fake(name: &'static str) -> Fake {
    Fake { table: &TABLE, name, other: null_mut() }
}

/// The pointer to `object`, as the system hands an interface out. Nothing is written through it.
fn handle(object: &Fake) -> Ptr {
    std::ptr::from_ref(object).cast_mut().cast()
}

/// The names of what was let go of since the last look, in order.
fn released() -> Vec<&'static str> {
    RELEASED.with(|released| std::mem::take(&mut *released.borrow_mut()))
}

#[test]
fn a_document_is_let_go_of_before_the_streams_it_reads_from_and_the_stream_of_memory_before_the_one_of_the_runtime() {
    let objects = ["document", "memory", "runtime"].map(fake);
    released();
    // Made in the reverse of the order of the fields, so that what is looked at is the order of the struct and not the order that its parts were made in.
    let (runtime, memory, document) = (Com(handle(&objects[2])), Com(handle(&objects[1])), Com(handle(&objects[0])));
    drop(Loaded { document, _memory: memory, _runtime: runtime });
    assert_eq!(released(), ["document", "memory", "runtime"]);
}

#[test]
fn a_loaded_document_whose_parts_are_not_all_there_lets_go_of_the_others_and_calls_nothing_on_the_rest() {
    let objects = ["memory", "runtime"].map(fake);
    released();
    drop(Loaded { document: Com(null_mut()), _memory: Com(handle(&objects[0])), _runtime: Com(handle(&objects[1])) });
    assert_eq!(released(), ["memory", "runtime"], "a part that is not there is not let go of, and the others are, in the order of the struct");
}

#[test]
fn an_interface_that_a_query_gives_is_a_reference_of_its_own_and_each_reference_is_let_go_of_once() {
    let sibling = fake("other interface");
    let object = Fake { other: handle(&sibling), ..fake("object") };
    released();
    let first = Com(handle(&object));
    let second = first.query(&STATICS).expect("the object gives another interface");
    drop(first);
    assert_eq!(released(), ["object"], "the reference that was dropped is let go of, and the other one is not yet");
    drop(second);
    assert_eq!(released(), ["other interface"], "and the other is let go of when it is dropped, once");
}

#[test]
fn a_call_that_failed_or_wrote_nothing_makes_no_owner_and_what_it_wrote_is_let_go_of_once() {
    let object = fake("object");
    released();
    assert!(Com::of(E_FAIL, handle(&object)).is_none(), "a call that failed owns nothing");
    assert!(Com::of(0, null_mut()).is_none(), "a call that wrote nothing owns nothing");
    drop(Com(null_mut()));
    assert!(released().is_empty(), "no reference was made by any of these, so none is given back");
    drop(Com::of(0, handle(&object)).expect("a call that wrote an object owns it"));
    assert_eq!(released(), ["object"], "and it is let go of once");
}

#[test]
fn a_call_that_did_not_enter_the_runtime_leaves_nothing_and_gives_the_turn_back_when_it_is_let_go_of() {
    let _alone = alone();
    // A call of another test (a page that is drawn) may hold the turn for a moment: it is waited for, as a call waits.
    let waits = crate::testkit::slack_for(Duration::from_secs(5));
    let apartment = Apartment { entered: false, _gate: engine_turn(waits).expect("the turn is free") };
    assert!(ENGINE.try_lock().is_err(), "the turn is held while the call is");
    drop(apartment);
    assert!(engine_turn(waits).is_some(), "and given back when it is let go of");
}
