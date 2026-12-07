//! The tools that let the assistant look at the pictures a report holds and change them.
//!
//! The pictures are of two kinds: embedded copies, which the report keeps, and linked files, which the report points to.
//! Looking at pictures is not gated. Adding or removing an embedded copy changes the report, so it is planned and
//! approved like the other page layout edits. A picture that the user attached to the chat is always a PNG; what the
//! report keeps is the PNG as it is, or a WebP copy, optionally resized.

use akhsia_ai::agent::Execution;
use akhsia_ai::tools::{Access, Area, ToolSpec};
use relm4::gtk::glib;
use serde::Deserialize;
use serde_json::{Value, json};

use super::changes::Target;
use super::{Context, Edit, Outcome, Plan, Tool, arguments, name, object, preview, text};
use crate::assistant::chat_images::ChatImage;
use crate::image_support::{CopyFormat, DEFAULT_LOSSY_QUALITY, RenderedCopy, embedded_copy_key, get_image_display_path, render_copy};
use crate::state::{ImageSourceV1, OpenReportState, PageObjectKindV1, PageObjectV1, ReportAttachmentKindV1, ReportAttachmentV1};

#[derive(Deserialize)]
struct Attached {
    attachment_id: String,
}

#[derive(Deserialize)]
struct Report {
    report_id: u64,
}

#[derive(Deserialize)]
struct Copy {
    attachment_id: String,
    format: String,
    quality: Option<u8>,
    width: Option<u32>,
    height: Option<u32>,
}

#[derive(Deserialize)]
struct AddCopy {
    report_id: u64,
    #[serde(flatten)]
    copy: Copy,
}

#[derive(Deserialize)]
struct Remove {
    report_id: u64,
    attachment_hash: String,
}

pub(super) fn tools() -> Vec<Tool> {
    let attachment = || json!({ "type": "string", "description": "The id given with the image in the user's message." });
    let report = || json!({ "type": "integer", "description": "The open report." });
    let format = || {
        json!({
            "type": "string",
            "enum": ["as_is", "webp_lossless", "webp_lossy"],
            "description": "as_is keeps the PNG exactly as the user attached it (it cannot be resized). webp_lossless re-encodes it as lossless WebP. webp_lossy re-encodes it as lossy WebP, which is smaller; ask only if the user wants that."
        })
    };
    let copy_properties = || {
        json!({
            "attachment_id": attachment(),
            "format": format(),
            "quality": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Only with webp_lossy. Left out, it is 80, at which artifacts are not visible in most pictures." },
            "width": { "type": "integer", "minimum": 1, "description": "The width in pixels, when the picture is to be resized. Give only what the user asked for: when only one of width and height is given, the other keeps the picture's aspect ratio. Give both only when the user explicitly asked for the aspect ratio to change." },
            "height": { "type": "integer", "minimum": 1, "description": "The height in pixels, with the same rules as width." }
        })
    };
    vec![
        Tool::custom(
            ToolSpec::view(
                "view_attached_image",
                Area::PageSets,
                "Look at an image that the user attached to the chat.",
                "Returns the picture, with its name and size, so that it can be described or placed in a page set. The id comes from the user's message.",
                object(json!({ "attachment_id": attachment() }), &["attachment_id"]),
            ),
            |context, input| {
                let shown = arguments::<Attached>(input).and_then(|input| context.app.chat_image(&input.attachment_id)).map(|(image, png)| {
                    Execution::Done {
                        content: json!({ "attachment_id": image.id, "name": image.name, "width": image.width, "height": image.height }).to_string(),
                        images: vec![png],
                    }
                });
                Outcome::Done(shown.unwrap_or_else(Execution::Failed).into())
            },
        ),
        Tool::view(
            ToolSpec::view(
                "list_attached_images",
                Area::PageSets,
                "List the pictures a report holds, and the widgets that use each one.",
                "Returns each picture the report holds. An embedded picture has an attachment_hash, which an image frame uses as its source, and its file type, width and height. A linked picture is a file the report points to: it has a path and no attachment_hash, and its width and height are not given, because linked files are not read, so their size is not known. source_file_known is false for an embedded picture made before the original file was recorded; such pictures cannot be told apart from another copy of the same file. used_by lists the widgets that use each picture, as widget id and page set id. Use this to find the attachment_hash of a picture the user has already added, or to confirm that an addition went through.",
                object(json!({ "report_id": report() }), &["report_id"]),
            ),
            list_pictures,
        ),
        Tool::view(
            ToolSpec::view(
                "test_add_attached_image",
                Area::PageSets,
                "Work out the file size of a copy of an attached picture, in each format and size, without changing anything.",
                "Reports the size of the attached PNG and the size of the copy that add_attached_image would store, with its width and height. Nothing is added to a report. Use this to offer the user choices, such as a smaller copy.",
                object(copy_properties(), &["attachment_id", "format"]),
            ),
            test_copy,
        ),
        Tool::edit(
            ToolSpec::action(
                "add_attached_image",
                Area::PageSets,
                Access::Create,
                "Put an image the user attached into a report, as a copy in the chosen format and size.",
                "Adds a copy of the attached picture to the report, embedded and never linked. A copy is identified by the original file and its width and height: adding one at a size the report already has replaces that copy, and the request is refused as unchanged when the copy is identical. A copy at another size is kept alongside. Returns attachment_hash, which an image frame uses as its source as {source_type: embedded, attachment_hash}. Ask for a size only when the user asked for one, and keep the aspect ratio unless the user explicitly asked for it to change. A picture cannot be larger than 3840x2160 pixels in total.",
                object(
                    {
                        let mut properties = copy_properties();
                        properties["report_id"] = report();
                        properties
                    },
                    &["report_id", "attachment_id", "format"],
                ),
            ),
            add_copy,
        ),
        Tool::edit(
            ToolSpec::action(
                "remove_attached_image",
                Area::PageSets,
                Access::Delete,
                "Remove a picture from a report.",
                "Removes an embedded picture from the report, named by its attachment_hash. A picture that a widget still uses cannot be removed: the request is refused, and the reply lists the widgets that use it. Linked pictures are not removed by this tool; they are removed when the widgets that point to them are changed.",
                object(json!({ "report_id": report(), "attachment_hash": { "type": "string", "description": "The attachment_hash from list_attached_images." } }), &["report_id", "attachment_hash"]),
            ),
            remove_picture,
        ),
    ]
}

