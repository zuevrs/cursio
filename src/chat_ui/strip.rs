//! The strip under the message field: what it shows, and when it is not there at all.
//!
//! A plain local thread at the default tools level, with nothing allowed for the session and nothing to put back, has nothing to say under
//! the field, so the strip is empty (`None`, 0 pt). A thread on another computer names that computer and how the link stands (`Up`,
//! `Reconnecting…`, `Disconnected`); a local thread whose link is down says so on the pane's veil and state chip (`pane_view.rs`), never a
//! second time here. The branch is in the pane header already and never in the strip. The Checkpoints chip comes when the person asked
//! for checkpoints, or when the thread has a turn that changed files (so that there is something to put back): a thread that began and
//! changed nothing has no line under its field, whatever the folder is.
//!
//! The lines OVER the field (the plan that is pinned there while the agent is at it, the offer to commit what it changed) are decided here
//! too, by `strip_wants`: each stands in for a card of the conversation, and is there only while that card cannot be seen.

/// How the link to the session stands, read from the terminal (`lost`, `reconnecting`) and the chat log (`over`, `working`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LinkState {
    Up,
    Working,
    Reconnecting,
    Lost,
    Ended,
}

impl LinkState {
    pub(super) fn from_flags(lost: bool, reconnecting: bool, over: bool, working: bool) -> Self {
        if lost {
            Self::Lost
        } else if reconnecting {
            Self::Reconnecting
        } else if over {
            Self::Ended
        } else if working {
            Self::Working
        } else {
            Self::Up
        }
    }
}

/// The facts that decide which chips sit in the strip under the message field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StripFacts {
    pub(super) local: bool,
    pub(super) machine: Option<String>,
    pub(super) link: LinkState,
    pub(super) tools: Option<String>,
    pub(super) allowed: usize,
    pub(super) on_branch: bool,
    /// The config says yes to checkpoints (`checkpoints = true`). Not said is not this: a thread keeps checkpoints unless the config says
    /// no, and a chip in every thread for what is on by itself is what the strip under the field is not for.
    pub(super) checkpoints_on: bool,
    /// A turn of the thread was kept and changed files: there is something that can be put back.
    pub(super) changed_files: bool,
    pub(super) plain_tools: Option<String>,
    pub(super) other_servers: usize,
}

/// One chip in the strip under the message field, in left-to-right order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum StripItem {
    Computer { name: String, link: LinkState },
    Tools,
    Allowing(usize),
    Checkpoints,
}

pub(super) fn computer_item_words(machine: Option<&str>, link: LinkState) -> String {
    let base = super::cursor::computer_words(false, machine);
    match link {
        LinkState::Reconnecting => format!("{base} \u{b7} Reconnecting\u{2026}"),
        LinkState::Lost => format!("{base} \u{b7} Disconnected"),
        LinkState::Up | LinkState::Working | LinkState::Ended => base,
    }
}

fn norm_tools(tools: Option<&str>) -> Option<&str> {
    tools.map(str::trim).filter(|level| !level.is_empty() && !level.eq_ignore_ascii_case("none"))
}

/// The pure rule for the strip under the message field: empty on this Mac when nothing optional is active.
/// A `Tools` chip is shown only when the thread's tools are not the plain ones of the Tools page (for instance,
/// tools are off while the default is on, or at a level other than the Tools page's, or the thread has MCP servers of its own).
pub(super) fn strip_items(facts: &StripFacts) -> Vec<StripItem> {
    let mut items = Vec::new();
    if !facts.local {
        let name = computer_item_words(facts.machine.as_deref(), facts.link);
        items.push(StripItem::Computer { name, link: facts.link });
    }
    if norm_tools(facts.tools.as_deref()) != norm_tools(facts.plain_tools.as_deref()) || facts.other_servers > 0 {
        items.push(StripItem::Tools);
    }
    if facts.allowed > 0 {
        items.push(StripItem::Allowing(facts.allowed));
    }
    if facts.on_branch && (facts.checkpoints_on || facts.changed_files) {
        items.push(StripItem::Checkpoints);
    }
    items
}

/// What the line over the field says on top of what the conversation already shows. The plan and the changes of a turn are cards in
/// the conversation; the line over the field stands in for the card only while the card cannot be seen, so that each is on screen once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wants {
    /// `Plan 2/6 · the step`, over the field.
    pub(super) plan: bool,
    /// `Create branch and commit`, over the field: the one thing to do with the changes that the card does not have.
    pub(super) commit: bool,
}

