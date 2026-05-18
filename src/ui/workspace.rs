use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use relm4::gtk;
use relm4::gtk::gio;
use relm4::gtk::glib;
use relm4::gtk::graphene;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::ShellCommand;
use super::new_report_dialog::unsafe_sql_statement_names;
use crate::state::{
    AppState, ExecutionErrorAction, ExecutionState, QueryResult, ReportLayout, ReportPreview,
    ReportSelection, TableSelectionMode, apply_table_selection, column_is_selected,
    data_cell_is_selected, row_is_selected, selection_to_clipboard_text,
};

/// Number of leading rows that should always be considered for column sizing.
const COLUMN_WIDTH_LEADING_ROW_SAMPLE: usize = 250;
/// Fraction of the remaining rows to sample for approximate column sizing.
const COLUMN_WIDTH_REMAINING_ROW_SAMPLE_PERCENT: usize = 5;
/// Extra pixel padding added to sampled text widths for cell chrome and spacing.
const COLUMN_WIDTH_PADDING_PX: i32 = 24;
/// Minimum width kept for very short columns so headers and cells stay readable.
const COLUMN_MIN_WIDTH_PX: i32 = 72;
/// Maximum dimension used for in-memory report previews.
const REPORT_PREVIEW_MAX_DIMENSION_PX: i32 = 512;
/// Maximum dimension used for PNG previews embedded into report files.
const REPORT_PREVIEW_DISK_MAX_DIMENSION_PX: i32 = 256;
/// Re-captures the visible report viewport often enough for preview switching UIs.
const REPORT_PREVIEW_CAPTURE_INTERVAL_MS: u64 = 2_000;
/// Short delay that lets GTK finish drawing a rebuilt report before snapshotting it.
const REPORT_PREVIEW_CAPTURE_DELAY_MS: u64 = 300;
/// Width of the synthetic row-selector gutter at the left edge of the table.
const ROW_SELECTOR_WIDTH_PX: i32 = 28;
/// Header hit area used to select a whole column without disturbing row recycling.
const COLUMN_SELECTOR_HIT_HEIGHT_PX: f64 = 28.0;

/// Stores one row rendered by the virtualized digital-first table view.
#[derive(Clone, Debug)]
struct ResultRowObject {
    /// Ordered cell values shown in the current query result row.
    values: Vec<String>,
}

/// Stores one scaled preview size that preserves the original aspect ratio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PreviewDimensions {
    /// Width used for the captured preview texture.
    width: i32,
    /// Height used for the captured preview texture.
    height: i32,
}

/// Identifies what kind of table view cell one visible label represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableCellRole {
    /// Narrow synthetic selector cell used to select a whole row.
    RowSelector,
    /// Normal result-set data cell.
    Data,
}

/// Tracks one visible/recycled table cell label so selection CSS can refresh.
#[derive(Clone)]
struct TableCellBinding {
    /// Full cell container that should receive selection CSS classes.
    container: gtk::Box,
    /// Current row index assigned by the list item bind callback.
    row: Rc<Cell<usize>>,
    /// Result-set column index for data cells.
    column: usize,
    /// Cell role used to interpret row/column coordinates.
    role: TableCellRole,
}

/// Hosts the active report view and centered execution overlay.
pub(crate) struct WorkspaceHostComponent {
    state: AppState,
    input_sender: relm4::Sender<WorkspaceInput>,
    rendered_report_id: Option<u64>,
    rendered_report_layout: Option<ReportLayout>,
    rendered_zoom_percent: Option<f64>,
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

        let edit_query_button = gtk::Button::with_label("Edit Query");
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

