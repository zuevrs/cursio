//! The pictures that are drawn from bytes: a diagram's drawing, a picture that an answer carries inline, one that an agent asks with.
//!
//! GPUI draws `ImageSource::Image(picture)` through the table that holds every picture drawn from a path: it decodes the bytes once, keeps the pixels in that table and the texture made of them on
//! the graphics card, and gives neither back (a diagram a thousand pixels across is 4 MB of pixels and as much of texture, a picture of a Retina screen 20 MB each). The pictures of a file are held by
//! the bounded cache of the parent module instead. These are noted as they are drawn (`source_of_bytes`) and the ones drawn longest ago are given back (`let_go_of_bytes`) under the same rule, in a
//! room of their own: never one that was drawn lately and never the last few, and the rest while they are over the bound. A picture that is looked at again later is simply decoded again.

use super::*;
use gpui_kit::Image;
use std::cell::{Cell, RefCell};

/// The room that pictures drawn from bytes have: what a screen of a Thread shows of them and a good few more to scroll back over, and as many bytes, pixels and textures together (`held_weight`),
/// as eight diagrams of a wide screen are.
pub(crate) const ROOM_OF_BYTES: Room = Room { most: 48, safe: SAFE, most_bytes: 64 << 20, recent: RECENT };

/// How often the pictures over the bound are looked for, at the most: a frame that draws a Thread does not weigh every picture again.
const EVERY: Duration = Duration::from_millis(500);

/// One picture that was drawn from bytes: the bytes, which GPUI keeps its decoded copy by, and when a frame last drew it.
struct Handed {
    image: Arc<Image>,
    drawn: Instant,
}

thread_local! {
    /// The pictures drawn from bytes, the one drawn longest ago first: a frame that draws one moves it to the end. A picture is one by the number that GPUI knows it by (`Image::id`, which
    /// the bytes make), so the same bytes that are made into a picture again are the same entry.
    static HANDED: RefCell<Vec<Handed>> = const { RefCell::new(Vec::new()) };
    /// When the pictures over the bound were last looked for.
    static LOOKED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The picture in `image`, for `img(source_of_bytes(&image))`: GPUI decodes and draws it as it would by itself, and it is noted as drawn now, so that `let_go_of_bytes` can give it back once
/// it has not been drawn for a while.
pub fn source_of_bytes(image: &Arc<Image>) -> ImageSource {
    let now = crate::widgets::now();
    HANDED.with(|all| {
        let mut all = all.borrow_mut();
        match all.iter().position(|held| held.image.id == image.id) {
            Some(at) => {
                let mut held = all.remove(at);
                held.drawn = now;
                all.push(held);
            }
            None => all.push(Handed { image: image.clone(), drawn: now }),
        }
    });
    ImageSource::Image(image.clone())
}

/// Looks for the pictures over the bound once the frame that is being drawn has noted the ones it draws, so that none of them is taken for one that was not drawn. At most twice a second, and only
/// while more are held than the last few that are never let go.
pub fn let_go_of_bytes_after_the_frame(window: &Window, cx: &mut App) {
    if HANDED.with(|all| all.borrow().len() <= ROOM_OF_BYTES.safe) {
        return;
    }
    let now = crate::widgets::now();
    if LOOKED.with(Cell::get).is_some_and(|at| now.saturating_duration_since(at) < EVERY) {
        return;
    }
    LOOKED.with(|at| at.set(Some(now)));
    window.defer(cx, |window, cx| let_go_of_bytes(window, cx));
}

/// Gives back the decoded pixels and the texture of the pictures drawn from bytes that are over the bound (`ROOM_OF_BYTES`), the ones drawn longest ago first, and the entry that GPUI holds
/// them by. A picture that comes back later is decoded again.
pub fn let_go_of_bytes(window: &mut Window, cx: &mut App) {
    let gone: Vec<Arc<Image>> = HANDED.with(|all| {
        let mut all = all.borrow_mut();
        if all.len() <= ROOM_OF_BYTES.safe {
            return Vec::new();
        }
        let now = crate::widgets::now();
        // A picture that is not decoded yet weighs nothing: it is still on its way, and it was drawn lately.
        let facts: Vec<(usize, Duration)> = all
            .iter()
            .map(|held| (held.image.clone().get_render_image(window, cx).map_or(0, |decoded| weight_of(&decoded)), now.saturating_duration_since(held.drawn)))
            .collect();
        let gone = how_many_go(&facts, ROOM_OF_BYTES);
        all.drain(..gone).map(|held| held.image).collect()
    });
    for image in gone {
        if let Some(decoded) = image.clone().get_render_image(window, cx) {
            cx.drop_image(decoded, Some(&mut *window));
        }
        image.remove_asset(cx);
    }
}

/// Gives back one picture at once, whatever room is left and however lately it was drawn: its note, its decoded pixels, its texture and the entry that GPUI holds them by. For a picture that nobody
/// is to keep for a later day, such as the one of a person's whole screen that they were shown to be asked about it. It is not drawn again after this, or it is decoded again.
pub fn let_go_of_this(image: &Arc<Image>, window: &mut Window, cx: &mut App) {
    HANDED.with(|all| all.borrow_mut().retain(|held| held.image.id != image.id));
    if let Some(decoded) = image.clone().get_render_image(window, cx) {
        cx.drop_image(decoded, Some(&mut *window));
    }
    image.clone().remove_asset(cx);
}

/// The numbers of the pictures drawn from bytes that are noted as held now, the one drawn longest ago first: for the test that says what a screen asked for.
#[cfg(test)]
pub(crate) fn noted() -> Vec<u64> {
    HANDED.with(|all| all.borrow().iter().map(|held| held.image.id).collect())
}

/// Forgets every picture that is noted, so that a test begins with none whichever thread it runs on.
#[cfg(test)]
pub(crate) fn start_over() {
    HANDED.with(|all| all.borrow_mut().clear());
    LOOKED.with(|at| at.set(None));
}
