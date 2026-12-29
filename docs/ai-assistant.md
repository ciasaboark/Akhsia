# AI assistant

An optional assistant in a panel beside your reports. It is **off until you turn it on** in
Preferences → AI Assistant.

## Privacy

* What you type, the names of your open reports and anything you let the assistant read are sent to the provider you
  choose, under that provider's terms. With Ollama on your own computer, they stay there.
* Connection fields that hold passwords, tokens, user names or key files are never sent. The app also tries to strip
  such secrets written inside other values, such as a server address or a description, and puts a stand-in like
  `REDACTED_PASSWORD` in their place. It cannot promise to recognize every secret. Before you let the assistant read
  a connection, **Show sent values** lists everything that would be sent.
* The assistant has no web access, opens no external links, runs no commands and reads no files of its own choosing.
* A record of conversations (without the model's thinking) is kept on this computer for three months. You can read,
  search and clear it from the settings.
* API keys and sign-in tokens are stored on this computer **without encryption**, in a database that only your user
  account can read.
* The assistant sends no analytics. If you have analytics on, crash reports carry no error or panic text once the
  assistant has been on.

The sparkles icon in the window's title bar opens it. While it is open, the icon is beside **Assistant** at the top of
the sidebar instead; close the sidebar with the **×** there.

## Providers

| Provider | What you need |
|---|---|
| Claude | An Anthropic API key |
| OpenAI (API key) | An OpenAI API key |
| OpenAI (sign-in) | A ChatGPT plan: choose Connect and finish in your browser |
| Ollama | A running Ollama server; add as many as you like |

Each connection has a default model, reasoning level and "show thinking" choice, optional daily and monthly token
limits, and a usage chart. Warnings appear at 50%, 75% and 90% of a limit; at the limit, requests are refused.

## What it may do

Reading things of the app (report structure, queries, page sets, the lists of connections, templates and jobs) needs
no approval. Everything that changes or runs something asks first, with a card that shows what would happen. Reading
connection settings, database structure or application settings asks too.

* Changes it made are listed after its answer and can be reverted, unless you have changed the same thing since.
  Runs and exports cannot be reverted. A deleted connection gets its passwords back only while the app stays open.
* It never runs a report that is flagged unsafe or has a query that is not known to only read, and cannot save such a
  query. The same applies to scheduled jobs.
* Any change to a connection empties its passwords; you enter them again. It cannot allow writing to a database.
* Tools that let it see query results are off unless you switch them on in the settings.
* It cannot see or change its own settings or your analytics choice.
* A request that shows only part of a change has a link to all of it, in a window where you can also allow or deny
  it. Closing the window leaves the request waiting.

## Writing while it works

You can send a message while the assistant is working. It waits at the bottom of the chat, marked **Not sent yet**,
until the assistant can take it: at once if it is waiting for your approval, and otherwise when the response that is
arriving, or the thing it is running, has finished. **×** takes it back. Several waiting messages go as one.

So that the assistant reads it before going on, a request for approval that is on screen is cancelled, and so is
anything else it had asked for that has not started, remembered approvals notwithstanding. It is told that this was not
its mistake and that it may ask again. Something already running is left to finish.

While it works, **Stop** takes the place of **Send**, and **Send** joins it once you have written something. A line
below the text box says what **Esc** does there. With a message waiting, it interrupts the response and sends the
message at once; open permissions stay. Otherwise, or pressed again, it stops. If you stop, or the response fails, before
your message was sent, the text goes back into the text box.

**Closing the sidebar** stops the response, cancels any request waiting for an answer and revokes every permission. While
it is closed, including while the window is put away in the tray, the assistant cannot call any tool.

## Remembering approvals

Normally every such request needs your answer. If you switch on **Offer to remember approvals** in the settings, a
request for some kinds of work has a box, **Allow for the next … minutes**. Leave it ticked when you allow the request
and further calls of that kind, on that one thing, go through without asking until the time is up. Untick it to allow
only the one call. The box starts out as you last left it, and ticked when Akhsia starts. Denying never remembers
anything.

| Tag | Lets through | On | Minutes |
|---|---|---|---|
| Page layout | Creating and changing page sets; adding, changing and deleting widgets | one report | 10 |
| Report edits | Report details; adding, changing and deleting prompts; deleting queries and page sets | one report | 5 |
| View data | Reading query results, and pictures of pages with their data | one report | 2 |
| Test connection | Testing it | one connection | 5 |
| Inspect database | Reading the names and types of its tables and columns, but no rows | one connection | 2 |
| Read job | Reading it | one scheduled job | 5 |
| Read settings | Reading them | the settings you were shown | 5 |
| Query edits | Adding and changing queries | one report | 3 |
| Template edits | Changing it | one template | 3 |
| Run report | Running it as it is, or after query edits you allow the assistant to make | one report | 2 |

Everything else always asks, among it reading a connection's settings, any change to a connection, job or setting,
deleting a template, saving and exporting. So do a query that uses another connection than its report, and running or
testing through a connection that allows writes. When creating a report, **Create and Allow Edits** also opens Page
layout and Report edits for the new report.

Open permissions are listed under **Permissions**, between the sidebar's header and the chat, each counting down. Using
one does not extend it, its **×** closes it, and **Revoke All** closes every one. A wider sidebar puts them side by side
where each can still be read in full. They also close when you stop a response, start a new conversation, choose another
provider or model, switch the option or the assistant off, or quit; when what they are about is closed or deleted; and,
for Run report, Test connection and Inspect database, when what would run or connect changes. When one ends early
because of such a change, the chat says why.

**Run report** stays open when the assistant adds or changes a query and you allowed that, on its request or through
**Query edits**. It still ends two minutes after you gave it. Any other change ends it: a change you make yourself, even if
you undo it; another prompt, schema or connection; a query moved to another connection; and anything that leaves the
report not known to only read. With both permissions open, the assistant can write and run new queries that only read
without asking until the time is up. The rows are not sent to the AI provider without **View data**, but row counts and
database error messages are.

Calls let through show **Auto-approved** and can be reverted like
any other.

## Tool calls

Each call shows as a pill: green when you allowed it and it worked, red when it was rejected or you denied it, orange
when it failed, and plain otherwise. Opening it shows what was sent, what came back and what the model was told to do
next. All of it can be selected and copied.

## Times in the chat

Two switches under **Chat** in the settings show times in the chat. Both are off until you turn them on, and both also
cover messages that are already there.

* **Show timestamps** shows when each message was written: how long ago for the first hour, and then the time or date in
  the format you chose under Formats. A response shows when it started, and a tool call when the
  assistant asked for it.
* **Show durations** shows how long each response, thinking and tool call took, unless it was under a second. The time
  a response takes starts with its first words. The time a tool takes does not include waiting for your approval. At the
  end of a turn, a line shows how long all of it took, from your message on, and how much of that was spent waiting for
  you. While the assistant works, the time so far is counted beside what it is doing.

Point at a time for the full dates. Times are not sent to the AI provider, and are not copied with a response.

## Pictures

Images you attach are sent along with your message. The latest four stay in the conversation. The assistant can still
look at an older one again, for up to a day or until you start a new conversation.

The assistant sees images you attach, and pictures of pages, only if the model you chose can see. If the model or
its server does not take pictures, the picture is left out and the model is told so. When a server refuses a picture, the
message is sent again without it, and the conversation carries on.

Some servers drop pictures without saying so. If you are not sure that a model can see, attach a photo and ask what is
in it.

## Limits

At most 50 tool calls in one turn, and 10 of the same tool (both adjustable). A tool that fails in four responses
without working in between also ends the turn. Long conversations are summarized to fit the model.
