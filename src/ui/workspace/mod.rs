use std::sync::Arc;
use std::time::{Duration, SystemTime};

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::graphene;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

mod common;
mod page;
mod table;

pub(crate) use common::{ReportViewActionState, ReportViewCapabilities};

use super::ShellCommand;
use super::new_report_dialog::unsafe_sql_statement_names;
use crate::app_settings::{NullDisplayMode, TableMinimapMode, TableTextStylePreference};
use crate::state::{
    AppState, ExecutionErrorAction, ExecutionState, QueryResult, ReportLayout, ReportPreview,
    ReportSelection,
};

/// Returns the shell action capabilities for one report layout.
pub(crate) fn capabilities_for_layout(layout: ReportLayout) -> ReportViewCapabilities {
    match layout {
        ReportLayout::Table => table::CAPABILITIES,
        ReportLayout::Page => page::CAPABILITIES,
    }
}

/// Returns the shell action capabilities for the currently active report view.
pub(crate) fn capabilities_for_state(state: &AppState) -> ReportViewCapabilities {
    state
        .active_report_layout()
        .map(capabilities_for_layout)
        .unwrap_or_default()
}

/// Returns whether supported report-view actions are currently available.
pub(crate) fn action_state_for_state(state: &AppState) -> ReportViewActionState {
    let capabilities = capabilities_for_state(state);
    let has_loaded_result = state
        .active_report()
        .and_then(|report| report.current_result.as_ref())
        .is_some();

    /*
     * Capabilities are static to the renderer, while action availability is
     * dynamic. Keeping the merge here lets table/page modules own their
     * supported feature list without pushing UI-specific capability decisions
     * into the application state model.
     */
    ReportViewActionState {
        can_copy: capabilities.supports_copy && has_loaded_result && state.has_report_selection(),
        can_cut: capabilities.supports_cut && state.has_report_selection(),
        can_paste: capabilities.supports_paste && state.has_active_report(),
        can_find: capabilities.supports_find && state.has_active_report(),
        can_print: capabilities.supports_print && state.has_active_report(),
        can_select_all: capabilities.supports_select_all && has_loaded_result,
        can_format: capabilities.supports_formatting && state.has_report_selection(),
    }
}

/// Maximum dimension used for in-memory report previews.
const REPORT_PREVIEW_MAX_DIMENSION_PX: i32 = 512;
/// Maximum dimension used for PNG previews embedded into report files.
const REPORT_PREVIEW_DISK_MAX_DIMENSION_PX: i32 = 256;
/// Re-captures the visible report viewport often enough for preview switching UIs.
const REPORT_PREVIEW_CAPTURE_INTERVAL_MS: u64 = 2_000;
/// Short delay that lets GTK finish drawing a rebuilt report before snapshotting it.
const REPORT_PREVIEW_CAPTURE_DELAY_MS: u64 = 300;
/// Stores one scaled preview size that preserves the original aspect ratio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PreviewDimensions {
    /// Width used for the captured preview texture.
    width: i32,
    /// Height used for the captured preview texture.
    height: i32,
}

/// Hosts the active report view and centered execution overlay.
pub(crate) struct WorkspaceHostComponent {
    state: AppState,
    input_sender: relm4::Sender<WorkspaceInput>,
    rendered_report_id: Option<u64>,
    rendered_report_layout: Option<ReportLayout>,
    rendered_zoom_percent: Option<f64>,
    rendered_null_display: Option<NullDisplayMode>,
    rendered_show_table_minimap: Option<bool>,
    rendered_table_minimap_mode: Option<TableMinimapMode>,
    rendered_header_style: Option<TableTextStylePreference>,
    rendered_body_style: Option<TableTextStylePreference>,
    rendered_result: Option<Arc<QueryResult>>,
    title_label: gtk::Label,
    active_report_host: gtk::Box,
    empty_workspace_frame: gtk::Frame,
    overlay_box: gtk::Box,
    overlay_headline_label: gtk::Label,
    overlay_progress_row: gtk::Box,
    overlay_spinner: gtk::Spinner,
    overlay_detail_label: gtk::Label,
    overlay_footer: gtk::Box,
    edit_query_button: gtk::Button,
    manage_prompts_button: gtk::Button,
    manage_connections_button: gtk::Button,
    cancel_button: gtk::Button,
    retry_button: gtk::Button,
}

