# 14 Privacy, compaction, documentation and UAT

Crash report scrubbing, review of what reaches logs and analytics, translations hooks, user manual pages, third
party credits, full UAT.

## Done

* Crash reports carry no error or panic text once the assistant has been on during the run.
* The assistant code sends no analytics. Compaction was already in place (`compaction.rs`).
* User documentation: `docs/ai-assistant.md`. The app has no translation framework, so there are no hooks to add.
* Credits are generated at build time and include the new dependencies.
* UAT in Xvfb with the fake Ollama server: tool approvals, reverts, dark theme, widening and giving back the width
  (fixed: the window changed size a little on each toggle), preferences and the ChatGPT sign-in window.
* Not done: clippy reports an error in `layout_adapter.rs` that predates this branch.
* **For the user to try:** real Claude, OpenAI and Ollama services, and a real ChatGPT sign-in.
