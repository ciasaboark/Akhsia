# AI assistant: requirements, decisions and design

The assistant is optional and **disabled by default**. The user's privacy comes first.

## 1. Connections

| Kind | How many | Row title |
|---|---|---|
| Claude, API key | one | `Claude` |
| OpenAI, API key | one | `OpenAI (API Key)` |
| OpenAI, ChatGPT sign-in | one | `OpenAI (signin)`; may show the plan, e.g. "OpenAI (Pro account login)" |
| Ollama | any number, unique names | `Ollama (<name>)` |
| OpenAI Compatible | any number, unique names | `OpenAI Compatible (<name>)` |

* Ollama and OpenAI Compatible take a server address and an **optional API token**, sent as a bearer token when set.
  The OpenAI Compatible address is the base of an OpenAI chat API, such as `http://10.0.0.5:8000/v1`; it uses the
  chat completions API (`/models`, `/chat/completions`), with tool calls one at a time.
* A saved token is never shown. The edit window says "API token set. Enter a new value to overwrite the saved value."
  Leaving the field blank keeps the token.

* Configured in an **AI Assistant** section of Preferences. A separate window is acceptable for provider management.
  It is a two-tier list: configured providers on top, a divider, then available providers.
* Available provider rows: name, short description, **Set Up Now** (one-instance kinds) or **Add Connection** (Ollama).
* Configured rows: indicator light (grey unknown, green good, red problem, orange warning, such as token use),
  title, user name below when there is one, token usage, status pill ("Checking connection", "Ready",
  "Service Down", "Authentication Failed", ...), gear button.
* Status is checked about every 15 minutes, only while the assistant is enabled, with calls that spend no tokens.
* The gear opens a connection window:
  * configuration (API key, host, ...); ChatGPT shows "Logged in as <user>" + Disconnect, or "Not logged in" +
    Connect;
  * default model, default reasoning level (if the model supports it), default "show thinking";
  * a small "Load models" link that refreshes the model list;
  * a warning under the model when it does not report tool support (a warning only: Ollama's flags are unreliable);
  * daily and monthly token limits; "Token usage <used>/<allowed> today, <used>/<allowed> this month"; a line chart
    over "current month" (default), "current week", "last 3 months", "last 6 months", optionally split by kind of work as stacked areas whose top is the total;
  * a Test Connection button at the bottom;
  * removing the connection.
* Preferences also choose the **preferred connection and model**.

## 2. Storage and secrets

* The application database holds connections, assistant data, token usage, the audit log and change records.
* **API keys and sign-in tokens are stored in plain text in the database for now.** A later branch moves them to the
  keyring and drops those columns. Keep secrets in their own columns/table so that migration is small. The database
  file is made readable by its owner only on Unix.
* Token usage is kept **daily, per connection, for 6 months**, categorized by kind of work (chat, tool use, report
  edits, template edits, ...). The breakdown is approximate: one request can involve several kinds of work.
* Audit log: user messages, tool calls with status and approval decision, returned text, errors, cancellations, the
  context sent, the connection and model used. **No thinking blocks. No secrets.** Records older than three months
  are removed periodically. The user can clear it from the AI settings, and view and search it. No encryption yet
  (file permissions only).

## 3. Conversation

* One conversation at a time. **New conversation** button in the panel header, left of the close button.
* Context sent with messages: open reports (title, file name if saved; never the path), the selected report, the
  layout, and in page layout view whether the user is in the page set selector, a page set view or the page set
  editor, and which page set. Open template editor windows count too. Nothing more sensitive.
* The agent is told when reports have been closed.
* Provider/model: after a restart, the preferred ones from Preferences. Afterwards, closing and reopening the panel
  or starting a new conversation keeps the last used. Connection defaults give model, reasoning level and show
  thinking; changes in the panel are temporary.
* Long conversations are **compacted** (summarized by the model); if that fails, old messages are dropped.
* Limits, both settings: **50 tool calls per turn** and **10 calls of the same tool per turn**. At a limit the agent
  stops and offers **Continue**.

## 4. Sidebar

* Right side of the main window. Opening it widens the window when it can (not maximized or tiled, fits on the
  monitor); otherwise the main area shrinks. Closing gives the width back.
* Same initial width each time; resizable; minimum width fits about 25 characters.
* Opened by the sparkles icon in the window header, which is only there while the panel is not shown.
* **Detaching:** the panel's header has a button that moves it into a window of its own, titled "Assistant", with its
  own title bar. The window draws its own title bar with the standard controls at the far right, and a **Re-dock to Main Window** button to their left, shown only while the main window is visible.
  Closing the panel's window closes the panel. A detached panel stays on screen when the main window is hidden (to the
  tray), and then it cannot be attached back. The conversation keeps going while the panel moves between the two places.
