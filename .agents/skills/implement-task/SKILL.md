---
name: implement-task
description: Implement one requested Meela intake checklist item, add focused tests, and report evidence for review. Use with an ID such as T02.
---

# Implement one task

1. Read AGENTS.md, the named item in TASKS.md and the relevant code. Inspect the current branch, status and diff. If the ID is absent or ambiguous, clarify it before editing.
2. Summarize the behavior and test that would demonstrate it. Implement only the requested scope. Keep related tests and any changed setup or user instructions in the same change. If the developer requests one part of a task, stop at that boundary.
3. Exercise the task’s acceptance criteria. Use a temporary SQLite database for integration tests. For resume work, check the exact step, cleared text, failed writes and the previous answers. Test in a fresh browser context when available.
4. Run focused tests. For a full task or the final part, run `make setup` and `make check`. For a partial task, identify pending checks. Inspect any failure, correct the cause and rerun. Never weaken coverage or ignore checks to claim success.
5. Review the actual diff. Report the ID, changed behavior, exact checks with outcomes, anything unverified and any remaining risks. Separate local results from remote CI. Leave the checkbox for human acceptance.
