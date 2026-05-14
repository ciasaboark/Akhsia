use std::time::SystemTime;

use relm4::gtk::gdk;

/// Stores one captured runtime preview for an open report.
#[derive(Clone, Debug)]
pub(crate) struct ReportPreview {
    /// Texture snapshot of the currently visible report viewport.
    pub(crate) texture: gdk::Texture,
    /// Pixel width of the captured preview texture.
    pub(crate) width: i32,
    /// Pixel height of the captured preview texture.
    pub(crate) height: i32,
    /// Pixel width of the smaller persisted preview image.
    pub(crate) disk_width: i32,
    /// Pixel height of the smaller persisted preview image.
    pub(crate) disk_height: i32,
    /// Timestamp used by future UI affordances to determine preview freshness.
    pub(crate) captured_at: SystemTime,
    /// Smaller PNG payload intended for embedding in saved report files.
    pub(crate) disk_png: Vec<u8>,
}
