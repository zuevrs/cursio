//! A click on an earlier session row when the person chose how the agent opens (`route_chosen`, the row `Opens as` of the agent's page in Settings): the Terminal sends it to the agent's own
//! screen where the session can go back to one, and nothing else changes. Pure: no window and no agent.

use super::*;
use crate::agents::Form;
use crate::sessions::Product;

/// A row that a file tells of.
fn filed(product: Product, id: &str) -> Seen {
    Seen::File(sessions::Past {
        product,
        id: id.to_string(),
        title: "Fix the loader".to_string(),
        cwd: PathBuf::from("/work/api"),
        at: SystemTime::now(),
        file: None,
        named: false,
        archived: false,
    })
}

/// A row of what an agent said it had.
fn said(agent: &str, id: &str) -> Seen {
    Seen::Said(asked::Said { agent: agent.to_string(), id: id.to_string(), cwd: "/work/api".to_string(), title: Some("Fix the loader".to_string()), at: Some(1_000) })
}

/// Where a click goes, in a word.
fn word(go: &Go) -> &'static str {
    match go {
        Go::Past(_) => "screen",
        Go::Chat(_) | Go::Asked(_) => "thread",
    }
}

#[test]
fn the_terminal_chosen_for_an_agent_sends_a_click_on_its_session_to_the_screen_and_the_thread_leaves_it() {
    for (row, product) in [(filed(Product::Claude, "c1"), Product::Claude), (said("Cursor Agent", "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44"), Product::Cursor)] {
        let thread = session_route(&row, |_| true);
        assert_eq!(word(&thread), "thread", "{}: a Thread is what a click does where nothing is chosen", product.name());
        assert_eq!(word(&route_chosen(&row, thread.clone(), Form::Terminal, Some(product))), "screen", "{}: the Terminal that was chosen", product.name());
        assert_eq!(word(&route_chosen(&row, thread.clone(), Form::Chat, Some(product))), "thread", "{}: the Thread that was chosen", product.name());
        assert_eq!(word(&route_chosen(&row, thread, Form::Terminal, None)), "thread", "{}: a session with no way back to a screen goes as it did", product.name());
    }
}

#[test]
fn the_screen_that_was_chosen_resumes_the_session_that_the_row_names() {
    let row = filed(Product::Claude, "c1");
    let thread = session_route(&row, |_| true);
    match route_chosen(&row, thread, Form::Terminal, Some(Product::Claude)) {
        Go::Past(past) => assert_eq!((past.product, past.id.as_str()), (Product::Claude, "c1"), "the same session, in the agent's own screen"),
        _ => panic!("a screen"),
    }
}
