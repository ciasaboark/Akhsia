//! The window that sets up one connection: its credentials, defaults and limits.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use akhsia_ai::connection::{Connection, ConnectionKind, Deployment};
use akhsia_ai::limits::TokenTotals;
use akhsia_ai::model::ReasoningLevel;
use akhsia_ai::provider::ModelInfo;
use akhsia_ai::providers::azure_openai::models_of;
use relm4::gtk;
use relm4::gtk::glib;

use super::connection_draft::ConnectionDraft;
use super::usage_series::Range;
use crate::application_database::assistant::{DayUsage, StoredSecrets};
use crate::assistant::service::{AssistantService, today};
use crate::assistant::status::usage_summary;

const AUTOMATIC: &str = "Choose automatically";
const NO_LEVEL: &str = "Provider default";

/// What the window is working on.
pub(super) struct Editing {
    pub(super) base: Connection,
    pub(super) secrets: StoredSecrets,
    pub(super) draft: ConnectionDraft,
    models: Vec<ModelInfo>,
    pub(super) is_new: bool,
}

#[derive(Clone)]
struct Widgets {
    model: adw::ComboRow,
    model_warning: adw::ActionRow,
    reasoning: adw::ComboRow,
    result: gtk::Label,
}

/// The reasoning levels offered for the chosen model, after the choice of not saying.
fn levels_of(models: &[ModelInfo], model: Option<&str>) -> Vec<ReasoningLevel> {
    let chosen = model.and_then(|id| models.iter().find(|model| model.id == id));
    match chosen {
        Some(model) => model.reasoning_levels.clone(),
        None => {
            let mut levels: Vec<ReasoningLevel> = Vec::new();
            for level in ReasoningLevel::ALL {
                if models.iter().any(|model| model.reasoning_levels.contains(&level)) {
                    levels.push(level);
                }
            }
            levels
        }
    }
}

fn model_ids(editing: &Editing) -> Vec<String> {
    let mut ids: Vec<String> = editing.models.iter().map(|model| model.id.clone()).collect();
    // A chosen model stays listed even when the provider no longer offers it.
    if let Some(chosen) = &editing.draft.model
        && !ids.contains(chosen)
    {
        ids.insert(0, chosen.clone());
    }
    ids
}

/// Offers the models of the deployments as they are typed, which is what an Azure resource offers.
fn refresh_deployment_models(widgets: &Widgets, editing: &Rc<RefCell<Editing>>) {
    let models = models_of(&editing.borrow().draft.deployments);
    editing.borrow_mut().models = models;
    show_models(widgets, editing);
}

/// Fills the model and reasoning lists from what is being edited.
fn show_models(widgets: &Widgets, editing: &Rc<RefCell<Editing>>) {
    // The lists are replaced without the lock held, as replacing them reports a selection.
    let (ids, chosen) = {
        let editing = editing.borrow();
        (model_ids(&editing), editing.draft.model.clone())
    };
    let mut names = vec![AUTOMATIC];
    names.extend(ids.iter().map(String::as_str));
    let selected = chosen.as_ref().and_then(|chosen| ids.iter().position(|id| id == chosen)).map_or(0, |index| index + 1);
    widgets.model.set_model(Some(&gtk::StringList::new(&names)));
    widgets.model.set_selected(u32::try_from(selected).unwrap_or(0));
    editing.borrow_mut().draft.model = chosen;
    show_model_details(widgets, editing);
}

fn show_model_details(widgets: &Widgets, editing: &Rc<RefCell<Editing>>) {
    let (levels, reasoning, no_tools) = {
        let editing = editing.borrow();
        let model = editing.draft.model.as_deref();
        let no_tools = model
            .and_then(|id| editing.models.iter().find(|model| model.id == id))
            .is_some_and(|model| model.supports_tools == Some(false));
        (levels_of(&editing.models, model), editing.draft.reasoning, no_tools)
    };
    widgets.model_warning.set_visible(no_tools);
    let mut names = vec![NO_LEVEL];
    names.extend(levels.iter().map(|level| level.label()));
    let selected = reasoning.and_then(|level| levels.iter().position(|offered| *offered == level)).map_or(0, |index| index + 1);
    widgets.reasoning.set_visible(!levels.is_empty());
    widgets.reasoning.set_model(Some(&gtk::StringList::new(&names)));
    widgets.reasoning.set_selected(u32::try_from(selected).unwrap_or(0));
    editing.borrow_mut().draft.reasoning = reasoning.filter(|level| levels.contains(level));
}

