use crate::state::ReportAttachmentV1;

/// Returns a display label for one embedded image attachment.
pub(crate) fn image_attachment_display_name(attachment: &ReportAttachmentV1) -> String {
    attachment
        .original_filename
        .as_deref()
        .or(if attachment.mime_type.trim().is_empty() {
            None
        } else {
            Some(attachment.mime_type.as_str())
        })
        .unwrap_or(attachment.source_hash.as_str())
        .to_string()
}
