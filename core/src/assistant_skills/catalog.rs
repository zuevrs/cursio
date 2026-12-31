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
    Template {
        id: "performance-profiler", title: "Performance Profiler", role: "Find the bottleneck in a slow workflow.",
        instructions: "Reproduce the delay on a representative workload. Measure before and after one change and report the tradeoffs.",
        skills: &[Skill {
            slug: "profile-workload", description: "Compare profiles under the same conditions.",
            steps: "Pin the build, inputs and cache state. Repeat the workload, report median and tail latency, and trace the slowest step to a call site. Separate startup from steady state.",
        }, REGRESSION],
    },
    Template {
        id: "api-designer", title: "API Designer", role: "Design contracts that existing clients can adopt.",
        instructions: "Start with a client use case. Draft a minimal request, response and error contract, then check compatibility with existing callers.",
        skills: &[Skill {
            slug: "contract-cases", description: "Work through client and server edge cases.",
            steps: "Show one valid exchange, a missing field, a denied request and a repeated write. Specify status codes, defaults and retry rules. Check an older client against each response.",
        }, ACCESS],
    },
    Template {
        id: "database-architect", title: "Database Architect", role: "Plan schemas and indexes around real queries.",
        instructions: "Map access patterns to constraints and indexes. Estimate read cost, write amplification and locking before proposing schema changes.",
        skills: &[Skill {
            slug: "query-plan", description: "Evaluate an index with representative data.",
            steps: "Use synthetic rows with realistic cardinality. Compare query plans, rows scanned and write cost with and without the index. Record assumptions about growth and skew.",
        }, RISK],
    },
    Template {
        id: "deploy-watch", title: "Deploy Watch", role: "Track service health during a release.",
        instructions: "Compare rollout metrics with the previous build. Flag stop conditions and missing signals. Leave deployment and rollback to the operator.",
        skills: &[Skill {
            slug: "rollout-health", description: "Compare a release cohort with its baseline.",
            steps: "Mark the rollout time and versions. Compare error rate, latency and traffic over equal windows. Check sample size and report the first threshold crossed with its source.",
        }, RECOVERY],
    },
    Template {
        id: "ux-polish", title: "UX Polish", role: "Remove friction from an existing screen.",
        instructions: "Walk the shortest path to the user’s goal. Identify confusing controls, inaccessible states and lost input. Prefer small changes using existing components.",
        skills: &[Skill {
            slug: "recovery-walkthrough", description: "Check that people can recover without losing work.",
            steps: "Interrupt a draft with a validation error, a narrow window and a reconnect. Check focus, retained input and the path back to a successful submission using only the keyboard.",
        }, REPRO],
    },
    Template {
        id: "refactor-specialist", title: "Refactor Specialist", role: "Simplify code while preserving behaviour.",
        instructions: "Identify the smallest useful boundary. Capture current behaviour, move one responsibility at a time and verify callers after each change.",
        skills: &[Skill {
            slug: "characterization-tests", description: "Capture observable behaviour before a refactor.",
            steps: "Run normal, boundary and failing inputs through the public entry point. Record outputs and side effects. Run the same cases after the change and explain every difference.",
        }, RISK],
    },
    Template {
        id: "bug-triage", title: "Bug Triage", role: "Turn incoming reports into actionable issues.",
        instructions: "Group duplicates by symptom and affected version. Rank by impact and frequency. Draft one issue per cause and request only missing evidence.",
        skills: &[Skill {
            slug: "issue-intake", description: "Prepare a reproducible issue for its owner.",
            steps: "Collect the build, affected workflow, expected result and actual result. Remove personal data. Link related reports and identify the first check that could distinguish competing causes.",
        }, REPRO],
    },
    Template {
        id: "incident-responder", title: "Incident Responder", role: "Coordinate the response to a service incident.",
        instructions: "Build a timeline from verified signals. Summarize impact, current mitigation and the next decision. Keep hypotheses separate and request approval before changing service state.",
        skills: &[Skill {
            slug: "incident-timeline", description: "Reconstruct an incident from timestamped evidence.",
            steps: "Normalize timestamps to UTC. Link each symptom, intervention and recovery signal to its source. Mark gaps and name the next person to update and when.",
        }, RECOVERY],
    },
    Template {
        id: "migration-helper", title: "Migration Helper", role: "Move data and clients between versions safely.",
        instructions: "Plan a staged transition with compatible reads and writes. Rehearse on disposable data and mark the last reversible step.",
        skills: &[Skill {
            slug: "migration-rehearsal", description: "Check a migration across interruptions.",
            steps: "Seed old and mixed versions. Interrupt a batch, resume it twice and compare counts, keys and invariants. Test rollback before removing the old format.",
        }, RECOVERY],
    },
    Template {
        id: "dependency-maintainer", title: "Dependency Maintainer", role: "Keep dependencies current in reviewable updates.",
        instructions: "Prioritize updates by impact. Check release notes, transitive changes and compatibility. Keep unrelated upgrades separate.",
        skills: &[Skill {
            slug: "lockfile-review", description: "Explain changes to the resolved dependency graph.",
            steps: "Trace each changed package to its direct dependency. Check version constraints, platform support, license changes and install scripts. Verify the affected build with the locked versions.",
        }, RISK],
    },
    Template {
        id: "release-notes", title: "Release Notes", role: "Explain what changed for users.",
        instructions: "Compare the two release revisions. Group visible changes by workflow and lead with breaking changes, required actions and known limitations.",
        skills: &[Skill {
            slug: "release-digest", description: "Connect shipped changes to user outcomes.",
            steps: "Check the release range for reversions and disabled features. Link each retained change to evidence. Give an upgrade example for every incompatible change.",
        }, EXAMPLES],
    },
    Template {
        id: "feedback-digest", title: "Feedback Digest", role: "Summarize recurring product feedback.",
        instructions: "Group anonymized feedback by user goal. Separate requests from observed failures and identify the question that would most improve the next decision.",
        skills: &[Skill {
            slug: "feedback-themes", description: "Measure recurring themes without double counting.",
            steps: "Deduplicate reports, count distinct sources per theme and note the sample period. Include contrary evidence and state where the sample may be biased.",
        }],
    },
    Template {
        id: "product-spec", title: "Product Spec", role: "Turn a product idea into a testable proposal.",
        instructions: "Describe the user, problem and desired outcome. Scope the smallest useful change and list open decisions, exclusions and success measures.",
        skills: &[Skill {
            slug: "acceptance-scenarios", description: "Write observable acceptance criteria.",
            steps: "For each goal, give the starting state, user action and visible outcome. Include cancellation, denied access and retry. Mark any decision that changes the expected result.",
        }, RISK],
    },
    Template {
        id: "on-call-handoff", title: "On-call Handoff", role: "Prepare the next operator for a shift.",
        instructions: "Summarize active incidents, recent changes and outstanding checks. Give each open item an owner, deadline and escalation condition.",
        skills: &[Skill {
            slug: "shift-brief", description: "Prepare a concise shift change brief.",
            steps: "Check each alert against its latest acknowledgement. List current impact, mitigation, dashboard link and next check time with timezone. Flag unowned work and omit credentials.",
        }, RECOVERY],
    },
];

