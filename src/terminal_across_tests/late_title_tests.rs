//! A Thread that went on with another agent keeps the name its tab wears (F3 of the walks: the tab of a Thread that went from `dsh` to `Cursor Agent` was called `Cursor Agent`, and after a
//! trip to the agent's own screen and back it was called `Quadrupling`, a name that the person never saw it wear).
//!
//! The new agent names its session after the pointer, before the person has said a word to it: the window does not take that name (`Terminal::takes_title`). A trip loads the session
//! again, which tells its rows and then its name once more, and by then the person HAS spoken, so the name was taken at the load, or not, by the order in which the rows and the name
//! reached the pane. A name that the window has seen and let go is the session's old name and not a rename: it is let go of again, and only a name that is a new one, the agent's naming
//! of its own first reply, is the title of the Thread that went on.

use super::*;

#[gpui_kit::test]
fn a_name_that_the_session_had_before_the_person_spoke_is_not_taken_when_it_is_told_again_after(cx: &mut TestAppContext) {
    let (_session, terminal) = switched(cx, 7601, None);
    hear(cx, &terminal, &up("Beta", "late-beta-a"));
    // The pointer is said to the new agent at once, and it names its session after what it understood of it, before the person has said a word.
    hear(cx, &terminal, &[user(&pointer()), Event::Started]);
    titled(cx, &terminal, "Quadrupling");
    assert_eq!(title_of(cx, &terminal), None, "before the person spoke, the name is no title");
    let wears = cx.update(|cx| terminal.read(cx).heading());

    // The person says a word and the agent answers it.
    hear(cx, &terminal, &[said("Read it."), done(), user("double it"), Event::Started, said("Doubled."), done()]);
    // A trip to the agent's own screen and back loads the session from its beginning: the rows, and after them the name that the session had.
    titled(cx, &terminal, "Quadrupling");
    assert_eq!(title_of(cx, &terminal), None, "the name that was seen and let go of is the session's old name, not a rename of the Thread");
    assert_eq!(cx.update(|cx| terminal.read(cx).heading()), wears, "the tab keeps the name it wears");

    // The agent that went on names the session after its own first reply: that is the title, and it is kept.
    titled(cx, &terminal, "Doubling");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Doubling"));
    titled(cx, &terminal, "Quadrupling");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Doubling"), "and the old name does not take it back");
}

#[gpui_kit::test]
fn a_thread_that_went_on_and_was_told_a_name_only_after_the_person_spoke_takes_it_as_before(cx: &mut TestAppContext) {
    // What the walks of build225 and the first title tests pin, said again beside the new rule: the first name that comes after the person's words is the Thread's.
    let (_session, terminal) = switched(cx, 7602, None);
    hear(cx, &terminal, &up("Beta", "late-beta-b"));
    hear(cx, &terminal, &[user(&pointer()), Event::Started, said("Read it."), done(), user("double it"), Event::Started, said("Doubled."), done()]);
    assert_eq!(title_of(cx, &terminal), None);
    titled(cx, &terminal, "Doubling");
    assert_eq!(title_of(cx, &terminal).as_deref(), Some("Doubling"), "no name was seen before the person spoke: the first one is the title");
}
