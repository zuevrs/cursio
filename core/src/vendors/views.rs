//! The lists that are not the registry: the agents the first screen shows, the ones whose sessions can be gone back to, the library's, mcp setup's
//! and the extensions'. Each is a few of the cards, made once from the registry (`all()`) and kept, in the order of ONE table of keys that its
//! own module holds. A card is in a list because of what it SAYS (a place for its sessions, a skills folder, an extension of Cursio's), never
//! because a `match` names it; a card that the table of keys does not name stands after those it names, in the order of the registry, so that
//! one more card is in every list it belongs to with no edit but its own (`build121_one_card_per_agent`; the pin is `one_card_tests.rs`).

use super::{VendorId, VendorSpec, all};
use std::sync::OnceLock;

/// A list made from the registry once, and kept: once for a build, and once more for a test that is inside `with_tenth` (the registry has a
/// card more there).
pub struct Derived<T: 'static> {
    cards: OnceLock<Vec<T>>,
    #[cfg(any(test, test_support))]
    with_tenth: OnceLock<Vec<T>>,
}

impl<T: 'static> Derived<T> {
    pub const fn new() -> Self {
        Derived {
            cards: OnceLock::new(),
            #[cfg(any(test, test_support))]
            with_tenth: OnceLock::new(),
        }
    }

    /// The list, made by `make` from the cards the first time it is asked for.
    pub fn get(&'static self, make: impl FnOnce(&'static [VendorId]) -> Vec<T>) -> &'static [T] {
        #[cfg(any(test, test_support))]
        if super::tenth::is_on() {
            return self.with_tenth.get_or_init(|| make(all()));
        }
        self.cards.get_or_init(|| make(all()))
    }
}

/// The cards that `keep` says yes to, made into the type of a list: first those whose key `order` names, in the order of `order`, then the
/// rest in the order of the registry.
pub fn ordered<T>(
    cards: &[VendorId],
    order: &[&str],
    keep: impl Fn(&'static VendorSpec) -> bool,
    make: impl Fn(VendorId) -> T,
) -> Vec<T> {
    let place = |vendor: VendorId| order.iter().position(|key| *key == vendor.spec().key).unwrap_or(usize::MAX);
    let mut chosen: Vec<VendorId> = cards.iter().copied().filter(|vendor| keep(vendor.spec())).collect();
    // A stable sort: the cards that `order` does not name keep the order of the registry.
    chosen.sort_by_key(|vendor| place(*vendor));
    chosen.into_iter().map(make).collect()
}

/// A type that is "one of the cards" for one list. It is the card's `VendorId` and nothing else; the names of the nine that were variants
/// of the enums this replaces are constants, so `Agent::Claude` still reads, compares and stands in a pattern, and a card that is added later
/// has no constant and needs none.
macro_rules! card_view {
    ($(#[$meta:meta])* $name:ident { $($each:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name($crate::vendors::VendorId);

        #[allow(non_upper_case_globals)]
        impl $name {
            $(pub const $each: $name = $name($crate::vendors::VendorId::$each);)+

            /// The card this one is of.
            pub const fn id(self) -> $crate::vendors::VendorId {
                self.0
            }

            /// The vendor specification for this agent.
            pub const fn spec(self) -> &'static $crate::vendors::VendorSpec {
                self.0.spec()
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Debug::fmt(&self.0, f)
            }
        }

        impl From<$name> for $crate::vendors::VendorId {
            fn from(view: $name) -> Self {
                view.0
            }
        }
    };
}
pub(crate) use card_view;
