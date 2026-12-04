//! What the head of a pane says for an agent that its card is silent about, asked of the window's own `rail`: the engine's card and the screen reader know the screens (`vendors`), the head that offers
//! to set the hooks up is the window's.

use crate::vendors::VendorId;

// The head of a pane is the window's (`rail`), which the headless build has not.
#[cfg(feature = "gui")]
#[test]
fn the_head_of_a_devin_pane_offers_to_set_it_up_until_the_hooks_are_in_then_asks_for_a_restart_and_then_says_nothing() {
    use crate::rail::{Silence, silence_of};
    use crate::welcome::{Agent, Standing};
    let devin = Agent::from(VendorId::Devin);
    // Nothing of Cursio's in its `config.json`, some of it, or a part of it not trusted: the head says `Can't see its state` and has the button that puts the hooks there.
    for standing in [Standing::Open, Standing::Some(2, 6), Standing::Untrusted, Standing::Old] {
        for seen in [false, true] {
            assert_eq!(silence_of(devin, &standing, seen), Some(Silence::SetUp(devin)), "{standing:?}");
        }
    }
    // The hooks are in and this one began before them: it says how it is from its next start. One that began after them has nothing to say of its silence.
    assert_eq!(silence_of(devin, &Standing::Done, true), Some(Silence::Restart(devin)));
    assert_eq!(silence_of(devin, &Standing::Done, false), None);
    // Before its hooks existed the card told Cursio how it was by itself, and the head said nothing at all: now it is a card like Claude Code's.
    assert_eq!(silence_of(devin, &Standing::Itself, true), None, "a card that tells by itself is never silent");
}
