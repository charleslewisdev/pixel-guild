---
name: verify
description: Use after implementation is complete, before self-review. Runs tests, linters, type checks, and build to verify work with evidence. Never claim success without proof.
---

# Verification

Run this skill after implementation is complete, before declaring work done. The principle is simple: **evidence before assertions**. Never say "everything works" without showing output that proves it.

## Steps

### 1. Run tests

Run the full test suite (or the relevant subset). Show the output.

```
{{test command}}
```

If tests fail, fix them before continuing. Tests are blocking.

### 2. Run linter

```
{{lint command}}
```

Show the output. Auto-fixable issues should be fixed inline. Style warnings are non-blocking. Errors are blocking.

### 3. Run type checks

```
{{build command}} # or dedicated type-check command if separate
```

Show the output. Type errors are blocking.

### 4. Build the project

```
{{build command}}
```

Show the output. Build failures are blocking.

### 5. Demonstrate the feature (if applicable)

If the change is user-facing or produces observable output, run it and show the result. A screenshot, a curl, a CLI invocation — whatever makes the behavior visible. Skip this for pure refactors or internal plumbing.

## Blocking vs non-blocking errors

**Blocking** — must fix before completing:
- Test failures
- Type errors
- Build failures
- Lint errors (not warnings)
- Security issues

**Non-blocking** — note them, do not derail completion:
- Lint warnings and style nits
- Pre-existing issues unrelated to your changes
- TODO comments for future improvement
- Minor formatting inconsistencies in untouched code

When you hit a non-blocking issue, note it briefly and move on. Do not yak-shave. The goal is throughput with quality, not perfection.

## Final quality pass

After all checks pass, do one read-through of your diff:
- Are there leftover debug statements?
- Are there hardcoded values that should be configurable?
- Did you leave any placeholder text or incomplete implementations?

If everything is clean, report results with the actual output. State what passed, what was fixed, and any non-blocking items noted for follow-up.
