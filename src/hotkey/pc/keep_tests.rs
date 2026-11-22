//! A shortcut that replaces another one (`Keys::register`): the system is asked for the new keys while it still holds the old ones, and the old ones are let go of only when the new
//! are had. A refusal of the new keys (another program has them) leaves the slot as it was, with the old keys working, and says why. The system is a model of the one rule of it that matters
//! here: keys that are held are refused to every second asker, this program's own too (`RegisterHotKey` says 1409 for the same keys under another number, from the same thread).

use super::*;
use crate::hotkey::{Slot, parse};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The keys that the system holds for the program, by the number that each was asked under, and the keys that another program holds.
#[derive(Default)]
struct World {
    held: Vec<(i32, u32, u32)>,
    others: Vec<(u32, u32)>,
    calls: Vec<String>,
}

impl Os for World {
    fn register(&mut self, id: i32, modifiers: u32, key: u32) -> Result<(), u32> {
        self.calls.push(format!("register {id}"));
        if self.others.contains(&(modifiers, key)) || self.held.iter().any(|(_, held_modifiers, held_key)| (*held_modifiers, *held_key) == (modifiers, key)) {
            return Err(ALREADY_HELD);
        }
        self.held.push((id, modifiers, key));
        Ok(())
    }

    fn unregister(&mut self, id: i32) {
        self.calls.push(format!("unregister {id}"));
        if let Some(at) = self.held.iter().position(|(held, ..)| *held == id) {
            self.held.remove(at);
        }
    }
}

fn nothing(_: bool) {}

fn chord_of(spec: &str) -> (u32, u32) {
    let key = parse(spec).unwrap();
    (modifier_bits(key.modifiers), virtual_key(key.code).unwrap())
}

#[test]
fn a_replacement_that_another_program_refuses_leaves_the_old_keys_held_and_working_and_says_why() {
    static OLD: AtomicUsize = AtomicUsize::new(0);
    fn old(down: bool) {
        if down {
            OLD.fetch_add(1, Ordering::SeqCst);
        }
    }
    let mut keys = Keys::new(World::default());
    let first = keys.register(Slot::Window, parse("ctrl-alt-c").unwrap(), old).unwrap();
    keys.os.others.push(chord_of("ctrl-alt-w"));

    let told = keys.register(Slot::Window, parse("ctrl-alt-w").unwrap(), nothing);
    assert_eq!(told, Err("another program already uses that shortcut".to_string()), "the refusal is said");
    assert_eq!(keys.os.held.len(), 1, "the system still holds one key for the slot: {:?}", keys.os.calls);
    assert_eq!((keys.os.held[0].1, keys.os.held[0].2), chord_of("ctrl-alt-c"), "and it is the old one");
    let id = usize::try_from(keys.os.held[0].0).unwrap();
    assert!(keys.pressed(id), "the old keys still call what they called");
    assert_eq!(OLD.load(Ordering::SeqCst), 1);

    // The old registration is still the slot's: it lets go of the keys when it is dropped, and not before.
    keys.release(Slot::Window, first);
    assert!(keys.os.held.is_empty());
    assert!(!keys.pressed(id));
}

#[test]
fn a_replacement_that_is_had_is_asked_for_before_the_old_keys_are_let_go_of_and_leaves_one_key_held() {
    static NEW: AtomicUsize = AtomicUsize::new(0);
    fn new(down: bool) {
        if down {
            NEW.fetch_add(1, Ordering::SeqCst);
        }
    }
    let mut keys = Keys::new(World::default());
    let first = keys.register(Slot::Window, parse("ctrl-alt-c").unwrap(), nothing).unwrap();
    let second = keys.register(Slot::Window, parse("ctrl-alt-w").unwrap(), new).unwrap();
    assert_ne!(first, second);

    let order: Vec<&str> = keys.os.calls.iter().map(|call| call.split(' ').next().unwrap()).collect();
    assert_eq!(order, ["register", "register", "unregister"], "the new keys are asked for while the old are held: {:?}", keys.os.calls);
    assert_eq!(keys.os.held.len(), 1);
    assert_eq!((keys.os.held[0].1, keys.os.held[0].2), chord_of("ctrl-alt-w"));
    let id = usize::try_from(keys.os.held[0].0).unwrap();
    assert!(keys.pressed(id));
    assert_eq!(NEW.load(Ordering::SeqCst), 1, "the new keys call the new callback");

    // The registration that was replaced is dropped late, as the shell does: it leaves the new one where it is.
    keys.release(Slot::Window, first);
    assert_eq!(keys.os.held.len(), 1);
    keys.release(Slot::Window, second);
    assert!(keys.os.held.is_empty());
}

#[test]
fn the_same_keys_asked_for_again_are_had_with_no_asking_of_the_system_and_call_the_new_callback() {
    static OLD: AtomicUsize = AtomicUsize::new(0);
    static NEW: AtomicUsize = AtomicUsize::new(0);
    fn old(down: bool) {
        if down {
            OLD.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn new(down: bool) {
        if down {
            NEW.fetch_add(1, Ordering::SeqCst);
        }
    }
    let mut keys = Keys::new(World::default());
    let first = keys.register(Slot::Rail, parse("ctrl-alt-i").unwrap(), old).unwrap();
    let calls = keys.os.calls.len();
    let again = keys.register(Slot::Rail, parse("ctrl-alt-i").unwrap(), new).expect("the keys that the slot holds are not another program's");
    assert_ne!(first, again, "it is a registration of its own");
    assert_eq!(keys.os.calls.len(), calls, "the system holds the keys already, and would refuse them to a second asker");
    let id = usize::try_from(keys.os.held[0].0).unwrap();
    assert!(keys.pressed(id));
    assert_eq!((OLD.load(Ordering::SeqCst), NEW.load(Ordering::SeqCst)), (0, 1), "the press goes to the callback that was given last");
    keys.release(Slot::Rail, first);
    assert_eq!(keys.os.held.len(), 1, "the first registration cannot let go of the one that replaced it");
    keys.release(Slot::Rail, again);
    assert!(keys.os.held.is_empty());
}

#[test]
fn a_slot_that_is_replaced_again_and_again_holds_one_key_and_every_slot_has_numbers_of_its_own() {
    let mut keys = Keys::new(World::default());
    for (slot, spec) in [(Slot::Rail, "ctrl-alt-i"), (Slot::NextWaiting, "ctrl-alt-n"), (Slot::QuickEntry, "ctrl-alt-q")] {
        keys.register(slot, parse(spec).unwrap(), nothing).unwrap();
    }
    for spec in ["ctrl-alt-w", "ctrl-alt-e", "ctrl-alt-r", "ctrl-alt-t", "ctrl-alt-y", "ctrl-alt-w", "ctrl-alt-w"] {
        keys.register(Slot::Window, parse(spec).unwrap(), nothing).unwrap();
    }
    assert_eq!(keys.os.held.len(), 4, "one for each slot, whatever was put in the window's: {:?}", keys.os.held);
    let mut numbers: Vec<i32> = keys.os.held.iter().map(|(id, ..)| *id).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), 4, "no two keys have one number");
    // A press of the system is told by the number it was asked under, and each is a slot that has a key.
    for (id, ..) in &keys.os.held {
        assert!(keys.pressed(usize::try_from(*id).unwrap()), "the number {id} is a slot's");
    }
    assert!(!keys.pressed(Slot::Voice as usize), "a slot that has no key is nobody's");
    assert!(!keys.pressed(0) && !keys.pressed(99), "and neither is a number that is none of the numbers that were asked");
}