        self.title_label.set_label(
            active_report
                .map(|report| report.title())
                .unwrap_or("No Report Open"),
        );
        self.title_label.set_visible(has_active_report);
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
            active_report.current_result.as_deref(),
            &self.state.selected_report_elements,
            self.input_sender.clone(),
        );
        self.active_report_host.append(&content);
        self.rendered_report_id = Some(active_report.id);
        self.rendered_report_layout = Some(active_report.report.layout);
        self.rendered_zoom_percent = Some(active_report.normalized_runtime_zoom_percent());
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
    query_result: Option<&QueryResult>,
    selected_elements: &[ReportSelection],
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::Widget {
    match layout {
        ReportLayout::Table => match query_result {
            Some(query_result) => build_digital_first_result_widget(
                query_result,
                zoom_percent,
                selected_elements,
                input_sender,
            )
            .upcast(),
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

/// Builds the digital-first table renderer for one structured query result.
fn build_digital_first_result_widget(
    query_result: &QueryResult,
    zoom_percent: f64,
    selected_elements: &[ReportSelection],
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::ScrolledWindow {
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroller.set_margin_start(12);
    scroller.set_margin_end(12);
    scroller.set_margin_bottom(12);

    if query_result.columns.is_empty() {
        scroller.set_child(Some(&build_placeholder_label(
            "The query completed without returning a result set.",
        )));
        return scroller;
    }

    let sampled_column_widths =
        measure_sampled_column_widths(&scroller, query_result, zoom_percent);
    let selected_elements = Rc::new(RefCell::new(selected_elements.to_vec()));
    let anchor = Rc::new(RefCell::new(selected_elements.borrow().last().cloned()));
    let cell_bindings = Rc::new(RefCell::new(Vec::<TableCellBinding>::new()));

    let row_store = gio::ListStore::new::<glib::BoxedAnyObject>();
    for row in &query_result.rows {
        row_store.append(&glib::BoxedAnyObject::new(ResultRowObject {
            values: row.values.clone(),
        }));
    }

    /*
     * Use NoSelection so GTK never paints its own selected row background.
     * All row/cell/column state is tracked in AppState and rendered through
     * our CSS classes, which keeps recycled rows from inheriting stale state.
     */
    let selection_model = gtk::NoSelection::new(Some(row_store.clone()));
    let column_view = gtk::ColumnView::new(Some(selection_model.clone()));
    column_view.set_hexpand(true);
    column_view.set_vexpand(true);
    column_view.add_css_class("digital-first-view");
    column_view.set_show_row_separators(false);
    column_view.set_single_click_activate(false);
    apply_table_zoom_css(&column_view, zoom_percent);

    column_view.append_column(&build_row_selector_column(
        selected_elements.clone(),
        anchor.clone(),
        cell_bindings.clone(),
        input_sender.clone(),
    ));

    for (column_index, column) in query_result.columns.iter().enumerate() {
        column_view.append_column(&build_result_column(
            column.name.as_str(),
            column_index,
            sampled_column_widths[column_index],
            selected_elements.clone(),
            anchor.clone(),
            cell_bindings.clone(),
            input_sender.clone(),
        ));
    }
    install_column_header_selection(
        &column_view,
        sampled_column_widths.clone(),
        selected_elements.clone(),
        anchor.clone(),
        cell_bindings.clone(),
        input_sender.clone(),
    );

    install_table_copy_shortcut(&scroller, query_result, selected_elements.clone());
    refresh_table_selection_styles(&cell_bindings, &selected_elements.borrow());

    scroller.set_child(Some(&column_view));
    scroller
}

/// Builds the virtualized row-selector column.
fn build_row_selector_column(
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
    anchor: Rc<RefCell<Option<ReportSelection>>>,
    cell_bindings: Rc<RefCell<Vec<TableCellBinding>>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    let setup_selected_elements = selected_elements.clone();
    let setup_anchor = anchor.clone();
    let setup_cell_bindings = cell_bindings.clone();
    let setup_input_sender = input_sender.clone();
    factory.connect_setup(move |_, list_item| {
        let cell = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        cell.set_width_request(ROW_SELECTOR_WIDTH_PX);
        cell.set_hexpand(true);
        cell.set_vexpand(true);
        cell.set_halign(gtk::Align::Fill);
        cell.set_valign(gtk::Align::Fill);
        cell.add_css_class("table-result-cell");
        set_widget_cursor(&cell, "right-arrow");

        let label = gtk::Label::new(Some("›"));
        label.set_xalign(0.5);
        label.set_hexpand(true);
        label.add_css_class("table-row-selector-cell");
        cell.append(&label);

        let row = Rc::new(Cell::new(0));
        setup_cell_bindings.borrow_mut().push(TableCellBinding {
            container: cell.clone(),
            row: row.clone(),
            column: 0,
            role: TableCellRole::RowSelector,
        });

        install_selection_click_handler(
            &cell,
            move || ReportSelection::Row { row: row.get() },
            setup_selected_elements.clone(),
            setup_anchor.clone(),
            setup_cell_bindings.clone(),
            setup_input_sender.clone(),
        );
        list_item.set_child(Some(&cell));
    });
    let bind_selected_elements = selected_elements.clone();
    let bind_cell_bindings = cell_bindings.clone();
    factory.connect_bind(move |_, list_item| {
        let row_index = list_item.position() as usize;
        let cell = list_item
            .child()
            .and_downcast::<gtk::Box>()
            .expect("Row selector cells should always be boxes.");
        update_binding_row(&bind_cell_bindings, &cell, row_index);
        let selection = bind_selected_elements.borrow();
        set_selection_class(&cell, row_is_selected(&selection, row_index));
    });

    let column = gtk::ColumnViewColumn::new(Some(""), Some(factory.clone()));
    column.set_fixed_width(ROW_SELECTOR_WIDTH_PX);
    column.set_resizable(false);
    column.set_expand(false);
    column
}

/// Builds one virtualized `ColumnViewColumn` that preserves query-returned order.
fn build_result_column(
    title: &str,
    column_index: usize,
    fixed_width: i32,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
    anchor: Rc<RefCell<Option<ReportSelection>>>,
    cell_bindings: Rc<RefCell<Vec<TableCellBinding>>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    let setup_selected_elements = selected_elements.clone();
    let setup_anchor = anchor.clone();
    let setup_cell_bindings = cell_bindings.clone();
    let setup_input_sender = input_sender.clone();
    factory.connect_setup(move |_, list_item| {
        let cell = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        cell.set_width_request(fixed_width);
        cell.set_hexpand(true);
        cell.set_vexpand(true);
        cell.set_halign(gtk::Align::Fill);
        cell.set_valign(gtk::Align::Fill);
        cell.add_css_class("table-result-cell");

        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_single_line_mode(true);
        label.add_css_class("monospace");
        cell.append(&label);

        let row = Rc::new(Cell::new(0));
        setup_cell_bindings.borrow_mut().push(TableCellBinding {
            container: cell.clone(),
            row: row.clone(),
            column: column_index,
            role: TableCellRole::Data,
        });

        install_selection_click_handler(
            &cell,
            move || ReportSelection::DataCell {
                row: row.get(),
                column: column_index,
            },
            setup_selected_elements.clone(),
            setup_anchor.clone(),
            setup_cell_bindings.clone(),
            setup_input_sender.clone(),
        );
        list_item.set_child(Some(&cell));
    });
    let bind_selected_elements = selected_elements.clone();
    let bind_cell_bindings = cell_bindings.clone();
    factory.connect_bind(move |_, list_item| {
        let Some(item) = list_item.item() else {
            return;
        };
        let row_index = list_item.position() as usize;
        let row_object = item
            .downcast::<glib::BoxedAnyObject>()
            .expect("ColumnView rows should always be stored as BoxedAnyObject values.");
        let row = row_object.borrow::<ResultRowObject>();
        let cell_text = row.values.get(column_index).cloned().unwrap_or_default();
        let cell = list_item
            .child()
            .and_downcast::<gtk::Box>()
            .expect("ColumnView cell children should always be boxes.");
        let label = cell
            .first_child()
            .and_downcast::<gtk::Label>()
            .expect("ColumnView cell boxes should always contain labels.");

        update_binding_row(&bind_cell_bindings, &cell, row_index);
        label.set_text(&cell_text);

        let selection = bind_selected_elements.borrow();
        set_selection_class(
            &cell,
            data_cell_is_selected(&selection, row_index, column_index),
        );
    });

    let column = gtk::ColumnViewColumn::new(Some(title), Some(factory.clone()));
    column.set_fixed_width(fixed_width);
    column.set_resizable(true);
    column.set_expand(false);
    column
}

/// Installs whole-column selection on the ColumnView header hit area.
fn install_column_header_selection(
    column_view: &gtk::ColumnView,
    column_widths: Vec<i32>,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
    anchor: Rc<RefCell<Option<ReportSelection>>>,
    cell_bindings: Rc<RefCell<Vec<TableCellBinding>>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) {
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);
    let motion_column_widths = column_widths.clone();
    motion.connect_motion(move |controller, x, y| {
        let Some(widget) = controller.widget() else {
            return;
        };

        if y <= COLUMN_SELECTOR_HIT_HEIGHT_PX {
            if x < f64::from(ROW_SELECTOR_WIDTH_PX) {
                set_widget_cursor(&widget, "pointer");
            } else if column_from_view_x(x, &motion_column_widths).is_some() {
                set_widget_cursor(&widget, "down-arrow");
            } else {
                widget.set_cursor(None);
            }
        } else {
            widget.set_cursor(None);
        }
    });
    column_view.add_controller(motion);

    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_PRIMARY);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_pressed(move |gesture, _, x, y| {
        if y > COLUMN_SELECTOR_HIT_HEIGHT_PX {
            return;
        }

        let target = if x < f64::from(ROW_SELECTOR_WIDTH_PX) {
            ReportSelection::All
        } else {
            let Some(column) = column_from_view_x(x, &column_widths) else {
                return;
            };
            ReportSelection::Column { column }
        };
        let modifiers = gesture.current_event_state();
        let mode = if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
            TableSelectionMode::Extend
        } else if modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            TableSelectionMode::Toggle
        } else {
            TableSelectionMode::Replace
        };
        let next_selection = apply_table_selection(
            &selected_elements.borrow(),
            anchor.borrow().as_ref(),
            target.clone(),
            mode,
        );

        if !matches!(mode, TableSelectionMode::Extend) {
            *anchor.borrow_mut() = Some(target);
        }
        *selected_elements.borrow_mut() = next_selection.clone();
        refresh_table_selection_styles(&cell_bindings, &next_selection);
        input_sender.emit(WorkspaceInput::SelectReportElements(next_selection));
    });
    column_view.add_controller(click);
}

