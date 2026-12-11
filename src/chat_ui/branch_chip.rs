//! The chip in the foot of the card that says where the Thread works, `folder > branch`, and opens the Branch view (the composers that show at once where they work have such a chip).
//! It is the chip that stood over the field since r78 (`#13 · 2 checks running`, `Create pull request`) made one step wider and moved down
//! to the bar: not a second chip. What the pull request is doing is its dot and the second line of its tip (the Branch view that a press opens has all of it).
//!
//! What it says is the window's to know (it reads git and GitHub for the folder of the pane), so the window hands the Thread two sources to ask, as it does for the door of the head
//! (`set_door_source`): the one that says where the folder stands NOW (`set_where_source`: the branch it is on, and whether it is a linked Worktree) and the one that says how the
//! branch's pull request stands (`set_branch_source`). A press goes back as `ChatEvent::Branch` with the box the chip was drawn in, so that a popover can open from it where the
//! panel has no room.

use super::*;
use std::cell::Cell;
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// How a branch stands, as the colour of a dot: waiting for something (amber), done (green), failing (red), or nothing worth a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchTone {
    Waiting,
    Done,
    Danger,
    Quiet,
}

/// What the pull request of the branch says: its words, and the dot it has (the offer to make a pull request has none: it is not a state yet).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchChip {
    pub words: String,
    pub tone: Option<BranchTone>,
}

/// How the window answers for the pull request of one pane's branch: what it says now, or none where there is nothing to say (no repository, no `gh`, no
/// remote, nothing asked of GitHub yet).
pub type BranchSource = Rc<dyn Fn(&App) -> Option<BranchChip>>;

/// Where the folder of a pane stands now, as the window last read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WhereNow {
    /// The branch the folder is on, or the first letters of the commit where it is on none; none where the folder is no repository.
    pub branch: Option<String>,
    /// The folder is a linked worktree of its project.
    pub worktree: bool,
}

/// How the window answers where the folder of one pane stands now: none where it does not know the pane.
pub type WhereSource = Rc<dyn Fn(&App) -> Option<WhereNow>>;

/// How the window says that a switch of branch stopped halfway in the folder of this pane (b381): the words that say why a commit does nothing, or none. The
/// pill that offers a commit over the field is off while there are some.
pub type HalfwaySource = Rc<dyn Fn(&App) -> Option<String>>;

/// How the window says that a switch of branch is running in the folder of this pane now (b3413): the chip that says the branch pulses while it does.
pub type SwitchingSource = Rc<dyn Fn(&App) -> bool>;

/// How the window says which branch a person picked as the base of the branch of this Thread's folder in the branch view: none where nothing was picked, and the usual base stands.
pub type BaseSource = Rc<dyn Fn(&App) -> Option<String>>;

/// What the pills keep for the chip: where to ask, and where the chip was last drawn; and where to ask whether a switch stopped halfway.
#[derive(Default)]
pub(super) struct BranchHold {
    source: Option<BranchSource>,
    at: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    /// Where the chip that says the place the Thread runs at was last drawn (`place_entry`), for the list of places to hang from it.
    place_at: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    halfway: Option<HalfwaySource>,
    place: Option<WhereSource>,
    switching: Option<SwitchingSource>,
    base: Option<BaseSource>,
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

// ---- the chain as data

/// From how wide the pane is, in points, that the foot line has the chain: every pane, since the row over the field is gone (the owner's A910). Where the line has no room for
/// it the bar leaves it out (`slots::WHERE_LEAST`), and the pane's head says the folder.
pub(super) const CHAIN_FROM: f32 = 0.0;
/// The most letters of each part that the chain keeps: a longer name is cut between whole clusters with an ellipsis (`graphemes::head`), and the tip has all of it.
const COMPUTER_MOST: usize = 16;
const FOLDER_MOST: usize = 24;
const BRANCH_MOST: usize = 32;

/// What the chain is made from, as the window and the Thread told it.
pub(super) struct ChainFacts<'a> {
    /// The folder the Thread works in as the head says it (`~/work/alpha`); empty where the Thread has none.
    pub path: &'a str,
    /// The name of the Computer the Thread runs on, or none for this Mac.
    pub computer: Option<&'a str>,
    /// What this Mac is called, for the tip of a Thread that runs here.
    pub this_mac: &'a str,
    pub now: Option<&'a WhereNow>,
    /// How the pull request of the branch stands.
    pub pull_request: Option<&'a BranchChip>,
    /// The agent of the Thread worked on another branch of the folder and has not worked on this one (`Record::unworked`): the tip says so.
    pub unworked: bool,
}

