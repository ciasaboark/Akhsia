use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use relm4::gtk::glib;

use crate::app_settings::{AppSettings, TableMinimapMode, TableTextStylePreference};
use crate::formatting::FormatSettings;

use super::{
    ConnectionProfile, ConnectionRuntimeState, OpenReportState, QueryPart, ReportLayout,
    ReportSelection, UiState,
};

/// Stores the authoritative cross-component state for the running application.
#[derive(Clone, Debug)]
pub(crate) struct AppState {
    /// Tracks UI-centric shell flags such as toolbar visibility.
    pub(crate) ui: UiState,
    /// Stores the currently loaded application preferences that affect rendering.
    pub(crate) settings: AppSettings,
    /// Stores the saved application connection definitions.
    pub(crate) connection_profiles: Vec<ConnectionProfile>,
    /// Tracks runtime connection state keyed by connection name.
    pub(crate) connection_runtime_states: HashMap<String, ConnectionRuntimeState>,
    /// Tracks the footer-selected connection when no report-specific connection is active.
    pub(crate) selected_connection_name: Option<String>,
    /// Tracks the reports that are currently loaded into the workspace.
    pub(crate) loaded_reports: Vec<OpenReportState>,
    /// Records the currently active report identifier, if one is open.
    pub(crate) active_report_id: Option<u64>,
    /// Counts the switches between reports, so that each report records when it was last viewed in order.
    pub(crate) view_clock: u64,
    /// Tracks the currently selected report elements used by formatting tools.
    pub(crate) selected_report_elements: Vec<ReportSelection>,
}

/// Returns the picker choices for a connection's schemas: the enabled ones, once each, labelled
/// with their alias when they have one and sorted by the label.
///
/// When two choices would read the same, the real name follows in brackets so they can be told
/// apart.
fn footer_schema_choices_for(schemas: &[crate::state::ConnectionSchema]) -> Vec<FooterSchemaChoice> {
    let mut choices: Vec<FooterSchemaChoice> = schemas
        .iter()
        .filter(|schema| schema.enabled)
        .fold(Vec::new(), |mut choices, schema| {
            if !choices.iter().any(|existing| existing.name == schema.name) {
                choices.push(FooterSchemaChoice {
                    name: schema.name.clone(),
                    label: schema.display_name().to_string(),
                });
            }
            choices
        });
    let labels: Vec<String> = choices.iter().map(|choice| choice.label.clone()).collect();
    for choice in &mut choices {
        if labels.iter().filter(|label| **label == choice.label).count() > 1 {
            choice.label = format!("{} ({})", choice.label, choice.name);
        }
    }
    // Sorted by what is shown, ignoring case, so the list reads alphabetically.
    choices.sort_by_cached_key(|choice| (choice.label.to_lowercase(), choice.name.clone()));
    choices
}

/// One schema offered by the footer picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FooterSchemaChoice {
    /// The schema's real name, which queries and reports use.
    pub(crate) name: String,
    /// What the picker shows: the alias when there is one.
    pub(crate) label: String,
}

impl AppState {
    /// Lowest allowed zoom percentage.
    pub(crate) const MIN_ZOOM_PERCENT: f64 = 5.0;
    /// Highest allowed zoom percentage.
    pub(crate) const MAX_ZOOM_PERCENT: f64 = 500.0;

    /// Returns the status-bar text describing the active report.
    pub(crate) fn active_report_status_text(&self) -> &str {
        self.active_report()
            .map(OpenReportState::title)
            .unwrap_or("No Report Open")
    }

    /// Returns the short status text for the current footer connection state.
    pub(crate) fn connection_status_text(&self) -> String {
        let Some(connection_name) = self.footer_connection_name() else {
            return String::from("No Connection");
        };
        let runtime_state = self.runtime_state_for_connection_name(connection_name);
        runtime_state.display_text().to_string()
    }

