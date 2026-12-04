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

## Tool calls

Each call shows as a pill: green when you allowed it and it worked, red when it was rejected or you denied it, orange
when it failed, and plain otherwise. Opening it shows what was sent, what came back and what the model was told to do
next. All of it can be selected and copied.

## Limits

At most 50 tool calls in one turn, and 10 of the same tool (both adjustable). A tool that fails in four responses
without working in between also ends the turn. Long conversations are summarized to fit the model.