/// What the tip says of a branch that the agent has not worked on (Cursor's status bar says it in the segment of the branch): one part more, the last of the tip.
pub(super) const UNWORKED: &str = tr_const!("The agent hasn't worked on this branch yet");

/// The third part of the chain: where the Thread's work is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Third {
    Branch(String),
    /// A linked worktree says `Worktree` where the branch would be: its branch is its own, and the tip has it.
    Worktree,
}

/// What the chain says: `Computer > folder > branch`, each part cut to what it may be, and what the tip says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chain {
    pub computer: Option<String>,
    pub folder: String,
    pub third: Option<Third>,
    /// The dot of the pull request, where there is one.
    pub tone: Option<BranchTone>,
    /// The tip: the whole path first, then the computer, when the folder was made (a folder made for a Thread with no project), the branch as it is called, how the pull request stands and,
    /// where the agent has not worked on the branch, `UNWORKED`.
    pub path: String,
    pub more: String,
    /// A press has a repository to show (the Branch view): a folder that is no repository is a label.
    pub opens: bool,
}

impl Chain {
    /// The parts as the words that a person reads, with `>` between them.
    #[cfg(test)]
    pub(super) fn words(&self) -> String {
        let third = self.third.as_ref().map(|third| match third {
            Third::Branch(branch) => branch.clone(),
            Third::Worktree => "Worktree".to_string(),
        });
        self.computer.iter().cloned().chain(Some(self.folder.clone())).chain(third).collect::<Vec<_>>().join(" > ")
    }
}

/// `words` cut to `most` letters between whole clusters, with an ellipsis where it was cut.
fn cut(words: &str, most: usize) -> String {
    chat_options::short(words, most)
}

/// Whether the foot has a chain in a pane `pane` points wide.
pub(super) fn stands(pane: f32) -> bool {
    pane + 0.001 >= CHAIN_FROM
}

/// The chain for what is known of the Thread, or none where it works in no folder.
pub(super) fn chain(facts: &ChainFacts) -> Option<Chain> {
    let path = facts.path.trim();
    let folder = newroom::folder_of(path);
    if path.is_empty() || folder.is_empty() {
        return None;
    }
    let computer = facts.computer.map(str::trim).filter(|name| !name.is_empty());
    let now = facts.now.cloned().unwrap_or_default();
    let named = now.branch.as_deref().map(str::trim).filter(|branch| !branch.is_empty());
    let third = if now.worktree {
        Some(Third::Worktree)
    } else {
        named.map(|branch| Third::Branch(cut(branch, BRANCH_MOST)))
    };
    let mut more = Vec::new();
    more.push(match computer {
        Some(name) => tr_f!("On {name}", name = name),
        None if facts.this_mac.trim().is_empty() => tr!("On this Mac").to_string(),
        None => tr_f!("On {}", facts.this_mac.trim()),
    });
    // The chip says two words for the folder that was made for a Thread with no project, and its name on the disk is a date and an id: the tip says the date (`thread_scratch::display_name`).
    if let Some(made) = crate::thread_scratch::made_words_of_shown(path) {
        more.push(tr_f!("Folder made {when}", when = made));
    }
    if let Some(branch) = named {
        more.push(if now.worktree { tr_f!("Worktree on {branch}", branch = branch) } else { tr_f!("Branch {branch}", branch = branch) });
    } else if now.worktree {
        more.push(tr!("Worktree").to_string());
    }
    if let Some(pull_request) = facts.pull_request {
        more.push(pull_request.words.clone());
    }
    // A branch is what it is said of: a folder that stands on none, and a Worktree whose branch is its own, have nothing to add it to.
    if facts.unworked && named.is_some() && !now.worktree {
        more.push(tr!(UNWORKED).to_string());
    }
    Some(Chain {
        computer: computer.map(|name| cut(name, COMPUTER_MOST)),
        folder: cut(&folder, FOLDER_MOST),
        third,
        tone: facts.pull_request.and_then(|chip| chip.tone),
        path: path.to_string(),
        more: more.join(" \u{b7} "),
        opens: named.is_some() || now.worktree,
    })
}

