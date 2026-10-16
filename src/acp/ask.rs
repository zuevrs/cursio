use super::*;

// ---- what it asks of the user ---------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
    Other,
}

impl Way {
    /// What the protocol calls it, which is what a window is told (`chat::Shape::ways`).
    pub fn word(self) -> &'static str {
        match self {
            Way::AllowOnce => "allow_once",
            Way::AllowAlways => "allow_always",
            Way::RejectOnce => "reject_once",
            Way::RejectAlways => "reject_always",
            Way::Other => "other",
        }
    }
}

/// One of the answers the agent offers to a permission.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub way: Way,
}

/// A permission the agent asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    /// The call it is about.
    pub call: String,
    pub title: String,
    pub kind: String,
    /// What it is to do, to be looked at before it is allowed.
    pub details: Vec<Detail>,
    pub offers: Vec<Offer>,
}

impl Ask {
    /// What a `session/request_permission` asks. The call it is about may
    /// not have been told of yet, or told of in part: what it says is added
    /// to what is known.
    pub fn of(params: &Value, transcript: &mut Transcript) -> (Ask, Vec<Draw>) {
        let call = params.get("toolCall").cloned().unwrap_or(Value::Null);
        let draws = if text(&call, "toolCallId").is_some() {
            transcript.tool_call(&call)
        } else {
            Vec::new()
        };
        let known = text(&call, "toolCallId").and_then(|id| transcript.tools.get_mut(id));
        let (title, kind, details) = match known {
            Some(tool) => {
                let mut details = Vec::new();
                if tool.kind == "execute"
                    && let Some(command) = tool.input.as_ref().and_then(command_of) {
                        details.push(Detail::Output(format!("$ {}", cut(&command, MOST_LINE))));
                    }
                details.extend(details_of(&tool.content, false));
                (tool.title.clone(), tool.kind.clone(), cap(details))
            }
            None => ("a tool call".to_string(), "other".to_string(), Vec::new()),
        };
        let offers = params
            .get("options")
            .and_then(Value::as_array)
            .map(|options| {
                options
                    .iter()
                    .filter_map(|option| {
                        Some(Offer {
                            id: text(option, "optionId")?.to_string(),
                            name: text(option, "name").unwrap_or("?").to_string(),
                            way: match text(option, "kind") {
                                Some("allow_once") => Way::AllowOnce,
                                Some("allow_always") => Way::AllowAlways,
                                Some("reject_once") => Way::RejectOnce,
                                Some("reject_always") => Way::RejectAlways,
                                _ => Way::Other,
                            },
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let call = text(&call, "toolCallId").unwrap_or_default().to_string();
        (Ask { call, title, kind, details, offers }, draws)
    }

    /// The answer that allows just this.
    fn allowing(&self) -> Option<usize> {
        [Way::AllowOnce, Way::AllowAlways]
            .iter()
            .find_map(|way| self.offers.iter().position(|offer| offer.way == *way))
    }

    /// The answer that refuses just this.
    pub(super) fn rejecting(&self) -> Option<usize> {
        [Way::RejectOnce, Way::RejectAlways]
            .iter()
            .find_map(|way| self.offers.iter().position(|offer| offer.way == *way))
    }
}

impl Approve {
    /// Which answer to give without asking, if one is.
    pub(super) fn allows(self, ask: &Ask) -> Option<usize> {
        match self {
            Approve::Ask => None,
            Approve::All => ask.allowing(),
            Approve::Read if matches!(ask.kind.as_str(), "read" | "search" | "think" | "fetch") => {
                ask.allowing()
            }
            Approve::Read => None,
        }
    }
}

pub(super) fn selected(ask: &Ask, at: usize) -> Value {
    json!({"outcome": {"outcome": "selected", "optionId": ask.offers[at].id}})
}

pub(super) fn cancelled() -> Value {
    json!({"outcome": {"outcome": "cancelled"}})
}
