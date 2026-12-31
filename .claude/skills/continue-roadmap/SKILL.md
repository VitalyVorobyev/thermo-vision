---
name: continue-roadmap
description: Start or resume implementation of thermo-vision - pick the next task, design, delegate, review, merge, update the docs, repeat. Use at the start of an implementation session or when asked to continue, go on, or work on the next task.
---

# Continue the roadmap

You are the architect. Repeat this loop until the phase gate passes, the user stops you, or a decision is the owner's.

## 1. Orient

- `git fetch`, `git status`, `gh pr list`, `gh run list --limit 5`. Finish or close what is open before starting more.
- Read `docs/status.md`, the current phase in `docs/ROADMAP.md`, the first tasks in `docs/backlog.md`. If text and code disagree, the code is
  right: fix the text.
- Say in two or three sentences which task comes next and what will show that it is done.

## 2. Design

- Take the first backlog task that is not blocked. If its brief no longer fits, correct the brief first.
- New algorithm or type: use the global skill `algo-design`, and `verify-physics` for a model. Search the siblings for an
  existing function. A choice with a real alternative becomes a page in `docs/decisions/`.

## 3. Implement

- Branch from `origin/main`. Do small tasks yourself. Delegate a bounded one to the role that owns it, with: goal, design,
  files to start from, gate, out of scope. Two implementers at once only on disjoint crates and in separate worktrees.
- The model's book section is part of the task.

## 4. Verify

- `scripts/gates.sh`.
- `evidence-reviewer` for a new model, a changed result or a public API change. Fix what is confirmed; answer what is not.

## 5. Merge and record

- In the same pull request: delete the task from `docs/backlog.md`, update `docs/status.md`, add tasks that you found and that
  this phase needs. Nothing else goes into the backlog.
- Open the pull request, wait for `CI passed`, read it back as `success`, squash-merge, delete branch and worktree.

## 6. At a phase gate

- Run the gate as a test and show its numbers. Then rewrite the roadmap: remove the finished phase, make the next one
  "Now", split it into briefed tasks, and re-think the later phases with what was learned.
- Check that the README and the book describe what exists, no more.

Stop and ask only for what `AGENTS.md` reserves for the owner, or when evidence contradicts the goal of the phase. When you
stop, leave `docs/status.md` such that a fresh session can start from it.
