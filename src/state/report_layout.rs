use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use uuid::Uuid;

use crate::app_settings::TableTextStylePreference;
use crate::formatting::ColumnDataFormatV1;
use crate::state::widget_config::{UnknownWidgetV1, WidgetLoadInfoV1};

/// Returns all embedded attachment hashes referenced by image widgets in a report.
pub(crate) fn get_referenced_attachment_hashes(objects: &[PageObjectV1]) -> Vec<String> {
    let mut hashes = Vec::new();
    for object in objects {
        if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
            if let ImageSourceV1::Embedded { attachment_hash } = &image_frame.source {
                hashes.push(attachment_hash.clone());
            }
        }
    }
    hashes
}

/// Identifies which renderer should present one report inside the workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ReportLayout {
    /// Shows the report as one scrollable spreadsheet-style data table.
    Table,
    /// Shows the report in a print/page-oriented layout.
    Page,
}

impl Default for ReportLayout {
    fn default() -> Self {
        Self::Table
    }
}

/// Identifies the saved v5 layout model and stores layout-specific settings.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ReportLayoutV5 {
    /// Stores a classic table report layout.
    Table(TableLayoutV1),
    /// Stores a page-oriented report layout.
    Page(PageLayoutV1),
}

impl Default for ReportLayoutV5 {
    fn default() -> Self {
        Self::Table(TableLayoutV1::default())
    }
}

impl ReportLayoutV5 {
    /// Returns the runtime workspace renderer that should open this saved layout.
    pub(crate) fn workspace_layout(&self) -> ReportLayout {
        match self {
            Self::Table(_) => ReportLayout::Table,
            Self::Page(_) => ReportLayout::Page,
        }
    }
}

impl From<ReportLayout> for ReportLayoutV5 {
    /// Converts the current workspace layout into the minimal v5 saved layout.
    fn from(value: ReportLayout) -> Self {
        match value {
            ReportLayout::Table => Self::Table(TableLayoutV1::default()),
            ReportLayout::Page => Self::Page(PageLayoutV1::default()),
        }
    }
}

impl<'de> Deserialize<'de> for ReportLayoutV5 {
    /// Deserializes the v5 tagged layout while accepting earlier string drafts.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;

        if let Some(layout_kind) = value.as_str() {
            return match layout_kind {
                "table" => Ok(Self::Table(TableLayoutV1::default())),
                "page" => Ok(Self::Page(PageLayoutV1::default())),
                _ => Err(serde::de::Error::custom(format!(
                    "unknown v5 report layout kind '{layout_kind}'"
                ))),
            };
        }

        let kind = value
            .get("kind")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| serde::de::Error::custom("v5 report layout is missing kind"))?;

        match kind {
            "table" => serde_json::from_value(value)
                .map(Self::Table)
                .map_err(serde::de::Error::custom),
            "page" => serde_json::from_value(value)
                .map(Self::Page)
                .map_err(serde::de::Error::custom),
            _ => Err(serde::de::Error::custom(format!(
                "unknown v5 report layout kind '{kind}'"
            ))),
        }
    }
}

/// Stores settings for a classic table report layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct TableLayoutV1 {
    /// Layout schema version for table-specific settings.
    #[serde(default = "default_layout_version")]
    pub(crate) layout_version: u32,
}

impl Default for TableLayoutV1 {
    fn default() -> Self {
        Self {
            layout_version: default_layout_version(),
        }
    }
}

/// Stores settings for a page-oriented report layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PageLayoutV1 {
    /// Layout schema version for page-specific settings.
    #[serde(default = "default_layout_version")]
    pub(crate) layout_version: u32,
    /// Page setup shared by the layout's page definitions.
    pub(crate) page_setup: PageSetupV1,
    /// Saved page definitions in document order.
    pub(crate) page_definitions: Vec<PageDefinitionV1>,
    /// Saved page objects in authoring order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) objects: Vec<PageObjectV1>,
    /// ID of the page set the user was viewing when the report was last saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_page_set_id: Option<String>,
}

impl PageLayoutV1 {
    /// Whether any widget was read from a config saved by a newer version of the application, so
    /// that saving it would drop what this version does not understand.
    pub(crate) fn has_widgets_from_newer_version(&self) -> bool {
        self.objects.iter().any(|object| object.load_info.is_from_newer_version())
    }

    /// The type names of the widgets this build does not know, each once and in order. An empty
    /// name, for a widget with no type, is listed as \"unnamed\".
    pub(crate) fn unknown_widget_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .objects
            .iter()
            .filter_map(|object| match &object.kind {
                PageObjectKindV1::Unknown(unknown) if unknown.type_name.is_empty() => Some(String::from("unnamed")),
                PageObjectKindV1::Unknown(unknown) => Some(unknown.type_name.clone()),
                _ => None,
            })
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Forgets what loading the widgets found out: that they came from a newer version, and the
    /// notes about what was upgraded. Called once the report has been saved, after which the
    /// widgets are in the version this build writes and there is nothing left to warn about.
    pub(crate) fn clear_load_warnings(&mut self) {
        for object in &mut self.objects {
            object.load_info = WidgetLoadInfoV1::default();
        }
    }
}

impl Default for PageLayoutV1 {
    fn default() -> Self {
        Self {
            layout_version: default_layout_version(),
            page_setup: PageSetupV1::default(),
            page_definitions: Vec::new(),
            objects: Vec::new(),
            last_page_set_id: None,
        }
    }
}

impl PageLayoutV1 {
    /// Returns page objects in render order (by z_index, then id as a deterministic tie-breaker).
    pub(crate) fn objects_in_render_order(&self, page_id: &str) -> Vec<&PageObjectV1> {
        let mut objects: Vec<&PageObjectV1> = self
            .objects
            .iter()
            .filter(|obj| obj.page_id == page_id && obj.visible)
            .collect();

        // ID is a deterministic tie-breaker for stable rendering and tests.
        objects.sort_by(|a, b| a.z_index.cmp(&b.z_index).then_with(|| a.id.cmp(&b.id)));

        objects
    }
}

/// Returns the current v5 layout model version.
pub(crate) fn default_layout_version() -> u32 {
    1
}

/// Stores embedded assets for a report.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ReportAssetsV1 {
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub(crate) images: HashMap<String, ImageAssetV1>,
}

impl ReportAssetsV1 {
    /// Returns true when no embedded assets need to be persisted.
    pub(crate) fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// Returns the image asset stored under the supplied asset ID.
    pub(crate) fn find_image(&self, id: &str) -> Option<&ImageAssetV1> {
        self.images.get(id)
    }
}

/// Stores attachment records keyed by their content hash.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ReportAttachmentsV1 {
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub(crate) attachments: HashMap<String, ReportAttachmentV1>,
}

impl ReportAttachmentsV1 {
    /// Returns true when no attachments need to be persisted.
    pub(crate) fn is_empty(&self) -> bool {
        self.attachments.is_empty()
    }

    /// Adds the attachments of `other` without dropping any already held.
    ///
    /// Each page set editor only knows the attachments it has seen, so replacing the report's
    /// attachments with one editor's copy would lose images used by other page sets.
    /// Attachments nothing references any more are dropped when the report is saved.
    pub(crate) fn merge_from(&mut self, other: ReportAttachmentsV1) {
        for (hash, attachment) in other.attachments {
            self.attachments.entry(hash).or_insert(attachment);
        }
    }
}

/// Represents a single attachment stored in the report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ReportAttachmentV1 {
    /// Content hash used as the map key for deduplication.
    pub(crate) source_hash: String,
    /// Category of attachment (image, font, etc.).
    pub(crate) kind: ReportAttachmentKindV1,
    /// MIME type of the attachment data.
    pub(crate) mime_type: String,
    /// Pixel width of the image, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) width: Option<u32>,
    /// Pixel height of the image, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) height: Option<u32>,
    /// Base64-encoded attachment data.
    pub(crate) data_base64: String,
    /// Original filename when the attachment was uploaded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) original_filename: Option<String>,
    /// Hash of the original file's bytes, before any re-encoding or resizing. Attachments made before this was recorded
    /// have none, and their source is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) source_file_hash: Option<String>,
    /// When the picture was added to the report, in milliseconds since the Unix epoch. Pictures made before this was
    /// recorded have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) added_ms: Option<i64>,
}

/// Defines the category of attachment stored in the report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReportAttachmentKindV1 {
    /// An image file attachment.
    Image,
    /// A font file attachment.
    Font,
}

/// Describes the root of an absolute image path independently of host separators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ImagePathRootV1 {
    /// POSIX filesystem root (`/`).
    Posix,
    /// Windows drive root, such as `C:\`.
    Drive { letter: char },
    /// Windows network share root, such as `\\server\share`.
    Unc { server: String, share: String },
}

/// Selects whether an image link is stored relative to its report or absolutely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageLinkPathKindV1 {
    /// Store a filesystem-rooted path.
    Absolute,
    /// Store path components relative to the report directory.
    Relative,
}

/// Stores a linked image path as a root kind and filesystem components.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ImageLinkPathV1 {
    /// Components resolved from the report's directory. `..` is a parent component.
    Relative { components: Vec<String> },
    /// Components rooted at a platform-specific absolute filesystem root.
    Absolute {
        root: ImagePathRootV1,
        components: Vec<String>,
    },
}

impl ImageLinkPathV1 {
    /// Returns whether this path has no components and therefore means no file.
    pub(crate) fn is_empty(&self) -> bool {
        matches!(self, Self::Relative { components } if components.is_empty())
    }

    /// Resolves the serialized root and components using this host's path rules.
    pub(crate) fn to_path_buf(&self) -> Result<std::path::PathBuf, String> {
        use std::path::PathBuf;
        let (mut path, components) = match self {
            Self::Relative { components } => (PathBuf::new(), components),
            Self::Absolute { root, components } => {
                match root {
                    ImagePathRootV1::Drive { letter } if !letter.is_ascii_alphabetic() => {
                        return Err(String::from("Windows drive root must use an ASCII letter"));
                    }
                    ImagePathRootV1::Unc { server, share }
                        if server.is_empty()
                            || share.is_empty()
                            || server.chars().any(|character| matches!(character, '\\' | '/' | ':'))
                            || share.chars().any(|character| matches!(character, '\\' | '/' | ':')) =>
                    {
                        return Err(String::from("Invalid Windows network share root"));
                    }
                    _ => {}
                }
                #[cfg(unix)]
                let path = match root {
                    ImagePathRootV1::Posix => PathBuf::from("/"),
                    _ => return Err(String::from("Image path belongs to a different filesystem root type")),
                };
                #[cfg(windows)]
                let path = match root {
                    ImagePathRootV1::Drive { letter } => PathBuf::from(format!("{letter}:\\")),
                    ImagePathRootV1::Unc { server, share } => PathBuf::from(format!(r"\\{server}\{share}")),
                    ImagePathRootV1::Posix => return Err(String::from("POSIX image path cannot be opened on Windows")),
                };
                #[cfg(not(any(unix, windows)))]
                let path = return Err(String::from("Unsupported host filesystem root"));
                (path, components)
            }
        };
        for component in components {
            if component.is_empty() || component == "." || component.contains('/')
                || (cfg!(windows) && (component.contains('\\') || component.contains(':')))
            {
                return Err(format!("Invalid image path component: {component:?}"));
            }
            path.push(component);
        }
        Ok(path)
    }

    /// Returns a readable path string using `/` between serialized components.
    pub(crate) fn display_string(&self) -> String {
        let (root, components) = match self {
            Self::Relative { components } => (String::new(), components),
            Self::Absolute { root, components } => {
                let root = match root {
                    ImagePathRootV1::Posix => String::from("/"),
                    ImagePathRootV1::Drive { letter } => format!("{letter}:/"),
                    ImagePathRootV1::Unc { server, share } => format!("//{server}/{share}/"),
                };
                (root, components)
            }
        };
        format!("{root}{}", components.join("/"))
    }

    /// Creates a portable path object from a path selected on this host.
    pub(crate) fn from_path(path: &std::path::Path, kind: ImageLinkPathKindV1) -> Result<Self, String> {
        match kind {
            ImageLinkPathKindV1::Relative => legacy_relative_path(&path.to_string_lossy()),
            ImageLinkPathKindV1::Absolute => legacy_absolute_path(&path.to_string_lossy()),
        }
    }

    /// Returns the UI's absolute or relative selection for this path object.
    pub(crate) fn kind(&self) -> ImageLinkPathKindV1 {
        match self {
            Self::Relative { .. } => ImageLinkPathKindV1::Relative,
            Self::Absolute { .. } => ImageLinkPathKindV1::Absolute,
        }
    }
}

/// Defines where an image's source data comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "source_type", rename_all = "snake_case")]
pub(crate) enum ImageSourceV1 {
    // See `is_unset` for the "no image chosen yet" state.
    /// Image data is embedded in the report as an attachment.
    Embedded {
        /// Content hash of the attached data.
        attachment_hash: String,
    },
    /// Image is referenced from an external path.
    Linked {
        /// Tagged path object containing a root kind and component array.
        path: ImageLinkPathV1,
    },
}

impl<'de> Deserialize<'de> for ImageSourceV1 {
    /// Reads the component-array path format and upgrades historical string paths.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(tag = "source_type", rename_all = "snake_case")]
        enum Wire {
            Embedded { attachment_hash: String },
            Linked {
                path: serde_json::Value,
                #[serde(default)]
                path_kind: Option<LegacyImagePathKind>,
            },
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum LegacyImagePathKind {
            Absolute,
            Relative,
        }
        let source = match Wire::deserialize(deserializer)? {
            Wire::Embedded { attachment_hash } => Self::Embedded { attachment_hash },
            Wire::Linked { path, path_kind } => {
                let path = if path.is_string() {
                    let text = path.as_str().unwrap_or_default();
                    match path_kind {
                        Some(LegacyImagePathKind::Relative) => legacy_relative_path(text),
                        Some(LegacyImagePathKind::Absolute) => legacy_absolute_path(text),
                        None => return Err(serde::de::Error::custom("legacy image path is missing path_kind")),
                    }
                    .map_err(serde::de::Error::custom)?
                } else {
                    serde_json::from_value(path).map_err(serde::de::Error::custom)?
                };
                Self::Linked { path }
            }
        };
        Ok(source)
    }
}

/// Converts an old relative path string into components without changing Unix backslashes.
fn legacy_relative_path(path: &str) -> Result<ImageLinkPathV1, String> {
    let has_windows_drive_root = path.as_bytes().get(1) == Some(&b':')
        && path.as_bytes().first().is_some_and(|byte| byte.is_ascii_alphabetic())
        && path.as_bytes().get(2).is_some_and(|byte| *byte == b'\\' || *byte == b'/');
    if path.starts_with('/') || path.starts_with("\\\\") || has_windows_drive_root {
        // Old files could mark a path relative even after the UI fell back to
        // the selected absolute path. Preserve the path's actual root on load.
        return legacy_absolute_path(path);
    }
    let components = std::path::Path::new(path)
        .components()
        .filter_map(|component| match component {
            std::path::Component::CurDir => None,
            _ => Some(component.as_os_str().to_string_lossy().into_owned()),
        })
        .collect();
    Ok(ImageLinkPathV1::Relative { components })
}

