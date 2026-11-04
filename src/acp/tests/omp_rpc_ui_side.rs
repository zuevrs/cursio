//! The line of a SIDE of omp stays in the plain mode (fix187 t4, backlog b772): a side is started with `--no-tools --no-extensions` over `omp --mode rpc`
//! (`vendors/omp.rs`, the card's `side` words), so no tool in it can ask a question, and the mode that carries those questions is nothing it needs.
//! The plain mode is the one it was proven in (fix174, `.par/live/omp_side_real.py`). The card is what says which line is a side, never a name.

use crate::acp::omp_mode::choose;
use crate::vendors::{VendorId, rpc_ui::RpcUi};

fn line(words: &str) -> Vec<String> {
    words.split_whitespace().map(str::to_string).collect()
}

#[test]
fn a_side_keeps_the_plain_mode_whatever_the_program_lists() {
    // t4: a side is started with no tools and no extensions (the card's own words), so nothing in it can ask, and the plain mode is the one it was
    // proven in. It is told by the words of the card, not by a name.
    let card = VendorId::Omp.spec();
    let yes = |_: &str, _: &RpcUi| true;
    let side = line("omp --mode rpc --no-tools --no-extensions");
    assert_eq!(choose(card, &side, &yes), side);
    assert_eq!(choose(card, &line("omp --no-extensions --mode rpc --no-tools"), &yes), line("omp --no-extensions --mode rpc --no-tools"));
    // A line that has only one of the two words is a Thread of the person's own, and is raised.
    assert_eq!(choose(card, &line("omp --mode rpc --no-tools"), &yes), line("omp --mode rpc-ui --no-tools"));
}
