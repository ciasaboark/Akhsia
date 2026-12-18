//! What the model is told about the app with each message: only what is needed to name things. Nothing from queries,
//! connections or results.

use std::fmt::Write;

use super::{AppAccess, Seen, describe_name};
use crate::state::ReportLayout;

pub(crate) fn describe_app(app: &mut dyn AppAccess, seen: &mut Seen) -> String {
    let mut text = String::new();
    let state = app.state();
    if state.loaded_reports.is_empty() {
        text.push_str("No reports are open.\n");
    } else {
        text.push_str("Open reports:\n");
    }
    for report in &state.loaded_reports {
        seen.report(report);
        let _ = write!(text, "- id {}: {}", report.id, describe_name(report));
        if state.active_report_id == Some(report.id) {
            text.push_str(", selected");
        }
        match report.report.layout {
            ReportLayout::Table => text.push_str(", table layout"),
            ReportLayout::Page => {
                let (screen, page_set) = app.page_view(report.id);
                let _ = write!(text, ", page layout, showing the {screen}");
                let name = page_set.and_then(|id| {
                    let layout = report.report.page_layout.as_ref()?;
                    layout.page_definitions.iter().find(|page| page.id == id).map(|page| (page.name.clone(), id))
                });
                if let Some((name, id)) = name {
                    let _ = write!(text, " of page set \"{name}\" (id {id})");
                }
            }
        }
        if report.dirty {
            text.push_str(", unsaved changes");
        }
        text.push('\n');
    }
    for (id, name) in seen.newly_closed(state) {
        let _ = writeln!(text, "Closed since you last heard of it: report {name} (id {id}). Calls for it are rejected.");
    }
    let editing: Vec<String> =
        app.templates().into_iter().filter(|template| template.open_in_editor).map(|template| format!("\"{}\" (id {})", template.title, template.id)).collect();
    if !editing.is_empty() {
        let _ = writeln!(text, "Open in the template editor: {}", editing.join(", "));
    }
    text.trim_end().to_owned()
}
