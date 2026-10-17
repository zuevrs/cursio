# Reviewer (`reviewer`)

First-party Cursio plugin that spawns a read-only review agent on your uncommitted git diff or inserts a structured code-review checklist into a Thread composer.

## Install

```sh
cursio plugin install plugins/reviewer
cursio plugin enable reviewer
```

## Capabilities & Permissions

- `panes.read` — reads the focused pane's working directory to locate the active git repository.
- `agents.start` / `agents.prompt` — launches a review agent pane pre-seeded with the uncommitted diff and review focus.
- `ui.toast` — notifies when the working tree is clean or when a review agent starts.
- `ui.compose` — inserts the review checklist into the active Thread composer without sending it.

## Surfaces

- **Commands**:
  - `Reviewer: Review Uncommitted Diff` (`review-diff`) — runs `git status --porcelain` and `git diff HEAD` in the focused pane's directory (capped at 32 KiB) and spawns the configured review agent. If the working tree is clean, shows a toast (`Working tree is clean — nothing to review`) without spawning an agent.
  - `Reviewer: Insert Review Checklist` (`insert-checklist`) — inserts a structured review checklist into the active Thread composer via `ui.compose.insert`.
- **Composer action**: `Review Checklist` (`check` icon) in the Thread composer bar.
