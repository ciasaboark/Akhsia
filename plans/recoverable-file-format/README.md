# Akhsia Resilient Wrapper Implementation Plan

This folder contains the active implementation plan for the `.akh` resilient
wrapper work.

Universal reference files:

- `akh_resilient_wrapper_format.md`
- `README.md`

Active ticket files:

- [x] `1.md`
- [x] `2.md`
- [x] `3.md`
- [x] `4.md`
- [x] `5.md`
- [x] `6.md`
- [x] `7.md`
- [x] `8.md`
- [ ] `9.md`
- [ ] `10.md`
- [ ] `11.md`

Work exactly one ticket file at a time, in numeric order.

Rules for every ticket:

- Read the ticket file first, then implement only the scope listed in that
  ticket.
- Do not start the next ticket until the current ticket is complete and its
  checklist items are marked done.
- Mark checklist items complete inside the ticket file as you finish them.
- Mark the corresponding ticket as complete in the list above when the ticket
  is fully done.
- Add or update unit tests in the same ticket unless the ticket explicitly says
  not to.
- Keep wrapper code separate from report JSON code.
- Do not add third-party dependencies unless a human explicitly approves them.
- If a ticket says it may leave the tree non-compilable, do not run
  `cargo build`, `cargo test`, or invent extra unit tests beyond the ticket's
  explicit instructions.
- If a ticket does not say it is blocked, prefer to end with a compiling tree
  and passing ticket-specific tests.

Execution order:

1. `1.md`
2. `2.md`
3. `3.md`
4. `4.md`
5. `5.md`
6. `6.md`
7. `7.md`
8. `8.md`
9. `9.md`
10. `10.md`
11. `11.md`

If a ticket requires a new hash, parity, or recovery crate and that crate is
not already present in the repository, stop and request approval before adding
it to `Cargo.toml`.
