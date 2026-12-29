//! What a plugin made, shown before anything is done with it: the words that would go, where they would go, and the one way that they get there.
//!
//! The way is a type. A `Shown` is made from what the plugin answered, the line's own place for its words (the manifest's, not the answer's) and the binding of what it was asked about. The only way to a
//! `Delivery`, which is what the Thread acts on, is `Shown::accept`, which is the person's yes: it takes the preview by value (a preview is said yes to once), looks at the binding once more against the live Thread
//! at that moment, and gives the words that were SHOWN, as they were shown. No answer reaches the field, the clipboard or a new Thread by any other way, and no way sends anything from here: the field of this Thread
//! and of a new Thread are fields, and the person sends what is in them as they send anything.

use super::anchors::Rebuilt;
use super::bind::{Binding, Stale};
use super::outcome::Made;
use crate::plugin_host::actions::{Offer, Target};
use std::ops::Range;

/// How the words are to take their place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// A rewrite of the draft: the stretch of it that the words replace (`whole` for all of it), the words that stood there, and the new words with their chips.
    Replace { whole: bool, range: Range<usize>, was: String, now: Rebuilt },
    /// Words of a message action that go to the line's place.
    Put { target: Target },
}

/// What a plugin made, as it is shown for a yes or a no.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    binding: Binding,
    offer: Offer,
    plan: Plan,
    made: Made,
    given: String,
}

/// What the person said yes to: the words and the place. It is made by `Shown::accept` and by nothing else.
#[derive(Debug, PartialEq, Eq)]
pub struct Delivery {
    put: Put,
}

/// Where the words of a delivery go.
#[derive(Debug, PartialEq, Eq)]
pub enum Put {
    /// The draft is made again: the stretch is replaced by the new words and the chips stand where they were put.
    Replace { range: Range<usize>, now: Rebuilt },
    /// The field of this Thread: at the caret, or in place of the words that are selected in it.
    Draft(String),
    /// The field of a new Thread of the same agent and folder, unsent.
    NewThread(String),
    /// The clipboard.
    Clipboard(String),
}

impl Delivery {
    pub fn put(self) -> Put {
        self.put
    }
}

impl Shown {
    /// The preview of `made`. Where the words replace a stretch of the draft they are shown as the draft will hold them, with each chip's own words where its mark was.
    pub fn new(binding: Binding, offer: Offer, plan: Plan, mut made: Made, given: String) -> Shown {
        if let Plan::Replace { now, .. } = &plan {
            made.text = now.text.clone();
        }
        Shown { binding, offer, plan, made, given }
    }

    pub fn offer(&self) -> &Offer {
        &self.offer
    }

    #[cfg(any(test, test_support))]
    pub fn binding(&self) -> &Binding {
        &self.binding
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The words, exactly as they would go.
    pub fn text(&self) -> &str {
        &self.made.text
    }

    /// The plugin's own line about what it did, one line, empty for none.
    pub fn note(&self) -> &str {
        &self.made.note
    }

    /// How many characters were left out of the words in cleaning them.
    pub fn hidden(&self) -> usize {
        self.made.hidden
    }

    /// What the plugin was given, for a line of the card: `214 characters of your draft`.
    pub fn given(&self) -> &str {
        &self.given
    }

    /// Where the words go, as the manifest said: a rewrite always goes back to the draft.
    #[cfg(any(test, test_support))]
    pub fn target(&self) -> Target {
        match &self.plan {
            Plan::Replace { .. } => Target::Draft,
            Plan::Put { target } => *target,
        }
    }

    /// Where the words go, in the words of the card.
    pub fn goes_words(&self) -> String {
        match &self.plan {
            Plan::Replace { whole: true, .. } => tr!("In place of your whole draft").to_string(),
            Plan::Replace { whole: false, .. } => tr!("In place of the selected words of your draft").to_string(),
            Plan::Put { target: Target::Draft } => tr!("Into your draft").to_string(),
            Plan::Put { target: Target::NewThread } => tr!("In a new Thread, not sent").to_string(),
            Plan::Put { target: Target::Clipboard } => tr!("On the clipboard").to_string(),
        }
    }

    /// The word of the way on, which says what it does.
    pub fn go_label(&self) -> String {
        match &self.plan {
            Plan::Replace { .. } => tr!("Replace").to_string(),
            Plan::Put { target: Target::Draft } => tr!("Put in draft").to_string(),
            Plan::Put { target: Target::NewThread } => tr!("Open Thread").to_string(),
            Plan::Put { target: Target::Clipboard } => tr!("Copy").to_string(),
        }
    }

    /// The person said yes. `now` is the binding of the live Thread at this moment: where anything that the words depend on has changed since the line was picked, nothing is delivered and the answer is gone.
    pub fn accept(self, now: &Binding) -> Result<Delivery, Stale> {
        if let Some(stale) = self.binding.stale_against(now) {
            return Err(stale);
        }
        let put = match self.plan {
            Plan::Replace { range, now, .. } => Put::Replace { range, now },
            Plan::Put { target: Target::Draft } => Put::Draft(self.made.text),
            Plan::Put { target: Target::NewThread } => Put::NewThread(self.made.text),
            Plan::Put { target: Target::Clipboard } => Put::Clipboard(self.made.text),
        };
        Ok(Delivery { put })
    }
}
