# Page Layout Preview Canvas

## Goal
Build the page-layout preview shell as a canvas-like viewer that can zoom, pan, and track page focus/selection without changing the shell window size.

The preview shell must stay visually separate from the editor. The preview shell should continue to use placeholder page cards until the real renderer seam is introduced later.

## Working Rules

- Work the ticket files one at a time, from top to bottom.
- Do not skip ahead.
- Keep each ticket small enough to finish quickly.
- Prefer 1 to 3 source changes per ticket and 1 to 3 tests per ticket.
- Split implementation and tests into separate tickets when that keeps the work smaller and more explicit.
- If a ticket cannot be completed without temporarily breaking the build, finish the ticket end-to-end and restore `cargo build` / `cargo test` before moving on.
- Mark a ticket complete by changing its checkbox from `[ ]` to `[x]` after the code change is done and verified.

## Milestone Structure

- Tickets `01` through `04` form the state and zoom foundation milestone.
- Tickets `05` through `10` form the card visuals and selection milestone.
- Tickets `11` through `15` form the keyboard and viewport interaction milestone.
- Ticket `16` is the final integration and verification milestone.

## Ticket Queue

- [x] [01-preview-state-types-impl.md](./01-preview-state-types-impl.md)
- [x] [02-preview-state-types-tests.md](./02-preview-state-types-tests.md)
- [x] [03-preview-zoom-helpers-impl.md](./03-preview-zoom-helpers-impl.md)
- [x] [04-preview-zoom-helpers-tests.md](./04-preview-zoom-helpers-tests.md)
- [x] [05-preview-card-visuals-impl.md](./05-preview-card-visuals-impl.md)
- [x] [06-preview-card-visuals-tests.md](./06-preview-card-visuals-tests.md)
- [x] [07-preview-foundation-integration.md](./07-preview-foundation-integration.md)
- [x] [08-preview-selection-helpers-impl.md](./08-preview-selection-helpers-impl.md)
- [x] [09-preview-selection-helpers-tests.md](./09-preview-selection-helpers-tests.md)
- [x] [10-preview-mouse-event-wiring.md](./10-preview-mouse-event-wiring.md)
- [x] [11-preview-keyboard-navigation-impl.md](./11-preview-keyboard-navigation-impl.md)
- [x] [12-preview-keyboard-navigation-tests.md](./12-preview-keyboard-navigation-tests.md)
- [x] [13-preview-autopan-impl.md](./13-preview-autopan-impl.md)
- [x] [14-preview-autopan-tests.md](./14-preview-autopan-tests.md)
- [x] [15-preview-interaction-integration.md](./15-preview-interaction-integration.md)
- [x] [16-preview-final-verification.md](./16-preview-final-verification.md)
- [x] [17-preview-ordered-page-registry-cleanup.md](./17-preview-ordered-page-registry-cleanup.md)
- [x] [18-preview-navigation-row-width-fix.md](./18-preview-navigation-row-width-fix.md)
- [x] [19-preview-page-label-helper-extraction.md](./19-preview-page-label-helper-extraction.md)

## Cleanup Follow-Ups

- [x] [20-preview-align-top-scroll-behavior.md](./20-preview-align-top-scroll-behavior.md)

## Notes

- The preview shell should behave like a scrollable canvas.
- Zoom should only scale the page cards.
- Page-set titles and separators should remain part of the scrollable content.
- Selection should track focused pages, selected pages, and the shift-click anchor separately.
- Shift-click selection should follow the rendered row-major page order.
- The real page renderer and PDF seam are out of scope for this plan.