fn entry(row: &impl IsA<gtk::Editable>, text: &str, editing: &Rc<RefCell<Editing>>, set: fn(&mut ConnectionDraft, String)) {
    row.set_text(text);
    let editing = editing.clone();
    row.connect_changed(move |row| set(&mut editing.borrow_mut().draft, row.text().to_string()));
}

fn credentials_group(editing: &Rc<RefCell<Editing>>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("Connection").build();
    let (kind, draft) = {
        let editing = editing.borrow();
        (editing.base.kind, editing.draft.clone())
    };
    match kind {
        ConnectionKind::Ollama | ConnectionKind::OpenAiCompatible => {
            let name = adw::EntryRow::builder().title("Name").build();
            entry(&name, &draft.name, editing, |draft, text| draft.name = text);
            group.add(&name);
            let server = adw::EntryRow::builder().title("Server address").build();
            entry(&server, &draft.server, editing, |draft, text| draft.server = text);
            group.add(&server);
            let token = adw::PasswordEntryRow::builder().title("API token (optional)").build();
            entry(&token, &draft.api_key, editing, |draft, text| draft.api_key = text);
            group.add(&token);
            // The saved token is never shown: only whether there is one.
            let saved = !editing.borrow().secrets.api_key.is_empty();
            group.set_description(Some(if saved {
                "API token set. Enter a new value to overwrite the saved value."
            } else if kind == ConnectionKind::OpenAiCompatible {
                "No API token is set. Leave this blank if the server does not need one. The address is where the API is, such as http://10.0.0.5:8000/v1."
            } else {
                "No API token is set. Leave this blank if the server does not need one."
            }));
        }
        ConnectionKind::Claude | ConnectionKind::OpenAiApiKey => {
            let key = adw::PasswordEntryRow::builder().title("API key").build();
            entry(&key, &draft.api_key, editing, |draft, text| draft.api_key = text);
            group.add(&key);
            group.set_description(Some("The key is stored on this computer, in a file only you can read. It is not encrypted."));
        }
        ConnectionKind::AzureOpenAi => {
            let name = adw::EntryRow::builder().title("Name").build();
            entry(&name, &draft.name, editing, |draft, text| draft.name = text);
            group.add(&name);
            let address = adw::EntryRow::builder().title("Resource address").build();
            entry(&address, &draft.server, editing, |draft, text| draft.server = text);
            group.add(&address);
            let key = adw::PasswordEntryRow::builder().title("API key").build();
            entry(&key, &draft.api_key, editing, |draft, text| draft.api_key = text);
            group.add(&key);
            group.set_description(Some(
                "The address of your Azure OpenAI resource, such as https://<resource>.openai.azure.com/openai/v1/. The key is stored on this computer, in a file only you can read. It is not encrypted.",
            ));
        }
        // Filled in once the rest of the window exists.
        ConnectionKind::OpenAiSignIn => {}
    }
    group
}

/// What the deployments list needs to rebuild itself after a change.
#[derive(Clone)]
struct DeploymentList {
    group: adw::PreferencesGroup,
    rows: Rc<RefCell<Vec<adw::ActionRow>>>,
    editing: Rc<RefCell<Editing>>,
    widgets: Widgets,
    parent: gtk::Window,
}

