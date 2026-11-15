use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::state::{AppState, ConnectionRuntimeState};

use super::ShellCommand;

/// Renders the active report connection controls and refresh summary footer.
pub(crate) struct StatusBarComponent {
    state: AppState,
    schema_choices: gtk::StringList,
    ignored_schema_selection: Option<String>,
}

/// Defines the messages consumed by the status bar component.
#[derive(Debug)]
pub(crate) enum StatusBarInput {
    /// Replaces the rendered status snapshot with the latest application state.
    SyncState(AppState),
    /// Requests a temporary in-memory schema switch for the active report.
    SelectSchema(Option<String>),
    /// The picker's choice at this position was selected; it stands for a real schema name.
    SelectSchemaAt(u32),
    /// Requests a footer command such as connect or disconnect.
    TriggerCommand(ShellCommand),
}

/// Reports status-bar driven events back to the shell.
#[derive(Clone, Debug)]
pub(crate) enum StatusBarOutput {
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

            gtk::Label {
                #[watch]
                set_label: &footer_connection_display_name(&model.state),
                #[watch]
                set_visible: model.state.active_report().is_some(),
                set_xalign: 0.0,
                set_tooltip_text: footer_connection_tooltip(&model.state).as_deref(),
            },

            gtk::Image {
                #[watch]
                set_icon_name: Some(connection_status_icon_name(model.state.footer_connection_runtime_state().as_ref())),
                #[watch]
                set_visible: model.state.footer_connection_name().is_some(),
                #[watch]
                set_tooltip_text: Some(&model.state.connection_status_text()),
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

            #[name(schema_selector)]
            gtk::DropDown {
                set_model: Some(&model.schema_choices),
                #[watch]
                set_visible: model.state.footer_should_show_schema_selector(),
                #[watch]
                set_selected: schema_choice_index(&model.state),
                connect_selected_notify[sender] => move |dropdown| {
                    sender.input(StatusBarInput::SelectSchemaAt(dropdown.selected()));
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
        let initial_schema_labels = schema_choice_labels(&state);
        let initial_schema_label_refs: Vec<&str> =
            initial_schema_labels.iter().map(String::as_str).collect();
        let schema_choices = gtk::StringList::new(&initial_schema_label_refs);
        let model = StatusBarComponent {
            state,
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
                if sync_schema_choices(&self.schema_choices, &self.state) {
                    /*
                     * Replacing the DropDown model can temporarily move GTK's
                     * selected row to zero before the watched `set_selected`
                     * restores the report's real schema. Ignore that synthetic
                     * notification so opening a report does not overwrite the
                     * schema loaded from the .akh file.
                     */
                    self.ignored_schema_selection = self
                        .state
                        .footer_schema_choices()
                        .into_iter()
                        .next()
                        .map(|choice| choice.name);
                }
            }
            StatusBarInput::SelectSchemaAt(index) => {
                // The picker shows aliases; the schema is chosen by position, not by its text.
                let schema_name = self
                    .state
                    .footer_schema_choices()
                    .get(index as usize)
                    .map(|choice| choice.name.clone());
                SimpleComponent::update(self, StatusBarInput::SelectSchema(schema_name), sender);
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

/// Maximum number of visible connection-name characters in the footer.
const FOOTER_CONNECTION_NAME_MAX_CHARS: usize = 30;

/// Returns the connection name rendered in the footer, truncated when needed.
fn footer_connection_display_name(state: &AppState) -> String {
    state
        .footer_connection_name()
        .map(truncate_footer_connection_name)
        .unwrap_or_else(|| String::from("No Connection"))
}

/// Returns the full connection name and description for the footer tooltip.
fn footer_connection_tooltip(state: &AppState) -> Option<String> {
    let name = state.footer_connection_name()?;
    let description = state
        .connection_profile_by_name(name)
        .and_then(|profile| profile.description.as_deref())
        .map(str::trim)
        .filter(|description| !description.is_empty());

    Some(match description {
        Some(description) => format!("{name} ({description})"),
        None => name.to_string(),
    })
}

/// Truncates a connection name to the footer's maximum length, including the ellipsis.
fn truncate_footer_connection_name(name: &str) -> String {
    if name.chars().count() <= FOOTER_CONNECTION_NAME_MAX_CHARS {
        return name.to_string();
    }

    name.chars()
        .take(FOOTER_CONNECTION_NAME_MAX_CHARS - 3)
        .collect::<String>()
        + "..."
}

/// Returns the dropdown labels shown in the footer schema picker.
fn schema_choice_labels(state: &AppState) -> Vec<String> {
    state.footer_schema_choices().into_iter().map(|choice| choice.label).collect()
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
    let Some(active_schema_name) = state.footer_schema_name() else {
        return 0;
    };

    state
        .footer_schema_choices()
        .iter()
        .position(|choice| choice.name == active_schema_name)
        .map(|index| index as u32)
        .unwrap_or(0)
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

#[cfg(test)]
mod tests {
    /// A remembered global selection must not leave connection text or controls in an empty workspace.
    #[relm4::gtk::test]
    fn no_reports_hides_footer_connection_information() {
        use relm4::prelude::*;
        use relm4::gtk::prelude::*;
        let mut state = crate::state::AppState::default();
        state.selected_connection_name = Some(String::from("Remembered connection"));
        assert!(state.footer_connection_name().is_none());
        assert!(!state.footer_connection_exists());
        assert!(state.footer_connection_runtime_state().is_none());
        assert!(!super::should_show_connect_button(&state));
        assert!(!super::should_show_disconnect_button(&state));
        let controller = super::StatusBarComponent::builder().launch(state);
        assert!(!controller.widget().first_child().unwrap().is_visible(),
            "The connection label must be hidden, including the No Connection placeholder.");
    }
    use super::truncate_footer_connection_name;

    /// Confirms short names remain unchanged and do not need an ellipsis.
    #[test]
    fn footer_connection_name_keeps_names_at_or_below_the_limit() {
        /*
         * The footer should preserve names that fit within the fixed display
         * budget so users do not lose characters unnecessarily.
         */
        assert_eq!(
            truncate_footer_connection_name("Connection 123456789012345678"),
            "Connection 123456789012345678"
        );
        assert_eq!(
            truncate_footer_connection_name("123456789012345678901234567890"),
            "123456789012345678901234567890"
        );
    }

    /// Confirms long names are limited to 30 characters including the ellipsis.
    #[test]
    fn footer_connection_name_truncates_long_names_with_an_ellipsis() {
        /*
         * Keeping the ellipsis inside the 30-character budget makes the
         * footer width predictable while the separate tooltip preserves the
         * complete connection name for inspection.
         */
        let displayed = truncate_footer_connection_name(
            "A connection name that is definitely longer than thirty characters",
        );
        assert_eq!(displayed, "A connection name that is d...");
        assert_eq!(displayed.chars().count(), 30);
    }
}