    /// Returns the main window title based on the currently active report.
    pub(crate) fn window_title(&self) -> String {
        self.active_report()
            .map(|report| {
                let dirty_prefix = if report.dirty { "* " } else { "" };
                format!("Akhsia - [{dirty_prefix}{}]", report.title())
            })
            .unwrap_or_else(|| String::from("Akhsia"))
    }

    /// Makes a loaded report the one being viewed. A switch to a different report records the time of the view on
    /// that report, so that the reports viewed most recently can be listed first.
    pub(crate) fn show_report(&mut self, report_id: u64) {
        if self.active_report_id == Some(report_id) {
            return;
        }
        self.view_clock += 1;
        let clock = self.view_clock;
        if let Some(report) = self.loaded_reports.iter_mut().find(|report| report.id == report_id) {
            report.last_viewed = clock;
        }
        self.active_report_id = Some(report_id);
    }

    /// Returns the currently active loaded report, if one has been selected.
    pub(crate) fn active_report(&self) -> Option<&OpenReportState> {
        let active_report_id = self.active_report_id?;
        self.loaded_reports
            .iter()
            .find(|report| report.id == active_report_id)
    }

    /// Returns the currently active loaded report mutably, if one has been selected.
    pub(crate) fn active_report_mut(&mut self) -> Option<&mut OpenReportState> {
        let active_report_id = self.active_report_id?;
        self.loaded_reports
            .iter_mut()
            .find(|report| report.id == active_report_id)
    }

    /// Returns whether the active report is using a live connected connection.
    pub(crate) fn active_connection_is_connected(&self) -> bool {
        self.active_report()
            .and_then(OpenReportState::active_connection_name)
            .map(|connection_name| {
                self.runtime_state_for_connection_name(connection_name)
                    .is_connected()
            })
            .unwrap_or(false)
    }

    /// Returns whether the active report references a known saved connection profile.
    pub(crate) fn active_connection_exists(&self) -> bool {
        self.active_report()
            .and_then(OpenReportState::active_connection_name)
            .and_then(|connection_name| self.connection_profile_by_name(connection_name))
            .is_some()
    }

    /// Returns the active report connection name if one is currently selected.
    pub(crate) fn active_connection_name(&self) -> Option<&str> {
        self.active_report()
            .and_then(OpenReportState::active_connection_name)
    }

    /// Returns the runtime state for the active report connection, if one exists.
    pub(crate) fn active_connection_runtime_state(&self) -> Option<ConnectionRuntimeState> {
        self.active_connection_name()
            .map(|connection_name| self.runtime_state_for_connection_name(connection_name))
    }

    /// Returns the connection currently selected by the footer controls.
    pub(crate) fn footer_connection_name(&self) -> Option<&str> {
        /*
         * When a report is active, the footer is editing that report's
         * runtime connection. Falling back to the last global footer selection
         * would make a report with no valid connection appear to have one, and
         * selecting that visible value would be ignored as a no-op.
         */
        self.active_report().and_then(OpenReportState::active_connection_name)
    }

    /// Returns whether the footer currently points at a saved connection profile.
    pub(crate) fn footer_connection_exists(&self) -> bool {
        self.footer_connection_name()
            .and_then(|connection_name| self.connection_profile_by_name(connection_name))
            .is_some()
    }

    /// Returns the runtime state for the footer-selected connection, if one exists.
    pub(crate) fn footer_connection_runtime_state(&self) -> Option<ConnectionRuntimeState> {
        self.footer_connection_name()
            .map(|connection_name| self.runtime_state_for_connection_name(connection_name))
    }

    /// Returns the saved connection profile matching the supplied name.
    pub(crate) fn connection_profile_by_name(
        &self,
        connection_name: &str,
    ) -> Option<&ConnectionProfile> {
        self.connection_profiles
            .iter()
            .find(|profile| profile.name == connection_name)
    }