/// Asks for a deployment's name and the model it runs. `current` is the deployment being edited, or `None` for a new
/// one. Save stays off until both are filled in; the values are trimmed before they are passed on.
fn deployment_dialog(parent: &gtk::Window, current: Option<Deployment>, on_save: impl Fn(Deployment) + 'static) {
    let editing_one = current.is_some();
    let start = current.unwrap_or_default();
    let (heading, accept, accept_label) = if editing_one { ("Edit Deployment", "save", "Save") } else { ("Add Deployment", "add", "Add") };
    let dialog = adw::MessageDialog::new(Some(parent), Some(heading), Some("Use the name and model exactly as your Azure resource shows them."));
    let name = adw::EntryRow::builder().title("Deployment name").build();
    name.set_text(&start.name);
    let model = adw::EntryRow::builder().title("Model it runs").build();
    model.set_text(&start.model);
    let fields = adw::PreferencesGroup::new();
    fields.add(&name);
    fields.add(&model);
    dialog.set_extra_child(Some(&fields));
    dialog.add_responses(&[("cancel", "Cancel"), (accept, accept_label)]);
    dialog.set_response_appearance(accept, adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some(accept));
    dialog.set_close_response("cancel");
    let check: Rc<dyn Fn()> = {
        let (dialog, name, model) = (dialog.clone(), name.clone(), model.clone());
        Rc::new(move || dialog.set_response_enabled(accept, !name.text().trim().is_empty() && !model.text().trim().is_empty()))
    };
    check();
    name.connect_changed({
        let check = check.clone();
        move |_| check()
    });
    model.connect_changed(move |_| check());
    dialog.connect_response(None, move |_, response| {
        if response == accept {
            on_save(Deployment { name: name.text().trim().to_owned(), model: model.text().trim().to_owned() });
        }
    });
    dialog.present();
}

/// Rebuilds the deployments list, with one row each: the deployment's name, the model it runs, and buttons to edit or
/// remove it. The rows always match what is being edited.
fn rebuild_deployments(list: &DeploymentList) {
    for row in list.rows.borrow_mut().drain(..) {
        list.group.remove(&row);
    }
    let count = list.editing.borrow().draft.deployments.len();
    for index in 0..count {
        let Deployment { name, model } = list.editing.borrow().draft.deployments[index].clone();
        let row = adw::ActionRow::builder()
            .title(if name.trim().is_empty() { "Unnamed deployment" } else { name.as_str() })
            .subtitle(if model.trim().is_empty() { "No model yet" } else { model.as_str() })
            .use_markup(false)
            .build();
        let edit = gtk::Button::builder().icon_name("document-edit-symbolic").valign(gtk::Align::Center).tooltip_text("Edit this deployment").css_classes(["flat"]).build();
        let remove = gtk::Button::builder().icon_name("user-trash-symbolic").valign(gtk::Align::Center).tooltip_text("Remove this deployment").css_classes(["flat"]).build();
        row.add_suffix(&edit);
        row.add_suffix(&remove);
        edit.connect_clicked({
            let list = list.clone();
            move |_| {
                let current = list.editing.borrow().draft.deployments[index].clone();
                let list = list.clone();
                deployment_dialog(&list.parent.clone(), Some(current), move |deployment| {
                    list.editing.borrow_mut().draft.deployments[index] = deployment;
                    deployments_changed(&list);
                });
            }
        });
        remove.connect_clicked({
            let list = list.clone();
            move |_| {
                list.editing.borrow_mut().draft.deployments.remove(index);
                deployments_changed(&list);
            }
        });
        list.group.add(&row);
        list.rows.borrow_mut().push(row);
    }
}

/// Brings the model list and the deployments list up to date after a deployment was added, changed or removed.
fn deployments_changed(list: &DeploymentList) {
    refresh_deployment_models(&list.widgets, &list.editing);
    rebuild_deployments(list);
}

/// The deployments of an Azure resource, with a button that asks for a new one in a dialog.
fn deployments_group(parent: &gtk::Window, editing: &Rc<RefCell<Editing>>, widgets: &Widgets) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Deployments")
        .description("Each deployment is named as it is in your Azure resource, with the model it runs. The model decides what the assistant can do with it.")
        .build();
    let add = gtk::Button::builder().label("Add Deployment").css_classes(["flat", "caption"]).valign(gtk::Align::Center).build();
    group.set_header_suffix(Some(&add));
    let list = DeploymentList { group: group.clone(), rows: Rc::new(RefCell::new(Vec::new())), editing: editing.clone(), widgets: widgets.clone(), parent: parent.clone() };
    rebuild_deployments(&list);
    add.connect_clicked(move |_| {
        let list = list.clone();
        deployment_dialog(&list.parent.clone(), None, move |deployment| {
            list.editing.borrow_mut().draft.deployments.push(deployment);
            deployments_changed(&list);
        });
    });
    group
}