* **Where it opens:** the sparkles button opens the panel where it was last shown, docked or detached, and that choice
  is saved in the preferences (`window.assistant_panel`), so it holds after a restart. The panel is not reopened
  by itself at start, or when the main window is shown again.
* Header: the same icon, "Assistant", new-conversation button, close button. Scrolling chat. Composer: provider, model, reasoning
  level, overflow menu; text box that grows; send button (paper airplane). While the agent works a stop button takes its
  place, centered beside the box, and send slides in below it once something is written. Esc in the box sends a waiting message at once (interrupting), else stops; a line below the box says which.
* The assistant works only while the sidebar is on screen: `ChatSession::set_shown(false)` (closing it, hiding the
  window) revokes all permissions and stops the turn; until shown again nothing is sent and no tool is prepared, asked
  about or run. The last check is in the errand that runs a tool, against the turn's `Cancelled`.
* Open permissions (ticket 15) are a block under the header that never scrolls or truncates: "Permissions", **Revoke
  All**, and tags packed by `ui/assistant/tag_flow.rs`, one per row at the opening width. A tag keeps its row until the
  width changes.
* Narrow: reasoning level moves into the overflow first, then model, as submenus. Overflow also has **Show thinking**
  (off by default).
* A short privacy note appears when a conversation starts; the full one is in Preferences.
* Pills: "Thinking..." (sent, nothing but thinking yet), "Working..." (response arriving), plus waiting for approval
  and running a tool. Error pill: short truncated message, "Show more" for the full (redacted) text.
* **Text streams in as it arrives**: response text is appended to the current response block immediately, and with
  Show thinking on, thinking text is appended to the current thinking block the same way. Nothing waits for a
  response to finish.
* An animated "speech" bubble with bouncing dots shows while the agent is working.
* Each tool call shows as a pill with the tool name; clicking shows the full call.
* Formatted text, code blocks and a copy button. No attachments yet. No remote images and **no external links**.
* Auto-scroll pauses while an approval is pending.
* Disabled assistant: no toggle at all. Enabled with no connection: the panel links to Preferences.

## 5. Approvals

* Every editing or action call needs approval, one call at a time. Read-only calls do not, except those marked gated.
* **One tool call per response.** When the model asks for several in one response, only the first is carried out, and
  the others get a result saying so. That result is not an error and does not count as an attempt. The Claude and
  OpenAI API-key requests also ask the provider not to send several calls at once. The sign-in service takes no such setting.
* Card: title naming the action ("Allow query edit?"), plain English description with names, then a colored diff
  (text) or a change list, then **Deny** and a specific approve button ("Allow Query Edit"). Approve never has
  default focus.
* Change list rows use round icons: plus (add, green), minus (delete, red), pencil (modify, orange), with old and new
  values. Deletions first. Large sets get a count line.
* Afterwards the card turns light green "Approved by user" or light red "Denied by user"; also "Approved, but
  failed", "Expired", "Reverted". Light and dark themes.
* The app builds every card from the real arguments and current data, never from the model's words.
* A diff keeps room for at least six lines on its card, with **View full diff** under it; a change list shows ten,
  then **View all N changes**. Both open a modal window with the whole request, with Approve and Deny while it is
  pending; Close and Escape leave it pending.
* Every result of a call that did not work carries instructions for the model after the reason, firmer each time the
  same tool fails, and shown to the user on the opened call. Calls made in one response count once. After four such
  responses without the tool working, the turn ends.
* An opened call is one card tinted by its status: name and status, arguments, result, instructions. All chat text
  can be selected; labels keep the focus (copying needs it) but not GTK's select-all on focus.
* `get_widget_reference` documents every setting of every widget, with a sample of each widget and chart type. Chart
  style options come from the option table, and unknown ones are refused. Tests read every sample and listed value.
* A card whose target changed expires; the old change is never applied over the user's edit.
* **Remembered approvals** (ticket 15), off unless switched on. The user's table of gates, tools and times is in
  `docs/ai-assistant.md`. Rules: only the user's answer opens a gate; it is for one kind of work on things named by id;
  `src/assistant/tools/permissions.rs` is the whole list of tools that may use one, and anything not named there always
  asks; use never extends it; both clocks count; it is checked when a call is checked and again in the same step that
  carries it out; the model is told nothing about gates. Anything in doubt closes the gate.

