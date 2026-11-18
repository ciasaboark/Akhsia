//! The catalog of the user's templates: what the manager lists, and the rules for names.
//!
//! The content of a template is its `<id>.akt` file; this table holds what is needed to list and
//! find templates without reading each file, and it is what keeps one live template to a name.
//! A template that is replaced, or deleted, keeps its row (with `deleted_at` set) until it is purged,
//! so its name is free at once but nothing is lost while an editor may still have it open.

use std::collections::HashSet;

use sea_orm::{ConnectionTrait, DbBackend, FromQueryResult, Statement, TransactionTrait};

use super::ApplicationDatabase;

/// How long a deleted template is kept before it is purged, in seconds.
pub(crate) const DELETED_RETENTION_SECONDS: i64 = 30 * 86_400;

/// One row of the catalog.
#[derive(Clone, Debug, PartialEq, FromQueryResult)]
pub(crate) struct TemplateRecord {
    /// The identity of the template, and the name of its file.
    pub(crate) id: String,
    /// Counts the saves of the template, starting at 1.
    pub(crate) revision: i64,
    pub(crate) format_version: i64,
    pub(crate) title: String,
    /// The key the title is compared by: the BLAKE3 hash of its exact text.
    pub(crate) title_key: String,
    pub(crate) description: String,
    pub(crate) author: Option<String>,
    /// The name of the page size: "Letter", "A4", ... or "Custom".
    pub(crate) page_size: String,
    /// `portrait` or `landscape`; none for a custom size, which has no orientation.
    pub(crate) orientation: Option<String>,
    /// `BLAKE3:<hex>` of the bytes of the file.
    pub(crate) file_hash: String,
    /// A small lossy WebP picture, for showing something at once.
    pub(crate) thumbnail: Option<Vec<u8>>,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    pub(crate) deleted_at: Option<i64>,
}

/// Why a template could not be saved to the catalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TemplateSaveError {
    /// Another live template has the name.
    TitleTaken { holder: String },
    /// The template was saved by someone else since it was read.
    Stale,
    /// The template no longer has a row.
    Missing,
    Failed(String),
}

impl std::fmt::Display for TemplateSaveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TitleTaken { .. } => formatter.write_str("Another template already has this name."),
            Self::Stale => formatter.write_str("The template was changed by another save."),
            Self::Missing => formatter.write_str("The template no longer exists."),
            Self::Failed(message) => formatter.write_str(message),
        }
    }
}

impl From<sea_orm::DbErr> for TemplateSaveError {
    fn from(error: sea_orm::DbErr) -> Self {
        Self::Failed(error.to_string())
    }
}

/// What a save did besides saving the template itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TemplateSaved {
    /// The revision the template has now.
    pub(crate) revision: i64,
    /// The template that held the name and was replaced, when there was one.
    pub(crate) replaced: Option<String>,
}

const COLUMNS: &str = "id, revision, format_version, title, title_key, description, author, page_size, orientation, file_hash, thumbnail, created_at, updated_at, deleted_at";