/// Maps one ColumnView x coordinate to a result-set column index.
fn column_from_view_x(x: f64, column_widths: &[i32]) -> Option<usize> {
    let mut offset = f64::from(ROW_SELECTOR_WIDTH_PX);
    if x < offset {
        return None;
    }

    for (column_index, width) in column_widths.iter().enumerate() {
        offset += f64::from(*width);
        if x < offset {
            return Some(column_index);
        }
    }

    None
}

/// Updates the tracked row for one recycled ColumnView cell.
fn update_binding_row(
    cell_bindings: &Rc<RefCell<Vec<TableCellBinding>>>,
    container: &gtk::Box,
    row_index: usize,
) {
    for binding in cell_bindings.borrow().iter() {
        if binding.container == *container {
            binding.row.set(row_index);
            return;
        }
    }
}

/// Installs a click handler for table cells whose row index changes as GTK recycles rows.
fn install_selection_click_handler<W, F>(
    widget: &W,
    target: F,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
    anchor: Rc<RefCell<Option<ReportSelection>>>,
    cell_bindings: Rc<RefCell<Vec<TableCellBinding>>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) where
    W: IsA<gtk::Widget>,
    F: Fn() -> ReportSelection + 'static,
{
    let gesture = gtk::GestureClick::new();
    gesture.set_button(gtk::gdk::BUTTON_PRIMARY);
    gesture.connect_pressed(move |gesture, _, _, _| {
        let target = target();
        let modifiers = gesture.current_event_state();
        let mode = if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
            TableSelectionMode::Extend
        } else if modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            TableSelectionMode::Toggle
        } else {
            TableSelectionMode::Replace
        };
        let next_selection = apply_table_selection(
            &selected_elements.borrow(),
            anchor.borrow().as_ref(),
            target.clone(),
            mode,
        );

        if !matches!(mode, TableSelectionMode::Extend) {
            *anchor.borrow_mut() = Some(target);
        }
        *selected_elements.borrow_mut() = next_selection.clone();
        refresh_table_selection_styles(&cell_bindings, &next_selection);
        input_sender.emit(WorkspaceInput::SelectReportElements(next_selection));
    });
    widget.add_controller(gesture);
}

