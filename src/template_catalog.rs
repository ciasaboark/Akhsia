//! The user's templates as the rest of the app sees them: the catalog in the application database
//! and the `<id>.akt` files, kept in step.
//!
//! Saving writes the file beside its place, records it in the catalog in one transaction, and only
//! then puts the file in place, so a save the catalog refuses (for a name that is taken) changes
//! nothing. The methods block until the database answers: the application database is local and
//! quick, and the window code that uses them is not asynchronous.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use relm4::tokio::runtime::{Handle, Runtime};

use crate::application_database::templates::{TemplateRecord, TemplateSaveError};
use crate::application_services::SharedDatabase;
use crate::state::template::{AktFileV1, TemplateThumbnailV1};
use crate::template_storage::{
    TemplateEntry, TemplateSummary, catalog_thumbnail, copy_title, file_hash, page_description, read_template,
    stage_template, template_file_path, template_id_of,
};

thread_local! {
    /// The catalog the windows of this (the GTK) thread use.
    static CURRENT: RefCell<Option<TemplateCatalog>> = const { RefCell::new(None) };
}

/// Makes `catalog` the one the windows use. The application does this once, at startup.
pub(crate) fn install(catalog: TemplateCatalog) {
    CURRENT.with(|current| *current.borrow_mut() = Some(catalog));
}

/// The catalog the windows use.
pub(crate) fn current() -> Result<TemplateCatalog, String> {
    CURRENT
        .with(|current| current.borrow().clone())
        .ok_or_else(|| String::from("The template catalog is not available."))
}

/// What a save did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SavedTemplate {
    pub(crate) id: String,
    /// The revision the template has now.
    pub(crate) revision: i64,
    pub(crate) path: PathBuf,
    /// The template that had the name and was replaced by this save, if any.
    pub(crate) replaced: Option<String>,
}

/// A template read from its file, with what the catalog says about it.
#[derive(Clone, Debug)]
pub(crate) struct OpenedTemplate {
    pub(crate) file: AktFileV1,
    pub(crate) record: TemplateRecord,
}

#[derive(Clone)]
pub(crate) struct TemplateCatalog {
    database: SharedDatabase,
    runtime: Handle,
    directory: PathBuf,
    /// Keeps a runtime this catalog created for itself alive (tests).
    _owned_runtime: Option<Arc<Runtime>>,
}

fn now_seconds() -> i64 {
    crate::scheduler::manager::now()
}

impl TemplateCatalog {
    /// The catalog of the application database `database`, with the files in `directory`.
    pub(crate) fn new(database: SharedDatabase, runtime: Handle, directory: PathBuf) -> Self {
        Self { database, runtime, directory, _owned_runtime: None }
    }

    /// A catalog with a database of its own in `directory`, for tests.
    #[cfg(test)]
    pub(crate) fn for_test(directory: &std::path::Path) -> Self {
        let runtime = Arc::new(Runtime::new().expect("a runtime"));
        let database = runtime
            .block_on(crate::application_database::ApplicationDatabase::open(directory))
            .expect("a database");
        Self {
            database: Arc::new(relm4::tokio::sync::Mutex::new(database)),
            runtime: runtime.handle().clone(),
            directory: directory.join("templates"),
            _owned_runtime: Some(runtime),
        }
    }

    fn block<T>(&self, future: impl std::future::Future<Output = T>) -> T {
        self.runtime.block_on(future)
    }

    /// The folder of the template files.
    pub(crate) fn directory(&self) -> &std::path::Path {
        &self.directory
    }

    /// Where the file of a template is.
    pub(crate) fn path_of(&self, id: &str) -> PathBuf {
        template_file_path(&self.directory, id)
    }

    /// The id of the template at `path`, if it is a file of the catalog's folder.
    pub(crate) fn id_of(&self, path: &std::path::Path) -> Result<String, String> {
        template_id_of(path)
            .filter(|_| path.parent() == Some(self.directory.as_path()))
            .ok_or_else(|| String::from("This is not one of your templates."))
    }

    /// The live templates, by name.
    pub(crate) fn list(&self) -> Vec<TemplateEntry> {
        let records = self.block(async { self.database.lock().await.live_templates().await });
        match records {
            Ok(records) => records
                .iter()
                .map(|record| TemplateEntry {
                    id: record.id.clone(),
                    path: self.path_of(&record.id),
                    summary: Ok(TemplateSummary::of(record)),
                })
                .collect(),
            Err(message) => {
                log::error!("The template list could not be read: {message}");
                crate::crash_reporting::report("templates.list", "unreadable");
                Vec::new()
            }
        }
    }