/// What the window shows of a saved connection that has to be read first.
#[derive(Default)]
struct Kept {
    secrets: StoredSecrets,
    used: TokenTotals,
    days: Vec<DayUsage>,
}

async fn read_kept(service: &AssistantService, id: &str) -> Result<Kept, String> {
    let secrets = service.secrets(id).await?;
    let since = Range::LastSixMonths.first_day(today());
    // The settings can be changed without knowing what was used.
    let (used, days) = (service.usage(id).await, service.usage_days(id, since).await);
    if used.is_err() || days.is_err() {
        log::warn!("The tokens used by an assistant connection could not be read.");
    }
    Ok(Kept { secrets, used: used.unwrap_or_default(), days: days.unwrap_or_default() })
}

/// Opens the window for `connection`. A new connection is only kept once it is added. The window of a saved one is
/// there at once, and is filled when what it shows has been read.
pub(super) fn show(parent: Option<&gtk::Window>, service: &AssistantService, connection: Connection, is_new: bool) {
    super::style::install();
    let title = if is_new { format!("Add {}", connection.kind.offered_title()) } else { connection.title() };
    let window = adw::Window::builder().title(&title).default_width(560).default_height(680).modal(true).build();
    window.set_transient_for(parent);
    if is_new {
        build(&window, service, connection, is_new, Kept::default());
    } else {
        read(&window, service, connection);
    }
    window.present();
}

/// Reads a saved connection and fills its window, or says that it could not be read and offers to try again.
fn read(window: &adw::Window, service: &AssistantService, connection: Connection) {
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    let spinner = adw::Spinner::builder().width_request(32).height_request(32).halign(gtk::Align::Center).valign(gtk::Align::Center).build();
    view.set_content(Some(&spinner));
    window.set_content(Some(&view));
    let (window, service) = (window.downgrade(), service.clone());
    glib::spawn_future_local(async move {
        let kept = read_kept(&service, &connection.id).await;
        // Closed while it was read.
        let Some(window) = window.upgrade().filter(|window| window.is_visible()) else { return };
        match kept {
            Ok(kept) => build(&window, &service, connection, false, kept),
            Err(_) => {
                log::warn!("An assistant connection could not be read.");
                let retry = gtk::Button::builder().label("Try Again").halign(gtk::Align::Center).css_classes(["pill"]).build();
                let failed = adw::StatusPage::builder()
                    .icon_name("dialog-warning-symbolic")
                    .title("The Connection Could Not Be Read")
                    .description("The application's database did not answer. Nothing was changed.")
                    .child(&retry)
                    .build();
                view.set_content(Some(&failed));
                let window = window.downgrade();
                retry.connect_clicked(move |_| {
                    if let Some(window) = window.upgrade() {
                        read(&window, &service, connection.clone());
                    }
                });
            }
        }
    });
}

