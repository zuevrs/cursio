//! What the help sheet holds and what a press on it does, with no window: the tests drive it as the person does, and the view (`view.rs`) only draws it and passes the presses on.
//!
//! The sheet opens on a `Case`. For a trouble it holds the offer (the steps, and where an agent could be asked the report), the report as the person has cut it, and what it showed
//! (`Basis`). A press that would make the help Thread is never trusted on what was shown: the window reads what is true at that moment (`Live`) and `press` compares the two. If anything
//! differs (another agent would be asked, its account or the way it starts changed, the report is not the same) nothing is made: the sheet shows what is true now with a line that says
//! what changed, and the person's next press is their word on it. A press while a Thread is being made, or after one was, does nothing, so a double click makes one Thread.

use super::case::{Case, Machine};
use super::draft::{Environment, Field, Snapshot};
use super::offer::{Basis, Changed, Check, Help, Loops, Offer, Recipient, Unavailable, Why, revalidate};
use super::steps::{Outcome, Standing, after_look, steps_for};
use super::trouble::Decision;

/// A line over the sheet that says why it is not what the person saw a moment ago, or why nothing was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// What was shown changed before the press: the sheet is new, and nothing was made.
    Changed(Changed),
    /// Nobody can be asked any more: the steps stand alone.
    Gone(Why),
    /// The Thread could not be made as a private one: nothing was made.
    NotMade(Unavailable),
}

impl Notice {
    pub fn words(self) -> String {
        match self {
            Notice::Changed(Changed::Recipient) => tr!("Another agent would be asked now. Check it, then press again.").to_string(),
            Notice::Changed(Changed::Account) => tr!("The account it would use changed. Check it, then press again.").to_string(),
            Notice::Changed(Changed::Line) => tr!("How that agent would start changed. Check it, then press again.").to_string(),
            Notice::Changed(Changed::Report) => tr!("What Cursio saw changed, so the list is new. Check it, then press again.").to_string(),
            Notice::Changed(Changed::Machine) => tr!("The Thread is on another computer now. Check it, then press again.").to_string(),
            Notice::Gone(why) => why.words().to_string(),
            Notice::NotMade(why) => tr_f!("Nothing was made. {why}", why = why.words()),
        }
    }
}

/// What the window is asked to make: the agent to ask, and the text that its field is given. The text is exactly what the person saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    pub recipient: Recipient,
    pub text: String,
    /// Where the trouble is, for the window that makes the Thread to know which Thread it was made for.
    pub about: Machine,
}

/// What is true at the moment of a press, read by the window: the offer made again, the report made again where the Thread can still be read, and the computer the Thread is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    pub offer: Offer,
    pub snapshot: Option<Snapshot>,
    pub machine: Machine,
}

/// What a press comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Everything holds: make this.
    Make(Prepared),
    /// Nothing is made: the sheet shows why.
    Stay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Open,
    /// The Thread is being made: a second press waits for the answer.
    Making,
    /// A Thread was made: the sheet is on its way out.
    Done,
}

/// The sheet.
#[derive(Clone, Debug)]
pub struct Sheet {
    case: Case,
    decision: Decision,
    offer: Option<Offer>,
    snapshot: Option<Snapshot>,
    basis: Option<Basis>,
    notice: Option<Notice>,
    outcome: Option<Outcome>,
    stage: Stage,
}

impl Sheet {
    /// The sheet for a case that was decided on (`trouble::on_screen` or `on_request`), with the agents that could be asked.
    pub fn open(case: Case, decision: Decision, recipients: &[Recipient], loops: &Loops, env: &Environment) -> Sheet {
        let offer = match decision {
            Decision::Trouble(trouble) => Some(Offer::new(&case, trouble, recipients, loops)),
            _ => None,
        };
        let snapshot = match (&decision, &offer) {
            (Decision::Trouble(trouble), Some(Offer { help: Help::Ask(_), .. })) => Some(Snapshot::of(&case, *trouble, env)),
            _ => None,
        };
        let mut sheet = Sheet { case, decision, offer, snapshot, basis: None, notice: None, outcome: None, stage: Stage::Open };
        sheet.retake();
        sheet
    }

    pub fn case(&self) -> &Case {
        &self.case
    }

    pub fn decision(&self) -> Decision {
        self.decision
    }

    pub fn offer(&self) -> Option<&Offer> {
        self.offer.as_ref()
    }

