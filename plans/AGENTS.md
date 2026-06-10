# Plan implementation agent instructions

These instructions apply when implementing a plan under `plans/`.

A plan is a directory such as:

```text
plans/<plan-name>/
```

Each plan should contain a `README.md` file and one or more ticket files referenced by that README.

The agent must treat the plan files as durable state. If the session is compacted, interrupted, or resumed later, the agent must use the plan README, ticket files, and git state to reconstruct progress.

---

## Core rules

* Work on one active plan at a time.
* Work on one ticket at a time.
* Follow the ticket order listed in the active plan’s `README.md`.
* Do not inspect, summarize, or begin future tickets until the current ticket is complete.
* Do not implement plan work directly on `main` or `master`.
* Do not start implementation if the worktree has uncommitted changes.
* Do not stash, discard, reset, clean, rebase, force-push, delete branches, or overwrite user changes unless explicitly instructed.
* Do not push the feature branch unless explicitly instructed.
* Do not merge into `main` or `master` unless explicitly instructed.

---

## Active plan detection

When the user asks to implement, continue, resume, or update a plan, identify the active plan directory.

Examples:

```text
plans/auth-session-refresh/
plans/1234-auth-session-refresh/
plans/my_plan/
```

The active plan name is the directory name under `plans/`.

For example:

```text
plans/1234-auth-session-refresh/
```

has plan name:

```text
1234-auth-session-refresh
```

The feature branch name should be:

```text
feature/1234-auth-session-refresh
```

unless the user explicitly requests a different branch name.

---

## One-time startup procedure

The startup procedure must be done once when first beginning implementation of a plan.

After the startup procedure succeeds, record that it passed in the active plan’s `README.md` or status section so future resumed sessions do not repeat branch creation unnecessarily.

### 1. Read the active plan README

Before running implementation commands, read:

```bash
cat plans/<plan-name>/README.md
```

The README is the source of truth for:

* ticket order
* plan scope
* acceptance criteria
* branch name, if specified
* any plan-specific implementation constraints

### 2. Check whether the worktree is dirty

Run:

```bash
git status --short
```

If there is any output, stop immediately and report that the worktree has uncommitted changes.

Do not continue. Do not stash automatically.

The agent may say:

```text
Cannot start plan implementation because the working tree has uncommitted changes. Please commit, stash, discard, or tell me how to handle them.
```

Only continue once the user has resolved or explicitly authorized handling those changes.

### 3. Determine the default branch

Determine whether the repo uses `main` or `master`.

Use:

```bash
git symbolic-ref refs/remotes/origin/HEAD
```

Expected examples:

```text
refs/remotes/origin/main
refs/remotes/origin/master
```

If that command does not work, check available remote branches:

```bash
git branch -r
```

Prefer `main` if both `origin/main` and `origin/master` exist, unless the plan README or user says otherwise.

Store the chosen default branch as:

```text
main
```

or:

```text
master
```

### 4. Fetch the remote

Run:

```bash
git fetch origin
```

### 5. Check that the local default branch is up to date

Switch to the local default branch:

```bash
git checkout <default-branch>
```

Update it with fast-forward only:

```bash
git pull --ff-only origin <default-branch>
```

Then verify that local and remote match:

```bash
git rev-parse <default-branch>
git rev-parse origin/<default-branch>
```

The two commit hashes must match.

Alternatively, run:

```bash
git status -sb
```

and confirm the branch is not ahead or behind its upstream.

If the local default branch cannot be fast-forwarded, stop and ask the user how to proceed. Do not merge or rebase unless explicitly instructed.

### 6. Create the feature branch

Create a feature branch from the updated default branch.

Use the active plan directory name as the branch slug:

```bash
git checkout -b feature/<plan-name> <default-branch>
```

Example:

```bash
git checkout -b feature/1234-auth-session-refresh main
```

If the branch already exists locally, switch to it instead:

```bash
git checkout feature/<plan-name>
```

Then verify the active branch:

```bash
git branch --show-current
```

The output should be:

```text
feature/<plan-name>
```

### 7. Record startup completion

After the startup procedure succeeds, update the active plan README with a startup record.

Add or update a section like:

```md
## Implementation state

Startup checks: complete
Default branch: main
Feature branch: feature/<plan-name>
Started from: <commit hash>
```

Get the start commit with:

```bash
git rev-parse HEAD
```

After recording this startup state, commit it if appropriate as part of the first implementation checkpoint. Do not create a separate commit solely for startup metadata unless the user requested that.

---

## Resume procedure

When resuming work on a plan after interruption, compaction, restart, or a new session, do not rerun the full startup procedure if the plan README says startup checks are complete.

Instead:

