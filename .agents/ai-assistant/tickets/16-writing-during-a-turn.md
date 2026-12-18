# 16 Writing during a turn

Status: done, awaiting the user's testing.

## Asked for

* As in other assistants: a message typed while it works is pinned at the bottom of the chat, clearly not sent yet,
  goes at the next opportunity, and then shows like any other of the user's messages. Several are joined.
* Pending requests for approval are cancelled.
* The model must be told clearly that cancelled calls may be submitted again, and not take them for its own errors.
* A paper airplane icon on Send. GTK's own theme has none, so `send` from Tabler Icons is bundled, recorded under
  `resources/icons/third-party`.
* Esc in the message box stops the turn.
* While the box has focus during a turn, a line below says "Esc to cancel", or "Esc to send queued messages now"; the
  latter interrupts and sends, and a second Esc cancels.
* Closing the sidebar revokes all permissions, cancels the turn and its pending prompts, and no tool is called while it
  is closed.
* Stop replaces Send while the agent works; Send appears below it, with a short animation, when something is written.

## Not verified

* The running app with a real provider.
