use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::state::{AppState, ConnectionRuntimeState};

use super::ShellCommand;

/// Renders the active report connection controls and refresh summary footer.
pub(crate) struct StatusBarComponent {
    state: AppState,
    connection_choices: gtk::StringList,
    schema_choices: gtk::StringList,
    ignored_schema_selection: Option<String>,
}

/// Defines the messages consumed by the status bar component.
#[derive(Debug)]
pub(crate) enum StatusBarInput {
    /// Replaces the rendered status snapshot with the latest application state.
    SyncState(AppState),
    /// Requests a temporary in-memory connection switch for the active report.
    SelectConnection(Option<String>),
    /// Requests a temporary in-memory schema switch for the active report.
    SelectSchema(Option<String>),
    /// Requests a footer command such as connect or disconnect.
    TriggerCommand(ShellCommand),
}

/// Reports status-bar driven events back to the shell.
#[derive(Clone, Debug)]
pub(crate) enum StatusBarOutput {
    /// Requests that the active report use a different connection in memory.
    SelectConnection(Option<String>),
    /// Requests that the active report use a different schema in memory.
    SelectSchema(Option<String>),
    /// Reports a footer command invocation.
    Command(ShellCommand),
}

#[relm4::component(pub(crate))]
impl SimpleComponent for StatusBarComponent {
    type Init = AppState;
    type Input = StatusBarInput;
    type Output = StatusBarOutput;

    view! {
        #[root]
        root = gtk::Box {
            set_orientation: gtk::Orientation::Horizontal,
            set_spacing: 8,
            set_margin_start: 8,
            set_margin_end: 8,
            set_margin_bottom: 6,
            set_margin_top: 4,

            #[name(connection_selector)]
            gtk::DropDown {
                set_model: Some(&model.connection_choices),
                #[watch]
                set_selected: connection_choice_index(&model.state),
                #[watch]
                set_sensitive: !model.state.connection_profiles.is_empty(),
                connect_selected_notify[sender] => move |dropdown| {
                    sender.input(StatusBarInput::SelectConnection(connection_name_from_dropdown(dropdown)));
                },
            },

            gtk::Image {
                #[watch]
                set_icon_name: Some(connection_status_icon_name(model.state.footer_connection_runtime_state().as_ref())),
                #[watch]
                set_visible: model.state.footer_connection_name().is_some(),
                #[watch]
                set_tooltip_text: Some(&model.state.connection_status_text()),
            },

            #[name(schema_selector)]
            gtk::DropDown {
                set_model: Some(&model.schema_choices),
                #[watch]
                set_visible: model.state.footer_should_show_schema_selector(),
                #[watch]
                set_selected: schema_choice_index(&model.state),
                connect_selected_notify[sender] => move |dropdown| {
                    sender.input(StatusBarInput::SelectSchema(schema_name_from_dropdown(dropdown)));
                },
            },

            gtk::Button {
                add_css_class: "flat",
                set_tooltip_text: Some("Connect"),
                set_child: Some(&gtk::Image::from_icon_name("dialog-password-symbolic")),
                #[watch]
                set_visible: should_show_connect_button(&model.state),
                connect_clicked[sender] => move |_| {
                    sender.input(StatusBarInput::TriggerCommand(ShellCommand::Connect));
                },
            },

            gtk::Button {
                add_css_class: "flat",
                set_tooltip_text: Some("Disconnect"),
                set_child: Some(&gtk::Image::from_icon_name("system-log-out-symbolic")),
                #[watch]
                set_visible: should_show_disconnect_button(&model.state),
                connect_clicked[sender] => move |_| {
                    sender.input(StatusBarInput::TriggerCommand(ShellCommand::Disconnect));
                },
            },

            gtk::Button {
                add_css_class: "flat",
                set_tooltip_text: Some("Edit Connection"),
                set_child: Some(&gtk::Image::from_icon_name("document-edit-symbolic")),
                #[watch]
                set_visible: model.state.footer_connection_exists(),
                connect_clicked[sender] => move |_| {
                    sender.input(StatusBarInput::TriggerCommand(ShellCommand::EditActiveConnection));
                },
            },

            gtk::Box {
                set_hexpand: true,
            },

            gtk::Label {
                #[watch]
                set_label: &model.state.active_report_refresh_summary_text(),
                #[watch]
                set_visible: !model.state.active_report_refresh_summary_text().is_empty(),
                set_xalign: 1.0,
            }
        }
    }

    /// Builds the initial footer view.
    fn init(
        state: Self::Init,
        _root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let initial_labels = connection_choice_labels(&state);
        let initial_label_refs: Vec<&str> = initial_labels.iter().map(String::as_str).collect();
        let connection_choices = gtk::StringList::new(&initial_label_refs);
        let initial_schema_labels = schema_choice_labels(&state);
        let initial_schema_label_refs: Vec<&str> =
            initial_schema_labels.iter().map(String::as_str).collect();
        let schema_choices = gtk::StringList::new(&initial_schema_label_refs);
        let model = StatusBarComponent {
            state,
            connection_choices,
            schema_choices,
            ignored_schema_selection: None,
        };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    /// Replaces the footer snapshot when application state changes.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            StatusBarInput::SyncState(state) => {
                self.state = state;
                sync_connection_choices(&self.connection_choices, &self.state);
                if sync_schema_choices(&self.schema_choices, &self.state) {
                    /*
                     * Replacing the DropDown model can temporarily move GTK's
                     * selected row to zero before the watched `set_selected`
                     * restores the report's real schema. Ignore that synthetic
                     * notification so opening a report does not overwrite the
                     * schema loaded from the .akh file.
                     */
                    self.ignored_schema_selection =
                        schema_choice_labels(&self.state).into_iter().next();
                }
            }
            StatusBarInput::SelectConnection(connection_name) => {
                if self.state.footer_connection_name() == connection_name.as_deref() {
                    return;
                }
                sender
                    .output(StatusBarOutput::SelectConnection(connection_name))
                    .expect("shell component should stay alive for status bar lifetime");
            }
            StatusBarInput::SelectSchema(schema_name) => {
                if self.ignored_schema_selection.as_deref() == schema_name.as_deref()
                    && self.state.footer_schema_name() != schema_name.as_deref()
                {
                    self.ignored_schema_selection = None;
                    return;
                }
                self.ignored_schema_selection = None;
                if self.state.footer_schema_name() == schema_name.as_deref() {
                    return;
                }
                sender
                    .output(StatusBarOutput::SelectSchema(schema_name))
                    .expect("shell component should stay alive for status bar lifetime");
            }
            StatusBarInput::TriggerCommand(command) => {
                sender
                    .output(StatusBarOutput::Command(command))
                    .expect("shell component should stay alive for status bar lifetime");
            }
        }
    }
}

