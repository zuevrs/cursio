//! Where a session of the one search goes back when its agent's person chose how it opens (`session_as_thread`): the Thread unless the Terminal was chosen and the session has a screen to go
//! back to, and ⌥↵ the other form where there is one. Pure: no window and no agent.

use super::*;

#[test]
fn a_session_goes_back_as_the_person_chose_where_it_can_and_as_the_thread_where_it_cannot() {
    // (the agent has a Thread for it, it has a screen for it, what was chosen, ⌥↵) and whether it goes back as a Thread.
    let table = [
        ((true, true, Form::Chat, false), true),
        ((true, true, Form::Terminal, false), false),
        ((true, true, Form::Chat, true), false),
        ((true, true, Form::Terminal, true), true),
        // No screen to go back to: the Terminal that was chosen cannot be kept, and ⌥↵ asks for a form that is not there (the Thread is what a pane that asks for a screen it has not is given).
        ((true, false, Form::Terminal, false), true),
        ((true, false, Form::Chat, false), true),
        ((true, false, Form::Chat, true), false),
        // No Thread for it: its screen, whatever was chosen.
        ((false, true, Form::Chat, false), false),
        ((false, true, Form::Terminal, false), false),
        ((false, true, Form::Chat, true), false),
    ];
    for ((thread, screen, choice, other), goes_as_thread) in table {
        assert_eq!(session_as_thread(thread, screen, choice, other), goes_as_thread, "thread {thread}, screen {screen}, chosen {choice:?}, other {other}");
    }
}
