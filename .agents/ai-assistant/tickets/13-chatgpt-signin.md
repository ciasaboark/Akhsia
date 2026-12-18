# 13 Sign in with ChatGPT

DESIGN section 11. Re-read the OpenAI pages first. Test against a fake authorization server; a real sign-in is for
the user to do.

## Done

* `crates/akhsia-ai/src/signin.rs`: PKCE, loopback listener, pasted-address fallback, code exchange, ID token check
  (RS256 against the published keys), rotating refresh, revocation. Tests use a fake server and the throwaway key
  `tests/data/test-only-rsa.pk8`, which protects nothing.
* `assistant/service/signin.rs`: one refresh at a time; an ended sign-in empties the tokens and keeps the issued
  client ID; removing the connection revokes.
* `ui/assistant/signin_rows.rs`: Connect, Cancel, Copy Link, pasted address, Disconnect.
* The plan name is not shown: the documentation names no claim for it.
* Not documented, so taken from the OpenAI function-calling guide or assumed: the shape of namespaced tool calls
  (a reconstructed call carries `namespace`).
* **A real sign-in has not been tried.** The user has to do that.
