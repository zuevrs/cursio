//! The same conversation in both forms. How an agent opens, as a Thread or in its own screen, is the person's choice (`agents::opens_in`); a switch of the form and a row of the sessions go
//! on with the conversation by its id and never begin another. For every agent of the cards the line of its Thread and the line of its screen carry the one id that was asked for, and
//! an id that cannot be typed (one that begins with a dash is an option of the agent) has no line in either form.

use super::*;

const ID: &str = "0f2e7d3a-9c44-4a8e-9b61-5c1b2f7e30d4";

#[test]
fn the_thread_and_the_screen_of_every_agent_go_back_to_the_one_session_by_its_id() {
    for product in Product::all().iter().copied() {
        match (product.resume_as_chat(ID), product.resume(ID)) {
            (Some(thread), Some(screen)) => {
                let words: Vec<&str> = thread.split_whitespace().collect();
                let after_resume = words.iter().position(|word| *word == "--resume").and_then(|at| words.get(at + 1));
                assert_eq!(after_resume, Some(&ID), "{}: the Thread asks for the session: {thread}", product.name());
                assert_eq!(screen.split_whitespace().last(), Some(ID), "{}: the screen goes back to the same one: {screen}", product.name());
            }
            other => panic!("{}: a way back in each form, and there is {other:?}", product.name()),
        }
    }
}

#[test]
fn an_id_that_cannot_be_typed_has_no_way_back_in_either_form() {
    for product in Product::all().iter().copied() {
        for id in ["--resume", "-p", "a b", ""] {
            assert_eq!((product.resume_as_chat(id), product.resume(id)), (None, None), "{}: {id:?}", product.name());
        }
    }
}
