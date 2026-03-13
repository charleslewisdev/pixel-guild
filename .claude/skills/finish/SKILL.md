---
name: finish
description: Use when implementation is complete, all tests pass, and self-review is done. Presents options for integrating work — merge, PR, keep branch, or discard.
---

# Finish: Integrate Completed Work

## Prerequisites Check

Before presenting options, do a quick sanity check (do NOT re-run the full suite):

1. Confirm current branch is not `main`/`master` (abort if it is — nothing to integrate)
2. Run `git status` to check for uncommitted changes — warn if any exist
3. Ask: "Tests passing and self-review done?" — trust the human's answer, don't re-run tests
4. Run `git log main..HEAD --oneline` to summarize what's being integrated

## Present Integration Options

Ask the human which option they want. **Never auto-decide.**

> How would you like to integrate this work?
>
> 1. **Merge to main** — squash-merge into main (solo projects, small reviewed changes)
> 2. **Create PR** — open a pull request for team review
> 3. **Keep branch** — leave as-is for future sessions
> 4. **Discard** — delete branch and abandon changes

---

## Option 1: Merge to Main

1. Run `git diff main..HEAD --stat` to show scope of changes
2. Warn if there are more than 10 files changed — confirm the human is sure
3. Check if CI is configured (look for `.github/workflows/`, `.gitlab-ci.yml`, etc.)
   - If CI exists, warn: "CI is configured — merging directly skips pipeline checks. Proceed?"
4. Merge using:
   ```
   git checkout main
   git merge --squash <branch>
   git commit
   ```
5. **Never force-push to main.** If the merge fails, report the conflict and suggest creating a PR instead.
6. After merge, ask if the human wants to delete the feature branch.

## Option 2: Create PR

1. Push the branch to remote:
   ```
   git push -u origin <branch>
   ```
2. Generate a PR title from the branch name and commit history (keep under 70 chars).
3. Generate the PR body with this structure:
   ```
   ## Summary
   <2-4 bullet points describing what changed and why>

   ## Test plan
   - [ ] <specific verification steps>
   - [ ] <edge cases to check>
   ```
4. **Vibe check (if applicable):** If `.claude/vibe.md` exists, invoke `vibe-assistant` to apply the project's voice to the PR title and body. The PR should be informative AND sound like the project — not generic boilerplate.
5. Create the PR:
   ```
   gh pr create --title "<title>" --body "<body>"
   ```
6. Return the PR URL to the human.

## Option 3: Keep Branch

1. Ensure all changes are committed. If uncommitted changes exist, offer to commit them.
2. Push the branch to remote so it's backed up:
   ```
   git push -u origin <branch>
   ```
3. Summarize the branch state: number of commits ahead of main, files changed.
4. Suggest the human note any context they'll need when resuming.

## Option 4: Discard

1. Show `git log main..HEAD --oneline` and `git diff main --stat` so the human sees exactly what will be lost.
2. **Require explicit confirmation** — say: "This will permanently delete all work on this branch. Type 'yes' to confirm."
3. Only after confirmation:
   ```
   git checkout main
   git branch -D <branch>
   ```
4. If the branch was pushed to remote, ask if they also want to delete the remote branch.

---

## Before Closing

After completing any option, store key decisions and gotchas to memory using `memory_store`:

- What was built and why
- Any non-obvious decisions or tradeoffs made during implementation
- Known limitations or follow-up work
- Gotchas future sessions should know about

Keep the memory entry concise — focus on what would save time if revisiting this area later.