/// Converts an old absolute path string into a platform-aware root and components.
fn legacy_absolute_path(path: &str) -> Result<ImageLinkPathV1, String> {
    let (root, remainder, windows_separators) = if path.starts_with("\\\\") || path.starts_with("//") {
        let mut parts = path[2..].split(['\\', '/']).filter(|part| !part.is_empty());
        let server = parts.next().ok_or("UNC path is missing a server")?;
        let share = parts.next().ok_or("UNC path is missing a share")?;
        (
            ImagePathRootV1::Unc { server: server.into(), share: share.into() },
            parts.collect::<Vec<_>>().join("/"),
            true,
        )
    } else if path.as_bytes().get(1) == Some(&b':')
        && path.as_bytes().first().is_some_and(|byte| byte.is_ascii_alphabetic())
        && path.as_bytes().get(2).is_some_and(|byte| *byte == b'\\' || *byte == b'/')
    {
        let letter = path.chars().next().ok_or("Drive path is missing a letter")?;
        (
            ImagePathRootV1::Drive { letter },
            path[3..].to_owned(),
            true,
        )
    } else if path.starts_with('/') {
        (ImagePathRootV1::Posix, path[1..].to_owned(), false)
    } else {
        return Err(String::from("Legacy absolute image path has an unsupported root"));
    };
    let components = if windows_separators {
        remainder.split(['\\', '/'])
            .filter(|component| !component.is_empty() && *component != ".")
            .map(str::to_owned)
            .collect()
    } else {
        remainder.split('/')
            .filter(|component| !component.is_empty() && *component != ".")
            .map(str::to_owned)
            .collect()
    };
    Ok(ImageLinkPathV1::Absolute { root, components })
}

impl ImageSourceV1 {
    /// Returns true when no image has been chosen for the widget yet.
    pub(crate) fn is_unset(&self) -> bool {
        match self {
            Self::Embedded { attachment_hash } => attachment_hash.is_empty(),
            Self::Linked { path, .. } => path.is_empty(),
        }
    }
}

impl ImageSourceV1 {
    /// Returns the attachment hash for embedded images, or None if linked.
    pub(crate) fn attachment_hash(&self) -> Option<&str> {
        match self {
            Self::Embedded { attachment_hash } => Some(attachment_hash.as_str()),
            Self::Linked { .. } => None,
        }
    }
}

/// Returns the serde default for flags that should opt in unless explicitly disabled.
pub(crate) fn default_true() -> bool {
    true
}

/// Returns the default fully opaque alpha channel value.
pub(crate) fn default_alpha() -> u8 {
    255
}

/// Returns the default font family for generated and imported text frames.
fn default_text_font_family() -> String {
    "Sans".to_string()
}

/// Returns the default font size for generated and imported text frames.
fn default_text_font_size() -> LengthV1 {
    LengthV1::points(12.0)
}

/// Returns the default text color for generated and imported text frames.
fn default_text_color() -> String {
    "#202124".to_string()
}

/// Returns the first page number used by default for page reports.
pub(crate) fn default_page_start_number() -> u32 {
    1
}

/// Describes the visual orientation of a report page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageOrientationV1 {
    /// Uses the page with the shorter edge as the width.
    #[default]
    Portrait,
    /// Uses the page with the longer edge as the width.
    Landscape,
}

/// Identifies the unit system that a page setup uses for its page measurements.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageUnitSystemV1 {
    /// Uses U.S. customary sizes and inch-based defaults.
    #[default]
    UsCustomary,
    /// Uses metric sizes and millimeter-based defaults.
    Metric,
}

impl PageUnitSystemV1 {
    /// Returns the user-facing label used in the sidebar and confirmation messages.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::UsCustomary => "US Customary System",
            Self::Metric => "Metric",
        }
    }
}

/// Identifies the measurement unit used by a layout length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LengthUnitV1 {
    /// Stores the length in inches.
    #[serde(rename = "in")]
    In,
    /// Stores the length in millimeters.
    #[serde(rename = "mm")]
    Mm,
    /// Stores the length in typographic points.
    #[serde(rename = "pt")]
    Pt,
}

/// Stores a numeric layout length and its unit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct LengthV1 {
    /// Numeric magnitude of this length in the selected unit.
    pub(crate) value: f64,
    /// Unit used to interpret `value`.
    pub(crate) unit: LengthUnitV1,
}

impl LengthV1 {
    /// Builds a layout length measured in inches.
    pub(crate) fn inches(value: f64) -> Self {
        Self {
            value,
            unit: LengthUnitV1::In,
        }
    }

    /// Builds a layout length measured in millimeters.
    pub(crate) fn millimeters(value: f64) -> Self {
        Self {
            value,
            unit: LengthUnitV1::Mm,
        }
    }

    /// Builds a layout length measured in typographic points.
    pub(crate) fn points(value: f64) -> Self {
        Self {
            value,
            unit: LengthUnitV1::Pt,
        }
    }
}

/// Stores page or object insets in top, right, bottom, left order.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct InsetsV1 {
    /// Top inset.
    pub(crate) top: LengthV1,
    /// Right inset.
    pub(crate) right: LengthV1,
    /// Bottom inset.
    pub(crate) bottom: LengthV1,
    /// Left inset.
    pub(crate) left: LengthV1,
}

impl InsetsV1 {
    /// Builds uniform insets on all four sides.
    pub(crate) fn all(length: LengthV1) -> Self {
        Self {
            top: length,
            right: length,
            bottom: length,
            left: length,
        }
    }
}

/// Stores a page-space coordinate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PointV1 {
    /// X coordinate.
    pub(crate) x: LengthV1,
    /// Y coordinate.
    pub(crate) y: LengthV1,
}

/// Stores the position and size of a page object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct RectV1 {
    /// X position.
    pub(crate) x: LengthV1,
    /// Y position.
    pub(crate) y: LengthV1,
    /// Width.
    pub(crate) width: LengthV1,
    /// Height.
    pub(crate) height: LengthV1,
}

impl RectV1 {
    /// Creates a new rectangle with the given position and size.
    pub(crate) fn new(x: LengthV1, y: LengthV1, width: LengthV1, height: LengthV1) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Identifies which point of a page object frame is stored as its X/Y coordinate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FrameOriginV1 {
    /// X/Y describe the upper-left frame point.
    #[default]
    TopLeft,
    /// X/Y describe the upper-center frame point.
    TopCenter,
    /// X/Y describe the upper-right frame point.
    TopRight,
    /// X/Y describe the middle-left frame point.
    CenterLeft,
    /// X/Y describe the center frame point.
    Center,
    /// X/Y describe the middle-right frame point.
    CenterRight,
    /// X/Y describe the lower-left frame point.
    BottomLeft,
    /// X/Y describe the lower-center frame point.
    BottomCenter,
    /// X/Y describe the lower-right frame point.
    BottomRight,
}

impl FrameOriginV1 {
    /// Returns horizontal and vertical offsets from top-left as fractions of width/height.
    pub(crate) fn factors(self) -> (f64, f64) {
        match self {
            Self::TopLeft => (0.0, 0.0),
            Self::TopCenter => (0.5, 0.0),
            Self::TopRight => (1.0, 0.0),
            Self::CenterLeft => (0.0, 0.5),
            Self::Center => (0.5, 0.5),
            Self::CenterRight => (1.0, 0.5),
            Self::BottomLeft => (0.0, 1.0),
            Self::BottomCenter => (0.5, 1.0),
            Self::BottomRight => (1.0, 1.0),
        }
    }
}

/// Stores an object frame as an origin point plus size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PageFrameV1 {
    /// Frame point represented by x/y.
    #[serde(default)]
    pub(crate) origin: FrameOriginV1,
    /// X coordinate of the selected origin point.
    pub(crate) x: LengthV1,
    /// Y coordinate of the selected origin point.
    pub(crate) y: LengthV1,
    /// Frame width.
    pub(crate) width: LengthV1,
    /// Frame height.
    pub(crate) height: LengthV1,
}

impl PageFrameV1 {
    /// Creates a frame from explicit origin-point coordinates and size.
    pub(crate) fn new(
        origin: FrameOriginV1,
        x: LengthV1,
        y: LengthV1,
        width: LengthV1,
        height: LengthV1,
    ) -> Self {
        Self {
            origin,
            x,
            y,
            width,
            height,
        }
    }

    /// Creates a top-left-origin frame from a legacy rectangle.
    pub(crate) fn from_top_left_rect(rect: RectV1) -> Self {
        Self::new(
            FrameOriginV1::TopLeft,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
        )
    }

    /// Creates a frame with a specific origin while preserving a top-left rectangle.
    pub(crate) fn from_top_left_rect_with_origin(rect: RectV1, origin: FrameOriginV1) -> Self {
        let (x_factor, y_factor) = origin.factors();
        let left = length_to_points(rect.x);
        let top = length_to_points(rect.y);
        let width = length_to_points(rect.width);
        let height = length_to_points(rect.height);
        Self::new(
            origin,
            LengthV1::points(left + width * x_factor),
            LengthV1::points(top + height * y_factor),
            rect.width,
            rect.height,
        )
    }

    /// Converts the frame into the top-left rectangle used by drawing and hit testing.
    pub(crate) fn to_top_left_rect(&self) -> RectV1 {
        let (x_factor, y_factor) = self.origin.factors();
        let width = length_to_points(self.width);
        let height = length_to_points(self.height);
        RectV1::new(
            LengthV1::points(length_to_points(self.x) - width * x_factor),
            LengthV1::points(length_to_points(self.y) - height * y_factor),
            self.width,
            self.height,
        )
    }
}

/// Converts any saved layout length to points.
pub(crate) fn length_to_points(length: LengthV1) -> f64 {
    match length.unit {
        LengthUnitV1::In => length.value * 72.0,
        LengthUnitV1::Mm => length.value * 72.0 / 25.4,
        LengthUnitV1::Pt => length.value,
    }
}

/// Controls how query table columns choose their display widths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ColumnSizingModeV1 {
    /// Sizes columns from the observed header and value content.
    #[default]
    AutoFitContent,
    /// Uses explicit widths stored on each column.
    Fixed,
}

/// Controls what happens when text exceeds its frame bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TextOverflowModeV1 {
    /// Hides overflowing text at the frame bounds.
    #[default]
    Clip,
    /// Allows overflowing text to remain visible.
    Visible,
}

/// Controls horizontal text placement inside a text frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TextAlignmentV1 {
    /// Aligns text to the left edge of the text frame.
    #[default]
    Left,
    /// Centers text within the text frame.
    Center,
    /// Aligns text to the right edge of the text frame.
    Right,
}

/// Stores the visual style used when rendering a page text frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct TextStyleV1 {
    /// Font family name requested by the report layout.
    #[serde(default = "default_text_font_family")]
    pub(crate) font_family: String,
    /// Font size used for this text frame.
    #[serde(default = "default_text_font_size")]
    pub(crate) font_size: LengthV1,
    /// Whether the text should render with a bold weight.
    #[serde(default)]
    pub(crate) bold: bool,
    /// Whether the text should render with an italic slant.
    #[serde(default)]
    pub(crate) italic: bool,
    /// Whether the text should render with an underline.
    #[serde(default)]
    pub(crate) underline: bool,
    /// Text color in hex format.
    #[serde(default = "default_text_color")]
    pub(crate) color: String,
    /// Horizontal alignment within the frame bounds.
    #[serde(default)]
    pub(crate) alignment: TextAlignmentV1,
}

impl Default for TextStyleV1 {
    fn default() -> Self {
        Self {
            font_family: default_text_font_family(),
            font_size: default_text_font_size(),
            bold: false,
            italic: false,
            underline: false,
            color: default_text_color(),
            alignment: TextAlignmentV1::Left,
        }
    }
}

/// Controls how page content continues past the bottom edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VerticalOverflowModeV1 {
    /// Creates additional pages for vertical overflow.
    #[default]
    CreatePages,
    /// Clips content that exceeds the vertical page bounds.
    Clip,
}

/// Controls how page content continues past the right edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HorizontalOverflowModeV1 {
    /// Creates additional pages for horizontal overflow.
    #[default]
    CreatePages,
    /// Clips content that exceeds the horizontal page bounds.
    Clip,
}

/// Controls how overflow pages are ordered for print/export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageGridPrintOrderV1 {
    /// Prints across rows before moving down to the next page row.
    #[default]
    RowMajor,
    /// Prints down columns before moving right to the next page column.
    ColumnMajor,
}

/// Controls the dash style used by stroked page objects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StrokeDashV1 {
    /// Draws an uninterrupted stroke.
    #[default]
    Solid,
    /// Draws a dashed stroke.
    Dashed,
    /// Draws a dotted stroke.
    Dotted,
}

/// Describes the visible stroke for line-like page objects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct StrokeV1 {
    /// Color of the stroke in hex format.
    pub(crate) color: String,
    /// Width of the stroke.
    pub(crate) width: LengthV1,
    /// Dash pattern for the stroke.
    pub(crate) dash: StrokeDashV1,
    /// Length of one dash when the stroke is dashed; the default proportion of the width when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) dash_length: Option<LengthV1>,
    /// Opacity of the stroke (0-255).
    #[serde(default = "default_alpha")]
    pub(crate) alpha: u8,
}

impl Default for StrokeV1 {
    fn default() -> Self {
        Self {
            color: "#000000".to_string(),
            width: LengthV1::points(1.0),
            dash: StrokeDashV1::Solid,
            dash_length: None,
            alpha: default_alpha(),
        }
    }
}

/// Defines the numbering scope for page-number text objects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageNumberScopeV1 {
    /// Numbers pages from the beginning of the whole report.
    #[default]
    WholeReport,
    /// Numbers pages relative to the current report section.
    Section,
}

/// Stores embedded image data and metadata that is referenced by page objects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ImageAssetV1 {
    /// Unique identifier for this image asset.
    pub(crate) id: String,
    /// Image data encoded as base64.
    pub(crate) data_base64: String,
    /// MIME type of the image (e.g., "image/png").
    pub(crate) mime_type: String,
    /// Optional original filename when the image was uploaded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) original_filename: Option<String>,
}

impl ImageAssetV1 {
    /// Creates a new image asset with the given properties.
    pub(crate) fn new(
        id: String,
        mime_type: String,
        data_base64: String,
        original_filename: Option<String>,
    ) -> Self {
        Self {
            id,
            data_base64,
            mime_type,
            original_filename,
        }
    }
}

/// Defines the canvas properties for a page-oriented report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct PageDefinitionV1 {
    /// Page setup for this page set; older files fall back to the layout-wide setup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) setup: Option<PageSetupV1>,
    /// UUID of the report query this page set renders, stored under the historical `query_name` key.
    ///
    /// The value is only ever looked up as a UUID; a value that is not the UUID of a current query
    /// (such as a query name written by an older version) leaves the page set unbound.
    #[serde(default, rename = "query_name", skip_serializing_if = "Option::is_none")]
    pub(crate) query_id: Option<String>,
    /// Stable ID for references to this page definition.
    pub(crate) id: String,
    /// User-visible page definition name.
    pub(crate) name: String,
    /// Page width in points for quick geometry validation and rendering.
    pub(crate) width: f64,
    /// Page height in points for quick geometry validation and rendering.
    pub(crate) height: f64,
    /// A saved picture of the first page, to show before the live one is drawn. It is a cache: it is
    /// left out of comparisons and replacing it is not an edit.
    #[serde(default, skip_serializing_if = "crate::state::page_thumbnail::ThumbnailSlot::is_empty")]
    pub(crate) thumbnail: crate::state::page_thumbnail::ThumbnailSlot,
}

impl Default for PageDefinitionV1 {
    fn default() -> Self {
        Self {
            setup: None,
            query_id: None,
            id: String::new(),
            name: String::new(),
            width: 612.0,
            height: 792.0,
            thumbnail: Default::default(),
        }
    }
}

