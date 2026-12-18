# Plan: optional AI assistant

Branch: `feature/ai-assistant` (from `testing`). Do not push or open a pull request unless told to.

These files are the durable state of this work. After an interruption, read this file, `DESIGN.md`, the active
ticket and `git log`.

## Documents

* [`DESIGN.md`](DESIGN.md): requirements, decisions and architecture.
* `tickets/`: one file for each ticket, worked in the order below.

## Rules

* One ticket at a time, in order. Commit each finished ticket (or finished part of one) with passing tests.
* No attribution lines in commit messages.
* Run `cargo test` and the app only on a private Xvfb display, never on the user's display.
* No test may call a real AI service or spend tokens.

## Tickets

| # | Ticket | Status |
|---|--------|--------|
| 01 | [Core crate: types, provider interface, scripted provider](tickets/01-core-crate.md) | done |
| 02 | [Tools, policy gate, limits and the turn loop](tickets/02-turn-loop.md) | done |
| 03 | [Provider adapters: Ollama, Claude, OpenAI](tickets/03-adapters.md) | done |
| 04 | [Storage: connections, usage, audit log, changes](tickets/04-storage.md) | done |
| 05 | [Settings: AI Assistant section and connection windows](tickets/05-settings.md) | done |
| 06 | [Chat sidebar](tickets/06-sidebar.md) | done |
| 07 | [Audit log viewer, token limits and usage charts](tickets/07-audit-usage.md) | done |
| 08 | [App context, read-only tools and navigation links](tickets/08-read-tools.md) | done |
| 09 | [Approval cards, change records and revert](tickets/09-approvals.md) | done |
| 10 | [Editing tools: reports, queries, prompts, page sets](tickets/10-edit-tools.md) | done |
| 11 | [Run, export and data tools](tickets/11-run-data-tools.md) | done |
| 12 | [Connection, template, scheduler and settings tools](tickets/12-other-tools.md) | done |
| 13 | [Sign in with ChatGPT](tickets/13-chatgpt-signin.md) | done |
| 14 | [Privacy, compaction, documentation and UAT](tickets/14-finish.md) | done |
| 15 | [Remembered approvals](tickets/15-remembered-approvals.md) | done |
| 16 | [Writing during a turn](tickets/16-writing-during-a-turn.md) | done |

## Later branches (not part of this plan)

* Move every secret (connection passwords in `preferences.json`, AI keys and tokens in the database) to the system
  keyring, with a migration that removes the plain-text columns.
* Encrypt existing audit log data.
* Attaching files to the chat, user-defined instructions, keyboard shortcuts.
