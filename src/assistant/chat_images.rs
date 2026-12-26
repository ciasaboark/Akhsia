//! Images that the user attaches to the chat.
//!
//! Each image is kept as a PNG with a small record beside it, in a folder of the app's data, so that the assistant can
//! look at it again while the conversation lasts. An image is deleted once it is older than [`RETENTION_MS`], or when
//! the conversation it was attached to ends. Ids are checked as UUIDs before any path is made from them, because the
//! model supplies them.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// How long an attached image is kept: a day.
pub(crate) const RETENTION_MS: i64 = 24 * 60 * 60 * 1000;
/// The most that one image may be, once it is a PNG. The same limit as a copy stored in a report.
pub(crate) const MAX_BYTES: usize = crate::image_support::MAX_COPY_BYTES;
/// The most images that one message may carry.
pub(crate) const MAX_PER_MESSAGE: usize = 4;
/// The most that a file may be when it is picked, before it is decoded.
pub(crate) const MAX_SOURCE_BYTES: usize = 20 * 1024 * 1024;

/// What is known about an attached image, apart from its pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChatImage {
    pub(crate) id: String,
    /// The conversation it was attached to.
    pub(crate) conversation: String,
    /// The file name it had, or a name given when it was pasted.
    pub(crate) name: String,
    /// The hash of the file it came from, before it was made into a PNG. A pasted picture has no file, so its PNG is the source.
    #[serde(default)]
    pub(crate) source_file_hash: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) created_ms: i64,
}

/// The folder that holds the attached images.
#[derive(Clone, Debug)]
pub(crate) struct ChatImages {
    directory: PathBuf,
}

impl ChatImages {
    pub(crate) fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    /// The folder in the app's data directory.
    pub(crate) fn default_directory() -> Result<PathBuf, String> {
        crate::application_database::ApplicationDatabase::data_directory().map(|directory| directory.join("chat-images"))
    }

    /// Keeps a PNG attached to `conversation`, and returns what was kept. The image's name is only its last part.
    pub(crate) fn add(&self, conversation: &str, name: &str, source_file_hash: &str, png: &[u8], width: u32, height: u32, now_ms: i64) -> Result<ChatImage, String> {
        if png.len() > MAX_BYTES {
            return Err(String::from("The image is too large to attach."));
        }
        std::fs::create_dir_all(&self.directory).map_err(|error| error.to_string())?;
        let image = ChatImage {
            id: uuid::Uuid::new_v4().to_string(),
            conversation: conversation.to_owned(),
            name: short_name(name),
            source_file_hash: source_file_hash.to_owned(),
            width,
            height,
            created_ms: now_ms,
        };
        let (picture, record) = self.paths(&image.id)?;
        std::fs::write(&picture, png).map_err(|error| error.to_string())?;
        let json = serde_json::to_vec(&image).map_err(|error| error.to_string())?;
        std::fs::write(&record, json).map_err(|error| error.to_string())?;
        Ok(image)
    }

    /// What is known about an attached image that has not been deleted.
    pub(crate) fn info(&self, id: &str) -> Result<ChatImage, String> {
        let (_, record) = self.paths(id)?;
        let json = std::fs::read(&record).map_err(|_| String::from("There is no such image in this conversation."))?;
        serde_json::from_slice(&json).map_err(|_| String::from("The image record cannot be read."))
    }

    /// The PNG of an attached image that has not been deleted.
    pub(crate) fn png(&self, id: &str) -> Result<Vec<u8>, String> {
        let (picture, _) = self.paths(id)?;
        std::fs::read(&picture).map_err(|_| String::from("There is no such image in this conversation."))
    }

    /// Deletes the images that were attached before `cutoff_ms`, and any picture whose record has gone. Returns how many
    /// images were deleted.
    pub(crate) fn purge_before(&self, cutoff_ms: i64) -> usize {
        self.purge(|image| image.created_ms < cutoff_ms)
    }

    /// Deletes the images attached to one conversation, which has ended.
    pub(crate) fn purge_conversation(&self, conversation: &str) -> usize {
        self.purge(|image| image.conversation == conversation)
    }

    fn purge(&self, gone: impl Fn(&ChatImage) -> bool) -> usize {
        let Ok(entries) = std::fs::read_dir(&self.directory) else { return 0 };
        let mut deleted = 0;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
                continue;
            }
            let Ok(json) = std::fs::read(&path) else { continue };
            let Ok(image) = serde_json::from_slice::<ChatImage>(&json) else {
                // A record that cannot be read goes with its picture.
                let _ = std::fs::remove_file(&path);
                continue;
            };
            if gone(&image) {
                let _ = std::fs::remove_file(&path);
                let _ = std::fs::remove_file(self.directory.join(format!("{}.png", image.id)));
                deleted += 1;
            }
        }
        // Pictures whose record is missing are removed too, so that nothing is kept without a record.
        if let Ok(entries) = std::fs::read_dir(&self.directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|extension| extension.to_str()) != Some("png") {
                    continue;
                }
                let has_record = path.file_stem().and_then(|stem| stem.to_str()).is_some_and(|id| self.directory.join(format!("{id}.json")).exists());
                if !has_record {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        deleted
    }

    /// The picture and record paths of an id, which must be a UUID so that no other file can be named.
    fn paths(&self, id: &str) -> Result<(PathBuf, PathBuf), String> {
        let parsed = uuid::Uuid::parse_str(id).map_err(|_| String::from("That is not the id of an image."))?;
        let id = parsed.to_string();
        Ok((self.directory.join(format!("{id}.png")), self.directory.join(format!("{id}.json"))))
    }
}