    /// The titles of the live templates.
    pub(crate) fn titles(&self) -> Vec<String> {
        self.block(async { self.database.lock().await.live_templates().await })
            .map(|records| records.into_iter().map(|record| record.title).collect())
            .unwrap_or_default()
    }

    /// The live template that has `title`, other than `except`.
    pub(crate) fn title_holder(&self, title: &str, except: Option<&str>) -> Option<String> {
        self.block(async { self.database.lock().await.title_holder(title, except).await }).ok().flatten()
    }

    /// The catalog's row of a template, live or deleted.
    pub(crate) fn record(&self, id: &str) -> Option<TemplateRecord> {
        self.block(async { self.database.lock().await.template_record(id).await }).ok().flatten()
    }

    /// Reads a template from its file. A file that has changed since it was saved (its hash is not
    /// the catalog's) is taken as it is, and the catalog is brought up to date with it.
    pub(crate) fn open(&self, id: &str) -> Result<OpenedTemplate, String> {
        let record = self.record(id).ok_or_else(|| String::from("This template no longer exists."))?;
        let path = self.path_of(id);
        if !path.exists() {
            return Err(String::from("The file of this template is missing."));
        }
        let file = read_template(&path)?;
        if file_hash(&path).is_ok_and(|hash| hash != record.file_hash) {
            if let Ok(saved) = self.record_changes(&record, &file) {
                return Ok(OpenedTemplate { file, record: TemplateRecord { revision: saved, ..record } });
            }
        }
        Ok(OpenedTemplate { file, record })
    }

    /// Brings the catalog's row up to date with a file that was changed outside the application.
    fn record_changes(&self, record: &TemplateRecord, file: &AktFileV1) -> Result<i64, String> {
        let path = self.path_of(&record.id);
        let updated = self.record_of(&record.id, file, file_hash(&path)?);
        self.block(async {
            self.database.lock().await.save_template(&updated, Some(record.revision), false, now_seconds()).await
        })
        .map(|saved| saved.revision)
        .map_err(|error| error.to_string())
    }

    fn record_of(&self, id: &str, file: &AktFileV1, hash: String) -> TemplateRecord {
        let (page_size, orientation) = page_description(file);
        TemplateRecord {
            id: id.to_owned(),
            revision: 1,
            format_version: i64::from(file.format_version),
            title: file.template.title.clone(),
            title_key: String::new(),
            description: file.template.description.clone(),
            author: file.template.author.clone(),
            page_size,
            orientation,
            file_hash: hash,
            thumbnail: catalog_thumbnail(file),
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
        }
    }

    /// Saves a template. A new one has no `existing`; a saved one passes its id and the revision it
    /// was read at. A name that another live template holds is refused with
    /// [`TemplateSaveError::TitleTaken`] unless `overwrite` is set, which replaces that template.
    pub(crate) fn save(
        &self,
        existing: Option<(&str, i64)>,
        file: &AktFileV1,
        overwrite: bool,
    ) -> Result<SavedTemplate, TemplateSaveError> {
        let id = existing.map_or_else(|| uuid::Uuid::new_v4().to_string(), |(id, _)| id.to_owned());
        let now = now_seconds();
        let mut file = file.clone();
        let now_ms = u64::try_from(now).unwrap_or(0).saturating_mul(1000);
        file.template.updated_ms = now_ms;
        if file.template.created_ms == 0 {
            file.template.created_ms = now_ms;
        }
        let path = self.path_of(&id);
        let staged = stage_template(&path, &file).map_err(TemplateSaveError::Failed)?;
        let record = self.record_of(&id, &file, staged.hash.clone());
        let expected = existing.map(|(_, revision)| revision);
        let saved = self.block(async { self.database.lock().await.save_template(&record, expected, overwrite, now).await });
        match saved {
            Ok(saved) => {
                staged.commit().map_err(TemplateSaveError::Failed)?;
                Ok(SavedTemplate { id, revision: saved.revision, path, replaced: saved.replaced })
            }
            Err(error) => {
                staged.discard();
                Err(error)
            }
        }
    }

    /// Makes a copy of a template under a new name ("… (Copy 1)"), as a template made now.
    pub(crate) fn clone_template(&self, id: &str) -> Result<SavedTemplate, String> {
        let opened = self.open(id)?;
        let mut file = opened.file;
        file.template.title = copy_title(&file.template.title, &self.titles());
        file.template.created_ms = 0;
        self.save(None, &file, false).map_err(|error| error.to_string())
    }

    /// Deletes a template: it leaves the list at once, and its file goes when it is purged.
    pub(crate) fn delete(&self, id: &str) -> Result<(), String> {
        self.block(async { self.database.lock().await.delete_template(id, now_seconds()).await }).map(|_| ())
    }

