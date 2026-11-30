# Adding and managing connections

Choose **Connection** > **Manage Connections** to open the list of [connections](index.md). You can also open it from the start page.

![The Manage Connections window, showing the Sample Shop connection](images/connections-list.png)

On the left is the list of connections, with a name, a description and the type of each. Select one to see its details on
the right: its driver, where the data is, whether it can write, and the tables that the database holds, with the number of
rows in each.

Two buttons sit above the list: **+** (**Add connection**) makes a new one, and the folder button (**Import connection**) reads
one from an `.akc` file. See [Moving connections to another computer](moving-connections.md).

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
**Connection Fields** below it change to suit the driver you choose. Fields marked with an asterisk (\*) are required, and
**Create Connection** stays unavailable until they are filled in.

| Driver | Connection fields |
| --- | --- |
| PostgreSQL | **Server**, **Port** (shown as `5432`), **Database**, **User Name** and **Password** |
| MySQL and MariaDB | **Server**, **Port** (shown as `3306`), **Database**, **User Name** and **Password** |
| Snowflake | **Server**, **Database**, **Warehouse**, an optional **Role**, and an **Authentication Mode**. See below. |
| SQLite | **Database File** |
| Any other driver | **Server**, and optionally a **Database** and a **User Name** |

Passwords are masked as you type them.

![The Add Connection window for an ODBC connection](images/connections-add-odbc.png)

Use **This database supports schemas** when the ODBC connection is to a database that supports schemas. Akhsia preselects it
for recognized schema-capable driver names. See [Schemas](schemas.md) for how to enable the schemas a report can use.

#### Snowflake authentication

A Snowflake connection asks how you sign in. Choose the **Authentication Mode** from the list, and the fields below it change to
match. The list shows the names that Snowflake itself uses for its modes:

| Mode | What it asks for |
| --- | --- |
| `snowflake` | A **User Name** and a **Password**. |
| `externalbrowser` | An optional **User Name**. Your web browser opens so that you can sign in there. A new Snowflake connection starts with this mode. |
| `okta` | An **Okta URL**, a **User Name** and a **Password**. |
| `oauth` | An **OAuth Token**. |
| `oauth_client_credentials` | An **OAuth Client ID**, an **OAuth Client Secret**, a **Token Request URL**, and an optional **OAuth Scope**. |
| `snowflake_jwt` | A **User Name**, a **Private Key File**, and an optional **Private Key Password**. |
| `programmatic_access_token` | A **PAT Token**. |
| `WORKLOAD_IDENTITY` | A **Workload Identity Provider**: `AWS`, `AZURE`, `GCP` or `OIDC`. For `OIDC` there is also an **OIDC Token**. |

#### Advanced Properties

Some drivers have settings that the fields above do not cover. The **Advanced Properties** tab lists them as **Additional
Properties**: pairs of a **Property name** and a **Value**, which Akhsia passes to the driver as they are.

- **Add Property** adds a pair, and the minus button, **Remove property**, deletes it.
- A property cannot override a field that the connection already has, or its access mode.
- **Secret** masks a value and keeps it out of the file when the connection is exported. Use it for anything like a token.
- **Exclude from export** keeps a value out of an exported `.akc` file even if it is not secret. A new property is **excluded**
  to begin with, so it only goes into an export if you say so.

### Read-only connections

**Allow writes** is switched off unless you switch it on. While it is off, Akhsia treats the connection as **read-only**: it
asks the database not to accept anything that would change its contents. A connection's **Access Mode** is shown in its
details, as **Read Only** or **Allow writes**.

A report only reads data: it asks the database a question and shows the answer. You will rarely need to switch **Allow
writes** on, and it is safest to leave it off. A connection that cannot write cannot change your database by accident, however
a [query](../reports/queries.md) is written.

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
[Safe Mode](../reports/safe-mode.md). Together, a read-only connection and Safe Mode protect your data from an
accidental change.

## Test a connection

Select a connection and then **Test Connection**. Akhsia tries to reach the database and tells you whether it could.
**Connection valid** means that it did. If it could not, the message says why, such as a file that has moved or a password
that was refused.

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

Akhsia connects to a database when a report needs its data, and keeps the connection while the report is open. The **status bar**
at the bottom of the window shows the connection of the report that you are looking at: its name, a symbol for its state, and
buttons.

- Hold the pointer over the symbol to see the state in words: **Connected**, **Connecting**, **Disconnected**, **Failed** (the
  database could not be reached), or **Missing** (the report names a connection that this computer does not have).
- **Connect** appears when the connection is not open. It is also in the **Connection** menu.
- **Disconnect** appears when the connection is open. It closes the session to the database.
- **Edit Connection**, the pencil, opens the connection for changing.

Reports that use a [schema](schemas.md) also show a schema selector here.
