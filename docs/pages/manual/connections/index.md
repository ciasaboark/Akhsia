# Connections

A **connection** tells Akhsia where your data is kept: which database, and how to reach it. Every query belongs to a
connection, so a report cannot show data until its connection exists.

A connection has a **name**, and the name is how a report finds it. Reports do not store the database itself, or the
details of how to reach it. They store only the name of the connection, such as `Sample Shop`. This keeps a report free of
passwords, and it lets the same report work on another computer that has a connection of the same name.

Names must be unique. Akhsia will not let you give two connections the same name.

## In this section

- [Adding and managing connections](managing-connections.md): the Manage Connections window, and testing, editing, cloning
  and deleting a connection.
- [Schemas](schemas.md): named groups of tables, what databases call them, and how a report uses them.
- [Moving connections to another computer](moving-connections.md): exporting a connection to an `.akc` file and importing
  it again.

## Which databases can Akhsia use?

Akhsia reaches your data in one of two ways:

- **SQLite** is built in. A SQLite database is a single file, so all that Akhsia needs is the file.
- **ODBC** is the standard way for programs to talk to databases such as PostgreSQL, MySQL and SQL Server. It needs a
  driver for the database, installed on your computer. When you choose **ODBC** as the connection type, Akhsia lists the
  drivers that it finds.
