# 02 Tools, policy gate, limits and the turn loop

* `ToolSpec` and the full catalogue of tools from DESIGN section 9 with descriptions and defaults.
* Policy: disabled, gated, 50 calls per turn, 10 per tool, token limits and the 50/75/90% warnings, limit messages.
* Turn loop: stream, collect tool calls, `prepare`, ask approval, `execute`, feed results back; cancellation;
  stale and rejected outcomes; refusal and max-token stops never run tools.
* Compaction with drop-oldest fallback.

Done when: the loop is covered by tests with the scripted provider and a fake host.