    /// Returns the runtime state for the supplied connection name, synthesizing a
    /// placeholder state when a report references an unknown connection.
    pub(crate) fn runtime_state_for_connection_name(
        &self,
        connection_name: &str,
    ) -> ConnectionRuntimeState {
        self.connection_runtime_states
            .get(connection_name)
            .cloned()
            .unwrap_or_else(|| {
                if self.connection_profile_by_name(connection_name).is_some() {
                    ConnectionRuntimeState::Disconnected
                } else {
                    ConnectionRuntimeState::MissingDefinition
                }
            })
    }

    /// Updates the saved connection profiles while retaining runtime state for
    /// still-existing names and dropping state for deleted definitions.
    pub(crate) fn replace_connection_profiles(
        &mut self,
        connection_profiles: Vec<ConnectionProfile>,
    ) {
        let valid_names: Vec<String> = connection_profiles
            .iter()
            .map(|profile| profile.name.clone())
            .collect();
        self.connection_runtime_states.retain(|connection_name, _| {
            valid_names
                .iter()
                .any(|candidate| candidate == connection_name)
        });
        if self
            .selected_connection_name
            .as_ref()
            .is_some_and(|connection_name| {
                !valid_names
                    .iter()
                    .any(|candidate| candidate == connection_name)
            })
        {
            self.selected_connection_name = None;
        }
        self.connection_profiles = connection_profiles;
    }

    /// Returns when the active query's result was fetched, and its row count, as footer text.
    pub(crate) fn active_report_refresh_summary_text(&self) -> String {
        let Some(active_report) = self.active_report() else {
            return String::new();
        };
        let Some(last_refreshed_at) = active_report.active_query_refreshed_at() else {
            return String::new();
        };
        let Some(result) = active_report.active_query_result() else {
            return String::new();
        };

        let Some(localized_timestamp) = format_local_timestamp(last_refreshed_at) else {
            return String::new();
        };

        format!("{localized_timestamp} - {} rows", result.row_count)
    }

    /// Returns whether any report elements are currently selected for formatting.
    pub(crate) fn has_report_selection(&self) -> bool {
        !self.selected_report_elements.is_empty()
    }

    /// Returns whether the active report is currently using the table renderer.
    pub(crate) fn active_report_is_table_view(&self) -> bool {
        matches!(
            self.active_report_layout(),
            Some(super::ReportLayout::Table)
        )
    }

    /// Returns the default formats applied to cell values, including how SQL NULL is shown.
    pub(crate) fn view_formats(&self) -> &FormatSettings {
        &self.settings.formats
    }

    /// Returns whether the table renderer should show the minimap rail.
    pub(crate) fn view_table_show_minimap(&self) -> bool {
        self.settings.view.table_layout.show_minimap
    }

    /// Returns how the table renderer should map content into the minimap.
    pub(crate) fn view_table_minimap_mode(&self) -> TableMinimapMode {
        self.settings.view.table_layout.minimap_mode
    }

    /// Returns whether the table minimap should draw row-group diff highlights.
    pub(crate) fn view_table_minimap_show_diff(&self) -> bool {
        self.settings.view.table_layout.minimap_show_diff
    }

    /// Returns the sensitivity used by the table minimap diff renderer.
    pub(crate) fn view_table_minimap_diff_sensitivity(&self) -> f64 {
        self.settings.view.table_layout.minimap_diff_sensitivity
    }

    /// Returns the custom table header style preference.
    pub(crate) fn view_table_header_style(&self) -> TableTextStylePreference {
        self.settings.view.table_layout.header.clone()
    }

    /// Returns the custom table body style preference.
    pub(crate) fn view_table_body_style(&self) -> TableTextStylePreference {
        self.settings.view.table_layout.body.clone()
    }

    /// Returns whether the active table view can copy selected report values.
    pub(crate) fn active_table_selection_can_copy(&self) -> bool {
        self.active_report_is_table_view()
            && self
                .active_report()
                .and_then(|report| report.active_query_result())
                .is_some()
            && self.has_report_selection()
    }

