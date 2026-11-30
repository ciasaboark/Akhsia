# Saving, opening and sharing reports

A report is saved in a file with the `.akh` extension. The file holds the whole report: its information, its [queries](queries.md), its
[prompts](prompts.md) and its page designs, including the images that you have embedded. It does not hold the data itself.

## Save a report

Choose **File** > **Save**, or press {{ key:save }}. The first time, the **Save Report As** window opens, with the report's
title as the file name. Choose a place and select **Save**. The asterisk in the title bar disappears.

**File** > **Save As** ({{ key:save-as }}) saves the report under another name or in another place, and carries on working
with the new file.

If you close a report that has unsaved changes, Akhsia asks **Save changes before closing?**. Choose **Save Changes** to keep
them, **Discard Changes** to throw them away, or **Cancel** to go back to the report.

## Open a report

Choose **File** > **Open**, or press {{ key:open }}, and choose an `.akh` file. You can also select **Open Report** on the
start page. Akhsia opens the report and runs its queries again, asking for the values of its prompts, so the results are up
to date.

## Open a report from a newer version

If a report was made with a newer version of Akhsia, it may contain settings that your version does not know. You can still
open it. If you then save it, Akhsia asks **Save using this version?**, because saving may discard those settings. Choose
**Cancel** to keep the file as it was, or **Save Anyway** if you are sure.

When you print or export a PDF, Akhsia warns you if it cannot draw some widgets. Choose **Continue** to produce the output
with those widgets omitted. The widgets remain in the report.

## Sharing a report

You can send an `.akh` file to a colleague. Because the file holds the design of the report and not its data, your colleague
sees the results of their own queries, run against their own database.

!!! note "The connection must have the same name"

    A report remembers the *name* of its [connection](../connections/index.md), not the database itself. For the report to run, the other person needs a
    connection with the same name as yours, such as **Sample Shop**, that points to their own copy of the data.

    If they do not have one, Akhsia warns them when they open the report, and asks **Continue loading the report?** They can choose
    **Load Report** anyway. The report will open, but it cannot fetch any data until the connection is dealt with.

    ![The warning shown when a report's connection is missing](images/missing-connection.png)

    There are two ways to deal with it. They can create a connection with that name, or [import one that you export for
    them](../connections/moving-connections.md). Or they can point the report at a connection of their own: in **Report** >
    **Edit Report**, select each query on the **Query** tab and choose another **Connection**.

### What travels with the report

- The page designs, and the images that were *embedded* in them. An image that was *linked* is not in the file, so it must
  exist at the same place on the other computer.
- The queries and the prompts, with their default values.

### What does not

- The data itself.
- The connection, with its password and other details.