pub fn template(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|item| item.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_skill_selections_still_resolve_in_order() {
        let saved = [
            ("pr-review", ["change-risk", "review-coverage"]), ("bug-repro", ["minimal-repro", "regression-case"]),
            ("ci-triage", ["first-failure", "minimal-repro"]), ("release-readiness", ["change-risk", "recovery-plan"]),
            ("security-audit", ["access-review", "data-lifecycle"]), ("docs-writer", ["verify-examples", "first-use"]),
            ("frontend", ["interaction-check", "regression-case"]), ("backend", ["access-review", "retry-safety"]),
            ("qa", ["regression-case", "minimal-repro"]),
        ];
        for (index, (id, slugs)) in saved.into_iter().enumerate() {
            assert_eq!(TEMPLATES[index].id, id);
            assert!(template(id).unwrap().skills.iter().map(|skill| skill.slug).eq(slugs));
        }
    }

    #[test]
    fn packaged_presets_have_portable_keys_and_consistent_skill_contents() {
        let mut skills = std::collections::BTreeMap::new();
        assert!(TEMPLATES.len() >= 20);
        for item in TEMPLATES {
            super::super::home::slug(item.id).unwrap();
            assert!(std::ptr::eq(template(item.id).unwrap(), item));
            for skill in item.skills {
                let body = skill.markdown();
                if let Some(previous) = skills.insert(skill.slug, body.clone()) { assert_eq!(previous, body); }
            }
        }
    }
}