impl ChatView {
    /// The window tells how to ask where the folder of this Thread stands now. A Thread that was never told has no chain, as the chip over the field never stood with no source to ask.
    pub fn set_where_source(&mut self, source: WhereSource) {
        self.pills.branch.place = Some(source);
    }

    /// The window tells the Thread whether its foot line has the status bar (`Config::show_status_bar`): the chain, the chip of the isolation and the chip of the place come and go with the
    /// switch of the settings, in a Thread that is open, with no restart.
    pub fn set_show_status_bar(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.show_status_bar != on {
            self.show_status_bar = on;
            cx.notify();
        }
    }

    /// Where the folder stands now, for the places that look at it without drawing it (the chain, the notice, a script, a test).
    pub fn where_now(&self, cx: &App) -> Option<WhereNow> {
        self.pills.branch.place.as_ref().and_then(|source| source(cx))
    }

    /// The window tells how to ask for the pull request of this Thread's branch. Without it the chain has no dot.
    pub fn set_branch_source(&mut self, source: BranchSource) {
        self.pills.branch.source = Some(source);
    }

    /// The window tells how to ask whether a switch of branch stopped halfway in this Thread's folder. Without it nothing is.
    pub fn set_halfway_source(&mut self, source: HalfwaySource) {
        self.pills.branch.halfway = Some(source);
    }

    /// The window tells how to ask whether a switch of branch is running in this Thread's folder. Without it the chip never pulses.
    pub fn set_switching_source(&mut self, source: SwitchingSource) {
        self.pills.branch.switching = Some(source);
    }

    /// The window tells how to ask which branch the person picked as the base in the branch view of this Thread's folder. Without it the changes of the branch are read against the usual base.
    pub fn set_base_source(&mut self, source: BaseSource) {
        self.pills.branch.base = Some(source);
    }

    /// The branch that the person picked as the base in the branch view, where one was picked: what the changes of the branch are read against, as that view reads them.
    pub(super) fn picked_base(&self, cx: &App) -> Option<String> {
        self.pills.branch.base.as_ref().and_then(|source| source(cx))
    }

    /// Whether a switch of branch is running in this Thread's folder now.
    fn switching_now(&self, cx: &App) -> bool {
        self.pills.branch.switching.as_ref().is_some_and(|source| source(cx))
    }

    /// Why a commit does nothing now, in the words of a tooltip, while a switch of branch stands halfway in the folder; none when none does.
    pub fn halfway_now(&self, cx: &App) -> Option<String> {
        self.pills.branch.halfway.as_ref().and_then(|source| source(cx))
    }

    /// What the pull request of the branch says now, for the places that look at it without drawing it (a script, a test).
    pub fn branch_chip_now(&self, cx: &App) -> Option<BranchChip> {
        self.pills.branch.source.as_ref().and_then(|source| source(cx))
    }

    /// The folder of this Thread as the head says it, empty where it has none.
    pub(super) fn where_path(&self, cx: &App) -> String {
        let terminal = self.terminal.read(cx);
        let said = terminal.chat().map(|log| log.cwd.clone()).unwrap_or_default();
        let full = if said.is_empty() { self.agent_root(cx).map(|root| root.to_string_lossy().into_owned()).unwrap_or_default() } else { said };
        let home = crate::os_paths::home_var().and_then(|home| home.into_string().ok());
        newroom::shown_path(&full, home.as_deref())
    }