/// The copy's format, with its quality where the format takes one.
fn format_of(copy: &Copy) -> Result<CopyFormat, String> {
    match (copy.format.as_str(), copy.quality) {
        ("as_is", None) => Ok(CopyFormat::AsIs),
        ("as_is", Some(_)) => Err(String::from("A quality is only given for webp_lossy.")),
        ("webp_lossless", None) => Ok(CopyFormat::WebpLossless),
        ("webp_lossless", Some(_)) => Err(String::from("A quality is only given for webp_lossy.")),
        ("webp_lossy", quality) => match quality.unwrap_or(DEFAULT_LOSSY_QUALITY) {
            1..=100 => Ok(CopyFormat::WebpLossy(quality.unwrap_or(DEFAULT_LOSSY_QUALITY))),
            _ => Err(String::from("The quality must be from 1 to 100.")),
        },
        (other, _) => Err(format!("\"{other}\" is not a format. Use as_is, webp_lossless or webp_lossy.")),
    }
}

/// The size asked for. One side alone keeps the picture's aspect ratio; both sides are used as given.
fn size_of(copy: &Copy, image: &ChatImage) -> Option<(u32, u32)> {
    let scaled = |given: u32, from: u32, to: u32| -> u32 { ((u64::from(given) * u64::from(to) + u64::from(from) / 2) / u64::from(from)).max(1) as u32 };
    match (copy.width, copy.height) {
        (None, None) => None,
        (Some(width), Some(height)) => Some((width, height)),
        (Some(width), None) => Some((width, scaled(width, image.width, image.height))),
        (None, Some(height)) => Some((scaled(height, image.height, image.width), height)),
    }
}

/// The copy of an attached picture that the request describes.
fn copy_of(copy: &Copy, image: &ChatImage, png: &[u8]) -> Result<RenderedCopy, String> {
    render_copy(png, format_of(copy)?, size_of(copy, image))
}

fn list_pictures(context: &mut Context<'_>, input: Report) -> Result<Value, String> {
    let report = context.report(input.report_id)?;
    let uses = image_uses(report);
    let mut attachments: Vec<_> = report.report.attachments.attachments.values().collect();
    attachments.sort_by(|left, right| left.source_hash.cmp(&right.source_hash));
    let mut pictures: Vec<Value> = attachments
        .into_iter()
        .map(|attachment| {
            let mut shown = json!({
                "source": "embedded",
                "attachment_hash": attachment.source_hash,
                "name": attachment.original_filename,
                "file_type": attachment.mime_type,
                "source_file_known": attachment.source_file_hash.is_some(),
                "used_by": uses.get(&attachment.source_hash).cloned().unwrap_or_default(),
            });
            if let (Some(width), Some(height)) = (attachment.width, attachment.height) {
                shown["width"] = json!(width);
                shown["height"] = json!(height);
            }
            shown
        })
        .collect();
    let mut linked: Vec<(String, Vec<String>)> = Vec::new();
    for object in layout_objects(report) {
        if let PageObjectKindV1::ImageFrame(frame) = &object.kind
            && let ImageSourceV1::Linked { path } = &frame.source
        {
            let shown = get_image_display_path(path, None);
            match linked.iter_mut().find(|(known, _)| *known == shown) {
                Some(entry) => entry.1.push(widget_label(object)),
                None => linked.push((shown, vec![widget_label(object)])),
            }
        }
    }
    for (path, used_by) in linked {
        pictures.push(json!({ "source": "linked", "path": path, "used_by": used_by }));
    }
    Ok(json!({
        "pictures": pictures,
        "note": "Linked pictures are not read, so their width and height are not known.",
    }))
}