/// Refreshes CSS classes for all visible recycled table cells.
fn refresh_table_selection_styles(
    cell_bindings: &Rc<RefCell<Vec<TableCellBinding>>>,
    selection: &[ReportSelection],
) {
    for binding in cell_bindings.borrow().iter() {
        let is_selected = match binding.role {
            TableCellRole::RowSelector => row_is_selected(selection, binding.row.get()),
            TableCellRole::Data => {
                data_cell_is_selected(selection, binding.row.get(), binding.column)
                    || column_is_selected(selection, binding.column)
            }
        };
        set_selection_class(&binding.container, is_selected);
    }
}

/// Adds or removes the shared selected-table-cell CSS class.
fn set_selection_class<W: IsA<gtk::Widget>>(widget: &W, is_selected: bool) {
    if is_selected {
        widget.add_css_class("selected-report-cell");
    } else {
        widget.remove_css_class("selected-report-cell");
    }
}

/// Installs a local Ctrl+C handler for the table when global actions do not intercept it.
fn install_table_copy_shortcut(
    widget: &impl IsA<gtk::Widget>,
    query_result: &QueryResult,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
) {
    let key_controller = gtk::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let query_result = query_result.clone();
    key_controller.connect_key_pressed(move |controller, key, _, modifiers| {
        if !modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK)
            || !matches!(key, gtk::gdk::Key::c | gtk::gdk::Key::C)
        {
            return glib::Propagation::Proceed;
        }

        let Some(text) = selection_to_clipboard_text(&query_result, &selected_elements.borrow())
        else {
            return glib::Propagation::Proceed;
        };
        if let Some(widget) = controller.widget() {
            widget.display().clipboard().set_text(&text);
            return glib::Propagation::Stop;
        }

        glib::Propagation::Proceed
    });
    widget.add_controller(key_controller);
}

