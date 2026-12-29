//! Making, changing and deleting saved templates. A template open in the template editor is left to the user.

use akhsia_ai::agent::{ChangeKind, ChangeLine, Detail};
use akhsia_ai::tools::{Access, Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::widget_reference::check_chart_style;
use super::page_edits::{MAX_WIDGETS, changed_widget, describe_widget, keep_links, page_setup, read_widget, shown, sized, unused_id};
use super::stored::Need;
use super::{AppAccess, Context, Edit, Plan, Target, Tool, change_list, hide_folders, name, named, object, preview, report_property, text};
use crate::state::default_page_report::build_default_page_layout_for_query_with_uuid;
use crate::state::template::{
    AktFileV1, TEMPLATE_FORMAT_VERSION, TEMPLATE_KIND, TemplateCreatedWith, TemplateExportOptions, TemplateInfoV1, build_template,
    clean_description, clean_title, validate_template,
};
use crate::state::{PageLayoutV1, PageObjectV1, PageSetupV1, ReportAttachmentsV1};

/// A template as a change keeps it. Its picture and when it was last saved follow from the rest.
pub(super) fn value_of(file: &AktFileV1) -> Result<Value, String> {
    let mut file = file.clone();
    file.thumbnail = None;
    file.template.updated_ms = 0;
    serde_json::to_value(file).map_err(|_| String::from("The template cannot be recorded."))
}

/// The template a call is about.
fn editable(context: &Context<'_>, id: &str) -> Result<AktFileV1, String> {
    let Some(file) = context.found.template(id)? else {
        return Err(format!("This tool call was automatically rejected because there is no template with id {id}. It may have been deleted. Use list_templates."));
    };
    if is_open(context.app, id) {
        return Err(format!(
            "This tool call was automatically rejected because the template \"{}\" is open in the template editor, where the user is working on it. Ask them to close it first.",
            file.template.title
        ));
    }
    Ok(file.clone())
}

/// Whether a template is open in the template editor.
pub(super) fn is_open(app: &dyn AppAccess, id: &str) -> bool {
    app.open_templates().iter().any(|(open, _)| open == id)
}

/// Why a change of a template cannot be taken back at the moment.
pub(crate) fn not_now(app: &dyn AppAccess, target: &Target) -> Result<(), String> {
    match target {
        Target::Template { template_id } if is_open(app, template_id) => Err(String::from("The template is open in the template editor. Close it and try again.")),
        _ => Ok(()),
    }
}

fn free_title(context: &Context<'_>, wanted: &str, except: Option<&str>) -> Result<String, String> {
    let wanted = clean_title(wanted);
    if wanted.is_empty() {
        return Err(String::from("A template needs a title."));
    }
    if context.found.templates()?.iter().any(|template| template.title == wanted && Some(template.id.as_str()) != except) {
        return Err(format!("There already is a template titled \"{wanted}\"."));
    }
    Ok(wanted)
}

/// New widgets, with ids that nothing in `objects` has.
fn new_widgets(page_set_id: &str, objects: &[PageObjectV1], given: Vec<Value>) -> Result<Vec<PageObjectV1>, String> {
    let mut ids: Vec<String> = objects.iter().map(|object| object.id.clone()).collect();
    let mut top = objects.iter().map(|object| object.z_index).max().unwrap_or(0);
    let mut added = Vec::new();
    for given in given {
        let Value::Object(mut fields) = given else { return Err(String::from("Each widget is an object.")) };
        let id = unused_id("widget", ids.iter().map(String::as_str));
        ids.push(id.clone());
        fields.insert("id".into(), json!(id));
        fields.insert("page_id".into(), json!(page_set_id));
        if !fields.contains_key("z_index") {
            top = top.saturating_add(1);
            fields.insert("z_index".into(), json!(top));
        }
        if let Some(config) = fields.get_mut("config") {
            keep_links(config, None)?;
        }
        let fields = Value::Object(fields);
        check_chart_style(&fields, None)?;
        added.push(read_widget(&fields)?);
    }
    Ok(added)
}

fn set_up(layout: &mut PageLayoutV1, setup: PageSetupV1) {
    layout.page_setup = setup.clone();
    if let Some(page) = layout.page_definitions.first_mut() {
        sized(page, setup);
    }
}

fn setting_of(object: &PageObjectV1) -> Value {
    let mut value = json!({ "frame": object.frame, "config": object.kind.config_value() });
    hide_folders(&mut value);
    value
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FromPageSet {
    report_id: u64,
    page_set_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    title: String,
    #[serde(default)]
    description: String,
    from_page_set: Option<FromPageSet>,
    page_setup: Option<Value>,
    #[serde(default)]
    widgets: Vec<Value>,
}

fn blank(title: &str) -> AktFileV1 {
    let mut page_layout = build_default_page_layout_for_query_with_uuid(title.to_owned(), None);
    page_layout.objects.clear();
    page_layout.last_page_set_id = None;
    page_layout.page_definitions.truncate(1);
    for page in &mut page_layout.page_definitions {
        page.query_id = None;
    }
    AktFileV1 {
        format_version: TEMPLATE_FORMAT_VERSION,
        kind: TEMPLATE_KIND.to_owned(),
        created_with: TemplateCreatedWith { app_name: "Akhsia".to_owned(), app_version: env!("CARGO_PKG_VERSION").to_owned() },
        template: TemplateInfoV1 { title: title.to_owned(), description: String::new(), author: None, created_ms: 0, updated_ms: 0 },
        page_layout,
        attachments: ReportAttachmentsV1::default(),
        thumbnail: None,
    }
}

fn create(context: &mut Context<'_>, input: Create) -> Result<Plan, String> {
    let title = free_title(context, &input.title, None)?;
    if input.widgets.len() > MAX_WIDGETS {
        return Err(format!("Give at most {MAX_WIDGETS} widgets."));
    }
    let mut file = match &input.from_page_set {
        None => blank(&title),
        Some(from) => {
            let report = context.report(from.report_id)?;
            let layout = report.report.page_layout.as_ref().ok_or("The report has no page layout.")?;
            // Linked images are left out: where the user's files are is not the template's to carry.
            let options = TemplateExportOptions { include_author: false, keep_linked_images: false, ..TemplateExportOptions::default() };
            build_template(layout, &report.report.attachments, &from.page_set_id, &title, "", None, &options, 0, None)?.0
        }
    };
    file.template.description = clean_description(&input.description);
    if let Some(given) = &input.page_setup {
        let setup = page_setup(given)?;
        set_up(&mut file.page_layout, setup);
    }
    let page_set_id = file.page_layout.page_definitions.first().ok_or("A template needs a page.")?.id.clone();
    let added = new_widgets(&page_set_id, &file.page_layout.objects, input.widgets)?;
    file.page_layout.objects.extend(added);
    validate_template(&file)?;

    let mut preview = preview("Allow new template?", "Allow New Template", vec![text("The assistant wants to save the new template "), name(&title), text(".")]);
    let mut lines = vec![ChangeLine::new(ChangeKind::Add, format!("Template {title}"))];
    lines.extend(file.page_layout.objects.iter().map(|object| ChangeLine::new(ChangeKind::Add, describe_widget(object))));
    preview.details.push(change_list(lines));
    let result = json!({ "created": title, "note": "Use list_templates for its id." });
    Ok(Plan { preview, edits: vec![Edit { target: Target::new_template(), label: format!("New template \"{title}\""), after: Some(value_of(&file)?) }], result })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    template_id: String,
    title: Option<String>,
    description: Option<String>,
    page_setup: Option<Value>,
    #[serde(default)]
    add_widgets: Vec<Value>,
    #[serde(default)]
    edit_widgets: Vec<Value>,
    #[serde(default)]
    delete_widgets: Vec<String>,
}

fn edit(context: &mut Context<'_>, input: Change) -> Result<Plan, String> {
    let mut file = editable(context, &input.template_id)?;
    let before = value_of(&file)?;
    let was = file.template.title.clone();
    if [input.add_widgets.len(), input.edit_widgets.len(), input.delete_widgets.len()].iter().sum::<usize>() > MAX_WIDGETS {
        return Err(format!("Change at most {MAX_WIDGETS} widgets at once."));
    }
    let mut lines = Vec::new();
    let mut details = Vec::new();
    if let Some(wanted) = &input.title {
        file.template.title = free_title(context, wanted, Some(&input.template_id))?;
        if file.template.title != was {
            lines.push(ChangeLine::modified("Title", &was, &file.template.title));
        }
    }
    if let Some(wanted) = &input.description {
        let wanted = clean_description(wanted);
        if wanted != file.template.description {
            lines.push(ChangeLine::modified("Description", &file.template.description, &wanted));
            file.template.description = wanted;
        }
    }
    if let Some(given) = &input.page_setup {
        let setup = page_setup(given)?;
        let old = file.page_layout.page_definitions.first().and_then(|page| page.setup.clone()).unwrap_or_else(|| file.page_layout.page_setup.clone());
        if setup != old {
            details.push(Detail::Diff { label: "Page setup".into(), old: shown(&json!(old)), new: shown(&json!(setup)) });
            set_up(&mut file.page_layout, setup);
        }
    }
    for id in &input.delete_widgets {
        let index = file.page_layout.objects.iter().position(|object| object.id == *id).ok_or_else(|| format!("The template has no widget {id}."))?;
        let gone = file.page_layout.objects.remove(index);
        if gone.locked {
            return Err(format!("Widget {id} is locked."));
        }
        lines.push(ChangeLine::new(ChangeKind::Delete, describe_widget(&gone)));
    }
    for given in &input.edit_widgets {
        let fields = given.as_object().ok_or("Each widget is an object.")?;
        let id = fields.get("id").and_then(Value::as_str).ok_or("Each changed widget needs its id.")?;
        let place = file.page_layout.objects.iter_mut().find(|object| object.id == id).ok_or_else(|| format!("The template has no widget {id}."))?;
        let new = changed_widget(place, fields)?;
        details.push(Detail::Diff { label: describe_widget(&new), old: shown(&setting_of(place)), new: shown(&setting_of(&new)) });
        lines.push(ChangeLine::new(ChangeKind::Modify, describe_widget(&new)));
        *place = new;
    }
    let page_set_id = file.page_layout.page_definitions.first().ok_or("The template has no page.")?.id.clone();
    for object in new_widgets(&page_set_id, &file.page_layout.objects, input.add_widgets)? {
        lines.push(ChangeLine::new(ChangeKind::Add, describe_widget(&object)));
        details.push(Detail::Diff { label: describe_widget(&object), old: String::new(), new: shown(&setting_of(&object)) });
        file.page_layout.objects.push(object);
    }
    let after = value_of(&file)?;
    if after == before {
        return Err(String::from("Nothing would change: the call gives no value that differs from the current one. Give title, description, page_setup, add_widgets, edit_widgets or delete_widgets, with a new value. get_template shows the current values."));
    }
    validate_template(&file)?;
    let mut preview = preview("Allow template edit?", "Allow Template Edit", vec![text("The assistant wants to edit the saved template "), name(&was), text(".")]);
    if !lines.is_empty() {
        preview.details.push(change_list(lines));
    }
    preview.details.extend(details);
    Ok(Plan {
        preview,
        edits: vec![Edit { target: Target::template(&input.template_id), label: format!("Template \"{was}\""), after: Some(after) }],
        result: json!({ "changed": true }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delete {
    template_id: String,
}

fn delete(context: &mut Context<'_>, input: Delete) -> Result<Plan, String> {
    let title = editable(context, &input.template_id)?.template.title;
    let mut preview = preview("Allow deleting a template?", "Delete Template", vec![text("The assistant wants to delete the template "), name(&title), text(".")]);
    preview.destructive = true;
    Ok(Plan {
        preview,
        edits: vec![Edit { target: Target::template(&input.template_id), label: format!("Deleted template \"{title}\""), after: None }],
        result: json!({ "deleted": true }),
    })
}

/// The template a call is about, and the list, for whether a new title is free.
fn one_and_the_list(input: &Value) -> Vec<Need> {
    let mut needs = named("template_id", Need::Template)(input);
    if input["title"].is_string() {
        needs.push(Need::Templates);
    }
    needs
}

pub(super) fn tools() -> Vec<Tool> {
    let template = || json!({ "type": "string", "description": "The id of a template, from list_templates." });
    let widgets = || json!({ "type": "array", "items": { "type": "object" }, "description": "Widgets as get_widget_reference describes them. Templates have no queries." });
    let setup = || json!({ "type": "object", "description": "A whole page setup, as get_template shows it." });
    let source = object(json!({ "report_id": report_property(), "page_set_id": { "type": "string" } }), &["report_id", "page_set_id"]);
    vec![
        Tool::edit(
            ToolSpec::action(
                "create_template",
                Area::Templates,
                Access::Create,
                "Save a new page set template.",
                "Saves a new template: empty, with the widgets given, or made from a page set of an open report, which loses its queries and linked images.",
                object(json!({ "title": { "type": "string" }, "description": { "type": "string" }, "from_page_set": source, "page_setup": setup(), "widgets": widgets() }), &["title"]),
            ),
            create,
        )
        .needing(|_| vec![Need::Templates]),
        Tool::edit(
            ToolSpec::action(
                "edit_template",
                Area::Templates,
                Access::Edit,
                "Change a saved template.",
                "Changes a template that is not open in the editor. edit_widgets entries name a widget id and what changes.",
                object(json!({ "template_id": template(), "title": { "type": "string" }, "description": { "type": "string" }, "page_setup": setup(), "add_widgets": widgets(), "edit_widgets": widgets(), "delete_widgets": { "type": "array", "items": { "type": "string" } } }), &["template_id"]),
            ),
            edit,
        )
        .needing(one_and_the_list),
        Tool::edit(
            ToolSpec::action("delete_template", Area::Templates, Access::Delete, "Delete a saved template.", "Deletes a template that is not open in the editor.", object(json!({ "template_id": template() }), &["template_id"])),
            delete,
        )
        .needing(named("template_id", Need::Template)),
    ]
}
