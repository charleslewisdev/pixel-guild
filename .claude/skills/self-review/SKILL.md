---
name: self-review
description: Perform a code quality review before creating a PR. Invoked as part of the work-ticket lifecycle after verify and before finish.
---

# Code Review Quality Check

Perform a code review for the current branch. Ensure code quality, identify potential bugs or improvements, and find gaps in test coverage.

## Step 1: Understand What Changed

```bash
git diff main...HEAD --stat
git diff main...HEAD
```

Review the diff to understand the scope and intent of the changes before running automated checks.

## Step 2: Invoke Relevant Best-Practice Skills

Based on which files changed, invoke the corresponding skills to have their guidelines in context during review. Check the diff stat and invoke all that apply:

**Customize this table for your project:**

| Files changed | Skill to invoke |
|---|---|
| {{file pattern}} | `{{skill-name}}` |

Invoke these skills using the Skill tool before proceeding to the code quality review. Only invoke skills relevant to the diff.

## Step 3: Code Quality Review

Review the diff against these guidelines (supplemented by the skills invoked above):

### General Principles

- **DRY** — Don't repeat yourself; extract shared logic
- **YAGNI** — Don't build features that aren't needed yet
- **Single Responsibility** — Functions and components do one thing well
- **Readable code over comments** — Code should be self-documenting through clear naming. Comments only for:
  - Explaining _why_ something unusual is done (not _what_)
  - Highlighting important gotchas or edge cases

### Code Hygiene

- No unused imports or variables
- No leftover console.log / print statements (unless intentional logging)
- No hardcoded values that should be constants or config
- No commented-out code blocks
- No security issues (XSS, injection, exposed secrets)

## Step 4: Automated Testing Checklist

Run each check and fix any failures before proceeding.

**Customize these commands for your project:**

```bash
# Tests
{{test command}}
```

Expected: All tests pass

```bash
# Lint
{{lint command}}
```

Expected: No errors

```bash
# Build
{{build command}}
```

Expected: Build succeeds

## Step 5: Issue Severity Guide

**Blocking (must fix before PR):**

- Test failures
- Build/lint errors
- Security issues (XSS, injection, exposed secrets)
- Broken functionality
- Missing error handling that could crash the app

**Should fix (fix now or create follow-up issue):**

- Missing test coverage for new logic
- Performance issues (unnecessary re-renders, N+1 queries)
- Accessibility problems
- Inconsistent patterns

**Note for later (document but don't block):**

- Minor refactoring opportunities
- Nice-to-have improvements
- Tech debt observations

## Step 6: Vibe Check (if applicable)

If `.claude/vibe.md` exists in the project root, invoke the `vibe-assistant` skill to review user-facing content in the diff. This checks docs, UI strings, error messages, and any other human-readable text for voice consistency.

Vibe issues are **"should fix" severity** — never blocking. Note them alongside the code review results.

If no `.claude/vibe.md` exists, skip this step.

## Step 7: Hand Off

After all blocking issues are fixed, report the review results (including any vibe notes) and hand off to the `finish` skill for PR creation or merge. Do NOT create a PR in this skill — that's handled by `finish`.