/// Fills the window with the settings of `connection`.
fn build(window: &adw::Window, service: &AssistantService, connection: Connection, is_new: bool, kept: Kept) {
    let Kept { secrets, used, days } = kept;
    let models = service.connection(&connection.id).map(|stored| stored.models).unwrap_or_default();
    let draft = ConnectionDraft::of(&connection, &secrets);
    let limits = connection.limits;
    let title = connection.title();
    let id = connection.id.clone();
    let kind = connection.kind;
    let editing = Rc::new(RefCell::new(Editing { base: connection, secrets, draft: draft.clone(), models, is_new }));
    if kind == ConnectionKind::AzureOpenAi {
        // The models of an Azure resource are the deployments, so they are offered as they are typed.
        let models = models_of(&editing.borrow().draft.deployments);
        editing.borrow_mut().models = models;
    }

    let header = adw::HeaderBar::builder().show_end_title_buttons(false).show_start_title_buttons(false).build();
    let cancel = gtk::Button::with_label("Cancel");
    let save = gtk::Button::builder().label(if is_new { "Add" } else { "Save" }).css_classes(["suggested-action"]).build();
    header.pack_start(&cancel);
    header.pack_end(&save);

    let page = adw::PreferencesPage::new();
    let credentials = credentials_group(&editing);
    page.add(&credentials);

    let defaults = adw::PreferencesGroup::builder().title("Defaults for New Conversations").build();
    let load = gtk::Button::builder().label("Load models").css_classes(["flat", "caption"]).valign(gtk::Align::Center).build();
    // An Azure resource offers the deployments as they are typed, so there is nothing to load.
    load.set_visible(kind != ConnectionKind::AzureOpenAi);
    defaults.set_header_suffix(Some(&load));
    let widgets = Widgets {
        model: adw::ComboRow::builder().title("Model").build(),
        model_warning: adw::ActionRow::builder()
            .title("This model does not say it can use tools")
            .subtitle("The assistant may only be able to chat with it.")
            .build(),
        reasoning: adw::ComboRow::builder().title("Reasoning level").build(),
        result: gtk::Label::builder().wrap(true).xalign(0.0).selectable(true).visible(false).build(),
    };
    if kind == ConnectionKind::AzureOpenAi {
        page.add(&deployments_group(window.upcast_ref(), &editing, &widgets));
    }
    widgets.model_warning.add_prefix(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
    let thinking = adw::SwitchRow::builder().title("Show thinking").active(draft.show_thinking).build();
    defaults.add(&widgets.model);
    defaults.add(&widgets.model_warning);
    defaults.add(&widgets.reasoning);
    defaults.add(&thinking);
    page.add(&defaults);

    let tokens = adw::PreferencesGroup::builder().title("Token Limits").description("Leave a limit empty for none.").build();
    let daily = adw::EntryRow::builder().title("Tokens each day").build();
    entry(&daily, &draft.daily_limit, &editing, |draft, text| draft.daily_limit = text);
    let monthly = adw::EntryRow::builder().title("Tokens each month").build();
    entry(&monthly, &draft.monthly_limit, &editing, |draft, text| draft.monthly_limit = text);
    tokens.add(&daily);
    tokens.add(&monthly);
    page.add(&tokens);
    if !is_new {
        let usage = adw::PreferencesGroup::builder().title(usage_summary(&limits, used)).build();
        usage.add(&super::usage_chart::build(days, today()));
        page.add(&usage);
    }

    // Testing stays at the bottom of the window, with what it found above it, however far the page is scrolled.
    let testing = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(10).margin_bottom(12).margin_start(18).margin_end(18).build();
    let test = gtk::Button::builder().label("Test Connection").halign(gtk::Align::Center).css_classes(["pill"]).build();
    widgets.result.set_justify(gtk::Justification::Center);
    widgets.result.set_xalign(0.5);
    testing.append(&widgets.result);
    testing.append(&test);

    if !is_new {
        let removal = adw::PreferencesGroup::new();
        let remove = gtk::Button::builder().label("Remove Connection").halign(gtk::Align::Center).css_classes(["destructive-action"]).build();
        removal.add(&remove);
        page.add(&removal);
        let (service, window, name) = (service.clone(), window.downgrade(), title.clone());
        remove.connect_clicked(move |_| {
            let (service, window, id) = (service.clone(), window.clone(), id.clone());
            let owner = window.upgrade().map(|window| window.upcast::<gtk::Window>());
            let dialog = crate::ui::confirmation_dialog::build_confirmation(
                owner.as_ref(),
                &format!("Remove {name}?"),
                "Its settings and its key or sign-in are removed from this computer.",
                "Remove",
                true,
                move || {
                    let (service, window, id) = (service.clone(), window.clone(), id.clone());
                    glib::spawn_future_local(async move {
                        let removed = service.remove_connection(&id).await;
                        let Some(window) = window.upgrade() else { return };
                        match removed {
                            Ok(()) => window.close(),
                            Err(error) => {
                                log::warn!("An assistant connection could not be removed: {error}");
                                crate::ui::template_editor_window::show_message(Some(window.upcast_ref()), "The Connection Was Not Removed", &error);
                            }
                        }
                    });
                },
                || {},
            );
            dialog.window.present();
        });
    }

    show_models(&widgets, &editing);
    widgets.model.connect_selected_notify({
        let (widgets, editing) = (widgets.clone(), editing.clone());
        move |row| {
            let chosen = (row.selected() > 0)
                .then(|| row.selected_item().and_downcast::<gtk::StringObject>().map(|item| item.string().to_string()))
                .flatten();
            // Replacing the list reports a selection too, while the choice is being read.
            let Ok(mut state) = editing.try_borrow_mut() else { return };
            if state.draft.model == chosen {
                return;
            }
            state.draft.model = chosen;
            drop(state);
            show_model_details(&widgets, &editing);
        }
    });
    widgets.reasoning.connect_selected_notify({
        let editing = editing.clone();
        move |row| {
            let Ok(mut editing) = editing.try_borrow_mut() else { return };
            let levels = levels_of(&editing.models, editing.draft.model.as_deref());
            let chosen = (row.selected() as usize).checked_sub(1).and_then(|index| levels.get(index)).copied();
            // An emptied list says nothing about the choice.
            if row.model().is_some_and(|list| list.n_items() as usize == levels.len() + 1) {
                editing.draft.reasoning = chosen;
            }
        }
    });
    thinking.connect_active_notify({
        let editing = editing.clone();
        move |row| editing.borrow_mut().draft.show_thinking = row.is_active()
    });

    // Loading the models and testing the connection are the same request.
    for (button, testing) in [(load.clone(), false), (test.clone(), true)] {
        let (service, widgets, editing) = (service.clone(), widgets.clone(), editing.clone());
        button.connect_clicked(move |button| {
            let built = {
                let editing = editing.borrow();
                editing.draft.build(&editing.base, &editing.secrets)
            };
            let (connection, secrets) = match built {
                Ok(built) => built,
                Err(message) => return say(&widgets.result, &message, false),
            };
            button.set_sensitive(false);
            say(&widgets.result, "Checking the connection…", true);
            let (service, widgets, editing, button) = (service.clone(), widgets.clone(), editing.clone(), button.clone());
            glib::spawn_future_local(async move {
                let result = service.try_connection(connection, secrets).await;
                button.set_sensitive(true);
                match result {
                    Ok(models) => {
                        let found = match models.len() {
                            1 => "1 model".to_owned(),
                            count => format!("{count} models"),
                        };
                        let message = if testing { format!("The connection works. It offers {found}.") } else { format!("Loaded {found}.") };
                        say(&widgets.result, &message, true);
                        editing.borrow_mut().models = models;
                        show_models(&widgets, &editing);
                    }
                    Err(error) => say(&widgets.result, &error.full_message(), false),
                }
            });
        });
    }

    save.connect_clicked({
        let (service, editing, widgets, window) = (service.clone(), editing.clone(), widgets.clone(), window.downgrade());
        move |save| {
            let (built, models, is_new) = {
                let editing = editing.borrow();
                (editing.draft.build(&editing.base, &editing.secrets), editing.models.clone(), editing.is_new)
            };
            let (connection, secrets) = match built {
                Ok(built) => built,
                Err(message) => return say(&widgets.result, &message, false),
            };
            save.set_sensitive(false);
            let (service, widgets, window, save) = (service.clone(), widgets.clone(), window.clone(), save.clone());
            glib::spawn_future_local(async move {
                // Secrets are written only when they were typed here.
                let typed = (is_new || connection.kind.needs_api_key() || connection.kind.takes_optional_token()).then_some(&secrets);
                let saved = service.save_connection_with(&connection, typed, Some(models)).await;
                save.set_sensitive(true);
                if let Err(message) = saved {
                    return say(&widgets.result, &message, false);
                }
                if let Some(window) = window.upgrade() {
                    window.close();
                }
                if service.preferences().enabled {
                    service.check(connection.id).await;
                }
            });
        }
    });
    if editing.borrow().base.kind == ConnectionKind::OpenAiSignIn {
        let (result, save, load) = (widgets.result.clone(), save.downgrade(), load.downgrade());
        let news = super::signin_rows::Window {
            say: Box::new(move |message, good| say(&result, message, good)),
            connected: Box::new(move || {
                if let (Some(save), Some(load)) = (save.upgrade(), load.upgrade()) {
                    save.set_label("Save");
                    load.emit_clicked();
                }
            }),
        };
        super::signin_rows::add(&credentials, window, service, &editing, news);
    }

    cancel.connect_clicked({
        let window = window.downgrade();
        move |_| {
            if let Some(window) = window.upgrade() {
                window.close();
            }
        }
    });

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));
    view.add_bottom_bar(&testing);
    window.set_content(Some(&view));
}

