# 01 Core crate: types, provider interface, scripted provider

New workspace crate `crates/akhsia-ai` with no GTK, database or application types.

* Connection kinds and settings types (one-instance rules, Ollama unique names, row titles).
* Neutral conversation model: messages, content blocks (text, thinking, tool call, tool result, image, opaque
  provider data), usage, stop reason.
* `Provider` trait: list models with capabilities, check status, stream one response as events, cancellation.
* Error type with kinds the UI needs (authentication, unreachable, rate limited, refused, protocol, cancelled) and a
  short and a full message, secrets redacted.
* Scripted provider for tests.

Done when: `cargo test -p akhsia-ai` passes.