impl PageDefinitionV1 {
    /// Creates a new page definition with the given ID and name.
    ///
    /// The `612.0 x 792.0` dimensions are US Letter size in PDF points.
    pub(crate) fn new_default(id: String, name: String) -> Self {
        Self {
            setup: None,
            query_id: None,
            id,
            name,
            width: 612.0,
            height: 792.0,
            thumbnail: Default::default(),
        }
    }
}

/// Stores the paper size used by a page setup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum PaperSizeV1 {
    /// US Letter, 8.5 by 11 inches.
    Letter,
    /// US Legal, 8.5 by 14 inches.
    Legal,
    /// US Tabloid, 11 by 17 inches.
    Tabloid,
    /// ISO A4, 210 by 297 millimeters.
    A4,
    /// ISO A5, 148 by 210 millimeters.
    A5,
    /// ISO A6, 105 by 148 millimeters.
    A6,
    /// ISO A3, 297 by 420 millimeters.
    A3,
    /// ISO B4, 250 by 353 millimeters.
    B4,
    /// ISO B5, 176 by 250 millimeters.
    B5,
    /// US Executive, 7.25 by 10.5 inches.
    Executive,
    /// US Statement, 5.5 by 8.5 inches.
    Statement,
    /// Explicit custom paper size.
    Custom {
        /// Custom paper width.
        width: LengthV1,
        /// Custom paper height.
        height: LengthV1,
    },
}

impl Default for PaperSizeV1 {
    fn default() -> Self {
        Self::Letter
    }
}

impl PaperSizeV1 {
    /// Returns the page-size family used to group options in the editor.
    pub(crate) fn unit_system(&self) -> PageUnitSystemV1 {
        match self {
            Self::A3 | Self::A4 | Self::A5 | Self::A6 | Self::B4 | Self::B5 => PageUnitSystemV1::Metric,
            Self::Letter
            | Self::Legal
            | Self::Tabloid
            | Self::Executive
            | Self::Statement
            | Self::Custom { .. } => PageUnitSystemV1::UsCustomary,
        }
    }

    /// Returns a user-facing size label for the selected paper size.
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Letter => "Letter".to_string(),
            Self::Legal => "Legal".to_string(),
            Self::Tabloid => "Tabloid".to_string(),
            Self::Executive => "Executive".to_string(),
            Self::Statement => "Statement".to_string(),
            Self::A3 => "A3".to_string(),
            Self::B4 => "B4".to_string(),
            Self::B5 => "B5".to_string(),
            Self::A4 => "A4".to_string(),
            Self::A5 => "A5".to_string(),
            Self::A6 => "A6".to_string(),
            Self::Custom { width, height } => format!(
                "Custom ({:.2} x {:.2})",
                length_to_points(*width),
                length_to_points(*height)
            ),
        }
    }

    /// Returns the size in points for standard paper sizes.
    pub(crate) fn points(&self) -> Option<(f64, f64)> {
        match self {
            Self::Letter => Some((612.0, 792.0)),
            Self::Legal => Some((612.0, 1008.0)),
            Self::Tabloid => Some((792.0, 1224.0)),
            Self::Executive => Some((522.0, 756.0)),
            Self::Statement => Some((396.0, 612.0)),
            Self::A3 => Some((841.8897637795277, 1190.5511811023623)),
            Self::B4 => Some((708.6614173228347, 1000.6299212598426)),
            Self::B5 => Some((498.89763779527556, 708.6614173228347)),
            Self::A4 => Some((595.2755905511812, 841.8897637795277)),
            Self::A5 => Some((419.52755905511816, 595.2755905511812)),
            Self::A6 => Some((297.6377952755906, 419.52755905511816)),
            Self::Custom { width, height } => {
                Some((length_to_points(*width), length_to_points(*height)))
            }
        }
    }
}

/// Configuration for the page editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct PageSetupV1 {
    /// Paper size used by every generated page.
    #[serde(default)]
    pub(crate) paper_size: PaperSizeV1,
    /// The measurement system used by the current page setup.
    #[serde(default)]
    pub(crate) unit_system: PageUnitSystemV1,
    /// Paper orientation.
    #[serde(default)]
    pub(crate) orientation: PageOrientationV1,
    /// Page margins.
    pub(crate) margins: InsetsV1,
    /// Optional page background color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) background_color: Option<String>,
}

impl Default for PageSetupV1 {
    fn default() -> Self {
        Self {
            paper_size: PaperSizeV1::Letter,
            unit_system: PageUnitSystemV1::UsCustomary,
            orientation: PageOrientationV1::Portrait,
            margins: InsetsV1::all(LengthV1::inches(0.25)),
            background_color: None,
        }
    }
}

impl PageSetupV1 {
    /// Returns the default page setup used when creating a new page report.
    pub(crate) fn default_letter_portrait() -> Self {
        Self {
            paper_size: PaperSizeV1::Letter,
            unit_system: PageUnitSystemV1::UsCustomary,
            orientation: PageOrientationV1::Portrait,
            margins: InsetsV1::all(LengthV1::inches(0.25)),
            background_color: None,
        }
    }
}

/// Settings for controlling page rendering/editing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct PageEditorSettingsV1 {
    pub(crate) show_grid: bool,
}

/// Returns the default opacity percentage for image widgets.
pub(crate) fn default_image_opacity_percent() -> u8 {
    100
}

/// Returns the default font size for watermark widgets.
pub(crate) fn default_watermark_font_size() -> LengthV1 {
    LengthV1::points(30.0)
}

/// Returns the default repeat setting for watermark widgets.
pub(crate) fn default_watermark_repeat() -> bool {
    false
}

/// Describes how an image frame scales its asset within the frame bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ImageFitModeV1 {
    /// Leaves the image at its intrinsic size.
    None,
    /// Stretches the image to fill the frame exactly.
    Fill,
    /// Scales the image to fit fully within the frame without cropping.
    Contain,
    /// Scales the image to cover the frame, cropping any overflow.
    Cover,
}

impl Default for ImageFitModeV1 {
    fn default() -> Self {
        Self::Contain
    }
}

/// Output resolution used when an image is processed for printing.
pub(crate) const DEFAULT_IMAGE_RENDER_DPI: u32 = 300;

/// Settings for the grayscale rendering method.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct GrayscaleParamsV1 {
    /// Number of distinct gray levels, from 2 (black and white) to 256.
    pub(crate) levels: u16,
}

impl Default for GrayscaleParamsV1 {
    fn default() -> Self {
        Self { levels: 256 }
    }
}

/// How dithering spreads the error of rounding each pixel to the available colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DitherAlgorithmV1 {
    /// Diffuses the whole error to neighbouring pixels.
    #[default]
    FloydSteinberg,
    /// Diffuses part of the error, which keeps highlights and shadows cleaner.
    Atkinson,
    /// Compares each pixel with a fixed repeating pattern.
    Ordered,
}

/// Settings for the dithering rendering method.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct DitherParamsV1 {
    pub(crate) algorithm: DitherAlgorithmV1,
    /// Dither to a palette taken from the image instead of black and white.
    pub(crate) color: bool,
    /// Number of palette colors when `color` is on.
    pub(crate) palette_colors: u16,
}

impl Default for DitherParamsV1 {
    fn default() -> Self {
        Self { algorithm: DitherAlgorithmV1::default(), color: false, palette_colors: 8 }
    }
}

/// Shape of the printed dot in a halftone screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HalftoneShapeV1 {
    #[default]
    Round,
    Square,
    Line,
}

/// Settings for the halftone rendering method, which uses one ink.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HalftoneParamsV1 {
    /// Screen frequency in lines per inch.
    pub(crate) lpi: f64,
    /// Angle of the screen in degrees.
    pub(crate) angle_degrees: f64,
    pub(crate) shape: HalftoneShapeV1,
    /// Color of the ink in hex format.
    pub(crate) ink_color: String,
}

impl Default for HalftoneParamsV1 {
    fn default() -> Self {
        Self { lpi: 100.0, angle_degrees: 45.0, shape: HalftoneShapeV1::Round, ink_color: "#000000".to_string() }
    }
}

/// Settings for the newsprint rendering method.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct NewsprintParamsV1 {
    /// Screen frequency in lines per inch; newspapers use a coarse screen.
    pub(crate) lpi: f64,
    /// How much printed dots grow in the mid-tones, in percent.
    pub(crate) dot_gain_percent: f64,
    /// How far the color plates sit off each other, as a percent of one dot.
    pub(crate) misregistration_percent: f64,
    /// Color of the paper in hex format.
    pub(crate) paper_tone: String,
    /// Print with cyan, magenta, yellow and black plates; off prints black ink only.
    pub(crate) color: bool,
}

impl Default for NewsprintParamsV1 {
    fn default() -> Self {
        Self {
            lpi: 85.0,
            dot_gain_percent: 20.0,
            misregistration_percent: 10.0,
            paper_tone: "#f2efe6".to_string(),
            color: true,
        }
    }
}

/// How an image is turned into the pixels placed on the page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub(crate) enum ImageRenderMethodV1 {
    /// Places the image as it is, resampled only when it is far larger than its frame.
    #[default]
    Normal,
    Grayscale(GrayscaleParamsV1),
    Dither(DitherParamsV1),
    Halftone(HalftoneParamsV1),
    Newsprint(NewsprintParamsV1),
}

impl ImageRenderMethodV1 {
    /// Returns the name shown in the image panel.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Grayscale(_) => "Grayscale",
            Self::Dither(_) => "Dithering",
            Self::Halftone(_) => "Halftone",
            Self::Newsprint(_) => "Newsprint",
        }
    }
}

/// The rendering method of an image frame and the resolution it is processed at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ImageRenderV1 {
    pub(crate) method: ImageRenderMethodV1,
    /// Output resolution in dots per inch for every method except Normal.
    pub(crate) dpi: u32,
}

impl Default for ImageRenderV1 {
    fn default() -> Self {
        Self { method: ImageRenderMethodV1::Normal, dpi: DEFAULT_IMAGE_RENDER_DPI }
    }
}

impl ImageRenderV1 {
    /// Returns true for the default, which is not written to the file.
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Payload for an image frame that points at an image asset by ID.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ImageFrameObjectV1 {
    /// DEPRECATED: Use `source` instead. ID of the image asset to display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) asset_id: Option<String>,
    /// Source of the image data (embedded or linked).
    pub(crate) source: ImageSourceV1,
    /// Optional frame background color behind the image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) background_color: Option<String>,
    /// Opacity percentage applied to the rendered image.
    #[serde(default = "default_image_opacity_percent")]
    pub(crate) opacity_percent: u8,
    /// Scaling policy used to fit the image into the frame bounds.
    #[serde(default)]
    pub(crate) fit_mode: ImageFitModeV1,
    /// How the image is processed into the pixels placed on the page.
    #[serde(default, skip_serializing_if = "ImageRenderV1::is_default")]
    pub(crate) render: ImageRenderV1,
}

#[derive(Deserialize)]
struct ImageFrameObjectV1Serde {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asset_id: Option<String>,
    #[serde(default)]
    source: Option<ImageSourceV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    background_color: Option<String>,
    #[serde(default = "default_image_opacity_percent")]
    opacity_percent: u8,
    #[serde(default)]
    fit_mode: ImageFitModeV1,
    #[serde(default)]
    render: ImageRenderV1,
}

impl<'de> Deserialize<'de> for ImageFrameObjectV1 {
    /// Deserializes image frames while accepting the legacy `asset_id`-only form.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = ImageFrameObjectV1Serde::deserialize(deserializer)?;
        let source = match raw.source {
            Some(source) => source,
            None => {
                let Some(asset_id) = raw.asset_id.clone() else {
                    return Err(serde::de::Error::custom(
                        "image frame is missing both source and legacy asset_id",
                    ));
                };
                if asset_id.trim().is_empty() {
                    return Err(serde::de::Error::custom(
                        "image frame legacy asset_id cannot be empty",
                    ));
                }
                ImageSourceV1::Embedded {
                    attachment_hash: asset_id,
                }
            }
        };

        Ok(Self {
            asset_id: raw.asset_id,
            source,
            background_color: raw.background_color,
            opacity_percent: raw.opacity_percent,
            fit_mode: raw.fit_mode,
            render: raw.render,
        })
    }
}

/// Text fragment that can render literal text or generated report values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum TextRunV1 {
    /// Literal text stored directly in the frame.
    Literal { value: String },
    /// Generated report title value.
    ReportTitle,
    /// Generated report creation or execution date value.
    GeneratedDate { format: Option<String> },
    /// Name of the database connection a report query uses, with the schema in square brackets
    /// when the query uses one. Only the query is stored; the text comes from the report.
    DatabaseName {
        /// UUID text of the report query; empty when no query is assigned.
        #[serde(default)]
        query_id: String,
        /// The text to show, worked out from the report just before rendering. Never saved.
        #[serde(skip)]
        label: Option<String>,
    },
    /// Generated page number value.
    PageNumber {
        /// How the number is written.
        #[serde(default)]
        format: PageNumberFormatV1,
        /// Whether the page set's name is shown in front of the number.
        #[serde(default, skip_serializing_if = "is_false")]
        include_set_name: bool,
        /// Whether " of <total pages>" follows the number, written in the same style.
        #[serde(default, skip_serializing_if = "is_false")]
        include_total: bool,
    },
}

/// How a page number is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageNumberFormatV1 {
    /// Sheet numbering: the grid row, plus a column letter when the row has several pages
    /// (1, 1B, 2). Stored as `decimal`, which older files already use.
    #[default]
    Decimal,
    /// Plain numbers in reading order, left to right and top to bottom (1, 2, 3).
    PlainNumbers,
    /// i, ii, iii.
    RomanLower,
    /// I, II, III.
    RomanUpper,
}

impl PageNumberFormatV1 {
    /// Every format, in the order the UI lists them.
    pub(crate) const ALL: [Self; 4] = [Self::Decimal, Self::PlainNumbers, Self::RomanUpper, Self::RomanLower];

    /// Whether pages are numbered one after another in reading order, with no column letters.
    /// Sheet numbering is the only style that numbers by grid row.
    pub(crate) fn is_sequential(self) -> bool {
        self != Self::Decimal
    }

    /// Returns the label shown in the format drop-down.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Decimal => "Sheet numbering (1A, 1B, 2A)",
            Self::PlainNumbers => "Plain numbers (1, 2, 3)",
            Self::RomanLower => "Roman, lowercase (i, ii, iii)",
            Self::RomanUpper => "Roman, uppercase (I, II, III)",
        }
    }

    /// Returns a long number in this format, used where the editor previews the widest page number.
    pub(crate) fn sample_number(self) -> usize {
        match self {
            Self::Decimal | Self::PlainNumbers => 9999,
            // The longest numeral below 4000.
            Self::RomanLower | Self::RomanUpper => 3888,
        }
    }

    /// Writes a one-based number in this format; numbers Roman cannot show stay decimal.
    pub(crate) fn format(self, number: usize) -> String {
        match self {
            // Roman numerals are the same everywhere; digits follow the user's locale.
            Self::Decimal | Self::PlainNumbers => crate::locale_format::format_count(number),
            Self::RomanUpper => roman_numeral(number).unwrap_or_else(|| crate::locale_format::format_count(number)),
            Self::RomanLower => roman_numeral(number)
                .map(|text| text.to_lowercase())
                .unwrap_or_else(|| crate::locale_format::format_count(number)),
        }
    }
}