* **Writing during a turn** (ticket 16). The message waits in `akhsia_ai::steering::Steering`. While it does, no call
  is started or asked about: the request on screen and the rest of the response end as *superseded*, which is not an
  error and does not count against a tool, and the model is told it may ask again. The message then goes after the
  results as plain user text with a short note. A turn about to end continues so that it is answered. Open gates stay.

## 6. Undo

* Every editing tool produces a change record (before and after). Records of one turn form a set the user can review
  and revert together; it must be obvious that the agent changed something.
* Open report changes also join the report's edit history as one step.
* Reverting something the user changed since shows the conflict instead of overwriting.
* Deletions keep a snapshot. Secrets never go into snapshots. Runs and exports cannot be reverted.

## 7. Safety rules (enforced in code)

* No web access, no external links, no shell, no arbitrary files, no free-form SQL.
* **The agent never runs unsafe queries.** Running a report: first reject if the report is flagged unsafe
  (`safe_mode == false`); then reject if any query has `sql_execution_review_reasons`. Any failure rejects the whole
  run. **Editing a query is rejected if the result would be unsafe.**
* Calls for a report that is no longer open are rejected automatically: "This tool call was automatically rejected
  because report <name> (<file>) is no longer open. Further calls for this report will also be rejected unless the
  user reopens it. If it is reopened, read it again before making changes." Same idea for missing templates,
  connections and schedules, with a clear reason.
* Templates that are not open may be edited. Open template editor windows are visible to the agent.
* Connection values: reading needs approval; sensitive values are redacted and marked so. Sensitive = stripped from a
  `.akc` export, or masked in the UI. Writing a sensitive value rejects the whole call and names the values.
  Credentials recognized inside other values (URL user info, `name=value` pairs) are replaced by `REDACTED_*`
  stand-ins too, on reads and in error messages; writing either is rejected. This is best effort and the approval
  card says so, with a view of every value that would be sent.
  **Every connection write unsets all sensitive values**, with a prominent warning listing them (and affected
  scheduled jobs). The agent can never enable database writes. Reverting restores settings and secrets together.
* Settings: the agent can ask to read and write ordinary settings (both gated) and sees their keys. It has no access
  to AI assistant settings and sees none of their keys. Analytics consent is withheld too. Settings must opt in to
  agent access, so new ones are not exposed by accident.
* The agent knows every tool, including disabled ones and that they are disabled.
* Links: by settings key (switch page, scroll, highlight), by tool (`ai-tools:<tool>`), and to reports, page sets,
  connections, templates and the scheduler. Unknown targets are errors. Following a link never changes anything.
* Prompt injection: assume the model can be fooled. The limits above are the defence; tool results are also labelled
  as data.
* AI code sends no analytics. While the assistant is enabled, crash reports carry no error or panic message text.

## 7a. Images attached to the chat

The user attaches images with the `+` button beside the provider chooser, or by pasting a picture with Ctrl+V. Only
pictures are accepted; they are decoded and kept as PNG, at most 8 MB each and four to a message.

- Each picture is kept in `chat-images` under the app's data folder, with a small record. Ids are UUIDs, checked before
  any path is made from them, because the model supplies them.
- A picture is deleted after 24 hours (`RETENTION_MS`), or when the conversation it was attached to starts over.
- The user sees the file name. The model is given the id and the size, and looks at the picture with
  `view_attached_image`, whose result carries the PNG like any picture a tool returns. This is not gated, because the
  user attached the picture to this conversation.
- `add_attached_image` puts a copy of an attached picture into the report, as the PNG as it is, lossless WebP, or lossy
  WebP (quality 80 unless asked). The copy may be resized, and the total may not exceed 3840x2160 pixels. A copy is
  identified by the original file's hash and its width and height, so adding one at a size the report already has
  replaces that copy, and an identical copy is refused as unchanged. It is planned and approved like the other page
  layout edits (the page layout gate).
- `remove_attached_image` removes an embedded picture. It is refused, before any approval, while a widget uses the
  picture; the refusal lists the widgets and the three remedies, and says it was not denied by the user.
- `list_attached_images` lists the report's embedded pictures, with their hash, type, size, and widgets that use them,
  and the linked files its image frames point to (without a size, since linked files are not read).
