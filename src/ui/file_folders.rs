//! The folders that the windows for choosing a file start in.
//!
//! A window starts in the folder that was last used for the same kind of file, or in the home folder when there is none
//! or it can no longer be opened. The main window owns the preferences file, so it saves the folders for the others.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::app_settings::{FileSettings, openable_directory, remembered_dir_or_home};

/// The kinds of files with a remembered folder that windows other than the main window ask for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FileKind {
    /// Exported connections, for both importing and exporting.
    Connection,
    /// Pictures added to a report.
    Picture,
    /// SQLite databases.
    Database,
}

impl FileKind {
    /// The preference key that the folder is saved under.
    fn key(self) -> &'static str {
        match self {
            Self::Connection => "files.last_connection_dir",
            Self::Picture => "files.last_picture_dir",
            Self::Database => "files.last_database_dir",
        }
    }

    fn folder(self, files: &mut FileSettings) -> &mut Option<String> {
        match self {
            Self::Connection => &mut files.last_connection_dir,
            Self::Picture => &mut files.last_picture_dir,
            Self::Database => &mut files.last_database_dir,
        }
    }
}

type Save = Rc<dyn Fn(&'static str, PathBuf)>;

thread_local! {
    static FOLDERS: RefCell<(FileSettings, Option<Save>)> = RefCell::default();
}

/// Sets the folders remembered from earlier runs, and what saves a new one: it gets the preference key and the file.
pub(crate) fn install(files: FileSettings, save: impl Fn(&'static str, PathBuf) + 'static) {
    FOLDERS.replace((files, Some(Rc::new(save))));
}

/// The folder that a window for this kind of file starts in.
pub(crate) fn start_folder(kind: FileKind) -> Option<PathBuf> {
    FOLDERS.with_borrow_mut(|(files, _)| remembered_dir_or_home(kind.folder(files).as_deref()))
}

/// Remembers the folder of a file that was read or written.
pub(crate) fn remember(kind: FileKind, file: &Path) {
    let Some(folder) = file.parent().and_then(openable_directory) else { return };
    let save = FOLDERS.with_borrow_mut(|(files, save)| {
        *kind.folder(files) = Some(folder.to_string_lossy().into_owned());
        save.clone()
    });
    if let Some(save) = save {
        save(kind.key(), file.to_path_buf());
    }
}

/// Lets a file window start in a folder.
pub(crate) fn start_in(dialog: &gtk::FileChooserDialog, folder: Option<&Path>) {
    let Some(folder) = folder else { return };
    if let Err(error) = dialog.set_current_folder(Some(&gtk::gio::File::for_path(folder))) {
        eprintln!("Unable to set file chooser folder to {}: {error}", folder.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_file_keeps_its_own_folder() {
        let folder = std::env::temp_dir().join(format!("akhsia-folders-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let saved: Rc<RefCell<Vec<(&'static str, PathBuf)>>> = Rc::default();
        install(FileSettings::default(), {
            let saved = saved.clone();
            move |key, file| saved.borrow_mut().push((key, file))
        });
        let home = remembered_dir_or_home(None);
        assert_eq!(start_folder(FileKind::Connection), home);

        let file = folder.join("sales.akc");
        remember(FileKind::Connection, &file);
        assert_eq!(start_folder(FileKind::Connection), Some(folder.clone()));
        assert_eq!(start_folder(FileKind::Picture), home);
        assert_eq!(start_folder(FileKind::Database), home);
        assert_eq!(*saved.borrow(), [("files.last_connection_dir", file)]);

        // The folder has gone: home again, and a file in it changes nothing.
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(start_folder(FileKind::Connection), home);
        remember(FileKind::Picture, &folder.join("logo.png"));
        assert_eq!(saved.borrow().len(), 1);
    }

    #[test]
    fn the_keys_belong_to_the_folders() {
        let folder = std::env::temp_dir().join(format!("akhsia-keys-{}", uuid::Uuid::new_v4()));
        let mut store = crate::app_settings::PreferenceStore::open_at(folder.join("preferences.json")).unwrap();
        for kind in [FileKind::Connection, FileKind::Picture, FileKind::Database] {
            assert!(store.has(kind.key()));
            let value = Some(format!("/{kind:?}"));
            store.set(kind.key(), crate::app_settings::PreferenceValue::OptionalString(value.clone())).unwrap();
            let reloaded = crate::app_settings::PreferenceStore::open_at(folder.join("preferences.json")).unwrap();
            assert_eq!(*kind.folder(&mut reloaded.settings().files.clone()), value);
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