/// Converts 1..=3999 to an uppercase Roman numeral.
fn roman_numeral(mut number: usize) -> Option<String> {
    if number == 0 || number > 3999 {
        return None;
    }
    const PARTS: [(usize, &str); 13] = [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"),
        (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ];
    let mut text = String::new();
    for (value, symbol) in PARTS {
        while number >= value {
            text.push_str(symbol);
            number -= value;
        }
    }
    Some(text)
}

/// Runtime values used to render generated text runs into plain text.
pub(crate) struct TextRenderContextV1 {
    /// Report title available to generated title runs.
    pub(crate) report_title: String,
    /// Preformatted generated date available to generated date runs.
    pub(crate) generated_date: String,
    /// One-based page number available to page number runs.
    pub(crate) page_number: usize,
    /// How many grid rows are numbered, the total for sheet numbering.
    pub(crate) total_pages: usize,
    /// One-based position of the page in reading order, for the styles that count pages one by one.
    pub(crate) sequence_number: usize,
    /// How many pages there are in all, the total for the styles that count pages one by one.
    pub(crate) total_sequence: usize,
    /// Column letters such as `B`, appended to the number when a row has several pages.
    pub(crate) page_label: Option<String>,
    /// Name of the page set the page belongs to, shown by page number widgets that ask for it.
    pub(crate) page_set_name: Option<String>,
}

impl PageObjectV1 {
    /// Fills in the text of a database name widget from the labels worked out for each query,
    /// keyed by query UUID text. Other objects are left alone.
    pub(crate) fn resolve_database_label(&mut self, labels: &std::collections::HashMap<String, String>) {
        let PageObjectKindV1::TextFrame(frame) = &mut self.kind else { return };
        let key = frame.database_query_key();
        for run in &mut frame.runs {
            if let TextRunV1::DatabaseName { label, .. } = run {
                *label = labels.get(&key).cloned();
            }
        }
    }
}

impl TextRunV1 {
    /// Renders this text run into plain text with the supplied runtime context.
    pub(crate) fn render_plain_text(&self, context: &TextRenderContextV1) -> String {
        match self {
            Self::Literal { value } => value.clone(),
            Self::ReportTitle => context.report_title.clone(),
            Self::GeneratedDate { .. } => context.generated_date.clone(),
            Self::DatabaseName { label, .. } => label.clone().unwrap_or_default(),
            Self::PageNumber { format, include_total, .. } => {
                // Sheet numbering counts grid rows and adds a column letter; the others count pages.
                let (number, letters, total) = if format.is_sequential() {
                    (context.sequence_number, "", context.total_sequence)
                } else {
                    (context.page_number, context.page_label.as_deref().unwrap_or(""), context.total_pages)
                };
                format!(
                    "{}{}{}",
                    format.format(number),
                    letters,
                    if *include_total && total > 0 { format!(" of {}", format.format(total)) } else { String::new() }
                )
            }
        }
    }
}

/// Text frame payload composed from literal and generated text runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub(crate) struct TextFrameObjectV1 {
    /// Ordered runs that make up the frame contents.
    pub(crate) runs: Vec<TextRunV1>,
    /// Visual styling used when rendering this text frame.
    #[serde(default)]
    pub(crate) style: TextStyleV1,
    /// Optional fill color for the text frame bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) background_color: Option<String>,
    /// Optional border drawn around the text frame bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) border: Option<StrokeV1>,
    /// Overflow behavior used when text does not fit within the frame.
    #[serde(default)]
    pub(crate) overflow: TextOverflowModeV1,
}

impl TextFrameObjectV1 {
    /// Creates a page number frame: prefix, the number, then suffix.
    pub(crate) fn page_number(prefix: &str, suffix: &str, format: PageNumberFormatV1) -> Self {
        let mut runs = Vec::new();
        if !prefix.is_empty() {
            runs.push(TextRunV1::Literal { value: prefix.to_string() });
        }
        runs.push(TextRunV1::PageNumber { format, include_set_name: false, include_total: false });
        if !suffix.is_empty() {
            runs.push(TextRunV1::Literal { value: suffix.to_string() });
        }
        Self {
            runs,
            style: TextStyleV1::default(),
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::default(),
        }
    }

    /// Returns (prefix, format, suffix) when this frame is a page number widget.
    pub(crate) fn page_number_parts(&self) -> Option<(String, PageNumberFormatV1, String)> {
        let position = self
            .runs
            .iter()
            .position(|run| matches!(run, TextRunV1::PageNumber { .. }))?;
        let TextRunV1::PageNumber { format, .. } = self.runs[position] else {
            return None;
        };
        let literal = |runs: &[TextRunV1]| {
            runs.iter()
                .map(|run| match run {
                    TextRunV1::Literal { value } => value.clone(),
                    _ => String::new(),
                })
                .collect::<String>()
        };
        Some((literal(&self.runs[..position]), format, literal(&self.runs[position + 1..])))
    }

    /// Creates the report title widget a user adds to a page: the report's title, larger and bold
    /// unless the user changes it.
    pub(crate) fn report_title_widget() -> Self {
        Self {
            runs: vec![TextRunV1::ReportTitle],
            style: TextStyleV1 {
                font_size: LengthV1::points(14.0),
                bold: true,
                ..TextStyleV1::default()
            },
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::default(),
        }
    }

    /// Creates the database name widget a user adds to a page; it has no query until one is chosen.
    pub(crate) fn database_name_widget() -> Self {
        Self {
            runs: vec![TextRunV1::DatabaseName { query_id: String::new(), label: None }],
            style: TextStyleV1::default(),
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::default(),
        }
    }

    /// Returns whether this frame shows a database name, whose text the user cannot edit.
    pub(crate) fn is_database_name(&self) -> bool {
        matches!(self.runs.as_slice(), [TextRunV1::DatabaseName { .. }])
    }

    /// Returns the stored query reference of a database name frame, which may be empty or stale.
    pub(crate) fn database_query_id(&self) -> Option<&str> {
        self.runs.iter().find_map(|run| match run {
            TextRunV1::DatabaseName { query_id, .. } => Some(query_id.as_str()),
            _ => None,
        })
    }

    /// Returns the key the database name's text is stored under in render plans: the query UUID as
    /// text, or empty when the frame has no query or its stored value is not a UUID.
    pub(crate) fn database_query_key(&self) -> String {
        self.database_query_id()
            .and_then(parse_query_id)
            .map(|uuid| uuid.to_string())
            .unwrap_or_default()
    }

    /// Points a database name frame at a report query; an empty value clears it.
    pub(crate) fn set_database_query_id(&mut self, value: String) {
        for run in &mut self.runs {
            if let TextRunV1::DatabaseName { query_id, .. } = run {
                *query_id = value.clone();
            }
        }
    }

    /// Returns whether this frame shows only the report title, whose text the user cannot edit.
    pub(crate) fn is_report_title(&self) -> bool {
        matches!(self.runs.as_slice(), [TextRunV1::ReportTitle])
    }

    /// Returns this page number frame with the page set name switched on or off.
    pub(crate) fn with_page_set_name(mut self, include: bool) -> Self {
        self.set_page_set_name(include);
        self
    }

    /// Switches the page set name of a page number frame on or off.
    pub(crate) fn set_page_set_name(&mut self, include: bool) {
        for run in &mut self.runs {
            if let TextRunV1::PageNumber { include_set_name, .. } = run {
                *include_set_name = include;
            }
        }
    }

    /// Switches " of <total pages>" on a page number frame on or off.
    pub(crate) fn set_total_pages(&mut self, include: bool) {
        for run in &mut self.runs {
            if let TextRunV1::PageNumber { include_total, .. } = run {
                *include_total = include;
            }
        }
    }

    /// Returns this page number frame with the total page count switched on or off.
    pub(crate) fn with_total_pages(mut self, include: bool) -> Self {
        self.set_total_pages(include);
        self
    }

    /// Returns whether this is a page number frame that shows the total page count.
    pub(crate) fn page_number_includes_total(&self) -> bool {
        self.runs
            .iter()
            .any(|run| matches!(run, TextRunV1::PageNumber { include_total: true, .. }))
    }

    /// Returns whether this is a page number frame that shows the page set name.
    pub(crate) fn page_number_includes_set_name(&self) -> bool {
        self.runs
            .iter()
            .any(|run| matches!(run, TextRunV1::PageNumber { include_set_name: true, .. }))
    }

    /// Splits a page number frame that shows the page set name into its parts.
    ///
    /// Returns `None` for other frames, and when the page has no set name to show.
    pub(crate) fn page_number_text(
        &self,
        context: &TextRenderContextV1,
    ) -> Option<super::page_number_text::PageNumberText> {
        let set_name = context.page_set_name.as_deref().filter(|name| !name.trim().is_empty())?;
        let position = self.runs.iter().position(|run| {
            matches!(run, TextRunV1::PageNumber { include_set_name: true, .. })
        })?;
        let render = |runs: &[TextRunV1]| runs.iter().map(|run| run.render_plain_text(context)).collect();
        Some(super::page_number_text::PageNumberText {
            set_name: set_name.to_string(),
            prefix: render(&self.runs[..position]),
            number: self.runs[position].render_plain_text(context),
            suffix: render(&self.runs[position + 1..]),
        })
    }

    /// Creates a text frame containing one literal text run.
    pub(crate) fn literal(value: String) -> Self {
        Self {
            runs: vec![TextRunV1::Literal { value }],
            style: TextStyleV1::default(),
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::default(),
        }
    }

    /// Creates a text frame containing the generated report title.
    pub(crate) fn report_title() -> Self {
        Self {
            runs: vec![TextRunV1::ReportTitle],
            style: TextStyleV1::default(),
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::default(),
        }
    }

    /// Creates a text frame containing the generated date with an optional format hint.
    pub(crate) fn generated_date(format: Option<String>) -> Self {
        Self {
            runs: vec![TextRunV1::GeneratedDate { format }],
            style: TextStyleV1::default(),
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::default(),
        }
    }

    /// Renders all text runs into one plain-text string in stored order.
    pub(crate) fn render_plain_text(&self, context: &TextRenderContextV1) -> String {
        self.runs
            .iter()
            .map(|run| run.render_plain_text(context))
            .collect()
    }
}

/// Current-date payload with a stored format and the same visual fields a text frame uses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct CurrentDateObjectV1 {
    /// Optional date/time format used when rendering the current date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    /// Visual styling used when rendering the current date.
    #[serde(default)]
    pub(crate) style: TextStyleV1,
    /// Optional fill color for the object bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) background_color: Option<String>,
    /// Optional border drawn around the object bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) border: Option<StrokeV1>,
    /// Overflow behavior used when the rendered date does not fit the frame.
    #[serde(default)]
    pub(crate) overflow: TextOverflowModeV1,
}

impl CurrentDateObjectV1 {
    /// Creates a current-date object with the supplied format and default visual fields.
    pub(crate) fn new(format: Option<String>) -> Self {
        Self {
            format,
            style: TextStyleV1::default(),
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::default(),
        }
    }
}

/// Preset watermark labels exposed by the editor dropdown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum WatermarkPresetV1 {
    /// Uses the most common built-in watermark label.
    #[default]
    Confidential,
    /// Uses a draft watermark label.
    Draft,
    /// Uses an internal-use-only watermark label.
    InternalUseOnly,
    /// Uses a for-review watermark label.
    ForReview,
    /// Uses a do-not-distribute watermark label.
    DoNotDistribute,
    /// Uses a sample watermark label.
    Sample,
    /// Uses a specimen watermark label.
    Specimen,
    /// Uses a proof watermark label.
    Proof,
    /// Uses an uncontrolled-copy watermark label.
    UncontrolledCopy,
    /// Uses a preliminary watermark label.
    Preliminary,
    /// Uses a rejected watermark label.
    Rejected,
    /// Uses an approved watermark label.
    Approved,
    /// Uses a final watermark label.
    Final,
    /// Uses a private watermark label.
    Private,
    /// Uses a sensitive watermark label.
    Sensitive,
    /// Uses custom free-form watermark text.
    Custom,
}

impl WatermarkPresetV1 {
    /// Returns the preset options in the order shown in the editor dropdown.
    pub(crate) fn all() -> [Self; 16] {
        [
            Self::Custom,
            Self::Confidential,
            Self::Draft,
            Self::InternalUseOnly,
            Self::ForReview,
            Self::DoNotDistribute,
            Self::Sample,
            Self::Specimen,
            Self::Proof,
            Self::UncontrolledCopy,
            Self::Preliminary,
            Self::Rejected,
            Self::Approved,
            Self::Final,
            Self::Private,
            Self::Sensitive,
        ]
    }

    /// Returns the label shown in the editor dropdown for one preset.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Confidential => "Confidential",
            Self::Draft => "Draft",
            Self::InternalUseOnly => "Internal Use Only",
            Self::ForReview => "For Review",
            Self::DoNotDistribute => "Do Not Distribute",
            Self::Sample => "Sample",
            Self::Specimen => "Specimen",
            Self::Proof => "Proof",
            Self::UncontrolledCopy => "Uncontrolled Copy",
            Self::Preliminary => "Preliminary",
            Self::Rejected => "Rejected",
            Self::Approved => "Approved",
            Self::Final => "Final",
            Self::Private => "Private",
            Self::Sensitive => "Sensitive",
            Self::Custom => "Custom",
        }
    }

    /// Returns the built-in text string for one preset.
    pub(crate) fn default_text(self) -> Option<&'static str> {
        match self {
            Self::Custom => None,
            Self::Confidential => Some("Confidential"),
            Self::Draft => Some("Draft"),
            Self::InternalUseOnly => Some("Internal Use Only"),
            Self::ForReview => Some("For Review"),
            Self::DoNotDistribute => Some("Do Not Distribute"),
            Self::Sample => Some("Sample"),
            Self::Specimen => Some("Specimen"),
            Self::Proof => Some("Proof"),
            Self::UncontrolledCopy => Some("Uncontrolled Copy"),
            Self::Preliminary => Some("Preliminary"),
            Self::Rejected => Some("Rejected"),
            Self::Approved => Some("Approved"),
            Self::Final => Some("Final"),
            Self::Private => Some("Private"),
            Self::Sensitive => Some("Sensitive"),
        }
    }
}

/// Watermark payload used to draw a large angled page overlay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "WatermarkObjectV1Serde")]
pub(crate) struct WatermarkObjectV1 {
    /// Preset watermark choice shown in the editor dropdown.
    #[serde(default)]
    pub(crate) preset: WatermarkPresetV1,
    /// Custom text used when the preset is set to `Custom`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) text: Option<String>,
    /// Visual styling used when rendering the watermark. The font color carries the opacity as
    /// its alpha channel.
    #[serde(default)]
    pub(crate) style: TextStyleV1,
    /// Whether the watermark text should repeat across the page area.
    #[serde(default = "default_watermark_repeat")]
    pub(crate) repeat: bool,
}

/// The watermark as stored, including the opacity percentage older files kept apart from the color.
#[derive(Deserialize)]
struct WatermarkObjectV1Serde {
    #[serde(default)]
    preset: WatermarkPresetV1,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    style: TextStyleV1,
    #[serde(default)]
    opacity_percent: Option<u8>,
    #[serde(default = "default_watermark_repeat")]
    repeat: bool,
}

