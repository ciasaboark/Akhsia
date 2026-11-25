//! Keeping the thumbnails of the report files up to date in the shared thumbnail cache, so that file managers can
//! show them.
//!
//! Which thumbnail a file manager shows is up to it: it may run the `akhsia-thumbnailer` program, as a file manager
//! that can run it does, or it may use what is in `~/.cache/thumbnails`. The program cannot always be run: GNOME Files
//! runs thumbnailers in a sandbox that cannot see a program outside `/usr`, which is where an AppImage cannot be. So
//! Akhsia also writes the thumbnails of the reports it opens and saves into the cache, following the freedesktop
//! thumbnail specification, where a file manager that follows it finds them.
//!
//! The thumbnails are written on a worker thread, in the order they were asked for. This only does anything on
//! Linux.

use std::path::Path;

/// Writes the thumbnails of a report from the preview saved in its file, as when the file was just opened.
pub(crate) fn update_from_file(path: &Path) {
    #[cfg(target_os = "linux")]
    linux::enqueue(linux::Source::SavedPreview(path.to_path_buf()));
    #[cfg(not(target_os = "linux"))]
    let _ = path;
}

/// Writes the thumbnails of a report from a PNG picture of it, such as the preview that was just captured of how it
/// looks now, or the one that was saved in its file.
pub(crate) fn update_from_png(path: &Path, png: Vec<u8>) {
    #[cfg(target_os = "linux")]
    linux::enqueue(linux::Source::Png(path.to_path_buf(), png));
    #[cfg(not(target_os = "linux"))]
    let _ = (path, png);
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::hash_map::DefaultHasher;
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;
    use std::sync::mpsc::{Sender, channel};
    use std::time::UNIX_EPOCH;

    use image::DynamicImage;
    use relm4::gtk::gio::prelude::FileExt;
    use relm4::gtk::{gio, glib};

    use crate::thumbnail;

    /// The thumbnail sizes that are written, as the cache's folder for each and the pixels on a side.
    const SIZES: [(&str, u32); 2] = [("normal", 128), ("large", 256)];

    /// Where the picture of a report comes from.
    pub(super) enum Source {
        /// The preview that is saved in the report file.
        SavedPreview(PathBuf),
        /// A PNG picture that was handed over.
        Png(PathBuf, Vec<u8>),
    }

    /// Queues work for the thread that writes the thumbnails, which is started when the first is queued.
    pub(super) fn enqueue(source: Source) {
        static WORKER: OnceLock<Option<Sender<Source>>> = OnceLock::new();
        let worker = WORKER.get_or_init(|| {
            let (sender, receiver) = channel::<Source>();
            std::thread::Builder::new()
                .name(String::from("thumbnail-cache"))
                .spawn(move || {
                    let root = cache_root();
                    // What was written for each file, so that the same picture is not written again.
                    let mut written: HashMap<PathBuf, u64> = HashMap::new();
                    while let Ok(source) = receiver.recv() {
                        if let Err(error) = write_for(&root, source, &mut written) {
                            log::warn!("A thumbnail could not be written: {error}");
                        }
                    }
                })
                .ok()
                .map(|_| sender)
        });
        if let Some(worker) = worker {
            let _ = worker.send(source);
        }
    }

    /// The folder that holds the thumbnails, `thumbnails` in the user's cache folder.
    pub(super) fn cache_root() -> PathBuf {
        glib::user_cache_dir().join("thumbnails")
    }

    /// Writes the thumbnails for one report, unless they are as they were.
    fn write_for(root: &Path, source: Source, written: &mut HashMap<PathBuf, u64>) -> Result<(), String> {
        let (path, picture, fingerprint) = match source {
            Source::SavedPreview(path) => {
                let picture = thumbnail::preview_image(&path).map_err(|error| error.to_string())?;
                let fingerprint = fingerprint_of(picture.as_bytes());
                (path, picture, fingerprint)
            }
            Source::Png(path, png) => {
                let picture = thumbnail::decode_png(&png).map_err(|error| error.to_string())?;
                // A report that shows nothing yet, as one does while its data is on the way, is not a picture of it,
                // and must not replace a thumbnail that was made from a better one.
                if is_blank(&picture) {
                    return Ok(());
                }
                let fingerprint = fingerprint_of(&png);
                (path, picture, fingerprint)
            }
        };
        // A new modification time is a new thumbnail, even of the same picture.
        let modified = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        let mtime = mtime_seconds(&modified).ok_or("the file has no modification time")?;
        let key = fingerprint ^ mtime.rotate_left(17);
        if written.get(&path) == Some(&key) {
            return Ok(());
        }
        store(root, &path, &picture)?;
        written.insert(path, key);
        Ok(())
    }

    /// Whether a picture is of one colour all over.
    pub(super) fn is_blank(picture: &DynamicImage) -> bool {
        let rgba = picture.to_rgba8();
        let mut pixels = rgba.pixels();
        pixels.next().is_none_or(|first| pixels.all(|pixel| pixel == first))
    }

    fn fingerprint_of(bytes: &[u8]) -> u64 {
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        hasher.finish()
    }

    /// The modification time of a file in seconds, which the specification stores with a thumbnail.
    fn mtime_seconds(metadata: &std::fs::Metadata) -> Option<u64> {
        metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|since| since.as_secs())
    }

    /// The address of a file as a file manager writes it, which names the file's thumbnail.
    pub(super) fn file_uri(path: &Path) -> String {
        gio::File::for_path(path).uri().to_string()
    }

    /// The name of the thumbnail of the file at an address: the MD5 sum of the address, in hexadecimal.
    pub(super) fn thumbnail_name(uri: &str) -> String {
        format!("{}.png", glib::compute_checksum_for_string(glib::ChecksumType::Md5, uri).unwrap_or_default())
    }

    /// Writes the thumbnails of every size for the file at `path`, from `picture`.
    pub(super) fn store(root: &Path, path: &Path, picture: &DynamicImage) -> Result<(), String> {
        let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
        let mtime = mtime_seconds(&metadata).ok_or("the file has no modification time")?;
        let uri = file_uri(path);
        for (folder, size) in SIZES {
            let scaled = thumbnail::fit(picture, size);
            let encoded = encode(&scaled, &uri, mtime, metadata.len())?;
            write_atomically(&root.join(folder), &thumbnail_name(&uri), &encoded)?;
        }
        Ok(())
    }

    /// Encodes a thumbnail as a PNG that says which file it is of and when that file was changed.
    pub(super) fn encode(picture: &DynamicImage, uri: &str, mtime: u64, file_size: u64) -> Result<Vec<u8>, String> {
        let rgba = picture.to_rgba8();
        let (width, height) = rgba.dimensions();
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            for (key, value) in [
                ("Thumb::URI", uri.to_string()),
                ("Thumb::MTime", mtime.to_string()),
                ("Thumb::Size", file_size.to_string()),
                ("Software", String::from("Akhsia")),
            ] {
                encoder.add_text_chunk(key.to_string(), value).map_err(|error| error.to_string())?;
            }
            let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
            writer.write_image_data(rgba.as_raw()).map_err(|error| error.to_string())?;
        }
        Ok(out)
    }

    /// Writes a file so that a reader never sees half of it: into a new file that only the user can read, which is then
    /// moved to its place.
    fn write_atomically(folder: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(|error| error.to_string())?;
        let temporary = folder.join(format!("{name}.{}.tmp", std::process::id()));
        let result = (|| {
            let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&temporary)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            std::fs::rename(&temporary, folder.join(name))
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result.map_err(|error| error.to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use image::GenericImageView;
        use std::os::unix::fs::PermissionsExt;

        fn scratch(name: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("akhsia-cache-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        fn picture(width: u32, height: u32) -> DynamicImage {
            DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(width, height, image::Rgba([10, 120, 200, 255])))
        }

        /// What the PNG file says about itself.
        fn read_back(path: &Path) -> (u32, u32, HashMap<String, String>) {
            let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
            let reader = decoder.read_info().unwrap();
            let info = reader.info();
            let text = info.uncompressed_latin1_text.iter().map(|chunk| (chunk.keyword.clone(), chunk.text.clone())).collect();
            (info.width, info.height, text)
        }

        #[test]
        fn a_file_is_named_by_the_address_a_file_manager_uses() {
            // Spaces are escaped and parentheses are not, as GIO writes an address.
            assert_eq!(file_uri(Path::new("/tmp/(MW) a.akh")), "file:///tmp/(MW)%20a.akh");
            assert_eq!(thumbnail_name("file:///home/user/report.akh"), "10cd5ce2b9eff7f9105e7c8e66a7dde0.png");
            assert_eq!(thumbnail_name("file:///tmp/(MW)%20a.akh"), "729ff9a34b88a6bdb154dd7e975359bf.png");
        }

        #[test]
        fn a_thumbnail_says_which_file_it_is_of_and_when_the_file_changed() {
            let bytes = encode(&picture(64, 32), "file:///tmp/a.akh", 1_700_000_000, 4321).unwrap();
            let dir = scratch("encode");
            let file = dir.join("t.png");
            std::fs::write(&file, &bytes).unwrap();
            let (width, height, text) = read_back(&file);
            assert_eq!((width, height), (64, 32));
            assert_eq!(text["Thumb::URI"], "file:///tmp/a.akh");
            assert_eq!(text["Thumb::MTime"], "1700000000");
            assert_eq!(text["Thumb::Size"], "4321");
            // Any PNG reader can use it.
            assert_eq!(image::load_from_memory(&bytes).unwrap().dimensions(), (64, 32));
            let _ = std::fs::remove_dir_all(dir);
        }

        #[test]
        fn both_sizes_are_written_with_the_right_name_and_the_files_modification_time() {
            let dir = scratch("store");
            let report = dir.join("My Report (1).akh");
            std::fs::write(&report, b"report").unwrap();
            let root = dir.join("thumbnails");
            store(&root, &report, &picture(256, 128)).unwrap();

            let name = thumbnail_name(&file_uri(&report));
            let mtime = mtime_seconds(&std::fs::metadata(&report).unwrap()).unwrap();
            let (width, height, text) = read_back(&root.join("normal").join(&name));
            assert_eq!((width, height), (128, 64), "the normal size fits in 128 pixels");
            assert_eq!(text["Thumb::URI"], file_uri(&report));
            assert_eq!(text["Thumb::MTime"], mtime.to_string());
            let (width, height, _) = read_back(&root.join("large").join(&name));
            assert_eq!((width, height), (256, 128), "the large size fits in 256 pixels");

            // Only the user may read them, and nothing is left over from writing.
            let file_mode = std::fs::metadata(root.join("normal").join(&name)).unwrap().permissions().mode() & 0o777;
            assert_eq!(file_mode, 0o600);
            let folder_mode = std::fs::metadata(root.join("normal")).unwrap().permissions().mode() & 0o777;
            assert_eq!(folder_mode, 0o700);
            for folder in ["normal", "large"] {
                let names: Vec<_> = std::fs::read_dir(root.join(folder)).unwrap().map(|entry| entry.unwrap().file_name()).collect();
                assert_eq!(names.len(), 1, "{names:?}");
            }

            // A new picture replaces the old one under the same name.
            store(&root, &report, &picture(100, 100)).unwrap();
            let (width, height, _) = read_back(&root.join("normal").join(&name));
            assert_eq!((width, height), (100, 100), "a small picture is not enlarged");
            let _ = std::fs::remove_dir_all(dir);
        }

        #[test]
        fn nothing_is_written_for_a_file_that_is_not_there() {
            let dir = scratch("missing");
            assert!(store(&dir.join("thumbnails"), &dir.join("gone.akh"), &picture(8, 8)).is_err());
            assert!(!dir.join("thumbnails").exists());
            let _ = std::fs::remove_dir_all(dir);
        }

        #[test]
        fn the_same_picture_is_not_written_twice_until_the_file_changes() {
            let dir = scratch("again");
            let report = dir.join("r.akh");
            std::fs::write(&report, b"one").unwrap();
            let root = dir.join("thumbnails");
            let mut png = Vec::new();
            let mut drawn = image::RgbaImage::from_pixel(40, 40, image::Rgba([255, 255, 255, 255]));
            drawn.put_pixel(5, 5, image::Rgba([0, 0, 0, 255]));
            DynamicImage::ImageRgba8(drawn).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
            let mut written = HashMap::new();
            write_for(&root, Source::Png(report.clone(), png.clone()), &mut written).unwrap();
            let name = thumbnail_name(&file_uri(&report));
            let target = root.join("normal").join(&name);
            assert!(target.exists());

            std::fs::remove_file(&target).unwrap();
            write_for(&root, Source::Png(report.clone(), png.clone()), &mut written).unwrap();
            assert!(!target.exists(), "the same picture of the same file is left alone");

            // The file was saved again: its modification time is new, and so is the thumbnail.
            let later = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
            std::fs::File::options().write(true).open(&report).unwrap().set_modified(later).unwrap();
            write_for(&root, Source::Png(report.clone(), png), &mut written).unwrap();
            assert!(target.exists());
            let _ = std::fs::remove_dir_all(dir);
        }

        #[test]
        fn a_blank_picture_does_not_replace_a_thumbnail() {
            assert!(is_blank(&picture(30, 20)));
            let mut spotted = image::RgbaImage::from_pixel(30, 20, image::Rgba([255, 255, 255, 255]));
            spotted.put_pixel(29, 19, image::Rgba([0, 0, 0, 255]));
            assert!(!is_blank(&DynamicImage::ImageRgba8(spotted)));

            let dir = scratch("blank");
            let report = dir.join("r.akh");
            std::fs::write(&report, b"x").unwrap();
            let root = dir.join("thumbnails");
            let encode_png = |picture: &DynamicImage| {
                let mut png = Vec::new();
                picture.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
                png
            };
            let mut written = HashMap::new();
            let mut good = image::RgbaImage::from_pixel(60, 40, image::Rgba([255, 255, 255, 255]));
            good.put_pixel(3, 3, image::Rgba([0, 0, 0, 255]));
            write_for(&root, Source::Png(report.clone(), encode_png(&DynamicImage::ImageRgba8(good))), &mut written).unwrap();
            let target = root.join("normal").join(thumbnail_name(&file_uri(&report)));
            let before = std::fs::read(&target).unwrap();
            write_for(&root, Source::Png(report.clone(), encode_png(&picture(60, 40))), &mut written).unwrap();
            assert_eq!(std::fs::read(&target).unwrap(), before, "the blank picture was left out");
            let _ = std::fs::remove_dir_all(dir);
        }

        #[test]
        fn the_saved_preview_of_a_report_file_becomes_its_thumbnail() {
            use crate::akh_wrapper::{RecoveryConfigV1, write_v1_akh};
            use base64::Engine as _;
            let dir = scratch("saved");
            let mut png = Vec::new();
            picture(256, 150).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
            let json = format!(
                r#"{{"format_version": 8, "report": {{}}, "preview": {{"mime_type": "image/png", "width": 256, "height": 150, "data_base64": "{}"}}}}"#,
                base64::engine::general_purpose::STANDARD.encode(&png)
            );
            let report = dir.join("r.akh");
            write_v1_akh(&report, json.as_bytes(), RecoveryConfigV1::default()).unwrap();
            let root = dir.join("thumbnails");
            write_for(&root, Source::SavedPreview(report.clone()), &mut HashMap::new()).unwrap();
            let (width, height, _) = read_back(&root.join("normal").join(thumbnail_name(&file_uri(&report))));
            assert_eq!((width, height), (128, 75));
            // A file with no usable preview is an error and writes nothing.
            let bare = dir.join("bare.akh");
            write_v1_akh(&bare, br#"{"format_version": 8, "report": {}}"#, RecoveryConfigV1::default()).unwrap();
            assert!(write_for(&root, Source::SavedPreview(bare.clone()), &mut HashMap::new()).is_err());
            assert!(!root.join("normal").join(thumbnail_name(&file_uri(&bare))).exists());
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