    /// The report as the person has it now, where an agent could be asked.
    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.snapshot.as_ref()
    }

    pub fn notice(&self) -> Option<Notice> {
        self.notice
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Whether a Thread is being made or was.
    pub fn is_busy(&self) -> bool {
        self.stage != Stage::Open
    }

    /// The recipient that the sheet shows and would ask, if it would ask one.
    pub fn recipient(&self) -> Option<&Recipient> {
        match self.offer.as_ref().map(|offer| &offer.help) {
            Some(Help::Ask(who)) => Some(who),
            _ => None,
        }
    }

    /// What the sheet shows is what a press would be held to: the basis is taken again whenever the person or a look changes what is shown.
    fn retake(&mut self) {
        self.basis = match (self.recipient(), &self.snapshot) {
            (Some(who), Some(snapshot)) => Basis::of(who, snapshot, &self.case.machine),
            _ => None,
        };
    }

    /// The person takes a field out of the report, or puts it back. The change is theirs, so the sheet takes what is shown as its new basis.
    pub fn toggle(&mut self, field: Field) {
        if self.stage != Stage::Open {
            return;
        }
        if let Some(snapshot) = &mut self.snapshot {
            let now = snapshot.is_included(field);
            snapshot.set_included(field, !now);
        }
        self.notice = None;
        self.retake();
    }

    /// A look at the agent again found `standing`. The steps and the report are made again from it, keeping what the person took out; what the look found is said in a line.
    pub fn looked(&mut self, standing: Standing, env: &Environment) {
        let Decision::Trouble(trouble) = self.decision else { return };
        if self.stage != Stage::Open {
            return;
        }
        self.outcome = Some(after_look(trouble, &standing));
        self.case.standing = standing;
        if let Some(offer) = &mut self.offer {
            offer.steps = steps_for(trouble, &self.case.standing);
        }
        if let Some(shown) = self.snapshot.take() {
            let mut fresh = Snapshot::of(&self.case, trouble, env);
            fresh.carry_choices(&shown);
            self.snapshot = Some(fresh);
        }
        self.retake();
    }

    /// Reads `live` against what was shown, and takes on what is true now where it differs. The answer is what `press` acts on, and what the window asks for by itself when something it
    /// watches changes (an account, a setting), so that what is on the sheet follows what would happen.
    pub fn reconcile(&mut self, live: &Live) -> Check {
        let Some(basis) = self.basis.clone() else { return Check::Same };
        let Some(shown) = self.snapshot.clone() else { return Check::Same };
        // The report made again keeps what the person took out; one that can no longer be made (the Thread is gone) is the one that was shown.
        let mut now = live.snapshot.clone().unwrap_or_else(|| shown.clone());
        now.carry_choices(&shown);
        let check = revalidate(&basis, &live.offer, &now, &live.machine);
        match &check {
            Check::Same => {}
            Check::Changed(changed) => {
                self.offer = Some(live.offer.clone());
                self.snapshot = Some(now);
                self.case.machine = live.machine.clone();
                self.notice = Some(Notice::Changed(*changed));
                self.retake();
            }
            Check::Gone(why) => {
                self.offer = Some(live.offer.clone());
                self.snapshot = None;
                self.notice = Some(Notice::Gone(*why));
                self.retake();
            }
        }
        check
    }

    /// The person presses to prepare the draft. Nothing is made unless what was shown still holds; and while one Thread is being made, or after it was, a press makes nothing more.
    pub fn press(&mut self, live: &Live) -> Pressed {
        if self.stage != Stage::Open {
            return Pressed::Stay;
        }
        // What was shown is what a press is held to: with no basis (nobody that can be asked privately) there is nothing that could be made.
        let (Some(who), Some(snapshot), Some(_)) = (self.recipient().cloned(), self.snapshot.clone(), self.basis.as_ref()) else { return Pressed::Stay };
        match self.reconcile(live) {
            Check::Same => {
                self.notice = None;
                self.stage = Stage::Making;
                Pressed::Make(Prepared { recipient: who, text: snapshot.text(), about: self.case.machine.clone() })
            }
            Check::Changed(_) | Check::Gone(_) => Pressed::Stay,
        }
    }

    /// The Thread was made: the sheet is done and takes no more presses.
    pub fn made(&mut self) {
        self.stage = Stage::Done;
    }

    /// The Thread could not be made as the private one that was shown: nothing was made, the sheet says why and offers the steps alone.
    pub fn not_made(&mut self, why: Unavailable) {
        self.stage = Stage::Open;
        self.notice = Some(Notice::NotMade(why));
        if let Some(offer) = &mut self.offer {
            offer.help = Help::Local(Why::NotPrivate(why));
        }
        self.snapshot = None;
        self.retake();
    }

    /// A description for a scripted run to read: the title, the trouble, each step, what is asked of whom, each field with whether it is in, and any notice. Each line ends with its
    /// newline, as the lines of the other dumps do, which is how the words check knows that no person reads them.
    pub fn describe(&self) -> String {
        let mut out = String::from("connection help\n");
        match self.decision {
            Decision::Trouble(trouble) => out.push_str(&format!("  trouble: {}\n", trouble.name())),
            Decision::StillWorking { waited, stalls_at } => {
                out.push_str(&format!("  still working: waited {}s, stalled from {}s\n", waited.as_secs(), stalls_at.as_secs()))
            }
            Decision::NotThis => out.push_str("  not a connection failure\n"),
            Decision::Fine => out.push_str("  nothing wrong\n"),
        }
        out.push_str(&format!("  agent: {}\n", self.case.agent.name));
        out.push_str(&format!("  computer: {}\n", self.case.machine.words()));
        if let Some(offer) = &self.offer {
            for step in &offer.steps {
                out.push_str(&format!("  step: {}\n", step.words()));
            }
            match &offer.help {
                Help::Ask(who) => {
                    out.push_str(&format!("  ask: {}\n", who.name));
                    out.push_str(&format!("  account: {}\n", who.account.words()));
                    out.push_str("  opens on: this computer\n");
                }
                Help::Local(why) => out.push_str(&format!("  local only: {}\n", why.words())),
            }
        }
        if let Some(snapshot) = &self.snapshot {
            for item in snapshot.items() {
                out.push_str(&format!("  field {}: {} [{}]\n", item.field.label(), item.value, if item.included { "in" } else { "out" }));
            }
        }
        if let Some(outcome) = self.outcome {
            out.push_str(&format!("  look: {outcome:?}\n"));
        }
        if let Some(notice) = self.notice {
            out.push_str(&format!("  notice: {}\n", notice.words()));
        }
        out
    }
}

#[cfg(test)]
mod tests;