impl From<WatermarkObjectV1Serde> for WatermarkObjectV1 {
    fn from(raw: WatermarkObjectV1Serde) -> Self {
        let mut style = raw.style;
        // Older files kept the opacity in its own field; fold it into the color's alpha.
        if let Some(percent) = raw.opacity_percent {
            style.color = color_with_opacity_percent(&style.color, percent);
        }
        Self { preset: raw.preset, text: raw.text, style, repeat: raw.repeat }
    }
}

/// The font color of a new watermark: black at about 5% opacity.
pub(crate) const DEFAULT_WATERMARK_COLOR: &str = "#0000000d";

/// Returns `color` as `#rrggbbaa` with its alpha scaled by `percent`; unreadable colors are kept.
fn color_with_opacity_percent(color: &str, percent: u8) -> String {
    let Some(hex) = color.strip_prefix('#').filter(|hex| hex.is_ascii()) else {
        return color.to_owned();
    };
    let alpha = match hex.len() {
        6 => 255.0,
        8 => f64::from(u8::from_str_radix(&hex[6..8], 16).unwrap_or(255)),
        _ => return color.to_owned(),
    };
    let scaled = (alpha * f64::from(percent.min(100)) / 100.0).round() as u8;
    format!("#{}{scaled:02x}", &hex[..6])
}

impl WatermarkObjectV1 {
    /// Creates a default watermark object using the common confidential preset.
    pub(crate) fn new() -> Self {
        Self {
            preset: WatermarkPresetV1::Confidential,
            text: None,
            style: TextStyleV1 {
                font_size: default_watermark_font_size(),
                color: DEFAULT_WATERMARK_COLOR.to_owned(),
                ..TextStyleV1::default()
            },
            // A new watermark tiles across the page. Files that do not say keep repeat off, which is
            // what `default_watermark_repeat` gives them when read.
            repeat: true,
        }
    }

    /// Returns the text that should be rendered for the current preset.
    pub(crate) fn resolved_text(&self) -> String {
        match self.preset {
            WatermarkPresetV1::Custom => self.text.clone().unwrap_or_default(),
            preset => preset.default_text().unwrap_or_default().to_string(),
        }
    }

    /// Returns true when the watermark is currently configured for custom text.
    pub(crate) fn is_custom(&self) -> bool {
        matches!(self.preset, WatermarkPresetV1::Custom)
    }
}

/// Stores a line segment inside a page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct LineObjectV1 {
    /// Start point of the line.
    pub(crate) start: PointV1,
    /// End point of the line.
    pub(crate) end: PointV1,
    /// Stroke configuration for the line.
    pub(crate) stroke: StrokeV1,
}

impl LineObjectV1 {
    /// Creates a horizontal divider line from two x coordinates and one shared y coordinate.
    pub(crate) fn horizontal(y: LengthV1, x1: LengthV1, x2: LengthV1, stroke: StrokeV1) -> Self {
        Self {
            start: PointV1 { x: x1, y },
            end: PointV1 { x: x2, y },
            stroke,
        }
    }
}

/// Reads a stored query reference as a UUID; anything that is not one refers to no query.
pub(crate) fn parse_query_id(value: &str) -> Option<Uuid> {
    Uuid::parse_str(value.trim()).ok()
}

impl PageDefinitionV1 {
    /// Returns the UUID of the query this page set renders, if the stored value is one.
    pub(crate) fn query_uuid(&self) -> Option<Uuid> {
        self.query_id.as_deref().and_then(parse_query_id)
    }
}

impl QueryTableFrameObjectV1 {
    /// Returns the UUID of the query this table renders, if the stored value is one.
    pub(crate) fn query_uuid(&self) -> Option<Uuid> {
        parse_query_id(&self.query_id)
    }

    /// Returns the key this table's data is stored under in render plans: the UUID as text.
    ///
    /// Empty when the stored value is not a UUID, which no query data is stored under.
    pub(crate) fn query_key(&self) -> String {
        self.query_uuid().map(|uuid| uuid.to_string()).unwrap_or_default()
    }
}

/// Payload for a query table frame that binds it to a report query by UUID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct QueryTableFrameObjectV1 {
    /// UUID of the report query to render, stored under the historical `query_name` key.
    ///
    /// The value is only ever looked up as a UUID; a value that is not the UUID of a current query
    /// (such as a query name written by an older version) leaves the table without data.
    #[serde(rename = "query_name")]
    pub(crate) query_id: String,
    /// Table layout and column definitions.
    pub(crate) table: QueryTableObjectV1,
}

/// Represents a generic object placed on a page.
///
/// A widget is saved as its type name plus a `config` object it owns; see `widget_config`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PageObjectKindV1 {
    /// Image frame payload.
    ImageFrame(ImageFrameObjectV1),
    /// Text frame payload.
    TextFrame(TextFrameObjectV1),
    /// Current-date payload.
    CurrentDate(CurrentDateObjectV1),
    /// Watermark payload.
    Watermark(WatermarkObjectV1),
    /// Line object payload.
    Line(LineObjectV1),
    /// Query table frame payload.
    QueryTable(QueryTableFrameObjectV1),
    /// Chart payload.
    Chart(super::chart::ChartObjectV1),
    /// A widget this build does not know. It is not drawn on pages, and it is saved unchanged.
    Unknown(UnknownWidgetV1),
}

/// Shared wrapper around all objects placed on report pages.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PageObjectV1 {
    /// Unique ID for this object.
    pub(crate) id: String,
    /// ID of the page this object belongs to.
    pub(crate) page_id: String,
    /// Object frame stored as an origin point plus size.
    pub(crate) frame: PageFrameV1,
    /// Z-order for rendering (lower values render first).
    pub(crate) z_index: i32,
    /// Whether the object is visible.
    pub(crate) visible: bool,
    /// Whether the object is locked and cannot be moved/edited.
    pub(crate) locked: bool,
    /// The specific kind of page object.
    pub(crate) kind: PageObjectKindV1,
    /// What reading the widget's saved config found out. In memory only; never saved.
    pub(crate) load_info: WidgetLoadInfoV1,
}

impl PageObjectV1 {
    /// Creates a new page object with the given identity, bounds, and kind.
    pub(crate) fn new(id: String, page_id: String, bounds: RectV1, kind: PageObjectKindV1) -> Self {
        Self {
            id,
            page_id,
            frame: PageFrameV1::from_top_left_rect(bounds),
            z_index: 0,
            visible: true,
            locked: false,
            kind,
            load_info: WidgetLoadInfoV1::default(),
        }
    }

    /// Returns the top-left rectangle used for layout calculations.
    pub(crate) fn top_left_rect(&self) -> RectV1 {
        self.frame.to_top_left_rect()
    }
}

impl Serialize for PageObjectV1 {
    /// Serializes a page object as the fields every widget has, its type name and its `config`.
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        #[derive(Serialize)]
        struct PageObjectV1Serialized<'a> {
            id: &'a str,
            page_id: &'a str,
            frame: &'a PageFrameV1,
            #[serde(default, skip_serializing_if = "is_zero_i32")]
            z_index: i32,
            #[serde(default = "default_true", skip_serializing_if = "is_true")]
            visible: bool,
            #[serde(default, skip_serializing_if = "is_false")]
            locked: bool,
            #[serde(rename = "type")]
            type_name: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            config: Option<serde_json::Value>,
        }

        PageObjectV1Serialized {
            id: &self.id,
            page_id: &self.page_id,
            frame: &self.frame,
            z_index: self.z_index,
            visible: self.visible,
            locked: self.locked,
            type_name: self.kind.type_name(),
            config: self.kind.config_value(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PageObjectV1 {
    /// Deserializes a page object. Only the fields every widget has are read from the top level;
    /// anything else there, such as the settings an older format kept beside them, is ignored and
    /// so is never written back. The widget's own settings come from `config`.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct PageObjectV1Raw {
            id: String,
            page_id: String,
            #[serde(default)]
            frame: Option<PageFrameV1>,
            #[serde(default)]
            bounds: Option<RectV1>,
            #[serde(default)]
            z_index: i32,
            #[serde(default = "default_true")]
            visible: bool,
            #[serde(default)]
            locked: bool,
            /// The widget's type name.
            #[serde(default, rename = "type")]
            type_name: Option<String>,
            /// The older format's name for the type, kept only to read files written with it.
            #[serde(default)]
            kind: Option<String>,
            #[serde(default)]
            config: Option<serde_json::Value>,
        }

        let raw = PageObjectV1Raw::deserialize(deserializer)?;
        let frame = raw
            .frame
            .or_else(|| raw.bounds.map(PageFrameV1::from_top_left_rect))
            .ok_or_else(|| serde::de::Error::custom("page object is missing frame"))?;
        // A widget with no `type` is read from the older `kind`; its settings were saved beside the
        // host's fields, which are no longer read, so it starts from its defaults. A widget with
        // neither is kept as an unknown one so it cannot stop the page from loading.
        let (type_name, config) = match raw.type_name {
            Some(type_name) => (type_name, raw.config),
            None => (raw.kind.unwrap_or_default(), None),
        };
        let (kind, load_info) = PageObjectKindV1::load(&type_name, config.as_ref(), &frame);

        Ok(Self {
            id: raw.id,
            page_id: raw.page_id,
            frame,
            z_index: raw.z_index,
            visible: raw.visible,
            locked: raw.locked,
            kind,
            load_info,
        })
    }
}

/// Returns true when a serialized boolean field is true.
fn is_true(value: &bool) -> bool {
    *value
}

/// Returns true when a serialized boolean field is false.
fn is_false(value: &bool) -> bool {
    !*value
}

/// Returns true when a serialized i32 field is zero.
fn is_zero_i32(value: &i32) -> bool {
    *value == 0
}

/// Defines a view of a query as a table on a page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct QueryTableObjectV1 {
    pub(crate) columns: Vec<QueryTableColumnV1>,
    /// Borders drawn around and inside the table.
    #[serde(default, skip_serializing_if = "TableBordersV1::is_default")]
    pub(crate) borders: TableBordersV1,
    /// Height of the header row in points.
    #[serde(default = "default_table_header_height", skip_serializing_if = "is_default_table_header_height")]
    pub(crate) header_height: f64,
    /// Height of every body row in points.
    #[serde(default = "default_table_row_height", skip_serializing_if = "is_default_table_row_height")]
    pub(crate) row_height: f64,
    /// Fill behind the whole table; transparent when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) background_color: Option<String>,
}

/// Default body row height in points.
pub(crate) const DEFAULT_TABLE_ROW_HEIGHT_POINTS: f64 = 18.0;

/// Serde default for the body row height.
fn default_table_row_height() -> f64 {
    DEFAULT_TABLE_ROW_HEIGHT_POINTS
}

/// Returns true when the body row height is the default, so it is not written.
fn is_default_table_row_height(value: &f64) -> bool {
    (*value - DEFAULT_TABLE_ROW_HEIGHT_POINTS).abs() < f64::EPSILON
}

/// Default header row height in points.
pub(crate) const DEFAULT_TABLE_HEADER_HEIGHT_POINTS: f64 = 20.0;

/// Serde default for the header height.
fn default_table_header_height() -> f64 {
    DEFAULT_TABLE_HEADER_HEIGHT_POINTS
}

/// Returns true when the header height is the default, so it is not written.
fn is_default_table_header_height(value: &f64) -> bool {
    (*value - DEFAULT_TABLE_HEADER_HEIGHT_POINTS).abs() < f64::EPSILON
}

/// Border strokes for a table; `None` means that border is not drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TableBordersV1 {
    /// Rectangle around the whole table slice.
    pub(crate) outer: Option<StrokeV1>,
    /// Vertical lines between columns.
    pub(crate) between_columns: Option<StrokeV1>,
    /// Line between the header row and the body.
    pub(crate) header_body: Option<StrokeV1>,
    /// Horizontal lines between body rows.
    pub(crate) between_rows: Option<StrokeV1>,
}

impl Default for TableBordersV1 {
    fn default() -> Self {
        Self {
            outer: None,
            between_columns: None,
            header_body: Some(StrokeV1 {
                color: "#6b7280".to_string(),
                width: LengthV1::points(1.0),
                ..StrokeV1::default()
            }),
            between_rows: Some(StrokeV1 {
                color: "#c8ccd4".to_string(),
                width: LengthV1::points(0.5),
                ..StrokeV1::default()
            }),
        }
    }
}

impl TableBordersV1 {
    /// Returns true when the borders match the defaults, so they are not written to files.
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl QueryTableObjectV1 {
    /// Creates a new empty query table object with no columns.
    pub(crate) fn new() -> Self {
        Self {
            columns: Vec::new(),
            borders: TableBordersV1::default(),
            header_height: DEFAULT_TABLE_HEADER_HEIGHT_POINTS,
            row_height: DEFAULT_TABLE_ROW_HEIGHT_POINTS,
            background_color: None,
        }
    }
}

/// Describes where a query table column value comes from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum QueryColumnSourceV1 {
    /// Column value comes from a field returned by the query.
    Field {
        /// Optional stable source identifier from result metadata.
        source_id: Option<String>,
        /// Current or expected field name.
        name: String,
    },
    /// Column value comes from a report-defined expression.
    Expression {
        /// Expression text used to calculate the column value.
        expression: String,
    },
}

/// Defines how a column appears in a table object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct QueryTableColumnV1 {
    /// Stable ID for this saved table column.
    pub(crate) id: String,
    /// Source used to populate this column's values.
    pub(crate) source: QueryColumnSourceV1,
    /// User-visible column label.
    pub(crate) label: String,
    /// Whether this column should be shown.
    #[serde(default = "default_true")]
    pub(crate) visible: bool,
    /// Original query result name used when the column was first created.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) original_name: Option<String>,
    /// Most recent query result name matched to this saved column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_seen_name: Option<String>,
    /// Stable signature for expression-backed columns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) expression_signature: Option<String>,
    /// Last query result index matched to this saved column.
    #[serde(default)]
    pub(crate) last_seen_index: Option<usize>,
    /// Style applied to the header cell for this column.
    #[serde(default)]
    pub(crate) header_style: TableTextStylePreference,
    /// Style applied to the body cells for this column.
    #[serde(default)]
    pub(crate) body_style: TableTextStylePreference,
    /// The data type this column's values are shown as and the format for that type.
    #[serde(default, skip_serializing_if = "ColumnDataFormatV1::is_autodetect")]
    pub(crate) format: ColumnDataFormatV1,
    /// Explicit display width for this column.
    pub(crate) width: f64,
}

