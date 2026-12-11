//! The pinned prompt card of the Thread (what sticks to the top of the list while the answer of that prompt goes by under it) ends in a soft foot: where the pane is solid, the lines that pass
//! under the stand come out from under its edge through a short fade of the pane's own colour and not at a cut that goes through a line of text. Where the pane is see-through there is no fade:
//! a ground that is not the pane's own would show as a band (`sticky_ground_glass` is the reason, and its rows are cut at the foot instead). Where only the drawer of to-dos stands, with no card,
//! the first rows are laid out below it and nothing passes under it, so there is no fade either.

use super::sticky_ground_glass::{STEP, STEPS, WINDOW, conversation, frames, looks, wheel};
use super::*;

/// What one look read: the places where a stand was drawn, and how many of them had a soft foot.
struct Read {
    stood: usize,
    with_card: usize,
    softened: usize,
}

/// One look, with the list read from its end up to its start a turn of the wheel at a time: `Err` says the first thing that was not as it must be.
fn read_look(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, look: &str, theme: Theme, see_through: bool) -> Result<Read, String> {
    view.update(cx, |view, cx| view.set_theme(theme, cx));
    view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
    let mut read = Read { stood: 0, with_card: 0, softened: 0 };
    for step in 0..STEPS {
        if step > 0 {
            wheel(window, cx, STEP);
        }
        let boxes = frames(window, cx);
        let Some(stand) = boxes.get("chat-sticky-ground").copied() else { continue };
        read.stood += 1;
        let card = boxes.contains_key("chat-sticky-prompt");
        read.with_card += usize::from(card);
        match boxes.get("chat-sticky-fade").copied() {
            Some(_) if see_through || !card => {
                return Err(format!("{look}, step {step}: a soft foot is drawn under a stand where the pane is {}", if see_through { "see-through" } else { "solid and there is no card, only the drawer" }));
            }
            Some(fade) => {
                if (fade.1 - (stand.1 + stand.3)).abs() > 0.5 {
                    return Err(format!("{look}, step {step}: the soft foot begins at {:.1}, and the stand ends at {:.1}", fade.1, stand.1 + stand.3));
                }
                if (fade.0 - stand.0).abs() > 0.5 || (fade.2 - stand.2).abs() > 0.5 {
                    return Err(format!("{look}, step {step}: the soft foot is {:.1} wide from {:.1}, and the stand is {:.1} wide from {:.1}", fade.2, fade.0, stand.2, stand.0));
                }
                if !(6.0..=32.0).contains(&fade.3) {
                    return Err(format!("{look}, step {step}: the soft foot is {:.1} tall: it is a short fade, not a band and not a hair", fade.3));
                }
                read.softened += 1;
            }
            None if card && !see_through => return Err(format!("{look}, step {step}: a card is pinned over a solid pane and its stand ends in a cut, with no soft foot")),
            None => {}
        }
    }
    Ok(read)
}

fn read_up(cx: &mut TestAppContext, todos: bool) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, conversation(todos));
    let looks = looks();
    let results = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(WINDOW.0), px(WINDOW.1)));
            window.bounds_changed(cx);
            looks.iter().map(|(look, theme, see_through)| (*look, *see_through, read_look(window, cx, &view, look, *theme, *see_through))).collect::<Vec<_>>()
        })
        .unwrap();
    let mut broken = Vec::new();
    for (look, see_through, result) in results {
        match result {
            Err(why) => broken.push(why),
            Ok(read) => {
                eprintln!("{look}: a stand at {} of {STEPS} places, a card in it at {}, a soft foot at {}", read.stood, read.with_card, read.softened);
                if read.with_card < 15 {
                    broken.push(format!("{look}: a card was pinned at {} of {STEPS} places: the test looked at too few", read.with_card));
                }
                if !see_through && read.softened != read.with_card {
                    broken.push(format!("{look}: {} places had a card over a solid pane and {} a soft foot", read.with_card, read.softened));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{} of {} looks are not as they must be:\n{}", broken.len(), looks.len(), broken.join("\n"));
}

#[gpui_kit::test]
fn the_pinned_card_over_a_solid_pane_ends_in_a_soft_foot_and_over_a_see_through_pane_in_none(cx: &mut TestAppContext) {
    read_up(cx, false);
}

#[gpui_kit::test]
fn the_drawer_of_to_dos_has_a_soft_foot_only_where_a_card_is_pinned_over_it(cx: &mut TestAppContext) {
    read_up(cx, true);
}