/// Applies a hover cursor to one widget if the current platform theme provides it.
fn set_widget_cursor(widget: &impl IsA<gtk::Widget>, cursor_name: &str) {
    let resolved_name = match cursor_name {
        "right-arrow" => ["right_ptr", "default"],
        "down-arrow" => ["sb_down_arrow", "default"],
        _ => [cursor_name, "default"],
    };
    if let Some(cursor) = resolved_name
        .iter()
        .find_map(|name| gtk::gdk::Cursor::from_name(name, None))
    {
        widget.set_cursor(Some(&cursor));
    }
}

/// Measures approximate per-column widths from headers and sampled row content.
fn measure_sampled_column_widths(
    scroller: &gtk::ScrolledWindow,
    query_result: &QueryResult,
    zoom_percent: f64,
) -> Vec<i32> {
    let pango_context = scroller.create_pango_context();
    let layout = gtk::pango::Layout::new(&pango_context);
    let sampled_row_indices = sampled_row_indices(query_result.rows.len());
    let mut widths = Vec::with_capacity(query_result.columns.len());

    for (column_index, column) in query_result.columns.iter().enumerate() {
        /*
         * The table should prefer a horizontal scrollbar over squeezing text
         * into unreadable columns, so we size each column from representative
         * content before handing the view to GTK.
         */
        let mut max_width = measure_text_width(&layout, &column.name, zoom_percent);

        for &row_index in &sampled_row_indices {
            if let Some(value) = query_result.rows[row_index].values.get(column_index) {
                max_width = max_width.max(measure_text_width(&layout, value, zoom_percent));
            }
        }

        let scaled_padding = scale_table_dimension(COLUMN_WIDTH_PADDING_PX, zoom_percent);
        let scaled_min_width = scale_table_dimension(COLUMN_MIN_WIDTH_PX, zoom_percent);
        widths.push((max_width + scaled_padding).max(scaled_min_width));
    }

    widths
}