fn test_copy(context: &mut Context<'_>, input: Copy) -> Result<Value, String> {
    let (image, png) = context.app.chat_image(&input.attachment_id)?;
    let copy = copy_of(&input, &image, &png)?;
    Ok(json!({
        "name": image.name,
        "before_bytes": png.len(),
        "after_bytes": copy.bytes.len(),
        "file_type": copy.mime_type,
        "width": copy.width,
        "height": copy.height,
    }))
}

fn add_copy(context: &mut Context<'_>, input: AddCopy) -> Result<Plan, String> {
    let (image, png) = context.app.chat_image(&input.copy.attachment_id)?;
    let copy = copy_of(&input.copy, &image, &png)?;
    let key = embedded_copy_key(&image.source_file_hash, copy.width, copy.height);
    let encoded = glib::base64_encode(&copy.bytes).to_string();
    let report = context.report(input.report_id)?;
    let title = report.title().to_owned();
    let existing = report.report.attachments.attachments.get(&key).cloned();
    if existing.as_ref().is_some_and(|existing| existing.data_base64 == encoded) {
        return Err(format!(
            "The report already holds this copy of the picture, {}x{}, as attachment_hash {key}. Nothing was changed; use that hash.",
            copy.width, copy.height
        ));
    }
    let mut description = vec![
        text("The assistant wants to add the picture "),
        name(&image.name),
        text(format!(" to the report {title} at {}x{} as {}.", copy.width, copy.height, copy.mime_type)),
    ];
    if existing.is_some() {
        description.push(text(" This replaces the copy of the picture already in the report at that size, and every picture frame that shows it will show the new copy."));
    }
    let preview = preview("Allow the picture?", "Allow Picture", description);
    let attachment = ReportAttachmentV1 {
        source_hash: key.clone(),
        kind: ReportAttachmentKindV1::Image,
        mime_type: copy.mime_type.to_owned(),
        width: Some(copy.width),
        height: Some(copy.height),
        data_base64: encoded,
        original_filename: Some(image.name.clone()),
        source_file_hash: Some(image.source_file_hash.clone()),
        // Set when the change is written, so that the plan does not change between being planned and approved.
        added_ms: None,
    };
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::report_image(input.report_id, &key),
            label: format!("picture \"{}\" at {}x{} in \"{title}\"", image.name, copy.width, copy.height),
            after: Some(serde_json::to_value(&attachment).map_err(|error| error.to_string())?),
        }],
        result: json!({
            "attachment_hash": key,
            "width": copy.width,
            "height": copy.height,
            "file_type": copy.mime_type,
            "replaced": existing.is_some(),
        }),
    })
}

fn remove_picture(context: &mut Context<'_>, input: Remove) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    let title = report.title().to_owned();
    if !report.report.attachments.attachments.contains_key(&input.attachment_hash) {
        return Err(format!("The report has no picture with attachment_hash {}.", input.attachment_hash));
    }
    let users = image_uses(report).remove(&input.attachment_hash).unwrap_or_default();
    if !users.is_empty() {
        return Err(format!(
            "The picture {} cannot be removed because widgets still use it: {}. This request was refused. It was not denied by the user. To remove the picture, do one of these, then ask again:\n1. Edit those widgets so they no longer use this picture, then request its removal again.\n2. Delete those widgets, then request its removal again.\n3. Abandon removing the picture.",
            input.attachment_hash,
            users.join(", ")
        ));
    }
    let preview = preview("Allow removing the picture?", "Allow Removal", vec![
        text("The assistant wants to remove a picture from the report "),
        name(&title),
        text("."),
    ]);
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::report_image(input.report_id, &input.attachment_hash),
            label: format!("picture {} removed from \"{title}\"", input.attachment_hash),
            after: None,
        }],
        result: json!({ "removed": input.attachment_hash }),
    })
}

/// The objects of the report's page layout, or none when it has no layout.
fn layout_objects(report: &OpenReportState) -> Vec<&PageObjectV1> {
    report.report.page_layout.as_ref().map(|layout| layout.objects.iter().collect()).unwrap_or_default()
}

/// A widget as it is named to the assistant: its id and its page set.
fn widget_label(object: &PageObjectV1) -> String {
    format!("{} on page set {}", object.id, object.page_id)
}

/// For each embedded picture, the widgets that use it.
fn image_uses(report: &OpenReportState) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut uses: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for object in layout_objects(report) {
        if let PageObjectKindV1::ImageFrame(frame) = &object.kind
            && let Some(hash) = frame.source.attachment_hash()
        {
            uses.entry(hash.to_owned()).or_default().push(widget_label(object));
        }
    }
    uses
}
