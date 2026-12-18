# 03 Provider adapters: Ollama, Claude, OpenAI

* HTTP client with streaming and cancellation.
* One adapter each, with pure request builders and stream parsers tested from recorded-shape fixtures.
* A local fake server in tests replays each wire format; a small fake Ollama server can be run for manual UAT.
* Check the Claude and OpenAI wire formats against current documentation before writing them.

Done when: every adapter passes the same behaviour tests against the fake server.