### 1. Read the plan workflow instructions

Read this file:

```bash
cat plans/AGENTS.md
```

### 2. Read the active plan README

Read:

```bash
cat plans/<plan-name>/README.md
```

Confirm:

* startup checks are marked complete
* the feature branch name
* the default branch
* the ticket order
* which tickets are complete
* which ticket is next

### 3. Switch to the feature branch

Check the current branch:

```bash
git branch --show-current
```

If not already on the plan feature branch, switch to it:

```bash
git checkout feature/<plan-name>
```

Verify:

```bash
git branch --show-current
```

### 4. Check the worktree

Run:

```bash
git status --short
```

If there are uncommitted changes, inspect whether they appear to be part of the active plan work.

* If the changes are expected plan work from a previous interrupted session, continue carefully.
* If the changes are unrelated, ambiguous, or surprising, stop and ask the user how to proceed.
* Do not discard, stash, reset, or overwrite changes unless explicitly instructed.

### 5. Find the next ticket

Use the active plan README to find the first incomplete ticket in the listed order.

Read only that ticket.

Do not read future tickets until the current ticket is complete.

---

## Ticket workflow

For each ticket:

### 1. Open only the current ticket

Read the current ticket file listed in the plan README.

Example:

```bash
cat plans/<plan-name>/tickets/001-example.md
```

Do not read future tickets yet.

### 2. Implement the ticket

Implement only the work required by the current ticket.

Stay within the ticket scope unless:

* the README explicitly allows broader changes
* the user explicitly instructs broader changes
* a small adjacent change is required to complete the ticket safely

If broader work appears necessary, stop and explain why.

### 3. Update checklist items as work is completed

As each checklist item in the current ticket is completed, update that item in the ticket file.

Use markdown checkboxes:

```md
- [ ] Not started
- [x] Completed
```

Do not mark checklist items complete until the corresponding work has actually been done.

### 4. Run required verification

If the ticket lists verification steps, run them before marking the ticket complete.

Examples:

```bash
npm test
npm run typecheck
npm run lint
cargo test
go test ./...
pytest
```

If the repo has standard verification commands documented in `AGENTS.md`, `README.md`, package scripts, or project docs, prefer those commands.

If verification fails:

* do not mark the ticket complete
* record the failing command in the ticket
* summarize the failure briefly
* either fix the issue or ask the user how to proceed if the failure is outside the ticket scope

### 5. Mark the ticket complete in the plan README

Once the ticket is fully implemented and required verification has passed, update the active plan README to mark that ticket complete.

Example:

```md
## Ticket order

- [x] `tickets/001-example.md`
- [ ] `tickets/002-next.md`
- [ ] `tickets/003-final.md`
```

Only mark a ticket complete in the README after:

* all required ticket checklist items are complete
* required verification has passed
* the ticket file itself has been updated

### 6. Commit after each completed ticket

After a ticket is completed, create a coherent commit containing:

* code changes for the ticket
* test changes for the ticket
* updates to the ticket file
* updates to the plan README

Before committing, review:

```bash
git status --short
git diff
```

Then stage and commit:

```bash
git add <files>
git commit -m "<ticket-id>: <short description>"
```

Example:

```bash
git commit -m "001: add session refresh schema"
```

A ticket may have multiple commits if it naturally breaks into coherent checkpoints.

Avoid one giant end-of-plan commit unless the plan is very small.

---

## Completion workflow

After all tickets listed in the active plan README are complete:

1. Run the plan-level verification listed in the README, if any.
2. Run standard project checks if they are known and reasonable.
3. Update the README to mark the plan complete.
4. Commit the final README/status update if needed.
5. Report the final branch name, commits made, tests run, and any remaining caveats.

Do not push the branch unless explicitly instructed.

Do not merge the branch into `main` or `master` unless explicitly instructed.

---

## Safety rules

The agent must *never* run these commands, even when instructed to do so by the user:

```bash
git reset --hard
git clean
git clean -fd
git clean -fdx
git rebase
git push --force
git push -f
git branch -D
git branch --delete --force
git checkout -- .
git restore .
rm -rf
```

The agent must *never* automatically stash changes, even when instructed to do so by the user.

---

## Context loss and compaction recovery

If context is compacted or the agent loses track of progress:

1. Re-read `plans/AGENTS.md`.
2. Re-read `plans/<plan-name>/README.md`.
3. Switch to the recorded feature branch if needed.
4. Run `git status --short`.
5. Identify the first incomplete ticket in the README.
6. Read only that ticket.
7. Continue from the first incomplete checklist item.

Do not rely on conversation history as the source of truth. The plan README, current ticket file, and git state are the source of truth.