/// Defines the messages consumed by the workspace host.
#[derive(Debug)]
pub(crate) enum WorkspaceInput {
    /// Replaces the rendered workspace snapshot with the latest application state.
    SyncState(AppState),
    /// Requests a retry of the active report query after an inline failure.
    RetryActiveReport,
    /// Cancels the active in-flight refresh.
    CancelActiveReport,
    /// Opens the query editor from the inline error card.
    EditQuery,
    /// Opens the prompt manager from the inline error card.
    ManagePrompts,
    /// Opens the connection manager from the inline error card.
    ManageConnections,
    /// Captures the currently visible report viewport into a runtime preview.
    CapturePreview,
    /// Requests a shell command from one of the empty-workspace action cards.
    TriggerCommand(ShellCommand),
    /// Reports one table selection interaction from the rendered result view.
    SelectReportElements(Vec<ReportSelection>),
}

/// Reports workspace-level events back to the shell.
#[derive(Clone, Debug)]
pub(crate) enum WorkspaceOutput {
    /// Requests another execution attempt for the active report.
    RetryActiveReport,
    /// Requests cancellation of the active report refresh.
    CancelActiveReport,
    /// Requests the query editor for the active report.
    EditQuery,
    /// Requests the prompt manager for the active report.
    ManagePrompts,
    /// Requests the connection manager for the active report.
    ManageConnections,
    /// Publishes one freshly captured runtime preview for the active report.
    PreviewCaptured {
        report_id: u64,
        preview: ReportPreview,
    },
    /// Requests a regular shell command from the empty-workspace state.
    Command(ShellCommand),
    /// Reports the active table-view selected elements.
    ReportSelectionChanged(Vec<ReportSelection>),
}

#[relm4::component(pub(crate))]
impl SimpleComponent for WorkspaceHostComponent {
    type Init = AppState;
    type Input = WorkspaceInput;
    type Output = WorkspaceOutput;