    /// The chain for this Thread now, or none where it has none: the Thread works in no folder, or the window says nothing of where it works (`CHAIN_FROM` is 0: no width takes it away).
    pub(super) fn where_chain(&self, cx: &App) -> Option<Chain> {
        if !self.thread_width().is_none_or(stands) {
            return None;
        }
        self.pills.branch.place.as_ref()?;
        let path = self.where_path(cx);
        let now = self.where_now(cx);
        let pull_request = self.branch_chip_now(cx);
        let unworked = self.memory.branch.unworked(now.as_ref());
        let mut found = chain(&ChainFacts { path: &path, computer: self.machine.as_deref(), this_mac: &self.this_mac, now: now.as_ref(), pull_request: pull_request.as_ref(), unworked })?;
        // The folders that the Thread was started with besides its own (`Add folder…`) are named in the tip, after the rest of it: they belong to this Thread and go with it (`given_folders.rs`).
        if let Some(also) = crate::given_folders::tip_words(&self.terminal.read(cx).given_folders) {
            found.more = format!("{} \u{b7} {also}", found.more);
        }
        Some(found)
    }

    /// The tip of the chain as the Thread has it now: what it says of where the work runs (`On Studio` for a Thread on this Mac that the settings gave a name). A tip is no box, so a window test of
    /// the workspace reads it here (build305: the row over the field that said the place in words is gone wherever the chain stands, which is at every width).
    #[cfg(test)]
    pub(crate) fn where_tip(&self, cx: &App) -> Option<String> {
        self.where_chain(cx).map(|chain| chain.more)
    }