- `test_add_attached_image` reports the sizes a copy would have, without changing anything.
- Linked pictures are never compared with embedded copies.

## 8. Token limits

Daily and monthly limits per connection, calendar periods in local time, blank = unlimited. Warnings in the chat at
50%, 75% and 90% of each. At a limit, further requests (including follow-ups after tool calls) fail at once with an
error: "Provider <p> has hit its maximum token usage for today. Try again after midnight or switch to a different
provider." (month: "...for this month. Try again on <date>..."). Suggest switching only when another usable
connection exists.

## 9. Tools

G = needs approval. Off = disabled by default.

| Area | Read-only | Gated |
|---|---|---|
| Reports | `get_report` | `create_report`, `edit_report`, `save_report` |
| Queries | `list_queries`, `get_query`, `validate_query` | `create_query`, `edit_query`, `delete_query` |
| Prompts | `list_prompts` | `create_prompt`, `edit_prompt`, `delete_prompt` |
| Page sets | `list_page_sets`, `get_page_set`, `get_widget_reference`, `validate_page_set` | `create_page_set`, `edit_page_set`, `delete_page_set`, `add_widgets`, `edit_widgets`, `delete_widgets` |
| Query data | `get_result_columns`, `inspect_redacted_page` | `summarize_results` (Off), `read_results` (Off), `inspect_rendered_page` (Off) |
| Run/export | | `run_report`, `export_report` |
| Connections | `list_connections` | `get_connection`, `browse_database_schema`, `test_connection`, `create_connection`, `edit_connection`, `delete_connection` |
| Templates | `list_templates`, `get_template` | `create_template`, `edit_template`, `delete_template` |
| Scheduler | `list_jobs` | `get_job`, `create_job`, `edit_job`, `delete_job`, `run_job` |
| Settings and links | `list_setting_keys`, `link_to_setting`, `link_to_ai_tool`, `link_to_screen` | `get_settings`, `edit_settings` |

There is no `get_table_layout`: the table view saves no settings.

`inspect_*_page` always returns a computed text layout report and adds a PNG of the one page when the model accepts
images. The redacted form uses `renderer/redaction.rs`; check that nothing but table cells, headers and charts can
show query data, and show column headers (the agent can read column names anyway).

## 10. Architecture

```
Chat sidebar / Preferences (GTK, src/ui/assistant)
          | commands down, events up
App side of the assistant (src/assistant): service on the tokio runtime, storage, tool implementations
          |
crates/akhsia-ai  (no GTK, no database, no application types)
  model      neutral conversation, request and stream events
  provider   Provider trait; adapters: claude, openai, ollama; scripted provider for tests
  tools      ToolSpec (name, area, access, description, defaults, input schema), registry
  policy     enabled? gated? limits
  agent      the turn loop, talking to the host through traits
```

* Providers differ only inside their adapter. Data a provider needs back (Claude thinking blocks with signatures,
  OpenAI reasoning items) is carried opaquely and dropped when the provider changes.
* Tools are defined once; that one definition drives the model's tool list, the settings page and links.
* Two steps: `prepare` validates and builds the preview; `execute` rechecks the target is unchanged, then applies.
* Tool implementations run on the GTK main thread; the loop and networking run on the tokio runtime.
* Audit and usage are fed from the loop's events.

## 11. Provider notes

* **Claude**: `POST /v1/messages`, server-sent events; `GET /v1/models`. No Rust SDK, so plain HTTP. Thinking
  blocks go back unchanged on the same model. Handle `refusal` and `max_tokens` stop reasons before running tools.
  Reasoning level = `output_config.effort`.
* **OpenAI**: Responses API, server-sent events, `store: false`, stream, full history each time.
* **ChatGPT sign-in** (Akhsia is BSD-3-Clause and runs locally, so the open-source flow applies):
  https://developers.openai.com/siwc/token-sharing-open-source — loopback callback on `127.0.0.1` (not `localhost`),
  PKCE, `client_id=dynamic_agent_client` first and the issued ID afterwards, stable `ext_agent_host_id`, same
  Responses API at `api.openai.com/v1` (never `backend-api`), no `max_output_tokens`, function tools grouped in
  namespaces or `additional_tools`. Pasting the callback URL is only a fallback.
* **Ollama**: `/api/chat` (one JSON object per line), `/api/tags`, `/api/show` (capabilities); token counts
  `prompt_eval_count` and `eval_count`; `think`; `options.num_ctx`.
