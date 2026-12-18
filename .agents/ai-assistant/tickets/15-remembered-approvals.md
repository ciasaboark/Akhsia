# 15 Remembered approvals

Status: done, awaiting the user's testing.

An optional way to let calls of one kind through for a few minutes. The user stressed that it needs to be well tested:
a failure could leave a gate open, or let the assistant do what was never approved.

## Behavior asked for

* A setting, off by default. Switching it off removes every gate at once.
* With it on, a request that could use a gate has a box "Allow for the next <n> minutes" above Deny and Allow, also in
  the full view. A change to the report says "Allow editing this report for the next <n> minutes" wherever it is asked. It is ticked at startup; the next such request starts as the user last left it.
* Requests that are always asked never have the box.
* Gates show as tags at the top of the chat with the time left, a draining background and a close button.
* Gates, tools and times: see `docs/ai-assistant.md`, agreed with the user.

## Asked for later

* The tags in a block of their own below the header, headed "Permissions", with **Revoke All**.
* One per row at the opening width; several in a wider sidebar only where each shows all its text.
* A stable layout, and a block that never scrolls or is condensed.

## Where it is

* `src/assistant/gates.rs`: the gates themselves, with the time passed in.
* `src/assistant/tools/permissions.rs`: which tool may use which gate, what it is about, and the exceptions.
* `src/assistant/session.rs`: opening, using and closing. Tests in `session/gate_tests.rs`.
* `src/ui/assistant/`: `approval_card.rs`, `gate_strip.rs`, `tag_flow.rs`, `panel.rs`, `settings_page.rs`.

## Choices made while building

* Creating a report is always asked, so it has no box; it has a third button, "Create and Allow Edits".
* A gate opens with the answer and is closed again if the approved call does not work.
* A query edit uses a gate only when the query ends up on the report's current connection.

## Not verified

* The running app with a real provider.
