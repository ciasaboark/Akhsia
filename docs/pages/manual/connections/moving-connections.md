# Moving connections to another computer

A [connection](index.md) can be written to a file, so that you can give it to a colleague or keep a copy. The file has the `.akc`
extension.

## Export a connection

1. Choose **Connection** > **Manage Connections**, and select the connection.
2. Select **Export connection**, the disk button under its details.
3. Choose a name and a place for the file, and select **Export**. Akhsia remembers the folder for the next time you export or import
   a connection.

!!! note "What an exported connection leaves out"

    An exported connection never contains passwords, tokens or user names, or the paths of private key files that belong to
    one computer. The person who imports it enters their own.

## Import a connection

1. In **Manage Connections**, select the folder button above the list of connections.
2. Choose an `.akc` file, and select **Import**.
3. If you already have a connection with the same name, Akhsia asks you to give the imported one another name. Connection
   names must be unique.
4. Select the new connection, edit it to enter your own user name and password if it needs them, and use
   **Test Connection** to check it.

## Sharing a report

A report refers to its connection by name. When you send a report to someone, make sure that they have a connection with the
same name, or send them an exported connection to import. See
[Saving, opening and sharing reports](../reports/saving-opening-and-sharing.md).