/// Returns the row indices used to approximate digital-first column widths.
fn sampled_row_indices(total_rows: usize) -> Vec<usize> {
    let leading_rows = total_rows.min(COLUMN_WIDTH_LEADING_ROW_SAMPLE);
    let mut indices: Vec<usize> = (0..leading_rows).collect();

    for row_index in leading_rows..total_rows {
        if should_sample_remaining_row(row_index) {
            indices.push(row_index);
        }
    }

    indices
}

/// Returns whether one post-leading row should participate in width sampling.
fn should_sample_remaining_row(row_index: usize) -> bool {
    /*
     * Use a deterministic multiplicative hash so the sample stays stable
     * across redraws without pulling in a random-number dependency.
     */
    row_index.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 100
        < COLUMN_WIDTH_REMAINING_ROW_SAMPLE_PERCENT
}

/// Measures one string with the current workspace font configuration.
fn measure_text_width(layout: &gtk::pango::Layout, text: &str, zoom_percent: f64) -> i32 {
    layout.set_text(text);
    let (width, _) = layout.pixel_size();
    scale_table_dimension(width, zoom_percent)
}

/// Scales one table dimension using the current unsaved runtime zoom level.
fn scale_table_dimension(value: i32, zoom_percent: f64) -> i32 {
    /*
     * We keep column sizing tied to the same zoom used by GTK CSS so larger
     * text receives wider fixed columns instead of being clipped immediately.
     */
    ((value as f64) * normalized_table_zoom_scale(zoom_percent)).ceil() as i32
}

/// Applies one runtime-only font scale to the result table.
fn apply_table_zoom_css(column_view: &gtk::ColumnView, zoom_percent: f64) {
    column_view.add_css_class("digital-first-view-runtime-zoom");
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let font_percent = normalized_table_zoom_scale(zoom_percent) * 100.0;
    let provider = gtk::CssProvider::new();
    provider.load_from_data(&format!(
        "
        columnview.digital-first-view-runtime-zoom {{
            font-size: {font_percent:.2}%;
        }}
        "
    ));
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Converts a user-entered percentage into a bounded multiplier for table CSS.
fn normalized_table_zoom_scale(zoom_percent: f64) -> f64 {
    if !zoom_percent.is_finite() {
        return 1.0;
    }

    zoom_percent.clamp(5.0, 500.0) / 100.0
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

        box.table-result-cell.selected-report-cell,
        box.table-result-cell.selected-report-cell label,
        button.selected-report-cell {
            background-image: none;
            background-color: #d8ebff;
            color: @theme_fg_color;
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
    use super::{
        COLUMN_WIDTH_LEADING_ROW_SAMPLE, PreviewDimensions, sampled_row_indices,
        scaled_preview_dimensions,
    };

    #[test]
    fn sampled_row_indices_always_include_the_leading_rows() {
        /*
         * The first chunk of rows is the most likely place users will spot
         * unusually long identifiers immediately after a query finishes, so we
         * always include that leading range in the width scan.
         */
        let indices = sampled_row_indices(COLUMN_WIDTH_LEADING_ROW_SAMPLE + 50);

        assert_eq!(
            indices[..COLUMN_WIDTH_LEADING_ROW_SAMPLE],
            (0..COLUMN_WIDTH_LEADING_ROW_SAMPLE).collect::<Vec<_>>(),
            "Column width sampling should always include the first 250 rows in order."
        );
    }

    #[test]
    fn sampled_row_indices_are_stable_and_include_remaining_rows() {
        /*
         * The post-leading sample must be deterministic so column widths do not
         * visibly jump between refreshes for the same result set.
         */
        let first_run = sampled_row_indices(1_000);
        let second_run = sampled_row_indices(1_000);

        assert_eq!(
            first_run, second_run,
            "Column width sampling should be deterministic for the same row count."
        );
        assert!(
            first_run.len() > COLUMN_WIDTH_LEADING_ROW_SAMPLE,
            "Column width sampling should include part of the remaining rows beyond the initial 250."
        );
    }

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
