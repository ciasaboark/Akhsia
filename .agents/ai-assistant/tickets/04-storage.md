# 04 Storage

* One migration for this branch: connections, secrets (own table), usage by day and kind, audit events, change sets.
* Owner-only permissions on the database file (Unix).
* Retention: audit older than 3 months, usage older than 6 months; clear audit log.
* Assistant preferences (enabled, preferred connection and model, tool switches, call limits).

Done when: storage tests cover the migration on new and existing databases, retention and uniqueness rules.