fn say(label: &gtk::Label, message: &str, good: bool) {
    label.set_text(message);
    label.set_visible(true);
    if good {
        label.remove_css_class("error");
    } else {
        label.add_css_class("error");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle_until(done: impl Fn() -> bool) {
        let started = std::time::Instant::now();
        while !done() {
            assert!(started.elapsed() < std::time::Duration::from_secs(10), "it never happened");
            while glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Whether a button with this label is in the window.
    fn button(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>().filter(|button| button.label().as_deref() == Some(label)) {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(found) = button(&widget, label) {
                return Some(found);
            }
            child = widget.next_sibling();
        }
        None
    }

    /// The window of a saved connection is there while the database is busy, says when its key cannot be read rather
    /// than showing none, and saves without holding anything up.
    #[gtk::test]
    fn the_window_opens_and_saves_while_the_database_is_busy() {
        use sea_orm::ConnectionTrait;
        adw::init().unwrap();
        let directory = std::env::temp_dir().join(format!("akhsia-connection-window-{}", uuid::Uuid::new_v4()));
        let service = AssistantService::for_test(&directory, std::sync::Arc::new(|_, _| Box::new(akhsia_ai::scripted::ScriptedProvider::new(Vec::new()))));
        let connection = Connection::new("a", ConnectionKind::Ollama, "Home");
        service.block(service.save_connection(&connection, None)).unwrap();
        let sql = |sql: &str| drop(service.block(async { service.database().lock().await.connection().execute_unprepared(sql).await }).unwrap());
        let title = connection.title();
        let window = || gtk::Window::list_toplevels().into_iter().filter_map(|window| window.downcast::<adw::Window>().ok()).find(|window| window.title().as_deref() == Some(title.as_str()));

        sql("ALTER TABLE ai_secrets RENAME TO ai_secrets_away");
        let held = service.block(service.database().lock_owned());
        show(None, &service, connection, false);
        let shown = window().expect("a window at once");
        assert!(button(shown.upcast_ref(), "Save").is_none());
        drop(held);
        settle_until(|| button(shown.upcast_ref(), "Try Again").is_some());
        sql("ALTER TABLE ai_secrets_away RENAME TO ai_secrets");
        button(shown.upcast_ref(), "Try Again").unwrap().emit_clicked();
        settle_until(|| button(shown.upcast_ref(), "Save").is_some());

        let held = service.block(service.database().lock_owned());
        let save = button(shown.upcast_ref(), "Save").unwrap();
        save.emit_clicked();
        assert!(!save.is_sensitive(), "it is saved once");
        assert!(shown.is_visible(), "it is not saved yet");
        drop(held);
        settle_until(|| !shown.is_visible());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn levels_come_from_the_chosen_model_or_all_of_them() {
        let mut thinker = ModelInfo::named("a");
        thinker.reasoning_levels = vec![ReasoningLevel::High, ReasoningLevel::Low];
        let models = vec![thinker, ModelInfo::named("b")];
        assert_eq!(levels_of(&models, Some("b")), Vec::new());
        assert_eq!(levels_of(&models, None), vec![ReasoningLevel::Low, ReasoningLevel::High]);
    }
}
