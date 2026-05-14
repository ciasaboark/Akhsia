use std::path::Path;

/// Describes which output format should be written by the export pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExportFormat {
    /// Comma-separated or delimiter-separated text output.
    Csv,
    /// Microsoft Excel workbook output.
    Xlsx,
}

impl ExportFormat {
    /// Returns the export format implied by a file extension, if it is known.
    pub(crate) fn from_path(path: &Path) -> Option<Self> {
        match path.extension().and_then(|extension| extension.to_str()) {
            Some(extension)
                if ["csv", "tsv", "psv"]
                    .iter()
                    .any(|candidate| extension.eq_ignore_ascii_case(candidate)) =>
            {
                Some(Self::Csv)
            }
            Some(extension)
                if ["xlsx", "xls"]
                    .iter()
                    .any(|candidate| extension.eq_ignore_ascii_case(candidate)) =>
            {
                Some(Self::Xlsx)
            }
            _ => None,
        }
    }

    /// Returns the default extension used when the selected path has none.
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Xlsx => "xlsx",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ExportFormat;

    #[test]
    fn export_format_is_detected_from_common_extensions() {
        /*
         * The export save dialog can be driven by typed extensions, so format
         * detection needs to recognize the common variants users will type.
         */
        assert_eq!(
            ExportFormat::from_path(std::path::Path::new("report.csv")),
            Some(ExportFormat::Csv),
            "CSV files should select CSV export."
        );
        assert_eq!(
            ExportFormat::from_path(std::path::Path::new("report.tsv")),
            Some(ExportFormat::Csv),
            "TSV files are handled by the delimited text export path."
        );
        assert_eq!(
            ExportFormat::from_path(std::path::Path::new("report.psv")),
            Some(ExportFormat::Csv),
            "Pipe-separated files are handled by the delimited text export path."
        );
        assert_eq!(
            ExportFormat::from_path(std::path::Path::new("report.xlsx")),
            Some(ExportFormat::Xlsx),
            "Modern Excel workbooks should select XLSX export."
        );
        assert_eq!(
            ExportFormat::from_path(std::path::Path::new("report.xls")),
            Some(ExportFormat::Xlsx),
            "Legacy Excel extensions should still select the Excel export path."
        );
    }
}
