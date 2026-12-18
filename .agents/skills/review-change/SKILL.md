---
name: review-change
description: Review an intake task or pull request without edits. Check its diff and test evidence against TASKS.md, especially persistence, recovery, privacy and regressions.
---

# Review one change

1. Read AGENTS.md, the requested task and the relevant decision. Identify the comparison base from the PR or local branch information. Use the fork’s default branch when available. State any uncertainty about the base. Avoid fetching or changing anything.
2. Run `git status --short --untracked-files=all` and inspect new files as well as the branch, staged and unstaged diffs. Include tests. Do not rely on an implementation summary. Separate pre-existing issues from changes introduced here.
3. Prioritize behavior that can lose progress or expose answers. Trace the destination step, clearing values, failures and retries, completion protection, bound SQL parameters and handling of private URLs. For setup changes check lockfiles, startup on an empty database and agreement between README, Makefile and CI.
4. Report concrete findings in severity order with file locations, user impact and reproduction steps or a test. If there are no actionable findings, say so. List unverified cases and distinguish local evidence from results on the current PR revision.
5. Stay read-only. Never change files, task status, branches or PRs. Recommend focused follow-up checks instead of running installs, builds or fixes in review mode.
