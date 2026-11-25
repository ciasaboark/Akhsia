# Adding and managing connections

Choose **Connection** > **Manage Connections** to open the list of connections. You can also open it from the start page.

![The Manage Connections window, showing the Sample Shop connection](images/connections-list.png)

On the left is the list of connections, with a name, a description and the type of each. Select one to see its details on
the right: its driver, where the data is, whether it can write, and the tables that the database holds, with the number of
rows in each.

## Add a connection

1. Select **+** above the list. The **Add Connection** window opens.
2. Choose the **Connection Type**: **SQLite** or **ODBC**.
3. Enter a **Name**. It must be different from the name of every other connection. A **Description** is optional, and
   helps you tell similar connections apart.
4. Fill in the rest of the details. They depend on the type, as described below.
5. Select **Create Connection**.

### SQLite connections

A SQLite connection needs only the **Database File**. Select **Browse** and choose the file. Akhsia reads the file at once
and shows the tables that it found, so that you can check that you chose the right one.

![The Add Connection window for a SQLite database, listing the tables that were found](images/connections-add-sqlite.png)

### ODBC connections

For an ODBC connection, choose the **Driver** first. The list holds the ODBC drivers installed on your computer. The
**Connection Fields** below it change to suit the driver you choose, and usually ask for the server, the database, and a
user name and password. The **Advanced Properties** tab holds the driver's other settings.

![The Add Connection window for an ODBC connection](images/connections-add-odbc.png)

If the database has schemas, which are named groups of tables, select **This database supports schemas**. A report can then
be limited to the schemas that you want.

### Read-only connections

**Allow writes** is switched off unless you switch it on. While it is off, Akhsia treats the connection as **read-only**: it
asks the database not to accept anything that would change its contents. A connection's **Access Mode** is shown in its
details, as **Read Only** or **Allow writes**.

A report only reads data: it asks the database a question and shows the answer. You will rarely need to switch **Allow
writes** on, and it is safest to leave it off. A connection that cannot write cannot change your database by accident, however
a query is written.

How firmly a connection is held to read-only depends on its type:

- A **SQLite** connection is opened read-only by Akhsia itself, so the database file cannot be changed through it.
- An **ODBC** connection depends on its driver. Akhsia asks the driver to work in read-only mode, using the standard ODBC
  setting for it, and the driver decides what to do with the request.

!!! warning "Not every ODBC driver can be made read-only"

    Some ODBC drivers do not support read-only connections, and ignore the request. With such a driver, a connection that is
    marked **Read Only** in Akhsia is not guaranteed to be read-only in the database. If this matters to you, use a database
    account that has no permission to change anything, and connect to the database with that account. Then the database itself
    refuses any change, whatever the driver does.

Akhsia has a second safeguard of its own, which does not depend on the driver. Every report has a **Safe Mode**, which is on
by default and which rejects any query that would change the database. Read more about it under
[Safe Mode](../reports/queries.md#safe-mode). Together, a read-only connection and Safe Mode protect your data from an
accidental change.

## Test a connection

Select a connection and then **Test Connection**. Akhsia tries to reach the database and tells you whether it could.
**Connection valid** means that it did. If it could not, the message says why, such as a file that has moved or a password
that was refused.

![The result of testing a connection](images/connections-test-valid.png)

## Edit, clone and delete

With a connection selected, the buttons under its details do the following:

| Button | What it does |
| --- | --- |
| **Test Connection** | Checks that the database can be reached. |
| The pencil | Edits the connection. |
| The copy button, **Clone connection** | Makes a copy of the connection, which you then give a new name. This is a quick way to make a second connection to a similar database. |
| The disk button, **Export connection** | Writes the connection to an `.akc` file. See [Moving connections to another computer](moving-connections.md). |
| **Delete** | Removes the connection from Akhsia. The database itself is not touched. |

A report refers to a connection by its name. If the connection has been deleted, the report warns you when it is opened.

## Connect and disconnect

Akhsia connects to a database when a report needs its data. The status bar at the bottom of the window shows the state of
the report's connection, with buttons to **Connect**, **Disconnect** and **Edit Connection**. **Connection** > **Connection Info** shows the details.
