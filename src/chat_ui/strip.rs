//! The strip under the message field: what it shows, and when it is not there at all.
//!
//! A chat that runs on this Mac with no tools and nothing allowed for the session has nothing to say under the field, so the strip is
//! empty (`None`, 0 pt). A chat on another computer names that computer and how the link stands (`Up`, `Reconnecting…`, `Disconnected`);
//! a local chat whose link is down says so on the pane's veil and state chip (`pane_view.rs`), never a second time here. The branch is
//! in the pane header already and never in the strip.

/// How the link to the session stands, read from the terminal (`lost`, `reconnecting`) and the chat log (`over`, `working`).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LinkState {
    Up,
    Working,
    Reconnecting,
    Lost,
    Ended,
}

#[allow(dead_code)]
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
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StripFacts {
    pub(super) local: bool,
    pub(super) machine: Option<String>,
    pub(super) link: LinkState,
    pub(super) tools: Option<String>,
    pub(super) allowed: usize,
    pub(super) on_branch: bool,
}

/// One chip in the strip under the message field, in left-to-right order.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum StripItem {
    Computer { name: String, link: LinkState },
    Tools,
    Allowing(usize),
    Checkpoints,
}

#[allow(dead_code)]
pub(super) fn computer_item_words(machine: Option<&str>, link: LinkState) -> String {
    let base = super::cursor::computer_words(false, machine);
    match link {
        LinkState::Reconnecting => format!("{base} \u{b7} Reconnecting\u{2026}"),
        LinkState::Lost => format!("{base} \u{b7} Disconnected"),
        LinkState::Up | LinkState::Working | LinkState::Ended => base,
    }
}

/// The pure rule for the strip under the message field: empty on this Mac when nothing optional is active.
#[allow(dead_code)]
pub(super) fn strip_items(facts: &StripFacts) -> Vec<StripItem> {
    let mut items = Vec::new();
    if !facts.local {
        let name = computer_item_words(facts.machine.as_deref(), facts.link);
        items.push(StripItem::Computer { name, link: facts.link });
    }
    if facts
        .tools
        .as_deref()
        .is_some_and(|level| !level.trim().is_empty() && !level.trim().eq_ignore_ascii_case("none"))
    {
        items.push(StripItem::Tools);
    }
    if facts.allowed > 0 {
        items.push(StripItem::Allowing(facts.allowed));
    }
    if facts.on_branch {
        items.push(StripItem::Checkpoints);
    }
    items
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
    fn checkpoints_item_when_on_branch_and_no_branch_item_for_any_input() {
        let all = StripFacts {
            local: false,
            machine: Some("prod".into()),
            link: LinkState::Up,
            tools: Some("All".into()),
            allowed: 2,
            on_branch: true,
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
}
