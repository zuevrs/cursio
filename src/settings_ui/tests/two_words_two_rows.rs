//! One English text has one Russian row, so two places that say a text alike say it alike in Russian. The state word beside `Not set up` and the button that sets Cursio up were both `Set up`
//! (a state is not what a button says), and the button of a computer's line that forwards a port was `Forward` with the browser's, the menu bar's, the palette's and the keymap's: each of the two
//! has a text of its own now, and a row of its own. No Russian word is pinned (a word of the window is no pin); what is read is that the rows are there and that they do not say what the shared
//! text says. That the code asks the two texts is read by the table's own lint, which finds no row for a text that no code asks for.

use crate::i18n::{self, Lang};

/// The English text that was shared, and the text that the state word and the port button say now.
const SPLIT: [(&str, &str); 2] = [("Set up", "Is set up"), ("Forward", "Forward port")];

#[test]
fn the_state_word_and_the_port_button_have_rows_of_their_own_that_say_other_words_than_the_shared_ones() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (shared, own) in SPLIT {
        let (shared_ru, own_ru) = (i18n::text(shared), i18n::text(own));
        assert_ne!(shared_ru, shared, "{shared}: the shared text has its row");
        assert_ne!(own_ru, own, "{own}: the text of its own has a row of its own");
        assert_ne!(own_ru, shared_ru, "{own}: its row says another word than the row of {shared}");
    }
}
