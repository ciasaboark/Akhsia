//! The tools that let the assistant look at an image the user attached to the chat, and put it into a report.
//!
//! Looking at an image is not gated: the user attached it to this conversation. Putting it into a report changes the
//! report, so it is planned and approved like the other page layout edits.

use akhsia_ai::agent::Execution;
use akhsia_ai::tools::{Access, Area, ToolSpec};
use relm4::gtk::glib;
use serde::Deserialize;
use serde_json::json;

use super::changes::Target;
use super::{Context, Edit, Outcome, Plan, Tool, arguments, name, object, preview, text};
use crate::state::{ReportAttachmentKindV1, ReportAttachmentV1};

#[derive(Deserialize)]
struct Attached {
    attachment_id: String,
}

#[derive(Deserialize)]
struct Use {
    report_id: u64,
    attachment_id: String,
}

pub(super) fn tools() -> Vec<Tool> {
    let attachment = || json!({ "type": "string", "description": "The id given with the image in the user's message." });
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
        Tool::edit(
            ToolSpec::action(
                "use_attached_image",
                Area::PageSets,
                Access::Create,
                "Put an image the user attached into a report, so that a page set can show it.",
                "Copies the attached image into the report as an embedded picture, which is kept with the report and never linked to a file. Returns attachment_hash. Then add an image_frame to a page set whose source is {source_type: embedded, attachment_hash}.",
                object(json!({ "report_id": { "type": "integer", "description": "The open report." }, "attachment_id": attachment() }), &["report_id", "attachment_id"]),
            ),
            use_attached_image,
        ),
    ]
}

/// Plans putting an attached image into a report as an embedded attachment, keyed by the hash of its bytes.
fn use_attached_image(context: &mut Context<'_>, input: Use) -> Result<Plan, String> {
    let (image, png) = context.app.chat_image(&input.attachment_id)?;
    let report = context.report(input.report_id)?;
    let title = report.title().to_owned();
    let hash = crate::image_support::image_source_hash(&png);
    let attachment = ReportAttachmentV1 {
        source_hash: hash.clone(),
        kind: ReportAttachmentKindV1::Image,
        mime_type: String::from("image/png"),
        width: Some(image.width),
        height: Some(image.height),
        data_base64: glib::base64_encode(&png).to_string(),
        original_filename: Some(image.name.clone()),
        source_file_hash: None,
    };
    let preview = preview("Allow the picture?", "Allow Picture", vec![
        text("The assistant wants to add the picture "),
        name(&image.name),
        text(" to the report "),
        name(&title),
        text(", where a page set can show it."),
    ]);
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::report_image(input.report_id, &hash),
            label: format!("picture \"{}\" in \"{title}\"", image.name),
            after: Some(serde_json::to_value(&attachment).map_err(|error| error.to_string())?),
        }],
        result: json!({ "attachment_hash": hash, "width": image.width, "height": image.height }),
    })
}