impl QueryTableColumnV1 {
    /// Creates a visible field-backed table column with initial name metadata.
    pub(crate) fn field(id: String, name: String, label: String) -> Self {
        Self {
            id,
            source: QueryColumnSourceV1::Field {
                source_id: None,
                name: name.clone(),
            },
            label,
            visible: true,
            original_name: Some(name.clone()),
            last_seen_name: Some(name),
            expression_signature: None,
            last_seen_index: None,
            header_style: TableTextStylePreference::default(),
            body_style: TableTextStylePreference::default(),
            format: ColumnDataFormatV1::default(),
            width: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn merging_attachments_keeps_those_other_editors_added() {
        let attachment = |hash: &str| super::ReportAttachmentV1 {
            source_hash: hash.to_string(),
            kind: super::ReportAttachmentKindV1::Image,
            mime_type: "image/png".to_string(),
            width: None,
            height: None,
            data_base64: String::new(),
            original_filename: None,
            source_file_hash: None,
            added_ms: None,
        };
        let mut report = super::ReportAttachmentsV1::default();
        report.attachments.insert("one".into(), attachment("one"));
        let mut other = super::ReportAttachmentsV1::default();
        other.attachments.insert("two".into(), attachment("two"));
        report.merge_from(other);
        assert!(report.attachments.contains_key("one") && report.attachments.contains_key("two"));
    }

    #[test]
    fn decimal_page_numbers_use_locale_digits_and_roman_ones_do_not() {
        let digits = |text: String| text.chars().filter(char::is_ascii_digit).collect::<String>();
        assert_eq!(digits(super::PageNumberFormatV1::Decimal.format(9999)), "9999");
        assert_eq!(super::PageNumberFormatV1::Decimal.format(7), "7");
        assert_eq!(super::PageNumberFormatV1::RomanUpper.format(1994), "MCMXCIV");
    }

    #[test]
    fn page_number_set_name_flag_is_omitted_when_off_and_round_trips_when_on() {
        let off = TextFrameObjectV1::page_number("Page ", "", super::PageNumberFormatV1::Decimal);
        assert!(!serde_json::to_string(&off).unwrap().contains("include_set_name"));
        assert!(!off.page_number_includes_set_name());

        let on = off.clone().with_page_set_name(true);
        let json = serde_json::to_string(&on).unwrap();
        assert!(json.contains("include_set_name"));
        let back: TextFrameObjectV1 = serde_json::from_str(&json).unwrap();
        assert!(back.page_number_includes_set_name());
        assert_eq!(back.page_number_parts(), on.page_number_parts());
    }

    #[test]
    fn page_number_text_splits_around_the_number_only_when_asked() {
        let context = TextRenderContextV1 {
            report_title: String::new(),
            generated_date: String::new(),
            sequence_number: 0,
            total_sequence: 0,
            total_pages: 0,
            page_number: 7,
            page_label: Some("B".to_string()),
            page_set_name: Some("Orders".to_string()),
        };
        let frame = TextFrameObjectV1::page_number("Page ", " end", super::PageNumberFormatV1::Decimal);
        assert!(frame.page_number_text(&context).is_none());
        let parts = frame.with_page_set_name(true).page_number_text(&context).unwrap();
        assert_eq!(parts.full(), "Orders \u{b7} Page 7B end");

        let unnamed = TextRenderContextV1 { page_set_name: Some("  ".to_string()), ..context };
        let frame = TextFrameObjectV1::page_number("", "", super::PageNumberFormatV1::Decimal).with_page_set_name(true);
        assert!(frame.page_number_text(&unnamed).is_none());
    }

    use super::{
        ColumnSizingModeV1, CurrentDateObjectV1, FrameOriginV1, HorizontalOverflowModeV1,
        ImageAssetV1, ImageFitModeV1, ImageFrameObjectV1, ImageSourceV1,
        InsetsV1, LengthUnitV1, LengthV1, LineObjectV1, PageDefinitionV1, PageFrameV1,
        PageGridPrintOrderV1, PageNumberScopeV1, PageObjectKindV1, PageObjectV1, PageOrientationV1,
        PageSetupV1, PaperSizeV1, QueryColumnSourceV1, QueryTableColumnV1, QueryTableObjectV1,
        RectV1, ReportAssetsV1, ReportAttachmentKindV1, ReportAttachmentV1, ReportAttachmentsV1,
        StrokeDashV1, StrokeV1, TextFrameObjectV1, TextOverflowModeV1, TextRenderContextV1,
        TextRunV1, VerticalOverflowModeV1, WatermarkObjectV1, WatermarkPresetV1, default_alpha,
        default_page_start_number, default_true, default_watermark_font_size,
    };
    use crate::app_settings::TableTextStylePreference;

    #[test]
    fn page_number_formats_and_widget_parts() {
        use super::PageNumberFormatV1 as F;
        assert_eq!(F::Decimal.format(7), "7");
        assert_eq!(F::RomanUpper.format(1994), "MCMXCIV");
        assert_eq!(F::RomanLower.format(4), "iv");
        // Roman cannot show zero or huge numbers, so they stay decimal.
        assert_eq!(F::RomanUpper.format(0), "0");
        // The digits follow the user's locale, so compare them without separators.
        assert_eq!(F::RomanUpper.format(4000).replace(|c: char| !c.is_ascii_digit(), ""), "4000");
        let frame = TextFrameObjectV1::page_number("Page ", " of N", F::RomanLower);
        assert_eq!(
            frame.page_number_parts(),
            Some(("Page ".to_string(), F::RomanLower, " of N".to_string()))
        );
        let context = TextRenderContextV1 {
            report_title: String::new(),
            generated_date: String::new(),
            sequence_number: 3,
            total_sequence: 0,
            total_pages: 0,
            page_number: 2,
            page_label: Some("B".to_string()),
            page_set_name: None,
        };
        let text: String = frame.runs.iter().map(|run| run.render_plain_text(&context)).collect();
        // Roman numerals count pages one by one, so the column letter is not added.
        assert_eq!(text, "Page iii of N");
        // Frames without a page number run are plain text.
        assert!(TextFrameObjectV1::literal("hi".into()).page_number_parts().is_none());
    }

    #[test]
    fn a_page_number_can_show_the_total_in_the_same_style_before_the_suffix() {
        let context = TextRenderContextV1 {
            report_title: String::new(),
            generated_date: String::new(),
            page_number: 3,
            sequence_number: 5,
            total_sequence: 20,
            total_pages: 12,
            page_label: Some("B".to_string()),
            page_set_name: None,
        };
        let render = |frame: &TextFrameObjectV1| -> String { frame.runs.iter().map(|run| run.render_plain_text(&context)).collect() };
        let off = TextFrameObjectV1::page_number("Page ", " end", super::PageNumberFormatV1::Decimal);
        assert_eq!(render(&off), "Page 3B end", "the total is off by default");
        assert!(!off.page_number_includes_total());
        let decimal = off.clone().with_total_pages(true);
        assert_eq!(render(&decimal), "Page 3B of 12 end", "sheet numbering counts grid rows");
        assert!(decimal.page_number_includes_total());
        let roman = TextFrameObjectV1::page_number("", "", super::PageNumberFormatV1::RomanLower).with_total_pages(true);
        assert_eq!(render(&roman), "v of xx", "roman numerals count pages one by one");
        let plain = TextFrameObjectV1::page_number("", "", super::PageNumberFormatV1::PlainNumbers).with_total_pages(true);
        assert_eq!(render(&plain), "5 of 20");
    }

    #[test]
    fn the_newer_paper_sizes_have_the_right_dimensions_units_and_stored_names() {
        use super::{PageUnitSystemV1, PaperSizeV1};
        let mm = |points: f64| points / 72.0 * 25.4;
        let check = |size: PaperSizeV1, width_mm: f64, height_mm: f64| {
            let (width, height) = size.points().unwrap();
            assert!((mm(width) - width_mm).abs() < 0.01 && (mm(height) - height_mm).abs() < 0.01, "{size:?}");
        };
        check(PaperSizeV1::A3, 297.0, 420.0);
        check(PaperSizeV1::B4, 250.0, 353.0);
        check(PaperSizeV1::B5, 176.0, 250.0);
        assert_eq!(PaperSizeV1::Executive.points(), Some((522.0, 756.0)));
        assert_eq!(PaperSizeV1::Statement.points(), Some((396.0, 612.0)));
        for size in [PaperSizeV1::A3, PaperSizeV1::B4, PaperSizeV1::B5] {
            assert_eq!(size.unit_system(), PageUnitSystemV1::Metric);
        }
        for size in [PaperSizeV1::Executive, PaperSizeV1::Statement] {
            assert_eq!(size.unit_system(), PageUnitSystemV1::UsCustomary);
        }
        // Stored under their lower-case names, and read back.
        let stored = serde_json::to_string(&PaperSizeV1::Statement).unwrap();
        assert_eq!(stored, r#"{"kind":"statement"}"#);
        assert_eq!(serde_json::from_str::<PaperSizeV1>(r#"{"kind":"b4"}"#).unwrap(), PaperSizeV1::B4);
    }

    #[test]
    fn a_database_name_widget_shows_its_resolved_label_and_saves_only_its_query() {
        use super::{LengthV1, PageObjectKindV1, PageObjectV1, RectV1};
        let query = uuid::Uuid::new_v4();
        let mut frame = TextFrameObjectV1::database_name_widget();
        frame.set_database_query_id(query.to_string());
        assert!(frame.is_database_name());
        let mut object = PageObjectV1::new(
            "widget-1".to_string(),
            "page-1".to_string(),
            RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(100.0), LengthV1::points(20.0)),
            PageObjectKindV1::TextFrame(frame),
        );
        let context = TextRenderContextV1 {
            report_title: String::new(),
            generated_date: String::new(),
            page_number: 1,
            total_pages: 1,
            sequence_number: 1,
            total_sequence: 1,
            page_label: None,
            page_set_name: None,
        };
        let text = |object: &PageObjectV1| match &object.kind {
            PageObjectKindV1::TextFrame(frame) => frame.render_plain_text(&context),
            _ => unreachable!(),
        };
        assert_eq!(text(&object), "", "nothing shows until the report's labels are filled in");

        let labels = std::collections::HashMap::from([(query.to_string(), "Warehouse [PUBLIC]".to_string())]);
        let mut resolved = object.clone();
        resolved.resolve_database_label(&labels);
        assert_eq!(text(&resolved), "Warehouse [PUBLIC]");

        // The text is worked out from the report each time, so only the query is saved.
        let saved = serde_json::to_string(&resolved).unwrap();
        assert!(saved.contains(&query.to_string()));
        assert!(!saved.contains("Warehouse"));

        // A stale or unassigned reference has no label.
        if let PageObjectKindV1::TextFrame(frame) = &mut object.kind {
            frame.set_database_query_id("Orders".to_string());
        }
        object.resolve_database_label(&labels);
        assert_eq!(text(&object), "");
    }

    /// The stored key of sheet numbering stays `decimal`, so older files keep their numbering.
    #[test]
    fn sheet_numbering_keeps_its_stored_key() {
        let run: TextRunV1 = serde_json::from_str(r#"{"kind":"page_number","format":"decimal"}"#).unwrap();
        assert!(matches!(run, TextRunV1::PageNumber { format: super::PageNumberFormatV1::Decimal, .. }));
        assert_eq!(serde_json::to_string(&super::PageNumberFormatV1::Decimal).unwrap(), "\"decimal\"");
        assert_eq!(serde_json::to_string(&super::PageNumberFormatV1::PlainNumbers).unwrap(), "\"plain_numbers\"");
    }

    /// Older files stored the page number run without a format.
    #[test]
    fn page_number_runs_without_a_format_load_as_decimal() {
        let run: TextRunV1 = serde_json::from_str(r#"{"kind":"page_number"}"#).unwrap();
        assert_eq!(run, TextRunV1::PageNumber { format: Default::default(), include_set_name: false, include_total: false });
    }

    /// Files saved before formats, borders and per-page-set setup existed still load with defaults.
    #[test]
    fn older_query_table_json_loads_with_default_format_and_borders() {
        let json = r##"{"columns":[{"id":"a","source":{"kind":"field","source_id":null,"name":"a"},"label":"A","width":80.0}]}"##;
        let table: QueryTableObjectV1 = serde_json::from_str(json).expect("older table loads");
        assert_eq!(table.columns.len(), 1);
        assert!(table.columns[0].format.is_autodetect());
        assert!(table.columns[0].visible);
        assert!(table.borders.is_default());
        // Defaults are not written back, so unchanged tables keep the old file shape.
        let written = serde_json::to_string(&table).unwrap();
        assert!(!written.contains("borders"));
        assert!(!written.contains("format"));
    }

    /// Confirms v5 layout defaults match the persisted file contract.
    #[test]
    fn v5_layout_defaults_use_first_implementation_choices() {
        /*
         * These defaults are intentionally boring because they are used when a
         * saved file omits optional layout details. A missing value should
         * reopen into the same practical page behavior that the first page
         * implementation writes for new reports.
         */
        assert_eq!(PageOrientationV1::default(), PageOrientationV1::Portrait);
        assert_eq!(
            ColumnSizingModeV1::default(),
            ColumnSizingModeV1::AutoFitContent
        );
        assert_eq!(TextOverflowModeV1::default(), TextOverflowModeV1::Clip);
        assert_eq!(
            VerticalOverflowModeV1::default(),
            VerticalOverflowModeV1::CreatePages
        );
        assert_eq!(
            HorizontalOverflowModeV1::default(),
            HorizontalOverflowModeV1::CreatePages
        );
        assert_eq!(
            PageGridPrintOrderV1::default(),
            PageGridPrintOrderV1::RowMajor
        );
        assert_eq!(StrokeDashV1::default(), StrokeDashV1::Solid);
        assert_eq!(PageNumberScopeV1::default(), PageNumberScopeV1::WholeReport);
    }

    /// Confirms the small serde helper defaults are stable.
    #[test]
    fn v5_serde_helper_defaults_return_expected_values() {
        /*
         * These helpers are referenced by serde attributes in later layout
         * structs. Keeping them as tiny named functions avoids repeating magic
         * numbers or closures in every field annotation.
         */
        assert!(default_true());
        assert_eq!(default_alpha(), 255);
        assert_eq!(default_page_start_number(), 1);
        assert_eq!(default_watermark_font_size(), LengthV1::points(30.0));
    }

    /// Confirms an older watermark's separate opacity is folded into its font color's alpha.
    #[test]
    fn watermark_opacity_from_older_files_becomes_the_color_alpha() {
        let older: WatermarkObjectV1 = serde_json::from_value(serde_json::json!({
            "preset": "confidential",
            "style": { "color": "#336699" },
            "opacity_percent": 50,
        }))
        .expect("older watermark parses");
        assert_eq!(older.style.color, "#33669980");

        let current: WatermarkObjectV1 = serde_json::from_value(serde_json::json!({
            "preset": "confidential",
            "style": { "color": "#336699" },
        }))
        .expect("current watermark parses");
        assert_eq!(current.style.color, "#336699", "no opacity field, so the color is as written");
        assert_eq!(WatermarkObjectV1::new().style.color, "#0000000d");
    }

    /// Confirms layout length convenience constructors set units correctly.
    #[test]
    fn v5_length_and_inset_constructors_preserve_units() {
        /*
         * Layout constructors should not convert units implicitly. Later
         * validation/rendering code can decide how to normalize values, while
         * these helpers only make authoring the persisted model less noisy.
         */
        let inches = LengthV1::inches(8.5);
        let points = LengthV1::points(72.0);
        let insets = InsetsV1::all(points);

        assert_eq!(inches.value, 8.5);
        assert_eq!(inches.unit, LengthUnitV1::In);
        assert_eq!(points.value, 72.0);
        assert_eq!(points.unit, LengthUnitV1::Pt);
        assert_eq!(insets.top, points);
        assert_eq!(insets.right, points);
        assert_eq!(insets.bottom, points);
        assert_eq!(insets.left, points);
    }

    /// Confirms the default letter portrait page setup uses correct values.
    #[test]
    fn page_setup_default_letter_portrait_uses_letter_portrait_quarter_inch_margins() {
        let setup = PageSetupV1::default_letter_portrait();

        assert_eq!(setup.paper_size, PaperSizeV1::Letter);
        assert_eq!(setup.orientation, PageOrientationV1::Portrait);
        assert_eq!(setup.margins.top.value, 0.25);
        assert_eq!(setup.margins.right.value, 0.25);
        assert_eq!(setup.margins.bottom.value, 0.25);
        assert_eq!(setup.margins.left.value, 0.25);
        assert_eq!(setup.margins.top.unit, LengthUnitV1::In);
        assert_eq!(setup.margins.right.unit, LengthUnitV1::In);
        assert_eq!(setup.margins.bottom.unit, LengthUnitV1::In);
        assert_eq!(setup.margins.left.unit, LengthUnitV1::In);
        assert!(setup.background_color.is_none());
    }

    /// Confirms page definition new_default preserves ID/name and uses letter points.
    #[test]
    fn page_definition_new_default_preserves_identity_and_uses_letter_points() {
        let page = PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string());

        assert_eq!(page.id, "page-1");
        assert_eq!(page.name, "Page 1");
        assert_eq!(page.width, 612.0);
        assert_eq!(page.height, 792.0);
    }

    /// Confirms rect_v1_new preserves position and size.
    #[test]
    fn rect_v1_new_preserves_position_and_size() {
        let rect = RectV1::new(
            LengthV1::points(10.0),
            LengthV1::points(20.0),
            LengthV1::points(300.0),
            LengthV1::points(400.0),
        );

        assert_eq!(rect.x, LengthV1::points(10.0));
        assert_eq!(rect.y, LengthV1::points(20.0));
        assert_eq!(rect.width, LengthV1::points(300.0));
        assert_eq!(rect.height, LengthV1::points(400.0));

        assert_eq!(rect.x.unit, LengthUnitV1::Pt);
        assert_eq!(rect.y.unit, LengthUnitV1::Pt);
        assert_eq!(rect.width.unit, LengthUnitV1::Pt);
        assert_eq!(rect.height.unit, LengthUnitV1::Pt);
    }

    /// Confirms origin-aware frames can round-trip through top-left drawing rectangles.
    #[test]
    fn page_frame_origin_conversions_preserve_top_left_rectangle() {
        let rect = RectV1::new(
            LengthV1::points(10.0),
            LengthV1::points(20.0),
            LengthV1::points(100.0),
            LengthV1::points(50.0),
        );

        /*
         * Rendering and hit testing still operate on top-left rectangles. The
         * saved frame can use any origin point, so converting through center
         * origin must not drift the physical object placement.
         */
        let frame =
            PageFrameV1::from_top_left_rect_with_origin(rect.clone(), FrameOriginV1::Center);
        assert_eq!(frame.origin, FrameOriginV1::Center);
        assert_eq!(frame.x, LengthV1::points(60.0));
        assert_eq!(frame.y, LengthV1::points(45.0));
        assert_eq!(frame.to_top_left_rect(), rect);
    }

    /// Confirms the default stroke is a visible, simple divider stroke.
    #[test]
    fn stroke_v1_default_is_black_one_point_solid_opaque() {
        let stroke = StrokeV1::default();

        assert_eq!(stroke.color, "#000000");
        assert_eq!(stroke.width.value, 1.0);
        assert_eq!(stroke.width.unit, LengthUnitV1::Pt);
        assert_eq!(stroke.dash, StrokeDashV1::Solid);
        assert_eq!(stroke.alpha, 255);
    }

    /// Confirms a saved widget has its type name and a versioned config object.
    #[test]
    fn page_object_serializes_with_a_type_and_a_config() {
        let object = PageObjectV1::new(
            "w1".to_string(),
            "p1".to_string(),
            RectV1::new(LengthV1::points(1.0), LengthV1::points(2.0), LengthV1::points(3.0), LengthV1::points(4.0)),
            PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                asset_id: None,
                source: ImageSourceV1::Embedded { attachment_hash: "logo".to_string() },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
                render: Default::default(),
            }),
        );

        let value = serde_json::to_value(object).unwrap();

        assert_eq!(value.get("type").and_then(|v| v.as_str()), Some("image_frame"));
        assert!(value.get("kind").is_none(), "the older tag is not written");
        let config = value.get("config").expect("the widget's settings are under config");
        assert_eq!(config.get("version").and_then(|v| v.as_u64()), Some(1));
        assert_eq!(
            config.get("source").and_then(|v| v.get("attachment_hash")).and_then(|v| v.as_str()),
            Some("logo")
        );
        assert!(value.get("source").is_none(), "the widget's settings are not among the host's fields");
    }

    /// Confirms a new table frame starts empty so result metadata can populate columns later.
    #[test]
    fn query_table_object_new_starts_with_no_columns() {
        let table = QueryTableObjectV1::new();

        assert!(table.columns.is_empty());
    }

    /// Confirms field-backed query table columns start with empty styles and zero width.
    #[test]
    fn query_table_column_field_initializes_default_styles_and_width() {
        let column = QueryTableColumnV1::field(
            "column-1".to_string(),
            "amount".to_string(),
            "Amount".to_string(),
        );

        assert_eq!(column.id, "column-1");
        assert_eq!(column.label, "Amount");
        assert_eq!(column.width, 0.0);
        assert_eq!(column.header_style, TableTextStylePreference::default());
        assert_eq!(column.body_style, TableTextStylePreference::default());
    }

    /// Confirms the shared page object constructor preserves caller data and applies safe editing defaults.
    #[test]
    fn page_object_new_sets_identity_frame_kind_and_interaction_defaults() {
        let bounds = RectV1::new(
            LengthV1::points(1.0),
            LengthV1::points(2.0),
            LengthV1::points(3.0),
            LengthV1::points(4.0),
        );
        let kind = PageObjectKindV1::TextFrame(TextFrameObjectV1 {
            runs: vec![TextRunV1::Literal {
                value: "Hello".to_string(),
            }],
            ..TextFrameObjectV1::literal(String::new())
        });
        let object =
            super::PageObjectV1::new("object-1".to_string(), "page-1".to_string(), bounds, kind);

        assert_eq!(object.id, "object-1");
        assert_eq!(object.page_id, "page-1");
        assert_eq!(object.frame.origin, FrameOriginV1::TopLeft);
        assert_eq!(object.frame.width.value, 3.0);
        assert_eq!(object.z_index, 0);
        assert!(object.visible);
        assert!(!object.locked);

        match object.kind {
            PageObjectKindV1::TextFrame(text_frame) => {
                assert_eq!(
                    text_frame.runs,
                    vec![TextRunV1::Literal {
                        value: "Hello".to_string()
                    }]
                );
            }
            _ => panic!("Expected TextFrame variant"),
        }
    }

    /// Confirms page objects save the new frame shape instead of legacy bounds.
    #[test]
    fn page_object_serializes_frame_without_legacy_bounds() {
        let object = super::PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(3.0),
                LengthV1::points(4.0),
            ),
            PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                asset_id: None,
                source: ImageSourceV1::Embedded {
                    attachment_hash: "logo".to_string(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
                render: Default::default(),
            }),
        );

        /*
         * New saves should advertise the origin-aware frame model. Leaving
         * `bounds` in fresh output would make the sidebar controls dishonest
         * because the selected origin point could not be persisted.
         */
        let value = serde_json::to_value(object).expect("Page objects should serialize.");
        assert!(
            value.get("frame").is_some(),
            "Serialized page objects should include frame geometry."
        );
        assert!(
            value.get("bounds").is_none(),
            "Serialized page objects should not write the legacy bounds field."
        );
        assert_eq!(
            value
                .get("frame")
                .and_then(|frame| frame.get("origin"))
                .and_then(|origin| origin.as_str()),
            Some("top_left")
        );
    }

    /// Confirms older `.akh` files with object bounds still load into frames.
    #[test]
    fn page_object_deserializes_legacy_bounds_as_top_left_frame() {
        let value = serde_json::json!({
            "id": "object-1",
            "page_id": "page-1",
            "bounds": {
                "x": { "value": 1.0, "unit": "pt" },
                "y": { "value": 2.0, "unit": "pt" },
                "width": { "value": 3.0, "unit": "pt" },
                "height": { "value": 4.0, "unit": "pt" }
            },
            "kind": "image_frame",
            "source": {
                "source_type": "embedded",
                "attachment_hash": "logo"
            }
        });

        /*
         * The fixture set and existing user files may still contain the first
         * page-layout draft shape. Loading them as top-left frames gives users
         * a clean upgrade path while new saves use the frame representation.
         */
        let object: super::PageObjectV1 =
            serde_json::from_value(value).expect("Legacy bounds objects should deserialize.");

        assert_eq!(object.frame.origin, FrameOriginV1::TopLeft);
        assert_eq!(object.frame.x, LengthV1::points(1.0));
        assert_eq!(object.frame.y, LengthV1::points(2.0));
        assert_eq!(object.frame.width, LengthV1::points(3.0));
        assert_eq!(object.frame.height, LengthV1::points(4.0));
    }

    /// Confirms rendering ignores hidden/other-page objects and uses deterministic ordering.
    #[test]
    fn objects_in_render_order_filters_page_visibility_and_sorts_by_z_index_then_id() {
        let mut layout = super::PageLayoutV1::default();

        layout.objects.push(super::PageObjectV1::new(
            "b".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(10.0),
                LengthV1::points(100.0),
                LengthV1::points(100.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "Object B".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        ));

        layout.objects.push(super::PageObjectV1::new(
            "a".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(20.0),
                LengthV1::points(20.0),
                LengthV1::points(100.0),
                LengthV1::points(100.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "Object A".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        ));

        let mut front_object = super::PageObjectV1::new(
            "front".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(30.0),
                LengthV1::points(30.0),
                LengthV1::points(100.0),
                LengthV1::points(100.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "Front object".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        );
        front_object.visible = false;
        layout.objects.push(front_object);

        layout.objects.push(super::PageObjectV1::new(
            "other-page".to_string(),
            "page-2".to_string(),
            RectV1::new(
                LengthV1::points(40.0),
                LengthV1::points(40.0),
                LengthV1::points(100.0),
                LengthV1::points(100.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "Other page".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        ));

        let order = layout.objects_in_render_order("page-1");

        let ids: Vec<&str> = order.iter().map(|obj| obj.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b"]);
    }

    /// Confirms image asset construction preserves the metadata needed for saved file references.
    #[test]
    fn image_asset_new_preserves_id_mime_data_and_original_filename() {
        let asset = ImageAssetV1::new(
            "logo".to_string(),
            "image/png".to_string(),
            "abc123".to_string(),
            Some("logo.png".to_string()),
        );

        assert_eq!(asset.id, "logo");
        assert_eq!(asset.mime_type, "image/png");
        assert_eq!(asset.data_base64, "abc123");
        assert_eq!(asset.original_filename, Some("logo.png".to_string()));
    }

    /// Confirms embedded images are looked up by the persisted assets map key.
    #[test]
    fn report_assets_find_image_returns_hash_map_entry_by_id() {
        let mut assets = ReportAssetsV1::default();
        assets.images.insert(
            "logo".to_string(),
            ImageAssetV1::new(
                "logo".to_string(),
                "image/png".to_string(),
                "abc123".to_string(),
                Some("logo.png".to_string()),
            ),
        );

        assert!(!assets.is_empty());

        let asset = assets
            .find_image("logo")
            .expect("The image asset inserted under the logo key should be returned.");
        assert_eq!(asset.id, "logo");
        assert_eq!(asset.mime_type, "image/png");
        assert!(assets.find_image("missing").is_none());
    }

    /// Confirms generated date runs keep their tagged representation in saved layout JSON.
    #[test]
    fn text_run_serializes_generated_date_with_kind_tag() {
        let run = TextRunV1::GeneratedDate {
            format: Some("YYYY-MM-DD".to_string()),
        };

        let value = serde_json::to_value(run).expect("Text runs should serialize to JSON.");

        assert_eq!(
            value.get("kind").and_then(|value| value.as_str()),
            Some("generated_date")
        );
        assert_eq!(
            value.get("format").and_then(|value| value.as_str()),
            Some("YYYY-MM-DD")
        );
    }

    /// Confirms every text run variant renders from literal data or the runtime context.
    #[test]
    fn text_run_render_plain_text_uses_context_values() {
        let context = TextRenderContextV1 {
page_label: None,
page_set_name: None,
            report_title: "Quarterly Report".to_string(),
            generated_date: "2026-05-30".to_string(),
            sequence_number: 0,
            total_sequence: 0,
            total_pages: 0,
            page_number: 7,
        };

        assert_eq!(
            TextRunV1::Literal {
                value: "Static".to_string()
            }
            .render_plain_text(&context),
            "Static"
        );
        assert_eq!(
            TextRunV1::ReportTitle.render_plain_text(&context),
            "Quarterly Report"
        );
        assert_eq!(
            (TextRunV1::GeneratedDate { format: None }).render_plain_text(&context),
            "2026-05-30"
        );
        assert_eq!(TextRunV1::PageNumber { format: Default::default(), include_set_name: false, include_total: false }.render_plain_text(&context), "7");
    }

    /// Confirms a text frame concatenates literal and generated runs without separators.
    #[test]
    fn text_frame_render_plain_text_concatenates_runs_in_order() {
        let context = TextRenderContextV1 {
page_label: None,
page_set_name: None,
            report_title: "Sales".to_string(),
            generated_date: "2026-05-30".to_string(),
            sequence_number: 0,
            total_sequence: 0,
            total_pages: 0,
            page_number: 3,
        };
        let frame = TextFrameObjectV1 {
            runs: vec![
                TextRunV1::Literal {
                    value: "Page ".to_string(),
                },
                TextRunV1::PageNumber { format: Default::default(), include_set_name: false, include_total: false },
                TextRunV1::Literal {
                    value: " of report ".to_string(),
                },
                TextRunV1::ReportTitle,
            ],
            ..TextFrameObjectV1::literal(String::new())
        };

        assert_eq!(frame.render_plain_text(&context), "Page 3 of report Sales");
    }

    /// Confirms the literal constructor creates the one-run frame expected by simple labels.
    #[test]
    fn text_frame_literal_constructor_creates_one_literal_run() {
        let frame = TextFrameObjectV1::literal("Hello".to_string());

        assert_eq!(frame.runs.len(), 1);
        let TextRunV1::Literal { value } = &frame.runs[0] else {
            panic!("The literal constructor should create a literal text run.");
        };
        assert_eq!(value, "Hello");
    }

    /// Confirms current-date page objects use their own serialized kind tag instead of text-frame tags.
    #[test]
    fn current_date_page_object_serializes_with_distinct_kind_tag() {
        let object = PageObjectV1::new(
            "date-object".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(20.0),
                LengthV1::points(80.0),
                LengthV1::points(24.0),
            ),
            PageObjectKindV1::CurrentDate(CurrentDateObjectV1::new(Some("YYYY-MM-DD".to_string()))),
        );
        let value = serde_json::to_value(object)
            .expect("Current-date objects should serialize to JSON cleanly.");

        assert_eq!(
            value.get("type").and_then(|value| value.as_str()),
            Some("current_date"),
            "The current-date widget must stay distinct from text frames on disk."
        );
        assert_eq!(
            value.get("config").and_then(|config| config.get("format")).and_then(|value| value.as_str()),
            Some("YYYY-MM-DD"),
            "The current-date format should round-trip through its own payload."
        );
    }

    /// Confirms watermark objects default to the expected confidential overlay settings.
    #[test]
    fn watermark_object_uses_confidential_defaults_and_serializes_kind_tag() {
        let watermark = WatermarkObjectV1::new();
        assert_eq!(
            watermark.preset,
            WatermarkPresetV1::Confidential,
            "Watermarks should start on the common confidential preset."
        );
        assert_eq!(
            watermark.resolved_text(),
            "Confidential",
            "The default preset should resolve to the matching built-in text."
        );
        assert_eq!(
            watermark.style.font_size,
            LengthV1::points(30.0),
            "Watermarks should start larger than ordinary text widgets."
        );
        assert_eq!(
            watermark.style.color, super::DEFAULT_WATERMARK_COLOR,
            "Watermarks should start faint so they behave like overlays."
        );
        assert!(watermark.repeat, "A new watermark tiles across the page.");
        assert!(!watermark.is_custom());

        let object = PageObjectV1::new(
            "watermark-object".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(20.0),
                LengthV1::points(80.0),
                LengthV1::points(24.0),
            ),
            PageObjectKindV1::Watermark(watermark),
        );
        let value = serde_json::to_value(object)
            .expect("Watermark objects should serialize to JSON cleanly.");

        assert_eq!(
            value.get("type").and_then(|value| value.as_str()),
            Some("watermark"),
            "The watermark widget should keep its own persisted type name."
        );
    }

    /// Confirms generated-value constructors create stable report title and date runs.
    #[test]
    fn text_frame_generated_value_constructors_create_expected_runs() {
        let title = TextFrameObjectV1::report_title();
        assert_eq!(title.runs, vec![TextRunV1::ReportTitle]);

        let date = TextFrameObjectV1::generated_date(Some("YYYY".to_string()));
        assert_eq!(date.runs.len(), 1);
        let TextRunV1::GeneratedDate { format } = &date.runs[0] else {
            panic!("The generated date constructor should create a generated date run.");
        };
        assert_eq!(format, &Some("YYYY".to_string()));
    }

    /// Confirms the horizontal line constructor keeps y constant while preserving both x endpoints.
    #[test]
    fn line_object_horizontal_uses_same_y_and_expected_x_values() {
        let line = LineObjectV1::horizontal(
            LengthV1::points(10.0),
            LengthV1::points(20.0),
            LengthV1::points(200.0),
            StrokeV1::default(),
        );

        assert_eq!(line.start.x.value, 20.0);
        assert_eq!(line.end.x.value, 200.0);
        assert_eq!(line.start.y.value, 10.0);
        assert_eq!(line.end.y.value, 10.0);
        assert_eq!(line.stroke, StrokeV1::default());
    }

    /// Confirms field column sources keep their source ID and name in tagged JSON.
    #[test]
    fn query_table_column_source_field_serializes_kind_name_and_source_id() {
        let source = QueryColumnSourceV1::Field {
            source_id: Some("db-id".to_string()),
            name: "amount".to_string(),
        };

        let value =
            serde_json::to_value(source).expect("Query column sources should serialize to JSON.");

        assert_eq!(
            value.get("kind").and_then(|value| value.as_str()),
            Some("field")
        );
        assert_eq!(
            value.get("source_id").and_then(|value| value.as_str()),
            Some("db-id")
        );
        assert_eq!(
            value.get("name").and_then(|value| value.as_str()),
            Some("amount")
        );
    }

    /// Confirms field-backed columns initialize matching metadata for future refreshes.
    #[test]
    fn query_table_column_field_constructor_sets_identity_names_and_visible_default() {
        let column = QueryTableColumnV1::field(
            "col-1".to_string(),
            "amount".to_string(),
            "Amount".to_string(),
        );

        assert_eq!(column.id, "col-1");
        assert_eq!(column.label, "Amount");
        assert!(column.visible);
        assert_eq!(column.original_name, Some("amount".to_string()));
        assert_eq!(column.last_seen_name, Some("amount".to_string()));

        let QueryColumnSourceV1::Field { name, .. } = &column.source else {
            panic!("The field constructor should create a field-backed source.");
        };
        assert_eq!(name, "amount");
    }

    /// Attachments from before the source file was recorded have no source, and the field is left out when saved.
    #[test]
    fn an_attachment_without_a_recorded_source_loads_with_none_and_saves_without_the_field() {
        let stored = r#"{"source_hash":"abc","kind":"image","mime_type":"image/png","data_base64":""}"#;
        let attachment: super::ReportAttachmentV1 = serde_json::from_str(stored).unwrap();
        assert_eq!(attachment.source_file_hash, None);
        assert!(!serde_json::to_string(&attachment).unwrap().contains("source_file_hash"));
        let recorded = super::ReportAttachmentV1 { source_file_hash: Some("src".into()), ..attachment };
        let json = serde_json::to_string(&recorded).unwrap();
        assert!(json.contains("\"source_file_hash\":\"src\""));
    }

    /// Confirms attachment schema round-trips with all metadata intact.
    #[test]
    fn report_attachment_schema_roundtrips_with_metadata() {
        let mut attachments = super::ReportAttachmentsV1::default();
        let attachment = super::ReportAttachmentV1 {
            source_hash: "abc123".to_string(),
            kind: super::ReportAttachmentKindV1::Image,
            mime_type: "image/png".to_string(),
            width: Some(1920),
            height: Some(1080),
            data_base64: "c29tZS1kYXRh".to_string(),
            original_filename: Some("screenshot.png".to_string()),
            source_file_hash: None,
            added_ms: None,
        };
        attachments
            .attachments
            .insert(attachment.source_hash.clone(), attachment);

        let json = serde_json::to_string(&attachments).expect("Serialization should succeed");
        let restored: super::ReportAttachmentsV1 =
            serde_json::from_str(&json).expect("Deserialization should succeed");

        assert_eq!(restored.attachments.len(), 1);
        let restored_attachment = restored
            .attachments
            .get("abc123")
            .expect("Hash lookup should succeed");
        assert_eq!(restored_attachment.source_hash, "abc123");
        assert_eq!(restored_attachment.mime_type, "image/png");
        assert_eq!(restored_attachment.width, Some(1920));
        assert_eq!(restored_attachment.height, Some(1080));
        assert_eq!(
            restored_attachment.original_filename,
            Some("screenshot.png".to_string())
        );
    }

    /// Confirms image source variants serialize with correct tags.
    #[test]
    fn image_source_serializes_linked_and_embedded_variants() {
        let embedded = super::ImageSourceV1::Embedded {
            attachment_hash: "def456".to_string(),
        };
        let linked = super::ImageSourceV1::Linked {
            path: super::ImageLinkPathV1::Absolute {
                root: super::ImagePathRootV1::Posix,
                components: vec!["path".into(), "to".into(), "image.png".into()],
            },
        };

        let embedded_value = serde_json::to_value(embedded).expect("Embedded should serialize");
        let linked_value = serde_json::to_value(linked).expect("Linked should serialize");

        assert_eq!(
            embedded_value.get("source_type").and_then(|v| v.as_str()),
            Some("embedded")
        );
        assert_eq!(
            embedded_value
                .get("attachment_hash")
                .and_then(|v| v.as_str()),
            Some("def456")
        );

        assert_eq!(
            linked_value.get("source_type").and_then(|v| v.as_str()),
            Some("linked")
        );
        assert_eq!(linked_value["path"]["kind"], "absolute");
        assert_eq!(linked_value["path"]["root"]["type"], "posix");
        assert_eq!(linked_value["path"]["components"], serde_json::json!(["path", "to", "image.png"]));
        assert!(linked_value.get("path_kind").is_none());

        let legacy: super::ImageSourceV1 = serde_json::from_value(serde_json::json!({
            "source_type": "linked",
            "path": "../images/logo.png",
            "path_kind": "relative"
        })).expect("Legacy string paths remain readable");
        assert_eq!(legacy, super::ImageSourceV1::Linked {
            path: super::ImageLinkPathV1::Relative {
                components: vec!["..".into(), "images".into(), "logo.png".into()]
            }
        });

        let legacy_windows: super::ImageSourceV1 = serde_json::from_value(serde_json::json!({
            "source_type": "linked",
            "path": "C:\\Reports\\images\\logo.png",
            "path_kind": "absolute"
        })).expect("Legacy Windows absolute paths remain readable on other hosts");
        assert_eq!(legacy_windows, super::ImageSourceV1::Linked {
            path: super::ImageLinkPathV1::Absolute {
                root: super::ImagePathRootV1::Drive { letter: 'C' },
                components: vec!["Reports".into(), "images".into(), "logo.png".into()]
            }
        });

        let legacy_mislabeled: super::ImageSourceV1 = serde_json::from_value(serde_json::json!({
            "source_type": "linked",
            "path": "C:/Reports/images/logo.png",
            "path_kind": "relative"
        })).expect("A legacy absolute path remains absolute even if its kind was stale");
        assert_eq!(legacy_mislabeled, legacy_windows);
    }

    /// Confirms image frame serializes source variants and preserves styling fields.
    #[test]
    fn image_frame_serializes_source_variants() {
        let frame_embedded = super::ImageFrameObjectV1 {
            asset_id: None,
            source: super::ImageSourceV1::Embedded {
                attachment_hash: "embedded-hash".to_string(),
            },
            background_color: Some("#ffffff".to_string()),
            opacity_percent: 80,
            fit_mode: ImageFitModeV1::Contain,
            render: Default::default(),
        };

        let frame_linked = super::ImageFrameObjectV1 {
            asset_id: None,
            source: super::ImageSourceV1::Linked {
                path: super::ImageLinkPathV1::Absolute {
                    root: super::ImagePathRootV1::Posix,
                    components: vec!["external.png".into()],
                },
            },
            background_color: None,
            opacity_percent: 100,
            fit_mode: ImageFitModeV1::Cover,
            render: Default::default(),
        };

        let embedded_json =
            serde_json::to_string(&frame_embedded).expect("Embedded frame should serialize");
        let linked_json =
            serde_json::to_string(&frame_linked).expect("Linked frame should serialize");

        let embedded_parsed: super::ImageFrameObjectV1 =
            serde_json::from_str(&embedded_json).expect("Embedded should deserialize");
        let linked_parsed: super::ImageFrameObjectV1 =
            serde_json::from_str(&linked_json).expect("Linked should deserialize");

        assert_eq!(
            frame_embedded.background_color,
            embedded_parsed.background_color
        );
        assert_eq!(
            frame_embedded.opacity_percent,
            embedded_parsed.opacity_percent
        );
        assert_eq!(frame_embedded.fit_mode, embedded_parsed.fit_mode);

        assert_eq!(
            frame_linked.background_color,
            linked_parsed.background_color
        );
        assert_eq!(frame_linked.opacity_percent, linked_parsed.opacity_percent);
        assert_eq!(frame_linked.fit_mode, linked_parsed.fit_mode);
    }

    /// Confirms that legacy image frames still deserialize when they only
    /// store the deprecated asset identifier.
    #[test]
    fn image_frame_deserializes_legacy_asset_id_only() {
        let json = serde_json::json!({
            "asset_id": "legacy-hash",
            "background_color": "#ffffff",
            "opacity_percent": 75,
            "fit_mode": "contain"
        });

        let frame: super::ImageFrameObjectV1 =
            serde_json::from_value(json).expect("Legacy image frame should deserialize");

        assert_eq!(
            frame.source,
            super::ImageSourceV1::Embedded {
                attachment_hash: String::from("legacy-hash"),
            }
        );
        assert_eq!(frame.asset_id.as_deref(), Some("legacy-hash"));
    }

    /// Confirms malformed image frames without any source data are rejected.
    #[test]
    fn image_frame_rejects_missing_source_and_asset_id() {
        let json = serde_json::json!({
            "background_color": "#ffffff",
            "opacity_percent": 75,
            "fit_mode": "contain"
        });

        let error = serde_json::from_value::<super::ImageFrameObjectV1>(json)
            .expect_err("Malformed image frame should fail to deserialize");
        assert!(
            error
                .to_string()
                .contains("missing both source and legacy asset_id"),
            "The deserializer should report a clear error when both fields are absent."
        );
    }

    /// Confirms attachment lookup uses hash as the map key.
    #[test]
    fn report_attachments_lookup_uses_hash_key() {
        let mut attachments = super::ReportAttachmentsV1::default();
        let hash = "known-hash";
        let attachment = super::ReportAttachmentV1 {
            source_hash: hash.to_string(),
            kind: super::ReportAttachmentKindV1::Image,
            mime_type: "image/jpeg".to_string(),
            data_base64: "data".to_string(),
            width: None,
            height: None,
            original_filename: None,
            source_file_hash: None,
            added_ms: None,
        };
        attachments.attachments.insert(hash.to_string(), attachment);

        assert!(attachments.attachments.contains_key(hash));
        assert!(attachments.attachments.get("missing-hash").is_none());
    }
}

/// Result of reconciling page sets with report queries after editor changes.
///
/// This payload captures the page-set changes needed to keep the renderer
/// in sync with the report's query structure.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct QueryPageSetReconciliationResultV1 {
    /// Names of newly created page sets for added queries.
    pub(crate) created_page_set_names: Vec<String>,
    /// Names of page sets that were fully removed.
    pub(crate) removed_page_set_names: Vec<String>,
    /// Count of query-table widgets that had their bindings cleared.
    pub(crate) reset_query_table_count: usize,
}

#[cfg(test)]
mod image_render_tests {
    use super::*;

    /// Image rendering settings are saved only when they differ from Normal.
    #[test]
    fn image_render_settings_round_trip_and_default_to_normal() {
        let frame = ImageFrameObjectV1 {
            asset_id: None,
            source: ImageSourceV1::Embedded { attachment_hash: "abc".to_string() },
            background_color: None,
            opacity_percent: 100,
            fit_mode: Default::default(),
            render: Default::default(),
        };
        let plain = serde_json::to_value(&frame).expect("frame should serialize");
        assert!(plain.get("render").is_none());

        let mut halftone = frame.clone();
        halftone.render = ImageRenderV1 {
            method: ImageRenderMethodV1::Halftone(HalftoneParamsV1 { lpi: 60.0, ..HalftoneParamsV1::default() }),
            dpi: 600,
        };
        let json = serde_json::to_value(&halftone).expect("frame should serialize");
        let back: ImageFrameObjectV1 = serde_json::from_value(json).expect("frame should deserialize");
        assert_eq!(back, halftone);

        let old: ImageFrameObjectV1 = serde_json::from_value(plain).expect("old frames should load");
        assert_eq!(old.render.method, ImageRenderMethodV1::Normal);
        assert_eq!(old.render.dpi, DEFAULT_IMAGE_RENDER_DPI);
    }

    /// Widgets from a newer version are found on the layout, and forgotten once saved.
    #[test]
    fn a_layout_knows_whether_it_holds_widgets_from_a_newer_version() {
        let object = |id: &str, kind: PageObjectKindV1| {
            PageObjectV1::new(
                id.to_string(),
                "p".to_string(),
                RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(1.0), LengthV1::points(1.0)),
                kind,
            )
        };
        let mut layout = PageLayoutV1::default();
        assert!(!layout.has_widgets_from_newer_version());
        layout.objects.push(object("a", PageObjectKindV1::Watermark(WatermarkObjectV1::new())));
        layout.objects.push(object(
            "b",
            PageObjectKindV1::Unknown(UnknownWidgetV1 { type_name: "x".to_string(), config: None }),
        ));
        assert!(!layout.has_widgets_from_newer_version(), "unknown widgets are saved unchanged, so nothing is lost");
        layout.objects[0].load_info.notes.push("upgraded".to_string());
        assert!(!layout.has_widgets_from_newer_version(), "upgrade notes are not a loss");
        layout.objects[0].load_info.newer_version = Some(3);
        assert!(layout.has_widgets_from_newer_version());
        assert_eq!(layout.unknown_widget_names(), ["x"]);
        layout.clear_load_warnings();
        assert!(!layout.has_widgets_from_newer_version());
        assert!(layout.objects.iter().all(|object| !object.load_info.has_warnings()), "the notes go too");
    }
}