/// The message as the user sees it, with the name of each image attached to it.
pub(crate) fn shown_text(text: &str, images: &[ChatImage]) -> String {
    let mut shown = text.to_owned();
    for image in images {
        if !shown.is_empty() {
            shown.push('\n');
        }
        shown.push_str(&format!("[image: {}]", image.name));
    }
    shown
}

/// The message as the model is given it: the text, then the id of each image. The images themselves follow the text. The
/// model is not asked to put the images into a report; that happens only when the user asks for it.
pub(crate) fn model_text(text: &str, images: &[ChatImage]) -> String {
    if images.is_empty() {
        return text.to_owned();
    }
    let mut message = text.to_owned();
    if !message.is_empty() {
        message.push_str("\n\n");
    }
    message.push_str("The user attached these images to the message, and they follow it in this order. If you cannot see one, say so and do not describe it. To see one again later, use view_attached_image. Do not add an image to a report unless the user asks for it:\n");
    for image in images {
        message.push_str(&akhsia_ai::model::picture_line(&image.name, &image.id, image.width, image.height));
        message.push('\n');
    }
    message.trim_end().to_owned()
}

/// Why a file cannot be added to the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Not a picture of a type the chat accepts.
    NotAnImage,
    /// The file could not be read, or its pictures could not be decoded.
    Unreadable,
    /// Larger than [`MAX_SOURCE_BYTES`].
    TooLarge,
    /// A valid picture, but the message already has [`MAX_PER_MESSAGE`] images.
    OverLimit,
}

impl Refusal {
    fn reason(self) -> String {
        match self {
            Self::NotAnImage => String::from("not a supported image"),
            Self::Unreadable => String::from("could not be read"),
            Self::TooLarge => String::from("larger than 20 MB"),
            Self::OverLimit => format!("more than the {MAX_PER_MESSAGE} images one message can carry"),
        }
    }
}

/// Which of the files picked are added, in the order picked, and which are refused with why. `already` is how many
/// images the message carries already; only as many valid images as there is room for are added.
#[derive(Debug, PartialEq)]
pub(crate) struct Choice {
    pub(crate) accepted: Vec<usize>,
    pub(crate) refused: Vec<(String, Refusal)>,
}

/// Chooses the files to add from those picked. `files` holds each name with whether it is a valid, readable picture.
pub(crate) fn choose_attachments(files: &[(String, Result<(), Refusal>)], already: usize) -> Choice {
    let room = MAX_PER_MESSAGE.saturating_sub(already);
    let mut accepted = Vec::new();
    let mut refused = Vec::new();
    for (index, (name, verdict)) in files.iter().enumerate() {
        match verdict {
            Err(refusal) => refused.push((name.clone(), *refusal)),
            Ok(()) if accepted.len() < room => accepted.push(index),
            Ok(()) => refused.push((name.clone(), Refusal::OverLimit)),
        }
    }
    Choice { accepted, refused }
}

/// The text of the notice for files that were not added: the types the chat takes, each refused file with its reason,
/// and a count of the rest once the list is long.
pub(crate) fn refusal_notice(refused: &[(String, Refusal)]) -> String {
    const SHOWN: usize = 5;
    let mut text = String::from("Only PNG, JPEG, GIF, WebP and TIFF pictures can be added to the chat.\n\nThe following files could not be added:");
    for (name, refusal) in refused.iter().take(SHOWN) {
        text.push_str(&format!("\n- {name} ({})", refusal.reason()));
    }
    if refused.len() > SHOWN {
        text.push_str(&format!("\n- and {} more", refused.len() - SHOWN));
    }
    text
}