    /// The chain as an entry of the bar: a rectangle of the ladder as high as the other chips, quiet at rest, a folder, the parts with a small `>` between them, and the dot of the
    /// pull request at the end. A press asks the window to show the Branch view (`ChatEvent::Branch`), from where the chip is. It is the least of the bar's controls: it has the room that
    /// the others leave and gives up its branch first and then its folder (the parts shrink in that order), and under `slots::WHERE_LEAST` it is not drawn. In a pane under `narrow::WIDE_FROM`
    /// it is the branch's name alone, with the picture of a branch (the narrow Thread's door to the Branch view), where the folder stands on a branch or in a worktree.
    pub(super) fn where_entry(&mut self, cx: &mut Context<Self>) -> Option<slots::Entry> {
        let Some(chain) = self.where_chain(cx) else {
            forget_named("chat-where");
            forget_named("chat-above-branch");
            return None;
        };
        let theme = self.theme;
        // The chain is a chip of the one kind of the foot line (`field::foot_ink`): the ink of the text at three quarters of it, the whole of it under the pointer, no fill; the pictures and the
        // words take the ink of the chip they stand on, so that they light up together.
        let foot = field::foot_ink(theme);
        let faint = theme.text_faint;
        let seen = self.pills.branch.at.clone();
        let view = cx.entity().downgrade();
        let part = |words: String, name: &'static str, shrink: f32| {
            let mut part = named(field::foot_words(SharedString::from(words)).min_w_0().truncate(), move || name.to_string());
            part.style().flex_shrink = Some(shrink);
            part
        };
        // The sign between the parts is the caret of the place chip turned (`ICON_SMALL`, the one size of the carets of the line), in the fainter ink.
        let sign = || named(div().flex_none().child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, faint)), || "chat-where-sign".to_string());
        // A narrow Thread keeps a door to the Branch view (his A994 on b1900): under `narrow::WIDE_FROM` the chip is the picture of a branch and the branch's name alone, where the chain gave the branch
        // up first and showed a folder that opens the same view. A folder that is on no branch and in no worktree has no door, and keeps the chain.
        let alone = chain.opens && self.narrow_class() < narrow::Class::Wide;
        // What the third part says: the branch's name, or `Worktree` where the folder is a worktree.
        let third = match &chain.third {
            Some(Third::Branch(branch)) => Some(branch.clone()),
            Some(Third::Worktree) => Some(tr!("Worktree").to_string()),
            None => None,
        };
        // The word of the narrow chip of a worktree is a FIXED word, not a name, and where the foot line leaves the chain less room than the word needs (65 points at 360 in Russian, `Рабочее
        // дерево`) it was cut in the middle (`Рабочее де…`): a branch's name that ends in `…` reads as a long name, a word of the window that ends in `…` reads as a fault. So that chip has a form
        // of its own, the picture of a branch and the dot alone, which the bar draws where the word does not fit (`Entry::compact`, `slots::Bar::prepaint`); the tip says the rest.
        let fixed_word = alone && matches!(chain.third, Some(Third::Worktree));
        let mut parts: Vec<AnyElement> = Vec::new();
        match third {
            Some(name) if alone => {
                parts.push(field::foot_mark(assets::GIT_BRANCH, "chat-where-mark", theme).into_any_element());
                parts.push(part(name, "chat-where-branch", 1.0).into_any_element());
            }
            third => {
                parts.push(field::foot_mark(assets::FOLDER, "chat-where-mark", theme).into_any_element());
                if let Some(computer) = &chain.computer {
                    parts.push(part(computer.clone(), "chat-where-computer", 3.0).into_any_element());
                    parts.push(sign().into_any_element());
                }
                parts.push(part(chain.folder.clone(), "chat-where-folder", 1.0).into_any_element());
                if let Some(name) = third {
                    parts.push(sign().into_any_element());
                    parts.push(part(name, "chat-where-branch", 100.0).into_any_element());
                }
            }
        }
        let dot = || chain.tone.map(|tone| div().flex_none().child(widgets::dot(branch_dot(tone, theme), 6.0)).into_any_element());
        parts.extend(dot());
        // The same chip as the picture of a branch and the dot alone, for the bar to draw in its place where the fixed word is cut (`fixed_word`).
        let picture: Vec<AnyElement> = if fixed_word {
            std::iter::once(field::foot_mark(assets::GIT_BRANCH, "chat-where-mark", theme).into_any_element()).chain(dot()).collect()
        } else {
            Vec::new()
        };
        let opens = chain.opens;
        // While a switch of branch runs in the folder the chip dims and comes back, as the branch segment of Cursor's status bar does, so that the wait is seen (`widgets::waiting`, b3413); the
        // mark that a script reads it by is drawn only then.
        let switching = self.switching_now(cx);
        let chip_of = |parts: Vec<AnyElement>| {
            let seen = seen.clone();
            let said = seen.clone();
            let view = view.clone();
            let chip = div()
                .id("chat-where-chip")
                .group(field::FOOT_GROUP)
                .relative()
                .flex_none()
                .max_w_full()
                .h(px(field::FOOT_CHIP))
                .px(px(S2))
                .flex()
                .items_center()
                .gap(px(S1))
                // A chip of the line under the field is 20 high: the control's corner (10) on that is half the height, a capsule, and the ladder gives what is up to 26 points tall the small one (6).
                .shaped(Form::Chip)
                // The words of every chip of the line are `field::foot_words`, set on the words themselves (the kit's Button sets its own size over any given to it, and a plain box says
                // the same number), so that the line reads as one size (the owner's A948d: the block with `Supervised` did not fit the row with the folder and the branch, a point larger than they were).
                .text_xs()
                .text_color(foot.rest)
                .when(opens, |this| this.cursor_pointer().hover(|style| style.text_color(foot.pointed)))
                .tooltip(widgets::tip_with(chain.path.clone(), chain.more.clone(), theme))
                .when(opens, |this| {
                    this.on_click(move |event: &ClickEvent, _, cx| {
                        let at = seen.get().unwrap_or_else(|| gpui_kit::Bounds::new(event.position(), gpui_kit::size(px(0.0), px(0.0))));
                        view.update(cx, |_, cx| cx.emit(ChatEvent::Branch(at))).ok();
                    })
                })
                .child(gpui_kit::canvas(move |bounds, _, _| said.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
                .children(parts);
            let chip = if switching { named(chip, || "chat-where-busy".to_string()) } else { chip };
            // The old name of the chip over the field is kept for the scripts that press it: it is the same chip, one step wider.
            let chip = named(named(chip, || "chat-where".to_string()), || "chat-above-branch".to_string());
            if switching { widgets::waiting(chip, "chat-where-wait") } else { chip.into_any_element() }
        };
        let entry = slots::Entry::new(slots::Slot::Where, chip_of(parts));
        Some(if fixed_word { entry.compact(chip_of(picture)) } else { entry })
    }

    /// What the chip that says the place the Thread runs at says: the Computer's name where it runs on one, else what this Mac is called (`This Mac` while the settings give it no
    /// name: `sidebar::this_mac_label`), each cut to what a chip of the line may say, and the picture of what it is.
    pub(super) fn place_words(&self) -> (&'static str, String) {
        match self.machine.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => (assets::SERVER, cut(name, COMPUTER_MOST)),
            None => (crate::this_computer::picture(), cut(&crate::sidebar::this_mac_label(&self.this_mac), COMPUTER_MOST)),
        }
    }

    /// The quiet chip after the chain, as Cursor's foot has it (the owner's A959, P1): the picture of a laptop (of a computer where the Thread runs on one), `This Mac` (or the
    /// Computer's own name) and a caret, in the one ink of the chips of the line (`field::foot_ink`), 24 high, and drawn on a Thread on this Mac too. A press, or Return or Space
    /// with the keyboard on it, opens the list of places under it (`ChatEvent::PlaceMenu`, the list that the row over the field of an empty Thread has: this Mac, each Computer, and
    /// the way to add one). It stands where the chain does, in the room that the chain and the chip of the isolation leave when their words are whole, and where they leave less it is its
    /// picture and the caret alone (`Entry::compact`, `slots::replanned_with_place_picture`: a chip that was dropped with no sign left a person in Russian at 900 points with the Files panel
    /// open with no way to see where the Thread runs, where the English line kept it); it is not drawn where there is no room even for that (`slots::plan_with_bare`).
    pub(super) fn place_entry(&mut self, cx: &mut Context<Self>) -> Option<slots::Entry> {
        if self.where_chain(cx).is_none() {
            forget_named("chat-place");
            return None;
        }
        let theme = self.theme;
        let foot = field::foot_ink(theme);
        let (picture, words) = self.place_words();
        let said = self.pills.branch.place_at.clone();
        let view = cx.entity().downgrade();
        let handle = self.stop_handle("chat-place", cx);
        // The chip with its words, and the same with its picture and caret alone: one is drawn, the other is dropped (`Entry::compact`).
        let chip_of = |words: Option<&str>| {
            let (said, seen, view) = (said.clone(), said.clone(), view.clone());
            let name = words.map(|words| named(field::foot_words(SharedString::from(words.to_string())).min_w_0().truncate(), || "chat-place-words".to_string()));
            let chip = div()
                .id("chat-place-chip")
                .group(field::FOOT_GROUP)
                .relative()
                .flex_none()
                .h(px(field::FOOT_CHIP))
                .px(px(S2))
                .flex()
                .items_center()
                .gap(px(S1))
                // The small corner of the ladder, as the chain's chips have it (the chip is 20 high).
                .shaped(Form::Chip)
                // The one size of the words of the line is set on the words (`field::foot_words`), as the chain has them.
                .text_xs()
                .text_color(foot.rest)
                .cursor_pointer()
                .hover(|style| style.text_color(foot.pointed))
                // No tip: one that is on its way when the list under the chip opens is not taken back by GPUI (`newroom::room_picker` has none either), and the caret says what the chip is.
                .on_click(move |event: &ClickEvent, _, cx| {
                    // The list hangs from the foot of the chip as the last frame laid it out, whether it was pressed with the mouse or with a key.
                    let at = seen.get().map_or(event.position(), |bounds| bounds.bottom_left() + gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(2.0)));
                    view.update(cx, |_, cx| cx.emit(ChatEvent::PlaceMenu(at))).ok();
                })
                .child(gpui_kit::canvas(move |bounds, _, _| said.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
                .child(field::foot_mark(picture, "chat-place-mark", theme))
                .children(name)
                .child(named(div().flex_none().child(field::foot_picture(assets::CHEVRON_DOWN, crate::controls::ICON_SMALL, theme)), || "chat-place-caret".to_string()));
            named(crate::controls::key_stop(chip, &handle, "chat-place", &theme), || "chat-place".to_string()).into_any_element()
        };
        Some(slots::Entry::new(slots::Slot::Place, chip_of(Some(&words))).compact(chip_of(None)))
    }
}
