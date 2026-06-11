# Goal 10: Preserve The Current Split Until The Contract Is In Place

## Outcome

Keep the existing preview and PDF widget code paths intact while the shared renderer contract and orchestration seam are being introduced.

This milestone is the merge-safety guardrail for the whole plan. The purpose of the first pass is to define the shared seam cleanly and verify it, not to force every widget onto the new path immediately.

## Changes Needed

1. Keep the current preview and PDF widget code paths working.
- Leave the existing preview widget drawing path intact while the shared contract is being introduced.
- Leave the existing PDF widget drawing path intact while the shared contract is being introduced.
- Ensure main remains usable even if the shared renderer is only partially wired at first.

2. Introduce the shared seam without forcing a full widget migration.
- Add the shared contract, context, orchestration, and validation layers first.
- Allow the old widget-specific paths to remain available until the new seam is stable.
- Avoid combining the seam introduction with a full rewrite of every widget renderer.

3. Migrate widgets in groups, not all at once.
- Plan later tickets so widgets can move onto the shared contract one group at a time.
- Prefer small, independently verifiable migrations over a single large rewrite.
- Keep the migration order aligned with widget complexity and risk.

4. Keep fallback behavior available where needed.
- Allow widgets that have not yet been migrated to continue using the old path temporarily.
- Keep the fallback behavior explicit so the branch does not silently break existing output.
- Use the fallback only as a bridge until the widget is ported.

5. Preserve current behavior until each widget group is validated.
- Do not delete the old paths until the shared path is verified for the corresponding widgets.
- Keep existing preview and PDF behavior stable while the new seam comes online.
- Treat any visual or pagination change as a deliberate milestone, not a side effect.

6. Add migration-safety tests.
- Verify that the old preview and PDF paths can still produce output while the shared seam is introduced.
- Verify that widgets not yet migrated can still render through the existing path.
- Verify that the shared contract does not force a backend rewrite before the widget tickets are ready.

7. Keep the plan staged for later widget-by-widget rollout.
- Make sure later milestones can move simple widgets first and complex widgets later.
- Keep the seam flexible enough that query tables and overflow widgets can be migrated after the contract is stable.
- Avoid locking the plan into a one-shot switch-over.

## Notes

- This milestone is not about adding new rendering behavior.
- It is about preserving current behavior while the shared renderer contract is introduced and validated.
- Once this milestone is satisfied, later tickets can migrate widgets onto the shared seam in manageable groups.