    /// Returns whether a report is currently active for document-scoped controls.
    pub(crate) fn has_active_report(&self) -> bool {
        self.active_report().is_some()
    }

    /// Returns whether the active report has defined prompts referenced by its query parts.
    pub(crate) fn active_report_uses_defined_prompt_tokens(&self) -> bool {
        let Some(active_report) = self.active_report() else {
            return false;
        };
        let defined_prompts = active_report
            .report
            .prompts
            .iter()
            .map(|prompt| prompt.variable_name.as_str())
            .collect::<std::collections::HashSet<_>>();

        active_report
            .report
            .all_query_parts()
            .into_iter()
            .any(|part| match part {
                QueryPart::Prompt { variable_name } => {
                    defined_prompts.contains(variable_name.as_str())
                }
                QueryPart::Text { .. } | QueryPart::SelectedSchema => false,
            })
    }

    /// Returns what a database name widget shows for each query of a report, in query order: the
    /// connection's name, with the schema's alias (or its name when it has none) in square
    /// brackets when the query uses the selected schema.
    pub(crate) fn database_labels(&self, report: &OpenReportState) -> Vec<Option<String>> {
        let schema = report.active_schema_name.as_deref().or(report.report.selected_schema.as_deref());
        report
            .report
            .queries_for_storage()
            .iter()
            .map(|query| {
                let alias = schema.and_then(|real| {
                    self.connection_profile_by_name(query.connection_name.as_deref()?)?
                        .schemas
                        .iter()
                        .find(|candidate| candidate.name == real)
                        .map(|candidate| candidate.display_name().to_string())
                });
                query.database_label(alias.as_deref().or(schema))
            })
            .collect()
    }

    /// Returns enabled schema names for the footer-selected connection.
    pub(crate) fn footer_enabled_schema_names(&self) -> Vec<String> {
        self.footer_schema_choices().into_iter().map(|choice| choice.name).collect()
    }

    /// Returns the schemas the footer picker offers: each real name with the label to show for it,
    /// sorted by that label.
    pub(crate) fn footer_schema_choices(&self) -> Vec<FooterSchemaChoice> {
        let Some(active_report) = self.active_report() else {
            return Vec::new();
        };
        if !active_report
            .report
            .all_query_parts()
            .into_iter()
            .any(|part| matches!(part, QueryPart::SelectedSchema))
        {
            return Vec::new();
        }
        let Some(connection_name) = self.footer_connection_name() else {
            return Vec::new();
        };
        let Some(profile) = self.connection_profile_by_name(connection_name) else {
            return Vec::new();
        };
        if !profile.supports_schemas {
            return Vec::new();
        }

        footer_schema_choices_for(&profile.schemas)
    }

    /// Returns whether the footer should show the schema selector.
    pub(crate) fn footer_should_show_schema_selector(&self) -> bool {
        !self.footer_enabled_schema_names().is_empty()
    }

    /// Returns the active schema name if it is still enabled for the selected connection.
    pub(crate) fn footer_schema_name(&self) -> Option<&str> {
        let enabled_names = self.footer_enabled_schema_names();
        let schema_name = self.active_report()?.active_schema_name.as_deref()?;
        enabled_names
            .iter()
            .any(|name| name == schema_name)
            .then_some(schema_name)
    }

    /// Returns the active report zoom percentage, defaulting to 100% when none exists.
    pub(crate) fn active_zoom_percent(&self) -> f64 {
        self.active_report()
            .map(OpenReportState::normalized_runtime_zoom_percent)
            .unwrap_or(super::ReportDefinition::DEFAULT_ZOOM_PERCENT)
    }

    /// Returns the active report zoom percentage formatted for editable UI fields.
    pub(crate) fn active_zoom_percent_text(&self) -> String {
        format_zoom_percent(self.active_zoom_percent())
    }

