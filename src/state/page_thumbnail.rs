//! The picture of the first page of a page set that is kept in the report file, so a page set can show
//! something at once when the report opens, before the live picture has been drawn.
//!
//! The picture is a cache and not part of the report: it lives in a slot that every copy of a page
//! definition shares, a slot never makes two page definitions differ, and putting a new picture in it
//! changes nothing the application tracks as an edit. It is written to the file with the page set, and a
//! picture that cannot be read is dropped when the file is opened.

use std::sync::{Arc, Mutex};

use relm4::gtk::glib;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One saved picture of a page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PageThumbnailV1 {
    /// Identifies what the picture was drawn from, so a fresh drawing of the same thing need not be kept.
    pub(crate) fingerprint: String,
    /// Width of the picture in pixels.
    pub(crate) width: u32,
    /// Height of the picture in pixels.
    pub(crate) height: u32,
    /// The picture as lossy WebP, without transparency.
    pub(crate) webp: Vec<u8>,
}

/// The picture as it is written in the file.
#[derive(Serialize, Deserialize)]
struct StoredThumbnail {
    fingerprint: String,
    width: u32,
    height: u32,
    /// WebP bytes as base64.
    webp: String,
}

/// A place for the picture of a page set that its copies share.
#[derive(Clone, Debug, Default)]
pub(crate) struct ThumbnailSlot(Arc<Mutex<Option<PageThumbnailV1>>>);

impl ThumbnailSlot {
    /// Returns the picture, if there is one.
    pub(crate) fn get(&self) -> Option<PageThumbnailV1> {
        self.0.lock().ok().and_then(|slot| slot.clone())
    }

    /// Replaces the picture. This is not an edit of the report.
    pub(crate) fn set(&self, thumbnail: PageThumbnailV1) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = Some(thumbnail);
        }
    }

    /// Whether there is no picture.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.lock().map(|slot| slot.is_none()).unwrap_or(true)
    }

    /// Returns a slot of its own with the same picture, which later pictures do not reach the original through.
    #[cfg(test)]
    pub(crate) fn detached(&self) -> Self {
        let slot = Self::default();
        if let Some(thumbnail) = self.get() {
            slot.set(thumbnail);
        }
        slot
    }
}

/// The picture is a cache: it never decides whether two page definitions are the same.
impl PartialEq for ThumbnailSlot {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Serialize for ThumbnailSlot {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.get()
            .map(|thumbnail| StoredThumbnail {
                fingerprint: thumbnail.fingerprint,
                width: thumbnail.width,
                height: thumbnail.height,
                webp: glib::base64_encode(&thumbnail.webp).to_string(),
            })
            .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ThumbnailSlot {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Anything that is not a picture is no picture; it must never stop a report from opening.
        let value = serde_json::Value::deserialize(deserializer)?;
        let slot = Self::default();
        if let Ok(stored) = serde_json::from_value::<StoredThumbnail>(value) {
            let webp = glib::base64_decode(&stored.webp);
            if !webp.is_empty() && stored.width > 0 && stored.height > 0 {
                slot.set(PageThumbnailV1 { fingerprint: stored.fingerprint, width: stored.width, height: stored.height, webp });
            }
        }
        Ok(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(fingerprint: &str) -> PageThumbnailV1 {
        PageThumbnailV1 { fingerprint: fingerprint.into(), width: 2, height: 3, webp: vec![1, 2, 3, 4] }
    }

    #[test]
    fn copies_share_the_picture_and_a_detached_copy_does_not() {
        let slot = ThumbnailSlot::default();
        let copy = slot.clone();
        let apart = slot.detached();
        slot.set(picture("a"));
        assert_eq!(copy.get(), Some(picture("a")));
        assert!(apart.is_empty(), "a detached copy of nothing stays empty");
        let apart = slot.detached();
        slot.set(picture("b"));
        assert_eq!(apart.get(), Some(picture("a")));
    }

    #[test]
    fn a_picture_never_makes_two_slots_differ() {
        let (with, without) = (ThumbnailSlot::default(), ThumbnailSlot::default());
        with.set(picture("a"));
        assert_eq!(with, without);
    }

    #[test]
    fn a_picture_survives_being_written_and_read() {
        let slot = ThumbnailSlot::default();
        slot.set(picture("abc"));
        let read: ThumbnailSlot = serde_json::from_str(&serde_json::to_string(&slot).unwrap()).unwrap();
        assert_eq!(read.get(), Some(picture("abc")));
    }

    #[test]
    fn something_that_is_not_a_picture_is_no_picture() {
        for text in ["null", "5", "{\"webp\": 3}", "{\"fingerprint\":\"x\",\"width\":0,\"height\":1,\"webp\":\"AAAA\"}", "{\"fingerprint\":\"x\",\"width\":1,\"height\":1,\"webp\":\"\"}"] {
            let read: ThumbnailSlot = serde_json::from_str(text).unwrap();
            assert!(read.is_empty(), "{text}");
        }
    }
}