impl ApplicationDatabase {
    /// The live templates, in the order the manager lists them: by title, without regard to case.
    pub(crate) async fn live_templates(&self) -> Result<Vec<TemplateRecord>, String> {
        self.connection
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                format!("SELECT {COLUMNS} FROM templates WHERE deleted_at IS NULL ORDER BY title COLLATE NOCASE, title, id"),
            ))
            .await
            .map_err(|error| error.to_string())?
            .iter()
            .map(|row| TemplateRecord::from_query_result(row, "").map_err(|error| error.to_string()))
            .collect()
    }

    /// One template, live or deleted.
    pub(crate) async fn template_record(&self, id: &str) -> Result<Option<TemplateRecord>, String> {
        self.connection
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                format!("SELECT {COLUMNS} FROM templates WHERE id = ?"),
                [id.into()],
            ))
            .await
            .map_err(|error| error.to_string())?
            .map(|row| TemplateRecord::from_query_result(&row, "").map_err(|error| error.to_string()))
            .transpose()
    }

    /// The live template that has a title, other than `except`.
    pub(crate) async fn title_holder(&self, title: &str, except: Option<&str>) -> Result<Option<String>, String> {
        let key = crate::template_storage::title_key(title);
        let row = self
            .connection
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT id FROM templates WHERE title_key = ? AND deleted_at IS NULL AND id <> ?",
                [key.into(), except.unwrap_or("").into()],
            ))
            .await
            .map_err(|error| error.to_string())?;
        row.map(|row| row.try_get::<String>("", "id").map_err(|error| error.to_string())).transpose()
    }

    /// Saves a template: the first save adds its row (`expected_revision` is `None`), a later one
    /// updates it and counts a new revision. Saving also brings back a template that was deleted or
    /// replaced.
    ///
    /// A name another live template holds is refused, unless `overwrite` is set: then that template
    /// is deleted in the same transaction, so there is never a moment with two templates of the name
    /// or with none.
    pub(crate) async fn save_template(
        &self,
        record: &TemplateRecord,
        expected_revision: Option<i64>,
        overwrite: bool,
        now: i64,
    ) -> Result<TemplateSaved, TemplateSaveError> {
        let key = crate::template_storage::title_key(&record.title);
        let transaction = self.connection.begin().await?;
        let holder = transaction
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT id FROM templates WHERE title_key = ? AND deleted_at IS NULL AND id <> ?",
                [key.clone().into(), record.id.clone().into()],
            ))
            .await?
            .map(|row| row.try_get::<String>("", "id"))
            .transpose()?;
        let mut saved = TemplateSaved::default();
        if let Some(holder) = holder {
            if !overwrite {
                return Err(TemplateSaveError::TitleTaken { holder });
            }
            transaction
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::Sqlite,
                    "UPDATE templates SET deleted_at = ? WHERE id = ?",
                    [now.into(), holder.clone().into()],
                ))
                .await?;
            saved.replaced = Some(holder);
        }
        match expected_revision {
            None => {
                saved.revision = 1;
                transaction
                    .execute_raw(Statement::from_sql_and_values(
                        DbBackend::Sqlite,
                        format!("INSERT INTO templates ({COLUMNS}) VALUES (?, 1, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)"),
                        [
                            record.id.clone().into(),
                            record.format_version.into(),
                            record.title.clone().into(),
                            key.into(),
                            record.description.clone().into(),
                            record.author.clone().into(),
                            record.page_size.clone().into(),
                            record.orientation.clone().into(),
                            record.file_hash.clone().into(),
                            record.thumbnail.clone().into(),
                            now.into(),
                            now.into(),
                        ],
                    ))
                    .await?;
            }
            Some(expected) => {
                saved.revision = expected + 1;
                let result = transaction
                    .execute_raw(Statement::from_sql_and_values(
                        DbBackend::Sqlite,
                        "UPDATE templates SET revision = revision + 1, format_version = ?, title = ?, title_key = ?, description = ?, author = ?, page_size = ?, orientation = ?, file_hash = ?, thumbnail = ?, updated_at = ?, deleted_at = NULL WHERE id = ? AND revision = ?",
                        [
                            record.format_version.into(),
                            record.title.clone().into(),
                            key.into(),
                            record.description.clone().into(),
                            record.author.clone().into(),
                            record.page_size.clone().into(),
                            record.orientation.clone().into(),
                            record.file_hash.clone().into(),
                            record.thumbnail.clone().into(),
                            now.into(),
                            record.id.clone().into(),
                            expected.into(),
                        ],
                    ))
                    .await?;
                if result.rows_affected() != 1 {
                    let exists = transaction
                        .query_one_raw(Statement::from_sql_and_values(
                            DbBackend::Sqlite,
                            "SELECT 1 AS present FROM templates WHERE id = ?",
                            [record.id.clone().into()],
                        ))
                        .await?
                        .is_some();
                    return Err(if exists { TemplateSaveError::Stale } else { TemplateSaveError::Missing });
                }
            }
        }
        transaction.commit().await?;
        Ok(saved)
    }

    /// Deletes a template: it leaves the list and its name is free, and its row stays until purged.
    pub(crate) async fn delete_template(&self, id: &str, now: i64) -> Result<bool, String> {
        let result = self
            .connection
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE templates SET deleted_at = ? WHERE id = ? AND deleted_at IS NULL",
                [now.into(), id.into()],
            ))
            .await
            .map_err(|error| error.to_string())?;
        Ok(result.rows_affected() == 1)
    }

    /// Removes the rows of templates deleted more than the retention period ago, except those
    /// in `keep` (which have an editor open), and returns their ids so the files can go too.
    pub(crate) async fn purge_templates(&self, now: i64, keep: &HashSet<String>) -> Result<Vec<String>, String> {
        let cutoff = now.checked_sub(DELETED_RETENTION_SECONDS).ok_or("Retention cutoff overflow")?;
        let rows = self
            .connection
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT id FROM templates WHERE deleted_at IS NOT NULL AND deleted_at < ?",
                [cutoff.into()],
            ))
            .await
            .map_err(|error| error.to_string())?;
        let mut purged = Vec::new();
        for row in rows {
            let id: String = row.try_get("", "id").map_err(|error| error.to_string())?;
            if keep.contains(&id) {
                continue;
            }
            self.connection
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::Sqlite,
                    "DELETE FROM templates WHERE id = ? AND deleted_at IS NOT NULL",
                    [id.clone().into()],
                ))
                .await
                .map_err(|error| error.to_string())?;
            purged.push(id);
        }
        Ok(purged)
    }

    /// The ids of every template that has a row, deleted or not, for finding files without one.
    pub(crate) async fn template_ids(&self) -> Result<HashSet<String>, String> {
        self.connection
            .query_all_raw(Statement::from_string(DbBackend::Sqlite, "SELECT id FROM templates"))
            .await
            .map_err(|error| error.to_string())?
            .iter()
            .map(|row| row.try_get::<String>("", "id").map_err(|error| error.to_string()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, title: &str) -> TemplateRecord {
        TemplateRecord {
            id: id.into(),
            revision: 1,
            format_version: 1,
            title: title.into(),
            title_key: String::new(),
            description: "About".into(),
            author: Some("Jane".into()),
            page_size: "Letter".into(),
            orientation: Some("portrait".into()),
            file_hash: "BLAKE3:00".into(),
            thumbnail: Some(vec![1, 2, 3]),
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
        }
    }

    async fn open(name: &str) -> (ApplicationDatabase, std::path::PathBuf) {
        let directory = std::env::temp_dir().join(format!("akhsia-templates-db-{name}-{}", uuid::Uuid::new_v4()));
        (ApplicationDatabase::open(&directory).await.unwrap(), directory)
    }

    fn run<F: std::future::Future>(future: F) -> F::Output {
        relm4::tokio::runtime::Runtime::new().unwrap().block_on(future)
    }

    /// A new template is listed by its name, and keeps what was saved with it.
    #[test]
    fn saved_templates_are_listed_in_name_order() {
        run(async {
            let (database, directory) = open("list").await;
            database.save_template(&record("b", "Statement"), None, false, 100).await.unwrap();
            let saved = database.save_template(&record("a", "invoice"), None, false, 101).await.unwrap();
            assert_eq!(saved, TemplateSaved { revision: 1, replaced: None });
            let listed = database.live_templates().await.unwrap();
            assert_eq!(listed.iter().map(|template| template.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
            assert_eq!(listed[0].title, "invoice", "the title is kept as typed");
            assert_eq!(listed[0].title_key, crate::template_storage::title_key("invoice"));
            assert_eq!((listed[0].created_at, listed[0].updated_at), (101, 101));
            assert_eq!(listed[0].thumbnail.as_deref(), Some(&[1u8, 2, 3][..]));
            assert_eq!(listed[0].orientation.as_deref(), Some("portrait"));
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// A name is its exact text, and belongs to one live template: names that differ in case or
    /// spacing are different names.
    #[test]
    fn a_name_belongs_to_one_live_template() {
        run(async {
            let (database, directory) = open("names").await;
            database.save_template(&record("a", "Template 1"), None, false, 1).await.unwrap();
            let refused = database.save_template(&record("b", "Template 1"), None, false, 2).await;
            assert_eq!(refused, Err(TemplateSaveError::TitleTaken { holder: "a".into() }));
            assert_eq!(database.live_templates().await.unwrap().len(), 1, "nothing was added");
            for (id, other) in [("c", "template 1"), ("d", "TemPlate 1"), ("e", "TEMPLATE 1"), ("f", "Template  1"), ("g", "Template 1 ")] {
                database.save_template(&record(id, other), None, false, 3).await.expect(other);
            }
            assert_eq!(database.live_templates().await.unwrap().len(), 6, "all of them are templates");
            assert_eq!(database.title_holder("Template 1", None).await.unwrap().as_deref(), Some("a"));
            assert_eq!(database.title_holder("template 1", None).await.unwrap().as_deref(), Some("c"));
            assert_eq!(database.title_holder("Template 1", Some("a")).await.unwrap(), None, "its own name is free to it");
            assert_eq!(database.title_holder("Template 9", None).await.unwrap(), None);
            // The database itself refuses a second live template, whatever the code before it did.
            let direct = database
                .connection
                .execute_unprepared(&format!("INSERT INTO templates(id,revision,format_version,title,title_key,page_size,file_hash,created_at,updated_at) VALUES ('z',1,1,'x','{}','Letter','h',0,0)", crate::template_storage::title_key("Template 1")))
                .await;
            assert!(direct.is_err(), "the unique index holds");
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// Saving counts revisions, and a stale save is refused.
    #[test]
    fn each_save_counts_a_revision_and_a_stale_one_is_refused() {
        run(async {
            let (database, directory) = open("revisions").await;
            database.save_template(&record("a", "Invoice"), None, false, 10).await.unwrap();
            let mut changed = record("a", "Invoice");
            changed.description = "Changed".into();
            let saved = database.save_template(&changed, Some(1), false, 20).await.unwrap();
            assert_eq!(saved.revision, 2);
            let row = database.template_record("a").await.unwrap().unwrap();
            assert_eq!((row.revision, row.created_at, row.updated_at), (2, 10, 20), "creation time is kept");
            assert_eq!(row.description, "Changed");
            assert_eq!(database.save_template(&changed, Some(1), false, 30).await, Err(TemplateSaveError::Stale));
            assert_eq!(
                database.save_template(&record("gone", "Other"), Some(1), false, 30).await,
                Err(TemplateSaveError::Missing)
            );
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// Renaming to a name another template has needs the overwrite, which deletes that template
    /// and moves the name in one step. Its editor can then save it back, which swaps them again.
    #[test]
    fn overwriting_replaces_the_holder_and_the_two_can_swap_back() {
        run(async {
            let (database, directory) = open("overwrite").await;
            database.save_template(&record("a", "Invoice"), None, false, 1).await.unwrap();
            database.save_template(&record("b", "Draft"), None, false, 2).await.unwrap();

            // B is saved as "Invoice".
            let mut b = record("b", "Invoice");
            assert_eq!(
                database.save_template(&b, Some(1), false, 3).await,
                Err(TemplateSaveError::TitleTaken { holder: "a".into() })
            );
            let saved = database.save_template(&b, Some(1), true, 3).await.unwrap();
            assert_eq!(saved.replaced.as_deref(), Some("a"));
            let live = database.live_templates().await.unwrap();
            assert_eq!(live.iter().map(|t| (t.id.as_str(), t.title.as_str())).collect::<Vec<_>>(), [("b", "Invoice")]);
            let a = database.template_record("a").await.unwrap().unwrap();
            assert_eq!((a.deleted_at, a.title.as_str(), a.revision), (Some(3), "Invoice", 1), "A keeps its row and title");

            // A's editor, still open, saves under its own name: that is an overwrite of B.
            let a_again = record("a", "Invoice");
            assert!(matches!(
                database.save_template(&a_again, Some(1), false, 4).await,
                Err(TemplateSaveError::TitleTaken { .. })
            ));
            let saved = database.save_template(&a_again, Some(1), true, 4).await.unwrap();
            assert_eq!((saved.replaced.as_deref(), saved.revision), (Some("b"), 2));
            let live = database.live_templates().await.unwrap();
            assert_eq!(live.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a"], "A is live again");

            // Saving under a different name brings a replaced template back without replacing anything.
            b = record("b", "Invoice v2");
            let saved = database.save_template(&b, Some(2), false, 5).await.unwrap();
            assert_eq!(saved.replaced, None);
            assert_eq!(database.live_templates().await.unwrap().len(), 2);
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// A deleted template is hidden and its name is free, and is purged only after the retention
    /// period and never while an editor has it open.
    #[test]
    fn deleted_templates_are_purged_after_thirty_days_unless_open() {
        run(async {
            let (database, directory) = open("purge").await;
            database.save_template(&record("a", "One"), None, false, 1).await.unwrap();
            database.save_template(&record("b", "Two"), None, false, 1).await.unwrap();
            database.save_template(&record("c", "Three"), None, false, 1).await.unwrap();
            assert!(database.delete_template("a", 1000).await.unwrap());
            assert!(database.delete_template("b", 1000).await.unwrap());
            assert!(!database.delete_template("a", 1001).await.unwrap(), "already deleted");
            assert_eq!(database.live_templates().await.unwrap().len(), 1);
            database.save_template(&record("d", "One"), None, false, 1002).await.expect("the name is free");

            let early = 1000 + DELETED_RETENTION_SECONDS - 1;
            assert!(database.purge_templates(early, &HashSet::new()).await.unwrap().is_empty(), "not yet");
            let late = 1000 + DELETED_RETENTION_SECONDS + 1;
            let keep: HashSet<String> = ["b".to_string()].into();
            assert_eq!(database.purge_templates(late, &keep).await.unwrap(), ["a"], "b has an editor open");
            assert!(database.template_record("a").await.unwrap().is_none());
            assert!(database.template_record("b").await.unwrap().is_some());
            assert_eq!(database.purge_templates(late, &HashSet::new()).await.unwrap(), ["b"]);
            assert_eq!(database.template_ids().await.unwrap().len(), 2, "c and d remain");
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }
}