    /// Returns the renderer currently selected for the active report, if any.
    pub(crate) fn active_report_layout(&self) -> Option<ReportLayout> {
        self.active_report().map(|report| report.report.layout)
    }

    /// Applies one new zoom percentage to the active report after clamping it.
    pub(crate) fn set_active_report_zoom_percent(&mut self, zoom_percent: f64) {
        if let Some(active_report) = self.active_report_mut() {
            active_report.runtime_zoom_percent = clamp_zoom_percent(zoom_percent);
        }
    }

    /// Applies one new layout engine to the active report.
    pub(crate) fn set_active_report_layout(&mut self, layout: ReportLayout) {
        if let Some(active_report) = self.active_report_mut() {
            if active_report.report.layout != layout {
                active_report.report.layout = layout;
                active_report.mark_model_dirty();
            }
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            ui: UiState::default(),
            settings: AppSettings::default(),
            connection_profiles: Vec::new(),
            connection_runtime_states: HashMap::new(),
            selected_connection_name: None,
            loaded_reports: Vec::new(),
            active_report_id: None,
            view_clock: 0,
            selected_report_elements: Vec::new(),
        }
    }
}

/// Formats one successful refresh timestamp using the user's current locale.
fn format_local_timestamp(timestamp: SystemTime) -> Option<String> {
    let seconds = timestamp.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let local_time = glib::DateTime::from_unix_local(seconds).ok()?;

    /*
     * `%x` and `%X` delegate the exact ordering and 12/24 hour preference to
     * the user's locale settings. The footer intentionally stays empty until
     * a successful fetch exists, so a failed formatting path can also safely
     * collapse to `None`.
     */
    local_time
        .format("%x %X")
        .ok()
        .map(|value| value.to_string())
}

/// Clamps one requested zoom value into the supported percentage range.
fn clamp_zoom_percent(zoom_percent: f64) -> f64 {
    zoom_percent.clamp(AppState::MIN_ZOOM_PERCENT, AppState::MAX_ZOOM_PERCENT)
}

/// Formats one zoom value for editable UI fields.
fn format_zoom_percent(zoom_percent: f64) -> String {
    if (zoom_percent.fract()).abs() < f64::EPSILON {
        format!("{:.0}%", zoom_percent)
    } else {
        format!("{:.2}%", zoom_percent)
    }
}

#[cfg(test)]
mod footer_schema_choice_tests {
    use super::footer_schema_choices_for;
    use crate::state::{ConnectionSchema, ConnectionSchemaSource};

    fn schema(name: &str, alias: Option<&str>, enabled: bool) -> ConnectionSchema {
        ConnectionSchema {
            name: name.to_string(),
            enabled,
            source: ConnectionSchemaSource::User,
            alias: alias.map(str::to_string),
        }
    }

    #[test]
    fn footer_choices_are_sorted_by_display_name_and_keep_their_real_names() {
        let choices = footer_schema_choices_for(&[
            schema("ZED_SCHEMA", Some("Alpha"), true),
            schema("beta", None, true),
            schema("HIDDEN", Some("Aardvark"), false),
            schema("CHARLIE", Some("  "), true),
            schema("beta", None, true),
        ]);
        let shown: Vec<(&str, &str)> = choices.iter().map(|c| (c.label.as_str(), c.name.as_str())).collect();
        assert_eq!(shown, vec![("Alpha", "ZED_SCHEMA"), ("beta", "beta"), ("CHARLIE", "CHARLIE")]);
    }

    #[test]
    fn choices_that_would_read_the_same_show_their_real_names_too() {
        let choices = footer_schema_choices_for(&[
            schema("SALES_2024", Some("Sales"), true),
            schema("SALES_2023", Some("Sales"), true),
        ]);
        let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, vec!["Sales (SALES_2023)", "Sales (SALES_2024)"]);
    }
}
