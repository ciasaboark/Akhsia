# Step 1: Connect to the sample database

Every report starts with data. In Akhsia, a **connection** tells the program where your data is kept. This step creates a
[connection](../manual/connections/index.md) to the sample database.

The sample database is an SQLite file, which is a complete database stored in a single file. It holds five tables of
information about the shop: its customers, its products, its orders, the items in each order, and the shipments that
took the orders to its customers.

## Add the connection

1. On the start page, select **Add Connection**.

    ![The Akhsia start page, with the Add Connection button on the left](images/01-start-page.png)

    The **Manage Connections** window opens. It lists your connections, which is empty for now.

2. Select the **+** button above the list.

    The **Add Connection** dialog opens.

3. Leave **Connection Type** set to **SQLite**.

4. Enter a **Name** for the connection, such as `Sample Shop`. You will choose it by this name later. The
   **Description** is optional.

5. Next to **Database File**, select **Browse** and choose the `sample-shop.sqlite` file that you downloaded.

    Akhsia reads the file and lists the tables that it found, with the number of rows in each.

    ![The Add Connection dialog, with the database chosen and its five tables listed](images/02-add-connection.png)

6. Leave **Allow writes** switched off. Reports only read data, so Akhsia keeps the connection read-only.

7. Select **Create Connection**.

The new connection appears in the list, with its details on the right.

![The Manage Connections window, showing the Sample Shop connection](images/03-connection-created.png)

## Test the connection

Testing confirms that Akhsia can reach the data.

1. With **Sample Shop** selected, select **Test Connection**.
2. A message confirms that the connection is valid.

    ![The Test Connection message, reading Connection valid](images/04-connection-valid.png)

3. Select **Close**, and then close the **Manage Connections** window.

The connection is saved, so you only set it up once. You can return to it at any time by choosing **Connection** >
**Manage Connections**.

[Continue to Step 2: Create a report](2-create-a-report.md){ .md-button }