    view! {
        #[root]
        root = gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            set_hexpand: true,
            set_vexpand: true,
        }
    }

    /// Builds the initial workspace view and installs the shared table styling.
    fn init(
        state: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        install_workspace_css(&root.display());

        let title_label = gtk::Label::new(None);
        title_label.set_xalign(0.0);
        title_label.add_css_class("title-3");
        title_label.set_margin_top(12);
        title_label.set_margin_start(12);
        title_label.set_margin_end(12);
        root.append(&title_label);

        let overlay = gtk::Overlay::new();
        overlay.set_hexpand(true);
        overlay.set_vexpand(true);
        root.append(&overlay);

        let content_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content_host.set_hexpand(true);
        content_host.set_vexpand(true);
        overlay.set_child(Some(&content_host));

        let active_report_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
        active_report_host.set_hexpand(true);
        active_report_host.set_vexpand(true);
        content_host.append(&active_report_host);

        let empty_workspace_frame = build_empty_workspace_frame(sender.input_sender().clone());
        content_host.append(&empty_workspace_frame);

        let overlay_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        overlay_box.set_widget_name("workspace-overlay-card");
        overlay_box.set_halign(gtk::Align::Center);
        overlay_box.set_valign(gtk::Align::Center);
        overlay_box.set_margin_top(24);
        overlay_box.set_margin_bottom(24);
        overlay_box.set_margin_start(24);
        overlay_box.set_margin_end(24);
        overlay_box.add_css_class("workspace-overlay-card");
        overlay_box.set_width_request(640);

        let overlay_headline_label = gtk::Label::new(None);
        overlay_headline_label.add_css_class("title-3");
        overlay_headline_label.add_css_class("workspace-overlay-headline");
        overlay_headline_label.set_halign(gtk::Align::Center);
        overlay_box.append(&overlay_headline_label);

        let overlay_progress_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        overlay_progress_row.set_halign(gtk::Align::Center);

        let overlay_spinner = gtk::Spinner::new();
        overlay_spinner.set_spinning(true);
        overlay_progress_row.append(&overlay_spinner);

        let overlay_detail_label = gtk::Label::new(None);
        overlay_detail_label.add_css_class("workspace-overlay-detail");
        overlay_detail_label.set_wrap(true);
        overlay_detail_label.set_justify(gtk::Justification::Left);
        overlay_detail_label.set_selectable(true);
        overlay_detail_label.set_xalign(0.0);
        overlay_detail_label.set_halign(gtk::Align::Start);
        overlay_detail_label.set_max_width_chars(100);
        overlay_progress_row.append(&overlay_detail_label);
        overlay_box.append(&overlay_progress_row);

        let overlay_footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        overlay_footer.set_halign(gtk::Align::Fill);
        overlay_footer.set_hexpand(true);
        overlay_footer.add_css_class("workspace-overlay-footer");
        let footer_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        footer_spacer.set_hexpand(true);
        overlay_footer.append(&footer_spacer);

        let edit_query_button = gtk::Button::with_label("Edit Report");
        edit_query_button.set_halign(gtk::Align::End);
        edit_query_button.add_css_class("workspace-overlay-secondary");
        {
            let input_sender = sender.input_sender().clone();
            edit_query_button.connect_clicked(move |_| {
                input_sender.emit(WorkspaceInput::EditQuery);
            });
        }
        overlay_footer.append(&edit_query_button);

        let manage_prompts_button = gtk::Button::with_label("Manage Prompts");
        manage_prompts_button.set_halign(gtk::Align::End);
        manage_prompts_button.add_css_class("workspace-overlay-secondary");
        {
            let input_sender = sender.input_sender().clone();
            manage_prompts_button.connect_clicked(move |_| {
                input_sender.emit(WorkspaceInput::ManagePrompts);
            });
        }
        overlay_footer.append(&manage_prompts_button);

        let manage_connections_button = gtk::Button::with_label("Manage Connections");
        manage_connections_button.set_halign(gtk::Align::End);
        manage_connections_button.add_css_class("workspace-overlay-secondary");
        {
            let input_sender = sender.input_sender().clone();
            manage_connections_button.connect_clicked(move |_| {
                input_sender.emit(WorkspaceInput::ManageConnections);
            });
        }
        overlay_footer.append(&manage_connections_button);

        let cancel_button = gtk::Button::with_label("Cancel");
        cancel_button.set_halign(gtk::Align::End);
        cancel_button.add_css_class("workspace-overlay-secondary");
        {
            let input_sender = sender.input_sender().clone();
            cancel_button.connect_clicked(move |_| {
                input_sender.emit(WorkspaceInput::CancelActiveReport);
            });
        }
        overlay_footer.append(&cancel_button);

        let retry_button = gtk::Button::with_label("Try again");
        retry_button.set_halign(gtk::Align::End);
        retry_button.add_css_class("workspace-overlay-retry");
        {
            let input_sender = sender.input_sender().clone();
            retry_button.connect_clicked(move |_| {
                input_sender.emit(WorkspaceInput::RetryActiveReport);
            });
        }
        overlay_footer.append(&retry_button);
        overlay_box.append(&overlay_footer);
        overlay.add_overlay(&overlay_box);

        let mut model = WorkspaceHostComponent {
            state,
            input_sender: sender.input_sender().clone(),
            rendered_report_id: None,
            rendered_report_layout: None,
            rendered_zoom_percent: None,
            rendered_null_display: None,
            rendered_show_table_minimap: None,
            rendered_table_minimap_mode: None,
            rendered_header_style: None,
            rendered_body_style: None,
            rendered_result: None,
            title_label,
            active_report_host,
            empty_workspace_frame,
            overlay_box,
            overlay_headline_label,
            overlay_progress_row,
            overlay_spinner,
            overlay_detail_label,
            overlay_footer,
            edit_query_button,
            manage_prompts_button,
            manage_connections_button,
            cancel_button,
            retry_button,
        };
        model.refresh_view();

        {
            let input_sender = sender.input_sender().clone();
            glib::timeout_add_local(
                Duration::from_millis(REPORT_PREVIEW_CAPTURE_INTERVAL_MS),
                move || {
                    input_sender.emit(WorkspaceInput::CapturePreview);
                    glib::ControlFlow::Continue
                },
            );
        }

        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    /// Replaces the workspace snapshot when application state changes.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            WorkspaceInput::SyncState(state) => {
                self.state = state;
                self.refresh_view();
            }
            WorkspaceInput::RetryActiveReport => {
                sender
                    .output(WorkspaceOutput::RetryActiveReport)
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::CancelActiveReport => {
                sender
                    .output(WorkspaceOutput::CancelActiveReport)
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::EditQuery => {
                sender
                    .output(WorkspaceOutput::EditQuery)
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::ManagePrompts => {
                sender
                    .output(WorkspaceOutput::ManagePrompts)
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::ManageConnections => {
                sender
                    .output(WorkspaceOutput::ManageConnections)
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::CapturePreview => {
                if let Some((report_id, preview)) = self.capture_active_report_preview() {
                    sender
                        .output(WorkspaceOutput::PreviewCaptured { report_id, preview })
                        .expect("shell component should stay alive for workspace lifetime");
                }
            }
            WorkspaceInput::TriggerCommand(command) => {
                sender
                    .output(WorkspaceOutput::Command(command))
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::SelectReportElements(selection) => {
                sender
                    .output(WorkspaceOutput::ReportSelectionChanged(selection))
                    .expect("shell component should stay alive for workspace lifetime");
            }
        }
    }
}

impl WorkspaceHostComponent {
    /// Rebuilds the active workspace presentation from the latest application state.
    fn refresh_view(&mut self) {
        let active_report = self.state.active_report();
        let has_active_report = active_report.is_some();

        self.title_label
            .set_label(active_report.map(|report| report.title()).unwrap_or(""));
        self.title_label
            .set_visible(active_report_title_visible(&self.state));
        self.active_report_host.set_visible(has_active_report);
        self.empty_workspace_frame.set_visible(!has_active_report);
        self.overlay_box
            .set_visible(active_overlay_visible(&self.state));
        if active_overlay_is_error(&self.state) {
            self.overlay_box
                .add_css_class("workspace-overlay-card-error");
        } else {
            self.overlay_box
                .remove_css_class("workspace-overlay-card-error");
        }
        self.overlay_headline_label
            .set_label(&overlay_headline(&self.state));
        self.overlay_detail_label
            .set_label(overlay_detail(&self.state));
        self.overlay_progress_row
            .set_visible(active_overlay_shows_progress(&self.state));
        self.overlay_spinner
            .set_visible(active_overlay_shows_spinner(&self.state));
        self.overlay_spinner
            .set_spinning(active_overlay_shows_spinner(&self.state));
        self.overlay_footer
            .set_visible(active_overlay_shows_footer(&self.state));
        self.edit_query_button
            .set_visible(active_overlay_shows_action(
                &self.state,
                ExecutionErrorAction::EditQuery,
            ));
        self.manage_prompts_button
            .set_visible(active_overlay_shows_action(
                &self.state,
                ExecutionErrorAction::ManagePrompts,
            ));
        self.manage_connections_button
            .set_visible(active_overlay_shows_action(
                &self.state,
                ExecutionErrorAction::ManageConnections,
            ));
        self.cancel_button
            .set_visible(active_overlay_shows_cancel(&self.state));
        self.retry_button.set_visible(active_overlay_shows_action(
            &self.state,
            ExecutionErrorAction::Retry,
        ));

        let Some(active_report) = active_report else {
            self.rendered_report_id = None;
            self.rendered_report_layout = None;
            self.rendered_zoom_percent = None;
            self.rendered_null_display = None;
            self.rendered_show_table_minimap = None;
            self.rendered_table_minimap_mode = None;
            self.rendered_header_style = None;
            self.rendered_body_style = None;
            self.rendered_result = None;
            self.active_report_host
                .remove_css_class("workspace-unsafe-report");
            clear_children(&self.active_report_host);
            return;
        };

        if report_is_unsafe(active_report) {
            self.active_report_host
                .add_css_class("workspace-unsafe-report");
        } else {
            self.active_report_host
                .remove_css_class("workspace-unsafe-report");
        }

        if !self.should_rebuild_active_report_view(active_report) {
            return;
        }

        clear_children(&self.active_report_host);
        let content = build_active_report_widget(
            active_report.report.layout,
            active_report.normalized_runtime_zoom_percent(),
            self.state.view_table_null_display(),
            self.state.view_table_show_minimap(),
            self.state.view_table_minimap_mode(),
            &self.state.view_table_header_style(),
            &self.state.view_table_body_style(),
            active_report.current_result.as_deref(),
            &self.state.selected_report_elements,
            self.input_sender.clone(),
        );
        self.active_report_host.append(&content);
        self.rendered_report_id = Some(active_report.id);
        self.rendered_report_layout = Some(active_report.report.layout);
        self.rendered_zoom_percent = Some(active_report.normalized_runtime_zoom_percent());
        self.rendered_null_display = Some(self.state.view_table_null_display());
        self.rendered_show_table_minimap = Some(self.state.view_table_show_minimap());
        self.rendered_table_minimap_mode = Some(self.state.view_table_minimap_mode());
        self.rendered_header_style = Some(self.state.view_table_header_style());
        self.rendered_body_style = Some(self.state.view_table_body_style());
        self.rendered_result = active_report.current_result.clone();
        self.schedule_preview_capture();
    }

    /// Returns whether the active report body needs to be rebuilt at all.
    fn should_rebuild_active_report_view(
        &self,
        active_report: &crate::state::OpenReportState,
    ) -> bool {
        if self.rendered_report_id != Some(active_report.id) {
            return true;
        }

        if self.rendered_report_layout != Some(active_report.report.layout) {
            return true;
        }

        if self.rendered_zoom_percent != Some(active_report.normalized_runtime_zoom_percent()) {
            return true;
        }

        if self.rendered_null_display != Some(self.state.view_table_null_display()) {
            return true;
        }

        if self.rendered_show_table_minimap != Some(self.state.view_table_show_minimap()) {
            return true;
        }

        if self.rendered_table_minimap_mode != Some(self.state.view_table_minimap_mode()) {
            return true;
        }

        if self.rendered_header_style != Some(self.state.view_table_header_style()) {
            return true;
        }

        if self.rendered_body_style != Some(self.state.view_table_body_style()) {
            return true;
        }

        match (&self.rendered_result, &active_report.current_result) {
            (None, None) => false,
            (Some(_), None) | (None, Some(_)) => true,
            (Some(existing_result), Some(next_result)) => {
                !Arc::ptr_eq(existing_result, next_result)
            }
        }
    }

    /// Schedules one delayed preview capture after the current GTK frame settles.
    fn schedule_preview_capture(&self) {
        /*
         * Capturing immediately after a rebuild can race with GTK layout and
         * paint work. A short delay keeps the preview in sync with what the
         * user actually sees instead of snapshotting an intermediate state.
         */
        let input_sender = self.input_sender.clone();
        glib::timeout_add_local_once(
            Duration::from_millis(REPORT_PREVIEW_CAPTURE_DELAY_MS),
            move || {
                input_sender.emit(WorkspaceInput::CapturePreview);
            },
        );
    }

    /// Captures the currently visible report viewport into a scaled texture.
    fn capture_active_report_preview(&self) -> Option<(u64, ReportPreview)> {
        let active_report = self.state.active_report()?;
        let report_viewport = self.active_report_host.first_child()?;

        if !report_viewport.is_visible() {
            return None;
        }

        let source_width = report_viewport.allocated_width();
        let source_height = report_viewport.allocated_height();
        let preview_size = scaled_preview_dimensions(
            source_width,
            source_height,
            REPORT_PREVIEW_MAX_DIMENSION_PX,
        )?;
        let disk_preview_size = scaled_preview_dimensions(
            source_width,
            source_height,
            REPORT_PREVIEW_DISK_MAX_DIMENSION_PX,
        )?;
        let native = report_viewport.native()?;
        let renderer = native.renderer()?;
        let paintable = gtk::WidgetPaintable::new(Some(&report_viewport));
        let texture = render_paintable_to_texture(&renderer, &paintable, preview_size)?;
        let disk_texture = render_paintable_to_texture(&renderer, &paintable, disk_preview_size)?;
        let disk_png = disk_texture.save_to_png_bytes().as_ref().to_vec();

        Some((
            active_report.id,
            ReportPreview {
                texture,
                width: preview_size.width,
                height: preview_size.height,
                disk_width: disk_preview_size.width,
                disk_height: disk_preview_size.height,
                captured_at: SystemTime::now(),
                disk_png,
            },
        ))
    }
}

/// Renders a paintable into one texture at the requested preview dimensions.
fn render_paintable_to_texture(
    renderer: &gtk::gsk::Renderer,
    paintable: &gtk::WidgetPaintable,
    preview_size: PreviewDimensions,
) -> Option<gtk::gdk::Texture> {
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(
        &snapshot,
        f64::from(preview_size.width),
        f64::from(preview_size.height),
    );
    let render_node = snapshot.to_node()?;
    let viewport = graphene::Rect::new(
        0.0,
        0.0,
        preview_size.width as f32,
        preview_size.height as f32,
    );

    Some(renderer.render_texture(&render_node, Some(&viewport)))
}

/// Returns whether a loaded report should be visually marked as unsafe.
fn report_is_unsafe(active_report: &crate::state::OpenReportState) -> bool {
    if !active_report.report.safe_mode {
        return true;
    }

    !unsafe_sql_statement_names(
        &active_report.report.sql_variant,
        &active_report.report.query_text,
    )
    .is_empty()
}

/// Returns whether the active report currently wants the centered overlay visible.
fn active_overlay_visible(state: &AppState) -> bool {
    state
        .active_report()
        .map(|report| report.execution_state.shows_overlay())
        .unwrap_or(false)
}

/// Returns whether the report title label should be shown above the active renderer.
fn active_report_title_visible(state: &AppState) -> bool {
    let Some(active_report) = state.active_report() else {
        return false;
    };

    match active_report.report.layout {
        /*
         * The table layout owns this preference because the page renderer will
         * eventually have its own print-oriented title/header behavior.
         */
        ReportLayout::Table => state.view_table_show_report_title(),
        ReportLayout::Page => true,
    }
}

/// Returns whether the active overlay should show the progress row.
fn active_overlay_shows_progress(state: &AppState) -> bool {
    matches!(
        state.active_report().map(|report| &report.execution_state),
        Some(ExecutionState::Running { .. } | ExecutionState::Failed { .. })
    )
}

/// Returns whether the active overlay should show a busy spinner.
fn active_overlay_shows_spinner(state: &AppState) -> bool {
    matches!(
        state.active_report().map(|report| &report.execution_state),
        Some(ExecutionState::Running { .. })
    )
}

/// Returns whether the active overlay should show the footer at all.
fn active_overlay_shows_footer(state: &AppState) -> bool {
    state
        .active_report()
        .map(|report| match &report.execution_state {
            ExecutionState::Running { .. } => true,
            ExecutionState::Failed { actions, .. } => !actions.is_empty(),
            _ => false,
        })
        .unwrap_or(false)
}

/// Returns whether the active overlay should show the Cancel button.
fn active_overlay_shows_cancel(state: &AppState) -> bool {
    matches!(
        state.active_report().map(|report| &report.execution_state),
        Some(ExecutionState::Running { .. })
    )
}

/// Returns the active overlay headline for progress or failure rendering.
fn overlay_headline(state: &AppState) -> String {
    match state.active_report().map(|report| &report.execution_state) {
        Some(ExecutionState::Running { headline, .. }) => headline.clone(),
        Some(ExecutionState::Failed { headline, .. }) => headline.clone(),
        _ => String::new(),
    }
}

/// Returns the active overlay detail line.
fn overlay_detail(state: &AppState) -> &str {
    match state.active_report().map(|report| &report.execution_state) {
        Some(ExecutionState::Running { detail, .. }) => detail.as_str(),
        Some(ExecutionState::Failed { message, .. }) => message.as_str(),
        _ => "",
    }
}

/// Returns whether the active overlay should use the error-card styling.
fn active_overlay_is_error(state: &AppState) -> bool {
    matches!(
        state.active_report().map(|report| &report.execution_state),
        Some(ExecutionState::Failed { .. })
    )
}

/// Returns whether one error action button should be shown in the overlay footer.
fn active_overlay_shows_action(state: &AppState, action: ExecutionErrorAction) -> bool {
    state
        .active_report()
        .map(|report| match &report.execution_state {
            ExecutionState::Failed { actions, .. } => actions.contains(&action),
            _ => false,
        })
        .unwrap_or(false)
}

/// Scales one widget allocation into the supported preview capture bounds.
fn scaled_preview_dimensions(
    source_width: i32,
    source_height: i32,
    max_dimension: i32,
) -> Option<PreviewDimensions> {
    if source_width <= 0 || source_height <= 0 || max_dimension <= 0 {
        return None;
    }

    /*
     * Preview captures should preserve the current viewport composition while
     * staying small enough for frequent background refreshes. Scaling from the
     * larger dimension keeps the aspect ratio intact without over-allocating.
     */
    let largest_dimension = source_width.max(source_height) as f64;
    let scale = (max_dimension as f64 / largest_dimension).min(1.0);
    let width = ((source_width as f64) * scale).round().max(1.0) as i32;
    let height = ((source_height as f64) * scale).round().max(1.0) as i32;

    Some(PreviewDimensions { width, height })
}

/// Builds the widget shown for the active report body.
fn build_active_report_widget(
    layout: ReportLayout,
    zoom_percent: f64,
    null_display: NullDisplayMode,
    show_table_minimap: bool,
    table_minimap_mode: TableMinimapMode,
    header_style: &TableTextStylePreference,
    body_style: &TableTextStylePreference,
    query_result: Option<&QueryResult>,
    selected_elements: &[ReportSelection],
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::Widget {
    match layout {
        ReportLayout::Table => match query_result {
            Some(query_result) => table::build_result_widget(
                query_result,
                zoom_percent,
                null_display,
                header_style,
                body_style,
                show_table_minimap,
                table_minimap_mode,
                selected_elements,
                input_sender,
            ),
            None => {
                build_placeholder_label("No data has been fetched for this report yet.").upcast()
            }
        },
        /*
         * The page renderer is intentionally stubbed for now so reports can
         * persist the preference before the print-oriented renderer lands.
         */
        ReportLayout::Page => {
            build_placeholder_label("Page layout is not implemented yet.").upcast()
        }
    }
}

/// Builds the centered empty-workspace landing card.
fn build_empty_workspace_frame(input_sender: relm4::Sender<WorkspaceInput>) -> gtk::Frame {
    let frame = gtk::Frame::new(None);
    frame.set_halign(gtk::Align::Center);
    frame.set_valign(gtk::Align::Center);
    frame.set_hexpand(true);
    frame.set_margin_top(60);

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);

    content.append(&build_empty_workspace_action(
        "Create Report",
        "Create a new report by\nentering in a SQL query",
        "document-new-symbolic",
        input_sender.clone(),
        ShellCommand::New,
    ));
    let separator = gtk::Separator::new(gtk::Orientation::Vertical);
    separator.set_margin_start(24);
    separator.set_margin_end(24);
    content.append(&separator);
    content.append(&build_empty_workspace_action(
        "Open Report",
        "Open an existing report.",
        "document-open-symbolic",
        input_sender,
        ShellCommand::Open,
    ));

    frame.set_child(Some(&content));
    frame
}

/// Builds a muted placeholder label used when no result set is available yet.
fn build_placeholder_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_margin_top(12);
    label.set_margin_start(12);
    label.set_margin_end(12);
    label.add_css_class("dim-label");
    label
}

/// Removes all children from a GTK box before rebuilding its contents.
fn clear_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Installs the theme-aware CSS used by the digital-first result table.
fn install_workspace_css(display: &gtk::gdk::Display) {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        "
        #workspace-overlay-card,
        box.workspace-overlay-card {
            background-image: none;
            background-color: @theme_bg_color;
            border: 1px solid alpha(@theme_fg_color, 0.14);
            border-radius: 14px;
            box-shadow: 0 10px 28px alpha(black, 0.18);
            padding: 20px 24px;
        }

        #workspace-overlay-card.workspace-overlay-card-error,
        box.workspace-overlay-card.workspace-overlay-card-error {
            background-image: none;
            background-color: mix(@error_bg_color, @theme_bg_color, 0.82);
            border: 1px solid alpha(@error_fg_color, 0.28);
            box-shadow: 0 10px 28px alpha(@error_fg_color, 0.16);
        }

        #workspace-overlay-card label.workspace-overlay-headline,
        box.workspace-overlay-card label.workspace-overlay-headline {
            color: @theme_fg_color;
            font-weight: 700;
        }

        #workspace-overlay-card label.workspace-overlay-detail,
        box.workspace-overlay-card label.workspace-overlay-detail {
            color: alpha(@theme_fg_color, 0.92);
        }

        #workspace-overlay-card.workspace-overlay-card-error label.workspace-overlay-detail,
        box.workspace-overlay-card.workspace-overlay-card-error label.workspace-overlay-detail {
            color: alpha(@theme_fg_color, 0.96);
        }

        #workspace-overlay-card box.workspace-overlay-footer,
        box.workspace-overlay-card box.workspace-overlay-footer {
            margin-top: 8px;
            padding-top: 8px;
            border-top: 1px solid alpha(@theme_fg_color, 0.1);
        }

        #workspace-overlay-card button.workspace-overlay-retry,
        #workspace-overlay-card button.workspace-overlay-secondary,
        box.workspace-overlay-card button.workspace-overlay-retry,
        box.workspace-overlay-card button.workspace-overlay-secondary {
            margin-top: 0;
        }

        box.workspace-unsafe-report {
            background-image: none;
            background-color: #fff0f3;
        }

        grid.digital-first-grid {
            background-color: transparent;
        }

        box.table-header-cell,
        box.table-empty-cell {
            background-image: none;
            background-color: alpha(@theme_fg_color, 0.08);
            border-bottom: 1px solid alpha(@theme_fg_color, 0.18);
            border-right: 1px solid alpha(@theme_fg_color, 0.10);
            min-height: 25px;
        }

        box.table-header-cell label {
            background-image: none;
            font-weight: 700;
        }

        box.table-result-cell {
            padding: 0;
            background-image: none;
            background-color: transparent;
            border-width: 0;
            box-shadow: inset -0.5px -0.5px alpha(@theme_fg_color, 0.14);
            min-height: 34px;
        }

        box.table-result-cell label {
            padding-left: 6px;
            padding-right: 6px;
            background-image: none;
            background-color: transparent;
        }

        columnview.digital-first-view header button {
            font-weight: 700;
        }

        columnview.digital-first-view row:selected,
        columnview.digital-first-view row:selected:hover {
            background-image: none;
            background-color: transparent;
            color: @theme_fg_color;
        }

        columnview.digital-first-view row,
        columnview.digital-first-view cell {
            padding: 0;
            margin: 0;
            border-width: 0;
            background-image: none;
        }

        box.table-column-selector-row {
            background-color: alpha(@theme_fg_color, 0.04);
        }

        button.table-column-selector {
            min-height: 14px;
            padding: 0;
            border-radius: 0;
            border-width: 0 1px 1px 0;
            border-color: alpha(@theme_fg_color, 0.12);
            background-image: none;
            background-color: alpha(@theme_fg_color, 0.04);
        }

        columnview.digital-first-view header button.table-header-clickable {
            border-top: 6px solid alpha(@theme_fg_color, 0.14);
        }

        label.table-row-selector-cell {
            color: alpha(@theme_fg_color, 0.55);
        }
        ",
    );
    gtk::style_context_add_provider_for_display(
        display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let selection_provider = gtk::CssProvider::new();
    selection_provider.load_from_data(
        "
        box.table-result-cell.selected-report-cell,
        box.table-result-cell.selected-report-cell label,
        columnview.digital-first-view.custom-table-body box.table-result-cell.selected-report-cell,
        columnview.digital-first-view.custom-table-body box.table-result-cell.selected-report-cell label,
        button.selected-report-cell {
            background-image: none;
            background-color: #b8eee6;
            color: #2b2f33;
        }

        button.selected-report-header-cell,
        button.selected-report-header-cell label,
        columnview.digital-first-view header button.selected-report-header-cell,
        columnview.digital-first-view header button.selected-report-header-cell label,
        columnview.digital-first-view.custom-table-header header button.selected-report-header-cell,
        columnview.digital-first-view.custom-table-header header button.selected-report-header-cell label {
            background-image: none;
            background-color: #006c66;
            color: #ffffff;
        }
        ",
    );
    /*
     * Runtime table preferences are installed at application priority after
     * the base workspace CSS. Selection colors must sit above those generated
     * custom font/background rules, so use GTK's user-priority provider instead
     * of browser-style !important declarations.
     */
    gtk::style_context_add_provider_for_display(
        display,
        &selection_provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
}

/// Builds one half of the empty-workspace landing card.
fn build_empty_workspace_action(
    title: &str,
    description: &str,
    icon_name: &str,
    input_sender: relm4::Sender<WorkspaceInput>,
    command: ShellCommand,
) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("flat");
    button.set_focus_on_click(true);
    button.set_tooltip_text(Some(title));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(24);
    content.set_margin_end(24);
    content.set_width_request(280);

    let title_label = gtk::Label::new(Some(title));
    title_label.set_xalign(0.5);
    title_label.add_css_class("title-3");

    let description_label = gtk::Label::new(Some(description));
    description_label.set_xalign(0.5);
    description_label.set_justify(gtk::Justification::Center);
    description_label.set_wrap(true);

    let icon = gtk::Image::from_icon_name(icon_name);
    icon.set_pixel_size(64);
    icon.set_halign(gtk::Align::Center);

    content.append(&title_label);
    content.append(&description_label);
    content.append(&icon);
    button.set_child(Some(&content));
    button.connect_clicked(move |_| {
        input_sender.emit(WorkspaceInput::TriggerCommand(command.clone()));
    });
    button
}

#[cfg(test)]
mod tests {
    use super::{PreviewDimensions, scaled_preview_dimensions};

    #[test]
    fn preview_dimensions_preserve_aspect_ratio_within_the_maximum_bound() {
        /*
         * The preview capture is meant to feed a future visual report switcher,
         * so the image should look like the live viewport rather than a
         * distorted thumbnail squeezed into a square box.
         */
        let preview = scaled_preview_dimensions(1600, 900, 512)
            .expect("Positive viewport dimensions should produce a preview size.");

        assert_eq!(
            preview,
            PreviewDimensions {
                width: 512,
                height: 288,
            },
            "Preview sizing should preserve the original aspect ratio while clamping the largest dimension."
        );
    }

    #[test]
    fn preview_dimensions_do_not_upscale_small_viewports() {
        /*
         * Small report widgets should stay at native size. Upscaling them would
         * waste memory while producing a blurrier image for the same content.
         */
        let preview = scaled_preview_dimensions(320, 200, 512)
            .expect("Positive viewport dimensions should produce a preview size.");

        assert_eq!(
            preview,
            PreviewDimensions {
                width: 320,
                height: 200,
            },
            "Preview sizing should avoid enlarging already-small report widgets."
        );
    }
}