/// The pure rule for the line over the field. `card_in_view` is whether the card that it would stand in for is on screen: the card of the
/// plan while the agent is at it, the card of the changes when it has ended (the two are never wanted together, the plan is pinned only
/// while the turn runs and the commit is offered only after it). `plan` is whether a plan is at work and `changes` whether there are
/// changes that nothing was asked to commit. A card that is on screen says the numbers and the steps itself.
pub(super) fn strip_wants(card_in_view: bool, plan: bool, changes: bool) -> Wants {
    Wants { plan: plan && !card_in_view, commit: changes && !card_in_view }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_facts() -> StripFacts {
        StripFacts {
            local: true,
            machine: None,
            link: LinkState::Up,
            tools: None,
            allowed: 0,
            on_branch: false,
            checkpoints_on: false,
            changed_files: false,
            plain_tools: None,
            other_servers: 0,
        }
    }

    #[test]
    fn local_chat_with_no_tools_and_nothing_allowed_is_empty() {
        assert_eq!(strip_items(&local_facts()), Vec::new());
        // Even if a machine name was left on a local pane or the link is reconnecting/lost, a local chat shows no Computer chip.
        for link in [LinkState::Up, LinkState::Working, LinkState::Reconnecting, LinkState::Lost, LinkState::Ended] {
            let facts = StripFacts {
                local: true,
                machine: Some("workstation".into()),
                link,
                ..local_facts()
            };
            assert_eq!(strip_items(&facts), Vec::new(), "local chat at {link:?} has no Computer item");
        }
    }

    #[test]
    fn remote_chat_shows_computer_and_reconnecting_and_lost_change_its_words() {
        let up = StripFacts {
            local: false,
            machine: Some("build-box".into()),
            link: LinkState::Up,
            ..local_facts()
        };
        assert_eq!(
            strip_items(&up),
            vec![StripItem::Computer {
                name: "build-box".into(),
                link: LinkState::Up,
            }]
        );

        let working = StripFacts {
            link: LinkState::Working,
            ..up.clone()
        };
        assert_eq!(
            strip_items(&working),
            vec![StripItem::Computer {
                name: "build-box".into(),
                link: LinkState::Working,
            }]
        );

        let reconnecting = StripFacts {
            link: LinkState::Reconnecting,
            ..up.clone()
        };
        assert_eq!(
            strip_items(&reconnecting),
            vec![StripItem::Computer {
                name: "build-box \u{b7} Reconnecting\u{2026}".into(),
                link: LinkState::Reconnecting,
            }]
        );

        let lost = StripFacts {
            link: LinkState::Lost,
            ..up.clone()
        };
        assert_eq!(
            strip_items(&lost),
            vec![StripItem::Computer {
                name: "build-box \u{b7} Disconnected".into(),
                link: LinkState::Lost,
            }]
        );

        let unnamed = StripFacts {
            local: false,
            machine: None,
            link: LinkState::Reconnecting,
            ..local_facts()
        };
        assert_eq!(
            strip_items(&unnamed),
            vec![StripItem::Computer {
                name: "Remote \u{b7} Reconnecting\u{2026}".into(),
                link: LinkState::Reconnecting,
            }]
        );
    }

    #[test]
    fn tools_item_only_when_level_is_not_none() {
        assert_eq!(strip_items(&local_facts()), Vec::new());
        assert_eq!(
            strip_items(&StripFacts {
                tools: Some("none".into()),
                ..local_facts()
            }),
            Vec::new()
        );
        assert_eq!(
            strip_items(&StripFacts {
                tools: Some(String::new()),
                ..local_facts()
            }),
            Vec::new()
        );
        for level in ["Read: panes, status.", "Panes: send, answer.", "All: panes, screen, git."] {
            assert_eq!(
                strip_items(&StripFacts {
                    tools: Some(level.into()),
                    ..local_facts()
                }),
                vec![StripItem::Tools]
            );
        }
        // A plain local thread at the default tools level has no Tools chip unless it has MCP servers of its own,
        // or its tools were turned off or set to a level other than the Tools page's.
        let plain = Some("panes, browser, project, plugins".to_string());
        assert_eq!(
            strip_items(&StripFacts {
                tools: plain.clone(),
                plain_tools: plain.clone(),
                ..local_facts()
            }),
            Vec::new()
        );
        assert_eq!(
            strip_items(&StripFacts {
                tools: None,
                plain_tools: plain.clone(),
                ..local_facts()
            }),
            vec![StripItem::Tools],
            "tools off while default is on shows Tools chip"
        );
        assert_eq!(
            strip_items(&StripFacts {
                tools: Some("panes, browser, project, plugins (read only)".into()),
                plain_tools: plain.clone(),
                ..local_facts()
            }),
            vec![StripItem::Tools],
            "non-default tools level shows Tools chip"
        );
        assert_eq!(
            strip_items(&StripFacts {
                tools: plain.clone(),
                plain_tools: plain,
                other_servers: 1,
                ..local_facts()
            }),
            vec![StripItem::Tools],
            "thread with MCP servers of its own shows Tools chip"
        );
    }

    #[test]
    fn allowing_item_only_when_allowed_is_positive() {
        assert_eq!(
            strip_items(&StripFacts {
                allowed: 0,
                ..local_facts()
            }),
            Vec::new()
        );
        assert_eq!(
            strip_items(&StripFacts {
                allowed: 3,
                ..local_facts()
            }),
            vec![StripItem::Allowing(3)]
        );
    }

    #[test]
    fn a_plain_thread_on_a_branch_has_no_checkpoints_chip_until_checkpoints_are_asked_for_or_a_turn_changed_files() {
        // (on a branch, checkpoints asked for, a turn changed files, the chip comes)
        let table = [
            (false, false, false, false),
            (false, true, false, false),
            (false, false, true, false),
            (false, true, true, false),
            (true, false, false, false),
            (true, true, false, true),
            (true, false, true, true),
            (true, true, true, true),
        ];
        for (on_branch, checkpoints_on, changed_files, comes) in table {
            let facts = StripFacts { on_branch, checkpoints_on, changed_files, ..local_facts() };
            let expected = if comes { vec![StripItem::Checkpoints] } else { Vec::new() };
            assert_eq!(strip_items(&facts), expected, "on a branch {on_branch}, checkpoints asked for {checkpoints_on}, files changed {changed_files}");
        }
    }

    #[test]
    fn checkpoints_item_when_on_branch_and_no_branch_item_for_any_input() {
        let all = StripFacts {
            local: false,
            machine: Some("prod".into()),
            link: LinkState::Up,
            tools: Some("All".into()),
            allowed: 2,
            on_branch: true,
            checkpoints_on: true,
            changed_files: true,
            plain_tools: None,
            other_servers: 0,
        };
        let items = strip_items(&all);
        assert_eq!(
            items,
            vec![
                StripItem::Computer {
                    name: "prod".into(),
                    link: LinkState::Up,
                },
                StripItem::Tools,
                StripItem::Allowing(2),
                StripItem::Checkpoints,
            ]
        );
    }

    #[test]
    fn link_state_prioritises_lost_then_reconnecting_then_ended_then_working() {
        assert_eq!(LinkState::from_flags(true, true, true, true), LinkState::Lost);
        assert_eq!(LinkState::from_flags(false, true, true, true), LinkState::Reconnecting);
        assert_eq!(LinkState::from_flags(false, false, true, true), LinkState::Ended);
        assert_eq!(LinkState::from_flags(false, false, false, true), LinkState::Working);
        assert_eq!(LinkState::from_flags(false, false, false, false), LinkState::Up);
    }

    #[test]
    fn the_line_over_the_field_stands_in_for_a_card_only_while_the_card_is_out_of_sight() {
        // (card in view, a plan at work, changes to commit) -> (the plan over the field, the commit over the field)
        let table = [
            (false, false, false, false, false),
            // The card of the plan is on screen: it says the steps, so the line over the field does not.
            (true, true, false, false, false),
            // It is scrolled out of sight: the line says how far the plan has come.
            (false, true, false, true, false),
            // The card of the changes is on screen: it has the files, the numbers and Review, Undo All and Keep All.
            (true, false, true, false, false),
            // It is out of sight: the one thing the card has not, the commit, is over the field.
            (false, false, true, false, true),
            // With nothing to say, a card out of sight makes nothing appear, and one in sight keeps it so.
            (true, false, false, false, false),
        ];
        for (card_in_view, plan, changes, wants_plan, wants_commit) in table {
            assert_eq!(
                strip_wants(card_in_view, plan, changes),
                Wants { plan: wants_plan, commit: wants_commit },
                "card in view {card_in_view}, plan at work {plan}, changes to commit {changes}"
            );
        }
    }
}
