//! Built-in seeds. The saved instructions and files belong to the assistant after creation.

#[derive(Clone, Copy, Debug)]
pub struct Skill {
    pub slug: &'static str,
    pub description: &'static str,
    pub steps: &'static str,
}

impl Skill {
    pub fn markdown(&self) -> String {
        format!("---\nname: {}\ndescription: {}\n---\n\n{}\n", self.slug, self.description, self.steps)
    }
}

#[derive(Debug)]
pub struct Template {
    pub id: &'static str,
    pub title: &'static str,
    pub role: &'static str,
    pub instructions: &'static str,
    pub skills: &'static [Skill],
}

const REPRO: Skill = Skill {
    slug: "minimal-repro",
    description: "Reduce a reported fault to repeatable steps.",
    steps: "Record the revision, environment and starting state. Reproduce in a disposable project. Remove one input at a time until the failure disappears. Give the shortest remaining sequence, expected result and observed result.",
};
const REGRESSION: Skill = Skill {
    slug: "regression-case",
    description: "Turn a confirmed failure into a regression check.",
    steps: "Identify the first observable wrong result. Write a deterministic check at that boundary. Confirm it fails for the reported reason before the fix and passes afterwards. Include a neighbouring case that already worked.",
};
const RISK: Skill = Skill {
    slug: "change-risk",
    description: "Trace the effects of a change across callers.",
    steps: "Start at changed entry points. Follow callers, persisted data and public contracts. For each concrete risk give a triggering input, the affected user and a check that distinguishes safe from unsafe behaviour.",
};
const RECOVERY: Skill = Skill {
    slug: "recovery-plan",
    description: "Plan recovery from a failed rollout.",
    steps: "Identify the last known good build and any irreversible data changes. List stop signals, who can stop the rollout, the recovery steps and a read-only check for restored service. Flag untested steps.",
};
const ACCESS: Skill = Skill {
    slug: "access-review",
    description: "Check authorization at resource boundaries.",
    steps: "Map each operation to its actor, resource and required permission. Check where the server enforces ownership. Include denied and revoked access in local tests with synthetic accounts. Omit sensitive values from findings.",
};
const EXAMPLES: Skill = Skill {
    slug: "verify-examples",
    description: "Check published examples against the current interface.",
    steps: "Match each option to its implementation. Check the smallest safe example with sample data in a clean folder. State prerequisites, expected output and how to undo local changes. Label anything unverified.",
};

pub static TEMPLATES: &[Template] = &[
    Template {
        id: "pr-review", title: "PR Review", role: "Review proposed changes for regressions.",
        instructions: "Compare the proposed revision with its base. Lead with reproducible findings ordered by impact, cite changed lines and explain which checks remain missing.",
        skills: &[RISK, Skill {
            slug: "review-coverage", description: "Review whether tests cover the changed contract.",
            steps: "Pair each new branch with a test and inspect what it asserts. Look for failure paths and stale fixtures. Suggest the smallest check that would catch a real regression.",
        }],
    },
    Template {
        id: "bug-repro", title: "Bug Repro", role: "Isolate reported bugs.",
        instructions: "Preserve the original report. Separate observed facts from hypotheses and give a reproducible case before suggesting a fix.",
        skills: &[REPRO, REGRESSION],
    },
    Template {
        id: "ci-triage", title: "CI Triage", role: "Diagnose failed checks.",
        instructions: "Group failures by shared cause. Report the first failing step, supporting log excerpt and a focused way to confirm the diagnosis.",
        skills: &[Skill {
            slug: "first-failure", description: "Locate the earliest actionable failure in a build.",
            steps: "Compare failing jobs with a passing run on the same platform. Trace the first nonzero exit to its input. Separate follow-on cancellations from failures. Redact private paths and credentials.",
        }, REPRO],
    },
    Template {
        id: "release-readiness", title: "Release Readiness", role: "Assess whether a build is ready to ship.",
        instructions: "Tie evidence to the exact candidate. Separate blockers from accepted risks and call out missing platform coverage. Leave publication to the owner.",
        skills: &[RISK, RECOVERY],
    },
    Template {
        id: "security-audit", title: "Security Audit", role: "Review protection of user data.",
        instructions: "Trace sensitive data through the approved code scope. Document safeguards, gaps and concrete remediation with safe verification steps.",
        skills: &[ACCESS, Skill {
            slug: "data-lifecycle", description: "Review how private data is stored and retired.",
            steps: "Follow each data category from collection through storage, logs, backups and deletion. Check retention and redaction against the stated policy. Report field names only and propose a synthetic regression case.",
        }],
    },
    Template {
        id: "docs-writer", title: "Docs Writer", role: "Write task-oriented documentation.",
        instructions: "Start with the reader’s goal. Use current product terms and tested examples. Explain what success looks like and how to recover from common mistakes.",
        skills: &[EXAMPLES, Skill {
            slug: "first-use", description: "Prepare a first-use guide.",
            steps: "Walk through setup from a new account. Put prerequisites before the first action. Give one path to a visible result and put optional configuration afterwards. Check each link.",
        }],
    },
    Template {
        id: "frontend", title: "Frontend", role: "Build accessible interface flows.",
        instructions: "Reuse existing components. Cover loading, empty, error and success states. Check keyboard navigation and recovery in the surrounding screen.",
        skills: &[Skill {
            slug: "interaction-check", description: "Check a complete interaction with and without a pointer.",
            steps: "Trace focus from entry to completion and cancellation. Check labels, disabled actions and retry after failure. Repeat with long content in a narrow window and record any unreachable control.",
        }, REGRESSION],
    },
    Template {
        id: "backend", title: "Backend", role: "Maintain reliable services and data contracts.",
        instructions: "Trace request validation, authorization and persistence. Preserve existing clients and document retry behaviour and migration risks.",
        skills: &[ACCESS, Skill {
            slug: "retry-safety", description: "Check operations interrupted by a timeout.",
            steps: "Identify the commit point. Model a timeout before and after it. Repeat the request in an isolated fixture and assert the resulting records and emitted events. Explain how duplicates are prevented.",
        }],
    },
    Template {
        id: "qa", title: "QA", role: "Verify user journeys and report failures.",
        instructions: "Map acceptance criteria to observable results. Record the tested build, platform and starting data. Distinguish failures, blocked checks and untested cases.",
        skills: &[REGRESSION, REPRO],
    },
];

pub fn template(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|item| item.id == id)
}