/// Returns the dropdown labels shown in the footer connection picker.
fn connection_choice_labels(state: &AppState) -> Vec<String> {
    let mut labels = vec![String::from("No Connection")];
    labels.extend(state.available_connection_names());

    if let Some(active_connection_name) = state.footer_connection_name()
        && !labels.iter().any(|value| value == active_connection_name)
    {
        labels.push(active_connection_name.to_string());
    }

    labels
}

/// Synchronizes the dropdown model with the current connection list.
fn sync_connection_choices(connection_choices: &gtk::StringList, state: &AppState) {
    let labels = connection_choice_labels(state);
    if string_list_matches(connection_choices, &labels) {
        return;
    }

    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    connection_choices.splice(0, connection_choices.n_items(), &label_refs);
}

/// Returns the dropdown index matching the active report connection.
fn connection_choice_index(state: &AppState) -> u32 {
    let Some(active_connection_name) = state.footer_connection_name() else {
        return 0;
    };

    connection_choice_labels(state)
        .iter()
        .position(|connection_name| connection_name == active_connection_name)
        .map(|index| index as u32)
        .unwrap_or(0)
}

/// Converts the currently selected dropdown entry back into an optional connection name.
fn connection_name_from_dropdown(dropdown: &gtk::DropDown) -> Option<String> {
    let selected_item = dropdown.selected_item()?;
    let string_object = selected_item.downcast::<gtk::StringObject>().ok()?;
    let value = string_object.string();
    if value.as_str() == "No Connection" {
        None
    } else {
        Some(value.to_string())
    }
}

/// Returns the dropdown labels shown in the footer schema picker.
fn schema_choice_labels(state: &AppState) -> Vec<String> {
    state.footer_enabled_schema_names()
}

/// Synchronizes the schema dropdown model with the active connection schemas.
fn sync_schema_choices(schema_choices: &gtk::StringList, state: &AppState) -> bool {
    let labels = schema_choice_labels(state);
    if string_list_matches(schema_choices, &labels) {
        return false;
    }

    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    schema_choices.splice(0, schema_choices.n_items(), &label_refs);
    true
}

/// Returns whether a GTK string list already contains the requested labels.
fn string_list_matches(list: &gtk::StringList, labels: &[String]) -> bool {
    if list.n_items() != labels.len() as u32 {
        return false;
    }

    labels.iter().enumerate().all(|(index, label)| {
        list.string(index as u32)
            .as_deref()
            .is_some_and(|existing| existing == label)
    })
}

/// Returns the dropdown index matching the active report schema.
fn schema_choice_index(state: &AppState) -> u32 {
    let labels = schema_choice_labels(state);
    let Some(active_schema_name) = state.footer_schema_name() else {
        return 0;
    };

    labels
        .iter()
        .position(|schema_name| schema_name == active_schema_name)
        .map(|index| index as u32)
        .unwrap_or(0)
}

/// Converts the currently selected schema dropdown entry into a schema name.
fn schema_name_from_dropdown(dropdown: &gtk::DropDown) -> Option<String> {
    let selected_item = dropdown.selected_item()?;
    let string_object = selected_item.downcast::<gtk::StringObject>().ok()?;
    let value = string_object.string();
    (!value.is_empty()).then(|| value.to_string())
}

/// Returns the symbolic icon used to represent the active report connection state.
fn connection_status_icon_name(runtime_state: Option<&ConnectionRuntimeState>) -> &'static str {
    match runtime_state {
        Some(ConnectionRuntimeState::Connected) => "network-wired-symbolic",
        Some(ConnectionRuntimeState::Connecting) => "network-wired-acquiring-symbolic",
        Some(ConnectionRuntimeState::Failed { .. }) => "network-error-symbolic",
        Some(ConnectionRuntimeState::MissingDefinition)
        | Some(ConnectionRuntimeState::Disconnected)
        | None => "network-wired-disconnected-symbolic",
    }
}

/// Returns whether the footer should show the Connect button for the active report.
fn should_show_connect_button(state: &AppState) -> bool {
    state.footer_connection_exists()
        && !matches!(
            state.footer_connection_runtime_state(),
            Some(ConnectionRuntimeState::Connected | ConnectionRuntimeState::Connecting)
        )
}

/// Returns whether the footer should show the Disconnect button for the active report.
fn should_show_disconnect_button(state: &AppState) -> bool {
    matches!(
        state.footer_connection_runtime_state(),
        Some(ConnectionRuntimeState::Connected | ConnectionRuntimeState::Connecting)
    )
}