    /// Removes the templates deleted long enough ago, except those with an editor open (`keep`),
    /// and the files of the template folder that the catalog does not know. Returns how many files
    /// were removed.
    pub(crate) fn purge(&self, keep: &HashSet<String>) -> Result<usize, String> {
        let purged = self.block(async { self.database.lock().await.purge_templates(now_seconds(), keep).await })?;
        let mut removed = 0;
        for id in &purged {
            if std::fs::remove_file(self.path_of(id)).is_ok() {
                removed += 1;
            }
        }
        // A file named for a template, that the catalog has no row for, is left over from a save
        // that did not finish. Any other file is not ours and stays.
        let known = self.block(async { self.database.lock().await.template_ids().await })?;
        if let Ok(entries) = std::fs::read_dir(&self.directory) {
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if let Some(id) = template_id_of(&path) {
                    if !known.contains(&id) && !keep.contains(&id) && path.is_file() && std::fs::remove_file(&path).is_ok() {
                        removed += 1;
                    }
                }
            }
        }
        Ok(removed)
    }
}

/// The larger thumbnail kept in a template's file, which can be read when it is wanted.
pub(crate) fn read_large_thumbnail(path: &std::path::Path) -> Option<TemplateThumbnailV1> {
    read_template(path).ok()?.thumbnail
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::template_storage::tests::{temp_dir, template};
    use sea_orm::ConnectionTrait;

    /// A catalog on a fresh folder; install it for the windows with [`install`].
    pub(crate) fn catalog(name: &str) -> (TemplateCatalog, PathBuf) {
        let dir = temp_dir(name);
        (TemplateCatalog::for_test(&dir), dir)
    }

    #[test]
    fn a_saved_template_is_listed_opened_and_counted() {
        let (catalog, dir) = catalog("save");
        let first = catalog.save(None, &template("Quarterly Sales", 0, 0), false).expect("saved");
        assert_eq!(first.revision, 1);
        assert!(first.path.is_file() && first.path == catalog.path_of(&first.id));
        assert_eq!(catalog.id_of(&first.path), Ok(first.id.clone()));

        let listed = catalog.list();
        assert_eq!(listed.len(), 1);
        let summary = listed[0].summary.as_ref().unwrap();
        assert_eq!((summary.title.as_str(), summary.page_size.as_str()), ("Quarterly Sales", "Letter"));
        assert_eq!(summary.orientation.as_deref(), Some("portrait"));
        assert!(summary.created_ms > 0 && summary.created_ms == summary.updated_ms);

        let opened = catalog.open(&first.id).expect("opened");
        assert_eq!(opened.file.template.title, "Quarterly Sales");
        assert_eq!(opened.record.revision, 1);
        assert_eq!(opened.file.template.updated_ms / 1000, u64::try_from(opened.record.updated_at).unwrap());

        let mut changed = opened.file.clone();
        changed.template.description = String::from("Changed");
        let second = catalog.save(Some((&first.id, 1)), &changed, false).expect("saved again");
        assert_eq!((second.id.as_str(), second.revision), (first.id.as_str(), 2));
        assert_eq!(catalog.record(&first.id).unwrap().description, "Changed");
        assert_eq!(catalog.save(Some((&first.id, 1)), &changed, false), Err(TemplateSaveError::Stale));
        assert_eq!(std::fs::read_dir(catalog.directory()).unwrap().count(), 1, "no temporary file left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A name another template has is refused without touching anything, and is overwritten on request.
    #[test]
    fn a_taken_name_is_refused_and_the_overwrite_replaces_that_template() {
        let (catalog, dir) = catalog("taken");
        let invoice = catalog.save(None, &template("Invoice", 0, 0), false).unwrap();
        let draft = catalog.save(None, &template("Draft", 0, 0), false).unwrap();
        let before = std::fs::read(&draft.path).unwrap();

        let mut renamed = catalog.open(&draft.id).unwrap().file;
        renamed.template.title = String::from("Invoice");
        assert_eq!(
            catalog.save(Some((&draft.id, 1)), &renamed, false),
            Err(TemplateSaveError::TitleTaken { holder: invoice.id.clone() })
        );
        assert_eq!(std::fs::read(&draft.path).unwrap(), before, "a refused save changes no file");
        assert_eq!(catalog.record(&draft.id).unwrap().revision, 1);
        assert_eq!(std::fs::read_dir(catalog.directory()).unwrap().count(), 2, "and leaves no temporary file");

        let saved = catalog.save(Some((&draft.id, 1)), &renamed, true).expect("overwritten");
        assert_eq!(saved.replaced.as_deref(), Some(invoice.id.as_str()));
        let listed: Vec<_> = catalog.list().into_iter().map(|entry| entry.id).collect();
        assert_eq!(listed, [draft.id.clone()]);
        assert!(invoice.path.is_file(), "the replaced template keeps its file until it is purged");
        assert!(catalog.record(&invoice.id).unwrap().deleted_at.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cloning_makes_a_new_template_and_leaves_the_original_alone() {
        let (catalog, dir) = catalog("clone");
        let original = catalog.save(None, &template("Invoice", 0, 0), false).unwrap();
        let first = catalog.clone_template(&original.id).expect("cloned");
        let second = catalog.clone_template(&original.id).expect("cloned again");
        let third = catalog.clone_template(&first.id).expect("a copy of a copy");
        let title = |id: &str| catalog.record(id).unwrap().title;
        assert_eq!(title(&first.id), "Invoice (Copy 1)");
        assert_eq!(title(&second.id), "Invoice (Copy 2)");
        assert_eq!(title(&third.id), "Invoice (Copy 3)");
        assert_eq!(title(&original.id), "Invoice");
        assert_eq!(catalog.list().len(), 4);
        assert_ne!(first.id, original.id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_changed_outside_is_read_as_it_is_and_the_catalog_follows() {
        let (catalog, dir) = catalog("outside");
        let saved = catalog.save(None, &template("Invoice", 0, 0), false).unwrap();
        // Someone replaces the file with another template's content.
        let mut other = template("Invoice", 1, 1);
        other.template.description = String::from("Edited elsewhere");
        stage_template(&saved.path, &other).unwrap().commit().unwrap();
        let opened = catalog.open(&saved.id).expect("opened");
        assert_eq!(opened.file.template.description, "Edited elsewhere");
        let record = catalog.record(&saved.id).unwrap();
        assert_eq!(record.description, "Edited elsewhere", "the catalog follows the file");
        assert_eq!(record.file_hash, file_hash(&saved.path).unwrap());
        assert_eq!(record.revision, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_file_is_reported_when_the_template_is_opened() {
        let (catalog, dir) = catalog("missing");
        let saved = catalog.save(None, &template("Invoice", 0, 0), false).unwrap();
        std::fs::remove_file(&saved.path).unwrap();
        assert_eq!(catalog.open(&saved.id).unwrap_err(), "The file of this template is missing.");
        assert_eq!(catalog.open("nothing").unwrap_err(), "This template no longer exists.");
        assert_eq!(catalog.list().len(), 1, "the template stays in the list");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleted_templates_leave_the_list_and_are_purged_with_their_files() {
        let (catalog, dir) = catalog("purge");
        let gone = catalog.save(None, &template("Gone", 0, 0), false).unwrap();
        let open = catalog.save(None, &template("Open", 0, 0), false).unwrap();
        let kept = catalog.save(None, &template("Kept", 0, 0), false).unwrap();
        catalog.delete(&gone.id).unwrap();
        catalog.delete(&open.id).unwrap();
        assert_eq!(catalog.list().len(), 1);
        // Nothing is old enough yet.
        assert_eq!(catalog.purge(&HashSet::new()).unwrap(), 0);
        assert!(gone.path.is_file() && open.path.is_file());

        // Age the deleted templates past the retention period.
        let long_ago = now_seconds() - crate::application_database::templates::DELETED_RETENTION_SECONDS - 10;
        catalog
            .block(async {
                catalog
                    .database
                    .lock()
                    .await
                    .connection()
                    .execute_unprepared(&format!("UPDATE templates SET deleted_at = {long_ago} WHERE deleted_at IS NOT NULL"))
                    .await
            })
            .unwrap();
        // A file the catalog does not know, a file that is not named for a template, and an old title-named one.
        let orphan = catalog.path_of(&uuid::Uuid::new_v4().to_string());
        std::fs::copy(&kept.path, &orphan).unwrap();
        let old = catalog.directory().join("invoice-3f9a1c2b.akt");
        std::fs::write(&old, b"an old template").unwrap();
        let notes = catalog.directory().join("notes.txt");
        std::fs::write(&notes, b"mine").unwrap();

        let keep: HashSet<String> = [open.id.clone()].into();
        assert_eq!(catalog.purge(&keep).unwrap(), 2, "the deleted template and the orphan");
        assert!(!gone.path.exists() && !orphan.exists());
        assert!(open.path.is_file(), "an open template is kept");
        assert!(kept.path.is_file() && old.is_file() && notes.is_file(), "nothing else is touched");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
