//! The chip over the field that says where the branch of the Thread stands (`#13 · 2 checks running`, `Create pull request`) and opens the
//! Branch view. What it says is the window's to know (it reads GitHub and git for the folder of the pane), so the window hands the Thread
//! a source to ask, as it does for the door of the head (`set_door_source`), and a press goes back as `ChatEvent::Branch` with the box the
//! chip was drawn in, so that a popover can open from it where the panel has no room.

use super::*;
use std::cell::Cell;
use std::rc::Rc;

/// How a branch stands, as the colour of a dot: waiting for something (amber), done (green), failing (red), or nothing worth a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchTone {
    Waiting,
    Done,
    Danger,
    Quiet,
}

/// What the chip says: its words, and the dot it has (the offer to make a pull request has none: it is not a state yet).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchChip {
    pub words: String,
    pub tone: Option<BranchTone>,
}

/// How the window answers the chip of one pane: what it says now, or none where there is nothing to say (no repository, no `gh`, no
/// remote, nothing asked of GitHub yet).
pub type BranchSource = Rc<dyn Fn(&App) -> Option<BranchChip>>;

/// How the window says that a switch of branch stopped halfway in the folder of this pane (b381): the words that say why a commit does nothing, or none. The
/// pill that offers a commit over the field is off while there are some.
pub type HalfwaySource = Rc<dyn Fn(&App) -> Option<String>>;

/// What the pills keep for the chip: where to ask, and where the chip was last drawn; and where to ask whether a switch stopped halfway.
#[derive(Default)]
pub(super) struct BranchHold {
    source: Option<BranchSource>,
    at: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    halfway: Option<HalfwaySource>,
}

/// The colour of the dot for a tone. `waiting` and `done` are the tokens for dots; a failing check is the red that the chip in the head
/// of the panel has always had.
pub fn branch_dot(tone: BranchTone, theme: Theme) -> gpui_kit::Hsla {
    match tone {
        BranchTone::Waiting => theme.waiting,
        BranchTone::Done => theme.done,
        BranchTone::Danger => theme.danger,
        BranchTone::Quiet => theme.text_faint,
    }
}

impl ChatView {
    /// The window tells how to ask what the chip says for this Thread. Without it there is no chip.
    pub fn set_branch_source(&mut self, source: BranchSource) {
        self.pills.branch.source = Some(source);
    }

    /// The window tells how to ask whether a switch of branch stopped halfway in this Thread's folder. Without it nothing is.
    pub fn set_halfway_source(&mut self, source: HalfwaySource) {
        self.pills.branch.halfway = Some(source);
    }

    /// Why a commit does nothing now, in the words of a tooltip, while a switch of branch stands halfway in the folder; none when none does.
    pub fn halfway_now(&self, cx: &App) -> Option<String> {
        self.pills.branch.halfway.as_ref().and_then(|source| source(cx))
    }

    /// What the chip says now, for the places that look at it without drawing it (a script, a test).
    pub fn branch_chip_now(&self, cx: &App) -> Option<BranchChip> {
        self.pills.branch.source.as_ref().and_then(|source| source(cx))
    }

    /// The chip, a rectangle of the ladder 24 high with a dot of 7 and its words in the ink of the text: the dot is the only colour.
    /// A press asks the window to show the Branch view (`ChatEvent::Branch`), from where the chip is.
    pub(super) fn branch_chip(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let chip = self.branch_chip_now(cx);
        let Some(chip) = chip else {
            forget_named("chat-above-branch");
            return None;
        };
        let theme = self.theme;
        let seen = self.pills.branch.at.clone();
        let said = seen.clone();
        let words = chip.words.clone();
        let dot = chip.tone.map(|tone| div().flex_none().child(widgets::dot(branch_dot(tone, theme), 7.0)));
        let view = cx.entity().downgrade();
        Some(
            named(
                div()
                    .id("chat-above-branch-chip")
                    .relative()
                    .flex_none()
                    .h(px(PILL))
                    .px(px(S3))
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .rounded(px(design::R_SMALL))
                    .bg(design::hover(&theme, Tone::Raised))
                    .hover_tone(&theme, Tone::Raised)
                    .pressed_tone(&theme, Tone::Raised)
                    .cursor_pointer()
                    .text_size(px(META))
                    .text_color(theme.text)
                    .tooltip(widgets::tip_with("Show the branch".to_string(), words.clone(), theme))
                    .on_click(move |event: &ClickEvent, _, cx| {
                        let at = seen.get().unwrap_or_else(|| gpui_kit::Bounds::new(event.position(), gpui_kit::size(px(0.0), px(0.0))));
                        view.update(cx, |_, cx| cx.emit(ChatEvent::Branch(at))).ok();
                    })
                    .child(gpui_kit::canvas(move |bounds, _, _| said.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
                    .children(dot)
                    .child(SharedString::from(words)),
                || "chat-above-branch".to_string(),
            )
            .into_any_element(),
        )
    }
}