/// The last part of a name, without any folder, and kept to a sensible length.
fn short_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let last: String = last.chars().take(120).collect();
    if last.is_empty() { String::from("image.png") } else { last }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that is removed when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("akhsia-chat-images-{name}-{}", uuid::Uuid::new_v4()));
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really a picture";

    #[test]
    fn an_added_image_can_be_read_back_with_its_name_and_size() {
        let folder = Folder::new("read");
        let images = ChatImages::new(folder.0.clone());
        let added = images.add("c1", "logo.png", "source", PNG, 120, 40, 1_000).unwrap();
        assert_eq!((added.name.as_str(), added.width, added.height), ("logo.png", 120, 40));
        assert_eq!(images.info(&added.id).unwrap(), added);
        assert_eq!(images.png(&added.id).unwrap(), PNG);
    }

    #[test]
    fn a_name_is_only_its_last_part() {
        let folder = Folder::new("names");
        let images = ChatImages::new(folder.0.clone());
        let added = images.add("c1", "../../etc/passwd", "source", PNG, 1, 1, 0).unwrap();
        assert_eq!(added.name, "passwd");
        assert_eq!(images.add("c1", "   ", "source", PNG, 1, 1, 0).unwrap().name, "image.png");
    }

    #[test]
    fn the_message_names_the_images_for_the_user_and_gives_their_ids_to_the_model() {
        let image = ChatImage { id: "3f0c1a2e-0000-4000-8000-000000000001".into(), conversation: "c".into(), name: "logo.png".into(), source_file_hash: "source".into(), width: 120, height: 40, created_ms: 0 };
        assert_eq!(shown_text("use it", std::slice::from_ref(&image)), "use it\n[image: logo.png]");
        let model = model_text("use it", std::slice::from_ref(&image));
        assert!(model.starts_with("use it\n\nThe user attached") && model.contains("attachment_id 3f0c1a2e-0000-4000-8000-000000000001, 120x40"));
        assert_eq!(model_text("plain", &[]), "plain", "a message without images is unchanged");
        assert_eq!(model_text("", std::slice::from_ref(&image)).trim_start().starts_with("The user attached"), true);
    }

    #[test]
    fn an_id_that_is_not_a_uuid_names_no_file() {
        let folder = Folder::new("ids");
        let images = ChatImages::new(folder.0.clone());
        for id in ["../application.sqlite", "not-an-id", ""] {
            assert!(images.info(id).is_err());
            assert!(images.png(id).is_err());
        }
    }

    #[test]
    fn an_image_too_large_to_keep_is_refused() {
        let folder = Folder::new("large");
        let images = ChatImages::new(folder.0.clone());
        let big = vec![0u8; MAX_BYTES + 1];
        assert!(images.add("c1", "big.png", "source", &big, 1, 1, 0).is_err());
    }

    #[test]
    fn images_older_than_the_retention_are_deleted_and_newer_ones_are_kept() {
        let folder = Folder::new("retention");
        let images = ChatImages::new(folder.0.clone());
        let old = images.add("c1", "old.png", "source", PNG, 1, 1, 0).unwrap();
        let new = images.add("c1", "new.png", "source", PNG, 1, 1, RETENTION_MS).unwrap();
        assert_eq!(images.purge_before(RETENTION_MS), 1);
        assert!(images.info(&old.id).is_err() && images.png(&old.id).is_err());
        assert!(images.info(&new.id).is_ok());
    }

    #[test]
    fn ending_a_conversation_deletes_its_images_only() {
        let folder = Folder::new("conversation");
        let images = ChatImages::new(folder.0.clone());
        let ended = images.add("old", "a.png", "source", PNG, 1, 1, 0).unwrap();
        let kept = images.add("new", "b.png", "source", PNG, 1, 1, 0).unwrap();
        assert_eq!(images.purge_conversation("old"), 1);
        assert!(images.png(&ended.id).is_err());
        assert!(images.png(&kept.id).is_ok());
    }

    #[test]
    fn a_picture_without_its_record_is_removed_when_purging() {
        let folder = Folder::new("orphan");
        let images = ChatImages::new(folder.0.clone());
        let added = images.add("c1", "a.png", "source", PNG, 1, 1, 0).unwrap();
        std::fs::remove_file(folder.0.join(format!("{}.json", added.id))).unwrap();
        images.purge_before(0);
        assert!(!folder.0.join(format!("{}.png", added.id)).exists());
    }

    #[test]
    fn the_first_valid_files_fill_the_room_and_the_rest_are_refused_with_why() {
        let files = vec![
            (String::from("a.png"), Ok(())),
            (String::from("notes.pdf"), Err(Refusal::NotAnImage)),
            (String::from("b.jpg"), Ok(())),
            (String::from("c.webp"), Ok(())),
            (String::from("d.gif"), Ok(())),
            (String::from("e.tif"), Ok(())),
        ];
        let choice = choose_attachments(&files, 1);
        assert_eq!(choice.accepted, vec![0, 2, 3]);
        assert_eq!(choice.refused, vec![(String::from("notes.pdf"), Refusal::NotAnImage), (String::from("d.gif"), Refusal::OverLimit), (String::from("e.tif"), Refusal::OverLimit)]);
    }

    #[test]
    fn the_notice_names_the_types_lists_up_to_five_files_and_counts_the_rest() {
        let refused: Vec<(String, Refusal)> = (1..=7).map(|n| (format!("f{n}.svg"), Refusal::NotAnImage)).collect();
        let text = refusal_notice(&refused);
        assert!(text.starts_with("Only PNG, JPEG, GIF, WebP and TIFF"));
        assert!(text.contains("- f5.svg (not a supported image)") && !text.contains("f6.svg"));
        assert!(text.ends_with("- and 2 more"));
    }
}
