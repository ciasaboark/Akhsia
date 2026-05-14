use std::path::{Path, PathBuf};

use super::format::ExportFormat;

/// Normalizes an export path by adding the expected extension if none was supplied.
pub(crate) fn normalize_export_path(path: &Path, format: ExportFormat) -> PathBuf {
    if path.extension().is_some() {
        return path.to_path_buf();
    }

    path.with_extension(format.extension())
}

#[cfg(test)]
mod tests {
    use super::{ExportFormat, normalize_export_path};

    #[test]
    fn export_path_normalization_preserves_explicit_extensions() {
        /*
         * The selected export format should only add an extension when the user
         * did not already type one.
         */
        assert_eq!(
            normalize_export_path(std::path::Path::new("report.custom"), ExportFormat::Csv),
            std::path::PathBuf::from("report.custom"),
            "Explicit extensions should be preserved."
        );
        assert_eq!(
            normalize_export_path(std::path::Path::new("report"), ExportFormat::Xlsx),
            std::path::PathBuf::from("report.xlsx"),
            "Missing extensions should use the selected export format."
        );
    }
}
